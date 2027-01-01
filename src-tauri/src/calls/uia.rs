//! Discord ve WhatsApp'ın arama düğmeleri, UI Automation ile. Nesneler arama iş parçacığında (mod.rs) yaşar.
//!
//! - Hedef süreç her okumada ve her basıştan önce doğrulanır: Discord kurulum yolu ve imzasıyla, WhatsApp paket adıyla.
//! - Yalnız aranan düğmeler sorulur (ad ya da kimlik koşulu). Kişi adı yalnız WhatsApp çalarken, arayanın kutusundan
//!   okunur; kaydedilmez.
//! - Discord'un düğmeleri kimlik taşımaz, adla bulunur: adlar Discord'un bütün dillerindeki kendi metinleridir (names.rs).
//! - Discord tepsideyken düğmeleri okunamaz. O zaman görev çubuğu önizlemesindeki düğmelerinin iletisi gönderilir
//!   (`press_taskbar`): dile bağlı değildir, pencereyi öne getirmez, ama durum okunmaz.
//! - Yanıt vermeyen uygulama en çok `TIMEOUT` bekletir.

use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::Sender;
use std::time::SystemTime;

use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Security::Cryptography::{CERT_NAME_ATTR_TYPE, CertGetNameStringW, szOID_ORGANIZATION_NAME};
use windows::Win32::Security::WinTrust::{
    WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO, WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_FILE,
    WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE, WTHelperGetProvSignerFromChain,
    WTHelperProvDataFromStateData, WinVerifyTrust,
};
use windows::Win32::Storage::Packaging::Appx::GetPackageFamilyName;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation, IUIAutomation2, IUIAutomationCondition, IUIAutomationElement, IUIAutomationInvokePattern,
    IUIAutomationPropertyChangedEventHandler, IUIAutomationPropertyChangedEventHandler_Impl, IUIAutomationTogglePattern,
    PropertyConditionFlags_IgnoreCase, ToggleState_Off, ToggleState_On, TreeScope_Descendants, TreeScope_Element,
    UIA_AutomationIdPropertyId, UIA_ButtonControlTypeId, UIA_ControlTypePropertyId, UIA_InvokePatternId, UIA_NamePropertyId,
    UIA_PROPERTY_ID, UIA_TogglePatternId, UIA_ToggleToggleStatePropertyId,
};
use windows::Win32::UI::Shell::THBN_CLICKED;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SMTO_ABORTIFHUNG,
    SendMessageTimeoutW, WM_COMMAND,
};
use windows::core::{BOOL, HSTRING, Interface, PCWSTR, PWSTR, Ref, implement};

use super::Msg;
use super::model::{App, Op, Reading, agreed};
use super::names::{self, discord_op};
use super::ring::Look;

const TIMEOUT: u32 = 1500;
const WHATSAPP_FAMILY: &str = "5319275A.WhatsAppDesktop_cv1g1gvanyjgm";
/// Bitir düğmesi yalnız büyük arama ekranında var; küçük arama penceresinde yok.
const WHATSAPP_IDS: [(&str, Op); 2] = [("MicMuteButton", Op::Mic), ("NewEndCallButton", Op::Leave)];
const DISCORD_SIGNER: &str = "Discord Inc.";

/// WhatsApp çalarken: kabul, ret ve arayanın adı.
const WHATSAPP_RING: [&str; 3] = ["AcceptButton", "RejectButton", "CallerTextBlock"];
/// "Kapat" düğmesi "katıl"ın en çok bu kadar üstündeki kutuda aranır.
const RING_LEVELS: usize = 3;

/// Görev çubuğu önizlemesindeki düğmenin numarası. Electron 40001'den başlar, Discord'un sırası: kamera, sustur,
/// sağırlaştır, bağlantıyı kes. Kameranınki hiç kullanılmaz; arama yokken bu numaralar hiçbir şey yapmaz.
fn taskbar_id(op: Op) -> Option<u32> {
    match op {
        Op::Mic => Some(40002),
        Op::Deaf => Some(40003),
        Op::Leave => Some(40004),
        Op::Open | Op::Accept | Op::Reject => None,
    }
}

/// Basılabilen düğmeler (`Op::Open` düğme değildir).
pub const BUTTONS: [Op; 3] = [Op::Mic, Op::Deaf, Op::Leave];

