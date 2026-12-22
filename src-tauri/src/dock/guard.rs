//! Dock canlılık bekçisi (D6, süreç içi). Yalnız Windows görev çubuğu bizce gizliyken çalışan tek iş parçacığı;
//! dock kapalıyken ya da önizleme kipinde yoktur.
//!
//! İki saniyede bir ana dock sayfasına küçük bir yoklama gönderir (`window.__dockPing(n)`, sayfa `dock_pong` ile
//! yanıtlar). Yanıt ana iş parçacığından ve WebView'den geçtiği için ikisinin de canlı olduğunu kanıtlar. Yoklama
//! arka arkaya `MISSES` kez yanıtsız kalırsa (sayfa dondu, WebView çöktü, ana iş parçacığı kilitlendi) ya da sayfa
//! hiç yüklenmezse dock kapatılır ve Windows görev çubuğu hemen geri gelir. Takılma çoğu zaman geçicidir (ör. bellek
//! azaldı), bu yüzden dock bir süre sonra kendiliğinden yeniden açılır: `retry_wait`, `WINDOW` içinde en çok üç kez.
//! Her kurtarma, sebebiyle birlikte içeriksiz tek satır olarak `dock-kurtarma.log` dosyasına yazılır.
//!
//! Ayrıca çubuğu başka biri geri getirdiyse (işaret silindi ya da `StopSignal` verildi: bekçi süreç donmayı yakalayıp çubuğu geri getirdi ya da
//! kullanıcı `Zodyvel.exe --taskbar-restore` çalıştırdı) aynı yol izlenir: dock kapanır, çubuk görünür kalır. Elle
//! kurtarmadan sonra dock yeniden denenmez.
//!
//! Bekçi süreç (`watchdog.rs`) ölmüşse aynı adımda yeniden başlatılır; başlatılamıyorsa çubuk korumasız gizli
//! bırakılmaz, geri getirilir.
//!
//! Çubuğu geri getiren adım (`explorer::emergency_restore`) uygulamanın hiçbir kilidine ve ana iş parçacığına bağlı değildir;
//! dock pencerelerinin kapatılması ondan sonra, ayrı bir iş parçacığında yapılır.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};

use super::{LABEL, explorer, watchdog};

/// Yoklama aralığı.
const EVERY: Duration = Duration::from_secs(2);
/// Bu kadar yoklama yanıtsız kalırsa dock donmuş sayılır (~6 sn).
pub const MISSES: u64 = 3;
/// Sayfa bu kadar yoklamada hiç yanıt vermediyse (~20 sn) yüklenemedi sayılır.
pub const NEVER: u64 = 10;
/// İki adım arası bundan uzunsa bilgisayar uyumuştur: bekleyen yoklama sayılmaz.
const SLEPT: Duration = Duration::from_secs(8);
/// Bekçi süreç arka arkaya bu kadar kez başlatılamazsa çubuk geri getirilir.
const WATCHDOG_TRIES: u32 = 3;

static SENT: AtomicU64 = AtomicU64::new(0);
static PONG: AtomicU64 = AtomicU64::new(0);
/// Ana iş parçacığının ulaştığı son yoklama: takılan sayfa mı, ana iş parçacığı mı (yalnız kayıt için).
static MAIN: AtomicU64 = AtomicU64::new(0);
/// Yakın zamandaki kurtarmalar.
static RECENT: Mutex<Vec<Instant>> = Mutex::new(Vec::new());
/// Yeniden denemeler bu süre içinde sayılır.
const WINDOW: Duration = Duration::from_secs(30 * 60);
/// Kayıtta kalan en çok satır.
const KEEP_ROWS: usize = 50;
static RESCUED: AtomicBool = AtomicBool::new(false);
static GUARD: Mutex<Option<(Sender<()>, JoinHandle<()>)>> = Mutex::new(None);

/// Kurtarma gerekli mi (saf, testli). `sent`: gönderilen son yoklama, `pong`: yanıtlanan en büyük yoklama
/// (0: henüz hiç yanıt yok).
pub fn stalled(sent: u64, pong: u64) -> bool {
    if pong == 0 {
        return sent >= NEVER;
    }
    sent.saturating_sub(pong) >= MISSES
}

