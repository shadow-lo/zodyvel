//! Dock kısayolları (deneme): Win+1…9 dock'taki n. öğeyi açar/öne getirir, Win+Shift+n yeni örnek açar.
//!
//! Explorer bu tuşları kendi tutar, bu yüzden önce `RegisterHotKey` denenir; biri bile alınamazsa (Explorer
//! çalışırken beklenen budur) hepsi bırakılır ve `WH_KEYBOARD_LL` kancasıyla yalnız `set_active(true)` iken
//! yakalanıp **yutulur** (Explorer görmez). Win tuşu bırakılınca Başlat menüsü açılmasın diye yutulan her basıştan
//! sonra anlamsız bir tuş (0xFF) gönderilir; Explorer "Win ile başka tuşa basıldı" sanar.
//!
//! İş parçacığı yalnız `Hotkeys` yaşarken vardır (dock kapalıyken hiç başlatılmaz, Sert kural 3). Basış bir kanalla
//! bildirilir; dock'a bağlama sonra.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::mpsc::Sender;
use std::thread::JoinHandle;

use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, HOT_KEY_MODIFIERS, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
    RegisterHotKey, SendInput, UnregisterHotKey, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW,
    SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_HOTKEY, WM_KEYDOWN, WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_USER,
};

use super::tasks::{self, Click, Item};

/// Bir kısayol basışı: `slot` 0'dan başlar (Win+1 → 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Press {
    pub slot: usize,
    /// Win+Shift+n: yeni örnek.
    pub shift: bool,
}

/// Kısayollar nasıl alındı.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Via {
    HotKey,
    Hook,
}

/// Basışta yapılacak iş: hangi düğme ve ne (dock'un tıklama kuralıyla aynı).
#[derive(Debug, PartialEq, Eq)]
pub struct Act {
    pub key: String,
    pub click: Click,
}

/// Tuş kodu → yuva: üst sıradaki 1…9 (0x31…0x39). Win+0 (10. öğe) bilerek yok.
pub fn slot_of(vk: u32) -> Option<usize> {
    (0x31..=0x39).contains(&vk).then(|| (vk - 0x31) as usize)
}

/// Kanca kararı (saf): Win basılıyken 1…9 inişi, Ctrl/Alt yokken (Win+Ctrl+n ve Win+Alt+n Windows'ta kalsın).
pub fn decide(vk: u32, down: bool, win: bool, ctrl: bool, alt: bool, shift: bool) -> Option<Press> {
    if !down || !win || ctrl || alt {
        return None;
    }
    slot_of(vk).map(|slot| Press { slot, shift })
}

/// n. öğe ve yapılacak iş (saf). Yeni örnek her zaman açmadır; değilse dock düğmesine tıklanmış gibi.
pub fn act(items: &[Item], press: Press, foreground: Option<u64>) -> Option<Act> {
    let item = items.get(press.slot)?;
    let click = if press.shift { Click::Launch } else { tasks::click(&item.windows, foreground) };
    Some(Act { key: item.key.clone(), click })
}

/// Kanca yalnız bu açıkken yutar (ör. Windows çubuğu duruyorken kapatılabilir). Başlangıçta açık.
static ACTIVE: AtomicBool = AtomicBool::new(true);
/// Yutulan rakamların bitleri: inişi yutulanın kalkışı da yutulur, basılı tutunca tekrar bildirilmez.
static SWALLOWED: AtomicU16 = AtomicU16::new(0);
/// Başlat menüsünü bastıran anlamsız tuş (atanmamış).
const VK_DUMMY: u16 = 0xFF;

thread_local! {
    static TX: RefCell<Option<Sender<Press>>> = const { RefCell::new(None) };
}

pub fn set_active(active: bool) {
    ACTIVE.store(active, Ordering::Relaxed);
}

pub struct Hotkeys {
    thread_id: u32,
    via: Via,
    join: Option<JoinHandle<()>>,
}

impl Hotkeys {
    /// İş parçacığını başlatır; ne kısayol ne kanca kurulabilirse `None`.
    pub fn start(tx: Sender<Press>) -> Option<Hotkeys> {
        let (ready, wait) = std::sync::mpsc::channel::<Option<(u32, Via)>>();
        let join = std::thread::Builder::new().name("zodyvel-dock-keys".into()).spawn(move || run(tx, ready)).ok()?;
        match wait.recv().ok().flatten() {
            Some((thread_id, via)) => Some(Hotkeys { thread_id, via, join: Some(join) }),
            None => {
                let _ = join.join();
                None
            }
        }
    }

    pub fn via(&self) -> Via {
        self.via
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
        SWALLOWED.store(0, Ordering::Relaxed);
    }
}

