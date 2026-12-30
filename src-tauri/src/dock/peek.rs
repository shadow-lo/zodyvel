//! Dock önizleme kartı (design/dock-tepsi-widget.html bölüm 2): penceresi olan simgenin üstünde kısa bir
//! bekleyişten sonra, simgenin üstünde ayrı küçük bir pencere (`dock-preview`). Svelte kartın çerçevesini, başlığını
//! ve X'ini çizer, görüntü yuvalarının yerini (istemci alanına göre fiziksel piksel) bildirir; burası her yuvaya
//! `preview::Thumb` kaydeder (DWM görüntüyü kendisi çizer, yoklama yok).
//!
//! - Pencere dock açılınca gizli kurulur (`dock::prewarm`) ve bekler; dock kapanınca yok edilir (kapalı özellik iş yapmaz).
//! - Odak almaz (`WS_EX_NOACTIVATE`): karta tıklamak öndeki pencereyi bozmaz, seçilen pencere öne gelir.
//! - Fare simgeden ve karttan ayrılınca `HIDE_MS` sonra gizlenir; küçük resim kayıtları o an silinir.
//! - Yuva bildirimi bir kuşak numarası taşır: başka simgeye geçerken eski bildirim yeni kartlara görüntü koymaz.

use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use super::preview::Thumb;
use crate::settings::BROWSER_ARGS;
use crate::win::{self, Hwnd, Rect};

pub const LABEL: &str = "dock-preview";
/// Kart ölçüleri (CSS pikseli); `src/dock/preview/Preview.svelte` ile aynı.
const CARD_W: f64 = 176.0;
const CARD_MIN_W: f64 = 120.0;
const CARD_H: f64 = 142.0;
const GAP: f64 = 8.0;
/// Panel iç boşluğu + kenarlık (her yanda).
const EDGE: f64 = 9.0;
/// Panelin ekran kenarlarından payı (CSS pikseli).
const MARGIN: f64 = 8.0;
/// Fare ayrıldıktan sonra kapanma gecikmesi: simgeden karta geçiş arası kapanmasın.
const HIDE_MS: u64 = 300;
/// X ile kapatılan pencere bu kadar süre karttan gizli kalır (ms). Gerçekten kapanınca zaten düşer; uygulama
/// "kaydedilsin mi?" diye sorup açık kalırsa süre bitince kart geri gelir.
pub const CLOSING_MS: u64 = 3000;

/// Kapatılmakta olan pencereler (saf, testli): (pencere, kapatma isteği zamanı ms).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Closing(Vec<(u64, u64)>);

impl Closing {
    pub fn add(&mut self, hwnd: u64, now: u64) {
        self.0.retain(|(h, _)| *h != hwnd);
        self.0.push((hwnd, now));
    }

    /// Süresi dolan ya da artık var olmayan kayıtlar atılır; kalanlar `windows`'tan çıkarılır.
    pub fn filter(&mut self, windows: Vec<u64>, now: u64, alive: impl Fn(u64) -> bool) -> Vec<u64> {
        self.0.retain(|&(h, at)| now.saturating_sub(at) < CLOSING_MS && alive(h));
        windows.into_iter().filter(|w| !self.0.iter().any(|(h, _)| h == w)).collect()
    }
}

static CLOSING: Mutex<Closing> = Mutex::new(Closing(Vec::new()));

fn now_ms() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64
}

fn is_window(hwnd: u64) -> bool {
    unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(windows::Win32::Foundation::HWND(hwnd as *mut _))) }.as_bool()
}

/// Kapatılmakta olanlar çıkarılmış pencere listesi.
fn without_closing(windows: Vec<u64>) -> Vec<u64> {
    CLOSING.lock().unwrap_or_else(|p| p.into_inner()).filter(windows, now_ms(), is_window)
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    hwnd: u64,
    title: String,
}

/// Arayüze giden içerik (`preview://show`).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Show {
    turn: u64,
    key: String,
    name: String,
    cards: Vec<Card>,
    card_w: f64,
}

#[derive(Clone, Default)]
struct Anchor {
    /// Üstüne gelinen dock penceresinin etiketi.
    dock: String,
    key: String,
    /// Düğmenin dock penceresindeki yeri (CSS pikseli).
    left: f64,
    width: f64,
}

