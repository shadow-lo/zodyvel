//! AI aracı plan limiti (Ayarlar → Özellikler → Plan limiti): AI aracı durum satırına köprü kurulumu
//! ve köprünün hesap başına yazdığı `~/.zodyvel/limits/<anahtar>.json` dosyalarının okunması (Z7: iki kart).
//!
//! - Kurulum `connections_prepare` ile aynı yoldan: önce önizleme ve yedek, uygulama `connections_apply`.
//! - Kullanıcının durum satırı silinmez: komutu kayda onaltılık eklenir (`--chain`), köprü onu aynen
//!   çalıştırır; kaldırınca geri yazılır. `padding`, `refreshInterval` gibi alanlar olduğu gibi kalır.
//! - Özellik kapalıyken dosya okunmaz.

use std::path::PathBuf;

use serde::Serialize;
use serde_json::{Map, Value, json};
use tauri::{AppHandle, State};
use zodyvel_hook::Provider;
use zodyvel_hook::limits::{self, CHAIN_FLAG, LIMITS_DIR, LIMITS_FILE, STATUSLINE_MARKER};

use super::setup::{self, Plan, PreviewView, Setup};
use super::hookbin;
use crate::lang::{tr, trf};

const KEY: &str = "statusLine";

/// Ayar dosyasına yazılan komut. AI aracı durum satırını Git Bash ya da PowerShell ile çalıştırır:
/// ikisinde de çalışsın diye ters bölü yerine düz bölü, boşluklu yolda kısa (8.3) yol.
fn hook_command(hook_path: &str) -> String {
    let path = if hook_path.contains(' ') {
        setup::short_path(hook_path).filter(|p| !p.contains(' ')).unwrap_or_else(|| format!("\"{hook_path}\""))
    } else {
        hook_path.to_owned()
    };
    format!("{} {STATUSLINE_MARKER}", path.replace('\\', "/"))
}

fn command_of(root: &Map<String, Value>) -> &str {
    root.get(KEY).and_then(|v| v.get("command")).and_then(Value::as_str).unwrap_or("")
}

fn is_ours(command: &str) -> bool {
    command.split_whitespace().any(|p| p == STATUSLINE_MARKER)
}

/// Kullanıcının kendi durum satırı komutu: bizimkiyse içine saklanan, değilse dosyadaki.
fn original(root: &Map<String, Value>) -> Option<String> {
    let command = command_of(root);
    if is_ours(command) { limits::chained(command) } else { Some(command.to_owned()).filter(|c| !c.trim().is_empty()) }
}

