//! Müzik modülü: Windows'un ortak medya kontrolleri (GSMTC). Spotify, tarayıcıdaki YouTube,
//! Medya Oynatıcı ve medya kontrollerini destekleyen her uygulama.
//!
//! Tamamen olay tabanlı: yoklama yapılmaz. Bir MTA iş parçacığı yöneticiye bağlanıp uyur;
//! Windows şarkı/oynatma/zaman değişikliklerini kendi olaylarıyla bildirir. Kapak resmi yalnız
//! şarkı değiştiğinde okunur, 256 px'e küçültülüp bellekte PNG olarak tutulur; arayüze yalnız adresi gider
//! (`http://zart.localhost/<id>`, özel protokol, yalnız ada penceresine). Modül kapatılınca tüm abonelikler bırakılır.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::http::{Request, Response, StatusCode, header};
use tauri::{AppHandle, Emitter, Manager, Runtime, State, UriSchemeContext};
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as SessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
};
use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapDecoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapTransform, ColorManagementMode,
    ExifOrientationMode,
};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};

use crate::lang::tr;
use crate::{debuglog, widgets};

const MAX_ART_BYTES: u32 = 1024 * 1024;
/// Windows dosya zamanı (1601) ile Unix zamanı (1970) arasındaki fark, 100 ns biriminde.
const FILETIME_UNIX_OFFSET: i64 = 116_444_736_000_000_000;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub app: String,
    pub playing: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
    /// Konumun ölçüldüğü an (Unix ms). Arayüz çalarken konumu buradan ileri sayar.
    pub updated_at: u64,
    pub art_id: Option<String>,
    pub can_toggle: bool,
    pub can_next: bool,
    pub can_prev: bool,
    /// Uygulama konuma gitmeye izin veriyor mu (Chrome/Edge medya oturumu evet, bazı uygulamalar hayır).
    pub can_seek: bool,
    pub demo: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicUpdate {
    pub now: Option<NowPlaying>,
    /// Yalnız kapak değiştiğinde dolu: `http://zart.localhost/<id>` (resmin kendisi olayda değil, 1-P1-05).
    pub art: Option<String>,
}

#[derive(Default)]
struct Inner {
    manager: Option<SessionManager>,
    manager_tokens: Vec<i64>,
    session: Option<Session>,
    session_tokens: [i64; 3],
    now: Option<NowPlaying>,
    art_key: Option<String>,
    art: Option<(String, Art)>,
    /// Bu parça için kapak okuma denemesi sayısı (kapak gecikirse olay/zamanlayıcıyla yeniden denenir).
    art_tries: u8,
    /// Önceki parçanın kapağı: yeni parçada aynısı gelirse tarayıcı henüz güncellememiştir.
    prev_art: Option<u64>,
    /// Parça değişince kalan kapak doğrulama sayısı (3 → 1, 3, 6 sn sonra yeniden oku).
    verify_left: u8,
}

/// Kapak hazır olmadığında en fazla bu kadar yeniden deneme yapılır (1 sn, 2 sn, 4 sn, 8 sn).
const MAX_ART_TRIES: u8 = 4;

/// Parça değişince kapak bu kadar kez (1, 3, 6 sn sonra) doğrulanır: Chrome kapağı başlıktan sonra, çoğu kez olaysız günceller.
const VERIFY_COUNT: u8 = 3;
const VERIFY_DELAYS: [u64; 3] = [1, 3, 6];

pub struct MediaHub {
    app: AppHandle,
    inner: Mutex<Inner>,
    /// Aynı anda gelen olaylarda yenileme tek tek yapılır.
    refreshing: Mutex<()>,
    enabled: AtomicBool,
    generation: Mutex<u64>,
    worker: Mutex<Option<thread::Thread>>,
    /// Bekleyen gecikmeli kapak denemesi var mı (en fazla biri).
    retry_pending: AtomicBool,
}

impl MediaHub {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn snapshot(&self) -> MusicUpdate {
        let inner = self.lock();
        MusicUpdate { now: inner.now.clone(), art: inner.art.as_ref().map(|(id, _)| art_url(id)) }
    }
}

