//! Çalan medyanın açık uygulamasına / tarayıcı sekmesine geçiş (17.12.2026).
//!
//! Medya oturumu yalnız uygulamanın kimliğini (AUMID) ve parçanın adını verir; pencere tutamağı vermez. Sıra:
//! 1. Uygulamanın süreç adıyla eşleşen ve başlığında parça adı geçen pencere (YouTube sekmesi önde, Spotify).
//! 2. Tarayıcıda parça arka sekmedeyse: o tarayıcının pencerelerinde UI Automation ile sekme şeridindeki
//!    adı parça adını içeren sekme seçilir (web içeriğine inilmez: belge alt ağaçları atlanır).
//! 3. Süreç adıyla eşleşen ilk pencere; o da yoksa başlığında parça adı geçen herhangi bir pencere.
//!
//! Her şey kullanıcının tıklamasıyla, kısa ömürlü bir iş parçacığında olur; boşta hiçbir iş yapılmaz.

use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern, IUIAutomationLegacyIAccessiblePattern,
    IUIAutomationSelectionItemPattern, IUIAutomationTreeWalker, UIA_DocumentControlTypeId, UIA_InvokePatternId, UIA_LegacyIAccessiblePatternId,
    UIA_SelectionItemPatternId, UIA_TabItemControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GW_OWNER, GetWindow, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible};
use windows::core::{BOOL, PWSTR};

use crate::debuglog;

/// Sekme ararken gezilecek en çok öğe sayısı ve derinlik (sekme şeridi pencerenin üst katlarındadır).
const MAX_NODES: usize = 1500;
const MAX_DEPTH: usize = 14;
/// Parça adının karşılaştırmada kullanılan baş kısmı (sekme adları uzun başlıkları kesebilir).
const NEEDLE_CHARS: usize = 32;

const BROWSERS: [&str; 6] = ["chrome", "msedge", "firefox", "opera", "brave", "vivaldi"];

/// AUMID'den beklenen süreç adı (küçük harf, uzantısız).
pub fn exe_for(aumid: &str) -> String {
    let lower = aumid.to_lowercase();
    let known = [
        ("308046b0af4a39cb", "firefox"),
        ("msedge", "msedge"),
        ("chrome", "chrome"),
        ("firefox", "firefox"),
        ("opera", "opera"),
        ("brave", "brave"),
        ("vivaldi", "vivaldi"),
        ("spotify", "spotify"),
        ("zunemusic", "microsoft.media.player"),
        ("zunevideo", "video.ui"),
        ("vlc", "vlc"),
    ];
    if let Some((_, exe)) = known.iter().find(|(needle, _)| lower.contains(needle)) {
        return (*exe).to_owned();
    }
    let base = lower.rsplit(['\\', '/', '!']).next().unwrap_or(&lower);
    base.strip_suffix(".exe").unwrap_or(base).to_owned()
}

/// Karşılaştırma biçimi: küçük harf, aksansız. Chrome pencere ve sekme adlarını ayrışık Unicode'la (NFD: "o" + U+0308)
/// verebiliyor, medya oturumu birleşik (NFC: "ö"); ikisi de aynı düz harfe iner (ö→o, ğ→g, ı→i…).
pub fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .map(|c| match c {
            'ç' => 'c',
            'ğ' => 'g',
            'ı' => 'i',
            'ö' | 'ó' | 'ò' | 'ô' | 'õ' => 'o',
            'ş' => 's',
            'ü' | 'ú' | 'ù' | 'û' => 'u',
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ñ' => 'n',
            _ => c,
        })
        .collect()
}

/// Karşılaştırma için parça adının baş kısmı (`fold` biçiminde, kırpılmış). Boşsa eşleşme yapılmaz.
pub fn needle(title: &str) -> String {
    fold(title.trim()).chars().take(NEEDLE_CHARS).collect::<String>().trim_end().to_owned()
}

struct Win {
    hwnd: HWND,
    exe: String,
    title: String,
}

/// Uygulamayı (ya da sekmesini) öne getirir. Bulunamazsa `false`.
pub fn focus(aumid: &str, title: &str) -> bool {
    let exe = exe_for(aumid);
    let want = needle(title);
    let wins = windows_list();
    let titled = |w: &&Win| !want.is_empty() && w.title.contains(&want);
    let front = |w: &Win| crate::win::bring_to_front(w.hwnd.0 as usize as u64);

    if let Some(w) = wins.iter().filter(|w| w.exe == exe).find(titled) {
        return front(w);
    }
    if BROWSERS.contains(&exe.as_str()) && !want.is_empty() {
        for w in wins.iter().filter(|w| w.exe == exe) {
            if select_tab(w.hwnd, &want) {
                return front(w);
            }
        }
    }
    if let Some(w) = wins.iter().find(|w| w.exe == exe) {
        return front(w);
    }
    if let Some(w) = wins.iter().find(titled) {
        return front(w);
    }
    debuglog::line(format!("media: kaynak penceresi bulunamadı ({exe})"));
    false
}

fn exe_of(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 520];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_FORMAT(0), PWSTR(buf.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(h);
        if !ok {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..n as usize]).to_lowercase();
        let name = path.rsplit(['\\', '/']).next()?;
        Some(name.strip_suffix(".exe").unwrap_or(name).to_owned())
    }
}

