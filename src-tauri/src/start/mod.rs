//! Başlat menüsü (deneme, varsayılan kapalı): Windows tuşu tek başına basılınca Windows'unki yerine bizim pencere.
//!
//! - Kapalıyken kanca, iş parçacığı ve pencere yok (`configure`). Tuşu `winkey` yakalar.
//! - Pencere ilk açılışta kurulur, sonra gizli tutulur; `REST_BEFORE_TRIM` dinlenince WebView2 belleği kısılır.
//! - Kapatanlar: ikinci Win basışı, Esc, dışarı tıklama, odak kaybı. Kapanırken arayüz kartı kaydırır, pencere
//!   `LEAVE` sonra gizlenir; odak hemen geri verilir.
//! - Yer ve iki görünüm `place.rs`'te. Yüzen Dock açıksa menü z sırasında hep onun altında durur (`under_dock`).
//! - Cam: adadaki yol (island_glass.rs). Pencere görünmeden önce kartın arkasındaki ekran küçük bir örnek olarak
//!   alınır; yalnız bellekte durur, arayüz alınca bırakılır. Düz zeminde ekran hiç okunmaz.
//! - Windows'un menüsü duruyor: tam ekran uygulama öndeyken, Ctrl+Esc'te, görev çubuğundaki düğmede ve Zodyvel
//!   kapalıyken o açılır.
//! - Ölçüm: ayrıntılı kayıt açıkken her açılışın süresi ve odağı `debug.log`'a yazılır (yazılan metin ve tuş yok).

pub(crate) mod apps;
mod cards;
pub(crate) mod files;
mod place;
mod projects;
mod tiles;

use std::sync::Mutex;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::lang::tr;
use crate::display::{self, Mode};
use crate::dock::power::{self, Power};
use crate::win::{self, Hwnd, Rect};
use crate::winkey::{self, Lone};
use crate::{debuglog, island, settings};

pub use apps::*;
pub use cards::*;
pub use files::*;
pub use place::DockSpace;
pub use projects::*;
pub use tiles::*;

pub const LABEL: &str = "start";
/// Kapanış hareketinin süresi (src/start/Start.svelte CLOSE_MS) ve küçük bir pay; Hareket "Kapalı"da beklenmez.
const LEAVE: Duration = Duration::from_millis(220);
/// Cam örneği bu oranda küçültülür (bulanıklaşacağı için ayrıntı gerekmez).
const DOWN: i32 = 12;
/// Açıkken dışarı tıklamaya bakma aralığı (Dock ve ada odak almadığı için odak kaybı yetmez).
const OPEN_TICK: Duration = Duration::from_millis(30);
/// Bu kadar kapalı kalınca WebView2 belleği kısılır (adadakiyle aynı).
const REST_BEFORE_TRIM: Duration = Duration::from_secs(90);
/// Dock'taki düğmeye basan farenin inişi menüyü kapattıysa aynı tıklama yeniden açmasın.
const JUST_CLOSED: Duration = Duration::from_millis(450);

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct StartPrefs {
    /// Windows tuşu bizim menüyü açar (varsayılan kapalı).
    pub enabled: bool,
    /// Görünüm: "island" (Alttan ada, varsayılan) ya da "band" (Bant). Bilinmeyen değer "island" olur.
    pub look: String,
    /// Sabitlenen uygulamalar, sırasıyla. Hiç yazılmadıysa ilk açılışta önerilenler konur (`start_pins_seed`).
    pub pins: Option<Vec<Pin>>,
    /// Projeler sekmesi: projeyle birlikte açılacak uygulamalar.
    pub projects: Vec<ProjectApps>,
    /// Başlat sekmesinin ve Bandın kenarlarının widget'ları.
    #[serde(deserialize_with = "tiles::lenient")]
    pub widgets: StartWidgets,
}

