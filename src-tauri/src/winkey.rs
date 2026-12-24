//! Windows tuşu: Dock'un Win+1…9'u ve Başlat menüsünün "tek başına Win"i için tek ortak klavye kancası.
//!
//! - Abone yokken iş parçacığı da kanca da yok. Aboneler: `digits` (Dock) ve `lone` (Başlat menüsü); dönen değer
//!   düşünce abonelik biter.
//! - Yalnız Dock abone iken önce `RegisterHotKey` denenir; biri bile alınamazsa (Explorer çalışırken beklenen budur)
//!   hepsi bırakılır ve `WH_KEYBOARD_LL` kancası kurulur. Başlat menüsü her zaman kanca ister.
//! - Win+1…9 yutulur (Explorer görmez). Win bırakılınca Windows'un menüsü açılmasın diye anlamsız bir tuş (0xFF)
//!   gönderilir; Explorer "Win ile başka tuşa basıldı" sanar.
//! - Güvenlik: yalnız Win tuşunun durumu ve "arada başka tuş/fare oldu mu" bilgisi tutulur. Hangi tuş olduğu
//!   saklanmaz, loglanmaz, arayüze gitmez.
//! - Başka programın gönderdiği tuş gerçek tuş gibi sayılır: Mouse without Borders ve uzak masaüstü, öbür
//!   bilgisayarın klavyesini böyle iletir. Zodyvel'in kendi gönderdikleri (`OWN` damgası, Uzaktan Kontrol'ün damgası)
//!   ve düşük yetkili süreçten gelenler yok sayılır: döngü olmaz, Uzaktan Kontrol menüyü açamaz.
//! - Kendi penceremiz odaktayken de çağrılması için süreçte ham klavye girdisi kaydı olmamalı (`main.rs`,
//!   `device_event_filter`).
//! - Kanca hemen döner; iş kanalın öbür ucundaki iş parçacığındadır. Windows geç yanıt veren kancayı haber vermeden
//!   kaldırdığı için kanca, giriş oldukça `RENEW_MS`'te bir yenilenir.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Instant;

use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetLastInputInfo, HOT_KEY_MODIFIERS, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, LASTINPUTINFO,
    MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey, SendInput, UnregisterHotKey, VIRTUAL_KEY, VK_CONTROL, VK_LBUTTON, VK_LWIN, VK_MBUTTON,
    VK_MENU, VK_RBUTTON, VK_RWIN, VK_SHIFT, VK_XBUTTON1, VK_XBUTTON2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, KillTimer, LLKHF_INJECTED, LLKHF_LOWER_IL_INJECTED, MSG, PM_NOREMOVE, PeekMessageW,
    PostThreadMessageW, SetTimer, SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_HOTKEY, WM_KEYDOWN, WM_KEYUP, WM_QUIT,
    WM_SYSKEYDOWN, WM_SYSKEYUP, WM_TIMER, WM_USER,
};

/// Win+1…9 basışı: `slot` 0'dan başlar (Win+1 → 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Press {
    pub slot: usize,
    /// Win+Shift+n: yeni örnek.
    pub shift: bool,
}

/// Tek başına Win tuşu.
#[derive(Clone, Copy, Debug)]
pub enum Lone {
    /// Basıldı, henüz belli değil: abone hazırlanır ve tam ekran varsa `leave_to_windows` der.
    Down,
    /// Araya bir şey girmeden bırakıldı. `sent`: tuşu başka bir program gönderdi (ör. Mouse without Borders).
    Tap { at: Instant, sent: bool },
}

type OnLone = Arc<dyn Fn(Lone) + Send + Sync>;

/// Tuşlar nasıl alınıyor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Via {
    HotKey,
    Hook,
}

/// Abonelere göre ne kurulacağı.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Plan {
    /// Abone yok: iş parçacığı da kanca da yok.
    Nothing,
    /// Yalnız Win+1…9: önce `RegisterHotKey`, olmazsa kanca.
    HotKeyFirst,
    Hook,
}

fn plan(digits: bool, lone: bool) -> Plan {
    match (digits, lone) {
        (_, true) => Plan::Hook,
        (true, false) => Plan::HotKeyFirst,
        (false, false) => Plan::Nothing,
    }
}

