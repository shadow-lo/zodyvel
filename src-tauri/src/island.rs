//! Ada penceresi: yerleşim, ortak durum ve arayüzden gelen geometri bildirimi.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::Thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WebviewWindow};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL, ICoreWebView2_19,
};
use windows::core::Interface;

use crate::lang::tr;
use crate::display::{self, Mode};
use crate::pointer;
use crate::settings::IslandPrefs;
use crate::win::{self, Hwnd, Rect};

pub const LABEL: &str = "island";
// Pencerenin mantıksal boyutu (WINDOW_W/H; en büyük seviyeyi kapsar, pencere bölgesi adanın dışını keser),
// boştaki şerit (NOTCH_W/H) ve köşe yarıçapı kuralı (RADIUS_*): tek kaynak src/lib/geometry.json, arayüz
// (src/island/levels.ts) aynı dosyayı okur; sabitleri build.rs üretir (DERIN 4.6).
include!(concat!(env!("OUT_DIR"), "/geometry.rs"));

/// Alt köşe yarıçapı (mantıksal piksel): ince şerit hafif, çentik yüksekliğin yarısı, açık ada en çok
/// RADIUS_MAX. Arayüzdeki `radiusFor` ile aynı kural, aynı sayılar.
pub fn radius_for(h: f64) -> f64 {
    if h <= RADIUS_THIN_MAX_H { RADIUS_THIN } else { (h / 2.0).min(RADIUS_MAX) }
}

/// Ada boyutu yüzdesi (Ayarlar → Ada → Boyut). Pencere, pencere bölgesi ve bırakma penceresi bununla
/// çarpılır; arayüz aynı oranda WebView2 yakınlaştırmasıyla büyür. Arayüzün kendi ölçüleri (levels.ts)
/// değişmez: tek kaynak bu sayıdır.
static SIZE_PCT: AtomicU32 = AtomicU32::new(100);
/// WebView2'ye en son verilen yakınlaştırma (yüzde; 0: henüz verilmedi).
static ZOOM_PCT: AtomicU32 = AtomicU32::new(0);
/// Sayfa ilk geometri bildirimini yaptı (yakınlaştırma sayfa yüklendikten sonra bir kez daha verilir).
static PAGE_READY: AtomicBool = AtomicBool::new(false);
/// Ekran değişimi mesajı ana iş parçacığında gelir; imleç iş parçacığı yerleşimi yapsın diye uyandırılır.
static SHARED: OnceLock<Shared> = OnceLock::new();

pub fn size_factor() -> f64 {
    f64::from(SIZE_PCT.load(Ordering::Relaxed)) / 100.0
}

/// Mantıksal (arayüz) pikselden fiziksel piksele çarpan: ekran ölçeği × ada boyutu.
pub fn scale(hwnd: Hwnd) -> f64 {
    win::dpi_scale(hwnd) * size_factor()
}

/// Pencere içindeki ada dikdörtgeni (mantıksal piksel).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HitRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl HitRect {
    /// Pencereye göre fiziksel dikdörtgen.
    pub fn to_physical(self, scale: f64) -> Rect {
        let left = (self.x * scale).round() as i32;
        let top = (self.y * scale).round() as i32;
        Rect { left, top, right: left + (self.w * scale).round() as i32, bottom: top + (self.h * scale).round() as i32 }
    }
}

/// Ada nerede durur.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    /// Ekranın üst ortası.
    #[default]
    Top,
    /// Dock'taki Zody'nin üstünde ayrı kart (Ayarlar › Dock › "Zody'yi Dock'ta aç"). Kapalıyken hiçbir şey çizilmez.
    Dock,
}

/// Boştaki adanın alanı: üstte ince şerit, Dock'ta boş.
fn resting(place: Place) -> HitRect {
    match place {
        Place::Top => HitRect { x: (WINDOW_W - NOTCH_W) / 2.0, y: 0.0, w: NOTCH_W, h: NOTCH_H },
        Place::Dock => HitRect { x: 0.0, y: WINDOW_H, w: 0.0, h: 0.0 },
    }
}

