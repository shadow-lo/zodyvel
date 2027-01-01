//! Dock rozetleri (D6): işlem merkezindeki Windows bildirimlerinden, her dock düğmesinin uygulamasına ait bildirim
//! sayısı. Yalnız dock açıkken: abonelik `start`/`stop` ile dock'un açılıp kapanmasına bağlı, komut dock kapalıyken
//! boş döner. Bildirim metni okunur ama hiçbir yere (log, arayüz) gitmez: arayüze yalnız düğme anahtarı → sayı.
//! İzin yoksa (ya da Windows dinleyiciyi vermezse) rozet sessizce yoktur.
//!
//! Eşleme (saf, testli): önce AppUserModelId (bildirimin ve pencerenin kimliği aynıysa kesin), sonra uygulama adı ile
//! düğme adı / exe adı / paket adı karşılaştırılır (küçük harf, harf-rakam, "Microsoft", "Google" gibi genel sözcükler
//! atılarak). Her bildirim en iyi eşleşen tek düğmeye sayılır.

use std::collections::HashMap;
use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::notifs;

/// Bildirim değişince dock'lara giden olay (yük yok; arayüz sayıları yeniden ister).
pub const EVENT: &str = "dock://notifs";

static WATCH: Mutex<Option<notifs::Watch>> = Mutex::new(None);

/// Dock açılınca: izin varsa `NotificationChanged` aboneliği kurulur (arka planda; olmazsa arayüz seyrek yoklar).
pub fn start(app: &AppHandle) {
    let app = app.clone();
    let _ = std::thread::Builder::new().name("zodyvel-dock-rozet".into()).spawn(move || {
        let mut slot = WATCH.lock().unwrap_or_else(|p| p.into_inner());
        if slot.is_some() {
            return;
        }
        let emitter = app.clone();
        *slot = notifs::Watch::start(move || {
            let _ = emitter.emit(EVENT, ());
        })
        .ok();
        let live = slot.is_some();
        drop(slot);
        // Arayüz yoklama aralığını yeniden seçsin.
        if live {
            let _ = app.emit(EVENT, ());
        }
    });
}

/// Dock kapanınca (ya da uygulama çıkarken): abonelik kaldırılır.
pub fn stop() {
    let watch = WATCH.lock().unwrap_or_else(|p| p.into_inner()).take();
    drop(watch);
}

fn live() -> bool {
    WATCH.lock().map(|w| w.is_some()).unwrap_or(false)
}

/// Bir dock düğmesinin eşleşme adayları.
#[derive(Clone, Debug, Default)]
pub struct Candidate {
    pub key: String,
    pub name: String,
    /// İlk penceresinin exe yolu (açık değilse boş).
    pub exe: String,
    pub aumid: Option<String>,
}

/// Genel sözcükler: tek başına bir uygulamayı göstermez ("Microsoft Teams" ↔ "Teams").
const GENERIC: [&str; 12] =
    ["microsoft", "windows", "google", "ms", "app", "apps", "desktop", "root", "the", "for", "beta", "preview"];