impl StartPrefs {
    /// Widget Başlat menüsünde duruyor mu (`parts::sync`). Hiç düzenlenmemiş alan önerileri gösterir.
    pub fn uses(&self, id: &str) -> bool {
        let w = &self.widgets;
        self.enabled && [&w.island, &w.left, &w.right].into_iter().any(|list| list.as_ref().map_or(matches!(id, "todos" | "music" | "calendar"), |tiles| tiles.iter().any(|t| t.id == id)))
    }
}

impl Default for StartPrefs {
    fn default() -> Self {
        Self { enabled: false, look: "island".into(), pins: None, projects: Vec::new(), widgets: StartWidgets::default() }
    }
}

impl StartPrefs {
    pub fn sanitize(&mut self) {
        if !matches!(self.look.as_str(), "island" | "band") {
            self.look = Self::default().look;
        }
        self.pins = self.pins.take().map(clean_pins);
        self.projects = clean_projects(std::mem::take(&mut self.projects));
        self.widgets = std::mem::take(&mut self.widgets).clean();
    }
}

#[derive(Clone, Copy, Debug)]
enum Msg {
    Key(Lone),
    /// Dock'taki Başlat düğmesi.
    Button(Instant),
    /// Arayüz kapattı; `restore`: odak önceki pencereye döner (Esc).
    Close { restore: bool },
    /// Açılışın ilk karesi çizildi.
    Frame(Instant),
    /// Açılıştan kısa süre sonra yazı kutusu odakta mı.
    Focus(bool),
    Quit,
}

struct Running {
    tx: Sender<Msg>,
    key: winkey::LoneKey,
}

static RUNNING: Mutex<Option<Running>> = Mutex::new(None);

fn running() -> std::sync::MutexGuard<'static, Option<Running>> {
    RUNNING.lock().unwrap_or_else(|p| p.into_inner())
}

/// Ayar: açılınca kanca ve iş parçacığı kurulur, kapanınca ikisi de biter ve pencere yok edilir.
pub fn configure(app: &AppHandle, enabled: bool) {
    let mut run = running();
    if !enabled {
        if let Some(Running { tx, key }) = run.take() {
            drop(key);
            let _ = tx.send(Msg::Quit);
        }
        return;
    }
    if run.is_some() {
        return;
    }
    let (tx, rx) = channel();
    let menu = Menu::new(app.clone());
    if std::thread::Builder::new().name("zodyvel-start".into()).spawn(move || menu.run(rx)).is_err() {
        return;
    }
    let keys = tx.clone();
    let on = move |key| {
        let _ = keys.send(Msg::Key(key));
    };
    match winkey::lone(on) {
        Some(key) => *run = Some(Running { tx, key }),
        None => {
            let _ = tx.send(Msg::Quit);
            debuglog::line("başlat menüsü: kanca kurulamadı");
        }
    }
}

fn send(msg: Msg) -> bool {
    running().as_ref().is_some_and(|run| run.tx.send(msg).is_ok())
}

/// Dock'taki Başlat düğmesi. Modül kapalıysa `false`: çağıran Windows'unkini açar.
pub fn button() -> bool {
    send(Msg::Button(Instant::now()))
}

/// Menü kendini kapattı (Esc, odak kaybı).
#[tauri::command]
pub fn start_close(restore: bool) {
    send(Msg::Close { restore });
}

/// Ölçüm: açılışın ilk karesi çizildi.
#[tauri::command]
pub fn start_frame() {
    send(Msg::Frame(Instant::now()));
}

/// Ölçüm: yazı kutusu odakta mı.
#[tauri::command]
pub fn start_focus(focused: bool) {
    send(Msg::Focus(focused));
}

/// Açılışın görünümü (arayüze gider).
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    #[serde(flatten)]
    frame: place::Frame,
    /// Cam zemin (Görünüm › Ada zemini).
    glass: bool,
    /// Yeni cam örneği var (`start_shot`); yoksa arayüz elindekini kullanır.
    shot: bool,
    /// Dock kullanımda: güç menüsünde "Dock'u kapat" görünür.
    dock_on: bool,
    /// Güç menüsünde "Hazırda beklet" var: Dock'un güç paneliyle aynı koşul, her açılışta okunur.
    hibernate: bool,
}