/// Aynı boydaki alanın öbür yerdeki karşılığı (saf, testli): üstte ortalı, Dock'ta sol alta yaslı (levels.ts
/// `insetFor` ile aynı). Arayüz yeni alanı bildirene kadar geçerlidir.
fn anchored(hit: HitRect, place: Place) -> HitRect {
    if hit.w <= 0.0 || hit.h <= NOTCH_H {
        return resting(place);
    }
    match place {
        Place::Top => HitRect { x: (WINDOW_W - hit.w) / 2.0, y: 0.0, ..hit },
        Place::Dock => HitRect { x: 0.0, y: WINDOW_H - hit.h, ..hit },
    }
}

#[derive(Debug)]
pub struct IslandState {
    pub level: u8,
    pub level_since: Instant,
    pub hit: HitRect,
    pub user_hidden: bool,
    /// WebView2'den önbelleklerini bırakması istendi mi (ada hapta dinleniyor).
    pub memory_low: bool,
    pub hwnd: Option<Hwnd>,
    pub poller: Option<Thread>,
    /// Yazma kipindeyken, sonra odağın geri verileceği pencere.
    pub typing: Option<Option<Hwnd>>,
    /// Animasyon bitince uygulanacak son alan. Rust uygular: arayüzün zamanlayıcısı kısılsa ya da
    /// sayfa bir süre çizilmese de bölge büyük kalıp boş (beyaz görünen) bir alan bırakmaz.
    pub settle: Option<(Instant, HitRect)>,
    /// Hangi ekranda (Ayarlar → Ada) ve seçilen ekranın kimliği.
    pub screen: Mode,
    pub screen_id: String,
    /// Yeniden yerleşme bekliyor (ekran değişti ya da ayar değişti); imleç iş parçacığı yapar.
    pub relayout: bool,
    /// Dock'taki yer kaydı (uygulama açıldı, Dock saklandı): ada görünmezken uygulanır, açık kart zıplamaz.
    pub nudge: bool,
    pub place: Place,
    /// Adanın durduğu ekran.
    pub monitor: Option<Rect>,
    /// Zody'sine tıklanan Dock'un ekranı: ada kapanana kadar orada durur.
    pub called: Option<Rect>,
    /// Dock'taki arama tuşuna basıldı: ada gizliyken de (tam ekran uygulama, tepsiden gizleme) kapanana kadar görünür.
    pub summoned: Option<Instant>,
}

/// Çağrılan adanın açılması için beklenen süre; arayüz açmazsa ada yeniden gizlenir.
const SUMMON_WAIT: Duration = Duration::from_secs(2);

impl IslandState {
    /// Dock kipinde ekranda adaya ait hiçbir şey yok.
    pub fn at_rest(&self) -> bool {
        self.level == 0 && self.settle.is_none() && self.hit.w <= 0.0
    }

    pub fn summoned(&self) -> bool {
        self.summoned.is_some_and(|at| self.level > 0 || at.elapsed() < SUMMON_WAIT)
    }
}

impl Default for IslandState {
    fn default() -> Self {
        // Arayüz ilk bildirimini yapana kadar boştaki şerit boyutu varsayılır.
        let hit = resting(Place::Top);
        Self {
            level: 0,
            level_since: Instant::now(),
            hit,
            user_hidden: false,
            memory_low: false,
            hwnd: None,
            poller: None,
            typing: None,
            settle: None,
            screen: Mode::Primary,
            screen_id: String::new(),
            relayout: false,
            nudge: false,
            place: Place::Top,
            monitor: None,
            called: None,
            summoned: None,
        }
    }
}

