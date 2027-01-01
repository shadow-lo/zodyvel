//! Hava durumu modülü (W6; masaüstü widget'ı, ana ekran kartı ve dock takvim paneli ortak). Open-Meteo (anahtarsız). "Dışarıya istek yok" kuralının tek bilinçli istisnası:
//!
//! - **İzinli iki koşul birden:** `features.widget_weather` ya da `modules.weather_widget` (varsayılan KAPALI) ve seçilmiş şehir. Kapalıyken
//!   hiçbir istek, zamanlayıcı ya da önbellek yok; komut doğrudan `None` döner.
//! - **Konum API'si yok.** Şehri kullanıcı elle yazar (`weather_set_city`); ad bir kez Open-Meteo geocoding'e
//!   gider, dönen koordinat 2 basamağa (~1 km) yuvarlanıp ayarlara yazılır. Sonraki istekler yalnız bu koordinatı
//!   taşır; şehir adı, IP dışında kullanıcıya dair başka bir şey gitmez. Yönlendirme izlenmez, çerez/önbellek yok.
//! - **Sıklık:** başarılı veri en çok 30 dakikada bir tazelenir. Hiç verisi yokken başarısız bir istekten sonra
//!   5 dakika beklenir. Çevrimdışıysa son değer `stale: true` ile gösterilir. Widget gizliyken arayüz istemez;
//!   Rust'ta arka plan zamanlayıcısı yok (istek yalnız widget'ın çağrısıyla, widget görünürken atılır).
//! - Yanıt yalnız sayılara süzülür (düz metin kaydı yok, log'a yalnız "tamam/olmadı").

use std::sync::{Mutex, mpsc};
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use crate::parts::Part;
use tauri::AppHandle;
use windows::Foundation::Uri;
use windows::Web::Http::Filters::{HttpBaseProtocolFilter, HttpCacheReadBehavior, HttpCacheWriteBehavior};
use windows::Web::Http::{HttpClient, HttpMethod, HttpRequestMessage};
use windows::core::HSTRING;
use crate::lang::tr;

