//! Çember menünün penceresi ve iş parçacığı: kısayolla imlecin yerinde açılır, kapanınca gizlenir (yeniden kurulmaz).
//!
//! - Kısa basış menüyü açık bırakır. `HOLD`'dan uzun basılı tutulup bırakılırsa seçili öğe açılır.
//! - Tuşun bırakıldığına, dışarı tıklamaya ve pencerenin dışındaki imlece yalnız menü açıkken bakılır.
//! - `REST` boyunca açılmazsa WebView2'nin belleği kısılır.
//! - Ölçüm: ayrıntılı kayıt açıkken her açılışın süresi ve odağı `debug.log`'a yazılır.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use ring_core::place::{self, Rect};
use serde::Serialize;
use tauri::{AppHandle, Emitter, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_LBUTTON, VK_RBUTTON};

use super::{CONTENT, LABEL, LIVE, OPENING, lock};
use crate::display::{self, Mode};
use crate::lang::tr;
use crate::win::{self, Hwnd};
use crate::{debuglog, island, settings};

const HOLD: Duration = Duration::from_millis(220);
const TICK: Duration = Duration::from_millis(12);
/// Arayüzün solması (src/ring/ring.css, 0,14 s) ve küçük bir pay.
const LEAVE: Duration = Duration::from_millis(170);
const REST: Duration = Duration::from_secs(90);
/// Odak ilk kareden bu kadar sonra ölçülür; daha erken bakılırsa daha geçmemiş olabilir.
const SETTLE: Duration = Duration::from_millis(300);

pub enum Msg {
    Key { at: Instant, vk: u16 },
    Close { restore: bool },
    /// Pencere odağı kaybetti.
    Blur,
    /// Açılışın ilk karesi çizildi.
    Frame { turn: u32, at: Instant },
    /// Bir modül açıldı ya da kapandı: listedeki dilimler değişir.
    Reload,
    Quit,
}

/// Bir açılış: menünün merkezi ve imleç, pencerenin sol üst köşesine göre (CSS pikseli).
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Opening {
    turn: u32,
    cx: f64,
    cy: f64,
    scale: f64,
    x: f64,
    y: f64,
    /// Menü açılmadan önce öndeki pencere.
    #[serde(skip)]
    pub previous: Option<Hwnd>,
}

impl Opening {
    pub fn turn(&self) -> u32 {
        self.turn
    }
}

struct Open {
    key: Instant,
    vk: u16,
    /// Tuş hâlâ basılı.
    held: bool,
    shown: Instant,
    /// Ölçülecek ilk kare; yazıldıktan sonra yok.
    frame: Option<Instant>,
    previous: Option<Hwnd>,
    window: Rect,
    dpi: f64,
    mouse_was_down: bool,
    outside: Option<(i32, i32)>,
}

pub struct Menu {
    app: AppHandle,
    /// Pencerenin odak olayı buradan döner.
    tx: Sender<Msg>,
    window: Option<(WebviewWindow, Hwnd)>,
    /// Pencere bu an kurulur; kısayola daha önce basılırsa hemen.
    build_at: Option<Instant>,
    turn: u32,
    open: Option<Open>,
    /// Kapanış solması bitince pencere gizlenir.
    hide_at: Option<Instant>,
    rest_at: Option<Instant>,
    low: bool,
}

impl Menu {
    pub fn new(app: AppHandle, tx: Sender<Msg>, build_at: Instant) -> Self {
        Self { app, tx, window: None, build_at: Some(build_at), turn: 0, open: None, hide_at: None, rest_at: None, low: false }
    }