/// Ada hapta dinlenirken WebView2'den GPU/doku önbelleklerini bırakmasını ister; açılınca normale döner.
/// Ölçüm: ada açılıp kapandıktan sonra WebView2 GPU süreci ~30 MB fazlasını tutmaya devam ediyordu.
pub fn set_memory_low(app: &AppHandle, low: bool) {
    set_memory_low_of(app, LABEL, low);
}

/// Aynısı, istenen pencere için (Başlat menüsü).
pub fn set_memory_low_of(app: &AppHandle, label: &str, low: bool) {
    let Some(window) = app.get_webview_window(label) else { return };
    let _ = window.with_webview(move |webview| unsafe {
        let Ok(core) = webview.controller().CoreWebView2() else { return };
        if let Ok(core) = core.cast::<ICoreWebView2_19>() {
            let level = if low { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL };
            let _ = core.SetMemoryUsageTargetLevel(level);
        }
    });
}

#[derive(Clone, Default)]
pub struct Shared(pub Arc<Mutex<IslandState>>);

impl Shared {
    pub fn with<R>(&self, f: impl FnOnce(&mut IslandState) -> R) -> R {
        let mut guard = self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        f(&mut guard)
    }

    /// İmleç iş parçacığını hemen uyandırır (seviye değişti, görünürlük değişti…).
    pub fn wake(&self) {
        if let Some(thread) = self.with(|s| s.poller.clone()) {
            thread.unpark();
        }
    }
}

/// Pencere bölgesini ada şekline göre ayarlar.
pub fn apply_region(hwnd: Hwnd, hit: HitRect, place: Place) {
    let scale = scale(hwnd);
    // Şerit yalnız 6 px yüksek: alt köşeleri hafifçe yuvarlanır. Bildirimli çentik (seviye 0 ama
    // daha yüksek) ve açık ada için yarıçap arayüzdekiyle aynı.
    // Bölge kenarı yumuşatılmaz: tam aynı yarıçap arayüzün yumuşak köşe piksellerini keser ve köşe (özellikle
    // bildirimde) tırtıklı görünürdü. Küçük yarıçap köşede 2–3 px dışarıda kalır; tıklama yeri değişmez sayılır.
    let radius = radius_for(hit.h) * 0.7;
    win::set_region(hwnd, hit.to_physical(scale), (radius * scale).round() as i32, place == Place::Dock);
}

/// Bölgeyi ana iş parçacığında, **o anki** son alanla uygular. `island_update` de ana iş parçacığında
/// çalıştığı için arka plandan istenen uygulama, araya giren yeni alanı eski alanla ezemez (derin analiz
/// 1-H1-02: ada kesik görünüyor ya da bir kısmı tıklanmıyordu).
pub fn apply_current_region(app: &AppHandle) {
    let _ = app.run_on_main_thread(|| {
        if let Some(shared) = SHARED.get()
            && let (Some(hwnd), hit, place) = shared.with(|s| (s.hwnd, s.hit, s.place))
        {
            apply_region(hwnd, hit, place);
        }
    });
}

/// Animasyon bitince geçilecek alan ve kaç ms sonra.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Settle {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub ms: u64,
}

fn valid_rect(x: f64, y: f64, w: f64, h: f64) -> bool {
    let valid = |v: f64, max: f64| v.is_finite() && (0.0..=max).contains(&v);
    valid(x, WINDOW_W) && valid(y, WINDOW_H) && valid(w, WINDOW_W) && valid(h, WINDOW_H)
}

/// Açık ada kapandı mı (saf, testli). Kapalıyken yalnız boyu değişen ada kapanmış sayılmaz: kurulum listesi ve
/// karttaki yazı kutusu kapalı adada açılır, boy bildirimi az önce aldıkları klavyeyi geri almasın.
fn closed(before: u8, after: u8) -> bool {
    before > 0 && after == 0
}

