//! Bildirime basınca: Windows'un işlem merkezinde basmakla aynı yer açılır.
//!
//! Bildirim dinleyicisi (`notifs.rs`) bildirimin nereye götürdüğünü vermez, yalnız gönderenin kimliğini (AUMID) verir.
//! Yalnız onunla açmak iki durumda yetmiyordu: Windows'un kendi bildirimlerinin (Windows Güvenliği, Bluetooth…) ve
//! tepsi simgelerinin kimliği Başlat menüsünde yoktur, hiçbir şey açılmazdı; öbürlerinde de içerik değil uygulama
//! açılırdı. Sıra:
//!
//! 1. Bildirimin adresi (`activationType="protocol"`) Windows'un kendi açıcısıyla açılır.
//! 2. Uygulamanın bildirim etkinleştiricisi (`INotificationActivationCallback`) bildirimin kendi bilgisiyle çağrılır:
//!    tarayıcı, Discord, WhatsApp ilgili sayfayı ya da konuşmayı açar. Uygulama kapalıysa Windows başlatır.
//! 3. Uygulamanın açık penceresi öne gelir; yoksa uygulama başlatılır, tepsi simgesiyse simgesine basılır, Windows'un
//!    parçasıysa ilgili Windows sayfası açılır.
//!
//! Adres ve bilgi, Windows'un bildirim veritabanından (`wpndatabase.db`) salt okunur alınır: yalnız basılan bildirimin
//! satırı, yalnız basılınca (mesaj kartında fotoğraf için gelince). Belgelenmiş bir yolu yok; okunamazsa 3. adım kalır. Okunan hiçbir şey kayda yazılmaz.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::AppHandle;
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::Uri;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::System::Com::{CLSCTX_LOCAL_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows::Win32::UI::Notifications::INotificationActivationCallback;
use windows::Win32::UI::Shell::{IShellItem2, SHCreateItemFromParsingName};
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
use windows::core::{GUID, HSTRING, PCSTR, PCWSTR, s, w};

use crate::dock::panels::valid_aumid;
use crate::dock::{badges, icons, tray, winwatch};
use crate::lang::tr;
use crate::{notifs, win};

const APP_MODEL: GUID = GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3);
const PKEY_AUMID: PROPERTYKEY = PROPERTYKEY { fmtid: APP_MODEL, pid: 5 };
const PKEY_INSTALL_PATH: PROPERTYKEY = PROPERTYKEY { fmtid: APP_MODEL, pid: 15 };
const PKEY_ACTIVATOR: PROPERTYKEY = PROPERTYKEY { fmtid: APP_MODEL, pid: 26 };

/// Bundan uzun açılış bilgisi kullanılmaz (Windows bildirimin tamamını 5 KB ile sınırlar).
const MAX_LAUNCH: usize = 5120;
/// Uygulama kendi etkinleştiricisiyle bu sürede öne gelmezse penceresi öne alınır.
const ANSWER: Duration = Duration::from_millis(1500);

/// Bildirimin `<toast>` öğesinden: nasıl açıldığı ve bilgisi.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Toast {
    kind: String,
    launch: String,
}

/// Bildirimin kendi gösterdiği yer.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Goal {
    Uri(String),
    Activate(String),
    /// Yer göstermiyor: uygulama açılır.
    App,
}

/// Saf, testli.
fn goal(toast: &Toast) -> Goal {
    let launch = toast.launch.trim();
    if launch.is_empty() || launch.len() > MAX_LAUNCH {
        Goal::App
    } else if !toast.kind.eq_ignore_ascii_case("protocol") {
        Goal::Activate(toast.launch.clone())
    } else if safe_uri(launch) {
        Goal::Uri(launch.to_owned())
    } else {
        Goal::App
    }
}

/// Şeması olan bir adres mi; dosya yolu ve dosya adresi (program çalıştırabilir) kabul edilmez (saf).
fn safe_uri(text: &str) -> bool {
    let Some((scheme, rest)) = text.split_once(':') else { return false };
    let named = scheme.len() > 1
        && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    named && !matches!(scheme.to_ascii_lowercase().as_str(), "file" | "shell" | "search-ms" | "ms-msdt") && !rest.chars().any(char::is_control)
}

