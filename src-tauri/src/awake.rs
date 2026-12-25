//! Uyanık tut: AI bir işin ortasındayken bilgisayar kendiliğinden uyumaz; iş bitince istek hemen bırakılır.
//!
//! Yoklama yok, kendi iş parçacığı yok. Karar üç yerden tazelenir: ajan durumu yayını (`agents`), Windows'un güç
//! olayları (`power`) ve ajanların 5 dakikalık süpürmesi. İstek Windows'un güç isteğidir (`PowerSetRequest`): güç
//! planına dokunmaz, Zodyvel kapanınca Windows kendisi siler. Kapak, güç düğmesi ve Başlat › Uyku her zaman çalışır.
//!
//! Prizdeyken ekran kendi süresinde kapanır ve kilitlenir, yalnız uyku durur. Modern Bekleme'li dizüstünde pildeyken
//! Windows sistem isteğini uyku süresinden 5 dakika sonra düşürür; orada ekran da açık tutulur, başka yolu yok.

use std::sync::Mutex;

use tauri::AppHandle;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Power::{
    GetPwrCapabilities, POWER_REQUEST_TYPE, PowerClearRequest, PowerCreateRequest, PowerRequestDisplayRequired, PowerRequestSystemRequired,
    PowerSetRequest, SYSTEM_POWER_CAPABILITIES,
};
use windows::Win32::System::Threading::{POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0};
use windows::core::PWSTR;

use crate::power::Battery;

/// Pildeyken bu yüzdede ve altında uyku serbest kalır (pil bildirimlerinin ilk eşiğiyle aynı).
const LOW_BATTERY: u8 = 20;
/// Çalışıyor görünen oturumdan bu süre hiç olay gelmezse (terminal kapandı, araç çöktü) uyku serbest kalır.
const SILENT_MS: u64 = 30 * 60 * 1000;

/// Ayarlardan gelen istek.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Wish {
    on: bool,
    on_battery: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Hold {
    system: bool,
    display: bool,
}

/// Uyanık tutulacak mı (saf, testli). `seen`: çalışan oturumlardan gelen en son olayın anı.
fn decide(wish: Wish, seen: Option<u64>, battery: Option<Battery>, modern_standby: bool, now: u64) -> Hold {
    let working = seen.is_some_and(|at| now.saturating_sub(at) < SILENT_MS);
    if !wish.on || !working {
        return Hold::default();
    }
    match battery {
        Some(b) if !b.plugged => {
            let system = wish.on_battery && !b.saver && b.percent > LOW_BATTERY;
            Hold { system, display: system && modern_standby }
        }
        _ => Hold { system: true, display: false },
    }
}

#[derive(Default)]
struct Awake {
    wish: Wish,
    seen: Option<u64>,
    held: Hold,
    /// Windows'un güç isteği (sayı olarak; iş parçacıkları arasında taşınır). İlk gerektiğinde açılır.
    request: Option<isize>,
    modern_standby: Option<bool>,
}

static AWAKE: Mutex<Awake> = Mutex::new(Awake {
    wish: Wish { on: false, on_battery: false },
    seen: None,
    held: Hold { system: false, display: false },
    request: None,
    modern_standby: None,
});

fn modern_standby() -> bool {
    let mut caps = SYSTEM_POWER_CAPABILITIES::default();
    unsafe { GetPwrCapabilities(&mut caps) && caps.AoAc }
}

/// `powercfg /requests` çıktısında görünen neden: oturum, klasör ya da araç adı yazılmaz.
fn create_request() -> Option<isize> {
    let mut reason: Vec<u16> = "Zodyvel: AI çalışıyor".encode_utf16().chain([0]).collect();
    let context = REASON_CONTEXT {
        Version: 0,
        Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
        Reason: REASON_CONTEXT_0 { SimpleReasonString: PWSTR(reason.as_mut_ptr()) },
    };
    // Windows metni çağrı sırasında kopyalar.
    unsafe { PowerCreateRequest(&context) }.ok().map(|h| h.0 as isize)
}

impl Awake {
    fn refresh(&mut self) {
        let working = self.wish.on && self.seen.is_some();
        if !working && self.held == Hold::default() {
            return;
        }
        let battery = if working { crate::power::read() } else { None };
        let modern = *self.modern_standby.get_or_insert_with(modern_standby);
        let next = decide(self.wish, self.seen, battery, modern, crate::agents::now_ms());
        self.apply(next);
    }

    fn apply(&mut self, next: Hold) {
        if next == self.held {
            return;
        }
        if self.request.is_none() {
            self.request = create_request();
        }
        let Some(request) = self.request else { return };
        self.held.system = switch(request, PowerRequestSystemRequired, self.held.system, next.system);
        self.held.display = switch(request, PowerRequestDisplayRequired, self.held.display, next.display);
        if crate::debuglog::enabled() {
            crate::debuglog::line(format!("uyanik: sistem {} ekran {}", self.held.system, self.held.display));
        }
    }
}

