//! Zody'nin nöbeti (otomasyon planı N1): açılışta, günde en çok bir kez, AI'sız GitHub bakışı.
//!
//! - **Açılma şartı (hepsi birden):** Zody sohbeti açık (`features.zody_chat`) + Zody GitHub'ı okuyabilir
//!   (`brain.github_jobs`) + `brain.auto_watch` (**varsayılan kapalı**, yalnız `zody_watch_enable` değiştirir).
//!   Biri kapalıysa hiçbir istek, iş parçacığı, disk okuması yok.
//! - Ayrı iş parçacığı yok: J7 zamanlayıcısının (`sched`) uyuyan iş parçacığı `OnBoot` tetiği gibi çağırır.
//!   Açılıştan ~2 dk sonra; o gün bakıldıysa bir sonraki yerel gün yarısına kadar uyur.
//! - Yalnız GET (`zody::fetch`, ETag'li): depolarım (en çok 10, forku olanlar) + depo başına fork listesi.
//!   Fork kodu inmez, karşılaştırma bile alınmaz; AI aracı hiç çağrılmaz.
//! - Hafıza `defter/nobet.dat` (DPAPI, `crate::store`): depo → fork → son push. Düz metin yok; log'a yalnız sayı.
//! - **İlk çalışma sessiz:** mevcut forklar "tanındı" sayılır (yalnız tanıma notu). Listeye yeni giren depo da
//!   sessizce tanınır (en çok 10 depo sınırından dolayı "yeni" sayılmasın).
//! - Yeni fork ya da yeni push alan eski fork varsa adaya `zody://watch-found` gider; Zody sorar.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};

use super::defter::Detail;
use super::level::{Effort, Level, Model};
use super::nobet_ek::{self as ek, Extra, ExtraMem};
use super::sched::Clock;
use super::{JobHub, NewJob};
use crate::lang::tr;
use crate::settings::WatchChecks;
use crate::sources::github::access::{self, Access};
use crate::sources::github::zody::{self as gh, Feed, PICKED_MAX, PickedFork, valid_repo};
use crate::store::{self, Kind, Read};

const KIND: Kind = Kind { magic: b"ZVN1", entropy: b"Zodyvel.nobet.v1" };
/// Açılıştan sonra ilk bakış (açılışı yavaşlatmasın).
const BOOT_WAIT_MS: u64 = 2 * 60 * 1000;
/// Bakılan en çok depo.
const REPOS_MAX: usize = 10;
/// Depo başına listelenen en çok fork (tek sayfa).
const FORKS_PER_REPO: usize = 100;
/// Olayda adı geçen en çok fork.
const NAMES_MAX: usize = 8;
/// Gün yarısından sonra küçük pay.
const MIDNIGHT_GRACE_MS: u64 = 60 * 1000;

/// Depo → (fork → son push zamanı).
type Snapshot = BTreeMap<String, BTreeMap<String, String>>;

#[derive(Default, Serialize, Deserialize)]
struct Memory {
    /// Son başarılı bakışın yerel günü.
    day: i64,
    repos: Snapshot,
    /// N3: kırık CI ve bekleyen istekler.
    #[serde(default)]
    extra: ExtraMem,
}

/// Bir bakışın sonucu (adaya giden olay).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    /// İlk çalışma: hiçbir şey "yeni" sayılmadı, yalnız tanındı.
    pub first: bool,
    /// Tanınan fork sayısı (ilk çalışma notu için).
    pub known: usize,
    pub new_count: usize,
    pub pushed_count: usize,
    /// En çok `NAMES_MAX` ad (önce yeniler).
    pub new: Vec<String>,
    pub pushed: Vec<String>,
    /// N2: "Kendiliğinden incele" açıksa başlatılan işin numarası (yoksa Zody sorar).
    pub job: Option<u64>,
    /// N2: incelenecek forklar (önce yeniler, en çok `PICKED_MAX`). Yalnız Rust'ta kalır.
    #[serde(skip)]
    picks: Vec<PickedFork>,
    /// N3: kırık CI, yeni issue/PR, inceleme istekleri.
    pub extra: Extra,
}

impl Found {
    /// Yeni ya da değişmiş fork var (İncele sorusu).
    pub fn any(&self) -> bool {
        self.new_count + self.pushed_count > 0
    }
}