#[derive(Default)]
struct Peek {
    turn: u64,
    anchor: Option<Anchor>,
    windows: Vec<u64>,
    show: Option<Show>,
    thumbs: Vec<Thumb>,
    over_dock: bool,
    over_card: bool,
    visible: bool,
}

static PEEK: Mutex<Option<Peek>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Peek) -> R) -> R {
    f(PEEK.lock().unwrap_or_else(|p| p.into_inner()).get_or_insert_with(Peek::default))
}

/// Kaç kart ve kart genişliği (saf, testli): sığarsa 176 px; sığmazsa daralır (en az 120 px), o da sığmazsa sığan
/// kadar kart gösterilir. `avail` panelin kullanabileceği genişlik (CSS pikseli).
pub fn layout(count: usize, avail: f64) -> (usize, f64) {
    if count == 0 {
        return (0, CARD_W);
    }
    let inner = (avail - 2.0 * EDGE).max(0.0);
    let n = count as f64;
    let width = ((inner - GAP * (n - 1.0)) / n).min(CARD_W);
    if width >= CARD_MIN_W {
        return (count, width.floor());
    }
    let fit = (((inner + GAP) / (CARD_MIN_W + GAP)).floor() as usize).clamp(1, count);
    (fit, CARD_MIN_W)
}

/// Panelin boyutu (CSS pikseli).
pub fn panel_size(count: usize, card_w: f64) -> (f64, f64) {
    let n = count.max(1) as f64;
    (n * card_w + (n - 1.0) * GAP + 2.0 * EDGE, CARD_H + 2.0 * EDGE)
}

/// Önizleme açık mı (dock'un saklanması: fare kartın üstündeyken dock kullanımda sayılır).
pub fn shown() -> bool {
    with(|p| p.visible)
}

/// Pencereyi duruma uydurur (ana iş parçacığında, sırayla). Göster ve gizle aynı yoldan geçer: Tauri'nin `hide()`'ı
/// pencereyi kendisi göstermediyse hiçbir şey yapmıyor, kart ekranda kalıyordu. Durum iş çalışırken okunur; geç
/// kalan bir "göster" kapanmış kartı geri getiremez.
fn sync_window(app: &AppHandle) {
    let Some(raw) = app.get_webview_window(LABEL).and_then(|w| w.hwnd().ok()) else { return };
    let hwnd = Hwnd::new(raw);
    let _ = app.run_on_main_thread(move || if shown() { win::show_without_focus(hwnd) } else { win::hide(hwnd) });
}

/// Önizleme penceresi aynı anda iki yerden kurulmasın (ısıtma ve ilk üzerine geliş).
static WINDOW: Mutex<()> = Mutex::new(());

/// Önizleme penceresi; yoksa gizli kurar. Ana iş parçacığından çağrılmamalı (kurulum onu bekler).
pub(super) fn ensure(app: &AppHandle) -> Result<WebviewWindow, String> {
    let _one = WINDOW.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(window) = app.get_webview_window(LABEL) {
        return Ok(window);
    }
    let (w, h) = panel_size(1, CARD_W);
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("preview.html".into()))
        .title(crate::lang::tr("Zodyvel Dock önizleme"))
        .inner_size(w, h)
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
        .build()
        .map_err(|e| e.to_string())?;
    if let Ok(raw) = window.hwnd() {
        let hwnd = Hwnd::new(raw);
        let _ = app.run_on_main_thread(move || {
            win::make_tool_window(hwnd);
            win::no_mouse_activate(hwnd);
            crate::backdrop::frameless(hwnd);
        });
    }
    Ok(window)
}

