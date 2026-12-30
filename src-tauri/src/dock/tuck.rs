//! Dock'un saklanmasını uygular (D3; kararlar `hide.rs`'de, saf ve testli). Hepsi açık uygulama izleyicisinin
//! (`winwatch`) iş parçacığında çalışır: Windows olayları (ön plan değişti, pencere küçüldü/büyüdü/taşındı,
//! tam ekran uygulama) gelince kısa bir gecikmeyle bir kez değerlendirilir. **Yoklama yok;** tek zamanlayıcı,
//! dock fareyle bir pencerenin üstüne çağrıldığı sürece farenin ayrılmasını izler.
//!
//! D3b: her ekranın dock'u ayrı karar verir. Bir ekrandaki tam ekran video ya da büyütülmüş pencere yalnız o
//! ekranın dock'unu etkiler; fare hangi dock'un şeridine dayandıysa o çıkar.
//!
//! Güvenlik: burası yalnız bizim dock pencerelerimizi taşır/gizler. Windows görev çubuğu (`explorer.rs`), bekçi
//! süreç ve tepsideki "Windows görev çubuğunu geri getir" bundan etkilenmez. Masaüstü öndeyken ve Başlat açıkken
//! dock her zaman dışarıdadır; bir şey okunamazsa varsayılan "dışarıda"dır.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Shell::{QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GA_ROOT, GWL_STYLE, GetAncestor, GetClassNameW, GetForegroundWindow, GetShellWindow, GetWindowLongPtrW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, IsZoomed, WS_CAPTION, WS_THICKFRAME,
};
use windows::core::{PCWSTR, PWSTR, w};

use super::hide::{self, AutoHide, Cover, Front, Hiding, Settle, Shape, Step};
use crate::win::{self, Hwnd, Rect};

/// Dock pencerenin üstünde dışarıdayken farenin ayrıldığına bakma aralığı.
pub const AWAY_MS: u32 = 250;
/// Çekilme kayması (src/dock/Dock.svelte'deki geçişle aynı); pencere bundan sonra şeride iner.
const SLIDE_MS: u64 = 340;
/// Dock'un menüsü sayılacak kadar yakın (fiziksel piksel).
const MENU_REACH: i32 = 8;

/// Karar uygulandıktan sonra bir kez daha bakılır: pencere büyürken gelen son olay kaçmışsa dock yanlış yerde kalmasın.
const VERIFY_MS: u32 = 700;

/// Değerlendirmenin sonucu (izleyicinin zamanlayıcıları için).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct After {
    /// Pencerenin üstündeki dock için farenin ayrılması izlenmeli.
    pub watching: bool,
    /// Bu kadar ms sonra bir kez daha değerlendirilsin.
    pub again: Option<u32>,
}

/// Bir dock'un (bir ekranın) saklanma durumu.
struct Slot {
    hwnd: Hwnd,
    hiding: Hiding,
    /// Son uygulanan (şekil, yer tutma).
    applied: (Shape, bool),
    /// Gecikmeli çekilme için kuşak: arada başka bir karar gelirse eski çekilme yapılmaz.
    generation: u64,
    /// Titreme süzgeci.
    settle: Settle,
    /// "Dock açık kaldı" kaydına son yazılan sebep (yalnız ayrıntılı kayıt açıkken dolar); dock inince unutulur.
    told: String,
}

impl Slot {
    fn new(hwnd: Hwnd) -> Slot {
        // Dock dışarıda açılır; yeri kaydolurken belli olur.
        Slot { hwnd, hiding: Hiding::default(), applied: (Shape::Out, super::appbar::reserves(hwnd)), generation: 0, settle: Settle::default(), told: String::new() }
    }
}

struct Tuck {
    app: AppHandle,
    mode: AutoHide,
    slots: Vec<Slot>,
    /// Fare bu dock'un şeridine dayandı (arayüzden; izleyici iş parçacığı işler).
    reveal_for: Option<Hwnd>,
}

impl Tuck {
    fn slot(&mut self, hwnd: Hwnd) -> &mut Slot {
        if let Some(i) = self.slots.iter().position(|s| s.hwnd == hwnd) {
            return &mut self.slots[i];
        }
        self.slots.push(Slot::new(hwnd));
        self.slots.last_mut().expect("az önce eklendi")
    }
}