const FORECAST: &str = "https://api.open-meteo.com/v1/forecast?";
const GEOCODE: &str = "https://geocoding-api.open-meteo.com/v1/search?";
const TIMEOUT: Duration = Duration::from_secs(15);
/// Başarılı veri en çok bu sıklıkta tazelenir.
const REFRESH_MS: u64 = 30 * 60 * 1000;
/// Hiç verisi yokken hatadan sonra bekleme.
const RETRY_MS: u64 = 5 * 60 * 1000;
const CITY_MAX: usize = 60;
const NET_ERROR: &str = crate::lang::key("Hava durumu servisine ulaşılamıyor.");

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Day {
    pub min: f64,
    pub max: f64,
    pub code: u32,
    /// 0 = Pazar … 6 = Cumartesi.
    pub weekday: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hour {
    /// Yerel saat, "2026-12-16T14:00".
    pub time: String,
    pub temp: f64,
    pub code: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherView {
    pub city: String,
    pub temp: f64,
    pub feels: f64,
    pub code: u32,
    pub is_day: bool,
    pub wind: f64,
    pub min: f64,
    pub max: f64,
    pub rain: Option<f64>,
    pub days: Vec<Day>,
    /// Alındığı saatten itibaren saatlik sıcaklık (dock takvim paneli).
    pub hourly: Vec<Hour>,
    /// Verinin alındığı an (ms, UTC).
    pub at: u64,
    pub stale: bool,
}

struct Cache {
    view: Option<WeatherView>,
    /// Önbelleğin ait olduğu yer (yuvarlanmış koordinat × 100): şehir değişince geçersiz olur.
    place: (i64, i64),
    last_try: u64,
}

static CACHE: Mutex<Cache> = Mutex::new(Cache { view: None, place: (0, 0), last_try: 0 });

fn cache() -> std::sync::MutexGuard<'static, Cache> {
    CACHE.lock().unwrap_or_else(|p| p.into_inner())
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Modül açık mı ve yer seçilmiş mi (ikisi de değilse hiçbir şey yapılmaz).
fn place(app: &AppHandle) -> Option<(String, f64, f64)> {
    let settings = crate::settings::current(app);
    let on = settings.part_wanted(Part::Weather);
    let f = settings.features;
    (on && !f.weather_city.is_empty()).then_some((f.weather_city, f.weather_lat, f.weather_lon))
}

/// Yüzde kodlama (yalnız şehir adı için).
fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// GET; yalnız bu dosyanın iki sabit adresinden biri. Yönlendirme izlenmez.
fn get(url: &str) -> Result<String, String> {
    if !(url.starts_with(FORECAST) || url.starts_with(GEOCODE)) {
        return Err(tr(NET_ERROR).into());
    }
    let run = || -> windows::core::Result<Option<(u16, String)>> {
        let filter = HttpBaseProtocolFilter::new()?;
        filter.SetAllowUI(false)?;
        filter.SetAllowAutoRedirect(false)?;
        let cache = filter.CacheControl()?;
        cache.SetReadBehavior(HttpCacheReadBehavior::NoCache)?;
        cache.SetWriteBehavior(HttpCacheWriteBehavior::NoCache)?;
        let client = HttpClient::Create(&filter)?;
        let uri = Uri::CreateUri(&HSTRING::from(url))?;
        let request = HttpRequestMessage::Create(&HttpMethod::Get()?, &uri)?;
        let headers = request.Headers()?;
        headers.TryAppendWithoutValidation(&HSTRING::from("User-Agent"), &HSTRING::from(concat!("Zodyvel/", env!("CARGO_PKG_VERSION"))))?;
        headers.TryAppendWithoutValidation(&HSTRING::from("Accept"), &HSTRING::from("application/json"))?;
        // Varsayılan "gzip, deflate" ile Open-Meteo `deflate` döner ve WinINet onu açamaz (0x80072F8F, 16.12.2026'da
        // denendi). Yalnız gzip istenince sorun yok.
        headers.TryAppendWithoutValidation(&HSTRING::from("Accept-Encoding"), &HSTRING::from("gzip"))?;
        let op = client.SendRequestAsync(&request)?;
        let (tx, rx) = mpsc::channel();
        op.when(move |result| {
            let _ = tx.send(result);
        })?;
        let Ok(response) = rx.recv_timeout(TIMEOUT) else {
            let _ = op.Cancel();
            return Ok(None);
        };
        let response = response?;
        let status = response.StatusCode()?.0 as u16;
        let body = response.Content()?.ReadAsStringAsync()?.join().map(|s| s.to_string()).unwrap_or_default();
        Ok(Some((status, body)))
    };
    match run() {
        Ok(Some((200, body))) => Ok(body),
        _ => Err(tr(NET_ERROR).into()),
    }
}

/// 1970 öncesi dahil: `YYYY-MM-DD` → haftanın günü (0 = Pazar). Geçersizse `None`.
fn weekday(date: &str) -> Option<u32> {
    let mut it = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (it.next()??, it.next()??, it.next()??);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Sakamoto.
    const T: [i64; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if m < 3 { y - 1 } else { y };
    Some(((y + y / 4 - y / 100 + y / 400 + T[(m - 1) as usize] + d).rem_euclid(7)) as u32)
}

fn num(v: &Value) -> Option<f64> {
    v.as_f64().filter(|n| n.is_finite())
}

/// Open-Meteo `forecast` yanıtından görünüm. Eksik/yanlış alan hatadır (yarım kart gösterilmez).
pub fn parse_forecast(city: &str, body: &str, at: u64) -> Result<WeatherView, String> {
    let v: Value = serde_json::from_str(body).map_err(|_| tr(NET_ERROR).to_string())?;
    let bad = || tr("Hava durumu yanıtı anlaşılamadı.").to_string();
    let cur = &v["current"];
    let daily = &v["daily"];
    let list = |key: &str| daily[key].as_array().cloned().unwrap_or_default();
    let (tmax, tmin, codes, dates, rain) = (list("temperature_2m_max"), list("temperature_2m_min"), list("weather_code"), list("time"), list("precipitation_probability_max"));
    let n = tmax.len().min(tmin.len()).min(codes.len()).min(dates.len()).min(3);
    if n == 0 {
        return Err(bad());
    }
    let days = (0..n)
        .map(|i| {
            Some(Day { min: num(&tmin[i])?, max: num(&tmax[i])?, code: codes[i].as_u64()? as u32, weekday: weekday(dates[i].as_str()?)? })
        })
        .collect::<Option<Vec<_>>>()
        .ok_or_else(bad)?;
    Ok(WeatherView {
        city: city.to_owned(),
        temp: num(&cur["temperature_2m"]).ok_or_else(bad)?,
        feels: num(&cur["apparent_temperature"]).ok_or_else(bad)?,
        code: cur["weather_code"].as_u64().ok_or_else(bad)? as u32,
        is_day: cur["is_day"].as_u64().unwrap_or(1) != 0,
        wind: num(&cur["wind_speed_10m"]).unwrap_or(0.0),
        min: days[0].min,
        max: days[0].max,
        rain: rain.first().and_then(num),
        days,
        hourly: hourly(&v),
        at,
        stale: false,
    })
}

/// Şimdiki saatten (yerel) başlayan saatlik liste, en çok 24. İsteğe bağlı: yoksa boş.
fn hourly(v: &Value) -> Vec<Hour> {
    let now = v["current"]["time"].as_str().and_then(|t| t.get(..13)).unwrap_or_default();
    let list = |key: &str| v["hourly"][key].as_array().cloned().unwrap_or_default();
    let (times, temps, codes) = (list("time"), list("temperature_2m"), list("weather_code"));
    times
        .iter()
        .zip(temps.iter().zip(codes.iter()))
        .filter_map(|(t, (temp, code))| Some(Hour { time: t.as_str()?.to_owned(), temp: num(temp)?, code: code.as_u64()? as u32 }))
        .filter(|h| h.time.get(..13).unwrap_or_default() >= now)
        .take(24)
        .collect()
}

/// WMO hava kodu → Türkçe durum metni (Open-Meteo belgesindeki tablo).
pub fn describe(code: u32) -> &'static str {
    match code {
        0 => tr("Açık@@hava"),
        1 => tr("Çoğunlukla açık"),
        2 => tr("Parçalı bulutlu"),
        3 => tr("Kapalı@@hava"),
        45 => tr("Sisli"),
        48 => tr("Kırağılı sis"),
        51 => tr("Hafif çisenti"),
        53 => tr("Çisenti"),
        55 => tr("Yoğun çisenti"),
        56 | 57 => tr("Dondurucu çisenti"),
        61 => tr("Hafif yağmurlu"),
        63 => tr("Yağmurlu"),
        65 => tr("Şiddetli yağmur"),
        66 | 67 => tr("Dondurucu yağmur"),
        71 => tr("Hafif kar"),
        73 => tr("Karlı"),
        75 => tr("Yoğun kar"),
        77 => tr("Kar taneleri"),
        80 => tr("Hafif sağanak"),
        81 => tr("Sağanak"),
        82 => tr("Şiddetli sağanak"),
        85 => tr("Hafif kar sağanağı"),
        86 => tr("Yoğun kar sağanağı"),
        95 => tr("Gök gürültülü fırtına"),
        96 | 99 => tr("Dolulu fırtına"),
        _ => tr("Bilinmiyor"),
    }
}

/// Geocoding yanıtının ilk sonucu: ("Ankara, Türkiye", enlem, boylam) — koordinat 2 basamağa yuvarlanır.
pub fn parse_geocode(body: &str) -> Option<(String, f64, f64)> {
    let v: Value = serde_json::from_str(body).ok()?;
    let r = v["results"].as_array()?.first()?;
    let name = r["name"].as_str()?.trim();
    let (lat, lon) = (num(&r["latitude"])?, num(&r["longitude"])?);
    if name.is_empty() || !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return None;
    }
    let label = match r["country"].as_str().map(str::trim).filter(|c| !c.is_empty()) {
        Some(c) => format!("{name}, {c}"),
        None => name.to_owned(),
    };
    let round = |n: f64| (n * 100.0).round() / 100.0;
    Some((label, round(lat), round(lon)))
}

/// Ayar doğrulaması için (settings.rs): şehir adı kısaltılır, koordinat aralığa çekilir.
pub fn clean_city(city: &str) -> String {
    city.chars().filter(|c| !c.is_control()).collect::<String>().trim().chars().take(CITY_MAX + 20).collect()
}

fn key(lat: f64, lon: f64) -> (i64, i64) {
    ((lat * 100.0).round() as i64, (lon * 100.0).round() as i64)
}

/// Modül açık ve şehir seçili mi.
pub fn configured(app: &AppHandle) -> bool {
    place(app).is_some()
}

/// Yalnız önbellek (ağa gitmez).
pub fn cached(app: &AppHandle) -> Option<WeatherView> {
    let (_, lat, lon) = place(app)?;
    let c = cache();
    if c.place == key(lat, lon) { c.view.clone() } else { None }
}

pub fn load(app: &AppHandle) -> Option<WeatherView> {
    let (city, lat, lon) = place(app)?;
    let now = now_ms();
    let place_key = key(lat, lon);
    {
        let mut c = cache();
        if c.place != place_key {
            c.view = None;
            c.last_try = 0;
            c.place = place_key;
        }
        let gap = if c.view.is_some() { REFRESH_MS } else { RETRY_MS };
        if c.last_try != 0 && now.saturating_sub(c.last_try) < gap {
            return c.view.clone();
        }
        c.last_try = now;
    }
    let url = format!(
        "{FORECAST}latitude={lat:.2}&longitude={lon:.2}&current=temperature_2m,apparent_temperature,weather_code,wind_speed_10m,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max&hourly=temperature_2m,weather_code&timezone=auto&forecast_days=3"
    );
    let fresh = get(&url).and_then(|body| parse_forecast(&city, &body, now));
    crate::debuglog::line(if fresh.is_ok() { "hava: tamam" } else { "hava: olmadı" });
    let mut c = cache();
    if c.place != place_key {
        return None;
    }
    match fresh {
        Ok(v) => c.view = Some(v),
        Err(_) => {
            if let Some(v) = c.view.as_mut() {
                v.stale = true;
            }
        }
    }
    c.view.clone()
}

/// Widget: güncel hava. Yalnız widget görünürken çağrılır (arayüz gizliyken istemez); sıklığı Rust sınırlar.
/// Kapalıyken ya da şehir yokken ağa gitmeden `None`.
#[tauri::command]
pub async fn widgets_weather(app: AppHandle) -> Option<WeatherView> {
    tauri::async_runtime::spawn_blocking(move || load(&app)).await.ok().flatten()
}

/// Ayarlar › Özellikler: şehri kaydet. Adı bir kez geocoding'e gönderir, koordinatı yuvarlayıp ayarlara yazar.
/// Dönüş: "Ankara, Türkiye".
#[tauri::command]
pub async fn weather_set_city(app: AppHandle, city: String) -> Result<String, String> {
    let city = clean_city(&city);
    if city.is_empty() || city.chars().count() > CITY_MAX {
        return Err(tr("Şehir adı 1–60 karakter olmalı.").into());
    }
    if !crate::settings::current(&app).part_wanted(Part::Weather) {
        return Err(tr("Önce Hava durumu modülünü aç.").into());
    }
    let url = format!("{GEOCODE}name={}&count=1&language={}&format=json", encode(&city), crate::lang::now());
    let (label, lat, lon) = tauri::async_runtime::spawn_blocking(move || get(&url).and_then(|body| parse_geocode(&body).ok_or_else(|| tr("Bu şehri bulamadım.").to_string())))
        .await
        .map_err(|_| tr(NET_ERROR).to_string())??;
    let saved = label.clone();
    crate::settings::modify(&app, move |s| {
        s.features.weather_city = saved;
        s.features.weather_lat = lat;
        s.features.weather_lon = lon;
    })?;
    // Yeni yer: eski değer atılır, ilk istek widget'ın bir sonraki çağrısında.
    let mut c = cache();
    c.view = None;
    c.last_try = 0;
    Ok(label)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FORECAST_JSON: &str = r#"{"current":{"temperature_2m":7.6,"apparent_temperature":5.2,"weather_code":61,"wind_speed_10m":13.7,"is_day":1},
        "daily":{"time":["2026-12-18","2026-12-19","2026-12-20"],"weather_code":[61,0,71],"temperature_2m_max":[9.4,10,8],"temperature_2m_min":[3.1,2,1],"precipitation_probability_max":[40,5,60]}}"#;

    #[test]
    fn forecast_is_trimmed_to_numbers() {
        let v = parse_forecast("Ankara, Türkiye", FORECAST_JSON, 7).unwrap();
        assert_eq!((v.temp, v.feels, v.code, v.is_day, v.rain), (7.6, 5.2, 61, true, Some(40.0)));
        assert_eq!((v.min, v.max, v.days.len(), v.at, v.stale), (3.1, 9.4, 3, 7, false));
        assert_eq!(v.days[0].weekday, 5, "18 Aralık 2026 Cuma");
        assert_eq!(v.days[2].weekday, 0, "20 Aralık 2026 Pazar");
    }

    #[test]
    fn hourly_starts_at_current_hour() {
        let v: Value = serde_json::from_str(
            r#"{"current":{"time":"2026-12-16T14:15"},"hourly":{"time":["2026-12-16T13:00","2026-12-16T14:00","2026-12-16T15:00","2026-12-16T16:00"],"temperature_2m":[8,8.5,null,7.1],"weather_code":[2,3,3,61]}}"#,
        )
        .unwrap();
        let h = hourly(&v);
        assert_eq!(h.iter().map(|h| h.time.as_str()).collect::<Vec<_>>(), ["2026-12-16T14:00", "2026-12-16T16:00"]);
        assert!(hourly(&Value::Null).is_empty());
        assert_eq!((describe(0), describe(63), describe(42)), ("Açık", "Yağmurlu", "Bilinmiyor"));
    }

    #[test]
    fn broken_forecast_is_an_error_not_half_a_card() {
        assert!(parse_forecast("x", "{}", 0).is_err());
        assert!(parse_forecast("x", "değil json", 0).is_err());
        let no_current = r#"{"daily":{"time":["2026-12-18"],"weather_code":[1],"temperature_2m_max":[1],"temperature_2m_min":[0]}}"#;
        assert!(parse_forecast("x", no_current, 0).is_err());
    }

    #[test]
    fn geocode_rounds_coordinates_and_rejects_nonsense() {
        let ok = r#"{"results":[{"name":"Ankara","country":"Türkiye","latitude":39.91987,"longitude":32.85427}]}"#;
        assert_eq!(parse_geocode(ok), Some(("Ankara, Türkiye".into(), 39.92, 32.85)));
        assert_eq!(parse_geocode(r#"{"results":[]}"#), None);
        assert_eq!(parse_geocode(r#"{}"#), None);
        assert_eq!(parse_geocode(r#"{"results":[{"name":"X","latitude":91,"longitude":0}]}"#), None);
    }

    #[test]
    fn encode_and_clean() {
        assert_eq!(encode("İzmir"), "%C4%B0zmir");
        assert_eq!(encode("New York"), "New%20York");
        assert_eq!(clean_city("  Ank\u{0}ara \n"), "Ankara");
    }

    #[test]
    fn only_the_two_fixed_hosts_are_reachable() {
        assert!(get("https://example.com/x").is_err());
        assert!(get("http://api.open-meteo.com/v1/forecast?").is_err());
    }

    #[test]
    fn weekday_known_dates() {
        assert_eq!(weekday("2026-12-18"), Some(5));
        assert_eq!(weekday("2000-01-01"), Some(6));
        assert_eq!(weekday("bozuk"), None);
    }
}
