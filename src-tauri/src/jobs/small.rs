//! Küçük işler (plan v2 J6, §3.5): sonuçtan "sıradaki adım" çıkarma (yapılacak çipi) ve cümleyle kaydedilen
//! iş şablonları ("bunu her pazartesi yap").
//!
//! - Kayıtlı işler Defter klasöründe **DPAPI ile şifreli** `sablonlar.dat` (istek cümlesi düz metin durmaz).
//! - Kayıt yalnız sohbetteki onay kartının "Kaydet" düğmesiyle; silme Ayarlar → Zody'nin işleri'nden.
//! - Zamanı (gün + saat) kaydedilir; zamanında kendiliğinden başlatma J7 zamanlayıcısının işi (`jobs/sched.rs`).
//!   Kayıt zaten kullanıcının onay kartıyla yapıldı; zamanlı iş yalnız Yaz seviyesinde (araçsız) çalışır.
//! - Log'a yalnız sayı (kayıt adedi); ad ve istek yazılmaz.

use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use super::defter::mask;
use super::level::{Effort, Model};
use crate::lang::{tr, trf};
use crate::sources::github::zody::{Feed, valid_repo};
use crate::store::{self, Kind, Read};

const SAVED: Kind = Kind { magic: b"ZVD3", entropy: b"Zodyvel.defter.saved.v1" };
/// En çok bu kadar kayıtlı iş.
pub const SAVED_MAX: usize = 20;
const NAME_MAX: usize = 40;
const ASK_MAX: usize = 500;
const NEXT_MAX: usize = 120;
/// Bilinen şablonlar (`lib/job-match.ts` `TemplateId`). Fork ekleme (Çalış) kaydedilemez: her seferinde onay ister.
const TEMPLATES: [&str; 5] = ["forks", "issues", "pulls", "report", "free"];

/// "Sıradaki adım" yazımları.
const KEYS: [&str; 3] = ["sıradaki adım", "siradaki adim", "sonraki adım"];

/// Sonuçtan "Sıradaki adım: …" satırı (son geçen). Markdown süsü atılır, sırlar maskelenir, kısaltılır.
pub fn next_step(result: &str) -> Option<String> {
    let lines: Vec<&str> = result.lines().collect();
    // Seçili dildeki yazımı da tanınır (`lang::prompt` yapay zekâdan bunu ister).
    let shown = tr("Sıradaki adım").to_lowercase();
    let strip = |l: &str| l.trim().trim_start_matches(['#', '>', '-', '*', ' ', '•']).replace("**", "").replace("__", "").trim().to_owned();
    for (i, raw) in lines.iter().enumerate().rev() {
        let line = strip(raw);
        // Karakterle karşılaştır: küçük harfe çevirme Türkçe harflerde uzunluğu değiştirebilir.
        let head = |k: &&str| line.chars().take(k.chars().count()).collect::<String>().to_lowercase() == **k;
        let Some(n) = KEYS.iter().copied().chain([shown.as_str()]).find(head).map(|k| k.chars().count()) else {
            continue;
        };
        let tail: String = line.chars().skip(n).collect();
        let tail = tail.trim_start_matches([':', '-', '–', '—', ' ']).trim();
        let text = if tail.is_empty() { lines.get(i + 1..).into_iter().flatten().map(|l| strip(l)).find(|l| !l.is_empty()).unwrap_or_default() } else { tail.to_owned() };
        let text = mask(text.trim_matches(['"', '“', '”', ' ']));
        if text.chars().count() < 3 {
            return None;
        }
        return Some(if text.chars().count() > NEXT_MAX { format!("{}…", text.chars().take(NEXT_MAX - 1).collect::<String>()) } else { text });
    }
    None
}

