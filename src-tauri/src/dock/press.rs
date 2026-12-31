//! Tepsi simgesine basma: tık, Windows'un gizli simgeler çekmecesi ekranda görünmeden uygulamaya iletilir.
//!
//! Gezgin kapanan çekmecenin simgelerini silmez. Pencerenin (`TopLevelWindowForOverflowXamlIsland`) kendi öğesi
//! çocuksuz görünür ama alt penceresi (`DesktopWindowContentBridge`) hepsini verir: basmak için açmak gerekmez.
//! Sol tık `Invoke`, sağ tık `ShowContextMenu`; ikisi de Gezgin'in kendi tıklama yolundan geçer, klavye ya da fare
//! taklidi yoktur (ölçüldü: Steam'in menüsü 140 ms'de imlecin yanında).
//!
//! - **Hangi düğme** (`seat`): kapalı çekmecede düğmelerin yeri sıfırdır. Windows'un kendi sırası (`UIOrderList`)
//!   düğmelerin adlarıyla çelişmiyorsa sıra, yoksa yalnız bu simgeye uyan tek ad kabul edilir.
//! - **Çekmece hiç kurulmadıysa** (Windows yeni açıldı) ya da düğme seçilemediyse çekmece bir kez görünmez açılıp
//!   kapatılır (`look_inside`): penceresinin bölgesi boştur (`Veil`), hiçbir pikseli çizilmez. O yarım saniyede çökersek
//!   bölgeyi bekçi süreç ya da sonraki açılış kaldırır (`unveil`, explorer.rs).
//! - **Menünün yeri** (`bring`): sürüm 4 simgeleri menüyü Gezgin'in verdiği noktada açar; kapalı çekmecede bu nokta
//!   ekranın sol altıdır. Orada açılan menü imlecin yanına alınır.
//! - **Odak** (`give_back`): Gezgin tıkı iletirken gizli penceresini öne alır ve menü kapanınca klavye orada kalır;
//!   önceki pencereye geri verilir.
//! - **Ad etiketi** (`hide_labels`, `hide_label`): uygulama tıka hemen yanıt vermezse ya da sonra kapanırsa Gezgin,
//!   klavyenin kaldığı simgenin adını ekranın sağ altında gösterir. Çekmece gibi o da görünmez.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{CreateRectRgn, DeleteObject, GetWindowRgnBox, HGDIOBJ, NULLREGION, SetWindowRgn};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Accessibility::{IUIAutomation, IUIAutomationElement, IUIAutomationElement3};
use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_0, INPUT_MOUSE, MOUSEINPUT, SendInput};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GW_OWNER, GWL_EXSTYLE, GWL_STYLE, GetWindow, GetWindowLongPtrW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    SW_HIDE, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, ShowWindowAsync, WS_CAPTION,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
};
use windows::core::{Interface, PCWSTR, w};

use super::tray::{self, Click, Seated, TrayIcon};
use super::winwatch;
use crate::display::Monitor;
use crate::win::{self, Hwnd, Rect};

/// Görünmez açılan çekmecede simgelerin gelmesi ve sonra kapanması için en çok bekleme.
const AC: Duration = Duration::from_millis(1500);
const KAPA: Duration = Duration::from_millis(1000);
/// Açılırken simgeler kayar: yerleri bu kadar süre değişmezse güvenilir.
const DURGUN: Duration = Duration::from_millis(120);
/// Menünün imlece bundan yakın olması "yanında" sayılır (CSS pikseli).
const YAKIN: f64 = 60.0;
/// Olağan bir pencere bu kadar önde kaldıysa odak yerindedir, beklenmez.
const OTURDU: Duration = Duration::from_secs(2);
/// Uygulama öne geçtikten sonra klasik menüsünün çıkması için tanınan süre.
const MENU_PAYI: Duration = Duration::from_millis(300);

