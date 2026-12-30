//! "Terminale git"in sekme adımı: `zodyvel-hook.exe --zodyvel-tab-v1 <pid> <doğum>`.
//!
//! Windows Terminal "şu oturumun sekmesini aç" diye bir yol sunmaz, sekme adları da birbirinin aynısı olabilir.
//! Sekmenin kendi konsolu ise ayrıdır: bu yardımcı o konsola bağlanır, başlığını çok kısa süre benzersiz bir
//! işarete çevirir, pencerede o adı taşıyan sekmeyi UI Automation ile seçer ve eski başlığı geri koyar.
//! Terminalin girdisine ve ekranına hiçbir şey yazılmaz, metni okunmaz.
//!
//! Ayrı süreçte olmasının nedeni: bir konsola bağlı süreç, sekme kapanınca Windows tarafından kapatılır; bu Zodyvel
//! olmamalı.
//!
//! Sekme bulunamazsa (adı elle sabitlenmiş, ya da oturum bölünmüş sekmenin öbür panelinde) yalnız pencere bildirilir.
//! Çıktı: `{ "hwnd": sayı, "tab": true }`; konsol artık yoksa hiçbir şey.

use std::io::Write;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};
use std::{process, thread};

use serde_json::json;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::System::Console::{AttachConsole, GetConsoleTitleW, SetConsoleCtrlHandler, SetConsoleTitleW};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationSelectionItemPattern, TreeScope_Descendants,
    UIA_ControlTypePropertyId, UIA_SelectionItemPatternId, UIA_TabItemControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::GetClassNameW;
use windows::core::HSTRING;

use crate::window;

/// Windows Terminal penceresinin sınıfı (kararlı ve önizleme sürümlerinde aynı).
const TERMINAL_CLASS: &str = "CASCADIA_HOSTING_WINDOW_CLASS";
/// İşaretli sekme en çok bu kadar aranır.
const SEARCH: Duration = Duration::from_millis(600);
/// UI Automation takılırsa yardımcı başlığı geri koyup çıkar.
const GIVE_UP: Duration = Duration::from_millis(1500);
/// Araç başlığı kendisi yenilerse işaret yeniden konur, en çok bu kadar kez.
const MAX_MARKS: u32 = 12;

struct Marked {
    mark: String,
    old: String,
}

/// Konsolda duran işaret; geri konunca boşalır.
static MARKED: Mutex<Option<Marked>> = Mutex::new(None);

fn title() -> String {
    let mut buf = [0u16; 2048];
    let n = unsafe { GetConsoleTitleW(&mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n.min(buf.len())])
}

fn set_title(text: &str) -> bool {
    unsafe { SetConsoleTitleW(&HSTRING::from(text)) }.is_ok()
}

/// Eski başlığı geri koyar. Araç bu arada kendi başlığını yazdıysa ona dokunulmaz.
fn restore() {
    if let Some(m) = MARKED.lock().unwrap_or_else(PoisonError::into_inner).take()
        && title() == m.mark
    {
        set_title(&m.old);
    }
}

fn class_of(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..n])
}

/// Penceredeki sekmeler. Tek sekmeli pencerede şerit gizli olabilir: liste boş gelir.
fn tabs_of(hwnd: HWND) -> windows::core::Result<Vec<IUIAutomationElement>> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let only = uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_TabItemControlTypeId.0))?;
        let found = uia.ElementFromHandle(hwnd)?.FindAll(TreeScope_Descendants, &only)?;
        Ok((0..found.Length()?).filter_map(|i| found.GetElement(i).ok()).collect())
    }
}

/// Ad işareti taşıyor mu ("Yönetici: " gibi bir önek olabilir).
fn named(tab: &IUIAutomationElement, mark: &str) -> bool {
    unsafe { tab.CurrentName() }.is_ok_and(|n| n.to_string().contains(mark))
}

fn select(tab: &IUIAutomationElement) -> bool {
    unsafe {
        tab.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).is_ok_and(|p| p.Select().is_ok())
    }
}

fn select_marked(hwnd: HWND, mark: &str) -> bool {
    let Ok(tabs) = tabs_of(hwnd) else { return false };
    // Tek sekme: seçilecek bir şey yok, başlığa dokunulmaz.
    if tabs.len() < 2 {
        return true;
    }
    let until = Instant::now() + SEARCH;
    let mut marks = 0;
    while Instant::now() < until {
        let now = title();
        if now != mark {
            if marks == MAX_MARKS {
                return false;
            }
            marks += 1;
            // Önce kayıt, sonra başlık: süre dolarsa her an geri konabilir. Kaydedilen, aracın en son yazdığı başlıktır.
            *MARKED.lock().unwrap_or_else(PoisonError::into_inner) = Some(Marked { mark: mark.to_owned(), old: now });
            if !set_title(mark) {
                return false;
            }
        }
        thread::sleep(Duration::from_millis(10));
        if let Some(tab) = tabs.iter().find(|t| named(t, mark)) {
            return select(tab);
        }
    }
    false
}

fn report(hwnd: HWND, tab: bool) {
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(json!({ "hwnd": hwnd.0 as usize as u64, "tab": tab }).to_string().as_bytes());
    let _ = out.flush();
}

/// `args`: işaretten sonra sürecin numarası ve başlama anı (numara yeniden kullanıldıysa yanlış sekmeye gidilmez).
pub fn run(args: &[String]) -> Option<()> {
    let at = args.iter().position(|a| a == zodyvel_hook::TAB_MARKER)?;
    let pid: u32 = args.get(at + 1)?.parse().ok()?;
    let born: u64 = args.get(at + 2)?.parse().ok()?;
    if window::started(pid)? != born {
        return None;
    }
    // Bağlıyken sekmede basılan Ctrl+C bu süreci kapatıp işareti geride bırakmasın.
    unsafe {
        let _ = SetConsoleCtrlHandler(None, true);
        AttachConsole(pid).ok()?;
    }
    let hwnd = window::attached_window()?;
    if class_of(hwnd) != TERMINAL_CLASS {
        report(hwnd, false);
        return Some(());
    }
    let raw = hwnd.0 as usize;
    thread::spawn(move || {
        thread::sleep(GIVE_UP);
        restore();
        report(HWND(raw as *mut _), false);
        process::exit(0);
    });
    let mark = format!("Zodyvel {:x}{:x}", process::id(), crate::now_ms() & 0xf_ffff);
    let tab = select_marked(hwnd, &mark);
    restore();
    report(hwnd, tab);
    Some(())
}
