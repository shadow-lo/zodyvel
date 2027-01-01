//! Çember menünün içeriği değişen dilimleri: Oturumlar, Projeler, İstemler.
//!
//! - Menü açıldıktan sonra bir kez okunur (`build`) ve menü kapanınca bellekten bırakılır; kapalıyken hiçbir şey çalışmaz.
//! - Menü açıkken sıra değişmez: oturumların yalnız durum noktası yenilenir (`Live::changed`).
//! - Arayüze ad, durum ve bu açılışa özel kimlik gider; oturum kimliği ve istemin metni burada kalır.
//! - Menüden onay ya da ret verilmez: oturum seçmek yalnız penceresini ya da adadaki kartını öne getirir.

use std::cmp::Reverse;
use std::collections::HashSet;
use std::sync::Arc;

use ring_core::list::MAX_SUB;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::agents::{self, AgentHub, Brief, Tone};
use crate::lang::{key, tr, trf};
use crate::settings::{self, Settings};
use crate::start::{self, ProjectApps, blocking};
use crate::{island, shelf};

pub const ASK: &str = "ask";
pub const SESSIONS: &str = "sessions";
pub const PROJECTS: &str = "projects";
pub const PROMPTS: &str = "prompts";
/// Ayarlar penceresi (Denetim Merkezi).
pub const CONTROL: &str = "control";

/// İçini Zodyvel'in doldurduğu dilim: yalnız ilk halkada durur. Ötekiler seçilince bir şey açar.
pub fn fills(action: &str) -> bool {
    matches!(action, SESSIONS | PROJECTS | PROMPTS)
}

const MAX_NAME: usize = 40;

/// Kokpit'in Bağlam sayfasındaki istemler (src/lib/cockpit.ts `PROMPTS`; aynı oldukları tests/cember.test.ts'te
/// denetlenir): menüde görünen ad ve panoya giden metin.
const PROMPT_LIST: [(&str, &str); 4] = [
    (key("Testleri çalıştır"), key("Testleri çalıştır, kırılanı düzelt")),
    (key("Hatayı çöz"), key("Bu hatayı açıkla ve çöz")),
    (key("Değişiklik özeti"), key("Değişiklikleri özetle, commit mesajı yaz")),
    (key("Devam et"), key("Kaldığın yerden devam et")),
];
const _: () = assert!(PROMPT_LIST.len() <= MAX_SUB);

/// Bu ayarlarda görünen işlevler. Kapalı modülün dilimi yoktur ve verisi okunmaz.
pub fn offered(s: &Settings) -> Vec<&'static str> {
    let ai = s.widget_on(crate::parts::Part::Agents);
    [(ASK, s.features.ask_bar), (SESSIONS, ai), (PROJECTS, ai && s.start.enabled), (PROMPTS, ai), (CONTROL, true)].into_iter().filter(|(_, on)| *on).map(|(name, _)| name).collect()
}

/// Durum noktası (src/ring/types.ts `RingStatus`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Dot {
    Wait,
    Work,
    Rest,
    Done,
    Error,
}

impl From<Tone> for Dot {
    fn from(tone: Tone) -> Self {
        match tone {
            Tone::Approval => Self::Wait,
            Tone::Working => Self::Work,
            Tone::Answer => Self::Rest,
            Tone::Done => Self::Done,
            Tone::Error => Self::Error,
        }
    }
}

fn tone_note(tone: Tone) -> &'static str {
    match tone {
        Tone::Approval => tr("Onay bekliyor"),
        Tone::Working => tr("Çalışıyor"),
        Tone::Answer => tr("Seni bekliyor"),
        Tone::Done => tr("Bitti"),
        Tone::Error => tr("Hata"),
    }
}

/// Seçilince ne olacağı.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Session(String),
    Project(String),
    /// `PROMPT_LIST`'teki sırası.
    Prompt(usize),
}

/// İkinci halkadaki öğe.
#[derive(Debug, Serialize)]
struct Row {
    id: String,
    name: String,
    note: String,
    icon: &'static str,
    status: Option<Dot>,
}

/// Dilimin kendi yazısı ve noktası.
#[derive(Debug, PartialEq, Eq, Serialize)]
struct Head {
    note: String,
    status: Option<Dot>,
    /// Onay bekleyen oturum sayısı.
    badge: Option<usize>,
}

#[derive(Debug, Serialize)]
struct Category {
    id: String,
    #[serde(flatten)]
    head: Head,
    items: Vec<Row>,
}

