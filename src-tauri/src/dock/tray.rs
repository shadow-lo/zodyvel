//! Tepsi (D6 denemesi, arayüz yok): Windows bildirim alanı simgelerini dock'ta saatin yanına getirmek için arka uç.
//!
//! Windows 11'de eski `ToolbarWindow32` tepsisi yok; simgeler Gezgin'in XAML adasında çizilir. İki kaynak birleşir:
//!
//! - **Liste ve resim**: `HKCU\Control Panel\NotifyIconSettings\<id>` kayıtları (yol, `IsPromoted`, `IconSnapshot` PNG,
//!   `InitialTooltip`, `UID`). Kayıt hiç silinmez (eski sürümler, kapalı uygulamalar da durur); bu yüzden yalnız
//!   **yolu şu an çalışan bir süreçle eşleşen** kayıtlar alınır. Yol başında bilinen klasör GUID'i olabilir
//!   (`{6D809377-…}\WindowsApps\…` gibi); `SHGetKnownFolderPath` ile açılır.
//! - **Tıklama**: UI Automation. Görev çubuğu gizliyken (`SW_HIDE`) `Shell_TrayWnd`'nin kendi öğesi çocuksuz görünür,
//!   ama alt pencere `Windows.UI.Composition.DesktopWindowContentBridge` ağacı tam verir: öne çıkarılmış simgeler
//!   (`NotifyItemIcon`), taşma düğmesi ve sistem düğmeleri (`SystemTrayIcon`). Taşmadaki simgeler yalnız taşma
//!   penceresi (`TopLevelWindowForOverflowXamlIsland`) açıkken ağaçta vardır; kapalıyken öğeler sanallaştırılır.
//!   - Sol tık: `Invoke` deseni (uygulamaya sol tık gider; denendi: Discord ana penceresi açıldı).
//!   - Sağ tık: öğeye `SetFocus` + klavyeden Shift+F10 (bağlam menüsü tuşu). Denendi: Discord'un tepsi menüsü açıldı.
//!     Sentetik fare tıkı gerekmedi.
//!   - **Taşmadaki simgenin sağ tıkı Windows'un çekmecesini kendiliğinden açmaz** (21.12): uygulamanın menüsü
//!     yalnız o çekmece açıkken çağrılabildiği için önce kendi kısa menümüz çıkar (`own_menu`); uygulamanın kendi
//!     menüsü oradan, bilerek istenir. Çekmeceyi saydam yapıp gizlice açmak denenmedi ve seçilmedi: o sırada
//!     çökersek Gezgin'in çekmecesi görünmez kalırdı.
//!   - Taşmadaki simge için önce taşma düğmesine `Invoke` (pencere görünür biçimde açılır), öğeler ~25 ms'de gelir.
//!
//! Her UIA işi kendi kısa ömürlü iş parçacığında (MTA) yapılır: Gezgin yanıt vermezse çağıran kilitlenmez.
//!
//! Arayüz (D6): `dock_tray_list` (dock görünürken arayüz birkaç saniyede bir sorar; değişmediyse liste gelmez),
//! `dock_tray_click`. İkisi de dock kapalıyken hiçbir şey yapmaz.

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HWND, RECT};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, REG_ROUTINE_FLAGS, RRF_RT_REG_BINARY, RRF_RT_REG_DWORD,
    RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern,
    TreeScope_Descendants, UIA_InvokePatternId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    VIRTUAL_KEY, VK_F10, VK_SHIFT,
};
use windows::Win32::UI::Shell::{KF_FLAG_DEFAULT, NOTIFYICONIDENTIFIER, SHGetKnownFolderPath, Shell_NotifyIconGetRect};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, FindWindowW};
use windows::core::{GUID, HSTRING, PCWSTR, PWSTR, w};

use serde::Serialize;
use tauri::{AppHandle, WebviewWindow};
use crate::lang::tr;

const KAYIT: &str = r"Control Panel\NotifyIconSettings";
/// UIA işinin en uzun süresi (taşmanın açılması dahil).
const ZAMAN_ASIMI: Duration = Duration::from_secs(4);
/// Taşma düğmesine basıldıktan sonra öğelerin ağaca gelmesi için en çok bekleme.
const TASMA_BEKLE: Duration = Duration::from_millis(2000);

/// Sol tıktan sonra uygulamanın penceresi için en çok bekleme.
const PENCERE_BEKLE: Duration = Duration::from_secs(3);

/// Arka plan programı çalışırken tepside simgesi olmayan sürücü araçları: yerine, kuruluysa, uygulamaları gösterilir.
/// (NVIDIA'nın tepsi simgesi kapatılabiliyor; programın kendisi başlatılsa da pencere açmaz.)
const ARACLAR: [(&[&str], &[&str]); 1] = [(
    &["nvcontainer.exe", "nvdisplay.container.exe"],
    &["com.nvidia.nvapp", "NVIDIACorp.NVIDIAControlPanel_56jybvy8sckqj!NVIDIACorp.NVIDIAControlPanel"],
)];
/// Uygulama kimliğiyle eklenen simgenin `id` ön eki ve yolu.
const APP_ID: &str = "app:";
const APP_PATH: &str = r"shell:AppsFolder\";
/// Kurulu araçların adı ve simgesi bu kadar sonra yeniden okunur (kurulup kaldırılabilir).
const ARAC_TAZE: Duration = Duration::from_secs(600);

/// Kayıttaki bir tepsi simgesi (yalnız çalışan uygulamalarınki döner).
#[derive(Clone, Debug)]
pub struct TrayIcon {
    /// Kayıt anahtarının adı (Windows'un simge kimliği, oturumlar arası kalıcı).
    pub id: String,
    /// Açılmış tam yol.
    pub path: String,
    /// Kullanıcı simgeyi görev çubuğunda görünür tutmuş mu (değilse taşmada).
    pub promoted: bool,
    /// Uygulamanın ilk verdiği ipucu; çoğu zaman boş.
    pub tooltip: String,
    /// Uygulamanın verdiği simge numarası; GUID ile tanınan simgede yok.
    pub uid: Option<u32>,
    /// Uygulamanın verdiği simge GUID'i.
    pub guid: Option<GUID>,
    /// `IconSnapshot`: Gezgin'in son çizdiği simgenin PNG'si (anlık görüntü; canlı değişimler gecikebilir).
    pub png: Vec<u8>,
}

impl TrayIcon {
    /// Gösterilecek kısa ad: ipucunun ilk satırı, yoksa exe adı.
    pub fn label(&self) -> String {
        let tip = self.tooltip.lines().next().unwrap_or("").trim();
        if !tip.is_empty() {
            return tip.to_string();
        }
        exe_stem(&self.path)
    }

    /// Simge, data:image/png (PNG değilse None).
    pub fn icon_url(&self) -> Option<String> {
        png_data_url(&self.png)
    }
}