/// Kartları yerleştirir ve içeriği arayüze gönderir. Pencere, arayüz yuvaları bildirince görünür (`dock_preview_slots`).
fn present(app: &AppHandle, windows: Vec<u64>) {
    let Some(anchor) = with(|p| p.anchor.clone()) else { return };
    let (Some(dock), Some(card)) = (app.get_webview_window(&anchor.dock), app.get_webview_window(LABEL)) else { return };
    let (Ok(scale), Ok(pos), Ok(size)) = (dock.scale_factor(), dock.outer_position(), dock.outer_size()) else { return };
    let strip = Rect { left: pos.x, top: pos.y, right: pos.x + size.width as i32, bottom: pos.y + size.height as i32 };
    let (count, card_w) = layout(windows.len(), f64::from(size.width) / scale - 2.0 * MARGIN);
    let windows: Vec<u64> = windows.into_iter().take(count).collect();
    let (w, h) = panel_size(count, card_w);
    let center = pos.x + ((anchor.left + anchor.width / 2.0) * scale).round() as i32;
    let px = |v: f64| (v * scale).round() as i32;
    let rect = super::flyout_rect(strip, center, px(w), px(h), px(6.0), px(12.0));
    let name = super::winwatch::item_at(&anchor.dock, &anchor.key).map(|i| i.name).unwrap_or_default();
    let cards: Vec<Card> = windows.iter().map(|&hwnd| Card { hwnd, title: super::winwatch::title_of(hwnd) }).collect();
    let show = with(|p| {
        p.turn += 1;
        // Kayıtlar silinmez, gizlenir: aynı pencere yeni kartta da varsa yeniden kayıt gerekmez.
        for thumb in &p.thumbs {
            thumb.set_visible(false);
        }
        p.windows = windows;
        let show = Show { turn: p.turn, key: anchor.key.clone(), name, cards, card_w };
        p.show = Some(show.clone());
        show
    });
    // Önce yer, sonra boy (başka ölçekli ekrana geçerken Windows'un boyutlaması üzerine yazılsın; dock_flyout gibi).
    let _ = card.set_position(tauri::PhysicalPosition::new(rect.left, rect.top));
    let _ = card.set_size(tauri::PhysicalSize::new((rect.right - rect.left) as u32, (rect.bottom - rect.top) as u32));
    let _ = app.emit_to(LABEL, "preview://show", show);
}

/// Önizlemeyi kapatır: küçük resimler silinir, pencere gizlenir.
pub fn hide(app: &AppHandle) {
    let was = with(|p| {
        let was = p.show.is_some() || p.visible;
        p.turn += 1;
        for thumb in p.thumbs.drain(..) {
            thumb.hide();
        }
        p.show = None;
        p.windows.clear();
        p.visible = false;
        p.over_card = false;
        p.over_dock = false;
        was
    });
    if !was {
        return;
    }
    sync_window(app);
    let _ = app.emit("dock://preview", false);
    // Kart açıkken dock kullanımda sayılıyordu (tuck.rs busy): saklanma yeniden değerlendirilsin.
    super::winwatch::poke_hide();
}

/// Dock kapanırken: durum sıfırlanır, pencere yok edilir.
pub fn destroy(app: &AppHandle) {
    hide(app);
    *PEEK.lock().unwrap_or_else(|p| p.into_inner()) = None;
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.destroy();
    }
}

/// Simgenin üstünde kısa süre durunca (arayüz bekler). `left`/`width` düğmenin dock penceresindeki yeri (CSS pikseli).
/// Async: ilk çağrıda pencere kurulur (eşzamanlı komutta pencere kurmak Windows'ta kilitlenir).
#[tauri::command]
pub async fn dock_preview_show(app: AppHandle, window: WebviewWindow, key: String, left: f64, width: f64) -> Result<(), String> {
    let label = window.label().to_owned();
    if !super::screens::is_dock_label(&label, super::LABEL) {
        return Ok(());
    }
    let windows = without_closing(super::winwatch::item_at(&label, &key).map(|i| i.windows).unwrap_or_default());
    if windows.is_empty() {
        hide(&app);
        return Ok(());
    }
    // Pencere kurulurken (ilk kez, birkaç yüz ms) fare ayrılabilir: önce "üstünde" yazılır, sonra yeniden bakılır.
    // Tersi sırada ayrılma bildirimi kayboluyor, kart kimse üstünde değilken açık kalıyordu.
    with(|p| {
        p.over_dock = true;
        p.anchor = Some(Anchor { dock: label, key, left, width });
    });
    ensure(&app)?;
    if !with(|p| p.over_dock) {
        return Ok(());
    }
    present(&app, windows);
    Ok(())
}

