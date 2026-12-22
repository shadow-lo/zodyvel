//! Widget penceresinin katmanı: masaüstü simgelerinin hemen üstü, bütün uygulama pencerelerinin altı.
//!
//! Eskiden pencere masaüstünün `WorkerW` penceresine çocuk yapılıyordu. Windows 11'de o katman simge listesinin
//! (`SHELLDLL_DefView`, bütün masaüstünü kaplar) **altındadır**: tıklama widget'a hiç ulaşmaz; Windows duvar kâğıdı
//! için yeni `WorkerW` açınca eskisi gizlenir ve widget'lar da kaybolur (19.12.2026'da bir makinede görüldü).
//! Şimdi pencere üst düzeydir ve sırası korunur:
//! - normalde uygulama pencerelerinin altında durur;
//! - Win+D masaüstünü pencerelerin önüne getirince widget'lar da onun önüne geçer.
//!
//! Yoklama yok: öndeki pencere değişince (Windows olayı) sıra kısa süre sonra iki kez denetlenir. Kanca yalnız modül
//! açıkken vardır.

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_SYSTEM_FOREGROUND, EnumWindows, GWL_EXSTYLE, GetWindowLongPtrW, HWND_TOP, IsIconic, IsWindowVisible, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SetWindowPos, WINEVENT_OUTOFCONTEXT, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
};
use windows::core::BOOL;

use crate::win::{self, Hwnd, Rect};

static OWN: AtomicIsize = AtomicIsize::new(0);
static HOOK: AtomicIsize = AtomicIsize::new(0);
static PENDING: AtomicBool = AtomicBool::new(false);
/// Düzenleme kipi: pencere geçici olarak en üstte, sıraya dokunulmaz.
static HELD: AtomicBool = AtomicBool::new(false);

pub fn hold(on: bool) {
    HELD.store(on, Ordering::Release);
}

/// Üst düzey pencerenin türü (önden arkaya sırada).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Own,
    Desktop,
    App(isize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Move {
    Stay,
    /// Normal pencerelerin en önüne (masaüstü öne gelmiş, üstünde uygulama yok).
    Front,
    /// Bu pencerenin hemen arkasına.
    After(isize),
}

/// Doğru yer: masaüstünün önündeki uygulamaların en arkadakinin hemen arkası. Zaten öyleyse dokunulmaz.
fn decide(order: &[Kind]) -> Move {
    let Some(own) = order.iter().position(|k| *k == Kind::Own) else { return Move::Stay };
    let Some(desktop) = order.iter().position(|k| *k == Kind::Desktop) else { return Move::Stay };
    let last = order[..desktop].iter().rposition(|k| matches!(k, Kind::App(_)));
    if own < desktop && last.is_none_or(|at| at < own) {
        return Move::Stay;
    }
    match last.map(|at| order[at]) {
        Some(Kind::App(hwnd)) => Move::After(hwnd),
        _ => Move::Front,
    }
}

fn kind(hwnd: HWND, own: isize) -> Option<Kind> {
    if hwnd.0 as isize == own {
        return Some(Kind::Own);
    }
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() {
            return None;
        }
        if win::is_desktop(hwnd) {
            return Some(Kind::Desktop);
        }
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        if ex & (WS_EX_TOOLWINDOW.0 | WS_EX_TOPMOST.0) != 0 || IsIconic(hwnd).as_bool() {
            return None;
        }
        let mut cloaked = 0u32;
        let asked = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&raw mut cloaked).cast(), size_of::<u32>() as u32);
        (asked.is_err() || cloaked == 0).then_some(Kind::App(hwnd.0 as isize))
    }
}

fn order(own: isize) -> Vec<Kind> {
    struct Walk {
        own: isize,
        out: Vec<Kind>,
    }
    unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> BOOL {
        let walk = unsafe { &mut *(data.0 as *mut Walk) };
        walk.out.extend(kind(hwnd, walk.own));
        BOOL(1)
    }
    let mut walk = Walk { own, out: Vec::new() };
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&raw mut walk as isize));
    }
    walk.out
}

/// Pencere bu ekranda gerçekten yer kaplıyor mu (saf, testli): gölge payı, yan ekrandan
/// taşan kenar ve başka programların ince yüzen çubukları sayılmaz.
fn overlaps(window: Rect, monitor: Rect) -> bool {
    const LEAST: i32 = 120;
    window.right.min(monitor.right) - window.left.max(monitor.left) >= LEAST && window.bottom.min(monitor.bottom) - window.top.max(monitor.top) >= LEAST
}

