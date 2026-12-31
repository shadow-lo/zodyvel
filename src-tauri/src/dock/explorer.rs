//! Windows görev çubuğunu güvenle gizleme ve geri getirme. Enjeksiyon, DLL, kayıt defteri yaması yok: yalnız
//! belgeli Win32 çağrıları. Sıra hiç değişmez:
//!
//! 1. Eski otomatik gizleme ayarı okunur ve **önce** işaret dosyasına yazılır (yazılamazsa hiçbir şeye dokunulmaz).
//! 2. Çubuk otomatik gizleme kipine alınır (ekranda yer tutmasın) ve `SW_HIDE` ile gizlenir.
//! 3. Bekçi kanca (`EVENT_OBJECT_SHOW`, yalnız Explorer süreci) çubuk kendiliğinden görünürse anında gizler; kapalı
//!    simge çekmecesinin ad etiketini de (press.rs).
//! 4. Explorer yeniden başlarsa (`TaskbarCreated` yayını) yeni çubuk bulunur ve yeniden gizlenir.
//!
//! Geri getirme (`restore`) çubuk gerçekten görünene kadar yeniden denenir ve işaret ancak o zaman silinir. Önce işarete
//! "geri getiriliyor" yazılır ve `StopSignal` verilir: çubuğu gizli tutan kanca başka bir süreçte yaşıyor olsa da bir daha
//! gizlemez. Sinyal dosyadan bağımsızdır, çünkü iki süreç aynı `%LOCALAPPDATA%` klasörünü görmeyebilir (paketlenmiş
//! bir uygulamanın başlattığı süreçlere Windows ayrı bir kopya gösterir; işaret o zaman karşı tarafa ulaşmaz). Explorer
//! kapalıysa ya da yanıt vermiyorsa denemeler sürer. Gizleme ve geri getirme adımları süreçler arası bir kilitle
//! (`BarLock`) sıraya girer.
//!
//! İkinci ekranların çubukları (`Shell_SecondaryTrayWnd`) yalnız dock her ekrandayken gizlenir (D3b,
//! `set_secondary`); otomatik gizleme ayarı Windows'ta bütün çubuklar için tek olduğundan ayrıca yazılmaz. Geri
//! getirmenin her yolu (tepsi, bekçi süreç, açılıştaki kurtarma) ikinci ekran çubuklarını da gösterir.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{
    CloseHandle, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, WAIT_ABANDONED, WAIT_OBJECT_0, WPARAM,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, GetCurrentThreadId, OpenEventW, ReleaseMutex, ResetEvent, SetEvent,
    WaitForSingleObject,
};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Shell::{ABS_ALWAYSONTOP, ABS_AUTOHIDE};
#[cfg(not(test))]
use windows::Win32::UI::Shell::{ABM_GETSTATE, ABM_SETSTATE, APPBARDATA, SHAppBarMessage};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EVENT_OBJECT_SHOW, FindWindowExW, FindWindowW, GetClassNameW,
    GetMessageW, GetSystemMetrics, GetWindowThreadProcessId, HWND_TOPMOST, IsWindowVisible, MSG, OBJID_WINDOW, PostThreadMessageW,
    RegisterClassW, RegisterWindowMessageW, SM_SHUTTINGDOWN, SMTO_ABORTIFHUNG, SW_HIDE, SW_SHOWNA, SWP_ASYNCWINDOWPOS,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SendMessageTimeoutW, SetWindowPos, ShowWindow, ShowWindowAsync,
    TranslateMessage, WINDOW_EX_STYLE, WINEVENT_OUTOFCONTEXT, WM_NULL, WM_QUIT, WNDCLASSW, WS_POPUP,
};
use windows::core::{HSTRING, PCWSTR, w};

use super::marker::{self, Marker};

/// Çubukların pencere sınıfları (ana, ikinci ekran). Testler gerçek çubuğa dokunmasın diye kendi sınıfını kullanır.
#[cfg(not(test))]
fn classes() -> (String, String) {
    ("Shell_TrayWnd".into(), "Shell_SecondaryTrayWnd".into())
}
#[cfg(test)]
use super::bar_test::classes;

/// "Göründü ama otomatik gizleme ayarı geri yazılamadı" bu kadar denemeden sonra yeterli sayılır.
const SHOWN_ENOUGH: u32 = 5;