/// Başlat menüsünde olmayan Windows parçalarının sayfası (saf). Bildirimin kendi adresi okunamadığında kullanılır.
fn system_page(aumid: &str) -> Option<&'static str> {
    let id = aumid.to_ascii_lowercase();
    let part = id.strip_prefix("windows.systemtoast.");
    Some(match part {
        None if id.starts_with("windows.defender") || id == "microsoft.windows.defender" => "windowsdefender:",
        Some("securityandmaintenance" | "securitycenter") => "windowsdefender:",
        Some(p) if p.starts_with("windowsupdate") => "ms-settings:windowsupdate",
        Some("bthprops" | "bthquickpair" | "devices" | "devicesflow") => "ms-settings:bluetooth",
        Some("wifinetworkmanager" | "ethernet" | "connectionmanager" | "wwansvc") => "ms-settings:network",
        Some("defaultaudioendpoint" | "audiotroubleshooter") => "ms-settings:sound",
        Some("displaysettings") => "ms-settings:display",
        Some("lowdisk" | "storsvc") => "ms-settings:storagesense",
        Some("startupapp") => "ms-settings:startupapps",
        Some(_) => "ms-settings:",
        None => return None,
    })
}

/// Tepsi simgesinden gelen bildirimin kimliği, simgenin kayıttaki numarasıdır (saf).
fn tray_id(aumid: &str) -> Option<&str> {
    aumid.strip_prefix("NotifyIconGeneratedAumid_").filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
}

/// Uygulamanın kendisi neyle açılır.
enum Home {
    Window(u64),
    Shell(String),
    Tray(String),
    Page(&'static str),
}

fn home(name: &str, aumid: &str) -> Option<Home> {
    let windows = badges::windows_of(name, aumid);
    if let Some(&first) = windows.first() {
        return Some(Home::Window(winwatch::recent().into_iter().find(|w| windows.contains(w)).unwrap_or(first)));
    }
    if let Some(id) = tray_id(aumid) {
        return tray::path_of(id).map(|_| Home::Tray(id.to_owned()));
    }
    if start_item(aumid).is_some() {
        return Some(Home::Shell(format!("shell:AppsFolder\\{aumid}")));
    }
    system_page(aumid).map(Home::Page)
}

impl Home {
    fn open(&self, app: &AppHandle) -> bool {
        match self {
            Home::Window(hwnd) => win::raise(*hwnd),
            Home::Shell(target) => win::shell_open(target),
            Home::Tray(id) => tray::open_by_id(app, id).is_ok(),
            Home::Page(uri) => launch_uri(uri),
        }
    }
}

/// Bildirimi açar. Açılacak bir şey yoksa panel kapanmadan hata döner. Uzun sürebilir (kapalı uygulama başlar):
/// arayüz iş parçacığında çağrılmaz, çağıran COM'a katılmış olmalı.
pub fn open(app: &AppHandle, id: u32) -> Result<(), String> {
    let note = notifs::list()?.into_iter().find(|n| n.id == id).filter(|n| valid_aumid(&n.aumid)).ok_or(tr("Uygulama bulunamadı."))?;
    let goal = goal(&toast(id, &note.aumid).unwrap_or_default());
    let home = home(&note.app, &note.aumid);
    let find = || if matches!(goal, Goal::Activate(_)) { activator(&note.aumid) } else { None };
    // Etkinleştiriciyi aramak uzun sürebilir (kısayollar taranır): uygulamanın yeri belliyse panel onu beklemez.
    let early = if home.is_none() { find() } else { None };
    if home.is_none() && early.is_none() && !matches!(goal, Goal::Uri(_)) {
        return Err(tr("Uygulama bulunamadı.").into());
    }
    // Tıklama bize geldi: öne geçme hakkı, panel gizlenmeden açılacak uygulamaya bırakılır.
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }
    crate::dock::dock_flyout_hide(app.clone());
    let done = match (&goal, early.or_else(find)) {
        (Goal::Uri(uri), _) => launch_uri(uri),
        (Goal::Activate(launch), Some(clsid)) => {
            let before = win::foreground();
            activate(clsid, &note.aumid, launch) && came_forward(before)
        }
        _ => false,
    };
    if done || home.is_some_and(|h| h.open(app)) { Ok(()) } else { Err(tr("Uygulama açılamadı.").into()) }
}

