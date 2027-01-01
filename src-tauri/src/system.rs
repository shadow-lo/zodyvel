//! Sistem yükü modülü: Görev Yöneticisi ile aynı ölçüler.
//!
//! - CPU: "% Processor Utility" (Görev Yöneticisi bunu gösterir; yoksa "% Processor Time").
//! - RAM: kullanımdaki bellek = toplam − kullanılabilir.
//! - GPU: 3D motorlarının süreçler üzerinden toplamı; en yüksek motor. Yalnız `engtype_3D` örnekleri açılır
//!   (joker sayaç yüzlerce örnek açıp her toplamada 10–50 ms CPU yiyordu, 1-P1-07); en çok 2 sn'de bir.
//! - Uygulamalar: süreç adına göre gruplanmış özel bellek (ToolHelp + `GetProcessMemoryInfo`, PDH yok), 5 sn'de bir.
//! - GPU kartları (yalnız bir sistem widget'ı görünürken): kart başına 3D kullanımı (luid ile eşlenir) ve kart belleği (`gpu.rs`).
//! - Sıcaklık (yalnız dereceyi gösteren bir çekmece ya da masaüstü widget'ı varken): seçilen ekran kartının (`gpu.rs`) ve
//!   işlemcinin (`zones.rs`, oradan çıkmazsa `hwinfo.rs`) derecesi. Sürücü kurulmaz, yönetici izni istenmez; güvenilir bir değer yoksa alan hiç gönderilmez.
//!   Çekmece birkaç saniye açık kalır, orada her ölçümde okunur. Masaüstü saatlerce açıktır: 10 saniyede bir, widget'lar
//!   görünmüyorken ve tam ekranda hiç.
//!
//! Örnekleme yalnız ada ya da sistem widget'ı bu bilgileri gösterirken yapılır (`system_watch`, `widgets_system`); diğer zamanlarda iş
//! parçacığı uyur ve hiçbir sayaç okunmaz. Sayaç adları İngilizce eklenir: Türkçe Windows'ta da çalışır.

mod gpu;
mod hwinfo;
mod trips;
mod zones;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;
use crate::parts::Part;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use windows::Win32::System::Performance::{
    PDH_FMT, PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_FMT_LARGE, PDH_HCOUNTER, PDH_HQUERY,
    PDH_MORE_DATA, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhGetFormattedCounterValue, PdhOpenQueryW,
};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::core::{PCWSTR, w};

use crate::lang::tr;
use crate::win;

/// 100'ün üstündeki değerleri kesme (turbo frekansta yardımcı program %100'ü aşabilir; biz sonra sınırlarız).
const PDH_FMT_NOCAP100: u32 = 0x8000;
const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppUsage {
    pub name: String,
    pub ram_mb: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuInfo {
    pub name: String,
    /// 3D motoru kullanımı (%), en yüksek motor. Sayaç yoksa 0.
    pub util: f64,
    /// Kart belleği (Görev Yöneticisi'ndeki sayı). Tümleşik kartta paylaşılan bellek de içindedir.
    pub vram_used_gb: f64,
    pub vram_total_gb: f64,
    /// Yalnız `rail` kartında ve o uyanıkken (°C). Kart vermiyorsa alan yok.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temp: Option<u8>,
    /// Derece kartın sınırına ulaştı: arayüz kırmızı gösterir.
    #[serde(skip_serializing_if = "is_false")]
    pub hot: bool,
    /// `rail` kartında derece yoksa nedeni.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub no_temp: Option<NoTemp>,
    /// Halkası gösterilecek kart. Dereceyi gösteren yer yokken hiçbir kartta yok.
    #[serde(skip_serializing_if = "is_false")]
    pub rail: bool,
}

fn is_false(value: &bool) -> bool {
    !value
}

/// Bir parçanın derecesi (°C) ve sınırına ulaşıp ulaşmadığı.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Heat {
    degrees: u8,
    hot: bool,
}

/// Derece neden yok; arayüz kısaca yazar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NoTemp {
    /// Hangi bölgenin işlemci olduğu daha belli değil, ölçüm sürüyor.
    Searching,
    /// Ekran kartı uyuyor: sormak onu uyandırabilir.
    Asleep,
    /// Bilgisayar ya da kart sıcaklık vermiyor.
    Missing,
    /// HWiNFO veriyordu, artık vermiyor: kapandı ya da ücretsiz sürümün 12 saati doldu.
    Lost,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemLoad {
    pub cpu: f64,
    /// İşlemci derecesi, ısınması ve adı yalnız dereceyi gösteren bir yer varken gelir. Derece ancak güvenilir bir
    /// kaynak bulunduysa vardır (`zones.rs`, `hwinfo.rs`); ad Windows'un verdiği ham addır ("AMD Ryzen 5 6600H with Radeon Graphics").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpu_temp: Option<u8>,
    #[serde(skip_serializing_if = "is_false")]
    pub cpu_hot: bool,
    /// Dereceyi gösteren yer varken derece yoksa nedeni.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpu_no_temp: Option<NoTemp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpu_name: Option<String>,
    pub ram_used_gb: f64,
    pub ram_total_gb: f64,
    pub gpu: Option<f64>,
    /// Kart başına ayrıntı: yalnız masaüstü widget'ı görünürken doldurulur (ada payload'ı değişmez).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gpus: Vec<GpuInfo>,
    pub top_apps: Vec<AppUsage>,
    pub demo: bool,
}