struct State {
    boot: u64,
    /// Bu oturumda bilinen son bakış günü (`None`: dosyadan henüz okunmadı).
    ran: Option<i64>,
    /// N2: son bakışın bulduğu, "İncele"yi bekleyen forklar (yalnız bellekte).
    pending: Vec<PickedFork>,
    /// W6: bu oturumdaki son bakışın dosyada tutulmayan sayıları (widget için; yalnız bellekte).
    last: Option<Last>,
}

static STATE: Mutex<State> = Mutex::new(State { boot: 0, ran: None, pending: Vec::new(), last: None });

/// W6: son bakışın bulduğu yeni fork/issue/PR ve yerel iş sayıları (adlar tutulmaz).
#[derive(Clone, Copy, Default)]
struct Last {
    new_forks: usize,
    pushed_forks: usize,
    new_issues: usize,
    new_pulls: usize,
    local: usize,
}

/// W6: masaüstü GitHub widget'ının görünümü. Yeni ağ isteği yok: nöbetin hafızası (kırık CI, bekleyen inceleme,
/// son bakış günü) ve bu oturumdaki son bakışın sayıları. Nöbet kapalıyken boş (`on: false`), dosyaya dokunulmaz.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NobetView {
    pub on: bool,
    pub looked: bool,
    pub days_ago: i64,
    pub ci_red: Vec<String>,
    pub ci_red_count: usize,
    pub reviews: usize,
    pub new_forks: usize,
    pub pushed_forks: usize,
    pub new_issues: usize,
    pub new_pulls: usize,
    pub local: usize,
}

fn view(app: &AppHandle) -> NobetView {
    if !wanted(app) {
        return NobetView::default();
    }
    let last = state().last.unwrap_or_default();
    let mut v = NobetView {
        on: true,
        new_forks: last.new_forks,
        pushed_forks: last.pushed_forks,
        new_issues: last.new_issues,
        new_pulls: last.new_pulls,
        local: last.local,
        ..Default::default()
    };
    if let Read::Ok(m) = store::read::<Memory>(KIND, &path()) {
        v.looked = true;
        v.days_ago = (Clock::system().day() - m.day).max(0);
        v.ci_red_count = m.extra.red.len();
        v.ci_red = m.extra.red.keys().take(3).cloned().collect();
        v.reviews = m.extra.reviews.len();
    }
    v
}

/// Widget: nöbetin bildiği. Yalnız widget görünürken çağrılır; GitHub'a istek atmaz.
#[tauri::command]
pub fn widgets_nobet(app: AppHandle, window: tauri::WebviewWindow) -> NobetView {
    let dock = crate::dock::is_dock(window.label()) || window.label() == crate::dock::FLYOUT;
    if dock { view(&app).nameless() } else { view(&app) }
}

impl NobetView {
    /// Dock hep ekranda durduğu için (paneli de) yalnız sayıları alır; depo adları gitmez.
    fn nameless(self) -> Self {
        Self { ci_red: Vec::new(), ..self }
    }
}

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|p| p.into_inner())
}

fn path() -> PathBuf {
    crate::debuglog::dir().join("defter").join("nobet.dat")
}

/// Nöbet açık mı (üç anahtar birden).
pub fn wanted(app: &AppHandle) -> bool {
    let s = crate::settings::current(app);
    s.features.zody_chat && s.brain.github_jobs && s.brain.auto_watch
}

/// Açılış anı (zamanlayıcı `boot`'ta bir kez).
pub fn mark_boot(now: u64) {
    let mut st = state();
    if st.boot == 0 {
        st.boot = now;
    }
}

/// Nöbet kapandı: bellekteki gün bilgisi atılır (açılınca dosyadan yeniden okunur).
pub fn forget() {
    let mut st = state();
    st.ran = None;
    st.pending.clear();
    st.last = None;
}