/// Etkinleştirilen uygulama öne geldi mi. Bildirimini artık tanımayan uygulama (yeniden başlatılmış olabilir) sessiz
/// kalır; o zaman penceresi öne alınır.
fn came_forward(before: Option<win::Hwnd>) -> bool {
    let started = Instant::now();
    while started.elapsed() < ANSWER {
        std::thread::sleep(Duration::from_millis(50));
        let now = win::foreground();
        let ours = now.is_some_and(|h| winwatch::pid_of(h.raw().0 as usize as u64) == std::process::id());
        if now.is_some() && now != before && !ours {
            // Panel gizlenince önce eski pencere öne gelebilir: kısa süre sonra hâlâ önde olan sayılır.
            std::thread::sleep(Duration::from_millis(250));
            if win::foreground() == now {
                return true;
            }
        }
    }
    false
}

/// Adresi Windows'un açıcısı açar (dosya ve program çalıştırmaz).
fn launch_uri(uri: &str) -> bool {
    let run = || windows::System::Launcher::LaunchUriAsync(&Uri::CreateUri(&HSTRING::from(uri))?)?.join();
    run().unwrap_or(false)
}

fn activate(clsid: GUID, aumid: &str, launch: &str) -> bool {
    let run = || unsafe {
        let callback: INotificationActivationCallback = CoCreateInstance(&clsid, None, CLSCTX_LOCAL_SERVER)?;
        callback.Activate(&HSTRING::from(aumid), &HSTRING::from(launch), &[])
    };
    match run() {
        Ok(()) => true,
        Err(e) => {
            crate::debuglog::line(format!("bildirim: uygulama etkinleştirilemedi 0x{:08X}", e.code().0 as u32));
            false
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Etkinleştirici: kayıt, paket bildirimi ya da Başlat menüsü kısayolu
// ---------------------------------------------------------------------------------------------

/// Bulunan saklanır (kimlik ve GUID; bildirimle ilgili bir şey değil).
fn activator(aumid: &str) -> Option<GUID> {
    static KNOWN: Mutex<Vec<(String, GUID)>> = Mutex::new(Vec::new());
    let known = KNOWN.lock().unwrap_or_else(|p| p.into_inner()).iter().find(|(id, _)| id == aumid).map(|(_, g)| *g);
    known.or_else(|| {
        let found = activator_fresh(aumid)?;
        KNOWN.lock().unwrap_or_else(|p| p.into_inner()).push((aumid.to_owned(), found));
        Some(found)
    })
}

fn activator_fresh(aumid: &str) -> Option<GUID> {
    let sub = format!(r"Software\Classes\AppUserModelId\{aumid}");
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE]
        .into_iter()
        .find_map(|root| reg_text(root, &sub, w!("CustomActivator")))
        .and_then(|t| guid(&t))
        .or_else(|| package_activator(aumid))
        .or_else(|| link_activator(aumid))
}

fn package_activator(aumid: &str) -> Option<GUID> {
    let (_, id) = aumid.split_once('!')?;
    let dir = text(&start_item(aumid)?, &PKEY_INSTALL_PATH)?;
    let manifest = std::fs::read_to_string(std::path::Path::new(&dir).join("AppxManifest.xml")).ok()?;
    manifest_activator(&manifest, id)
}

/// Paket bildiriminde bu uygulamanın `ToastActivatorCLSID`'si (saf).
fn manifest_activator(manifest: &str, id: &str) -> Option<GUID> {
    let own = manifest.split("<Application ").skip(1).find(|part| {
        let head = part.split('>').next().unwrap_or_default();
        attribute(&format!(" {head}"), " Id").is_some_and(|v| v.eq_ignore_ascii_case(id))
    })?;
    let own = own.split("</Application>").next()?;
    guid(attribute(own, "ToastActivatorCLSID")?)
}

fn attribute<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let rest = text[text.find(&format!("{name}="))? + name.len() + 1..].trim_start();
    let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    rest[1..].split(quote).next()
}

/// Masaüstü uygulamaları (Chrome, Discord) etkinleştiricisini Başlat menüsü kısayoluna yazar.
fn link_activator(aumid: &str) -> Option<GUID> {
    icons::start_menu_links().into_iter().find_map(|path| {
        let item: IShellItem2 = unsafe { SHCreateItemFromParsingName(&HSTRING::from(path.as_path()), None) }.ok()?;
        text(&item, &PKEY_AUMID).filter(|id| id.eq_ignore_ascii_case(aumid))?;
        unsafe { item.GetCLSID(&PKEY_ACTIVATOR) }.ok()
    })
}

fn start_item(aumid: &str) -> Option<IShellItem2> {
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(format!("shell:AppsFolder\\{aumid}")), None) }.ok()
}

