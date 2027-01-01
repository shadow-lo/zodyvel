//! Masaüstü widget'ları (W1): modül iskeleti, tek şeffaf pencere, tıklama geçirme bölgesi, masaüstü katmanı.
//!
//! - Modül `features.widgets` (varsayılan KAPALI). Kapalıyken pencere hiç kurulmaz, zamanlayıcı ve olay dinleyicisi
//!   yoktur; kapatılınca pencere yok edilir (gizlenmez), WebView belleği geri verilir.
//! - Bütün widget'lar tek pencerede çizilir (7 pencere = 200 MB+ olurdu). Pencere **bütün ekranları** kaplar (widget
//!   bir ekrandan ötekine sürüklenebilir) ama yalnız widget kutularının birleşimi pencerenin parçasıdır
//!   (`SetWindowRgn`); dışındaki tıklamalar masaüstüne geçer. Bölge yalnız arayüz kutu listesini bildirince yeniden
//!   hesaplanır, fare yoklaması yok. Sürüklerken bölge geçici olarak bütün yüzeye açılır (`widgets_drag`).
//! - Katman: simgelerin hemen üstü, uygulama pencerelerinin altı (`widgets/layer.rs`).
//! - Düzenleme kipi (`widgets_edit`): yer ve boyut yalnız bu kipte değişir. Masaüstünde pencere geçici olarak en üste
//!   çıkar ve bütün yüzeyi alır; çekmece açık kalır; Dock karoları da düzenlenir. "Bitti" ya da Esc eski hâle döndürür.
//! - Widget'lar ya masaüstünde ya çekmecededir (`features.widgets_desktop`), ikisi birden olmaz.
//! - Masaüstü ile çekmecenin listesi ve yerleşimi ayrıdır (`widget_*` ve `drawer_*`).
//! - Çentik widget çekmecesi yerine AI geçişini de açabilir (`features.drawer_kind`, `widgets/kind.rs`); ikisi aynı
//!   penceredir, kısayol her durumda widget'ları getirir.
//! - Yer ve boyut `features.widget_places`'te (`widgets/place.rs`); yerleşim kuralları arayüzde (`layout.ts`).
//! - Güvenlik: widget pencereleri yalnız kendi dar komutlarını çağırır (`capabilities/widgets*.json`): ayar yazımı
//!   yalnız yer/liste ve not metni; genel `update_settings`, dosya, kabuk, ağ izni yoktur.

mod kind;
mod layer;
mod notch;
mod place;
mod rings;
mod track;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde::Serialize;
use crate::parts::Part;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use windows::Win32::Graphics::Gdi::{CombineRgn, CreateRectRgn, DeleteObject, HGDIOBJ, RGN_OR, SetWindowRgn};
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_BOTTOM, HWND_TOPMOST, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos, ShowWindow,
};

use crate::lang::tr;
use crate::display::Monitor;
use crate::{debuglog, settings, win};

pub use kind::{Kind, LOGO};
pub use place::{Place, clean_places};
pub use rings::{AI as AI_RINGS, Ring, SYSTEM as SYSTEM_RINGS, all as all_rings, clean as clean_rings, clean_gauges, gauges};
use track::{Closing, Seen, Track};

pub const LABEL: &str = "widgets";
/// Tek seferde en çok bu kadar widget kutusu (bölge hesabını ve kötü girdiyi sınırlar).
const MAX_RECTS: usize = 32;

/// Widget pencerelerine olay yayar (yalnız açık olanlara; hiçbiri yoksa yük `make` hiç çağrılmaz). Ada olayları
/// (`agents://summary` gibi) yalnız adaya gittiği için widget'lar bunu ayrıca ister.
pub fn fanout<S: serde::Serialize + Clone>(app: &AppHandle, event: &str, make: impl FnOnce() -> S) {
    if event == "music://now" {
        data_changed();
    }
    let mut open: Vec<String> = [LABEL, DRAWER].into_iter().filter(|label| app.get_webview_window(label).is_some()).map(String::from).collect();
    // Dock karoları yalnız müzik ve sistem yükünü buradan alır; oturum bilgisi dock'a gitmez, nöbetin yalnız sayıları
    // gider (`jobs/nobet.rs`).
    if matches!(event, "music://now" | "system://widget") {
        open.extend(crate::dock::tile_labels(app));
        if crate::dock::panel_open(if event == "music://now" { "music" } else { "system" }) {
            open.push(crate::dock::FLYOUT.into());
        }
    }
    // Başlat menüsünün şeridi (müzik ve Zody) yalnız menü açıkken beslenir; açılışta kendisi sorar.
    // Sistem yükü yalnız Bilgisayar kartı alandaysa gider.
    if (matches!(event, "music://now" | "agents://summary") && crate::start::is_open()) || (event == "system://widget" && crate::system::menu_watches(app)) {
        open.push(crate::start::LABEL.into());
    }
    if open.is_empty() {
        return;
    }
    let payload = make();
    for label in open {
        let _ = app.emit_to(label.as_str(), event, payload.clone());
    }
}

fn window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(LABEL)
}

/// Masaüstü widget'ları düzenleniyor mu.
pub fn desktop_editing() -> bool {
    EDIT.load(Ordering::Acquire)
}

/// Açılışta çağrılır: özellik açıksa pencereyi kurar.
pub fn init(app: &AppHandle, on: bool) {
    if on {
        apply(app, true);
        // Hazır bekleyecekse `edge` zaten kurdurdu.
        if !kept_ready(&settings::current(app)) {
            prewarm_drawer(app);
        }
    }
}

/// Açılıştan hemen sonra çekmece penceresi gizli kurulur: ilk kısayol, bilgisayar daha meşgulken sayfanın yüklenmesini
/// beklemesin. Kullanılmazsa `IDLE_DESTROY` sonra kapanır (bellek geri verilir) ya da hazır bekler (`kept_ready`).
fn prewarm_drawer(app: &AppHandle) {
    if !allowed(app) {
        return;
    }
    let app = app.clone();
    let _ = std::thread::Builder::new().name("zodyvel-widgets-warm".into()).spawn(move || {
        std::thread::sleep(crate::dock::PREWARM_DELAY);
        let turn = TURN.load(Ordering::Acquire);
        if allowed(&app) && drawer_window(&app).is_some() {
            destroy_if_idle(&app, turn);
        }
    });
}

/// Özellik açıldı/kapandı ya da katman yolu değişti: eski pencere yok edilir, açıksa yenisi kurulur.
pub fn apply(app: &AppHandle, on: bool) {
    desktop_edit(app, false);
    if let Some(w) = window(app) {
        let _ = w.destroy();
    }
    typing(app, None);
    drawer_destroy(app);
    let _ = app.run_on_main_thread(layer::stop);
    if on {
        if settings::current(app).features.widgets_desktop {
            build(app);
        }
        edge(app);
    } else {
        EDGE.fetch_add(1, Ordering::AcqRel);
        notch::poke(notch::LOOK);
        debuglog::line("widget'lar: kapalı, pencere ve çekmece yok");
    }
}

/// Widget pencerelerinin ortak yapısı: şeffaf, çerçevesiz, görev çubuğunda yok, odak almaz.
fn builder<'a>(app: &'a AppHandle, label: &str, page: &str, top: bool) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    WebviewWindowBuilder::new(app, label, WebviewUrl::App(page.into()))
        .title(tr("Zodyvel widget'ları"))
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(top)
        .skip_taskbar(true)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .visible(false)
        .focused(false)
        .additional_browser_args(settings::BROWSER_ARGS)
}

