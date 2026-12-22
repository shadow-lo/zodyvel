//! Çökmeye ve donmaya karşı bekçi: Windows görev çubuğu gizlenmeden **önce** ikinci, penceresiz bir süreç olarak başlar
//! (`--watchdog <pid>`). Bekçi hazır olduğunu bildirmeden çubuk gizlenmez; ölürse `guard.rs` yeniden başlatır.
//!
//! - **Ayrı ad:** bekçi, exe'nin `%LOCALAPPDATA%\Zodyvel\bekci\zodyvel-bekci.exe` kopyasından çalışır. Zodyvel'i adıyla
//!   zorla kapatan her şey (`pnpm yenile`, kurulum, Görev Yöneticisi) bekçiyi kapatmaz; bekçi de Zodyvel.exe dosyasını
//!   kilitlemez.
//! - **Çökme:** ana süreç biter bitmez işaret dosyası hâlâ duruyorsa çubuğu görünene kadar geri getirmeyi dener. Düzgün
//!   kapanışta işaret zaten silinmiştir, bekçi hiçbir şey yapmadan çıkar.
//! - **Donma (D6):** saniyede bir dock penceresine boş mesaj (`WM_NULL`, zaman aşımlı) gönderir. Dock'un iş
//!   parçacığı `HANG_MS` boyunca ve en az `HANG_PROBES` denemede yanıt vermezse çubuğu geri getirir ve öne çıkarır.
//!   Yeni kurulan pencere ilk yanıtını verene kadar pay daha uzundur (`START_MS`): açılıştaki yoğunluk donma sayılmaz.
//!   Ana süreci öldürmez: süreç kendine gelirse işaretin silindiğini görüp dock'u kapatır (`guard.rs`).
//! - Windows kapanırken dokunmaz (çubuk bir an görünüp yanıp sönmesin; işaret kalır, bir sonraki açılış geri getirir).
//!
//! `main.rs` bu argümanları Tauri ve tek örnek kilidi kurulmadan **önce** yakalar: yoksa kilit bekçiye Ayarlar'ı
//! açtırırdı. `Zodyvel.exe --taskbar-restore` elle kurtarmadır: çubuğu geri getirir ve çıkar (Win+R ile de çalışır;
//! Başlat menüsündeki "Görev çubuğunu geri getir" kısayolu, kurulum, kaldırma ve `pnpm yenile` de bunu kullanır).

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

use super::explorer::{self, Who};

pub const ARG: &str = "--watchdog";
/// Elle kurtarma argümanı.
pub const RESTORE_ARG: &str = "--taskbar-restore";

/// Bu kadar süre (ms) yanıt vermeyen dock donmuş sayılır.
pub const HANG_MS: u64 = 4_000;
/// Dock penceresi kurulduğundan beri hiç yanıt vermediyse beklenen süre (ms). Açılışta ana iş parçacığı WebView'leri kurar ve
/// birkaç saniye mesaj işlemeyebilir; bu donma değildir.
pub const START_MS: u64 = 20_000;
/// ... ve en az bu kadar başarısız deneme (uykudan dönüşte tek bir uzun aralık donma sayılmasın).
pub const HANG_PROBES: u32 = 3;
/// İki deneme arası bundan uzunsa bilgisayar uyumuştur: saat baştan başlar.
const SLEPT_MS: u64 = 8_000;
/// Bekçi bu satırı yazınca izlemeye başlamıştır.
const READY: &str = "zodyvel-bekci hazir";
/// Hazır bildirimi için beklenen süre (ilk açılışta virüs taraması kopyayı yavaşlatabilir).
const READY_WAIT: Duration = Duration::from_secs(5);
const EXE: &str = "zodyvel-bekci.exe";

/// `Zodyvel.exe --watchdog 1234` → `Some(1234)`. Başka her biçim `None` (normal açılış).
pub fn parse_args<I: IntoIterator<Item = String>>(args: I) -> Option<u32> {
    let mut args = args.into_iter().skip(1);
    if args.next().as_deref() != Some(ARG) {
        return None;
    }
    let pid = args.next()?.trim().parse::<u32>().ok().filter(|&p| p != 0)?;
    args.next().is_none().then_some(pid)
}

