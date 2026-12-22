//! Defter: Zody'nin işlerinin hafızası (plan v2 §3.3). `%LOCALAPPDATA%\Zodyvel\defter\` altında
//! `index.dat` (yalnız başlık/durum/zaman) ve iş başına `<id>.dat` (istek + sonuç); hepsi DPAPI ile şifreli
//! (`crate::store`). Düz metin hiçbir yerde yok. Sırlar diske yazmadan önce maskelenir (`mask`).
//! Saklama: kullanıcı silene kadar; 90 günden eski, sabitlenmemiş işler arşive alınır (silinmez).

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::level::{Effort, Level, Model};
use crate::store::{self, Kind, Read};

const INDEX: Kind = Kind { magic: b"ZVD1", entropy: b"Zodyvel.defter.index.v1" };
const DETAIL: Kind = Kind { magic: b"ZVD2", entropy: b"Zodyvel.defter.job.v1" };
/// Sonuç metninin üst sınırı (karakter).
pub const RESULT_MAX: usize = 60_000;
/// Arşive alma eşiği.
pub const ARCHIVE_AFTER_MS: u64 = 90 * 24 * 3600 * 1000;
/// Dizinde en çok bu kadar iş; aşılırsa en eski arşivli (sabitlenmemiş) olanlar silinir.
const KEEP_MAX: usize = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Queued,
    Running,
    Done,
    Failed,
    Stopped,
    /// Uygulama kapanırken çalışıyordu ya da sıradaydı.
    Interrupted,
    /// J7: limit açılınca başlayacak (`Meta::wait_until`). Uygulama kapanıp açılınca da bekler.
    Waiting,
}

impl State {
    pub fn active(self) -> bool {
        matches!(self, State::Queued | State::Running | State::Waiting)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    pub id: u64,
    pub title: String,
    pub level: Level,
    pub model: Model,
    pub effort: Effort,
    pub state: State,
    pub created: u64,
    #[serde(default)]
    pub started: Option<u64>,
    #[serde(default)]
    pub ended: Option<u64>,
    /// Klasörün yalnız son parçası (Oku/Çalış).
    #[serde(default)]
    pub folder_name: Option<String>,
    #[serde(default)]
    pub parent: Option<u64>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub archived: bool,
    /// Sonucu kullanıcı açtı (İşlerim şeridinden düşer).
    #[serde(default)]
    pub seen: bool,
    #[serde(default)]
    pub turns: u32,
    /// Kısa hata cümlesi (içerik yok).
    #[serde(default)]
    pub error: Option<String>,
    /// İşe eklenen dış veri (J3), ör. "GitHub · sahip/ad forkları".
    #[serde(default)]
    pub source: Option<String>,
    /// J4: sonuçta dikkat isteyen bir şey var (ör. şüpheli fork).
    #[serde(default)]
    pub warn: bool,
    /// J4: sonucun tek cümlelik özeti (çentik notu), ör. "14 forkun 3'ü işe yarar görünüyor."
    #[serde(default)]
    pub note: Option<String>,
    /// J6: sonuçtaki "Sıradaki adım" (Defter'de "Yapılacaklara ekle").
    #[serde(default)]
    pub next: Option<String>,
    /// J7: istenen hesap (0 otomatik: daha boş olan, 1 ya da 2).
    #[serde(default)]
    pub account: u8,
    /// J7: limit koruması: hesap eşik üstündeyse iş başlamaz, limit açılınca başlar (zamanlı ve "limit açılınca" işler).
    #[serde(default)]
    pub guard: bool,
    /// J7: limit bekleyişinin biteceği an (ms).
    #[serde(default)]
    pub wait_until: Option<u64>,
    /// J7: işi başlatan kayıtlı iş (zamanlayıcı aynı kaydı ikinci kez sıraya koymaz).
    #[serde(default)]
    pub saved: Option<u64>,
    /// S2: iş cümlesi sesle geldi (Başlat'a yine fareyle basıldı).
    #[serde(default)]
    pub voice: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    pub prompt: String,
    #[serde(default)]
    pub folder: Option<String>,
    #[serde(default)]
    pub result: String,
    /// İş başlarken toplanacak GitHub verisi (J3; veri saklanmaz, her çalışmada yeniden okunur).
    #[serde(default)]
    pub github: Option<crate::sources::github::zody::Feed>,
    /// J4: fork analizinin yapılandırılmış sonucu (fark metni saklanmaz).
    #[serde(default)]
    pub forks: Option<super::forks::ForkReport>,
    /// J5: seçilen forkları ayrı dalda hazırlama planı.
    #[serde(default)]
    pub merge: Option<super::merge::MergePlan>,
    /// J5: hazırlığın sonucu ve karar aşaması (Ana dala alındı, PR, Vazgeçildi).
    #[serde(default)]
    pub merge_out: Option<super::merge::MergeOut>,
}

pub struct Defter {
    dir: PathBuf,
}

impl Defter {
    pub fn new(dir: PathBuf) -> Self {
        Defter { dir }
    }

