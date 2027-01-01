//! Görünüm profilleri: ada, widget, yan çentik, Dock, Başlat ve çember menünün görünümü birlikte saklanır, aralarında
//! geçilir.
//!
//! - Canlı ayarlar hep `settings.json` ve `dock.json`'dadır. Açık profilin `profiles.json`'daki kopyası yalnız geçerken,
//!   kopyalarken ve liste istenince tazelenir; her ayar değişiminde ikinci dosya yazılmaz.
//! - Hangi ayarın profile girdiği beyaz listedir (`SETTINGS`, `DOCK`): yazılmayan ayar bütün profillerde ortaktır. Ad,
//!   not, şehir, yol, hesap, izin, bildirim ve kısayol listede yoktur.
//! - Geçiş: çıkan profil canlı ayardan alınır, `pending` yazılır, ayarlar tek seferde, sonra Dock uygulanır, en son
//!   `active` yazılır. Yarıda kesilen geçiş açılışta baştan uygulanır; yoksa eski görünüm yeni profilin üstüne yazılırdı.
//! - Dosya ilk profil eklenince ya da adı değişince oluşur; o zamana kadar bugünkü görünüm "Profil 1"dir.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tauri::{AppHandle, Emitter, Manager};

use crate::lang::{tr, trf};
use crate::settings::{self, Settings};
use crate::{debuglog, dock, island, start, tray, widgets};

const FILE: &str = "profiles.json";
pub const MAX: usize = 8;
const MAX_NAME: usize = 24;
const CHANGED: &str = "profiles://changed";
/// Görünümü değişen pencereler solar (`true`) ve yeni görünümle belirir (src/lib/fade.ts; OUT_MS ile aynı).
const FADE: &str = "profiles://fade";
const FADE_OUT: Duration = Duration::from_millis(130);

/// `settings.json`'dan profile girenler.
const SETTINGS: [&str; 50] = [
    "appearance.theme",
    "appearance.surface",
    "appearance.look",
    "appearance.layout",
    "appearance.pixelTone",
    "appearance.ringTheme",
    "appearance.glass",
    "appearance.tabsHome",
    "appearance.cuteZody",
    "appearance.home.preset",
    "appearance.home.daily",
    "appearance.home.work",
    "notch.live",
    "notch.hover",
    "notch.timer",
    "notch.mode",
    "notch.ai",
    "notch.music",
    "notch.miniAi",
    "notch.miniMusic",
    "notch.miniTimer",
    "notch.minimal",
    "modules.order",
    "island.size",
    "clock.cards",
    "clock.showTime",
    "features.widgets",
    "features.widgetsEdge",
    "features.notchSide",
    "features.notchStyle",
    "features.notchY",
    "features.widgetList",
    "features.widgetPlaces",
    "features.widgetLook",
    "features.widgetsDesktop",
    "features.widgetsDrawer",
    "features.drawerScope",
    "features.drawerKind",
    "features.drawerList",
    "features.drawerPlaces",
    "features.railFace",
    "features.railAi",
    "features.railSystemFace",
    "features.railSystem",
    "features.gaugesFace",
    "features.gauges",
    "features.ringMenu",
    "start.enabled",
    "start.look",
    "start.widgets",
];

/// `dock.json`'dan profile girenler. `revision` görünüm değildir: eski sürümde saklanan profil, Dock kaydı gibi yenilenir.
const DOCK: [&str; 11] =
    ["enabled", "autoHide", "style", "size", "widgets", "looks", "zodyHere", "searchButton", "theme", "panel", "revision"];

/// Hazır profiller; arayüz de aynı dosyadan çizer (src/lib/profiles.ts).
const PRESETS: &str = include_str!("../../src/lib/profile-presets.json");
/// Hazır profil bunları değiştirmez: Windows'un çubuğu ve tuşu kendiliğinden el değiştirmesin.
#[cfg(test)]
const NEVER_PRESET: [(&str, &str); 2] = [("dock", "enabled"), ("settings", "start.enabled")];

// ───────────────────────── Beyaz liste ─────────────────────────

fn at<'a>(from: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(from, |v, key| v.get(key))
}

fn put(target: &mut Value, path: &str, value: Value) {
    let mut slot = target;
    for key in path.split('.') {
        if !slot.is_object() {
            *slot = Value::Object(Map::new());
        }
        slot = slot.as_object_mut().expect("az önce nesne yapıldı").entry(key).or_insert(Value::Null);
    }
    *slot = value;
}