/// İsteği açar ya da kapatır, gerçekte kalan durumu döndürür (Windows reddederse eskisi; sonraki tazelemede yeniden denenir).
fn switch(request: isize, kind: POWER_REQUEST_TYPE, held: bool, want: bool) -> bool {
    if held == want {
        return held;
    }
    let request = HANDLE(request as _);
    let done = unsafe { if want { PowerSetRequest(request, kind) } else { PowerClearRequest(request, kind) } }.is_ok();
    if done { want } else { held }
}

fn with(change: impl FnOnce(&mut Awake)) {
    let mut awake = AWAKE.lock().unwrap_or_else(|p| p.into_inner());
    change(&mut awake);
    awake.refresh();
}

/// Ayarlardan: açılışta ve ayar değişince.
pub fn configure(app: &AppHandle) {
    let settings = crate::settings::current(app);
    let wish = Wish { on: settings.awake_wanted(), on_battery: settings.features.keep_awake_battery };
    with(|a| a.wish = wish);
}

/// Ajan durumu yayınından: çalışan oturumlardan gelen en son olayın anı; çalışan yoksa `None`.
pub fn working(seen: Option<u64>) {
    with(|a| a.seen = seen);
}

/// Güç olayı geldi ya da süre geçti: karar yeniden verilir.
pub fn refresh() {
    with(|_| {});
}

#[cfg(test)]
mod tests {
    use super::*;

    const ON: Wish = Wish { on: true, on_battery: true };
    const NOW: u64 = 10 * 60 * 60 * 1000;
    const NONE: Hold = Hold { system: false, display: false };
    const SYSTEM: Hold = Hold { system: true, display: false };

    fn battery(percent: u8, plugged: bool, saver: bool) -> Option<Battery> {
        Some(Battery { percent, plugged, charging: false, saver, minutes_left: None })
    }

    #[test]
    fn holds_only_while_working() {
        assert_eq!(decide(ON, Some(NOW), None, true, NOW), SYSTEM, "masaüstü bilgisayar");
        assert_eq!(decide(ON, None, None, true, NOW), NONE, "çalışan oturum yok");
        assert_eq!(decide(Wish { on: false, on_battery: true }, Some(NOW), None, true, NOW), NONE, "özellik kapalı");
    }

    #[test]
    fn silent_session_lets_go() {
        assert_eq!(decide(ON, Some(NOW - SILENT_MS + 1), None, true, NOW), SYSTEM);
        assert_eq!(decide(ON, Some(NOW - SILENT_MS), None, true, NOW), NONE);
        assert_eq!(decide(ON, Some(NOW + 5_000), None, true, NOW), SYSTEM, "saat geri alınırsa taşma yok");
    }

    #[test]
    fn plugged_in_keeps_screen_free() {
        assert_eq!(decide(ON, Some(NOW), battery(5, true, true), true, NOW), SYSTEM, "prizde pil düşük olsa da tutar, ekran serbest");
        assert_eq!(decide(Wish { on: true, on_battery: false }, Some(NOW), battery(90, true, false), true, NOW), SYSTEM);
    }

    #[test]
    fn low_battery_and_saver_let_go() {
        assert_eq!(decide(ON, Some(NOW), battery(21, false, false), false, NOW), SYSTEM);
        assert_eq!(decide(ON, Some(NOW), battery(LOW_BATTERY, false, false), false, NOW), NONE);
        assert_eq!(decide(ON, Some(NOW), battery(80, false, true), false, NOW), NONE, "pil tasarrufu açık");
        assert_eq!(decide(Wish { on: true, on_battery: false }, Some(NOW), battery(80, false, false), true, NOW), NONE, "pilde kapalı");
    }

    #[test]
    fn modern_standby_on_battery_needs_the_screen() {
        assert_eq!(decide(ON, Some(NOW), battery(80, false, false), true, NOW), Hold { system: true, display: true });
        assert_eq!(decide(ON, Some(NOW), battery(LOW_BATTERY, false, false), true, NOW), NONE);
    }

    /// Windows isteği gerçekten kabul edip bırakıyor (ekran isteği denenmez, uyku isteği anlık açılıp kapanır).
    #[test]
    fn windows_accepts_and_releases_the_request() {
        let mut awake = Awake::default();
        awake.apply(SYSTEM);
        assert_eq!(awake.held, SYSTEM);
        awake.apply(NONE);
        assert_eq!(awake.held, NONE);
        let request = awake.request.expect("istek açıldı");
        unsafe { windows::Win32::Foundation::CloseHandle(HANDLE(request as _)) }.unwrap();
    }
}