/// Simgenin Gezgin'deki düğmesine basar; Windows'un çekmecesi ekranda görünmez.
pub fn press(icon: &TrayIcon, how: Click) -> Result<(), String> {
    let icon = icon.clone();
    tray::on_uia_thread(move |uia| unsafe {
        let button = button_of(uia, &icon).ok_or("simge Gezgin'de bulunamadı")?;
        match how {
            Click::Left => tray::invoke(&button),
            Click::Right => button.cast::<IUIAutomationElement3>().and_then(|b| b.ShowContextMenu()),
        }
        .map_err(|e| e.to_string())
    })
    .unwrap_or_else(|| Err("Gezgin yanıt vermedi".into()))
}

unsafe fn button_of(uia: &IUIAutomation, icon: &TrayIcon) -> Option<IUIAutomationElement> {
    unsafe {
        let windows = tray::windows_for(icon);
        if !tray::in_tray(icon, &windows) {
            return None;
        }
        if let Some(button) = on_bar(uia, icon, &windows) {
            return Some(button);
        }
        let icons = tray::drawer();
        let mut items = in_drawer(uia);
        if let Some(at) = seat(&names(&items), &icons, icon) {
            return Some(items.swap_remove(at));
        }
        look_inside(uia, icon, &windows, &icons)
    }
}

/// Görev çubuğunda tutulan simgenin düğmesi: çubuk gizli olsa da yeri gerçektir. Ada yalnız kayıt da simgeyi çubukta
/// gösteriyorsa bakılır: aynı uygulamanın çekmecede başka simgesi olabilir.
unsafe fn on_bar(uia: &IUIAutomation, icon: &TrayIcon, windows: &[HWND]) -> Option<IUIAutomationElement> {
    unsafe {
        let mut items = tray::with_id(uia, tray::bridge(tray::taskbar()?)?, "NotifyItemIcon");
        let named = || icon.promoted.then(|| seat(&names(&items), &[], icon)).flatten();
        let at = at_place(&items, icon, windows).or_else(named)?;
        Some(items.swap_remove(at))
    }
}

/// Çekmecedeki düğmeler, Windows'un sırasıyla (çekmece kapalıyken de).
unsafe fn in_drawer(uia: &IUIAutomation) -> Vec<IUIAutomationElement> {
    tray::overflow_window().and_then(tray::bridge).map(|b| unsafe { tray::with_id(uia, b, "NotifyItemIcon") }).unwrap_or_default()
}

unsafe fn names(items: &[IUIAutomationElement]) -> Vec<String> {
    items.iter().map(|e| unsafe { tray::name_of(e) }).collect()
}

unsafe fn rects(items: &[IUIAutomationElement]) -> Vec<RECT> {
    items.iter().map(|e| unsafe { e.CurrentBoundingRectangle() }.unwrap_or_default()).collect()
}

/// Windows'un simge için verdiği yerdeki düğme.
unsafe fn at_place(items: &[IUIAutomationElement], icon: &TrayIcon, windows: &[HWND]) -> Option<usize> {
    let place = tray::place_of(icon, windows)?;
    unsafe { rects(items) }.iter().position(|r| tray::same_place(r, &place))
}

/// `icon`un düğmesi kaçıncı. `names`: düğmelerin adları (simgelerin o anki ipuçları), `icons`: çekmecede olması gereken
/// simgeler, Windows'un sırasıyla. Sıraya, sayılar tutuyorsa ve adından tanınan hiçbir simge başka yerde değilse
/// güvenilir. Yoksa ad yeter, ama yalnız tek düğmeye uyuyorsa ve o düğme başka simgeye uymuyorsa (saf, testli).
fn seat(names: &[String], icons: &[Seated], icon: &TrayIcon) -> Option<usize> {
    let fits = |at: usize, icon: &TrayIcon| tray::match_icon(&names[at], icon);
    let named = |icon: &TrayIcon| -> Vec<usize> { (0..names.len()).filter(|&at| fits(at, icon)).collect() };
    let in_order = icons.len() == names.len()
        && icons.iter().enumerate().all(|(at, seated)| {
            let seen = named(&seated.icon);
            seated.order.is_some() && (seen.is_empty() || seen.contains(&at))
        });
    if in_order && let Some(at) = icons.iter().position(|s| s.icon.id == icon.id) {
        return Some(at);
    }
    let [only] = named(icon)[..] else { return None };
    icons.iter().all(|s| s.icon.id == icon.id || !fits(only, &s.icon)).then_some(only)
}