/// Kayıtlı işin zamanı: `days` bit 0 = Pazartesi … bit 6 = Pazar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct When {
    pub days: u8,
    pub hour: u8,
    pub minute: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Saved {
    #[serde(default)]
    pub id: u64,
    pub name: String,
    pub template: String,
    pub ask: String,
    #[serde(default)]
    pub repo: String,
    pub model: Model,
    pub effort: Effort,
    #[serde(default)]
    pub when: Option<When>,
    #[serde(default)]
    pub created: u64,
    /// J7: zamanlayıcının bu kaydı son başlattığı an (ms; kaçırılan iş açılışta bir kez).
    #[serde(default)]
    pub last_run: u64,
}

/// Şablon talimatları (`lib/job-match.ts` `TEMPLATES[..].brief` ile aynı; test iki tarafı karşılaştırır).
const BRIEFS: [(&str, &str); 4] = [
    ("forks", "Forkları önem (işe yarar mı) ve güvenlik riski açısından değerlendir."),
    ("issues", "Ekteki açık issue'ları kısa bir listede özetle: her biri tek satır (ne istiyor, ne kadar acil). Benzerleri grupla. En sona tek satır yaz: \"Sıradaki adım: …\" (tek, somut bir iş)."),
    ("pulls", "Ekteki açık PR'ları kısa bir listede özetle: her biri tek satır (ne değiştiriyor, hazır mı, risk var mı). En sona tek satır yaz: \"Sıradaki adım: …\" (tek, somut bir iş)."),
    ("report", "Ekteki depo listesinden kısa bir durum raporu yaz: hangi depo canlı, nerede bekleyen iş (açık issue/PR, fork) var. Kısa tut, en sona tek satır yaz: \"Sıradaki adım: …\" (tek, somut bir iş)."),
];