static VIEW: Mutex<Option<View>> = Mutex::new(None);
/// Alınmayı bekleyen cam örneği: en ve boy (u32, küçük uçlu), sonra RGBA.
static SHOT: Mutex<Vec<u8>> = Mutex::new(Vec::new());
/// Açık menünün penceresi; kapalıyken 0.
static OPEN: AtomicIsize = AtomicIsize::new(0);
/// Menünün altında duracağı Dock penceresi; yoksa 0.
static DOCK: AtomicIsize = AtomicIsize::new(0);

fn lock<T>(slot: &'static Mutex<T>) -> std::sync::MutexGuard<'static, T> {
    slot.lock().unwrap_or_else(|p| p.into_inner())
}

/// Bu pencere açık duran Başlat menüsü mü. Dock, Windows'un menüsünde olduğu gibi bunda da dışarı çıkar.
pub fn is_menu(raw: isize) -> bool {
    raw != 0 && OPEN.load(Ordering::Acquire) == raw
}

/// Menü şu an açık mı.
pub fn is_open() -> bool {
    OPEN.load(Ordering::Acquire) != 0
}

/// Menü kapandı: uygulama dizini ve dosya listesi bellekten bırakılır.
fn release() {
    apps::release_apps();
    files::release_files();
}

/// Güç menüsünün seçimi (arayüz: src/start/PowerMenu.svelte): Dock'un güç panelinin yolu, zorla kapatma yok. Oturumu
/// kapatma, yeniden başlatma ve kapatmanın ikinci tıklaması arayüzde istenir. "dock": Dock kapanır, Windows görev çubuğu gelir (tepsiyle aynı yol, ayar kaydedilir).
#[tauri::command]
pub fn start_power(app: AppHandle, window: WebviewWindow, choice: String) -> Result<(), String> {
    if window.label() != LABEL {
        return Err(tr("Bu pencere güç seçeneklerini kullanamaz.").into());
    }
    apps::enabled(&app)?;
    let power = Power::parse(&choice);
    if power.is_none() && choice != "dock" {
        return Err(tr("Geçersiz seçim.").into());
    }
    // Önce menü: odak önceki pencereye döner, menü Dock'suz kalmaz.
    send(Msg::Close { restore: true });
    let Some(choice) = power else {
        crate::dock::restore_now(&app);
        return Ok(());
    };
    std::thread::Builder::new().name("zodyvel-start-power".into()).spawn(move || power::run(choice)).map(|_| ()).map_err(|_| tr("İş başlatılamadı.").into())
}

/// Pencere ilk kurulurken arayüz açılış olayını kaçırabilir; son görünümü buradan okur.
#[tauri::command]
pub fn start_view() -> Option<View> {
    *lock(&VIEW)
}

/// Cam örneği (ham bayt); bir kez verilir, sonra bellekten silinir.
#[tauri::command]
pub fn start_shot() -> tauri::ipc::Response {
    tauri::ipc::Response::new(std::mem::take(&mut *lock(&SHOT)))
}

/// Cam bu ayarlarda seçili mi: adadaki kuralın aynısı (src/lib/theme.ts `glass`: Sekmeler ve ondan türeyen Sade).
fn glass_on(look: &settings::Appearance) -> bool {
    matches!(look.layout.as_str(), "tabs" | "sade") && look.glass
}

/// Kartın arkasındaki ekranın küçük örneği. Pencere görünmeden önce çağrılır.
fn capture(card: Rect) -> bool {
    let (w, h) = (card.right - card.left, card.bottom - card.top);
    if w <= 0 || h <= 0 {
        return false;
    }
    let Some(px) = crate::backdrop::sample(card.left, card.top, w, h) else { return false };
    let (sw, sh, rgba) = crate::island_glass::downscale(&px, w, h, DOWN);
    *lock(&SHOT) = pack(sw, sh, &rgba);
    true
}

fn pack(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    [&w.to_le_bytes()[..], &h.to_le_bytes()[..], rgba].concat()
}

/// Menüyü ne açtı (yalnız ölçüm satırı için).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Source {
    Key,
    /// Başka bir program gönderdi (Mouse without Borders, uzak masaüstü).
    SentKey,
    Dock,
}

