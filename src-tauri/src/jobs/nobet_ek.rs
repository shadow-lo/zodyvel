//! Nöbetin ek bakışları (otomasyon planı N3): kırık CI ve bekleyen istekler. Hepsi aynı açılış bakışında,
//! yalnız GET, AI'sız. Ucuz kalsın diye istek yalnız bir şey değişmiş olabilecek depoya atılır:
//!
//! - **Kırık CI:** yalnız yeni push almış (ya da son bakışta kırmızı olan) depoda ana dalın son Actions çalışması.
//!   Aynı kırmızı çalışma bir kez söylenir; yeşile dönünce unutulur.
//! - **Yeni issue/PR:** yalnız açık issue sayısı değişen depoda en yeni 10 kayıt; son görülenden yeniler sayılır.
//! - **İnceleme isteği:** bana atanmış açık PR inceleme istekleri (arama API'si); yeni gelenler sayılır.
//!
//! İlk görülen depo ve ilk bakış sessizce tanınır (kırık CI hariç: o bir durum, ilk gün de söylenir).
//! Hafızada yalnız depo adı, zaman ve sayılar (DPAPI, `nobet.dat`); log'a yalnız sayılar.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::sources::github::zody::{self as gh, valid_branch, valid_repo};

/// CI ve issue için bir bakışta en çok bu kadar istek.
pub const BUDGET: usize = 12;
/// Adı geçen en çok kayıt.
const NAMES_MAX: usize = 3;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoMem {
    pub pushed: String,
    pub issues: u64,
    /// Görülen en yeni issue/PR'ın açılış zamanı.
    pub latest: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExtraMem {
    pub repos: BTreeMap<String, RepoMem>,
    /// Depo → söylenmiş kırmızı çalışmanın numarası.
    pub red: BTreeMap<String, u64>,
    /// Bekleyen inceleme isteklerinin numaraları.
    pub reviews: BTreeSet<u64>,
    /// İnceleme istekleri en az bir kez okundu (ilk okuma sessiz).
    pub reviews_known: bool,
}

/// Ek bakışların sonucu (olaya eklenir).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Extra {
    /// Ana dalında son çalışması kırmızı olan depolar (yeni kırılanlar).
    pub ci_red: Vec<String>,
    pub new_issues: usize,
    pub new_pulls: usize,
    /// Yeni issue/PR gelen depolar (en çok 3).
    pub issue_repos: Vec<String>,
    pub reviews: usize,
    /// "sahip/ad#12" (en çok 3).
    pub review_names: Vec<String>,
    /// N4: push edilmemiş ya da günlerdir kaydedilmemiş yerel iş (ağsız, `localgit::watch_scan`).
    pub local: Vec<crate::localgit::Unsaved>,
}

impl Extra {
    pub fn any(&self) -> bool {
        !self.ci_red.is_empty() || self.new_issues + self.new_pulls + self.reviews > 0 || !self.local.is_empty()
    }
}

/// Bakılan depo (`/user/repos` satırından).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repo {
    pub name: String,
    pub branch: String,
    pub pushed: String,
    pub issues: u64,
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or_default()
}

/// `/user/repos` yanıtından kendi, arşivlenmemiş depolar (en yeni push önce, en çok `max`).
pub fn own_repos(v: &Value, max: usize) -> Vec<Repo> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["fork"].as_bool() != Some(true) && r["archived"].as_bool() != Some(true))
        .map(|r| Repo { name: s(r, "full_name").to_owned(), branch: s(r, "default_branch").to_owned(), pushed: s(r, "pushed_at").to_owned(), issues: r["open_issues_count"].as_u64().unwrap_or(0) })
        .filter(|r| valid_repo(&r.name) && valid_branch(&r.branch))
        .take(max)
        .collect()
}

/// Hangi depolara istek gerekir (saf): CI için yeni push alan ya da kırmızı bilinen; issue için sayısı değişen
/// ya da ilk kez görülen. Bütçe önce CI'ya.
pub fn plan(repos: &[Repo], mem: &ExtraMem, ci: bool, issues: bool, budget: usize) -> (Vec<usize>, Vec<usize>) {
    let mut left = budget;
    let mut take = || {
        let ok = left > 0;
        left = left.saturating_sub(1);
        ok
    };
    let ci_list: Vec<usize> = repos
        .iter()
        .enumerate()
        .filter(|(_, r)| ci && (mem.repos.get(&r.name).is_none_or(|m| m.pushed != r.pushed) || mem.red.contains_key(&r.name)))
        .map(|(i, _)| i)
        .filter(|_| take())
        .collect();
    let issue_list: Vec<usize> = repos
        .iter()
        .enumerate()
        .filter(|(_, r)| issues && r.issues > 0 && mem.repos.get(&r.name).is_none_or(|m| m.issues != r.issues || m.latest.is_empty()))
        .map(|(i, _)| i)
        .filter(|_| take())
        .collect();
    (ci_list, issue_list)
}

