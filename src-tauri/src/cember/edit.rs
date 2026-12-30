//! Ayarlar › Çember menü'nün düzenleyicisi: listeyi arayüze verir, yeni hâlini `ring.json`'a yazar.
//!
//! - Yalnız sayfa açıkken bellekte durur (`Editor`); sayfa ya da pencere kapanınca, modül kapatılınca bırakılır.
//! - Arayüz yol, adres ya da uygulama kimliği görmez. Her satıra bir anahtar verilir; kayıtta anahtar, ad ve görünüş
//!   döner, satırın hedefi buradaki kopyadan yazılır. Bilinmeyen anahtar kaydı durdurur.
//! - Okuyamadığımız satırlar (daha yeni sürümün türü, sınırı aşan öğe) ve kapalı özelliğin dilimi gösterilmez ama
//!   dosyada, listenin sonunda kalır. Düzenleyicideki halka böylece açılan menünün aynısıdır.
//! - Bozuk dosyanın üstüne yazılmadan önce kopyası alınır (`ring.bozuk-1.json`).

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use ring_core::list::{self as core, Item, Kind, List, MAX_ITEMS, MAX_SUB, Place};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, DragDropEvent, Emitter, Manager};

use super::list::{self, ACTIONS, APP_COLOR, FILES_COLOR};
use super::{live, lock, own_icon};
use crate::dock::icons;
use crate::lang::tr;
use crate::debuglog;
use crate::settings::{self, WINDOW_LABEL};
use crate::start::apps::{self, blocking};
use crate::win;

const WEB_COLOR: &str = "#62e0d0";
const PICTURES: [&str; 8] = ["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "avif"];

static EDIT: Mutex<Option<Editor>> = Mutex::new(None);
static SESSION: AtomicU32 = AtomicU32::new(1);

struct Editor {
    session: u32,
    /// Dosyanın kökü: sürüm ve sunulmuş işlevler olduğu gibi geri yazılır.
    root: Value,
    /// Arayüze verilen her satır, anahtarıyla. Çıkarılan da durur: geri alınabilir.
    rows: HashMap<String, Value>,
    /// Gösterilemeyen satırlar.
    kept: Vec<Value>,
    /// Aynı hedefi gösteren satırların ortak numarası.
    same: HashMap<String, u32>,
    offered: Vec<&'static str>,
    /// Dosyanın bildiğimiz son hâli; değiştiyse üstüne yazılmaz.
    text: Option<String>,
    broken: bool,
}

/// Arayüzün gördüğü öğe; listedeki de eklenebilecek olan da budur.
#[derive(Clone, Debug, Serialize)]
pub struct Source {
    key: String,
    /// Aynı uygulama, dosya ya da işlevde aynı sayı ("zaten halkada").
    same: u32,
    kind: &'static str,
    name: String,
    /// Aynı adlı uygulamaları ayıran bilgi.
    note: String,
    icon: String,
    color: String,
    /// Kendi simgesi yerine çizim gösteriliyor.
    drawn: bool,
    /// Bağlı olduğu modül kapalı.
    closed: bool,
    items: Option<Vec<Source>>,
}

#[derive(Serialize)]
pub struct View {
    session: u32,
    items: Vec<Source>,
    /// `ring.json` okunamadı; bilgisayardan kurulan liste gösteriliyor.
    broken: bool,
    own: Vec<Source>,
    folders: Vec<Source>,
}

/// Kaydedilecek öğe. `key` yoksa yeni kategoridir.
#[derive(Deserialize)]
pub struct Entry {
    key: Option<String>,
    name: String,
    icon: String,
    color: String,
    #[serde(default)]
    drawn: bool,
    items: Option<Vec<Entry>>,
}

fn is_folder(place: &Place) -> bool {
    place.rest.is_empty() || list::resolve(place).is_some_and(|path| !list::on_network(&path) && path.is_dir())
}

/// İçini Zodyvel'in doldurduğu işlev: yalnız ilk halkada durur.
fn fills_itself(item: &Item) -> bool {
    matches!(&item.kind, Kind::Action(name) if live::fills(name))
}

/// Simge adı ve renk: yalnız harf, rakam, `-` ve `#`. Biçimi okurken `ring-core` denetler.
fn plain(text: &str) -> bool {
    (1..=32).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'#')
}