/// PNG baytlarını data URL'ye çevirir; baytlar PNG imzasıyla başlamıyorsa None.
pub fn png_data_url(png: &[u8]) -> Option<String> {
    use base64::Engine;
    png.starts_with(b"\x89PNG\r\n\x1a\n").then(|| {
        format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(png)
        )
    })
}

/// Arayüze giden simge (PNG data URL olarak).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayItem {
    pub id: String,
    pub label: String,
    /// Görev çubuğunda görünür tutulmuş (değilse "^" taşma menüsünde).
    pub promoted: bool,
    pub icon: Option<String>,
}

/// `dock_tray_list` yanıtı: `items` yalnız liste `since`'ten beri değiştiyse dolu.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayList {
    pub version: u64,
    pub items: Option<Vec<TrayItem>>,
}

/// Kayıt simgelerini arayüz listesine çevirir (saf): aynı yol + aynı resim tekrarı atılır (eski UID'ler aynı
/// anlık görüntüyle kalabiliyor), sıra ada göre (kayıt sırası anlamsız) ve kararlı.
pub fn tray_items(icons: &[TrayIcon]) -> Vec<TrayItem> {
    let mut seen: HashSet<(String, u64)> = HashSet::new();
    let mut out: Vec<TrayItem> = Vec::new();
    for icon in icons {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        icon.png.hash(&mut h);
        if !seen.insert((icon.path.to_lowercase(), h.finish())) {
            continue;
        }
        out.push(TrayItem { id: icon.id.clone(), label: icon.label(), promoted: icon.promoted, icon: icon.icon_url() });
    }
    out.sort_by(|a, b| a.label.to_lowercase().cmp(&b.label.to_lowercase()).then_with(|| a.id.cmp(&b.id)));
    out
}

/// Listenin parmak izi: arayüz aynı listeyi her yoklamada yeniden almasın.
pub fn fingerprint(items: &[TrayItem]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    items.hash(&mut h);
    h.finish()
}

/// Dock'un son yokladığı liste ve zamanı: "^" paneli açılırken kayıt ve süreçler yeniden taranmadan hemen dolar.
static LAST: Mutex<Option<(Instant, TrayList)>> = Mutex::new(None);
/// Dock 4 saniyede bir yoklar (`src/dock/tray.ts` `TRAY_POLL_MS`); bundan eski liste kullanılmaz.
const LAST_FRESH: Duration = Duration::from_secs(5);

fn recent(last: &Option<(Instant, TrayList)>, now: Instant) -> Option<TrayList> {
    last.as_ref().filter(|(at, _)| now.saturating_duration_since(*at) < LAST_FRESH).map(|(_, list)| list.clone())
}

/// Dock'un tepsi simgeleri. Dock kapalıyken boş döner (kayıt ve süreç listesi okunmaz).
#[tauri::command]
pub async fn dock_tray_list(app: AppHandle, since: Option<u64>) -> Result<TrayList, String> {
    if !super::current_prefs(&app).enabled {
        *LAST.lock().unwrap_or_else(|p| p.into_inner()) = None;
        return Ok(TrayList { version: 0, items: Some(Vec::new()) });
    }
    if since.is_none()
        && let Some(list) = recent(&LAST.lock().unwrap_or_else(|p| p.into_inner()), Instant::now())
    {
        return Ok(list);
    }
    tauri::async_runtime::spawn_blocking(move || {
        let items = tray_items(&list());
        let version = fingerprint(&items);
        let list = TrayList { version, items: Some(items) };
        *LAST.lock().unwrap_or_else(|p| p.into_inner()) = Some((Instant::now(), list.clone()));
        if since == Some(version) { TrayList { version, items: None } } else { list }
    })
    .await
    .map_err(|e| e.to_string())
}

