//! Dock (D1, md/gorev-cubugu-plani.md): Windows görev çubuğunun yerine ekranın altında kendi çubuğumuz.
//! Varsayılan **kapalı**; kapalıyken pencere, kanca, iş parçacığı ve bekçi süreç yoktur (Sert kural 3).
//!
//! - `explorer`: Windows çubuğunu güvenle gizle/geri getir (işaret dosyası + kanca + `TaskbarCreated`).
//! - `watchdog`: çökmede çubuğu geri getiren ikinci süreç (`Zodyvel.exe --watchdog <pid>`).
//! - `appbar`: dock penceresinin ekranda yer ayırması.
//! - `winwatch` + `tasks` (D2): açık uygulamalar (olayla, yoklama yok) ve sabitlerle birleşen düğme listesi.
//! - `icons` (D2): Mağaza/çalışan uygulama simgesi, .lnk hedefi.
//! - `jumplist`: atlama listesinin belgesiz kısmı (uygulama görevleri, sabitlenenler) sağ tık menüsü için.
//! - Görünüş Svelte'te (`src/dock/`), ayrı `dock` penceresi: Başlat, arama, sabitler + açık uygulamalar, saat.
//! - `menu`: dock'un kendi sağ tık menüsü (panel penceresinde, temayla çizilir).
//! - `hide` + `tuck` (D3): büyütülmüş ve tam ekran pencerede (ya da her zaman) alt kenara çekilme, oyunda kaybolma.
//! - `tray` + `badges` (D6): saatin yanında tepsi simgeleri ("^" taşma menüsü panelde) ve bildirim rozetleri.
//!
//! Sabitler ayrı bir liste değil: `settings.apps` (apps.rs), Sekmeler temasının Sabitler sekmesi ve üst çubuk
//! şeridiyle ortak. Dock yalnız kimlikle işlem ister; açılacak hedef her zaman ayardan okunur.
//!
//! Ayarlar kendi dosyasında (`dock.json`, ayar klasörü): ortak `settings.json` şemasına dokunulmaz.

pub mod appbar;
pub mod badges;
#[cfg(test)]
mod bar_test;
pub mod explorer;
pub mod guard;
pub mod hide;
pub mod icons;
pub mod jumplist;
pub mod marker;
pub mod menu;
pub mod panels;
pub mod power;
pub mod screens;
pub mod tasks;
pub mod tray;
pub mod tuck;
pub mod watchdog;
pub mod winwatch;
// Cila: Win+1…9, ekrana göre süzme, pencere önizleme kartı (`peek` pencereyi, `preview` DWM görüntüsünü yönetir).
mod hotkeys;
pub mod peek;
mod permon;
mod preview;

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Listener, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::settings::{self, BROWSER_ARGS};
use crate::win::{self, Hwnd};

pub const LABEL: &str = "dock";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct DockPrefs {
    /// Dock açık mı (varsayılan kapalı).
    pub enabled: bool,
    /// Önizleme kipi: Windows görev çubuğu gizlenmez, dock onun üstünde durur (deneme ve geliştirme için).
    pub keep_windows_bar: bool,
    /// Otomatik sakla (D3): hiç (varsayılan), büyütülmüş pencerede, her zaman. Tam ekranda her kipte kaybolur.
    pub auto_hide: hide::AutoHide,
    /// Ekranlar (D3b): yalnız ana ekran (varsayılan) ya da her ekran.
    pub screens: screens::Screens,
    /// Görünüm (D5): kapsül (varsayılan), üç ada ya da çubuk.
    pub style: DockStyle,
    /// Her ekranın dock'unda yalnız o ekrandaki pencereler (yalnız `screens = All` iken anlamlı; varsayılan kapalı).
    pub screen_windows: bool,
    /// Boy: büyük (76 px) ya da küçük (48 px, Windows çubuğu kadar).
    pub size: DockSize,
    /// Dock'taki widget karoları, soldan sağa (`TILE_IDS`); sığmayan çizilmez.
    pub widgets: Vec<String>,
    /// Karonun ayarı: ne gösterdiği, ne zaman göründüğü, tıklayınca ne yaptığı. Ayarlanmamış karoda kayıt yoktur.
    pub looks: BTreeMap<String, TileLook>,
    /// Eski kayıt (sürüm 1): dar çizilen karolar. `migrate` `looks`a taşır, yeniden yazılmaz.
    #[serde(skip_serializing)]
    pub narrow: Vec<String>,
    /// Kaydın sürümü (`migrate`); eski kayıtta yok, 0 sayılır.
    pub revision: u32,
}

impl Default for DockPrefs {
    fn default() -> Self {
        Self {
            enabled: false,
            keep_windows_bar: false,
            auto_hide: Default::default(),
            screens: Default::default(),
            style: Default::default(),
            screen_windows: false,
            size: DockSize::default(),
            widgets: ["music", "weather", "water", "system"].map(String::from).to_vec(),
            looks: BTreeMap::new(),
            narrow: Vec::new(),
            revision: 0,
        }
    }
}

/// `migrate`'in son sürümü.
const REVISION: u32 = 2;
/// Sürüm 1'in varsayılan listesi (o sürümdeki bütün karolar).
const FIRST_TILES: [&str; 6] = ["music", "weather", "water", "system", "todos", "timer"];

impl DockPrefs {
    /// Eski kayıtlar bir kez yenilenir. Sürüm 1: ilk dört widget'lık varsayılan liste hiç değiştirilmemişse altısına
    /// çıkar. Sürüm 2: "Dar" seçilen karolar en dar biçimine geçer. Kullanıcının kendi seçtiği listeye dokunulmaz,
    /// sonradan gelen widget'lar kendiliğinden eklenmez.
    fn migrate(mut self) -> Self {
        if self.revision < 1 && self.widgets == Self::default().widgets {
            self.widgets = FIRST_TILES.map(String::from).to_vec();
        }
        if self.revision < 2 {
            for id in std::mem::take(&mut self.narrow) {
                let look = TileLook { form: "mini".into(), need: false, act: id == "water" };
                self.looks.entry(id).or_insert(look);
            }
        }
        self.narrow.clear();
        self.revision = REVISION;
        self
    }

    /// Bilinmeyen ve yinelenen karolar atılır (elle değiştirilmiş dosya, eski sürüm).
    fn clean(mut self) -> Self {
        for list in [&mut self.widgets, &mut self.narrow] {
            let mut seen: Vec<String> = Vec::new();
            list.retain(|id| {
                let keep = TILE_IDS.contains(&id.as_str()) && !seen.contains(id);
                if keep {
                    seen.push(id.clone());
                }
                keep
            });
        }
        self.looks.retain(|id, look| TILE_IDS.contains(&id.as_str()) && TILE_FORMS.contains(&look.form.as_str()));
        self
    }
}

/// Bir karonun ayarı (src/dock/tiles.ts `TileLook`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TileLook {
    /// Ne gösterdiği (`TILE_FORMS`; karoya uymayanı arayüz ilk biçim sayar).
    pub form: String,
    /// Yalnız gerekince görünür (ör. müzik çalarken).
    pub need: bool,
    /// Tıklayınca ada açılmaz, karo kendi işini yapar (ör. oynat/duraklat).
    pub act: bool,
}

/// Dock'a konabilen widget'lar (src/dock/tiles.ts ile aynı).
pub const TILE_IDS: [&str; 9] = ["ai", "music", "weather", "water", "system", "todos", "timer", "github", "calendar"];
/// Bütün karoların biçim adları (tiles.ts `TILES`).
const TILE_FORMS: [&str; 16] = [
    "durum", "limit", "mini", "ad", "dugme", "simdi", "saat", "sayi", "bardak", "halka", "cubuk", "grafik", "sira", "sure", "ozet", "",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DockSize {
    #[default]
    Large,
    Compact,
}

/// Widget verisi isteyen açık dock pencereleri (`widgets::fanout`): en az bir karo seçiliyken.
pub fn tile_labels(app: &AppHandle) -> Vec<String> {
    let prefs = current_prefs(app);
    if prefs.enabled && !prefs.widgets.is_empty() { dock_labels(app) } else { Vec::new() }
}

pub fn is_dock(label: &str) -> bool {
    screens::is_dock_label(label, LABEL)
}

/// Ekrana göre süzme etkin mi (saf, testli): ayar açık ve dock her ekranda.
pub fn per_screen(prefs: &DockPrefs) -> bool {
    prefs.enabled && prefs.screen_windows && prefs.screens == screens::Screens::All
}

/// Win+1…9 çalışsın mı (saf, testli): dock açık ve Windows çubuğu gizliyken. Windows çubuğu kipinde (dock kapalı ya
/// da önizleme kipi) kanca hiç kurulmaz; tuşlar Windows'ta kalır.
pub fn wants_keys(prefs: &DockPrefs) -> bool {
    prefs.enabled && !prefs.keep_windows_bar
}

/// Ayarlar › Dock › Görünüm (D5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DockStyle {
    /// Yüzen koyu kapsül. Masaüstünde hep görünür; ekranda büyütülmüş ya da tam ekran uygulama varken alta
    /// gizlenir, fare ekranın altına inince çıkar ("Her zaman" seçilmişse her zaman gizlenir).
    #[default]
    Pill,
    /// Kapsül gibi yüzer ve saklanır, ama üç ayrı parça: solda Başlat, ortada uygulamalar, sağda widget'lar ve saat.
    Islands,
    /// Windows görev çubuğu gibi soldan sağa düz koyu bant; hep görünür, uygulamalar üstünde biter.
    Bar,
}