static TUCK: Mutex<Option<Tuck>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Tuck) -> R) -> Option<R> {
    TUCK.lock().unwrap_or_else(|p| p.into_inner()).as_mut().map(f)
}

/// Dock açılınca.
pub fn start(app: &AppHandle, mode: AutoHide) {
    *TUCK.lock().unwrap_or_else(|p| p.into_inner()) = Some(Tuck { app: app.clone(), mode, slots: Vec::new(), reveal_for: None });
}

/// Dock kapanınca.
pub fn stop() {
    *TUCK.lock().unwrap_or_else(|p| p.into_inner()) = None;
}

/// Ayar değişti.
pub fn set_mode(mode: AutoHide) {
    with(|t| t.mode = mode);
    super::winwatch::poke_hide();
}

/// Dock ekranın altını ayırmalı mı: yalnız hep görünen dock (`commit` notu).
pub fn reserving() -> bool {
    with(|t| t.mode == AutoHide::Off).unwrap_or(true)
}

/// Arayüzden: fare bu dock'un çekilmiş şeridine dayandı (izleyici iş parçacığına iletilir).
pub fn request_reveal(dock: Hwnd) {
    with(|t| t.reveal_for = Some(dock));
    super::winwatch::post_reveal();
}

pub(super) fn now_ms() -> u64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// Windows'un oyun kaydındaki klasör adları (küçük harf). Bir kez okunur; yalnız tam ekran pencere görülünce.
fn known_games() -> &'static [String] {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, KEY_READ, RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW};
    static GAMES: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    GAMES.get_or_init(|| {
        let mut out = Vec::new();
        let mut root = HKEY::default();
        if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, w!("System\\GameConfigStore\\Children"), None, KEY_READ, &mut root) } != ERROR_SUCCESS {
            return out;
        }
        for index in 0.. {
            let mut name = [0u16; 256];
            let mut len = name.len() as u32;
            if unsafe { RegEnumKeyExW(root, index, Some(PWSTR(name.as_mut_ptr())), &mut len, None, None, None, None) } != ERROR_SUCCESS {
                break;
            }
            let mut value = [0u16; 260];
            let mut size = size_of_val(&value) as u32;
            let read = unsafe {
                RegGetValueW(root, PCWSTR(name.as_ptr()), w!("ExeParentDirectory"), RRF_RT_REG_SZ, None, Some(value.as_mut_ptr().cast()), Some(&mut size))
            };
            if read == ERROR_SUCCESS {
                let text = String::from_utf16_lossy(&value).trim_end_matches('\0').trim().to_lowercase();
                if !text.is_empty() {
                    out.push(text);
                }
            }
        }
        unsafe {
            let _ = RegCloseKey(root);
        }
        out
    })
}

/// Fare bir pencereye hapsedilmiş (oyunlar yapar): dock çağrılmaz. Tek ekranda bütün ekrana hapis ayırt edilemez.
fn cursor_trapped() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClipCursor, GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    };
    let mut clip = windows::Win32::Foundation::RECT::default();
    if unsafe { GetClipCursor(&mut clip) }.is_err() {
        return false;
    }
    let (x, y, w, h) = unsafe {
        (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN))
    };
    clip.left > x || clip.top > y || clip.right < x + w || clip.bottom < y + h
}

/// Öndeki pencerenin süreç dosya adı (Başlat/arama tespiti için).
fn exe_of(hwnd: HWND) -> String {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
    if pid == 0 {
        return String::new();
    }
    let Ok(process) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else { return String::new() };
    let mut buf = [0u16; 512];
    let mut len = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len) }.is_ok();
    unsafe {
        let _ = CloseHandle(process);
    }
    if ok { String::from_utf16_lossy(&buf[..len as usize]) } else { String::new() }
}

/// Windows'un Başlat menüsü ya da araması şu an önde mi (izleyiciyi beklemeden bakar).
pub fn shell_panel_front() -> bool {
    let front = unsafe { GetForegroundWindow() };
    !front.is_invalid() && hide::is_shell_panel(&exe_of(front))
}

