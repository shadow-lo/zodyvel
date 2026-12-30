//! Senkron şarkı sözleri (L1, görev çubuğu analizi §5): çalan şarkının sözleri LRCLIB'den
//! (`lrclib.net/api`, ücretsiz, anahtarsız) alınır; arayüz konuma göre o anki satırı gösterir.
//!
//! Gizlilik ve yük: `features.lyrics` varsayılan KAPALI. Açıkken ağa yalnız şarkı adı, sanatçı ve süre
//! gider; istek yalnız arayüz bir şarkının sözünü istediğinde (şarkı değişince) yapılır, yoklama yok.
//! Sonuç bellekte küçük bir önbellekte durur, diske yazılmaz. HTTP Windows'un kendi istemcisiyle
//! (WinRT `Windows.Web.Http`), yeni paket yok; yalnız `https://lrclib.net/` adresine gidilir.
//!
//! Saf kısımlar (LRC ayrıştırma, başlık temizleme, sonuç seçme) Win32'den ayrı ve birim testli. O anki
//! satırı arayüz seçer (`src/lib/lyrics.ts`, ikili arama); Rust'ta zamanlayıcı yok.

use std::collections::VecDeque;
use std::sync::{Mutex, mpsc};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use windows::Foundation::Uri;
use windows::Web::Http::Filters::{HttpBaseProtocolFilter, HttpCacheReadBehavior, HttpCacheWriteBehavior};
use windows::Web::Http::{HttpClient, HttpMethod, HttpRequestMessage};
use windows::core::HSTRING;
use crate::lang::{key, tr};

const HOST: &str = "https://lrclib.net";
/// LRCLIB'nin süresi çalan şarkıdan en çok bu kadar farklı olan kaydı kabul edilir.
const DURATION_TOLERANCE_S: f64 = 3.0;
/// Bellekteki son şarkı sayısı (sözler küçük; diske yazılmaz).
const CACHE_SIZE: usize = 16;
const TIMEOUT: Duration = Duration::from_secs(12);
const NET_ERROR: &str = key("Şarkı sözlerine ulaşılamıyor.");

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    /// Satırın başladığı an (parçanın başından, ms).
    pub at_ms: u64,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Zaman damgalı sözler: `lines` dolu.
    Synced,
    /// Yalnız düz metin: `plain` dolu.
    Plain,
    /// Enstrümantal parça.
    Instrumental,
    /// Bulunamadı.
    None,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lyrics {
    pub kind: Kind,
    pub lines: Vec<Line>,
    pub plain: String,
}

impl Lyrics {
    fn none() -> Self {
        Self { kind: Kind::None, lines: Vec::new(), plain: String::new() }
    }
}

/// LRCLIB kaydı (yalnız kullandığımız alanlar).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Record {
    duration: Option<f64>,
    instrumental: bool,
    plain_lyrics: Option<String>,
    synced_lyrics: Option<String>,
}

// ---------------------------------------------------------------------------------------------
// Saf kısımlar
// ---------------------------------------------------------------------------------------------

/// `[mm:ss.xx]`, `[mm:ss.xxx]`, `[mm:ss:xx]` ya da `[mm:ss]` damgası → ms.
fn stamp(tag: &str) -> Option<u64> {
    let (min, rest) = tag.split_once(':')?;
    if min.is_empty() || !min.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (sec, frac) = match rest.find(['.', ':']) {
        Some(i) => (&rest[..i], &rest[i + 1..]),
        None => (rest, ""),
    };
    if sec.is_empty() || sec.len() > 2 || !sec.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if frac.len() > 3 || !frac.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let sec: u64 = sec.parse().ok()?;
    if sec >= 60 {
        return None;
    }
    let frac_ms = match frac.len() {
        0 => 0,
        1 => frac.parse::<u64>().ok()? * 100,
        2 => frac.parse::<u64>().ok()? * 10,
        _ => frac.parse::<u64>().ok()?,
    };
    Some(min.parse::<u64>().ok()? * 60_000 + sec * 1000 + frac_ms)
}