/// Çekmeceyi bir kez görünmez açar, düğmeyi bulur, kapatır ve kapalı çekmecedeki aynı düğmeyi verir. Çekmece zaten
/// açıksa (kullanıcı açmış) yalnız bakar.
unsafe fn look_inside(uia: &IUIAutomation, icon: &TrayIcon, windows: &[HWND], icons: &[Seated]) -> Option<IUIAutomationElement> {
    unsafe {
        let ours = !tray::overflow_visible();
        let toggle = tray::chevron(uia)?;
        let veil = ours.then(Veil::new);
        if ours {
            tray::invoke(&toggle).ok()?;
        }
        let start = Instant::now();
        let mut last: (Vec<RECT>, Instant) = (Vec::new(), start);
        let found = loop {
            let items = in_drawer(uia);
            if let Some(at) = seat(&names(&items), icons, icon) {
                break Some((at, items.len()));
            }
            let seen = rects(&items);
            if seen != last.0 {
                last = (seen, Instant::now());
            } else if !items.is_empty()
                && last.1.elapsed() >= DURGUN
                && let Some(at) = at_place(&items, icon, windows)
            {
                break Some((at, items.len()));
            }
            if start.elapsed() >= AC {
                break None;
            }
            std::thread::sleep(Duration::from_millis(15));
        };
        if ours {
            close(&toggle);
        }
        drop(veil);
        let (at, count) = found?;
        let mut items = in_drawer(uia);
        (items.len() == count).then(|| items.swap_remove(at))
    }
}

/// Görünmez açılan çekmeceyi kapatır. Basınca kapanan düğme, daha açılmamış çekmeceyi açardı: önce açılması beklenir.
unsafe fn close(toggle: &IUIAutomationElement) {
    let wait = |visible: bool| {
        let start = Instant::now();
        while tray::overflow_visible() != visible && start.elapsed() < KAPA {
            std::thread::sleep(Duration::from_millis(5));
        }
        tray::overflow_visible() == visible
    };
    if wait(true) {
        let _ = unsafe { tray::invoke(toggle) };
        wait(false);
    }
}

// ---------------------------------------------------------------- örtü