fn build(app: &AppHandle) {
    let built = builder(app, LABEL, "widgets.html", false).build();
    let w = match built {
        Ok(w) => w,
        Err(error) => {
            debuglog::line(format!("widget penceresi kurulamadı: {error}"));
            return;
        }
    };
    let Ok(raw) = w.hwnd() else {
        let _ = w.destroy();
        return;
    };
    let hwnd = win::Hwnd::new(raw);
    win::make_tool_window(hwnd);
    win::mark_not_fullscreen(hwnd);
    crate::backdrop::bare(hwnd);
    // Bölge gelene kadar pencere hiçbir yere tıklanmaz (boş bölge); arayüz kutularını bildirince açılır.
    REGION.lock().unwrap_or_else(|p| p.into_inner()).clear();
    DRAG.store(false, Ordering::Release);
    set_rects(hwnd, &[]);
    let Some(all) = place::union(&win::monitors()) else {
        let _ = w.destroy();
        return;
    };
    // Şimdiki ekranlar: ilk `screens_changed` boşuna "değişti" deyip düzenleme kipini kapatmasın.
    *SCREENS.lock().unwrap_or_else(|p| p.into_inner()) = place::screens(&win::monitors());
    cover(hwnd, all);
    unsafe {
        let _ = ShowWindow(raw, SW_SHOWNOACTIVATE);
    }
    let _ = app.run_on_main_thread(move || {
        win::no_mouse_activate(hwnd);
        layer::start(hwnd);
    });
    debuglog::line(format!("widget'lar: pencere kuruldu ({all:?})"));
}

/// Arayüze son bildirilen ekranlar.
static SCREENS: Mutex<Vec<place::Screen>> = Mutex::new(Vec::new());

/// Pencereyi bütün ekranların üstüne serer, sırası en altta başlar (`layer` düzeltir). Pencere başka ölçekli ekrana
/// geçince Windows onu kendi önerdiği boya getirebilir; yer tutmadıysa bir kez daha serilir.
fn cover(hwnd: win::Hwnd, all: win::Rect) {
    let (w, h) = (all.right - all.left, all.bottom - all.top);
    for _ in 0..2 {
        unsafe {
            let _ = SetWindowPos(hwnd.raw(), Some(HWND_BOTTOM), all.left, all.top, w, h, SWP_NOACTIVATE);
        }
        if win::window_rect(hwnd) == Some(all) {
            break;
        }
    }
}

/// Ekran takıldı/çıkarıldı, çözünürlük ya da ölçek değişti (ada yeniden yerleşirken çağırır): pencere yeni alana
/// serilir, arayüz widget'ları yeni ekranlara göre dizer. Değişen bir şey yoksa yalnız küçük bir karşılaştırma.
pub fn screens_changed(app: &AppHandle) {
    // Ayarlar'daki ekran modeli (widget penceresi olmasa da çentiği gösterir) kendisi yeniden sorar.
    if app.get_webview_window(settings::WINDOW_LABEL).is_some() {
        let _ = app.emit_to(settings::WINDOW_LABEL, "widgets://map", ());
    }
    let Some(hwnd) = window(app).and_then(|w| w.hwnd().ok()).map(win::Hwnd::new) else { return };
    let monitors = win::monitors();
    let Some(all) = place::union(&monitors) else { return };
    let screens = place::screens(&monitors);
    let moved = win::window_rect(hwnd) != Some(all);
    let same = std::mem::replace(&mut *SCREENS.lock().unwrap_or_else(|p| p.into_inner()), screens.clone()) == screens;
    if same && !moved {
        return;
    }
    desktop_edit(app, false);
    if moved {
        cover(hwnd, all);
        layer::settle();
    }
    let _ = app.emit_to(LABEL, "widgets://screens", screens);
}

/// Widget penceresinin gördüğü ekranlar (fiziksel piksel, pencerenin sol üstüne göre).
#[tauri::command]
pub fn widgets_screens(window: WebviewWindow) -> Vec<place::Screen> {
    if window.label() != LABEL {
        return Vec::new();
    }
    place::screens(&win::monitors())
}

/// Ayarlar'daki ekran modelinin bir ekranı. `top`/`bottom`: çentiğin durabileceği alan (görev çubuğu ve Dock dışı),
/// ekranın üstüne göre mantıksal px.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MapScreen {
    #[serde(flatten)]
    screen: place::Screen,
    top: f64,
    bottom: f64,
}

fn map_screen(screen: place::Screen, m: &Monitor, area: win::Rect) -> MapScreen {
    let y = |v: i32| f64::from(v - m.rect.top) / m.scale;
    MapScreen { screen, top: y(area.top), bottom: y(area.bottom) }
}

/// Ayarlar penceresinin ekran modeli: widget penceresinin gördüğü ekranların aynısı (yerler aynı kurala göre çözülür).
#[tauri::command]
pub fn widgets_map(window: WebviewWindow) -> Vec<MapScreen> {
    if window.label() != settings::WINDOW_LABEL {
        return Vec::new();
    }
    let monitors = win::monitors();
    place::screens(&monitors).into_iter().zip(&monitors).map(|(s, m)| map_screen(s, m, notch::area(m))).collect()
}

/// Ayarlar'daki modelde sürüklenen çentiğin yeri: gerçek çentik hemen oraya gider, ayara ancak bırakınca yazılır.
static NOTCH_LIVE: Mutex<Option<(notch::Side, f64)>> = Mutex::new(None);

/// Yer verilmezse ya da geçersizse geçici yer kalkar, kayıtlı yere dönülür.
#[tauri::command]
pub fn widgets_notch_live(window: WebviewWindow, side: Option<String>, y: Option<f64>) {
    if window.label() == settings::WINDOW_LABEL {
        set_live(live_place(side.as_deref(), y));
    }
}

fn live_place(side: Option<&str>, y: Option<f64>) -> Option<(notch::Side, f64)> {
    let side = match side? {
        "left" => notch::Side::Left,
        "right" => notch::Side::Right,
        _ => return None,
    };
    y.filter(|y| y.is_finite()).map(|y| (side, y.clamp(0.0, 100.0)))
}

fn set_live(at: Option<(notch::Side, f64)>) {
    let old = std::mem::replace(&mut *NOTCH_LIVE.lock().unwrap_or_else(|p| p.into_inner()), at);
    if old != at {
        notch::poke(notch::CONFIG);
    }
}

/// Çentiğin şimdiki hâli: ayar, modelde sürükleniyorsa geçici yeriyle.
fn notch_now(app: &AppHandle) -> notch::Config {
    let mut config = notch::Config::read(&settings::current(app));
    if let Some((side, y)) = *NOTCH_LIVE.lock().unwrap_or_else(|p| p.into_inner()) {
        (config.side, config.y) = (side, y);
    }
    config
}

/// Ayarlar penceresi sürükleme bitmeden kapandıysa geçici yer kalmaz (çentik yarım saniyede bir sorar).
fn drop_stale_live(app: &AppHandle) {
    let live = NOTCH_LIVE.lock().unwrap_or_else(|p| p.into_inner()).is_some();
    if live && app.get_webview_window(settings::WINDOW_LABEL).is_none() {
        set_live(None);
    }
}

/// Bir widget kutusu: pencerenin sol üstüne göre CSS pikseli (x, y, genişlik, yükseklik). Köşe yarıçapı yok: pencere
/// bölgesinin kenarı yumuşatılmaz, yuvarlak bölge kartın yumuşak köşesini tırtıklı kesiyordu. Köşeyi yalnız CSS çizer.
type Box4 = [f64; 4];

/// Geçerli kutuları fiziksel piksele çevirir: sayı olmayan/negatif/çok büyük olanlar atılır, sayı sınırlanır.
fn physical_boxes(boxes: &[Box4], scale: f64) -> Vec<[i32; 4]> {
    const LIMIT: f64 = 20_000.0;
    boxes
        .iter()
        .take(MAX_RECTS)
        .filter(|b| b.iter().all(|v| v.is_finite()) && b[2] > 0.0 && b[3] > 0.0 && b.iter().all(|v| v.abs() <= LIMIT))
        .map(|b| {
            let left = (b[0] * scale).floor();
            let top = (b[1] * scale).floor();
            let right = ((b[0] + b[2]) * scale).ceil();
            let bottom = ((b[1] + b[3]) * scale).ceil();
            [left as i32, top as i32, right as i32, bottom as i32]
        })
        .collect()
}

