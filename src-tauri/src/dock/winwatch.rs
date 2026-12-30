//! Açık uygulamaları izleme (dock D2). **Yoklama yok:** Windows'un kabuk kancası (`RegisterShellHookWindow`:
//! pencere açıldı, kapandı, öne geldi, başlık değişti, yanıp sönüyor) ve sanal masaüstü olayı
//! (`EVENT_OBJECT_CLOAKED/UNCLOAKED`) gelince 60 ms içinde bir kez yeniden sayılır ve değiştiyse dock'a
//! `dock://tasks` gider. Yalnız dock açıkken çalışır; kapanınca iş parçacığı, kanca ve pencere kalkar.
//!
//! Saklanma (D3, `tuck.rs`) de bu iş parçacığında çalışır: ön plan değişimi, küçültme, taşıma bitişi ve öndeki
//! sürecin pencere yer/boyut değişimi (`EVENT_OBJECT_LOCATIONCHANGE`, yalnız öndeki süreç için kancalanır) gelince
//! 50 ms içinde (olaylar hiç kesilmezse en geç 300 ms'de, `hide::Deferral`) bir kez değerlendirilir; yeni durum
//! kalıcı mı diye kısa süre sonra bir kez daha bakılır (`hide::Settle`).
//!
//! Kapanan pencere: Windows "kapandı" dediğinde pencere bir süre daha görünür kalabiliyor ve sonra başka olay
//! gelmiyordu; uygulamanın karesi dock'ta kalıyordu. Kapanması beklenen pencereye birkaç kez daha bakılır
//! (`tasks::Leaving`), listeden düşünce bakış biter.
//!
//! `HSHELL_GETMINRECT`: küçülen pencere dock'taki kendi düğmesine doğru küçülür (düğme yerlerini arayüz
//! `dock_layout` ile bildirir).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::thread::JoinHandle;

use tauri::{AppHandle, Emitter};
use windows::Win32::Foundation::{CloseHandle, HINSTANCE, HWND, LPARAM, LRESULT, PROPERTYKEY, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    GetCurrentProcessId, GetCurrentThreadId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DeregisterShellHookWindow, DestroyWindow, DispatchMessageW, EVENT_OBJECT_CLOAKED,
    EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_UNCLOAKED, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART,
    EVENT_SYSTEM_MOVESIZEEND, EnumWindows, GA_ROOT, GA_ROOTOWNER, GetAncestor, GW_OWNER, GWL_EXSTYLE, GetForegroundWindow, GetMessageW, GetWindow,
    GetWindowLongPtrW, GetWindowThreadProcessId, InternalGetWindowText, IsIconic, IsWindowVisible, KillTimer, MSG, OBJID_WINDOW, PostMessageW,
    PostThreadMessageW, RegisterClassW,
    RegisterShellHookWindow, RegisterWindowMessageW, SetTimer, TranslateMessage, WINDOW_EX_STYLE, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
    WM_APP, WM_QUIT, WM_TIMER, WNDCLASSW, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{BOOL, PWSTR, w};

use super::hide::{Deferral, HIDE_DEBOUNCE_MS};
use super::tasks::{self, Item, Pin, WinInfo};

const DIRTY: u32 = WM_APP + 0x31;
const TIMER_ID: usize = 0x7A5;
const DEBOUNCE_MS: u32 = 60;
/// Dock'ta zaten olan bir pencerenin yalnız başlığı değişti: dock başlık göstermez, seyrek bakmak yeter. Başlığında
/// dönen simge ya da ilerleme yazan uygulamalar (terminaller, AI araçları) saniyede birkaç kez bildirir.
const TITLE_MS: u32 = 2_000;
/// Saklanma: yeniden değerlendir / fare şeride dayandı (başka iş parçacığından gelir).
const HIDE: u32 = WM_APP + 0x32;
const REVEAL: u32 = WM_APP + 0x33;
/// Kapanması beklenen pencereler var (`expect_gone`).
const LEAVE: u32 = WM_APP + 0x34;
const LEAVE_TIMER: usize = 0x7A8;
const HIDE_TIMER: usize = 0x7A6;
const AWAY_TIMER: usize = 0x7A7;
/// Öndeki sürecin yer değişimi kancası ve süreci (ön plan değişince taşınır).
static LOCATION_HOOK: AtomicIsize = AtomicIsize::new(0);
static LOCATION_PID: AtomicU32 = AtomicU32::new(0);
static AWAY_ON: AtomicBool = AtomicBool::new(false);
// Kabuk kancası kodları (WinUser.h).
const HSHELL_WINDOWCREATED: usize = 1;
const HSHELL_WINDOWDESTROYED: usize = 2;
const HSHELL_WINDOWACTIVATED: usize = 4;
const HSHELL_GETMINRECT: usize = 5;
const HSHELL_REDRAW: usize = 6;
const HSHELL_RUDEAPPACTIVATED: usize = 0x8004;
const HSHELL_FLASH: usize = 0x8006;
/// PKEY_AppUserModel_ID {9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3}, 5.
const PKEY_AUMID: PROPERTYKEY =
    PROPERTYKEY { fmtid: windows::core::GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3), pid: 5 };

