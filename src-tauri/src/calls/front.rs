//! Pencere olayları: basınca öne atlayan uygulamayı geri çevirmek ve arama sürerken pencereleri izlemek.
//! Kancalar iletiyle gelir; her biri kendi kısa ya da aramayla sınırlı iş parçacığında kurulup orada kaldırılır.

use std::cell::{Cell, RefCell};
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EVENT_OBJECT_HIDE, EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_SHOW, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART,
    GetForegroundWindow, GetMessageW, GetWindowTextW, IsWindow, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, OBJID_WINDOW, PM_NOREMOVE,
    PM_REMOVE, PeekMessageW, PostThreadMessageW, QS_ALLINPUT, SetForegroundWindow, WINEVENT_OUTOFCONTEXT, WM_QUIT,
};

use super::Msg;
use super::names;
use super::uia::{class_name, known_class, pid_of};

/// Uygulama basıştan en geç 40 ms sonra öne atlıyordu (ölçüm: Dilim 0); kanca bundan uzun durmaz.
const HOLD: Duration = Duration::from_millis(400);
/// WhatsApp bir basışta iki kez öne atlıyor.
const RETURNS: u8 = 2;

struct Hook(HWINEVENTHOOK);

impl Hook {
    fn new(min: u32, max: u32, pid: u32, f: unsafe extern "system" fn(HWINEVENTHOOK, u32, HWND, i32, i32, u32, u32)) -> Option<Self> {
        let hook = unsafe { SetWinEventHook(min, max, None, Some(f), pid, 0, WINEVENT_OUTOFCONTEXT) };
        (!hook.is_invalid()).then_some(Hook(hook))
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        let _ = unsafe { UnhookWinEvent(self.0) };
    }
}

// ---------------------------------------------------------------------------------------------
// Geri çevirme
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
struct Return {
    before: isize,
    target: u32,
    left: u8,
}

impl Return {
    /// Öne `hwnd` geldi: önceki pencere geri verilsin mi (saf). Kullanıcı başka pencereye geçtiyse bir daha dokunulmaz.
    fn fronted(&mut self, hwnd: isize, pid: u32) -> bool {
        if self.left == 0 || hwnd == self.before {
            return false;
        }
        if pid != self.target {
            self.left = 0;
            return false;
        }
        self.left -= 1;
        true
    }
}

thread_local! {
    static RETURN: Cell<Option<Return>> = const { Cell::new(None) };
    static NOTIFY: RefCell<Option<Sender<Msg>>> = const { RefCell::new(None) };
}

unsafe extern "system" fn on_front(_h: HWINEVENTHOOK, _e: u32, hwnd: HWND, _o: i32, _c: i32, _t: u32, _time: u32) {
    if let Some(mut r) = RETURN.get() {
        let back = r.fronted(hwnd.0 as isize, pid_of(hwnd));
        RETURN.set(Some(r));
        let before = HWND(r.before as *mut _);
        if back && unsafe { IsWindow(Some(before)) }.as_bool() {
            let _ = unsafe { SetForegroundWindow(before) };
        }
    }
}

/// `press`i çalıştırır; hedef uygulama bu yüzden öne atlarsa önceki pencereyi geri verir. Uygulama zaten öndeyse karışmaz.
pub fn keeping_front<T>(target: u32, press: impl FnOnce() -> T) -> T {
    let before = unsafe { GetForegroundWindow() };
    if before.is_invalid() || pid_of(before) == target {
        return press();
    }
    let state = Return { before: before.0 as isize, target, left: RETURNS };
    let (ready, wait) = mpsc::channel();
    let spawned = std::thread::Builder::new().name("zodyvel-arama-on".into()).spawn(move || {
        RETURN.set(Some(state));
        let hook = Hook::new(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, 0, on_front);
        let _ = ready.send(());
        if hook.is_some() {
            pump(Instant::now() + HOLD);
        }
    });
    if spawned.is_ok() {
        let _ = wait.recv_timeout(Duration::from_millis(200));
    }
    press()
}