/// Pencere bölgesini kutuların birleşimine kısar; liste boşsa bölge boştur (her yer masaüstüne geçer).
fn set_rects(hwnd: win::Hwnd, rects: &[[i32; 4]]) {
    unsafe {
        let all = CreateRectRgn(0, 0, 0, 0);
        for r in rects {
            let piece = CreateRectRgn(r[0], r[1], r[2], r[3]);
            let _ = CombineRgn(Some(all), Some(all), Some(piece), RGN_OR);
            let _ = DeleteObject(HGDIOBJ(piece.0));
        }
        // Başarılı olursa bölgenin sahibi sistemdir; silinmez.
        if SetWindowRgn(hwnd.raw(), Some(all), true) == 0 {
            let _ = DeleteObject(HGDIOBJ(all.0));
        }
    }
}

/// Arayüz widget kutularının listesini bildirir (kutu ekleme/taşıma/boyut değişimi); bölge buna göre kısılır.
#[tauri::command]
pub fn widgets_region(window: WebviewWindow, boxes: Vec<Box4>) {
    // Yalnız widget pencereleri kendi bölgesini kısabilir (masaüstü katmanı ve çekmece).
    if window.label() != LABEL && window.label() != DRAWER {
        return;
    }
    let Ok(raw) = window.hwnd() else { return };
    let hwnd = win::Hwnd::new(raw);
    let rects = physical_boxes(&boxes, win::dpi_scale(hwnd));
    if window.label() == LABEL {
        REGION.lock().unwrap_or_else(|p| p.into_inner()).clone_from(&rects);
        // Düzenlerken ve sürüklerken bütün yüzey açık kalır; bitince son kutular uygulanır.
        if EDIT.load(Ordering::Acquire) || DRAG.load(Ordering::Acquire) {
            return;
        }
    }
    if window.label() == DRAWER {
        BOXES.lock().unwrap_or_else(|p| p.into_inner()).clone_from(&rects);
    }
    set_rects(hwnd, &rects);
}

/// Masaüstü penceresinin son bildirilen kutuları (fiziksel piksel); sürükleme bitince yeniden uygulanır.
static REGION: Mutex<Vec<[i32; 4]>> = Mutex::new(Vec::new());
/// Bir widget sürükleniyor ya da boyutlanıyor.
static DRAG: AtomicBool = AtomicBool::new(false);

/// Sürükleme/boyutlandırma başladı ya da bitti. Başlayınca bölge bütün pencereye açılır (widget boş yere taşınırken
/// kesilmesin). Güvenlik: fare bırakıldığı hâlde sayfa "bitti" demezse bölge kendiliğinden kapanır, masaüstü kilitli kalmaz.
#[tauri::command]
pub fn widgets_drag(window: WebviewWindow, on: bool) {
    // Düzenleme kipinde yüzey zaten açıktır.
    if window.label() != LABEL || EDIT.load(Ordering::Acquire) {
        return;
    }
    let Ok(raw) = window.hwnd() else { return };
    let hwnd = win::Hwnd::new(raw);
    if !on {
        drag_end(hwnd);
        return;
    }
    if DRAG.swap(true, Ordering::AcqRel) {
        return;
    }
    unsafe {
        let _ = SetWindowRgn(hwnd.raw(), None, true);
    }
    let _ = std::thread::Builder::new().name("zodyvel-widgets-drag".into()).spawn(move || {
        let mut released = 0;
        while DRAG.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(100));
            released = if win::left_button_down() { 0 } else { released + 1 };
            if released >= 8 {
                drag_end(hwnd);
            }
        }
    });
}

fn drag_end(hwnd: win::Hwnd) {
    if DRAG.swap(false, Ordering::AcqRel) {
        set_rects(hwnd, &REGION.lock().unwrap_or_else(|p| p.into_inner()));
    }
}

// ───────────────────────── Düzenleme kipi ─────────────────────────

/// Masaüstü penceresi düzenleniyor: en üstte ve bütün yüzeyi tıklanır.
static EDIT: AtomicBool = AtomicBool::new(false);
/// Çekmece düzenleniyor: fare çekilince ya da dışarı tıklanınca kapanmaz.
static DRAWER_EDIT: AtomicBool = AtomicBool::new(false);
const EDIT_EVENT: &str = "widgets://edit";

/// Düzenlemeyi başlatır ya da bitirir. Hedef: "desktop", "drawer" ya da "dock". Async: pencere kurabilir.
#[tauri::command]
pub async fn widgets_edit(window: WebviewWindow, app: AppHandle, target: String, on: bool) {
    let label = window.label();
    if !(is_ours(&window) || label == "settings" || crate::dock::is_dock(label) || label == crate::dock::FLYOUT) {
        return;
    }
    match target.as_str() {
        "desktop" => desktop_edit(&app, on),
        "drawer" => drawer_edit(&app, on),
        "dock" => {
            // Dock masaüstüyle birlikte düzenleniyorsa birlikte biter.
            if !on {
                desktop_edit(&app, false);
            }
            if on && label == "settings" {
                // Dock'un kendisi düzenlemeyi başlatıp paneli açar.
                return crate::dock::adjust(&app);
            }
            if on {
                crate::dock::expect_settings(&app);
            }
            crate::dock::edit(&app, on);
        }
        _ => {}
    }
}

/// Sayfa açılınca sorar: olay, pencere daha yüklenirken gelmiş olabilir.
#[tauri::command]
pub fn widgets_editing(window: WebviewWindow) -> bool {
    match window.label() {
        LABEL => EDIT.load(Ordering::Acquire),
        DRAWER => DRAWER_EDIT.load(Ordering::Acquire),
        _ => false,
    }
}

fn desktop_edit(app: &AppHandle, on: bool) {
    let hwnd = window(app).and_then(|w| w.hwnd().ok()).map(win::Hwnd::new);
    if on && hwnd.is_none() {
        return;
    }
    if EDIT.swap(on, Ordering::AcqRel) == on {
        return;
    }
    layer::hold(on);
    crate::dock::edit(app, on);
    notch::poke(notch::LOOK);
    let Some(hwnd) = hwnd else { return };
    let place = |after| unsafe {
        let _ = SetWindowPos(hwnd.raw(), Some(after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    };
    if on {
        DRAG.store(false, Ordering::Release);
        unsafe {
            let _ = SetWindowRgn(hwnd.raw(), None, true);
        }
        place(HWND_TOPMOST);
        // Dock düzenleme yüzeyinin üstünde kalır (o da düzenleniyor).
        crate::dock::raise();
        let app = app.clone();
        // Esc sayfa yanıt vermese de bitirir: ekranı kaplayan pencere hiçbir durumda takılı kalmaz.
        let _ = std::thread::Builder::new().name("zodyvel-widgets-edit".into()).spawn(move || {
            while EDIT.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(50));
                if win::escape_down() {
                    desktop_edit(&app, false);
                }
            }
        });
    } else {
        // En alta inmek "hep üstte"yi de kaldırır; `settle` uygulamaların hemen arkasına koyar.
        place(HWND_BOTTOM);
        layer::settle();
        set_rects(hwnd, &REGION.lock().unwrap_or_else(|p| p.into_inner()));
    }
    let _ = app.emit_to(LABEL, EDIT_EVENT, on);
}

fn drawer_edit(app: &AppHandle, on: bool) {
    // Tek widget'lık çekmece (Kısayollar) ve ray düzenlenmez: bütün çekmece açılır.
    let whole = open_cell().is_none() && open_view().is_some_and(|(_, kind)| kind == Kind::Widgets);
    if on && !whole {
        let features = settings::current(app).features;
        let Some(m) = target_monitor().filter(|_| features.widgets && features.widgets_drawer) else { return };
        DRAWER_EDIT.store(true, Ordering::Release);
        drawer_open(app, &m, Kind::Widgets, None);
    }
    DRAWER_EDIT.store(on, Ordering::Release);
    let _ = app.emit_to(DRAWER, EDIT_EVENT, on);
}

/// Masaüstü ya da çekmece düzenleniyor mu.
pub fn editing() -> bool {
    desktop_editing() || DRAWER_EDIT.load(Ordering::Acquire)
}