/// Bir düğmenin ekrandaki yeri (fiziksel piksel), küçültme animasyonu için.
#[derive(Clone, Copy, Debug, Default)]
pub struct ButtonRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Default)]
struct Watch {
    app: Option<AppHandle>,
    order: Vec<u64>,
    /// Kullanım sırası, en son öne gelen başta (düğmeye tıklanınca hangi pencere gelsin).
    recent: Vec<u64>,
    flashing: Vec<u64>,
    items: Vec<Item>,
    /// Açık düğmenin kaynağı: anahtar → (ilk penceresinin exe yolu, AUMID).
    sources: HashMap<String, (String, Option<String>)>,
    rects: HashMap<String, ButtonRect>,
    exe_by_pid: HashMap<u32, String>,
    /// Sabitlenmemiş düğmelerin kullanıcı sırası (sürükle-bırak); yeniler sona.
    loose: Vec<String>,
    /// "Her ekranda yalnız o ekranın pencereleri": dock etiketleri ve ekranları. `None` = herkese aynı liste.
    screens: Option<Vec<Screen>>,
    /// Süzülmüş kipte her dock'a son gönderilen liste (değişmeyen gönderilmez).
    sent: HashMap<String, Vec<Item>>,
    /// Sonraki sayımda liste değişmese de gönderilsin (kip değişti).
    force: bool,
}

/// Bir dock penceresi ve ekranı (süzülmüş kip).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Screen {
    pub label: String,
    /// `display::Monitor::id` (`\\.\DISPLAY2`).
    pub monitor: String,
    pub primary: bool,
}

/// Süzülmüş kip açık mı (pencere olay geri çağrısı kilitsiz baksın diye ayrıca).
static FILTERED: AtomicBool = AtomicBool::new(false);

/// Kendi uygulama pencerelerimiz (Ayarlar, Güncelleme): dock'ta her uygulama gibi görünür. Ada, dock, widget gibi
/// yardımcı pencereler buraya yazılmaz, listelenmez.
static OWN: Mutex<Vec<u64>> = Mutex::new(Vec::new());

/// Kendi uygulama penceremiz açıldı: dock'ta düğmesi olsun. Büyütülmesi ve odaklanması saklanmaya bildirilir;
/// kancalar kendi sürecimizi atladığı için bunu pencerenin kendisi söyler.
pub fn show_own(window: &tauri::WebviewWindow) {
    let Ok(raw) = window.hwnd() else { return };
    let hwnd = raw.0 as u64;
    OWN.lock().unwrap_or_else(|p| p.into_inner()).push(hwnd);
    window.on_window_event(move |event| match event {
        tauri::WindowEvent::Destroyed => {
            OWN.lock().unwrap_or_else(|p| p.into_inner()).retain(|h| *h != hwnd);
            poke();
        }
        tauri::WindowEvent::Resized(_) | tauri::WindowEvent::Focused(_) => poke_hide(),
        _ => {}
    });
    poke();
}

/// Pencerenin başlığı, pencereye ileti göndermeden (`GetWindowText` kendi sürecimizin penceresine WM_GETTEXT
/// gönderip yanıt bekler; ana iş parçacığı izleyicinin hazır olmasını beklerken kilitlenirdi).
pub fn title_of(hwnd: u64) -> String {
    let mut buf = [0u16; 512];
    let n = unsafe { InternalGetWindowText(HWND(hwnd as *mut _), &mut buf) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..n.min(buf.len())])
}

static WATCH: Mutex<Option<Watch>> = Mutex::new(None);
static SHELLHOOK: AtomicU32 = AtomicU32::new(0);
static WINDOW: Mutex<Option<isize>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Watch) -> R) -> Option<R> {
    WATCH.lock().unwrap_or_else(|p| p.into_inner()).as_mut().map(f)
}

pub struct Watcher {
    thread_id: u32,
    join: Option<JoinHandle<()>>,
}