/// Dock'taki tepsi simgesine sol/sağ tık. Sol tık: `open_app`. Sağ tık: görünür simgede Gezgin'in aynı düğmesine
/// iletilir (UIA), taşmadakinde kendi kısa menümüz açılır.
#[tauri::command]
pub async fn dock_tray_click(
    app: AppHandle,
    window: WebviewWindow,
    id: String,
    right: bool,
    left: Option<f64>,
    width: Option<f64>,
) -> Result<(), String> {
    if !super::current_prefs(&app).enabled {
        return Err(tr("Dock kapalı.").into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        if right && super::toggled_off(&app, &format!("menu:tray:{id}")) {
            return Ok(());
        }
        let icon = find(&id).ok_or(tr("Simge bulunamadı."))?;
        if !right {
            return open_app(&app, &icon).or_else(|_| {
                failed(&app, &icon, tr("Açılamadı, yeniden dene"), left.zip(width).map(|(left, width)| (window, left, width)))
            });
        }
        if icon.promoted && click_icon(&icon, Click::Right, false).is_ok() {
            return Ok(());
        }
        // Dock'taki simgede menü simgenin üstünde, taşma panelindekinde panelin yerinde açılır.
        super::menu::open(&app, own_menu(&icon), left.zip(width).map(|(left, width)| (window, left, width)))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Simgenin uygulamasını açar. Açık penceresi varsa doğrudan öne gelir: simgeye basmak yetmiyordu, Windows arkadaki
/// uygulamanın kendini öne almasını engelliyor ve yalnız taşma penceresi görünüp kayboluyordu. Penceresi yoksa simgenin
/// sol tıkı iletilir ve gelen pencere öne alınır. Panel en son kapanır (ön plan hakkı onun odağından gelir).
fn open_app(app: &AppHandle, icon: &TrayIcon) -> Result<(), String> {
    use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
    if is_app(icon) {
        let opened = crate::win::shell_open(&icon.path);
        super::dock_flyout_hide(app.clone());
        return if opened { Ok(()) } else { Err(tr("Uygulama açılamadı.").into()) };
    }
    let raise = || super::winwatch::windows_of(&icon.path).first().is_some_and(|&hwnd| crate::win::raise(hwnd));
    if raise() {
        super::dock_flyout_hide(app.clone());
        return Ok(());
    }
    if let Some(pid) = super::winwatch::owner_of(&icon.path) {
        let _ = unsafe { AllowSetForegroundWindow(pid) };
    }
    super::dock_flyout_hide(app.clone());
    // Tepside simgesi yok: basılacak düğme de yok, uygulama doğrudan başlatılır.
    if !shown_now(icon) && launch(icon) {
        return Ok(());
    }
    let before = super::winwatch::on_screen();
    if let Err(why) = click_icon(icon, Click::Left, true) {
        return if launch(icon) { Ok(()) } else { Err(why) };
    }
    // Pencere başka bir sürecin (Steam) ya da küçük bir panel olabilir: ekrana yeni gelen her pencere açıldı sayılır.
    let start = Instant::now();
    while start.elapsed() < PENCERE_BEKLE {
        std::thread::sleep(Duration::from_millis(100));
        let tray = overflow_window().map(|h| h.0 as u64);
        if raise() || super::winwatch::on_screen().iter().any(|h| !before.contains(h) && Some(*h) != tray) {
            return Ok(());
        }
    }
    launch(icon);
    Ok(())
}

/// Tık iletilemedi ya da hiçbir pencere getirmedi: uygulamanın kendisi başlatılır (çalışan uygulamaların çoğu böyle
/// kendi penceresini açar). Windows'un ve Zodyvel'in kendi programları başlatılmaz; yönetici olarak çalışan da
/// başlatılmaz, ikinci kez izin penceresi çıkardı.
fn launch(icon: &TrayIcon) -> bool {
    super::quit::can_quit(&icon.path) && !out_of_reach(&icon.path) && crate::win::shell_open(&icon.path)
}

/// Tık iletilemedi: sessiz kalmasın, kısa menü nedeniyle birlikte (yeniden) açılır.
fn failed(app: &AppHandle, icon: &TrayIcon, note: &str, at: Option<(WebviewWindow, f64, f64)>) -> Result<(), String> {
    super::menu::open(app, super::menu::View { note: note.into(), ..own_menu(icon) }, at)
}

/// Simgenin uygulama yolu.
pub fn path_of(id: &str) -> Option<String> {
    find(id).map(|i| i.path)
}

/// Kimliği verilen simge: kayıttaki ya da `ARACLAR`daki bir uygulama (başka uygulama kimliği kabul edilmez).
fn find(id: &str) -> Option<TrayIcon> {
    match id.strip_prefix(APP_ID) {
        Some(aumid) => {
            let known = ARACLAR.iter().flat_map(|(_, apps)| *apps).find(|a| **a == aumid)?;
            app_icon(known)
        }
        None => all_registered().into_iter().find(|i| i.id == id),
    }
}

/// Simge tepsiden değil, uygulama kimliğinden mi geldi.
fn is_app(icon: &TrayIcon) -> bool {
    icon.id.starts_with(APP_ID)
}

/// Kurulu uygulamanın adı ve simgesi; kurulu değilse None.
fn app_icon(aumid: &str) -> Option<TrayIcon> {
    let path = format!("{APP_PATH}{aumid}");
    let tooltip = super::icons::display_name(&path)?;
    let png = super::icons::item_png(&path).unwrap_or_default();
    Some(TrayIcon { id: format!("{APP_ID}{aumid}"), path, promoted: false, tooltip, uid: None, guid: None, png })
}

/// `ARACLAR[at]` için kurulu uygulamalar. Liste birkaç saniyede bir istenir, kabuk her seferinde sorulmaz.
fn tool_apps(at: usize) -> Vec<TrayIcon> {
    static CACHE: Mutex<Option<(Instant, usize, Vec<TrayIcon>)>> = Mutex::new(None);
    let mut slot = CACHE.lock().unwrap_or_else(|p| p.into_inner());
    if let Some((when, which, apps)) = slot.as_ref()
        && *which == at
        && when.elapsed() < ARAC_TAZE
    {
        return apps.clone();
    }
    let apps: Vec<TrayIcon> = ARACLAR[at].1.iter().filter_map(|a| app_icon(a)).collect();
    *slot = Some((Instant::now(), at, apps.clone()));
    apps
}

/// Yol `ARACLAR`daki bir arka plan programı mı; hangisi (saf, testli).
fn tool_of(path: &str) -> Option<usize> {
    let name = file_name(path);
    ARACLAR.iter().position(|(exes, _)| exes.contains(&name.as_str()))
}

/// Simge şu an Windows'un tepsisinde mi (tek simge için; liste `in_tray`'i topluca sorar).
fn shown_now(icon: &TrayIcon) -> bool {
    let running = pids_of(&icon.path).into_iter().map(|pid| (pid, icon.path.to_lowercase())).collect();
    in_tray(icon, windows_by_path(&running).get(&icon.path.to_lowercase()).map_or(&[], Vec::as_slice))
}

/// Yolu `path` olan çalışan süreçler. Yolu okunamayan (yönetici olarak çalışan) süreçte exe adı yeter.
pub fn pids_of(path: &str) -> Vec<u32> {
    let mut out = Vec::new();
    each_running(&HashSet::from([file_name(path)]), |pid, _, exe| {
        if exe.is_none_or(|exe| exe == path.to_lowercase()) {
            out.push(pid);
        }
    });
    out
}

/// Uygulama yönetici olarak mı çalışıyor (yolunu Windows bize vermiyor).
fn out_of_reach(path: &str) -> bool {
    let mut hidden = false;
    each_running(&HashSet::from([file_name(path)]), |_, _, exe| hidden |= exe.is_none());
    hidden
}

/// Mağaza uygulamasının klasörü açılamaz; diğerlerinde "Dosya konumunu aç" gösterilir (saf, testli).
fn has_folder(path: &str) -> bool {
    !path.is_empty() && !path.starts_with(APP_PATH) && !path.to_lowercase().contains("\\windowsapps\\")
}

/// Tepsi simgesinin kısa menüsü (`menu.rs` çizer; seçimler `menu_pick`'e gelir).
fn own_menu(icon: &TrayIcon) -> super::menu::View {
    use super::menu::{Row, Section, View};
    let id = &icon.id;
    let mut rows = vec![Row::new("tray-open", id, "window", tr("Aç"))];
    if has_folder(&icon.path) {
        rows.push(Row::new("tray-reveal", id, "folder", tr("Dosya konumunu aç")));
    }
    let mut own = Vec::new();
    if !is_app(icon) && shown_now(icon) {
        own.push(Row::new("tray-own", id, "list", tr("Uygulamanın kendi menüsü")));
    }
    if !is_app(icon) && (super::quit::can_quit(&icon.path) || super::quit::is_own(&icon.path)) {
        // Arayüz bu satırda menüyü kapatmaz, `dock_tray_quit` çağırır (quit.rs).
        own.push(Row::new("tray-quit", id, "close", tr("Uygulamayı kapat")).danger());
    }
    let sections = [rows, own].into_iter().filter(|rows| !rows.is_empty()).map(|rows| Section { title: None, rows }).collect();
    View {
        key: format!("tray:{id}"),
        name: icon.label().chars().take(48).collect(),
        note: tr("Bildirim alanı").into(),
        icon: icon.icon_url(),
        windows: Vec::new(),
        sections,
    }
}

/// Kısa menüden seçim. "Aç": açık penceresi varsa öne gelir, yoksa simgenin sol tıkı iletilir.
pub fn menu_pick(app: &AppHandle, action: &str, id: &str) -> Result<(), String> {
    let icon = find(id);
    if action != "tray-open" || icon.is_none() {
        super::dock_flyout_hide(app.clone());
    }
    let icon = icon.ok_or(tr("Simge bulunamadı."))?;
    match action {
        "tray-open" => open_app(app, &icon).or_else(|_| failed(app, &icon, tr("Açılamadı, yeniden dene"), None)),
        "tray-reveal" => {
            super::icons::reveal(&icon.path);
            Ok(())
        }
        "tray-own" => click_icon(&icon, Click::Right, true)
            .map(|_| ())
            .or_else(|_| failed(app, &icon, tr("Kendi menüsü açılamadı, yeniden dene"), None)),
        _ => Ok(()),
    }
}

/// Çalışan uygulamaların tepsi simgeleri. Aynı yol birden çok kayıtta olabilir (UID farklı); hepsi döner.
pub fn list() -> Vec<TrayIcon> {
    // Dock görünürken birkaç saniyede bir çalışır: süreçlerin yalnız adı tutanları açılır, kayıtların yalnız çalışan
    // uygulamalara ait olanlarının resmi okunur.
    let mut running: HashMap<u32, String> = HashMap::new();
    let mut unreadable: HashSet<String> = HashSet::new();
    let icons = registered(|paths| {
        let names: HashSet<String> = paths.iter().map(|p| file_name(p)).collect();
        each_running(&names, |pid, name, path| match path {
            Some(path) => {
                running.insert(pid, path);
            }
            // Yolu okunamayan süreç (yönetici olarak çalışıyor) exe adıyla eşlenir; simgenin gerçekten onun
            // penceresinden geldiğine `in_tray` bakar.
            None => {
                if let Some(path) = paths.iter().find(|p| file_name(p) == name) {
                    unreadable.insert(path.to_lowercase());
                    running.insert(pid, path.to_lowercase());
                }
            }
        });
        let live: HashSet<&String> = running.values().collect();
        paths.iter().map(|p| live.contains(&p.to_lowercase())).collect()
    });
    let windows = windows_by_path(&running);
    let shown: Vec<bool> =
        icons.iter().map(|i| in_tray(i, windows.get(&i.path.to_lowercase()).map_or(&[], Vec::as_slice))).collect();
    let tools = missing_tools(&icons, &shown);
    let mut out = keep_shown(icons, shown, |path| {
        super::quit::can_quit(path) && tool_of(path).is_none() && !unreadable.contains(&path.to_lowercase())
    });
    out.extend(tools.into_iter().flat_map(tool_apps));
    out
}

/// Çalışan ama hiçbir simgesi tepside olmayan araçlar (`ARACLAR` sırası). Tepsi okunamadıysa boş (saf, testli).
fn missing_tools(icons: &[TrayIcon], shown: &[bool]) -> Vec<usize> {
    if !shown.contains(&true) {
        return Vec::new();
    }
    let has = |at: usize, only_shown: bool| icons.iter().zip(shown).any(|(i, s)| (*s || !only_shown) && tool_of(&i.path) == Some(at));
    (0..ARACLAR.len()).filter(|&at| has(at, false) && !has(at, true)).collect()
}

/// Uygulaması çalışsa da simgesi şu an tepside olmayan kayıt, `opens` ise (tıklanınca uygulama başlatılabilir) ve aynı
/// uygulamanın başka simgesi yoksa bir kez kalır; değilse atılır (ör. Gezgin'in eski kayıtları: tık hiçbir şey açmazdı).
/// Hiçbiri bulunamadıysa (Gezgin yeniden başlıyor) liste olduğu gibi kalır (saf, testli).
fn keep_shown(icons: Vec<TrayIcon>, shown: Vec<bool>, opens: impl Fn(&str) -> bool) -> Vec<TrayIcon> {
    if !shown.contains(&true) {
        return icons;
    }
    let mut have: HashSet<String> = icons.iter().zip(&shown).filter(|(_, s)| **s).map(|(i, _)| i.path.to_lowercase()).collect();
    icons
        .into_iter()
        .zip(shown)
        .filter(|(icon, shown)| *shown || (opens(&icon.path) && have.insert(icon.path.to_lowercase())))
        .map(|(icon, _)| icon)
        .collect()
}

/// Simge şu an Windows'un tepsisinde mi (taşmadakiler dahil). Kimliği yazılmamış kayıt sorulamaz: gösterilir.
fn in_tray(icon: &TrayIcon, windows: &[HWND]) -> bool {
    (icon.guid.is_none() && icon.uid.is_none()) || place_of(icon, windows).is_some()
}

/// Simgenin ekrandaki yeri; tepside değilse None. Simge GUID ile ya da pencere + numara ile tanınır. Taşma kapalıyken
/// Windows gizli simge için taşma düğmesinin yerini verir.
fn place_of(icon: &TrayIcon, windows: &[HWND]) -> Option<RECT> {
    let ask = |hwnd: HWND, id: u32, guid: GUID| {
        let which = NOTIFYICONIDENTIFIER { cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32, hWnd: hwnd, uID: id, guidItem: guid };
        unsafe { Shell_NotifyIconGetRect(&which) }.ok()
    };
    match (icon.guid, icon.uid) {
        (Some(guid), _) => ask(HWND::default(), 0, guid),
        (None, Some(id)) => windows.iter().find_map(|&hwnd| ask(hwnd, id, GUID::zeroed())),
        (None, None) => None,
    }
}

/// `a`'nın ortası `b`'nin içinde mi (saf, testli).
fn same_place(a: &RECT, b: &RECT) -> bool {
    let (x, y) = ((a.left + a.right) / 2, (a.top + a.bottom) / 2);
    a.right > a.left && a.bottom > a.top && (b.left..b.right).contains(&x) && (b.top..b.bottom).contains(&y)
}

/// Süreçlerin üst düzey ve yalnız ileti alan pencereleri, exe yoluna göre.
fn windows_by_path(running: &HashMap<u32, String>) -> HashMap<String, Vec<HWND>> {
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowThreadProcessId, HWND_MESSAGE};
    let mut out: HashMap<String, Vec<HWND>> = HashMap::new();
    for parent in [None, Some(HWND_MESSAGE)] {
        let mut last = None;
        // Sıra dolaşılırken değişebilir: üst sınır sonsuz döngüyü önler.
        for _ in 0..5000 {
            let Ok(hwnd) = (unsafe { FindWindowExW(parent, last, PCWSTR::null(), PCWSTR::null()) }) else { break };
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
            if let Some(path) = running.get(&pid) {
                out.entry(path.clone()).or_default().push(hwnd);
            }
            last = Some(hwnd);
        }
    }
    out
}

/// Yolun dosya adı, küçük harf.
fn file_name(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase()
}

/// Kayıttaki bütün simgeler (çalışmayanlar dahil).
pub fn all_registered() -> Vec<TrayIcon> {
    registered(|paths| vec![true; paths.len()])
}

/// Kayıttaki simgeler; `keep` bütün yolları bir kez görür ve hangilerinin okunacağını söyler.
fn registered(keep: impl FnOnce(&[String]) -> Vec<bool>) -> Vec<TrayIcon> {
    let mut ids = Vec::new();
    let mut paths = Vec::new();
    let mut root = HKEY::default();
    if unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(KAYIT),
            None,
            KEY_READ,
            &mut root,
        )
    } != ERROR_SUCCESS
    {
        return Vec::new();
    }
    let mut index = 0;
    loop {
        let mut buf = [0u16; 256];
        let mut len = buf.len() as u32;
        let status = unsafe {
            RegEnumKeyExW(
                root,
                index,
                Some(PWSTR(buf.as_mut_ptr())),
                &mut len,
                None,
                None,
                None,
                None,
            )
        };
        if status != ERROR_SUCCESS {
            break;
        }
        index += 1;
        let id = String::from_utf16_lossy(&buf[..len as usize]);
        let Some(raw) = reg_sz(root, &id, w!("ExecutablePath")) else {
            continue;
        };
        paths.push(expand_known_folder(&raw));
        ids.push(id);
    }
    let kept = keep(&paths);
    let out = ids
        .into_iter()
        .zip(paths)
        .zip(kept)
        .filter(|(_, kept)| *kept)
        .map(|((id, path), _)| TrayIcon {
            path,
            promoted: reg_dword(root, &id, w!("IsPromoted")).unwrap_or(0) != 0,
            tooltip: reg_sz(root, &id, w!("InitialTooltip")).unwrap_or_default(),
            uid: reg_dword(root, &id, w!("UID")),
            guid: reg_sz(root, &id, w!("IconGuid")).and_then(|g| parse_guid(&g)),
            png: reg_binary(root, &id, w!("IconSnapshot")).unwrap_or_default(),
            id,
        })
        .collect();
    unsafe {
        let _ = RegCloseKey(root);
    }
    out
}