/// Yeni dosya içeriği ve değişiklik özeti. Diskte hiçbir şey değiştirmez.
pub fn plan(mut root: Map<String, Value>, install: bool, hook_path: &str) -> Result<Plan, String> {
    if root.get(KEY).is_some_and(|v| !v.is_object()) {
        return Err(tr("`statusLine` alanı beklenen biçimde değil; otomatik düzenlenmedi.").into());
    }
    let ours = is_ours(command_of(&root));
    let original = original(&root);
    let mut changes = Vec::new();
    if install {
        let mut command = hook_command(hook_path);
        if let Some(original) = &original {
            command = format!("{command} {CHAIN_FLAG} {}", limits::hex_encode(original));
        }
        let entry = root.entry(KEY).or_insert_with(|| json!({}));
        let object = entry.as_object_mut().expect("nesne");
        object.insert("type".into(), json!("command"));
        object.insert("command".into(), json!(command));
        if ours {
            changes.push(tr("Zodyvel durum satırı kaydı yenilenecek.").to_owned());
        }
        match &original {
            Some(original) => changes.push(trf!("Mevcut durum satırın korunur: “{0}” Zodyvel'den sonra aynı bilgiyle çalışır, çıktısı aynen görünür.", original)),
            None => changes.push(
                tr("Şu an durum satırın yok: Claude Code'un altında kısa bir limit yazısı çıkar (ör. “Claude %23 · hafta %41”). \
                 Durum satırı varken Claude Code alttaki bazı kısayol ipuçlarını göstermez.")
                    .to_owned(),
            ),
        }
        changes.push(
            tr("Claude Code her yanıttan sonra 5 saatlik ve haftalık limit yüzdesini verir; köprü bunu hesap başına %USERPROFILE%\\.zodyvel\\limits\\ klasörüne yazar. \
             İnternete bir şey gönderilmez.")
                .to_owned(),
        );
        changes.push(tr("Limitler yalnız Claude Pro/Max aboneliğinde ve oturumdaki ilk yanıttan sonra gelir.").to_owned());
    } else if !ours {
        changes.push(tr("Kaldırılacak Zodyvel durum satırı yok.").to_owned());
    } else if let Some(original) = original {
        root[KEY]["command"] = json!(original);
        changes.push(trf!("Önceki durum satırın geri gelir: “{0}”.", original));
    } else {
        root.remove(KEY);
        changes.push(tr("Zodyvel durum satırı kaldırılacak (öncesinde durum satırın yoktu).").to_owned());
    }
    changes.push(tr("Diğer ayarların ve hook'ların değişmeden kalır.").to_owned());
    let mut text = serde_json::to_string_pretty(&Value::Object(root)).map_err(|e| e.to_string())?;
    text.push('\n');
    Ok(Plan { text, changes })
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusInspection {
    pub path: String,
    pub installed: bool,
    /// Kullanıcının kendi durum satırı komutu (kuruluysa içinde saklanan).
    pub original: Option<String>,
    pub error: Option<String>,
    pub hook_ready: bool,
}

/// Hangi `settings.json`: `dir` boşsa varsayılan AI aracı klasörü, değilse (Z7: 2. hesap) seçilen klasör.
/// Seçilen klasör var olmalı (AI aracı o klasörde bir kez giriş yapınca oluşur).
fn settings_path(dir: Option<&str>) -> Result<PathBuf, String> {
    match dir.map(str::trim).filter(|d| !d.is_empty()) {
        None => Ok(setup::target_path(Provider::Claude)),
        Some(dir) => {
            let dir = PathBuf::from(dir);
            if !dir.is_absolute() || !dir.is_dir() {
                return Err(tr("Klasör bulunamadı. Önce o hesapla Claude Code'a bu klasörde giriş yap (CLAUDE_CONFIG_DIR).").into());
            }
            Ok(dir.join("settings.json"))
        }
    }
}

#[tauri::command]
pub fn statusline_inspect(dir: Option<String>) -> StatusInspection {
    let path = match settings_path(dir.as_deref()) {
        Ok(path) => path,
        Err(e) => return StatusInspection { path: dir.unwrap_or_default(), installed: false, original: None, error: Some(e), hook_ready: hookbin::ready() },
    };
    let read = setup::read(&path).and_then(|b| setup::decode(&b)).and_then(|t| setup::parse(t.as_deref()));
    let (installed, original, error) = match read {
        Ok(root) => (is_ours(command_of(&root)), original(&root), None),
        Err(e) => (false, None, Some(e)),
    };
    StatusInspection { path: path.display().to_string(), installed, original, error, hook_ready: hookbin::ready() }
}

/// Önizleme; uygulama `connections_apply` ile.
#[tauri::command]
pub fn statusline_prepare(setup: State<'_, Setup>, action: String, dir: Option<String>) -> Result<PreviewView, String> {
    let install = match action.as_str() {
        "install" => true,
        "remove" => false,
        _ => return Err(tr("Geçersiz işlem.").into()),
    };
    if install && !hookbin::ready() {
        return Err(tr("zodyvel-hook.exe bulunamadı; uygulamayı yeniden başlatmayı dene.").into());
    }
    let path = settings_path(dir.as_deref())?;
    let bytes = setup::read(&path)?;
    let root = setup::parse(setup::decode(&bytes)?.as_deref())?;
    let mut plan = plan(root, install, &hookbin::installed_path().display().to_string())?;
    Ok(setup::remember(&setup, Provider::Claude, path, &bytes, &mut plan))
}

// ---- Okuma (Z7: iki hesap) ----
//
// Kullanıcı iki farklı AI aracı hesabı kullanır (masaüstü ve CLI her birleşimde): her zaman iki kart. Köprü her
// AI aracı ayar klasörü için ayrı dosya yazar (`~/.zodyvel/limits/<anahtar>.json`, hook `limits.rs`).
// 1. kart: varsayılan klasör (`*_CONFIG_DIR`, yoksa `%USERPROFILE%\.<araç>`); 2. kart: Ayarlar'da
// seçilen klasör, seçilmediyse en son görülen diğer hesap dosyası. Veri yoksa kart boş gelir; arayüz "son
// bilinen" ve "Kullanımı aç" gösterir, tahmin uydurmaz. Token, kimlik dosyası, masaüstü deposu okunmaz; ağ yok.
//
// Yoklama yok: klasör değişince (`FindFirstChangeNotificationW`, iş parçacığı olay beklerken uyur) okunur ve
// `limits://changed` yayılır. Özellik kapalıyken iş parçacığı yoktur, dosya okunmaz.

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Window {
    /// Kullanılan yüzde (0–100).
    pub pct: f64,
    /// Sıfırlanma anı (ms). Geçmişse pencere yenilenmiş demektir (arayüz "yenilendi" der).
    pub resets_at: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    /// 1 ya da 2.
    pub slot: u8,
    /// Kullanıcının verdiği ad ("İş", "Kişisel"); boşsa arayüz "1. hesap" yazar.
    pub label: String,
    /// AI aracı ayar klasörü (ikinci hesap için seçilmediyse ve dosya da yoksa boş).
    pub dir: String,
    /// Son yazan AI aracının giriş noktası (`*_CODE_ENTRYPOINT`: "cli", "sdk-…", masaüstü…); bilinmiyorsa boş.
    pub entry: String,
    pub five_hour: Option<Window>,
    pub seven_day: Option<Window>,
    /// Son görülme (ms; köprü en çok 5 dk'da bir tazeler). 0: hiç veri yok.
    pub at: u64,
}

/// `~/.zodyvel` (köprünün kurulduğu `bin`'in üstü).
fn zodyvel_dir() -> PathBuf {
    let bin = hookbin::installed_path();
    bin.parent().and_then(|p| p.parent()).map(PathBuf::from).unwrap_or_default()
}

fn limits_dir() -> PathBuf {
    zodyvel_dir().join(LIMITS_DIR)
}

/// Bu Zodyvel'in gördüğü varsayılan AI aracı klasörü.
pub fn default_dir() -> String {
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    limits::config_dir(std::env::var("CLAUDE_CONFIG_DIR").ok().as_deref(), &home)
}

/// L1: limit bekleyişinde en çok bu kadar ileri bir yenilenme beklenir (5 saatlik pencere + pay); daha uzağı
/// haftalık limittir, kendiliğinden devam edilmez.
pub const LIMIT_RESUME_MAX_MS: u64 = 5 * 60 * 60 * 1000 + 30 * 60 * 1000;

/// L1: hesabın limitinin yenileneceği an (ms). Dolu (%99+) pencerelerin en geç yenileneni, yoksa 5 saatlik
/// pencere; bilinmiyorsa, geçmişse ya da çok uzaksa (haftalık) `None`.
pub fn limit_reset_of(account: &Account, now: u64) -> Option<u64> {
    let windows = [account.five_hour.as_ref(), account.seven_day.as_ref()];
    let full = windows.into_iter().flatten().filter(|w| w.resets_at > now && w.pct >= 99.0).map(|w| w.resets_at).max();
    let at = full.or_else(|| account.five_hour.as_ref().filter(|w| w.resets_at > now).map(|w| w.resets_at))?;
    (at - now <= LIMIT_RESUME_MAX_MS).then_some(at)
}

/// L1: köprünün bildirdiği hesap anahtarının (16 hex) limit dosyasından yenilenme anı. Durum satırı kurulu
/// değilse dosya yoktur: `None` (kendiliğinden devam edilmez, kullanıcı "Devam" der).
pub fn limit_reset(account_key: &str, now: u64) -> Option<u64> {
    if account_key.len() != 16 || !account_key.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let path = limits_dir().join(format!("{account_key}.json"));
    if std::fs::metadata(&path).ok()?.len() > 16 * 1024 {
        return None;
    }
    limit_reset_of(&parse_account(&std::fs::read_to_string(path).ok()?)?, now)
}

/// Dosya içeriğinden kart verisi (pencereler süresi geçmiş olsa da gelir; `slot` ve `label` sonra konur).
pub fn parse_account(text: &str) -> Option<Account> {
    let root: Value = serde_json::from_str(text).ok()?;
    let window = |key: &str| {
        let w = root.get(key)?;
        let pct = w.get("pct")?.as_f64()?.clamp(0.0, 100.0);
        let resets_at = w.get("resetsAt")?.as_u64()?.saturating_mul(1000);
        Some(Window { pct, resets_at })
    };
    let s = |key: &str| root.get(key).and_then(Value::as_str).unwrap_or("").chars().take(400).collect::<String>();
    let (five, week) = (window("fiveHour"), window("sevenDay"));
    if five.is_none() && week.is_none() {
        return None;
    }
    Some(Account { slot: 0, label: String::new(), dir: s("dir"), entry: s("entry"), five_hour: five, seven_day: week, at: root.get("at").and_then(Value::as_u64).unwrap_or(0) })
}

fn empty(slot: u8, label: &str, dir: String) -> Account {
    Account { slot, label: label.to_owned(), dir, entry: String::new(), five_hour: None, seven_day: None, at: 0 }
}

fn filled(slot: u8, label: &str, dir: String, text: &str) -> Account {
    match parse_account(text) {
        Some(file) => Account { slot, label: label.to_owned(), dir: if file.dir.is_empty() { dir } else { file.dir }, ..file },
        None => empty(slot, label, dir),
    }
}

/// Hesap anahtarı (köprüden) hangi kartın: ikinci hesabın klasörü seçiliyse yalnız o, değilse birinciden başka her
/// klasör ikinci karttır. Anahtar yoksa ya da tanınmıyorsa birinci.
pub fn slot_of(prefs: &crate::settings::LimitPrefs, first_dir: &str, key: Option<&str>) -> u8 {
    let Some(key) = key.filter(|k| *k != limits::account_key(first_dir)) else { return 1 };
    let second = prefs.second_dir.trim();
    if second.is_empty() || key == limits::account_key(second) { 2 } else { 1 }
}

/// İki kart. `files`: (anahtar, içerik) — klasördeki hesap dosyaları; `legacy`: Z7 öncesi tek dosya.
pub fn accounts(prefs: &crate::settings::LimitPrefs, first_dir: &str, files: &[(String, String)], legacy: Option<&str>) -> Vec<Account> {
    let first_key = limits::account_key(first_dir);
    let find = |key: &str| files.iter().find(|(k, _)| k == key).map(|(_, t)| t.as_str());
    let first = match find(&first_key).or(legacy) {
        Some(text) => filled(1, &prefs.first, first_dir.to_owned(), text),
        None => empty(1, &prefs.first, first_dir.to_owned()),
    };
    let second_dir = prefs.second_dir.trim();
    let second = if !second_dir.is_empty() {
        let key = limits::account_key(second_dir);
        if key == first_key {
            empty(2, &prefs.second, second_dir.to_owned())
        } else {
            find(&key).map_or_else(|| empty(2, &prefs.second, second_dir.to_owned()), |t| filled(2, &prefs.second, second_dir.to_owned(), t))
        }
    } else {
        // Seçilmediyse: en son görülen diğer hesap.
        files
            .iter()
            .filter(|(k, _)| *k != first_key)
            .map(|(_, t)| filled(2, &prefs.second, String::new(), t))
            .filter(|a| a.at > 0 || a.five_hour.is_some() || a.seven_day.is_some())
            .max_by_key(|a| a.at)
            .unwrap_or_else(|| empty(2, &prefs.second, String::new()))
    };
    vec![first, second]
}

/// Klasördeki hesap dosyaları (en çok 16; büyük ya da garip dosya okunmaz).
fn read_files() -> Vec<(String, String)> {
    let Ok(entries) = std::fs::read_dir(limits_dir()) else { return Vec::new() };
    let mut out = Vec::new();
    for entry in entries.flatten().take(64) {
        let path = entry.path();
        let Some(key) = path.file_stem().and_then(|s| s.to_str()).filter(|k| k.len() == 16 && k.bytes().all(|b| b.is_ascii_hexdigit())) else { continue };
        if path.extension().and_then(|e| e.to_str()) != Some("json") || entry.metadata().map_or(true, |m| m.len() > 16 * 1024) {
            continue;
        }
        if let Ok(text) = std::fs::read_to_string(&path) {
            out.push((key.to_owned(), text));
        }
        if out.len() >= 16 {
            break;
        }
    }
    out
}

fn current(app: &AppHandle) -> Vec<Account> {
    let settings = crate::settings::current(app);
    let legacy = std::fs::read_to_string(zodyvel_dir().join(LIMITS_FILE)).ok();
    accounts(&settings.limits, &default_dir(), &read_files(), legacy.as_deref())
}

/// Özellik kapalıysa boş. Arayüz açılışta bir kez ister; sonrası `limits://changed`.
#[tauri::command]
pub fn plan_accounts(app: AppHandle) -> Vec<Account> {
    if !crate::settings::current(&app).features.plan_limit {
        return Vec::new();
    }
    current(&app)
}

/// "Kullanımı aç": sohbet sitesi kullanım sayfası varsayılan tarayıcıda (sabit adres; Zodyvel'in kendisi ağa çıkmaz).
#[tauri::command]
pub fn plan_usage_open() -> Result<(), String> {
    if crate::win::shell_open("https://claude.ai/settings/usage") { Ok(()) } else { Err(tr("Tarayıcı açılamadı.").into()) }
}

/// Klasör izleyicisi: özellik açılınca başlar, kapanınca durur (`configure`, ayar değişince çağrılır).
mod watch {
    use std::sync::Mutex;
    use std::time::Duration;

    use tauri::{AppHandle, Emitter};
    use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::Storage::FileSystem::{
        FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification,
    };
    use windows::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects};
    use windows::core::HSTRING;

    /// Durdurma olayı (HANDLE sayısal değeri; iş parçacığı arası taşınabilsin diye).
    static STOP: Mutex<Option<isize>> = Mutex::new(None);

    pub fn configure(app: &AppHandle, on: bool) {
        let mut stop = STOP.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(handle) = stop.take() {
            // SAFETY: olay bu modülde oluşturuldu; iş parçacığı uyanıp kendisi kapatır.
            unsafe {
                let _ = SetEvent(HANDLE(handle as *mut _));
            }
        }
        if !on {
            return;
        }
        let dir = super::limits_dir();
        let _ = std::fs::create_dir_all(&dir);
        // SAFETY: elle sıfırlanan, başta kapalı adsız olay.
        let Ok(event) = (unsafe { CreateEventW(None, true, false, None) }) else { return };
        *stop = Some(event.0 as isize);
        let app = app.clone();
        let event = event.0 as isize;
        let _ = std::thread::Builder::new().name("zodyvel-limits".into()).spawn(move || run(app, dir, event));
        drop(stop);
    }

    fn run(app: AppHandle, dir: std::path::PathBuf, stop: isize) {
        let stop = HANDLE(stop as *mut _);
        // SAFETY: dizin tanıtıcısı yalnız bu iş parçacığında kullanılır ve sonda kapatılır.
        let change = unsafe { FindFirstChangeNotificationW(&HSTRING::from(dir.as_os_str()), false, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE) };
        let Ok(change) = change else {
            unsafe {
                let _ = CloseHandle(stop);
            }
            return;
        };
        let mut last = super::current(&app);
        let _ = app.emit("limits://changed", &last);
        loop {
            // Olay gelene dek uyur (CPU 0).
            let hit = unsafe { WaitForMultipleObjects(&[change, stop], false, INFINITE) };
            if hit != WAIT_OBJECT_0 {
                break;
            }
            // Köprü geçici dosya + ad değiştirme yapar: birkaç bildirim üst üste gelir, bir kez okunur.
            std::thread::sleep(Duration::from_millis(150));
            unsafe {
                let _ = FindNextChangeNotification(change);
            }
            let next = super::current(&app);
            if next != last {
                let _ = app.emit("limits://changed", &next);
                last = next;
            }
        }
        unsafe {
            let _ = FindCloseChangeNotification(change);
            let _ = CloseHandle(stop);
        }
    }
}