/// `SystemHub::widgets` içinde masaüstü penceresinin biti.
const DESKTOP: u8 = 1;
/// Çekmecenin biti.
const DRAWER: u8 = 2;
/// Başlat menüsünün biti.
const MENU: u8 = 16;
/// Dock'un Sistem panelinin biti.
const PANEL: u8 = 32;
/// Çekmece sıcaklıkları da gösteriyor (bilgisayar rayı ya da göstergeler). Yalnız `DRAWER` ile birlikte anlamlıdır.
const TEMPS: u8 = 64;
/// Masaüstü sıcaklıkları da gösteriyor. Yalnız `DESKTOP` ile birlikte anlamlıdır.
const DESKTOP_TEMPS: u8 = 128;

pub struct SystemHub {
    /// 0: kimse bakmıyor · 1: CPU/RAM/GPU · 2: + en çok bellek kullanan uygulamalar
    watch: AtomicU8,
    /// Sistem widget'ı görünür mü: bit 1 masaüstü penceresi, bit 2 çekmece (W5), 4 ve 8 dock, 16 Başlat menüsü, 32 Dock paneli.
    /// 64 ve 128: çekmece ve masaüstü sıcaklıkları da istiyor.
    widgets: AtomicU8,
    worker: thread::Thread,
}

pub fn init(app: &AppHandle) {
    let handle = app.clone();
    let worker = thread::Builder::new().name("zodyvel-system".into()).spawn(move || run(handle)).expect("sistem iş parçacığı");
    app.manage(Arc::new(SystemHub { watch: AtomicU8::new(0), widgets: AtomicU8::new(0), worker: worker.thread().clone() }));
}

/// Arayüzün istediği ölçüm düzeyi (0 kapalı). Sistem modülü kapalıyken hep 0 (denetim D11).
#[tauri::command]
pub fn system_watch(app: AppHandle, hub: State<'_, Arc<SystemHub>>, level: u8) {
    let level = if crate::settings::current(&app).modules.system { level.min(2) } else { 0 };
    set_watch(&hub, level);
}

/// W5: widget penceresi sistem kartını gösteriyor (`on`) ya da göstermiyor (gizli/kapalı). Yalnız widget pencereleri çağırır.
/// Kart yokken ya da pencere gizliyken ölçüm yapılmaz; modül kapalıysa hiç yapılmaz. `temps`: çekmece ya da
/// masaüstü işlemci ve ekran kartı derecesini de gösteriyor; başka pencereden gelirse yok sayılır.
#[tauri::command]
pub fn widgets_system(window: WebviewWindow, hub: State<'_, Arc<SystemHub>>, on: bool, temps: Option<bool>) {
    let bit = match window.label() {
        crate::widgets::LABEL => DESKTOP,
        crate::widgets::DRAWER => DRAWER,
        // Dock karosu: ana dock ve diğer ekranlar ayrı (biri çekilince öbürünün ölçümü durmasın).
        crate::dock::LABEL => 4u8,
        crate::start::LABEL => MENU,
        crate::dock::FLYOUT => PANEL,
        label if crate::dock::is_dock(label) => 8u8,
        _ => return,
    };
    hub.widgets.update(Ordering::SeqCst, Ordering::SeqCst, |mask| with_window(mask, bit, on, temps == Some(true)));
    hub.worker.unpark();
}

/// Pencerenin bildirdiği duruma göre yeni maske. Sıcaklık biti kendi penceresiyle birlikte yazılır ve silinir.
fn with_window(mask: u8, bit: u8, on: bool, temps: bool) -> u8 {
    let own = match bit {
        DRAWER => DRAWER | TEMPS,
        DESKTOP => DESKTOP | DESKTOP_TEMPS,
        _ => bit,
    };
    let next = match (on, temps) {
        (false, _) => 0,
        (true, true) => own,
        (true, false) => bit,
    };
    mask & !own | next
}

/// Bir widget penceresi var VE sistem kartını gösteriyor VE Bilgisayar'ın widget'ı açık.
fn widget_wanted(app: &AppHandle, hub: &SystemHub) -> bool {
    let mask = hub.widgets.load(Ordering::SeqCst);
    if mask == 0 || !crate::settings::current(app).widget_on(Part::System) {
        return false;
    }
    desktop_wanted(app, mask) || other_wanted(app, mask)
}

/// Başlat menüsü Bilgisayar kartını gösteriyor (bit 16) ve şu an açık.
fn menu_wanted(mask: u8, open: bool) -> bool {
    mask & MENU != 0 && open
}

/// Başlat menüsü ölçümü istiyor mu (`widgets::fanout`): kart eklenmemişse ya da menü kapalıysa olay gitmez.
pub fn menu_watches(app: &AppHandle) -> bool {
    app.try_state::<Arc<SystemHub>>().is_some_and(|hub| menu_wanted(hub.widgets.load(Ordering::SeqCst), crate::start::is_open()))
}

/// Masaüstü dışındaki yerler: çekmece, dock, Başlat menüsü. Gizli pencere durduğu için (çekmece 120 sn) arayüzün
/// görünürlük bildirimine güvenilmez, Rust da bakar.
fn other_wanted(app: &AppHandle, mask: u8) -> bool {
    drawer_wanted(app, mask)
        || (mask & 12 != 0 && !crate::dock::tile_labels(app).is_empty())
        || menu_wanted(mask, crate::start::is_open())
        || (mask & PANEL != 0 && crate::dock::panel_open("system"))
}

fn drawer_wanted(app: &AppHandle, mask: u8) -> bool {
    mask & DRAWER != 0 && app.get_webview_window(crate::widgets::DRAWER).is_some_and(|w| w.is_visible().unwrap_or(false))
}