/// Çekmecenin örtüsü: pencerenin bölgesi boş, açık olsa da hiçbir pikseli çizilmez. Bırakılınca kalkar.
struct Veil {
    done: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Veil {
    fn new() -> Self {
        let done = Arc::new(AtomicBool::new(false));
        // Pencere ilk açılışta yaratılır: görünmeden örtülsün diye bir iş parçacığı bekler.
        let worker = (!cover())
            .then(|| {
                let done = done.clone();
                std::thread::Builder::new()
                    .name("zody-tepsi-ortu".into())
                    .spawn(move || {
                        while !done.load(Ordering::Acquire) && !cover() {
                            std::thread::sleep(Duration::from_millis(1));
                        }
                    })
                    .ok()
            })
            .flatten();
        Veil { done, worker }
    }
}

impl Drop for Veil {
    fn drop(&mut self) {
        self.done.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        unveil();
    }
}

fn cover() -> bool {
    let Some(window) = tray::overflow_window() else { return false };
    unsafe {
        let empty = CreateRectRgn(0, 0, 0, 0);
        // Başarılı olursa bölgenin sahibi sistemdir.
        let ok = SetWindowRgn(window, Some(empty), false) != 0;
        if !ok {
            let _ = DeleteObject(HGDIOBJ(empty.0));
        }
        ok
    }
}

/// Çekmece örtülü mü. Gezgin'e ileti gitmez, donmuşsa da beklemez.
pub fn veiled() -> bool {
    tray::overflow_window().is_some_and(|window| unsafe { GetWindowRgnBox(window, &mut RECT::default()) } == NULLREGION)
}

/// Örtüyü kaldırır; çekmece örtülü değilse dokunmaz.
pub fn unveil() {
    if veiled()
        && let Some(window) = tray::overflow_window()
    {
        unsafe { SetWindowRgn(window, None, false) };
    }
}

// ---------------------------------------------------------------- uygulamanın tepkisi

/// Basmadan hemen önceki ekran: uygulamanın tepkisi buna göre anlaşılır.
pub struct Before {
    /// Kullanılan pencereler, en sonuncusu başta: menü kapanınca odak bunlardan görünen ilkine geri verilir.
    recent: Vec<u64>,
    windows: HashSet<u64>,
    menus: Vec<u64>,
    cursor: Option<(i32, i32)>,
    screens: Vec<Monitor>,
}

impl Before {
    pub fn now() -> Self {
        let shell = shell();
        let recent = winwatch::own_on_top().into_iter().chain(winwatch::recent()).filter(|h| !shell.contains(h)).collect();
        Self { recent, windows: winwatch::on_screen(), menus: menus(), cursor: win::cursor(), screens: win::monitors() }
    }

    /// Uygulamanın menüsünü ya da penceresini bekler. `answered`: kendi penceresiyle yanıt verdi mi; `seen`: ilk
    /// işarette bir kez çağrılır. Dönüş: `limit` içinde bir tepki oldu mu.
    pub fn react(&self, limit: Duration, answered: impl Fn() -> bool, seen: impl Fn()) -> bool {
        let start = Instant::now();
        let mut look = start;
        let mut since: Option<Instant> = None;
        let mut popups = Vec::new();
        loop {
            hide_labels();
            if let Some(menu) = menus().into_iter().find(|m| !self.menus.contains(m)) {
                self.bring(menu, true);
                if since.is_none() {
                    seen();
                }
                return true;
            }
            popups.iter().for_each(|&popup| self.bring(popup, false));
            match since {
                Some(at) if at.elapsed() >= MENU_PAYI => return true,
                Some(_) => {}
                None if start.elapsed() >= limit => return false,
                // Pencereleri saymak menüye bakmaktan pahalıdır, daha seyrek yapılır.
                None if look <= Instant::now() => {
                    let new = self.new_windows();
                    if answered() || !new.is_empty() || self.other_in_front() {
                        since = Some(Instant::now());
                        popups.extend(new.into_iter().filter(|h| is_popup(*h)));
                        seen();
                    }
                    look = Instant::now() + Duration::from_millis(50);
                }
                None => {}
            }
            std::thread::sleep(Duration::from_millis(4));
        }
    }

    fn new_windows(&self) -> Vec<u64> {
        let (shell, labels) = (shell(), labels());
        winwatch::on_screen().into_iter().filter(|h| ![&shell, &labels].iter().any(|l| l.contains(h)) && !self.windows.contains(h)).collect()
    }

    /// Öne başka bir uygulamanın görünen penceresi geçti.
    fn other_in_front(&self) -> bool {
        winwatch::front().is_some_and(|h| self.recent.first() != Some(&h) && !shell().contains(&h) && !is_own(h) && visible(h))
    }