/// Açık düzenlemeyi bitirir (profil geçişinden önce).
pub fn end_edit(app: &AppHandle) {
    desktop_edit(app, false);
    if DRAWER_EDIT.load(Ordering::Acquire) {
        drawer_edit(app, false);
    }
}

fn is_ours(window: &WebviewWindow) -> bool {
    window.label() == LABEL || window.label() == DRAWER
}

/// Yer, boyut ve (kaldırınca) liste kaydı. Ayarın geri kalanına dokunamaz. Async: disk yazma ana iş parçacığını tutmaz.
#[tauri::command]
pub async fn widgets_layout(window: WebviewWindow, app: AppHandle, places: Vec<Place>, list: Option<Vec<String>>) -> Result<(), String> {
    if !is_ours(&window) {
        return Err(tr("Bu pencere yerleşimi değiştiremez.").into());
    }
    // Her pencere yalnız kendi düzenini yazar: masaüstü ile çekmece birbirini etkilemez.
    if window.label() == DRAWER {
        return save(app, move |s| {
            s.features.drawer_places = places;
            if list.is_some() {
                s.features.drawer_list = list;
            }
        })
        .await;
    }
    save(app, move |s| {
        s.features.widget_places = places;
        if let Some(list) = list {
            s.features.widget_list = list;
        }
    })
    .await
}

/// Raydaki dişli paneli: halkaların sırası, görünümü ve çentikte ne açılacağı. Yalnız çekmece penceresi, yalnız bu alanlar.
#[tauri::command]
pub async fn widgets_rail(window: WebviewWindow, app: AppHandle, kind: String, change: rings::Change) -> Result<(), String> {
    let Some(kind) = Kind::parse(&kind).filter(|k| k.rail() && window.label() == DRAWER) else {
        return Err(tr("Bu pencere yerleşimi değiştiremez.").into());
    };
    save(app, move |s| change.apply(kind, &mut s.features)).await
}

/// Gösterge widget'larının seçimi: kart düzenlenirken hangi halkalar ve ortasında ne var. Masaüstü ve çekmece ortak.
#[tauri::command]
pub async fn widgets_gauges(window: WebviewWindow, app: AppHandle, change: rings::GaugeChange) -> Result<(), String> {
    if !is_ours(&window) {
        return Err(tr("Bu pencere yerleşimi değiştiremez.").into());
    }
    save(app, move |s| change.apply(&mut s.features)).await
}

/// Not widget'ında yazılan metin (Ayarlar › Saat notu ile aynı alan; uzunluğu orada sınırlanır).
#[tauri::command]
pub async fn widgets_note(window: WebviewWindow, app: AppHandle, text: String) -> Result<(), String> {
    if !is_ours(&window) {
        return Err(tr("Bu pencere notu değiştiremez.").into());
    }
    save(app, move |s| s.clock.note = text).await
}

async fn save(app: AppHandle, change: impl FnOnce(&mut settings::Settings) + Send + 'static) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || settings::modify(&app, change).map(|_| ())).await.map_err(|e| e.to_string())?
}

/// Yazı kutusuna yazan pencere ve odağın geri verileceği önceki pencere.
static TYPING: Mutex<Option<(String, Option<win::Hwnd>)>> = Mutex::new(None);

fn is_typing(label: &str) -> bool {
    TYPING.lock().unwrap_or_else(|p| p.into_inner()).as_ref().is_some_and(|(l, _)| l == label)
}

/// Yazma kipi (ada ile aynı yol): pencere normalde odak almaz; yazı kutusu açıkken geçici olarak alır, bitince odak
/// önceki pencereye döner. `label` None: yazma biter.
fn typing(app: &AppHandle, label: Option<&str>) {
    let handle = |label: &str| app.get_webview_window(label).and_then(|w| w.hwnd().ok()).map(win::Hwnd::new);
    let mut state = TYPING.lock().unwrap_or_else(|p| p.into_inner());
    match label {
        Some(label) => {
            let Some(hwnd) = handle(label) else { return };
            if state.as_ref().is_none_or(|(l, _)| l != label) {
                *state = Some((label.to_owned(), win::foreground().filter(|w| *w != hwnd)));
                win::set_activatable(hwnd, true);
            }
            drop(state);
            if let Some(w) = app.get_webview_window(label) {
                let _ = w.set_focus();
            }
        }
        None => {
            let Some((label, previous)) = state.take() else { return };
            drop(state);
            let Some(hwnd) = handle(&label) else { return };
            win::set_activatable(hwnd, false);
            // Kullanıcı bu arada başka pencereye geçtiyse odağa karışılmaz.
            if win::foreground() == Some(hwnd)
                && let Some(previous) = previous
            {
                win::set_foreground(previous);
            }
        }
    }
}

#[tauri::command]
pub fn widgets_typing(window: WebviewWindow, app: AppHandle, on: bool) {
    if is_ours(&window) && (on || is_typing(window.label())) {
        typing(&app, on.then(|| window.label()));
    }
}

/// Widget'a tıklayınca açılabilecek ada sekmeleri (`lib/tabs.ts`); başka hedef yok sayılır.
const TARGETS: [&str; 10] = ["ai", "music", "today", "todos", "agenda", "meters", "pc", "zody", "github", "ask"];

#[derive(Clone, Serialize)]
struct OpenMsg {
    action: &'static str,
    id: String,
}

/// Widget'tan adaya geçiş: ada ilgili sekmede açılır (kapalı modülün sekmesini ada kendisi eler).
#[tauri::command]
pub fn widgets_open(window: WebviewWindow, app: AppHandle, target: String) {
    // Karo panelinin altındaki "Adada aç": yalnız ada sekmesi.
    if window.label() == crate::dock::FLYOUT {
        open_on_island(&app, &target);
        return;
    }
    if !(is_ours(&window) || crate::dock::is_dock(window.label())) {
        return;
    }
    // Zody'ye sor çubuğu kendi penceresinde. Pencere komutun içinde kurulursa ana iş parçacığı kilitlenir: ayrı kurulur.
    if target == "ask" {
        std::thread::spawn(move || crate::ask::toggle(&app));
        return;
    }
    open_on_island(&app, &target);
}

/// Çentik AI görünümünü açıyor mu (`parts::sync`).
pub fn shows_ai_rail(s: &settings::Settings) -> bool {
    let f = &s.features;
    f.widgets && f.widgets_drawer && f.widgets_edge && Kind::of(s) == Kind::Ai
}

/// Widget masaüstünde, çekmecede ya da çentiğin kısayollarında duruyor mu (`parts::sync`).
pub fn uses(s: &settings::Settings, id: &str) -> bool {
    let f = &s.features;
    if !f.widgets {
        return false;
    }
    let has = |list: &[String]| list.iter().any(|w| w == id);
    if f.widgets_desktop {
        return has(&f.widget_list);
    }
    let cell = match id {
        "todos" => Some(notch::Cell::Todos),
        "timer" => Some(notch::Cell::Timer),
        "music" => Some(notch::Cell::Music),
        _ => None,
    };
    has(f.drawer_list.as_deref().unwrap_or(&f.widget_list)) || (f.widgets_edge && cell.is_some_and(|c| notch::Config::read(s).cells.contains(&c)))
}

/// Adayı verilen sekmede açar; bilinmeyen sekmede hiçbir şey yapmaz.
pub fn open_on_island(app: &AppHandle, target: &str) -> bool {
    if target == "ask" || !TARGETS.contains(&target) {
        return false;
    }
    // Yalnız widget'ta kullanılan parçanın adada sekmesi yoktur.
    let part = match target {
        "ai" => Some(Part::Agents),
        "music" => Some(Part::Music),
        "todos" => Some(Part::Todos),
        "agenda" => Some(Part::Agenda),
        "meters" => Some(Part::Meters),
        "pc" => Some(Part::System),
        "github" => Some(Part::Github),
        _ => None,
    };
    if part.is_some_and(|p| !settings::current(app).part_on(p)) {
        return false;
    }
    if let Some(shared) = app.try_state::<crate::island::Shared>() {
        crate::island::prewarm(app, &shared);
    }
    let _ = app.emit_to(crate::island::LABEL, "island://shortcut", OpenMsg { action: "openTab", id: target.to_owned() });
    true
}