impl Drop for Hotkeys {
    fn drop(&mut self) {
        self.shutdown();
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

fn run(tx: Sender<Press>, ready: std::sync::mpsc::Sender<Option<(u32, Via)>>) {
    unsafe {
        let mut msg = MSG::default();
        // Kuyruk oluşsun: WM_QUIT ve iş parçacığına gelen WM_HOTKEY kaybolmaz.
        let _ = PeekMessageW(&mut msg, None, WM_USER, WM_USER, PM_NOREMOVE);
        let thread_id = GetCurrentThreadId();
        if register_all() {
            let _ = ready.send(Some((thread_id, Via::HotKey)));
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                if msg.message == WM_HOTKEY {
                    let id = msg.wParam.0 as i32 - 0x5A00;
                    let _ = tx.send(Press { slot: (id & 15) as usize, shift: id >= 16 });
                }
            }
            let ids: Vec<i32> = (0..9).flat_map(|s| [hotkey_id(s, false), hotkey_id(s, true)]).collect();
            unregister(&ids);
            return;
        }
        TX.with(|t| *t.borrow_mut() = Some(tx));
        let module = GetModuleHandleW(None).ok().map(Into::into);
        let Ok(hook) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), module, 0) else {
            let _ = ready.send(None);
            return;
        };
        let _ = ready.send(Some((thread_id, Via::Hook)));
        // Kanca geri çağrıları bu döngüde gelir; arada iş parçacığı uyur.
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {}
        let _ = UnhookWindowsHookEx(hook);
    }
}

fn held(vk: VIRTUAL_KEY) -> bool {
    let state = unsafe { GetAsyncKeyState(i32::from(vk.0)) };
    state < 0
}

/// Explorer'a "Win ile başka tuş basıldı" dedirtir: Win bırakılınca Başlat açılmaz.
fn send_dummy() {
    let key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(VK_DUMMY), dwFlags: flags, ..Default::default() } },
    };
    let inputs = [key(Default::default()), key(KEYEVENTF_KEYUP)];
    unsafe {
        SendInput(&inputs, size_of::<INPUT>() as i32);
    }
}

unsafe extern "system" fn on_key(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && lparam.0 != 0 {
        let info = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let msg = wparam.0 as u32;
        if (info.flags & LLKHF_INJECTED).0 == 0
            && let Some(slot) = slot_of(info.vkCode)
        {
            let bit = 1u16 << slot;
            if msg == WM_KEYUP || msg == WM_SYSKEYUP {
                // İnişi yutulduysa kalkışı da yutulur (ACTIVE arada kapansa bile).
                if SWALLOWED.fetch_and(!bit, Ordering::Relaxed) & bit != 0 {
                    return LRESULT(1);
                }
            } else if (msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN) && ACTIVE.load(Ordering::Relaxed) {
                let win = held(VK_LWIN) || held(VK_RWIN);
                if let Some(press) = decide(info.vkCode, true, win, held(VK_CONTROL), held(VK_MENU), held(VK_SHIFT)) {
                    // Basılı tutma tekrarı: yine yutulur ama bir kez bildirilir.
                    if SWALLOWED.fetch_or(bit, Ordering::Relaxed) & bit == 0 {
                        TX.with(|t| {
                            if let Some(tx) = t.borrow().as_ref() {
                                let _ = tx.send(press);
                            }
                        });
                        send_dummy();
                    }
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

    fn item(key: &str, windows: &[u64]) -> Item {
        Item { key: key.into(), pin_id: None, name: key.into(), windows: windows.to_vec(), active: false, flashing: false }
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
    fn acts() {
        let items = [item("pin:a", &[]), item("exe:b", &[10]), item("exe:c", &[20, 21])];
        let at = |slot, shift, fg| act(&items, Press { slot, shift }, fg);
        assert_eq!(at(0, false, None), Some(Act { key: "pin:a".into(), click: Click::Launch }));
        assert_eq!(at(1, false, None).unwrap().click, Click::Focus(10));
        assert_eq!(at(1, false, Some(10)).unwrap().click, Click::Minimize(10));
        assert_eq!(at(2, false, Some(20)).unwrap().click, Click::Focus(21));
        assert_eq!(at(1, true, Some(10)).unwrap().click, Click::Launch);
        assert_eq!(at(3, false, None), None); // o kadar öğe yok
    }

    /// Gerçek deneme: Explorer çalışırken Win+n alınabiliyor mu, kanca kurulup kaldırılabiliyor mu.
    /// Tuş göndermez, uygulama açmaz. `cargo test --lib dock::hotkeys -- --ignored --nocapture`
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
        let keys = Hotkeys::start(tx).expect("kısayol ya da kanca kurulmalı");
        eprintln!("seçilen yol: {:?}", keys.via());
        keys.stop();
    }
}