/// Fare dock simgesine ya da karta girdi/çıktı. İkisinden de çıkınca kısa süre sonra kapanır.
#[tauri::command]
pub fn dock_preview_hover(app: AppHandle, window: WebviewWindow, inside: bool) {
    let card = window.label() == LABEL;
    if !card && !super::screens::is_dock_label(window.label(), super::LABEL) {
        return;
    }
    let leave = with(|p| {
        if card {
            p.over_card = inside;
        } else {
            p.over_dock = inside;
        }
        (p.show.is_some() && !p.over_card && !p.over_dock).then_some(p.turn)
    });
    let Some(turn) = leave else { return };
    let _ = std::thread::Builder::new().name("zodyvel-dock-peek".into()).spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(HIDE_MS));
        if with(|p| p.turn == turn && !p.over_card && !p.over_dock) {
            hide(&app);
        }
    });
}

/// Fare dock'un ya da kartın üstünde mi (okunamazsa evet).
fn pointer_near(app: &AppHandle, card: Hwnd) -> bool {
    let Some((x, y)) = win::cursor() else { return true };
    let dock = with(|p| p.anchor.as_ref().map(|a| a.dock.clone())).and_then(|label| app.get_webview_window(&label)).and_then(|w| w.hwnd().ok());
    let areas = [dock.and_then(|raw| super::appbar::visible_rect(Hwnd::new(raw))), win::window_rect(card)];
    areas.into_iter().flatten().any(|r| r.contains(x, y))
}