/// Kanca geri çağrısı yalnız bu açıkken çubuğu gizler (kapatma sırasında gelen geç olay bir şey yapmasın).
static KEEP_HIDDEN: AtomicBool = AtomicBool::new(false);
/// İkinci ekran çubukları da gizli tutulsun mu (dock her ekranda, D3b).
static SECONDARY: AtomicBool = AtomicBool::new(false);

fn taskbar() -> Option<HWND> {
    unsafe { FindWindowW(&HSTRING::from(classes().0), PCWSTR::null()) }.ok().filter(|h| !h.is_invalid())
}

/// Çubuğun appbar durumu (otomatik gizleme ve "her zaman üstte" bitleri).
#[cfg(not(test))]
fn bar_state(bar: HWND) -> u32 {
    let mut data = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: bar, ..Default::default() };
    unsafe { SHAppBarMessage(ABM_GETSTATE, &mut data) as u32 }
}

#[cfg(test)]
use super::bar_test::{bar_state, set_bar_state};
use crate::lang::{tr, trf};

#[cfg(not(test))]
fn set_bar_state(bar: HWND, state: u32) {
    let mut data =
        APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: bar, lParam: LPARAM(state as isize), ..Default::default() };
    unsafe {
        SHAppBarMessage(ABM_SETSTATE, &mut data);
    }
}

/// Otomatik gizleme bitini değiştirip diğer bitleri korur (saf, testli).
pub fn with_autohide(state: u32, on: bool) -> u32 {
    let known = state & (ABS_AUTOHIDE | ABS_ALWAYSONTOP);
    if on { known | ABS_AUTOHIDE } else { known & !ABS_AUTOHIDE }
}

fn conceal(bar: HWND) {
    set_bar_state(bar, with_autohide(bar_state(bar), true));
    unsafe {
        let _ = ShowWindow(bar, SW_HIDE);
    }
}

/// Süreçler arası kilit: gizleme (işaret + `SW_HIDE`) ile geri getirme (göster + işareti sil) birbirinin arasına girmesin.
/// Tutan süreç ölürse Windows kilidi bırakır.
struct BarLock(HANDLE);

impl BarLock {
    fn take(wait: Duration) -> Option<BarLock> {
        let name = HSTRING::from(format!("Local\\Zodyvel-{}", classes().0));
        let handle = unsafe { CreateMutexW(None, false, &name) }.ok()?;
        let got = unsafe { WaitForSingleObject(handle, wait.as_millis() as u32) };
        if got == WAIT_OBJECT_0 || got == WAIT_ABANDONED {
            return Some(BarLock(handle));
        }
        let _ = unsafe { CloseHandle(handle) };
        None
    }
}

impl Drop for BarLock {
    fn drop(&mut self) {
        unsafe {
            let _ = ReleaseMutex(self.0);
            let _ = CloseHandle(self.0);
        }
    }
}

/// Süreçler arası "artık gizleme" sinyali. Çubuğu gizleyen süreç kurar ve gizlediği sürece açık tutar; geri getiren
/// süreç yalnız var olanı bulup işaretler. Gizleyen ölünce Windows sinyali siler.
struct StopSignal(HANDLE);

// Olay tutamacı iş parçacığına bağlı değildir.
unsafe impl Send for StopSignal {}

/// (bırak, dondu): ikincisi isteğin donma yakalayan bekçiden geldiğini söyler; o zaman dock sonra yeniden denenir.
static STOP: Mutex<Option<(StopSignal, StopSignal)>> = Mutex::new(None);

impl StopSignal {
    fn name(what: &str) -> HSTRING {
        HSTRING::from(format!("Local\\Zodyvel-{}-{what}", classes().0))
    }

    fn create(what: &str) -> Result<StopSignal, String> {
        let signal = StopSignal(unsafe { CreateEventW(None, true, false, &Self::name(what)) }.map_err(|e| e.to_string())?);
        unsafe { ResetEvent(signal.0) }.map_err(|e| e.to_string())?;
        Ok(signal)
    }