impl Watcher {
    pub fn start(app: AppHandle) -> Option<Watcher> {
        *WATCH.lock().unwrap_or_else(|p| p.into_inner()) = Some(Watch { app: Some(app), ..Watch::default() });
        let (ready, wait) = std::sync::mpsc::channel::<Option<u32>>();
        let join = std::thread::Builder::new().name("zodyvel-dock-tasks".into()).spawn(move || run(ready)).ok()?;
        match wait.recv().ok().flatten() {
            Some(thread_id) => Some(Watcher { thread_id, join: Some(join) }),
            None => {
                let _ = join.join();
                *WATCH.lock().unwrap_or_else(|p| p.into_inner()) = None;
                None
            }
        }
    }

    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        unsafe {
            let _ = PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
        *WATCH.lock().unwrap_or_else(|p| p.into_inner()) = None;
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        if self.join.is_some() {
            self.shutdown();
        }
    }
}

/// Ayarlar (sabitler) değişince ya da arayüz isteyince: yeniden say (izleyici çalışmıyorsa bir şey yapmaz).
pub fn poke() {
    if let Some(hwnd) = *WINDOW.lock().unwrap_or_else(|p| p.into_inner()) {
        unsafe {
            let _ = PostMessageW(Some(HWND(hwnd as *mut _)), DIRTY, WPARAM(0), LPARAM(0));
        }
    }
}

static LEAVING: Mutex<tasks::Leaving> = Mutex::new(tasks::Leaving::new());

/// Bu pencerelere kapatma isteği gönderildi: listeden düşene kadar (en çok birkaç kez) yeniden sayılsın.
pub fn expect_gone(windows: &[u64]) {
    {
        let mut leaving = LEAVING.lock().unwrap_or_else(|p| p.into_inner());
        windows.iter().for_each(|&w| leaving.add(w));
    }
    post(LEAVE);
}

/// Kapanması beklenenlerden listede kalan varsa sıradaki bakışı kurar.
fn follow_leaving(hwnd: HWND) {
    let listed = windows();
    if let Some(ms) = LEAVING.lock().unwrap_or_else(|p| p.into_inner()).next(&listed) {
        unsafe {
            SetTimer(Some(hwnd), LEAVE_TIMER, ms, None);
        }
    }
}

/// Saklanma yeniden değerlendirilsin (izleyici çalışmıyorsa bir şey yapmaz).
pub fn poke_hide() {
    post(HIDE);
}

/// Fare çekilmiş dock'un şeridine dayandı.
pub fn post_reveal() {
    post(REVEAL);
}

fn post(msg: u32) {
    if let Some(hwnd) = *WINDOW.lock().unwrap_or_else(|p| p.into_inner()) {
        unsafe {
            let _ = PostMessageW(Some(HWND(hwnd as *mut _)), msg, WPARAM(0), LPARAM(0));
        }
    }
}

/// Listelenen tüm uygulama pencereleri (saklanma: büyütülmüş pencere var mı).
pub fn windows() -> Vec<u64> {
    with(|w| w.items.iter().flat_map(|i| i.windows.iter().copied()).collect()).unwrap_or_default()
}

pub fn items() -> Vec<Item> {
    with(|w| w.items.clone()).unwrap_or_default()
}

pub fn item(key: &str) -> Option<Item> {
    with(|w| w.items.iter().find(|i| i.key == key).cloned()).flatten()
}

/// Açık düğmenin (ilk penceresinin) exe yolu ve AUMID'si.
pub fn source(key: &str) -> Option<(String, Option<String>)> {
    with(|w| w.sources.get(key).cloned()).flatten()
}

/// Pencerelerin kullanım sırası, en son öne gelen başta.
pub fn recent() -> Vec<u64> {
    with(|w| w.recent.clone()).unwrap_or_default()
}

/// Öndeki pencere. Küçültülmüş pencere önde sayılmaz: geçilecek başka pencere kalmayınca Windows küçültüleni
/// hâlâ önde diye bildirebiliyor.
pub fn front() -> Option<u64> {
    let hwnd = unsafe { GetForegroundWindow() };
    (!hwnd.is_invalid() && !unsafe { IsIconic(hwnd) }.as_bool()).then_some(hwnd.0 as u64)
}

/// Öne gelen pencereyi kullanım sırasına yazar; iletişim kutusu ait olduğu pencere sayılır.
fn note_used(hwnd: HWND) {
    if hwnd.is_invalid() {
        return;
    }
    let root = unsafe { GetAncestor(hwnd, GA_ROOTOWNER) };
    let used = if root.is_invalid() { hwnd } else { root }.0 as u64;
    with(|w| tasks::touch(&mut w.recent, used));
}

pub fn set_rects(rects: HashMap<String, ButtonRect>) {
    with(|w| w.rects = rects);
}