#[derive(Debug, Serialize)]
pub struct Content {
    turn: u32,
    categories: Vec<Category>,
}

/// Menü açıkken değişen: Oturumlar dilimleri ve görünen oturumların durumu.
#[derive(Clone, Debug, Serialize)]
pub struct Change {
    turn: u32,
    slices: Vec<String>,
    note: String,
    status: Option<Dot>,
    badge: Option<usize>,
    items: Vec<(String, Option<Dot>, String)>,
}

pub struct Live {
    turn: u32,
    targets: Vec<Target>,
    /// Oturumlar dilimlerinin kimlikleri.
    slices: Vec<String>,
    /// Son gönderilen durum; aynıysa yeniden gönderilmez.
    last: Vec<Option<Tone>>,
    head: Head,
}

impl Live {
    pub fn target(&self, id: &str) -> Option<Target> {
        let (turn, index) = id.strip_prefix("live-")?.split_once('-')?;
        if turn != self.turn.to_string() {
            return None;
        }
        self.targets.get(index.parse::<usize>().ok()?).cloned()
    }

    pub fn changed(&mut self, sessions: &[Brief]) -> Option<Change> {
        if self.slices.is_empty() {
            return None;
        }
        let tones = tones(&self.targets, sessions);
        let head = head(sessions);
        if tones == self.last && head == self.head {
            return None;
        }
        let items = (0..).zip(&self.targets).zip(&tones).filter(|((_, target), _)| matches!(target, Target::Session(_)));
        let items = items.map(|((i, _), tone)| (row_id(self.turn, i), tone.map(Dot::from), tone.map_or(tr("Oturum kapandı"), tone_note).to_owned())).collect();
        let change = Change { turn: self.turn, slices: self.slices.clone(), note: head.note.clone(), status: head.status, badge: head.badge, items };
        self.last = tones;
        self.head = head;
        Some(change)
    }
}

fn row_id(turn: u32, index: usize) -> String {
    format!("live-{turn}-{index}")
}

/// Hedeflerin şimdiki durumu; oturum değilse ya da kapandıysa yok.
fn tones(targets: &[Target], sessions: &[Brief]) -> Vec<Option<Tone>> {
    let one = |target: &Target| match target {
        Target::Session(id) => sessions.iter().find(|s| s.id == *id).map(|s| s.tone),
        _ => None,
    };
    targets.iter().map(one).collect()
}

fn head(sessions: &[Brief]) -> Head {
    let count = |tone| sessions.iter().filter(|s| s.tone == tone).count();
    let (waiting, working) = (count(Tone::Approval), count(Tone::Working));
    if waiting > 0 {
        Head { note: trf!("{0} onay bekliyor", waiting), status: Some(Dot::Wait), badge: Some(waiting) }
    } else if working > 0 {
        Head { note: trf!("{0} oturum çalışıyor", working), status: Some(Dot::Work), badge: None }
    } else if sessions.is_empty() {
        Head { note: tr("Açık oturum yok").into(), status: None, badge: None }
    } else {
        Head { note: trf!("{0} açık oturum", sessions.len()), status: None, badge: None }
    }
}

/// Onay bekleyenler, çalışanlar, sonra en son hareket eden; en çok `MAX_SUB`.
fn order(sessions: &[Brief]) -> Vec<&Brief> {
    let rank = |tone| match tone {
        Tone::Approval => 0,
        Tone::Working => 1,
        _ => 2,
    };
    let mut out: Vec<&Brief> = sessions.iter().collect();
    out.sort_by_key(|s| (rank(s.tone), Reverse(s.last_seen)));
    out.truncate(MAX_SUB);
    out
}

/// Uygulaması seçilmiş projeler: önce açık oturumu olanlar, sonra en son eklenen; en çok `MAX_SUB`.
fn choose<'a>(projects: &'a [ProjectApps], sessions: &[Brief]) -> Vec<&'a ProjectApps> {
    let open: HashSet<&str> = sessions.iter().map(|s| s.project.as_str()).collect();
    let mut out: Vec<&ProjectApps> = projects.iter().filter(|p| !p.apps.is_empty()).rev().collect();
    out.sort_by_key(|p| !open.contains(p.project.as_str()));
    out.truncate(MAX_SUB);
    out
}

fn clip(name: &str) -> String {
    name.chars().filter(|c| !c.is_control()).take(MAX_NAME).collect()
}