pub fn init(app: &AppHandle, enabled: bool) {
    let hub = Arc::new(MediaHub {
        app: app.clone(),
        inner: Mutex::new(Inner::default()),
        refreshing: Mutex::new(()),
        enabled: AtomicBool::new(false),
        generation: Mutex::new(0),
        worker: Mutex::new(None),
        retry_pending: AtomicBool::new(false),
    });
    app.manage(hub.clone());
    set_enabled(&hub, enabled);
}

pub fn set_enabled(hub: &Arc<MediaHub>, enabled: bool) {
    if hub.enabled.swap(enabled, Ordering::SeqCst) == enabled {
        return;
    }
    let generation = {
        let mut g = hub.generation.lock().unwrap_or_else(|p| p.into_inner());
        *g += 1;
        *g
    };
    if enabled {
        let worker_hub = hub.clone();
        if let Ok(handle) = thread::Builder::new().name("zodyvel-media".into()).spawn(move || run(worker_hub, generation)) {
            *hub.worker.lock().unwrap_or_else(|p| p.into_inner()) = Some(handle.thread().clone());
        }
    } else {
        {
            let _guard = hub.refreshing.lock().unwrap_or_else(|p| p.into_inner());
            detach_all(hub);
        }
        if let Some(worker) = hub.worker.lock().unwrap_or_else(|p| p.into_inner()).take() {
            worker.unpark();
        }
        let off = MusicUpdate { now: None, art: None };
        widgets::fanout(&hub.app, "music://now", || off.clone());
        let _ = hub.app.emit_to("island", "music://now", off);
    }
}

fn current_generation(hub: &MediaHub) -> u64 {
    *hub.generation.lock().unwrap_or_else(|p| p.into_inner())
}

fn run(hub: Arc<MediaHub>, generation: u64) {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    if let Err(error) = attach_manager(&hub) {
        debuglog::line(format!("media: yönetici açılamadı {error:?}"));
        return;
    }
    refresh(&hub);
    // MTA'yı ayakta tutmak için iş parçacığı yaşar ama çalışmaz; modül kapanınca çıkar.
    while hub.enabled.load(Ordering::SeqCst) && current_generation(&hub) == generation {
        thread::park_timeout(Duration::from_secs(3600));
    }
}

fn attach_manager(hub: &Arc<MediaHub>) -> windows::core::Result<()> {
    let manager = SessionManager::RequestAsync()?.join()?;
    let weak = Arc::downgrade(hub);
    let on_current = TypedEventHandler::new(move |_, _| {
        if let Some(hub) = weak.upgrade() {
            refresh(&hub);
        }
        Ok(())
    });
    let weak = Arc::downgrade(hub);
    let on_sessions = TypedEventHandler::new(move |_, _| {
        if let Some(hub) = weak.upgrade() {
            refresh(&hub);
        }
        Ok(())
    });
    let tokens = vec![manager.CurrentSessionChanged(&on_current)?, manager.SessionsChanged(&on_sessions)?];
    let mut inner = hub.lock();
    inner.manager = Some(manager);
    inner.manager_tokens = tokens;
    Ok(())
}

fn detach_session(inner: &mut Inner) {
    if let Some(session) = inner.session.take() {
        let [media, playback, timeline] = inner.session_tokens;
        let _ = session.RemoveMediaPropertiesChanged(media);
        let _ = session.RemovePlaybackInfoChanged(playback);
        let _ = session.RemoveTimelinePropertiesChanged(timeline);
    }
}

fn detach_all(hub: &MediaHub) {
    let mut inner = hub.lock();
    detach_session(&mut inner);
    if let Some(manager) = inner.manager.take()
        && let [current, sessions] = inner.manager_tokens[..]
    {
        let _ = manager.RemoveCurrentSessionChanged(current);
        let _ = manager.RemoveSessionsChanged(sessions);
    }
    inner.manager_tokens.clear();
    inner.now = None;
    inner.art = None;
    inner.art_key = None;
    inner.verify_left = 0;
}

fn is_playing(session: &Session) -> bool {
    session.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|s| s == PlaybackStatus::Playing)
}

