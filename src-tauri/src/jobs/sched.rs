//! Zamanlayıcı ve limit koruması (plan v2 J7, §3.6).
//!
//! - **Tek uyuyan iş parçacığı**, yalnız Zodyvel açıkken ve yalnız yapacak bir şey varken (zamanlı kayıtlı iş ya da
//!   limit bekleyen iş). Bir sonraki ana kadar uyur; saat değişir ya da bilgisayar uyursa en geç 10 dk'da bir
//!   yeniden hesaplar. Yapacak bir şey kalmayınca biter. Windows Görev Zamanlayıcı yok.
//! - Kaçırılan zamanlı iş açılışta **bir kez** (yalnız en son kaçırılan an) başlar.
//! - Limit koruması: Z7 hesap kartları (`statusline::plan_accounts`). 5 saatlik kullanım %80 ya da haftalık %90
//!   üstündeyse korumalı iş başlamaz, pencere yenilenince başlar. Veri yoksa (özellik kapalı) koruma da yok.
//! - İki hesap varsa iş başına hesap; otomatikte daha boş olan.

use crate::lang::{key, tr};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use tauri::AppHandle;

use super::small::When;
use crate::agents::statusline::Account;

/// 5 saatlik pencerede bu yüzde ve üstü: korumalı iş beklesin.
pub const FIVE_HOUR_MAX: f64 = 80.0;
/// Haftalık pencerede bu yüzde ve üstü: korumalı iş beklesin.
pub const WEEK_MAX: f64 = 90.0;
/// En uzun uyku (saat değişimi, bilgisayar uykusu).
const MAX_SLEEP_MS: u64 = 10 * 60 * 1000;
/// Açılıştan sonra ilk bakış (açılışı yavaşlatmasın).
const BOOT_DELAY_MS: u64 = 30 * 1000;
/// Yenilenmeden sonra küçük pay (köprünün yeni pencereyi görmesi için).
const RESET_GRACE_MS: u64 = 60 * 1000;
const MIN: i64 = 60_000;
const DAY: i64 = 24 * 60 * MIN;

// ---- Saat ----

/// Şimdiki an ve yerel saat farkı (yerel takvim ms − UTC ms).
pub struct Clock {
    pub now: u64,
    offset: i64,
}

impl Clock {
    pub fn system() -> Self {
        let now = super::now_ms();
        let (y, mo, d, h, mi, s, ms) = crate::win::local_time();
        let local = crate::today::local_ms(y, mo, d, h, mi, s, ms);
        // Dakikaya yuvarlanır: iki okuma arasındaki birkaç ms fark etmesin.
        let offset = ((local - now as i64) as f64 / MIN as f64).round() as i64 * MIN;
        Self { now, offset }
    }

    #[cfg(test)]
    fn at(now: u64, offset: i64) -> Self {
        Self { now, offset }
    }

    fn local(&self, utc: u64) -> i64 {
        utc as i64 + self.offset
    }

    fn utc(&self, local: i64) -> u64 {
        (local - self.offset).max(0) as u64
    }

    /// Bugünün yerel gün numarası (1970'ten beri).
    pub fn day(&self) -> i64 {
        self.local(self.now).div_euclid(DAY)
    }

    /// Bir sonraki yerel gün yarısı (UTC ms).
    pub fn next_midnight(&self) -> u64 {
        self.utc((self.day() + 1) * DAY)
    }

    /// `w`'nin şimdiye kadarki en son anı (UTC ms), son 8 gün içinde.
    fn prev(&self, w: When) -> Option<u64> {
        let now = self.local(self.now);
        let today = now.div_euclid(DAY);
        (0..8).map(|back| today - back).find_map(|day| {
            let at = slot(w, day)?;
            (at <= now).then(|| self.utc(at))
        })
    }

    /// `w`'nin şimdiden sonraki ilk anı (UTC ms).
    pub fn next(&self, w: When) -> u64 {
        let now = self.local(self.now);
        let today = now.div_euclid(DAY);
        (0..8).find_map(|ahead| slot(w, today + ahead).filter(|&at| at > now)).map_or(self.now + 7 * DAY as u64, |at| self.utc(at))
    }

    /// Kayıt en son `since` anında başlatıldıysa (ya da o an kaydedildiyse) şimdi başlamalı mı.
    pub fn is_due(&self, w: When, since: u64) -> bool {
        self.prev(w).is_some_and(|at| at > since)
    }

    /// "14:30" ya da gün farklıysa "Sal 09:00" (şerit alt yazısı).
    pub fn label(&self, utc: u64) -> String {
        const DAYS: [&str; 7] = [key("Pzt"), key("Sal"), key("Çar"), key("Per"), key("Cum"), key("Cmt"), key("Paz")];
        let at = self.local(utc);
        let mins = at.rem_euclid(DAY) / MIN;
        let hm = format!("{:02}:{:02}", mins / 60, mins % 60);
        if at.div_euclid(DAY) == self.local(self.now).div_euclid(DAY) { hm } else { format!("{} {hm}", tr(DAYS[weekday(at.div_euclid(DAY))])) }
    }
}