// ---- Saf kararlar ----

/// Tuş kodu → yuva: üst sıradaki 1…9 (0x31…0x39). Win+0 (10. öğe) bilerek yok.
pub fn slot_of(vk: u32) -> Option<usize> {
    (0x31..=0x39).contains(&vk).then(|| (vk - 0x31) as usize)
}

/// Kanca kararı: Win basılıyken 1…9 inişi, Ctrl/Alt yokken (Win+Ctrl+n ve Win+Alt+n Windows'ta kalsın).
pub fn decide(vk: u32, down: bool, win: bool, ctrl: bool, alt: bool, shift: bool) -> Option<Press> {
    if !down || !win || ctrl || alt {
        return None;
    }
    slot_of(vk).map(|slot| Press { slot, shift })
}

/// Zodyvel'in gönderdiği tuşların `dwExtraInfo` damgası. Win içeren her `SendInput` bunu taşır; Uzaktan Kontrol'ün
/// kendi damgası var (`remote::os::zodynin`).
pub const OWN: usize = 0x5A4F_4459;

/// Kancaya gelen tuşun kaynağı.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin {
    /// Bu bilgisayarın klavyesi.
    Keyboard,
    /// Başka bir program gönderdi.
    Sent,
    /// Zodyvel'in kendisi ya da düşük yetkili (korumalı alandaki) bir süreç: yok sayılır.
    Ignored,
}

fn origin(info: &KBDLLHOOKSTRUCT) -> Origin {
    if (info.flags & LLKHF_INJECTED).0 == 0 {
        Origin::Keyboard
    } else if (info.flags & LLKHF_LOWER_IL_INJECTED).0 != 0 || info.dwExtraInfo == OWN || crate::remote::os::zodynin(info.dwExtraInfo) {
        Origin::Ignored
    } else {
        Origin::Sent
    }
}

/// Kancanın gördüğü, tuş kodu taşımayan olay. `Origin::Ignored` olanlar buraya hiç gelmez.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Event {
    /// `repeat`: bu Win zaten basılıydı (basılı tutma tekrarı). `other`: öbür Win basılı. `modified`: Ctrl/Alt/Shift basılı.
    WinDown { repeat: bool, other: bool, modified: bool },
    /// `other`: öbür Win hâlâ basılı.
    WinUp { other: bool },
    /// Win dışında bir tuş indi.
    Key,
    /// Fare düğmesine basıldı.
    Mouse,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum State {
    #[default]
    Idle,
    /// Win basılı, araya bir şey girmedi.
    Armed,
    /// Başka tuş girdi: birleşim Windows'un.
    Combo,
    /// Fare düğmesi girdi: hiçbir menü açılmaz.
    Clicked,
    /// İki Win'den biri bırakıldı ve menü bildirildi; öbürü sessizce biter.
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Out {
    Nothing,
    /// Win basıldı, tek başına olabilir.
    Down,
    /// Tek başına bırakıldı: Windows'un menüsü bastırılır, bizimki açılır.
    Open,
    /// Yalnız Windows'un menüsü bastırılır.
    Mask,
}

/// "Tek başına Win" durum makinesi (saf).
fn step(state: State, event: Event) -> (State, Out) {
    use State::*;
    match event {
        Event::WinDown { repeat, other, modified } => {
            // `Combo` iken yeni iniş her zaman yeni basıştır: araya tuş girince Win tekrarı kesilir. Win+L'de bırakma
            // kilit ekranına gidip bize gelmez; durum böylece takılı kalmaz.
            if (repeat && state != Combo) || (other && state != Idle) {
                (state, Out::Nothing)
            } else if modified || other {
                (Combo, Out::Nothing)
            } else {
                (Armed, Out::Down)
            }
        }
        Event::WinUp { other } => {
            let rest = |held| if other { held } else { Idle };
            match state {
                Idle => (Idle, Out::Nothing),
                Armed => (rest(Done), Out::Open),
                Combo => (rest(Combo), Out::Nothing),
                Clicked => (rest(Clicked), Out::Mask),
                Done => (rest(Done), Out::Mask),
            }
        }
        Event::Key if state != Idle => (Combo, Out::Nothing),
        Event::Mouse if state == Armed => (Clicked, Out::Nothing),
        Event::Key | Event::Mouse => (state, Out::Nothing),
    }
}

// ---- Abonelikler ----

struct Hub {
    digits: Option<Sender<Press>>,
    lone: Option<OnLone>,
    listener: Option<Listener>,
}

static HUB: Mutex<Hub> = Mutex::new(Hub { digits: None, lone: None, listener: None });

fn hub() -> std::sync::MutexGuard<'static, Hub> {
    HUB.lock().unwrap_or_else(|p| p.into_inner())
}

