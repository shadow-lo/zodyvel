//! "Zody'ye sor" mini çubuğu: kısayolla ekranın üstünde tek satırlık cam çubuk; ada açılmaz.
//!
//! - Pencere ilk basışta kurulur, kapanınca yalnız gizlenir (sonraki açılış anında olsun); `IDLE_CLOSE` boyunca
//!   açılmazsa tamamen kapanır ve WebView belleği geri verilir.
//! - Özellik kapalıyken (`features.ask_bar`) kısayol kaydedilmez, pencere kurulmaz; açıksa hemen kapanır.
//! - Basit işler (hesap) çubukta yerel yapılır. Diğer her şey mevcut Zody sohbet yoluna gider: metin olayla ada
//!   penceresine verilir (`ask://say`), kurallar (sayaç, yapılacak, müzik…) AI'sız çalışır, anlaşılmayan cümle
//!   Zody asistanına gider. Riskli eylem bugünkü gibi onay kartı ister; kart çubukta düğmeyle onaylanır.
//! - Güvenlik: yazılan metin diske ve loga yazılmaz, yalnız bellekte ada penceresine gider. Bu komutları yalnız
//!   `ask` penceresi çağırabilir (`capabilities/ask.json`).

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::lang::tr;
use crate::{debuglog, island, settings, win};

pub const LABEL: &str = "ask";
/// Pencere genişliği (mantıksal px): çubuk 600 + iki yanda gölge payı.
const WIDTH: f64 = 640.0;
const MIN_H: f64 = 72.0;
const MAX_H: f64 = 460.0;
/// Ekranın üstünden uzaklık (mantıksal px): çentiğin hemen altı.
const TOP: f64 = 58.0;
/// Bu kadar kullanılmazsa pencere kapanır (bellek geri verilir).
const IDLE_CLOSE: Duration = Duration::from_secs(180);
const MAX_TEXT: usize = 500;

/// Her açılış/gizleme artırır: bekleyen "boşta kapat" sayacı eskiyse bir şey yapmaz.
static TURN: AtomicU64 = AtomicU64::new(0);
/// Çubuk açılmadan önce öndeki pencere: Esc ya da kopyalayınca odak oraya döner.
static PREVIOUS: Mutex<Option<win::Hwnd>> = Mutex::new(None);

fn enabled(app: &AppHandle) -> bool {
    settings::current(app).features.ask_bar
}

fn window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(LABEL)
}

/// İmlecin bulunduğu ekranda, üst ortaya yerleştirir (fiziksel piksel; karışık ölçekte de doğru yer).
fn place(w: &WebviewWindow) {
    let monitors = w.available_monitors().unwrap_or_default();
    let cursor = win::cursor();
    let monitor = cursor
        .and_then(|(x, y)| {
            monitors.iter().find(|m| {
                let (p, s) = (m.position(), m.size());
                x >= p.x && y >= p.y && x < p.x + s.width as i32 && y < p.y + s.height as i32
            })
        })
        .cloned()
        .or_else(|| w.primary_monitor().ok().flatten());
    let Some(m) = monitor else { return };
    let scale = m.scale_factor();
    let width = (WIDTH * scale).round() as i32;
    let x = m.position().x + (m.size().width as i32 - width) / 2;
    let y = m.position().y + (TOP * scale).round() as i32;
    let _ = w.set_position(PhysicalPosition::new(x, y));
}

fn remember_previous(previous: Option<win::Hwnd>) {
    *PREVIOUS.lock().unwrap_or_else(|p| p.into_inner()) = previous;
}

/// Kısayol: kapalıysa açar, açıksa kapanış animasyonunu başlatır (pencere kendini `ask_hide` ile gizler).
pub fn toggle(app: &AppHandle) {
    if !enabled(app) {
        return;
    }
    TURN.fetch_add(1, Ordering::AcqRel);
    if let Some(w) = window(app) {
        if w.is_visible().unwrap_or(false) {
            let _ = app.emit_to(LABEL, "ask://close", ());
            return;
        }
        remember_previous(win::foreground());
        place(&w);
        let _ = w.show();
        let _ = w.set_focus();
        let _ = app.emit_to(LABEL, "ask://open", ());
        debuglog::line("zody'ye sor: açıldı");
        return;
    }
    remember_previous(win::foreground());
    if let Some(w) = build(app) {
        let _ = w.set_focus();
    }
}

/// Çember menüden açılış: odak doğrudan çubuğa geçer, kapanınca `previous`a (menüden önceki pencere) döner. tao'nun
/// `set_focus`'u kullanılmaz: sahte Alt basışı, menünün o an basılı olabilen Alt'ını bozar. Ana iş parçacığında
/// çağrılmaz (pencere kurulabilir).
pub fn open_from_menu(app: &AppHandle, previous: Option<win::Hwnd>) {
    if !enabled(app) {
        return;
    }
    TURN.fetch_add(1, Ordering::AcqRel);
    remember_previous(previous);
    let shown = match window(app) {
        Some(w) => {
            place(&w);
            let _ = w.show();
            let _ = app.emit_to(LABEL, "ask://open", ());
            Some(w)
        }
        None => build(app),
    };
    if let Some(hwnd) = shown.and_then(|w| w.hwnd().ok()) {
        win::set_foreground(win::Hwnd::new(hwnd));
    }
}

