//! Site izleme (Faz 5 F3, Özellikler › Site izle): yapay zekâsız, en çok 5 adres. Özellik açık ve en az bir
//! adres varken tek iş parçacığı 5 dakikada bir her adrese hafif bir `HEAD` isteği atar (Windows'un kendi HTTP
//! istemcisi, yeni paket yok). Yanıt yoksa ya da sunucu 5xx dönerse 3 kez dener; üçü de olmazsa site
//! "düştü" sayılır ve arayüze bir kez `sites://down` gider (renk alanı kısa kırmızı + kısa bildirim).
//! Aynı site yeniden ayağa kalkıp tekrar düşmedikçe ikinci uyarı yok. Özellik kapanınca iş parçacığı
//! hemen biter ve bellekte durum kalmaz. Yalnız adres, durum kodu ve süre tutulur; sayfa içeriği okunmaz.

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::lang::trf;
use crate::settings::Settings;

/// Yoklama aralığı.
pub const INTERVAL: Duration = Duration::from_secs(5 * 60);
/// En çok adres (onay, 30.11.2026).
pub const MAX_SITES: usize = 5;
/// Bir denemenin en uzun süresi ve düştü demeden önceki deneme sayısı.
const TIMEOUT: Duration = Duration::from_secs(10);
const TRIES: u32 = 3;
const RETRY_GAP: Duration = Duration::from_secs(2);
/// Adresin en uzun hâli (karakter).
const MAX_URL: usize = 200;

/// Ayarlar › Özellikler'de adresin altında "son: 200 · 142 ms".
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteStatus {
    pub url: String,
    /// `None`: henüz bakılmadı.
    pub up: Option<bool>,
    pub code: Option<u16>,
    pub ms: Option<u32>,
    /// Unix ms.
    pub checked_at: Option<u64>,
}

/// Arayüze giden "düştü" olayı.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteDown {
    pub url: String,
    pub host: String,
    pub reason: String,
    pub at: u64,
}

/// Tek deneme sonucu: yanıt geldiyse kod ve süre, gelmediyse `None`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Probe {
    pub code: Option<u16>,
    pub ms: u32,
}

/// Site ayakta mı: sunucu yanıt verdi ve 5xx değil (404/405 da "yanıt veriyor" sayılır).
pub fn is_up(code: Option<u16>) -> bool {
    code.is_some_and(|c| c < 500)
}

/// Uyarı gerekir mi: şimdi düştü ve önceki bakışta düşmüş değildi (ilk bakış da sayılır).
pub fn should_alert(previous: Option<bool>, up: bool) -> bool {
    !up && previous != Some(false)
}

/// Düşme nedeni: hiç yanıt yoksa zaman aşımı, varsa sunucu kodu.
pub fn reason(last: Option<Probe>) -> String {
    match last.and_then(|p| p.code) {
        Some(code) => trf!("{0} denemede sunucu hatası ({1})", TRIES, code),
        None => trf!("{0} denemede zaman aşımı", TRIES),
    }
}

/// Adresin gösterilecek kısmı: "https://ornek.com/a" → "ornek.com".
pub fn host(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split(['/', '?', '#']).next().unwrap_or(rest).to_string()
}

/// Ayardaki adres listesi: boşluksuz, http(s), en çok `MAX_URL` karakter, tekrar yok, en çok `MAX_SITES`.
/// Adreste kullanıcı adı/parola (`https://ad:parola@…`) olamaz: ayar dosyası düz metin (denetim D13).
pub fn clean(urls: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::BTreeSet::new();
    urls.into_iter()
        .map(|u| u.trim().to_string())
        .filter(|u| {
            let lower = u.to_lowercase();
            (lower.starts_with("https://") || lower.starts_with("http://"))
                && u.chars().count() <= MAX_URL
                && !u.chars().any(|c| c.is_whitespace() || c.is_control())
                && !host(u).is_empty()
                && !host(u).contains('@')
        })
        .filter(|u| seen.insert(u.to_lowercase()))
        .take(MAX_SITES)
        .collect()
}

enum Msg {
    Urls(Vec<String>),
    Stop,
}