/// Arayüz seviye değiştirdiğinde adanın animasyon boyunca kapladığı alanı ve (varsa) animasyon
/// bitince geçilecek son alanı bildirir. Son alanı imleç iş parçacığı zamanında uygular.
// Tauri komutu: argümanlar arayüzden adlarıyla gelir, yapıya toplamak çağrıyı değiştirirdi.
#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub fn island_update(
    app: AppHandle,
    shared: State<'_, Shared>,
    level: u8,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    settle: Option<Settle>,
) -> Result<(), String> {
    if !PAGE_READY.swap(true, Ordering::Relaxed) {
        // Yakınlaştırma sayfa yüklenmeden verildiyse yükleme onu sıfırlamış olabilir.
        ZOOM_PCT.store(0, Ordering::Relaxed);
        if let Some(window) = app.get_webview_window(LABEL) {
            sync_zoom(&window);
        }
    }
    if level > 2 || !valid_rect(x, y, w, h) || settle.is_some_and(|f| !valid_rect(f.x, f.y, f.w, f.h) || f.ms > 5_000) {
        return Err(tr("Geçersiz ada geometrisi").into());
    }
    let hit = HitRect { x, y, w, h };
    let (hwnd, wake_memory, opening, closing, place) = shared.with(|s| {
        // Ada camı: kapalıyken açılmaya başlıyor (bölge daha çentik boyunda).
        let opening = s.level == 0 && level > 0;
        let closing = closed(s.level, level);
        // Başka ekranın Dock'undan açılmıştı: kapanınca kendi ekranına döner.
        if closing && s.called.take().is_some() {
            s.nudge = true;
        }
        if closing {
            s.summoned = None;
        }
        if s.level != level {
            s.level_since = Instant::now();
        }
        s.level = level;
        s.hit = hit;
        s.settle = settle.map(|f| (Instant::now() + Duration::from_millis(f.ms), HitRect { x: f.x, y: f.y, w: f.w, h: f.h }));
        let wake = level > 0 && s.memory_low;
        if wake {
            s.memory_low = false;
        }
        (s.hwnd, wake, opening, closing, s.place)
    });
    if wake_memory {
        set_memory_low(&app, false);
    }
    if let Some(hwnd) = hwnd {
        // Ada camının arka plan örneği, ada ekranı örtmeden önce (island_glass.rs).
        if opening {
            crate::island_glass::capture(hwnd);
        }
        apply_region(hwnd, hit, place);
    }
    if (opening || closing) && place == Place::Dock {
        crate::dock::zody_pressed(&app, level > 0);
    }
    if closing {
        set_typing(&app, &shared, false);
    }
    crate::shelf::catcher::level_changed(level);
    crate::shortcuts::set_open(&app, level > 0);
    crate::osd::island_level(level);
    shared.wake();
    Ok(())
}

/// Yazma kipi: adadaki bir metin kutusuna yazılacakken ada geçici olarak odak alır; çıkınca
/// (ya da ada kapanınca) eski hâline döner ve odak önceki pencereye geri verilir. Kapalı adada yazılan ekranlar
/// (kurulum listesi, karttaki yazı kutusu) kipi kendileri bitirir.
fn set_typing(app: &AppHandle, shared: &Shared, on: bool) {
    let Some(hwnd) = shared.with(|s| s.hwnd) else { return };
    if on {
        let first = shared.with(|s| s.typing.is_none());
        if first {
            let previous = win::foreground().filter(|w| *w != hwnd);
            shared.with(|s| s.typing = Some(previous));
            win::set_activatable(hwnd, true);
        }
        if let Some(window) = app.get_webview_window(LABEL) {
            let _ = window.set_focus();
        }
    } else if let Some(previous) = shared.with(|s| s.typing.take()) {
        win::set_activatable(hwnd, false);
        // Kullanıcı bu arada başka pencereye geçtiyse odağa karışılmaz.
        if win::foreground() == Some(hwnd)
            && let Some(previous) = previous
        {
            win::set_foreground(previous);
        }
    }
}