    fn index_path(&self) -> PathBuf {
        self.dir.join("index.dat")
    }

    fn detail_path(&self, id: u64) -> PathBuf {
        self.dir.join(format!("{id}.dat"))
    }

    /// Dizini okur. Açılamayan dizin kenara alınır, boş başlanır (veri silinmez).
    pub fn load(&self) -> Vec<Meta> {
        match store::read::<Vec<Meta>>(INDEX, &self.index_path()) {
            Read::Ok(list) => list,
            Read::Missing => Vec::new(),
            Read::Bad => {
                store::set_aside(&self.index_path());
                Vec::new()
            }
        }
    }

    pub fn save(&self, list: &[Meta]) -> Result<(), String> {
        store::write(INDEX, &self.index_path(), list)
    }

    pub fn read_detail(&self, id: u64) -> Option<Detail> {
        match store::read::<Detail>(DETAIL, &self.detail_path(id)) {
            Read::Ok(d) => Some(d),
            _ => None,
        }
    }

    pub fn write_detail(&self, id: u64, detail: &Detail) -> Result<(), String> {
        let clean = Detail { prompt: mask(&detail.prompt), result: mask(&cut(&detail.result, RESULT_MAX)), ..detail.clone() };
        store::write(DETAIL, &self.detail_path(id), &clean)
    }

    pub fn remove_detail(&self, id: u64) {
        let _ = fs::remove_file(self.detail_path(id));
    }

    /// Dizinde olmayan iş dosyalarını (yarım silme, eski kalıntı) temizler.
    pub fn sweep(&self, list: &[Meta]) {
        for entry in fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let Some(stem) = name.to_str().and_then(|n| n.strip_suffix(".dat")) else { continue };
            if let Ok(id) = stem.parse::<u64>()
                && !list.iter().any(|m| m.id == id)
            {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

/// Açılışta: yarıda kalanları işaretler, eskileri arşive alır, fazlayı budar. Değişti mi?
pub fn tidy(list: &mut Vec<Meta>, now: u64, removed: &mut Vec<u64>) -> bool {
    let mut changed = false;
    for m in list.iter_mut() {
        // Limit bekleyen iş kapanıştan etkilenmez; zamanlayıcı açılışta yeniden kurar.
        if matches!(m.state, State::Queued | State::Running) {
            m.state = State::Interrupted;
            m.ended = Some(now);
            m.seen = false;
            changed = true;
        }
        if !m.pinned && !m.archived && now.saturating_sub(m.ended.unwrap_or(m.created)) > ARCHIVE_AFTER_MS {
            m.archived = true;
            changed = true;
        }
    }
    while list.len() > KEEP_MAX {
        let Some(i) = list.iter().enumerate().filter(|(_, m)| m.archived && !m.pinned).min_by_key(|(_, m)| m.created).map(|(i, _)| i) else { break };
        removed.push(list.remove(i).id);
        changed = true;
    }
    changed
}

/// İsteğin ilk satırından kısa başlık.
pub fn title_of(prompt: &str) -> String {
    let line = prompt.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default();
    let masked = mask(line);
    if masked.chars().count() > 60 { format!("{}…", masked.chars().take(59).collect::<String>()) } else { masked }
}

fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max { text.to_owned() } else { format!("{}\n\n…(kısaltıldı)", text.chars().take(max).collect::<String>()) }
}

/// Gizli anahtar benzeri değerleri `«gizli»` yapar: bilinen önekler (GitHub, AI sağlayıcısı, OpenAI, Slack, AWS,
/// Google) ve `password=`/`token:` gibi atamaların değeri. Fazla maskelemek eksikten iyidir.
pub fn mask(text: &str) -> String {
    const PREFIXES: &[&str] = &["ghp_", "gho_", "ghu_", "ghs_", "ghr_", "github_pat_", "sk-ant-", "sk-proj-", "sk-", "xoxb-", "xoxp-", "AKIA", "AIza"];
    const KEYS: &[&str] = &["password", "passwd", "parola", "şifre", "secret", "token", "api_key", "apikey", "api-key"];
    let mut out = String::with_capacity(text.len());
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let lower = line.to_lowercase();
        let assign = KEYS.iter().find_map(|k| {
            let at = lower.find(k)?;
            let rest = &lower[at + k.len()..];
            let off = rest.find(['=', ':'])?;
            rest[..off].trim().is_empty().then_some(at + k.len() + off + 1)
        });
        let line = match assign {
            Some(cut) if line.is_char_boundary(cut) && line[cut..].trim().len() >= 6 => format!("{} «gizli»", &line[..cut]),
            _ => line.to_owned(),
        };
        let words: Vec<String> = line
            .split(' ')
            .map(|w| {
                let core = w.trim_matches(|c: char| "\"'`()[]{}<>,;".contains(c));
                if core.len() >= 16 && PREFIXES.iter().any(|p| core.starts_with(p)) { w.replace(core, "«gizli»") } else { w.to_owned() }
            })
            .collect();
        out.push_str(&words.join(" "));
    }
    out
}

/// Klasör yolunun son parçası (kayda tam yol yerine bu da yazılır).
pub fn folder_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta(id: u64, state: State, created: u64) -> Meta {
        Meta {
            id,
            title: format!("iş {id}"),
            level: Level::Yaz,
            model: Model::Sonnet,
            effort: Effort::Medium,
            state,
            created,
            started: None,
            ended: None,
            folder_name: None,
            parent: None,
            pinned: false,
            archived: false,
            seen: true,
            turns: 0,
            error: None,
            source: None,
            warn: false,
            note: None,
            next: None,
            account: 0,
            guard: false,
            wait_until: None,
            saved: None,
            voice: false,
        }
    }