#[derive(Default)]
struct Inner {
    tx: Option<Sender<Msg>>,
    urls: Vec<String>,
    status: Vec<SiteStatus>,
}

fn inner() -> &'static Mutex<Inner> {
    static INNER: OnceLock<Mutex<Inner>> = OnceLock::new();
    INNER.get_or_init(Mutex::default)
}

fn lock() -> std::sync::MutexGuard<'static, Inner> {
    inner().lock().unwrap_or_else(|p| p.into_inner())
}

/// Ayar değişince (ve açılışta): gerekiyorsa iş parçacığını başlatır, listeyi günceller ya da durdurur.
pub fn configure(app: &AppHandle, settings: &Settings) {
    let urls = if settings.features.site_watch { settings.sites.urls.clone() } else { Vec::new() };
    let mut state = lock();
    if urls.is_empty() {
        if let Some(tx) = state.tx.take() {
            let _ = tx.send(Msg::Stop);
            crate::debuglog::line("site izleme: durdu");
        }
        *state = Inner::default();
        return;
    }
    if state.tx.is_some() && state.urls == urls {
        return;
    }
    let previous = std::mem::take(&mut state.status);
    state.status = urls.iter().map(|u| previous.iter().find(|s| &s.url == u).cloned().unwrap_or_else(|| SiteStatus { url: u.clone(), ..SiteStatus::default() })).collect();
    state.urls = urls.clone();
    if let Some(tx) = &state.tx
        && tx.send(Msg::Urls(urls.clone())).is_ok()
    {
        return;
    }
    let (tx, rx) = mpsc::channel();
    let app = app.clone();
    let spawned = std::thread::Builder::new().name("zodyvel-sites".into()).spawn(move || run(app, urls, rx)).is_ok();
    if spawned {
        state.tx = Some(tx);
        crate::debuglog::line(format!("site izleme: başladı ({} adres)", state.urls.len()));
    }
}