/// Bu ekranda masaüstünün önünde açık bir uygulama penceresi var mı. Küçültülmüş, başka sanal masaüstündeki ve hep
/// üstte duran küçük araç pencereleri sayılmaz; Win+D'de masaüstü öne geçer, yanıt `false` olur. İlk bulguda durur.
pub fn app_on(monitor: Rect) -> bool {
    struct Look {
        monitor: Rect,
        found: bool,
    }
    unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> BOOL {
        let look = unsafe { &mut *(data.0 as *mut Look) };
        match kind(hwnd, 0) {
            Some(Kind::Desktop) => return BOOL(0),
            Some(Kind::App(_)) => look.found = win::window_rect(Hwnd::new(hwnd)).is_some_and(|r| overlaps(r, look.monitor)),
            _ => {}
        }
        BOOL(i32::from(!look.found))
    }
    let mut look = Look { monitor, found: false };
    // SAFETY: `look` çağrı boyunca yaşar; erken durunca EnumWindows hata döndürür, önemsiz.
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&raw mut look as isize));
    }
    look.found
}

/// Sırayı denetler, gerekiyorsa düzeltir (odak almadan, yer ve boyut değişmeden).
pub fn settle() {
    let own = OWN.load(Ordering::Acquire);
    if own == 0 || HELD.load(Ordering::Acquire) {
        return;
    }
    let after = match decide(&order(own)) {
        Move::Stay => return,
        Move::Front => HWND_TOP,
        Move::After(hwnd) => HWND(hwnd as *mut _),
    };
    unsafe {
        let _ = SetWindowPos(HWND(own as *mut _), Some(after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

unsafe extern "system" fn on_foreground(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    if PENDING.swap(true, Ordering::AcqRel) {
        return;
    }
    // Sıra, olaydan biraz sonra oturur (Win+D animasyonu). Art arda gelen olaylar tek denetimde birleşir.
    let spawned = std::thread::Builder::new().name("zodyvel-widgets-layer".into()).spawn(|| {
        std::thread::sleep(Duration::from_millis(60));
        settle();
        std::thread::sleep(Duration::from_millis(340));
        PENDING.store(false, Ordering::Release);
        settle();
    });
    if spawned.is_err() {
        PENDING.store(false, Ordering::Release);
    }
}

/// Pencere kuruldu: sırayı koru. Ana iş parçacığında çağrılır (olaylar onun mesaj döngüsünden gelir).
pub fn start(hwnd: Hwnd) {
    OWN.store(hwnd.raw().0 as isize, Ordering::Release);
    if HOOK.load(Ordering::Acquire) == 0 {
        let hook = unsafe {
            SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(on_foreground), 0, 0, WINEVENT_OUTOFCONTEXT)
        };
        HOOK.store(hook.0 as isize, Ordering::Release);
    }
    settle();
}

/// Modül kapandı: kanca kalkar. Kancayı kuran iş parçacığında (ana) çağrılır.
pub fn stop() {
    OWN.store(0, Ordering::Release);
    let hook = HOOK.swap(0, Ordering::AcqRel);
    if hook != 0 {
        unsafe {
            let _ = UnhookWinEvent(HWINEVENTHOOK(hook as *mut _));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Kind::{App, Desktop, Own};

    #[test]
    fn stays_between_apps_and_desktop() {
        assert_eq!(decide(&[App(1), App(2), Own, Desktop]), Move::Stay);
        assert_eq!(decide(&[Own, Desktop]), Move::Stay);
        assert_eq!(decide(&[Own, Desktop, App(1)]), Move::Stay, "Win+D: uygulamalar masaüstünün arkasında");
    }

    #[test]
    fn floated_up_goes_behind_the_last_app() {
        assert_eq!(decide(&[Own, App(1), App(2), Desktop]), Move::After(2));
        assert_eq!(decide(&[App(1), Own, App(2), Desktop]), Move::After(2));
    }

    #[test]
    fn desktop_in_front_is_followed() {
        assert_eq!(decide(&[Desktop, App(1), Own]), Move::Front);
        assert_eq!(decide(&[App(9), Desktop, App(1), Own]), Move::After(9));
    }

    /// Gerçek masaüstünde: simgelerin penceresi bulunur ve en arkadadır (yalnız okur).
    #[test]
    #[ignore = "gerçek masaüstü ister"]
    fn real_desktop_is_found() {
        let order = order(0);
        println!("{order:?}");
        assert!(order.contains(&Desktop));
    }

    #[test]
    fn window_counts_only_where_it_takes_space() {
        let screen = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };
        let at = |left, top, right, bottom| overlaps(Rect { left, top, right, bottom }, screen);
        // Ortadaki küçük pencere de sayılır (eskiden yalnız çentiğin kenarına bakılıyordu).
        assert!(at(700, 300, 1200, 700));
        assert!(at(-8, -8, 1928, 1040));
        // Yan ekranda büyütülmüş pencerenin 8 px'lik gölgesi ve ekran dışına park edilmiş pencere sayılmaz.
        assert!(!at(1912, -8, 3848, 1088));
        assert!(!at(-32000, -32000, -31840, -31972));
        // Başka bir programın masaüstünde yüzen ince çubuğu (500×50, %125 ölçekte).
        assert!(!at(650, 12, 1275, 75));
    }

    #[test]
    fn unknown_desktop_is_left_alone() {
        assert_eq!(decide(&[App(1), Own]), Move::Stay);
        assert_eq!(decide(&[App(1), Desktop]), Move::Stay);
    }
}