/// Sıcaklıklar şimdi nasıl okunmalı. Çekmece ve masaüstünden başka hiçbir yer sıcaklık okutmaz.
fn temps_wanted(app: &AppHandle) -> Temps {
    let mask = app.try_state::<Arc<SystemHub>>().map_or(0, |hub| hub.widgets.load(Ordering::SeqCst));
    if mask & TEMPS != 0 && drawer_wanted(app, mask) {
        Temps::Live
    } else if mask & DESKTOP_TEMPS != 0 && desktop_wanted(app, mask) {
        let shown = crate::widgets::desktop_seen(app) && !fullscreen_busy();
        if shown { Temps::Slow } else { Temps::Keep }
    } else {
        Temps::Off
    }
}

fn desktop_wanted(app: &AppHandle, mask: u8) -> bool {
    mask & DESKTOP != 0 && app.get_webview_window(crate::widgets::LABEL).is_some()
}

/// Ölçümü yalnız masaüstündeki widget istiyor ama hiçbir widget görünmüyor (büyütülmüş pencerenin altında).
fn only_hidden_desktop(app: &AppHandle) -> bool {
    let Some(hub) = app.try_state::<Arc<SystemHub>>() else { return false };
    let mask = hub.widgets.load(Ordering::SeqCst);
    !other_wanted(app, mask) && desktop_wanted(app, mask) && !crate::widgets::desktop_seen(app)
}

/// Çekmece açıldı: ölçüm iş parçacığı uyuyorsa uyandır (görünürlük artık Rust'ta da kontrol ediliyor).
pub fn wake(app: &AppHandle) {
    if let Some(hub) = app.try_state::<Arc<SystemHub>>() {
        hub.worker.unpark();
    }
}

fn set_watch(hub: &SystemHub, level: u8) {
    if hub.watch.swap(level, Ordering::SeqCst) != level {
        hub.worker.unpark();
    }
}

/// Sistem modülü kapandı: ölçüm hemen durur (arayüzün bırakmasını beklemeden).
pub fn stop(app: &AppHandle) {
    if let Some(hub) = app.try_state::<Arc<SystemHub>>() {
        set_watch(&hub, 0);
        hub.widgets.store(0, Ordering::SeqCst);
        hub.worker.unpark();
    }
}

/// Bilgisayar yalnız adada kapandı: adanın ölçümü durur, widget'larınki sürer.
pub fn stop_island(app: &AppHandle) {
    if let Some(hub) = app.try_state::<Arc<SystemHub>>() {
        set_watch(&hub, 0);
    }
}

/// Tam ekran uygulama/oyun, sunum ya da "meşgul" durumunda widget ölçümü durur (ada ölçümünden ayrı).
fn fullscreen_busy() -> bool {
    use windows::Win32::UI::Shell::{
        QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
    };
    matches!(
        unsafe { SHQueryUserNotificationState() },
        Ok(state) if state == QUNS_BUSY || state == QUNS_PRESENTATION_MODE || state == QUNS_RUNNING_D3D_FULL_SCREEN
    )
}

/// Z8: Windows şu an bildirim istemiyor mu (tam ekran oyun/uygulama, sunum modu, meşgul, odak/sessiz saat).
/// Dürtmeler bunu sorar; ağ yok, tek API çağrısı.
#[tauri::command]
pub fn system_quiet() -> bool {
    use windows::Win32::UI::Shell::{QUNS_ACCEPTS_NOTIFICATIONS, SHQueryUserNotificationState};
    match unsafe { SHQueryUserNotificationState() } {
        Ok(state) => state != QUNS_ACCEPTS_NOTIFICATIONS,
        Err(_) => false,
    }
}

/// Bu kadar süre fare ve klavyeye dokunulmadıysa kullanıcı masada değil sayılır.
const AWAY_MS: u32 = 60_000;
const BACK_CHECK: std::time::Duration = std::time::Duration::from_secs(1);

fn is_away(idle_ms: u32, locked: bool) -> bool {
    locked || idle_ms >= AWAY_MS
}

/// Yalnız son dokunuşun üstünden geçen süreye bakılır; hangi tuş ya da nereye tıklandığı okunmaz.
fn idle_ms() -> u32 {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    if !unsafe { GetLastInputInfo(&mut info) }.as_bool() {
        return 0;
    }
    // Sayaç 49 günde bir başa döner.
    unsafe { GetTickCount() }.wrapping_sub(info.dwTime)
}

fn away_now() -> bool {
    is_away(idle_ms(), crate::sources::session_locked())
}

/// Bildirim kartı: kullanıcı masada değil mi. Kart görünmeye başlayınca bir kez sorulur.
#[tauri::command]
pub fn input_away() -> bool {
    away_now()
}

/// Kullanıcı dönünce tamamlanır. Yalnız ekranda bekleyen kart varken çağrılır; saniyede bir bakar.
#[tauri::command]
pub async fn input_back() {
    let _ = tauri::async_runtime::spawn_blocking(|| {
        while away_now() {
            std::thread::sleep(BACK_CHECK);
        }
    })
    .await;
}

#[tauri::command]
pub fn open_task_manager() -> Result<(), String> {
    if win::shell_open("taskmgr.exe") { Ok(()) } else { Err(tr("Görev Yöneticisi açılamadı").into()) }
}