    pub fn run(mut self, rx: Receiver<Msg>) {
        loop {
            // Kapalı ve belleği kısılmışken süresiz uyur.
            let next = match self.wait() {
                Some(wait) => rx.recv_timeout(wait),
                None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match next {
                Ok(Msg::Quit) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(msg) => self.on(msg),
                Err(RecvTimeoutError::Timeout) if self.open.is_some() => self.tick(),
                Err(RecvTimeoutError::Timeout) if self.hide_at.take().is_some() => {
                    if let Some((_, hwnd)) = self.window {
                        win::hide(hwnd);
                    }
                    self.rest_at = Some(Instant::now() + REST);
                }
                Err(RecvTimeoutError::Timeout) if self.build_at.is_some() => self.build(),
                Err(RecvTimeoutError::Timeout) => self.rest(true),
            }
        }
        if let Some((window, _)) = self.window.take() {
            let _ = window.destroy();
        }
    }

    fn wait(&self) -> Option<Duration> {
        if self.open.is_some() {
            return Some(TICK);
        }
        self.hide_at.or(self.build_at).or(self.rest_at).map(|at| at.saturating_duration_since(Instant::now()))
    }

    fn on(&mut self, msg: Msg) {
        match msg {
            Msg::Key { .. } if self.open.is_some() => self.close(true),
            Msg::Key { at, vk } => self.show(at, vk),
            Msg::Close { restore } => self.close(restore),
            // Eski bir odak olayı yeni açılışı kapatmasın.
            Msg::Blur if self.focused() => {}
            Msg::Blur => self.close(false),
            Msg::Frame { turn, at } => {
                if let Some(open) = self.open.as_mut().filter(|_| turn == self.turn && debuglog::enabled()) {
                    open.frame = Some(at);
                }
            }
            // Pencere daha kurulmadıysa liste zaten kurulurken okunur.
            Msg::Reload if self.build_at.is_some() => {}
            Msg::Reload => {
                super::load(&self.app);
                self.emit("cember://content", ());
            }
            Msg::Quit => {}
        }
    }

    fn focused(&self) -> bool {
        self.window.as_ref().is_some_and(|(_, hwnd)| win::foreground() == Some(*hwnd))
    }

    /// Listeyi okur ve pencereyi gizli kurar. Kurulamazsa bir sonraki kısayolda yeniden denenir.
    fn build(&mut self) {
        self.build_at = None;
        if lock(&CONTENT).is_none() {
            super::load(&self.app);
        }
        match window(&self.app, &self.tx) {
            Ok(built) => self.window = Some(built),
            Err(error) => debuglog::line(format!("çember menü: pencere kurulamadı: {error}")),
        }
        self.rest_at = Some(Instant::now() + REST);
    }

    fn emit(&self, event: &str, payload: impl Serialize + Clone) {
        let _ = self.app.emit_to(LABEL, event, payload);
    }

    fn show(&mut self, key: Instant, vk: u16) {
        if self.window.is_none() {
            self.build();
        }
        let Some((_, hwnd)) = self.window else { return };
        let Some((x, y)) = win::cursor() else { return };
        let monitors = win::monitors();
        let Some(monitor) = display::choose(&monitors, Mode::Cursor, "", Some((x, y))) else { return };
        self.rest(false);
        self.hide_at = None;
        // Kapanışı sürerken yeniden açıldıysa öndeki pencere bizimki olabilir.
        let previous = win::foreground().filter(|front| *front != hwnd);
        let m = monitor.rect;
        let spot = place::spot(Rect { left: m.left, top: m.top, right: m.right, bottom: m.bottom }, monitor.scale, (x, y));
        position(hwnd, spot.window);
        self.turn += 1;
        let local = |v: i32, from: i32| f64::from(v - from) / monitor.scale;
        let opening = Opening { turn: self.turn, cx: spot.cx, cy: spot.cy, scale: spot.scale, x: local(x, spot.window.left), y: local(y, spot.window.top), previous };
        *lock(&OPENING) = Some(opening);
        // Arayüz çizmeye başlarken pencere gösterilir; ikisi birbirini beklemez.
        self.emit("cember://open", opening);
        raise(hwnd, spot.window);
        self.open = Some(Open {
            key,
            vk,
            held: true,
            shown: Instant::now(),
            frame: None,
            previous,
            window: spot.window,
            dpi: monitor.scale,
            mouse_was_down: mouse_down(),
            outside: None,
        });
    }

    fn close(&mut self, restore: bool) {
        let focused = self.focused();
        let Some(open) = self.open.take() else { return };
        *lock(&OPENING) = None;
        *lock(&LIVE) = None;
        self.emit("cember://close", ());
        if restore
            && focused
            && let Some(previous) = open.previous
        {
            win::set_foreground(previous);
        }
        self.hide_at = Some(Instant::now() + LEAVE);
    }

    fn tick(&mut self) {
        let focused = self.focused();
        let Some(open) = self.open.as_mut() else { return };
        if let Some(at) = open.frame.filter(|at| at.elapsed() >= SETTLE) {
            open.frame = None;
            // Kare pencere gösterilmeden çizildiyse göze ancak pencereyle birlikte ulaşır.
            let ms = |to: Instant| to.saturating_duration_since(open.key).as_millis();
            let focus = if focused { "evet" } else { "HAYIR" };
            debuglog::line(format!("çember menü: ilk kare {} ms · pencere {} ms · odak {focus}", ms(at.max(open.shown)), ms(open.shown)));
        }
        let released = open.held && !win::key_down(open.vk);
        if released {
            open.held = false;
        }
        let chosen = released && open.key.elapsed() >= HOLD;
        let Some((x, y)) = win::cursor() else { return };
        let inside = open.window.contains(x, y);
        // Pencerenin dışında arayüz fareyi göremez; yönü buradan öğrenir.
        let moved = (!inside && open.outside != Some((x, y))).then(|| {
            open.outside = Some((x, y));
            [f64::from(x - open.window.left) / open.dpi, f64::from(y - open.window.top) / open.dpi]
        });
        let down = mouse_down();
        let pressed = down && !open.mouse_was_down;
        open.mouse_was_down = down;
        if let Some(at) = moved {
            self.emit("cember://move", at);
        }
        if chosen {
            self.emit("cember://release", ());
        }
        // Odak kaybı yetmez: tıklanan pencere odak almayan türden olabilir.
        if pressed && !inside {
            self.close(false);
        }
    }

    /// WebView2'den belleği bırakmasını ister ya da geri verir.
    fn rest(&mut self, low: bool) {
        self.rest_at = None;
        if self.window.is_some() && std::mem::replace(&mut self.low, low) != low {
            island::set_memory_low_of(&self.app, LABEL, low);
        }
    }
}

fn window(app: &AppHandle, tx: &Sender<Msg>) -> tauri::Result<(WebviewWindow, Hwnd)> {
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("cember.html".into()))
        .title(tr("Çember menü"))
        .inner_size(680.0, 680.0)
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
        .additional_browser_args(settings::BROWSER_ARGS)
        .build()?;
    let hwnd = Hwnd::new(window.hwnd()?);
    window.run_on_main_thread(move || {
        // Tauri çerçevesiz pencerede başlık bitini bırakıyor: Windows başlığı çiziyor ve menü merkezden kayıyordu.
        crate::backdrop::frameless(hwnd);
        win::no_alt_menu(hwnd);
    })?;
    let blur = tx.clone();
    window.on_window_event(move |event| {
        if matches!(event, tauri::WindowEvent::Focused(false)) {
            let _ = blur.send(Msg::Blur);
        }
    });
    Ok((window, hwnd))
}