/// `slices`: listedeki işlev dilimleri (kimlik ve ad); kapalı modülünkiler zaten listede yoktur.
pub fn build(app: &AppHandle, turn: u32, slices: Vec<(String, String)>) -> (Content, Live) {
    let has = |name: &str| slices.iter().any(|(_, action)| action == name);
    let ai = has(SESSIONS) || has(PROJECTS);
    let sessions = app.try_state::<Arc<AgentHub>>().filter(|_| ai).map(|hub| hub.briefs()).unwrap_or_default();
    let projects = if has(PROJECTS) { settings::current(app).start.projects } else { Vec::new() };
    fill(turn, slices, &sessions, &projects)
}

fn fill(turn: u32, slices: Vec<(String, String)>, sessions: &[Brief], projects: &[ProjectApps]) -> (Content, Live) {
    let mut targets = Vec::new();
    let mut categories = Vec::new();
    let mut own = Vec::new();
    for (id, action) in slices {
        let mut items = Vec::new();
        let mut row = |target, name: &str, note: String, icon, status| {
            items.push(Row { id: row_id(turn, targets.len()), name: clip(name), note, icon, status });
            targets.push(target);
        };
        let quiet = |note| Head { note, status: None, badge: None };
        let head = match action.as_str() {
            SESSIONS => {
                for s in order(sessions) {
                    row(Target::Session(s.id.clone()), &s.name, tone_note(s.tone).into(), "term", Some(s.tone.into()));
                }
                own.push(id.clone());
                head(sessions)
            }
            PROJECTS => {
                let chosen = choose(projects, sessions);
                for p in &chosen {
                    row(Target::Project(p.project.clone()), &p.project, trf!("{0} uygulama açılır", p.apps.len()), "box", None);
                }
                quiet(if chosen.is_empty() { tr("Kayıtlı proje yok").into() } else { trf!("{0} proje", chosen.len()) })
            }
            PROMPTS => {
                for (i, (name, _)) in PROMPT_LIST.iter().enumerate() {
                    row(Target::Prompt(i), tr(name), tr("Panoya kopyalar").into(), "quote", None);
                }
                quiet(tr("Seç, panoya kopyala").into())
            }
            _ => continue,
        };
        categories.push(Category { id, head, items });
    }
    let live = Live { turn, last: tones(&targets, sessions), targets, slices: own, head: head(sessions) };
    (Content { turn, categories }, live)
}