/// Görünüme göre saklanma kipi (saf, testli).
pub fn mode_of(prefs: &DockPrefs) -> hide::AutoHide {
    if prefs.keep_windows_bar {
        return hide::AutoHide::Off;
    }
    match prefs.style {
        DockStyle::Bar => hide::AutoHide::Off,
        DockStyle::Pill | DockStyle::Islands if prefs.auto_hide == hide::AutoHide::Always => hide::AutoHide::Always,
        DockStyle::Pill | DockStyle::Islands => hide::AutoHide::Maximized,
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DockState {
    pub prefs: DockPrefs,
    /// Windows görev çubuğu şu an bizim tarafımızdan gizli mi.
    pub taskbar_hidden: bool,
    /// Son hata (ör. işaret dosyası yazılamadı); Ayarlar'da gösterilir.
    pub error: Option<String>,
}

#[derive(Default)]
struct Runtime {
    prefs: DockPrefs,
    hider: Option<explorer::Hider>,
    /// Açık uygulama izleyicisi (yalnız dock açıkken).
    watcher: Option<winwatch::Watcher>,
    /// Win+1…9 kancası (yalnız `wants_keys` iken).
    keys: Option<hotkeys::Hotkeys>,
    error: Option<String>,
}

#[derive(Default)]
pub struct Dock(Mutex<Runtime>);

fn prefs_path(app: &AppHandle) -> Option<PathBuf> {
    settings::data_dir(app).map(|d| d.join("dock.json"))
}

fn load(app: &AppHandle) -> DockPrefs {
    prefs_path(app)
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|bytes| serde_json::from_slice::<DockPrefs>(&bytes).ok())
        .unwrap_or_default()
        .clean()
        .migrate()
}

fn save(app: &AppHandle, prefs: &DockPrefs) -> Result<(), String> {
    let path = prefs_path(app).ok_or("Ayar klasörü yok.")?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(prefs).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

/// Açılışta (`settings::init`'ten sonra). Önceki oturumun gizli bıraktığı çubuk her durumda önce geri getirilir.
pub fn init(app: &AppHandle) {
    app.manage(Dock::default());
    let _ = APP.set(app.clone());
    explorer::recover();
    explorer::force_show();
    // Sabitler değişince (ada, Ayarlar, Sekmeler teması) dock yeniden sayar; izleyici kapalıysa bir şey yapmaz.
    app.listen("settings://changed", |_| winwatch::poke());
    // Düğme listesi ana dock'a gider; diğer ekranların dock'larına aynı liste kopyalanır (D3b).
    let relay = app.clone();
    app.listen_any("dock://tasks", move |event| relay_tasks(&relay, event.payload()));
    let prefs = load(app);
    if prefs.enabled {
        apply(app, prefs);
    } else if let Ok(mut rt) = app.state::<Dock>().0.lock() {
        rt.prefs = prefs;
    }
}

fn state_of(rt: &Runtime) -> DockState {
    DockState { prefs: rt.prefs.clone(), taskbar_hidden: rt.hider.is_some(), error: rt.error.clone() }
}

/// Windows çubuğunu geri getirir ve bekçiyi kapatır (çubuk gizli değilse bir şey yapmaz).
fn release_taskbar(rt: &mut Runtime) {
    guard::stop();
    if let Some(hider) = rt.hider.take() {
        hider.stop();
    }
    // Çubuk daha gelmediyse bekçi kalır; arka plandaki deneme bitince kapanır.
    if marker::read().is_none() {
        watchdog::stop();
    }
}

/// İstenen duruma getirir: pencereler, Windows çubuğu, bekçi. Pencereler `Dock` kilidi bırakıldıktan sonra
/// kurulur/kapanır (kapatma ana iş parçacığını bekler, ana iş parçacığı da `dock_get` ile bu kilidi isteyebilir).
fn apply(app: &AppHandle, prefs: DockPrefs) {
    appbar::set_size(prefs.size == DockSize::Large, prefs.style != DockStyle::Bar);
    let dock = app.state::<Dock>();
    let mut rt = dock.0.lock().unwrap_or_else(|p| p.into_inner());
    rt.prefs = prefs.clone();
    rt.error = None;
    let hide = prefs.enabled && !prefs.keep_windows_bar;
    // İkinci ekran çubukları yalnız dock her ekrandayken gizlenir (Hider başlamadan önce bilinsin).
    explorer::set_secondary(hide && prefs.screens == screens::Screens::All);
    if !hide {
        release_taskbar(&mut rt);
    } else if rt.hider.is_none() {
        // Bekçi gizlemeden önce ve hazır olduğu doğrulanarak: bekçi yoksa çubuk gizlenmez.
        match watchdog::ensure().and_then(|()| explorer::Hider::start()) {
            Ok(hider) => {
                rt.hider = Some(hider);
                // Canlılık yoklaması yalnız çubuk gizliyken (D6).
                guard::start(app);
            }
            Err(error) => {
                rt.error = Some(error);
                release_taskbar(&mut rt);
            }
        }
    }
    // Önizleme kipinde Windows çubuğu altta durduğu için kenara çekilme yok; tam ekranda kaybolma sürer.
    let mode = mode_of(&prefs);
    if prefs.enabled {
        if rt.watcher.is_none() {
            // Saklanma izleyiciden önce: izleyicinin ilk değerlendirmesi onu bulsun.
            tuck::start(app, mode);
            rt.watcher = winwatch::Watcher::start(app.clone());
            badges::start(app);
            // Açılışta, ayardan açılınca ve kurtarmadan sonra yeniden açılınca.
            prewarm(app);
        } else {
            tuck::set_mode(mode);
        }
    } else {
        if let Some(watcher) = rt.watcher.take() {
            watcher.stop();
        }
        tuck::stop();
        badges::stop();
    }
    if !wants_keys(&prefs) {
        if let Some(keys) = rt.keys.take() {
            keys.stop();
        }
    } else if rt.keys.is_none() {
        rt.keys = start_keys(app);
    }
    let state = state_of(&rt);
    drop(rt);
    if !prefs.enabled {
        // Düzenlerken kapatıldı ya da kurtarma kapattı: Esc'i bekleyen iş parçacığı ve "meşgul" durumu kalmasın.
        edit(app, false);
    }
    if prefs.enabled {
        sync_windows(app, prefs.screens);
    } else {
        close_window(app);
    }
    winwatch::set_screens(screen_targets(&prefs));
    let _ = app.emit("dock://state", state);
}

/// Süzülmüş kipte her dock penceresi ve ekranı; kip kapalıysa `None` (herkese aynı liste).
fn screen_targets(prefs: &DockPrefs) -> Option<Vec<winwatch::Screen>> {
    per_screen(prefs).then(|| {
        screens::wanted(&win::monitors(), prefs.screens, LABEL)
            .into_iter()
            .map(|(label, monitor)| winwatch::Screen { primary: label == LABEL, label, monitor: monitor.id })
            .collect()
    })
}

/// Win+1…9: kanca iş parçacığı basışları kanala yazar, ayrı bir iş parçacığı dock tıklamasıyla aynı işi yapar (kanca
/// geri çağrısı hızlı dönmeli). Kanca durunca gönderen düşer, işçi de kendiliğinden biter.
fn start_keys(app: &AppHandle) -> Option<hotkeys::Hotkeys> {
    let (tx, rx) = std::sync::mpsc::channel::<hotkeys::Press>();
    let keys = hotkeys::Hotkeys::start(tx)?;
    hotkeys::set_active(true);
    if crate::debuglog::enabled() {
        eprintln!("dock kısayolları: {:?}", keys.via());
    }
    let app = app.clone();
    std::thread::Builder::new()
        .name("zodyvel-dock-keys-act".into())
        .spawn(move || {
            while let Ok(press) = rx.recv() {
                on_press(&app, press);
            }
        })
        .ok()?;
    Some(keys)
}

fn on_press(app: &AppHandle, press: hotkeys::Press) {
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    let foreground = unsafe { GetForegroundWindow() }.0 as u64;
    let items = winwatch::items_near(foreground);
    if let Some(act) = hotkeys::act(&items, press, Some(foreground)) {
        let _ = perform(app, &act.key, act.click);
        winwatch::poke();
    }
}

/// Pencere işleri tek tek (ayar değişikliği ile ekran değişikliği aynı anda gelebilir).
static SYNC: Mutex<()> = Mutex::new(());
static APP: OnceLock<AppHandle> = OnceLock::new();
/// Ekran değişikliği işi sırada (her dock penceresi aynı mesajı alır; iş bir kez yapılır).
static DISPLAY_PENDING: AtomicBool = AtomicBool::new(false);

/// Açık dock pencerelerinin etiketleri (ana + ikincil; panel hariç).
fn dock_labels(app: &AppHandle) -> Vec<String> {
    app.webview_windows().into_keys().filter(|label| screens::is_dock_label(label, LABEL)).collect()
}

/// Dock pencerelerini ekranlara göre kurar: istenmeyeni kapatır, olanı yeni ekran ölçüsüne oturtur, eksiği açar.
/// Kapatma ana iş parçacığını beklediği için ana iş parçacığından yalnız açılışta (hiç pencere yokken) çağrılır.
fn sync_windows(app: &AppHandle, which: screens::Screens) {
    let _guard = SYNC.lock().unwrap_or_else(|p| p.into_inner());
    let wanted = screens::wanted(&win::monitors(), which, LABEL);
    for label in dock_labels(app) {
        if !wanted.iter().any(|(l, _)| *l == label) {
            close_one(app, &label);
        }
    }
    for (label, monitor) in wanted {
        match app.get_webview_window(&label) {
            Some(window) => {
                if let Ok(raw) = window.hwnd() {
                    let hwnd = Hwnd::new(raw);
                    let (rect, scale) = (monitor.rect, monitor.scale);
                    let _ = app.run_on_main_thread(move || appbar::update(hwnd, rect, scale));
                }
            }
            None => open_one(app, &label, &monitor),
        }
    }
    winwatch::poke_hide();
}

/// Bir ekranın dock penceresi.
fn open_one(app: &AppHandle, label: &str, monitor: &crate::display::Monitor) {
    let built = WebviewWindowBuilder::new(app, label, WebviewUrl::App("dock.html".into()))
        .title("Zodyvel Dock")
        .inner_size(800.0, appbar::dock_h())
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .focused(false)
        .visible(false)
        .additional_browser_args(BROWSER_ARGS)
        .build();
    let window = match built {
        Ok(window) => window,
        Err(error) => {
            eprintln!("Dock penceresi açılamadı: {error}");
            return;
        }
    };
    // Dock'a dosya ya da program bırakınca sabitlenir (geçersiz olan sessizce atlanır, sınır 12).
    let drops = app.clone();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) = event {
            for path in paths {
                let _ = crate::apps::add(&drops, path.to_string_lossy().into_owned(), String::new());
            }
        }
    });
    let Ok(raw) = window.hwnd() else { return };
    let hwnd = Hwnd::new(raw);
    let (label, rect, scale) = (label.to_owned(), monitor.rect, monitor.scale);
    // App bar kaydı ve alt sınıf pencerenin iş parçacığında olmalı.
    let _ = app.run_on_main_thread(move || {
        win::make_tool_window(hwnd);
        crate::backdrop::frameless(hwnd);
        appbar::register(hwnd, &label, rect, scale, tuck::reserving());
        win::show_without_focus(hwnd);
        // Yer belli oldu: saklanma ilk kez değerlendirilsin (ör. dock açılırken büyütülmüş pencere varsa).
        winwatch::poke_hide();
    });
}