fn failed() -> String {
    tr("Liste kaydedilemedi.").into()
}

impl Editor {
    fn new(root: Value, offered: Vec<&'static str>, text: Option<String>, broken: bool) -> Self {
        let session = SESSION.fetch_add(1, Ordering::Relaxed);
        Self { session, root, rows: HashMap::new(), kept: Vec::new(), same: HashMap::new(), offered, text, broken }
    }

    fn source(&mut self, raw: &Value, parent: Option<&str>) -> Option<Source> {
        let item = core::row(raw, parent, &ACTIONS).filter(|it| parent.is_none() || !fills_itself(it))?;
        let mut raw = raw.clone();
        let mut items = None;
        if matches!(item.kind, Kind::Group(_)) {
            let rows = raw["items"].as_array().cloned().unwrap_or_default();
            let (inside, left) = self.sources(&rows, Some(&item.color), MAX_SUB);
            raw["items"] = left.into();
            items = Some(inside);
        }
        let kind = match &item.kind {
            Kind::Action(_) if fills_itself(&item) => "auto",
            Kind::Action(_) => "action",
            Kind::Installed(_) | Kind::App(_) => "app",
            Kind::File(place) if is_folder(place) => "folder",
            Kind::File(_) => "file",
            Kind::Web(_) => "web",
            Kind::Group(_) => "group",
        };
        let closed = matches!(&item.kind, Kind::Action(name) if !self.offered.contains(&name.as_str()));
        let key = format!("k{}", self.rows.len());
        let target = raw.get("id").or_else(|| raw.get("target")).and_then(Value::as_str).map_or_else(|| key.clone(), str::to_lowercase);
        let next = self.same.len() as u32;
        let same = *self.same.entry(target).or_insert(next);
        self.rows.insert(key.clone(), raw);
        Some(Source { key, same, kind, name: item.name, note: String::new(), icon: item.icon, color: item.color, drawn: item.drawn, closed, items })
    }

    /// Gösterilebilen satırlar (en çok `max`) ve kalanlar.
    fn sources(&mut self, rows: &[Value], parent: Option<&str>, max: usize) -> (Vec<Source>, Vec<Value>) {
        let (mut out, mut left) = (Vec::new(), Vec::new());
        for row in rows {
            let shown = if out.len() < max { self.source(row, parent).filter(|s| !s.closed) } else { None };
            match shown {
                Some(source) => out.push(source),
                None => left.push(row.clone()),
            }
        }
        (out, left)
    }

    /// Eklenebilecekler; kapalı özellik de görünür, eklenemez.
    fn all(&mut self, rows: &[Value]) -> Vec<Source> {
        rows.iter().filter_map(|row| self.source(row, None)).collect()
    }

    fn row(&self, entry: &Entry, parent: Option<&str>) -> Result<Value, String> {
        let mut raw = match &entry.key {
            Some(key) => self.rows.get(key).cloned().ok_or_else(failed)?,
            None => json!({ "type": "group", "name": tr("Yeni kategori"), "items": [] }),
        };
        let group = raw["type"] == "group";
        if group != entry.items.is_some() || (group && parent.is_some()) {
            return Err(failed());
        }
        if !entry.name.trim().is_empty() {
            raw["name"] = entry.name.trim().into();
        }
        for (field, value) in [("icon", &entry.icon), ("color", &entry.color)] {
            if plain(value) {
                raw[field] = value.as_str().into();
            }
        }
        if entry.drawn {
            raw["drawn"] = true.into();
        } else if let Some(o) = raw.as_object_mut() {
            o.remove("drawn");
        }
        if let Some(items) = &entry.items {
            if items.len() > MAX_SUB {
                return Err(failed());
            }
            let mut rows = items.iter().map(|it| self.row(it, Some(&entry.color))).collect::<Result<Vec<_>, _>>()?;
            rows.extend(raw["items"].as_array().cloned().unwrap_or_default());
            raw["items"] = rows.into();
        }
        let item = core::row(&raw, parent, &ACTIONS).ok_or_else(failed)?;
        if parent.is_some() && fills_itself(&item) { Err(failed()) } else { Ok(raw) }
    }