/// Gösterilecek oturum: çalan varsa o (Windows'un "geçerli" oturumu öncelikli), yoksa geçerli oturum.
fn pick(manager: &SessionManager) -> Option<Session> {
    let current = manager.GetCurrentSession().ok();
    if current.as_ref().is_some_and(is_playing) {
        return current;
    }
    if let Ok(sessions) = manager.GetSessions() {
        for i in 0..sessions.Size().unwrap_or(0) {
            if let Ok(session) = sessions.GetAt(i)
                && is_playing(&session)
            {
                return Some(session);
            }
        }
    }
    current
}

/// Nesne kimliği: aynı tarayıcının iki sekmesi aynı uygulama kimliğini taşır ama ayrı oturumdur.
fn same_session(a: &Session, b: &Session) -> bool {
    a == b
}

fn refresh(hub: &Arc<MediaHub>) {
    refresh_with(hub, false);
}

/// `force_art`: oturum kapağını değiştirdi (MediaPropertiesChanged); kapak yeniden okunur, farklıysa güncellenir.
fn refresh_with(hub: &Arc<MediaHub>, force_art: bool) {
    let _guard = hub.refreshing.lock().unwrap_or_else(|p| p.into_inner());
    if !hub.enabled.load(Ordering::SeqCst) {
        return;
    }
    let Some(manager) = hub.lock().manager.clone() else { return };
    let chosen = pick(&manager);

    // Oturum değiştiyse eski aboneliği bırak, yenisine abone ol.
    let needs_attach = {
        let inner = hub.lock();
        match (&inner.session, &chosen) {
            (Some(old), Some(new)) => !same_session(old, new),
            (None, Some(_)) => true,
            (Some(_), None) => true,
            (None, None) => false,
        }
    };
    if needs_attach {
        let mut inner = hub.lock();
        detach_session(&mut inner);
        if let Some(session) = &chosen
            && let Ok(tokens) = subscribe(hub, session)
        {
            inner.session = Some(session.clone());
            inner.session_tokens = tokens;
        }
    }

    let now = chosen.as_ref().and_then(|s| read(s).ok());
    let art_key = now.as_ref().map(|n| format!("{}\u{1f}{}\u{1f}{}", n.app, n.title, n.artist));
    let mut art_update = None;
    let key_changed = art_key != hub.lock().art_key;
    let (art_missing, tries) = {
        let inner = hub.lock();
        (inner.art.is_none(), inner.art_tries)
    };
    // Kapak yalnız parça değişince ya da önceki deneme boş kaldıysa okunur (olay tabanlı; sınırlı deneme).
    if key_changed || (art_key.is_some() && art_missing && tries < MAX_ART_TRIES) {
        let attempt = if key_changed { 0 } else { tries + 1 };
        let read_url = match (&chosen, &art_key) {
            (Some(session), Some(_)) => read_art(session),
            _ => None,
        };
        let mut inner = hub.lock();
        if key_changed {
            inner.verify_left = VERIFY_COUNT;
            inner.prev_art = inner.art.as_ref().map(|(_, a)| a.hash);
            inner.art = None;
        }
        // Tarayıcılar başlığı kapaktan önce günceller: önceki parçanın kapağı geldiyse henüz hazır değildir.
        let stale = read_url.is_some() && read_url.as_ref().map(|a| a.hash) == inner.prev_art && attempt < MAX_ART_TRIES;
        let art = if stale { None } else { read_url }.zip(art_key.as_ref()).map(|(a, key)| (art_id(key, a.hash), a));
        inner.art_key = art_key.clone();
        inner.art_tries = attempt;
        art_update = art.as_ref().map(|(id, _)| art_url(id));
        inner.art = art;
    }
    if force_art && !key_changed && art_update.is_none() && art_key.is_some() {
        // Tarayıcı kapağı başlıktan sonra gönderir; sonradan gelen doğru kapak eskisinin yerine geçer.
        if let Some(a) = chosen.as_ref().and_then(read_art) {
            let mut inner = hub.lock();
            if inner.art.as_ref().map(|(_, old)| old.hash) != Some(a.hash) {
                let id = art_id(art_key.as_deref().unwrap_or(""), a.hash);
                art_update = Some(art_url(&id));
                inner.art = Some((id, a));
            }
        }
    }
    let retry_needed = {
        let inner = hub.lock();
        art_key.is_some() && ((inner.art.is_none() && inner.art_tries < MAX_ART_TRIES) || inner.verify_left > 0)
    };
    if retry_needed {
        schedule_art_retry(hub);
    }
    let now = now.map(|mut n| {
        n.art_id = hub.lock().art.as_ref().map(|(id, _)| id.clone());
        n
    });

    let changed = {
        let mut inner = hub.lock();
        // Zaman çizelgesi olayı (tarayıcılar saniyede bir gönderir) konum yalnız akışıyla ilerlediyse yayılmaz: arayüz
        // konumu son yayından kendisi ileri sayar. Sıçrama (ileri/geri sarma) ya da başka alan değişirse yayılır (1-P1-06).
        let smooth = matches!((&inner.now, &now), (Some(old), Some(new)) if timeline_flows(old, new));
        let changed = (inner.now != now && !smooth) || art_update.is_some();
        if changed || inner.now.is_none() != now.is_none() {
            inner.now = now.clone();
        }
        changed
    };
    if changed {
        // Yalnız ada dinler (ayarlar/güncelleme/çerçeve pencereleri bu olayı serileştirmez, 1-P1-08).
        let update = MusicUpdate { now, art: art_update };
        // Masaüstü widget'ları da dinler (yalnız açık widget penceresi varsa iş yapılır; W4).
        widgets::fanout(&hub.app, "music://now", || update.clone());
        let _ = hub.app.emit_to("island", "music://now", update);
    }
}