// ───────────────────────── Çekmece (W2) ─────────────────────────
//
// Pencerelerin üstü kapalıyken widget'lara bakmak için: Ctrl+Alt+W ya da ekran kenarındaki çentik (`widgets/notch.rs`)
// widget panelini pencerelerin ÜSTÜNDE, seçilen kenardan açar. Fare çekilince, Esc'e basılınca, dışarı tıklanınca ya da
// kısayola tekrar basılınca geri gider. Çekmece odak almaz (yazdığın uygulama bozulmaz).
//
// - Ayrı, hep üstte bir pencere (`widgets-drawer`): masaüstü katmanındaki pencere pencerelerin arkasında kalır.
//   İlk açılışta kurulur; kapanınca gizlenir, `IDLE_DESTROY` boyunca açılmazsa yok edilir (WebView belleği geri verilir).
// - Çentik AI geçişini ya da bilgisayar görünümünü açıyorsa aynı pencerede ray vardır: halkalar, kart ve dişli ayrı
//   kutulardır; sayfa çıkıntının üstünü örter. Pencere yok edilmez, belleği düşürülüp hazır bekler (`kept_ready`): ray
//   beklemeden açılmalı.
// - Modül kapalıyken: pencere yok, kenar iş parçacığı yok, kısayol kayıtlı değil.
// - Açıkken ayrı bir izleyici (80 ms) yalnız çekmece görünürken çalışır; kapanınca biter.

/// Çekmece pencere etiketi.
pub const DRAWER: &str = "widgets-drawer";
/// Pencere genişliği (mantıksal px): panel 400, yanında Kısayollar çentiği ve açılırken küçük taşma payı (Drawer.svelte).
/// Panelin dışı tıklamayı geçirir (`widgets_region`).
const DRAWER_W: f64 = 400.0 + notch::BAR_W + 8.0;
/// Panelin kullanılabilir alanın üst ve alt sınırından uzaklığı (mantıksal px).
const DRAWER_GAP: f64 = 18.0;
/// Gizlenen çekmece bu kadar açılmazsa tamamen kapanır ya da hazır beklemeye geçer.
const IDLE_DESTROY: Duration = Duration::from_secs(120);
/// Sayfa bu kadar sürede yüklenmezse açılıştan vazgeçilir.
const LOAD_LIMIT: Duration = Duration::from_secs(20);

/// Çekmece açık (ya da kapanış animasyonunda) mı.
static OPEN: AtomicBool = AtomicBool::new(false);
/// Kapanış animasyonu oynuyor (`OPEN` hâlâ true).
static CLOSING: AtomicBool = AtomicBool::new(false);
/// Çekmece sayfası yüklendi mi. Yüklenene kadar ekranda bir şey yoktur: süreyle, tıklamayla ya da kısayola ikinci
/// basışla kapanmaz (yoksa yavaş açılışta çekmece hiç görünmeden kapanıyordu).
static READY: AtomicBool = AtomicBool::new(false);
/// Pencere kurma ve boşta kapatma tek tek yapılır.
static WINDOW: Mutex<()> = Mutex::new(());
/// Görünen kutular (fiziksel piksel, pencereye göre); sayfa bildirir. Panel tek kutu; ray, kart ve dişli ayrı ayrı.
static BOXES: Mutex<Vec<[i32; 4]>> = Mutex::new(Vec::new());
/// Raydaki kart iğneli: fare gidince ya da başka yere tıklanınca kapanmaz.
static PINNED: AtomicBool = AtomicBool::new(false);
/// Ray kapanmaya başladığından beri imleç çıkıntının üstünde (Esc): kapanınca kendiliğinden yeniden açılmaz.
static STAYED: AtomicBool = AtomicBool::new(false);
/// Pencere hazır bekliyor, belleği düşürüldü.
static RESTING: AtomicBool = AtomicBool::new(false);
/// Çekmecenin son açılışı; sayfa hem olayla alır hem yüklenince sorar.
static VIEW: Mutex<Option<(String, View)>> = Mutex::new(None);

/// Çekmece sayfasının bilmesi gerekenler; ölçüler mantıksal px, pencerenin üstüne göre.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct View {
    /// Açılış sırası: kapanış haberi eski açılışa aitse sayılmaz.
    turn: u64,
    kind: Kind,
    side: &'static str,
    /// Yalnız bu widget (Kısayollar); None: bütün çekmece.
    only: Option<&'static str>,
    /// Kenardan uzaklık (Kısayollar çentiği görünür kalır).
    offset: f64,
    /// Çentiğin ortası ve boyu: panel buradan büyür.
    center: f64,
    notch: f64,
    /// Panelin kalabileceği aralık.
    top: f64,
    bottom: f64,
    /// Bu derlemede marka logosu var mı (raydaki "Görünüm" seçeneği).
    logo: bool,
}

fn view_of(m: &Monitor, config: &notch::Config, area: win::Rect, kind: Kind, only: Option<&'static str>, turn: u64) -> View {
    let rect = config.place(m, area);
    let y = |v: f64| (v - f64::from(m.rect.top)) / m.scale;
    View {
        turn,
        kind,
        side: if config.side == notch::Side::Left { "left" } else { "right" },
        only,
        offset: config.offset(),
        center: y(f64::from(rect.top + rect.bottom) / 2.0),
        notch: config.size().1,
        top: y(f64::from(area.top)) + DRAWER_GAP,
        bottom: y(f64::from(area.bottom)) - DRAWER_GAP,
        logo: LOGO,
    }
}

/// Açık (kapanış animasyonu dahil) olan: (ekran, ne).
fn open_view() -> Option<(String, Kind)> {
    let view = VIEW.lock().unwrap_or_else(|p| p.into_inner());
    view.as_ref().filter(|_| OPEN.load(Ordering::Acquire)).map(|(m, v)| (m.clone(), v.kind))
}

/// Bu ekranda ray açık mı. Sayfa çıkıntının üstünü örter: çıkıntı o sırada öne alınmaz.
fn rail_on(monitor: &str) -> bool {
    open_view().is_some_and(|(m, kind)| m == monitor && kind.rail())
}

/// Çentiğin üstünden geçmek açık olanı değiştirmesin mi: kısayolla açılan başka görünüm ya da iğneli kart. Basmak
/// yine de değiştirir.
fn keeps(kind: Kind) -> bool {
    !CLOSING.load(Ordering::Acquire) && open_view().is_some_and(|(_, open)| open != kind || PINNED.load(Ordering::Acquire))
}

/// Pencere hazır beklesin mi: çentik ray açıyor. Ray 2 dakikadan uzun aradan sonra da beklemeden gelmeli.
fn kept_ready(s: &settings::Settings) -> bool {
    let f = &s.features;
    f.widgets && f.widgets_drawer && f.widgets_edge && Kind::of(s).rail()
}

/// Açık çekmecede tek widget varsa: (ekran, widget). Kısayollar o simgeyi vurgular.
fn open_cell() -> Option<(String, &'static str)> {
    let view = VIEW.lock().unwrap_or_else(|p| p.into_inner());
    view.as_ref().filter(|_| OPEN.load(Ordering::Acquire)).and_then(|(m, v)| v.only.map(|id| (m.clone(), id)))
}

/// Sayfa yüklenince: son açılış (olay, pencere daha yüklenirken gelmiş olabilir).
#[tauri::command]
pub fn widgets_drawer_view(window: WebviewWindow) -> Option<View> {
    if window.label() == DRAWER {
        READY.store(true, Ordering::Release);
    }
    let view = VIEW.lock().unwrap_or_else(|p| p.into_inner());
    view.as_ref().filter(|_| window.label() == DRAWER && OPEN.load(Ordering::Acquire)).map(|(_, v)| v.clone())
}

/// Her açılış/gizleme artar: eski izleyici ve bekleyen "boşta yok et" sayacı eskiyse bir şey yapmaz.
static TURN: AtomicU64 = AtomicU64::new(0);
/// Kenar iş parçacığının nesli: değişince eski iş parçacığı biter.
static EDGE: AtomicU64 = AtomicU64::new(0);