/// Simgesi sorulacak kabuk öğesi.
pub fn icon_item(app: App) -> Option<String> {
    match app {
        App::Discord => std::env::var("LOCALAPPDATA").ok().map(|local| format!(r"{local}\Discord\app.ico")),
        App::Whatsapp => Some(format!(r"shell:AppsFolder\{WHATSAPP_FAMILY}!App")),
    }
}

fn class_of(app: App) -> &'static str {
    match app {
        App::Discord => "Chrome_WidgetWin_1",
        App::Whatsapp => "WinUIDesktopWin32WindowClass",
    }
}

/// `%LOCALAPPDATA%\Discord\app-<sürüm>\Discord.exe` mi (saf).
fn discord_path(path: &str, local: &str) -> bool {
    let lower = path.to_lowercase();
    let root = format!(r"{}\discord\app-", local.trim_end_matches('\\').to_lowercase());
    lower.strip_prefix(&root).and_then(|rest| rest.split_once('\\')).is_some_and(|(version, exe)| {
        version.split('.').all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) && exe == "discord.exe"
    })
}

// ---------------------------------------------------------------------------------------------
// Süreç kimliği
// ---------------------------------------------------------------------------------------------

/// İmza denetimi dosyayı baştan sona okur: sonuç, dosya değişmedikçe saklanır.
#[derive(Default)]
pub struct Identity {
    signed: HashMap<String, (Option<(SystemTime, u64)>, bool)>,
}

impl Identity {
    pub fn app(&mut self, pid: u32) -> Option<App> {
        if package_family(pid).is_some_and(|f| f == WHATSAPP_FAMILY) {
            return Some(App::Whatsapp);
        }
        let path = crate::mixer::exe_path(pid)?;
        let local = std::env::var("LOCALAPPDATA").ok()?;
        (discord_path(&path, &local) && self.signed(&path)).then_some(App::Discord)
    }

    fn signed(&mut self, path: &str) -> bool {
        let stamp = std::fs::metadata(path).ok().and_then(|m| Some((m.modified().ok()?, m.len())));
        if let Some((at, ok)) = self.signed.get(path)
            && stamp.is_some()
            && *at == stamp
        {
            return *ok;
        }
        let ok = signer(Path::new(path)).is_some_and(|s| s == DISCORD_SIGNER);
        self.signed.insert(path.to_owned(), (stamp, ok));
        ok
    }
}

fn package_family(pid: u32) -> Option<String> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 256];
        let mut len = buf.len() as u32;
        let ok = GetPackageFamilyName(process, &mut len, Some(PWSTR(buf.as_mut_ptr()))) == ERROR_SUCCESS;
        let _ = CloseHandle(process);
        // Uzunluk sondaki sıfırı da sayar.
        ok.then(|| String::from_utf16_lossy(&buf[..(len as usize).saturating_sub(1).min(buf.len())]))
    }
}

/// Geçerli Authenticode imzasının sahibi (kuruluş adı). İnternete çıkmaz: iptal listesi sorulmaz.
fn signer(path: &Path) -> Option<String> {
    unsafe {
        let file_name = HSTRING::from(path);
        let mut file = WINTRUST_FILE_INFO {
            cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
            pcwszFilePath: PCWSTR(file_name.as_ptr()),
            ..Default::default()
        };
        let mut data = WINTRUST_DATA {
            cbStruct: size_of::<WINTRUST_DATA>() as u32,
            dwUIChoice: WTD_UI_NONE,
            fdwRevocationChecks: WTD_REVOKE_NONE,
            dwUnionChoice: WTD_CHOICE_FILE,
            Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
            dwStateAction: WTD_STATEACTION_VERIFY,
            dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL,
            ..Default::default()
        };
        let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let valid = WinVerifyTrust(HWND::default(), &mut action, (&raw mut data).cast()) == 0;
        let name = if valid { organization(&data) } else { None };
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        let _ = WinVerifyTrust(HWND::default(), &mut action, (&raw mut data).cast());
        name
    }
}