/// Ekrana göre süzmeyi açar (`Some`) ya da kapatır; hemen yeniden sayılır ve her dock'a gönderilir.
pub fn set_screens(screens: Option<Vec<Screen>>) {
    let on = screens.is_some();
    let changed = with(|w| {
        let changed = w.screens != screens;
        if changed {
            w.screens = screens;
            w.sent.clear();
            w.force = true;
        }
        changed
    })
    .unwrap_or(false);
    FILTERED.store(on, Ordering::SeqCst);
    if changed {
        poke();
    }
}

/// Dock'lar ekrana göre süzülüyor mu (ana listenin diğer dock'lara kopyalanması o zaman durur).
pub fn filtered() -> bool {
    FILTERED.load(Ordering::SeqCst)
}

fn screen_items(w: &Watch, screen: &Screen) -> Vec<Item> {
    let foreground = unsafe { GetForegroundWindow() }.0 as u64;
    super::permon::items_for(&w.items, &screen.monitor, screen.primary, Some(foreground), &w.flashing, super::permon::monitor_id_of)
}

/// Bir dock penceresinin düğmeleri: süzülmüş kipte o ekranın, değilse hepsi.
pub fn items_at(label: &str) -> Vec<Item> {
    with(|w| match w.screens.as_ref().and_then(|s| s.iter().find(|s| s.label == label)) {
        Some(screen) => screen_items(w, screen),
        None => w.items.clone(),
    })
    .unwrap_or_default()
}

/// Bir dock penceresindeki düğme (süzülmüş kipte yalnız o ekrandaki pencereleriyle).
pub fn item_at(label: &str, key: &str) -> Option<Item> {
    items_at(label).into_iter().find(|i| i.key == key)
}

/// Win+n için liste: süzülmüş kipte verilen pencerenin (öndeki) ekranının dock'u, değilse hepsi.
pub fn items_near(hwnd: u64) -> Vec<Item> {
    let monitor = filtered().then(|| super::permon::monitor_id_of(hwnd)).flatten();
    with(|w| match w.screens.as_ref().and_then(|s| s.iter().find(|s| Some(&s.monitor) == monitor.as_ref())) {
        Some(screen) => screen_items(w, screen),
        None => w.items.clone(),
    })
    .unwrap_or_default()
}

/// Sabitlenmemiş düğmeyi `label` dock'unda gördüğü sırada `to`ya taşır (sürükle-bırak). Taşındıysa true.
pub fn move_loose(label: &str, key: &str, to: usize) -> bool {
    let shown: Vec<String> = items_at(label).into_iter().filter(|i| i.pin_id.is_none()).map(|i| i.key).collect();
    let Some(from) = shown.iter().position(|k| k == key) else { return false };
    let moved = tasks::move_to(&shown, from, to);
    with(|w| w.loose = tasks::reorder_subset(&w.loose, &moved));
    poke();
    true
}

fn run(ready: std::sync::mpsc::Sender<Option<u32>>) {
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    let window = unsafe {
        let instance: Option<HINSTANCE> = GetModuleHandleW(None).ok().map(HINSTANCE::from);
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance.unwrap_or_default(),
            lpszClassName: w!("ZodyvelDockTasks"),
            ..Default::default()
        };
        RegisterClassW(&class);
        CreateWindowExW(WINDOW_EX_STYLE(0), w!("ZodyvelDockTasks"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, instance, None).ok()
    };
    let Some(window) = window else {
        let _ = ready.send(None);
        return;
    };
    SHELLHOOK.store(unsafe { RegisterWindowMessageW(w!("SHELLHOOK")) }, Ordering::SeqCst);
    unsafe {
        let _ = RegisterShellHookWindow(window);
    }
    PENDING.store(0, Ordering::SeqCst);
    *WINDOW.lock().unwrap_or_else(|p| p.into_inner()) = Some(window.0 as isize);
    let hook = unsafe {
        SetWinEventHook(
            EVENT_OBJECT_CLOAKED,
            EVENT_OBJECT_UNCLOAKED,
            None,
            Some(on_cloak),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    };
    let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
    let hide_hooks = unsafe {
        [
            SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(on_window), 0, 0, flags),
            SetWinEventHook(EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND, None, Some(on_window), 0, 0, flags),
            SetWinEventHook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND, None, Some(on_window), 0, 0, flags),
        ]
    };
    let front = unsafe { GetForegroundWindow() };
    follow_foreground(front);
    note_used(front);
    refresh();
    schedule_hide(window);
    let _ = ready.send(Some(unsafe { GetCurrentThreadId() }));

    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    *WINDOW.lock().unwrap_or_else(|p| p.into_inner()) = None;
    unsafe {
        for h in hide_hooks {
            let _ = UnhookWinEvent(h);
        }
        let location = LOCATION_HOOK.swap(0, Ordering::SeqCst);
        if location != 0 {
            let _ = UnhookWinEvent(HWINEVENTHOOK(location as *mut _));
        }
        LOCATION_PID.store(0, Ordering::SeqCst);
        AWAY_ON.store(false, Ordering::SeqCst);
        *LEAVING.lock().unwrap_or_else(|p| p.into_inner()) = tasks::Leaving::new();
        let _ = UnhookWinEvent(hook);
        let _ = DeregisterShellHookWindow(window);
        let _ = DestroyWindow(window);
        if com {
            CoUninitialize();
        }
    }
}