/// J7: kayıtlı işin `jobs_start` karşılığı (`lib/job-match.ts` `jobRequest` ile aynı kural): istem ve GitHub verisi.
pub fn request(s: &Saved) -> Result<(String, Option<Feed>), String> {
    let feed = match s.template.as_str() {
        "free" => None,
        "report" => Some(Feed::Repos),
        "forks" if s.repo == "*" => Some(Feed::AllForks),
        _ if !valid_repo(&s.repo) => return Err(tr("Kayıtlı işin deposu yok.").into()),
        "forks" => Some(Feed::Forks { repo: s.repo.clone() }),
        "issues" => Some(Feed::Issues { repo: s.repo.clone() }),
        "pulls" => Some(Feed::Pulls { repo: s.repo.clone() }),
        _ => return Err(tr("Bu iş kaydedilemez.").into()),
    };
    let brief = BRIEFS.iter().find(|(t, _)| *t == s.template).map(|(_, b)| *b);
    Ok((brief.map_or_else(|| s.ask.clone(), |b| format!("{}

{b}", s.ask)), feed))
}

fn tidy(text: &str, max: usize) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).take(max).collect()
}

/// Gelen kaydı temizler ve doğrular.
pub fn check(mut s: Saved) -> Result<Saved, String> {
    s.name = tidy(&s.name, NAME_MAX);
    s.ask = mask(&tidy(&s.ask, ASK_MAX));
    s.repo = s.repo.trim().to_owned();
    if s.name.chars().count() < 2 {
        return Err(tr("Kayda kısa bir ad ver.").into());
    }
    if s.ask.chars().count() < 4 {
        return Err(tr("Kaydedilecek iş boş.").into());
    }
    if !TEMPLATES.contains(&s.template.as_str()) {
        return Err(tr("Bu iş kaydedilemez.").into());
    }
    if !(s.repo.is_empty() || s.repo == "*" && s.template == "forks" || valid_repo(&s.repo)) {
        return Err(tr("Geçersiz depo adı.").into());
    }
    if let Some(w) = s.when
        && (w.days == 0 || w.days > 0x7f || w.hour > 23 || w.minute > 59)
    {
        return Err(tr("Zaman anlaşılmadı.").into());
    }
    Ok(s)
}

/// Aynı adlı kayıt (büyük/küçük harf fark etmez) güncellenir; yoksa eklenir. Sınır aşılırsa hata.
pub fn upsert(list: &mut Vec<Saved>, mut s: Saved, now: u64) -> Result<u64, String> {
    if let Some(old) = list.iter_mut().find(|o| o.name.to_lowercase() == s.name.to_lowercase()) {
        s.id = old.id;
        s.created = old.created;
        *old = s;
        return Ok(old.id);
    }
    if list.len() >= SAVED_MAX {
        return Err(trf!("En çok {0} iş kaydedebilirim; önce birini sil.", SAVED_MAX));
    }
    s.id = list.iter().map(|o| o.id).max().unwrap_or(0) + 1;
    s.created = now;
    let id = s.id;
    list.push(s);
    Ok(id)
}

static LOCK: Mutex<()> = Mutex::new(());

fn path() -> std::path::PathBuf {
    crate::debuglog::dir().join("defter").join("sablonlar.dat")
}

fn load() -> Vec<Saved> {
    match store::read::<Vec<Saved>>(SAVED, &path()) {
        Read::Ok(list) => list,
        Read::Missing => Vec::new(),
        Read::Bad => {
            store::set_aside(&path());
            Vec::new()
        }
    }
}

fn save(app: &AppHandle, list: &[Saved]) -> Result<(), String> {
    if let Some(dir) = path().parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    store::write(SAVED, &path(), list).map_err(|_| tr("Kayıt yazılamadı.").to_owned())?;
    let _ = app.emit("jobs-saved-changed", list);
    Ok(())
}

/// J7: zamanı gelen (ya da uygulama kapalıyken kaçırılan, en çok bir kez) kayıtları işaretleyip döndürür;
/// ayrıca bir sonraki zamanı (ms) verir. Zamanlı kayıt yoksa `(boş, None)`.
pub(super) fn take_due(app: &AppHandle, clock: &super::sched::Clock) -> (Vec<Saved>, Option<u64>) {
    let _g = LOCK.lock().unwrap_or_else(|p| p.into_inner());
    if !path().exists() {
        return (Vec::new(), None);
    }
    let mut list = load();
    let mut due = Vec::new();
    for s in list.iter_mut() {
        let Some(w) = s.when else { continue };
        if clock.is_due(w, s.last_run.max(s.created)) {
            s.last_run = clock.now;
            due.push(s.clone());
        }
    }
    let next = list.iter().filter_map(|s| s.when).map(|w| clock.next(w)).min();
    if !due.is_empty() && save(app, &list).is_err() {
        // Yazılamadıysa başlatma: yoksa her uyanışta yeniden başlardı.
        return (Vec::new(), next);
    }
    (due, next)
}

#[tauri::command]
pub fn jobs_saved_list() -> Vec<Saved> {
    let _g = LOCK.lock().unwrap_or_else(|p| p.into_inner());
    load()
}

/// Sohbetteki kaydetme kartının "Kaydet" düğmesi.
#[tauri::command]
pub fn jobs_saved_save(app: AppHandle, item: Saved) -> Result<u64, String> {
    let item = check(item)?;
    let _g = LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut list = load();
    let id = upsert(&mut list, item, super::now_ms())?;
    save(&app, &list)?;
    super::sched::kick(&app);
    crate::debuglog::line(format!("isler: kayıtlı iş yazıldı ({} kayıt)", list.len()));
    Ok(id)
}

#[tauri::command]
pub fn jobs_saved_remove(app: AppHandle, id: u64) -> Result<(), String> {
    let _g = LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let mut list = load();
    let before = list.len();
    list.retain(|s| s.id != id);
    if list.len() != before {
        save(&app, &list)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str) -> Saved {
        Saved { id: 0, name: name.into(), template: "report".into(), ask: "projelerimin durum raporu".into(), repo: String::new(), model: Model::Sonnet, effort: Effort::Low, when: None, created: 0, last_run: 0 }
    }

    #[test]
    fn briefs_match_ui_and_requests_build() {
        let ts = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../src/lib/job-match.ts")).unwrap();
        for (t, b) in BRIEFS {
            assert!(ts.contains(b) || ts.contains(&b.replace('"', "\\\"")), "{t} talimatı arayüzle aynı değil");
        }
        let (p, f) = request(&item("r")).unwrap();
        assert!(p.starts_with("projelerimin durum raporu

Ekteki depo") && f == Some(Feed::Repos));
        assert_eq!(request(&Saved { template: "free".into(), ..item("r") }).unwrap(), ("projelerimin durum raporu".into(), None));
        assert_eq!(request(&Saved { template: "forks".into(), repo: "*".into(), ..item("r") }).unwrap().1, Some(Feed::AllForks));
        assert_eq!(request(&Saved { template: "issues".into(), repo: "a/b".into(), ..item("r") }).unwrap().1, Some(Feed::Issues { repo: "a/b".into() }));
        assert!(request(&Saved { template: "pulls".into(), ..item("r") }).is_err());
        assert!(request(&Saved { template: "merge".into(), repo: "a/b".into(), ..item("r") }).is_err());
    }

    #[test]
    fn next_step_found() {
        assert_eq!(next_step("- #12 giriş hatası\n\n**Sıradaki adım:** #12'yi düzelt"), Some("#12'yi düzelt".into()));
        assert_eq!(next_step("rapor\nSıradaki Adım - README'yi güncelle."), Some("README'yi güncelle.".into()));
        assert_eq!(next_step("Sonraki adım: testleri yaz"), Some("testleri yaz".into()));
        assert_eq!(next_step("## Sıradaki adım\n\n- CI'yı onar\n"), Some("CI'yı onar".into()));
        assert_eq!(next_step("ilk\nSıradaki adım: a1\nSıradaki adım: \"son\""), Some("son".into()));
        assert_eq!(next_step("hiç yok"), None);
        assert_eq!(next_step("Sıradaki adım:"), None);
        let long = format!("Sıradaki adım: {}", "x".repeat(300));
        assert_eq!(next_step(&long).unwrap().chars().count(), NEXT_MAX);
        assert!(!next_step("Sıradaki adım: token ghp_ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 sil").unwrap().contains("ghp_ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"));
    }

    #[test]
    fn saved_checked() {
        assert!(check(item("Haftalık rapor")).is_ok());
        assert!(check(item("x")).is_err());
        assert!(check(Saved { template: "merge".into(), ..item("ad") }).is_err());
        assert!(check(Saved { repo: "../x".into(), ..item("ad") }).is_err());
        assert!(check(Saved { repo: "*".into(), ..item("ad") }).is_err());
        assert!(check(Saved { repo: "*".into(), template: "forks".into(), ..item("ad") }).is_ok());
        assert!(check(Saved { when: Some(When { days: 0, hour: 9, minute: 0 }), ..item("ad") }).is_err());
        assert!(check(Saved { when: Some(When { days: 1, hour: 24, minute: 0 }), ..item("ad") }).is_err());
        assert!(check(Saved { when: Some(When { days: 0x1f, hour: 9, minute: 30 }), ..item("ad") }).is_ok());
        assert_eq!(check(Saved { name: "  a\n\tb  ".into(), ..item("ad") }).unwrap().name, "a b");
    }

    #[test]
    fn upsert_by_name_and_limit() {
        let mut list = Vec::new();
        assert_eq!(upsert(&mut list, item("Rapor"), 5), Ok(1));
        assert_eq!(upsert(&mut list, item("İkinci"), 6), Ok(2));
        assert_eq!(upsert(&mut list, Saved { effort: Effort::High, ..item("rapor") }, 7), Ok(1));
        assert_eq!(list.len(), 2);
        assert_eq!((list[0].effort, list[0].created), (Effort::High, 5));
        for i in 0..SAVED_MAX - 2 {
            upsert(&mut list, item(&format!("k{i}")), 8).unwrap();
        }
        assert!(upsert(&mut list, item("fazla"), 9).is_err());
    }
}