    /// Yanlış yerde açılan menüyü imlecin yanına alır: klasik menü imleçten uzaksa, uygulamanın kendi çizdiği menü
    /// yalnız kapalı çekmecenin verdiği köşedeyse (`stray`).
    fn bring(&self, menu: u64, classic: bool) {
        let (Some((x, y)), Some(rect)) = (self.cursor, win::window_rect(Hwnd::new(raw(menu)))) else { return };
        let Some(here) = self.screens.iter().find(|m| m.rect.contains(x, y)) else { return };
        let near = (YAKIN * here.scale).round() as i32;
        let drawer = tray::overflow_window().and_then(|h| win::window_rect(Hwnd::new(h))).map_or(0, |r| r.right - r.left);
        let lost = classic || self.screens.iter().any(|m| m.primary && stray(rect, m.rect, drawer, near));
        if !lost || rect.inflate(near, near).contains(x, y) {
            return;
        }
        let (left, top) = beside((x, y), rect, here.rect);
        let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS;
        let _ = unsafe { SetWindowPos(raw(menu), None, left, top, 0, 0, flags) };
    }

    /// Uygulamanın menüsü kapanıp odak Gezgin'in gizli penceresinde `wait` kadar kalırsa önceki pencereye geri verir.
    /// Seyrek bakar; olağan bir pencereye geçilince, yeni bir basışta ya da en geç bir dakikada biter.
    pub fn give_back(self, wait: Duration) {
        static TURN: AtomicU64 = AtomicU64::new(0);
        let turn = TURN.fetch_add(1, Ordering::AcqRel) + 1;
        let _ = std::thread::Builder::new().name("zody-tepsi-odak".into()).spawn(move || {
            let start = Instant::now();
            let mut since: Option<Instant> = None;
            let mut settled: Option<Instant> = None;
            while start.elapsed() < Duration::from_secs(60) && TURN.load(Ordering::Acquire) == turn {
                std::thread::sleep(Duration::from_millis(100));
                hide_labels();
                if winwatch::front().is_some_and(|h| visible(h) && !is_popup(h)) {
                    if settled.get_or_insert_with(Instant::now).elapsed() >= OTURDU {
                        return;
                    }
                } else {
                    settled = None;
                }
                // Öne geçmeden menü çizen uygulamalar da var: açtığı pencere duruyorsa odağa dokunulmaz.
                if !hidden_shell_in_front() || !menus().is_empty() || !self.new_windows().is_empty() {
                    since = None;
                } else if since.get_or_insert_with(Instant::now).elapsed() >= wait {
                    if let Some(&front) = self.recent.iter().find(|h| visible(**h) && !unsafe { IsIconic(raw(**h)) }.as_bool()) {
                        focus(front);
                    }
                    return;
                }
            }
        });
    }
}

/// Klavyeyi pencereye verir. Son tık ya da tuş uygulamanın menüsüne gittiği için Windows bize izin vermiyor, pencerenin
/// yalnız düğmesi yanıp sönüyordu. İzni boş bir fare olayı verir: imleç oynamaz, hiçbir şeye basılmaz.
fn focus(hwnd: u64) {
    let empty = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwExtraInfo: crate::winkey::OWN, ..Default::default() } } };
    unsafe { SendInput(&[empty], size_of::<INPUT>() as i32) };
    win::set_foreground(Hwnd::new(raw(hwnd)));
}

fn raw(hwnd: u64) -> HWND {
    HWND(hwnd as usize as *mut _)
}

fn visible(hwnd: u64) -> bool {
    unsafe { IsWindowVisible(raw(hwnd)) }.as_bool()
}

fn pid_of(hwnd: u64) -> u32 {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(raw(hwnd), Some(&raw mut pid)) };
    pid
}

fn is_own(hwnd: u64) -> bool {
    [0, unsafe { GetCurrentProcessId() }].contains(&pid_of(hwnd))
}

/// Uygulamanın kendi çizdiği menü ya da küçük panel: başlıksız ve hep üstte (ya da araç penceresi).
fn is_popup(hwnd: u64) -> bool {
    let (style, ex) = unsafe { (GetWindowLongPtrW(raw(hwnd), GWL_STYLE) as u32, GetWindowLongPtrW(raw(hwnd), GWL_EXSTYLE) as u32) };
    style & WS_CAPTION.0 != WS_CAPTION.0 && ex & (WS_EX_TOPMOST.0 | WS_EX_TOOLWINDOW.0) != 0
}

