//! Adada Discord ve WhatsApp aramaları (Ayarlar; varsayılan kapalı): süren arama, mikrofon durumu ve üç düğme.
//!
//! - Yoklama yok. Tek iş parçacığı kanalda uyur; mikrofon kullanımını `privacy.rs`'in izleyicisi bildirir. Arama
//!   varken düğme durumu ve pencere olayları uyandırır. Ayar kapalıyken iş parçacığı, COM ve kanca yok.
//! - Gelen aramayı (`ring.rs`) yalnız bu iki uygulamanın pencere olayları haber verir. Uygulamalar izleme başlarken ve
//!   kullanıcı pencere değiştirirken (en çok `SCAN_EVERY`de bir) aranır.
//! - Arama verisi yalnız bellekte ve ada penceresindedir; kayda yalnız Windows'un hata kodu yazılır.
//! - `calls_action` yalnız ada penceresinden çalışır; Zody, ses, Uzaktan Kontrol ve telefon çağıramaz
//!   (`actions/spec.rs` `internal`). Basmadan önce süreç, pencere ve düğme yeniden doğrulanır.

mod front;
mod model;
mod names;
mod ring;
mod uia;

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, WebviewWindow};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

use crate::debuglog;
use model::{APPS, App, Call, Op, Track};
use ring::{Incoming, Ring};

/// Ada penceresine giden olay (`Vec<Call>`; src/lib/calls.ts).
pub const EVENT: &str = "calls://changed";
/// Çalan aramalar (`Vec<Incoming>`).
pub const RING_EVENT: &str = "calls://ringing";
/// İzleme başlayınca uygulamalar bu kadar sonra aranır (ms): açılışı ağırlaştırmasın.
const SCAN_AFTER: u64 = 5000;
const SCAN_EVERY: u64 = 10_000;
/// WhatsApp bir basışta art arda üç durum olayı yolluyor: son değer okunur.
const DEBOUNCE: u64 = 80;
/// Basış isteği bu sürede yapılamazsa düşer: geç kalan basış mikrofonu habersiz değiştirmesin.
const ACT_WITHIN: Duration = Duration::from_millis(1500);
/// Discord'un Başlat menüsündeki öğesi: çalışıyorsa penceresini gösterir.
const DISCORD_ITEM: &str = r"shell:AppsFolder\com.squirrel.Discord.Discord";
/// Yanıt için üst sınır (düğmeyi bulma ve basma dahil).
const REPLY_WITHIN: Duration = Duration::from_secs(5);

/// Ayarlar: arama anahtarı ve uygulama seçimi (src/lib/types.ts CallPrefs).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct CallPrefs {
    pub on: bool,
    pub discord: bool,
    pub whatsapp: bool,
}

impl Default for CallPrefs {
    fn default() -> Self {
        CallPrefs { on: false, discord: true, whatsapp: true }
    }
}

impl CallPrefs {
    /// İzleyici çalışsın mı.
    pub fn wanted(&self) -> bool {
        self.on && (self.discord || self.whatsapp)
    }

    fn picked(&self, app: App) -> bool {
        self.on
            && match app {
                App::Discord => self.discord,
                App::Whatsapp => self.whatsapp,
            }
    }
}

/// Basış neden olmadı; metnini arayüz yazar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ActError {
    /// Süren arama yok ya da izleme kapalı.
    Gone,
    /// Düğme bulunamadı ya da birden çok aday var; basılmadı.
    Unsure,
    /// Windows basışı reddetti.
    Failed,
    /// Zamanında yanıt gelmedi.
    Late,
}

/// Mikrofon kullanan süreç ve başladığı an (bilinmiyorsa `None`).
pub type MicUse = (u32, Option<u64>);

pub(crate) enum Msg {
    Mics(Vec<MicUse>),
    Prefs(CallPrefs),
    /// Düğmenin durumu değişti.
    Changed(App),
    /// Pencere öne geldi (herhangi bir süreç), yeniden göründü, küçüldü ya da gizlendi.
    Front(u32),
    Surfaced(u32),
    Gone(u32),
    /// Başlık "gelen arama" oldu.
    Rings(u32),
    Act(App, Op, Instant, Sender<Result<(), ActError>>),
    Stop,
}

struct Running {
    run: u64,
    tx: Sender<Msg>,
    calls: Vec<Call>,
    ringing: Vec<Incoming>,
}

static RUNNING: Mutex<Option<Running>> = Mutex::new(None);
static RUNS: AtomicU64 = AtomicU64::new(0);