/// Konum sıçraması sayılmayan sapma (ms).
const SEEK_TOLERANCE_MS: u64 = 1500;

/// Yeni durum eskisinden yalnız konumun doğal akışıyla mı farklı (çalarken ileri sayım, duraklamışken aynı konum).
fn timeline_flows(old: &NowPlaying, new: &NowPlaying) -> bool {
    let same_rest = NowPlaying { position_ms: old.position_ms, updated_at: old.updated_at, ..new.clone() } == *old;
    if !same_rest {
        return false;
    }
    let expected = if old.playing { old.position_ms + new.updated_at.saturating_sub(old.updated_at) } else { old.position_ms };
    expected.abs_diff(new.position_ms) <= SEEK_TOLERANCE_MS
}

/// Kapak gelmediyse (olay da gelmeyebilir) birkaç kez, artan aralıkla bir kez daha dener. Döngü değil.
fn schedule_art_retry(hub: &Arc<MediaHub>) {
    if hub.retry_pending.swap(true, Ordering::SeqCst) {
        return;
    }
    let delay = {
        let inner = hub.lock();
        match inner.verify_left {
            0 => Duration::from_secs(1 << inner.art_tries.min(3)),
            n => Duration::from_secs(VERIFY_DELAYS[(VERIFY_COUNT - n.min(VERIFY_COUNT)) as usize]),
        }
    };
    let weak = Arc::downgrade(hub);
    let spawned = thread::Builder::new().name("zodyvel-art".into()).spawn(move || {
        thread::sleep(delay);
        if let Some(hub) = weak.upgrade() {
            hub.retry_pending.store(false, Ordering::SeqCst);
            {
                let mut inner = hub.lock();
                inner.verify_left = inner.verify_left.saturating_sub(1);
            }
            refresh_with(&hub, true);
        }
    });
    if spawned.is_err() {
        hub.retry_pending.store(false, Ordering::SeqCst);
    }
}

fn subscribe(hub: &Arc<MediaHub>, session: &Session) -> windows::core::Result<[i64; 3]> {
    let handler = |force: bool| {
        let weak = Arc::downgrade(hub);
        move || {
            if let Some(hub) = weak.upgrade() {
                refresh_with(&hub, force);
            }
        }
    };
    let (a, b, c) = (handler(true), handler(false), handler(false));
    Ok([
        session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
            a();
            Ok(())
        }))?,
        session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
            b();
            Ok(())
        }))?,
        session.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| {
            c();
            Ok(())
        }))?,
    ])
}

fn ticks_to_ms(ticks: i64) -> u64 {
    (ticks.max(0) / 10_000) as u64
}