fn own_process(hwnd: HWND) -> bool {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
    pid == unsafe { GetCurrentProcessId() }
}

/// Başlat/arama açık mı ve en son ne zaman kapandı (dock'taki Başlat düğmesi aç/kapa için, D6).
static PANEL_OPEN: AtomicBool = AtomicBool::new(false);
static PANEL_CLOSED: Mutex<Option<Instant>> = Mutex::new(None);

fn note_panel(open: bool) {
    if PANEL_OPEN.swap(open, Ordering::SeqCst) && !open {
        *PANEL_CLOSED.lock().unwrap_or_else(|p| p.into_inner()) = Some(Instant::now());
    }
}

/// Başlat ya da arama şu an önde mi.
pub fn panel_open() -> bool {
    PANEL_OPEN.load(Ordering::SeqCst)
}

/// Başlat ya da arama az önce (`within` içinde) kapandı mı: Başlat açıkken dock'taki düğmeye basınca menü fare
/// inerken kendiliğinden kapanır; düğme onu yeniden açmamalı.
pub fn panel_closed_within(within: Duration) -> bool {
    PANEL_CLOSED.lock().unwrap_or_else(|p| p.into_inner()).is_some_and(|at| at.elapsed() <= within)
}

/// Öndeki pencere bir kez okunur, her ekran kendi gözüyle bakar (`here`).
struct Seen {
    /// `here` alanı ekran başına doldurulur.
    front: Front,
    /// Öndeki pencerenin ekranı.
    monitor: Option<Rect>,
    /// Başlat ya da arama.
    panel: bool,
}

/// Öndeki pencere. Zodyvel'in kendi penceresiyse None: örtü değişmez.
fn front() -> Option<Seen> {
    let fg = unsafe { GetForegroundWindow() };
    if fg.is_invalid() {
        note_panel(false);
        // Hiçbir pencere önde değil: masaüstü gibi davran (sigorta).
        return Some(Seen { front: Front { desktop: true, ..Front::default() }, monitor: None, panel: false });
    }
    let root = unsafe { GetAncestor(fg, GA_ROOT) };
    let root = if root.is_invalid() { fg } else { root };
    // Kendi Başlat menümüz Windows'unki gibi davranır: çekilmiş dock çıkar.
    let menu = crate::start::is_menu(root.0 as isize);
    if own_process(root) && !menu {
        note_panel(false);
        return None;
    }
    let exe = exe_of(root);
    let class = class_of(root);
    // Ekran alıntısı, Alt+Tab, Görev görünümü: örtü değişmez (dock inip geri gelmesin).
    if hide::is_overlay(&exe, &class) {
        return None;
    }
    let panel = hide::is_shell_panel(&exe);
    note_panel(panel);
    let panel = panel || menu;
    let desktop = hide::is_desktop_front(root == unsafe { GetShellWindow() }, &class);
    let style = unsafe { GetWindowLongPtrW(root, GWL_STYLE) } as u32;
    let rect = win::window_rect(Hwnd::new(root)).unwrap_or_default();
    let monitor = win::monitor_of(Hwnd::new(root));
    // Oyun mu diye yalnız ekranı kaplayan pencerede bakılır.
    let large = !desktop && monitor.is_some_and(|m| rect.right - rect.left >= m.right - m.left && rect.bottom - rect.top >= m.bottom - m.top);
    let front = Front {
        rect,
        zoomed: unsafe { IsZoomed(root) }.as_bool(),
        framed: style & (WS_THICKFRAME.0 | WS_CAPTION.0) != 0,
        desktop,
        here: false,
        game: large && hide::is_game(&exe, &class, known_games()),
    };
    Some(Seen { front, monitor, panel })
}

/// Bu ekranda küçültülmemiş, büyütülmüş bir uygulama penceresi var mı (izleyicinin listesinden).
fn zoomed_here(monitor: Rect) -> bool {
    super::winwatch::windows().into_iter().any(|raw| {
        let hwnd = HWND(raw as *mut _);
        let shown = unsafe { IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() && IsZoomed(hwnd).as_bool() };
        shown && win::monitor_of(Hwnd::new(hwnd)) == Some(monitor)
    })
}