    /// Gizlemeden önce, `BarLock` altında: eski bir istek kalmışsa silinir.
    fn arm() -> Result<(), String> {
        let signals = (Self::create("birak")?, Self::create("dondu")?);
        *STOP.lock().unwrap_or_else(|p| p.into_inner()) = Some(signals);
        Ok(())
    }

    fn disarm() {
        *STOP.lock().unwrap_or_else(|p| p.into_inner()) = None;
    }

    /// Bu sürecin gizlemeyi bırakması istendi mi.
    fn raised() -> bool {
        let slot = STOP.lock().unwrap_or_else(|p| p.into_inner());
        slot.as_ref().is_some_and(|s| s.0.is_set())
    }

    fn is_set(&self) -> bool {
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_OBJECT_0 }
    }

    /// Çubuğu gizli tutan süreç varsa ona bırakmasını söyler. `hung`: istek donma yüzünden; elle kurtarma bunu siler.
    fn raise(hung: bool) {
        let open = |what| unsafe { OpenEventW(EVENT_MODIFY_STATE, false, &Self::name(what)) }.ok().map(StopSignal);
        // Önce sebep: "bırak" görüldüğünde hazır olsun.
        if let Some(signal) = open("dondu") {
            let _ = unsafe { if hung { SetEvent(signal.0) } else { ResetEvent(signal.0) } };
        }
        if let Some(signal) = open("birak") {
            let _ = unsafe { SetEvent(signal.0) };
        }
    }
}

