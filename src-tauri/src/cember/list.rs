//! Çember menünün listesi: `ring.json`'ın okunması, ilk hâlinin kurulması ve öğenin bu bilgisayardaki yolu.

use std::path::{Path, PathBuf};

use ring_core::list::{Kind, Known, List, MAX_ITEMS, MAX_SUB, Place};
use serde_json::{Value, json};
use tauri::AppHandle;
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_LocalAppData, FOLDERID_Pictures, FOLDERID_ProgramFiles, FOLDERID_Windows,
};

use super::{Shown, live};
use crate::dock::icons;
use crate::lang::{key, tr};
use crate::start::{apps, files};
use crate::{debuglog, settings};

const FILE: &str = "ring.json";
/// Bundan büyük dosya bizim listemiz değildir.
const MAX_BYTES: u64 = 256 * 1024;
/// Menüden çalışan Zodyvel işlevleri, önerilen sırayla: `ring.json`'daki adı, görünen adı, çizimi ve rengi.
const OWN: [(&str, &str, &str, &str); 5] = [
    (live::ASK, key("Zody'ye sor"), "spark", "#ffb65c"),
    (live::SESSIONS, key("Oturumlar"), "pulse", "#a99bff"),
    (live::PROJECTS, key("Projeler"), "box", "#6fcfff"),
    (live::PROMPTS, key("İstemler"), "quote", "#ff92bd"),
    (live::CONTROL, key("Denetim Merkezi"), "gear", "#c5ccd9"),
];
pub(super) const ACTIONS: [&str; OWN.len()] = [OWN[0].0, OWN[1].0, OWN[2].0, OWN[3].0, OWN[4].0];
/// Listeye kendiliğinden eklenenler `OWN`'ın başındaki bu kadarıdır; sonrakileri isteyen ayar sayfasından ekler.
const GIVEN: usize = 4;
/// `ring.json`'da kullanıcıya bir kez sunulmuş işlevler: buradaki ad listeden çıkarıldıysa yeniden eklenmez.
const OFFERED: &str = "offered";

/// İlk listede en çok bu kadar uygulama; ilk dilimler Zodyvel'in, sonuncusu Dosyalar.
const FIRST_APPS: usize = 5;
/// Bundan az uygulama varsa klasörler kategoriye konmaz, doğrudan ilk halkada durur (en az dört öğe gerekir).
const FEW_APPS: usize = 3;
const COLORS: [&str; FIRST_APPS] = ["#6ea6ff", "#86e3ae", "#62e0d0", "#ffb65c", "#a99bff"];
pub(super) const FILES_COLOR: &str = "#ffd160";
pub(super) const APP_COLOR: &str = COLORS[0];
const _: () = assert!(GIVEN + FIRST_APPS < MAX_ITEMS && GIVEN + FEW_APPS - 1 + FOLDERS.len() <= MAX_ITEMS && FOLDERS.len() <= MAX_SUB);

/// Klasör, `ring.json`'daki yazılışı ve çizimi.
const FOLDERS: [(Known, &str, &str); 4] = [
    (Known::Downloads, "{downloads}", "down"),
    (Known::Documents, "{documents}", "file"),
    (Known::Pictures, "{pictures}", "img"),
    (Known::Desktop, "{desktop}", "folder"),
];

/// İlk liste. `folders`: ad, hedef ve çizim.
fn first(apps: &[apps::Pin], folders: &[(String, &str, &str)]) -> Value {
    let mut items: Vec<Value> = apps
        .iter()
        .take(FIRST_APPS)
        .zip(COLORS)
        .map(|(app, color)| json!({ "type": "app", "name": app.name, "icon": "box", "color": color, "id": app.id }))
        .collect();
    let folders = folders.iter().map(folder_row);
    if items.len() < FEW_APPS {
        items.extend(folders);
    } else {
        items.push(files_row(folders.collect()));
    }
    let mut list = json!({ "version": ring_core::list::VERSION, "items": items });
    offer(&mut list);
    list
}