unsafe extern "system" fn on_cloak(_h: HWINEVENTHOOK, _e: u32, _hwnd: HWND, object: i32, _c: i32, _t: u32, _time: u32) {
    if object == OBJID_WINDOW.0 {
        poke();
    }
}

/// Saklanmayı ilgilendiren pencere olayları (bu iş parçacığına gelir).
unsafe extern "system" fn on_window(_h: HWINEVENTHOOK, event: u32, hwnd: HWND, object: i32, child: i32, _t: u32, _time: u32) {
    if event == EVENT_OBJECT_LOCATIONCHANGE {
        // İmleç ve alt öğe olayları atılır; yalnız üst düzey pencerenin kendisi.
        if object != OBJID_WINDOW.0 || child != 0 || hwnd.is_invalid() || unsafe { GetAncestor(hwnd, GA_ROOT) } != hwnd {
            return;
        }
    }
    if event == EVENT_SYSTEM_FOREGROUND {
        follow_foreground(hwnd);
        note_used(hwnd);
    }
    if let Some(window) = *WINDOW.lock().unwrap_or_else(|p| p.into_inner()) {
        schedule_hide(HWND(window as *mut _));
        // Ekrana göre süzülürken pencere başka ekrana taşınmış olabilir (kabuk kancası bunu bildirmez).
        if event != EVENT_SYSTEM_FOREGROUND && filtered() {
            schedule(HWND(window as *mut _));
        }
    }
}

/// Yer/boyut değişimi kancası yalnız öndeki süreç için (büyütme düğmesi, Win+Yukarı, çift tıklama); bütün sistemi
/// dinlemek her fare hareketinde olay demek.
fn follow_foreground(hwnd: HWND) {
    if hwnd.is_invalid() {
        return;
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
    if pid == 0 || pid == LOCATION_PID.load(Ordering::SeqCst) || pid == unsafe { GetCurrentProcessId() } {
        return;
    }
    let old = LOCATION_HOOK.swap(0, Ordering::SeqCst);
    if old != 0 {
        unsafe {
            let _ = UnhookWinEvent(HWINEVENTHOOK(old as *mut _));
        }
    }
    let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
    let hook = unsafe { SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(on_window), pid, 0, flags) };
    LOCATION_HOOK.store(hook.0 as isize, Ordering::SeqCst);
    LOCATION_PID.store(pid, Ordering::SeqCst);
}

thread_local! {
    /// Bekleyen değerlendirme. Yalnız izleyicinin iş parçacığı kullanır; her izleyici yeni bir iş parçacığı olduğu için
    /// durum Dock kapatılıp açılınca eskisinden kalmaz.
    static HIDE_WAIT: Cell<Deferral> = const { Cell::new(Deferral::new()) };
    /// "Değerlendirme zorlandı" satırı yazılan süreçler (yalnız ayrıntılı kayıt açıkken dolar).
    static FORCED_FOR: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
}

fn hide_wait<R>(f: impl FnOnce(&mut Deferral) -> R) -> R {
    HIDE_WAIT.with(|cell| {
        let mut wait = cell.get();
        let out = f(&mut wait);
        cell.set(wait);
        out
    })
}

/// Kısa süre sonra bir kez değerlendir. Olaylar kesilmezse erteleme sınırlıdır: kurulu zamanlayıcıya dokunulmaz.
fn schedule_hide(hwnd: HWND) {
    if !hide_wait(|w| w.event(super::tuck::now_ms())) {
        note_forced();
        return;
    }
    if unsafe { SetTimer(Some(hwnd), HIDE_TIMER, HIDE_DEBOUNCE_MS as u32, None) } == 0 {
        // Kurulamadı: bekleyen sayılırsa sonraki olaylar da kurmazdı.
        hide_wait(Deferral::clear);
    }
}

/// Tanı: öndeki süreç olayları kesmeden gönderdi. Süreç başına bir satır.
fn note_forced() {
    if !crate::debuglog::enabled() {
        return;
    }
    let pid = LOCATION_PID.load(Ordering::SeqCst);
    let first = FORCED_FOR.with_borrow_mut(|seen| {
        let first = !seen.contains(&pid);
        if first {
            seen.push(pid);
        }
        first
    });
    if first {
        crate::debuglog::line(format!("dock saklanma: olaylar kesilmedi, değerlendirme zorlandı ön=[{}]", super::tuck::class_of_foreground()));
    }
}