fn run(app: AppHandle) {
    let level = || app.try_state::<Arc<SystemHub>>().map(|h| h.watch.load(Ordering::SeqCst)).unwrap_or(0);
    let widget = || app.try_state::<Arc<SystemHub>>().is_some_and(|h| widget_wanted(&app, &h));
    let mut sampler: Option<Sampler> = None;
    let mut widget_at: Option<Instant> = None;
    loop {
        let (island_level, widget_on) = (level(), widget());
        let temps = if widget_on { temps_wanted(&app) } else { Temps::Off };
        if temps == Temps::Off && let Some(sampler) = sampler.as_mut() {
            sampler.stop_temps();
        }
        if island_level == 0 && !widget_on {
            // Ada kapanınca sorgu 30 sn açık kalır (yeniden açılınca değer hemen gelsin), sonra kapanır.
            if sampler.is_some() {
                thread::park_timeout(Duration::from_secs(30));
                if level() == 0 && !widget() {
                    sampler = None;
                    widget_at = None;
                }
            } else {
                thread::park_timeout(Duration::from_secs(3600));
            }
            continue;
        }
        // Yalnız widget bakıyorsa: tam ekranda (oyunu rahatsız etme) ve widget'lar pencerelerin altındayken ölçme.
        if island_level == 0 && (fullscreen_busy() || only_hidden_desktop(&app)) {
            thread::park_timeout(Duration::from_secs(3));
            continue;
        }
        if sampler.is_none() {
            // CPU/GPU oran sayaçları iki ölçüm arasındaki farkı kullanır: ilk değerden önce kısa bekleme.
            sampler = Some(Sampler::new(crate::settings::data_dir(&app).map(|dir| dir.join(zones::FILE))));
            thread::sleep(Duration::from_millis(300));
        }
        let full = island_level >= 2;
        let widget_due = widget_on && widget_at.is_none_or(|at| at.elapsed() >= Duration::from_millis(1900));
        let extra = match (widget_on, widget_due) {
            (false, _) => Extra::Off,
            (true, false) => Extra::Wait,
            (true, true) => Extra::Cards(temps),
        };
        if let Some(load) = sampler.as_mut().and_then(|s| s.sample(full, extra)) {
            if island_level > 0 {
                let _ = app.emit_to("island", "system://load", &load);
            }
            if widget_due {
                widget_at = Some(Instant::now());
                crate::widgets::fanout(&app, "system://widget", || load.clone());
            }
        }
        thread::park_timeout(Duration::from_millis(if full || island_level == 0 { 2000 } else { 1000 }));
    }
}

struct Query(PDH_HQUERY);

impl Query {
    fn open() -> Option<Self> {
        let mut query = PDH_HQUERY::default();
        (unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) } == 0).then_some(Self(query))
    }
    fn add(&self, path: PCWSTR) -> Option<PDH_HCOUNTER> {
        let mut counter = PDH_HCOUNTER::default();
        (unsafe { PdhAddEnglishCounterW(self.0, path, 0, &mut counter) } == 0).then_some(counter)
    }
    fn collect(&self) -> bool {
        unsafe { PdhCollectQueryData(self.0) == 0 }
    }
}

impl Drop for Query {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.0);
        }
    }
}

/// GPU sayacı en çok bu aralıkla toplanır (oran iki toplama arasındaki farktan).
const GPU_EVERY: Duration = Duration::from_millis(1900);
/// Uygulama listesi en çok bu aralıkla yenilenir.
const APPS_EVERY: Duration = Duration::from_secs(5);

/// Masaüstünde sıcaklık en çok bu aralıkla okunur (ölçümler 2 saniyede bir gelir).
const TEMPS_EVERY: Duration = Duration::from_millis(9500);

/// Sıcaklıklar nasıl okunacak.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Temps {
    /// Gösteren yok: sayaçlar bırakılır.
    Off,
    /// Masaüstü istiyor ama widget'lar şimdi görünmüyor: okunmaz, son değer durur.
    Keep,
    /// Masaüstü: 10 saniyede bir, arada son değer.
    Slow,
    /// Çekmece açık: her ölçümde.
    Live,
}

impl Temps {
    /// Bu ölçümde okunmalı mı. `since`: son okumadan beri geçen süre. `searching`: işlemcinin bölgesi daha aranıyor;
    /// arama hızlı oynamaya bakar, 10 saniyede bir okumakla göremez. En çok dört dakika sürer.
    fn due(self, since: Option<Duration>, searching: bool) -> bool {
        match self {
            Temps::Off | Temps::Keep => false,
            Temps::Live => true,
            Temps::Slow => searching || since.is_none_or(|since| since >= TEMPS_EVERY),
        }
    }
}

/// Bir ölçümde CPU, RAM ve GPU yüzdesine ek olarak ne okunacağı.
#[derive(Clone, Copy, PartialEq)]
enum Extra {
    /// Widget yok: kart listesi de bırakılır.
    Off,
    /// Widget var, sırası gelmedi (ada saniyede bir ölçüyor).
    Wait,
    /// Kart başına kullanım ve bellek, istenirse sıcaklıklar.
    Cards(Temps),
}

struct Sampler {
    cpu: Option<(Query, PDH_HCOUNTER)>,
    gpu: Option<(Query, PDH_HCOUNTER)>,
    gpu_last: Option<f64>,
    /// Kart başına en yüksek 3D motoru (luid anahtarlı, küçük harf).
    gpu_by_luid: HashMap<String, f64>,
    gpu_at: Instant,
    /// Kartlar yalnız widget istediğinde bir kez sayılır.
    cards: Option<gpu::Cards>,
    /// İşlemci derecesi: yalnız dereceyi gösteren yer varken durur.
    cpu_heat: Option<zones::CpuHeat>,
    /// İşlemcinin son derecesi (ya da neden olmadığı) ve okunduğu an.
    cpu_read: Option<(Instant, Result<Heat, NoTemp>)>,
    gpu_heat_at: Option<Instant>,
    /// Bu bilgisayarın işlemci bölgesinin saklandığı dosya.
    heat_file: Option<PathBuf>,
    apps: Vec<AppUsage>,
    apps_at: Option<Instant>,
}