/// Ayara göre başlatır, günceller ya da durdurur. Mikrofon kullanımını `privacy::configure` ayrıca açar.
pub fn configure(app: &AppHandle, prefs: &CallPrefs) {
    if !prefs.wanted() {
        if stop() {
            send(app, EVENT, &[] as &[Call]);
            send(app, RING_EVENT, &[] as &[Incoming]);
        }
        return;
    }
    let mut slot = RUNNING.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(r) = slot.as_ref() {
        let _ = r.tx.send(Msg::Prefs(prefs.clone()));
        return;
    }
    let run = RUNS.fetch_add(1, Ordering::Relaxed) + 1;
    let (tx, rx) = mpsc::channel();
    let (handle, notify, prefs) = (app.clone(), tx.clone(), prefs.clone());
    let spawned = std::thread::Builder::new().name("zodyvel-arama".into()).spawn(move || {
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        match uia::Reader::new() {
            Ok(reader) => Watcher::new(handle, run, reader, notify, prefs).run(&rx),
            Err(e) => debuglog::line(format!("arama: izleme başlatılamadı 0x{:08x}", e.code().0)),
        }
        if com {
            unsafe { CoUninitialize() };
        }
        // Kendi kendine bittiyse (başlatılamadı) kayıt kalmasın.
        let mut slot = RUNNING.lock().unwrap_or_else(|p| p.into_inner());
        if slot.as_ref().is_some_and(|r| r.run == run) {
            *slot = None;
        }
    });
    match spawned {
        Ok(_) => *slot = Some(Running { run, tx, calls: Vec::new(), ringing: Vec::new() }),
        Err(_) => debuglog::line("arama: izleme başlatılamadı"),
    }
}

/// Kancaları ve abonelikleri bıraktırır; çalışıyorduysa `true`.
pub fn stop() -> bool {
    let taken = RUNNING.lock().unwrap_or_else(|p| p.into_inner()).take();
    taken.is_some_and(|r| r.tx.send(Msg::Stop).is_ok())
}

/// `privacy.rs`: şu an mikrofon kullanan süreçler.
pub fn mics(uses: Vec<MicUse>) {
    post(Msg::Mics(uses));
}

fn post(msg: Msg) -> bool {
    RUNNING.lock().unwrap_or_else(|p| p.into_inner()).as_ref().is_some_and(|r| r.tx.send(msg).is_ok())
}

/// Ada açılırken: süren aramalar (olay sayfa yüklenmeden gelmiş olabilir).
#[tauri::command]
pub fn calls_now() -> Vec<Call> {
    RUNNING.lock().unwrap_or_else(|p| p.into_inner()).as_ref().map(|r| r.calls.clone()).unwrap_or_default()
}

/// Ada açılırken: çalan aramalar.
#[tauri::command]
pub fn calls_ringing() -> Vec<Incoming> {
    RUNNING.lock().unwrap_or_else(|p| p.into_inner()).as_ref().map(|r| r.ringing.clone()).unwrap_or_default()
}

/// Karttaki uygulama simgesi (data:image/png); bulunamazsa `None`, arayüz harf çizer.
#[tauri::command]
pub async fn calls_icon(app: App) -> Result<Option<String>, String> {
    let Some(item) = uia::icon_item(app) else { return Ok(None) };
    crate::dock::panels::blocking(move || crate::dock::icons::item_icon_fresh(&item)).await
}

/// Adadaki düğme: sustur, sağırlaştır, ayrıl, pencereyi aç; çalarken kabul et ya da reddet.
#[tauri::command]
pub async fn calls_action(window: WebviewWindow, app: App, op: Op) -> Result<(), ActError> {
    if window.label() != crate::island::LABEL {
        return Err(ActError::Gone);
    }
    let act = move || {
        let (reply, answer) = mpsc::channel();
        if !post(Msg::Act(app, op, Instant::now() + ACT_WITHIN, reply)) {
            return Err(ActError::Gone);
        }
        answer.recv_timeout(REPLY_WITHIN).unwrap_or(Err(ActError::Late))
    };
    tauri::async_runtime::spawn_blocking(act).await.unwrap_or(Err(ActError::Failed))
}

fn send<T: Serialize + Clone>(app: &AppHandle, event: &str, list: &[T]) {
    let _ = app.emit_to(crate::island::LABEL, event, list);
}