fn pump(until: Instant) {
    loop {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return;
        }
        let mut msg = MSG::default();
        unsafe {
            MsgWaitForMultipleObjectsEx(None, left.as_millis() as u32 + 1, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// İzleme
// ---------------------------------------------------------------------------------------------

unsafe extern "system" fn on_window(_h: HWINEVENTHOOK, event: u32, hwnd: HWND, object: i32, child: i32, _t: u32, _time: u32) {
    if object != OBJID_WINDOW.0 || child != 0 || hwnd.is_invalid() {
        return;
    }
    // Göster/gizle olayı ipucu ve menü pencerelerinden de gelir.
    if matches!(event, EVENT_OBJECT_SHOW | EVENT_OBJECT_HIDE) && !known_class(&class_name(hwnd)) {
        return;
    }
    let pid = pid_of(hwnd);
    let msg = match event {
        EVENT_SYSTEM_FOREGROUND => Msg::Front(pid),
        EVENT_SYSTEM_MINIMIZESTART | EVENT_OBJECT_HIDE => Msg::Gone(pid),
        _ => Msg::Surfaced(pid),
    };
    NOTIFY.with_borrow(|tx| {
        if let Some(tx) = tx {
            let _ = tx.send(msg);
        }
    });
}

/// Discord çalarken başlığını değiştirir. Başlık yalnız bilinen yazıyla karşılaştırılır, saklanmaz ve yazılmaz.
unsafe extern "system" fn on_title(_h: HWINEVENTHOOK, _e: u32, hwnd: HWND, object: i32, child: i32, _t: u32, _time: u32) {
    if object != OBJID_WINDOW.0 || child != 0 || !known_class(&class_name(hwnd)) {
        return;
    }
    let mut buf = [0u16; 64];
    let len = unsafe { GetWindowTextW(hwnd, &mut buf) }.max(0) as usize;
    if names::is_ringing(&String::from_utf16_lossy(&buf[..len.min(buf.len())])) {
        let pid = pid_of(hwnd);
        NOTIFY.with_borrow(|tx| {
            if let Some(tx) = tx {
                let _ = tx.send(Msg::Rings(pid));
            }
        });
    }
}

/// Ayar açıkken uygulamaların pencerelerini izler: küçültme, geri açma, gösterme, başlık (`titles`) ve her uygulamanın
/// öne gelmesi. Yoklama yok.
pub struct Watch {
    thread: u32,
    pub pids: Vec<u32>,
    pub titles: Vec<u32>,
}

impl Watch {
    pub fn start(pids: Vec<u32>, titles: Vec<u32>, tx: Sender<Msg>) -> Option<Self> {
        let (ready, wait) = mpsc::channel();
        let (list, named) = (pids.clone(), titles.clone());
        std::thread::Builder::new()
            .name("zodyvel-arama-pencere".into())
            .spawn(move || {
                let mut msg = MSG::default();
                // İleti kuyruğu, kimlik duyurulmadan önce kurulur.
                let _ = unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE) };
                NOTIFY.set(Some(tx));
                let mut hooks: Vec<Option<Hook>> = vec![Hook::new(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, 0, on_window)];
                for pid in list {
                    hooks.push(Hook::new(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND, pid, on_window));
                    hooks.push(Hook::new(EVENT_OBJECT_SHOW, EVENT_OBJECT_HIDE, pid, on_window));
                }
                for pid in named {
                    hooks.push(Hook::new(EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_NAMECHANGE, pid, on_title));
                }
                let _ = ready.send(unsafe { GetCurrentThreadId() });
                while unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {
                    unsafe { DispatchMessageW(&msg) };
                }
                drop(hooks);
            })
            .ok()?;
        Some(Watch { thread: wait.recv().ok()?, pids, titles })
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        let _ = unsafe { PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0)) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gizli pencerenin başlığı değişince de haber gelir (tepsideki Discord); başka başlık haber vermez.
    #[test]
    fn hidden_window_tells_that_it_rings() {
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, SetWindowTextW, WNDCLASSW, WS_OVERLAPPEDWINDOW,
        };
        use windows::core::{HSTRING, w};
        unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> windows::Win32::Foundation::LRESULT {
            unsafe { DefWindowProcW(h, m, w, l) }
        }
        let (tx, rx) = mpsc::channel();
        let me = std::process::id();
        let _watch = Watch::start(vec![me], vec![me], tx).unwrap();
        let class = WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: w!("Chrome_WidgetWin_1"), ..Default::default() };
        unsafe {
            RegisterClassW(&class);
            let at = WS_OVERLAPPEDWINDOW;
            let hwnd = CreateWindowExW(Default::default(), class.lpszClassName, w!("Discord"), at, 0, 0, 9, 9, None, None, None, None).unwrap();
            for (title, rings) in [("Discord | Arkadaşlar", 0), ("Gelen Arama", 1)] {
                SetWindowTextW(hwnd, &HSTRING::from(title)).unwrap();
                // Aynı sürecin başlığı pencerenin iletisiyle okunur: kuyruk işlenmeli.
                pump(Instant::now() + Duration::from_millis(500));
                assert_eq!(rx.try_iter().filter(|m| matches!(m, Msg::Rings(pid) if *pid == me)).count(), rings, "{title}");
            }
            DestroyWindow(hwnd).unwrap();
        }
    }

    #[test]
    fn gives_back_at_most_twice() {
        let mut r = Return { before: 1, target: 7, left: RETURNS };
        assert!(r.fronted(2, 7));
        assert!(!r.fronted(1, 5), "geri gelen önceki pencere hak yemez");
        assert!(r.fronted(3, 7), "WhatsApp başka penceresiyle yeniden atlar");
        assert!(!r.fronted(2, 7));
    }

    #[test]
    fn never_fights_the_user() {
        let mut r = Return { before: 1, target: 7, left: RETURNS };
        assert!(!r.fronted(9, 5), "kullanıcı başka pencereye geçti");
        assert!(!r.fronted(2, 7), "sonrasına karışılmaz");
    }
}
