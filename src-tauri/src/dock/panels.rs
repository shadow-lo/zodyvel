//! Dock panel widget'ları (onaylı eskiz `design/dock-tepsi-widget.html` bölüm 4–6): takvim panelinde hava kartı ve
//! bildirim listesi, ses panelinde uygulama bazlı mikser. Sistem kodu `weather.rs`, `notifs.rs`, `mixer.rs`'te;
//! burada yalnız Tauri komutları ve panelin kendi içeriğine göre boylanması var.
//!
//! - Arka planda iş yok: zamanlayıcı ya da iş parçacığı açılmaz. Her şey panel açıkken arayüzün çağrısıyla çalışır;
//!   engelleyici işler (ağ, COM, WinRT) Tauri'nin engelleyici havuzunda, arayüz iş parçacığı beklemez.
//! - Hava: `weather.rs` önbelleği (widget ve ana ekranla ortak); panel açılınca 30 dk'dan eskiyse yenilenir.
//! - Bildirim metni hiçbir yere yazılmaz (log yok, sert kural 6); yalnız panele döner.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

use crate::{mixer, notifs, weather};

/// Engelleyici işi havuzda çalıştırır; iş parçacığı COM'a (MTA) katılır (`controls.rs` ile aynı düzen).
pub(crate) async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || {
        // Havuzdaki iş parçacığı daha önce katıldıysa çağrı zararsızdır.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        f()
    })
    .await
    .map_err(|_| "İşlem tamamlanamadı.".to_string())
}

/// Kabuk simgesi (`dock/icons.rs`, önbellekli). COM'a kendisi katılır; havuzda çalışır.
async fn icon(parsing_name: String) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || crate::dock::icons::item_icon_url(&parsing_name)).await.map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------------------------
// Hava durumu
// ---------------------------------------------------------------------------------------------

/// Panelin hava kartı (`weather.rs` verisi; şehir ve modül Ayarlar › Modüller › Hava durumu ile ortak).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherCard {
    pub city: String,
    pub region: String,
    pub weather: PanelWeather,
    /// Unix ms.
    pub fetched_at: u64,
    pub stale: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelWeather {
    pub temp: f64,
    pub code: u32,
    /// Türkçe durum ("Parçalı bulutlu").
    pub text: &'static str,
    pub is_day: bool,
    pub today_max: f64,
    pub today_min: f64,
    pub hourly: Vec<weather::Hour>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherReply {
    /// Modül açık ve şehir seçili mi (değilse kart gizli, istek gitmez).
    pub configured: bool,
    pub card: Option<WeatherCard>,
}

fn card(v: weather::WeatherView) -> WeatherCard {
    // "Ankara, Türkiye" → şehir ve ek.
    let (city, region) = v.city.split_once(", ").map_or((v.city.clone(), String::new()), |(c, r)| (c.to_owned(), r.to_owned()));
    WeatherCard {
        city,
        region,
        weather: PanelWeather {
            temp: v.temp,
            code: v.code,
            text: weather::describe(v.code),
            is_day: v.is_day,
            today_max: v.max,
            today_min: v.min,
            hourly: v.hourly,
        },
        fetched_at: v.at,
        stale: v.stale,
    }
}

/// `refresh: false` yalnız önbelleği döndürür (anında); `true` 30 dk'dan eskiyse yeniler (sıklığı weather.rs sınırlar).
#[tauri::command]
pub async fn weather_get(app: AppHandle, refresh: bool) -> Result<WeatherReply, String> {
    if !weather::configured(&app) {
        return Ok(WeatherReply { configured: false, card: None });
    }
    let view = if refresh { blocking(move || weather::load(&app)).await? } else { weather::cached(&app) };
    Ok(WeatherReply { configured: true, card: view.map(card) })
}

// ---------------------------------------------------------------------------------------------
// Bildirimler
// ---------------------------------------------------------------------------------------------

/// Panele giden metin sınırları (uzun bildirim arayüzü şişirmesin).
const MAX_TITLE: usize = 160;
const MAX_BODY: usize = 400;

/// En çok `max` karakter; kesildiyse sonuna "…" (saf).
pub fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Kabuk adresinde kullanılabilir AUMID mi (saf): boş değil, makul uzunlukta, denetim karakteri, ".." ve
/// adres ayıracı yok. Simge ve açma yalnız `shell:AppsFolder\<AUMID>` biçiminde kullanılır.
pub fn valid_aumid(aumid: &str) -> bool {
    !aumid.is_empty()
        && aumid.chars().count() <= 260
        && !aumid.chars().any(|c| c.is_control() || matches!(c, '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        && !aumid.contains("..")
}

#[tauri::command]
pub async fn notifs_status() -> Result<notifs::Access, String> {
    blocking(notifs::access_status).await?
}

/// İzin ister: istek Tauri'nin ana (arayüz) iş parçacığında başlatılır, karar havuzda beklenir.
#[tauri::command]
pub async fn notifs_request_access(app: AppHandle) -> Result<notifs::Access, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let _ = tx.send(notifs::request_access_split());
    })
    .map_err(|e| e.to_string())?;
    blocking(move || {
        let wait = rx.recv_timeout(Duration::from_secs(5)).map_err(|_| "İzin isteği başlatılamadı.".to_string())??;
        let access = wait()?;
        // Ada'daki Windows bildirimleri açıksa ve uygulama seçiliyse izin verilince dinleme başlar.
        crate::win_notes::configure(&handle);
        Ok(access)
    })
    .await?
}