/// Daha sunulmamış işlevleri listenin başına, önerilen sırayla ekler; bir şey değiştiyse `true`. Listede zaten olan
/// yinelenmez. Kullanıcının öğesi silinmez: yer yetmezse son uygulamalar "Uygulamalar" kategorisine geçer, o da
/// olmuyorsa yalnız sığanlar eklenir.
fn offer(list: &mut Value) -> bool {
    let Some(list) = list.as_object_mut() else { return false };
    let mut offered: Vec<Value> = list.get(OFFERED).and_then(Value::as_array).cloned().unwrap_or_default();
    let fresh: Vec<_> = OWN[..GIVEN].iter().filter(|(target, ..)| !offered.iter().any(|o| o == target)).collect();
    let Some(mut rows) = list.get("items").and_then(Value::as_array).cloned().filter(|_| !fresh.is_empty()) else { return false };
    let is = |row: &Value, target: &str| row["type"] == "action" && row["target"] == target;
    let has = |target: &str| rows.iter().any(|row| is(row, target) || row["items"].as_array().is_some_and(|sub| sub.iter().any(|row| is(row, target))));
    let mut items: Vec<Value> = fresh
        .iter()
        .filter(|(target, ..)| !has(target))
        .map(|own| own_row(own))
        .collect();
    make_room(&mut rows, items.len());
    items.truncate(MAX_ITEMS.saturating_sub(rows.len()));
    items.append(&mut rows);
    offered.extend(fresh.iter().map(|(target, ..)| json!(target)));
    list.insert("items".into(), items.into());
    list.insert(OFFERED.into(), offered.into());
    true
}

fn own_row((target, name, icon, color): &(&str, &'static str, &str, &str)) -> Value {
    json!({ "type": "action", "name": tr(name), "icon": icon, "color": color, "target": target })
}

/// Zodyvel'in bütün işlevlerinin satırları (düzenleyicinin listesi).
pub(super) fn own_rows() -> Vec<Value> {
    OWN.iter().map(own_row).collect()
}

fn folder_row((name, target, icon): &(String, &str, &str)) -> Value {
    json!({ "type": "file", "name": name, "icon": icon, "color": FILES_COLOR, "target": target })
}

/// Hazır klasörleri içinde olan "Dosyalar" kategorisi.
pub(super) fn files_row(folders: Vec<Value>) -> Value {
    json!({ "type": "group", "name": tr("Dosyalar"), "icon": "folder", "color": FILES_COLOR, "items": folders })
}

/// Hazır klasörlerin satırları (düzenleyicinin listesi).
pub(super) fn folder_rows() -> Vec<Value> {
    folders_here().iter().map(folder_row).collect()
}

/// `need` yeni öğe sığmıyorsa en sondaki uygulamaları, sıraları bozulmadan, tek kategoriye toplar.
fn make_room(rows: &mut Vec<Value>, need: usize) {
    let over = (rows.len() + need).saturating_sub(MAX_ITEMS);
    // Kategori de bir yer tutar.
    let count = over + 1;
    let apps: Vec<usize> = (0..rows.len()).filter(|i| rows[*i]["type"] == "app").collect();
    if need == 0 || over == 0 || count > MAX_SUB || apps.len() < count {
        return;
    }
    let moved = &apps[apps.len() - count..];
    let mut inside: Vec<Value> = moved.iter().rev().map(|i| rows.remove(*i)).collect();
    inside.reverse();
    rows.insert(moved[0], json!({ "type": "group", "name": tr("Uygulamalar"), "icon": "box", "color": COLORS[0], "items": inside }));
}

/// Bu bilgisayarın ilk listesi: Başlat menüsünde sabitlenenler, yoksa oradaki önerilerin aynısı.
pub(super) fn first_here(app: &AppHandle) -> Value {
    let current = settings::current(app);
    let pins = current.start.pins.filter(|pins| !pins.is_empty()).unwrap_or_else(|| {
        let shortcuts: Vec<String> = current.apps.iter().map(|a| a.name.clone()).collect();
        apps::suggest(&apps::read(), &shortcuts)
    });
    first(&pins, &folders_here())
}

/// Bu bilgisayarda bulunan hazır klasörler: ad, hedef ve çizim.
fn folders_here() -> Vec<(String, &'static str, &'static str)> {
    let _com = icons::com();
    FOLDERS
        .iter()
        .filter_map(|(known, target, icon)| {
            let path = folder(*known)?;
            // Windows'un gösterdiği ad ("İndirilenler"), seçili dilden bağımsız.
            let name = icons::display_name(&path.to_string_lossy()).or_else(|| Some(path.file_name()?.to_string_lossy().into_owned()))?;
            Some((name, *target, *icon))
        })
        .collect()
}

enum Saved {
    Missing,
    Unreadable,
    Text(String),
}

fn read(path: &Path) -> Saved {
    match std::fs::metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Saved::Missing,
        Ok(meta) if meta.len() <= MAX_BYTES => std::fs::read_to_string(path).map_or(Saved::Unreadable, Saved::Text),
        _ => Saved::Unreadable,
    }
}