/// Bir dock penceresini kapatır: yer önce Windows'a iade edilir (ana iş parçacığında), sonra pencere kapanır.
/// Ana iş parçacığından çağrılmamalı (onu bekler).
fn close_one(app: &AppHandle, label: &str) {
    let Some(window) = app.get_webview_window(label) else { return };
    if let Ok(raw) = window.hwnd() {
        let hwnd = Hwnd::new(raw);
        let (done, wait) = std::sync::mpsc::channel();
        let ran = app.run_on_main_thread(move || {
            appbar::unregister(hwnd);
            let _ = done.send(());
        });
        if ran.is_ok() {
            let _ = wait.recv_timeout(std::time::Duration::from_secs(2));
        }
    }
    let _ = window.destroy();
}

/// Bütün dock pencereleri ve panel. Ana iş parçacığından çağrılmamalı (onu bekler).
fn close_window(app: &AppHandle) {
    let _guard = SYNC.lock().unwrap_or_else(|p| p.into_inner());
    for label in dock_labels(app) {
        close_one(app, &label);
    }
    dock_flyout_hide(app.clone());
    if let Some(flyout) = app.get_webview_window(FLYOUT) {
        FLYOUT_HWND.store(0, Ordering::Release);
        let _ = flyout.destroy();
    }
    peek::destroy(app);
}

/// Ekran takıldı/çıkarıldı, çözünürlük, ölçek ya da ana ekran değişti (`appbar` alt sınıf yordamından, ana iş
/// parçacığında). Windows'un ekranları yerleştirmesi bitsin diye kısa bir beklemeden sonra, arka planda bir kez:
/// dock'lar ekranlara yeniden dağıtılır, yeni ekranın Windows çubuğu gerekiyorsa gizlenir.
pub(crate) fn display_changed() {
    if DISPLAY_PENDING.swap(true, Ordering::SeqCst) {
        return;
    }
    let Some(app) = APP.get().cloned() else {
        DISPLAY_PENDING.store(false, Ordering::SeqCst);
        return;
    };
    let spawned = std::thread::Builder::new().name("zodyvel-dock-screens".into()).spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(400));
        DISPLAY_PENDING.store(false, Ordering::SeqCst);
        let prefs = current_prefs(&app);
        if prefs.enabled {
            sync_windows(&app, prefs.screens);
            // Ekran kimlikleri ve etiketler değişmiş olabilir.
            winwatch::set_screens(screen_targets(&prefs));
        }
        explorer::sweep_secondary();
    });
    if spawned.is_err() {
        DISPLAY_PENDING.store(false, Ordering::SeqCst);
    }
}

/// Ana dock'a giden düğme listesini diğer ekranların dock'larına kopyalar (`dock://tasks-all`).
fn relay_tasks(app: &AppHandle, payload: &str) {
    // Ekrana göre süzülürken her dock kendi listesini winwatch'tan alır.
    if winwatch::filtered() {
        return;
    }
    let labels: Vec<String> = dock_labels(app).into_iter().filter(|l| l != LABEL).collect();
    if labels.is_empty() {
        return;
    }
    let Ok(value) = serde_json::from_str::<serde_json::Value>(payload) else { return };
    for label in labels {
        let _ = app.emit_to(label.as_str(), "dock://tasks-all", value.clone());
    }
}

/// Komutu çağıran dock penceresi.
fn caller(window: &WebviewWindow) -> Option<Hwnd> {
    window.hwnd().ok().map(Hwnd::new)
}

/// Düzenli kapanış (`main.rs::shutdown`): çubuk geri gelir, yer iade edilir. Windows kapanıyorsa çubuğa dokunulmaz
/// (yanıp sönmesin); işaret kalır, sonraki açılış geri getirir.
pub fn shutdown(app: &AppHandle) {
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SHUTTINGDOWN};
    let Some(dock) = app.try_state::<Dock>() else { return };
    chosen();
    let mut rt = dock.0.lock().unwrap_or_else(|p| p.into_inner());
    let shutting_down = unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) } != 0;
    guard::stop();
    if let Some(hider) = rt.hider.take() {
        if shutting_down { hider.abandon() } else { hider.stop() }
    }
    // Bekçi kendiliğinden çıkar: işaret yoksa bir şey yapmaz, çubuk daha gelmediyse denemeyi sürdürür.
    if let Some(keys) = rt.keys.take() {
        keys.stop();
    }
    if let Some(watcher) = rt.watcher.take() {
        watcher.stop();
    }
    tuck::stop();
    badges::stop();
    drop(rt);
    // Pencere ana iş parçacığında kapanıyor olabilir; app bar kaydı süreç bitince Windows'ça da silinir.
    appbar::unregister_all();
}

/// Güncelleme kurulmadan hemen önce: kurulum uygulamayı düzenli kapanış olmadan bitirir, çubuk önce geri gelir.
pub fn before_update(app: &AppHandle) {
    let Some(dock) = app.try_state::<Dock>() else { return };
    chosen();
    release_taskbar(&mut dock.0.lock().unwrap_or_else(|p| p.into_inner()));
}

/// Kurulum başlatılamadı: dock açıksa çubuk yeniden gizlenir. Komut ana iş parçacığında olduğu için ayrı iş parçacığında.
pub fn update_failed(app: &AppHandle) {
    let app = app.clone();
    let _ = std::thread::Builder::new().name("zodyvel-dock-resume".into()).spawn(move || {
        let prefs = current_prefs(&app);
        if prefs.enabled {
            apply(&app, prefs);
        }
    });
}

/// Tepsi menüsü: "Windows görev çubuğunu geri getir". Dock'u da kapatır (kaçış yolu: her durumda çalışır).
/// Menü olayı ana iş parçacığında gelir; pencere kapatma ana iş parçacığını beklediği için iş ayrı iş parçacığında yapılır.
pub fn restore_now(app: &AppHandle) {
    chosen();
    let app = app.clone();
    let _ = std::thread::Builder::new().name("zodyvel-dock-restore".into()).spawn(move || {
        let prefs = DockPrefs { enabled: false, ..current_prefs(&app) };
        let _ = save(&app, &prefs);
        apply(&app, prefs);
        // Durum ne olursa olsun işaret kaldıysa çubuk gösterilir.
        explorer::recover();
        explorer::force_show();
    });
}