fn read(session: &Session) -> windows::core::Result<NowPlaying> {
    let props = session.TryGetMediaPropertiesAsync()?.join()?;
    let info = session.GetPlaybackInfo()?;
    let controls = info.Controls()?;
    let timeline = session.GetTimelineProperties()?;
    let start = timeline.StartTime().map(|t| t.Duration).unwrap_or(0);
    let end = timeline.EndTime().map(|t| t.Duration).unwrap_or(0);
    let position = timeline.Position().map(|t| t.Duration).unwrap_or(0);
    let updated = timeline.LastUpdatedTime().map(|t| t.UniversalTime).unwrap_or(0);
    let updated_at = if updated > FILETIME_UNIX_OFFSET { ((updated - FILETIME_UNIX_OFFSET) / 10_000) as u64 } else { crate::agents::now_ms() };
    let title = props.Title()?.to_string();
    let artist = props.Artist().map(|a| a.to_string()).unwrap_or_default();
    Ok(NowPlaying {
        title: if title.is_empty() { tr("Bilinmeyen parça").into() } else { title },
        artist,
        app: app_name(&session.SourceAppUserModelId().map(|s| s.to_string()).unwrap_or_default()),
        playing: info.PlaybackStatus()? == PlaybackStatus::Playing,
        position_ms: ticks_to_ms(position - start),
        duration_ms: ticks_to_ms(end - start),
        updated_at,
        art_id: None,
        can_toggle: controls.IsPlayPauseToggleEnabled().unwrap_or(false)
            || controls.IsPlayEnabled().unwrap_or(false)
            || controls.IsPauseEnabled().unwrap_or(false),
        can_next: controls.IsNextEnabled().unwrap_or(false),
        can_prev: controls.IsPreviousEnabled().unwrap_or(false),
        can_seek: end > start && controls.IsPlaybackPositionEnabled().unwrap_or(false),
        demo: false,
    })
}

/// Kapak bellekte: 256 px'e küçültülmüş PNG ve küçük piksellerin özeti (aynı kapak mı?).
#[derive(Clone)]
struct Art {
    hash: u64,
    png: Arc<Vec<u8>>,
}

/// Kapağın en uzun kenarı (px). Ada en büyük kapağı ~120 px çizer; 2x ekran için yeter.
const ART_SIDE: u32 = 256;

/// Kapağı okur, WinRT çözücüyle küçültür (yine medya iş parçacığında; arayüz büyük resim çözmez) ve PNG'ye yazar.
fn read_art(session: &Session) -> Option<Art> {
    let props = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
    let stream = props.Thumbnail().ok()?.OpenReadAsync().ok()?.join().ok()?;
    let size = stream.Size().ok()?;
    if size == 0 || size > u64::from(MAX_ART_BYTES) {
        return None;
    }
    let decoder = BitmapDecoder::CreateAsync(&stream).ok()?.join().ok()?;
    let (w, h) = (decoder.OrientedPixelWidth().ok()?, decoder.OrientedPixelHeight().ok()?);
    let (tw, th) = fit(w, h, ART_SIDE)?;
    let transform = BitmapTransform::new().ok()?;
    transform.SetScaledWidth(tw).ok()?;
    transform.SetScaledHeight(th).ok()?;
    transform.SetInterpolationMode(BitmapInterpolationMode::Fant).ok()?;
    let data = decoder
        .GetPixelDataTransformedAsync(
            BitmapPixelFormat::Rgba8,
            BitmapAlphaMode::Straight,
            &transform,
            ExifOrientationMode::RespectExifOrientation,
            ColorManagementMode::DoNotColorManage,
        )
        .ok()?
        .join()
        .ok()?;
    let pixels = data.DetachPixelData().ok()?;
    encode_png(&pixels, tw, th)
}

/// Uzun kenarı `side`'a sığdırır (büyütmez). Boş resim: `None`.
fn fit(w: u32, h: u32, side: u32) -> Option<(u32, u32)> {
    if w == 0 || h == 0 {
        return None;
    }
    let long = w.max(h);
    if long <= side {
        return Some((w, h));
    }
    let scale = |v: u32| ((u64::from(v) * u64::from(side) + u64::from(long) / 2) / u64::from(long)).max(1) as u32;
    Some((scale(w), scale(h)))
}