fn reg_raw(root: HKEY, sub: &str, value: PCWSTR, flags: REG_ROUTINE_FLAGS) -> Option<Vec<u8>> {
    let sub = HSTRING::from(sub);
    let mut size = 0u32;
    if unsafe { RegGetValueW(root, &sub, value, flags, None, None, Some(&mut size)) }
        != ERROR_SUCCESS
    {
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    let status = unsafe {
        RegGetValueW(
            root,
            &sub,
            value,
            flags,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    (status == ERROR_SUCCESS).then(|| {
        buf.truncate(size as usize);
        buf
    })
}

fn reg_sz(root: HKEY, sub: &str, value: PCWSTR) -> Option<String> {
    let bytes = reg_raw(root, sub, value, RRF_RT_REG_SZ)?;
    let wide: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .take_while(|&c| c != 0)
        .collect();
    Some(String::from_utf16_lossy(&wide))
}

fn reg_dword(root: HKEY, sub: &str, value: PCWSTR) -> Option<u32> {
    let b = reg_raw(root, sub, value, RRF_RT_REG_DWORD)?;
    Some(u32::from_le_bytes(b.get(..4)?.try_into().ok()?))
}

fn reg_binary(root: HKEY, sub: &str, value: PCWSTR) -> Option<Vec<u8>> {
    reg_raw(root, sub, value, RRF_RT_REG_BINARY)
}

/// `{GUID}\kalan\yol` → bilinen klasörün gerçek yolu + kalan. GUID yoksa ya da açılamazsa olduğu gibi.
fn expand_known_folder(raw: &str) -> String {
    let Some(rest) = raw.strip_prefix('{') else {
        return raw.to_string();
    };
    let Some((guid, tail)) = rest.split_once('}') else {
        return raw.to_string();
    };
    let Some(id) = parse_guid(guid) else {
        return raw.to_string();
    };
    let Ok(p) = (unsafe { SHGetKnownFolderPath(&id, KF_FLAG_DEFAULT, None) }) else {
        return raw.to_string();
    };
    let base = unsafe { p.to_string() }.unwrap_or_default();
    unsafe { CoTaskMemFree(Some(p.0 as *const _)) };
    if base.is_empty() {
        raw.to_string()
    } else {
        format!("{base}{tail}")
    }
}

/// `{8-4-4-4-12}` biçimindeki GUID (süslü ayraç olmayabilir).
fn parse_guid(text: &str) -> Option<GUID> {
    let hex: String = text.trim().trim_start_matches('{').trim_end_matches('}').chars().filter(|c| *c != '-').collect();
    if hex.len() != 32 {
        return None;
    }
    u128::from_str_radix(&hex, 16).ok().map(GUID::from_u128)
}

fn exe_stem(path: &str) -> String {
    std::path::Path::new(path)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Adı `names` içinde olan her çalışan süreç için kimliği, exe adı ve tam yolu (küçük harf). Yönetici ya da sistem
/// hesabıyla çalışan bazı süreçlerin yolunu Windows vermez: None.
fn each_running(names: &HashSet<String>, mut found: impl FnMut(u32, &str, Option<String>)) {
    let Ok(snap) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return;
    };
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut ok = unsafe { Process32FirstW(snap, &mut entry) }.is_ok();
    while ok {
        let len = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(entry.szExeFile.len());
        let name = String::from_utf16_lossy(&entry.szExeFile[..len]).to_lowercase();
        if names.contains(&name) {
            found(entry.th32ProcessID, &name, process_path(entry.th32ProcessID).map(|p| p.to_lowercase()));
        }
        ok = unsafe { Process32NextW(snap, &mut entry) }.is_ok();
    }
    unsafe {
        let _ = CloseHandle(snap);
    }
}

fn process_path(pid: u32) -> Option<String> {
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
    }
    .is_ok();
    unsafe {
        let _ = CloseHandle(process);
    }
    ok.then(|| String::from_utf16_lossy(&buf[..len as usize]))
}

// ---------------------------------------------------------------- UI Automation

/// Gezgin'in tepsi düğmesi (UIA'dan okunan).
#[cfg(test)]
#[derive(Clone, Debug)]
pub struct TrayButton {
    /// UIA adı = simgenin şu anki ipucu (çok satırlı olabilir, başında görünmez yön işaretleri olabilir).
    pub name: String,
    /// Taşma penceresinde mi (değilse görev çubuğunda öne çıkarılmış).
    pub overflow: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    Left,
    Right,
}

/// UIA'dan tepsi düğmeleri. `open_overflow`: taşmadakileri de okumak için taşma penceresini aç (görünür biçimde;
/// okuduktan sonra yeniden kapatılır).
#[cfg(test)]
pub fn buttons(open_overflow: bool) -> Vec<TrayButton> {
    on_uia_thread(move |uia| unsafe { read_buttons(uia, open_overflow) }).unwrap_or_default()
}

/// Adı `name` içeren simgeye tık iletir (büyük/küçük harf ve noktalama önemsiz; önce görev çubuğu, sonra taşma).
/// Bulunamazsa `Err` ile neden döner.
#[cfg(test)]
pub fn click(name: &str, how: Click) -> Result<String, String> {
    let name = name.to_string();
    on_uia_thread(move |uia| unsafe { do_click(uia, &move |all| all.iter().position(|e| matches(&name_of(e), &name)), how, true) })
        .unwrap_or_else(|| Err("UIA zaman aşımı".into()))
}

/// Kayıt simgesine tık iletir: düğme ekrandaki yeriyle bulunur (adı uygulamanın o anki ipucudur, exe adıyla ilgisi
/// olmayabilir); yer eşleşmezse ada bakılır (`match_icon`). `overflow`: görev çubuğunda yoksa Windows'un taşma penceresi
/// açılabilir.
pub fn click_icon(icon: &TrayIcon, how: Click, overflow: bool) -> Result<String, String> {
    let icon = icon.clone();
    on_uia_thread(move |uia| {
        let running = pids_of(&icon.path).into_iter().map(|pid| (pid, icon.path.to_lowercase())).collect();
        let windows = windows_by_path(&running).remove(&icon.path.to_lowercase()).unwrap_or_default();
        let find = |all: &[IUIAutomationElement]| {
            // Taşma açılırken simgeler kayar: iki ölçüm arasında kaçarsa bir iki kez daha bakılır.
            for _ in 0..4 {
                let place = place_of(&icon, &windows)?;
                if let Some(at) = all.iter().position(|e| unsafe { e.CurrentBoundingRectangle() }.is_ok_and(|r| same_place(&r, &place))) {
                    return Some(at);
                }
                std::thread::sleep(Duration::from_millis(60));
            }
            None
        };
        let wanted = |all: &[IUIAutomationElement]| {
            if all.is_empty() {
                return None;
            }
            find(all).or_else(|| all.iter().position(|e| match_icon(&unsafe { name_of(e) }, &icon)))
        };
        unsafe { do_click(uia, &wanted, how, overflow) }
    })
        .unwrap_or_else(|| Err("UIA zaman aşımı".into()))
}

fn on_uia_thread<T: Send + 'static>(
    f: impl FnOnce(&IUIAutomation) -> T + Send + 'static,
) -> Option<T> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("zody-tepsi-uia".into())
        .spawn(move || unsafe {
            let com = CoInitializeEx(None, COINIT_MULTITHREADED);
            if let Ok(uia) =
                CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
            {
                let _ = tx.send(f(&uia));
            }
            if com.is_ok() {
                CoUninitialize();
            }
        })
        .ok()?;
    rx.recv_timeout(ZAMAN_ASIMI).ok()
}