/// Yalnız listedeki alanlar.
fn pick(from: &Value, paths: &[&str]) -> Value {
    let mut out = Value::Object(Map::new());
    for path in paths {
        if let Some(value) = at(from, path) {
            put(&mut out, path, value.clone());
        }
    }
    out
}

fn overlay(target: &mut Value, look: &Value, paths: &[&str]) {
    for path in paths {
        if let Some(value) = at(look, path) {
            put(target, path, value.clone());
        }
    }
}

/// Canlı kaydın üstüne profilin alanları. Profilde olmayan (eski kayıt) ya da okunamayan alan canlıdaki değeriyle kalır.
fn laid<T: Serialize + DeserializeOwned + Clone>(live: &T, look: &Value, paths: &[&str]) -> T {
    let Ok(base) = serde_json::to_value(live) else { return live.clone() };
    let mut all = base.clone();
    overlay(&mut all, look, paths);
    if let Ok(done) = serde_json::from_value(all) {
        return done;
    }
    let mut good = base;
    for path in paths {
        let mut next = good.clone();
        overlay(&mut next, look, &[path]);
        if T::deserialize(&next).is_ok() {
            good = next;
        }
    }
    serde_json::from_value(good).unwrap_or_else(|_| live.clone())
}

fn settings_look(live: &Settings) -> Value {
    serde_json::to_value(live).map(|v| pick(&v, &SETTINGS)).unwrap_or_default()
}

fn dock_look(live: &dock::DockPrefs) -> Value {
    serde_json::to_value(live).map(|v| pick(&v, &DOCK)).unwrap_or_default()
}

fn preset(id: &str) -> Option<Value> {
    serde_json::from_str::<Value>(PRESETS).ok()?.get(id).cloned()
}

// ───────────────────────── Kayıt ─────────────────────────

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub id: u32,
    pub name: String,
    settings: Value,
    dock: Value,
}

impl Profile {
    fn on_settings(&self, live: &Settings) -> Settings {
        laid(live, &self.settings, &SETTINGS)
    }