#[derive(Debug, Deserialize)]
pub struct Slot {
    hwnd: u64,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

/// Arayüz kartları çizdi: görüntü yuvaları (pencerenin istemci alanına göre fiziksel piksel). Küçük resimler kaydedilir,
/// pencere ilk kez burada görünür (eski içerik bir an bile görünmesin).
#[tauri::command]
pub fn dock_preview_slots(app: AppHandle, window: WebviewWindow, turn: u64, slots: Vec<Slot>) {
    if window.label() != LABEL {
        return;
    }
    let Ok(raw) = window.hwnd() else { return };
    let dest = Hwnd::new(raw);
    // Kart ilk kez görünecekken fare artık ne dock'ta ne kartın yerindeyse açılmaz (kaçan bir ayrılma bildirimi).
    if with(|p| p.turn == turn && p.show.is_some() && !p.visible) && !pointer_near(&app, dest) {
        hide(&app);
        return;
    }
    let first = with(|p| {
        if p.turn != turn || p.show.is_none() {
            return false;
        }
        let mut old = std::mem::take(&mut p.thumbs);
        for slot in slots.iter().take(16).filter(|s| p.windows.contains(&s.hwnd)) {
            let rect = Rect { left: slot.left, top: slot.top, right: slot.right, bottom: slot.bottom };
            match old.iter().position(|t| t.source() == slot.hwnd) {
                Some(i) => {
                    let thumb = old.swap_remove(i);
                    thumb.move_to(rect);
                    p.thumbs.push(thumb);
                }
                None => p.thumbs.extend(Thumb::show(dest, slot.hwnd, rect, 255)),
            }
        }
        // Artık kartı olmayan pencerelerin kaydı silinir (`old` burada düşer).
        let wanted = p.over_dock || p.over_card;
        let first = wanted && !p.visible;
        p.visible |= wanted;
        first
    });
    if first {
        sync_window(&app);
        let _ = app.emit("dock://preview", true);
    }
}

/// Karta tıklama: o pencere öne gelir, önizleme kapanır. Yalnız kartta gösterilen pencereler kabul edilir.
#[tauri::command]
pub fn dock_preview_focus(app: AppHandle, hwnd: u64) {
    if !with(|p| p.windows.contains(&hwnd)) {
        return;
    }
    hide(&app);
    win::bring_to_front_soon(hwnd);
    super::winwatch::poke();
}

/// Karttaki X: Windows görev çubuğu gibi pencere menüsünün "Kapat"ı (`WM_SYSCOMMAND`/`SC_CLOSE`; Mağaza
/// uygulamaları ve bazı programlar düz WM_CLOSE'u yok sayıyor), gönderilemezse `WM_CLOSE`. Uygulama kaydedilmemiş iş
/// için sorabilir. Pencere `CLOSING_MS` boyunca karttan gizlenir; kalan kartlar yeniden yerleşir, kart kalmazsa
/// önizleme kapanır.
#[tauri::command]
pub fn dock_preview_close(app: AppHandle, hwnd: u64) {
    if !with(|p| p.windows.contains(&hwnd)) || !request_close(hwnd) {
        return;
    }
    CLOSING.lock().unwrap_or_else(|p| p.into_inner()).add(hwnd, now_ms());
    let rest = without_closing(with(|p| p.windows.clone()));
    if rest.is_empty() { hide(&app) } else { present(&app, rest) }
    super::winwatch::expect_gone(&[hwnd]);
}

/// Pencereye normal kapatma isteği (zorla sonlandırma yok). Dönüş: istek gönderilebildi mi.
pub fn request_close(hwnd: u64) -> bool {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SC_CLOSE, WM_CLOSE, WM_SYSCOMMAND};
    let target = Some(windows::Win32::Foundation::HWND(hwnd as *mut _));
    unsafe { PostMessageW(target, WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0)) }.is_ok()
        || unsafe { PostMessageW(target, WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok()
}

/// Pencere listesi değişti (izleyici çağırır): açık kartın gösterdiği bir pencere kapandıysa ya da tepsiye indiyse
/// kartı da gider; kart kalmazsa önizleme kapanır. Boş bir kart ekranda asılı kalmasın.
pub fn prune(app: &AppHandle, alive: &[u64]) {
    let Some(windows) = with(|p| p.show.is_some().then(|| p.windows.clone())) else { return };
    let rest: Vec<u64> = windows.iter().copied().filter(|w| alive.contains(w)).collect();
    if rest.len() == windows.len() {
        return;
    }
    // Ayrı iş parçacığı: kart işi ana iş parçacığını bekler, o da (kapanışta) izleyicinin bitmesini bekliyor olabilir.
    let app = app.clone();
    let _ = std::thread::Builder::new().name("zodyvel-dock-peek".into()).spawn(move || if rest.is_empty() { hide(&app) } else { present(&app, rest) });
}

/// Dock'ta tıklama, sürükleme ya da sağ tık: önizleme hemen kapanır.
#[tauri::command]
pub fn dock_preview_hide(app: AppHandle) {
    hide(&app);
}

/// Önizleme sayfası ilk yüklendiğinde içeriği sorar (olay sayfa yüklenmeden gelmiş olabilir).
#[tauri::command]
pub fn dock_preview_state() -> Option<Show> {
    with(|p| p.show.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_fit() {
        // Geniş ekranda tam boy.
        assert_eq!(layout(1, 1900.0), (1, CARD_W));
        assert_eq!(layout(3, 1900.0), (3, CARD_W));
        // Dar alanda daralır: (600 - 18 - 4*8) / 5 = 110 < 120 → sığan kadar 120 px kart.
        assert_eq!(layout(5, 600.0), (4, CARD_MIN_W));
        // (700 - 18 - 32) / 5 = 130 → beşi de 130 px.
        assert_eq!(layout(5, 700.0), (5, 130.0));
        // Hiç yer yoksa yine bir kart.
        assert_eq!(layout(3, 10.0), (1, CARD_MIN_W));
        assert_eq!(layout(0, 500.0).0, 0);
    }

    #[test]
    fn closing_hides_for_a_while() {
        let mut c = Closing::default();
        c.add(7, 1000);
        assert_eq!(c.filter(vec![5, 7, 9], 1500, |_| true), vec![5, 9]);
        // Süre dolunca (uygulama "kaydet?" sorup açık kaldı) kart geri gelir.
        assert_eq!(c.filter(vec![5, 7], 1000 + CLOSING_MS, |_| true), vec![5, 7]);
        // Gerçekten kapanan pencerenin kaydı hemen düşer.
        c.add(9, 0);
        assert_eq!(c.filter(vec![9], 10, |h| h != 9), vec![9]);
        assert_eq!(c, Closing::default());
        // Aynı pencereye ikinci X süreyi yeniler.
        c.add(3, 0);
        c.add(3, 2500);
        assert_eq!(c.filter(vec![3], 4000, |_| true), Vec::<u64>::new());
    }

    #[test]
    fn panel_matches_cards() {
        assert_eq!(panel_size(1, CARD_W), (CARD_W + 18.0, CARD_H + 18.0));
        assert_eq!(panel_size(3, 100.0), (300.0 + 16.0 + 18.0, CARD_H + 18.0));
    }
}