/// `Zodyvel.exe --taskbar-restore` (tek argüman).
pub fn is_restore<I: IntoIterator<Item = String>>(args: I) -> bool {
    let mut args = args.into_iter().skip(1);
    args.next().as_deref() == Some(RESTORE_ARG) && args.next().is_none()
}

/// Ana süreç bittikten sonra çubuk geri getirilmeli mi?
pub fn should_restore(marker_present: bool, shutting_down: bool) -> bool {
    marker_present && !shutting_down
}

/// Donma saati (saf, testli). Her denemede `observe` çağrılır; donma kesinleşince bir kez `true` döner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hang {
    /// İlk yanıtsız denemenin zamanı (ms).
    since: Option<u64>,
    last: u64,
    failures: u32,
    fired: bool,
    /// Bu pencere en az bir kez yanıt verdi: açılış payı bitti.
    answered: bool,
}

impl Hang {
    /// `responding`: `Some(true)` yanıt verdi, `Some(false)` vermedi, `None` dock penceresi yok (donma sayılmaz).
    pub fn observe(&mut self, responding: Option<bool>, now_ms: u64) -> bool {
        if responding != Some(false) {
            *self = Hang { fired: self.fired && responding.is_none(), answered: responding.is_some(), ..Hang::default() };
            return false;
        }
        if self.since.is_some() && now_ms.saturating_sub(self.last) > SLEPT_MS {
            *self = Hang { fired: self.fired, answered: self.answered, ..Hang::default() };
        }
        self.last = now_ms;
        let since = *self.since.get_or_insert(now_ms);
        self.failures += 1;
        let limit = if self.answered { HANG_MS } else { START_MS };
        if !self.fired && self.failures >= HANG_PROBES && now_ms.saturating_sub(since) >= limit {
            self.fired = true;
            return true;
        }
        false
    }
}

/// Elle kurtarma: işaret varsa ona göre, yoksa yine de çubuk gösterilir. Explorer yeniden başlıyorsa bekler.
pub fn restore_now() -> bool {
    explorer::restore_from_outside(Who::Manual, Duration::from_secs(20))
}

fn log(text: &str) {
    if cfg!(not(test)) {
        crate::debuglog::line(format!("dock bekçisi: {text}"));
    }
}

/// Bekçi süreç kipi: ana süreci izler, çökme ya da donmada çubuğu geri getirir; ana süreç bitince çıkar.
pub fn run(pid: u32) {
    use windows::Win32::Foundation::{CloseHandle, WAIT_TIMEOUT};
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};

    let started = std::time::Instant::now();
    let mut hang = Hang::default();
    let process = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) };
    // Ana süreç çubuğu ancak bu satırdan sonra gizler. Boru kapanmışsa hata önemsizdir.
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{READY}").and_then(|()| out.flush());
    if let Ok(process) = process {
        while unsafe { WaitForSingleObject(process, 1000) } == WAIT_TIMEOUT {
            // Yalnız çubuk bizce gizliyken (işaret duruyor) donma aranır.
            if !explorer::may_stay_hidden() {
                hang = Hang::default();
                continue;
            }
            if hang.observe(probe(pid), started.elapsed().as_millis() as u64) && !explorer::shutting_down() {
                let done = explorer::restore_from_outside(Who::Watchdog(pid), Duration::from_secs(20));
                log(if done { "donma, çubuk geri getirildi" } else { "donma, çubuk henüz gelmedi" });
                if !done {
                    hang = Hang::default();
                }
            }
        }
        unsafe {
            let _ = CloseHandle(process);
        }
    }
    // Süreç açılamadıysa (zaten bitmiş) da işarete bakılır.
    let left = super::marker::read().is_some();
    if should_restore(left, explorer::shutting_down()) {
        let done = explorer::restore(Who::Watchdog(pid), Duration::from_secs(30 * 60));
        log(if done { "uygulama kapandı, çubuk geri getirildi" } else { "uygulama kapandı, çubuk geri getirilemedi" });
    }
}

