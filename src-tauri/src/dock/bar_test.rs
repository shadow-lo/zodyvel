//! Görev çubuğu güvenliğinin uçtan uca testleri. Gerçek süreçler (uygulama, bekçi) ve gerçek pencere çağrıları çalışır;
//! çubuk ise testin kendi penceresidir. Test derlemesinde sınıf adı, işaret dosyası ve otomatik gizleme ayarı buradan
//! gelir: Windows'un görev çubuğuna, Explorer'a ve çalışan Zodyvel'e dokunulmaz.
//!
//! Her testin ayrı bir adı (`scene`) vardır; alt süreçlere `ZT_SCENE` ile geçer. Böylece testler yan yana çalışabilir.

use std::cell::RefCell;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Shell::ABS_AUTOHIDE;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, PCWSTR, w};

use super::explorer::{self, Hider, Who};
use super::marker::{self, Marker};
use super::watchdog;

thread_local! {
    static SCENE: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn scene() -> String {
    SCENE.with_borrow(|s| s.clone()).or_else(|| std::env::var("ZT_SCENE").ok()).unwrap_or_else(|| format!("bos-{}", std::process::id()))
}

/// Uygulamanın testten ayrı gördüğü klasörün eki.
const OTHER_SIDE: &str = "-karsi";

fn dir_on(side: &str) -> PathBuf {
    std::env::temp_dir().join(format!("zodyvel-cubuk-{}{side}", scene()))
}

/// `ZT_DIR`: süreç başka bir klasör görüyor (paketlenmiş uygulamanın başlattığı süreçteki gibi).
pub fn dir() -> PathBuf {
    dir_on(&std::env::var("ZT_DIR").unwrap_or_default())
}

pub fn classes() -> (String, String) {
    (format!("ZtTray-{}", scene()), format!("ZtTray2-{}", scene()))
}

const STATE: PCWSTR = w!("ZtState");

pub fn bar_state(bar: HWND) -> u32 {
    unsafe { GetPropW(bar, STATE) }.0 as usize as u32
}

pub fn set_bar_state(bar: HWND, state: u32) {
    let _ = unsafe { SetPropW(bar, STATE, Some(HANDLE(state as usize as *mut _))) };
}

/// Bu test exe'sini, verilen alt süreç "testiyle" yeniden çalıştırır.
fn role(name: &str) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.args(["--exact", &format!("dock::bar_test::{name}"), "--ignored", "--nocapture"]).env("ZT_SCENE", scene());
    command
}

pub fn commands(pid: u32) -> Vec<Command> {
    let mut command = role("child_watchdog");
    command.env("ZT_PID", pid.to_string());
    vec![command]
}

/// Alt süreç: bekçi.
#[test]
#[ignore = "yalnız diğer testlerin alt süreci"]
fn child_watchdog() {
    let Some(pid) = std::env::var("ZT_PID").ok().and_then(|p| p.parse().ok()) else { return };
    watchdog::run(pid);
}

const HIDDEN: &str = "cubuk gizlendi";