impl Sampler {
    fn new(heat_file: Option<PathBuf>) -> Self {
        let cpu = Query::open().and_then(|q| {
            let c = q
                .add(w!("\\Processor Information(_Total)\\% Processor Utility"))
                .or_else(|| q.add(w!("\\Processor(_Total)\\% Processor Time")))?;
            q.collect();
            Some((q, c))
        });
        let gpu = Query::open().and_then(|q| {
            let c = q.add(w!("\\GPU Engine(*engtype_3D)\\Utilization Percentage"))?;
            q.collect();
            Some((q, c))
        });
        Self {
            cpu,
            gpu,
            gpu_last: None,
            gpu_by_luid: HashMap::new(),
            gpu_at: Instant::now(),
            cards: None,
            cpu_heat: None,
            cpu_read: None,
            gpu_heat_at: None,
            heat_file,
            apps: Vec::new(),
            apps_at: None,
        }
    }

    /// Dereceyi gösteren kalmadı: sıcaklık sayaçları bırakılır, ekran kartı sonraki sefer yeniden seçilir.
    fn stop_temps(&mut self) {
        (self.cpu_read, self.gpu_heat_at) = (None, None);
        if let Some(heat) = self.cpu_heat.take() {
            heat.close();
        }
        if let Some(cards) = self.cards.as_mut() {
            cards.leave_rail();
        }
    }

    fn sample(&mut self, with_apps: bool, extra: Extra) -> Option<SystemLoad> {
        let (query, cpu_counter) = self.cpu.as_ref()?;
        query.collect();
        let cpu = value(*cpu_counter).unwrap_or(0.0).clamp(0.0, 100.0);
        if let Some((q, c)) = self.gpu.as_ref()
            && (self.gpu_last.is_none() || self.gpu_at.elapsed() >= GPU_EVERY)
            && q.collect()
        {
            let flat = flatten(&array(*c, PDH_FMT_DOUBLE));
            let flat: Vec<(&str, f64)> = flat.iter().map(|(n, v)| (n.as_str(), *v)).collect();
            self.gpu_last = Some(gpu_percent_from(&flat));
            self.gpu_by_luid = gpu_by_luid_from(&flat);
            self.gpu_at = Instant::now();
        }
        let gpu = self.gpu.as_ref().and(self.gpu_last);
        let (ram_used_gb, ram_total_gb) = memory();
        let temps = if let Extra::Cards(temps) = extra { temps } else { Temps::Off };
        let gpus = match extra {
            Extra::Cards(_) => {
                let ask = match temps {
                    Temps::Off => gpu::Ask::Nothing,
                    _ if !temps.due(self.gpu_heat_at.map(|at| at.elapsed()), false) => gpu::Ask::Last,
                    Temps::Live => gpu::Ask::Same,
                    _ => gpu::Ask::Choose,
                };
                if matches!(ask, gpu::Ask::Same | gpu::Ask::Choose) {
                    self.gpu_heat_at = Some(Instant::now());
                }
                self.cards.get_or_insert_with(gpu::Cards::open).read(&self.gpu_by_luid, ask)
            }
            Extra::Wait => Vec::new(),
            Extra::Off => {
                self.cards = None;
                Vec::new()
            }
        };
        if temps.due(self.cpu_read.map(|(at, _)| at.elapsed()), matches!(self.cpu_read, Some((_, Err(NoTemp::Searching))))) {
            let zones = self.cpu_heat.get_or_insert_with(|| zones::CpuHeat::open(self.heat_file.clone()));
            self.cpu_read = Some((Instant::now(), zones.read(cpu).or_else(hwinfo::read)));
        }
        let cpu_read = self.cpu_read.filter(|_| temps != Temps::Off).map(|(_, read)| read);
        let cpu_name = self.cpu_heat.as_ref().filter(|_| temps != Temps::Off).and_then(zones::CpuHeat::name);
        let cpu_heat = cpu_read.and_then(Result::ok);

        let top_apps = if with_apps {
            if self.apps_at.is_none_or(|at| at.elapsed() >= APPS_EVERY) {
                self.apps = top_apps_from(&process_memory().iter().map(|(n, b)| (n.as_str(), *b)).collect::<Vec<_>>(), 6);
                self.apps_at = Some(Instant::now());
            }
            self.apps.clone()
        } else {
            self.apps_at = None;
            self.apps = Vec::new();
            Vec::new()
        };
        Some(SystemLoad {
            cpu,
            cpu_temp: cpu_heat.map(|h| h.degrees),
            cpu_hot: cpu_heat.is_some_and(|h| h.hot),
            cpu_no_temp: cpu_read.and_then(Result::err),
            cpu_name,
            ram_used_gb,
            ram_total_gb,
            gpu,
            gpus,
            top_apps,
            demo: false,
        })
    }
}