fn mouse_down() -> bool {
    win::key_down(VK_LBUTTON.0) || win::key_down(VK_RBUTTON.0)
}

/// Yerini ve boyunu verir. Başka ölçekli ekrana geçince Windows boyu kendisi değiştirir; ikinci çağrı onu düzeltir.
fn position(hwnd: Hwnd, r: Rect) {
    use windows::Win32::UI::WindowsAndMessaging::{HWND_TOPMOST, SWP_NOACTIVATE, SetWindowPos};
    let there = || win::window_rect(hwnd).is_some_and(|w| (w.left, w.top, w.right, w.bottom) == (r.left, r.top, r.right, r.bottom));
    for _ in 0..2 {
        if !there() {
            // SAFETY: bu sürecin penceresi; kapanmışsa çağrı yalnız hata döner.
            let _ = unsafe { SetWindowPos(hwnd.raw(), Some(HWND_TOPMOST), r.left, r.top, r.width(), r.height(), SWP_NOACTIVATE) };
        }
    }
}

/// En üstte gösterir ve öne alır. tao'nun `set_focus`'u kullanılmaz: sahte bir Alt basışı gönderiyor, o an basılı olan
/// Alt'ı bozar. Kısayolu alan uygulamanın öne geçmesine Windows izin verir.
fn raise(hwnd: Hwnd, r: Rect) {
    use windows::Win32::UI::WindowsAndMessaging::{HWND_TOPMOST, SWP_SHOWWINDOW, SetWindowPos};
    // SAFETY: bu sürecin penceresi; kapanmışsa çağrı yalnız hata döner.
    let _ = unsafe { SetWindowPos(hwnd.raw(), Some(HWND_TOPMOST), r.left, r.top, r.width(), r.height(), SWP_SHOWWINDOW) };
    win::set_foreground(hwnd);
}