/// İmleç şeride geldi (ada henüz açılmadı): hapta dinlenirken WebView2'ye bırakılan önbellekler,
/// üzerine gelme beklemesi sürerken geri istenir. Böylece ilk açılış karesi boş önbellekle başlamaz.
/// Sayaç da sıfırlanır: bekleme sırasında bakım turu belleği yeniden düşürmesin.
#[tauri::command]
pub fn island_prewarm(app: AppHandle, shared: State<'_, Shared>) {
    prewarm(&app, &shared);
}

/// Bellek kısılmışsa WebView2'yi normale döndürür. Kısayol açılışı da adayı açmadan önce çağırır (1-P1-04).
pub fn prewarm(app: &AppHandle, shared: &Shared) {
    let wake = shared.with(|s| {
        s.level_since = Instant::now();
        std::mem::take(&mut s.memory_low)
    });
    if wake {
        set_memory_low(app, false);
    }
}

/// İmleç gerçekten adanın (animasyon sürüyorsa varacağı) alanında mı. Ada büyürken imleç henüz küçük
/// olan öğeden çıkıp büyüyen alanda durursa WebView2 yeniden "girdi" olayı göndermez; arayüz kapatmadan
/// önce bunu sorar.
#[tauri::command]
pub fn island_pointer_inside(shared: State<'_, Shared>) -> bool {
    let (hwnd, target, place) = shared.with(|s| (s.hwnd, s.settle.map_or(s.hit, |(_, hit)| hit), s.place));
    let Some(hwnd) = hwnd else { return false };
    // Karttan Dock'taki Zody'ye inen imleç adadan çıkmış sayılmaz: tıklama kapatır, kapanıp yeniden açmaz.
    if place == Place::Dock && win::cursor().is_some_and(|(x, y)| crate::dock::on_zody(x, y)) {
        return true;
    }
    match (win::cursor(), win::window_rect(hwnd)) {
        (Some((cx, cy)), Some(window)) => target.to_physical(scale(hwnd)).offset(window.left, window.top).inflate(2, 2).contains(cx, cy),
        _ => false,
    }
}

#[tauri::command]
pub fn island_typing(app: AppHandle, shared: State<'_, Shared>, on: bool) {
    set_typing(&app, &shared, on);
}

pub fn init(app: &AppHandle) -> tauri::Result<()> {
    let window = app.get_webview_window(LABEL).expect("ada penceresi yapılandırmada tanımlı");
    let hwnd = Hwnd::new(window.hwnd()?);
    let shared = app.state::<Shared>().inner().clone();
    let _ = SHARED.set(shared.clone());
    shared.with(|s| s.hwnd = Some(hwnd));
    configure(app, &crate::settings::current(app).island);
    relayout(app);
    // Görünürlüğü ilk kez tao'ya bildiriyoruz (odak almadan gösterir); sonrası doğrudan Win32.
    window.show()?;
    win::make_tool_window(hwnd);
    win::suppress_frame_paint(hwnd);
    win::watch_display_changes(hwnd, display_changed);
    // Başka "hep üstte" pencere öne gelince ada arkada kalmasın (Faz 7.4).
    win::keep_on_top(hwnd);
    crate::power::init(app, hwnd, crate::settings::current(app).power_wanted());
    pointer::spawn(app.clone(), hwnd, shared);
    crate::shelf::catcher::install(app, hwnd);
    let drops = app.clone();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::DragDrop(drag) = event {
            crate::shelf::on_drag(&drops, drag);
        }
    });
    Ok(())
}

/// Ayarlardan: ada boyutu ve hangi ekranda. Değiştiyse yeniden yerleşme istenir.
pub fn configure(app: &AppHandle, prefs: &IslandPrefs) {
    let size = display::clamp_size(prefs.size);
    let mode = Mode::parse(&prefs.screen);
    let resized = SIZE_PCT.swap(size, Ordering::Relaxed) != size;
    let shared = app.state::<Shared>();
    let changed = shared.with(|s| {
        let changed = resized || s.screen != mode || s.screen_id != prefs.screen_id;
        s.screen = mode;
        s.screen_id.clone_from(&prefs.screen_id);
        s.relayout |= changed;
        changed
    });
    if changed {
        shared.wake();
    }
}