/// Görev çubuğunun XAML adası (gizliyken de ağaç tam).
fn taskbar_bridge() -> Option<HWND> {
    unsafe {
        let tray = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()).ok()?;
        FindWindowExW(
            Some(tray),
            None,
            w!("Windows.UI.Composition.DesktopWindowContentBridge"),
            PCWSTR::null(),
        )
        .ok()
    }
}

/// Klavye odağı görev çubuğunda mı.
fn taskbar_in_front() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) }.is_ok_and(|tray| unsafe { GetForegroundWindow() } == tray)
}

/// Klavye odağı taşma penceresinde mi.
fn overflow_in_front() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    overflow_window().is_some_and(|h| unsafe { GetForegroundWindow() } == h)
}

/// Taşma penceresi (ilk açılışta yaratılır, sonra gizlenip durur).
fn overflow_window() -> Option<HWND> {
    unsafe { FindWindowW(w!("TopLevelWindowForOverflowXamlIsland"), PCWSTR::null()).ok() }
}

/// Kökün altındaki, otomasyon kimliği `id` olan öğeler (ağaç küçük; koşul yerine elle süzülür).
unsafe fn with_id(uia: &IUIAutomation, root: HWND, id: &str) -> Vec<IUIAutomationElement> {
    unsafe {
        let mut out = Vec::new();
        let Ok(el) = uia.ElementFromHandle(root) else {
            return out;
        };
        let Ok(cond) = uia.CreateTrueCondition() else {
            return out;
        };
        let Ok(all) = el.FindAll(TreeScope_Descendants, &cond) else {
            return out;
        };
        for i in 0..all.Length().unwrap_or(0) {
            if let Ok(e) = all.GetElement(i)
                && e.CurrentAutomationId().map(|s| s == id).unwrap_or(false)
            {
                out.push(e);
            }
        }
        out
    }
}