    /// Dosyanın yeni içeriği. Menünün açamayacağı liste yazılmaz.
    fn build(&self, entries: &[Entry]) -> Result<Value, String> {
        if entries.len() > MAX_ITEMS {
            return Err(failed());
        }
        let mut rows = entries.iter().map(|it| self.row(it, None)).collect::<Result<Vec<_>, _>>()?;
        rows.extend(self.kept.iter().cloned());
        let mut root = self.root.clone();
        root["items"] = rows.into();
        List::parse(&root.to_string(), 0, &ACTIONS).map_err(|_| failed())?;
        Ok(root)
    }
}

/// Dosya, klasör ya da programın satırı.
fn path_row(path: &Path) -> Result<Value, String> {
    if list::on_network(path) {
        return Err(tr("Ağdaki dosya ve klasörler eklenemez.").into());
    }
    let folder = path.is_dir();
    if !folder && !path.exists() {
        return Err(tr("Dosya artık yerinde değil.").into());
    }
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let program = !folder && matches!(ext.as_str(), "exe" | "lnk");
    let part = if program { path.file_stem() } else { path.file_name() };
    let plain_name = || part.unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
    // Klasörün Windows'ta görünen adı ("Belgeler"); dosyada uzantı görünsün.
    let _com = icons::com();
    let name = if folder { icons::display_name(&path.to_string_lossy()).unwrap_or_else(plain_name) } else { plain_name() };
    let (kind, icon, color) = match ext.as_str() {
        _ if folder => ("file", "folder", FILES_COLOR),
        _ if program => ("app", "box", APP_COLOR),
        ext if PICTURES.contains(&ext) => ("file", "img", FILES_COLOR),
        _ => ("file", "file", FILES_COLOR),
    };
    let row = json!({ "type": kind, "name": name, "icon": icon, "color": color, "target": path.to_string_lossy() });
    if core::row(&row, None, &ACTIONS).is_some() { Ok(row) } else { Err(tr("Bu tür dosya eklenemez.").into()) }
}

/// Yazılan adresin satırı. Şema yazılmadıysa https (kendi bilgisayarında http).
fn web_row(address: &str) -> Option<Value> {
    let text = address.trim();
    let local = |host: &str| host == "localhost" || host.starts_with("localhost:") || host == "127.0.0.1" || host.starts_with("127.0.0.1:");
    let host_of = |rest: &str| rest.split(['/', '?', '#']).next().unwrap_or("").to_lowercase();
    let url = match text.split_once("://") {
        Some((scheme, rest)) => format!("{}://{rest}", scheme.to_lowercase()),
        None => format!("{}://{text}", if local(&host_of(text)) { "http" } else { "https" }),
    };
    let host = host_of(url.split_once("://")?.1);
    if !local(&host) && !host.split_once('.').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty()) {
        return None;
    }
    let name = host.strip_prefix("www.").unwrap_or(&host);
    let row = json!({ "type": "web", "name": name, "icon": "globe", "color": WEB_COLOR, "target": url });
    core::row(&row, None, &ACTIONS).is_some().then_some(row)
}

/// Açık düzenleyiciyle iş yapar; sayfa bu arada kapandıysa hata.
fn with<T>(job: impl FnOnce(&mut Editor) -> T) -> Result<T, String> {
    lock(&EDIT).as_mut().map(job).ok_or_else(|| tr("Çember menü kapalı.").into())
}

fn add(raw: &Value) -> Result<Source, String> {
    with(|editor| editor.source(raw, None))?.ok_or_else(failed)
}

/// Sayfa kapandı, pencere kapandı ya da modül kapatıldı.
pub fn close() {
    *lock(&EDIT) = None;
}

