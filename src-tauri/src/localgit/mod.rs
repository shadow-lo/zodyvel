//! Yerel Git (GitHub kaynağının "Depolarım" sekmesi): bilgisayardaki depolarda commitlenmemiş değişiklikler,
//! adadan commit, push, fetch, pull (yalnız ileri sarma) ve geri al (discard; dosya Geri Dönüşüm Kutusu'na).
//! GitHub Desktop'un yerine geçmez: birleştirme, dal değiştirme, çakışma çözme yok; onlar için GitHub Desktop.
//!
//! Hangi depolar: Ayarlar › Kaynaklar › GitHub'da eklenen klasörler (kendisi ya da 2 kat altındaki depolar),
//! "Yeni görev"in son klasörleri ve isteğe bağlı GitHub Desktop listesi (tek seferlik içe aktarma).
//! Ne zaman: yalnız kullanıcı isteyince (ayrıntı açılınca bir kez, "Yenile", commit/push sonrası). Yoklama,
//! dosya izleme, arka plan işi yok.
//!
//! Veri: dosya içeriği okunmaz, hiçbir yere gönderilmez; yalnız `git status` ve dosya boyutu. Ağa çıkan tek
//! şey kullanıcının Push, Fetch ve Pull'u (kendi GitHub'ına; Zodyvel'e bağlı GitHub tokenıyla, yoksa bilgisayarın kendi git girişiyle). Yeni gizli bilgi saklanmaz. Kayda yol ya
//! da dosya adı yazılmaz, yalnız sayılar. Commit ve push adada onay ister; hassas dosyalar ayrıca onaysız
//! commitlenemez (`core::plan_commit`).

pub mod core;
pub mod exec;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use serde::Serialize;
use crate::parts::Part;
use tauri::{AppHandle, Manager};

use crate::lang::tr;
use crate::debuglog;
use core::FileChange;