/// Kullanıcının dock kararları (Ayarlar, tepsi, güncelleme, çıkış) sayılır: araya biri girdiyse bekleyen yeniden
/// açma vazgeçer.
static CHOICE: AtomicU64 = AtomicU64::new(0);

fn chosen() {
    CHOICE.fetch_add(1, Ordering::SeqCst);
}

/// Bekçi (`guard.rs`) dock'u donmuş buldu ya da çubuk dışarıdan geri getirildi: çubuk zaten görünür. Dock kapanır
/// (ayar dosyası değişmez), sebep Ayarlar'da görünür. `retry` varsa o kadar sonra kendiliğinden yeniden açılır.
/// Kendi iş parçacığında çalışır (bekler).
pub(crate) fn rescued(app: &AppHandle, why: String, retry: Option<std::time::Duration>) {
    let choice = CHOICE.load(Ordering::SeqCst);
    let before = current_prefs(app);
    apply(app, DockPrefs { enabled: false, ..before.clone() });
    explorer::recover();
    explorer::force_show();
    let state = {
        let dock = app.state::<Dock>();
        let mut rt = dock.0.lock().unwrap_or_else(|p| p.into_inner());
        rt.error = Some(why);
        state_of(&rt)
    };
    let _ = app.emit("dock://state", state);
    let Some(wait) = retry.filter(|_| before.enabled) else { return };
    loop {
        std::thread::sleep(wait);
        if CHOICE.load(Ordering::SeqCst) != choice || explorer::shutting_down() {
            return;
        }
        // Uygulama hâlâ kilitliyken çubuk yeniden gizlenmez; bir tur daha beklenir.
        if main_thread_alive(app) {
            break;
        }
    }
    if CHOICE.load(Ordering::SeqCst) == choice {
        apply(app, before);
    }
}

/// Ana iş parçacığı iki saniye içinde iş alıyor mu. Ana iş parçacığından çağrılmamalı (onu bekler).
fn main_thread_alive(app: &AppHandle) -> bool {
    let (done, wait) = std::sync::mpsc::channel();
    let ran = app.run_on_main_thread(move || {
        let _ = done.send(());
    });
    ran.is_ok() && wait.recv_timeout(std::time::Duration::from_secs(2)).is_ok()
}

fn current_prefs(app: &AppHandle) -> DockPrefs {
    app.try_state::<Dock>().map(|d| d.0.lock().unwrap_or_else(|p| p.into_inner()).prefs.clone()).unwrap_or_default()
}

#[tauri::command]
pub fn dock_get(dock: State<'_, Dock>) -> DockState {
    state_of(&dock.0.lock().unwrap_or_else(|p| p.into_inner()))
}

/// Ayarlar › Dock. Async: pencere kurmak ana iş parçacığını tutmasın (settings.rs::open_settings notu).
#[tauri::command]
pub async fn dock_set(app: AppHandle, prefs: DockPrefs) -> Result<DockState, String> {
    tauri::async_runtime::spawn_blocking(move || {
        chosen();
        let prefs = DockPrefs { revision: REVISION, ..prefs.clean() };
        save(&app, &prefs)?;
        apply(&app, prefs);
        let dock = app.state::<Dock>();
        let state = state_of(&dock.0.lock().unwrap_or_else(|p| p.into_inner()));
        Ok(state)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Dock karoları düzenleniyor (`widgets::widgets_edit`): dock dışarıda kalır, karolar taşınır, ayarlanır, kaldırılır.
static EDIT: AtomicBool = AtomicBool::new(false);

pub fn editing() -> bool {
    EDIT.load(Ordering::Acquire)
}

/// Düzenlemeyi açar/kapatır. Dock kapalıyken açılmaz. Esc de bitirir.
pub fn edit(app: &AppHandle, on: bool) {
    let prefs = current_prefs(app);
    let on = on && prefs.enabled;
    if EDIT.swap(on, Ordering::AcqRel) == on {
        return;
    }
    let _ = app.emit("dock://edit", on);
    if !on {
        if fly(|f| f.open && f.kind == "tiles") {
            dock_flyout_hide(app.clone());
        }
        winwatch::poke_hide();
        return;
    }
    // Çekilmiş dock çıkar ve `tuck::busy` bitene kadar içeri almaz.
    winwatch::post_reveal();
    let app = app.clone();
    let _ = std::thread::Builder::new().name("zodyvel-dock-edit".into()).spawn(move || {
        while editing() {
            std::thread::sleep(std::time::Duration::from_millis(50));
            if crate::win::escape_down() {
                edit(&app, false);
            }
        }
    });
}

/// Ayarlar › Dock › Düzenle: ana ekranın dock'u ayar panelini açar.
pub fn adjust(app: &AppHandle) {
    let _ = app.emit_to(LABEL, "dock://adjust", ());
}

pub use appbar::top_on;

/// Dock pencerelerini en üst sıranın önüne alır (masaüstü düzenleme yüzeyinin üstünde kalsınlar).
pub fn raise() {
    for (dock, ..) in appbar::bars() {
        win::raise_topmost(dock);
    }
}

#[tauri::command]
pub fn dock_editing() -> bool {
    editing()
}

/// Karoların sırası ve ayarları (dock'un düzenleme kipi ve karo paneli). Ayarın geri kalanına dokunmaz.
#[tauri::command]
pub async fn dock_tiles(app: AppHandle, widgets: Vec<String>, looks: BTreeMap<String, TileLook>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        chosen();
        let prefs = DockPrefs { widgets, looks, ..current_prefs(&app) }.clean();
        save(&app, &prefs)?;
        apply(&app, prefs);
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Fare çekilmiş dock'un şeridine dayandı (arayüz kısa bir bekleyişten sonra çağırır): dock çıkar.
#[tauri::command]
pub fn dock_reveal(window: WebviewWindow) {
    if let Some(dock) = caller(&window) {
        tuck::request_reveal(dock);
    }
}

/// Arayüz ilk açılışta kendi dock'unun şeklini sorar (sonraki değişiklikler `dock://shape` ile gelir).
#[tauri::command]
pub fn dock_shape(window: WebviewWindow) -> hide::Shape {
    caller(&window).map(tuck::shape_of).unwrap_or_default()
}

/// Dock'taki Başlat düğmesi (D6): Windows'un kendi Başlat menüsünü açar ya da kapatır. Windows tuşuna basılmış
/// gibi (`SendInput`, enjekte edilmiş tuş; Win+1…9 kancası enjekte tuşlara dokunmaz). Windows çubuğu gizliyken de
/// Başlat açılır. Menü düğmeye basan farenin inişiyle zaten kapandıysa yeniden açılmaz (`hide::start_press`).
#[tauri::command]
pub fn dock_start_menu() {
    if !hide::start_press(tuck::panel_open(), tuck::panel_closed_within(std::time::Duration::from_millis(450))) {
        return;
    }
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_LWIN,
    };
    let key = |flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_LWIN, dwFlags: flags, ..Default::default() } },
    };
    let inputs = [key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)];
    unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
}

#[derive(Clone, Serialize)]
struct ShortcutMsg {
    action: &'static str,
    id: Option<String>,
}

/// Dock'taki arama düğmesi: F6 arama çubuğuyla aynı yol (Özellikler › Arama çubuğu kapalıysa ada yok sayar).
#[tauri::command]
pub fn dock_search(app: AppHandle) {
    if let Some(shared) = app.try_state::<crate::island::Shared>() {
        crate::island::prewarm(&app, &shared);
    }
    let _ = app.emit_to(crate::island::LABEL, "island://shortcut", ShortcutMsg { action: "search", id: None });
}

// --- D2: sabitler + açık uygulamalar -------------------------------------------------------------------

/// Dock düğmeleri (sabitler + açık uygulamalar). Sonraki değişiklikler `dock://tasks` olayıyla gelir.
#[tauri::command]
pub fn dock_tasks(window: WebviewWindow) -> Vec<tasks::Item> {
    winwatch::poke();
    winwatch::items_at(window.label())
}

fn pin_id(key: &str) -> Option<&str> {
    key.strip_prefix("pin:")
}

/// Açık uygulamanın exe yolu ve AUMID'si: pencerenin kendi AUMID'si, yoksa paketli sürecin kimliği (yeni WhatsApp
/// gibi Mağaza uygulamaları penceresine yazmaz).
fn window_source(key: &str) -> Option<(String, Option<String>)> {
    let (exe, aumid) = winwatch::source(key)?;
    let aumid = aumid.or_else(|| {
        let packaged = exe.is_empty() || exe.to_lowercase().contains("\\windowsapps\\");
        let first = winwatch::item(key).and_then(|i| i.windows.first().copied());
        first.filter(|_| packaged).and_then(icons::package_aumid)
    });
    Some((exe, aumid))
}

