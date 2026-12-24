//! F6 arama çubuğu: Başlat menüsü dizini, uygulama açma, web araması.
//!
//! Özellik (Özellikler → Arama çubuğu) kapalıyken her komut reddeder ve hiçbir şey tutulmaz. Açıkken dizin çubuk
//! ilk açıldığında bir kez taranır, çubuk kapanınca (`launcher_release`) bırakılır: dosya izleyici, zamanlayıcı,
//! arka plan iş parçacığı yok. Sorgu hiçbir yere kaydedilmez. Arayüz yol vermez, yalnız kimlik verir; açılan
//! dosya yalnız taranan Başlat menüsü kısayollarından biridir. Web araması varsayılan tarayıcıya devredilir
//! (Zodyvel ağa istek atmaz).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, State};

use crate::{actions::ops, settings, win};

/// Taranacak alt klasör derinliği (Başlat menüsünde uygulamalar en çok 2–3 düzey içtedir).
const DEPTH: u8 = 3;
/// Tek sorgunun en uzun hâli (tarayıcıya giden).
const QUERY_MAX: usize = 500;
const EXTENSIONS: [&str; 3] = ["lnk", "url", "appref-ms"];

struct Item {
    id: String,
    name: String,
    folder: String,
    path: PathBuf,
}

#[derive(Default)]
pub struct Index(Mutex<Option<Vec<Item>>>);

impl Index {
    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Vec<Item>>> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct AppHit {
    pub id: String,
    pub name: String,
    /// Başlat menüsündeki klasörü (ör. "Visual Studio Code"); kökteyse boş.
    pub folder: String,
}

fn enabled(app: &AppHandle) -> Result<(), String> {
    if settings::current(app).features.quick_search { Ok(()) } else { Err("Arama çubuğu kapalı (Ayarlar › Özellikler).".into()) }
}

// ───────────────────────────── saf kısım ─────────────────────────────

/// Kaldırma/yardım kısayolları listede gürültü: atlanır.
pub fn noise(name: &str) -> bool {
    let n = name.to_lowercase();
    ["uninstall", "kaldır", "remove ", "readme", "release notes"].iter().any(|w| n.contains(w))
}

fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// Ham (ad, klasör, yol) listesinden dizin: gürültü atılır, aynı ad bir kez (ilk gelen, yani kullanıcınınki) kalır.
fn build(raw: Vec<(String, String, PathBuf)>) -> Vec<Item> {
    let mut seen = std::collections::HashSet::new();
    raw.into_iter()
        .filter(|(name, _, _)| !name.trim().is_empty() && !noise(name))
        .filter(|(name, _, _)| seen.insert(name.to_lowercase()))
        .map(|(name, folder, path)| Item { id: format!("{:016x}", fnv(&path.to_string_lossy().to_lowercase())), name, folder, path })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Browser {
    Chromium,
    Firefox,
    Other,
}

/// Varsayılan tarayıcının türü, çalıştırılabilir dosya adından.
pub fn browser_kind(exe: &str) -> Browser {
    let file = exe.rsplit(['\\', '/']).next().unwrap_or(exe).to_ascii_lowercase();
    let stem = file.strip_suffix(".exe").unwrap_or(&file);
    match stem {
        "chrome" | "msedge" | "brave" | "vivaldi" | "opera" | "chromium" | "thorium" | "arc" => Browser::Chromium,
        "firefox" | "librewolf" | "waterfox" | "floorp" | "zen" => Browser::Firefox,
        _ => Browser::Other,
    }
}

/// Tarayıcının kendi varsayılan motoruyla arama için komut satırı. `None`: bu tarayıcıda yol yok, adresle aranır.
/// Chromium "? metin" girdisini adres çubuğuna yazılmış arama gibi işler; başta "?" olduğu için metin hiçbir zaman
/// "--bayrak" sayılmaz. Firefox `-search` alır; "-" ile başlayan metin bayrak sanılmasın diye adres yoluna düşer.
pub fn search_args(kind: Browser, query: &str) -> Option<Vec<String>> {
    match kind {
        Browser::Chromium => Some(vec![format!("? {query}")]),
        Browser::Firefox if !query.starts_with('-') => Some(vec!["-search".into(), query.into()]),
        _ => None,
    }
}

/// Aranacak metni denetler: boş değil, denetim karakteri yok, sınır içinde.
pub fn clean_query(query: &str) -> Result<String, String> {
    let q = query.trim();
    if q.is_empty() {
        return Err("Aranacak metin boş.".into());
    }
    if ops::denetim_var(q) {
        return Err("Arama metninde denetim karakteri olamaz.".into());
    }
    Ok(q.chars().take(QUERY_MAX).collect())
}

// ───────────────────────────── Windows kısmı ─────────────────────────────

fn scan() -> Vec<Item> {
    fn walk(dir: &Path, folder: &str, depth: u8, out: &mut Vec<(String, String, PathBuf)>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if depth < DEPTH {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    walk(&path, &name, depth + 1, out);
                }
            } else if path.extension().and_then(|e| e.to_str()).is_some_and(|e| EXTENSIONS.iter().any(|x| x.eq_ignore_ascii_case(e)))
                && let Some(name) = path.file_stem().and_then(|s| s.to_str())
            {
                out.push((name.to_owned(), folder.to_owned(), path.clone()));
            }
        }
    }
    let mut raw = Vec::new();
    for (var, sub) in [("APPDATA", r"Microsoft\Windows\Start Menu\Programs"), ("ProgramData", r"Microsoft\Windows\Start Menu\Programs")] {
        if let Some(root) = std::env::var_os(var) {
            walk(&Path::new(&root).join(sub), "", 0, &mut raw);
        }
    }
    build(raw)
}