fn open(app: &AppHandle) -> Option<View> {
    let (_, root, broken) = list::load_all(app, 0)?;
    let text = list::path(app).and_then(|path| list::text(&path));
    let mut editor = Editor::new(root, live::offered(&settings::current(app)), text, broken);
    let rows = editor.root["items"].as_array().cloned().unwrap_or_default();
    let (items, kept) = editor.sources(&rows, None, MAX_ITEMS);
    editor.kept = kept;
    let own = editor.all(&list::own_rows());
    let ready = list::folder_rows();
    let mut folders = editor.all(&ready);
    // Hazır "Dosyalar" kategorisi: tek seçimle, içindeki klasörlerle eklenir.
    if !ready.is_empty() {
        folders.extend(editor.all(&[list::files_row(ready)]));
    }
    let view = View { session: editor.session, items, broken, own, folders };
    *lock(&EDIT) = Some(editor);
    Some(view)
}

/// Listeyi düzenlemeye açar.
#[tauri::command]
pub async fn cember_edit_open(app: AppHandle) -> Result<View, String> {
    if !settings::current(&app).features.ring_menu {
        return Err(tr("Çember menü kapalı.").into());
    }
    blocking(move || open(&app)).await?.ok_or_else(|| tr("Liste okunamadı.").into())
}

/// Eklenebilecek uygulamalar; Windows'un listesi okunduğu için ayrıca istenir.
#[tauri::command]
pub async fn cember_edit_apps() -> Result<Vec<Source>, String> {
    with(|_| ())?;
    let apps = blocking(apps::read).await?;
    with(|editor| {
        let one = |a: apps::App| {
            let raw = json!({ "type": "app", "name": a.name, "icon": "box", "color": APP_COLOR, "id": a.id });
            Some(Source { note: a.note, ..editor.source(&raw, None)? })
        };
        apps.into_iter().filter_map(one).collect()
    })
}

/// Uygulamanın kendi simgesi. Burada saklanmaz.
#[tauri::command]
pub async fn cember_edit_icon(key: String) -> Result<Option<String>, String> {
    let item = with(|editor| editor.rows.get(&key).and_then(|raw| core::row(raw, None, &ACTIONS)))?;
    let Some(item) = item else { return Ok(None) };
    blocking(move || own_icon(&item.kind)).await
}

/// Windows'un dosya ya da klasör seçicisi. Vazgeçilirse None.
#[tauri::command]
pub async fn cember_edit_pick(app: AppHandle, folder: bool) -> Result<Option<Source>, String> {
    with(|_| ())?;
    let owner = app.get_webview_window(WINDOW_LABEL).and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize);
    let row = blocking(move || {
        let title = tr("Çember menüye ekle");
        let path = if folder { win::pick_folder(owner, title) } else { win::pick_file(owner, title) };
        path.map(|path| path_row(Path::new(&path))).transpose()
    })
    .await??;
    row.map(|row| add(&row)).transpose()
}

/// Yazılan web adresi.
#[tauri::command]
pub fn cember_edit_web(address: String) -> Result<Source, String> {
    add(&web_row(&address).ok_or(tr("Geçerli bir web adresi yaz, örneğin ornek.com"))?)
}

/// Önerilen düzen; kaydedilmez, arayüz listeyi değiştirince yazar.
#[tauri::command]
pub async fn cember_edit_first(app: AppHandle) -> Result<Vec<Source>, String> {
    with(|_| ())?;
    let first = blocking(move || list::first_here(&app)).await?;
    with(|editor| editor.sources(first["items"].as_array().map_or(&[][..], Vec::as_slice), None, MAX_ITEMS).0)
}

/// Yeni listeyi yazar; açık menü bir sonraki açılışta onu gösterir.
#[tauri::command]
pub async fn cember_edit_save(app: AppHandle, items: Vec<Entry>) -> Result<(), String> {
    let saved = blocking(move || save(&app, &items)).await?;
    debuglog::line(if saved.is_ok() { "çember menü: düzen kaydedildi" } else { "çember menü: düzen kaydedilemedi" });
    saved
}