/// Her sürecin adı ("chrome", .exe'siz) ve özel belleği (bayt). Açılamayan (korumalı) süreçler atlanır.
fn process_memory() -> Vec<(String, i64)> {
    let mut out = Vec::new();
    let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else { return out };
    let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    let mut more = unsafe { Process32FirstW(snapshot, &mut entry) }.is_ok();
    while more {
        if entry.th32ProcessID != 0
            && let Ok(handle) = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, entry.th32ProcessID) }
        {
            let mut counters = PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
            let ok = unsafe {
                GetProcessMemoryInfo(handle, (&raw mut counters).cast::<PROCESS_MEMORY_COUNTERS>(), counters.cb)
            }
            .is_ok();
            unsafe {
                let _ = CloseHandle(handle);
            }
            if ok {
                let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
                out.push((process_base(&String::from_utf16_lossy(&entry.szExeFile[..len])), counters.PrivateUsage as i64));
            }
        }
        more = unsafe { Process32NextW(snapshot, &mut entry) }.is_ok();
    }
    unsafe {
        let _ = CloseHandle(snapshot);
    }
    out
}

/// "Chrome.EXE" → "Chrome" (PDH örnek adlarıyla aynı biçim).
fn process_base(exe: &str) -> String {
    match exe.len().checked_sub(4) {
        Some(cut) if exe.is_char_boundary(cut) && exe[cut..].eq_ignore_ascii_case(".exe") => exe[..cut].to_owned(),
        _ => exe.to_owned(),
    }
}

fn value(counter: PDH_HCOUNTER) -> Option<f64> {
    let mut out = PDH_FMT_COUNTERVALUE::default();
    let status = unsafe { PdhGetFormattedCounterValue(counter, PDH_FMT(PDH_FMT_DOUBLE.0 | PDH_FMT_NOCAP100), None, &mut out) };
    (status == 0 && out.CStatus == 0).then_some(unsafe { out.Anonymous.doubleValue })
}

enum Num {
    F(f64),
    I(i64),
}

fn array(counter: PDH_HCOUNTER, format: PDH_FMT) -> Vec<(String, Num)> {
    let format = PDH_FMT(format.0 | PDH_FMT_NOCAP100);
    let (mut size, mut count) = (0u32, 0u32);
    if unsafe { PdhGetFormattedCounterArrayW(counter, format, &mut size, &mut count, None) } != PDH_MORE_DATA || size == 0 {
        return Vec::new();
    }
    // 8 bayt hizalı tampon: öğeler ve ad metinleri aynı blokta.
    let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
    let items = buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
    if unsafe { PdhGetFormattedCounterArrayW(counter, format, &mut size, &mut count, Some(items)) } != 0 {
        return Vec::new();
    }
    let items = unsafe { std::slice::from_raw_parts(items, count as usize) };
    items
        .iter()
        .filter(|item| item.FmtValue.CStatus == 0)
        .map(|item| {
            let name = unsafe { item.szName.to_string() }.unwrap_or_default();
            let num = if format.0 & PDH_FMT_LARGE.0 != 0 {
                Num::I(unsafe { item.FmtValue.Anonymous.largeValue })
            } else {
                Num::F(unsafe { item.FmtValue.Anonymous.doubleValue })
            };
            (name, num)
        })
        .collect()
}

/// "pid_1234_luid_0x..._phys_0_eng_3_engtype_3D" → motor anahtarı "luid_..._eng_3_engtype_3D".
pub fn gpu_percent_from(samples: &[(&str, f64)]) -> f64 {
    let mut engines: HashMap<&str, f64> = HashMap::new();
    for (name, value) in samples {
        let key = name.find("luid_").map(|i| &name[i..]).unwrap_or(name);
        *engines.entry(key).or_default() += value;
    }
    engines.values().copied().fold(0.0, f64::max).clamp(0.0, 100.0)
}

fn flatten(samples: &[(String, Num)]) -> Vec<(String, f64)> {
    samples
        .iter()
        .map(|(n, v)| (n.clone(), match v {
            Num::F(f) => *f,
            Num::I(i) => *i as f64,
        }))
        .collect()
}

/// "pid_10_luid_0x00000000_0x0000d6a3_phys_0_eng_0_engtype_3D" → "0x00000000_0x0000d6a3" (küçük harf).
fn luid_of(counter_name: &str) -> Option<String> {
    let rest = &counter_name[counter_name.find("luid_")? + 5..];
    let end = rest.find("_phys").unwrap_or(rest.len());
    Some(rest[..end].to_ascii_lowercase())
}

/// Kart başına: o kartın motorları süreçler üzerinden toplanır, en yüksek motor alınır.
pub fn gpu_by_luid_from(samples: &[(&str, f64)]) -> HashMap<String, f64> {
    let mut engines: HashMap<(String, &str), f64> = HashMap::new();
    for (name, value) in samples {
        let Some(luid) = luid_of(name) else { continue };
        let engine = name.find("_eng_").map(|i| &name[i..]).unwrap_or("");
        *engines.entry((luid, engine)).or_default() += value;
    }
    let mut out: HashMap<String, f64> = HashMap::new();
    for ((luid, _), value) in engines {
        let slot = out.entry(luid).or_default();
        *slot = slot.max(value.clamp(0.0, 100.0));
    }
    out
}