#[tauri::command]
pub async fn notifs_list() -> Result<Vec<notifs::Notif>, String> {
    let mut list = blocking(notifs::list).await??;
    for n in &mut list {
        n.title = clip(&crate::win_notes::plain(&n.title), MAX_TITLE);
        n.body = clip(&crate::win_notes::plain(&n.body), MAX_BODY);
    }
    Ok(list)
}

#[tauri::command]
pub async fn notifs_remove(id: u32) -> Result<(), String> {
    blocking(move || notifs::remove(id)).await?
}

#[tauri::command]
pub async fn notifs_clear() -> Result<(), String> {
    blocking(notifs::clear).await?
}

/// Bildirimin kaynağı olan uygulamayı açar (AUMID Rust tarafında bulunur; arayüzden yol alınmaz).
#[tauri::command]
pub async fn notifs_open(app: AppHandle, id: u32) -> Result<(), String> {
    let aumid = blocking(move || notifs::list().map(|l| l.into_iter().find(|n| n.id == id).map(|n| n.aumid))).await??;
    let aumid = aumid.filter(|a| valid_aumid(a)).ok_or("Uygulama bulunamadı.")?;
    crate::dock::dock_flyout_hide(app);
    if crate::win::shell_open(&format!("shell:AppsFolder\\{aumid}")) { Ok(()) } else { Err("Uygulama açılamadı.".into()) }
}

#[tauri::command]
pub async fn notifs_icon(aumid: String) -> Result<Option<String>, String> {
    if !valid_aumid(&aumid) {
        return Ok(None);
    }
    icon(format!("shell:AppsFolder\\{aumid}")).await
}

// ---------------------------------------------------------------------------------------------
// Mikser
// ---------------------------------------------------------------------------------------------

fn target(pid: Option<u32>) -> mixer::Target {
    pid.map_or(mixer::Target::System, mixer::Target::Pid)
}

#[tauri::command]
pub async fn mixer_list() -> Result<mixer::Mixer, String> {
    blocking(mixer::list).await?
}

/// Tek uygulamanın düzeyi (`pid: null` sistem sesleri). Kaydırıcı sürüklenirken çağrılar sırasız işleyebilir:
/// hedef başına sıra numarasıyla yalnız en son değer uygulanır (`controls_volume` ile aynı düzen).
#[tauri::command]
pub async fn mixer_level(pid: Option<u32>, level: u8) -> Result<(), String> {
    static SEQ: Mutex<Option<HashMap<Option<u32>, u64>>> = Mutex::new(None);
    static APPLY: Mutex<()> = Mutex::new(());
    let bump = move |read_only: bool| -> u64 {
        let mut guard = SEQ.lock().unwrap_or_else(|p| p.into_inner());
        let seq = guard.get_or_insert_with(HashMap::new).entry(pid).or_insert(0);
        if !read_only {
            *seq += 1;
        }
        *seq
    };
    let mine = bump(false);
    blocking(move || {
        let _turn = APPLY.lock().unwrap_or_else(|p| p.into_inner());
        if bump(true) != mine {
            return Ok(());
        }
        mixer::set_level(target(pid), level.min(100))
    })
    .await?
}

#[tauri::command]
pub async fn mixer_mute(pid: Option<u32>, muted: bool) -> Result<(), String> {
    blocking(move || mixer::set_mute(target(pid), muted)).await?
}

/// Uygulamanın exe simgesi (yol Rust tarafında süreçten bulunur).
#[tauri::command]
pub async fn mixer_icon(pid: u32) -> Result<Option<String>, String> {
    let Some(path) = tauri::async_runtime::spawn_blocking(move || mixer::exe_path(pid)).await.map_err(|e| e.to_string())? else {
        return Ok(None);
    };
    icon(path).await
}

// ---------------------------------------------------------------------------------------------
// Panelin boyu
// ---------------------------------------------------------------------------------------------

/// Panel türü → son sığdırılan boy (CSS pikseli). Bir sonraki açılış bu boyla başlar (zıplama olmasın).
static HEIGHTS: Mutex<Option<HashMap<String, f64>>> = Mutex::new(None);