/// Alt süreç: uygulama. Bekçiyi başlatır, çubuğu gerçek `Hider` ile gizler. `ZT_FROZEN`: dock penceresi yanıt vermez.
#[test]
#[ignore = "yalnız diğer testlerin alt süreci"]
fn child_app() {
    if std::env::var("ZT_SCENE").is_err() {
        return;
    }
    watchdog::ensure().unwrap();
    let _hider = Hider::start().unwrap();
    if std::env::var("ZT_FROZEN").is_ok() {
        unsafe {
            CreateWindowExW(WS_EX_TOOLWINDOW, w!("STATIC"), w!("Zodyvel Dock"), WS_POPUP, -3000, -3000, 5, 5, None, None, None, None).unwrap();
            // Önce bir süre yanıt verir (bekçi pencereyi canlı görsün), sonra donar.
            let start = Instant::now();
            let mut msg = MSG::default();
            while start.elapsed() < Duration::from_secs(3) {
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&msg);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
    println!("{HIDDEN} bekci={}", watchdog::child_pid().unwrap());
    // Pencerenin iş parçacığı mesaj işlemez: gerçek donma.
    std::thread::sleep(Duration::from_secs(60));
}

/// Kendi iş parçacığında yaşayan sahte görev çubuğu.
struct Bar {
    hwnd: isize,
    join: Option<std::thread::JoinHandle<()>>,
}

unsafe extern "system" fn bar_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        // Explorer yanıt vermiyor.
        WM_APP => std::thread::sleep(Duration::from_millis(wparam.0 as u64)),
        WM_CLOSE => unsafe {
            let _ = DestroyWindow(hwnd);
        },
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
    LRESULT(0)
}

impl Bar {
    fn new(visible: bool, state: u32) -> Bar {
        let class = HSTRING::from(classes().0);
        let (tell, wait) = mpsc::channel();
        let join = std::thread::spawn(move || unsafe {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(bar_proc), lpszClassName: PCWSTR(class.as_ptr()), ..Default::default() });
            let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, &class, w!(""), WS_POPUP, -3000, -3000, 5, 5, None, None, None, None).unwrap();
            set_bar_state(hwnd, state);
            if visible {
                let _ = ShowWindow(hwnd, SW_SHOWNA);
            }
            tell.send(hwnd.0 as isize).unwrap();
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                DispatchMessageW(&msg);
            }
        });
        Bar { hwnd: wait.recv().unwrap(), join: Some(join) }
    }

    fn hwnd(&self) -> HWND {
        HWND(self.hwnd as *mut _)
    }

    fn visible(&self) -> bool {
        unsafe { IsWindowVisible(self.hwnd()) }.as_bool()
    }

    fn autohide(&self) -> bool {
        bar_state(self.hwnd()) & ABS_AUTOHIDE != 0
    }

    fn freeze(&self, ms: usize) {
        unsafe { PostMessageW(Some(self.hwnd()), WM_APP, WPARAM(ms), LPARAM(0)) }.unwrap();
    }
}

impl Drop for Bar {
    fn drop(&mut self) {
        let _ = unsafe { PostMessageW(Some(self.hwnd()), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        let _ = self.join.take().unwrap().join();
    }
}

struct App {
    child: Child,
    watchdog: u32,
}

impl App {
    fn start(frozen: bool) -> App {
        App::start_in(frozen, "")
    }

    /// `side`: uygulamanın gördüğü klasör testinkinden farklı.
    fn start_in(frozen: bool, side: &str) -> App {
        let mut command = role("child_app");
        command.env("ZT_DIR", side);
        if frozen {
            command.env("ZT_FROZEN", "1");
        }
        let mut child = command.stdout(Stdio::piped()).spawn().unwrap();
        let line = BufReader::new(child.stdout.take().unwrap())
            .lines()
            .map_while(Result::ok)
            .find(|l| l.contains(HIDDEN))
            .expect("uygulama çubuğu gizleyemedi");
        let watchdog = line.rsplit('=').next().unwrap().trim().parse().unwrap();
        App { child, watchdog }
    }

    /// `taskkill /F` ile aynı: TerminateProcess.
    fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.kill();
        wait_pid(self.watchdog);
    }
}

/// Süreç bitene kadar bekler, en çok 5 sn. Bekçi uygulamadan hemen sonra biter; klasörü silinirken yazmasın.
fn wait_pid(pid: u32) {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
    if let Ok(process) = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) } {
        unsafe {
            WaitForSingleObject(process, 5000);
            let _ = CloseHandle(process);
        }
    }
}

/// Testin klasörleri. Test bitince silinir; yoksa her koşu Temp'te on klasör bırakır. Testte ilk değişkendir:
/// çubuk ve uygulama ondan önce kapanır.
#[must_use = "test bitene kadar tutulmalı"]
struct Scene;

impl Drop for Scene {
    fn drop(&mut self) {
        for side in ["", OTHER_SIDE] {
            let _ = std::fs::remove_dir_all(dir_on(side));
        }
    }
}