/// Süreç örneklerini ada göre toplar ("chrome", "chrome#1"…), en çok bellek kullanan `limit` tanesi.
pub fn top_apps_from(samples: &[(&str, i64)], limit: usize) -> Vec<AppUsage> {
    // Uygulama sayılmayan sistem süreçleri. svchost onlarca ayrı hizmetin toplamıdır; tek satırda yanıltır.
    const HIDDEN: &[&str] = &[
        "_Total",
        "Idle",
        "System",
        "Registry",
        "Secure System",
        "Memory Compression",
        "vmmem",
        "vmmemWSL",
        "svchost",
        "csrss",
        "lsass",
        "services",
        "smss",
        "wininit",
        "winlogon",
        "fontdrvhost",
    ];
    let mut totals: HashMap<String, i64> = HashMap::new();
    for (name, bytes) in samples {
        let base = name.split('#').next().unwrap_or(name);
        if base.is_empty() || HIDDEN.iter().any(|h| base.eq_ignore_ascii_case(h)) {
            continue;
        }
        *totals.entry(base.to_owned()).or_default() += bytes;
    }
    let mut list: Vec<(String, i64)> = totals.into_iter().collect();
    list.sort_by_key(|(_, bytes)| std::cmp::Reverse(*bytes));
    list.into_iter()
        .take(limit)
        .map(|(name, bytes)| AppUsage { name: display_name(&name), ram_mb: (bytes as f64 / (1024.0 * 1024.0) * 10.0).round() / 10.0 })
        .collect()
}

/// Bilinen süreç adlarına okunur ad; diğerlerinde ilk harf büyük.
fn display_name(process: &str) -> String {
    let known = [
        ("chrome", "Google Chrome"),
        ("msedge", "Microsoft Edge"),
        ("opera", "Opera"),
        ("firefox", "Firefox"),
        ("code", "Visual Studio Code"),
        ("spotify", "Spotify"),
        ("discord", "Discord"),
        ("explorer", tr("Dosya Gezgini")),
        ("msedgewebview2", "WebView2"),
        ("claude", "Claude"),
        ("codex", "Codex"),
        ("devenv", "Visual Studio"),
        ("steam", "Steam"),
        ("unity", "Unity"),
        ("msmpeng", "Microsoft Defender"),
        ("searchhost", tr("Windows Arama")),
        ("ms-teams", "Microsoft Teams"),
        ("onedrive", "OneDrive"),
        ("whatsapp", "WhatsApp"),
        ("telegram", "Telegram"),
        ("obs64", "OBS Studio"),
        ("zodyvel", "Zodyvel"),
    ];
    let lower = process.to_ascii_lowercase();
    if let Some((_, name)) = known.iter().find(|(k, _)| lower == *k) {
        return (*name).to_owned();
    }
    let mut chars = process.chars();
    chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default()
}