/// Ana sürecin dock penceresi yanıt veriyor mu. Pencere başlığı başka süreçte mesajsız okunur (`GetWindowTextW`
/// donmuş pencereyi beklemez); yokluk yoklama dışıdır. `WM_NULL` yalnız zaman aşımıyla gönderilir.
fn probe(pid: u32) -> Option<bool> {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextW, GetWindowThreadProcessId, SMTO_ABORTIFHUNG, SMTO_BLOCK, SendMessageTimeoutW, WM_NULL,
    };
    use windows::core::BOOL;

    struct Find {
        pid: u32,
        found: Option<HWND>,
    }
    unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> BOOL {
        let find = unsafe { &mut *(data.0 as *mut Find) };
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
        if pid == find.pid {
            let mut buf = [0u16; 32];
            let len = unsafe { GetWindowTextW(hwnd, &mut buf) }.max(0) as usize;
            if String::from_utf16_lossy(&buf[..len]) == "Zodyvel Dock" {
                find.found = Some(hwnd);
                return false.into();
            }
        }
        true.into()
    }
    let mut find = Find { pid, found: None };
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&raw mut find as isize));
    }
    let hwnd = find.found?;
    let sent = unsafe { SendMessageTimeoutW(hwnd, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG | SMTO_BLOCK, 1000, None) };
    Some(sent.0 != 0)
}

static CHILD: Mutex<Option<Child>> = Mutex::new(None);

/// Çalışan bir bekçi olmasını sağlar: varsa dokunmaz, yoksa ya da ölmüşse başlatır ve hazır olmasını bekler.
/// `Err` iken çubuk gizlenmemelidir.
pub fn ensure() -> Result<(), String> {
    let mut slot = CHILD.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(child) = slot.as_mut()
        && matches!(child.try_wait(), Ok(None))
    {
        return Ok(());
    }
    *slot = None;
    *slot = Some(start(std::process::id())?);
    Ok(())
}