fn enter(name: &str) -> Scene {
    SCENE.set(Some(format!("{name}-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(dir());
    Scene
}

fn wait_for(what: &str, limit_s: u64, mut ok: impl FnMut() -> bool) -> Duration {
    let start = Instant::now();
    while !ok() {
        assert!(start.elapsed() < Duration::from_secs(limit_s), "{what}: {limit_s} sn içinde olmadı");
        std::thread::sleep(Duration::from_millis(20));
    }
    start.elapsed()
}

fn assert_back(bar: &Bar, limit_s: u64) -> Duration {
    let took = wait_for("çubuk geri gelmedi", limit_s, || bar.visible() && marker::read().is_none());
    assert!(!bar.autohide(), "otomatik gizleme ayarı eski hâline dönmedi");
    took
}

fn assert_stays(bar: &Bar, visible: bool) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(1500) {
        assert_eq!(bar.visible(), visible);
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn kill_pid(pid: u32) {
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
    unsafe { TerminateProcess(OpenProcess(PROCESS_TERMINATE, false, pid).unwrap(), 1) }.unwrap();
}

#[test]
fn forced_kill_brings_the_bar_back() {
    let _scene = enter("zorla");
    let bar = Bar::new(true, 0);
    let mut app = App::start(false);
    assert!(!bar.visible() && bar.autohide());
    assert_eq!(marker::read(), Some(Marker { autohide_was: false, owner: app.child.id(), restoring: false }));
    app.kill();
    println!("zorla kapatma: {:?}", assert_back(&bar, 5));
}

#[test]
fn frozen_dock_brings_the_bar_back() {
    let _scene = enter("donma");
    let bar = Bar::new(true, 0);
    let mut app = App::start(true);
    let took = assert_back(&bar, 10);
    println!("donma: {took:?}");
    assert!(app.child.try_wait().unwrap().is_none(), "donan uygulama öldürülmez");
    // Uygulamanın kancası yaşıyor ama çubuğu yeniden gizlememeli.
    assert_stays(&bar, true);
}

#[test]
fn bar_that_appears_later_is_still_restored() {
    let _scene = enter("gec");
    let bar = Bar::new(true, 0);
    let mut app = App::start(false);
    // Explorer kapandı, ardından uygulama da öldü; Explorer 2,5 sn sonra çubuğu otomatik gizli kurdu.
    drop(bar);
    app.kill();
    std::thread::sleep(Duration::from_millis(2500));
    assert!(marker::read().is_some(), "çubuk yokken işaret silinmemeli");
    let bar = Bar::new(false, ABS_AUTOHIDE);
    assert_back(&bar, 5);
}

#[test]
fn explorer_restart_keeps_hiding_then_restores() {
    let _scene = enter("explorer");
    let bar = Bar::new(true, 0);
    let mut app = App::start(false);
    drop(bar);
    let bar = Bar::new(true, ABS_AUTOHIDE);
    // Yayın bütün sisteme değil, yalnız testin uygulamasına gönderilir.
    let created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    let keeper = keeper_of(app.child.id()).expect("dinleyici pencere yok");
    unsafe { PostMessageW(Some(keeper), created, WPARAM(0), LPARAM(0)) }.unwrap();
    wait_for("yeni çubuk gizlenmedi", 5, || !bar.visible());
    app.kill();
    assert_back(&bar, 5);
}

fn keeper_of(pid: u32) -> Option<HWND> {
    unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> BOOL {
        let find = unsafe { &mut *(data.0 as *mut (u32, Option<HWND>)) };
        let (mut pid, mut buf) = (0u32, [0u16; 64]);
        unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
        let len = unsafe { GetClassNameW(hwnd, &mut buf) }.max(0) as usize;
        if pid == find.0 && String::from_utf16_lossy(&buf[..len]) == "ZodyvelTaskbarKeeper" {
            find.1 = Some(hwnd);
            return false.into();
        }
        true.into()
    }
    let mut find = (pid, None);
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut find as isize)) };
    find.1
}

#[test]
fn hung_explorer_is_retried() {
    let _scene = enter("yanitsiz");
    let bar = Bar::new(true, 0);
    let mut app = App::start(false);
    bar.freeze(3000);
    app.kill();
    std::thread::sleep(Duration::from_millis(1000));
    assert!(marker::read().is_some(), "yanıt vermeyen çubukta işaret silinmemeli");
    assert_back(&bar, 8);
}

#[test]
fn manual_restore_wins_over_a_running_app() {
    let _scene = enter("elle");
    let bar = Bar::new(true, 0);
    let _app = App::start(false);
    assert!(explorer::restore(Who::Manual, Duration::from_secs(5)));
    assert_back(&bar, 1);
    assert_stays(&bar, true);
}

/// Uygulama ile kurtaran süreç aynı işaret dosyasını görmüyor: kurtarma yine de kalıcı olmalı.
#[test]
fn manual_restore_works_without_a_shared_marker() {
    let _scene = enter("ayri");
    let bar = Bar::new(true, 0);
    let mut app = App::start_in(false, OTHER_SIDE);
    assert!(!bar.visible());
    assert_eq!(marker::read(), None, "işaret karşı tarafta");
    assert!(explorer::restore(Who::Manual, Duration::from_secs(5)));
    assert_stays(&bar, true);
    // Uygulama zorla kapanınca kendi bekçisi otomatik gizleme ayarını da geri alır.
    app.kill();
    wait_for("otomatik gizleme ayarı dönmedi", 5, || !bar.autohide());
    assert_stays(&bar, true);
}

/// Dock'un normal kapanışı ve yeniden açılışı: eski "artık gizleme" isteği yeni oturumu etkilemez.
#[test]
fn normal_stop_restores_and_can_hide_again() {
    let _scene = enter("normal");
    let bar = Bar::new(true, 0);
    // Alt iş parçacıkları sahne adını ortamdan okur; bu yüzden ayrı süreçte koşar.
    let mut child = role("child_stop").spawn().unwrap();
    assert!(child.wait().unwrap().success());
    assert!(bar.visible() && !bar.autohide());
    assert_eq!(marker::read(), None);
}

/// Alt süreç: gizle, bırak, yeniden gizle, dışarıdan kurtar, yeniden gizle, bırak.
#[test]
#[ignore = "yalnız diğer testlerin alt süreci"]
fn child_stop() {
    if std::env::var("ZT_SCENE").is_err() {
        return;
    }
    let bar = Bar { hwnd: unsafe { FindWindowW(&HSTRING::from(classes().0), PCWSTR::null()) }.unwrap().0 as isize, join: None };
    for outside in [None, Some(Who::Manual), Some(Who::Watchdog(std::process::id())), Some(Who::Manual), None] {
        let hider = Hider::start().unwrap();
        assert!(!bar.visible() && explorer::may_stay_hidden());
        assert!(!explorer::released_by_hang(), "eski donma isteği yeni oturumu etkilemez");
        if let Some(who) = outside {
            assert!(explorer::restore(who, Duration::from_secs(5)));
            // Dock yalnız donmadan sonra yeniden denenir; elle kurtarma kalıcıdır.
            assert_eq!(explorer::released_by_hang(), who != Who::Manual);
            assert!(bar.visible() && !explorer::may_stay_hidden());
        }
        hider.stop();
        assert!(bar.visible() && !bar.autohide());
        assert_eq!(marker::read(), None);
    }
    std::mem::forget(bar);
}

#[test]
fn old_watchdog_leaves_a_new_owner_alone() {
    let _scene = enter("sahip");
    let bar = Bar::new(false, ABS_AUTOHIDE);
    let theirs = Marker { autohide_was: false, owner: std::process::id(), restoring: false };
    marker::write(theirs).unwrap();
    // İzlenen süreç hemen biter; işaret başka (yaşayan) bir Zodyvel'e ait.
    let mut gone = Command::new(crate::win::system32("where.exe")).arg("cmd").stdout(Stdio::null()).spawn().unwrap();
    let pid = gone.id();
    let mut dog = commands(pid).remove(0).stdout(Stdio::null()).spawn().unwrap();
    gone.wait().unwrap();
    dog.wait().unwrap();
    assert!(!bar.visible());
    assert_eq!(marker::read(), Some(theirs));
}

#[test]
fn dead_watchdog_is_replaced() {
    let _scene = enter("bekci");
    watchdog::ensure().unwrap();
    let first = watchdog::child_pid().unwrap();
    watchdog::ensure().unwrap();
    assert_eq!(watchdog::child_pid(), Some(first), "yaşayan bekçi değiştirilmez");
    kill_pid(first);
    wait_for("yeni bekçi gelmedi", 5, || {
        watchdog::ensure().unwrap();
        watchdog::child_pid() != Some(first)
    });
    watchdog::stop();
    assert_eq!(watchdog::child_pid(), None);
}

#[test]
fn without_a_watchdog_the_next_start_recovers() {
    let _scene = enter("acilis");
    let bar = Bar::new(true, 0);
    let mut app = App::start(false);
    // Bekçi de uygulama da öldürüldü (süreç ağacı sonlandırıldı).
    kill_pid(app.watchdog);
    app.kill();
    assert_stays(&bar, false);
    explorer::recover();
    assert_back(&bar, 1);
}