impl Hub {
    /// Abonelere uyan iş parçacığını kurar (öncekini bitirir). Abone varken kurulamazsa `false`.
    fn rebuild(&mut self) -> bool {
        self.listener = None;
        let plan = plan(self.digits.is_some(), self.lone.is_some());
        if plan == Plan::Nothing {
            return true;
        }
        self.listener = Listener::start(plan, self.digits.clone(), self.lone.clone());
        let via = self.listener.as_ref().map(|l| l.via);
        crate::debuglog::line(format!("windows tuşu: {via:?}"));
        via.is_some()
    }
}

/// Dock'un Win+1…9 aboneliği.
pub struct Digits(());

pub fn digits(tx: Sender<Press>) -> Option<Digits> {
    let mut hub = hub();
    hub.digits = Some(tx);
    if hub.rebuild() {
        return Some(Digits(()));
    }
    hub.digits = None;
    hub.rebuild();
    None
}

impl Drop for Digits {
    fn drop(&mut self) {
        let mut hub = hub();
        hub.digits = None;
        hub.rebuild();
    }
}

/// Başlat menüsünün tek başına Win aboneliği.
pub struct LoneKey(());

/// `on` kanca içinde çağrılır: yalnız kanala yazıp dönmeli.
pub fn lone(on: impl Fn(Lone) + Send + Sync + 'static) -> Option<LoneKey> {
    let mut hub = hub();
    hub.lone = Some(Arc::new(on));
    if hub.rebuild() {
        return Some(LoneKey(()));
    }
    hub.lone = None;
    hub.rebuild();
    None
}

impl Drop for LoneKey {
    fn drop(&mut self) {
        let mut hub = hub();
        hub.lone = None;
        hub.rebuild();
    }
}

/// Bu basış Windows'a kalsın (tam ekran uygulama önde). Her Win inişinde sıfırlanır.
static LEAVE: AtomicBool = AtomicBool::new(false);

pub fn leave_to_windows() {
    LEAVE.store(true, Ordering::Release);
}

// ---- Kanca iş parçacığı ----

/// Yutulan rakamların bitleri: inişi yutulanın kalkışı da yutulur, basılı tutunca tekrar bildirilmez.
static SWALLOWED: AtomicU16 = AtomicU16::new(0);
/// Başlat menüsünü bastıran anlamsız tuş (atanmamış).
const VK_DUMMY: u16 = 0xFF;
/// Win basılıyken fare düğmelerine bakma aralığı (yalnız o sırada).
const BUTTONS_MS: u32 = 15;
/// Kancanın yenilenme aralığı.
const RENEW_MS: u32 = 30_000;

thread_local! {
    static DIGITS: RefCell<Option<Sender<Press>>> = const { RefCell::new(None) };
    static LONE: RefCell<Option<OnLone>> = const { RefCell::new(None) };
    static STATE: Cell<State> = const { Cell::new(State::Idle) };
    /// Fare düğmesi zamanlayıcısı; 0: yok.
    static BUTTONS: Cell<usize> = const { Cell::new(0) };
}

struct Listener {
    thread_id: u32,
    via: Via,
    join: Option<JoinHandle<()>>,
}

