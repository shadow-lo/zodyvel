//! F6 arama çubuğu: uygulama dizini, Windows ayarları, web araması.
//!
//! Özellik (Özellikler → Arama çubuğu) kapalıyken her komut reddeder ve hiçbir şey tutulmaz. Açıkken dizin çubuk
//! ilk açıldığında bir kez taranır, çubuk kapanınca (`launcher_release`) bırakılır: dosya izleyici, zamanlayıcı,
//! arka plan iş parçacığı yok. Uygulamalar Başlat menüsüyle aynı listeden gelir (`start/apps.rs`, Mağaza uygulamaları
//! içinde). Sorgu hiçbir yere kaydedilmez. Arayüz yol vermez, yalnız kimlik verir; dizinde olmayan kimlik açılmaz.
//! Web araması varsayılan tarayıcıya devredilir (Zodyvel ağa istek atmaz).

use std::path::Path;

use serde::Serialize;
use tauri::AppHandle;

use crate::lang::{tr, trf};
use crate::dock::icons;
use crate::start::apps::{self, App, FOLDER, blocking};
use crate::winsettings::{self, Cache};
use crate::{actions::ops, settings, win};

/// Tek sorgunun en uzun hâli (tarayıcıya giden).
const QUERY_MAX: usize = 500;
static INDEX: Cache<Vec<App>> = Cache::new();

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct AppHit {
    pub id: String,
    pub name: String,
    /// Aynı adlı uygulamaları ayıran kısa bilgi (ör. sürüm klasörü); tek ise boş.
    pub note: String,
}

fn enabled(app: &AppHandle) -> Result<(), String> {
    if settings::current(app).features.quick_search { Ok(()) } else { Err(tr("Arama çubuğu kapalı (Ayarlar › Özellikler).").into()) }
}

// ───────────────────────────── saf kısım ─────────────────────────────

/// Kaldırma/yardım kısayolları listede gürültü: atlanır.
pub fn noise(name: &str) -> bool {
    let n = name.to_lowercase();
    ["uninstall", "kaldır", "remove ", "readme", "release notes"].iter().any(|w| n.contains(w))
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
        return Err(tr("Aranacak metin boş.").into());
    }
    if ops::denetim_var(q) {
        return Err(tr("Arama metninde denetim karakteri olamaz.").into());
    }
    Ok(q.chars().take(QUERY_MAX).collect())
}

// ───────────────────────────── Windows kısmı ─────────────────────────────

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

/// Kimliği verilen uygulamanın adı; dizinde yoksa hata.
fn name_of(id: &str) -> Result<String, String> {
    INDEX.get(apps::read).iter().find(|a| a.id == id).map(|a| a.name.clone()).ok_or_else(|| tr("Uygulama bulunamadı.").into())
}

/// Çubuk açıldı: bütün uygulamalar (ilk çağrıda taranır). Eşleştirme arayüzde yapılır.
#[tauri::command]
pub async fn launcher_apps(app: AppHandle) -> Result<Vec<AppHit>, String> {
    enabled(&app)?;
    blocking(|| INDEX.get(apps::read).iter().map(|a| AppHit { id: a.id.clone(), name: a.name.clone(), note: a.note.clone() }).collect()).await
}

/// Seçilen uygulamayı açar (yalnız dizindeki kimlik).
#[tauri::command]
pub async fn launcher_open(app: AppHandle, id: String) -> Result<(), String> {
    enabled(&app)?;
    blocking(move || {
        let name = name_of(&id)?;
        if win::shell_open(&format!("{FOLDER}{id}")) { Ok(()) } else { Err(trf!("{0} açılamadı.", name)) }
    })
    .await?
}

/// Sonuç satırındaki simge (yalnız görünen satırlar için istenir; burada saklanmaz).
#[tauri::command]
pub async fn launcher_icon(app: AppHandle, id: String) -> Result<Option<String>, String> {
    enabled(&app)?;
    blocking(move || name_of(&id).ok().and_then(|_| icons::item_icon_fresh(&format!("{FOLDER}{id}")))).await
}

/// Windows ayarları ve Denetim Masası (arama yazılınca bir kez istenir).
#[tauri::command]
pub async fn launcher_settings(app: AppHandle) -> Result<Vec<winsettings::Hit>, String> {
    enabled(&app)?;
    blocking(winsettings::list).await
}

/// Seçilen Windows ayarını açar.
#[tauri::command]
pub async fn launcher_setting_open(app: AppHandle, id: String) -> Result<(), String> {
    enabled(&app)?;
    blocking(move || winsettings::open(&id)).await?
}

/// Çubuk kapandı: dizinler bellekten bırakılır.
#[tauri::command]
pub fn launcher_release() {
    INDEX.release();
    winsettings::release();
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
    if win::shell_open(&url) { Ok(()) } else { Err(tr("Tarayıcı açılamadı.").into()) }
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
        return Err(tr("Geçerli bir adres değil.").into());
    }
    if win::shell_open(&full) { Ok(()) } else { Err(tr("Adres açılamadı.").into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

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