/// LRC metnini zaman sıralı satırlara çevirir. Bir satırda birden çok damga olabilir (nakarat);
/// `[ar:]`, `[ti:]` gibi bilgi etiketleri atlanır; `[offset:±ms]` uygulanır (artı: sözler erken gelir).
pub fn parse_lrc(text: &str) -> Vec<Line> {
    let mut offset: i64 = 0;
    let mut raw: Vec<(u64, String)> = Vec::new();
    for line in text.lines() {
        let mut rest = line.trim();
        let mut stamps = Vec::new();
        while let Some(after) = rest.strip_prefix('[') {
            let Some(end) = after.find(']') else { break };
            let tag = after[..end].trim();
            if let Some(ms) = stamp(tag) {
                stamps.push(ms);
            } else if let Some(v) = tag.strip_prefix("offset:") {
                offset = v.trim().parse().unwrap_or(0);
            }
            rest = after[end + 1..].trim_start();
        }
        let text = rest.trim().to_string();
        raw.extend(stamps.into_iter().map(|ms| (ms, text.clone())));
    }
    let mut lines: Vec<Line> =
        raw.into_iter().map(|(ms, text)| Line { at_ms: u64::try_from(ms as i64 - offset).unwrap_or(0), text }).collect();
    // Kararlı sıralama: aynı andaki satırlar dosyadaki sırasını korur.
    lines.sort_by_key(|l| l.at_ms);
    lines
}

const NOISE: [&str; 15] = [
    "official", "video", "audio", "lyric", "lyrics", "visualizer", "klip", "remaster", "remastered", "hd", "4k", "mv", "live", "sözleri", "resmi",
];

/// Sanatçı adındaki tarayıcı/YouTube eklerini atar ("X - Topic", "XVEVO").
pub fn clean_artist(artist: &str) -> String {
    let mut a = artist.trim();
    if let Some(s) = a.strip_suffix(" - Topic") {
        a = s;
    }
    if a.len() > 4 && a.to_ascii_lowercase().ends_with("vevo") {
        a = &a[..a.len() - 4];
    }
    a.trim().to_string()
}

/// Başlıktaki "(Official Video)", "[Lyrics]" gibi ekleri ve baştaki "Sanatçı - " kısmını atar.
pub fn clean_title(title: &str, artist: &str) -> String {
    let mut out = String::new();
    let mut rest = title;
    while let Some(i) = rest.find(['(', '[']) {
        let close = if rest.as_bytes()[i] == b'(' { ')' } else { ']' };
        let Some(j) = rest[i..].find(close).map(|j| i + j) else { break };
        let inner = rest[i + 1..j].to_lowercase();
        let noisy = inner.split(|c: char| !c.is_alphanumeric()).any(|w| NOISE.contains(&w));
        out.push_str(&rest[..i]);
        if !noisy {
            out.push_str(&rest[i..=j]);
        }
        rest = &rest[j + 1..];
    }
    out.push_str(rest);
    let mut t = out.split_whitespace().collect::<Vec<_>>().join(" ");
    let artist = artist.trim();
    if !artist.is_empty()
        && let Some((head, tail)) = t.split_once(" - ")
        && head.trim().eq_ignore_ascii_case(artist)
    {
        t = tail.trim().to_string();
    }
    t
}

/// "Sanatçı - Şarkı" biçimindeki başlığı ikiye ayırır (sanatçı alanı kanal adı olduğunda).
fn split_dash(title: &str) -> Option<(String, String)> {
    let (a, t) = title.split_once(" - ")?;
    let (a, t) = (a.trim(), t.trim());
    (!a.is_empty() && !t.is_empty()).then(|| (a.to_string(), t.to_string()))
}

/// Kayıtlardan en uygununu seçer: süresi ±3 sn tutanlar arasında önce senkron, sonra düz, sonra
/// enstrümantal; aynı kademede süresi en yakın olan. `duration_s` 0 ise süre bakılmaz.
fn pick(records: &[Record], duration_s: f64) -> Option<&Record> {
    let rank = |r: &Record| {
        if has(&r.synced_lyrics) {
            0
        } else if has(&r.plain_lyrics) {
            1
        } else if r.instrumental {
            2
        } else {
            3
        }
    };
    let diff = |r: &Record| match (duration_s > 0.0, r.duration) {
        (true, Some(d)) => (d - duration_s).abs(),
        (true, None) => f64::INFINITY,
        (false, _) => 0.0,
    };
    records
        .iter()
        .filter(|r| rank(r) < 3 && diff(r) <= DURATION_TOLERANCE_S)
        .min_by(|a, b| rank(a).cmp(&rank(b)).then(diff(a).total_cmp(&diff(b))))
}