impl Listener {
    fn start(plan: Plan, digits: Option<Sender<Press>>, lone: Option<OnLone>) -> Option<Listener> {
        let (ready, wait) = std::sync::mpsc::channel::<Option<(u32, Via)>>();
        let join = std::thread::Builder::new().name("zodyvel-winkey".into()).spawn(move || run(plan, digits, lone, ready)).ok()?;
        match wait.recv().ok().flatten() {
            Some((thread_id, via)) => Some(Listener { thread_id, via, join: Some(join) }),
            None => {
                let _ = join.join();
                None
            }
        }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        unsafe {
            let _ = PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
        SWALLOWED.store(0, Ordering::Relaxed);
    }
}

/// Kısayol kimliği: yuva + (Shift ise 16).
fn hotkey_id(slot: usize, shift: bool) -> i32 {
    0x5A00 + slot as i32 + if shift { 16 } else { 0 }
}

/// Win+1…9 ve Win+Shift+1…9'un hepsini almayı dener; biri alınamazsa alınanları bırakır.
fn register_all() -> bool {
    let mut taken: Vec<i32> = Vec::new();
    for slot in 0..9 {
        for shift in [false, true] {
            let mods: HOT_KEY_MODIFIERS = MOD_WIN | MOD_NOREPEAT | if shift { MOD_SHIFT } else { HOT_KEY_MODIFIERS(0) };
            let id = hotkey_id(slot, shift);
            if unsafe { RegisterHotKey(None, id, mods, 0x31 + slot as u32) }.is_err() {
                unregister(&taken);
                return false;
            }
            taken.push(id);
        }
    }
    true
}

fn unregister(ids: &[i32]) {
    for id in ids {
        unsafe {
            let _ = UnregisterHotKey(None, *id);
        }
    }
}

fn install() -> Option<HHOOK> {
    unsafe {
        let module = GetModuleHandleW(None).ok().map(Into::into);
        SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), module, 0).ok()
    }
}

/// Son klavye/fare girişinin zamanı.
fn last_input() -> u32 {
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe {
        let _ = GetLastInputInfo(&mut info);
    }
    info.dwTime
}

fn run(plan: Plan, digits: Option<Sender<Press>>, lone: Option<OnLone>, ready: Sender<Option<(u32, Via)>>) {
    unsafe {
        let mut msg = MSG::default();
        // Kuyruk oluşsun: WM_QUIT ve iş parçacığına gelen WM_HOTKEY kaybolmaz.
        let _ = PeekMessageW(&mut msg, None, WM_USER, WM_USER, PM_NOREMOVE);
        let thread_id = GetCurrentThreadId();
        if plan == Plan::HotKeyFirst && register_all() {
            let _ = ready.send(Some((thread_id, Via::HotKey)));
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                if msg.message == WM_HOTKEY
                    && let Some(tx) = &digits
                {
                    let id = msg.wParam.0 as i32 - 0x5A00;
                    let _ = tx.send(Press { slot: (id & 15) as usize, shift: id >= 16 });
                }
            }
            let ids: Vec<i32> = (0..9).flat_map(|s| [hotkey_id(s, false), hotkey_id(s, true)]).collect();
            unregister(&ids);
            return;
        }
        DIGITS.with(|t| *t.borrow_mut() = digits);
        LONE.with(|t| *t.borrow_mut() = lone);
        let Some(mut hook) = install() else {
            let _ = ready.send(None);
            return;
        };
        let _ = ready.send(Some((thread_id, Via::Hook)));
        let renew = SetTimer(None, 0, RENEW_MS, None);
        let mut seen = last_input();
        // Kanca geri çağrıları bu döngüde gelir; arada iş parçacığı uyur.
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            if msg.message != WM_TIMER {
                continue;
            }
            if msg.wParam.0 != renew {
                watch_buttons();
                continue;
            }
            // Bilgisayar boştayken ve Win basılıyken yenilenmez. Önce yenisi kurulur: arada tuş kaçmaz.
            let input = last_input();
            if input != seen
                && STATE.get() == State::Idle
                && let Some(fresh) = install()
            {
                seen = input;
                if UnhookWindowsHookEx(hook).is_err() {
                    crate::debuglog::line("windows tuşu: kanca düşmüştü, yeniden kuruldu");
                }
                hook = fresh;
            }
        }
        let _ = KillTimer(None, renew);
        stop_buttons();
        let _ = UnhookWindowsHookEx(hook);
    }
}

fn held(vk: VIRTUAL_KEY) -> bool {
    let state = unsafe { GetAsyncKeyState(i32::from(vk.0)) };
    state < 0
}