/// `data` doğrulanmış ve henüz kapatılmamış olmalı.
unsafe fn organization(data: &WINTRUST_DATA) -> Option<String> {
    unsafe {
        let provider = WTHelperProvDataFromStateData(data.hWVTStateData);
        if provider.is_null() {
            return None;
        }
        let signer = WTHelperGetProvSignerFromChain(provider, 0, false, 0).as_ref()?;
        if signer.csCertChain == 0 {
            return None;
        }
        let cert = signer.pasCertChain.as_ref()?.pCert;
        if cert.is_null() {
            return None;
        }
        let mut buf = [0u16; 256];
        let len = CertGetNameStringW(cert, CERT_NAME_ATTR_TYPE, 0, Some(szOID_ORGANIZATION_NAME.0.cast()), Some(&mut buf));
        (len > 1).then(|| String::from_utf16_lossy(&buf[..len as usize - 1]))
    }
}

// ---------------------------------------------------------------------------------------------
// Pencereler
// ---------------------------------------------------------------------------------------------

pub fn pid_of(hwnd: HWND) -> u32 {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
    pid
}

pub fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 64];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..len.min(buf.len())])
}

/// Sınıfı bu iki uygulamanınkiyle aynı mı (başka uygulamalar da kullanır; kimlik ayrıca doğrulanır).
pub fn known_class(name: &str) -> bool {
    super::model::APPS.iter().any(|&a| class_of(a) == name)
}

fn windows(app: App, ids: &mut Identity) -> Vec<HWND> {
    unsafe extern "system" fn each(hwnd: HWND, out: LPARAM) -> BOOL {
        let out = unsafe { &mut *(out.0 as *mut Vec<HWND>) };
        out.push(hwnd);
        true.into()
    }
    let mut all: Vec<HWND> = Vec::new();
    let _ = unsafe { EnumWindows(Some(each), LPARAM((&raw mut all) as isize)) };
    let class = class_of(app);
    // Discord'un başlıksız yardımcı pencereleri atlanır; başlığın kendisi okunmaz.
    all.retain(|&h| class_name(h) == class && (app != App::Discord || unsafe { GetWindowTextLengthW(h) } > 0));
    all.retain(|&h| ids.app(pid_of(h)) == Some(app));
    all
}

/// Pencere ekranda mı: küçültülmemiş, tepside değil, başka masaüstünde değil.
fn on_screen(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
    unsafe {
        let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&raw mut cloaked).cast(), size_of::<u32>() as u32);
        IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() && cloaked == 0
    }
}

// ---------------------------------------------------------------------------------------------
// Düğmeler
// ---------------------------------------------------------------------------------------------

type Switch = (IUIAutomationElement, IUIAutomationTogglePattern);

/// Bulunan düğmeler. Aynı işten birden çok varsa (Discord'un görüşme ekranı kendi düğmelerini de gösterebilir) hiçbirine
/// basılmaz; durum yalnız hepsi aynı şeyi söylüyorsa okunur.
#[derive(Default)]
pub struct Buttons {
    /// Düğmelerin durduğu pencere.
    pub window: Option<HWND>,
    mic: Vec<Switch>,
    deaf: Vec<Switch>,
    leave: Option<IUIAutomationInvokePattern>,
}

fn state(buttons: &[Switch]) -> Option<bool> {
    agreed(buttons.iter().map(|(_, toggle)| match unsafe { toggle.CurrentToggleState() } {
        Ok(s) if s == ToggleState_On => Some(true),
        Ok(s) if s == ToggleState_Off => Some(false),
        _ => None,
    }))
}

fn single(buttons: &[Switch]) -> Option<&IUIAutomationTogglePattern> {
    match buttons {
        [(_, toggle)] => Some(toggle),
        _ => None,
    }
}

impl Buttons {
    pub fn state(&self, op: Op) -> Option<bool> {
        match op {
            Op::Mic => state(&self.mic),
            Op::Deaf => state(&self.deaf),
            _ => None,
        }
    }

    /// Bir kez basar.
    pub fn press(&self, op: Op) -> windows::core::Result<()> {
        let missing = || windows::core::Error::from(windows::Win32::Foundation::E_FAIL);
        unsafe {
            match op {
                Op::Mic => single(&self.mic).ok_or_else(missing)?.Toggle(),
                Op::Deaf => single(&self.deaf).ok_or_else(missing)?.Toggle(),
                Op::Leave => self.leave.as_ref().ok_or_else(missing)?.Invoke(),
                _ => Err(missing()),
            }
        }
    }