/// Dock neden kapatıldı.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// Sayfa yanıt verirken sustu.
    Silent,
    /// Sayfa hiç yanıt vermedi.
    NeverLoaded,
    /// Bekçi süreç dock penceresini donmuş buldu.
    Hung,
    /// Çubuk elle geri getirildi.
    Manual,
    /// Bekçi süreç başlatılamıyor.
    Unguarded,
}

impl Cause {
    /// Geçici olabilecek sebepler. Elle kurtarma kullanıcının isteğidir; bekçisiz dock da açılmaz.
    pub fn transient(self) -> bool {
        matches!(self, Cause::Silent | Cause::NeverLoaded | Cause::Hung)
    }

    fn code(self) -> &'static str {
        match self {
            Cause::Silent => "sayfa-sustu",
            Cause::NeverLoaded => "sayfa-yuklenmedi",
            Cause::Hung => "pencere-dondu",
            Cause::Manual => "elle",
            Cause::Unguarded => "bekci-yok",
        }
    }
}

/// Yeniden açmadan önceki bekleme (saf, testli). `earlier`: `WINDOW` içindeki önceki kurtarma sayısı.
pub fn retry_wait(cause: Cause, earlier: usize) -> Option<Duration> {
    let waits = [15, 60, 300];
    waits.get(earlier).filter(|_| cause.transient()).map(|&s| Duration::from_secs(s))
}

/// Bu kurtarmayı sayar ve beklenecek süreyi verir.
fn plan_retry(cause: Cause) -> Option<Duration> {
    let mut recent = RECENT.lock().unwrap_or_else(|p| p.into_inner());
    recent.retain(|at| at.elapsed() < WINDOW);
    let wait = retry_wait(cause, recent.len());
    recent.push(Instant::now());
    wait
}

/// Kaydın yeni hâli: son `KEEP_ROWS` satır (saf, testli).
fn with_row(old: &str, row: &str) -> String {
    let rows: Vec<&str> = old.lines().chain([row]).collect();
    rows[rows.len().saturating_sub(KEEP_ROWS)..].join("\n") + "\n"
}

/// Kurtarmanın sebebi, ayrıntılı kayıt kapalıyken de yazılır: yalnız zaman, sebep kodu, sayaçlar ve sistem belleği.
fn record(cause: Cause, retry: Option<Duration>, (sent, pong, main): (u64, u64, u64)) {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut memory = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    let _ = unsafe { GlobalMemoryStatusEx(&mut memory) };
    let row = format!(
        "{} sebep={} yoklama={sent} yanit={pong} ana={main} bellek=%{} bos_sanal_mb={} yeniden_sn={}",
        crate::agents::now_ms(),
        cause.code(),
        memory.dwMemoryLoad,
        memory.ullAvailPageFile / 1_048_576,
        retry.map_or(0, |d| d.as_secs()),
    );
    let path = crate::debuglog::dir().join("dock-kurtarma.log");
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    let _ = std::fs::write(&path, with_row(&old, &row));
}

/// Dock sayfasının yanıtı.
#[tauri::command]
pub fn dock_pong(n: u64) {
    PONG.fetch_max(n, Ordering::SeqCst);
}

pub fn start(app: &AppHandle) {
    let mut slot = GUARD.lock().unwrap_or_else(|p| p.into_inner());
    if slot.is_some() {
        return;
    }
    SENT.store(0, Ordering::SeqCst);
    PONG.store(0, Ordering::SeqCst);
    MAIN.store(0, Ordering::SeqCst);
    RESCUED.store(false, Ordering::SeqCst);
    let (stop, wait) = mpsc::channel::<()>();
    let app = app.clone();
    let spawned = std::thread::Builder::new().name("zodyvel-dock-guard".into()).spawn(move || {
        let mut last = Instant::now();
        let mut unguarded = 0;
        while let Err(RecvTimeoutError::Timeout) = wait.recv_timeout(EVERY) {
            if last.elapsed() > SLEPT {
                SENT.store(PONG.load(Ordering::SeqCst), Ordering::SeqCst);
            }
            last = Instant::now();
            tick(&app, &mut unguarded);
        }
    });
    if let Ok(join) = spawned {
        *slot = Some((stop, join));
    }
}

/// Bekçiyi durdurur. Bekçi iş parçacığının kendisinden çağrılmamalı (onu bekler); kurtarma bu yüzden ayrı iş
/// parçacığında yürür.
pub fn stop() {
    let taken = GUARD.lock().unwrap_or_else(|p| p.into_inner()).take();
    if let Some((stop, join)) = taken {
        let _ = stop.send(());
        let _ = join.join();
    }
}