fn encode_png(rgba: &[u8], w: u32, h: u32) -> Option<Art> {
    if rgba.len() != (w as usize) * (h as usize) * 4 {
        return None;
    }
    let mut hasher = DefaultHasher::new();
    rgba.hash(&mut hasher);
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let mut writer = enc.write_header().ok()?;
        writer.write_image_data(rgba).ok()?;
    }
    Some(Art { hash: hasher.finish(), png: Arc::new(out) })
}

fn art_id(key: &str, hash: u64) -> String {
    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    hash.hash(&mut hasher);
    format!("{:x}", hasher.finish())
}

fn art_url(id: &str) -> String {
    format!("http://zart.localhost/{id}")
}

/// `zart` protokolü: o an çalan parçanın kapağı. Yalnız kapağı çizen pencereler (ada, widget'lar, dock ve paneli) alır;
/// kimlik uymazsa 404.
/// Kapak WebView'in disk önbelleğine yazılmasın diye `no-store`; renk ölçümü tuvali okuyabilsin diye CORS açık.
pub fn art_protocol<R: Runtime>(ctx: UriSchemeContext<'_, R>, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    let empty = |status: StatusCode| Response::builder().status(status).body(Vec::new()).unwrap_or_default();
    let label = ctx.webview_label();
    let allowed = label == "island" || label == crate::widgets::LABEL || label == crate::widgets::DRAWER || crate::dock::is_dock(label) || label == crate::dock::FLYOUT;
    if !allowed || request.method() != tauri::http::Method::GET {
        return empty(StatusCode::FORBIDDEN);
    }
    let id = request.uri().path().trim_start_matches('/');
    let png = ctx.app_handle().try_state::<Arc<MediaHub>>().and_then(|hub| {
        let inner = hub.lock();
        inner.art.as_ref().filter(|(current, _)| current == id).map(|(_, a)| a.png.clone())
    });
    match png {
        Some(png) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "image/png")
            .header(header::CACHE_CONTROL, "no-store")
            .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
            .body(png.as_ref().clone())
            .unwrap_or_default(),
        None => empty(StatusCode::NOT_FOUND),
    }
}

/// Uygulama kimliğinden okunur ad: "Spotify.exe" → Spotify, "Chrome" → Chrome…
pub fn app_name(aumid: &str) -> String {
    let lower = aumid.to_ascii_lowercase();
    let known = [
        ("spotify", "Spotify"),
        ("msedge", "Edge"),
        ("chrome", "Chrome"),
        ("opera", "Opera"),
        ("firefox", "Firefox"),
        ("308046b0af4a39cb", "Firefox"),
        ("brave", "Brave"),
        ("vivaldi", "Vivaldi"),
        ("zunemusic", tr("Medya Oynatıcı")),
        ("zunevideo", tr("Filmler ve TV")),
        ("vlc", "VLC"),
        ("applemusic", "Apple Music"),
        ("deezer", "Deezer"),
        ("tidal", "TIDAL"),
        ("youtube", "YouTube"),
    ];
    if let Some((_, name)) = known.iter().find(|(needle, _)| lower.contains(needle)) {
        return (*name).to_owned();
    }
    let base = aumid.rsplit(['\\', '!']).next().unwrap_or(aumid);
    let base = base.strip_suffix(".exe").or_else(|| base.strip_suffix(".EXE")).unwrap_or(base);
    if base.is_empty() { tr("Medya").into() } else { base.to_owned() }
}

/// Şu an bir şey çalıyor mu (widget çentiği).
pub fn playing(app: &AppHandle) -> bool {
    app.try_state::<Arc<MediaHub>>().is_some_and(|hub| hub.lock().now.as_ref().is_some_and(|n| n.playing))
}

#[tauri::command]
pub fn music_snapshot(hub: State<'_, Arc<MediaHub>>) -> MusicUpdate {
    hub.snapshot()
}