impl Drop for StopSignal {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Çubuğun iş parçacığı yanıt veriyor mu. Vermiyorsa ona bekleten çağrı yapılmaz.
fn responsive(bar: HWND) -> bool {
    unsafe { SendMessageTimeoutW(bar, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 500, None) }.0 != 0
}

fn wait_until(limit: Duration, mut ok: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    loop {
        if ok() {
            return true;
        }
        if start.elapsed() >= limit {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Geri getirmeyi kim istiyor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    /// Çubuğu gizleyen uygulamanın kendisi. Çubuk bu arada yeniden gizlendiyse (dock açıldı) vazgeçer.
    App,
    /// Bekçi süreç: yalnız izlediği sürecin (kimliği verilir) gizlediği çubuğa dokunur.
    Watchdog(u32),
    /// Elle kurtarma (`--taskbar-restore`): her durumda gösterir.
    Manual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// Çubuk görünüyor, ayarı eski hâlinde, işaret silindi.
    Done,
    /// Çubuk görünüyor ama otomatik gizleme ayarı henüz eski hâlinde değil.
    Shown,
    /// Çubuk yok, yanıt vermiyor ya da hâlâ gizli.
    Hidden,
    /// Artık bizim işimiz değil: çubuğu başka bir Zodyvel (ya da dock yeniden) gizledi.
    Superseded,
}

/// Bekçi bu işarete dokunabilir mi (saf, testli). Kimliği bilinmeyen eski işarete dokunur.
pub fn owned_by(marker: Marker, pid: u32) -> bool {
    marker.owner == 0 || marker.owner == pid
}

/// Tek deneme. `enough`: çubuk görünüyorsa ayarı tutmasa da bitmiş say.
fn restore_step(who: Who, enough: bool) -> Step {
    let Some(_lock) = BarLock::take(Duration::from_secs(1)) else { return Step::Hidden };
    if who == Who::App && KEEP_HIDDEN.load(Ordering::SeqCst) {
        return Step::Superseded;
    }
    let marker = marker::read();
    match (who, marker) {
        (Who::Watchdog(_), None) => return Step::Done,
        (Who::Watchdog(pid), Some(m)) if !owned_by(m, pid) => return Step::Superseded,
        _ => {}
    }
    if who != Who::App {
        StopSignal::raise(matches!(who, Who::Watchdog(_)));
    }
    if let Some(m) = marker
        && !m.restoring
    {
        // Yazılamasa da çubuk gösterilir.
        let _ = marker::write(Marker { restoring: true, ..m });
    }
    let Some(bar) = taskbar() else { return Step::Hidden };
    unsafe {
        let _ = ShowWindowAsync(bar, SW_SHOWNA);
    }
    show_secondary();
    show_drawer();
    if !responsive(bar) || !wait_until(Duration::from_millis(400), || unsafe { IsWindowVisible(bar) }.as_bool()) {
        return Step::Hidden;
    }
    if let Some(m) = marker {
        let matches = || (bar_state(bar) & ABS_AUTOHIDE != 0) == m.autohide_was;
        if !matches() {
            set_bar_state(bar, with_autohide(bar_state(bar), m.autohide_was));
            if !wait_until(Duration::from_millis(400), matches) && !enough {
                return Step::Shown;
            }
        }
        marker::remove();
    }
    Step::Done
}

/// Denemeler arası bekleme: önce sık (Explorer birkaç saniyede geri gelir), sonra seyrek (boşta düşük CPU). Saf, testli.
pub fn pause_after(tries: u32) -> Duration {
    Duration::from_millis(match tries {
        0..=2 => 100,
        3..=5 => 300,
        6..=60 => 1000,
        _ => 5000,
    })
}

pub fn shutting_down() -> bool {
    unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) != 0 }
}

/// Çubuğu görünene kadar en çok `budget` süresince geri getirmeyi dener. `true`: yapılacak iş kalmadı. `false`: çubuk
/// hâlâ yok; işaret duruyor.
pub fn restore(who: Who, budget: Duration) -> bool {
    let start = Instant::now();
    let (mut tries, mut shown) = (0u32, 0u32);
    loop {
        match restore_step(who, shown + 1 >= SHOWN_ENOUGH) {
            Step::Done | Step::Superseded => return true,
            Step::Shown => shown += 1,
            Step::Hidden => {}
        }
        tries += 1;
        let pause = pause_after(tries);
        if start.elapsed() + pause > budget || shutting_down() {
            return false;
        }
        std::thread::sleep(pause);
    }
}

static RETRYING: AtomicBool = AtomicBool::new(false);

/// Kısa denemeler yetmedi: arka planda sürdürür (en çok bir iş parçacığı). Bitince bekçi de kapanır.
fn restore_later() {
    if RETRYING.swap(true, Ordering::SeqCst) {
        return;
    }
    let spawned = std::thread::Builder::new().name("zodyvel-taskbar-retry".into()).spawn(|| {
        let done = restore(Who::App, Duration::from_secs(30 * 60));
        RETRYING.store(false, Ordering::SeqCst);
        if done && !keeping_hidden() {
            super::watchdog::stop();
        }
    });
    if spawned.is_err() {
        RETRYING.store(false, Ordering::SeqCst);
    }
}

/// Uygulamanın kendi geri getirmesi: `budget` kadar bekler, yetmezse arka planda sürer.
fn restore_or_later(budget: Duration) -> bool {
    let done = restore(Who::App, budget);
    if !done && !shutting_down() {
        restore_later();
    }
    done
}

/// İkinci ekran çubuklarının hepsine aynı işlem.
fn each_secondary(cmd: windows::Win32::UI::WindowsAndMessaging::SHOW_WINDOW_CMD) {
    let class = HSTRING::from(classes().1);
    let mut after: Option<HWND> = None;
    while let Ok(next) = unsafe { FindWindowExW(None, after, &class, PCWSTR::null()) } {
        if next.is_invalid() {
            break;
        }
        unsafe {
            let _ = ShowWindowAsync(next, cmd);
        }
        after = Some(next);
    }
}

/// Tepsi simgesine basılırken çöküldüyse Windows'un gizli simgeler çekmecesi örtülü kalmıştır (press.rs): örtü kalkar.
/// Testler Gezgin'e dokunmaz.
fn show_drawer() {
    if cfg!(not(test)) && super::press::veiled() && taskbar().is_some_and(responsive) {
        super::press::unveil();
    }
}

/// İkinci ekran çubuklarını gösterir (gizli değillerse zararsız).
fn show_secondary() {
    each_secondary(SW_SHOWNA);
}

/// İkinci ekran çubuklarını da gizli tut (dock her ekranda) ya da geri göster. Windows çubuğu bizce gizli değilse
/// (`Hider` yok) yalnız bayrak değişir; `Hider` başlayınca ona bakar.
pub fn set_secondary(on: bool) {
    SECONDARY.store(on, Ordering::SeqCst);
    if !KEEP_HIDDEN.load(Ordering::SeqCst) {
        return;
    }
    if on { each_secondary(SW_HIDE) } else { show_secondary() }
}

/// Ekran takıldı: Explorer yeni ekran için çubuk kurmuş olabilir; gizli tutulması gerekiyorsa gizlenir.
pub fn sweep_secondary() {
    if KEEP_HIDDEN.load(Ordering::SeqCst) && SECONDARY.load(Ordering::SeqCst) {
        each_secondary(SW_HIDE);
    }
}

/// Çubuğu (ve ikinci ekran çubuklarını) gösterir; otomatik gizleme ayarına ve işarete dokunmaz.
/// İşaretsiz gizli kalmış çubuğu (kurtarma yarışı) geri getirir. Dock açıksa Hider hemen yeniden gizler.
pub fn force_show() {
    if let Some(bar) = taskbar() {
        unsafe {
            let _ = ShowWindowAsync(bar, SW_SHOWNA);
        }
    }
    show_secondary();
}

/// Windows çubuğunu en üste çıkarır (dock donmuşsa onun önünde dursun). Yalnız Explorer'ın penceresine dokunur,
/// kendi pencerelerimize mesaj gitmez: donmuş dock iş parçacığı bu çağrıyı bekletemez.
fn raise_taskbar() {
    if let Some(bar) = taskbar() {
        unsafe {
            let _ = SetWindowPos(bar, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS);
        }
    }
}

/// Acil kurtarma (D6): dock dondu, çöktü ya da yanıt vermiyor. `Runtime` kilidine ve ana iş parçacığına dokunmaz; her
/// iş parçacığından çağrılabilir. Kanca susar, çubuk eski ayarıyla geri gelir ve dock'un önüne çıkar.
pub fn emergency_restore() {
    KEEP_HIDDEN.store(false, Ordering::SeqCst);
    restore_or_later(Duration::from_secs(4));
    raise_taskbar();
}

/// Başka süreçten kurtarma (bekçi, elle kurtarma): görünene kadar dener, çubuğu öne çıkarır.
pub fn restore_from_outside(who: Who, budget: Duration) -> bool {
    let done = restore(who, budget);
    raise_taskbar();
    done
}

/// Çubuk bu süreçte bizce gizli tutuluyor mu.
pub fn keeping_hidden() -> bool {
    KEEP_HIDDEN.load(Ordering::SeqCst)
}

/// Çubuğun gizli kalmasına izin var mı. Bekçi süreç ya da `--taskbar-restore` "artık gizleme" derken `StopSignal` verir,
/// ayrıca işarete "geri getiriliyor" yazar ya da onu siler. İkisinden biri yeter.
pub fn may_stay_hidden() -> bool {
    !StopSignal::raised() && marker::read().is_some_and(|m| !m.restoring)
}

/// Çubuğu dışarıdan geri getiren, donma yakalayan bekçi süreç mi (elle kurtarma değil).
pub fn released_by_hang() -> bool {
    let slot = STOP.lock().unwrap_or_else(|p| p.into_inner());
    slot.as_ref().is_some_and(|s| s.1.is_set())
}

/// Dosyaya yalnız çubuk penceresi görününce bakılır (seyrek).
fn may_hide() -> bool {
    KEEP_HIDDEN.load(Ordering::SeqCst) && may_stay_hidden()
}

/// Önceki oturum çöktüyse (işaret duruyor) çubuk geri getirilir. Kısa sürede olmazsa (oturum açılışında Explorer daha
/// çubuğu kurmamış olabilir) arka planda sürer; dock açıksa hemen ardından yeniden gizlenir ve arka plan işi vazgeçer.
pub fn recover() {
    show_drawer();
    if marker::read().is_some() {
        restore_or_later(Duration::from_millis(500));
    }
}

/// Çubuk gizliyken çalışan iş parçacığı (kanca + `TaskbarCreated` dinleyicisi). Bırakılınca (`stop`) çubuk geri gelir.
pub struct Hider {
    thread_id: u32,
    join: Option<JoinHandle<()>>,
}

impl Hider {
    pub fn start() -> Result<Hider, String> {
        let (ready, wait) = mpsc::channel::<Result<u32, String>>();
        let join = std::thread::Builder::new()
            .name("zodyvel-taskbar".into())
            .spawn(move || keeper_thread(ready))
            .map_err(|e| e.to_string())?;
        match wait.recv() {
            Ok(Ok(thread_id)) => Ok(Hider { thread_id, join: Some(join) }),
            Ok(Err(error)) => {
                let _ = join.join();
                Err(error)
            }
            Err(_) => Err(tr("Görev çubuğu iş parçacığı başlayamadı.").into()),
        }
    }