/// 0 Pazartesi … 6 Pazar (1970-01-01 Perşembe).
fn weekday(day: i64) -> usize {
    (day + 3).rem_euclid(7) as usize
}

/// O gün `w` varsa yerel anı.
fn slot(w: When, day: i64) -> Option<i64> {
    (w.days & (1 << weekday(day)) != 0).then(|| day * DAY + (i64::from(w.hour) * 60 + i64::from(w.minute)) * MIN)
}

// ---- Limit ----

fn live(w: Option<&crate::agents::statusline::Window>, now: u64) -> Option<(f64, u64)> {
    w.filter(|w| w.resets_at > now).map(|w| (w.pct, w.resets_at))
}

/// Hesap eşik üstündeyse bekleme sonu (ms); değilse ya da veri yoksa `None`.
pub fn wait_for(a: &Account, now: u64) -> Option<u64> {
    let five = live(a.five_hour.as_ref(), now).filter(|(p, _)| *p >= FIVE_HOUR_MAX).map(|(_, r)| r);
    let week = live(a.seven_day.as_ref(), now).filter(|(p, _)| *p >= WEEK_MAX).map(|(_, r)| r);
    five.max(week)
}

/// İşin çalışacağı hesap. `want` 1/2: o hesap (kullanılabilirse); 0: bekletmeyen, sonra 5 saatlikte daha boş olan.
/// İkinci hesap yalnız ayar klasörü biliniyorsa kullanılabilir. Kart yoksa `None` (varsayılan hesap, koruma yok).
pub fn pick(accounts: &[Account], want: u8, now: u64) -> Option<&Account> {
    let usable: Vec<&Account> = accounts.iter().filter(|a| a.slot == 1 || !a.dir.trim().is_empty()).collect();
    if let Some(a) = usable.iter().find(|a| want != 0 && a.slot == want) {
        return Some(a);
    }
    let load = |a: &Account| live(a.five_hour.as_ref(), now).map_or(0, |(p, _)| (p * 10.0) as u32);
    usable.into_iter().min_by_key(|a| (wait_for(a, now).is_some(), load(a), a.slot))
}

// ---- İş parçacığı ----

struct Run {
    alive: bool,
    kicks: u64,
}

static RUN: Mutex<Run> = Mutex::new(Run { alive: false, kicks: 0 });
static WAKE: Condvar = Condvar::new();

fn run_lock() -> std::sync::MutexGuard<'static, Run> {
    RUN.lock().unwrap_or_else(|p| p.into_inner())
}

/// Açılışta: Zody'nin işleri kapalıysa ya da Defter klasörü yoksa (hiç iş verilmemiş) ve nöbet kapalıysa
/// hiçbir şey başlamaz.
pub fn boot(app: &AppHandle) {
    super::nobet::mark_boot(super::now_ms());
    if !super::enabled(app) || !(crate::debuglog::dir().join("defter").is_dir() || super::nobet::wanted(app)) {
        return;
    }
    start(app, BOOT_DELAY_MS);
}

/// Bir şey değişti (kayıt yazıldı, iş limit beklemeye girdi, işler açıldı/kapandı): uyanık değilse başlat,
/// uyuyorsa uyandır. İşler kapalıyken yeni iş parçacığı açılmaz; uyanan iş parçacığı `tick`'te çıkar.
pub fn kick(app: &AppHandle) {
    let mut r = run_lock();
    r.kicks += 1;
    if r.alive {
        WAKE.notify_all();
    } else if super::enabled(app) {
        drop(r);
        start(app, 0);
    }
}

fn start(app: &AppHandle, delay: u64) {
    {
        let mut r = run_lock();
        if r.alive {
            return;
        }
        r.alive = true;
    }
    let app = app.clone();
    let spawned = std::thread::Builder::new().name("zodyvel-zamanlayici".into()).spawn(move || {
        let mut sleep = delay;
        loop {
            let r = run_lock();
            let seen = r.kicks;
            if sleep > 0 {
                let _ = WAKE.wait_timeout_while(r, Duration::from_millis(sleep), |r| r.kicks == seen);
            } else {
                drop(r);
            }
            let seen = run_lock().kicks;
            let next = tick(&app);
            let mut r = run_lock();
            match next {
                Some(at) => sleep = at.saturating_sub(super::now_ms()).clamp(1000, MAX_SLEEP_MS),
                None if r.kicks == seen => {
                    r.alive = false;
                    return;
                }
                None => sleep = 0,
            }
        }
    });
    if spawned.is_err() {
        run_lock().alive = false;
    }
}