    pub fn has(&self, op: Op) -> bool {
        match op {
            Op::Mic => single(&self.mic).is_some(),
            Op::Deaf => single(&self.deaf).is_some(),
            Op::Leave => self.leave.is_some(),
            Op::Open => self.window.is_some(),
            Op::Accept | Op::Reject => false,
        }
    }
}

/// Çalan aramanın düğmeleri.
#[derive(Default)]
pub struct Answer {
    pub window: Option<HWND>,
    pub name: Option<String>,
    accept: Option<IUIAutomationInvokePattern>,
    reject: Option<IUIAutomationInvokePattern>,
}

impl Answer {
    fn button(&self, op: Op) -> Option<&IUIAutomationInvokePattern> {
        match op {
            Op::Accept => self.accept.as_ref(),
            Op::Reject => self.reject.as_ref(),
            _ => None,
        }
    }

    pub fn can(&self) -> Vec<Op> {
        [Op::Accept, Op::Reject].into_iter().filter(|&op| self.button(op).is_some()).collect()
    }

    /// Bir kez basar; düğme yoksa `None`.
    pub fn press(&self, op: Op) -> Option<windows::core::Result<()>> {
        self.button(op).map(|b| unsafe { b.Invoke() })
    }
}

fn invoke(e: &IUIAutomationElement) -> Option<IUIAutomationInvokePattern> {
    unsafe { e.GetCurrentPatternAs(UIA_InvokePatternId) }.ok()
}

/// Ekrana gidecek ad: tek satır, kısa (saf).
fn caller(text: &str) -> Option<String> {
    let clean: String = text.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).take(60).collect();
    (!clean.is_empty()).then_some(clean)
}

pub struct Reader {
    uia: IUIAutomation,
    /// Discord'un "katıl" ve "kapat" düğmeleri.
    join: IUIAutomationCondition,
    dismiss: IUIAutomationCondition,
    ring: IUIAutomationCondition,
    discord: IUIAutomationCondition,
    whatsapp: IUIAutomationCondition,
    pub ids: Identity,
}