fn drawer(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(DRAWER)
}

/// Çekmece şimdi açılabilir mi: modül ve çekmece açık. "Yalnız masaüstünde" yalnız çentiği gizler; kısayol hep açar.
fn allowed(app: &AppHandle) -> bool {
    let f = settings::current(app).features;
    f.widgets && f.widgets_drawer
}

/// Çentik Ayarlar'daki modelden sürükleniyor (Ayarlar penceresi açıkken de görünsün).
fn notch_dragged() -> bool {
    NOTCH_LIVE.lock().unwrap_or_else(|p| p.into_inner()).is_some()
}

/// Masaüstündeki widget'lardan en az biri görünüyor mu (hepsi uygulama pencerelerinin altındaysa ölçüm yapılmaz).
pub fn desktop_seen(app: &AppHandle) -> bool {
    if EDIT.load(Ordering::Acquire) {
        return true;
    }
    let Some(own) = window(app).and_then(|w| w.hwnd().ok()).map(win::Hwnd::new) else { return false };
    let Some(at) = win::window_rect(own) else { return true };
    let boxes = REGION.lock().unwrap_or_else(|p| p.into_inner()).clone();
    boxes.iter().flat_map(|b| probes(*b)).any(|(x, y)| win::desktop_at(at.left + x, at.top + y, Some(own)))
}

/// Kutunun ortası ve köşelerinden biraz içerisi (saf, testli).
fn probes([l, t, r, b]: [i32; 4]) -> [(i32, i32); 5] {
    let (dx, dy) = ((r - l) / 8, (b - t) / 8);
    [((l + r) / 2, (t + b) / 2), (l + dx, t + dy), (r - dx, t + dy), (l + dx, b - dy), (r - dx, b - dy)]
}

/// Modül ya da çekmece kapandı: çekmece penceresi yok edilir, izleyici biter.
fn drawer_destroy(app: &AppHandle) {
    TURN.fetch_add(1, Ordering::AcqRel);
    OPEN.store(false, Ordering::Release);
    DRAWER_EDIT.store(false, Ordering::Release);
    PINNED.store(false, Ordering::Release);
    notch::poke(notch::LOOK);
    if let Some(w) = drawer(app) {
        let _ = w.destroy();
    }
}

/// Kısayolun yapacağı iş.
#[derive(Debug, PartialEq, Eq)]
enum Toggle {
    Open,
    Close,
    Wait,
}

/// `open`: açık duran görünüm (kapanan sayılmaz).
fn toggle(open: Option<Kind>, ready: bool) -> Toggle {
    match open {
        Some(Kind::Widgets) if ready => Toggle::Close,
        // Sayfa daha yükleniyorsa ikinci basış "gelmedi, bir daha basayım" demektir.
        Some(Kind::Widgets) => Toggle::Wait,
        // Ray açıksa yerine widget'lar gelir.
        _ => Toggle::Open,
    }
}

/// Kısayol: widget çekmecesi açıksa kapatır, değilse imlecin bulunduğu ekranda bütün çekmeceyi açar (çentik Kısayollar
/// biçiminde ya da ray açacak olsa da).
pub fn drawer_toggle(app: &AppHandle) {
    let open = open_view().map(|(_, kind)| kind).filter(|_| !CLOSING.load(Ordering::Acquire));
    match toggle(open, READY.load(Ordering::Acquire)) {
        Toggle::Close => drawer_close(app),
        Toggle::Wait => {}
        Toggle::Open => {
            if let Some(m) = target_monitor().filter(|_| allowed(app)) {
                drawer_open(app, &m, Kind::Widgets, None);
            }
        }
    }
}

/// İmlecin ekranını bulur (yoksa birincil).
fn target_monitor() -> Option<Monitor> {
    let monitors = win::monitors();
    let cursor = win::cursor();
    cursor
        .and_then(|(x, y)| monitors.iter().find(|m| m.rect.contains(x, y)).cloned())
        .or_else(|| monitors.iter().find(|m| m.primary).cloned())
        .or_else(|| monitors.first().cloned())
}

/// Çekmece penceresi; yoksa gizli kurar. Ana iş parçacığından çağrılmamalı (kurulum onu bekler).
fn drawer_window(app: &AppHandle) -> Option<WebviewWindow> {
    let _one = WINDOW.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(w) = drawer(app) {
        return Some(w);
    }
    READY.store(false, Ordering::Release);
    RESTING.store(false, Ordering::Release);
    BOXES.lock().unwrap_or_else(|p| p.into_inner()).clear();
    let w = match builder(app, DRAWER, "widgets-drawer.html", true).build() {
        Ok(w) => w,
        Err(error) => {
            debuglog::line(format!("widget çekmecesi kurulamadı: {error}"));
            return None;
        }
    };
    if let Ok(raw) = w.hwnd() {
        let hwnd = win::Hwnd::new(raw);
        win::make_tool_window(hwnd);
        crate::backdrop::bare(hwnd);
        let _ = app.run_on_main_thread(move || win::no_mouse_activate(hwnd));
        // Sayfa kutuları bildirene kadar hiçbir yere tıklanmaz.
        set_rects(hwnd, &[]);
    }
    debuglog::line("widget çekmecesi: pencere kuruldu");
    Some(w)
}

/// `IDLE_DESTROY` boyunca açılmadıysa pencereyi yok eder ya da hazır beklemeye alır (kendi iş parçacığında çağrılır,
/// bekler).
fn destroy_if_idle(app: &AppHandle, turn: u64) {
    std::thread::sleep(IDLE_DESTROY);
    let _one = WINDOW.lock().unwrap_or_else(|p| p.into_inner());
    if TURN.load(Ordering::Acquire) == turn
        && let Some(w) = drawer(app)
    {
        // Sayfası hiç yüklenememiş pencere bekletilmez.
        if READY.load(Ordering::Acquire) && kept_ready(&settings::current(app)) {
            if !RESTING.swap(true, Ordering::AcqRel) {
                // Sayfa kartlarını ve veri akışlarını bırakır, WebView belleğini geri verir.
                let _ = app.emit_to(DRAWER, "drawer://rest", ());
                crate::island::set_memory_low_of(app, DRAWER, true);
                debuglog::line("widget çekmecesi: boşta, hazır bekliyor");
            }
            return;
        }
        let _ = w.destroy();
        debuglog::line("widget çekmecesi: boşta, pencere kapandı");
    }
}

/// Gizli pencerenin boşta sayacı.
fn idle(app: &AppHandle, turn: u64) {
    let app = app.clone();
    let _ = std::thread::Builder::new().name("zodyvel-widgets-idle".into()).spawn(move || destroy_if_idle(&app, turn));
}

/// Pencerenin hazır beklemesi bitti (görünüm ya da çentik ayarı değişti): açılmazsa o da boşta kapanır.
fn stop_waiting(app: &AppHandle) {
    if drawer(app).is_some() && !OPEN.load(Ordering::Acquire) {
        idle(app, TURN.load(Ordering::Acquire));
    }
}