/// Bir uyanış: süresi dolan bekleyişleri sıraya alır, zamanı gelen kayıtları başlatır; bir sonraki anı verir.
fn tick(app: &AppHandle) -> Option<u64> {
    // Denetim O1: işler kapalıyken hiçbir şey başlamaz ve iş parçacığı biter. Kaçırılan zamanlı iş, işler
    // yeniden açılınca bir kez başlar (açılıştaki kuralla aynı).
    if !super::enabled(app) {
        return None;
    }
    let clock = Clock::system();
    let waiting = super::release_waiting(app, clock.now);
    let (due, next_saved) = super::small::take_due(app, &clock);
    for s in due {
        super::start_saved(app, &s);
    }
    let watch = super::nobet::tick(app, &clock);
    [waiting.map(|w| w + RESET_GRACE_MS), next_saved, watch].into_iter().flatten().min()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::statusline::Window;

    const H: u64 = 3_600_000;
    // 2026-12-07 Pazartesi 00:00 UTC.
    const MON: u64 = 1_796_601_600_000;

    fn w(days: u8, hour: u8, minute: u8) -> When {
        When { days, hour, minute }
    }

    #[test]
    fn monday_is_monday() {
        assert_eq!(weekday((MON / DAY as u64) as i64), 0);
    }

    #[test]
    fn due_and_next_in_local_time() {
        // Türkiye: UTC+3. Pazartesi 09:00 yerel = 06:00 UTC.
        let tr = 3 * H as i64;
        let c = Clock::at(MON + 6 * H + 60_000, tr);
        assert_eq!(c.prev(w(1, 9, 0)), Some(MON + 6 * H));
        assert!(c.is_due(w(1, 9, 0), MON));
        assert!(!c.is_due(w(1, 9, 0), MON + 6 * H), "aynı an bir kez");
        assert_eq!(c.next(w(1, 9, 0)), MON + 6 * H + 7 * 24 * H);
        // Henüz 08:59: geçen haftanınki kaçırılmış sayılır ama kayıt ondan sonra yapıldıysa başlamaz.
        let early = Clock::at(MON + 5 * H + 59 * 60_000, tr);
        assert!(!early.is_due(w(1, 9, 0), MON - 24 * H));
        assert!(early.is_due(w(1, 9, 0), MON - 8 * 24 * H), "kaçırılan bir kez");
        assert_eq!(early.next(w(1, 9, 0)), MON + 6 * H);
        // Cuma 18:00 (bit 4).
        assert_eq!(c.next(w(1 << 4, 18, 0)), MON + 4 * 24 * H + 15 * H);
        assert_eq!(c.label(MON + 6 * H + 3_600_000), "10:00");
        assert_eq!(c.label(MON + 30 * H), "Sal 09:00");
        // Yerel gün yarısı: Salı 00:00 yerel = Pazartesi 21:00 UTC.
        assert_eq!(c.next_midnight(), MON + 21 * H);
        assert_eq!(c.day(), (MON / DAY as u64) as i64);
    }

    fn acc(slot: u8, dir: &str, five: Option<(f64, u64)>, week: Option<(f64, u64)>) -> Account {
        Account {
            slot,
            label: String::new(),
            dir: dir.into(),
            entry: String::new(),
            five_hour: five.map(|(pct, resets_at)| Window { pct, resets_at }),
            seven_day: week.map(|(pct, resets_at)| Window { pct, resets_at }),
            at: 1,
        }
    }

    #[test]
    fn guard_waits_over_threshold_and_ignores_stale() {
        let now = MON;
        assert_eq!(wait_for(&acc(1, "", Some((85.0, now + H)), None), now), Some(now + H));
        assert_eq!(wait_for(&acc(1, "", Some((79.0, now + H)), None), now), None);
        assert_eq!(wait_for(&acc(1, "", Some((99.0, now - 1)), None), now), None, "yenilenmiş pencere");
        assert_eq!(wait_for(&acc(1, "", Some((85.0, now + H)), Some((95.0, now + 40 * H))), now), Some(now + 40 * H));
        assert_eq!(wait_for(&acc(1, "", None, None), now), None);
    }

    #[test]
    fn pick_prefers_free_then_emptier() {
        let now = MON;
        let busy = acc(1, "C:/a", Some((90.0, now + H)), None);
        let free = acc(2, "D:/b", Some((30.0, now + H)), None);
        let list = [busy.clone(), free.clone()];
        assert_eq!(pick(&list, 0, now).map(|a| a.slot), Some(2));
        assert_eq!(pick(&list, 1, now).map(|a| a.slot), Some(1), "elle seçilen hesap");
        let no_dir = [busy.clone(), acc(2, "", Some((0.0, now + H)), None)];
        assert_eq!(pick(&no_dir, 0, now).map(|a| a.slot), Some(1), "klasörü bilinmeyen hesap kullanılmaz");
        assert_eq!(pick(&no_dir, 2, now).map(|a| a.slot), Some(1));
        let even = [acc(1, "", Some((20.0, now + H)), None), acc(2, "D:/b", Some((20.0, now + H)), None)];
        assert_eq!(pick(&even, 0, now).map(|a| a.slot), Some(1));
        assert!(pick(&[], 0, now).is_none());
    }
}