/// Dosyadaki metin; yoksa ya da okunamıyorsa `None`.
pub(super) fn text(path: &Path) -> Option<String> {
    if let Saved::Text(text) = read(path) { Some(text) } else { None }
}

pub(super) fn path(app: &AppHandle) -> Option<PathBuf> {
    Some(settings::data_dir(app)?.join(FILE))
}

/// Dosyanın listesi ve yazılacak yeni hâli (daha sunulmamış işlev varsa). Geçersiz dosyada `None`.
fn parse(text: &str, generation: u32) -> Option<(List, Option<Value>)> {
    let list = List::parse(text, generation, &ACTIONS).ok()?;
    let mut value: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    if !offer(&mut value) {
        return Some((list, None));
    }
    Some(match List::parse(&value.to_string(), generation, &ACTIONS) {
        Ok(grown) => (grown, Some(value)),
        Err(_) => (list, None),
    })
}

/// Kapalı modülün dilimi görünmez, dosyada kalır. Değişen kategoriler yalnız ilk halkada durur.
fn show_only(list: &mut List, offered: &[&str]) {
    list.retain(|item, nested| match &item.kind {
        Kind::Action(name) => offered.contains(&name.as_str()) && !(nested && live::fills(name)),
        _ => true,
    });
}

/// Kayıtlı liste; yoksa ilki kurulup yazılır. Bozuk dosyaya dokunulmaz, bu bilgisayarın ilk listesi gösterilir.
pub fn load(app: &AppHandle, generation: u32) -> Option<Shown> {
    let (mut list, _, broken) = load_all(app, generation)?;
    show_only(&mut list, &live::offered(&settings::current(app)));
    Some(Shown { list, broken })
}

/// Gizli dilimler dahil bütün liste, JSON hâli ve dosyanın okunamadığı.
pub(super) fn load_all(app: &AppHandle, generation: u32) -> Option<(List, Value, bool)> {
    let path = path(app)?;
    let saved = read(&path);
    if let Saved::Text(text) = &saved {
        match parse(text, generation) {
            Some((list, grown)) => {
                if list.skipped > 0 {
                    debuglog::line(format!("çember menü: listede {} öğe atlandı", list.skipped));
                }
                let value = match grown {
                    Some(grown) => {
                        let written = write(&path, &grown);
                        debuglog::line(if written { "çember menü: yeni öğeler eklendi" } else { "çember menü: liste yazılamadı" });
                        grown
                    }
                    None => serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?,
                };
                return Some((list, value, false));
            }
            None => debuglog::line("çember menü: liste geçersiz"),
        }
    }
    let first = first_here(app);
    let list = List::parse(&first.to_string(), generation, &ACTIONS).ok()?;
    let missing = matches!(saved, Saved::Missing);
    if missing && !write(&path, &first) {
        debuglog::line("çember menü: liste yazılamadı");
    }
    Some((list, first, !missing))
}

pub(super) fn write(path: &Path, value: &Value) -> bool {
    let folder = path.parent().is_some_and(|dir| std::fs::create_dir_all(dir).is_ok());
    let Ok(bytes) = serde_json::to_vec_pretty(value) else { return false };
    // Virüs tarayıcısı ya da eşitleme dosyayı bir an tutabilir: kısa aralıkla üç kez denenir.
    folder
        && (0..3).any(|turn| {
            if turn > 0 {
                std::thread::sleep(std::time::Duration::from_millis(120));
            }
            settings::write_whole(path, &bytes).is_ok()
        })
}