/// Windows ekranın tutulduğunu söylüyor: (Direct3D oyunu, sunum).
fn held() -> (bool, bool) {
    match unsafe { SHQueryUserNotificationState() } {
        Ok(s) => (s == QUNS_RUNNING_D3D_FULL_SCREEN, s == QUNS_PRESENTATION_MODE),
        Err(_) => (false, false),
    }
}

fn near(a: Rect, b: Rect) -> bool {
    b.left < a.right + MENU_REACH && b.right > a.left - MENU_REACH && b.top < a.bottom + MENU_REACH && b.bottom > a.top - MENU_REACH
}

/// Dock'un açılır paneli (takvim/ses) görünür ve bu ekranda mı.
fn flyout_here(monitor: Rect) -> bool {
    super::visible_flyout().is_some_and(|h| win::monitor_of(h) == Some(monitor))
}

/// Bu dock kullanımda mı: fare üstünde, sağ tık menüsü ya da takvim/ses paneli açık, karolar düzenleniyor.
/// Kullanımdaysa ilk bulunan sebep (tanı kaydına yazılır).
fn busy(dock: Hwnd, monitor: Rect) -> Option<&'static str> {
    if super::editing() {
        return Some("düzenleme");
    }
    // Çekilmiş dock'un penceresi tam boydadır ama yalnız ince şeridi görünür.
    let rect = super::appbar::visible_rect(dock)?;
    if win::cursor().is_some_and(|(x, y)| rect.contains(x, y)) {
        return Some("fare");
    }
    if flyout_here(monitor) {
        return Some("panel");
    }
    // Ada bu dock'taki Zody'den açık: kapanana kadar dock dışarıda kalır.
    if crate::island::open_at_dock(monitor) {
        return Some("ada");
    }
    // Pencere önizleme kartı açık (fare kartın üstünde olabilir; kart kapanınca yeniden bakılır).
    if super::peek::shown() {
        return Some("önizleme");
    }
    // Yerel açılır menü (sınıf #32768) dock'un üstünde ya da kenarında.
    let mut after: Option<HWND> = None;
    while let Ok(menu) = unsafe { FindWindowExW(None, after, w!("#32768"), PCWSTR::null()) } {
        if menu.is_invalid() {
            break;
        }
        if unsafe { IsWindowVisible(menu) }.as_bool() && win::window_rect(Hwnd::new(menu)).is_some_and(|r| near(rect, r)) {
            return Some("menü");
        }
        after = Some(menu);
    }
    None
}

fn hiding_of(dock: Hwnd) -> Option<Hiding> {
    with(|t| t.slot(dock).hiding)
}