fn run(app: AppHandle, mut urls: Vec<String>, rx: mpsc::Receiver<Msg>) {
    let Some(client) = Client::new() else { return };
    'round: loop {
        for url in urls.clone() {
            // Kapatma ya da yeni liste beklemeden işlenir (bir tur 5 adreste dakikaları bulabilir).
            match rx.try_recv() {
                Ok(Msg::Stop) | Err(mpsc::TryRecvError::Disconnected) => return,
                Ok(Msg::Urls(next)) => {
                    urls = next;
                    continue 'round;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
            let url = &url;
            let (up, last) = check(&client, url);
            let now = unix_ms();
            let alert = {
                let mut state = lock();
                // Bu arada liste değiştiyse ya da özellik kapandıysa sonucu yazma.
                let Some(entry) = state.status.iter_mut().find(|s| s.url == *url) else { continue };
                let alert = should_alert(entry.up, up);
                *entry = SiteStatus { url: url.clone(), up: Some(up), code: last.and_then(|p| p.code), ms: last.map(|p| p.ms), checked_at: Some(now) };
                alert
            };
            if alert {
                crate::debuglog::line("site izleme: bir site yanıt vermiyor");
                let _ = app.emit("sites://down", SiteDown { url: url.clone(), host: host(url), reason: reason(last), at: now });
            }
        }
        match rx.recv_timeout(INTERVAL) {
            Ok(Msg::Urls(next)) => urls = next,
            Ok(Msg::Stop) | Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

/// En çok `TRIES` deneme; ayakta görülünce durur. Son denemenin sonucu da döner.
fn check(client: &Client, url: &str) -> (bool, Option<Probe>) {
    let mut last = None;
    for attempt in 0..TRIES {
        if attempt > 0 {
            std::thread::sleep(RETRY_GAP);
        }
        let probe = client.head(url);
        last = Some(probe);
        if is_up(probe.code) {
            return (true, last);
        }
    }
    (false, last)
}

fn unix_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Ayarlar sayfası: son bakış sonuçları (özellik kapalıyken boş).
#[tauri::command]
pub fn sites_status() -> Vec<SiteStatus> {
    lock().status.clone()
}

struct Client {
    client: windows::Web::Http::HttpClient,
}

impl Client {
    fn new() -> Option<Self> {
        use windows::Web::Http::Filters::{HttpBaseProtocolFilter, HttpCacheReadBehavior, HttpCacheWriteBehavior};
        let make = || -> windows::core::Result<windows::Web::Http::HttpClient> {
            let filter = HttpBaseProtocolFilter::new()?;
            filter.SetAllowUI(false)?;
            let cache = filter.CacheControl()?;
            cache.SetReadBehavior(HttpCacheReadBehavior::NoCache)?;
            cache.SetWriteBehavior(HttpCacheWriteBehavior::NoCache)?;
            windows::Web::Http::HttpClient::Create(&filter)
        };
        make().ok().map(|client| Self { client })
    }

    /// Tek `HEAD` isteği; süre dolarsa iptal edilir. Gövde okunmaz.
    fn head(&self, url: &str) -> Probe {
        use windows::Foundation::Uri;
        use windows::Web::Http::{HttpMethod, HttpRequestMessage};
        use windows::core::HSTRING;
        let started = Instant::now();
        let run = || -> windows::core::Result<Option<u16>> {
            let uri = Uri::CreateUri(&HSTRING::from(url))?;
            let request = HttpRequestMessage::Create(&HttpMethod::Head()?, &uri)?;
            let _ = request.Headers()?.TryAppendWithoutValidation(&HSTRING::from("User-Agent"), &HSTRING::from("Zodyvel"));
            let op = self.client.SendRequestAsync(&request)?;
            let (tx, rx) = mpsc::channel();
            op.when(move |result| {
                let _ = tx.send(result);
            })?;
            let Ok(response) = rx.recv_timeout(TIMEOUT) else {
                let _ = op.Cancel();
                return Ok(None);
            };
            let response = response?;
            let code = response.StatusCode()?.0 as u16;
            let _ = response.Close();
            Ok(Some(code))
        };
        let code = run().ok().flatten();
        Probe { code, ms: started.elapsed().as_millis().min(u128::from(u32::MAX)) as u32 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn up_means_any_non_5xx_answer() {
        assert!(is_up(Some(200)));
        assert!(is_up(Some(404)));
        assert!(is_up(Some(405)));
        assert!(!is_up(Some(503)));
        assert!(!is_up(None));
    }

    #[test]
    fn alerts_once_until_recovered() {
        assert!(should_alert(None, false));
        assert!(should_alert(Some(true), false));
        assert!(!should_alert(Some(false), false));
        assert!(!should_alert(Some(false), true));
        assert!(!should_alert(None, true));
    }

    #[test]
    fn reason_and_host() {
        assert_eq!(reason(None), "3 denemede zaman aşımı");
        assert_eq!(reason(Some(Probe { code: None, ms: 10_000 })), "3 denemede zaman aşımı");
        assert_eq!(reason(Some(Probe { code: Some(502), ms: 80 })), "3 denemede sunucu hatası (502)");
        assert_eq!(host("https://örnek.com/a?b"), "örnek.com");
        assert_eq!(host("http://ornek.com:8080"), "ornek.com:8080");
    }

    #[test]
    fn clean_keeps_five_valid_unique_urls() {
        let urls = vec![
            " https://a.com ".into(),
            "ftp://b.com".into(),
            "https://A.com".into(),
            "javascript:alert(1)".into(),
            "https://c.com/x y".into(),
            "https://".into(),
            "http://d.com".into(),
            "https://e.com".into(),
            "https://f.com".into(),
            "https://g.com".into(),
            "https://h.com".into(),
        ];
        assert_eq!(clean(urls), vec!["https://a.com", "http://d.com", "https://e.com", "https://f.com", "https://g.com"]);
        assert!(clean(vec![format!("https://{}.com", "a".repeat(MAX_URL))]).is_empty());
        assert!(clean(vec!["https://ad:parola@a.com/".into(), "http://ad@b.com".into()]).is_empty(), "gömülü kimlik bilgisi reddedilir");
        assert_eq!(clean(vec!["https://a.com/@kisi".into()]), vec!["https://a.com/@kisi"], "yoldaki @ sorun değil");
    }
}