/// Dock fareyle pencerenin üstüne çağrıldıysa farenin ayrılmasına bakan zamanlayıcı; değilse durur.
fn away_timer(hwnd: HWND, on: bool) {
    if on == AWAY_ON.swap(on, Ordering::SeqCst) {
        return;
    }
    unsafe {
        if on {
            SetTimer(Some(hwnd), AWAY_TIMER, super::tuck::AWAY_MS, None);
        } else {
            let _ = KillTimer(Some(hwnd), AWAY_TIMER);
        }
    }
}

/// Bekleyen sayım: 0 yok, 1 seyrek (`TITLE_MS`), 2 hemen (`DEBOUNCE_MS`).
static PENDING: AtomicU32 = AtomicU32::new(0);

/// Kısa süre sonra bir kez say. Bekleyen sayım ertelenmez: art arda gelen olaylar listeyi süresiz geciktirmesin.
fn schedule(hwnd: HWND) {
    if PENDING.swap(2, Ordering::SeqCst) != 2 {
        unsafe {
            SetTimer(Some(hwnd), TIMER_ID, DEBOUNCE_MS, None);
        }
    }
}

fn schedule_slow(hwnd: HWND) {
    if PENDING.compare_exchange(0, 1, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
        unsafe {
            SetTimer(Some(hwnd), TIMER_ID, TITLE_MS, None);
        }
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let shellhook = SHELLHOOK.load(Ordering::SeqCst);
    if shellhook != 0 && msg == shellhook {
        let target = lparam.0 as u64;
        match wparam.0 {
            HSHELL_GETMINRECT => return min_rect(lparam),
            HSHELL_FLASH => {
                with(|w| {
                    if !w.flashing.contains(&target) {
                        w.flashing.push(target);
                    }
                });
            }
            HSHELL_WINDOWACTIVATED | HSHELL_RUDEAPPACTIVATED => {
                with(|w| w.flashing.retain(|h| *h != target));
            }
            HSHELL_WINDOWDESTROYED => {
                LEAVING.lock().unwrap_or_else(|p| p.into_inner()).add(target);
                follow_leaving(hwnd);
            }
            HSHELL_REDRAW if windows().contains(&target) => {
                schedule_slow(hwnd);
                return LRESULT(0);
            }
            HSHELL_WINDOWCREATED | HSHELL_REDRAW => {}
            _ => return LRESULT(0),
        }
        schedule(hwnd);
        return LRESULT(0);
    }
    match msg {
        DIRTY => {
            schedule(hwnd);
            LRESULT(0)
        }
        HIDE => {
            schedule_hide(hwnd);
            LRESULT(0)
        }
        LEAVE => {
            follow_leaving(hwnd);
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == LEAVE_TIMER => {
            unsafe {
                let _ = KillTimer(Some(hwnd), LEAVE_TIMER);
            }
            refresh();
            follow_leaving(hwnd);
            schedule_hide(hwnd);
            LRESULT(0)
        }
        REVEAL => {
            away_timer(hwnd, super::tuck::reveal());
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == HIDE_TIMER => {
            unsafe {
                let _ = KillTimer(Some(hwnd), HIDE_TIMER);
            }
            hide_wait(Deferral::clear);
            let after = super::tuck::evaluate();
            away_timer(hwnd, after.watching);
            if let Some(ms) = after.again {
                unsafe {
                    SetTimer(Some(hwnd), HIDE_TIMER, ms, None);
                }
                hide_wait(Deferral::clear);
            }
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == AWAY_TIMER => {
            away_timer(hwnd, super::tuck::look());
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == TIMER_ID => {
            unsafe {
                let _ = KillTimer(Some(hwnd), TIMER_ID);
            }
            PENDING.store(0, Ordering::SeqCst);
            refresh();
            // Pencere listesi değişti (açıldı, kapandı, sanal masaüstü): saklanma da bakılsın.
            schedule_hide(hwnd);
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// `SHELLHOOKINFO { hwnd, rc }`: küçülen pencerenin düğmesi biliniyorsa yeri yazılır ve TRUE döner.
#[repr(C)]
struct ShellHookInfo {
    hwnd: HWND,
    rc: RECT,
}

fn min_rect(lparam: LPARAM) -> LRESULT {
    let info = lparam.0 as *mut ShellHookInfo;
    if info.is_null() {
        return LRESULT(0);
    }
    let target = unsafe { (*info).hwnd.0 as u64 };
    let rect = with(|w| {
        let key = w.items.iter().find(|i| i.windows.contains(&target)).map(|i| i.key.clone())?;
        w.rects.get(&key).copied()
    })
    .flatten();
    match rect {
        Some(r) => {
            unsafe { (*info).rc = RECT { left: r.left, top: r.top, right: r.right, bottom: r.bottom } };
            LRESULT(1)
        }
        None => LRESULT(0),
    }
}

fn refresh() {
    let Some(app) = with(|w| w.app.clone()).flatten() else { return };
    let handles = top_windows();
    let own_pid = unsafe { GetCurrentProcessId() };
    let mut exe_cache = with(|w| std::mem::take(&mut w.exe_by_pid)).unwrap_or_default();
    let infos: Vec<WinInfo> = handles.iter().filter_map(|&h| describe(h, own_pid, &mut exe_cache)).filter(tasks::eligible).collect();
    // Kapanan süreçlerin exe kaydı atılır (sınırsız büyümesin).
    exe_cache.retain(|pid, _| infos.iter().any(|i| pid_of(i.hwnd) == *pid));
    let alive: Vec<u64> = infos.iter().map(|i| i.hwnd).collect();
    let foreground = unsafe { GetForegroundWindow() }.0 as u64;

    let apps = crate::settings::current(&app).apps;
    let keys: Vec<Option<String>> = apps
        .iter()
        .map(|a| {
            let lnk = a.target.to_lowercase().ends_with(".lnk").then(|| super::icons::lnk_target(&a.target)).flatten();
            tasks::pin_key(&a.target, lnk.as_deref())
        })
        .collect();
    let pins: Vec<Pin> = apps.iter().zip(keys).map(|(a, key)| Pin { id: &a.id, name: &a.name, key }).collect();

    let changed = with(|w| {
        w.exe_by_pid = exe_cache;
        tasks::keep_order(&mut w.order, &alive);
        // Kapananlar düşer; Dock açılmadan önceki pencereler ekrandaki üst üste sırasıyla sona eklenir. Başka sanal
        // masaüstündeki pencere `alive`da yoktur ama yerini korur.
        w.recent.retain(|h| handles.contains(h));
        for h in &alive {
            if !w.recent.contains(h) {
                w.recent.push(*h);
            }
        }
        w.flashing.retain(|h| alive.contains(h));
        let ordered: Vec<WinInfo> = w.order.iter().filter_map(|h| infos.iter().find(|i| i.hwnd == *h).cloned()).collect();
        let items = tasks::build(&pins, &ordered, Some(foreground), &w.flashing);
        let loose_keys: Vec<String> = items.iter().filter(|i| i.pin_id.is_none()).map(|i| i.key.clone()).collect();
        tasks::keep_order(&mut w.loose, &loose_keys);
        let items = tasks::sort_loose(items, &w.loose);
        // Her düğmenin (sabit dahil) ilk penceresinin exe'si ve AUMID'si: sağ tık menüsü (son dosyalar, yönetici,
        // dosya konumu) ve sabitlenmemiş uygulamayı açmak için.
        w.sources = items
            .iter()
            .filter_map(|it| {
                let first = ordered.iter().find(|i| it.windows.first() == Some(&i.hwnd))?;
                Some((it.key.clone(), (first.exe.clone(), first.aumid.clone())))
            })
            .collect();
        let changed = items != w.items || w.force;
        w.items = items;
        w.force = false;
        let Some(screens) = w.screens.clone() else {
            return if changed { vec![(super::LABEL.to_owned(), w.items.clone())] } else { Vec::new() };
        };
        // Süzülmüş kip: her dock kendi ekranının listesini alır (pencere ekran değiştirmiş olabilir; her sayımda bakılır).
        let mut out = Vec::new();
        for screen in &screens {
            let list = screen_items(w, screen);
            if w.sent.get(&screen.label) != Some(&list) {
                w.sent.insert(screen.label.clone(), list.clone());
                out.push((screen.label.clone(), list));
            }
        }
        out
    })
    .unwrap_or_default();
    super::peek::prune(&app, &alive);
    for (label, items) in changed {
        // Ana dock `dock://tasks` (süzme yokken mod.rs diğer dock'lara kopyalar), diğerleri kendi listesini alır.
        let event = if label == super::LABEL { "dock://tasks" } else { "dock://tasks-all" };
        let _ = app.emit_to(label.as_str(), event, items);
    }
}

pub(super) fn pid_of(hwnd: u64) -> u32 {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(HWND(hwnd as *mut _), Some(&raw mut pid)) };
    pid
}

fn top_windows() -> Vec<u64> {
    unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> BOOL {
        let list = unsafe { &mut *(data.0 as *mut Vec<u64>) };
        list.push(hwnd.0 as u64);
        BOOL(1)
    }
    let mut list: Vec<u64> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&raw mut list as isize));
    }
    list
}

/// Exe yolu `path` olan uygulamanın dock'a girecek pencereleri, en üstteki önce. O an sayılır (liste beklenmez).
pub fn windows_of(path: &str) -> Vec<u64> {
    let own_pid = unsafe { GetCurrentProcessId() };
    let mut exe_cache = HashMap::new();
    top_windows()
        .into_iter()
        .filter_map(|h| describe(h, own_pid, &mut exe_cache))
        .filter(|w| tasks::eligible(w) && !w.exe.is_empty() && w.exe.to_lowercase() == path.to_lowercase())
        .map(|w| w.hwnd)
        .collect()
}

/// Süreçlerin bütün üst düzey pencereleri (gizliler dahil).
pub fn all_windows_of(pids: &[u32]) -> Vec<u64> {
    top_windows().into_iter().filter(|&h| pids.contains(&pid_of(h))).collect()
}

/// Ekranda görünen bütün üst düzey pencereler (Zodyvel'inkiler, gizlenmiş ve çok küçük olanlar hariç).
pub fn on_screen() -> std::collections::HashSet<u64> {
    let own_pid = unsafe { GetCurrentProcessId() };
    top_windows()
        .into_iter()
        .filter(|&raw| {
            let hwnd = HWND(raw as *mut _);
            let mut cloaked = 0u32;
            let mut r = windows::Win32::Foundation::RECT::default();
            unsafe {
                let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&raw mut cloaked).cast(), size_of::<u32>() as u32);
                IsWindowVisible(hwnd).as_bool()
                    && cloaked == 0
                    && windows::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd, &mut r).is_ok()
                    && r.right - r.left >= 60
                    && r.bottom - r.top >= 40
                    && pid_of(raw) != own_pid
            }
        })
        .collect()
}

/// Exe yolu `path` olan bir sürecin üst düzey penceresi (gizli olsa da) varsa o süreç: tepsi simgesinin sahibi.
pub fn owner_of(path: &str) -> Option<u32> {
    let mut seen: HashMap<u32, bool> = HashMap::new();
    top_windows().into_iter().map(pid_of).find(|&pid| {
        *seen.entry(pid).or_insert_with(|| exe_path(pid).is_some_and(|exe| exe.to_lowercase() == path.to_lowercase()))
    })
}

fn describe(raw: u64, own_pid: u32, exe_cache: &mut HashMap<u32, String>) -> Option<WinInfo> {
    let hwnd = HWND(raw as *mut _);
    if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
        return None;
    }
    let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    let mut cloaked = 0u32;
    unsafe {
        let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&raw mut cloaked).cast(), size_of::<u32>() as u32);
    }
    let owned = unsafe { GetWindow(hwnd, GW_OWNER) }.is_ok_and(|o| !o.is_invalid());
    let pid = pid_of(raw);
    // Kendi pencerelerimizden yalnız uygulama pencereleri (Ayarlar, Güncelleme) listelenir.
    let helper = pid == own_pid && !OWN.lock().unwrap_or_else(|p| p.into_inner()).contains(&raw);
    let title = if helper { String::new() } else { title_of(raw) };
    let mut info = WinInfo {
        hwnd: raw,
        title,
        visible: true,
        cloaked: cloaked != 0,
        tool_window: ex & WS_EX_TOOLWINDOW.0 != 0,
        app_window: ex & WS_EX_APPWINDOW.0 != 0,
        owned,
        own: helper,
        ..WinInfo::default()
    };
    // Yalnız dock'a girecek pencerelerin süreç yolu ve AUMID'si okunur.
    if !tasks::eligible(&info) {
        return Some(info);
    }
    info.exe = exe_cache.entry(pid).or_insert_with(|| exe_path(pid).unwrap_or_default()).clone();
    info.aumid = if pid == own_pid { None } else { aumid(hwnd) };
    Some(info)
}

fn exe_path(pid: u32) -> Option<String> {
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len) }.is_ok();
    unsafe {
        let _ = CloseHandle(process);
    }
    ok.then(|| String::from_utf16_lossy(&buf[..len as usize]))
}

fn aumid(hwnd: HWND) -> Option<String> {
    let store: IPropertyStore = unsafe { SHGetPropertyStoreForWindow(hwnd) }.ok()?;
    let value = unsafe { store.GetValue(&PKEY_AUMID) }.ok()?;
    let text = value.to_string();
    (!text.trim().is_empty()).then_some(text)
}