fn drawer_open(app: &AppHandle, m: &Monitor, kind: Kind, only: Option<&'static str>) {
    let config = notch::Config::read(&settings::current(app));
    let area = notch::area(m);
    let width = (DRAWER_W * m.scale).round() as i32;
    let (x, y) = (if config.side == notch::Side::Left { area.left } else { area.right - width }, m.rect.top);
    let height = (m.rect.bottom - m.rect.top).max(1);
    let turn = {
        let mut last = VIEW.lock().unwrap_or_else(|p| p.into_inner());
        let steady = OPEN.load(Ordering::Acquire) && !CLOSING.load(Ordering::Acquire);
        if steady && last.as_ref().is_some_and(|(id, v)| *id == m.id && v.kind == kind && v.only == only) {
            return;
        }
        let turn = TURN.fetch_add(1, Ordering::AcqRel) + 1;
        *last = Some((m.id.clone(), view_of(m, &config, area, kind, only, turn)));
        PINNED.store(false, Ordering::Release);
        STAYED.store(false, Ordering::Release);
        CLOSING.store(false, Ordering::Release);
        OPEN.store(true, Ordering::Release);
        turn
    };
    let Some(w) = drawer_window(app) else {
        OPEN.store(false, Ordering::Release);
        return;
    };
    if RESTING.swap(false, Ordering::AcqRel) {
        crate::island::set_memory_low_of(app, DRAWER, false);
    }
    let _ = w.set_position(PhysicalPosition::new(x, y));
    let _ = w.set_size(PhysicalSize::new(width as u32, height as u32));
    if let Ok(raw) = w.hwnd() {
        win::show_without_focus(win::Hwnd::new(raw));
    }
    let view = VIEW.lock().unwrap_or_else(|p| p.into_inner()).as_ref().map(|(_, v)| v.clone());
    let _ = app.emit_to(DRAWER, "drawer://open", view);
    crate::system::wake(app);
    // Çentik çekmecenin üstünde kalır: açıkken de tutulup sürüklenebilir. Rayın altında kalır (`rail_on`).
    notch::poke(notch::LOOK);
    watch(app.clone(), turn, m.clone(), kind, config.place(m, area));
}

/// Kapanışı başlatır: sayfa animasyonu oynatıp `widgets_drawer_hidden` çağırır (yedek: izleyici zorla gizler).
fn drawer_close(app: &AppHandle) {
    if !CLOSING.swap(true, Ordering::AcqRel) {
        let _ = app.emit_to(DRAWER, "drawer://close", ());
    }
}

/// Raydaki kart iğnelendi ya da iğnesi kalktı. Eski açılışın haberi sayılmaz; her açılış iğnesiz başlar.
#[tauri::command]
pub fn widgets_drawer_pin(window: WebviewWindow, turn: u64, on: bool) {
    if window.label() == DRAWER && OPEN.load(Ordering::Acquire) && TURN.load(Ordering::Acquire) == turn {
        PINNED.store(on, Ordering::Release);
    }
}

/// Sayfa kapanış animasyonunu bitirdi: pencere gizlenir, boşta kalırsa yok edilir.
#[tauri::command]
pub fn widgets_drawer_hidden(window: WebviewWindow, app: AppHandle, turn: u64) {
    // Kapanırken yeniden açıldıysa eski kapanışın haberi pencereyi gizlemez.
    if window.label() == DRAWER && TURN.load(Ordering::Acquire) == turn {
        hide_now(&app);
    }
}

/// Çekmece açıksa animasyonsuz gizler (çentik sürüklenirken, kenar ya da biçim değişince, sayfa gecikince). Sayfa da
/// öğrenir: sonraki açılışı baştan oynatır.
fn hide_open(app: &AppHandle) {
    if OPEN.load(Ordering::Acquire) {
        hide_now(app);
        let _ = app.emit_to(DRAWER, "drawer://hidden", ());
    }
}

fn save_notch_y(app: &AppHandle, y: f64) {
    if let Err(error) = settings::modify(app, |s| s.features.notch_y = y) {
        debuglog::line(format!("widget çentiği: yükseklik kaydedilemedi: {error}"));
    }
}

/// Kısayollar'da görünen bir sayı değişmiş olabilir (Bugün, su). Çentik yoksa ya da ince biçimdeyse iş yapılmaz.
pub fn data_changed() {
    notch::poke(notch::DATA);
}

/// Çentiği ilgilendiren bir ayar değişti mi (renk, hareket ve simgelerin modülleri dahil).
pub fn notch_differs(prev: &settings::Settings, next: &settings::Settings) -> bool {
    notch::Config::read(prev) != notch::Config::read(next)
}

pub fn notch_config(app: &AppHandle, prev: &settings::Settings, next: &settings::Settings) {
    *NOTCH_LIVE.lock().unwrap_or_else(|p| p.into_inner()) = None;
    notch::poke(notch::CONFIG);
    match (kept_ready(prev), kept_ready(next)) {
        (false, true) => prewarm_drawer(app),
        (true, false) => stop_waiting(app),
        _ => {}
    }
}

/// Onay ya da cevap bekleyen oturum var mı (`agents`, yalnız değişince): AI geçişinin çıkıntısındaki nokta sarı olur.
pub fn waiting(on: bool) {
    notch::waiting(on);
}

fn hide_now(app: &AppHandle) {
    if is_typing(DRAWER) {
        typing(app, None);
    }
    let stayed = STAYED.swap(false, Ordering::AcqRel);
    PINNED.store(false, Ordering::Release);
    OPEN.store(false, Ordering::Release);
    notch::poke(notch::LOOK);
    if DRAWER_EDIT.load(Ordering::Acquire) {
        drawer_edit(app, false);
    }
    if let Some(w) = drawer(app)
        && let Ok(raw) = w.hwnd()
    {
        win::hide(win::Hwnd::new(raw));
    }
    if stayed {
        notch::poke(notch::STAY);
    }
    idle(app, TURN.fetch_add(1, Ordering::AcqRel) + 1);
}

/// Açık çekmeceyi izler: fare çekilince, dışarı tıklanınca ya da Esc'te kapatır (karar: `widgets/track.rs`). Yalnız
/// açıkken yaşar. `nub`: çentiğin ekrandaki yeri.
fn watch(app: AppHandle, turn: u64, m: Monitor, kind: Kind, nub: win::Rect) {
    let _ = std::thread::Builder::new().name("zodyvel-widgets-drawer".into()).spawn(move || {
        let started = Instant::now();
        let mut track = Track::new(kind, started);
        let mut closing: Option<Closing> = None;
        // Açık ray çıkıntının üstünü örter: fare oradaysa çentik değil, sayfa görür.
        let on_nub = || kind.rail() && win::cursor().is_some_and(|(x, y)| nub.contains(x, y));
        loop {
            std::thread::sleep(Duration::from_millis(80));
            if TURN.load(Ordering::Acquire) != turn || !OPEN.load(Ordering::Acquire) {
                return;
            }
            let now = Instant::now();
            // Kapanışı kısayol ya da çentik (tam ekran) de başlatmış olabilir.
            if closing.is_none() && CLOSING.load(Ordering::Acquire) {
                closing = Some(Closing::new(on_nub(), now));
            }
            if let Some(closing) = &mut closing {
                if closing.returned(on_nub(), now) {
                    drawer_open(&app, &m, kind, None);
                    return;
                }
                STAYED.store(closing.stays(), Ordering::Release);
                if closing.elapsed(now) >= kind::FORCE_HIDE {
                    hide_open(&app);
                    // Sayfa yanıt vermiyor. Boşta kapanan pencere nasılsa yenilenir, hazır bekleyen hep böyle kalırdı.
                    if kept_ready(&settings::current(&app)) {
                        drawer_destroy(&app);
                        prewarm_drawer(&app);
                    }
                    return;
                }
                continue;
            }
            let Some(rect) = drawer(&app).and_then(|w| w.hwnd().ok()).and_then(|raw| win::window_rect(win::Hwnd::new(raw))) else {
                return;
            };
            let esc = win::escape_down();
            if !READY.load(Ordering::Acquire) {
                if esc || started.elapsed() >= LOAD_LIMIT {
                    hide_now(&app);
                    return;
                }
                track.loading(now);
                continue;
            }
            if DRAWER_EDIT.load(Ordering::Acquire) {
                track.editing(esc);
                if esc {
                    drawer_edit(&app, false);
                }
                continue;
            }
            // Sayfanın kutuları ya da çentik; pencerenin boş kısmı sayılmaz.
            let on_page = || {
                let boxes = BOXES.lock().unwrap_or_else(|p| p.into_inner());
                win::cursor().is_some_and(|at| track::on_boxes(&boxes, rect, at))
            };
            let seen = Seen {
                inside: notch::over() || on_nub() || on_page(),
                esc,
                pressed: win::left_button_down(),
                typing: is_typing(DRAWER),
                pinned: PINNED.load(Ordering::Acquire),
            };
            if track.step(seen, now) {
                let start = Closing::new(on_nub(), now);
                // Hareket kapalıyken sayfa hemen gizlenir: kapat demeden önce yazılır.
                STAYED.store(start.stays(), Ordering::Release);
                closing = Some(start);
                drawer_close(&app);
            }
        }
    });
}