/// Fare düğmesi basılı mı ya da son bakıştan beri basıldı mı (hepsine bakılır: bakmak "basıldı" bitini siler).
fn buttons(since_last: bool) -> bool {
    [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON, VK_XBUTTON1, VK_XBUTTON2].into_iter().fold(false, |any, vk| {
        let state = unsafe { GetAsyncKeyState(i32::from(vk.0)) };
        any | (state < 0) | (since_last && state & 1 != 0)
    })
}

/// Olayı makineye verir.
fn feed(event: Event) -> Out {
    let (state, out) = step(STATE.get(), event);
    STATE.set(state);
    out
}

/// Win basılıyken: fareye basıldı mı; Win bırakıldığı bize gelmediyse (güvenli masaüstü) bekleme biter.
fn watch_buttons() {
    if STATE.get() != State::Armed {
        stop_buttons();
    } else if !held(VK_LWIN) && !held(VK_RWIN) {
        STATE.set(State::Idle);
        stop_buttons();
    } else if buttons(true) {
        feed(Event::Mouse);
        stop_buttons();
    }
}

fn stop_buttons() {
    let id = BUTTONS.replace(0);
    if id != 0 {
        unsafe {
            let _ = KillTimer(None, id);
        }
    }
}

/// Explorer'a "Win ile başka tuş basıldı" dedirtir: Win bırakılınca Başlat açılmaz. Gönderilemediyse `false`.
fn send_dummy() -> bool {
    let key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(VK_DUMMY), dwFlags: flags, dwExtraInfo: OWN, ..Default::default() } },
    };
    let inputs = [key(Default::default()), key(KEYEVENTF_KEYUP)];
    unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) == inputs.len() as u32 }
}

/// Win tuşunun kendisi (yutulmaz: Windows birleşimleri bozulmasın).
fn on_win(on: &OnLone, vk: u32, down: bool, sent: bool) {
    let left = vk == u32::from(VK_LWIN.0);
    // Kanca sırasında tuşun eski durumu okunur: basılıysa bu bir tekrardır.
    let (this, other) = if left { (VK_LWIN, VK_RWIN) } else { (VK_RWIN, VK_LWIN) };
    let other = held(other);
    if down {
        let modified = held(VK_CONTROL) || held(VK_MENU) || held(VK_SHIFT);
        if feed(Event::WinDown { repeat: held(this), other, modified }) != Out::Down {
            return;
        }
        LEAVE.store(false, Ordering::Release);
        buttons(false);
        stop_buttons();
        BUTTONS.set(unsafe { SetTimer(None, 0, BUTTONS_MS, None) });
        on(Lone::Down);
        return;
    }
    // İnişi bizden sonraki bir kanca yuttuysa (Mouse without Borders tuşu öbür bilgisayara iletirken) tuş burada hiç
    // basılı görünmez: basış bu bilgisayarın değildir.
    if !held(this) {
        feed(Event::WinUp { other });
        stop_buttons();
        return;
    }
    if STATE.get() == State::Armed && buttons(true) {
        feed(Event::Mouse);
    }
    stop_buttons();
    let out = feed(Event::WinUp { other });
    if out == Out::Nothing || LEAVE.load(Ordering::Acquire) {
        return;
    }
    // Boş tuş gönderilemediyse Windows'unki açılacak: ikisi birden açılmasın.
    if send_dummy() && out == Out::Open {
        on(Lone::Tap { at: Instant::now(), sent });
    }
}

/// Win+1…9. Yutulacaksa `true`.
fn on_digit(tx: &Sender<Press>, vk: u32, slot: usize, msg: u32) -> bool {
    let bit = 1u16 << slot;
    if msg == WM_KEYUP || msg == WM_SYSKEYUP {
        // İnişi yutulduysa kalkışı da yutulur.
        return SWALLOWED.fetch_and(!bit, Ordering::Relaxed) & bit != 0;
    }
    if msg != WM_KEYDOWN && msg != WM_SYSKEYDOWN {
        return false;
    }
    let win = held(VK_LWIN) || held(VK_RWIN);
    let Some(press) = decide(vk, true, win, held(VK_CONTROL), held(VK_MENU), held(VK_SHIFT)) else { return false };
    // Basılı tutma tekrarı: yine yutulur ama bir kez bildirilir.
    if SWALLOWED.fetch_or(bit, Ordering::Relaxed) & bit == 0 {
        let _ = tx.send(press);
        send_dummy();
    }
    true
}