impl Reader {
    /// COM bu iş parçacığında açılmış olmalı.
    pub fn new() -> windows::core::Result<Self> {
        unsafe {
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            let limits: IUIAutomation2 = uia.cast()?;
            limits.SetConnectionTimeout(TIMEOUT)?;
            limits.SetTransactionTimeout(TIMEOUT)?;

            let button = uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ButtonControlTypeId.0))?;
            let named = |names: Vec<&str>| {
                let mut any = Vec::new();
                for name in names {
                    let one = uia.CreatePropertyConditionEx(UIA_NamePropertyId, &VARIANT::from(name), PropertyConditionFlags_IgnoreCase)?;
                    any.push(Some(one));
                }
                uia.CreateAndCondition(&button, &uia.CreateOrConditionFromNativeArray(&any)?)
            };
            let discord = named(names::all())?;
            let [join, dismiss] = names::answers().map(named);
            let (join, dismiss) = (join?, dismiss?);
            let [accept, reject, name] =
                WHATSAPP_RING.map(|id| uia.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(id)));
            let ring = uia.CreateOrCondition(&uia.CreateOrCondition(&accept?, &reject?)?, &name?)?;
            let [mic, leave] = WHATSAPP_IDS.map(|(id, _)| uia.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(id)));
            let whatsapp = uia.CreateOrCondition(&mic?, &leave?)?;
            Ok(Reader { uia, join, dismiss, ring, discord, whatsapp, ids: Identity::default() })
        }
    }

    /// Uygulamanın doğrulanmış pencerelerindeki düğmeler ve durumları. `pids`: o pencerelerin süreçleri.
    pub fn read(&mut self, app: App) -> (Reading, Buttons, Vec<u32>) {
        let windows = windows(app, &mut self.ids);
        let mut pids: Vec<u32> = windows.iter().map(|&h| pid_of(h)).collect();
        pids.sort_unstable();
        pids.dedup();
        let mut found: Vec<(HWND, Op, IUIAutomationElement)> = Vec::new();
        for &hwnd in &windows {
            // Okunurken kapanan ya da yanıt vermeyen pencere atlanır.
            let _ = self.collect(app, hwnd, &mut found);
        }
        let only = |op: Op| {
            let mut all = found.iter().filter(|(_, o, _)| *o == op);
            all.next().filter(|_| all.next().is_none())
        };
        let toggle = |op: Op| -> Vec<Switch> {
            let pattern = |e: &IUIAutomationElement| unsafe { e.GetCurrentPatternAs(UIA_TogglePatternId) }.ok();
            found.iter().filter(|(_, o, _)| *o == op).filter_map(|(_, _, e)| Some((e.clone(), pattern(e)?))).collect()
        };
        // Discord'da susturma düğmesi arama yokken de durur; aramayı "bağlantıyı kes" gösterir.
        let sign = if app == App::Discord { Op::Leave } else { Op::Mic };
        let window = found.iter().find(|(_, op, _)| *op == sign).map(|(h, ..)| *h);
        let buttons = Buttons {
            window,
            mic: toggle(Op::Mic),
            deaf: toggle(Op::Deaf),
            leave: only(Op::Leave).and_then(|(_, _, e)| unsafe { e.GetCurrentPatternAs(UIA_InvokePatternId) }.ok()),
        };
        let shown = window.or(windows.iter().copied().find(|&h| on_screen(h)));
        let reading = Reading {
            call: window.is_some(),
            live: shown.is_some_and(on_screen),
            muted: buttons.state(Op::Mic),
            deaf: buttons.state(Op::Deaf),
            // Discord'da bulunamayan düğmenin yerine görev çubuğundaki geçer.
            can: BUTTONS.into_iter().filter(|&op| buttons.has(op) || (app == App::Discord && window.is_some())).collect(),
        };
        (reading, buttons, pids)
    }

    /// Uygulamanın doğrulanmış pencerelerinin süreçleri.
    pub fn pids(&mut self, app: App) -> Vec<u32> {
        let mut pids: Vec<u32> = windows(app, &mut self.ids).into_iter().map(pid_of).collect();
        pids.sort_unstable();
        pids.dedup();
        pids
    }

    /// Çalan aramanın düğmeleri ve pencerenin ekranda olup olmadığı. Aynı anda iki arama çalıyorsa düğme verilmez:
    /// hangisine basılacağı belirsizdir.
    pub fn ringing(&mut self, app: App) -> (Look, Answer) {
        let windows = windows(app, &mut self.ids);
        let mut found: Vec<Answer> = Vec::new();
        for &hwnd in &windows {
            let _ = match app {
                App::Discord => self.joins(hwnd, &mut found),
                App::Whatsapp => self.accepts(hwnd, &mut found),
            };
        }
        let answer = if found.len() == 1 { found.remove(0) } else { Answer::default() };
        let live = answer.window.map_or_else(|| windows.iter().any(|&h| on_screen(h)), on_screen);
        (Look { can: answer.can(), name: answer.name.clone(), live }, answer)
    }

    /// "Katıl" düğmeleri ve her birinin yanındaki tek "kapat". Yanında "kapat" olmayan "katıl" çalan arama değildir
    /// (süren görüşmenin ekranında da durur).
    fn joins(&self, hwnd: HWND, out: &mut Vec<Answer>) -> windows::core::Result<()> {
        unsafe {
            let all = self.uia.ElementFromHandle(hwnd)?.FindAll(TreeScope_Descendants, &self.join)?;
            let walker = self.uia.ControlViewWalker()?;
            for i in 0..all.Length()? {
                let join = all.GetElement(i)?;
                let mut at = join.clone();
                for _ in 0..RING_LEVELS {
                    let Ok(up) = walker.GetParentElement(&at) else { break };
                    at = up;
                    let near = at.FindAll(TreeScope_Descendants, &self.dismiss)?;
                    if near.Length()? == 0 {
                        continue;
                    }
                    if near.Length()? == 1 {
                        let reject = invoke(&near.GetElement(0)?);
                        out.push(Answer { window: Some(hwnd), name: None, accept: invoke(&join), reject });
                    }
                    break;
                }
            }
        }
        Ok(())
    }

    fn accepts(&self, hwnd: HWND, out: &mut Vec<Answer>) -> windows::core::Result<()> {
        unsafe {
            let all = self.uia.ElementFromHandle(hwnd)?.FindAll(TreeScope_Descendants, &self.ring)?;
            let mut answer = Answer { window: Some(hwnd), ..Default::default() };
            for i in 0..all.Length()? {
                let e = all.GetElement(i)?;
                match WHATSAPP_RING.iter().position(|&id| e.CurrentAutomationId().is_ok_and(|known| known == id)) {
                    Some(0) => answer.accept = invoke(&e),
                    Some(1) => answer.reject = invoke(&e),
                    Some(2) => answer.name = caller(&e.CurrentName()?.to_string()),
                    _ => {}
                }
            }
            if answer.accept.is_some() {
                out.push(answer);
            }
        }
        Ok(())
    }

    fn collect(&self, app: App, hwnd: HWND, out: &mut Vec<(HWND, Op, IUIAutomationElement)>) -> windows::core::Result<()> {
        unsafe {
            let root = self.uia.ElementFromHandle(hwnd)?;
            let wanted = if app == App::Discord { &self.discord } else { &self.whatsapp };
            let all = root.FindAll(TreeScope_Descendants, wanted)?;
            for i in 0..all.Length()? {
                let e = all.GetElement(i)?;
                let op = match app {
                    App::Discord => discord_op(&e.CurrentName()?.to_string()),
                    App::Whatsapp => {
                        let id = e.CurrentAutomationId()?.to_string();
                        WHATSAPP_IDS.iter().find(|(known, _)| *known == id).map(|(_, op)| *op)
                    }
                };
                if let Some(op) = op {
                    out.push((hwnd, op, e));
                }
            }
        }
        Ok(())
    }

    /// Discord'un görev çubuğu önizlemesindeki düğmesine basılmış gibi yapar. Yalnız ana penceresinin düğmesi vardır,
    /// öbür pencereleri iletiyi yok sayar. `Ok` iletinin ulaştığını söyler, sonucu değil.
    pub fn press_taskbar(&mut self, op: Op) -> windows::core::Result<()> {
        let missing = || windows::core::Error::from(windows::Win32::Foundation::E_FAIL);
        let id = taskbar_id(op).ok_or_else(missing)?;
        let all = windows(App::Discord, &mut self.ids);
        if all.is_empty() {
            return Err(missing());
        }
        for hwnd in all {
            let click = WPARAM(((THBN_CLICKED << 16) | id) as usize);
            if unsafe { SendMessageTimeoutW(hwnd, WM_COMMAND, click, LPARAM(0), SMTO_ABORTIFHUNG, 500, None) }.0 == 0 {
                return Err(missing());
            }
        }
        Ok(())
    }

    /// Düğmelerin durumu değişince `Msg::Changed` gönderir; bırakılınca abonelik kalkar.
    pub fn watch(&self, app: App, buttons: &Buttons, tx: &Sender<Msg>) -> Option<Watch> {
        let handler: IUIAutomationPropertyChangedEventHandler = Changed { app, tx: tx.clone() }.into();
        let mut watch = Watch { uia: self.uia.clone(), handler, on: Vec::new() };
        for (e, _) in buttons.mic.iter().chain(&buttons.deaf) {
            let added = unsafe {
                self.uia.AddPropertyChangedEventHandlerNativeArray(
                    e,
                    TreeScope_Element,
                    None,
                    &watch.handler,
                    &[UIA_ToggleToggleStatePropertyId],
                )
            };
            if added.is_ok() {
                watch.on.push(e.clone());
            }
        }
        (!watch.on.is_empty()).then_some(watch)
    }

    /// Abonelik hâlâ bu düğmelerde mi (uygulama düğmeyi yeniden kurmuş olabilir).
    pub fn same(&self, watch: &Watch, buttons: &Buttons) -> bool {
        let now: Vec<_> = buttons.mic.iter().chain(&buttons.deaf).map(|(e, _)| e).collect();
        now.len() == watch.on.len()
            && now.iter().zip(&watch.on).all(|(a, b)| unsafe { self.uia.CompareElements(*a, b) }.is_ok_and(|same| same.as_bool()))
    }
}