/// Ayar değişince ve açılışta: özellik açıksa izleyici çalışır, kapalıysa durur ve arayüze boş liste gider.
pub fn configure(app: &AppHandle) {
    let on = crate::settings::current(app).features.plan_limit;
    watch::configure(app, on);
    if !on {
        let _ = tauri::Emitter::emit(app, "limits://changed", Vec::<Account>::new());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limit_reset_picks_full_window_and_skips_weekly() {
        const H: u64 = 3_600_000;
        let acc = |five: Option<(f64, u64)>, week: Option<(f64, u64)>| Account {
            slot: 1,
            label: String::new(),
            dir: String::new(),
            entry: String::new(),
            five_hour: five.map(|(pct, resets_at)| Window { pct, resets_at }),
            seven_day: week.map(|(pct, resets_at)| Window { pct, resets_at }),
            at: 0,
        };
        let now = 100 * H;
        assert_eq!(limit_reset_of(&acc(Some((100.0, now + 2 * H)), Some((40.0, now + 90 * H))), now), Some(now + 2 * H));
        // Veri tam %100 değilse (son tazeleme önce) 5 saatlik pencere.
        assert_eq!(limit_reset_of(&acc(Some((96.0, now + H)), None), now), Some(now + H));
        // Haftalık dolu: çok uzak, kendiliğinden devam yok.
        assert_eq!(limit_reset_of(&acc(Some((100.0, now + H)), Some((100.0, now + 50 * H))), now), None);
        // Geçmiş ya da hiç veri yok.
        assert_eq!(limit_reset_of(&acc(Some((100.0, now - H)), None), now), None);
        assert_eq!(limit_reset_of(&acc(None, None), now), None);
        assert_eq!(limit_reset("../x", now), None);
    }

    const HOOK: &str = r"C:\Users\a\.zodyvel\bin\zodyvel-hook.exe";

    fn root(value: Value) -> Map<String, Value> {
        value.as_object().cloned().unwrap()
    }

    #[test]
    fn install_chains_existing_status_line_and_remove_restores_it() {
        let user = r#"bash -c "jq -r '.model.display_name'""#;
        let before = root(json!({ "model": "opus", "statusLine": { "type": "command", "command": user, "padding": 2 } }));
        let installed = setup::parse(Some(&plan(before, true, HOOK).unwrap().text)).unwrap();
        let command = installed[KEY]["command"].as_str().unwrap();
        assert!(command.starts_with("C:/Users/a/.zodyvel/bin/zodyvel-hook.exe --zodyvel-statusline-v1 --chain "));
        assert_eq!(limits::chained(command).as_deref(), Some(user));
        assert_eq!((installed[KEY]["padding"].as_u64(), installed["model"].as_str()), (Some(2), Some("opus")));

        // Yeniden kurulum zinciri bozmaz (iç içe zincir olmaz).
        let again = setup::parse(Some(&plan(installed.clone(), true, HOOK).unwrap().text)).unwrap();
        assert_eq!(again[KEY]["command"], installed[KEY]["command"]);

        let removed = setup::parse(Some(&plan(again, false, HOOK).unwrap().text)).unwrap();
        assert_eq!(removed[KEY], json!({ "type": "command", "command": user, "padding": 2 }));
    }

    #[test]
    fn without_status_line_install_adds_and_remove_deletes() {
        let installed = setup::parse(Some(&plan(root(json!({ "model": "opus" })), true, HOOK).unwrap().text)).unwrap();
        let command = installed[KEY]["command"].as_str().unwrap();
        assert!(is_ours(command) && limits::chained(command).is_none());
        let removed = setup::parse(Some(&plan(installed, false, HOOK).unwrap().text)).unwrap();
        assert_eq!(removed, root(json!({ "model": "opus" })));

        let untouched = plan(root(json!({ "statusLine": { "command": "mine.sh" } })), false, HOOK).unwrap();
        assert!(untouched.changes[0].contains("yok"));
        assert!(plan(root(json!({ "statusLine": "bad" })), true, HOOK).is_err());
    }

    fn file(pct: f64, resets: u64, dir: &str, entry: &str, at: u64) -> String {
        format!(r#"{{"fiveHour":{{"pct":{pct},"resetsAt":{resets}}},"v":2,"at":{at},"dir":{},"entry":"{entry}"}}"#, serde_json::to_string(dir).unwrap())
    }

    fn prefs(second_dir: &str) -> crate::settings::LimitPrefs {
        crate::settings::LimitPrefs { first: "İş".into(), second: String::new(), second_dir: second_dir.into() }
    }

    #[test]
    fn always_two_cards_first_is_default_folder() {
        let first = r"C:\Users\a\.claude";
        let k1 = limits::account_key(first);
        let none = accounts(&prefs(""), first, &[], None);
        assert_eq!(none.len(), 2);
        assert_eq!((none[0].slot, none[0].at, none[1].slot, none[1].at), (1, 0, 2, 0));
        assert_eq!(none[0].label, "İş");

        // 2. klasör seçilmediyse en son görülen diğer hesap.
        let files = vec![
            (k1.clone(), file(40.0, 2000, first, "cli", 10)),
            (limits::account_key("D:/eski"), file(5.0, 2000, "D:/eski", "cli", 3)),
            (limits::account_key("D:/cc2"), file(70.0, 2000, "D:/cc2", "claude-desktop", 9)),
        ];
        let cards = accounts(&prefs(""), first, &files, None);
        assert_eq!(cards[0].five_hour, Some(Window { pct: 40.0, resets_at: 2_000_000 }));
        assert_eq!((cards[1].dir.as_str(), cards[1].entry.as_str(), cards[1].at), ("D:/cc2", "claude-desktop", 9));

        // Seçilen klasör kazanır; verisi yoksa boş kart (başka hesabın sayısı gösterilmez).
        let picked = accounts(&prefs(r"D:\eski\"), first, &files, None);
        assert_eq!(picked[1].five_hour.as_ref().map(|w| w.pct), Some(5.0));
        let missing = accounts(&prefs(r"E:\yok"), first, &files, None);
        assert_eq!((missing[1].at, missing[1].dir.as_str()), (0, r"E:\yok"));
        // 2. klasör 1. ile aynıysa ikinci kart aynı sayıyı tekrar etmez.
        assert_eq!(accounts(&prefs(first), first, &files, None)[1].at, 0);
    }

    #[test]
    fn session_belongs_to_the_card_of_its_folder() {
        let first = r"C:\Users\a\.claude";
        let (own, other, third) = (limits::account_key(first), limits::account_key("D:/cc2"), limits::account_key("D:/eski"));
        let slot = |second: &str, key: Option<&str>| slot_of(&prefs(second), first, key);
        assert_eq!([slot("", None), slot("", Some(&own)), slot("", Some(&other))], [1, 1, 2]);
        assert_eq!([slot(r"D:\cc2\", Some(&other)), slot(r"D:\cc2\", Some(&third))], [2, 1], "seçilen klasör dışındaki hesap ikinci karta yazılmaz");
    }

    #[test]
    fn legacy_single_file_fills_first_card_only() {
        let legacy = r#"{"fiveHour":{"pct":73.4,"resetsAt":2000},"sevenDay":{"pct":41,"resetsAt":1000},"v":1,"at":5}"#;
        let cards = accounts(&prefs(""), "C:/u/.claude", &[], Some(legacy));
        assert_eq!(cards[0].seven_day, Some(Window { pct: 41.0, resets_at: 1_000_000 }));
        assert_eq!((cards[0].at, cards[1].at), (5, 0));
        assert!(parse_account("bozuk").is_none());
        assert!(parse_account(r#"{"v":2,"at":1}"#).is_none());
    }
}
