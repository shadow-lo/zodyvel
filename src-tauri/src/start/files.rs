//! Başlat menüsünün Dosyalar sekmesi: son açılan dosyalar ve dört klasör.
//!
//! - Liste Windows'un kendi "Son kullanılanlar" klasöründen okunur: kısayolun zamanı ve gösterdiği yol. Dosyaların içi
//!   açılmaz. Windows bu listeyi tutmuyorsa sekme boş kalır; Zodyvel kendi listesini tutmaz.
//! - Liste yalnız menü açıkken bellekte durur (`release_files`), diske ve günlüğe yazılmaz: bu dosyada günlük çağrısı yok.
//! - Arayüze ad, bulunduğu klasörün adı ve zaman gider, yol gitmez. Açılacak dosyayı arayüz yalnız kimliğiyle seçer.
//! - Ağdaki dosyalar listelenmez: durup durmadıklarına bakmak kapalı bir sunucuyu saniyelerce bekletirdi.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::AppHandle;
use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Pictures, FOLDERID_Recent};
use windows::core::GUID;

use super::apps::{blocking, enabled};
use super::{Msg, is_open, lock, send};
use crate::lang::tr;
use crate::dock::icons;
use crate::win;

/// Listede en çok bu kadar dosya.
const MAX_FILES: usize = 20;
/// En çok bu kadar kısayola bakılır (çoğu silinmiş dosyaya çıksa da iş uzamasın).
const MAX_LINKS: usize = 200;

struct Item {
    id: String,
    name: String,
    /// Bulunduğu klasörün Windows'taki görünen adı ("İndirilenler").
    place: String,
    /// Son açılışı (Unix ms).
    at: u64,
    path: PathBuf,
}

/// Arayüze giden satır; yol yok.
#[derive(Clone, Serialize)]
pub struct RecentFile {
    id: String,
    name: String,
    place: String,
    at: u64,
}

/// Liste yalnız menü açıkken bellekte durur.
static FILES: Mutex<Vec<Item>> = Mutex::new(Vec::new());
/// Son istenen okuma: geç biten eski okuma yenisinin listesini ezmesin.
static SCAN: AtomicU64 = AtomicU64::new(0);

// ───────────────────────────── saf kısım ─────────────────────────────

/// `C:\…` biçiminde yerel yol mu (`\\sunucu\…` değil).
fn has_drive(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\'
}

/// Kısayollardan liste: yeniden eskiye, aynı dosya bir kez, yalnız `there` dedikleri. `target` sırayla ve ancak liste
/// dolana kadar çağrılır.
fn pick(mut links: Vec<(PathBuf, u64)>, target: impl Fn(&Path) -> Option<String>, there: impl Fn(&Path) -> bool) -> Vec<(PathBuf, u64)> {
    links.sort_by_key(|(_, at)| std::cmp::Reverse(*at));
    let mut seen = HashSet::new();
    links
        .into_iter()
        .take(MAX_LINKS)
        .filter_map(|(link, at)| Some((target(&link)?, at)))
        .filter(|(path, _)| has_drive(path) && seen.insert(path.to_lowercase()))
        .map(|(path, at)| (PathBuf::from(path), at))
        .filter(|(path, _)| there(path))
        .take(MAX_FILES)
        .collect()
}

/// Arayüzdeki dört klasör; başka ad kabul edilmez.
fn folder_id(which: &str) -> Option<GUID> {
    Some(match which {
        "downloads" => FOLDERID_Downloads,
        "documents" => FOLDERID_Documents,
        "pictures" => FOLDERID_Pictures,
        "desktop" => FOLDERID_Desktop,
        _ => return None,
    })
}

// ───────────────────────────── Windows kısmı ─────────────────────────────

pub(crate) fn known_folder(id: &GUID) -> Option<PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{KF_FLAG_DEFAULT, SHGetKnownFolderPath};
    // SAFETY: dönen dizgi CoTaskMem ile ayrılır, okunduktan sonra bırakılır.
    unsafe {
        let raw = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let path = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0 as *const _));
        path.map(PathBuf::from)
    }
}