/// Ana dalın son çalışması: (numara, kırmızı mı); bitmemişse `None`.
pub fn last_run(v: &Value) -> Option<(u64, bool)> {
    let run = v["workflow_runs"].as_array()?.first()?;
    if s(run, "status") != "completed" {
        return None;
    }
    let id = run["id"].as_u64()?;
    Some((id, matches!(s(run, "conclusion"), "failure" | "timed_out" | "startup_failure")))
}

/// En yeni issue/PR'lardan `latest`'ten sonra açılanlar: (issue, PR, yeni en yeni zaman).
pub fn fresh_items(v: &Value, latest: &str) -> (usize, usize, String) {
    let mut newest = latest.to_owned();
    let (mut issues, mut pulls) = (0, 0);
    for it in v.as_array().into_iter().flatten() {
        let at = s(it, "created_at");
        if at > newest.as_str() {
            newest = at.to_owned();
        }
        if !latest.is_empty() && at > latest {
            if it.get("pull_request").is_some() { pulls += 1 } else { issues += 1 }
        }
    }
    (issues, pulls, newest)
}

/// Arama yanıtından inceleme istekleri: (numara, "sahip/ad#n").
pub fn review_items(v: &Value) -> Vec<(u64, String)> {
    v["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|it| {
            let id = it["id"].as_u64()?;
            let url = s(it, "repository_url");
            let mut parts = url.rsplit('/');
            let name = parts.next()?;
            let owner = parts.next()?;
            let repo = format!("{owner}/{name}");
            valid_repo(&repo).then(|| (id, format!("{repo}#{}", it["number"].as_u64().unwrap_or(0))))
        })
        .collect()
}

/// Hangi ek bakışlar açık.
#[derive(Clone, Copy, Debug)]
pub struct Checks {
    pub ci: bool,
    pub requests: bool,
}

/// Ağ: ek bakışlar. Tek istek hata verirse o parça atlanır (hafıza korunur). `first`: ilk bakış (issue ve
/// inceleme sessiz tanınır).
pub fn look(repos: &[Repo], mem: &mut ExtraMem, checks: Checks, first: bool) -> Extra {
    let mut out = Extra::default();
    let (ci_list, issue_list) = plan(repos, mem, checks.ci, checks.requests, BUDGET);
    for i in ci_list {
        let r = &repos[i];
        match gh::fetch(&format!("/repos/{}/actions/runs?branch={}&per_page=1", r.name, r.branch)).ok().as_ref().and_then(last_run) {
            Some((id, true)) => {
                if mem.red.insert(r.name.clone(), id) != Some(id) {
                    out.ci_red.push(r.name.clone());
                }
            }
            Some((_, false)) => {
                mem.red.remove(&r.name);
            }
            None => {}
        }
    }
    let mut issue_repos = Vec::new();
    for i in issue_list {
        let r = &repos[i];
        let Ok(v) = gh::fetch(&format!("/repos/{}/issues?state=open&sort=created&direction=desc&per_page=10", r.name)) else { continue };
        let entry = mem.repos.entry(r.name.clone()).or_default();
        let (issues, pulls, newest) = fresh_items(&v, if first { "" } else { &entry.latest });
        entry.latest = newest;
        if issues + pulls > 0 {
            out.new_issues += issues;
            out.new_pulls += pulls;
            issue_repos.push(r.name.clone());
        }
    }
    out.issue_repos = issue_repos.into_iter().take(NAMES_MAX).collect();
    for r in repos {
        let e = mem.repos.entry(r.name.clone()).or_default();
        e.pushed = r.pushed.clone();
        e.issues = r.issues;
    }
    mem.repos.retain(|name, _| repos.iter().any(|r| &r.name == name));
    mem.red.retain(|name, _| repos.iter().any(|r| &r.name == name));
    if let Some(items) = checks.requests.then(reviews).flatten() {
        let ids: BTreeSet<u64> = items.iter().map(|(id, _)| *id).collect();
        if mem.reviews_known && !first {
            let fresh: Vec<String> = items.into_iter().filter(|(id, _)| !mem.reviews.contains(id)).map(|(_, n)| n).collect();
            out.reviews = fresh.len();
            out.review_names = fresh.into_iter().take(NAMES_MAX).collect();
        }
        mem.reviews = ids;
        mem.reviews_known = true;
    }
    out
}