/// Ekran takıldı/çıkarıldı, çözünürlük ya da ölçek değişti (ada penceresinin Windows mesajı).
fn display_changed() {
    if let Some(shared) = SHARED.get() {
        shared.with(|s| s.relayout = true);
        shared.wake();
    }
}

/// Dock açıldı, kapandı, boyu ya da görünümü değişti (`now`), yahut yalnız Zody'nin yeri kaydı. Seçenek kapalıyken
/// ve ada üstteyken bir şey yapmaz.
pub fn dock_changed(now: bool) {
    let Some(shared) = SHARED.get() else { return };
    let asked = shared.with(|s| {
        if s.place == Place::Top && !crate::dock::zody_here() {
            return false;
        }
        if now {
            s.relayout = true;
        } else {
            s.nudge = true;
        }
        true
    });
    if asked {
        shared.wake();
    }
}

/// Bir Dock'un Zody'sinden açılacak: ada kapalıysa önce o Dock'un yanına geçer (ana iş parçacığında).
pub fn call_to(app: &AppHandle, dock: Rect) {
    if !crate::dock::zody_here() {
        return;
    }
    let shared = app.state::<Shared>();
    let closed = shared.with(|s| {
        let closed = s.level == 0;
        if closed {
            s.called = Some(dock);
        }
        closed
    });
    if closed {
        relayout(app);
        // İmleç iş parçacığı adanın yeni ekranını öğrensin (tam ekran denetimi).
        shared.with(|s| s.relayout = true);
        shared.wake();
    }
}

/// Dock'taki arama tuşu: ada gizliyse görünür olur (imleç iş parçacığı uygular).
pub fn summon(app: &AppHandle) {
    let shared = app.state::<Shared>();
    shared.with(|s| s.summoned = Some(Instant::now()));
    shared.wake();
}

/// Oturumun kartını adada açar (çember menü, terminali bulunamayan oturum). Kullanıcı açıkça istedi: ada gizliyse de çıkar.
pub fn show_session(app: &AppHandle, session: String) {
    #[derive(Clone, Serialize)]
    struct Msg {
        action: &'static str,
        id: String,
    }
    if let Some(shared) = app.try_state::<Shared>() {
        prewarm(app, &shared);
    }
    summon(app);
    let _ = app.emit_to(LABEL, "island://shortcut", Msg { action: "session", id: session });
}

/// Bu ekranın Dock'undan açılmış ada ekranda mı (`dock/tuck.rs`: Dock bu sürede saklanmaz).
pub fn open_at_dock(monitor: Rect) -> bool {
    SHARED.get().is_some_and(|shared| shared.with(|s| s.place == Place::Dock && s.level > 0 && s.monitor == Some(monitor)))
}

#[derive(Clone, Copy, Serialize)]
struct PlaceMsg {
    dock: bool,
}

/// Arayüz açılışta sorar (sonraki değişiklikler `island://place` ile gelir): ada Dock'ta mı.
#[tauri::command]
pub fn island_place(shared: State<'_, Shared>) -> bool {
    shared.with(|s| s.place == Place::Dock)
}