unsafe fn name_of(e: &IUIAutomationElement) -> String {
    unsafe { e.CurrentName().map(|s| s.to_string()).unwrap_or_default() }
}

/// Taşma düğmesi: görev çubuğundaki ilk `SystemTray.NormalButton` (`SystemTrayIcon` kimlikli). Adı yerele göre
/// değişir ("Gizli Simgeleri Göster"), bu yüzden sınıf + sıra ile bulunur. Taşma kapalı ayarlıysa yoktur.
unsafe fn chevron(uia: &IUIAutomation) -> Option<IUIAutomationElement> {
    unsafe {
        let bridge = taskbar_bridge()?;
        with_id(uia, bridge, "SystemTrayIcon")
            .into_iter()
            .find(|e| {
                e.CurrentClassName()
                    .map(|c| c == "SystemTray.NormalButton")
                    .unwrap_or(false)
            })
    }
}

fn overflow_visible() -> bool {
    overflow_window().is_some_and(|h| {
        unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(h) }.as_bool()
    })
}

/// Taşmayı açar ve öğeleri bekler. Zaten açıksa dokunmaz. Dönen bool: biz mi açtık.
unsafe fn open_overflow(uia: &IUIAutomation) -> Option<(Vec<IUIAutomationElement>, bool)> {
    unsafe {
        let opened = if overflow_visible() {
            false
        } else {
            invoke(&chevron(uia)?).ok()?;
            true
        };
        let start = Instant::now();
        while start.elapsed() < TASMA_BEKLE {
            if let Some(h) = overflow_window() {
                let items = with_id(uia, h, "NotifyItemIcon");
                if !items.is_empty() {
                    return Some((items, opened));
                }
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        None
    }
}

unsafe fn close_overflow(uia: &IUIAutomation) {
    unsafe {
        if overflow_visible()
            && let Some(c) = chevron(uia)
        {
            let _ = invoke(&c);
        }
    }
}

unsafe fn invoke(e: &IUIAutomationElement) -> windows::core::Result<()> {
    unsafe {
        e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)?
            .Invoke()
    }
}

#[cfg(test)]
unsafe fn read_buttons(uia: &IUIAutomation, with_overflow: bool) -> Vec<TrayButton> {
    unsafe {
        let mut out: Vec<TrayButton> = taskbar_bridge()
            .map(|b| with_id(uia, b, "NotifyItemIcon"))
            .unwrap_or_default()
            .iter()
            .map(|e| TrayButton {
                name: name_of(e),
                overflow: false,
            })
            .collect();
        if with_overflow && let Some((items, opened)) = open_overflow(uia) {
            out.extend(items.iter().map(|e| TrayButton {
                name: name_of(e),
                overflow: true,
            }));
            if opened {
                close_overflow(uia);
            }
        }
        out
    }
}

/// Eşleştirme için sadeleştir: harf/rakam/boşluk, küçük harf (ipuçlarında görünmez yön işaretleri var).
pub fn normalize(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect::<String>()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn matches(button_name: &str, wanted: &str) -> bool {
    let w = normalize(wanted);
    !w.is_empty() && normalize(button_name).contains(&w)
}

/// Kayıt simgesi bu UIA düğmesine mi ait: ipucu ya da exe adı (noktadan önceki kısım, ör. `WhatsApp.Root`) adda geçiyor.
/// Sistem simgeleri (Windows Güvenliği, Bluetooth → explorer/SecurityHealthSystray) bu yolla eşleşmez.
pub fn match_icon(button_name: &str, icon: &TrayIcon) -> bool {
    let stem = exe_stem(&icon.path);
    let head = stem.split('.').next().unwrap_or("");
    matches(button_name, &icon.label()) || matches(button_name, &stem) || matches(button_name, head)
}

/// Verilen düğmelerden aranan simgenin sırası.
type Wanted<'a> = &'a dyn Fn(&[IUIAutomationElement]) -> Option<usize>;

unsafe fn do_click(uia: &IUIAutomation, wanted: Wanted, how: Click, overflow: bool) -> Result<String, String> {
    unsafe {
        // 1) Görev çubuğunda öne çıkarılmış simge (çubuk gizli olsa da ağaçta).
        let mut on_bar = taskbar_bridge().map(|b| with_id(uia, b, "NotifyItemIcon")).unwrap_or_default();
        if let Some(at) = wanted(&on_bar) {
            let e = on_bar.swap_remove(at);
            let name = name_of(&e);
            return match how {
                Click::Left => invoke(&e)
                    .map(|_| format!("çubuk/sol: {name}"))
                    .map_err(|x| x.to_string()),
                // Gizli çubuk odak alamayabilir: o zaman Shift+F10 öndeki uygulamaya giderdi, gönderilmez.
                Click::Right => {
                    e.SetFocus().map_err(|x| format!("odak: {x}"))?;
                    std::thread::sleep(Duration::from_millis(120));
                    if !taskbar_in_front() {
                        return Err("görev çubuğu odak almadı".into());
                    }
                    send_shift_f10();
                    Ok(format!("çubuk/sağ: {name}"))
                }
            };
        }
        if !overflow {
            return Err("simge görev çubuğunda yok".into());
        }
        // 2) Taşma.
        let (mut items, opened) = open_overflow(uia).ok_or("taşma açılamadı ya da boş")?;
        let Some(e) = wanted(&items).map(|at| items.swap_remove(at)) else {
            if opened {
                close_overflow(uia);
            }
            return Err("simge Gezgin'de bulunamadı".into());
        };
        let name = name_of(&e);
        match how {
            // Sol tıkla taşma kendiliğinden kapanır.
            Click::Left => invoke(&e)
                .map(|_| format!("taşma/sol: {name}"))
                .map_err(|x| x.to_string()),
            // Taşma ön planda (Invoke ile açıldı); odak öğeye, sonra bağlam menüsü tuşu. Menü uygulamanındır,
            // taşma arkada kapanır.
            Click::Right => {
                std::thread::sleep(Duration::from_millis(150));
                let focused = e.SetFocus().is_ok();
                std::thread::sleep(Duration::from_millis(120));
                // Taşma odağı almadıysa Shift+F10 öndeki uygulamaya giderdi: gönderilmez.
                if !focused || !overflow_in_front() {
                    if opened {
                        close_overflow(uia);
                    }
                    return Err("taşma odak almadı".into());
                }
                send_shift_f10();
                // Menü kapanınca taşma açık kalmasın (biz açtıysak).
                if opened {
                    close_overflow_after_menu();
                }
                Ok(format!("taşma/sağ: {name}"))
            }
        }
    }
}

/// Sağ tık menüsü kapanınca taşma penceresini kapatır (arka planda, en çok bir dakika bekler). Menü klasik Win32
/// menüsüyse (`#32768`) görünüp kaybolması beklenir; hiç görünmediyse (kendi menüsünü çizen uygulama) odak taşmaya
/// dönünce kapatılır. Taşma kendiliğinden kapanmışsa (menüden öğe seçildi, başka yere tıklandı) bir şey yapmaz.
fn close_overflow_after_menu() {
    use windows::Win32::UI::WindowsAndMessaging::IsWindowVisible;
    let _ = std::thread::Builder::new().name("zody-tepsi-menu".into()).spawn(|| {
        let start = Instant::now();
        let mut seen = false;
        std::thread::sleep(Duration::from_millis(300));
        while start.elapsed() < Duration::from_secs(60) {
            if !overflow_visible() {
                return;
            }
            let menu = unsafe { FindWindowW(w!("#32768"), PCWSTR::null()) }
                .is_ok_and(|h| unsafe { IsWindowVisible(h) }.as_bool());
            seen |= menu;
            let focus_back = overflow_in_front();
            if !menu && (seen || (start.elapsed() > Duration::from_millis(1500) && focus_back)) {
                let _ = on_uia_thread(|uia| unsafe { close_overflow(uia) });
                return;
            }
            std::thread::sleep(Duration::from_millis(150));
        }
    });
}

/// Shift+F10: odaktaki tepsi öğesi uygulamaya `WM_CONTEXTMENU` gönderir.
fn send_shift_f10() {
    fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    dwFlags: if up {
                        KEYEVENTF_KEYUP
                    } else {
                        KEYBD_EVENT_FLAGS(0)
                    },
                    ..Default::default()
                },
            },
        }
    }
    let inputs = [
        key(VK_SHIFT, false),
        key(VK_F10, false),
        key(VK_F10, true),
        key(VK_SHIFT, true),
    ];
    unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
}