/// Son taramada bulunan depolar: commit/push yalnız bunlarda (başka yol kabul edilmez).
static KNOWN: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
/// O an commit/push süren depolar (aynı depoda iki işlem üst üste binmesin).
static BUSY: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());
static GIT: OnceLock<Option<PathBuf>> = OnceLock::new();

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoView {
    pub path: String,
    pub name: String,
    pub branch: Option<String>,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub files: Vec<FileChange>,
    pub more: u32,
    /// GitHub "sahip/depo" (küçük harf); GitHub'da değilse yok.
    pub slug: Option<String>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    /// `git.exe` bulundu mu.
    pub git: bool,
    pub repos: Vec<RepoView>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitResult {
    pub sha: String,
    pub pushed: bool,
    pub push_error: Option<String>,
}

fn enabled(app: &AppHandle) -> Result<(), String> {
    let settings = crate::settings::current(app);
    if settings.part_wanted(Part::Github) && settings.features.local_git { Ok(()) } else { Err(tr("Yerel Git kapalı (Ayarlar › Mesaj ve mail › GitHub).").into()) }
}

/// Yerel Git kapandı: taranmış depo listesi bellekten atılır (denetim D10).
pub fn forget() {
    KNOWN.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

fn git() -> Result<PathBuf, String> {
    GIT.get_or_init(exec::find_git).clone().ok_or_else(|| tr("Git bulunamadı. Git for Windows'u kur ya da GitHub Desktop'u güncelle.").into())
}

/// GitHub kaynağına bağlı token (Windows Kimlik Bilgisi Yöneticisi'nden; varsa). Push/fetch/pull'da yalnız
/// github.com'a giden isteklere eklenir; yoksa bilgisayarın kendi git girişi kullanılır.
fn token() -> Option<String> {
    crate::secrets::read("github-token")
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// Son taramadaki depo; yoksa hata (adadan gelen yol yalnız bu listeden biri olabilir).
fn known(path: &str) -> Result<PathBuf, String> {
    lock(&KNOWN).iter().find(|p| p.to_string_lossy() == path).cloned().ok_or_else(|| tr("Bu depo listede yok; Yenile'ye bas.").into())
}

/// Depoda tek işlem: bitince (hata olsa da) kilit kalkar.
fn exclusive<T>(repo: &Path, work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    if !lock(&BUSY).insert(repo.to_path_buf()) {
        return Err(tr("Bu depoda başka bir işlem sürüyor.").into());
    }
    let result = work();
    lock(&BUSY).remove(repo);
    result
}

/// `slug`: GitHub adresi de okunsun mu (ayrı bir git süreci).
fn view(git: &Path, repo: &Path, slug: bool) -> RepoView {
    let name = repo.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| repo.to_string_lossy().into_owned());
    let base = RepoView {
        path: repo.to_string_lossy().into_owned(),
        name,
        branch: None,
        upstream: None,
        ahead: 0,
        behind: 0,
        files: Vec::new(),
        more: 0,
        slug: None,
        error: None,
    };
    match exec::status(git, repo) {
        Ok(st) => RepoView {
            branch: st.branch,
            upstream: st.upstream,
            ahead: st.ahead,
            behind: st.behind,
            files: st.files,
            more: st.more,
            slug: slug.then(|| exec::github_remote(git, repo)).flatten(),
            ..base
        },
        Err(e) => RepoView { error: Some(e), ..base },
    }
}

fn scan(app: &AppHandle) -> Result<Overview, String> {
    scan_while(app, true, || true).ok_or_else(|| tr("Tarama yarıda kaldı.").into())
}

/// `still` yanlış dönünce sıradaki depolara bakmadan bırakır (`None`).
fn scan_while(app: &AppHandle, slug: bool, still: impl Fn() -> bool) -> Option<Overview> {
    let folders = crate::settings::current(app).git.folders;
    let recent: Vec<PathBuf> = crate::tasks::history::recent(&crate::tasks::projects_dir(), 12).into_iter().map(|r| PathBuf::from(r.path)).collect();
    let repos = core::discover(&folders, &recent);
    *lock(&KNOWN) = repos.clone();
    let Ok(git) = git() else { return Some(Overview { git: false, repos: Vec::new() }) };
    // Birkaç depo aynı anda (her biri ayrı `git status`).
    let mut views: Vec<RepoView> = Vec::with_capacity(repos.len());
    for chunk in repos.chunks(4) {
        if !still() {
            return None;
        }
        std::thread::scope(|s| {
            let handles: Vec<_> = chunk.iter().map(|r| s.spawn(|| view(&git, r, slug))).collect();
            views.extend(handles.into_iter().filter_map(|h| h.join().ok()));
        });
    }
    let dirty = views.iter().filter(|v| !v.files.is_empty()).count();
    debuglog::line(format!("yerel git: {} depo, {} değişiklikli", views.len(), dirty));
    Some(Overview { git: true, repos: views })
}

/// Başlat menüsünün "Değişiklikler" kartındaki depo: yalnız ad ve sayılar (yol, dal ve dosya adı yok).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoCount {
    pub name: String,
    /// Commitlenmemiş dosya.
    pub changes: u32,
    /// Gönderilmemiş commit.
    pub ahead: u32,
    pub failed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    /// `git.exe` bulundu mu.
    pub git: bool,
    pub repos: Vec<RepoCount>,
}

fn counts(ov: Overview) -> Counts {
    let repos = ov.repos.into_iter().map(|v| RepoCount { changes: v.files.len() as u32 + v.more, ahead: v.ahead, failed: v.error.is_some(), name: v.name });
    Counts { git: ov.git, repos: repos.collect() }
}

/// Kartın sayıları. Yerel Git kapalıysa ya da `still` yanlış dönüp tarama yarıda kaldıysa `None`.
pub async fn change_counts(app: AppHandle, still: fn() -> bool) -> Result<Option<Counts>, String> {
    if enabled(&app).is_err() {
        return Ok(None);
    }
    tauri::async_runtime::spawn_blocking(move || scan_while(&app, false, still).map(counts)).await.map_err(|e| e.to_string())
}

/// N4: bu kadar gündür kaydedilmemiş değişiklik hatırlatılır.
const STALE_DAYS: u32 = 3;
/// Olayda en çok bu kadar depo.
const UNSAVED_MAX: usize = 5;

/// N4: push edilmemiş ya da günlerdir kaydedilmemiş iş (nöbetin hatırlatması; Zody push etmez).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Unsaved {
    pub name: String,
    /// Push edilmemiş commit.
    pub ahead: u32,
    /// En eski kaydedilmemiş değişikliğin yaşı (gün; eşik altındaysa 0).
    pub stale_days: u32,
}

fn unsaved(name: &str, ahead: u32, oldest_days: u32) -> Option<Unsaved> {
    let stale_days = if oldest_days >= STALE_DAYS { oldest_days } else { 0 };
    (ahead > 0 || stale_days > 0).then(|| Unsaved { name: name.to_owned(), ahead, stale_days })
}