/// Oynat/duraklat, sonraki, önceki. WinRT çağrısı arka planda yapılır; arayüz beklemez.
#[tauri::command]
pub fn music_control(hub: State<'_, Arc<MediaHub>>, action: String) -> Result<(), String> {
    let session = hub.lock().session.clone().ok_or(tr("Çalan bir oturum yok."))?;
    if !matches!(action.as_str(), "toggle" | "next" | "prev") {
        return Err(tr("Geçersiz komut.").into());
    }
    thread::spawn(move || {
        let result = match action.as_str() {
            "toggle" => session.TryTogglePlayPauseAsync().and_then(|op| op.join()),
            "next" => session.TrySkipNextAsync().and_then(|op| op.join()),
            _ => session.TrySkipPreviousAsync().and_then(|op| op.join()),
        };
        if let Err(error) = result {
            debuglog::line(format!("media: komut başarısız {error:?}"));
        }
    });
    Ok(())
}

/// Modlar: başlarken çalan müziği duraklatır (`play` false) ya da sürdürür. Oturum yoksa bir şey yapılmaz;
/// modül kapalıyken hub zaten oturum tutmaz.
pub fn set_playing(app: &AppHandle, play: bool) {
    let Some(hub) = app.try_state::<Arc<MediaHub>>() else { return };
    let Some(session) = hub.lock().session.clone() else { return };
    thread::spawn(move || {
        let result = if play { session.TryPlayAsync().and_then(|op| op.join()) } else { session.TryPauseAsync().and_then(|op| op.join()) };
        if let Err(error) = result {
            debuglog::line(format!("media: mod komutu başarısız {error:?}"));
        }
    });
}

/// Parçanın başından itibaren `position_ms`'e gider. Windows konumu zaman çizelgesinin başlangıcına
/// göre 100 ns biriminde ister; süre dışındaki değerler sınırlanır.
/// Çalan medyanın açık uygulamasına / sekmesine geçer (media_focus.rs). Kullanıcı tıklamasıyla çağrılır.
#[tauri::command]
pub fn music_focus(hub: State<'_, Arc<MediaHub>>) -> Result<(), String> {
    let (session, title) = {
        let inner = hub.lock();
        (inner.session.clone().ok_or(tr("Çalan bir oturum yok."))?, inner.now.as_ref().map(|n| n.title.clone()).unwrap_or_default())
    };
    thread::spawn(move || {
        let aumid = session.SourceAppUserModelId().map(|s| s.to_string()).unwrap_or_default();
        crate::media_focus::focus(&aumid, &title);
    });
    Ok(())
}

#[tauri::command]
pub fn music_seek(hub: State<'_, Arc<MediaHub>>, position_ms: u64) -> Result<(), String> {
    let session = hub.lock().session.clone().ok_or(tr("Çalan bir oturum yok."))?;
    thread::spawn(move || {
        let result = (|| {
            let timeline = session.GetTimelineProperties()?;
            let start = timeline.StartTime()?.Duration;
            let end = timeline.EndTime()?.Duration;
            session.TryChangePlaybackPositionAsync(seek_target(start, end, position_ms))?.join()
        })();
        if !matches!(result, Ok(true)) {
            debuglog::line(format!("media: sarma başarısız {result:?}"));
        }
    });
    Ok(())
}

fn seek_target(start: i64, end: i64, position_ms: u64) -> i64 {
    let offset = i64::try_from(position_ms).unwrap_or(i64::MAX).saturating_mul(10_000);
    start.saturating_add(offset.min((end - start).max(0)))
}

#[cfg(test)]
mod tests {
    #[test]
    fn timeline_flow_vs_seek() {
        let old = super::NowPlaying {
            title: "a".into(),
            artist: String::new(),
            app: String::new(),
            playing: true,
            position_ms: 10_000,
            duration_ms: 200_000,
            updated_at: 1_000_000,
            art_id: None,
            can_toggle: true,
            can_next: true,
            can_prev: true,
            can_seek: true,
            demo: false,
        };
        let at = |pos: u64, t: u64| super::NowPlaying { position_ms: pos, updated_at: t, ..old.clone() };
        assert!(super::timeline_flows(&old, &at(11_000, 1_001_000)));
        assert!(!super::timeline_flows(&old, &at(60_000, 1_001_000)), "ileri sarma yayılmalı");
        assert!(!super::timeline_flows(&old, &at(2_000, 1_001_000)), "geri sarma yayılmalı");
        let paused = super::NowPlaying { playing: false, ..old.clone() };
        assert!(!super::timeline_flows(&old, &super::NowPlaying { updated_at: 1_001_000, ..paused }), "durum değişimi yayılmalı");
    }