#[cfg(test)]
mod deneme {
    use super::*;

    #[test]
    fn panel_reuses_only_a_recent_list() {
        let at = Instant::now();
        let last = Some((at, TrayList { version: 7, items: Some(Vec::new()) }));
        assert_eq!(recent(&last, at + Duration::from_secs(4)).map(|l| (l.version, l.items.is_some())), Some((7, true)));
        assert!(recent(&last, at + LAST_FRESH).is_none());
        assert!(recent(&None, at).is_none());
    }

    #[test]
    fn png_imzasi() {
        assert!(png_data_url(b"GIF89a").is_none());
        assert!(
            png_data_url(b"\x89PNG\r\n\x1a\nxx")
                .unwrap()
                .starts_with("data:image/png;base64,")
        );
        assert_eq!(
            normalize("\u{200e} Görev Yöneticisi CPU 42%\nBellek"),
            "görev yöneticisi cpu 42 bellek"
        );
        assert!(matches(" Discord", "discord"));
    }

    #[test]
    fn magaza_uygulamasinin_konumu_gosterilmez() {
        assert!(has_folder(r"C:\Apps\Discord.exe"));
        assert!(!has_folder(r"C:\Program Files\WindowsApps\X_1.0\WhatsApp.Root.exe"));
        assert!(!has_folder(""));
    }

    #[test]
    fn dosya_adi_kucuk_harf() {
        assert_eq!(file_name(r"C:\Apps\Discord.EXE"), "discord.exe");
        assert_eq!(file_name("Tek.exe"), "tek.exe");
        assert_eq!(file_name(""), "");
    }