fn text(item: &IShellItem2, key: &PROPERTYKEY) -> Option<String> {
    unsafe {
        let raw = item.GetString(key).ok()?;
        let text = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0 as *const _));
        text.filter(|t| !t.is_empty())
    }
}

/// `{…}` içinde ya da çıplak GUID (saf).
fn guid(text: &str) -> Option<GUID> {
    let hex = text.trim().trim_start_matches('{').trim_end_matches('}').replace('-', "");
    (hex.len() == 32).then(|| u128::from_str_radix(&hex, 16).ok()).flatten().map(GUID::from_u128)
}

fn reg_text(root: HKEY, sub: &str, value: PCWSTR) -> Option<String> {
    let mut buf = [0u16; 64];
    let mut size = size_of_val(&buf) as u32;
    let sub = HSTRING::from(sub);
    unsafe { RegGetValueW(root, &sub, value, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut size)) }.ok().ok()?;
    let len = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..len])).filter(|t| !t.is_empty())
}

// ---------------------------------------------------------------------------------------------
// Bildirimin açılış bilgisi (Windows'un kendi SQLite'ı ile, yeni paket yok)
// ---------------------------------------------------------------------------------------------

fn toast(id: u32, aumid: &str) -> Option<Toast> {
    parse(&xml(id, aumid)?)
}

/// Bildirimin kendi kaydı; mesaj kartının fotoğrafı da buradan bulunur (`msg_photo.rs`).
pub fn xml(id: u32, aumid: &str) -> Option<String> {
    let base = std::env::var("LOCALAPPDATA").ok()?;
    payload(&format!(r"{base}\Microsoft\Windows\Notifications\wpndatabase.db"), id, aumid)
}

fn parse(xml: &str) -> Option<Toast> {
    let doc = XmlDocument::new().ok()?;
    doc.LoadXml(&HSTRING::from(xml.trim_start_matches('\u{feff}').trim_end_matches('\0'))).ok()?;
    let root = doc.DocumentElement().ok()?;
    let read = |name: &str| root.GetAttribute(&HSTRING::from(name)).map(|v| v.to_string()).unwrap_or_default();
    Some(Toast { kind: read("activationType"), launch: read("launch") })
}

type Raw = *mut c_void;

/// `winsqlite3.dll`'in kullanılan işlevleri. DLL Windows ile gelir, yalnız sistem klasöründen yüklenir.
struct Sqlite {
    open: unsafe extern "system" fn(*const c_char, *mut Raw, c_int, *const c_char) -> c_int,
    busy: unsafe extern "system" fn(Raw, c_int) -> c_int,
    prepare: unsafe extern "system" fn(Raw, *const c_char, c_int, *mut Raw, *mut *const c_char) -> c_int,
    bind_int: unsafe extern "system" fn(Raw, c_int, i64) -> c_int,
    step: unsafe extern "system" fn(Raw) -> c_int,
    blob: unsafe extern "system" fn(Raw, c_int) -> *const c_void,
    text: unsafe extern "system" fn(Raw, c_int) -> *const c_char,
    bytes: unsafe extern "system" fn(Raw, c_int) -> c_int,
    finalize: unsafe extern "system" fn(Raw) -> c_int,
    close: unsafe extern "system" fn(Raw) -> c_int,
}