pub struct Watch {
    uia: IUIAutomation,
    handler: IUIAutomationPropertyChangedEventHandler,
    on: Vec<IUIAutomationElement>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        for e in self.on.drain(..) {
            let _ = unsafe { self.uia.RemovePropertyChangedEventHandler(&e, &self.handler) };
        }
    }
}

// Geri çağrı UI Automation'ın iş parçacığında gelir: yalnız haber bırakır.
#[implement(IUIAutomationPropertyChangedEventHandler)]
struct Changed {
    app: App,
    tx: Sender<Msg>,
}

impl IUIAutomationPropertyChangedEventHandler_Impl for Changed_Impl {
    fn HandlePropertyChangedEvent(
        &self,
        _sender: Ref<IUIAutomationElement>,
        _id: UIA_PROPERTY_ID,
        _value: &VARIANT,
    ) -> windows::core::Result<()> {
        let _ = self.tx.send(Msg::Changed(self.app));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caller_is_one_short_line() {
        assert_eq!(caller("  Deniz \n Ak\t").as_deref(), Some("Deniz Ak"));
        assert_eq!(caller(" \n"), None);
        assert_eq!(caller(&"a".repeat(200)).unwrap().len(), 60);
    }

    #[test]
    fn taskbar_never_reaches_the_camera() {
        assert_eq!(BUTTONS.map(taskbar_id), [Some(40002), Some(40003), Some(40004)]);
        assert_eq!([Op::Open, Op::Accept, Op::Reject].map(taskbar_id), [None; 3]);
    }

    /// "zodyvel-calan-deneme" başlıklı deneme sayfasında "katıl" yalnız yanındaki "kapat" ile eşleşir ve basılır.
    #[test]
    #[ignore = "cihaz: deneme sayfası ister"]
    fn answers_only_the_ringing_card() {
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
        use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let reader = Reader::new().unwrap();
        let find = |title: &str| unsafe { FindWindowW(None, &HSTRING::from(title)) };
        let hwnd = find("zodyvel-calan-deneme").unwrap();
        let mut found = Vec::new();
        // İlk sorgu Chromium'un erişilebilirlik ağacını açar.
        for _ in 0..20 {
            found.clear();
            let start = std::time::Instant::now();
            reader.joins(hwnd, &mut found).unwrap();
            println!("{} arama, {} ms", found.len(), start.elapsed().as_millis());
            if !found.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].can(), [Op::Accept, Op::Reject]);
        for (op, title) in [(Op::Reject, "zodyvel-calan-deneme RED"), (Op::Accept, "zodyvel-calan-deneme KABUL")] {
            found[0].press(op).unwrap().unwrap();
            std::thread::sleep(std::time::Duration::from_millis(500));
            assert!(find(title).is_ok(), "{title}");
        }
    }