    fn icon(id: &str, path: &str, tip: &str, promoted: bool, png: &[u8]) -> TrayIcon {
        TrayIcon { id: id.into(), path: path.into(), promoted, tooltip: tip.into(), uid: None, guid: None, png: png.to_vec() }
    }

    #[test]
    fn tepside_olmayan_simge_listelenmez() {
        let two = || vec![icon("1", r"C:\A\a.exe", "", false, b""), icon("2", r"C:\A\nv.exe", "", false, b"")];
        let ids = |list: Vec<TrayIcon>| list.into_iter().map(|i| i.id).collect::<Vec<_>>();
        assert_eq!(ids(keep_shown(two(), vec![true, false], |_| false)), ["1"]);
        // Gezgin yanıt vermiyorsa simgeler kaybolmaz.
        assert_eq!(ids(keep_shown(two(), vec![false, false], |_| false)), ["1", "2"]);
        // Başlatılabilen uygulama görünür kalır, ama bir kez ve başka simgesi yoksa.
        let more = vec![
            icon("1", r"C:\A\a.exe", "", false, b""),
            icon("2", r"c:\a\A.exe", "", false, b"x"),
            icon("3", r"C:\A\b.exe", "", false, b""),
            icon("4", r"C:\A\b.exe", "", false, b"x"),
        ];
        assert_eq!(ids(keep_shown(more, vec![true, false, false, false], |_| true)), ["1", "3"]);
    }

    #[test]
    fn simgesi_olmayan_arac_yerine_uygulamalari() {
        let icons = [
            icon("1", r"C:\A\a.exe", "", false, b""),
            icon("2", r"C:\N\NvContainer\nvcontainer.exe", "", false, b""),
            icon("3", r"C:\W\NVDisplay.Container.exe", "", false, b""),
        ];
        assert_eq!(missing_tools(&icons, &[true, false, false]), [0]);
        // Biri tepsideyse onun simgesi yeter; NVIDIA çalışmıyorsa ya da tepsi okunamadıysa eklenmez.
        assert!(missing_tools(&icons, &[true, false, true]).is_empty());
        assert!(missing_tools(&icons[..1], &[true]).is_empty());
        assert!(missing_tools(&icons, &[false, false, false]).is_empty());
        // Listede olmayan uygulama kimliği kabul edilmez.
        assert!(find("app:Microsoft.Windows.Explorer").is_none());
    }

    #[test]
    #[ignore = "canlı: bu bilgisayarın tepsisini okur, hiçbir şeye basmaz"]
    fn cekmecede_ne_var() {
        let at = Instant::now();
        let items = tray_items(&list());
        println!("{} ms", at.elapsed().as_millis());
        for i in items {
            println!("{} | görünür={} | simge={} | {}", i.label, i.promoted, i.icon.is_some(), i.id);
        }
        let at = Instant::now();
        let _ = list();
        println!("ikinci: {} ms", at.elapsed().as_millis());
    }

    #[test]
    fn guid_ve_yer() {
        let id = GUID::from_u128(0xBA82E2DC_F405_47AD_B032_CF0FAA0E3933);
        assert_eq!(parse_guid("{BA82E2DC-F405-47AD-B032-CF0FAA0E3933}"), Some(id));
        assert_eq!(parse_guid("BA82E2DC-F405-47AD-B032-CF0FAA0E3933"), Some(id));
        assert_eq!(parse_guid("{BA82}"), None);
        // Windows'un verdiği yer ile düğmenin kutusu bir piksel kayık olabilir; yandaki simge karışmaz.
        let at = |left: i32| RECT { left, top: 955, right: left + 50, bottom: 1005 };
        assert!(same_place(&at(1498), &at(1497)));
        assert!(!same_place(&at(1548), &at(1497)));
        assert!(!same_place(&RECT::default(), &RECT::default()));
    }

    #[test]
    fn tepsi_listesi_tekrarsiz_ve_sirali() {
        let png = b"\x89PNG\r\n\x1a\nA";
        let icons = [
            icon("3", r"C:\Apps\Zeta.exe", "", false, png),
            icon("1", r"C:\Apps\Discord.exe", "Discord", true, png),
            // Aynı yol + aynı resim (eski UID kaydı): atılır.
            icon("2", r"c:\apps\discord.exe", "", true, png),
            // Aynı yol, başka resim: kalır.
            icon("4", r"C:\Apps\Discord.exe", "Discord ses", false, b"x"),
        ];
        let items = tray_items(&icons);
        let ids: Vec<&str> = items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, ["1", "4", "3"]);
        assert_eq!(items[2].label, "Zeta");
        assert!(items[0].icon.as_deref().unwrap().starts_with("data:image/png"));
        assert!(items[1].icon.is_none());
        // Parmak izi: aynı liste aynı, görünürlük değişince farklı.
        let again = tray_items(&icons);
        assert_eq!(fingerprint(&items), fingerprint(&again));
        let mut moved = again.clone();
        moved[1].promoted = true;
        assert_ne!(fingerprint(&items), fingerprint(&moved));
    }

    #[test]
    #[ignore = "canlı kayıt ve Gezgin; elle: TEPSI_TASMA=1 cargo test --lib tray -- --ignored --nocapture listele"]
    fn listele() {
        let start = Instant::now();
        let all = all_registered();
        let registry = start.elapsed();
        let icons = list();
        println!("kayıt okuma {registry:?}, liste {:?}", start.elapsed() - registry);
        println!("kayıt: {} simge, çalışan: {}", all.len(), icons.len());
        for i in &icons {
            println!(
                "  {:<28} görünür={:<5} png={:>5}B uid={:?} url={} yol={}",
                i.label(),
                i.promoted,
                i.png.len(),
                i.uid,
                i.icon_url().map(|u| u.len()).unwrap_or(0),
                i.path
            );
        }
        let open = std::env::var("TEPSI_TASMA").is_ok();
        let buttons = buttons(open);
        println!("UIA düğmeleri (taşma açıldı mı: {open}): {}", buttons.len());
        for b in &buttons {
            // Kayıtla eşleşme: ipucu ya da exe adı düğme adında geçiyor mu.
            let hit = icons.iter().find(|i| match_icon(&b.name, i));
            println!(
                "  [{}] {:?} → {}",
                if b.overflow { "taşma" } else { "çubuk" },
                b.name.lines().next().unwrap_or(""),
                hit.map(|i| exe_stem(&i.path)).unwrap_or_else(|| "-".into())
            );
        }
    }

    #[test]
    #[ignore = "gerçek tık iletir; elle: TEPSI_HEDEF=Discord [TEPSI_SAG=1] cargo test --lib tray -- --ignored --nocapture tikla"]
    fn tikla() {
        let Ok(target) = std::env::var("TEPSI_HEDEF") else {
            println!("TEPSI_HEDEF yok, atlandı");
            return;
        };
        let how = if std::env::var("TEPSI_SAG").is_ok() {
            Click::Right
        } else {
            Click::Left
        };
        println!("{target} {how:?}: {:?}", click(&target, how));
    }
}