/// Panel en az bu kadar (CSS pikseli).
const MIN_FLYOUT_H: f64 = 200.0;
/// Sağ tık menüsü ve güç paneli daha kısa olabilir.
const MIN_SHORT_H: f64 = 80.0;
/// Ekranın üst kenarından bırakılan pay (CSS pikseli).
const TOP_GAP: f64 = 8.0;

/// `dock_flyout` açılışta kullanır: bu panelin son sığdırılmış boyu.
pub fn flyout_height(kind: &str) -> Option<f64> {
    HEIGHTS.lock().unwrap_or_else(|p| p.into_inner()).as_ref().and_then(|m| m.get(kind).copied())
}

/// İstenen boy (CSS) → fiziksel boy: en az `min`, alt kenar sabitken ekranın üstünü (`top_limit`) aşmaz (saf).
pub fn fit_height(css_h: f64, min: f64, scale: f64, bottom: i32, top_limit: i32) -> i32 {
    let want = (css_h.max(min) * scale).round() as i32;
    let room = (bottom - top_limit).max((min * scale).round() as i32);
    want.min(room)
}

/// Panel içeriğinin doğal boyunu bildirir: pencere alt kenarı (dock'un hemen üstü) sabit kalarak boylanır.
#[tauri::command]
pub fn dock_flyout_fit(app: AppHandle, height: f64) -> Result<(), String> {
    use windows::Win32::UI::WindowsAndMessaging::{SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos};
    if !height.is_finite() || height <= 0.0 {
        return Err("Geçersiz boy.".into());
    }
    let kind = crate::dock::flyout_kind();
    // Tepsi menüsünün boyu açılışta verilir.
    if !matches!(kind.as_str(), "calendar" | "volume" | "power" | "tiles" | "menu") {
        return Ok(());
    }
    let window = app.get_webview_window(crate::dock::FLYOUT).ok_or("Panel yok.")?;
    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let hwnd = crate::win::Hwnd::new(window.hwnd().map_err(|e| e.to_string())?);
    let rect = crate::win::window_rect(hwnd).ok_or("Panel yeri okunamadı.")?;
    let monitor_top = crate::win::monitor_of(hwnd).map_or(rect.bottom - 4000, |m| m.top);
    let min = if matches!(kind.as_str(), "menu" | "power") { MIN_SHORT_H } else { MIN_FLYOUT_H };
    let h = fit_height(height, min, scale, rect.bottom, monitor_top + (TOP_GAP * scale).round() as i32);
    HEIGHTS.lock().unwrap_or_else(|p| p.into_inner()).get_or_insert_with(HashMap::new).insert(kind, f64::from(h) / scale);
    if (h - (rect.bottom - rect.top)).abs() <= 1 {
        return Ok(());
    }
    // Yer ve boy tek çağrıda: üst kenar ile boy ayrı ayrı değişip bir kare titremesin.
    unsafe { SetWindowPos(hwnd.raw(), None, rect.left, rect.bottom - h, rect.right - rect.left, h, SWP_NOZORDER | SWP_NOACTIVATE) }.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_clipping() {
        assert_eq!(clip("kısa", 10), "kısa");
        assert_eq!(clip("çok uzun metin", 5), "çok …");
        assert_eq!(clip("", 3), "");
    }

    #[test]
    fn aumid_rules() {
        assert!(valid_aumid("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App"));
        assert!(valid_aumid("{6D809377-6AF0-444B-8957-A3773F02200E}\\App\\x.exe"));
        assert!(valid_aumid("Chrome"));
        assert!(!valid_aumid(""));
        assert!(!valid_aumid("a\\..\\b"));
        assert!(!valid_aumid("http://x"));
        assert!(!valid_aumid("a\nb"));
        assert!(!valid_aumid(&"a".repeat(261)));
    }

    #[test]
    fn flyout_fits_screen() {
        // 1,5 ölçek, alt kenar 1000, ekranın üstü 0: 600 CSS → 900 px sığar.
        assert_eq!(fit_height(600.0, MIN_FLYOUT_H, 1.5, 1000, 0), 900);
        // Sığmazsa ekranın üstünde durur.
        assert_eq!(fit_height(900.0, MIN_FLYOUT_H, 1.5, 1000, 12), 988);
        // Çok küçük istek en az boya çekilir.
        assert_eq!(fit_height(50.0, MIN_FLYOUT_H, 1.0, 1000, 0), 200);
        // Menü kısa kalabilir.
        assert_eq!(fit_height(150.0, MIN_SHORT_H, 1.0, 1000, 0), 150);
        // Ekran çok kısa olsa da en az boy korunur.
        assert_eq!(fit_height(600.0, MIN_FLYOUT_H, 1.0, 100, 0), 200);
    }
}