/// `https` adreslerini açan programın yolu (kullanıcının varsayılan tarayıcısı).
fn default_browser() -> Option<String> {
    use windows::Win32::UI::Shell::{ASSOCF_IS_PROTOCOL, ASSOCSTR_EXECUTABLE, AssocQueryStringW};
    use windows::core::{PWSTR, w};
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    unsafe { AssocQueryStringW(ASSOCF_IS_PROTOCOL, ASSOCSTR_EXECUTABLE, w!("https"), w!("open"), Some(PWSTR(buf.as_mut_ptr())), &mut len) }
        .ok()
        .ok()?;
    let text = String::from_utf16_lossy(&buf[..(len as usize).saturating_sub(1).min(buf.len())]);
    let text = text.trim_end_matches('\0').to_owned();
    (!text.is_empty() && Path::new(&text).exists()).then_some(text)
}

fn with_index<T>(app: &AppHandle, index: &Index, f: impl FnOnce(&[Item]) -> T) -> Result<T, String> {
    enabled(app)?;
    let mut guard = index.lock();
    let items = guard.get_or_insert_with(scan);
    Ok(f(items))
}

/// Çubuk açıldı: Başlat menüsü uygulamaları (ilk çağrıda taranır). Eşleştirme arayüzde yapılır.
#[tauri::command]
pub async fn launcher_apps(app: AppHandle, index: State<'_, Index>) -> Result<Vec<AppHit>, String> {
    with_index(&app, &index, |items| items.iter().map(|i| AppHit { id: i.id.clone(), name: i.name.clone(), folder: i.folder.clone() }).collect())
}

/// Seçilen uygulamayı açar (kimliğiyle; yol dizinden okunur).
#[tauri::command]
pub fn launcher_open(app: AppHandle, index: State<'_, Index>, id: String) -> Result<(), String> {
    let found = with_index(&app, &index, |items| items.iter().find(|i| i.id == id).map(|i| (i.name.clone(), i.path.clone())))?;
    let (name, path) = found.ok_or("Uygulama bulunamadı.")?;
    if win::shell_open(&path.to_string_lossy()) { Ok(()) } else { Err(format!("{name} açılamadı.")) }
}

/// Sonuç satırındaki simge (yalnız görünen satırlar için istenir; önbellek apps.rs'deki disk önbelleği).
#[tauri::command]
pub async fn launcher_icon(app: AppHandle, index: State<'_, Index>, id: String) -> Result<Option<String>, String> {
    let path = with_index(&app, &index, |items| items.iter().find(|i| i.id == id).map(|i| i.path.clone()))?;
    let Some(path) = path else { return Ok(None) };
    let dir = settings::data_dir(&app).map(|d| d.join("icons"));
    tauri::async_runtime::spawn_blocking(move || crate::apps::icon_url(&path.to_string_lossy(), dir.as_deref(), false))
        .await
        .map_err(|e| e.to_string())
}