fn folder(known: Known) -> Option<PathBuf> {
    files::known_folder(match known {
        Known::Desktop => &FOLDERID_Desktop,
        Known::Documents => &FOLDERID_Documents,
        Known::Downloads => &FOLDERID_Downloads,
        Known::Pictures => &FOLDERID_Pictures,
        Known::LocalAppData => &FOLDERID_LocalAppData,
        Known::ProgramFiles => &FOLDERID_ProgramFiles,
        Known::Windows => &FOLDERID_Windows,
    })
}

/// Öğenin bu bilgisayardaki tam yolu.
pub fn resolve(place: &Place) -> Option<PathBuf> {
    let Some(base) = place.base else { return Some(PathBuf::from(&place.rest)) };
    let dir = folder(base)?;
    Some(if place.rest.is_empty() { dir } else { dir.join(&place.rest) })
}

/// Ağdaki yola bakmak kapalı bir sunucuyu saniyelerce bekletir. Belgeler gibi klasörler de ağa taşınmış olabilir.
pub fn on_network(path: &Path) -> bool {
    path.to_string_lossy().starts_with(r"\\") || files::on_network(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pins(n: usize) -> Vec<apps::Pin> {
        (0..n).map(|i| apps::Pin { id: format!("Uygulama{i}!App"), name: format!("Uygulama {i}") }).collect()
    }

    fn folders() -> Vec<(String, &'static str, &'static str)> {
        FOLDERS.iter().map(|(_, target, icon)| (target.trim_matches(['{', '}']).to_owned(), *target, *icon)).collect()
    }

    #[test]
    fn first_list_is_valid_with_any_number_of_apps() {
        for (apps, items) in [(0, 8), (2, 10), (3, 8), (5, 10), (14, 10)] {
            let list = List::parse(&first(&pins(apps), &folders()).to_string(), 1, &ACTIONS).unwrap();
            assert_eq!((list.view().len(), list.skipped), (items, 0), "{apps} uygulama");
        }
    }

    #[test]
    fn first_list_opens_apps_by_id_and_keeps_folders_last() {
        let list = List::parse(&first(&pins(9), &folders()).to_string(), 1, &ACTIONS).unwrap();
        assert_eq!(list.find("1-4").unwrap().kind, Kind::Installed("Uygulama0!App".into()));
        assert!(matches!(&list.find("1-9").unwrap().kind, Kind::Group(items) if items.len() == 4));
        assert_eq!(list.find("1-9-0").unwrap().kind, Kind::File(Place { base: Some(Known::Downloads), rest: String::new() }));
    }

    /// 3a'nın yazdığı dosya: `apps` uygulama ve Dosyalar, `offered` alanı yok.
    fn old(apps: usize) -> Value {
        let mut items: Vec<Value> = (0..apps).map(|i| json!({ "type": "app", "name": format!("U{i}"), "id": format!("U{i}!App") })).collect();
        items.push(json!({ "type": "group", "name": "Dosyalar", "items": [{ "type": "file", "name": "Belgeler", "target": "{documents}" }] }));
        json!({ "version": 1, "items": items })
    }

    fn names(list: &Value) -> Vec<&str> {
        list["items"].as_array().unwrap().iter().map(|row| row["target"].as_str().or(row["name"].as_str()).unwrap()).collect()
    }

    #[test]
    fn old_list_gets_our_items_once() {
        let text = old(4).to_string();
        let (list, grown) = parse(&text, 1).unwrap();
        let mut grown = grown.unwrap();
        assert_eq!(names(&grown), ["ask", "sessions", "projects", "prompts", "U0", "U1", "U2", "U3", "Dosyalar"]);
        assert_eq!((list.view().len(), list.skipped), (9, 0));
        assert!(parse(&grown.to_string(), 2).unwrap().1.is_none());
        // Kullanıcı çıkardı: geri gelmez.
        grown["items"].as_array_mut().unwrap().drain(..3);
        let (list, again) = parse(&grown.to_string(), 3).unwrap();
        assert!(again.is_none());
        assert_eq!(list.view().len(), 6);
    }

    #[test]
    fn full_list_keeps_every_item_within_the_limit() {
        for apps in [6, 7, 9] {
            let mut list = old(apps);
            assert!(offer(&mut list));
            let rows = list["items"].as_array().unwrap();
            assert_eq!(rows.len(), MAX_ITEMS, "{apps}");
            let group = &rows[MAX_ITEMS - 2];
            let inside = group["items"].as_array().unwrap();
            assert_eq!(rows.iter().filter(|r| r["type"] == "app").count() + inside.len(), apps);
            assert_eq!(inside.last().unwrap()["name"], format!("U{}", apps - 1));
            assert_eq!(rows[MAX_ITEMS - 1]["name"], "Dosyalar");
            assert_eq!(List::parse(&list.to_string(), 1, &ACTIONS).unwrap().skipped, 0);
        }
    }

    #[test]
    fn without_room_only_what_fits_is_added() {
        let web = |i: usize| json!({ "type": "web", "name": format!("W{i}"), "target": "https://a.b" });
        let mut list = json!({ "version": 1, "items": (0..8).map(web).collect::<Vec<_>>() });
        assert!(offer(&mut list));
        assert_eq!(names(&list)[..3], ["ask", "sessions", "https://a.b"]);
        assert_eq!(list["items"].as_array().unwrap().len(), MAX_ITEMS);
        assert!(!offer(&mut list));
    }

    #[test]
    fn control_center_is_added_only_by_the_user() {
        assert!(!names(&first(&pins(5), &folders())).contains(&live::CONTROL));
        let mut list = old(4);
        assert!(offer(&mut list));
        assert!(!names(&list).contains(&live::CONTROL));
        // Kullanıcı ekledi: hem ilk halkada hem kategoride görünür.
        let row = own_rows().pop().unwrap();
        list["items"].as_array_mut().unwrap().push(row.clone());
        list["items"][8]["items"].as_array_mut().unwrap().push(row);
        let (mut list, grown) = parse(&list.to_string(), 1).unwrap();
        assert!(grown.is_none());
        show_only(&mut list, &[live::CONTROL]);
        assert_eq!(list.actions(), [("1-5".to_owned(), live::CONTROL.to_owned())]);
        assert!(matches!(&list.find("1-4").unwrap().kind, Kind::Group(items) if items.len() == 2));
    }

    #[test]
    fn item_the_user_already_has_is_not_doubled() {
        let mut list = old(3);
        list["items"].as_array_mut().unwrap().push(json!({ "type": "action", "name": "Sor", "target": "ask" }));
        assert!(offer(&mut list));
        assert_eq!(names(&list), ["sessions", "projects", "prompts", "U0", "U1", "U2", "Dosyalar", "ask"]);
    }

    #[test]
    fn invalid_or_newer_file_is_never_rewritten() {
        assert!(parse("{", 1).is_none());
        assert!(parse(&json!({ "version": 2, "items": old(5)["items"] }).to_string(), 1).is_none());
        assert!(parse(&old(1).to_string(), 1).is_none());
    }

    #[test]
    fn slices_of_closed_modules_are_hidden_but_kept_in_the_file() {
        let (mut list, grown) = parse(&old(4).to_string(), 1).unwrap();
        show_only(&mut list, &[live::PROMPTS]);
        assert_eq!(list.actions(), [("1-0".to_owned(), "prompts".to_owned())]);
        assert_eq!(names(&grown.unwrap()).len(), 9);
        show_only(&mut list, &[]);
        assert!(list.actions().is_empty());
        assert_eq!(list.view().len(), 5);
    }

    #[test]
    fn file_is_missing_unreadable_or_text() {
        let dir = std::env::temp_dir().join(format!("zodyvel-cember-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(FILE);
        assert!(matches!(read(&path), Saved::Missing));
        assert!(write(&path, &first(&pins(3), &folders())));
        assert!(matches!(read(&path), Saved::Text(text) if List::parse(&text, 1, &ACTIONS).is_ok()));
        std::fs::write(&path, vec![b' '; MAX_BYTES as usize + 1]).unwrap();
        assert!(matches!(read(&path), Saved::Unreadable));
        std::fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
        assert!(matches!(read(&path), Saved::Unreadable));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn network_paths_are_refused_without_touching_them() {
        assert!(on_network(Path::new(r"\\sunucu\pay\a.txt")));
        assert!(!on_network(Path::new(r"C:\Windows\notepad.exe")));
    }
}