fn has(text: &Option<String>) -> bool {
    text.as_deref().is_some_and(|t| !t.trim().is_empty())
}

fn to_lyrics(record: &Record) -> Lyrics {
    if let Some(synced) = record.synced_lyrics.as_deref() {
        let lines = parse_lrc(synced);
        if !lines.is_empty() {
            return Lyrics { kind: Kind::Synced, lines, plain: record.plain_lyrics.clone().unwrap_or_default() };
        }
    }
    if let Some(plain) = record.plain_lyrics.as_deref().filter(|p| !p.trim().is_empty()) {
        return Lyrics { kind: Kind::Plain, lines: Vec::new(), plain: plain.trim().to_string() };
    }
    if record.instrumental {
        return Lyrics { kind: Kind::Instrumental, lines: Vec::new(), plain: String::new() };
    }
    Lyrics::none()
}

/// URL sorgu değeri için yüzde kodlama (RFC 3986 ayrılmamış karakterler dışında her bayt).
fn encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len() * 3);
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn cache_key(title: &str, artist: &str, duration_ms: u64) -> String {
    format!("{}\u{0}{}\u{0}{}", artist.to_lowercase(), title.to_lowercase(), duration_ms / 1000)
}

// ---------------------------------------------------------------------------------------------
// Ağ
// ---------------------------------------------------------------------------------------------

/// GET `https://lrclib.net{path}`; 404 → `Ok(None)`.
fn get(path: &str) -> Result<Option<String>, String> {
    if !path.starts_with("/api/") || path.contains("://") {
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
        let uri = Uri::CreateUri(&HSTRING::from(format!("{HOST}{path}")))?;
        let request = HttpRequestMessage::Create(&HttpMethod::Get()?, &uri)?;
        let headers = request.Headers()?;
        // LRCLIB istemcinin adını User-Agent'ta ister; kullanıcıya dair bir şey gitmez.
        headers.TryAppendWithoutValidation(&HSTRING::from("User-Agent"), &HSTRING::from(concat!("Zodyvel/", env!("CARGO_PKG_VERSION"))))?;
        headers.TryAppendWithoutValidation(&HSTRING::from("Accept"), &HSTRING::from("application/json"))?;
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
        Ok(Some((200, body))) => Ok(Some(body)),
        Ok(Some((404, _))) => Ok(None),
        _ => Err(tr(NET_ERROR).into()),
    }
}

fn get_exact(title: &str, artist: &str, duration_s: f64) -> Result<Option<Record>, String> {
    let mut path = format!("/api/get?track_name={}&artist_name={}", encode(title), encode(artist));
    if duration_s > 0.0 {
        path.push_str(&format!("&duration={}", duration_s.round() as u64));
    }
    Ok(get(&path)?.and_then(|body| serde_json::from_str::<Record>(&body).ok()))
}

fn search(title: &str, artist: &str, duration_s: f64) -> Result<Option<Record>, String> {
    let mut path = format!("/api/search?track_name={}", encode(title));
    if !artist.is_empty() {
        path.push_str(&format!("&artist_name={}", encode(artist)));
    }
    let records: Vec<Record> = get(&path)?.and_then(|body| serde_json::from_str(&body).ok()).unwrap_or_default();
    Ok(pick(&records, duration_s).cloned())
}