/// Değişen dosyaların en eskisinin yaşı (gün); yalnız dosya zamanı okunur, içerik değil.
fn oldest_days(repo: &Path, files: &[FileChange], now: std::time::SystemTime) -> u32 {
    files
        .iter()
        .filter(|f| f.kind != "deleted")
        .filter_map(|f| std::fs::metadata(repo.join(&f.path)).and_then(|m| m.modified()).ok())
        .filter_map(|t| now.duration_since(t).ok())
        .map(|d| (d.as_secs() / 86_400) as u32)
        .max()
        .unwrap_or(0)
}

/// N4: nöbetin yerel bakışı. Ağa çıkmaz (`git status` ve dosya zamanı); yalnız Yerel Git açıkken. Hata olursa boş.
pub fn watch_scan(app: &AppHandle) -> Vec<Unsaved> {
    if enabled(app).is_err() {
        return Vec::new();
    }
    let Ok(ov) = scan(app) else { return Vec::new() };
    let now = std::time::SystemTime::now();
    let mut out: Vec<Unsaved> = ov
        .repos
        .iter()
        .filter(|v| v.error.is_none())
        .filter_map(|v| unsaved(&v.name, if v.upstream.is_some() { v.ahead } else { 0 }, oldest_days(Path::new(&v.path), &v.files, now)))
        .collect();
    out.sort_by_key(|u| std::cmp::Reverse((u.ahead, u.stale_days)));
    out.truncate(UNSAVED_MAX);
    out
}

/// Depolar ve değişiklikleri (adada "Depolarım" açılınca ve "Yenile"de).
#[tauri::command]
pub async fn git_overview(app: AppHandle) -> Result<Overview, String> {
    enabled(&app)?;
    tauri::async_runtime::spawn_blocking(move || scan(&app)).await.map_err(|e| e.to_string())?
}