    /// Kancayı kapatır, sonra çubuğu geri getirir (sıra önemli: önce kanca, yoksa geri gösterilen çubuğu yine gizler).
    pub fn stop(mut self) {
        self.shutdown(true);
    }

    /// Windows kapanırken: kanca kapanır ama çubuğa dokunulmaz (işaret kalır, sonraki açılış geri getirir).
    pub fn abandon(mut self) {
        self.shutdown(false);
    }

    fn shutdown(&mut self, restore: bool) {
        KEEP_HIDDEN.store(false, Ordering::SeqCst);
        unsafe {
            let _ = PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
        if restore && marker::read().is_some() {
            restore_or_later(Duration::from_secs(2));
        }
    }
}

impl Drop for Hider {
    fn drop(&mut self) {
        if self.join.is_some() {
            self.shutdown(true);
        }
    }
}

fn explorer_pid(bar: HWND) -> u32 {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(bar, Some(&raw mut pid)) };
    pid
}

fn hook_for(bar: HWND) -> HWINEVENTHOOK {
    unsafe {
        SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, None, Some(on_show), explorer_pid(bar), 0, WINEVENT_OUTOFCONTEXT)
    }
}

unsafe extern "system" fn on_show(_hook: HWINEVENTHOOK, _event: u32, hwnd: HWND, object: i32, _child: i32, _thread: u32, _time: u32) {
    if object != OBJID_WINDOW.0 || !KEEP_HIDDEN.load(Ordering::SeqCst) {
        return;
    }
    super::press::hide_label(hwnd);
    let mut buf = [0u16; 32];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) }.max(0) as usize;
    let class = String::from_utf16_lossy(&buf[..len]);
    let (tray, secondary) = classes();
    let ours = class == tray || (class == secondary && SECONDARY.load(Ordering::SeqCst));
    if ours && may_hide() {
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }
}