    #[test]
    fn index_and_detail_are_encrypted_and_masked() {
        let dir = std::env::temp_dir().join(format!("zodyvel-defter-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let d = Defter::new(dir.clone());
        d.save(&[meta(1, State::Done, 5)]).unwrap();
        d.write_detail(1, &Detail { prompt: "Gizli rapor yaz".into(), folder: None, result: "token ghp_abcdefghijklmnopqrstuvwx bulundu".into(), ..Default::default() }).unwrap();
        for f in ["index.dat", "1.dat"] {
            let raw = fs::read(dir.join(f)).unwrap();
            assert!(!raw.windows(5).any(|w| w == b"Gizli" || w == b"rapor"), "{f} düz metin");
        }
        assert_eq!(d.load(), vec![meta(1, State::Done, 5)]);
        let back = d.read_detail(1).unwrap();
        assert!(!back.result.contains("ghp_abc") && back.result.contains("«gizli»"));
        fs::write(dir.join("99.dat"), b"x").unwrap();
        d.sweep(&d.load());
        assert!(!dir.join("99.dat").exists() && dir.join("1.dat").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tidy_interrupts_active_and_archives_old() {
        let now = ARCHIVE_AFTER_MS * 2;
        let mut list = vec![meta(1, State::Running, now - 10), meta(2, State::Queued, now - 5), meta(3, State::Done, 1), meta(4, State::Done, 1)];
        list[3].pinned = true;
        let mut removed = Vec::new();
        assert!(tidy(&mut list, now, &mut removed));
        assert_eq!(list[0].state, State::Interrupted);
        assert_eq!(list[1].state, State::Interrupted);
        assert!(!list[0].seen, "yarıda kalan şeritte görünür");
        assert!(list[2].archived && !list[3].archived, "sabitlenen arşive girmez");
        assert!(removed.is_empty());
        assert!(!tidy(&mut list, now, &mut removed), "ikinci kez değişiklik yok");
        let mut waiting = vec![meta(5, State::Waiting, now - 5)];
        assert!(!tidy(&mut waiting, now, &mut removed));
        assert_eq!(waiting[0].state, State::Waiting, "J7: limit bekleyen iş açılışta da bekler");
    }

    #[test]
    fn masks_secrets_and_makes_short_titles() {
        assert_eq!(mask("password = hunter22xyz"), "password = «gizli»");
        assert_eq!(mask("API_KEY: sk-ant-api03-aaaaaaaaaaaa"), "API_KEY: «gizli»");
        assert_eq!(mask("bak `github_pat_11ABCDEFGHIJKLMNOP` lütfen"), "bak `«gizli»` lütfen");
        assert_eq!(mask("token sayısı arttı"), "token sayısı arttı");
        assert_eq!(mask("kısa sk-1"), "kısa sk-1");
        assert_eq!(title_of("\n  Haftalık rapor yaz\nayrıntı"), "Haftalık rapor yaz");
        assert_eq!(title_of(&"a".repeat(80)).chars().count(), 60);
    }
}