/// Pencereler değişti: her dock yeniden karar verir. Yeni örtü durulana kadar uygulanmaz (`hide::Settle`); o zaman
/// izleyici `again` süresi sonunda bir kez daha çağırır.
pub fn evaluate() -> After {
    let mut after = After::default();
    let Some(mode) = with(|t| t.mode) else { return after };
    let bars = super::appbar::bars();
    // Kapanan ekranların durumu atılır.
    with(|t| t.slots.retain(|s| bars.iter().any(|(h, ..)| *h == s.hwnd)));
    let seen = front();
    let (d3d, presentation) = if seen.is_some() { held() } else { (false, false) };
    let now = now_ms();
    for (dock, label, monitor) in bars {
        crate::backdrop::unminimize(dock);
        let Some(hiding) = hiding_of(dock) else { return after };
        let used = busy(dock, monitor);
        let busy = used.is_some();
        let mut why = String::new();
        // Öndeki pencere bu ekrandaysa: (dikdörtgeni, sebep). Dock buna rağmen dışarıda kalırsa yazılır.
        let mut stay: Option<(Rect, String)> = None;
        let next = match &seen {
            Some(seen) => {
                let front = Front { here: seen.monitor == Some(monitor), game: seen.front.game || d3d, ..seen.front.clone() };
                let zoomed = zoomed_here(monitor);
                let cover = hide::cover_of(Some(&front), zoomed, monitor, mode, d3d || presentation);
                // Tanı (yalnız ayrıntılı kayıt açıkken ve karar değişince yazılır): pencere başlığı yazılmaz, sınıf yazılır.
                if crate::debuglog::enabled() {
                    why = format!(
                        "dock saklanma: dock={label} örtü={cover:?} ön=[{} büyük={} kenarlık={} ekranda={} masaüstü={} {:?}] ekran={monitor:?} büyütülmüş-var={zoomed} oyun={} panel={} meşgul={} kip={mode:?}",
                        class_of_foreground(),
                        front.zoomed,
                        front.framed,
                        front.here,
                        front.desktop,
                        front.rect,
                        front.game,
                        seen.panel,
                        used.unwrap_or("hayır"),
                    );
                }
                let step = with(|t| t.slot(dock).settle.step(hiding.cover(), cover, front.desktop, now)).unwrap_or(Step::Keep);
                let next = match step {
                    Step::Apply => {
                        after.ask(VERIFY_MS);
                        hiding.with_cover(cover, busy)
                    }
                    Step::Wait(ms) => {
                        after.ask(ms as u32);
                        hiding
                    }
                    Step::Keep => hiding,
                };
                let next = next.with_panel(seen.panel, busy);
                if !why.is_empty() && front.here && !front.desktop {
                    let reason = format!(
                        "örtü={cover:?} bekliyor={} ön=[{} büyük={} kenarlık={}] büyütülmüş-var={zoomed} kip={mode:?} çağrıldı={} panel={} meşgul={}",
                        matches!(step, Step::Wait(_)),
                        class_of_foreground(),
                        front.zoomed,
                        front.framed,
                        next.called(),
                        seen.panel,
                        used.unwrap_or("hayır"),
                    );
                    stay = Some((front.rect, reason));
                }
                next
            }
            None => {
                with(|t| t.slot(dock).settle.forget());
                hiding
            }
        };
        let before = shape_of(dock);
        after.watching |= commit(dock, &label, monitor, next);
        let shape = shape_of(dock);
        if !why.is_empty() && shape != before {
            crate::debuglog::line(format!("{why} → {shape:?}"));
        }
        if let Some((rect, reason)) = stay {
            note_stay(dock, &label, monitor, shape, rect, reason);
        }
    }
    after
}

/// Tanı: öndeki pencere dock'un üstüne geliyor ama dock dışarıda. Aynı sebep bir kez yazılır; pencerenin yeri sebep
/// sayılmaz (sürüklerken satır yağmasın).
fn note_stay(dock: Hwnd, label: &str, monitor: Rect, shape: Shape, front: Rect, reason: String) {
    if shape != Shape::Out {
        with(|t| t.slot(dock).told.clear());
        return;
    }
    let crosses = |r: Rect| r.left < front.right && r.right > front.left && r.top < front.bottom && r.bottom > front.top;
    if !super::appbar::visible_rect(dock).is_some_and(crosses) {
        return;
    }
    let fresh = with(|t| {
        let told = &mut t.slot(dock).told;
        let fresh = *told != reason;
        if fresh {
            told.clone_from(&reason);
        }
        fresh
    });
    if fresh == Some(true) {
        crate::debuglog::line(format!("dock açık kaldı: dock={label} {reason} pencere={front:?} ekran={monitor:?}"));
    }
}

impl After {
    /// En yakın yeniden bakış kalır.
    fn ask(&mut self, ms: u32) {
        self.again = Some(self.again.map_or(ms, |a| a.min(ms)));
    }
}

/// Öndeki pencere ekran alıntısı ya da Alt+Tab gibi geçici bir örtü mü.
pub(super) fn overlay_in_front() -> bool {
    let fg = unsafe { GetForegroundWindow() };
    if fg.is_invalid() {
        return false;
    }
    let root = unsafe { GetAncestor(fg, GA_ROOT) };
    let root = if root.is_invalid() { fg } else { root };
    hide::is_overlay(&exe_of(root), &class_of(root))
}

pub(super) fn class_of_foreground() -> String {
    let fg = unsafe { GetForegroundWindow() };
    class_of(unsafe { GetAncestor(fg, GA_ROOT) })
}