#[allow(clippy::missing_transmute_annotations)] // türler alanların imzasından gelir
impl Sqlite {
    fn load() -> Option<Sqlite> {
        unsafe {
            let dll = LoadLibraryExW(w!("winsqlite3.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let get = |name: PCSTR| GetProcAddress(dll, name);
            // İmzalar sqlite3.h'den; işaretçi boyları aynı.
            macro_rules! f {
                ($name:literal) => {
                    std::mem::transmute(get(s!($name))?)
                };
            }
            Some(Sqlite {
                open: f!("sqlite3_open_v2"),
                busy: f!("sqlite3_busy_timeout"),
                prepare: f!("sqlite3_prepare_v2"),
                bind_int: f!("sqlite3_bind_int64"),
                step: f!("sqlite3_step"),
                blob: f!("sqlite3_column_blob"),
                text: f!("sqlite3_column_text"),
                bytes: f!("sqlite3_column_bytes"),
                finalize: f!("sqlite3_finalize"),
                close: f!("sqlite3_close"),
            })
        }
    }
}

/// Bildirimin XML'i; gönderen `aumid` değilse None.
fn payload(db_path: &str, id: u32, aumid: &str) -> Option<String> {
    const OK: c_int = 0;
    const ROW: c_int = 100;
    const READONLY: c_int = 1;
    const SQL: &CStr = c"SELECT n.Payload, h.PrimaryId FROM Notification n JOIN NotificationHandler h ON h.RecordId = n.HandlerId WHERE n.Id = ?1 AND n.Type = 'toast'";
    let lib = Sqlite::load()?;
    let path = CString::new(db_path).ok()?;
    unsafe {
        let mut db: Raw = std::ptr::null_mut();
        let mut found = None;
        if (lib.open)(path.as_ptr(), &mut db, READONLY, std::ptr::null()) == OK {
            (lib.busy)(db, 300);
            let mut stmt: Raw = std::ptr::null_mut();
            if (lib.prepare)(db, SQL.as_ptr(), -1, &mut stmt, std::ptr::null_mut()) == OK {
                (lib.bind_int)(stmt, 1, i64::from(id));
                if (lib.step)(stmt) == ROW {
                    let sender = (lib.text)(stmt, 1);
                    let same = !sender.is_null() && CStr::from_ptr(sender).to_string_lossy().eq_ignore_ascii_case(aumid);
                    let data = (lib.blob)(stmt, 0);
                    let len = usize::try_from((lib.bytes)(stmt, 0)).unwrap_or(0);
                    if same && !data.is_null() && len > 0 {
                        found = Some(String::from_utf8_lossy(std::slice::from_raw_parts(data.cast(), len)).into_owned());
                    }
                }
            }
            (lib.finalize)(stmt);
        }
        (lib.close)(db);
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toast_of(kind: &str, launch: &str) -> Toast {
        Toast { kind: kind.into(), launch: launch.into() }
    }

    fn com() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
    }

    #[test]
    fn note_goes_where_it_points() {
        assert_eq!(goal(&toast_of("protocol", "windowsdefender://threat")), Goal::Uri("windowsdefender://threat".into()));
        assert_eq!(goal(&toast_of("Protocol", "https://a.b/c?d=1")), Goal::Uri("https://a.b/c?d=1".into()));
        assert_eq!(goal(&toast_of("", "0|1|Default|x")), Goal::Activate("0|1|Default|x".into()));
        assert_eq!(goal(&toast_of("foreground", "a=1")), Goal::Activate("a=1".into()));
        assert_eq!(goal(&toast_of("", "")), Goal::App);
        assert_eq!(goal(&toast_of("", &"x".repeat(MAX_LAUNCH + 1))), Goal::App);
    }

    #[test]
    fn files_and_programs_are_not_launched() {
        for bad in ["file:///C:/x.exe", r"C:\x.exe", "FILE:x", "shell:startup", "search-ms:q", r"\\s\p", "x.exe", "", ":a", "a\nb:c", "http:\u{0}"] {
            assert!(!safe_uri(bad), "{bad}");
            assert_eq!(goal(&toast_of("protocol", bad)), Goal::App, "{bad}");
        }
        for good in ["https://x.y", "nvidiaapp://route/#a", "ms-settings:sound", "ms-screensketch:edit?filePath=C%3A"] {
            assert!(safe_uri(good), "{good}");
        }
    }

    #[test]
    fn windows_parts_have_a_page() {
        assert_eq!(system_page("Windows.Defender.SecurityCenter"), Some("windowsdefender:"));
        assert_eq!(system_page("Windows.SystemToast.BthQuickPair"), Some("ms-settings:bluetooth"));
        assert_eq!(system_page("Windows.SystemToast.WindowsUpdate.MoNotification2"), Some("ms-settings:windowsupdate"));
        assert_eq!(system_page("Windows.SystemToast.YeniParca"), Some("ms-settings:"));
        assert_eq!(system_page("com.nvidia.nvapp"), None);
    }

    #[test]
    fn tray_notes_carry_the_icon_id() {
        assert_eq!(tray_id("NotifyIconGeneratedAumid_6533205580509550382"), Some("6533205580509550382"));
        assert_eq!(tray_id("NotifyIconGeneratedAumid_"), None);
        assert_eq!(tray_id(r"NotifyIconGeneratedAumid_1\..\2"), None);
        assert_eq!(tray_id("Chrome"), None);
    }

    #[test]
    fn activator_from_the_package_manifest() {
        let xml = r#"<Applications><Application Id="Bir" Executable="a.exe"></Application>
            <Application Executable="b.exe" Id="App"><x:ToastNotificationActivation ToastActivatorCLSID="BEBD6A5E-1b14-4a57-a195-c772d28b6d15"/></Application></Applications>"#;
        assert_eq!(manifest_activator(xml, "App"), Some(GUID::from_u128(0xBEBD6A5E_1B14_4A57_A195_C772D28B6D15)));
        assert_eq!(manifest_activator(xml, "Bir"), None);
        assert_eq!(manifest_activator(xml, "Yok"), None);
        assert_eq!(guid("{A2C6CB58-C076-425C-ACB7-6D19D64428CD}"), Some(GUID::from_u128(0xA2C6CB58_C076_425C_ACB7_6D19D64428CD)));
        assert_eq!(guid("x"), None);
    }

    #[test]
    fn reads_the_toast_element() {
        com();
        let xml = r#"<toast launch="a=1&amp;b=&quot;2&quot;" activationType="protocol"><visual><binding template="ToastGeneric"><text>launch="sahte"</text></binding></visual></toast>"#;
        assert_eq!(parse(xml), Some(toast_of("protocol", r#"a=1&b="2""#)));
        assert_eq!(parse("<toast/>"), Some(Toast::default()));
        assert_eq!(parse("bozuk"), None);
    }

    /// Bu bilgisayardaki bildirimlerin nasıl açılacağı; hiçbir şey açılmaz, metin ve adres yazılmaz.
    #[test]
    #[ignore]
    fn real_plan() {
        com();
        for n in notifs::list().unwrap() {
            let found = toast(n.id, &n.aumid);
            let read = found.is_some();
            let (kind, clsid) = match goal(&found.unwrap_or_default()) {
                Goal::Uri(uri) => (format!("adres {}", uri.split(':').next().unwrap_or_default()), None),
                Goal::Activate(_) => ("etkinleştirici".into(), activator(&n.aumid)),
                Goal::App => ("uygulama".into(), None),
            };
            let home = match home(&n.app, &n.aumid) {
                Some(Home::Window(_)) => "pencere",
                Some(Home::Shell(_)) => "başlat",
                Some(Home::Tray(_)) => "tepsi",
                Some(Home::Page(p)) => p,
                None => "YOK",
            };
            println!("{} {} | okundu={read} | {kind} {clsid:?} | yedek: {home}", n.id, n.aumid);
        }
        for id in ["Chrome", "MSEdge", "com.squirrel.Discord.Discord", "notion.id", "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App", "MSTeams_8wekyb3d8bbwe!MSTeams"] {
            let started = Instant::now();
            println!("{id} | {:?} | {} ms", activator(id), started.elapsed().as_millis());
        }
    }

    /// Gerçek yollar: Edge'in etkinleştiricisi anlamsız bilgiyle çağrılır (hiçbir şey açmaz), Ayarlar sayfası açılır.
    #[test]
    #[ignore]
    fn real_activation() {
        com();
        let edge = activator("MSEdge").unwrap();
        let started = Instant::now();
        println!("Edge etkinleştirici: {} ({} ms)", activate(edge, "MSEdge", "zodyvel-deneme"), started.elapsed().as_millis());
        assert!(launch_uri("ms-settings:notifications"));
        assert!(!launch_uri("bozuk"));
    }
}