/// Bir açılışın ölçümü.
#[derive(Clone, Copy, Debug)]
struct Shot {
    from: Source,
    /// Tuşun bırakıldığı an.
    at: Instant,
    /// Pencere bu açılışta kuruldu.
    first: bool,
    frame: Option<Duration>,
    focus: bool,
}

/// Ölçülen açılışların toplamı (pencerenin kurulduğu ilk açılış ayrı yazılır, süreye katılmaz).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Tally {
    opens: u32,
    focused: u32,
    windows_menu: u32,
    longest_ms: u128,
}

struct Menu {
    app: AppHandle,
    open: bool,
    /// Açılmadan önce öndeki pencere.
    previous: Option<Hwnd>,
    closed_at: Option<Instant>,
    /// Kapanış hareketi sürüyor; pencere bu an gizlenir.
    hide_at: Option<Instant>,
    /// Görünen kartın yeri (dışarı tıklama).
    card: Rect,
    memory_low: bool,
    mouse_was_down: bool,
    shot: Option<Shot>,
    tally: Tally,
}

impl Menu {
    fn new(app: AppHandle) -> Self {
        Self {
            app,
            open: false,
            previous: None,
            closed_at: None,
            hide_at: None,
            card: Rect::default(),
            memory_low: false,
            mouse_was_down: false,
            shot: None,
            tally: Tally::default(),
        }
    }

    fn window(&self) -> Option<WebviewWindow> {
        self.app.get_webview_window(LABEL)
    }

    fn hwnd(&self) -> Option<Hwnd> {
        self.window()?.hwnd().ok().map(Hwnd::new)
    }

    fn run(mut self, rx: Receiver<Msg>) {
        loop {
            // Kapalı ve belleği kısılmışken süresiz uyur.
            let next = match self.wait() {
                None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
                Some(wait) => rx.recv_timeout(wait),
            };
            match next {
                Ok(Msg::Quit) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(msg) => self.on(msg),
                Err(RecvTimeoutError::Timeout) if self.open => self.watch_outside(),
                Err(RecvTimeoutError::Timeout) if self.hide_at.is_some() => self.hide(),
                Err(RecvTimeoutError::Timeout) => self.set_memory_low(true),
            }
        }
        OPEN.store(0, Ordering::Release);
        release();
        *lock(&VIEW) = None;
        lock(&SHOT).clear();
        if let Some(window) = self.window() {
            let _ = window.destroy();
        }
    }

    fn wait(&self) -> Option<Duration> {
        if self.open {
            return Some(OPEN_TICK);
        }
        if let Some(at) = self.hide_at {
            return Some(at.saturating_duration_since(Instant::now()));
        }
        let closed = self.closed_at.filter(|_| !self.memory_low)?;
        Some(REST_BEFORE_TRIM.saturating_sub(closed.elapsed()))
    }

    fn on(&mut self, msg: Msg) {
        match msg {
            // Tuş daha basılıyken: tam ekran varsa ya da Windows'un menüsü (Ctrl+Esc) açıksa Windows'a bırak, ikincisini
            // Windows kapatır. Yoksa belleği geri iste.
            Msg::Key(Lone::Down) => {
                if !self.open && (self.fullscreen() || crate::dock::tuck::shell_panel_front()) {
                    winkey::leave_to_windows();
                } else {
                    self.set_memory_low(false);
                }
            }
            Msg::Key(Lone::Tap { .. }) if self.open => self.close(true),
            Msg::Key(Lone::Tap { at, sent }) => self.open(at, if sent { Source::SentKey } else { Source::Key }),
            Msg::Button(_) if self.open => self.close(true),
            Msg::Button(at) => {
                if self.closed_at.is_none_or(|closed| at.saturating_duration_since(closed) > JUST_CLOSED) {
                    self.open(at, Source::Dock);
                }
            }
            Msg::Close { restore } => self.close(restore),
            Msg::Frame(now) => {
                if let Some(shot) = self.shot.as_mut().filter(|s| s.frame.is_none()) {
                    shot.frame = Some(now.saturating_duration_since(shot.at));
                }
            }
            Msg::Focus(focused) => self.measured(focused),
            Msg::Quit => {}
        }
    }