/// Sabitlenmemiş açık uygulamanın açılabilir hedefi (kendi listemizden, arayüzden yol alınmaz). Masaüstü
/// uygulamasında exe yolu; Mağaza uygulamasında (exe çerçeve süreci ya da WindowsApps altında) AUMID.
fn loose_target(key: &str) -> Option<String> {
    let (exe, aumid) = window_source(key)?;
    let lower = exe.to_lowercase();
    let packaged = exe.is_empty() || lower.ends_with("\\applicationframehost.exe") || lower.contains("\\windowsapps\\");
    let store = aumid.map(|id| format!("shell:AppsFolder\\{id}")).filter(|t| crate::apps::store_aumid(t).is_some());
    match store {
        Some(target) if packaged => Some(target),
        _ if !exe.is_empty() => Some(exe),
        other => other,
    }
}

fn launch(app: &AppHandle, key: &str) -> Result<(), String> {
    if let Some(id) = pin_id(key) {
        return crate::apps::apps_launch(app.clone(), id.to_owned());
    }
    let target = loose_target(key).ok_or("Uygulama bulunamadı.")?;
    if win::shell_open(&target) { Ok(()) } else { Err("Uygulama açılamadı.".into()) }
}

/// Düğmeye tıklama: penceresi yoksa açar, varsa öne getirir, öndeyse küçültür, birden çok penceresi varsa gezer.
/// Süzülmüş kipte yalnız tıklanan dock'un ekranındaki pencereler arasında gezilir.
#[tauri::command]
pub fn dock_click(app: AppHandle, window: WebviewWindow, key: String) -> Result<(), String> {
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    peek::hide(&app);
    let windows = winwatch::item_at(window.label(), &key).map(|i| i.windows).unwrap_or_default();
    let foreground = unsafe { GetForegroundWindow() }.0 as u64;
    let result = perform(&app, &key, tasks::click(&windows, Some(foreground)));
    winwatch::poke();
    result
}

/// Düğme tıklamasının işi (dock tıklaması ve Win+1…9 ortak).
fn perform(app: &AppHandle, key: &str, click: tasks::Click) -> Result<(), String> {
    use windows::Win32::UI::WindowsAndMessaging::{SW_MINIMIZE, ShowWindow};
    match click {
        tasks::Click::Launch => launch(app, key),
        tasks::Click::Focus(hwnd) => {
            win::bring_to_front(hwnd);
            Ok(())
        }
        tasks::Click::Minimize(hwnd) => {
            unsafe {
                let _ = ShowWindow(windows::Win32::Foundation::HWND(hwnd as *mut _), SW_MINIMIZE);
            }
            Ok(())
        }
    }
}

/// Sağ tık › Yeni pencere: uygulamayı bir kez daha başlatır.
#[tauri::command]
pub fn dock_new(app: AppHandle, key: String) -> Result<(), String> {
    launch(&app, &key)
}

/// Sağ tık › Pencereyi kapat: gruptaki pencerelere normal kapatma isteği. Zorla sonlandırma yok;
/// uygulama kaydedilmemiş iş için soru sorabilir.
#[tauri::command]
pub fn dock_close(key: String) {
    let windows = winwatch::item(&key).map(|i| i.windows).unwrap_or_default();
    for &hwnd in &windows {
        let _ = peek::request_close(hwnd);
    }
    winwatch::expect_gone(&windows);
}

/// Sağ tık › Sabitle (sabitlenmemiş açık uygulama).
#[tauri::command]
pub fn dock_pin(app: AppHandle, key: String) -> Result<(), String> {
    let target = loose_target(&key).ok_or("Bu uygulama sabitlenemiyor.")?;
    let name = winwatch::item(&key).map(|i| i.name).unwrap_or_default();
    crate::apps::add(&app, target, name).map(|_| ())
}

/// Sağ tık › Sabitlemeyi kaldır.
#[tauri::command]
pub fn dock_unpin(app: AppHandle, key: String) -> Result<(), String> {
    let id = pin_id(&key).ok_or("Sabit değil.")?.to_owned();
    settings::modify(&app, |s| s.apps.retain(|a| a.id != id)).map(|_| ())
}

/// Sürükle-bırak sıralama: sabit `to` sırasına taşınır. Sabitlenmemiş açık uygulamada `to`, o dock'ta görünen
/// sabitlenmemiş düğmeler arasındaki sıradır (sıra winwatch'ta tutulur, ayara yazılmaz).
#[tauri::command]
pub fn dock_move(app: AppHandle, window: WebviewWindow, key: String, to: usize) -> Result<(), String> {
    let Some(id) = pin_id(&key).map(str::to_owned) else {
        return if winwatch::move_loose(window.label(), &key, to) { Ok(()) } else { Err("Düğme bulunamadı.".into()) };
    };
    settings::modify(&app, |s| {
        if let Some(from) = s.apps.iter().position(|a| a.id == id) {
            s.apps = tasks::move_to(&s.apps, from, to);
        }
    })
    .map(|_| ())
}

/// Düğme simgesi (data:image/png). Sabitte apps.rs önbelleği; açık uygulamada exe ya da Mağaza simgesi.
#[tauri::command]
pub async fn dock_icon(app: AppHandle, key: String) -> Result<Option<String>, String> {
    if let Some(id) = pin_id(&key) {
        return crate::apps::apps_icon(app, id.to_owned()).await;
    }
    let Some((exe, aumid)) = window_source(&key) else { return Ok(None) };
    let dir = settings::data_dir(&app).map(|d| d.join("icons"));
    tauri::async_runtime::spawn_blocking(move || {
        aumid
            .and_then(|id| icons::item_icon_url(&format!("shell:AppsFolder\\{id}")))
            .or_else(|| (!exe.is_empty()).then(|| crate::apps::icon_url(&exe, dir.as_deref(), true)).flatten())
    })
    .await
    .map_err(|e| e.to_string())
}

#[derive(Deserialize)]
pub struct LayoutRect {
    key: String,
    /// Dock penceresine göre CSS pikseli.
    left: f64,
    width: f64,
}

/// Arayüz düğme yerlerini bildirir (çizim değişince): küçülen pencere kendi düğmesine doğru küçülür. Yalnız ana
/// ekranın dock'u bildirir (her ekranda aynı düğmeler var; Windows küçülmeyi tek bir yere çizer).
#[tauri::command]
pub fn dock_layout(window: WebviewWindow, rects: Vec<LayoutRect>) {
    if window.label() != LABEL {
        return;
    }
    let (Ok(pos), Ok(size), Ok(scale)) = (window.outer_position(), window.outer_size(), window.scale_factor()) else { return };
    let map: HashMap<String, winwatch::ButtonRect> = rects
        .into_iter()
        .take(64)
        .map(|r| {
            let left = pos.x + (r.left * scale).round() as i32;
            let rect = winwatch::ButtonRect { left, top: pos.y, right: left + (r.width * scale).round() as i32, bottom: pos.y + size.height as i32 };
            (r.key, rect)
        })
        .collect();
    winwatch::set_rects(map);
}

/// Düğmenin program yolu (yönetici olarak çalıştır, dosya konumu): sabitte ayardaki hedef (.lnk ise hedef exe),
/// açık uygulamada ilk penceresinin exe'si. Mağaza uygulaması ve adres için None.
fn program_path(app: &AppHandle, key: &str) -> Option<String> {
    if let Some(id) = pin_id(key) {
        let target = settings::current(app).apps.into_iter().find(|a| a.id == id)?.target;
        let lower = target.to_ascii_lowercase();
        return if lower.ends_with(".lnk") {
            Some(icons::lnk_target(&target).filter(|t| t.to_ascii_lowercase().ends_with(".exe")).unwrap_or(target))
        } else if lower.ends_with(".exe") {
            Some(target)
        } else {
            None
        };
    }
    let (exe, _) = winwatch::source(key)?;
    let lower = exe.to_lowercase();
    (!exe.is_empty() && !lower.ends_with("\\applicationframehost.exe") && !lower.contains("\\windowsapps\\")).then_some(exe)
}

/// Uygulamanın AUMID'si (son dosyalar için): Mağaza sabiti, .lnk'nin kendi kimliği ya da açık penceresininki.
fn aumid_of(app: &AppHandle, key: &str) -> Option<String> {
    if let Some(id) = pin_id(key)
        && let Some(target) = settings::current(app).apps.into_iter().find(|a| a.id == id).map(|a| a.target)
    {
        if let Some(aumid) = crate::apps::store_aumid(&target) {
            return Some(aumid.to_owned());
        }
        let lower = target.to_ascii_lowercase();
        if lower.ends_with(".lnk") {
            let info = icons::link_info(&target);
            if let Some(aumid) = info.aumid.or_else(|| info.target.and_then(|t| icons::start_menu_aumid(&t))) {
                return Some(aumid);
            }
        } else if lower.ends_with(".exe")
            && let Some(aumid) = icons::start_menu_aumid(&target)
        {
            return Some(aumid);
        }
    }
    let (exe, aumid) = window_source(key)?;
    aumid.or_else(|| (!exe.is_empty()).then(|| icons::start_menu_aumid(&exe)).flatten())
}