/// Yalnız değişince ve bu izleme hâlâ geçerliyse gönderir.
fn publish(app: &AppHandle, run: u64, calls: Vec<Call>, ringing: Vec<Incoming>) {
    let (new_calls, new_ringing) = {
        let mut slot = RUNNING.lock().unwrap_or_else(|p| p.into_inner());
        let Some(r) = slot.as_mut().filter(|r| r.run == run) else { return };
        let changed = (r.calls != calls, r.ringing != ringing);
        (r.calls, r.ringing) = (calls.clone(), ringing.clone());
        changed
    };
    if new_calls {
        send(app, EVENT, &calls);
    }
    if new_ringing {
        send(app, RING_EVENT, &ringing);
    }
}

/// Bir uygulamanın izi ve Windows tarafı.
struct Side {
    app: App,
    track: Track,
    /// Pencerelerinin ve mikrofon kullanan süreçlerinin kimlikleri.
    pids: Vec<u32>,
    buttons: Option<uia::Watch>,
    ring: Ring,
    /// Arama yokken de izlenen: uygulamanın pencerelerinin süreçleri.
    homes: Vec<u32>,
}

impl Side {
    fn new(app: App) -> Self {
        Side { app, track: Track::new(app), pids: Vec::new(), buttons: None, ring: Ring::new(app), homes: Vec::new() }
    }
}

struct Watcher {
    handle: AppHandle,
    run: u64,
    tx: Sender<Msg>,
    prefs: CallPrefs,
    mics: Vec<MicUse>,
    sides: [Side; 2],
    windows: Option<front::Watch>,
    /// Son öne gelen pencerenin süreci: uygulamadan ayrılınca da bir kez bakılır (kullanıcı orada susturmuş olabilir).
    front: u32,
    /// Uygulamaların aranacağı ve en son arandığı an.
    scan: Option<u64>,
    scanned: u64,
    reader: uia::Reader,
}

impl Watcher {
    fn new(handle: AppHandle, run: u64, reader: uia::Reader, tx: Sender<Msg>, prefs: CallPrefs) -> Self {
        let sides = APPS.map(Side::new);
        let scan = Some(crate::agents::now_ms() + SCAN_AFTER);
        Watcher { handle, run, tx, prefs, mics: Vec::new(), sides, windows: None, front: 0, scan, scanned: 0, reader }
    }