/// Sıra: tam eşleşme (`/api/get`, süreyle) → arama → başlık "Sanatçı - Şarkı" ise ayrılmış hâliyle arama.
fn fetch(title: &str, artist: &str, duration_ms: u64) -> Result<Lyrics, String> {
    let duration_s = duration_ms as f64 / 1000.0;
    let artist = clean_artist(artist);
    let title = clean_title(title, &artist);
    if title.is_empty() {
        return Ok(Lyrics::none());
    }
    let usable = |r: &Record| to_lyrics(r).kind != Kind::None;
    if !artist.is_empty()
        && let Some(r) = get_exact(&title, &artist, duration_s)?
        && usable(&r)
        && pick(std::slice::from_ref(&r), duration_s).is_some()
    {
        return Ok(to_lyrics(&r));
    }
    if let Some(r) = search(&title, &artist, duration_s)? {
        return Ok(to_lyrics(&r));
    }
    if let Some((a, t)) = split_dash(&title)
        && let Some(r) = search(&clean_title(&t, &a), &a, duration_s)?
    {
        return Ok(to_lyrics(&r));
    }
    Ok(Lyrics::none())
}

/// Son şarkıların sözleri (yalnız bellekte; uygulama kapanınca gider).
static CACHE: Mutex<VecDeque<(String, Lyrics)>> = Mutex::new(VecDeque::new());

fn cached(key: &str) -> Option<Lyrics> {
    CACHE.lock().unwrap_or_else(|p| p.into_inner()).iter().find(|(k, _)| k == key).map(|(_, l)| l.clone())
}

fn remember(key: String, lyrics: Lyrics) {
    let mut cache = CACHE.lock().unwrap_or_else(|p| p.into_inner());
    cache.retain(|(k, _)| *k != key);
    if cache.len() >= CACHE_SIZE {
        cache.pop_front();
    }
    cache.push_back((key, lyrics));
}