/// Seçileni yapar. Dönen değer: odak menüden önceki pencereye dönsün mü.
pub async fn pick(app: &AppHandle, target: Target) -> Result<bool, String> {
    match target {
        Target::Session(id) => {
            let hub = app.state::<Arc<AgentHub>>();
            if hub.drop_route(&id).is_none() {
                return Err(tr("Bu oturum artık yok.").into());
            }
            // Penceresi bilinmiyor ya da kapanmış: adadaki kartı.
            let found = agents::agents_focus(hub, id.clone()).await.is_ok();
            if !found {
                island::show_session(app, id);
            }
            Ok(!found)
        }
        Target::Project(name) => start::start_project_open(app.clone(), name).await.map(|()| false),
        Target::Prompt(index) => {
            let (_, text) = PROMPT_LIST.get(index).ok_or(tr("Uygulama bulunamadı."))?;
            blocking(|| shelf::copy_text(tr(text))).await?.map_err(|_| tr("Panoya kopyalanamadı."))?;
            let _ = app.emit_to(island::LABEL, "cember://copied", ());
            Ok(true)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::start::Pin;

    fn session(id: &str, tone: Tone, last_seen: u64) -> Brief {
        Brief { id: id.into(), name: format!("ad {id}"), project: format!("p-{id}"), tone, last_seen }
    }

    fn project(name: &str, apps: usize) -> ProjectApps {
        ProjectApps { project: name.into(), apps: (0..apps).map(|i| Pin { id: format!("gizli{i}"), name: "U".into() }).collect() }
    }

    fn slices(names: &[&str]) -> Vec<(String, String)> {
        names.iter().enumerate().map(|(i, name)| (format!("1-{i}"), (*name).to_owned())).collect()
    }

    fn ids<'a>(list: &[&'a Brief]) -> Vec<&'a str> {
        list.iter().map(|s| s.id.as_str()).collect()
    }

    #[test]
    fn waiting_first_then_working_then_latest() {
        let list = [session("a", Tone::Done, 9), session("b", Tone::Working, 1), session("c", Tone::Approval, 2), session("d", Tone::Working, 5), session("e", Tone::Answer, 10)];
        assert_eq!(ids(&order(&list)), ["c", "d", "b", "e", "a"]);
    }

    #[test]
    fn at_most_eight_but_the_badge_counts_all() {
        let list: Vec<Brief> = (0..11).map(|i| session(&i.to_string(), Tone::Approval, i)).collect();
        let (content, _) = fill(1, slices(&[SESSIONS]), &list, &[]);
        assert_eq!(content.categories[0].items.len(), MAX_SUB);
        assert_eq!(content.categories[0].head.badge, Some(11));
        let many: Vec<ProjectApps> = (0..12).map(|i| project(&format!("p{i}"), 1)).collect();
        assert_eq!(choose(&many, &[]).len(), MAX_SUB);
    }

    #[test]
    fn projects_with_an_open_session_come_first() {
        let list = [project("p-a", 1), project("eski", 2), project("bos", 0), project("yeni", 1)];
        let names: Vec<&str> = choose(&list, &[session("a", Tone::Done, 1)]).iter().map(|p| p.project.as_str()).collect();
        assert_eq!(names, ["p-a", "yeni", "eski"]);
    }

    #[test]
    fn only_ids_of_this_opening_are_known() {
        let (content, live) = fill(4, slices(&[SESSIONS, PROJECTS, PROMPTS]), &[session("a", Tone::Done, 1)], &[project("x", 1)]);
        assert_eq!(content.categories[1].items[0].id, "live-4-1");
        assert_eq!(live.target("live-4-0"), Some(Target::Session("a".into())));
        assert_eq!(live.target("live-4-1"), Some(Target::Project("x".into())));
        assert_eq!(live.target("live-4-2"), Some(Target::Prompt(0)));
        for id in ["", "a", "live-", "live-4", "live-3-0", "live-4-6", "live-4--1", "live-4-0-0", "1-0", "live-4-a"] {
            assert_eq!(live.target(id), None, "{id}");
        }
    }

    #[test]
    fn ids_and_prompt_texts_stay_here() {
        let (content, _) = fill(1, slices(&[SESSIONS, PROJECTS, PROMPTS]), &[session("claude:sakli", Tone::Done, 1)], &[project("x", 1)]);
        let json = serde_json::to_string(&content).unwrap().replace("ad claude:sakli", "");
        for secret in ["sakli", "gizli", "kırılanı", "commit"] {
            assert!(!json.contains(secret), "{secret}");
        }
    }

    #[test]
    fn empty_categories_say_so() {
        let (content, _) = fill(1, slices(&[SESSIONS, PROJECTS]), &[], &[]);
        let notes: Vec<&str> = content.categories.iter().map(|c| c.head.note.as_str()).collect();
        assert_eq!(notes, ["Açık oturum yok", "Kayıtlı proje yok"]);
        assert!(content.categories.iter().all(|c| c.items.is_empty() && c.head.status.is_none()));
    }

    #[test]
    fn open_menu_updates_dots_and_never_moves_slices() {
        let before = [session("a", Tone::Working, 5), session("b", Tone::Working, 1)];
        let (_, mut live) = fill(1, slices(&[SESSIONS, PROMPTS]), &before, &[]);
        assert!(live.changed(&before).is_none());
        // b onaya düştü, a kapandı, c yeni açıldı: sıra aynı, c görünmez.
        let after = [session("c", Tone::Working, 9), session("b", Tone::Approval, 8)];
        let change = live.changed(&after).unwrap();
        assert_eq!((change.slices.clone(), change.badge), (vec!["1-0".to_owned()], Some(1)));
        assert_eq!(change.items.iter().map(|(id, dot, _)| (id.as_str(), *dot)).collect::<Vec<_>>(), [("live-1-0", None), ("live-1-1", Some(Dot::Wait))]);
        assert!(live.changed(&after).is_none());
    }

    #[test]
    fn closed_module_has_no_slice() {
        let mut s = Settings::default();
        s.features.ask_bar = true;
        s.modules.agents = true;
        s.modules.no_ai = false;
        s.start.enabled = true;
        assert_eq!(offered(&s), [ASK, SESSIONS, PROJECTS, PROMPTS, CONTROL]);
        s.start.enabled = false;
        assert_eq!(offered(&s), [ASK, SESSIONS, PROMPTS, CONTROL]);
        s.features.ask_bar = false;
        s.modules.agents = false;
        assert_eq!(offered(&s), [CONTROL]);
        s.modules.agents = true;
        s.modules.no_ai = true;
        assert_eq!(offered(&s), [CONTROL]);
    }
}