/// Çubuğun penceresini kurar ve gösterir; odağı çağıran verir.
fn build(app: &AppHandle) -> Option<WebviewWindow> {
    let built = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("ask.html".into()))
        .title(tr("Zody'ye sor"))
        .inner_size(WIDTH, MIN_H)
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
        .build();
    match built {
        Ok(w) => {
            place(&w);
            // Saydam: içerik yüklenene kadar görünen bir şey yok; çubuk yüklenince kendi açılış animasyonunu oynatır.
            let _ = w.show();
            if let Ok(hwnd) = w.hwnd().map(win::Hwnd::new) {
                let _ = w.run_on_main_thread(move || win::no_alt_menu(hwnd));
            }
            debuglog::line("zody'ye sor: pencere kuruldu");
            Some(w)
        }
        Err(error) => {
            debuglog::line(format!("zody'ye sor penceresi kurulamadı: {error}"));
            None
        }
    }
}

/// Özellik kapandı ya da çıkış: pencere kapanır, adadaki sohbet köprüsü oturumu bırakır.
pub fn close(app: &AppHandle) {
    TURN.fetch_add(1, Ordering::AcqRel);
    if let Some(w) = window(app) {
        let _ = w.destroy();
    }
    let _ = app.emit_to(island::LABEL, "ask://end", ());
}

fn schedule_idle_close(app: &AppHandle) {
    let turn = TURN.fetch_add(1, Ordering::AcqRel) + 1;
    let app = app.clone();
    let _ = std::thread::Builder::new().name("zodyvel-ask-idle".into()).spawn(move || {
        std::thread::sleep(IDLE_CLOSE);
        if TURN.load(Ordering::Acquire) != turn {
            return;
        }
        if let Some(w) = window(&app)
            && !w.is_visible().unwrap_or(true)
        {
            let _ = w.destroy();
            debuglog::line("zody'ye sor: boşta, pencere kapandı");
        }
    });
}

/// Çubuk kapanış animasyonunu bitirdi. `restore`: odak önceki pencereye döner (Esc, kopyala); dışarı tıklayınca
/// döndürülmez (kullanıcı zaten başka yere geçti).
#[tauri::command]
pub fn ask_hide(app: AppHandle, restore: bool) {
    if let Some(w) = window(&app) {
        let _ = w.hide();
    }
    let _ = app.emit_to(island::LABEL, "ask://end", ());
    let previous = PREVIOUS.lock().unwrap_or_else(|p| p.into_inner()).take();
    if restore && let Some(hwnd) = previous {
        win::set_foreground(hwnd);
    }
    schedule_idle_close(&app);
}

/// Pencere boyu çubuğun içeriğine uyar: saydam fazlalık alttaki pencerelere gelen tıklamaları tutmasın.
#[tauri::command]
pub fn ask_size(app: AppHandle, height: f64) {
    if !height.is_finite() {
        return;
    }
    if let Some(w) = window(&app) {
        let _ = w.set_size(LogicalSize::new(WIDTH, height.clamp(MIN_H, MAX_H)));
    }
}

#[derive(Clone, Serialize)]
struct Say {
    text: String,
    /// Çubuk bu açılışta ilk kez soruyor: ada yeni bir görünüm başlatır (eski cevaplar çubuğa gelmez).
    fresh: bool,
    /// Cevabın döneceği pencere: çubuk ya da Başlat menüsü.
    to: &'static str,
}

/// Yerelde çözülemeyen soru/istek: ada penceresindeki Zody sohbet yoluna gider. Metin loglanmaz.
#[tauri::command]
pub fn ask_send(app: AppHandle, text: String, fresh: bool) -> Result<(), String> {
    if !enabled(&app) {
        return Err(tr("Zody'ye sor kapalı.").into());
    }
    say(&app, &text, fresh, LABEL)
}

/// Metni denetleyip adadaki sohbet yoluna verir; cevap `to` penceresine döner. Metin loglanmaz.
pub fn say(app: &AppHandle, text: &str, fresh: bool, to: &'static str) -> Result<(), String> {
    let text: String = text.chars().filter(|c| !c.is_control()).take(MAX_TEXT).collect();
    let text = text.trim().to_owned();
    if text.is_empty() {
        return Err(tr("Boş istek.").into());
    }
    if app.get_webview_window(island::LABEL).is_none() {
        return Err(tr("Ada hazır değil.").into());
    }
    app.emit_to(island::LABEL, "ask://say", Say { text, fresh, to }).map_err(|_| tr("Zody'ye iletilemedi.").to_owned())
}

#[derive(Clone, Serialize)]
struct Decide {
    card: u64,
    allow: bool,
}

/// Çubuktaki onay kartının düğmesi (yalnız fare/klavye tıklaması). Karar yine sohbet yolundan, eylem kaydına gider.
#[tauri::command]
pub fn ask_decide(app: AppHandle, card: u64, allow: bool) -> Result<(), String> {
    if !enabled(&app) {
        return Err(tr("Zody'ye sor kapalı.").into());
    }
    app.emit_to(island::LABEL, "ask://decide", Decide { card, allow }).map_err(|_| tr("Zody'ye iletilemedi.").to_owned())
}

#[derive(Clone, Serialize)]
struct ShortcutMsg {
    action: &'static str,
    id: Option<String>,
}

/// Çubukta gösterilemeyen kart (iş başlatma, rapor…): çubuk kapanır, ada açılır.
#[tauri::command]
pub fn ask_island(app: AppHandle) {
    if let Some(w) = window(&app) {
        let _ = w.hide();
    }
    PREVIOUS.lock().unwrap_or_else(|p| p.into_inner()).take();
    schedule_idle_close(&app);
    if let Some(shared) = app.try_state::<island::Shared>() {
        island::prewarm(&app, &shared);
    }
    let _ = app.emit_to(island::LABEL, "island://shortcut", ShortcutMsg { action: "toggle", id: None });
}