// --- D7: Zody modülü (kapsülün solunda adanın durumu) ---------------------------------------------------

/// Adanın dock için özeti (`src/dock/zody.ts` `DockZody`). Dock yalnız çizer.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct ZodySummary {
    pub dots: Vec<String>,
    pub sessions: u32,
    pub approvals: u32,
    pub music: bool,
    pub state: String,
    /// Bugünkü sıradaki saatli plan (Çubuk görünümünün yazısı).
    pub next: Option<String>,
}

static ZODY: Mutex<Option<ZodySummary>> = Mutex::new(None);

/// Ada özetini bildirir (yalnız değişince). Saklanır ve açık dock'lara yayılır.
#[tauri::command]
pub fn dock_zody_set(app: AppHandle, state: ZodySummary) {
    // Dock'un çizeceği şey sınırlı: en çok 4 nokta, bilinen durum adları.
    let known = |s: &str| matches!(s, "running" | "waiting_input" | "waiting_approval" | "done" | "error" | "idle" | "working" | "approval");
    let state = ZodySummary {
        dots: state.dots.into_iter().filter(|d| known(d)).take(4).collect(),
        state: if known(&state.state) { state.state } else { "idle".into() },
        next: state.next.map(|n| n.chars().take(40).collect()),
        ..state
    };
    *ZODY.lock().unwrap_or_else(|p| p.into_inner()) = Some(state.clone());
    for label in dock_labels(&app) {
        let _ = app.emit_to(label.as_str(), "dock://zody", state.clone());
    }
}

/// Dock açılınca son özet.
#[tauri::command]
pub fn dock_zody_get() -> Option<ZodySummary> {
    ZODY.lock().unwrap_or_else(|p| p.into_inner()).clone()
}

/// Zody modülüne tıklandı: ada açılır/kapanır (kısayoldaki "toggle" ile aynı yol).
#[tauri::command]
pub fn dock_zody_open(app: AppHandle) {
    if let Some(shared) = app.try_state::<crate::island::Shared>() {
        crate::island::prewarm(&app, &shared);
    }
    let _ = app.emit_to(crate::island::LABEL, "island://shortcut", ShortcutMsg { action: "toggle", id: None });
}

// --- D2.5: açılır paneller (takvim, ses; ileride başka küçük araçlar) -----------------------------------

pub const FLYOUT: &str = "dock-flyout";
/// Panel penceresinin altındaki saydam pay: panel ile dock arasındaki boşluk (src/dock/flyout/fit.ts `FOOT`).
const FOOT: f64 = 12.0;
/// Karo ayar panelinin genişliği; ekran darsa panel de daralır.
const TILES_W: f64 = 1060.0;
/// Panel → genişlik, ilk açılış boyu (`FOOT` dahil). Sonraki boylar içeriğe göre (`panels::dock_flyout_fit`).
const FLYOUT_KINDS: [(&str, f64, f64); 5] =
    [("calendar", 320.0, 492.0), ("volume", 320.0, 432.0), ("power", 332.0, 210.0), ("tiles", TILES_W, 560.0), ("menu", 280.0, 260.0)];
/// Tepsi taşma menüsü (D6): genişlik sabit (3 sütun), yükseklik arayüzden (satır sayısına göre).
const FLYOUT_TRAY: (&str, f64, f64) = ("tray", 112.0, 48.0);
/// Panel açıldı/kapandı (dock'taki "^" düğmesinin açık görünümü için): `{ kind, open }`.
const FLYOUT_EVENT: &str = "dock://flyout";
/// Kapanış animasyonunun süresi: pencere bu kadar sonra gizlenir (Flyout.svelte `CLOSE_MS` bundan kısa).
const CLOSE_MS: u64 = 140;

#[derive(Clone, Serialize)]
struct FlyoutMsg {
    kind: String,
    open: bool,
}

fn flyout_closed(app: &AppHandle) {
    let kind = fly(|f| f.kind.clone());
    if kind == "menu" {
        menu::clear();
    }
    // Karo ayarı kapanınca düzenleme de biter (masaüstü de düzenleniyorsa onunla birlikte sürer).
    if kind == "tiles" && !crate::widgets::desktop_editing() {
        edit(app, false);
    }
    let _ = app.emit(FLYOUT_EVENT, FlyoutMsg { kind, open: false });
}

/// Panelin açıldığı düğme (fiziksel piksel): menü içinden açılan menü aynı yerde kalsın.
#[derive(Clone, Copy)]
struct Anchor {
    strip: crate::win::Rect,
    center: i32,
    scale: f64,
}

#[derive(Default)]
struct Flyout {
    kind: String,
    /// Aynı düğme mi: panellerde türün kendisi, menüde `menu:<düğme>`.
    id: String,
    open: bool,
    /// Her açılış ve kapanışta artar; gecikmeli gizleme yalnız kendi kapanışına aitse yapılır.
    turn: u64,
    anchor: Option<Anchor>,
    /// Düğmenin ortası, panelin soluna göre (CSS pikseli): açılış animasyonu oradan büyür.
    origin: f64,
    /// Odak kaybıyla kapandığı an: aynı düğmeye tıklama (odağı alan tıklama) paneli hemen yeniden açmasın.
    hidden_at: Option<(String, std::time::Instant)>,
}

/// Panel penceresine giden açılış bilgisi.
#[derive(Clone, Serialize)]
pub struct FlyoutShow {
    kind: String,
    origin: f64,
}

static FLY: Mutex<Option<Flyout>> = Mutex::new(None);
/// Panel penceresi (0: yok). İzleyici iş parçacığı panele yalnız buradan bakar: Tauri'nin `is_visible()`/`hwnd()`'si ana
/// iş parçacığından yanıt bekler, o da çıkışta (ya da `Dock` kilidinde) izleyicinin bitmesini bekliyor olabilir.
static FLYOUT_HWND: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

/// Görünen panel penceresi (her iş parçacığından, beklemeden).
pub(crate) fn visible_flyout() -> Option<Hwnd> {
    use windows::Win32::UI::WindowsAndMessaging::IsWindowVisible;
    let hwnd = windows::Win32::Foundation::HWND(FLYOUT_HWND.load(Ordering::Acquire) as *mut _);
    (!hwnd.is_invalid() && unsafe { IsWindowVisible(hwnd) }.as_bool()).then(|| Hwnd::new(hwnd))
}

/// Açılışta ağır işler bitsin diye pencereler bu kadar sonra ısıtılır (Dock paneli, widget çekmecesi).
pub(crate) const PREWARM_DELAY: std::time::Duration = std::time::Duration::from_millis(1500);
/// Panel sayfası yüklendi mi. Yüklenene kadar ekranda bir şey yoktur; ikinci tıklama kapatma sayılmaz.
static PANEL_READY: AtomicBool = AtomicBool::new(false);
/// Panel penceresi aynı anda iki yerden kurulmasın.
static PANEL_WINDOW: Mutex<()> = Mutex::new(());

/// Dock açılınca panel ve önizleme pencereleri gizli kurulur, dock açık kaldıkça hazır bekler: saat, ses, güç, "^",
/// menü ya da önizleme ilk kullanımda beklemesin. (Eskiden 2 dakika kullanılmayan panel kapanıyordu; ilk tıklama
/// çoğu zaman bundan sonra geldiği için yine geç açılıyordu.) Dock kapanınca `close_window` ikisini de yok eder.
fn prewarm(app: &AppHandle) {
    let app = app.clone();
    let _ = std::thread::Builder::new().name("zodyvel-dock-warm".into()).spawn(move || {
        std::thread::sleep(PREWARM_DELAY);
        if !current_prefs(&app).enabled {
            return;
        }
        {
            let _one = PANEL_WINDOW.lock().unwrap_or_else(|p| p.into_inner());
            if app.get_webview_window(FLYOUT).is_none() {
                let _ = build_panel(&app, 320.0, 432.0);
            }
        }
        let _ = peek::ensure(&app);
        // Kurulurken dock kapandıysa geride gizli pencere kalmasın.
        if !current_prefs(&app).enabled {
            if let Some(window) = app.get_webview_window(FLYOUT) {
                FLYOUT_HWND.store(0, Ordering::Release);
                let _ = window.destroy();
            }
            peek::destroy(&app);
        }
    });
}

fn fly<R>(f: impl FnOnce(&mut Flyout) -> R) -> R {
    f(FLY.lock().unwrap_or_else(|p| p.into_inner()).get_or_insert_with(Flyout::default))
}