/// Seçilen dosyaları commitler; `push` ise ardından gönderir. Push hatası commit'i geri almaz.
#[tauri::command]
pub async fn git_commit(app: AppHandle, path: String, message: String, files: Vec<String>, allow_sensitive: Vec<String>, push: bool) -> Result<CommitResult, String> {
    enabled(&app)?;
    let repo = known(&path)?;
    let git = git()?;
    tauri::async_runtime::spawn_blocking(move || {
        exclusive(&repo, || {
            let sha = exec::commit(&git, &repo, &message, &files, &allow_sensitive)?;
            debuglog::line(format!("yerel git: commit ({} dosya)", files.len()));
            let push_error = push.then(|| exec::push(&git, &repo, token().as_deref()).err()).flatten();
            if push {
                debuglog::line(if push_error.is_some() { "yerel git: push başarısız" } else { "yerel git: push" });
            }
            Ok(CommitResult { sha, pushed: push && push_error.is_none(), push_error })
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Gönderilmemiş commitleri dalın uzak dalına gönderir (zorlamasız).
#[tauri::command]
pub async fn git_push(app: AppHandle, path: String) -> Result<(), String> {
    enabled(&app)?;
    let repo = known(&path)?;
    let git = git()?;
    tauri::async_runtime::spawn_blocking(move || {
        exclusive(&repo, || {
            let result = exec::push(&git, &repo, token().as_deref());
            debuglog::line(if result.is_ok() { "yerel git: push" } else { "yerel git: push başarısız" });
            result
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Seçilen dosyaların değişikliklerini geri alır; dosyaların şimdiki hâli Geri Dönüşüm Kutusu'na gider.
#[tauri::command]
pub async fn git_discard(app: AppHandle, path: String, files: Vec<String>) -> Result<u32, String> {
    enabled(&app)?;
    let repo = known(&path)?;
    let git = git()?;
    tauri::async_runtime::spawn_blocking(move || {
        exclusive(&repo, || {
            let result = exec::discard(&git, &repo, &files);
            debuglog::line(match &result {
                Ok(n) => format!("yerel git: geri al ({n} dosya)"),
                Err(_) => "yerel git: geri al başarısız".into(),
            });
            result.map(|n| n as u32)
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// GitHub'daki durumu indirir (dosyalar değişmez).
#[tauri::command]
pub async fn git_fetch(app: AppHandle, path: String) -> Result<(), String> {
    enabled(&app)?;
    let repo = known(&path)?;
    let git = git()?;
    tauri::async_runtime::spawn_blocking(move || exclusive(&repo, || exec::fetch(&git, &repo, token().as_deref()))).await.map_err(|e| e.to_string())?
}

/// GitHub'daki yeni commitleri alır (yalnız ileri sarma; birleştirme yok).
#[tauri::command]
pub async fn git_pull(app: AppHandle, path: String) -> Result<(), String> {
    enabled(&app)?;
    let repo = known(&path)?;
    let git = git()?;
    tauri::async_runtime::spawn_blocking(move || {
        exclusive(&repo, || {
            let result = exec::pull(&git, &repo, token().as_deref());
            debuglog::line(if result.is_ok() { "yerel git: pull" } else { "yerel git: pull başarısız" });
            result
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Deponun klasörünü Gezgin'de açar.
#[tauri::command]
pub fn git_open_folder(app: AppHandle, path: String) -> Result<(), String> {
    enabled(&app)?;
    let repo = known(&path)?;
    if crate::win::shell_open(&repo.to_string_lossy()) { Ok(()) } else { Err(tr("Klasör açılamadı.").into()) }
}

/// Ayarlar › "Klasör ekle": Windows klasör seçicisi. Vazgeçilirse `None`.
#[tauri::command]
pub async fn git_pick_folder(app: AppHandle) -> Result<Option<String>, String> {
    let owner = app.get_webview_window("settings").and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize);
    let picked = tauri::async_runtime::spawn_blocking(move || crate::win::pick_folder(owner, tr("Depo ya da depoların olduğu klasörü seç")))
        .await
        .map_err(|e| e.to_string())?;
    Ok(picked.and_then(|p| core::clean_folder(&p)))
}

/// Ayarlar › "GitHub Desktop'tan al": GitHub Desktop'un depo listesindeki, diskte hâlâ duran depolar.
/// Yalnız yol okunur; GitHub Desktop'un hiçbir dosyası değişmez.
#[tauri::command]
pub async fn git_desktop_repos() -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let base = std::env::var_os("APPDATA").map(PathBuf::from).ok_or(tr("GitHub Desktop bulunamadı."))?;
        let db = base.join("GitHub Desktop").join("IndexedDB").join("file__0.indexeddb.leveldb");
        let entries = std::fs::read_dir(&db).map_err(|_| tr("GitHub Desktop'un depo listesi bulunamadı.").to_string())?;
        let mut found = BTreeSet::new();
        let mut budget: u64 = 64 * 1024 * 1024;
        for entry in entries.flatten() {
            let path = entry.path();
            let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            let size = entry.metadata().map(|m| m.len()).unwrap_or(u64::MAX);
            if !matches!(ext.as_str(), "log" | "ldb") || size > budget {
                continue;
            }
            budget -= size;
            let Ok(bytes) = std::fs::read(&path) else { continue };
            for p in core::desktop_paths(&bytes) {
                if core::is_repo(Path::new(&p)) {
                    found.insert(p);
                }
            }
        }
        debuglog::line(format!("yerel git: GitHub Desktop'tan {} depo", found.len()));
        Ok(found.into_iter().take(core::MAX_REPOS).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsaved_needs_unpushed_commits_or_old_changes() {
        assert_eq!(unsaved("a", 2, 0), Some(Unsaved { name: "a".into(), ahead: 2, stale_days: 0 }));
        assert_eq!(unsaved("a", 0, 4), Some(Unsaved { name: "a".into(), ahead: 0, stale_days: 4 }));
        assert_eq!(unsaved("a", 0, STALE_DAYS - 1), None, "yeni değişiklik hatırlatılmaz");
        assert_eq!(unsaved("a", 0, 0), None);
    }

    /// Başlat menüsüne yalnız ad ve sayılar gider.
    #[test]
    fn menu_counts_carry_no_paths_or_file_names() {
        let file = |path: &str| FileChange { path: path.into(), kind: "modified", ..Default::default() };
        let repo = |name: &str, files, more, error: Option<&str>| RepoView {
            path: format!("C:\\gizli\\{name}"),
            name: name.into(),
            branch: Some("dal".into()),
            upstream: None,
            ahead: 1,
            behind: 0,
            files,
            more,
            slug: None,
            error: error.map(Into::into),
        };
        let got = counts(Overview { git: true, repos: vec![repo("a", vec![file("sir.txt"), file("b.rs")], 3, None), repo("b", vec![], 0, Some("C:\\gizli okunamadı"))] });
        assert_eq!(got.repos[0], RepoCount { name: "a".into(), changes: 5, ahead: 1, failed: false });
        assert!(got.repos[1].failed);
        let json = serde_json::to_string(&got).unwrap();
        assert!(!json.contains("gizli") && !json.contains("sir") && !json.contains("dal"), "{json}");
    }
}