/// Görünür, sahipsiz, başlıklı üst düzey pencereler (kendi pencerelerimiz hariç), Z sırasıyla.
fn windows_list() -> Vec<Win> {
    unsafe extern "system" fn each(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let out = unsafe { &mut *(lparam.0 as *mut Vec<Win>) };
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() || GetWindow(hwnd, GW_OWNER).is_ok_and(|o| !o.is_invalid()) {
                return BOOL(1);
            }
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return BOOL(1);
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == std::process::id() {
                return BOOL(1);
            }
            let mut buf = vec![0u16; len as usize + 1];
            let n = GetWindowTextW(hwnd, &mut buf);
            let title = fold(&String::from_utf16_lossy(&buf[..n.max(0) as usize]));
            if let Some(exe) = exe_of(pid) {
                out.push(Win { hwnd, exe, title });
            }
        }
        BOOL(1)
    }
    let mut out: Vec<Win> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut out as *mut Vec<Win> as isize));
    }
    out
}

/// Tarayıcı penceresinin sekme şeridinde adı `want` içeren sekmeyi seçer.
fn select_tab(hwnd: HWND, want: &str) -> bool {
    unsafe {
        let com = CoInitializeEx(None, COINIT_MULTITHREADED);
        let done = (|| -> windows::core::Result<bool> {
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let root = uia.ElementFromHandle(hwnd)?;
            let walker = uia.ControlViewWalker()?;
            let mut left = MAX_NODES;
            Ok(match find_tab(&walker, &root, want, 0, &mut left) {
                Some(tab) => activate(&tab),
                None => false,
            })
        })()
        .unwrap_or(false);
        if com.is_ok() {
            CoUninitialize();
        }
        done
    }
}

unsafe fn find_tab(walker: &IUIAutomationTreeWalker, el: &IUIAutomationElement, want: &str, depth: usize, left: &mut usize) -> Option<IUIAutomationElement> {
    unsafe {
        let mut child = walker.GetFirstChildElement(el).ok();
        while let Some(c) = child {
            if *left == 0 {
                return None;
            }
            *left -= 1;
            let kind = c.CurrentControlType().unwrap_or_default();
            if kind == UIA_TabItemControlTypeId {
                if c.CurrentName().map(|n| fold(&n.to_string()).contains(want)).unwrap_or(false) {
                    return Some(c);
                }
            } else if kind != UIA_DocumentControlTypeId && depth < MAX_DEPTH {
                // Web içeriğine (belge) inilmez: hem yavaş hem tarayıcının erişilebilirlik katmanını uyandırır.
                if let Some(found) = find_tab(walker, &c, want, depth + 1, left) {
                    return Some(found);
                }
            }
            child = walker.GetNextSiblingElement(&c).ok();
        }
        None
    }
}

unsafe fn activate(tab: &IUIAutomationElement) -> bool {
    unsafe {
        if let Ok(p) = tab.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId)
            && p.Select().is_ok()
        {
            return true;
        }
        if let Ok(p) = tab.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
            && p.Invoke().is_ok()
        {
            return true;
        }
        if let Ok(p) = tab.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId)
            && p.DoDefaultAction().is_ok()
        {
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aumid_surec_adina_doner() {
        assert_eq!(exe_for("Chrome"), "chrome");
        assert_eq!(exe_for("MSEdge"), "msedge");
        assert_eq!(exe_for("308046B0AF4A39CB"), "firefox");
        assert_eq!(exe_for("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"), "spotify");
        assert_eq!(exe_for("Spotify.exe"), "spotify");
        assert_eq!(exe_for("C:\\Program Files\\Foo\\Bar.EXE"), "bar");
        assert_eq!(exe_for("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"), "microsoft.media.player");
    }

    #[test]
    fn parca_adinin_basi_kucuk_harfle() {
        assert_eq!(needle("  Çok Güzel Hareketler 2 | Gökhan Özoğuz Tiyatro Sezonu  "), "cok guzel hareketler 2 | gokhan");
        assert_eq!(fold("Go\u{308}ru\u{308}ndu\u{308}g\u{306}u\u{308}"), fold("Göründüğü"));
        assert_eq!(fold("İSTANBUL"), "istanbul");
        assert_eq!(needle(""), "");
    }
}

#[cfg(test)]
mod tanilama {
    use super::*;

    unsafe fn dump(walker: &IUIAutomationTreeWalker, el: &IUIAutomationElement, depth: usize, seen: &mut usize) {
        unsafe {
            let mut child = walker.GetFirstChildElement(el).ok();
            while let Some(c) = child {
                *seen += 1;
                let kind = c.CurrentControlType().unwrap_or_default();
                let name: String = c.CurrentName().map(|n| n.to_string()).unwrap_or_default().chars().take(60).collect();
                if kind == UIA_TabItemControlTypeId || depth < 6 {
                    println!("{}{:?} {name}", "  ".repeat(depth), kind.0);
                }
                if kind != UIA_DocumentControlTypeId && depth < 30 && *seen < 5000 {
                    dump(walker, &c, depth + 1, seen);
                }
                child = walker.GetNextSiblingElement(&c).ok();
            }
        }
    }

    #[test]
    #[ignore = "canlı: cargo test --bin zodyvel media_focus::tanilama -- --ignored --nocapture"]
    fn chrome_sekmeleri() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).unwrap();
            let walker = uia.ControlViewWalker().unwrap();
            for w in windows_list().iter().filter(|w| w.exe == "chrome") {
                println!("== {:?} {}", w.hwnd.0, w.title);
                let root = uia.ElementFromHandle(w.hwnd).unwrap();
                let mut seen = 0;
                dump(&walker, &root, 0, &mut seen);
                println!("-- gezilen {seen}");
            }
        }
    }
}