/// Gezgin'in çekmecesi ve görev çubuğu.
fn shell() -> Vec<u64> {
    [tray::overflow_window(), tray::taskbar()].into_iter().flatten().map(|h| h.0 as u64).collect()
}

fn shell_process() -> Option<u32> {
    tray::taskbar().map(|h| pid_of(h.0 as u64))
}

/// Klavye Gezgin'in gizli çekmecesinde ya da çubuğunda mı. Önde görünen bazen pencerenin kendisi değil, içindeki XAML
/// penceresidir: sürecine bakılır.
fn hidden_shell_in_front() -> bool {
    winwatch::front().is_some_and(|h| !visible(h) && shell_process() == Some(pid_of(h)))
}

/// Görünen klasik menüler (Win32 `#32768`).
fn menus() -> Vec<u64> {
    shown(w!("#32768"))
}

fn owner_of(window: HWND) -> Option<HWND> {
    unsafe { GetWindow(window, GW_OWNER) }.ok()
}

/// Gezgin'in görev çubuğu ve çekmecedeki simgeler için gösterdiği ad etiketleri.
fn labels() -> Vec<u64> {
    let shell = shell();
    let ours = |h: &u64| owner_of(raw(*h)).is_some_and(|owner| shell.contains(&(owner.0 as u64)));
    shown(w!("Xaml_WindowedPopupClass")).into_iter().filter(ours).collect()
}

/// Klavye gizli çekmecede kalınca (uygulama tıka hemen yanıt vermedi) Gezgin simgenin adını 0,85 sn sonra ekranın sağ
/// altında gösterir: çekmecenin kendisi gibi o da görünmemeli.
fn hide_labels() {
    if hidden_shell_in_front() {
        labels().into_iter().for_each(|label| _ = unsafe { ShowWindowAsync(raw(label), SW_HIDE) });
    }
}

/// Gezgin `window`u gösterdi; kapalı çekmecenin ad etiketiyse gizlenir (explorer.rs'in kancası çağırır). Tıklanan
/// simgenin uygulaması kapanınca ("Steam'den Çık") sıra yandaki simgeye geçiyor, onun adı ekranda kalıyordu.
pub fn hide_label(window: HWND) {
    let owner = owner_of(window);
    if owner.is_some() && owner == tray::overflow_window() && (veiled() || !tray::overflow_visible()) {
        let _ = unsafe { ShowWindowAsync(window, SW_HIDE) };
    }
}

/// Sınıfı `class` olan, görünen üst düzey pencereler.
fn shown(class: PCWSTR) -> Vec<u64> {
    let mut out = Vec::new();
    let mut last = None;
    // Sıra dolaşılırken değişebilir: üst sınır sonsuz döngüyü önler.
    for _ in 0..200 {
        let Ok(window) = (unsafe { FindWindowExW(None, last, class, PCWSTR::null()) }) else { break };
        if visible(window.0 as u64) {
            out.push(window.0 as u64);
        }
        last = Some(window);
    }
    out
}

/// Pencere, kapalı çekmecenin sürüm 4 simgelere verdiği yerde mi: ana ekranın altına yapışık ya da taşmış, soldan da en
/// çok çekmecenin eni kadar içeride (simgenin çekmecedeki sütunu; saf, testli).
fn stray(window: Rect, screen: Rect, drawer: i32, near: i32) -> bool {
    window.left < screen.left + drawer.max(near) && window.bottom > screen.bottom - near
}