/// `TaskbarCreated` yayını yalnız üst düzey pencerelere gelir (yalnız-mesaj penceresine gelmez): görünmez bir
/// açılır pencere kurulur, hiç gösterilmez.
static TASKBAR_CREATED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static REHIDE: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn listener_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let created = TASKBAR_CREATED.load(Ordering::SeqCst);
    if created != 0 && msg == created {
        REHIDE.store(true, Ordering::SeqCst);
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn keeper_thread(ready: mpsc::Sender<Result<u32, String>>) {
    let Some(mut bar) = taskbar() else {
        let _ = ready.send(Err(tr("Windows görev çubuğu bulunamadı.").into()));
        return;
    };
    if !responsive(bar) {
        let _ = ready.send(Err(tr("Windows görev çubuğu yanıt vermiyor; dokunulmadı.").into()));
        return;
    }
    let Some(lock) = BarLock::take(Duration::from_secs(3)) else {
        let _ = ready.send(Err(tr("Görev çubuğu başka bir Zodyvel tarafından kullanılıyor; dokunulmadı.").into()));
        return;
    };
    // 1. Önce işaret: önceki bir oturumdan kalmışsa ondaki (gerçek) eski ayar korunur.
    let earlier = marker::read();
    let autohide_was = earlier.map_or_else(|| bar_state(bar) & ABS_AUTOHIDE != 0, |m| m.autohide_was);
    let saved = Marker { autohide_was, owner: std::process::id(), restoring: false };
    if let Err(error) = marker::write(saved) {
        let _ = ready.send(Err(trf!("İşaret dosyası yazılamadı, görev çubuğuna dokunulmadı: {0}", error)));
        return;
    }
    if let Err(error) = StopSignal::arm() {
        // Çubuğa henüz dokunulmadı; bu işaret önceki oturumdan kalmadıysa geri alınır.
        if earlier.is_none() {
            marker::remove();
        }
        let _ = ready.send(Err(trf!("Kurtarma sinyali kurulamadı, görev çubuğuna dokunulmadı: {0}", error)));
        return;
    }
    // 2. Gizle.
    KEEP_HIDDEN.store(true, Ordering::SeqCst);
    conceal(bar);
    sweep_secondary();
    drop(lock);
    // 3. Explorer yeniden başlayınca haber alacak pencere.
    TASKBAR_CREATED.store(unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) }, Ordering::SeqCst);
    let listener = unsafe {
        let instance: Option<HINSTANCE> = GetModuleHandleW(None).ok().map(HINSTANCE::from);
        let class = WNDCLASSW {
            lpfnWndProc: Some(listener_proc),
            hInstance: instance.unwrap_or_default(),
            lpszClassName: w!("ZodyvelTaskbarKeeper"),
            ..Default::default()
        };
        RegisterClassW(&class);
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("ZodyvelTaskbarKeeper"),
            w!(""),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            instance,
            None,
        )
        .ok()
    };
    // 4. Kanca.
    let mut hook = hook_for(bar);
    let _ = ready.send(Ok(unsafe { GetCurrentThreadId() }));

    let mut msg = MSG::default();
    // -1 (hata) da döngüyü bitirir.
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if REHIDE.swap(false, Ordering::SeqCst) && may_hide() {
            // Explorer yeniden başladı: süreç kimliği değişti, kanca yeniden kurulur.
            unsafe {
                let _ = UnhookWinEvent(hook);
            }
            if let Some(next) = taskbar() {
                bar = next;
                conceal(bar);
            }
            sweep_secondary();
            hook = hook_for(bar);
        }
    }
    unsafe {
        let _ = UnhookWinEvent(hook);
        if let Some(window) = listener {
            let _ = DestroyWindow(window);
        }
    }
    StopSignal::disarm();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_slows_down_but_never_stops_early() {
        let first_ten: Duration = (1..=10).map(pause_after).sum();
        assert!(first_ten >= Duration::from_secs(5) && first_ten <= Duration::from_secs(8), "{first_ten:?}");
        assert_eq!(pause_after(10_000), Duration::from_secs(5));
    }

    #[test]
    fn watchdog_touches_only_its_own_marker() {
        assert!(owned_by(Marker { owner: 7, ..Marker::default() }, 7));
        assert!(owned_by(Marker::default(), 7), "eski biçim işaret");
        assert!(!owned_by(Marker { owner: 8, ..Marker::default() }, 7));
    }

    /// Kancayı bir süre gerçek Gezgin'e bağlar; çubuğa dokunmaz (testte sınıf adları başka), yalnız kapalı çekmecenin
    /// etiketi gizlenir.
    #[test]
    #[ignore = "Gezgin'i dinler; elle: TEPSI_IZLE=ms cargo test --bin zodyvel canli_etiket -- --ignored --nocapture"]
    fn canli_etiket() {
        use windows::Win32::UI::WindowsAndMessaging::{SetTimer, WM_TIMER};
        let Some(watch) = std::env::var("TEPSI_IZLE").ok().and_then(|ms| ms.parse().ok()) else { return };
        KEEP_HIDDEN.store(true, Ordering::SeqCst);
        let hook = hook_for(super::super::tray::taskbar().expect("görev çubuğu yok"));
        let mut msg = MSG::default();
        unsafe {
            SetTimer(None, 0, watch, None);
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 && msg.message != WM_TIMER {
                DispatchMessageW(&msg);
            }
            let _ = UnhookWinEvent(hook);
        }
        KEEP_HIDDEN.store(false, Ordering::SeqCst);
    }

    #[test]
    fn autohide_bit_only() {
        assert_eq!(with_autohide(0, true), ABS_AUTOHIDE);
        assert_eq!(with_autohide(ABS_ALWAYSONTOP, true), ABS_ALWAYSONTOP | ABS_AUTOHIDE);
        assert_eq!(with_autohide(ABS_ALWAYSONTOP | ABS_AUTOHIDE, false), ABS_ALWAYSONTOP);
        assert_eq!(with_autohide(ABS_AUTOHIDE, false), 0);
        // Bilinmeyen bitler geri yazılmaz.
        assert_eq!(with_autohide(0x80, false), 0);
        assert_eq!(with_autohide(0x80, true), ABS_AUTOHIDE);
    }
}