    fn on_dock(&self, live: &dock::DockPrefs) -> dock::DockPrefs {
        laid(live, &self.dock, &DOCK).renewed()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Book {
    version: u32,
    active: u32,
    /// Başlamış ama bitmemiş geçiş.
    pending: Option<u32>,
    list: Vec<Profile>,
}

impl Default for Book {
    fn default() -> Self {
        Self { version: 1, active: 1, pending: None, list: Vec::new() }
    }
}

fn clean_name(name: &str) -> String {
    let plain: String = name.chars().filter(|c| !c.is_control()).collect();
    plain.trim().chars().take(MAX_NAME).collect::<String>().trim_end().to_owned()
}

impl Book {
    fn first() -> Self {
        Self { list: vec![Profile { id: 1, name: trf!("Profil {0}", 1), ..Default::default() }], ..Self::default() }
    }

    /// Elle değiştirilmiş ya da eksik dosya: geçersiz kayıtlar atılır, listede olmayan alanlar silinir.
    fn cleaned(mut self) -> Self {
        let mut seen = Vec::new();
        self.list.retain(|p| p.id != 0 && !seen.contains(&p.id) && { seen.push(p.id); seen.len() <= MAX });
        for i in 0..self.list.len() {
            let name = clean_name(&self.list[i].name);
            self.list[i].name = if name.is_empty() { self.fresh_name() } else { name };
            self.list[i].settings = pick(&self.list[i].settings, &SETTINGS);
            self.list[i].dock = pick(&self.list[i].dock, &DOCK);
        }
        if self.list.is_empty() {
            return Self::first();
        }
        self.version = 1;
        self.pending = self.pending.filter(|id| self.get(*id).is_some());
        if self.get(self.active).is_none() {
            // Canlı görünüm hangi profilin belli değil: kimsenin üstüne yazılmasın, kendi profili olsun.
            self.active = if self.list.len() < MAX { self.push(Profile { name: self.fresh_name(), ..Default::default() }) } else { self.list[0].id };
        }
        self
    }

    fn get(&self, id: u32) -> Option<&Profile> {
        self.list.iter().find(|p| p.id == id)
    }

    fn fresh_name(&self) -> String {
        (self.list.len().max(1)..).map(|n| trf!("Profil {0}", n)).find(|name| self.list.iter().all(|p| p.name != *name)).unwrap_or_default()
    }

    fn push(&mut self, profile: Profile) -> u32 {
        let id = self.list.iter().map(|p| p.id).max().unwrap_or(0).saturating_add(1);
        self.list.push(Profile { id, ..profile });
        id
    }

    /// Açık profil canlı ayardan tazelenir.
    fn capture(&mut self, settings: Value, dock: Value) {
        let active = self.active;
        if let Some(p) = self.list.iter_mut().find(|p| p.id == active) {
            (p.settings, p.dock) = (settings, dock);
        }
    }

    /// Silinince açılacak profil: solundaki, ilkse sağındaki.
    fn neighbour(&self, id: u32) -> Option<u32> {
        let i = self.list.iter().position(|p| p.id == id)?;
        self.list.get(if i == 0 { 1 } else { i - 1 }).map(|p| p.id)
    }

    fn write(&self, path: &Path) -> std::io::Result<()> {
        settings::write_whole(path, &serde_json::to_vec_pretty(self)?)
    }
}

fn read(path: &Path) -> Book {
    let bytes = match settings::read_patiently(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Book::first(),
        Err(e) => {
            debuglog::line(format!("Profil dosyası okunamadı: {:?}", e.kind()));
            settings::set_aside(path, "profiles");
            return Book::first();
        }
    };
    match serde_json::from_slice::<Book>(&bytes) {
        Ok(book) => book.cleaned(),
        Err(e) => {
            debuglog::line(format!("Profil dosyası bozuk (satır {}, sütun {})", e.line(), e.column()));
            settings::set_aside(path, "profiles");
            Book::first()
        }
    }
}

// ───────────────────────── Uygulama ─────────────────────────

pub struct Store {
    path: PathBuf,
    book: Mutex<Book>,
    /// Son silinen: profil, yeri, açık mıydı ("Geri al").
    removed: Mutex<Option<(Profile, usize, bool)>>,
    /// Aynı anda tek iş.
    turn: Mutex<()>,
}

fn lock<T>(slot: &Mutex<T>) -> MutexGuard<'_, T> {
    slot.lock().unwrap_or_else(|p| p.into_inner())
}

/// Açılışta, modüller kurulmadan önce (`settings::init`). Yarıda kalan geçiş varsa `live` ve `dock.json` yeni profile
/// getirilir; `save` ayar dosyasını yazar.
pub fn open(dir: &Path, live: &mut Settings, save: impl FnOnce(&Settings) -> std::io::Result<()>) -> Store {
    let path = dir.join(FILE);
    let mut book = read(&path);
    if let Some(next) = book.pending.take().and_then(|id| book.get(id)).cloned() {
        *live = next.on_settings(live).sanitized();
        // Dock'un kaydı yazılamazsa çıkan profilin Dock'u yeni profile geçmesin diye geçiş bir sonraki açılışa kalır.
        let done = save(live).and_then(|()| dock::rewrite(dir, |d| next.on_dock(d)));
        book.active = next.id;
        match done.and_then(|()| book.write(&path)) {
            Ok(()) => debuglog::line("profil: yarıda kalan geçiş tamamlandı"),
            Err(e) => debuglog::line(format!("profil: yarıda kalan geçiş yazılamadı: {:?}", e.kind())),
        }
    }
    Store { path, book: Mutex::new(book), removed: Mutex::new(None), turn: Mutex::new(()) }
}

/// Ayarlar ve ada penceresine giden liste. Açık profil canlı hâliyledir.
#[derive(Clone, Debug, Serialize)]
pub struct Shown {
    pub active: u32,
    pub list: Vec<Profile>,
}

fn live_book(app: &AppHandle, store: &Store) -> Book {
    let mut book = lock(&store.book).clone();
    book.capture(settings_look(&settings::current(app)), dock_look(&dock::saved(app)));
    book
}

pub fn shown(app: &AppHandle) -> Option<Shown> {
    let book = live_book(app, &*app.try_state::<Store>()?);
    Some(Shown { active: book.active, list: book.list })
}

/// Önce disk, sonra bellek: yazılamayan değişiklik hiç olmamış sayılır.
fn commit(store: &Store, book: &Book) -> Result<(), String> {
    book.write(&store.path).map_err(|e| trf!("Profiller kaydedilemedi: {0}", e))?;
    *lock(&store.book) = book.clone();
    Ok(())
}

/// Tepsi menüsü için: açık profil ve adlar.
pub fn names(app: &AppHandle) -> (u32, Vec<(u32, String)>) {
    app.try_state::<Store>().map_or_else(Default::default, |store| {
        let book = lock(&store.book);
        (book.active, book.list.iter().map(|p| (p.id, p.name.clone())).collect())
    })
}

fn announce(app: &AppHandle) -> Result<Shown, String> {
    tray::sync_profiles(app);
    let now = shown(app).ok_or(tr("Ayarlar hazır değil."))?;
    for label in [settings::WINDOW_LABEL, island::LABEL] {
        let _ = app.emit_to(label, CHANGED, &now);
    }
    Ok(now)
}

/// Widget, Dock ve Başlat düzenlemesi biter, menü kapanır: yarım düzen yeni profile yazılmasın.
fn close_editors(app: &AppHandle) {
    let editing = widgets::editing() || dock::editing() || start::is_open();
    if !editing {
        return;
    }
    widgets::end_edit(app);
    dock::edit(app, false);
    start::start_close(true);
    // Sayfaların son kaydı gelsin.
    std::thread::sleep(Duration::from_millis(250));
}

fn wear(app: &AppHandle, p: &Profile) -> Result<(), String> {
    settings::modify(app, |s| *s = p.on_settings(s))?;
    dock::wear(app, |d| p.on_dock(d))
}

/// Görünümü değişecek pencereler.
fn changing(app: &AppHandle, to: &Profile) -> Vec<String> {
    let (s, d) = (settings::current(app), dock::saved(app));
    let (ns, nd) = (to.on_settings(&s), to.on_dock(&d));
    if s.island.motion != "full" {
        return Vec::new();
    }
    let theme = s.appearance != ns.appearance;
    let mut out = Vec::new();
    if theme || (&s.notch, &s.modules, &s.clock, s.island.size, d.enabled && d.zody_here) != (&ns.notch, &ns.modules, &ns.clock, ns.island.size, nd.enabled && nd.zody_here) {
        out.push(island::LABEL.to_owned());
    }
    if theme || s.features != ns.features {
        out.extend([widgets::LABEL, widgets::DRAWER].map(String::from));
    }
    if theme || d != nd {
        out.extend(dock::dock_labels(app));
    }
    out.retain(|label| app.get_webview_window(label).is_some());
    out
}

/// Geçiş; çağıran `turn`'ü tutar.
fn switch(app: &AppHandle, store: &Store, to: u32) -> Result<(), String> {
    close_editors(app);
    let mut book = live_book(app, store);
    if book.active == to {
        return Ok(());
    }
    let next = book.get(to).cloned().ok_or(tr("Profil bulunamadı."))?;
    let before = book.get(book.active).cloned();
    book.pending = Some(to);
    commit(store, &book)?;
    let fading = changing(app, &next);
    let fade = |out: bool| fading.iter().for_each(|label| drop(app.emit_to(label.as_str(), FADE, out)));
    if !fading.is_empty() {
        fade(true);
        std::thread::sleep(FADE_OUT);
    }
    let worn = wear(app, &next);
    if worn.is_err() {
        // Ayar ya da Dock yazılamadı: iki profil karışmasın, eskisi geri gelir.
        if let Some(Err(e)) = before.map(|p| wear(app, &p)) {
            debuglog::line(format!("profil: eski görünüm geri yazılamadı: {e}"));
        }
    } else {
        book.active = to;
    }
    fade(false);
    book.pending = None;
    if commit(store, &book).is_err() {
        // Görünüm uygulandı; dosyada `pending` kalırsa açılışta aynı geçiş bir kez daha uygulanır.
        debuglog::line("profil: geçişin sonu yazılamadı");
        *lock(&store.book) = book;
    }
    worn
}

/// Komutların ortak yolu: sıraya girer, işi yapar, sonucu yayar.
fn act(app: &AppHandle, job: impl FnOnce(&Store) -> Result<(), String>) -> Result<Shown, String> {
    let store = app.try_state::<Store>().ok_or(tr("Ayarlar hazır değil."))?;
    let _turn = lock(&store.turn);
    let done = job(&store);
    let now = announce(app);
    done.and(now)
}

/// Seçim sayacı: hızlı art arda seçimde sırada bekleyen eski seçimler atlanır, yalnız sonuncusu uygulanır.
static PICK: AtomicU64 = AtomicU64::new(0);

/// Bekler: ana iş parçacığından çağrılmaz.
pub fn switch_to(app: &AppHandle, id: u32) -> Result<Shown, String> {
    let mine = PICK.fetch_add(1, Ordering::AcqRel) + 1;
    act(app, |store| if PICK.load(Ordering::Acquire) == mine { switch(app, store, id) } else { Ok(()) })
}

async fn run(job: impl FnOnce() -> Result<Shown, String> + Send + 'static) -> Result<Shown, String> {
    tauri::async_runtime::spawn_blocking(job).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn profiles_get(app: AppHandle) -> Result<Shown, String> {
    run(move || shown(&app).ok_or_else(|| tr("Ayarlar hazır değil.").into())).await
}

#[tauri::command]
pub async fn profiles_use(app: AppHandle, id: u32) -> Result<Shown, String> {
    run(move || switch_to(&app, id)).await
}

/// Yeni profil ve ona geçiş: `copy` bir profilin, `preset` hazır bir görünümün, ikisi de yoksa şu anki görünümün kopyası.
#[tauri::command]
pub async fn profiles_add(app: AppHandle, name: String, copy: Option<u32>, preset: Option<String>) -> Result<Shown, String> {
    run(move || {
        act(&app, |store| {
            close_editors(&app);
            let mut book = live_book(&app, store);
            let id = added(&mut book, &name, copy, preset.as_deref())?;
            commit(store, &book)?;
            *lock(&store.removed) = None;
            switch(&app, store, id).inspect_err(|_| {
                book.list.retain(|p| p.id != id);
                let _ = commit(store, &book);
            })
        })
    })
    .await
}

fn added(book: &mut Book, name: &str, copy: Option<u32>, preset_id: Option<&str>) -> Result<u32, String> {
    if book.list.len() >= MAX {
        return Err(trf!("En çok {0} profil olabilir.", MAX));
    }
    let mut next = book.get(copy.unwrap_or(book.active)).cloned().ok_or(tr("Profil bulunamadı."))?;
    if let Some(id) = preset_id {
        let look = preset(id).ok_or(tr("Profil bulunamadı."))?;
        overlay(&mut next.settings, &look["settings"], &SETTINGS);
        overlay(&mut next.dock, &look["dock"], &DOCK);
    }
    next.name = clean_name(name);
    if next.name.is_empty() {
        next.name = book.fresh_name();
    }
    Ok(book.push(next))
}

#[tauri::command]
pub async fn profiles_rename(app: AppHandle, id: u32, name: String) -> Result<Shown, String> {
    run(move || {
        act(&app, |store| {
            let name = clean_name(&name);
            let mut book = live_book(&app, store);
            let p = book.list.iter_mut().find(|p| p.id == id).ok_or(tr("Profil bulunamadı."))?;
            if name.is_empty() || p.name == name {
                return Ok(());
            }
            p.name = name;
            commit(store, &book)
        })
    })
    .await
}

/// Son profil silinmez. Açık olan silinince önce yanındakine geçilir.
#[tauri::command]
pub async fn profiles_remove(app: AppHandle, id: u32) -> Result<Shown, String> {
    run(move || {
        act(&app, |store| {
            let book = lock(&store.book).clone();
            let was = book.active == id;
            let beside = book.neighbour(id).ok_or(tr("Son profil silinemez."))?;
            if was {
                switch(&app, store, beside)?;
            }
            let mut book = live_book(&app, store);
            let i = book.list.iter().position(|p| p.id == id).ok_or(tr("Profil bulunamadı."))?;
            let gone = book.list.remove(i);
            commit(store, &book)?;
            *lock(&store.removed) = Some((gone, i, was));
            Ok(())
        })
    })
    .await
}

/// Son silineni yerine koyar; açıkken silindiyse ona geri geçer.
#[tauri::command]
pub async fn profiles_restore(app: AppHandle) -> Result<Shown, String> {
    run(move || {
        act(&app, |store| {
            let Some((p, i, was)) = lock(&store.removed).clone() else { return Ok(()) };
            let mut book = live_book(&app, store);
            let id = p.id;
            book.list.insert(i.min(book.list.len()), p);
            commit(store, &book)?;
            *lock(&store.removed) = None;
            if was { switch(&app, store, id) } else { Ok(()) }
        })
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dock::DockPrefs;
    use serde_json::json;
    use std::fs;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zodyvel-profil-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn read_settings(v: Value) -> Settings {
        serde_json::from_value::<Settings>(v).unwrap().sanitized()
    }

    /// Kişisel ve ortak alanları dolu bir kayıt.
    fn mine() -> Settings {
        read_settings(json!({
            "appearance": {"theme": "orman", "layout": "pixel", "pixelTone": "candy", "name": "Gizli Ad", "glass": false, "home": {"preset": "work", "work": ["ai"]}},
            "clock": {"cards": ["note", "pc"], "showTime": false, "note": "gizli not"},
            "notch": {"minimal": true, "hover": "mini"},
            "modules": {"music": false, "order": ["pc", "ai"]},
            "island": {"size": 120, "sound": false},
            "features": {"widgets": true, "widgetsDesktop": false, "notchY": 30.5, "widgetList": ["clock"], "widgetPlaces": [{"id": "clock", "screen": "\\\\.\\DISPLAY1", "x": 24.0, "y": 40.0, "w": 200.0, "h": 120.0}],
                "weatherCity": "Gizli Şehir", "weatherLat": 1.5, "ringMenu": true, "gaugesFace": "temp"},
            "start": {"enabled": true, "look": "band", "pins": [], "widgets": {"island": [{"id": "music", "size": "m"}]}},
            "shortcuts": {"toggle": "Ctrl+Alt+J"},
            "brain": {"access": "low"}
        }))
    }

    fn profile(id: u32, s: &Settings, d: &DockPrefs) -> Profile {
        Profile { id, name: format!("P{id}"), settings: settings_look(s), dock: dock_look(d) }
    }

    fn my_dock() -> DockPrefs {
        serde_json::from_value::<DockPrefs>(json!({"enabled": true, "style": "corners", "size": "compact", "autoHide": "always", "widgets": ["music", "timer"], "looks": {"music": {"form": "mini"}}, "theme": "pixel", "panel": "cards", "zodyHere": true, "searchButton": false, "endTask": true, "screens": "all", "keepWindowsBar": true, "revision": 3})).unwrap()
    }

    #[test]
    fn every_listed_field_exists() {
        let s = serde_json::to_value(Settings::default().sanitized()).unwrap();
        for path in SETTINGS {
            assert!(at(&s, path).is_some(), "{path}");
        }
        let d = serde_json::to_value(DockPrefs::default()).unwrap();
        for path in DOCK {
            assert!(at(&d, path).is_some(), "{path}");
        }
    }

    #[test]
    fn switching_keeps_which_modules_are_open() {
        let mut live = mine();
        let other = profile(2, &Settings::default().sanitized(), &my_dock());
        (live.modules.today, live.modules.todos) = (true, Some(false));
        let next = other.on_settings(&live).sanitized();
        assert!(next.modules.today && !next.modules.todos_on() && next.modules.todo_list_on());
        let back = profile(1, &live, &my_dock()).on_settings(&next).sanitized();
        assert_eq!(serde_json::to_value(&back).unwrap(), serde_json::to_value(live.sanitized()).unwrap(), "gidip gelince hiçbir ayar değişmez");
    }

    #[test]
    fn profile_holds_no_personal_or_shared_setting() {
        let text = serde_json::to_string(&profile(1, &mine(), &my_dock())).unwrap();
        for word in ["Gizli", "gizli", "weatherCity", "weatherLat", "weatherLon", "pins", "projects", "note\":", "shortcuts", "brain", "sound", "endTask", "screens", "keepWindowsBar"] {
            assert!(!text.contains(word), "{word}");
        }
    }

    #[test]
    fn shared_settings_stay_and_round_trip_is_exact() {
        let (a, da) = (mine(), my_dock());
        let b = Settings::default().sanitized();
        let (pa, pb) = (profile(1, &a, &da), profile(2, &b, &DockPrefs::default()));
        let on_b = pb.on_settings(&a).sanitized();
        assert_eq!((on_b.appearance.layout.as_str(), on_b.features.widgets, on_b.start.enabled, on_b.island.size), ("tabs", false, false, 100));
        assert_eq!((on_b.appearance.name.as_str(), on_b.clock.note.as_str(), on_b.features.weather_city.as_str()), ("Gizli Ad", "gizli not", "Gizli Şehir"));
        assert_eq!((&on_b.modules.music, &on_b.shortcuts, &on_b.brain, on_b.island.sound, &on_b.start.pins), (&a.modules.music, &a.shortcuts, &a.brain, false, &a.start.pins));
        assert_eq!(settings_look(&on_b), pb.settings);
        assert_eq!(pa.on_settings(&on_b).sanitized(), a, "geri dönünce birebir aynı");
        let dock_b = pb.on_dock(&da);
        assert!(!dock_b.enabled && dock_b.end_task && dock_b.keep_windows_bar && dock_b.screens == da.screens);
        assert_eq!(pa.on_dock(&dock_b), da);
    }

    #[test]
    fn missing_and_unreadable_fields_keep_the_live_value() {
        let live = mine();
        let old = Profile { settings: json!({"appearance": {"theme": "gul", "glass": "evet"}, "island": {"size": "büyük"}}), dock: json!({"style": "?", "size": "large"}), ..Default::default() };
        let next = old.on_settings(&live);
        assert_eq!((next.appearance.theme.as_str(), next.appearance.glass, next.island.size), ("gul", false, 120));
        assert_eq!(Settings { appearance: live.appearance.clone(), ..next }, live);
        let d = old.on_dock(&my_dock());
        assert_eq!(DockPrefs { size: my_dock().size, ..d }, my_dock());
        assert_ne!(old.on_dock(&my_dock()).size, my_dock().size);
    }

    #[test]
    fn old_dock_look_is_renewed_like_the_dock_file() {
        let old = Profile { dock: json!({"looks": {"water": {"form": "", "act": true}}, "revision": 2}), ..Default::default() };
        assert!(!old.on_dock(&my_dock()).looks["water"].act);
    }

    #[test]
    fn interrupted_switch_is_finished_at_startup() {
        let dir = folder("yarim");
        let (a, da) = (mine(), my_dock());
        let book = Book { active: 1, pending: Some(2), list: vec![profile(1, &a, &da), profile(2, &Settings::default().sanitized(), &DockPrefs::default())], ..Default::default() };
        book.write(&dir.join(FILE)).unwrap();
        fs::write(dir.join("dock.json"), serde_json::to_vec(&da).unwrap()).unwrap();
        let mut live = a.clone();
        let mut saved = None;
        let store = open(&dir, &mut live, |s| {
            saved = Some(s.clone());
            Ok(())
        });
        assert_eq!((live.appearance.layout.as_str(), live.appearance.name.as_str()), ("tabs", "Gizli Ad"));
        assert_eq!(saved.as_ref(), Some(&live));
        let now = lock(&store.book).clone();
        assert_eq!((now.active, now.pending), (2, None));
        assert_eq!(read(&dir.join(FILE)), now);
        assert_eq!(now.get(1), book.get(1), "çıkan profil bozulmaz");
        let d: DockPrefs = serde_json::from_slice(&fs::read(dir.join("dock.json")).unwrap()).unwrap();
        assert!(!d.enabled && d.end_task);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn unsaved_recovery_is_tried_again() {
        let dir = folder("tekrar");
        let book = Book { active: 1, pending: Some(2), list: vec![profile(1, &mine(), &my_dock()), profile(2, &Settings::default().sanitized(), &DockPrefs::default())], ..Default::default() };
        book.write(&dir.join(FILE)).unwrap();
        let store = open(&dir, &mut mine(), |_| Err(std::io::ErrorKind::PermissionDenied.into()));
        assert_eq!(lock(&store.book).active, 2, "bellekteki görünüm yeni profilindir");
        assert_eq!(read(&dir.join(FILE)).pending, Some(2));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn nothing_is_written_until_there_is_a_second_profile() {
        let dir = folder("ilk");
        let mut live = mine();
        let store = open(&dir, &mut live, |_| panic!("ayar yazılmaz"));
        assert_eq!(live, mine());
        assert_eq!(lock(&store.book).list.iter().map(|p| (p.id, p.name.as_str())).collect::<Vec<_>>(), [(1, "Profil 1")]);
        assert!(fs::read_dir(&dir).unwrap().next().is_none());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn broken_file_is_set_aside() {
        let dir = folder("bozuk");
        fs::write(dir.join(FILE), b"{\"version\":1,\"list\":[").unwrap();
        assert_eq!(read(&dir.join(FILE)), Book::first());
        assert!(dir.join("profiles.bozuk-1.json").exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn hand_edited_file_is_cleaned() {
        let book: Book = serde_json::from_value(json!({"active": 9, "pending": 7, "list": [
            {"id": 0, "name": "sıfır"}, {"id": 2, "name": " \u{7}Oyun ", "settings": {"clock": {"note": "x", "showTime": true}, "brain": {"access": "mid"}}, "dock": {"endTask": true}}, {"id": 2, "name": "tekrar"}, {"id": 3, "name": ""}
        ]}))
        .unwrap();
        let book = book.cleaned();
        assert_eq!(book.list.iter().map(|p| (p.id, p.name.as_str())).collect::<Vec<_>>(), [(2, "Oyun"), (3, "Profil 2"), (4, "Profil 3")]);
        assert_eq!((book.active, book.pending), (4, None), "canlı görünüm kimsenin üstüne yazılmaz");
        assert_eq!((&book.list[0].settings, &book.list[0].dock), (&json!({"clock": {"showTime": true}}), &json!({})));
        assert_eq!(Book { list: Vec::new(), ..book }.cleaned(), Book::first());
    }

    #[test]
    fn adding_copies_and_limits() {
        let mut book = Book::first();
        book.capture(settings_look(&mine()), dock_look(&my_dock()));
        let id = added(&mut book, "  ", None, None).unwrap();
        assert_eq!((id, book.get(id).unwrap().name.as_str()), (2, "Profil 2"));
        assert_eq!(book.get(2).unwrap().settings, book.get(1).unwrap().settings);
        assert!(added(&mut book, "x", Some(40), None).is_err() && added(&mut book, "x", None, Some("yok")).is_err());
        while book.list.len() < MAX {
            added(&mut book, "çok uzun bir profil adı yirmi dördü geçer", Some(1), None).unwrap();
        }
        assert!(book.list.iter().all(|p| p.name.chars().count() <= MAX_NAME));
        assert!(added(&mut book, "x", None, None).is_err());
    }

    #[test]
    fn presets_fit_the_settings_and_leave_dock_and_windows_key_alone() {
        let all: Map<String, Value> = serde_json::from_str(PRESETS).unwrap();
        assert_eq!(all.len(), 4);
        for (id, look) in &all {
            for (part, path) in NEVER_PRESET {
                assert!(at(&look[part], path).is_none(), "{id}: {path}");
            }
            assert_eq!(pick(&look["settings"], &SETTINGS), look["settings"], "{id}: listede olmayan alan");
            assert_eq!(pick(&look["dock"], &DOCK), look["dock"], "{id}: listede olmayan alan");
            for (live, d) in [(mine(), my_dock()), (Settings::default().sanitized(), DockPrefs::default())] {
                let mut book = Book::first();
                book.capture(settings_look(&live), dock_look(&d));
                added(&mut book, id, None, Some(id)).unwrap();
                let p = book.get(2).unwrap();
                let (s, nd) = (p.on_settings(&live).sanitized(), p.on_dock(&d));
                // Her değer geçerli: temizlik hiçbirini geri çevirmez.
                let mut want = settings_look(&s);
                overlay(&mut want, &look["settings"], &SETTINGS);
                assert_eq!(settings_look(&s), want, "{id}");
                let mut want = dock_look(&nd);
                overlay(&mut want, &look["dock"], &DOCK);
                assert_eq!(dock_look(&nd), want, "{id}");
                assert_eq!((s.start.enabled, nd.enabled), (live.start.enabled, d.enabled), "{id}");
            }
        }
    }

    #[test]
    fn removing_opens_the_one_beside_it() {
        let mut book = Book::first();
        assert_eq!(book.neighbour(1), None, "son profil silinmez");
        for _ in 0..2 {
            added(&mut book, "", None, None).unwrap();
        }
        assert_eq!((book.neighbour(1), book.neighbour(2), book.neighbour(3)), (Some(2), Some(1), Some(2)));
        assert_eq!(book.neighbour(9), None);
    }
}