/// Çubuk kapandı: dizin bellekten bırakılır.
#[tauri::command]
pub fn launcher_release(index: State<'_, Index>) {
    index.lock().take();
}

/// Hiçbir şeye uymayan metin: varsayılan tarayıcıda, tarayıcının kendi arama motoruyla arar. Tarayıcı tanınmazsa
/// Google adresiyle açılır.
#[tauri::command]
pub fn launcher_web(app: AppHandle, query: String) -> Result<(), String> {
    enabled(&app)?;
    search_web(&query)
}

/// Metni varsayılan tarayıcıda arar (F6 çubuğu ve Başlat menüsü).
pub fn search_web(query: &str) -> Result<(), String> {
    let q = clean_query(query)?;
    if let Some(exe) = default_browser()
        && let Some(args) = search_args(browser_kind(&exe), &q)
        && std::process::Command::new(&exe).args(&args).spawn().is_ok()
    {
        return Ok(());
    }
    let url = ops::arama_adresi("google", &q)?;
    if win::shell_open(&url) { Ok(()) } else { Err("Tarayıcı açılamadı.".into()) }
}

/// Yazılan adres ("github.com", "https://…") doğrudan açılır.
#[tauri::command]
pub fn launcher_url(app: AppHandle, url: String) -> Result<(), String> {
    enabled(&app)?;
    open_address(&url)
}

/// Yazılan adresi denetleyip açar.
pub fn open_address(url: &str) -> Result<(), String> {
    let url = url.trim();
    let full = if url.contains("://") { url.to_owned() } else { format!("https://{url}") };
    if !ops::adres_gecerli(&full) {
        return Err("Geçerli bir adres değil.".into());
    }
    if win::shell_open(&full) { Ok(()) } else { Err("Adres açılamadı.".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_drops_noise_and_duplicates() {
        let raw = vec![
            ("Notepad++".into(), "".into(), PathBuf::from(r"C:\u\Notepad++.lnk")),
            ("notepad++".into(), "Notepad++".into(), PathBuf::from(r"C:\p\Notepad++\Notepad++.lnk")),
            ("Uninstall Notepad++".into(), "Notepad++".into(), PathBuf::from(r"C:\p\u.lnk")),
            ("Discord'u kaldır".into(), "".into(), PathBuf::from(r"C:\p\k.lnk")),
            ("  ".into(), "".into(), PathBuf::from(r"C:\p\b.lnk")),
            ("Discord".into(), "Discord Inc".into(), PathBuf::from(r"C:\u\Discord.lnk")),
        ];
        let items = build(raw);
        let names: Vec<&str> = items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["Notepad++", "Discord"]);
        assert_eq!(items[0].folder, "");
        assert_eq!(items[0].id.len(), 16);
        assert_ne!(items[0].id, items[1].id);
    }

    #[test]
    fn browser_kinds() {
        assert_eq!(browser_kind(r"C:\Program Files\Google\Chrome\Application\chrome.exe"), Browser::Chromium);
        assert_eq!(browser_kind(r"C:\Program Files (x86)\Microsoft\Edge\Application\MSEDGE.EXE"), Browser::Chromium);
        assert_eq!(browser_kind(r"C:\Program Files\Mozilla Firefox\firefox.exe"), Browser::Firefox);
        assert_eq!(browser_kind(r"C:\x\iexplore.exe"), Browser::Other);
    }

    #[test]
    fn search_args_never_look_like_flags() {
        assert_eq!(search_args(Browser::Chromium, "--remote-debugging-port=1"), Some(vec!["? --remote-debugging-port=1".to_owned()]));
        assert_eq!(search_args(Browser::Firefox, "ankara hava"), Some(vec!["-search".to_owned(), "ankara hava".to_owned()]));
        assert_eq!(search_args(Browser::Firefox, "-profile x"), None);
        assert_eq!(search_args(Browser::Other, "x"), None);
    }

    #[test]
    fn query_is_checked() {
        assert!(clean_query("  ").is_err());
        assert!(clean_query("a\nb").is_err());
        assert_eq!(clean_query(" ankara ").as_deref(), Ok("ankara"));
        assert_eq!(clean_query(&"a".repeat(900)).map(|q| q.len()), Ok(QUERY_MAX));
    }
}