fn memory() -> (f64, f64) {
    let mut status = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    if unsafe { GlobalMemoryStatusEx(&mut status) }.is_err() {
        return (0.0, 0.0);
    }
    let total = status.ullTotalPhys as f64;
    let used = total - status.ullAvailPhys as f64;
    ((used / GIB * 10.0).round() / 10.0, (total / GIB * 10.0).round() / 10.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_menu_is_measured_only_while_open_and_shown() {
        assert!(menu_wanted(MENU, true) && menu_wanted(MENU | 1, true));
        assert!(!menu_wanted(MENU, false), "menü kapandı");
        assert!(!menu_wanted(1 | 2 | 4 | 8, true), "kart eklenmemiş");
    }

    #[test]
    fn desktop_temperatures_are_read_every_ten_seconds() {
        let secs = |n| Some(Duration::from_secs(n));
        assert!(Temps::Slow.due(None, false), "ilk ölçüm beklemez");
        assert!(!Temps::Slow.due(secs(8), false) && Temps::Slow.due(secs(10), false));
        assert!(Temps::Slow.due(secs(2), true), "bölge aranırken her ölçüm");
        assert!(Temps::Live.due(secs(1), false), "çekmece açıkken her ölçüm");
        for off in [Temps::Off, Temps::Keep] {
            assert!(!off.due(None, true) && !off.due(secs(60), false), "gösteren ya da gören yok");
        }
    }

    #[test]
    fn only_the_drawer_and_the_desktop_can_ask_for_temperatures() {
        assert_eq!(with_window(0, DESKTOP, true, true), DESKTOP | DESKTOP_TEMPS);
        assert_eq!(with_window(DESKTOP | DESKTOP_TEMPS | DRAWER | TEMPS, DESKTOP, true, false), DESKTOP | DRAWER | TEMPS, "çekmeceninki kalır");
        assert_eq!(with_window(DESKTOP | DESKTOP_TEMPS | DRAWER | TEMPS, DRAWER, false, false), DESKTOP | DESKTOP_TEMPS, "masaüstününki kalır");
        assert_eq!(with_window(DESKTOP | DESKTOP_TEMPS, DESKTOP, false, true), 0, "widget kaldırıldı");
        assert_eq!(with_window(0, DRAWER, true, true), DRAWER | TEMPS);
        assert_eq!(with_window(1 | DRAWER | TEMPS, DRAWER, true, false), 1 | DRAWER, "çekmece başka görünüme geçti");
        assert_eq!(with_window(1 | DRAWER | TEMPS, DRAWER, false, true), 1, "çekmece kapandı");
        assert_eq!(with_window(0, MENU, true, true), MENU, "başka pencere isteyemez");
        assert_eq!(with_window(DRAWER | TEMPS | MENU, MENU, false, false), DRAWER | TEMPS, "başka pencere kapatamaz");
    }

    #[test]
    fn temperature_fields_are_sent_only_when_read() {
        let gpu = GpuInfo {
            name: "Kart".into(),
            util: 1.5,
            vram_used_gb: 1.0,
            vram_total_gb: 4.0,
            temp: None,
            hot: false,
            no_temp: None,
            rail: false,
        };
        let load = SystemLoad {
            cpu: 5.5,
            cpu_temp: None,
            cpu_hot: false,
            cpu_no_temp: None,
            cpu_name: None,
            ram_used_gb: 1.5,
            ram_total_gb: 2.0,
            gpu: None,
            gpus: vec![gpu.clone()],
            top_apps: Vec::new(),
            demo: false,
        };
        assert_eq!(
            serde_json::to_string(&load).unwrap(),
            r#"{"cpu":5.5,"ramUsedGb":1.5,"ramTotalGb":2.0,"gpu":null,"gpus":[{"name":"Kart","util":1.5,"vramUsedGb":1.0,"vramTotalGb":4.0}],"topApps":[],"demo":false}"#
        );
        let gpus = vec![GpuInfo { temp: Some(61), hot: true, rail: true, ..gpu }];
        let load = SystemLoad { cpu_temp: Some(95), cpu_hot: true, cpu_name: Some("İşlemci".into()), gpus, ..load };
        let json = serde_json::to_value(&load).unwrap();
        assert!(json["cpuTemp"] == 95 && json["cpuHot"] == true && json["cpuName"] == "İşlemci", "{json}");
        let card = &json["gpus"][0];
        assert!(card["temp"] == 61 && card["hot"] == true && card["rail"] == true, "{card}");
        let asleep = GpuInfo { no_temp: Some(NoTemp::Asleep), ..load.gpus[0].clone() };
        let load = SystemLoad { cpu_no_temp: Some(NoTemp::Searching), gpus: vec![asleep], ..load };
        let json = serde_json::to_value(&load).unwrap();
        assert!(json["cpuNoTemp"] == "searching" && json["gpus"][0]["noTemp"] == "asleep", "{json}");
        assert_eq!(serde_json::to_value(NoTemp::Missing).unwrap(), "missing");
    }

    #[test]
    fn away_after_a_minute_without_input_or_when_locked() {
        assert!(!is_away(0, false));
        assert!(!is_away(AWAY_MS - 1, false));
        assert!(is_away(AWAY_MS, false));
        assert!(is_away(0, true));
    }

    #[test]
    fn gpu_uses_busiest_engine_summed_over_processes() {
        let samples = [
            ("pid_10_luid_0x0_0x1_phys_0_eng_0_engtype_3D", 20.0),
            ("pid_11_luid_0x0_0x1_phys_0_eng_0_engtype_3D", 15.0),
            ("pid_10_luid_0x0_0x1_phys_0_eng_3_engtype_VideoDecode", 30.0),
        ];
        assert_eq!(gpu_percent_from(&samples), 35.0);
        assert_eq!(gpu_percent_from(&[]), 0.0);
        assert_eq!(gpu_percent_from(&[("pid_1_luid_x_eng_0_engtype_3D", 180.0)]), 100.0);
    }

    #[test]
    fn gpu_per_adapter_is_split_by_luid() {
        let samples = [
            ("pid_10_luid_0x00000000_0x0000d6a3_phys_0_eng_0_engtype_3D", 20.0),
            ("pid_11_luid_0x00000000_0x0000d6a3_phys_0_eng_0_engtype_3D", 15.0),
            ("pid_10_luid_0x00000000_0x0000d6a3_phys_0_eng_1_engtype_3D", 5.0),
            ("pid_10_luid_0x00000000_0x0000AAAA_phys_0_eng_0_engtype_3D", 7.0),
        ];
        let by = gpu_by_luid_from(&samples);
        assert_eq!(by["0x00000000_0x0000d6a3"], 35.0);
        assert_eq!(by["0x00000000_0x0000aaaa"], 7.0);
        assert_eq!(luid_of("nonsense"), None);
    }

    #[test]
    fn apps_are_grouped_by_process_name() {
        let mb = 1024 * 1024;
        let samples = [
            ("chrome", 300 * mb),
            ("chrome#1", 200 * mb),
            ("code", 400 * mb),
            ("_Total", 9000 * mb),
            ("Idle", 0),
            ("Memory Compression", 800 * mb),
            ("notepad", 10 * mb),
        ];
        let top = top_apps_from(&samples, 2);
        assert_eq!(top.len(), 2);
        assert_eq!(top[0].name, "Google Chrome");
        assert_eq!(top[0].ram_mb, 500.0);
        assert_eq!(top[1].name, "Visual Studio Code");
    }

    /// Bu bilgisayarın gerçek sayaçlarını okur (Windows'a özgü proje).
    #[test]
    fn real_counters_are_readable() {
        let mut sampler = Sampler::new(None);
        std::thread::sleep(Duration::from_millis(500));
        let load = sampler.sample(true, Extra::Cards(Temps::Live)).expect("PDH sorgusu açılmalı");
        println!(
            "cpu=%{:.1} ram={}/{} GB gpu={:?} uygulamalar={:?}",
            load.cpu,
            load.ram_used_gb,
            load.ram_total_gb,
            load.gpu.map(|g| (g * 10.0).round() / 10.0),
            load.top_apps.iter().map(|a| format!("{} {} MB", a.name, a.ram_mb)).collect::<Vec<_>>()
        );
        assert!((0.0..=100.0).contains(&load.cpu));
        assert!(load.ram_total_gb > 0.5);
        println!("işlemci={:?} {:?}° {:?} gpus={:?}", load.cpu_name, load.cpu_temp, load.cpu_no_temp, load.gpus);
        assert_ne!(load.cpu_temp.is_some(), load.cpu_no_temp.is_some(), "derece yoksa nedeni var");
        assert_eq!(load.gpus.iter().filter(|g| g.rail).count(), load.gpus.len().min(1), "rayda tek kart");
        assert!(!load.top_apps.is_empty());
    }

    #[test]
    fn memory_is_sane() {
        let (used, total) = memory();
        assert!(total > 0.5 && used > 0.0 && used <= total);
    }
}