/// Harf-rakam sözcükleri, küçük harf (noktalama, tire, nokta ayırıcı sayılır).
fn words(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

fn meaningful(s: &str) -> Vec<String> {
    words(s).into_iter().filter(|w| !GENERIC.contains(&w.as_str())).collect()
}

fn compact(s: &str) -> String {
    words(s).concat()
}

/// AUMID'nin paket adı kısmı: `5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App` → `WhatsAppDesktop`.
fn package_name(aumid: &str) -> &str {
    let family = aumid.split('!').next().unwrap_or("");
    let name = family.split('_').next().unwrap_or("");
    name.rsplit('.').next().unwrap_or(name)
}

fn file_stem(path: &str) -> &str {
    let file = path.rsplit(['\\', '/']).next().unwrap_or("");
    file.rsplit_once('.').map_or(file, |(s, _)| s)
}

/// Bildirim (uygulama adı, AUMID) bu düğmeye ne kadar uyuyor: 0 hiç, büyük daha iyi.
pub fn score(app: &str, aumid: &str, c: &Candidate) -> u8 {
    if !aumid.is_empty() && c.aumid.as_deref().is_some_and(|a| a.eq_ignore_ascii_case(aumid)) {
        return 4;
    }
    let app_c = compact(app);
    if app_c.len() < 3 {
        return 0;
    }
    let mut names: Vec<&str> = vec![c.name.as_str(), file_stem(&c.exe)];
    if let Some(a) = c.aumid.as_deref() {
        names.push(package_name(a));
    }
    let app_w = meaningful(app);
    let mut best = 0;
    for name in names {
        let name_c = compact(name);
        if name_c.len() < 3 {
            continue;
        }
        if name_c == app_c {
            return 3;
        }
        let name_w = meaningful(name);
        let subset = |a: &[String], b: &[String]| !a.is_empty() && a.iter().all(|w| b.contains(w));
        if subset(&name_w, &app_w) || subset(&app_w, &name_w) {
            best = best.max(2);
        } else if !app_w.is_empty() && !name_w.is_empty() {
            // "WhatsAppDesktop" ↔ "WhatsApp", "WhatsApp.Root" ↔ "WhatsApp": biri öbürünün başı (en az 4 harf).
            let (short, long) = if name_c.len() < app_c.len() { (&name_c, &app_c) } else { (&app_c, &name_c) };
            if short.len() >= 4 && long.starts_with(short.as_str()) {
                best = best.max(1);
            }
        }
    }
    best
}

/// Bildirime en çok uyan düğme ve puanı; eşitlikte listedeki ilk düğme (saf).
fn best<'a>(app: &str, aumid: &str, candidates: &'a [Candidate]) -> Option<(u8, &'a Candidate)> {
    candidates.iter().map(|c| (score(app, aumid, c), c)).filter(|(s, _)| *s > 0).fold(None, |acc: Option<(u8, &Candidate)>, (s, c)| match acc {
        Some((bs, _)) if bs >= s => acc,
        _ => Some((s, c)),
    })
}

fn candidates() -> Vec<Candidate> {
    super::winwatch::items()
        .into_iter()
        .map(|i| {
            let (exe, aumid) = super::winwatch::source(&i.key).unwrap_or_default();
            Candidate { key: i.key, name: i.name, exe, aumid }
        })
        .collect()
}

/// Bildirimi gönderen uygulamanın açık pencereleri. Yalnız kimliği ya da adı tam uyan: benzer addaki başka bir
/// uygulama öne getirilmesin.
pub fn windows_of(app: &str, aumid: &str) -> Vec<u64> {
    let all = candidates();
    let key = best(app, aumid, &all).filter(|(s, _)| *s >= 3).map(|(_, c)| c.key.clone());
    key.and_then(|k| super::winwatch::item(&k)).map(|i| i.windows).unwrap_or_default()
}