    /// Öndeki pencere kendi ekranını kaplıyor mu (oyun, video, sunum).
    fn fullscreen(&self) -> bool {
        let Some(front) = win::foreground() else { return false };
        let own = self.hwnd().unwrap_or(Hwnd::new(Default::default()));
        win::monitor_of(front).is_some_and(|monitor| win::fullscreen_on(monitor, own))
    }

    fn set_memory_low(&mut self, low: bool) {
        if self.memory_low != low && self.window().is_some() {
            self.memory_low = low;
            island::set_memory_low_of(&self.app, LABEL, low);
        }
    }

    fn open(&mut self, at: Instant, from: Source) {
        self.set_memory_low(false);
        // Kapanışı sürerken yeniden açıldıysa öndeki pencere bizimki olabilir.
        self.previous = win::foreground().filter(|front| Some(*front) != self.hwnd());
        let first = self.window().is_none();
        let window = match self.window() {
            Some(window) => window,
            None => match build(&self.app) {
                Ok(window) => window,
                Err(error) => return debuglog::line(format!("başlat menüsü: pencere kurulamadı: {error}")),
            },
        };
        // Kapanışı sürerken yeniden açıldı: pencere ekranda, örnek onu da alırdı. Eskisi kullanılır.
        let leaving = self.hide_at.is_some();
        let Some(view) = self.place(&window, leaving) else { return };
        self.hide_at = None;
        *lock(&VIEW) = Some(view);
        if let Some(hwnd) = self.hwnd() {
            OPEN.store(hwnd.raw().0 as isize, Ordering::Release);
        }
        let _ = window.show();
        let _ = window.set_focus();
        // İlk kurulumda sayfa yüklenince görünümü `start_view` ile kendisi okur; bu olayı kaçırması sorun değil.
        let _ = self.app.emit_to(LABEL, "start://open", view);
        crate::dock::front_changed();
        self.open = true;
        self.mouse_was_down = win::left_button_down();
        self.shot = Some(Shot { from, at, first, frame: None, focus: false });
    }

    fn close(&mut self, restore: bool) {
        if !self.open {
            return;
        }
        self.open = false;
        self.closed_at = Some(Instant::now());
        self.shot = None;
        OPEN.store(0, Ordering::Release);
        let previous = self.previous.take();
        if self.window().is_none() {
            return;
        }
        let _ = self.app.emit_to(LABEL, "start://close", ());
        // Menüden sorulan sorunun cevabı artık yansıtılmaz (adadaki sohbet sürer).
        let _ = self.app.emit_to(island::LABEL, "ask://end", ());
        if restore
            && win::foreground() == self.hwnd()
            && let Some(hwnd) = previous
        {
            win::set_foreground(hwnd);
        }
        let still = settings::current(&self.app).island.motion == "off";
        self.hide_at = Some(Instant::now() + if still { Duration::ZERO } else { LEAVE });
        crate::dock::front_changed();
    }

    fn hide(&mut self) {
        self.hide_at = None;
        release();
        if let Some(window) = self.window() {
            let _ = window.hide();
        }
        // Odak bizdeyken kapandıysa öndeki pencere ancak şimdi değişti.
        crate::dock::front_changed();
    }