/// Panelin yeri (saf, testli): düğmenin ortasına hizalı, dock şeridinin hemen üstünde, ekranın yanlarından `margin`
/// kadar içeride. Hepsi fiziksel piksel.
pub fn flyout_rect(strip: crate::win::Rect, anchor_center: i32, w: i32, h: i32, gap: i32, margin: i32) -> crate::win::Rect {
    let min_left = strip.left + margin;
    // Dar ekranda bile clamp'in alt sınırı üstünü geçmesin.
    let max_left = (strip.right - w - margin).max(min_left);
    let left = (anchor_center - w / 2).clamp(min_left, max_left);
    let bottom = strip.top - gap;
    crate::win::Rect { left, top: bottom - h, right: left + w, bottom }
}

/// Düğmenin ortası panelin neresinde (CSS pikseli, panelin içinde; saf, testli).
fn origin_in(panel: crate::win::Rect, center: i32, scale: f64) -> f64 {
    f64::from((center - panel.left).clamp(0, panel.right - panel.left)) / scale
}

/// Dock'taki saat, ses, güç ya da "^" düğmesi: paneli açar; aynı panel açıksa kapatır. `left`/`width` düğmenin dock
/// penceresindeki yeri (CSS pikseli). `height` yalnız tepsi menüsünde (içeriğe göre, CSS pikseli).
#[tauri::command]
pub async fn dock_flyout(app: AppHandle, window: WebviewWindow, kind: String, left: f64, width: f64, height: Option<f64>) -> Result<(), String> {
    // Menü kendi komutuyla açılır (içeriği orada hazırlanır).
    if kind == "menu" {
        return Err("Geçersiz panel.".into());
    }
    open_panel(&app, &kind, &kind, Some((window, left, width)), height, || {})
}

/// Paneli açar. `id` aynı düğmeyi tanır (ikinci tıklama kapatır), `at` yoksa son açılan panelin yeri kullanılır,
/// `ready` pencere gösterilmeden hemen önce ve yalnız gerçekten açılacaksa çalışır.
fn open_panel(
    app: &AppHandle,
    kind: &str,
    id: &str,
    at: Option<(WebviewWindow, f64, f64)>,
    height: Option<f64>,
    ready: impl FnOnce(),
) -> Result<(), String> {
    let (w, h) = if kind == FLYOUT_TRAY.0 {
        (FLYOUT_TRAY.1, height.unwrap_or(FLYOUT_TRAY.2).clamp(FLYOUT_TRAY.2, 400.0) + FOOT)
    } else {
        let (_, w, h) = *FLYOUT_KINDS.iter().find(|(k, ..)| *k == kind).ok_or("Geçersiz panel.")?;
        // Panel içeriğine göre boylanır (`panels::dock_flyout_fit`); yeniden açılış son boyla başlar.
        (w, panels::flyout_height(kind).unwrap_or(h))
    };
    // Panel, tıklanan dock'un ekranında açılır.
    let anchor = match at {
        Some((dock, left, width)) => {
            let scale = dock.scale_factor().map_err(|e| e.to_string())?;
            let pos = dock.outer_position().map_err(|e| e.to_string())?;
            let size = dock.outer_size().map_err(|e| e.to_string())?;
            let strip = crate::win::Rect { left: pos.x, top: pos.y, right: pos.x + size.width as i32, bottom: pos.y + size.height as i32 };
            Anchor { strip, center: pos.x + ((left + width / 2.0) * scale).round() as i32, scale }
        }
        None => fly(|f| f.anchor).ok_or("Panelin yeri bilinmiyor.")?,
    };
    if toggled_off(app, id) {
        return Ok(());
    }
    let w = w.min(f64::from(anchor.strip.right - anchor.strip.left) / anchor.scale - 32.0);
    let window = {
        let _one = PANEL_WINDOW.lock().unwrap_or_else(|p| p.into_inner());
        match app.get_webview_window(FLYOUT) {
            Some(window) => window,
            None => build_panel(app, w, h)?,
        }
    };
    let scale = anchor.scale;
    let rect = flyout_rect(anchor.strip, anchor.center, (w * scale).round() as i32, (h * scale).round() as i32, 0, (16.0 * scale).round() as i32);
    let show = FlyoutShow { kind: kind.to_owned(), origin: origin_in(rect, anchor.center, scale) };
    fly(|f| {
        f.kind = kind.to_owned();
        f.id = id.to_owned();
        f.open = true;
        f.turn += 1;
        f.anchor = Some(anchor);
        f.origin = show.origin;
    });
    ready();
    // Önce yer, sonra boy: panel başka ölçekli ekrana geçerken Windows'un ölçek boyutlaması üzerine yazılsın.
    let _ = window.set_position(tauri::PhysicalPosition::new(rect.left, rect.top));
    let _ = window.set_size(tauri::PhysicalSize::new((rect.right - rect.left) as u32, (rect.bottom - rect.top) as u32));
    let _ = app.emit_to(FLYOUT, "flyout://show", show);
    let _ = window.show();
    let _ = window.set_focus();
    let _ = app.emit(FLYOUT_EVENT, FlyoutMsg { kind: kind.to_owned(), open: true });
    Ok(())
}

/// Aynı düğmeye ikinci tıklama mı: panel açıksa kapatır; tıklama odağı alıp onu zaten kapattıysa yeniden açtırmaz.
/// İçeriği hazırlamak sürebildiği için menü bunu hazırlıktan önce de sorar.
fn toggled_off(app: &AppHandle, id: &str) -> bool {
    // Sayfa daha yükleniyor: panel hiç görünmedi, ikinci tıklama yine açmak içindir.
    if !PANEL_READY.load(Ordering::Acquire) {
        return false;
    }
    if fly(|f| f.open && f.id == id) {
        close_panel(app, false);
        return true;
    }
    fly(|f| !f.open && f.hidden_at.as_ref().is_some_and(|(k, at)| k == id && at.elapsed() < std::time::Duration::from_millis(300)))
}

fn build_panel(app: &AppHandle, w: f64, h: f64) -> Result<WebviewWindow, String> {
    PANEL_READY.store(false, Ordering::Release);
    let window = WebviewWindowBuilder::new(app, FLYOUT, WebviewUrl::App("flyout.html".into()))
        .title("Zodyvel Dock paneli")
        .inner_size(w, h)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .visible(false)
        .additional_browser_args(BROWSER_ARGS)
        .build()
        .map_err(|e| e.to_string())?;
    if let Ok(raw) = window.hwnd() {
        FLYOUT_HWND.store(raw.0 as isize, Ordering::Release);
        let hwnd = Hwnd::new(raw);
        let _ = app.run_on_main_thread(move || crate::backdrop::no_title_strip(hwnd));
    }
    let handle = window.clone();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::Focused(false) = event {
            let app = handle.app_handle();
            if editing() && fly(|f| f.open && f.kind == "tiles") {
                keep_for_dock(app);
            } else {
                close_panel(app, true);
            }
        }
    });
    Ok(window)
}

/// Karo ayarı açıkken odak gitti. Dock'a tıklandıysa (karo seçmek ya da sürüklemek için) panel açık kalır ve düğme
/// bırakılınca odağı geri alır; başka yere tıklandıysa kapanır.
fn keep_for_dock(app: &AppHandle) {
    use std::time::{Duration, Instant};
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    let worker = app.clone();
    let turn = fly(|f| f.turn);
    let spawned = std::thread::Builder::new().name("zodyvel-dock-focus".into()).spawn(move || {
        let same = || fly(|f| f.open && f.turn == turn);
        // Yeni odak birkaç milisaniye sonra belli olur.
        std::thread::sleep(Duration::from_millis(60));
        let front = || unsafe { GetForegroundWindow() }.0 as isize;
        let on_dock = || appbar::bars().iter().any(|(hwnd, ..)| hwnd.raw().0 as isize == front());
        let panel = worker.get_webview_window(FLYOUT);
        if panel.as_ref().and_then(|w| w.hwnd().ok()).is_some_and(|h| h.0 as isize == front()) {
            return;
        }
        if !on_dock() {
            if same() {
                close_panel(&worker, true);
            }
            return;
        }
        let started = Instant::now();
        while win::left_button_down() && started.elapsed() < Duration::from_secs(30) {
            std::thread::sleep(Duration::from_millis(30));
        }
        if same() && on_dock()
            && let Some(panel) = panel
        {
            let _ = panel.set_focus();
        }
    });
    if spawned.is_err() {
        close_panel(app, true);
    }
}

/// Paneli kapanış animasyonuyla kapatır: arayüz haber alır, pencere kısa süre sonra gizlenir. Bu arada başka bir
/// panel açıldıysa gizleme yapılmaz.
fn close_panel(app: &AppHandle, lost_focus: bool) {
    let turn = fly(|f| {
        if !f.open {
            return None;
        }
        f.open = false;
        f.turn += 1;
        if lost_focus && PANEL_READY.load(Ordering::Acquire) {
            f.hidden_at = Some((f.id.clone(), std::time::Instant::now()));
        }
        Some(f.turn)
    });
    let Some(turn) = turn else { return };
    let _ = app.emit_to(FLYOUT, "flyout://hide", ());
    flyout_closed(app);
    let worker = app.clone();
    let spawned = std::thread::Builder::new().name("zodyvel-dock-panel".into()).spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(CLOSE_MS));
        let app = worker.clone();
        // Denetim ve gizleme ana iş parçacığında: yeni açılışın `show` isteği hep bundan sonra sıraya girer.
        let _ = worker.run_on_main_thread(move || {
            if fly(|f| f.turn == turn)
                && let Some(window) = app.get_webview_window(FLYOUT)
            {
                let _ = window.hide();
                // Panel açık diye dışarıda bekleyen dock yeniden değerlendirilsin.
                winwatch::poke_hide();
            }
        });
    });
    if spawned.is_err()
        && let Some(window) = app.get_webview_window(FLYOUT)
    {
        let _ = window.hide();
    }
}

