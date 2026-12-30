//! Sistem yükü modülü: Görev Yöneticisi ile aynı ölçüler.
//!
//! - CPU: "% Processor Utility" (Görev Yöneticisi bunu gösterir; yoksa "% Processor Time").
//! - RAM: kullanımdaki bellek = toplam − kullanılabilir.
//! - GPU: 3D motorlarının süreçler üzerinden toplamı; en yüksek motor. Yalnız `engtype_3D` örnekleri açılır
//!   (joker sayaç yüzlerce örnek açıp her toplamada 10–50 ms CPU yiyordu, 1-P1-07); en çok 2 sn'de bir.
//! - Uygulamalar: süreç adına göre gruplanmış özel bellek (ToolHelp + `GetProcessMemoryInfo`, PDH yok), 5 sn'de bir.
//!
//! - GPU kartları (W5, yalnız masaüstü widget'ı görünürken): kart başına 3D kullanımı (luid ile eşlenir) ve VRAM
//!   (DXGI `QueryVideoMemoryInfo`). Sıcaklık yok: sürücü/yönetici izni olmadan güvenilir okunmuyor.
//!
//! Örnekleme yalnız ada ya da sistem widget'ı bu bilgileri gösterirken yapılır (`system_watch`, `widgets_system`); diğer zamanlarda iş
//! parçacığı uyur ve hiçbir sayaç okunmaz. Sayaç adları İngilizce eklenir: Türkçe Windows'ta da çalışır.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;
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
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_QUERY_VIDEO_MEMORY_INFO, IDXGIAdapter3,
    IDXGIFactory1,
};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::core::Interface;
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
    pub vram_used_gb: f64,
    pub vram_total_gb: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemLoad {
    pub cpu: f64,
    pub ram_used_gb: f64,
    pub ram_total_gb: f64,
    pub gpu: Option<f64>,
    /// Kart başına ayrıntı: yalnız masaüstü widget'ı görünürken doldurulur (ada payload'ı değişmez).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gpus: Vec<GpuInfo>,
    pub top_apps: Vec<AppUsage>,
    pub demo: bool,
}

/// `SystemHub::widgets` içinde Başlat menüsünün biti.
const MENU: u8 = 16;
/// Dock'un Sistem panelinin biti.
const PANEL: u8 = 32;