    fn run(&mut self, rx: &Receiver<Msg>) {
        loop {
            let due = self.sides.iter().flat_map(|s| [s.track.due(), s.ring.due()]).chain([self.scan]).flatten().min();
            let msg = match due {
                Some(at) => rx.recv_timeout(Duration::from_millis(at.saturating_sub(crate::agents::now_ms()))),
                None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            let mut next = match msg {
                Ok(msg) => Some(msg),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            };
            while let Some(msg) = next {
                if !self.take(msg) {
                    return;
                }
                next = rx.try_recv().ok();
            }
            for i in 0..self.sides.len() {
                if self.sides[i].track.tick(crate::agents::now_ms()) {
                    self.look(i);
                }
                if self.sides[i].ring.tick(crate::agents::now_ms()) {
                    let (seen, _) = self.reader.ringing(self.sides[i].app);
                    self.sides[i].ring.read(seen, crate::agents::now_ms());
                }
            }
            if self.scan.is_some_and(|at| at <= crate::agents::now_ms()) {
                self.find_apps();
            }
            self.settle();
        }
    }

    /// `false`: dur.
    fn take(&mut self, msg: Msg) -> bool {
        let now = crate::agents::now_ms();
        match msg {
            Msg::Stop => return false,
            Msg::Mics(uses) => {
                self.mics = uses;
                self.record(now);
            }
            Msg::Prefs(prefs) => {
                self.prefs = prefs;
                self.record(now);
                self.scan = Some(now);
            }
            Msg::Changed(app) => self.sides[app as usize].track.toggled(now, DEBOUNCE),
            Msg::Gone(pid) => {
                self.owned(pid, |t| t.changed(now, 0));
                self.home(pid, |r| r.stirred(now));
            }
            Msg::Surfaced(pid) => {
                self.owned(pid, |t| t.surfaced(now));
                self.home(pid, |r| r.stirred(now));
            }
            Msg::Rings(pid) => self.home(pid, |r| r.heard(now)),
            Msg::Front(pid) => {
                let left = std::mem::replace(&mut self.front, pid);
                if left != pid {
                    self.owned(left, |t| t.changed(now, DEBOUNCE));
                    self.owned(pid, |t| t.surfaced(now));
                    // Uygulama yeni açılmış olabilir: öne gelen süreç hemen, tepside açılan en geç `SCAN_EVERY`de bulunur.
                    let new = !self.sides.iter().any(|s| s.homes.contains(&pid)) && self.reader.ids.app(pid).is_some();
                    if new || now >= self.scanned + SCAN_EVERY {
                        self.scan = Some(now);
                    }
                }
            }
            Msg::Act(app, op, until, reply) => {
                let done = if Instant::now() > until { Err(ActError::Late) } else { self.act(app, op) };
                let _ = reply.send(done);
            }
        }
        true
    }

    fn owned(&mut self, pid: u32, f: impl Fn(&mut Track)) {
        for s in self.sides.iter_mut().filter(|s| s.pids.contains(&pid)) {
            f(&mut s.track);
        }
    }

    fn home(&mut self, pid: u32, f: impl Fn(&mut Ring)) {
        for s in self.sides.iter_mut().filter(|s| s.homes.contains(&pid)) {
            f(&mut s.ring);
        }
    }

    /// Çalışan seçili uygulamaların süreçleri: kancalar yalnız onlara kurulur.
    fn find_apps(&mut self) {
        self.scan = None;
        self.scanned = crate::agents::now_ms();
        for s in &mut self.sides {
            s.homes = if self.prefs.picked(s.app) { self.reader.pids(s.app) } else { Vec::new() };
        }
    }

    /// Mikrofon kullanan süreçlerden hangileri seçili uygulamalar.
    fn record(&mut self, now: u64) {
        let known: Vec<(App, MicUse)> = self.mics.iter().filter_map(|&u| Some((self.reader.ids.app(u.0)?, u))).collect();
        for s in &mut self.sides {
            let picked = self.prefs.picked(s.app);
            let mine: Vec<MicUse> = known.iter().filter(|(app, _)| picked && *app == s.app).map(|(_, u)| *u).collect();
            for (pid, _) in &mine {
                if !s.pids.contains(pid) {
                    s.pids.push(*pid);
                }
            }
            // Birinin başlangıcı bilinmiyorsa aramanınki de bilinmez.
            let since = mine.iter().map(|(_, since)| *since).min().flatten();
            // Mikrofon açıldı: çalan arama cevaplandı.
            if !mine.is_empty() && !s.track.is_recording() && s.ring.ringing() {
                s.ring.end(now);
            }
            s.track.recording((!mine.is_empty()).then_some(since), now);
            if !picked {
                *s = Side::new(s.app);
            }
        }
    }

    fn look(&mut self, i: usize) {
        let app = self.sides[i].app;
        let (reading, buttons, pids) = self.reader.read(app);
        let s = &mut self.sides[i];
        for pid in pids {
            if !s.pids.contains(&pid) {
                s.pids.push(pid);
            }
        }
        if !reading.call {
            s.buttons = None;
        } else if !s.buttons.as_ref().is_some_and(|w| self.reader.same(w, &buttons)) {
            s.buttons = None;
            s.buttons = self.reader.watch(app, &buttons, &self.tx);
            // Okuma ile abonelik arasında değişen durum kaçmasın.
            let fresh = model::Reading { muted: buttons.state(Op::Mic), deaf: buttons.state(Op::Deaf), ..reading };
            s.track.read(fresh, crate::agents::now_ms());
            return;
        }
        s.track.read(reading, crate::agents::now_ms());
    }

    /// Biten aramanın aboneliklerini bırakır, pencere izlemesini günceller ve adaya bildirir.
    fn settle(&mut self) {
        let mut pids: Vec<u32> = Vec::new();
        for s in &mut self.sides {
            if s.track.idle() {
                s.pids.clear();
                s.buttons = None;
            }
            pids.extend(s.pids.iter().chain(&s.homes));
        }
        pids.sort_unstable();
        pids.dedup();
        // Başlığıyla yalnız Discord haber verir.
        let titles = self.sides[App::Discord as usize].homes.clone();
        if self.windows.as_ref().is_none_or(|w| w.pids != pids || w.titles != titles) {
            self.windows = None;
            self.windows = front::Watch::start(pids, titles, self.tx.clone());
        }
        let calls = self.sides.iter().filter_map(|s| s.track.call(s.app)).collect();
        let ringing = self.sides.iter().filter_map(|s| s.ring.incoming()).collect();
        publish(&self.handle, self.run, calls, ringing);
    }

    fn act(&mut self, app: App, op: Op) -> Result<(), ActError> {
        let i = app as usize;
        if matches!(op, Op::Accept | Op::Reject) {
            return self.answer(i, op);
        }
        if op == Op::Open && !self.sides[i].track.in_call() && self.sides[i].ring.ringing() {
            let (_, answer) = self.reader.ringing(app);
            return open(app, answer.window);
        }
        if !self.sides[i].track.in_call() {
            return Err(ActError::Gone);
        }
        // Süreç kimliği, pencere ve düğme şimdi yeniden bulunur; eski öğeye basılmaz.
        let (reading, buttons, _) = self.reader.read(app);
        if op == Op::Open {
            return open(app, buttons.window);
        }
        // Ekrandaki Discord'da "bağlantıyı kes" yoksa arama bitmiştir; görünmüyorsa tepsidedir.
        let taskbar = app == App::Discord && !buttons.has(op) && (buttons.window.is_some() || !reading.live);
        if buttons.window.is_none() && !taskbar {
            return Err(ActError::Gone);
        }
        if !buttons.has(op) && !taskbar {
            return Err(ActError::Unsure);
        }
        self.sides[i].track.read(reading, crate::agents::now_ms());
        let before = buttons.state(op);
        let pressed = match buttons.window {
            Some(window) if !taskbar => front::keeping_front(uia::pid_of(window), || buttons.press(op)),
            _ => self.reader.press_taskbar(op),
        };
        // Hata dönse de basış işlemiş olabilir: durum yeniden okunur.
        self.sides[i].track.pressed(op, before, pressed.is_ok(), crate::agents::now_ms());
        pressed.map_err(|e| {
            debuglog::line(format!("arama: basılamadı 0x{:08x}", e.code().0));
            ActError::Failed
        })
    }

    /// Çalan aramayı kabul eder ya da reddeder. Düğme şimdi yeniden bulunur; bir kez basılır.
    fn answer(&mut self, i: usize, op: Op) -> Result<(), ActError> {
        if !self.sides[i].ring.ringing() {
            return Err(ActError::Gone);
        }
        let (_, answer) = self.reader.ringing(self.sides[i].app);
        let Some(window) = answer.window else { return Err(ActError::Unsure) };
        match front::keeping_front(uia::pid_of(window), || answer.press(op)) {
            None => Err(ActError::Unsure),
            Some(Ok(())) => {
                self.sides[i].ring.end(crate::agents::now_ms());
                Ok(())
            }
            Some(Err(e)) => {
                debuglog::line(format!("arama: cevaplanamadı 0x{:08x}", e.code().0));
                Err(ActError::Failed)
            }
        }
    }
}

/// Uygulamanın penceresini öne getirir; tepsideki Discord'un penceresini kendisi açar.
fn open(app: App, window: Option<windows::Win32::Foundation::HWND>) -> Result<(), ActError> {
    match window {
        Some(window) => {
            crate::win::bring_to_front_soon(window.0 as usize as u64);
            Ok(())
        }
        None if app == App::Discord && crate::win::shell_open(DISCORD_ITEM) => Ok(()),
        None => Err(ActError::Gone),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_by_default_and_needs_an_app() {
        let mut p: CallPrefs = serde_json::from_str("{}").unwrap();
        assert!(!p.wanted());
        p.on = true;
        assert!(p.wanted() && p.picked(App::Discord) && p.picked(App::Whatsapp));
        (p.discord, p.whatsapp) = (false, false);
        assert!(!p.wanted());
    }

    #[test]
    fn sides_are_in_app_order() {
        for (i, app) in APPS.into_iter().enumerate() {
            assert_eq!(app as usize, i);
        }
    }

    #[test]
    fn discord_opens_by_its_start_menu_item() {
        assert_eq!(DISCORD_ITEM.strip_prefix(r"shell:AppsFolder\"), Some("com.squirrel.Discord.Discord"));
    }

    #[test]
    fn page_words() {
        assert_eq!(serde_json::from_str::<Op>(r#""leave""#).unwrap(), Op::Leave);
        assert_eq!(serde_json::from_str::<App>(r#""whatsapp""#).unwrap(), App::Whatsapp);
        assert_eq!(serde_json::from_str::<Op>(r#""accept""#).unwrap(), Op::Accept);
        assert!(serde_json::from_str::<Op>(r#""answer""#).is_err());
        assert_eq!(serde_json::to_string(&ActError::Unsure).unwrap(), r#""unsure""#);
    }
}