/// Açık (ya da son açılan) panelin türü.
pub fn flyout_kind() -> String {
    fly(|f| f.kind.clone())
}

/// Panel sayfası yüklenince hangi içeriği çizeceğini sorar (olay yüklenmeden önce gelmiş olabilir). Panel kapalıysa
/// (ısıtma ya da yüklenirken kapanma) tür boştur: gizli panel içerik çizmez, yoklama yapmaz.
#[tauri::command]
pub fn dock_flyout_kind() -> FlyoutShow {
    PANEL_READY.store(true, Ordering::Release);
    fly(|f| FlyoutShow { kind: if f.open { f.kind.clone() } else { String::new() }, origin: f.origin })
}

/// Paneli hemen gizler (arayüz kendi kapanış animasyonunu bitirince ya da pencere hiç beklememeliyse).
#[tauri::command]
pub fn dock_flyout_hide(app: AppHandle) {
    let was_open = fly(|f| {
        let was = f.open;
        f.open = false;
        f.turn += 1;
        was
    });
    if let Some(window) = app.get_webview_window(FLYOUT) {
        let _ = window.hide();
        // İçerik de bırakılır: gizli panel yoklama yapmasın (ses paneli 2 sn'de bir müziği okur).
        let _ = app.emit_to(FLYOUT, "flyout://gone", ());
        if was_open {
            flyout_closed(&app);
        }
    }
}

/// Paneldeki "Windows takvimi": bildirim merkezi + takvim (Win+N).
#[tauri::command]
pub fn dock_windows_calendar(app: AppHandle) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_LWIN,
    };
    dock_flyout_hide(app);
    let key = |vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: flags, ..Default::default() } },
    };
    let n = VIRTUAL_KEY(b'N' as u16);
    let none = KEYBD_EVENT_FLAGS(0);
    let inputs = [key(VK_LWIN, none), key(n, none), key(n, KEYEVENTF_KEYUP), key(VK_LWIN, KEYEVENTF_KEYUP)];
    unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
}

#[cfg(test)]
mod tests {
    use super::flyout_rect;
    use crate::win::Rect;

    #[test]
    fn polish_switches() {
        use super::{DockPrefs, per_screen, screens::Screens, wants_keys};
        let on = DockPrefs { enabled: true, ..DockPrefs::default() };
        // Win+n: yalnız dock Windows çubuğunun yerindeyken.
        assert!(wants_keys(&on));
        assert!(!wants_keys(&DockPrefs::default()));
        assert!(!wants_keys(&DockPrefs { keep_windows_bar: true, ..on.clone() }));
        // Ekrana göre süzme yalnız her ekranda dock varken.
        assert!(!per_screen(&DockPrefs { screen_windows: true, ..on.clone() }));
        assert!(per_screen(&DockPrefs { screen_windows: true, screens: Screens::All, ..on.clone() }));
        assert!(!per_screen(&DockPrefs { screens: Screens::All, ..on.clone() }));
        assert!(!per_screen(&DockPrefs { screen_windows: true, screens: Screens::All, enabled: false, ..on }));
        // Eski kayıt yeni alan olmadan okunur.
        let old: DockPrefs = serde_json::from_str(r#"{"enabled":true,"screens":"all"}"#).unwrap();
        assert!(!old.screen_windows);
        assert_eq!(old.size, super::DockSize::Large);
        assert_eq!(old.widgets, ["music", "weather", "water", "system"]);
        // Değiştirilmemiş eski varsayılan bir kez altıya çıkar; kullanıcının listesi ve sonraki seçimi kalır.
        let all = old.clone().migrate();
        assert_eq!(all.widgets, super::FIRST_TILES);
        assert_eq!(DockPrefs { widgets: old.widgets.clone(), ..all }.migrate().widgets, old.widgets);
        assert_eq!(DockPrefs { widgets: vec!["water".into()], ..old.clone() }.migrate().widgets, ["water"]);
        // Bilinmeyen ve yinelenen karo atılır; boş liste boş kalır.
        let odd: DockPrefs = serde_json::from_str(r#"{"widgets":["timer","x","timer","music"],"size":"compact"}"#).unwrap();
        assert_eq!(odd.clean().widgets, ["timer", "music"]);
        assert!(serde_json::from_str::<DockPrefs>(r#"{"widgets":[]}"#).unwrap().clean().widgets.is_empty());
    }

    #[test]
    fn tile_looks() {
        use super::DockPrefs;
        // Eski "Dar" seçimi en dar biçime taşınır (suda tıklamak yine bardak ekler) ve bir daha yazılmaz.
        let old: DockPrefs = serde_json::from_str(r#"{"widgets":["water","music"],"narrow":["music","x","water"],"revision":1}"#).unwrap();
        let new = old.clean().migrate();
        assert_eq!(new.widgets, ["water", "music"]);
        assert_eq!(new.looks.len(), 2);
        assert!(new.looks.values().all(|l| l.form == "mini" && !l.need));
        assert!(new.looks["water"].act && !new.looks["music"].act);
        let text = serde_json::to_string(&new).unwrap();
        assert!(!text.contains("narrow"));
        // Yeni kayıt aynen döner; sonradan seçilen biçim eski "Dar"ın altında kalmaz.
        let mut again: DockPrefs = serde_json::from_str(&text).unwrap();
        assert_eq!(again.clone().clean().migrate(), new);
        again.looks.get_mut("music").unwrap().form = "ad".into();
        assert_eq!(again.migrate().looks["music"].form, "ad");
        // Bilinmeyen karo ve biçim atılır; eksik alan bütün kaydı bozmaz.
        let odd: DockPrefs = serde_json::from_str(r#"{"looks":{"x":{"form":"mini"},"music":{"form":"yok"},"system":{"form":"grafik","need":true},"todos":{"need":true}}}"#).unwrap();
        assert_eq!(odd.clean().looks.into_keys().collect::<Vec<_>>(), ["system", "todos"]);
    }

    #[test]
    fn style_modes() {
        use super::{DockPrefs, DockStyle, hide::AutoHide, mode_of};
        let on = |style, auto_hide| DockPrefs { enabled: true, style, auto_hide, ..DockPrefs::default() };
        // Üç ada kapsül gibi saklanır; çubuk hep görünür.
        assert_eq!(mode_of(&on(DockStyle::Islands, AutoHide::Off)), AutoHide::Maximized);
        assert_eq!(mode_of(&on(DockStyle::Islands, AutoHide::Always)), AutoHide::Always);
        assert_eq!(mode_of(&on(DockStyle::Bar, AutoHide::Always)), AutoHide::Off);
        let saved: DockPrefs = serde_json::from_str(r#"{"style":"islands"}"#).unwrap();
        assert_eq!(saved.style, DockStyle::Islands);
        // Dock ilk kurulumda kapalı gelir.
        assert!(!DockPrefs::default().enabled);
    }

    #[test]
    fn panel_origin() {
        // Düğmenin ortası panelin içinde kaldığı sürece animasyon oradan açılır; taşarsa kenara sabitlenir.
        let panel = Rect { left: 100, top: 0, right: 400, bottom: 200 };
        assert_eq!(super::origin_in(panel, 250, 1.0), 150.0);
        assert_eq!(super::origin_in(panel, 250, 1.5), 100.0);
        assert_eq!(super::origin_in(panel, 20, 1.0), 0.0);
        assert_eq!(super::origin_in(panel, 900, 1.0), 300.0);
    }

    const STRIP: Rect = Rect { left: 0, top: 1016, right: 1920, bottom: 1080 };

    #[test]
    fn flyout_sits_above_button() {
        let r = flyout_rect(STRIP, 1800, 300, 372, 4, 8);
        assert_eq!(r.bottom, 1012);
        assert_eq!(r.top, 1012 - 372);
        // Sağ kenara taşmaz.
        assert_eq!(r.right, 1920 - 8);
        let mid = flyout_rect(STRIP, 960, 300, 200, 4, 8);
        assert_eq!((mid.left, mid.right), (810, 1110));
        // Sol kenar.
        assert_eq!(flyout_rect(STRIP, 20, 300, 200, 4, 8).left, 8);
    }

    #[test]
    fn negative_coordinates() {
        let left_screen = Rect { left: -1280, top: 960, right: 0, bottom: 1024 };
        let r = flyout_rect(left_screen, -40, 300, 200, 4, 8);
        assert_eq!(r.right, -8);
        assert_eq!(r.bottom, 956);
    }
}