/// Çekmece ayarı değişti: çentiğin iş parçacığını (yeniden) kurar (modül, çekmece ve `widgets_edge` açıksa tek iş
/// parçacığı, değilse hiçbiri). Çekmece kapalıysa penceresi de yok edilir; çentik ray açacaksa hazırlanır.
pub fn edge(app: &AppHandle) {
    let generation = EDGE.fetch_add(1, Ordering::AcqRel) + 1;
    // Eski iş parçacığı uyanır, artık geçerli olmadığını görüp pencereleriyle biter.
    notch::poke(notch::LOOK);
    let s = settings::current(app);
    let f = &s.features;
    if !f.widgets_drawer {
        drawer_destroy(app);
    }
    if !(f.widgets && f.widgets_drawer && f.widgets_edge) {
        stop_waiting(app);
        return;
    }
    if kept_ready(&s) {
        prewarm_drawer(app);
    }
    let app = app.clone();
    let _ = std::thread::Builder::new().name("zodyvel-widgets-edge".into()).spawn(move || {
        notch::run(&app, || EDGE.load(Ordering::Acquire) == generation);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widget_counts_as_used_only_where_it_is_shown() {
        let mut s = settings::Settings::default();
        (s.features.widgets, s.features.widgets_desktop) = (true, true);
        s.features.widget_list = vec!["todos".into()];
        s.features.drawer_list = Some(vec!["timer".into()]);
        assert!(uses(&s, "todos") && !uses(&s, "timer"), "masaüstündeyken çekmecenin listesi sayılmaz");
        s.features.widgets_desktop = false;
        assert!(!uses(&s, "todos") && uses(&s, "timer"));
        // Çentiğin kısayolu da widget'ı açar; modülün widget'ı kapalıysa simgesi yoktur.
        (s.features.widgets_edge, s.features.notch_style) = (true, "shortcuts".into());
        assert!(uses(&s, "todos"));
        s.modules.todos_widget = Some(false);
        assert!(!uses(&s, "todos"));
        s.features.widgets = false;
        assert!(!uses(&s, "timer"));
    }

    #[test]
    fn boxes_scale_and_bad_input_dropped() {
        let boxes = [[10.0, 20.0, 100.0, 50.0], [f64::NAN, 0.0, 10.0, 10.0], [0.0, 0.0, -5.0, 10.0], [0.0, 0.0, 1e9, 10.0]];
        let out = physical_boxes(&boxes, 1.5);
        assert_eq!(out, vec![[15, 30, 165, 105]]);
    }

    #[test]
    fn drawer_view_follows_side_scale_and_dock() {
        let m = Monitor { id: "b".into(), rect: win::Rect { left: -2560, top: -200, right: 0, bottom: 1240 }, scale: 1.5, primary: false };
        // Dock altta 132 px yer tutuyor.
        let area = win::Rect { bottom: 1108, ..m.rect };
        let mut s = settings::Settings::default();
        let v = view_of(&m, &notch::Config::read(&s), area, Kind::Widgets, None, 7);
        assert_eq!((v.turn, v.side, v.only, v.offset, v.top, v.bottom), (7, "right", None, 0.0, 18.0, 854.0));
        assert!((v.center - 0.46 * 960.0).abs() < 1.0, "{}", v.center);
        (s.features.notch_side, s.features.notch_style, s.features.notch_y) = ("left".into(), "shortcuts".into(), 100.0);
        let v = view_of(&m, &notch::Config::read(&s), area, Kind::Widgets, Some("water"), 8);
        assert_eq!((v.side, v.only, v.offset), ("left", Some("water"), notch::BAR_W));
        assert!(v.center + v.notch / 2.0 <= v.bottom + 2.1, "çentik dock'a girmez");
    }

    #[test]
    fn rail_view_starts_from_the_short_nub() {
        let m = Monitor { id: "a".into(), rect: win::Rect { left: 0, top: 0, right: 2880, bottom: 1800 }, scale: 2.0, primary: true };
        let mut s = settings::Settings::default();
        s.modules.agents = true;
        (s.features.drawer_kind, s.features.notch_style, s.features.notch_y) = ("ai".into(), "shortcuts".into(), 50.0);
        let config = notch::Config::read(&s);
        let v = view_of(&m, &config, m.rect, Kind::of(&s), None, 3);
        assert_eq!((v.kind, v.offset, v.center, v.notch), (Kind::Ai, 0.0, 450.0, 60.0));
        let json = serde_json::to_value(&v).unwrap();
        assert_eq!((json["kind"].as_str(), json["logo"].as_bool()), (Some("ai"), Some(LOGO)));
        // Kısayol aynı çentikte widget çekmecesini açar: panel çıkıntıdan büyür.
        let v = view_of(&m, &config, m.rect, Kind::Widgets, None, 4);
        assert_eq!((v.kind, v.offset, v.center, v.notch), (Kind::Widgets, 0.0, 450.0, 60.0));
    }

    #[test]
    fn window_waits_ready_only_while_the_notch_opens_a_rail() {
        let mut s = settings::Settings::default();
        s.modules.agents = true;
        (s.features.widgets, s.features.widgets_drawer, s.features.widgets_edge) = (true, true, true);
        assert!(!kept_ready(&s), "widget çekmecesi 2 dakika sonra kapanır");
        s.features.drawer_kind = "ai".into();
        assert!(kept_ready(&s));
        let without: [fn(&mut settings::Settings); 4] =
            [|s| s.features.widgets = false, |s| s.features.widgets_drawer = false, |s| s.features.widgets_edge = false, |s| s.modules.agents = false];
        for off in without {
            let mut s = s.clone();
            off(&mut s);
            assert!(!kept_ready(&s), "kapalı modül RAM tutmaz");
        }
    }

    #[test]
    fn shortcut_always_brings_the_widgets() {
        assert_eq!((toggle(None, true), toggle(None, false)), (Toggle::Open, Toggle::Open));
        assert_eq!((toggle(Some(Kind::Widgets), true), toggle(Some(Kind::Widgets), false)), (Toggle::Close, Toggle::Wait));
        assert_eq!((toggle(Some(Kind::Ai), true), toggle(Some(Kind::Ai), false)), (Toggle::Open, Toggle::Open), "ray açıksa yerine gelir");
    }

    #[test]
    fn settings_map_gives_the_notch_area_in_logical_px() {
        let m = Monitor { id: "b".into(), rect: win::Rect { left: -2560, top: -200, right: 0, bottom: 1240 }, scale: 1.5, primary: false };
        let screen = place::screens(std::slice::from_ref(&m)).remove(0);
        let s = map_screen(screen, &m, win::Rect { top: -140, bottom: 1108, ..m.rect });
        assert_eq!((s.top, s.bottom), (40.0, 872.0));
        let json = serde_json::to_value(&s).unwrap();
        assert_eq!((json["id"].as_str(), json["w"].as_i64(), json["top"].as_f64()), (Some("b"), Some(2560), Some(40.0)), "ekran alanları düz durur");
    }

    #[test]
    fn live_notch_place_rejects_bad_input() {
        assert_eq!(live_place(Some("left"), Some(140.0)), Some((notch::Side::Left, 100.0)));
        assert_eq!(live_place(Some("right"), Some(33.0)), Some((notch::Side::Right, 33.0)));
        for (side, y) in [(None, Some(10.0)), (Some("top"), Some(10.0)), (Some("left"), None), (Some("left"), Some(f64::NAN))] {
            assert_eq!(live_place(side, y), None);
        }
    }

    #[test]
    fn probes_stay_inside_the_box() {
        for (x, y) in probes([15, 30, 165, 105]) {
            assert!((15..165).contains(&x) && (30..105).contains(&y), "{x},{y}");
        }
    }

    #[test]
    fn box_count_is_capped() {
        let boxes = vec![[0.0, 0.0, 10.0, 10.0]; 100];
        assert_eq!(physical_boxes(&boxes, 1.0).len(), MAX_RECTS);
    }
}