/// Düğme anahtarı → bildirim sayısı. `notifs`: (uygulama adı, AUMID). Eşit puanda listedeki ilk düğme.
pub fn counts(notifs: &[(String, String)], candidates: &[Candidate]) -> HashMap<String, u32> {
    let mut out: HashMap<String, u32> = HashMap::new();
    for (app, aumid) in notifs {
        if let Some((_, c)) = best(app, aumid, candidates) {
            *out.entry(c.key.clone()).or_default() += 1;
        }
    }
    out
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Badges {
    /// Abonelik var mı (yoksa arayüz seyrek yoklar).
    pub live: bool,
    /// Düğme anahtarı → sayı (sıfırlar yok).
    pub counts: HashMap<String, u32>,
}

/// Dock düğmelerinin rozet sayıları. Dock kapalıysa ya da izin yoksa boş.
#[tauri::command]
pub async fn dock_badges(app: AppHandle) -> Result<Badges, String> {
    if !super::current_prefs(&app).enabled {
        return Ok(Badges::default());
    }
    tauri::async_runtime::spawn_blocking(|| {
        let Ok(list) = notifs::list() else { return Badges { live: live(), counts: HashMap::new() } };
        let pairs: Vec<(String, String)> = list.into_iter().map(|n| (n.app, n.aumid)).collect();
        Badges { live: live(), counts: counts(&pairs, &candidates()) }
    })
    .await
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(key: &str, name: &str, exe: &str, aumid: Option<&str>) -> Candidate {
        Candidate { key: key.into(), name: name.into(), exe: exe.into(), aumid: aumid.map(Into::into) }
    }

    fn n(app: &str, aumid: &str) -> (String, String) {
        (app.into(), aumid.into())
    }

    #[test]
    fn adlar_normalize_edilir() {
        assert_eq!(words("WhatsApp.Root"), ["whatsapp", "root"]);
        assert_eq!(meaningful("Microsoft Teams (iş)"), ["teams", "iş"]);
        assert_eq!(compact("ms-teams"), "msteams");
        assert_eq!(package_name("5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"), "WhatsAppDesktop");
        assert_eq!(file_stem(r"C:\Program Files\Discord\app-1.0\Discord.exe"), "Discord");
    }

    #[test]
    fn eslesme_puanlari() {
        let wa = cand("app:wa", "WhatsApp.Root", r"C:\Program Files\WindowsApps\x\WhatsApp.Root.exe", Some("5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"));
        assert_eq!(score("WhatsApp", "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App", &wa), 4);
        assert_eq!(score("WhatsApp", "", &wa), 2);
        let teams = cand("pin:t", "Teams", "", None);
        assert_eq!(score("Microsoft Teams", "", &teams), 2);
        let chrome = cand("exe:chrome", "chrome", r"C:\Google\Chrome\chrome.exe", None);
        assert_eq!(score("Google Chrome", "", &chrome), 2);
        assert_eq!(score("Chrome", "", &chrome), 3);
        // Genel sözcük tek başına eşleşmez.
        let edge = cand("exe:edge", "Microsoft Edge", "", None);
        assert_eq!(score("Microsoft Teams", "", &edge), 0);
        assert_eq!(score("Microsoft", "", &edge), 0);
        // Kısa adlar ve boşlar eşleşmez.
        assert_eq!(score("X", "", &cand("k", "X", "", None)), 0);
        assert_eq!(score("Discord", "", &cand("k", "", "", None)), 0);
        // Baş eşleşmesi: en az 4 harf.
        assert_eq!(score("Spotify", "", &cand("k", "SpotifyLauncher", "", None)), 1);
        assert_eq!(score("Code", "", &cand("k", "Codex", "", None)), 1);
        assert_eq!(score("Cod", "", &cand("k", "Codex", "", None)), 0);
    }

    #[test]
    fn sayilar_en_iyi_dugmeye() {
        let cands = [
            cand("pin:outlook", "Outlook", "", None),
            cand("exe:discord", "Discord", r"C:\d\Discord.exe", None),
            cand("app:wa", "WhatsApp.Root", "", Some("WA!App")),
        ];
        let list = [
            n("Microsoft Outlook", ""),
            n("Outlook", ""),
            n("Discord", ""),
            n("WhatsApp", "WA!App"),
            n("WhatsApp", "WA!App"),
            n("Ayarlar", ""),
        ];
        let c = counts(&list, &cands);
        assert_eq!(c.get("pin:outlook"), Some(&2));
        assert_eq!(c.get("exe:discord"), Some(&1));
        assert_eq!(c.get("app:wa"), Some(&2));
        assert_eq!(c.len(), 3);
        // Kesin kimlik ad benzerliğini yener.
        let two = [cand("a", "WhatsApp", "", None), cand("b", "Başka", "", Some("WA!App"))];
        assert_eq!(counts(&[n("WhatsApp", "WA!App")], &two).get("b"), Some(&1));
        assert!(counts(&[], &cands).is_empty());
    }
}