/// Zamanlayıcıdan: zamanı geldiyse bakar; bir sonraki uyanış anını verir. Kapalıysa `None`.
pub fn tick(app: &AppHandle, clock: &Clock) -> Option<u64> {
    if !wanted(app) {
        return None;
    }
    let today = clock.day();
    let tomorrow = clock.next_midnight() + MIDNIGHT_GRACE_MS;
    let due_at = {
        let mut st = state();
        if st.boot == 0 {
            st.boot = clock.now;
        }
        if st.ran.is_none() {
            st.ran = Some(match store::read::<Memory>(KIND, &path()) {
                Read::Ok(m) => m.day,
                _ => i64::MIN,
            });
        }
        if st.ran == Some(today) {
            return Some(tomorrow);
        }
        st.boot + BOOT_WAIT_MS
    };
    if clock.now < due_at {
        return Some(due_at);
    }
    // Ağ yoksa ya da hata olursa bugün bir daha denenmez; sonraki açılışta (ya da yarın) yeniden.
    state().ran = Some(today);
    let checks = crate::settings::current(app).brain.watch_checks;
    let mut found = look(today, checks).unwrap_or_else(|_| {
        crate::debuglog::line("nobet: GitHub'a bakılamadı, sonra");
        Found::default()
    });
    // N4: yerel bakış ağsızdır, GitHub'a ulaşılamasa da yapılır (yalnız Yerel Git açıksa).
    if checks.local {
        found.extra.local = crate::localgit::watch_scan(app);
    }
    let x = &found.extra;
    crate::debuglog::line(format!(
        "nobet: bakıldı ({} yeni, {} push, ci {}, issue {}, pr {}, inceleme {}, yerel {}, ilk {})",
        found.new_count,
        found.pushed_count,
        x.ci_red.len(),
        x.new_issues,
        x.new_pulls,
        x.reviews,
        x.local.len(),
        found.first
    ));
    state().last = Some(Last {
        new_forks: found.new_count,
        pushed_forks: found.pushed_count,
        new_issues: found.extra.new_issues,
        new_pulls: found.extra.new_pulls,
        local: found.extra.local.len(),
    });
    if found.any() {
        let picks = std::mem::take(&mut found.picks);
        if crate::settings::current(app).brain.auto_watch_review {
            found.job = review(app, picks).map_err(|_| crate::debuglog::line("nobet: inceleme başlamadı")).ok();
        } else {
            state().pending = picks;
        }
    }
    if found.first || found.any() || found.extra.any() {
        let _ = app.emit("zody://watch-found", found);
    }
    // W6: açık widget penceresi varsa taze özeti alır (pencere yoksa hiçbir şey okunmaz).
    crate::widgets::fanout(app, "nobet://widget", || view(app));
    let mut docks = crate::dock::tile_labels(app);
    if crate::dock::panel_open("github") {
        docks.push(crate::dock::FLYOUT.into());
    }
    if !docks.is_empty() {
        let counts = view(app).nameless();
        for label in docks {
            let _ = app.emit_to(label.as_str(), "nobet://widget", counts.clone());
        }
    }
    Some(tomorrow)
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or_default()
}

/// Ağ: fork anlık görüntüsü. Tek depoda hata olursa o depo `None` (eski hafızası korunur).
fn snapshot(v: &Value) -> BTreeMap<String, Option<BTreeMap<String, String>>> {
    let repos: Vec<String> = v
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["fork"].as_bool() != Some(true) && r["forks_count"].as_u64().unwrap_or(0) > 0)
        .map(|r| s(r, "full_name").to_owned())
        .filter(|r| valid_repo(r))
        .take(REPOS_MAX)
        .collect();
    let mut out = BTreeMap::new();
    for repo in repos {
        let forks = gh::fetch(&format!("/repos/{repo}/forks?sort=newest&per_page={FORKS_PER_REPO}")).ok().map(|list| {
            list.as_array()
                .into_iter()
                .flatten()
                .filter(|f| valid_repo(s(f, "full_name")))
                .map(|f| (s(f, "full_name").to_owned(), s(f, "pushed_at").to_owned()))
                .collect::<BTreeMap<_, _>>()
        });
        out.insert(repo, forks);
    }
    out
}

fn look(today: i64, checks: WatchChecks) -> Result<Found, String> {
    if matches!(access::current(), Access::None) {
        return Err(tr("GitHub bağlı değil.").into());
    }
    let v = gh::fetch("/user/repos?affiliation=owner&sort=pushed&per_page=50")?;
    let (mut mem, first) = match store::read::<Memory>(KIND, &path()) {
        Read::Ok(m) => (m, false),
        Read::Missing => (Memory::default(), true),
        Read::Bad => {
            store::set_aside(&path());
            (Memory::default(), true)
        }
    };
    // Fork bakışı kapalıysa hafızası olduğu gibi kalır (açılınca kaçanlar "yeni" sayılır).
    let (mut found, repos) = if checks.forks { compare(&mem.repos, snapshot(&v), first) } else { (Found::default(), std::mem::take(&mut mem.repos)) };
    let own = ek::own_repos(&v, REPOS_MAX);
    found.extra = ek::look(&own, &mut mem.extra, ek::Checks { ci: checks.ci, requests: checks.requests }, first);
    store::write(KIND, &path(), &Memory { day: today, repos, extra: mem.extra })?;
    Ok(found)
}