    /// İmlecin olduğu ekrana yerleştirir ve camın örneğini alır.
    fn place(&mut self, window: &WebviewWindow, leaving: bool) -> Option<View> {
        let monitors = win::monitors();
        let monitor = display::choose(&monitors, Mode::Cursor, "", win::cursor())?;
        let prefs = settings::current(&self.app);
        let dock = crate::dock::space_on(monitor.rect);
        let work = win::work_area(monitor.rect).unwrap_or(monitor.rect);
        let spot = place::spot(place::Look::parse(&prefs.start.look), monitor, work, dock.map(|(_, space)| space));
        DOCK.store(dock.map_or(0, |(hwnd, _)| hwnd.raw().0 as isize), Ordering::Release);
        self.card = spot.card;
        let glass = glass_on(&prefs.appearance);
        let shot = glass && !leaving && capture(spot.card);
        let rect = spot.window;
        // Önce yer: ölçek o ekrana göre değişir, boy sonra kesinleşir.
        let _ = window.set_position(PhysicalPosition::new(rect.left, rect.top));
        let _ = window.set_size(PhysicalSize::new((rect.right - rect.left) as u32, (rect.bottom - rect.top) as u32));
        Some(View { frame: spot.frame, glass, shot, dock_on: crate::dock::is_on(), hibernate: power::hibernate_shown() })
    }

    /// Açıkken fare kartın dışına indi mi. Pencerenin saydam payına indiyse odak bizde kalır, önceki pencereye verilir.
    fn watch_outside(&mut self) {
        let down = win::left_button_down();
        let pressed = down && !self.mouse_was_down;
        self.mouse_was_down = down;
        if pressed
            && let Some((x, y)) = win::cursor()
            && !self.card.contains(x, y)
        {
            let ours = self.hwnd().and_then(win::window_rect).is_some_and(|r| r.contains(x, y));
            self.close(ours);
        }
    }

    /// Ölçüm satırı: yalnız ayrıntılı kayıt açıkken.
    fn measured(&mut self, focused: bool) {
        let Some(mut shot) = self.shot.take() else { return };
        if !debuglog::enabled() {
            return;
        }
        shot.focus = focused && win::foreground() == self.hwnd();
        let windows_menu = crate::dock::tuck::shell_panel_front();
        self.tally.add(&shot, windows_menu);
        debuglog::line(self.tally.line(&shot, windows_menu));
    }
}

impl Tally {
    fn add(&mut self, shot: &Shot, windows_menu: bool) {
        self.opens += 1;
        self.focused += u32::from(shot.focus);
        self.windows_menu += u32::from(windows_menu);
        if !shot.first {
            self.longest_ms = self.longest_ms.max(shot.frame.map_or(0, |f| f.as_millis()));
        }
    }

    fn line(&self, shot: &Shot, windows_menu: bool) -> String {
        let yes = |on: bool| if on { "evet" } else { "HAYIR" };
        format!(
            "başlat menüsü: açılış {}{} · {} · ilk kare {} · odak {} · Windows menüsü {} · toplam odak {}/{}, Windows menüsü {}, en uzun {} ms",
            self.opens,
            if shot.first { " (pencere kuruldu)" } else { "" },
            match shot.from {
                Source::Key => "klavye",
                Source::SentKey => "iletilen tuş",
                Source::Dock => "Dock düğmesi",
            },
            shot.frame.map_or("ölçülemedi".into(), |f| format!("{} ms", f.as_millis())),
            yes(shot.focus),
            if windows_menu { "AÇILDI" } else { "yok" },
            self.focused,
            self.opens,
            self.windows_menu,
            self.longest_ms,
        )
    }
}

fn build(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("start.html".into()))
        .title(tr("Zodyvel · Başlat menüsü"))
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .visible(false)
        .focused(true)
        .additional_browser_args(settings::BROWSER_ARGS)
        .build()?;
    let own = window.clone();
    window.run_on_main_thread(move || {
        if let Ok(hwnd) = own.hwnd() {
            under_dock(Hwnd::new(hwnd));
        }
    })?;
    Ok(window)
}