fn tick(app: &AppHandle, unguarded: &mut u32) {
    if RESCUED.load(Ordering::SeqCst) || !explorer::keeping_hidden() {
        return;
    }
    if !explorer::may_stay_hidden() {
        if explorer::released_by_hang() {
            rescue(app, Cause::Hung, "Dock dondu");
        } else {
            rescue(app, Cause::Manual, "Görev çubuğu elle geri getirildi");
        }
        return;
    }
    match watchdog::ensure() {
        Ok(()) => *unguarded = 0,
        Err(error) => {
            *unguarded += 1;
            if *unguarded >= WATCHDOG_TRIES {
                rescue(app, Cause::Unguarded, &error);
                return;
            }
        }
    }
    let Some(window) = app.get_webview_window(LABEL) else {
        // Pencere yeniden kuruluyor: sayaç baştan.
        SENT.store(0, Ordering::SeqCst);
        PONG.store(0, Ordering::SeqCst);
        MAIN.store(0, Ordering::SeqCst);
        return;
    };
    let (sent, pong) = (SENT.load(Ordering::SeqCst), PONG.load(Ordering::SeqCst));
    if stalled(sent, pong) {
        if pong == 0 {
            rescue(app, Cause::NeverLoaded, "Dock yüklenemedi");
        } else {
            rescue(app, Cause::Silent, "Dock yanıt vermedi");
        }
        return;
    }
    let n = sent + 1;
    SENT.store(n, Ordering::SeqCst);
    // Ana iş parçacığına sıraya konur, beklenmez.
    let _ = app.run_on_main_thread(move || {
        MAIN.fetch_max(n, Ordering::SeqCst);
    });
    let _ = window.eval(format!("window.__dockPing&&window.__dockPing({n})"));
}

/// Çubuğu hemen geri getirir, dock'u ayrı iş parçacığında kapatır (bir kez).
fn rescue(app: &AppHandle, cause: Cause, why: &str) {
    if RESCUED.swap(true, Ordering::SeqCst) {
        return;
    }
    let counts = (SENT.load(Ordering::SeqCst), PONG.load(Ordering::SeqCst), MAIN.load(Ordering::SeqCst));
    explorer::emergency_restore();
    crate::debuglog::line(format!("dock kurtarma: {why}"));
    let retry = plan_retry(cause);
    let next = match retry {
        Some(wait) => format!("Dock {} sn sonra yeniden açılacak.", wait.as_secs()),
        None => "Dock bu oturumda kapatıldı.".into(),
    };
    let why = format!("{}. Windows görev çubuğu geri getirildi. {next}", why.trim_end_matches('.'));
    let app = app.clone();
    let _ = std::thread::Builder::new().name("zodyvel-dock-rescue".into()).spawn(move || {
        record(cause, retry, counts);
        super::rescued(&app, why, retry);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stall_rules() {
        // Yanıt veren sayfa.
        assert!(!stalled(1, 1));
        assert!(!stalled(100, 99));
        assert!(!stalled(100, 100 - MISSES + 1));
        assert!(stalled(100, 100 - MISSES));
        // Hiç yanıt yok: yükleme payı.
        assert!(!stalled(0, 0));
        assert!(!stalled(NEVER - 1, 0));
        assert!(stalled(NEVER, 0));
        // Geç gelen eski yanıt (pong > sent olamaz ama olursa) kurtarma tetiklemez.
        assert!(!stalled(3, 5));
    }

    #[test]
    fn transient_stall_reopens_a_few_times() {
        for cause in [Cause::Silent, Cause::NeverLoaded, Cause::Hung] {
            let waits: Vec<_> = (0..5).map(|n| retry_wait(cause, n).map(|d| d.as_secs())).collect();
            assert_eq!(waits, [Some(15), Some(60), Some(300), None, None], "{cause:?}");
        }
        assert_eq!(retry_wait(Cause::Manual, 0), None);
        assert_eq!(retry_wait(Cause::Unguarded, 0), None);
    }

    #[test]
    fn record_stays_small() {
        let mut text = String::new();
        for n in 0..KEEP_ROWS + 10 {
            text = with_row(&text, &format!("satir {n}"));
        }
        assert_eq!(text.lines().count(), KEEP_ROWS);
        assert_eq!(text.lines().last(), Some(format!("satir {}", KEEP_ROWS + 9).as_str()));
    }
}