unsafe extern "system" fn on_key(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && lparam.0 != 0 {
        let info = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let msg = wparam.0 as u32;
        let origin = origin(info);
        if origin != Origin::Ignored {
            let vk = info.vkCode;
            let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            if vk == u32::from(VK_LWIN.0) || vk == u32::from(VK_RWIN.0) {
                // Boş tuş bu kancaya damgalı geri gelir ve yukarıda elenir; ödünç alma çakışmaz.
                LONE.with(|t| {
                    if let Some(on) = t.borrow().as_ref() {
                        on_win(on, vk, down, origin == Origin::Sent);
                    }
                });
            } else {
                if down {
                    feed(Event::Key);
                }
                if let Some(slot) = slot_of(vk)
                    && DIGITS.with(|t| t.borrow().as_ref().is_some_and(|tx| on_digit(tx, vk, slot, msg)))
                {
                    return LRESULT(1);
                }
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOWN: Event = Event::WinDown { repeat: false, other: false, modified: false };
    const HELD: Event = Event::WinDown { repeat: true, other: false, modified: false };
    const UP: Event = Event::WinUp { other: false };

    /// Olayları sırayla verir; çıkanları ve son durumu döndürür.
    fn play(events: &[Event]) -> (Vec<Out>, State) {
        let mut state = State::Idle;
        let outs = events
            .iter()
            .map(|e| {
                let (next, out) = step(state, *e);
                state = next;
                out
            })
            .collect();
        (outs, state)
    }

    #[test]
    fn slots() {
        assert_eq!(slot_of(0x31), Some(0));
        assert_eq!(slot_of(0x39), Some(8));
        assert_eq!(slot_of(0x30), None); // Win+0 yok
        assert_eq!(slot_of(0x61), None); // sayısal tuş takımı değil
    }

    #[test]
    fn decisions() {
        assert_eq!(decide(0x33, true, true, false, false, false), Some(Press { slot: 2, shift: false }));
        assert_eq!(decide(0x33, true, true, false, false, true), Some(Press { slot: 2, shift: true }));
        assert_eq!(decide(0x33, true, false, false, false, false), None); // Win yok
        assert_eq!(decide(0x33, false, true, false, false, false), None); // kalkış
        assert_eq!(decide(0x33, true, true, true, false, false), None); // Win+Ctrl Windows'ta
        assert_eq!(decide(0x33, true, true, false, true, false), None); // Win+Alt Windows'ta
        assert_eq!(decide(0x41, true, true, false, false, false), None);
    }

    #[test]
    fn no_subscriber_no_hook() {
        assert_eq!(plan(false, false), Plan::Nothing);
        assert_eq!(plan(true, false), Plan::HotKeyFirst, "yalnız Dock: bugünkü yol");
        assert_eq!(plan(false, true), Plan::Hook);
        assert_eq!(plan(true, true), Plan::Hook, "tek kanca ikisine yeter");
    }

    #[test]
    fn lone_win_opens() {
        assert_eq!(play(&[DOWN, UP]), (vec![Out::Down, Out::Open], State::Idle));
        assert_eq!(play(&[DOWN, UP, DOWN, UP]).0, [Out::Down, Out::Open, Out::Down, Out::Open], "ikinci basış da bildirilir (kapatır)");
        assert_eq!(play(&[DOWN, HELD, HELD, UP]).0, [Out::Down, Out::Nothing, Out::Nothing, Out::Open], "basılı tutma tek basış");
    }

    #[test]
    fn combos_stay_with_windows() {
        assert_eq!(play(&[DOWN, Event::Key, UP]), (vec![Out::Down, Out::Nothing, Out::Nothing], State::Idle));
        assert_eq!(play(&[DOWN, Event::Key, Event::Mouse, UP]).0[3], Out::Nothing);
        let ctrl = Event::WinDown { repeat: false, other: false, modified: true };
        assert_eq!(play(&[ctrl, UP]), (vec![Out::Nothing, Out::Nothing], State::Idle), "Ctrl/Alt/Shift basılıyken tek başına değil");
        // Win basılı değilken yazılan tuşlar iz bırakmaz.
        assert_eq!(play(&[Event::Key, Event::Mouse, Event::Key]).1, State::Idle);
    }

    #[test]
    fn click_opens_nothing() {
        assert_eq!(play(&[DOWN, Event::Mouse, UP]), (vec![Out::Down, Out::Nothing, Out::Mask], State::Idle));
    }

    #[test]
    fn second_win_opens_once() {
        let second = Event::WinDown { repeat: false, other: true, modified: false };
        let first_up = Event::WinUp { other: true };
        assert_eq!(play(&[DOWN, second, first_up, UP]), (vec![Out::Down, Out::Nothing, Out::Open, Out::Mask], State::Idle));
    }

    #[test]
    fn lost_release_does_not_stick() {
        // Win+L: bırakma kilit ekranına gider. Sonraki basış yine açar (Windows tuşu hâlâ basılı sansa bile).
        assert_eq!(play(&[DOWN, Event::Key, DOWN, UP]).0[3], Out::Open);
        assert_eq!(play(&[DOWN, Event::Key, HELD, UP]).0[3], Out::Open);
        // Kanca Win basılıyken kurulduysa o basış sayılmaz.
        assert_eq!(play(&[HELD, UP]), (vec![Out::Nothing, Out::Nothing], State::Idle));
    }

    #[test]
    fn origins() {
        let of = |flags, extra| origin(&KBDLLHOOKSTRUCT { flags, dwExtraInfo: extra, ..Default::default() });
        assert_eq!(of(Default::default(), 0), Origin::Keyboard);
        assert_eq!(of(Default::default(), OWN), Origin::Keyboard, "damga yalnız gönderilen tuşta anlamlı");
        assert_eq!(of(LLKHF_INJECTED, 0), Origin::Sent, "Mouse without Borders, uzak masaüstü");
        assert_eq!(of(LLKHF_INJECTED, OWN), Origin::Ignored, "boş tuş ve Dock'un tuşları");
        assert_eq!(of(LLKHF_INJECTED | LLKHF_LOWER_IL_INJECTED, 0), Origin::Ignored, "düşük yetkili süreç");
    }

    /// Kendi tuşlarımız makineye ulaşmaz; başka programın Win+E'si ise gerçek birleşim gibi menüyü açmaz.
    #[test]
    fn own_keys_are_ignored_and_sent_combos_count() {
        let key = |flags, extra| {
            STATE.set(State::Armed);
            let info = KBDLLHOOKSTRUCT { vkCode: 0x45, flags, dwExtraInfo: extra, ..Default::default() };
            unsafe { on_key(HC_ACTION as i32, WPARAM(WM_KEYDOWN as usize), LPARAM(&raw const info as isize)) };
            STATE.replace(State::Idle)
        };
        assert_eq!(key(LLKHF_INJECTED, OWN), State::Armed);
        assert_eq!(key(LLKHF_INJECTED, 0), State::Combo);
        assert_eq!(key(Default::default(), 0), State::Combo);
    }

    /// Gerçek deneme: Explorer çalışırken Win+n alınabiliyor mu, kanca kurulup kaldırılabiliyor mu.
    /// Tuş göndermez, uygulama açmaz. `cargo test winkey -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_registration() {
        for slot in 0..9u32 {
            let ok = unsafe { RegisterHotKey(None, 0x5B00 + slot as i32, MOD_WIN | MOD_NOREPEAT, 0x31 + slot) }.is_ok();
            eprintln!("RegisterHotKey Win+{}: {}", slot + 1, if ok { "alındı" } else { "alınamadı" });
            if ok {
                unsafe {
                    let _ = UnregisterHotKey(None, 0x5B00 + slot as i32);
                }
            }
        }
        let (tx, _rx) = std::sync::mpsc::channel();
        let keys = digits(tx).expect("kısayol ya da kanca kurulmalı");
        eprintln!("seçilen yol: {:?}", hub().listener.as_ref().map(|l| l.via));
        drop(keys);
        assert!(hub().listener.is_none(), "abone kalmayınca iş parçacığı da kalmaz");
    }
}