/// Özellik kapatılınca bellekteki sözler bırakılır.
pub fn forget() {
    CACHE.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// Arayüz şarkı değişince bir kez çağırır. Özellik ya da müzik modülü kapalıysa ağa hiç çıkılmaz.
#[tauri::command]
pub async fn music_lyrics(app: AppHandle, title: String, artist: String, duration_ms: u64) -> Result<Lyrics, String> {
    let settings = crate::settings::current(&app);
    if !settings.features.lyrics || !settings.modules.music {
        forget();
        return Err(tr("Şarkı sözleri kapalı.").into());
    }
    let key = cache_key(&title, &artist, duration_ms);
    if let Some(hit) = cached(&key) {
        return Ok(hit);
    }
    let lyrics = tauri::async_runtime::spawn_blocking(move || fetch(&title, &artist, duration_ms)).await.map_err(|e| e.to_string())??;
    // Ağ hatası önbelleğe girmez (bir sonraki açılışta yeniden denenir); "bulunamadı" girer.
    remember(key, lyrics.clone());
    Ok(lyrics)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(duration: f64, synced: Option<&str>, plain: Option<&str>) -> Record {
        Record { duration: Some(duration), instrumental: false, synced_lyrics: synced.map(String::from), plain_lyrics: plain.map(String::from) }
    }

    #[test]
    fn damgalar() {
        assert_eq!(stamp("01:02.34"), Some(62_340));
        assert_eq!(stamp("00:05.5"), Some(5_500));
        assert_eq!(stamp("00:05.123"), Some(5_123));
        assert_eq!(stamp("00:05:12"), Some(5_120));
        assert_eq!(stamp("10:00"), Some(600_000));
        assert_eq!(stamp("ar:Sanatçı"), None);
        assert_eq!(stamp("00:75.00"), None);
        assert_eq!(stamp("offset:+200"), None);
    }

    #[test]
    fn lrc_ayristirma() {
        let lrc = "[ti:Deneme]\n[ar:Biri]\n[00:12.00]ilk satır\n\n[00:05.50]baştaki\n[00:20.00][00:40.00]nakarat\n[00:30.00]\nsaçma satır";
        let lines = parse_lrc(lrc);
        let got: Vec<(u64, &str)> = lines.iter().map(|l| (l.at_ms, l.text.as_str())).collect();
        assert_eq!(got, vec![(5_500, "baştaki"), (12_000, "ilk satır"), (20_000, "nakarat"), (30_000, ""), (40_000, "nakarat")]);
    }

    #[test]
    fn lrc_offset() {
        let lines = parse_lrc("[offset:+500]\n[00:01.00]a\n[00:00.20]b");
        assert_eq!(lines.iter().map(|l| l.at_ms).collect::<Vec<_>>(), vec![0, 500]);
        let late = parse_lrc("[offset:-1000]\n[00:01.00]a");
        assert_eq!(late[0].at_ms, 2_000);
    }

    #[test]
    fn baslik_temizleme() {
        assert_eq!(clean_title("Gece (Official Video)", "Biri"), "Gece");
        assert_eq!(clean_title("Biri - Gece [Lyrics] (Akustik)", "Biri"), "Gece (Akustik)");
        assert_eq!(clean_title("Yalnızlık  (Remastered 2011)", ""), "Yalnızlık");
        assert_eq!(clean_title("Gece (feat. Öteki)", "Biri"), "Gece (feat. Öteki)");
        assert_eq!(clean_artist("Biri - Topic"), "Biri");
        assert_eq!(clean_artist("BiriVEVO"), "Biri");
        assert_eq!(clean_artist("Vevo"), "Vevo");
        assert_eq!(split_dash("Biri - Gece"), Some(("Biri".into(), "Gece".into())));
        assert_eq!(split_dash("Gece"), None);
    }

    #[test]
    fn sonuc_secme() {
        let records = vec![
            rec(200.0, None, Some("düz")),
            rec(201.5, Some("[00:01.00]a"), None),
            rec(260.0, Some("[00:01.00]uzak"), None),
            rec(199.0, None, None),
        ];
        let best = pick(&records, 200.0).unwrap();
        assert_eq!(best.synced_lyrics.as_deref(), Some("[00:01.00]a"), "süresi tutan senkron önce");
        let only_far = vec![rec(260.0, Some("[00:01.00]uzak"), None)];
        assert!(pick(&only_far, 200.0).is_none(), "süre ±3 sn dışı alınmaz");
        assert!(pick(&only_far, 0.0).is_some(), "süre bilinmiyorsa bakılmaz");
        let plain_only = vec![rec(200.0, None, Some("düz")), rec(200.0, None, None)];
        assert_eq!(to_lyrics(pick(&plain_only, 200.0).unwrap()).kind, Kind::Plain);
    }

    #[test]
    fn kayittan_sozler() {
        let mut r = rec(100.0, Some("[00:01.00]a"), Some("a"));
        assert_eq!(to_lyrics(&r).kind, Kind::Synced);
        r.synced_lyrics = Some("damgasız metin".into());
        assert_eq!(to_lyrics(&r).kind, Kind::Plain, "damgasız senkron düz söze düşer");
        let inst = Record { instrumental: true, ..Record::default() };
        assert_eq!(to_lyrics(&inst).kind, Kind::Instrumental);
        assert_eq!(to_lyrics(&Record::default()).kind, Kind::None);
    }

    #[test]
    fn lrclib_json() {
        let body = r#"{"id":1,"trackName":"Gece","artistName":"Biri","albumName":"X","duration":201.0,"instrumental":false,"plainLyrics":"a","syncedLyrics":"[00:01.00] a"}"#;
        let r: Record = serde_json::from_str(body).unwrap();
        assert_eq!(r.duration, Some(201.0));
        assert_eq!(to_lyrics(&r).lines[0], Line { at_ms: 1_000, text: "a".into() });
        let list: Vec<Record> = serde_json::from_str(r#"[{"duration":null,"instrumental":true,"plainLyrics":null,"syncedLyrics":null}]"#).unwrap();
        assert!(list[0].instrumental);
    }

    #[test]
    fn kodlama_ve_onbellek() {
        assert_eq!(encode("Ölü Gece & 2"), "%C3%96l%C3%BC%20Gece%20%26%202");
        assert_eq!(cache_key("Gece", "BİRİ", 201_400), cache_key("gece", "BİRİ", 201_900));
        forget();
        remember("k".into(), Lyrics::none());
        assert_eq!(cached("k"), Some(Lyrics::none()));
        for i in 0..CACHE_SIZE {
            remember(format!("x{i}"), Lyrics::none());
        }
        assert_eq!(cached("k"), None, "en eskisi düşer");
        forget();
    }
}
