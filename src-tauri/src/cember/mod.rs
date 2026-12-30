//! Çember menü (varsayılan kapalı): kısayolla imlecin yerinde açılan dilimli yuvarlak. Kısa basınca açık kalır; basılı
//! tutup öğeye gidip bırakınca seçilir.
//!
//! - Kapalıyken kısayol, pencere, iş parçacığı ve liste yok (`configure`). Kısayol `shortcuts.rs`'te, kanca yok.
//! - Liste ayar klasöründeki `ring.json`'dan okunur (`ring-core` doğrular). Dosya yoksa ilk açılışta sabitlenen
//!   uygulamalar ve dört klasörle yazılır. Var olan dosyaya yalnız Zodyvel'in kendi öğeleri bir kez eklenir.
//! - Oturumlar, Projeler ve İstemler (`live.rs`) her açılışta, ilk kareden sonra okunur ve kapanınca bırakılır.
//! - Arayüz yol, adres ya da uygulama kimliği görmez; yalnız listedeki öğenin kimliğini verir, başka kimlik açılmaz.
//! - Liste yalnız Ayarlar › Çember menü'den düzenlenir (`edit.rs`); menünün kendisinde düzenleme yok.
//! - Öğe adları ve yollar günlüğe yazılmaz. Menü ağa çıkmaz.

pub mod edit;
mod list;
mod live;
mod menu;

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use ring_core::list::{Kind, List, View};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::agents::Brief;
use crate::dock::icons;
use crate::lang::tr;
use crate::start::apps::{FOLDER, blocking};
use crate::{ask, launcher, settings, win};

pub use live::offered;
use live::Live;
use menu::{Msg, Opening};

const LABEL: &str = "cember";
/// Zodyvel açılırken pencere hemen kurulmaz, adanın açılışını yavaşlatmasın; kısayola basılırsa beklemez.
const START_DELAY: Duration = Duration::from_secs(5);
/// Ayardan açılınca: az önce kapatıldıysa eski pencere bu arada kalkmış olur.
const TOGGLE_DELAY: Duration = Duration::from_millis(400);

struct Shown {
    list: List,
    /// `ring.json` okunamadı; bilgisayardan kurulan liste gösteriliyor.
    broken: bool,
}

static RUNNING: Mutex<Option<Sender<Msg>>> = Mutex::new(None);
static CONTENT: Mutex<Option<Shown>> = Mutex::new(None);
static OPENING: Mutex<Option<Opening>> = Mutex::new(None);
/// Açık menünün oturum, proje ve istemleri; kapalıyken yok.
static LIVE: Mutex<Option<Live>> = Mutex::new(None);
/// Her okumanın kuşağı ayrıdır: eski listenin kimliği yenisinde bir şey açmaz.
static GENERATION: AtomicU32 = AtomicU32::new(1);

fn lock<T>(slot: &'static Mutex<T>) -> MutexGuard<'static, T> {
    slot.lock().unwrap_or_else(|p| p.into_inner())
}

pub fn init(app: &AppHandle, enabled: bool) {
    set(app, enabled, START_DELAY);
}

/// Ayar değişti: açılınca iş parçacığı kurulur, kapanınca biter ve pencere yok edilir.
pub fn configure(app: &AppHandle, enabled: bool) {
    set(app, enabled, TOGGLE_DELAY);
}

fn set(app: &AppHandle, enabled: bool, delay: Duration) {
    let mut running = lock(&RUNNING);
    if !enabled {
        if let Some(tx) = running.take() {
            let _ = tx.send(Msg::Quit);
        }
        *lock(&CONTENT) = None;
        *lock(&OPENING) = None;
        *lock(&LIVE) = None;
        edit::close();
        return;
    }
    if running.is_some() {
        return;
    }
    let (tx, rx) = channel();
    let menu = menu::Menu::new(app.clone(), tx.clone(), Instant::now() + delay);
    if std::thread::Builder::new().name("zodyvel-cember".into()).spawn(move || menu.run(rx)).is_ok() {
        *running = Some(tx);
    }
}

fn send(msg: Msg) {
    if let Some(tx) = lock(&RUNNING).as_ref() {
        let _ = tx.send(msg);
    }
}

/// Görünecek dilimler değişti (`offered`): liste yeniden okunur.
pub fn reload() {
    send(Msg::Reload);
}

/// Kısayola basıldı. `at`: basıldığı an, `vk`: birleşimin asıl tuşu (bırakıldığı an ona bakılarak anlaşılır).
pub fn key(at: Instant, vk: u16) {
    send(Msg::Key { at, vk });
}

/// Listeyi okur. Modül bu sırada kapandıysa saklanmaz.
fn load(app: &AppHandle) {
    let shown = list::load(app, GENERATION.fetch_add(1, Ordering::Relaxed));
    let running = lock(&RUNNING);
    if running.is_some() {
        *lock(&CONTENT) = shown;
    }
}

#[derive(Serialize)]
struct ContentView<'a> {
    items: Vec<View<'a>>,
    broken: bool,
}

/// Listenin arayüze giden hâli.
#[tauri::command]
pub fn cember_content() -> Option<serde_json::Value> {
    let content = lock(&CONTENT);
    let shown = content.as_ref()?;
    serde_json::to_value(ContentView { items: shown.list.view(), broken: shown.broken }).ok()
}

/// Sayfa yüklenirken açılan menünün yeri (olayı kaçırmış olabilir).
#[tauri::command]
pub fn cember_opening() -> Option<Opening> {
    *lock(&OPENING)
}