    /// Bütün dillerin adlarıyla aramanın süresi; ad yazmaz, yalnız sayı ve süre.
    #[test]
    #[ignore = "cihaz: açık bir Chromium penceresi ister"]
    fn measure_all_names() {
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let reader = Reader::new().unwrap();
        unsafe extern "system" fn each(hwnd: HWND, out: LPARAM) -> BOOL {
            unsafe { &mut *(out.0 as *mut Vec<HWND>) }.push(hwnd);
            true.into()
        }
        let mut all: Vec<HWND> = Vec::new();
        let _ = unsafe { EnumWindows(Some(each), LPARAM((&raw mut all) as isize)) };
        all.retain(|&h| class_name(h) == class_of(App::Discord) && on_screen(h) && unsafe { GetWindowTextLengthW(h) } > 0);
        for hwnd in all {
            for _ in 0..3 {
                let mut out = Vec::new();
                let start = std::time::Instant::now();
                let ok = reader.collect(App::Discord, hwnd, &mut out).is_ok();
                println!("{ok} {} düğme, {} ms", out.len(), start.elapsed().as_millis());
            }
        }
    }

    #[test]
    fn only_the_installed_discord_counts() {
        let local = r"C:\Users\a\AppData\Local";
        assert!(discord_path(r"C:\Users\a\AppData\Local\Discord\app-1.0.9275\Discord.exe", local));
        assert!(discord_path(r"c:\users\A\appdata\local\discord\APP-1.0.1\discord.EXE", local));
        for bad in [
            r"C:\Users\a\Downloads\Discord.exe",
            r"C:\Users\a\AppData\Local\Discord\Update.exe",
            r"C:\Users\a\AppData\Local\Discord\app-1.0\x\Discord.exe",
            r"C:\Users\a\AppData\Local\Discord\app-\Discord.exe",
            r"C:\Users\a\AppData\Local\Discord\app-..\Discord.exe",
            r"C:\Users\a\AppData\Local\DiscordPTB\app-1.0\DiscordPTB.exe",
        ] {
            assert!(!discord_path(bad, local), "{bad}");
        }
    }
}