    use super::*;

    #[test]
    fn friendly_app_names() {
        assert_eq!(app_name("Spotify.exe"), "Spotify");
        assert_eq!(app_name("Chrome"), "Chrome");
        assert_eq!(app_name("MSEdge"), "Edge");
        assert_eq!(app_name("308046B0AF4A39CB"), "Firefox");
        assert_eq!(app_name("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"), "Medya Oynatıcı");
        assert_eq!(app_name("C:\\Apps\\foobar2000.exe"), "foobar2000");
        assert_eq!(app_name(""), "Medya");
    }

    /// Bu bilgisayardaki medya oturumunu okur; oturum yoksa da geçer. Şarkı adı yazdırılmaz.
    #[test]
    fn reads_current_media_session_if_any() {
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }
        let manager = SessionManager::RequestAsync().unwrap().join().unwrap();
        match pick(&manager) {
            Some(session) => {
                let now = read(&session).unwrap();
                println!(
                    "oturum: {} çalıyor={} süre={} sn başlık_var={} kapak_var={}",
                    now.app,
                    now.playing,
                    now.duration_ms / 1000,
                    !now.title.is_empty(),
                    read_art(&session).is_some()
                );
            }
            None => println!("oturum: yok"),
        }
    }

    #[test]
    fn ticks_convert_to_ms() {
        assert_eq!(ticks_to_ms(2_130_000_000), 213_000);
        assert_eq!(ticks_to_ms(-5), 0);
    }

    /// Gerçek oturumda sarma: bulunduğu konuma "sarar" (kullanıcının yeri değişmez), Windows'un kabul ettiğini doğrular.
    #[test]
    #[ignore]
    fn seeks_real_session_in_place() {
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }
        let manager = SessionManager::RequestAsync().unwrap().join().unwrap();
        let Some(session) = pick(&manager) else { return println!("oturum: yok") };
        let now = read(&session).unwrap();
        let timeline = session.GetTimelineProperties().unwrap();
        let (start, end) = (timeline.StartTime().unwrap().Duration, timeline.EndTime().unwrap().Duration);
        let accepted = session.TryChangePlaybackPositionAsync(seek_target(start, end, now.position_ms)).unwrap().join().unwrap();
        println!("oturum: {} sarılabilir={} kabul={accepted}", now.app, now.can_seek);
        assert_eq!(accepted, now.can_seek);
    }

    #[test]
    fn seek_target_is_relative_to_start_and_clamped() {
        assert_eq!(seek_target(0, 2_130_000_000, 74_000), 740_000_000);
        assert_eq!(seek_target(50_000_000, 2_180_000_000, 0), 50_000_000);
        assert_eq!(seek_target(0, 2_130_000_000, 999_000), 2_130_000_000);
        assert_eq!(seek_target(0, 0, 10_000), 0);
        assert_eq!(seek_target(0, 100, u64::MAX), 100);
    }
}

#[cfg(test)]
mod art_tests {
    use super::*;

    #[test]
    fn fit_keeps_small_and_shrinks_long_side() {
        assert_eq!(fit(100, 80, 256), Some((100, 80)));
        assert_eq!(fit(1000, 500, 256), Some((256, 128)));
        assert_eq!(fit(500, 1000, 256), Some((128, 256)));
        assert_eq!(fit(4000, 1, 256), Some((256, 1)));
        assert_eq!(fit(0, 10, 256), None);
    }

    #[test]
    fn png_round_trip_and_same_pixels_same_hash() {
        let px = vec![200u8; 4 * 4 * 4];
        let a = encode_png(&px, 4, 4).expect("png");
        let b = encode_png(&px, 4, 4).expect("png");
        assert_eq!(a.hash, b.hash);
        assert_eq!(&a.png[..8], b"\x89PNG\r\n\x1a\n");
        assert!(encode_png(&px, 5, 4).is_none());
    }
}