fn class_of(root: HWND) -> String {
    let mut buf = [0u16; 64];
    let len = unsafe { GetClassNameW(root, &mut buf) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..len])
}

/// Fare bir dock'un şeridine dayandı: o dock çıkar (hangisi bilinmiyorsa hepsi).
pub fn reveal() -> bool {
    let Some(target) = with(|t| t.reveal_for.take()) else { return false };
    let mut watching = false;
    for (dock, label, monitor) in super::appbar::bars() {
        let Some(hiding) = hiding_of(dock) else { return false };
        // Tam ekranda fare pencereye hapsedilmişse önde tanımadığımız bir oyun vardır.
        let refused = hiding.cover() == Cover::Fullscreen && cursor_trapped();
        watching |= if !refused && target.is_none_or(|t| t == dock) { commit(dock, &label, monitor, hiding.call()) } else { hiding.watching() };
    }
    watching
}

/// Pencerenin üstünde dışarıdaki dock'lar için bir bakış.
pub fn look() -> bool {
    let mut watching = false;
    for (dock, label, monitor) in super::appbar::bars() {
        let Some(hiding) = hiding_of(dock) else { return false };
        if hiding.watching() {
            watching |= commit(dock, &label, monitor, hiding.look(busy(dock, monitor).is_some()));
        }
    }
    watching
}

fn commit(dock: Hwnd, label: &str, monitor: Rect, next: Hiding) -> bool {
    let Some((app, before, generation, target)) = with(|t| {
        // Yer ayırma (D5): yalnız hep görünen dock (Çubuk, kip Off) ekranın altını ayırır. Kendini gizleyen Kapsül
        // hiç ayırmaz: ayırıp bırakması masaüstünü ve pencereleri her uygulama açılıp kapanışında daraltıp
        // genişletiyor, bu sırada siyah bir bant görünüyor ve dock yer değiştirirken inip çıkıyordu.
        let target = (next.shape(), next.reserves() && t.mode == AutoHide::Off);
        let app = t.app.clone();
        let slot = t.slot(dock);
        slot.hiding = next;
        let before = slot.applied;
        if before != target {
            slot.applied = target;
            slot.generation += 1;
        }
        (app, before, slot.generation, target)
    }) else {
        return false;
    };
    if before != target {
        apply(&app, dock, label, monitor, before.0, target, generation);
        // Dock'ta duran ada: dock çıkınca üstüne hemen yer açılır, saklanınca sıradaki açılışta alta iner.
        if before.0 != target.0 {
            crate::island::dock_changed(target.0 == Shape::Out);
        }
    }
    next.watching()
}

/// Arayüze giden şekil: dock'lar aynı olayı dinleyebildiği için etiket de taşınır, her dock kendininkini alır.
#[derive(Clone, Serialize)]
struct ShapeMsg<'a> {
    label: &'a str,
    shape: Shape,
}

fn apply(app: &AppHandle, dock: Hwnd, label: &str, monitor: Rect, from: Shape, (shape, reserve): (Shape, bool), generation: u64) {
    if shape != Shape::Out && flyout_here(monitor) {
        super::dock_flyout_hide(app.clone());
    }
    // Arayüz önce haber alır: çekilirken kayar, çıkarken pencere büyüdükten sonra içeri kayar.
    let _ = app.emit_to(label, "dock://shape", ShapeMsg { label, shape });
    let place = move || super::appbar::set_shape(dock, shape, reserve);
    if from == Shape::Out && shape == Shape::Tucked {
        let app = app.clone();
        let _ = std::thread::Builder::new().name("zodyvel-dock-tuck".into()).spawn(move || {
            std::thread::sleep(Duration::from_millis(SLIDE_MS));
            if with(|t| t.slot(dock).generation) == Some(generation) {
                let _ = app.run_on_main_thread(place);
            }
        });
    } else {
        let _ = app.run_on_main_thread(place);
    }
}

/// Bir dock'un şu anki şekli (arayüz ilk açılışta sorar).
pub fn shape_of(dock: Hwnd) -> Shape {
    with(|t| t.slot(dock).applied.0).unwrap_or_default()
}