/// Saf karşılaştırma: sonuç + kaydedilecek yeni hafıza. Hatalı depo eski hafızasıyla kalır; listeden çıkan depo
/// unutulur; ilk kez görülen depo sessizce tanınır.
fn compare(prev: &Snapshot, now: BTreeMap<String, Option<BTreeMap<String, String>>>, first: bool) -> (Found, Snapshot) {
    let mut found = Found { first, ..Default::default() };
    let mut next = Snapshot::new();
    let mut new = Vec::new();
    let mut pushed = Vec::new();
    let mut new_picks = Vec::new();
    let mut pushed_picks = Vec::new();
    for (repo, forks) in now {
        let old = prev.get(&repo);
        let Some(forks) = forks else {
            if let Some(old) = old {
                next.insert(repo, old.clone());
            }
            continue;
        };
        found.known += forks.len();
        if let (Some(old), false) = (old, first) {
            for (name, at) in &forks {
                let pick = || PickedFork { repo: repo.clone(), fork: name.clone() };
                match old.get(name) {
                    None => {
                        new.push(name.clone());
                        new_picks.push(pick());
                    }
                    Some(was) if at.as_str() > was.as_str() => {
                        pushed.push(name.clone());
                        pushed_picks.push(pick());
                    }
                    _ => {}
                }
            }
        }
        next.insert(repo, forks);
    }
    found.new_count = new.len();
    found.pushed_count = pushed.len();
    found.new = new.into_iter().take(NAMES_MAX).collect();
    found.pushed = pushed.into_iter().take(NAMES_MAX.saturating_sub(found.new.len())).collect();
    found.picks = new_picks.into_iter().chain(pushed_picks).take(PICKED_MAX).collect();
    (found, next)
}

// ---- İnceleme (N2) ----

/// AI'a giden amaç; biçim ve güvenlik kuralları `forks.rs`'te.
const REVIEW_ASK: &str = "Zody'nin nöbeti bu forkları yeni buldu ya da yeni değişiklik aldıklarını gördü. Önem (işe yarar mı) ve güvenlik riski açısından değerlendir.";

/// Yalnız seçili forklarla J4 taraması (Yaz, araçsız; limit koruması açık). Fork ekleme (J5) her zaman ayrı onay ister.
fn review(app: &AppHandle, picks: Vec<PickedFork>) -> Result<u64, String> {
    super::gate(app)?;
    if !gh::enabled(app) {
        return Err(tr("Zody'nin GitHub erişimi kapalı.").into());
    }
    crate::tasks::claude_exe().ok_or(tr("Claude Code bulunamadı (claude komutu yok)."))?;
    let feed = Feed::Picked { forks: picks };
    if !feed.valid() {
        return Err(tr("İncelenecek yeni fork yok.").into());
    }
    let hub = app.try_state::<Arc<JobHub>>().ok_or(tr("İşler hazır değil."))?.inner().clone();
    let new = NewJob {
        title: tr("Yeni forkları incele").into(),
        level: Level::Yaz,
        model: Model::Sonnet,
        effort: Effort::Medium,
        parent: None,
        source: Some(feed.label()),
        account: 0,
        guard: true,
        saved: None,
        voice: false,
        detail: Detail { prompt: REVIEW_ASK.into(), github: Some(feed), ..Default::default() },
    };
    super::enqueue(app, &hub, new, |_, _| {})
}

// ---- Komutlar ----

/// Zody'nin sorusunda "İncele": son bakışın bulduğu forklar taranır. Liste arayüzden gelmez (yalnız Rust tutar).
#[tauri::command]
pub fn zody_watch_review(app: AppHandle) -> Result<u64, String> {
    let picks = std::mem::take(&mut state().pending);
    if picks.is_empty() {
        return Err(tr("İncelenecek yeni fork kalmadı.").into());
    }
    review(&app, picks.clone()).inspect_err(|_| state().pending = picks)
}