/// Sürücü harfi ağdaki bir klasöre mi bağlı.
pub(crate) fn on_network(path: &Path) -> bool {
    use windows::Win32::Storage::FileSystem::GetDriveTypeW;
    use windows::core::HSTRING;
    const DRIVE_REMOTE: u32 = 4;
    let root: String = path.to_string_lossy().chars().take(3).collect();
    // SAFETY: dizgi çağrı boyunca yaşar.
    unsafe { GetDriveTypeW(&HSTRING::from(root)) == DRIVE_REMOTE }
}

/// Yerel ve yerinde duran bir dosya mı (klasör değil).
fn there(path: &Path) -> bool {
    !on_network(path) && path.is_file()
}

/// Metin yerel ve yerinde duran bir dosyayı gösteriyorsa yolu.
pub(super) fn local_file(path: &str) -> Option<PathBuf> {
    has_drive(path).then(|| PathBuf::from(path)).filter(|p| there(p))
}

fn links() -> Vec<(PathBuf, u64)> {
    let Some(Ok(entries)) = known_folder(&FOLDERID_Recent).map(std::fs::read_dir) else { return Vec::new() };
    entries
        .flatten()
        .filter(|e| Path::new(&e.file_name()).extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")))
        .filter_map(|e| Some((e.path(), millis(e.metadata().ok()?.modified().ok()?))))
        .collect()
}

fn millis(at: SystemTime) -> u64 {
    at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn scan() -> Vec<Item> {
    let _com = icons::com();
    pick(links(), icons::lnk_target_fresh, there)
        .into_iter()
        .enumerate()
        .filter_map(|(i, (path, at))| {
            let name = path.file_name()?.to_string_lossy().into_owned();
            let place = path.parent().and_then(|dir| icons::display_name(&dir.to_string_lossy())).unwrap_or_default();
            // Kimlik yoldan türetilmez; zaman, eski listenin kimliği yenisinde başka dosyaya denk gelmesin diye.
            Some(Item { id: format!("{at:x}-{i}"), name, place, at, path })
        })
        .collect()
}

/// Menü kapandı: liste bellekten bırakılır.
pub fn release_files() {
    *lock(&FILES) = Vec::new();
}

/// Son açılan dosyalar; menünün her açılışında yeniden okunur. Okuma sürerken menü kapandıysa saklanmaz.
#[tauri::command]
pub async fn start_files(app: AppHandle) -> Result<Vec<RecentFile>, String> {
    enabled(&app)?;
    let mine = SCAN.fetch_add(1, Ordering::AcqRel) + 1;
    blocking(move || {
        let items = scan();
        let rows = items.iter().map(|f| RecentFile { id: f.id.clone(), name: f.name.clone(), place: f.place.clone(), at: f.at }).collect();
        let mut slot = lock(&FILES);
        if is_open() && SCAN.load(Ordering::Acquire) == mine {
            *slot = items;
        }
        rows
    })
    .await
}

/// Listedeki dosyayı açar ya da klasöründe gösterir (`reveal`).
#[tauri::command]
pub async fn start_file(app: AppHandle, id: String, reveal: bool) -> Result<(), String> {
    enabled(&app)?;
    let path = lock(&FILES).iter().find(|f| f.id == id).map(|f| f.path.clone()).ok_or(tr("Dosya bulunamadı."))?;
    blocking(move || {
        if !there(&path) {
            return Err(tr("Dosya artık yerinde değil.").to_owned());
        }
        let path = path.to_string_lossy();
        let done = if reveal { icons::reveal(&path) } else { win::shell_open(&path) };
        if done { Ok(()) } else { Err(tr("Dosya açılamadı.").into()) }
    })
    .await??;
    send(Msg::Close { restore: false });
    Ok(())
}

/// Dört klasörden birini Gezgin'de açar ya da bulunduğu yerde gösterir (`reveal`).
#[tauri::command]
pub async fn start_folder(app: AppHandle, which: String, reveal: bool) -> Result<(), String> {
    enabled(&app)?;
    let id = folder_id(&which).ok_or(tr("Geçersiz klasör."))?;
    let show = move |dir: PathBuf| {
        let dir = dir.to_string_lossy();
        if reveal { icons::reveal(&dir) } else { win::shell_open(&dir) }
    };
    if !blocking(move || known_folder(&id).is_some_and(show)).await? {
        return Err(tr("Klasör açılamadı.").into());
    }
    send(Msg::Close { restore: false });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_first_without_twins_missing_and_network_files() {
        let link = |name: &str, at| (PathBuf::from(name), at);
        let links = vec![link("eski", 1), link("yeni", 9), link("ikiz", 5), link("silinmiş", 8), link("ağ", 7), link("adres", 6)];
        let target = |link: &Path| {
            Some(match link.to_str()? {
                "eski" => r"C:\a\eski.txt".to_owned(),
                "yeni" => r"C:\a\Yeni.txt".to_owned(),
                "ikiz" => r"c:\A\yeni.txt".to_owned(),
                "silinmiş" => r"C:\a\yok.txt".to_owned(),
                "ağ" => r"\\sunucu\pay\b.txt".to_owned(),
                _ => return None,
            })
        };
        let list = pick(links, target, |p| {
            assert!(!p.starts_with(r"\\sunucu"), "ağ yoluna dokunulmamalı");
            !p.ends_with("yok.txt")
        });
        assert_eq!(list, [(PathBuf::from(r"C:\a\Yeni.txt"), 9), (PathBuf::from(r"C:\a\eski.txt"), 1)]);
    }

    #[test]
    fn list_stops_at_twenty() {
        let links = (0..90).map(|i| (PathBuf::from(format!("{i}")), i)).collect();
        let asked = std::cell::Cell::new(0);
        let target = |link: &Path| {
            asked.set(asked.get() + 1);
            Some(format!(r"C:\{}.txt", link.display()))
        };
        assert_eq!(pick(links, target, |_| true).len(), MAX_FILES);
        assert_eq!(asked.get(), MAX_FILES);
    }

    #[test]
    fn only_the_four_folders_open() {
        for which in ["downloads", "documents", "pictures", "desktop"] {
            assert!(folder_id(which).is_some());
        }
        for which in ["", "Desktop", r"C:\", "startup"] {
            assert!(folder_id(which).is_none());
        }
    }

    #[test]
    fn rows_carry_no_path() {
        let row = RecentFile { id: "1".into(), name: "a.txt".into(), place: "Belgeler".into(), at: 1 };
        let value = serde_json::to_value(row).unwrap();
        assert_eq!(value.as_object().unwrap().keys().collect::<Vec<_>>(), ["id", "name", "place", "at"]);
    }

    #[test]
    fn names_never_reach_the_log_or_the_disk() {
        let source = include_str!("files.rs");
        let code = source.split("#[cfg(test)]").next().unwrap();
        for word in ["debuglog", "println!", "dbg!", "fs::write", "File::create", "settings::"] {
            assert!(!code.contains(word), "{word} burada olmamalı");
        }
    }

    #[test]
    #[ignore = "canlı: ZODYVEL_DENEME klasöründe kendi deneme dosyasını açar ve Gezgin'de gösterir"]
    fn live_open_and_reveal() {
        let dir = PathBuf::from(std::env::var("ZODYVEL_DENEME").unwrap()).join("Zodyvel deneme şğıİ, 1");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("Zodyvel deneme dosyası öçü.txt");
        std::fs::File::create_new(&file).unwrap();
        assert!(there(&file));
        let path = file.to_string_lossy();
        assert!(win::shell_open(&path), "açılmadı");
        assert!(icons::reveal(&path), "gösterilmedi");
    }

    #[test]
    #[ignore = "canlı: bu bilgisayarın son kullanılanlar listesini sayar, ad yazmaz, hiçbir şey açmaz"]
    fn live_recent_files() {
        let at = std::time::Instant::now();
        let list = scan();
        println!("{} dosya, {} ms", list.len(), at.elapsed().as_millis());
        assert!(list.len() <= MAX_FILES);
        assert!(list.iter().all(|f| !f.name.is_empty() && !f.place.is_empty()), "adı ya da yeri boş satır var");
    }
}