fn save(app: &AppHandle, items: &[Entry]) -> Result<(), String> {
    with(|editor| {
        let path = list::path(app).ok_or_else(failed)?;
        if list::text(&path) != editor.text {
            return Err(tr("Liste dosyası başka bir yerden değişti, yeniden okundu.").into());
        }
        let value = editor.build(items)?;
        if editor.broken {
            settings::set_aside(&path, "ring");
        }
        if !list::write(&path, &value) {
            return Err(failed());
        }
        editor.broken = false;
        editor.text = list::text(&path);
        Ok(())
    })??;
    super::reload();
    Ok(())
}

/// Yalnız kendi oturumunu kapatır: sayfa bu arada yeniden açılmış olabilir.
#[tauri::command]
pub fn cember_edit_close(session: u32) {
    let mut slot = lock(&EDIT);
    if slot.as_ref().is_some_and(|editor| editor.session == session) {
        *slot = None;
    }
}

/// Ayarlar penceresinin üstünde sürüklenen dosya. Yer, pencerenin sol üst köşesine göre CSS pikseli.
#[derive(Clone, Serialize)]
#[serde(tag = "phase", rename_all = "lowercase")]
enum Drag {
    Over { x: f64, y: f64 },
    Leave,
    /// Yalnız ilk dosya alınır; `more`: başkası da vardı.
    Drop { x: f64, y: f64, more: bool, source: Option<Source>, error: Option<String> },
}