/// Menü en üst sıradaki pencerelerin arasında Dock'un altında durur: Bant onun arkasından ekranın kenarına iner.
/// Windows menüyü öne aldığında (odak, tıklama) sıra burada düzeltilir; yoklama yok. Ana iş parçacığında kurulur.
fn under_dock(hwnd: Hwnd) {
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{IsWindowVisible, SWP_NOZORDER, WINDOWPOS, WM_WINDOWPOSCHANGING};
    unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, _data: usize) -> LRESULT {
        let dock = HWND(DOCK.load(Ordering::Acquire) as *mut _);
        // SAFETY: WM_WINDOWPOSCHANGING'de lparam geçerli bir WINDOWPOS'tur; kapanmış Dock'un tutamağı görünür sayılmaz.
        unsafe {
            if msg == WM_WINDOWPOSCHANGING && !dock.is_invalid() && IsWindowVisible(dock).as_bool() {
                let pos = &mut *(lparam.0 as *mut WINDOWPOS);
                if !pos.flags.contains(SWP_NOZORDER) {
                    pos.hwndInsertAfter = dock;
                }
            }
            DefSubclassProc(hwnd, msg, wparam, lparam)
        }
    }
    // SAFETY: bu sürecin penceresi, kendi iş parçacığında.
    unsafe {
        let _ = SetWindowSubclass(hwnd.raw(), Some(proc), 0x2D0E, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_uses_its_own_tiles_only_when_enabled() {
        let mut p = StartPrefs::default();
        assert!(!p.uses("todos"), "Başlat kapalı");
        p.enabled = true;
        assert!(p.uses("todos") && !p.uses("timer"), "öneriler: Yapılacaklar var, sayaç yok");
        let timer = vec![tiles::Tile { id: "timer".into(), size: tiles::Size::S }];
        p.widgets = StartWidgets { island: Some(timer), left: Some(Vec::new()), right: Some(Vec::new()), hidden: false };
        assert!(p.uses("timer") && !p.uses("todos"));
    }

    #[test]
    fn glass_follows_the_island_setting() {
        let look = |layout: &str, glass| settings::Appearance { layout: layout.into(), glass, ..Default::default() };
        assert!(glass_on(&look("tabs", true)));
        assert!(glass_on(&look("sade", true)));
        assert!(!glass_on(&look("tabs", false)));
        assert!(!glass_on(&look("cockpit", true)));
    }

    #[test]
    fn shot_carries_its_size() {
        assert_eq!(pack(258, 1, &[9, 8, 7, 255]), [2, 1, 0, 0, 1, 0, 0, 0, 9, 8, 7, 255]);
    }

    #[test]
    fn closed_menu_matches_no_window() {
        assert!(!is_menu(0));
    }

    #[test]
    fn prefs_are_off_by_default_and_unknown_look_falls_back() {
        let old: StartPrefs = serde_json::from_str("{}").unwrap();
        assert_eq!(old, StartPrefs { enabled: false, look: "island".into(), pins: None, projects: Vec::new(), widgets: StartWidgets::default() });
        let mut odd: StartPrefs = serde_json::from_str(r#"{"enabled":true,"look":"duvar"}"#).unwrap();
        odd.sanitize();
        assert_eq!(odd, StartPrefs { enabled: true, ..Default::default() });
        let twice = vec![Pin { id: "a".into(), name: "A".into() }; 2];
        let mut band = StartPrefs { enabled: true, look: "band".into(), pins: Some(twice), ..Default::default() };
        band.sanitize();
        assert_eq!((band.look.as_str(), band.pins.map(|p| p.len())), ("band", Some(1)));
    }

    #[test]
    fn dock_is_not_a_power_choice() {
        // "dock" ayrı yoldan gider; bir güç seçimiyle karışmamalı.
        assert_eq!(["taskbar", "dock", "", "Shutdown"].map(Power::parse), [None; 4]);
    }

    #[test]
    fn first_open_is_kept_out_of_the_longest_time() {
        let shot = |first, ms, focus| Shot { from: Source::Key, at: Instant::now(), first, frame: Some(Duration::from_millis(ms)), focus };
        let mut tally = Tally::default();
        tally.add(&shot(true, 900, true), false);
        tally.add(&shot(false, 80, true), false);
        tally.add(&shot(false, 60, false), true);
        assert_eq!(tally, Tally { opens: 3, focused: 2, windows_menu: 1, longest_ms: 80 });
    }
}