/// "Yeni fork bulunca": Sor (varsayılan) ya da kendiliğinden incele.
#[tauri::command]
pub fn zody_watch_auto_review(app: AppHandle, on: bool) -> Result<(), String> {
    crate::settings::modify(&app, |s| s.brain.auto_watch_review = on).map(|_| ())
}

/// Ayarlar › Zody'nin işleri: "Zody GitHub'ı kendiliğinden kontrol etsin".
#[tauri::command]
pub fn zody_watch_enable(app: AppHandle, on: bool) -> Result<(), String> {
    if on && !crate::settings::current(&app).brain.github_jobs {
        return Err(tr("Önce Zody'nin GitHub'ı okumasına izin ver.").into());
    }
    crate::settings::modify(&app, |s| s.brain.auto_watch = on).map(|_| ())
}

/// "Neye baksın": yeni forklar, kırık CI, bekleyen istekler, push edilmemiş yerel iş.
#[tauri::command]
pub fn zody_watch_checks(app: AppHandle, checks: WatchChecks) -> Result<(), String> {
    crate::settings::modify(&app, |s| s.brain.watch_checks = checks).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn forks(list: &[(&str, &str)]) -> BTreeMap<String, String> {
        list.iter().map(|(a, b)| ((*a).to_owned(), (*b).to_owned())).collect()
    }

    #[test]
    fn widget_view_is_empty_by_default() {
        let v = NobetView::default();
        assert!(!v.on && !v.looked && v.ci_red.is_empty() && v.reviews == 0, "kapalıyken widget hiçbir şey göstermez");
    }

    #[test]
    fn first_run_is_silent_then_new_and_pushed_are_reported() {
        let now = BTreeMap::from([("me/app".to_owned(), Some(forks(&[("a/app", "2026-12-01"), ("b/app", "2026-12-02")])))]);
        let (f, mem) = compare(&Snapshot::new(), now, true);
        assert!(f.first && !f.any());
        assert_eq!(f.known, 2);

        let now = BTreeMap::from([("me/app".to_owned(), Some(forks(&[("a/app", "2026-12-01"), ("b/app", "2026-12-09"), ("c/app", "2026-12-08")])))]);
        let (f, mem) = compare(&mem, now, false);
        assert_eq!((f.new.clone(), f.pushed.clone(), f.first), (vec!["c/app".to_owned()], vec!["b/app".to_owned()], false));
        let pf = |f: &str| PickedFork { repo: "me/app".into(), fork: f.into() };
        assert_eq!(f.picks, vec![pf("c/app"), pf("b/app")], "önce yeniler");
        assert!(Feed::Picked { forks: f.picks.clone() }.valid());
        assert!(f.any());

        // Değişiklik yok: sessiz.
        let now = BTreeMap::from([("me/app".to_owned(), Some(mem["me/app"].clone()))]);
        let (f, _) = compare(&mem, now, false);
        assert!(!f.any());
    }

    #[test]
    fn failed_repo_keeps_memory_and_new_repo_is_learned_silently() {
        let prev = Snapshot::from([("me/app".to_owned(), forks(&[("a/app", "2026-12-01")]))]);
        let now = BTreeMap::from([("me/app".to_owned(), None), ("me/lib".to_owned(), Some(forks(&[("x/lib", "2026-12-05")])))]);
        let (f, mem) = compare(&prev, now, false);
        assert!(!f.any(), "yeni giren depo sessizce tanınır");
        assert_eq!(mem["me/app"], prev["me/app"], "hatalı depo eski hafızasıyla kalır");
        assert!(mem.contains_key("me/lib"));
    }

    #[test]
    fn names_are_capped_but_counts_are_full() {
        let old: Vec<(String, String)> = Vec::new();
        let prev = Snapshot::from([("me/app".to_owned(), old.into_iter().collect())]);
        let many: BTreeMap<String, String> = (0..12).map(|i| (format!("u{i}/app"), "2026-12-01".to_owned())).collect();
        let (f, _) = compare(&prev, BTreeMap::from([("me/app".to_owned(), Some(many))]), false);
        assert_eq!((f.new_count, f.new.len(), f.pushed.len()), (12, NAMES_MAX, 0));
    }
}