/// Bana atanmış açık inceleme istekleri (2 istek: hesap adı + arama).
fn reviews() -> Option<Vec<(u64, String)>> {
    let me = gh::fetch("/user").ok()?;
    let login = s(&me, "login");
    if login.is_empty() || login.len() > 39 || !login.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return None;
    }
    let v = gh::fetch(&format!("/search/issues?q=is:open+is:pr+review-requested:{login}&per_page=20")).ok()?;
    Some(review_items(&v))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn repo(name: &str, pushed: &str, issues: u64) -> Repo {
        Repo { name: name.into(), branch: "main".into(), pushed: pushed.into(), issues }
    }

    #[test]
    fn own_repos_skip_forks_archived_and_bad_names() {
        let v = json!([
            {"full_name": "me/a", "default_branch": "main", "pushed_at": "2026-12-09", "open_issues_count": 2},
            {"full_name": "me/f", "fork": true, "default_branch": "main"},
            {"full_name": "me/old", "archived": true, "default_branch": "main"},
            {"full_name": "../x", "default_branch": "main"},
            {"full_name": "me/b", "default_branch": "-x"}
        ]);
        assert_eq!(own_repos(&v, 10), vec![Repo { name: "me/a".into(), branch: "main".into(), pushed: "2026-12-09".into(), issues: 2 }]);
    }

    #[test]
    fn plan_asks_only_where_something_may_have_changed() {
        let mut mem = ExtraMem::default();
        mem.repos.insert("me/a".into(), RepoMem { pushed: "1".into(), issues: 2, latest: "t".into() });
        mem.repos.insert("me/b".into(), RepoMem { pushed: "1".into(), issues: 0, latest: String::new() });
        mem.red.insert("me/b".into(), 5);
        let repos = [repo("me/a", "1", 2), repo("me/b", "1", 0), repo("me/c", "2", 1)];
        // a: değişmedi; b: kırmızı bilindiği için CI'ya yeniden bakılır; c: yeni depo (CI + issue).
        assert_eq!(plan(&repos, &mem, true, true, 12), (vec![1, 2], vec![2]));
        assert_eq!(plan(&repos, &mem, false, true, 12), (vec![], vec![2]));
        assert_eq!(plan(&repos, &mem, true, true, 1), (vec![1], vec![]), "bütçe önce CI'ya");
        let more = [repo("me/a", "1", 3)];
        assert_eq!(plan(&more, &mem, true, true, 12), (vec![], vec![0]), "issue sayısı değişti");
    }

    #[test]
    fn runs_items_and_reviews_are_parsed() {
        assert_eq!(last_run(&json!({"workflow_runs": [{"id": 9, "status": "completed", "conclusion": "failure"}]})), Some((9, true)));
        assert_eq!(last_run(&json!({"workflow_runs": [{"id": 9, "status": "completed", "conclusion": "success"}]})), Some((9, false)));
        assert_eq!(last_run(&json!({"workflow_runs": [{"id": 9, "status": "in_progress"}]})), None);
        assert_eq!(last_run(&json!({"workflow_runs": []})), None);
        let items = json!([
            {"created_at": "2026-12-09T10:00:00Z", "pull_request": {}},
            {"created_at": "2026-12-08T10:00:00Z"},
            {"created_at": "2026-12-01T10:00:00Z"}
        ]);
        assert_eq!(fresh_items(&items, "2026-12-05T00:00:00Z"), (1, 1, "2026-12-09T10:00:00Z".into()));
        assert_eq!(fresh_items(&items, ""), (0, 0, "2026-12-09T10:00:00Z".into()), "ilk kez: yalnız tanır");
        let r = json!({"items": [{"id": 1, "number": 4, "repository_url": "https://api.github.com/repos/ali/app"}, {"id": 2, "repository_url": "x"}]});
        assert_eq!(review_items(&r), vec![(1, "ali/app#4".to_owned())]);
    }
}