/// Açık menünün oturum, proje ve istemleri. Arayüz ilk kareyi çizdikten sonra ister; menü o arada kapandıysa yok.
#[tauri::command]
pub async fn cember_live(app: AppHandle, turn: u32) -> Option<live::Content> {
    // Kapanış `OPENING`'i önce, `LIVE`'ı sonra boşaltır: kilit bırakılmadan bakıldığı için kapanmış menüde bir şey kalmaz.
    let mut slot = lock(&LIVE);
    if lock(&OPENING).as_ref().is_none_or(|o| o.turn() != turn) {
        return None;
    }
    let slices = lock(&CONTENT).as_ref()?.list.actions();
    let (content, live) = live::build(&app, turn, slices);
    *slot = Some(live);
    Some(content)
}

/// Oturumlar değişti. Yalnız menü açıkken iş yapar: dilimler yerinde kalır, değişen durum noktası gider.
pub(crate) fn agents_changed(app: &AppHandle, sessions: impl FnOnce() -> Vec<Brief>) {
    if let Some(change) = lock(&LIVE).as_mut().and_then(|live| live.changed(&sessions())) {
        let _ = app.emit_to(LABEL, "cember://status", change);
    }
}

#[tauri::command]
pub fn cember_close(restore: bool) {
    send(Msg::Close { restore });
}

/// Açılışın ilk karesi çizildi (yalnız ölçüm).
#[tauri::command]
pub fn cember_frame(turn: u32) {
    send(Msg::Frame { turn, at: Instant::now() });
}

fn kind_of(id: &str) -> Option<Kind> {
    lock(&CONTENT).as_ref()?.list.find(id).map(|item| item.kind.clone())
}

/// Uygulama öğesinin kendi simgesi. Burada saklanmaz, arayüz pencere yaşadıkça tutar.
#[tauri::command]
pub async fn cember_icon(id: String) -> Result<Option<String>, String> {
    let Some(kind) = kind_of(&id) else { return Ok(None) };
    blocking(move || own_icon(&kind)).await
}

/// Uygulamanın Windows'taki simgesi; başka türde ve ağdaki programda yok.
fn own_icon(kind: &Kind) -> Option<String> {
    match kind {
        Kind::Installed(app) => icons::item_icon_fresh(&format!("{FOLDER}{app}")),
        Kind::App(place) => icons::item_icon_fresh(&list::resolve(place).filter(|path| !list::on_network(path))?.to_string_lossy()),
        _ => None,
    }
}

/// Seçilen öğeyi açar ve menüyü kapatır. Hata metni menünün ortasında görünür.
#[tauri::command]
pub async fn cember_pick(app: AppHandle, id: String) -> Result<(), String> {
    let target = lock(&LIVE).as_ref().and_then(|live| live.target(&id));
    if let Some(target) = target {
        let restore = live::pick(&app, target).await?;
        send(Msg::Close { restore });
        return Ok(());
    }
    let kind = kind_of(&id).ok_or(tr("Uygulama bulunamadı."))?;
    if matches!(&kind, Kind::Action(name) if name == live::ASK) {
        if !settings::current(&app).features.ask_bar {
            return Err(tr("Zody'ye sor kapalı.").into());
        }
        let previous = lock(&OPENING).as_ref().and_then(|o| o.previous);
        // Odağı çubuk alır, menü odağını kaybedince kapanır.
        blocking(move || ask::open_from_menu(&app, previous)).await?;
    } else if matches!(&kind, Kind::Action(name) if name == live::CONTROL) {
        settings::open_window(&app);
    } else {
        blocking(move || open(&kind)).await??;
    }
    send(Msg::Close { restore: false });
    Ok(())
}

fn open(kind: &Kind) -> Result<(), String> {
    let done = |ok: bool, error: &'static str| if ok { Ok(()) } else { Err(error.to_owned()) };
    match kind {
        Kind::Installed(app) => done(win::shell_open(&format!("{FOLDER}{app}")), tr("Uygulama açılamadı.")),
        Kind::App(place) => {
            // Mağaza uygulamalarının takma adı (wt.exe) özel bir bağlantıdır; hedefi izlenmeden varlığına bakılır.
            let there = |path: &std::path::Path| !list::on_network(path) && path.symlink_metadata().is_ok_and(|m| !m.is_dir());
            let path = list::resolve(place).filter(|path| there(path)).ok_or(tr("Uygulama bulunamadı."))?;
            done(win::shell_open(&path.to_string_lossy()), tr("Uygulama açılamadı."))
        }
        Kind::File(place) => {
            let path = list::resolve(place).filter(|path| !list::on_network(path) && path.exists()).ok_or(tr("Dosya artık yerinde değil."))?;
            done(win::shell_open(&path.to_string_lossy()), tr("Dosya açılamadı."))
        }
        Kind::Web(url) => launcher::open_address(url),
        // Kategorilerin kendisi bir şey açmaz.
        Kind::Action(_) | Kind::Group(_) => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn names_and_paths_never_reach_the_log() {
        for source in [include_str!("mod.rs"), include_str!("edit.rs"), include_str!("list.rs"), include_str!("live.rs"), include_str!("menu.rs")] {
            let code = source.split("#[cfg(test)]").next().unwrap();
            for line in code.lines().filter(|l| l.contains("debuglog::line")) {
                for word in ["path", "name", "url", "id", "{:?}"] {
                    assert!(!line.contains(word), "{line}");
                }
            }
        }
    }
}