/// Adayı seçilen ekranın üst ortasına ya da ("Zody'yi Dock'ta aç" seçiliyse) Dock'taki Zody'nin üstüne yerleştirir;
/// boyutu ekran ölçeği ve ada boyutuyla hesaplanır. Dock penceresi yoksa ada her durumda üstte durur.
/// Yeri zaten doğruysa pencereye dokunmaz (kendi taşımamızın ölçek mesajı döngü kurmaz).
/// Adanın şimdi durduğu ekranı döndürür.
pub fn relayout(app: &AppHandle) -> Option<Rect> {
    let window = app.get_webview_window(LABEL)?;
    let shared = app.state::<Shared>();
    let (hwnd, mode, id, level, called) = shared.with(|s| {
        s.relayout = false;
        s.nudge = false;
        (s.hwnd, s.screen, s.screen_id.clone(), s.level, s.called)
    });
    let hwnd = hwnd?;
    let monitors = win::monitors();
    // İmleç kipinde açık ada yer değiştirmez: o an durduğu ekran seçilir.
    let point = match (mode, level) {
        (Mode::Cursor, 0) => win::cursor(),
        (Mode::Cursor, _) => win::window_rect(hwnd).map(|r| ((r.left + r.right) / 2, r.top)),
        _ => None,
    };
    let chosen = display::choose(&monitors, mode, &id, point)?;
    let home = crate::dock::zody_home(called, chosen.rect).and_then(|h| monitors.iter().find(|m| m.rect == h.monitor).map(|m| (m, h)));
    let (monitor, target, place) = match home {
        Some((m, h)) => (m, display::placement_dock(m, h.left, h.floor, WINDOW_W, WINDOW_H, size_factor()), Place::Dock),
        None => (chosen, display::placement(chosen, WINDOW_W, WINDOW_H, size_factor()), Place::Top),
    };
    let moved = shared.with(|s| {
        s.monitor = Some(monitor.rect);
        let moved = s.place != place;
        if moved {
            s.place = place;
            s.hit = anchored(s.hit, place);
            s.settle = s.settle.map(|(at, hit)| (at, anchored(hit, place)));
        }
        moved
    });
    if moved {
        crate::shelf::catcher::set_docked(place == Place::Dock);
        crate::dock::zody_pressed(app, place == Place::Dock && level > 0);
        let _ = app.emit_to(LABEL, "island://place", PlaceMsg { dock: place == Place::Dock });
    }
    if win::window_rect(hwnd) != Some(target) {
        let _ = move_to(&window, target);
    }
    sync_zoom(&window);
    apply_current_region(app);
    crate::shelf::catcher::relayout();
    crate::widgets::screens_changed(app);
    Some(monitor.rect)
}

/// Başka ölçekli ekrana geçerken Windows pencereyi kendi önerdiği boyuta getirir; konum, boyut ve
/// yeniden konum sırasıyla son söz bizde kalır.
fn move_to(window: &WebviewWindow, r: Rect) -> tauri::Result<()> {
    let position = PhysicalPosition::new(r.left, r.top);
    window.set_position(position)?;
    window.set_size(PhysicalSize::new((r.right - r.left) as u32, (r.bottom - r.top) as u32))?;
    window.set_position(position)
}

/// Arayüzü ada boyutu kadar büyütür (WebView2 yakınlaştırması: yazılar keskin çizilir, yerleşim
/// arayüz pikseliyle aynı kalır).
fn sync_zoom(window: &WebviewWindow) {
    let size = SIZE_PCT.load(Ordering::Relaxed);
    if ZOOM_PCT.swap(size, Ordering::Relaxed) != size && window.set_zoom(f64::from(size) / 100.0).is_err() {
        ZOOM_PCT.store(0, Ordering::Relaxed);
    }
}

/// Ayarlar → Ada → "Hangi ekranda" listesi.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Screen {
    pub id: String,
    pub label: String,
    pub primary: bool,
}

#[tauri::command]
pub fn island_screens() -> Vec<Screen> {
    let mut monitors = win::monitors();
    monitors.sort_by_key(|m| (m.rect.left, m.rect.top));
    monitors.iter().map(|m| Screen { id: m.id.clone(), label: display::label(m), primary: m.primary }).collect()
}

pub fn user_hidden(app: &AppHandle) -> bool {
    app.state::<Shared>().with(|s| s.user_hidden)
}