/// Menünün imlecin yanındaki yeri: üstünde, sığmazsa altında, hep ekranın içinde (sol üst köşe; saf, testli).
fn beside((x, y): (i32, i32), menu: Rect, screen: Rect) -> (i32, i32) {
    let (w, h) = (menu.right - menu.left, menu.bottom - menu.top);
    let left = x.min(screen.right - w).max(screen.left);
    let top = if y - h >= screen.top { y - h } else { y.min(screen.bottom - h).max(screen.top) };
    (left, top)
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};

    use super::super::tray::deneme::icon;
    use super::*;

    fn seated(list: &[(&str, &str, &str)]) -> Vec<Seated> {
        list.iter()
            .enumerate()
            .map(|(at, (id, path, tip))| Seated { order: Some(at), icon: icon(id, path, tip, false, b"") })
            .collect()
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn simge_windows_sirasiyla_bulunur() {
        let icons = seated(&[("1", r"C:\S\steam.exe", ""), ("2", r"C:\A\ses.exe", ""), ("3", r"C:\D\Discord.exe", "Discord")]);
        let at = |names: &[String], id: &str| seat(names, &icons, &icons.iter().find(|s| s.icon.id == id).unwrap().icon);
        // Adı uygulamayı anlatmayan simge de sırasından bulunur.
        let shown = names(&["Steam", "Hoparlör: %40", "Discord"]);
        assert_eq!([at(&shown, "1"), at(&shown, "2"), at(&shown, "3")], [Some(0), Some(1), Some(2)]);
        // Sıra adlarla çelişirse yalnız adından tanınan simge bulunur.
        let moved = names(&["Discord", "Hoparlör: %40", "Steam"]);
        assert_eq!([at(&moved, "1"), at(&moved, "2"), at(&moved, "3")], [Some(2), None, Some(0)]);
        // Sayı tutmuyorsa da öyle.
        let more = names(&["Yeni", "Steam", "Hoparlör: %40", "Discord"]);
        assert_eq!([at(&more, "1"), at(&more, "2")], [Some(1), None]);
        assert_eq!(at(&[], "1"), None);
    }

    #[test]
    fn belirsiz_simgeye_basilmaz() {
        // Windows sırayı daha yazmamış ve ad iki simgeye uyuyor.
        let mut icons = seated(&[("1", r"C:\A\ses.exe", ""), ("2", r"C:\B\ses ayar.exe", "")]);
        icons[1].order = None;
        assert_eq!(seat(&names(&["Ses", "Ses ayar"]), &icons, &icons[0].icon), None);
        assert_eq!(seat(&names(&["%40", "Ses ayar"]), &icons, &icons[0].icon), None);
        // Aynı uygulamanın iki simgesinden adı tanınmayan, ötekinin düğmesine bağlanmaz.
        let two = seated(&[("1", r"C:\D\Discord.exe", "Discord"), ("2", r"C:\D\Discord.exe", "Mikrofon"), ("3", r"C:\E\e.exe", "")]);
        assert_eq!(seat(&names(&["Discord", "Kapalı"]), &two, &two[1].icon), None);
    }

    fn rect(left: i32, top: i32, w: i32, h: i32) -> Rect {
        Rect { left, top, right: left + w, bottom: top + h }
    }

    const EKRAN: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };

    #[test]
    fn menu_imlecin_yaninda_acilir() {
        assert_eq!(beside((1500, 1000), rect(0, 700, 300, 380), EKRAN), (1500, 620));
        // Sağa sığmazsa sola kayar, üste sığmazsa altta açılır; hep ekranın içinde.
        assert_eq!(beside((1900, 1000), rect(0, 700, 300, 380), EKRAN), (1620, 620));
        assert_eq!(beside((100, 50), rect(0, 700, 300, 380), EKRAN), (100, 50));
        assert_eq!(beside((100, 900), rect(0, 0, 300, 1000), EKRAN), (100, 80));
        let left = Rect { left: -1920, top: 0, right: 0, bottom: 1080 };
        assert_eq!(beside((-50, 1000), rect(0, 700, 300, 380), left), (-300, 620));
    }

    #[test]
    fn yalniz_sol_alttaki_pencere_yanlis_yerdedir() {
        let stray = |window| stray(window, EKRAN, 293, 60);
        // İlk ve son sütundaki simgenin menüsü (ölçülen yerler).
        assert!(stray(rect(46, 780, 260, 300)));
        assert!(stray(rect(246, 780, 260, 300)));
        assert!(stray(rect(0, 700, 300, 380)));
        // Ekranın altında kalmış.
        assert!(stray(rect(96, 1244, 260, 300)));
        assert!(!stray(rect(1500, 700, 300, 380)));
        assert!(!stray(rect(0, 0, 300, 380)));
    }

    /// Çekmeceyi görünmez açıp simgeyi yalnız yerinden bulur (adı ve sırası bilinmiyormuş gibi). Hiçbir şeye basmaz.
    #[test]
    #[ignore = "Gezgin'in çekmecesini görünmez açar; elle: TEPSI_HEDEF=Steam cargo test --bin zodyvel canli_ortulu -- --ignored --nocapture"]
    fn canli_ortulu() {
        let Ok(target) = std::env::var("TEPSI_HEDEF") else {
            println!("TEPSI_HEDEF yok, atlandı");
            return;
        };
        let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let icon = tray::list().into_iter().find(|i| tray::match_icon(&target, i)).expect("simge yok");
        let front = winwatch::front();
        let start = Instant::now();
        let found = tray::on_uia_thread(move |uia| unsafe {
            let windows = tray::windows_for(&icon);
            let stranger = TrayIcon { path: r"C:\-\-".into(), tooltip: "?".into(), ..icon.clone() };
            look_inside(uia, &stranger, &windows, &[]).map(|e| tray::match_icon(&tray::name_of(&e), &icon))
        });
        println!("doğru simge mi: {found:?}, {:?}; çekmece görünür mü: {}, örtülü mü: {}", start.elapsed(), tray::overflow_visible(), veiled());
        // Tık gelmediği için odak Gezgin'de kaldı; çekmeceyi kapattıktan sonra bir an daha çubuğu öne alıyor.
        std::thread::sleep(Duration::from_millis(350));
        front.into_iter().for_each(focus);
        std::thread::sleep(Duration::from_millis(50));
        println!("odak geri geldi mi: {}", winwatch::front() == front);
    }

    /// Bir simgeye basar ve uygulamanın tepkisini ölçer. Önce açık olan pencereye odağın dönmesi de izlenir.
    #[test]
    #[ignore = "gerçek tık iletir; elle: TEPSI_HEDEF=Steam [TEPSI_SAG=1] [TEPSI_IZLE=ms] cargo test --bin zodyvel canli_bas -- --ignored --nocapture"]
    fn canli_bas() {
        let Ok(target) = std::env::var("TEPSI_HEDEF") else {
            println!("TEPSI_HEDEF yok, atlandı");
            return;
        };
        // Uygulama gibi gerçek pikselle: yoksa düğmenin yeri ile Windows'un verdiği yer tutmaz.
        let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let how = if std::env::var("TEPSI_SAG").is_ok() { Click::Right } else { Click::Left };
        let watch = std::env::var("TEPSI_IZLE").ok().and_then(|ms| ms.parse().ok()).unwrap_or(4000);
        let start = Instant::now();
        let icon = tray::list().into_iter().find(|i| tray::match_icon(&target, i)).expect("simge yok");
        println!("{} | görünür={} | liste {:?}", icon.label(), icon.promoted, start.elapsed());
        let front = winwatch::front();
        let start = Instant::now();
        let before = Before { recent: front.into_iter().collect(), ..Before::now() };
        let ready = start.elapsed();
        let pressed = press(&icon, how);
        println!("önceki ekran {ready:?}, basma {:?}: {pressed:?}", start.elapsed() - ready);
        let opened = before.react(Duration::from_secs(3), || false, || println!("tepki {:?}", start.elapsed()));
        println!("tepki var mı: {opened}, çekmece görünür mü: {}, örtülü mü: {}", tray::overflow_visible(), veiled());
        before.give_back(Duration::from_millis(350));
        std::thread::sleep(Duration::from_millis(watch));
        println!("öndeki pencere önceki mi: {}", winwatch::front() == front);
    }
}