/// Bilgisayardan sürüklenen dosya. Düzenleyici kapalıyken hiçbir şey yapmaz; arayüze yol gitmez.
pub fn on_drag(app: &AppHandle, event: &DragDropEvent) {
    if lock(&EDIT).is_none() {
        return;
    }
    let scale = app.get_webview_window(WINDOW_LABEL).and_then(|w| w.scale_factor().ok()).unwrap_or(1.0);
    let send = |app: &AppHandle, drag: Drag| {
        let _ = app.emit_to(WINDOW_LABEL, "cember://drag", drag);
    };
    match event {
        DragDropEvent::Enter { position: p, .. } | DragDropEvent::Over { position: p } => send(app, Drag::Over { x: p.x / scale, y: p.y / scale }),
        DragDropEvent::Leave => send(app, Drag::Leave),
        DragDropEvent::Drop { paths, position: p } => {
            let (app, x, y, more) = (app.clone(), p.x / scale, p.y / scale, paths.len() > 1);
            let Some(path) = paths.first().cloned() else { return send(&app, Drag::Leave) };
            tauri::async_runtime::spawn_blocking(move || {
                let got = path_row(&path).and_then(|row| add(&row));
                let error = got.as_ref().err().cloned();
                send(&app, Drag::Drop { x, y, more, source: got.ok(), error });
            });
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str) -> Value {
        json!({ "type": "app", "name": name, "id": format!("Gizli.{name}!App"), "color": "#6ea6ff" })
    }

    fn file() -> Value {
        json!({
            "version": 1,
            "offered": ["ask", "sessions"],
            "note": "elle",
            "items": [
                { "type": "action", "name": "Zody'ye sor", "target": "ask" },
                { "type": "action", "name": "Oturumlar", "target": "sessions" },
                { "type": "hologram", "name": "Yarın" },
                app("A"),
                { "type": "group", "name": "Dosyalar", "color": "#ffd160", "items": [
                    { "type": "file", "name": "Belgeler", "target": "{documents}" },
                    { "type": "hologram", "name": "İçteki" },
                    { "type": "web", "name": "Site", "target": "https://gizli.site/a", "color": "#112233" },
                ] },
            ],
        })
    }

    fn opened() -> (Editor, Vec<Source>) {
        opened_with(vec![live::ASK, live::SESSIONS])
    }

    fn opened_with(offered: Vec<&'static str>) -> (Editor, Vec<Source>) {
        let mut editor = Editor::new(file(), offered, None, false);
        let rows = editor.root["items"].as_array().cloned().unwrap();
        let (items, kept) = editor.sources(&rows, None, MAX_ITEMS);
        editor.kept = kept;
        (editor, items)
    }

    fn entry(s: &Source) -> Entry {
        let items = s.items.as_ref().map(|items| items.iter().map(entry).collect());
        Entry { key: Some(s.key.clone()), name: s.name.clone(), icon: s.icon.clone(), color: s.color.clone(), drawn: s.drawn, items }
    }

    fn entries(items: &[Source]) -> Vec<Entry> {
        items.iter().map(entry).collect()
    }

    fn names(rows: &Value) -> Vec<&str> {
        rows.as_array().unwrap().iter().map(|r| r["name"].as_str().unwrap()).collect()
    }

    #[test]
    fn closed_slice_is_not_on_the_ring_but_stays_in_the_file() {
        let (mut editor, items) = opened_with(vec![live::ASK]);
        assert_eq!(items.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["Zody'ye sor", "A", "Dosyalar"]);
        let mut list = entries(&items);
        list.push(entry(&editor.source(&app("B"), None).unwrap()));
        let out = editor.build(&list).unwrap();
        assert_eq!(names(&out["items"]), ["Zody'ye sor", "A", "Dosyalar", "B", "Oturumlar", "Yarın"]);
        // Yan listede "Kapalı" diye durur.
        assert_eq!(editor.all(&list::own_rows()).iter().filter(|s| s.closed).count(), 4);
    }

    #[test]
    fn view_hides_targets() {
        let (_, items) = opened();
        let json = serde_json::to_string(&items).unwrap();
        for secret in ["Gizli", "gizli", "{documents}", "https:"] {
            assert!(!json.contains(secret), "{secret}");
        }
        assert_eq!(items.iter().map(|i| (i.kind, i.closed)).collect::<Vec<_>>(), [("action", false), ("auto", false), ("app", false), ("group", false)]);
        assert_eq!(items[3].items.as_ref().unwrap().iter().map(|i| (i.kind, i.color.as_str())).collect::<Vec<_>>(), [("folder", "#ffd160"), ("web", "#112233")]);
    }

    #[test]
    fn saving_unchanged_keeps_targets_and_unknown_rows() {
        let (editor, items) = opened();
        let out = editor.build(&entries(&items)).unwrap();
        assert_eq!((&out["offered"], &out["note"]), (&file()["offered"], &file()["note"]));
        assert_eq!(names(&out["items"]), ["Zody'ye sor", "Oturumlar", "A", "Dosyalar", "Yarın"]);
        assert_eq!(names(&out["items"][3]["items"]), ["Belgeler", "Site", "İçteki"]);
        assert_eq!(out["items"][2]["id"], "Gizli.A!App");
        assert_eq!(out["items"][3]["items"][1]["target"], "https://gizli.site/a");
    }

    #[test]
    fn names_looks_and_order_change_but_not_the_target() {
        let (editor, items) = opened();
        let mut list = entries(&items);
        list[2].name = "  Kod  ".into();
        list[2].icon = "code".into();
        list[2].color = "#ff0000".into();
        list[2].drawn = true;
        list[0].name = "  ".into();
        list[0].color = "red;}".into();
        list.swap(0, 2);
        let out = editor.build(&list).unwrap();
        let rows = &out["items"];
        assert_eq!((&rows[0]["name"], &rows[0]["icon"], &rows[0]["drawn"], &rows[0]["id"]), (&json!("Kod"), &json!("code"), &json!(true), &json!("Gizli.A!App")));
        assert_eq!((&rows[2]["name"], rows[2].get("color")), (&json!("Zody'ye sor"), None));
        // Çizimden vazgeçilince alan da kalkar.
        list[0].drawn = false;
        assert!(editor.build(&list).unwrap()["items"][0].get("drawn").is_none());
    }

    #[test]
    fn new_category_takes_items_but_not_other_categories() {
        let (editor, items) = opened();
        let group = |items| Entry { key: None, name: "Tasarım".into(), icon: "brush".into(), color: "#ffb65c".into(), drawn: false, items: Some(items) };
        let mut list = entries(&items);
        list.push(group(vec![entry(&items[2])]));
        let out = editor.build(&list).unwrap();
        assert_eq!((&out["items"][4]["name"], &out["items"][4]["items"][0]["id"]), (&json!("Tasarım"), &json!("Gizli.A!App")));
        // Boş kategori de yazılır; menü onu göstermez.
        list[4] = group(vec![]);
        assert!(editor.build(&list).is_ok());
        for wrong in [&items[1], &items[3]] {
            list[4] = group(vec![entry(wrong)]);
            assert!(editor.build(&list).is_err());
        }
    }

    #[test]
    fn ready_files_category_is_saved_with_its_folders() {
        let (mut editor, items) = opened();
        let folder = |name: &str, target: &str| json!({ "type": "file", "name": name, "target": target });
        let ready = editor.all(&[list::files_row(vec![folder("İndirilenler", "{downloads}"), folder("Belgeler", "{documents}")])]);
        let mut entries = entries(&items);
        entries.push(entry(&ready[0]));
        let out = editor.build(&entries).unwrap();
        assert_eq!(names(&out["items"][4]["items"]), ["İndirilenler", "Belgeler"]);
        assert_eq!(out["items"][4]["items"][0]["target"], "{downloads}");
        // İçindeki klasör, listede zaten duranla aynı sayılır.
        assert_eq!(ready[0].items.as_ref().unwrap()[1].same, items[3].items.as_ref().unwrap()[0].same);
    }

    #[test]
    fn wrong_lists_are_not_written() {
        let (editor, items) = opened();
        // Menünün açılması için dört dolu öğe gerekir.
        assert!(editor.build(&entries(&items[..3])).is_err());
        let mut list = entries(&items);
        list[0].key = Some("k999".into());
        assert!(editor.build(&list).is_err());
        let many: Vec<Entry> = (0..=MAX_ITEMS).map(|_| entry(&items[2])).collect();
        assert!(editor.build(&many).is_err());
        assert!(editor.build(&many[1..]).is_ok());
        let mut list = entries(&items);
        list[3].items = Some((0..=MAX_SUB).map(|_| entry(&items[2])).collect());
        assert!(editor.build(&list).is_err());
    }

    #[test]
    fn same_target_has_the_same_number() {
        let (mut editor, items) = opened();
        let again = editor.source(&app("A"), None).unwrap();
        assert_eq!(again.same, items[2].same);
        assert_ne!(again.key, items[2].key);
        assert_ne!(editor.source(&app("B"), None).unwrap().same, again.same);
    }

    #[test]
    fn web_address_is_completed_and_checked() {
        let read = |text: &str| web_row(text).map(|r| (r["name"].as_str().unwrap().to_owned(), r["target"].as_str().unwrap().to_owned()));
        let got = |name: &str, target: &str| Some((name.to_owned(), target.to_owned()));
        assert_eq!(read(" www.Ornek.com/a?b "), got("ornek.com", "https://www.Ornek.com/a?b"));
        assert_eq!(read("HTTP://a.b"), got("a.b", "http://a.b"));
        assert_eq!(read("localhost:3000/x"), got("localhost:3000", "http://localhost:3000/x"));
        for bad in ["", "ornek", ".com", "javascript:alert(1)", "file://C:/a.b", "a b.com", "banka.com@kotu.site", "ftp://a.b"] {
            assert_eq!(read(bad), None, "{bad}");
        }
    }

    #[test]
    fn dropped_files_become_the_right_kind() {
        let dir = std::env::temp_dir().join(format!("zodyvel-cember-ekle-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let read = |name: &str| {
            let path = dir.join(name);
            std::fs::write(&path, b"x").unwrap();
            path_row(&path).ok().map(|r| ["type", "name", "icon"].map(|k| r[k].as_str().unwrap().to_owned()))
        };
        assert_eq!(read("Notlar.md"), Some(["file", "Notlar.md", "file"].map(String::from)));
        assert_eq!(read("kapak.PNG"), Some(["file", "kapak.PNG", "img"].map(String::from)));
        assert_eq!(read("Araç.exe"), Some(["app", "Araç", "box"].map(String::from)));
        assert_eq!(read("sil.bat"), None);
        assert_eq!(path_row(&dir).unwrap()["icon"], "folder");
        assert!(path_row(&dir.join("yok.txt")).is_err());
        assert!(path_row(Path::new(r"\\sunucu\pay\a.txt")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