/// Tepsiden gizle/göster. Görünürlüğü imleç iş parçacığı uygular.
pub fn toggle_user_hidden(app: &AppHandle) -> bool {
    let shared = app.state::<Shared>();
    let hidden = shared.with(|s| {
        s.user_hidden = !s.user_hidden;
        s.user_hidden
    });
    shared.wake();
    hidden
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geometry_comes_from_shared_file() {
        // build.rs src/lib/geometry.json'dan üretir; arayüz testi (tests/screen.test.ts) aynı kuralı denetler.
        assert_eq!((WINDOW_W, WINDOW_H, NOTCH_W, NOTCH_H), (740.0, 460.0, 120.0, 6.0));
        assert_eq!(radius_for(NOTCH_H), 3.0, "ince şerit");
        assert_eq!(radius_for(32.0), 16.0, "çentik: yüksekliğin yarısı");
        assert_eq!(radius_for(190.0), 22.0, "açık ada: en çok 22");
    }

    #[test]
    fn hit_rect_scales_with_dpi_and_island_size() {
        // %150 ekran × %130 ada: arayüzün bildirdiği alan aynı çarpanla fiziksele çevrilir.
        let hit = HitRect { x: 278.0, y: 0.0, w: 184.0, h: 32.0 };
        assert_eq!(hit.to_physical(1.5 * 1.3), Rect { left: 542, top: 0, right: 901, bottom: 62 });
        let window = display::placement(
            &display::Monitor { id: "a".into(), rect: Rect { left: 0, top: 0, right: 2560, bottom: 1440 }, scale: 1.5, primary: true },
            WINDOW_W,
            WINDOW_H,
            1.3,
        );
        let full = HitRect { x: 0.0, y: 0.0, w: WINDOW_W, h: WINDOW_H }.to_physical(1.5 * 1.3);
        assert_eq!((full.right, full.bottom), (window.right - window.left, window.bottom - window.top));
    }

    #[test]
    fn moving_between_top_and_dock_keeps_the_size() {
        // Boşta: üstte şerit, Dock'ta hiçbir şey.
        let strip = IslandState::default().hit;
        assert_eq!(anchored(strip, Place::Dock), HitRect { x: 0.0, y: WINDOW_H, w: 0.0, h: 0.0 });
        assert_eq!(anchored(resting(Place::Dock), Place::Top), strip);
        // Açık ada (Dock kapandı): aynı boyla üst ortaya döner.
        let card = HitRect { x: 0.0, y: 140.0, w: 720.0, h: 320.0 };
        assert_eq!(anchored(card, Place::Top), HitRect { x: 10.0, y: 0.0, w: 720.0, h: 320.0 });
        assert_eq!(anchored(anchored(card, Place::Top), Place::Dock), card);
        // Boş alan geçerli bir bildirimdir.
        let r = resting(Place::Dock);
        assert!(valid_rect(r.x, r.y, r.w, r.h));
        let state = IslandState { hit: r, ..IslandState::default() };
        assert!(state.at_rest());
        assert!(!IslandState::default().at_rest());
    }

    #[test]
    fn typing_ends_only_when_an_open_island_closes() {
        assert!(closed(1, 0) && closed(2, 0));
        // Kurulum listesi ve karttaki yazı kutusu kapalı adada açılır: klavye onlarda kalır.
        assert!(!closed(0, 0));
        assert!(!closed(0, 1) && !closed(1, 2) && !closed(2, 1));
    }

    #[test]
    fn hit_rect_scales_with_dpi() {
        let hit = HitRect { x: 278.0, y: 0.0, w: 184.0, h: 32.0 };
        let r = hit.to_physical(1.5);
        assert_eq!(r, Rect { left: 417, top: 0, right: 693, bottom: 48 });
        assert!(r.contains(500, 10));
        assert!(!r.contains(500, 48));
    }
}