/// Bekçiyi kapatır. Yalnız çubuk geri geldikten sonra çağrılır.
pub fn stop() {
    let child = CHILD.lock().unwrap_or_else(|p| p.into_inner()).take();
    if let Some(mut child) = child {
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// Çalışan bekçinin süreç kimliği (testler için).
#[cfg(test)]
pub fn child_pid() -> Option<u32> {
    CHILD.lock().unwrap().as_ref().map(Child::id)
}

#[cfg(not(test))]
fn commands(pid: u32) -> Vec<Command> {
    let Ok(own) = std::env::current_exe() else { return Vec::new() };
    let copy = std::env::var_os("LOCALAPPDATA")
        .map(|dir| PathBuf::from(dir).join("Zodyvel").join("bekci"))
        .and_then(|dir| match own_copy(&own, &dir) {
            Ok(path) => Some(path),
            Err(error) => {
                log(&format!("kopya hazırlanamadı ({:?})", error.kind()));
                None
            }
        });
    // Kopya çalışmazsa (ör. güvenlik yazılımı engelledi) uygulamanın kendi exe'si: yine çökme ve donmayı yakalar.
    copy.into_iter()
        .chain([own])
        .map(|exe| {
            let mut command = Command::new(exe);
            command.arg(ARG).arg(pid.to_string());
            command
        })
        .collect()
}
#[cfg(test)]
use super::bar_test::commands;

/// Bekçinin ayrı adlı kopyası. İçerik aynıysa yazılmaz. Eski kopya çalışıyorsa üzerine yazılamaz ama adı değiştirilebilir.
fn own_copy(own: &Path, dir: &Path) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    // Önceki değişimlerden kalanlar (hâlâ çalışan silinmez, sonraya kalır).
    for entry in std::fs::read_dir(dir)?.flatten() {
        if entry.file_name().to_string_lossy().ends_with(".eski") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    let target = dir.join(EXE);
    let bytes = std::fs::read(own)?;
    let same = std::fs::metadata(&target).is_ok_and(|m| m.len() == bytes.len() as u64)
        && std::fs::read(&target).is_ok_and(|old| old == bytes);
    if !same {
        let fresh = dir.join(format!("{EXE}.{}.yeni", std::process::id()));
        std::fs::write(&fresh, &bytes)?;
        if std::fs::rename(&fresh, &target).is_err() {
            let moved = std::fs::rename(&target, dir.join(format!("{EXE}.{}.eski", std::process::id())))
                .and_then(|()| std::fs::rename(&fresh, &target));
            if let Err(error) = moved {
                let _ = std::fs::remove_file(&fresh);
                return Err(error);
            }
        }
    }
    Ok(target)
}

/// Bekçiyi başlatır ve hazır bildirimini bekler. Ana süreç bir Job Object içindeyse (ör. `tauri dev`) onunla birlikte
/// ölmesin diye önce işten ayrılarak denenir; iş izin vermiyorsa normal başlatılır.
fn start(pid: u32) -> Result<Child, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
    for mut command in commands(pid) {
        // Çalışma klasörü geçici klasör: bekçi, uygulamanın klasörünü kilitlemesin.
        command.current_dir(std::env::temp_dir()).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        let spawned = command
            .creation_flags(CREATE_NO_WINDOW | CREATE_BREAKAWAY_FROM_JOB)
            .spawn()
            .or_else(|_| command.creation_flags(CREATE_NO_WINDOW).spawn());
        let Ok(mut child) = spawned else { continue };
        if wait_ready(&mut child) {
            return Ok(child);
        }
        let _ = child.kill();
        let _ = child.wait();
    }
    Err("Görev çubuğu bekçisi başlatılamadı; güvenlik için Windows görev çubuğu gizlenmedi.".into())
}

fn wait_ready(child: &mut Child) -> bool {
    let Some(out) = child.stdout.take() else { return false };
    let (tell, wait) = std::sync::mpsc::channel();
    // Süreç ölürse ya da öldürülürse boru kapanır ve bu iş parçacığı biter.
    let reader = std::thread::Builder::new().name("zodyvel-bekci-hazir".into()).spawn(move || {
        let ready = BufReader::new(out).lines().map_while(Result::ok).any(|line| line.trim_end().ends_with(READY));
        let _ = tell.send(ready);
    });
    reader.is_ok() && wait.recv_timeout(READY_WAIT).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn watchdog_argument() {
        assert_eq!(parse_args(args(&["Zodyvel.exe", "--watchdog", "1234"])), Some(1234));
        assert_eq!(parse_args(args(&["Zodyvel.exe"])), None);
        assert_eq!(parse_args(args(&["Zodyvel.exe", "--watchdog"])), None);
        assert_eq!(parse_args(args(&["Zodyvel.exe", "--watchdog", "0"])), None);
        assert_eq!(parse_args(args(&["Zodyvel.exe", "--watchdog", "-5"])), None);
        assert_eq!(parse_args(args(&["Zodyvel.exe", "--watchdog", "12a"])), None);
        assert_eq!(parse_args(args(&["Zodyvel.exe", "--watchdog", "12", "fazla"])), None);
        // Argüman ilk sırada değilse normal açılış (ör. güncelleyicinin verdiği argümanlar).
        assert_eq!(parse_args(args(&["Zodyvel.exe", "x", "--watchdog", "12"])), None);
    }

    #[test]
    fn restore_argument() {
        assert!(is_restore(args(&["Zodyvel.exe", "--taskbar-restore"])));
        assert!(!is_restore(args(&["Zodyvel.exe"])));
        assert!(!is_restore(args(&["Zodyvel.exe", "--taskbar-restore", "x"])));
        assert!(!is_restore(args(&["Zodyvel.exe", "x", "--taskbar-restore"])));
    }

    #[test]
    fn hang_needs_time_and_probes() {
        let mut h = Hang::default();
        // Yanıt veren dock: hiçbir zaman.
        for t in 0..30 {
            assert!(!h.observe(Some(true), t * 1000));
        }
        // HANG_MS yanıtsız + en az HANG_PROBES deneme: bir kez ateşler.
        let mut fired = 0;
        for t in 0..=20u64 {
            if h.observe(Some(false), 100_000 + t * 1000) {
                fired += 1;
                assert_eq!(t * 1000, HANG_MS);
            }
        }
        assert_eq!(fired, 1);
        // Uykudan dönüş: tek uzun aralık donma değil.
        let mut s = Hang::default();
        assert!(!s.observe(Some(true), 0));
        assert!(!s.observe(Some(false), 0));
        assert!(!s.observe(Some(false), 1_000));
        assert!(!s.observe(Some(false), 60_000));
        assert!(!s.observe(Some(false), 61_000));
        assert!(!s.observe(Some(true), 62_000));
        // Arada bir yanıt saati sıfırlar.
        let mut r = Hang::default();
        assert!(!r.observe(Some(true), 0));
        for t in 0..4u64 {
            assert!(!r.observe(Some(false), t * 1000));
        }
        assert!(!r.observe(Some(true), 4_000));
        for t in 5..9u64 {
            assert!(!r.observe(Some(false), t * 1000));
        }
        // Pencere yok (dock kapandı) donma sayılmaz.
        let mut n = Hang::default();
        for t in 0..30u64 {
            assert!(!n.observe(None, t * 1000));
        }
    }

    #[test]
    fn slow_start_is_not_a_hang() {
        let mut h = Hang::default();
        let limit = START_MS / 1000;
        assert!((0..limit).all(|t| !h.observe(Some(false), t * 1000)));
        // Pay dolunca gerçek donmadır.
        assert!(h.observe(Some(false), START_MS));
        // İlk yanıttan sonra normal süre geçerlidir; pencere yeniden kurulursa pay da baştan başlar.
        let mut h = Hang::default();
        assert!(!h.observe(Some(true), 0));
        assert!((1..=5u64).any(|t| h.observe(Some(false), t * 1000)));
        let mut h = Hang::default();
        assert!(!h.observe(Some(true), 0));
        assert!(!h.observe(None, 1000));
        assert!((2..=10u64).all(|t| !h.observe(Some(false), t * 1000)));
    }

    #[test]
    fn hang_fires_again_after_recovery() {
        let mut h = Hang::default();
        assert!(!h.observe(Some(true), 0));
        let fired: Vec<bool> = (0..=4u64).map(|t| h.observe(Some(false), t * 1000)).collect();
        assert!(fired[4]);
        // Ateşledikten sonra donma sürerse tekrar etmez; dock kendine gelip yeniden donarsa yeniden ateşler.
        assert!(!h.observe(Some(false), 30_000));
        assert!(!h.observe(Some(true), 31_000));
        let again = (0..=10u64).any(|t| h.observe(Some(false), 40_000 + t * 1000));
        assert!(again);
    }

    /// Kopya hazırlanır, aynıysa yeniden yazılmaz, çalışan eski kopya değiştirilebilir.
    #[test]
    fn separate_copy_even_while_old_one_runs() {
        let dir = std::env::temp_dir().join(format!("zodyvel-bekci-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ping = crate::win::system32("ping.exe");
        let copy = own_copy(ping.as_ref(), &dir.join("b")).unwrap();
        assert_eq!(copy.file_name().unwrap(), EXE);
        assert_ne!(EXE.to_lowercase(), "zodyvel.exe");
        let mut running = Command::new(&copy).args(["-n", "30", "127.0.0.1"]).stdout(Stdio::null()).spawn().unwrap();
        let fresh = dir.join("yeni.exe");
        std::fs::write(&fresh, b"yeni surum").unwrap();
        assert_eq!(own_copy(&fresh, &dir.join("b")).unwrap(), copy);
        assert_eq!(std::fs::read(&copy).unwrap(), b"yeni surum");
        assert!(running.try_wait().unwrap().is_none());
        running.kill().unwrap();
        running.wait().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn restore_decision() {
        assert!(should_restore(true, false));
        // Windows kapanırken dokunulmaz: işaret kalır, sonraki açılış geri getirir.
        assert!(!should_restore(true, true));
        assert!(!should_restore(false, false));
        assert!(!should_restore(false, true));
    }
}