pub struct SystemHub {
    /// 0: kimse bakmıyor · 1: CPU/RAM/GPU · 2: + en çok bellek kullanan uygulamalar
    watch: AtomicU8,
    /// Sistem widget'ı görünür mü: bit 1 masaüstü penceresi, bit 2 çekmece (W5), 4 ve 8 dock, 16 Başlat menüsü, 32 Dock paneli.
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
/// Kart yokken ya da pencere gizliyken ölçüm yapılmaz; modül kapalıysa hiç yapılmaz.
#[tauri::command]
pub fn widgets_system(window: WebviewWindow, hub: State<'_, Arc<SystemHub>>, on: bool) {
    let bit = match window.label() {
        crate::widgets::LABEL => 1u8,
        crate::widgets::DRAWER => 2u8,
        // Dock karosu: ana dock ve diğer ekranlar ayrı (biri çekilince öbürünün ölçümü durmasın).
        crate::dock::LABEL => 4u8,
        crate::start::LABEL => MENU,
        crate::dock::FLYOUT => PANEL,
        label if crate::dock::is_dock(label) => 8u8,
        _ => return,
    };
    if on {
        hub.widgets.fetch_or(bit, Ordering::SeqCst);
    } else {
        hub.widgets.fetch_and(!bit, Ordering::SeqCst);
    }
    hub.worker.unpark();
}

/// Bir widget penceresi var VE sistem kartını gösteriyor VE sistem modülü açık.
fn widget_wanted(app: &AppHandle, hub: &SystemHub) -> bool {
    let mask = hub.widgets.load(Ordering::SeqCst);
    if mask == 0 || !crate::settings::current(app).modules.system {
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
    (mask & 2 != 0 && app.get_webview_window(crate::widgets::DRAWER).is_some_and(|w| w.is_visible().unwrap_or(false)))
        || (mask & 12 != 0 && !crate::dock::tile_labels(app).is_empty())
        || menu_wanted(mask, crate::start::is_open())
        || (mask & PANEL != 0 && crate::dock::panel_open("system"))
}

fn desktop_wanted(app: &AppHandle, mask: u8) -> bool {
    mask & 1 != 0 && app.get_webview_window(crate::widgets::LABEL).is_some()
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
            sampler = Some(Sampler::new());
            thread::sleep(Duration::from_millis(300));
        }
        let full = island_level >= 2;
        let widget_due = widget_on && widget_at.is_none_or(|at| at.elapsed() >= Duration::from_millis(1900));
        if let Some(load) = sampler.as_mut().and_then(|s| s.sample(full, widget_due)) {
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

struct Sampler {
    cpu: Option<(Query, PDH_HCOUNTER)>,
    gpu: Option<(Query, PDH_HCOUNTER)>,
    gpu_last: Option<f64>,
    /// Kart başına en yüksek 3D motoru (luid anahtarlı, küçük harf).
    gpu_by_luid: HashMap<String, f64>,
    gpu_at: Instant,
    /// DXGI kartları: yalnız widget istediğinde bir kez sayılır.
    adapters: Option<Vec<GpuAdapter>>,
    apps: Vec<AppUsage>,
    apps_at: Option<Instant>,
}

impl Sampler {
    fn new() -> Self {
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
        Self { cpu, gpu, gpu_last: None, gpu_by_luid: HashMap::new(), gpu_at: Instant::now(), adapters: None, apps: Vec::new(), apps_at: None }
    }

    fn sample(&mut self, with_apps: bool, with_gpus: bool) -> Option<SystemLoad> {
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
        let gpus = if with_gpus {
            let adapters = self.adapters.get_or_insert_with(list_adapters);
            let mut gpus: Vec<GpuInfo> = adapters.iter().filter_map(|a| a.info(&self.gpu_by_luid)).collect();
            gpus.sort_by(|a, b| b.util.total_cmp(&a.util));
            gpus
        } else {
            self.adapters = None;
            Vec::new()
        };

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
        Some(SystemLoad { cpu, ram_used_gb, ram_total_gb, gpu, gpus, top_apps, demo: false })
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

struct GpuAdapter {
    name: String,
    luid: String,
    adapter: IDXGIAdapter3,
    dedicated: u64,
}

impl GpuAdapter {
    fn info(&self, util: &HashMap<String, f64>) -> Option<GpuInfo> {
        let mut mem = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
        unsafe { self.adapter.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut mem) }.ok()?;
        // Ayrı kartta VRAM = ayrılmış bellek; tümleşik kartta paylaşılan bellek bütçesi.
        let total = if self.dedicated >= 512 * 1024 * 1024 { self.dedicated } else { mem.Budget };
        let gb = |bytes: u64| (bytes as f64 / GIB * 10.0).round() / 10.0;
        Some(GpuInfo {
            name: self.name.clone(),
            util: util.get(&self.luid).copied().unwrap_or(0.0),
            vram_used_gb: gb(mem.CurrentUsage),
            vram_total_gb: gb(total.max(mem.CurrentUsage)),
        })
    }
}

/// Yazılım (Microsoft Basic Render) kartları dışında DXGI kartları. Hata olursa boş liste: widget yalnız CPU/RAM gösterir.
fn list_adapters() -> Vec<GpuAdapter> {
    let mut out = Vec::new();
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else { return out };
    let mut index = 0;
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(index) } {
        index += 1;
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else { continue };
        if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
            continue;
        }
        let Ok(adapter3) = adapter.cast::<IDXGIAdapter3>() else { continue };
        let len = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
        out.push(GpuAdapter {
            name: String::from_utf16_lossy(&desc.Description[..len]).trim().to_owned(),
            luid: format!("0x{:08x}_0x{:08x}", desc.AdapterLuid.HighPart as u32, desc.AdapterLuid.LowPart),
            adapter: adapter3,
            dedicated: desc.DedicatedVideoMemory as u64,
        });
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
        let mut sampler = Sampler::new();
        std::thread::sleep(Duration::from_millis(500));
        let load = sampler.sample(true, true).expect("PDH sorgusu açılmalı");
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
        println!("gpus={:?}", load.gpus);
        assert!(!load.top_apps.is_empty());
    }

    #[test]
    fn memory_is_sane() {
        let (used, total) = memory();
        assert!(total > 0.5 && used > 0.0 && used <= total);
    }
}
