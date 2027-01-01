//! Zody'nin işleri (plan v2 J1): kullanıcının Zody'ye verdiği işi arka planda kısıtlı bir `ai -p`
//! sürecine yaptırır, sonucu şifreli Defter'e yazar, İşlerim şeridini besler.
//!
//! - Kuyruk: aynı anda en çok **1** iş; gerisi sırada. Boştayken iş parçacığı, zamanlayıcı yok.
//! - Sınırlar: seviyeye göre süre ve tur (aşılınca süreç ağacı kapanır).
//! - İzinler: `level` (Yaz araçsız, Oku yalnız okuma, Çalış yalnız kendi worktree'sinde ve yalnız fork birleştirmede: J5).
//! - Log'a yalnız olay adı (iş numarası, durum, süre); istem, sonuç, klasör yok.
//! - Bu işler geri alınamaz bir şey yapamaz (araç yok ya da salt okuma); geri alınamaz adımlar (J5 push,
//!   ana dala alma) ayrı onay kartından geçecek.

pub mod defter;
pub mod forks;
pub mod level;
pub mod merge;
pub mod nobet;
pub mod nobet_ek;
pub mod sched;
pub mod small;

use std::io::{BufRead, BufReader, Read as _, Write as _};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, State as TState};

use defter::{Defter, Detail, Meta, State};
use level::{Effort, Level, Model};
use crate::lang::{tr, trf};
use crate::sources::github::zody::{self as github, Feed};
use crate::sources::github::zody::{valid_branch, valid_repo};

/// İstek metninin üst sınırı (karakter).
const MAX_PROMPT: usize = 20_000;
/// Şeritte en çok bu kadar iş.
const CHIPS_MAX: usize = 3;

#[derive(Default)]
pub struct JobHub {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    loaded: bool,
    list: Vec<Meta>,
    current: Option<Current>,
}

struct Current {
    id: u64,
    pid: u32,
    stopped: bool,
    /// J7: ikinci hesapta çalışacaksa onun AI aracı ayar klasörü (`*_CONFIG_DIR`).
    config_dir: Option<PathBuf>,
}

impl JobHub {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }
}

fn defter() -> Defter {
    Defter::new(crate::debuglog::dir().join("defter"))
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Dizin ilk istenince bir kez okunur (açılışta disk/DPAPI işi yok).
fn ensure(inner: &mut Inner) {
    if inner.loaded {
        return;
    }
    inner.loaded = true;
    let d = defter();
    inner.list = d.load();
    let mut removed = Vec::new();
    if defter::tidy(&mut inner.list, now_ms(), &mut removed) {
        let _ = d.save(&inner.list);
    }
    removed.into_iter().for_each(|id| d.remove_detail(id));
    d.sweep(&inner.list);
}

pub fn init(app: &AppHandle) {
    app.manage(Arc::new(JobHub::default()));
    sched::boot(app);
}

/// Denetim O1: Zody'nin işleri Zody sekmesine (Özellikler › Zody sohbeti) bağlı. Kapalıyken yeni iş, birleştirme,
/// zamanlı iş başlamaz, sıra yürümez; Defter okunur ve temizlenebilir.
pub fn enabled(app: &AppHandle) -> bool {
    crate::settings::current(app).features.zody_chat
}

fn gate(app: &AppHandle) -> Result<(), String> {
    if enabled(app) { Ok(()) } else { Err(tr("Zody'nin işleri kapalı (Ayarlar › Zody asistanı › Zody ile konuş).").into()) }
}

/// Ayarlardan (Zody sohbeti açıldı/kapandı). Kapanınca çalışan iş durdurulur (Defter'de "durduruldu"), sıradaki
/// ve limit bekleyen işler yerinde kalır; zamanlayıcı uyandırılır ve çıkar. Açılınca sıra ve zamanlayıcı yeniden yürür.
pub fn set_enabled(app: &AppHandle, on: bool) {
    let Some(hub) = app.try_state::<Arc<JobHub>>().map(|h| h.inner().clone()) else { return };
    if !on {
        let pid = {
            let mut inner = hub.lock();
            inner.current.as_mut().map(|c| {
                c.stopped = true;
                c.pid
            })
        };
        if let Some(pid) = pid.filter(|&p| p != 0) {
            let _ = crate::tasks::kill_tree(pid);
        }
    }
    sched::kick(app);
    if on {
        pump(app);
    }
}

/// Şeritteki bir iş (`lib/glance.ts` `JobChip`).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Chip {
    id: String,
    title: String,
    sub: String,
    dot: &'static str,
    ready: bool,
}

/// Durum değişince bütün pencerelere giden olay. `ended`: az önce biten işin sıcak bildirimi için.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Changed {
    chips: Vec<Chip>,
    ended: Option<Ended>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Ended {
    id: u64,
    title: String,
    ok: bool,
    /// J4: dikkat isteyen sonuç (Zody yumuşak ama net uyarır).
    warn: bool,
    /// J4: tek cümlelik sonuç ("14 forkun 3'ü işe yarar görünüyor.").
    note: Option<String>,
    /// J6: sonuçtaki "Sıradaki adım" (adada "yapılacaklara ekle" önerisi).
    next: Option<String>,
}

/// Şerit: çalışan, sonucu bekleyen, olmayan (görülmemiş), sıradaki; en çok 3.
fn chips(list: &[Meta]) -> Vec<Chip> {
    let rank = |m: &Meta| match m.state {
        State::Running => Some(0),
        State::Done if !m.seen => Some(1),
        State::Failed | State::Interrupted if !m.seen => Some(2),
        State::Queued | State::Waiting => Some(3),
        _ => None,
    };
    let mut picked: Vec<(u8, &Meta)> = list.iter().filter(|m| !m.archived).filter_map(|m| rank(m).map(|r| (r, m))).collect();
    picked.sort_by_key(|(r, m)| (*r, std::cmp::Reverse(m.created)));
    picked
        .into_iter()
        .take(CHIPS_MAX)
        .map(|(_, m)| {
            let (sub, dot) = match m.state {
                State::Running => (trf!("{0} · çalışıyor", m.model.label()), "calisiyor"),
                State::Done => (tr("Sonuç hazır").to_owned(), "bildirim"),
                State::Queued => (tr("Sırada").to_owned(), "bekliyor"),
                State::Waiting => (m.wait_until.map_or_else(|| tr("Limit açılınca").to_owned(), |at| trf!("Limit açılınca · {0}", sched::Clock::system().label(at))), "limit"),
                State::Interrupted => (tr("Yarıda kaldı").to_owned(), "hata"),
                _ => (tr("Olmadı, Defter'de bak").to_owned(), "hata"),
            };
            Chip { id: m.id.to_string(), title: m.title.clone(), sub, dot, ready: m.state == State::Done }
        })
        .collect()
}

fn emit(app: &AppHandle, list: &[Meta], ended: Option<Ended>) {
    let _ = app.emit("jobs-changed", Changed { chips: chips(list), ended });
}

/// Dizini kaydeder ve olayı yollar (kilit altında çağrılır; dizin küçük).
fn commit(app: &AppHandle, inner: &Inner, ended: Option<Ended>) {
    if let Err(e) = defter().save(&inner.list) {
        crate::debuglog::line(format!("isler: defter yazılamadı ({})", e.len()));
    }
    emit(app, &inner.list, ended);
}

/// Sıradaki işi başlatır (çalışan yoksa). J7: işin hesabı seçilir; korumalı iş hesap eşik üstündeyse
/// başlamaz, limit bekler (zamanlayıcı uyandırır).
fn pump(app: &AppHandle) {
    if !enabled(app) {
        return;
    }
    let hub = app.state::<Arc<JobHub>>().inner().clone();
    {
        let inner = hub.lock();
        if inner.current.is_some() || !inner.list.iter().any(|m| m.state == State::Queued) {
            return;
        }
    }
    // Hesap kartları kilit dışında okunur (birkaç küçük dosya; özellik kapalıysa boş).
    let accounts = crate::agents::statusline::plan_accounts(app.clone());
    let now = now_ms();
    let (next, waited) = {
        let mut inner = hub.lock();
        if inner.current.is_some() {
            return;
        }
        let mut order: Vec<usize> = (0..inner.list.len()).filter(|&i| inner.list[i].state == State::Queued).collect();
        order.sort_by_key(|&i| inner.list[i].created);
        let (mut next, mut waited) = (None, false);
        for i in order {
            let m = &mut inner.list[i];
            let acc = sched::pick(&accounts, m.account, now);
            if m.guard
                && let Some(until) = acc.and_then(|a| sched::wait_for(a, now))
            {
                m.state = State::Waiting;
                m.wait_until = Some(until);
                waited = true;
                continue;
            }
            m.state = State::Running;
            m.started = Some(now);
            m.wait_until = None;
            let config_dir = acc.filter(|a| a.slot == 2).map(|a| PathBuf::from(a.dir.trim())).filter(|p| p.is_absolute() && p.is_dir());
            next = Some((m.id, config_dir));
            break;
        }
        if let Some((id, config_dir)) = &next {
            inner.current = Some(Current { id: *id, pid: 0, stopped: false, config_dir: config_dir.clone() });
        }
        if next.is_some() || waited {
            commit(app, &inner, None);
        }
        (next.map(|(id, _)| id), waited)
    };
    if waited {
        crate::debuglog::line("isler: limit eşiği, iş bekliyor");
        sched::kick(app);
    }
    let Some(next) = next else { return };
    let app = app.clone();
    std::thread::spawn(move || run(&app, &hub, next));
}

/// J7 (zamanlayıcı): bekleyişi biten işleri sıraya alır ve sırayı yürütür. Hâlâ bekleyenlerin en yakın bitişini verir.
fn release_waiting(app: &AppHandle, now: u64) -> Option<u64> {
    let hub = app.state::<Arc<JobHub>>().inner().clone();
    let pending = {
        let mut inner = hub.lock();
        ensure(&mut inner);
        let mut changed = false;
        for m in inner.list.iter_mut().filter(|m| m.state == State::Waiting) {
            if m.wait_until.is_none_or(|at| at <= now) {
                m.state = State::Queued;
                changed = true;
            }
        }
        if changed {
            commit(app, &inner, None);
        }
        changed
    };
    if pending {
        pump(app);
    }
    let inner = hub.lock();
    inner.list.iter().filter(|m| m.state == State::Waiting).filter_map(|m| m.wait_until).min()
}

/// J7 (zamanlayıcı): kayıtlı işi korumalı olarak sıraya koyar. Aynı kayıttan iş zaten sıradaysa ya da
/// çalışıyorsa ikincisi açılmaz. Yalnız Yaz seviyesi (araçsız); GitHub kapalıysa iş "olmadı" diye biter.
fn start_saved(app: &AppHandle, s: &small::Saved) {
    if !enabled(app) {
        return;
    }
    let hub = app.state::<Arc<JobHub>>().inner().clone();
    {
        let mut inner = hub.lock();
        ensure(&mut inner);
        if inner.list.iter().any(|m| m.saved == Some(s.id) && m.state.active()) {
            return;
        }
    }
    let result = crate::tasks::claude_exe().ok_or_else(|| tr("Claude Code bulunamadı.").to_owned()).and_then(|_| small::request(s)).and_then(|(prompt, feed)| {
        let new = NewJob {
            title: defter::title_of(&prompt),
            level: Level::Yaz,
            model: s.model,
            effort: s.effort,
            parent: None,
            source: feed.as_ref().map(Feed::label),
            account: 0,
            guard: true,
            saved: Some(s.id),
            voice: false,
            detail: Detail { prompt, github: feed, ..Default::default() },
        };
        enqueue(app, &hub, new, |_, _| {})
    });
    match result {
        Ok(id) => crate::debuglog::line(format!("isler: kayıtlı iş #{} zamanında başladı (#{id})", s.id)),
        Err(_) => crate::debuglog::line(format!("isler: kayıtlı iş #{} başlatılamadı", s.id)),
    }
}

/// Bir işin bütün ömrü: hazırlık, süreç, sınırlar, sonuç.
fn run(app: &AppHandle, hub: &Arc<JobHub>, id: u64) {
    let started = Instant::now();
    let outcome = execute(app, hub, id);
    let (state, result, error, turns) = match outcome {
        Ok(o) => o,
        Err(e) => (State::Failed, String::new(), Some(e), 0),
    };
    // J6: yalnız düz Yaz sonuçlarında (fork raporu `note` taşır, fork ekleme Çalış; ikisinin kendi sonraki adımı var).
    let next = if state == State::Done { small::next_step(&result) } else { None };
    if !result.is_empty() || error.is_some() {
        let d = defter();
        let mut detail = d.read_detail(id).unwrap_or_default();
        detail.result = result;
        let _ = d.write_detail(id, &detail);
    }
    crate::debuglog::line(format!("isler: #{id} {state:?} {} sn, {turns} tur", started.elapsed().as_secs()));
    {
        let mut inner = hub.lock();
        inner.current = None;
        let ended = inner.list.iter_mut().find(|m| m.id == id).map(|m| {
            m.state = state;
            m.ended = Some(now_ms());
            m.turns = turns;
            m.error = error;
            m.seen = state == State::Stopped;
            m.next = next.filter(|_| m.level == Level::Yaz && m.note.is_none());
            Ended { id, title: m.title.clone(), ok: state == State::Done, warn: m.warn, note: m.note.clone(), next: m.next.clone() }
        });
        let ended = ended.filter(|_| state != State::Stopped);
        commit(app, &inner, ended);
    }
    pump(app);
}

type Outcome = (State, String, Option<String>, u32);

fn execute(app: &AppHandle, hub: &Arc<JobHub>, id: u64) -> Result<Outcome, String> {
    let (meta, detail) = {
        let inner = hub.lock();
        let meta = inner.list.iter().find(|m| m.id == id).cloned().ok_or(tr("İş bulunamadı."))?;
        (meta, defter().read_detail(id).ok_or(tr("İşin kaydı açılamadı."))?)
    };
    // J5: fork birleştirme (Çalış). git adımlarını Zody yapar; AI aracı yalnız çakışma çıkarsa worktree'de çağrılır.
    if let Some(plan) = detail.merge.clone() {
        return run_merge(hub, id, &meta, plan);
    }
    let cwd = match meta.level {
        Level::Yaz => empty_dir().ok_or(tr("Çalışma klasörü hazırlanamadı."))?,
        Level::Oku => {
            let p = PathBuf::from(detail.folder.as_deref().unwrap_or_default());
            if !p.is_absolute() || !p.is_dir() {
                return Err(tr("Klasör bulunamadı.").into());
            }
            p
        }
        Level::Calis => return Err(tr("Çalış seviyesi henüz açık değil.").into()),
    };
    // GitHub verisi burada (iş parçacığında) toplanır ve istemin önüne güvenilmeyen veri olarak eklenir.
    // J4: forklarda önce AI'sız ön eleme + kurallı tarama; değişen fork yoksa AI aracı hiç çağrılmaz.
    let mut fork_job: Option<forks::Prepared> = None;
    let prompt = match &detail.github {
        Some(feed) if !github::enabled(app) => return Err(trf!("Zody'nin GitHub erişimi kapalı ({0}).", feed.label())),
        Some(feed @ (Feed::Forks { .. } | Feed::AllForks | Feed::Picked { .. })) => {
            let prep = forks::prepare(feed)?;
            if !prep.needs_ai() {
                let report = prep.finish(None);
                let text = forks::markdown(&report);
                save_forks(hub, id, report);
                return Ok((State::Done, text, None, 0));
            }
            let p = prep.prompt(&detail.prompt);
            fork_job = Some(prep);
            p
        }
        Some(feed) => format!("{}{}", github::collect(feed)?, detail.prompt),
        None => detail.prompt.clone(),
    };
    let outcome = spawn_claude(hub, id, &meta, &cwd, &prompt)?;
    let Some(prep) = fork_job else { return Ok(outcome) };
    // AI yanıtı doğrulanıp kurallı taramayla birleşir; AI olmasa da (hata/süre) kurallı sonuç Defter'de kalır.
    let (state, text, error, turns) = outcome;
    let report = prep.finish((state == State::Done).then_some(text.as_str()));
    let md = forks::markdown(&report);
    save_forks(hub, id, report);
    Ok((state, if state == State::Done { md } else { text }, error, turns))
}

/// Fork raporunu işin şifreli kaydına ve özetini dizine yazar.
fn save_forks(hub: &Arc<JobHub>, id: u64, report: forks::ForkReport) {
    let (warn, note) = (report.warn(), report.note());
    let d = defter();
    let mut detail = d.read_detail(id).unwrap_or_default();
    detail.forks = Some(report);
    let _ = d.write_detail(id, &detail);
    if let Some(m) = hub.lock().list.iter_mut().find(|m| m.id == id) {
        m.warn = warn;
        m.note = Some(note);
    }
}

/// J5: hazırlık sırasında durdurma denetimi ve çakışma çözümü için AI aracı (Çalış, cwd = worktree).
struct HubSteps<'a> {
    hub: &'a Arc<JobHub>,
    id: u64,
    meta: &'a Meta,
    turns: std::cell::Cell<u32>,
}

impl merge::Steps for HubSteps<'_> {
    fn stopped(&self) -> bool {
        self.hub.lock().current.as_ref().is_some_and(|c| c.id == self.id && c.stopped)
    }

    fn resolve(&self, cwd: &std::path::Path, prompt: &str) -> Result<String, String> {
        let (state, text, error, turns) = spawn_claude(self.hub, self.id, self.meta, cwd, prompt)?;
        self.turns.set(self.turns.get() + turns);
        match state {
            State::Done => Ok(text),
            State::Stopped => Err("durduruldu".into()),
            _ => Err(error.unwrap_or_else(|| tr("olmadı").into())),
        }
    }
}

fn run_merge(hub: &Arc<JobHub>, id: u64, meta: &Meta, plan: merge::MergePlan) -> Result<Outcome, String> {
    let steps = HubSteps { hub, id, meta, turns: std::cell::Cell::new(0) };
    let result = merge::prepare(id, &plan, &steps);
    let turns = steps.turns.get();
    use merge::Steps as _;
    match result {
        Ok(p) => {
            let text = merge::markdown(&plan, &p.out, &p.notes);
            let warn = p.out.merged.is_empty() || !p.out.skipped.is_empty();
            let note = merge::note(&plan, &p.out);
            let d = defter();
            let mut detail = d.read_detail(id).unwrap_or_default();
            detail.merge_out = Some(p.out);
            let _ = d.write_detail(id, &detail);
            if let Some(m) = hub.lock().list.iter_mut().find(|m| m.id == id) {
                m.warn = warn;
                m.note = Some(note);
            }
            Ok((State::Done, text, None, turns))
        }
        Err(e) => {
            // Yarım kalan worktree/dal bırakılmaz.
            merge::drop_all(id, &plan);
            if steps.stopped() { Ok((State::Stopped, String::new(), None, turns)) } else { Err(e) }
        }
    }
}

/// Kısıtlı `ai -p` sürecini çalıştırır; sınırları uygular.
fn spawn_claude(hub: &Arc<JobHub>, id: u64, meta: &Meta, cwd: &std::path::Path, prompt: &str) -> Result<Outcome, String> {
    let exe = crate::tasks::claude_exe().ok_or(tr("Claude Code bulunamadı."))?;
    let mut command = Command::new(exe);
    command
        .args(level::args(meta.level, meta.model, meta.effort))
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    // J7: ikinci hesap. Ayar kaynakları zaten kapalı (`--setting-sources ""`): klasörden yalnız giriş bilgisi gelir.
    if let Some(dir) = hub.lock().current.as_ref().filter(|c| c.id == id).and_then(|c| c.config_dir.clone()) {
        command.env("CLAUDE_CONFIG_DIR", dir);
    }
    let mut child = command.spawn().map_err(|_| tr("Claude Code başlatılamadı.").to_owned())?;
    {
        let mut inner = hub.lock();
        match inner.current.as_mut() {
            Some(c) if c.id == id && !c.stopped => c.pid = child.id(),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Ok((State::Stopped, String::new(), None, 0));
            }
        }
    }
    // İstem girdiden; yazınca girdi kapanır (tek tur iş).
    if let Some(mut stdin) = child.stdin.take()
        && stdin.write_all(prompt.as_bytes()).is_err()
    {
        let _ = child.kill();
        let _ = child.wait();
        return Err(tr("İş Claude Code'a iletilemedi.").into());
    }
    let limits = meta.level.limits();
    let pid = child.id();
    // Bekçi: süre dolarsa süreç ağacını kapatır; iş biterse kanal kapanır, bekçi de biter.
    let (done_tx, done_rx) = channel::<()>();
    let timed_out = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flag = timed_out.clone();
    std::thread::spawn(move || {
        if let Err(RecvTimeoutError::Timeout) = done_rx.recv_timeout(Duration::from_secs(limits.secs)) {
            flag.store(true, std::sync::atomic::Ordering::SeqCst);
            let _ = crate::tasks::kill_tree(pid);
        }
    });
    let stderr = child.stderr.take();
    let err_thread = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut e) = stderr {
            let _ = e.by_ref().take(16 * 1024).read_to_end(&mut bytes);
            std::io::copy(&mut e, &mut std::io::sink()).ok();
        }
        String::from_utf8_lossy(&bytes).trim().to_owned()
    });
    let mut turns = 0u32;
    let mut over = false;
    let mut text = String::new();
    let mut result: Option<(String, bool)> = None;
    if let Some(out) = child.stdout.take() {
        for line in BufReader::new(out).lines() {
            let Ok(line) = line else { break };
            match parse(&line) {
                Line::Assistant(t) => {
                    turns += 1;
                    if !t.is_empty() {
                        text = t;
                    }
                    if turns > limits.turns && !over {
                        over = true;
                        let _ = crate::tasks::kill_tree(pid);
                    }
                }
                Line::Result { text: t, error } => result = Some((t, error)),
                Line::Other => {}
            }
        }
    }
    let status = child.wait();
    drop(done_tx);
    let err = err_thread.join().unwrap_or_default();
    if hub.lock().current.as_ref().is_some_and(|c| c.id == id && c.stopped) {
        return Ok((State::Stopped, text, None, turns));
    }
    if timed_out.load(std::sync::atomic::Ordering::SeqCst) {
        return Ok((State::Failed, text, Some(trf!("Süre doldu ({0} dk).", limits.secs / 60)), turns));
    }
    if over {
        return Ok((State::Failed, text, Some(trf!("Tur sınırı aşıldı ({0}).", limits.turns)), turns));
    }
    match result {
        Some((t, false)) => Ok((State::Done, if t.trim().is_empty() { text } else { t }, None, turns)),
        Some((t, true)) => Ok((State::Failed, String::new(), Some(short(if t.is_empty() { tr("İş hatayla bitti.") } else { &t })), turns)),
        None if status.is_ok_and(|s| s.success()) => Ok((State::Done, text, None, turns)),
        None => Err(if err.is_empty() { tr("Claude Code beklenmedik biçimde kapandı.").into() } else { short(&err) }),
    }
}

enum Line {
    Assistant(String),
    Result { text: String, error: bool },
    Other,
}

fn parse(line: &str) -> Line {
    let Ok(v) = serde_json::from_str::<Value>(line) else { return Line::Other };
    match v.get("type").and_then(Value::as_str) {
        Some("assistant") => Line::Assistant(
            v["message"]["content"].as_array().map(|b| b.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect::<String>()).unwrap_or_default(),
        ),
        Some("result") => Line::Result {
            text: v.get("result").and_then(Value::as_str).unwrap_or_default().to_owned(),
            error: v.get("is_error").and_then(Value::as_bool).unwrap_or(false),
        },
        _ => Line::Other,
    }
}

fn short(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or(text).trim();
    let line = defter::mask(line);
    if line.chars().count() > 160 { format!("{}…", line.chars().take(159).collect::<String>()) } else { line }
}

/// Yaz seviyesinin boş klasörü: `%LOCALAPPDATA%\Zodyvel\isler\yaz`, her işten önce boşaltılır.
fn empty_dir() -> Option<PathBuf> {
    let dir = crate::debuglog::dir().join("isler").join("yaz");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

// ---- Komutlar ----

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartReq {
    prompt: String,
    level: Level,
    model: Model,
    effort: Effort,
    #[serde(default)]
    folder: Option<String>,
    #[serde(default)]
    parent: Option<u64>,
    /// J3: işe eklenecek GitHub verisi (yalnız Yaz seviyesinde).
    #[serde(default)]
    github: Option<Feed>,
    /// J7: hesap (0 otomatik, 1, 2).
    #[serde(default)]
    account: u8,
    /// J7: "Limit açılınca başlat": hesap eşik üstündeyse bekler.
    #[serde(default)]
    after_reset: bool,
    /// S2: iş cümlesi sesle geldi ("voice"). Başlat'a yine fareyle basılmıştır; ses ek yetki vermez: yalnız Yaz.
    #[serde(default)]
    via: Option<String>,
}

/// Sesle gelen iş (SES_PLANI §6 kural 5-6): yalnız Yaz seviyesi (araç yok, klasör yok), üst iş yok. Bilinmeyen
/// `via` reddedilir. Dönen değer: iş sesle mi geldi.
fn voice_rule(req: &StartReq) -> Result<bool, String> {
    match req.via.as_deref() {
        None | Some("text") => Ok(false),
        Some("voice") if req.level == Level::Yaz && req.folder.is_none() && req.parent.is_none() => Ok(true),
        Some("voice") => Err(tr("Sesle istenen iş yalnız Yaz seviyesinde başlar.").into()),
        Some(_) => Err(tr("Geçersiz istek.").into()),
    }
}

fn validate(req: &StartReq) -> Result<(String, Option<PathBuf>), String> {
    let prompt = req.prompt.trim();
    if prompt.is_empty() {
        return Err(tr("Ne yapayım? İşi yaz.").into());
    }
    if prompt.chars().count() > MAX_PROMPT {
        return Err(tr("İş çok uzun.").into());
    }
    let folder = match req.level {
        Level::Yaz => None,
        Level::Oku => {
            let p = PathBuf::from(req.folder.as_deref().unwrap_or_default().trim());
            if !p.is_absolute() || !p.is_dir() {
                return Err(tr("Okuma için bir klasör seç.").into());
            }
            if too_wide(&p) {
                return Err(tr("Bu klasör çok geniş ya da gizli anahtarlar içeriyor; bir proje klasörü seç.").into());
            }
            Some(p)
        }
        Level::Calis => return Err(tr("Çalış seviyesi yalnız fork eklemede, adadaki onay kartından açılır.").into()),
    };
    if let Some(feed) = &req.github {
        if req.level != Level::Yaz {
            return Err(tr("GitHub verisi yalnız Yaz seviyesinde eklenir.").into());
        }
        if !feed.valid() {
            return Err(tr("Geçersiz depo adı.").into());
        }
    }
    Ok((prompt.to_owned(), folder))
}

/// Z10: Oku seviyesine verilmeyecek klasörler: sürücü kökü, kullanıcı klasörü ya da onu kapsayan bir klasör
/// (`.ssh`, `.zodyvel` imza anahtarı ve tarayıcı profilleri onun altında) ve gizli anahtar klasörlerinin içi.
fn too_wide(p: &std::path::Path) -> bool {
    let canon = |p: &std::path::Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let p = canon(p);
    // `C:\` ya da `\\?\C:\`: üst klasörü olmayan ya da yalnız sürücüden oluşan yol.
    if p.parent().is_none() || p.components().filter(|c| matches!(c, std::path::Component::Normal(_))).count() == 0 {
        return true;
    }
    let Some(home) = std::env::var_os("USERPROFILE").filter(|h| !h.is_empty()).map(|h| canon(std::path::Path::new(&h))) else {
        return false;
    };
    home.starts_with(&p) || [".ssh", ".zodyvel", ".claude", ".gnupg"].iter().any(|d| p.starts_with(home.join(d)))
}

/// Yeni iş: Defter'e yazılır, sıraya girer, sıra boşsa hemen başlar. İş numarasını döndürür.
#[tauri::command]
pub fn jobs_start(app: AppHandle, hub: TState<'_, Arc<JobHub>>, req: StartReq) -> Result<u64, String> {
    gate(&app)?;
    crate::tasks::claude_exe().ok_or(tr("Claude Code bulunamadı (claude komutu yok)."))?;
    let (prompt, folder) = validate(&req)?;
    let voice = voice_rule(&req)?;
    if req.github.is_some() && !github::enabled(&app) {
        return Err(tr("Önce Zody'nin GitHub erişimini aç.").into());
    }
    if req.account > 2 {
        return Err(tr("Geçersiz hesap.").into());
    }
    let new = NewJob {
        account: req.account,
        guard: req.after_reset,
        saved: None,
        voice,
        title: defter::title_of(&prompt),
        level: req.level,
        model: req.model,
        effort: req.effort,
        parent: req.parent,
        source: req.github.as_ref().map(Feed::label),
        detail: Detail { prompt, folder: folder.as_ref().map(|p| p.to_string_lossy().into_owned()), github: req.github.clone(), ..Default::default() },
    };
    enqueue(&app, &hub, new, |_, _| {})
}

/// Defter'e yazılacak yeni iş.
struct NewJob {
    title: String,
    level: Level,
    model: Model,
    effort: Effort,
    parent: Option<u64>,
    source: Option<String>,
    account: u8,
    guard: bool,
    saved: Option<u64>,
    /// S2: iş cümlesi sesle geldi (Defter'de "sesle istendi").
    voice: bool,
    detail: Detail,
}

/// İşi Defter'e yazar, sıraya koyar, sıra boşsa başlatır. `fill`: numara belli olunca ayrıntıya son dokunuş
/// (J5: dal adı iş numarasını içerir).
fn enqueue(app: &AppHandle, hub: &JobHub, new: NewJob, fill: impl FnOnce(u64, &mut Detail)) -> Result<u64, String> {
    let NewJob { title, level, model, effort, parent, source, account, guard, saved, voice, mut detail } = new;
    let id = {
        let mut inner = hub.lock();
        ensure(&mut inner);
        let id = inner.list.iter().map(|m| m.id).max().unwrap_or(0) + 1;
        let parent = parent.filter(|p| inner.list.iter().any(|m| m.id == *p));
        detail.result = String::new();
        fill(id, &mut detail);
        defter().write_detail(id, &detail).map_err(|_| tr("Defter'e yazılamadı.").to_owned())?;
        inner.list.push(Meta {
            id,
            title,
            level,
            model,
            effort,
            state: State::Queued,
            created: now_ms(),
            started: None,
            ended: None,
            folder_name: detail.folder.as_deref().map(|f| defter::folder_name(std::path::Path::new(f))),
            parent,
            pinned: false,
            archived: false,
            seen: false,
            turns: 0,
            error: None,
            source,
            warn: false,
            note: None,
            next: None,
            account,
            guard,
            wait_until: None,
            saved,
            voice,
        });
        commit(app, &inner, None);
        id
    };
    crate::debuglog::line(format!("isler: #{id} sıraya girdi ({level:?})"));
    pump(app);
    Ok(id)
}

#[tauri::command]
pub fn jobs_list(hub: TState<'_, Arc<JobHub>>) -> Vec<Meta> {
    let mut inner = hub.lock();
    ensure(&mut inner);
    let mut list = inner.list.clone();
    list.sort_by_key(|m| std::cmp::Reverse(m.created));
    list
}

#[tauri::command]
pub fn jobs_chips(hub: TState<'_, Arc<JobHub>>) -> Vec<Chip> {
    let mut inner = hub.lock();
    ensure(&mut inner);
    chips(&inner.list)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    meta: Meta,
    detail: Detail,
}

/// Bir işi açar (görüldü sayılır, şeritten düşer).
#[tauri::command]
pub fn jobs_get(app: AppHandle, hub: TState<'_, Arc<JobHub>>, id: u64) -> Result<Opened, String> {
    let mut inner = hub.lock();
    ensure(&mut inner);
    let m = inner.list.iter_mut().find(|m| m.id == id).ok_or(tr("Bu iş Defter'de yok."))?;
    let detail = defter().read_detail(id).ok_or(tr("İşin kaydı açılamadı."))?;
    let changed = !m.seen && !m.state.active();
    if changed {
        m.seen = true;
    }
    let meta = m.clone();
    if changed {
        commit(&app, &inner, None);
    }
    Ok(Opened { meta, detail })
}

/// Sıradaki işi kaldırır ya da çalışanı durdurur.
#[tauri::command]
pub fn jobs_stop(app: AppHandle, hub: TState<'_, Arc<JobHub>>, id: u64) -> Result<(), String> {
    let pid = {
        let mut inner = hub.lock();
        ensure(&mut inner);
        if let Some(c) = inner.current.as_mut().filter(|c| c.id == id) {
            c.stopped = true;
            c.pid
        } else {
            let m = inner.list.iter_mut().find(|m| m.id == id && matches!(m.state, State::Queued | State::Waiting)).ok_or(tr("Bu iş çalışmıyor."))?;
            m.state = State::Stopped;
            m.ended = Some(now_ms());
            m.seen = true;
            commit(&app, &inner, None);
            return Ok(());
        }
    };
    // pid 0: süreç henüz başlamadı; başlarken `stopped` görülür.
    if pid != 0 { crate::tasks::kill_tree(pid) } else { Ok(()) }
}

#[tauri::command]
pub fn jobs_pin(app: AppHandle, hub: TState<'_, Arc<JobHub>>, id: u64, on: bool) -> Result<(), String> {
    let mut inner = hub.lock();
    ensure(&mut inner);
    let m = inner.list.iter_mut().find(|m| m.id == id).ok_or(tr("Bu iş Defter'de yok."))?;
    m.pinned = on;
    if on {
        m.archived = false;
    }
    commit(&app, &inner, None);
    Ok(())
}

/// Bir işi siler (çalışan/sıradaki silinmez: önce durdurulur).
#[tauri::command]
pub fn jobs_delete(app: AppHandle, hub: TState<'_, Arc<JobHub>>, id: u64) -> Result<(), String> {
    let mut inner = hub.lock();
    ensure(&mut inner);
    let i = inner.list.iter().position(|m| m.id == id).ok_or(tr("Bu iş Defter'de yok."))?;
    if inner.list[i].state.active() {
        return Err(tr("Önce işi durdur.").into());
    }
    if inner.list[i].level == Level::Calis {
        forget_merge(id);
    }
    inner.list.remove(i);
    defter().remove_detail(id);
    commit(&app, &inner, None);
    Ok(())
}

/// Defter'i boşaltır (çalışan ve sıradaki kalır). Silinen sayısı.
#[tauri::command]
pub fn jobs_clear(app: AppHandle, hub: TState<'_, Arc<JobHub>>) -> usize {
    let mut inner = hub.lock();
    ensure(&mut inner);
    let d = defter();
    let before = inner.list.len();
    inner.list.retain(|m| {
        let keep = m.state.active();
        if !keep {
            if m.level == Level::Calis {
                forget_merge(m.id);
            }
            d.remove_detail(m.id);
        }
        keep
    });
    commit(&app, &inner, None);
    before - inner.list.len()
}

/// J4: fork raporundaki bir forku GitHub'da açar (`diff`: ana dala göre farkı). Adres yalnız Defter'deki
/// doğrulanmış adlardan kurulur; arayüz adres veremez.
#[tauri::command]
pub fn jobs_fork_link(id: u64, fork: String, diff: bool) -> Result<(), String> {
    if !valid_repo(&fork) {
        return Err(tr("Geçersiz fork adı.").into());
    }
    let detail = defter().read_detail(id).ok_or(tr("İşin kaydı açılamadı."))?;
    let e = detail.forks.as_ref().and_then(|r| r.forks.iter().find(|e| e.name == fork)).ok_or(tr("Bu fork raporda yok."))?;
    let url = forks::link(e, diff).ok_or(tr("Bu forkun adresi kurulamadı."))?;
    if crate::win::shell_open(&url) { Ok(()) } else { Err(tr("Tarayıcı açılamadı.").into()) }
}

// ---- J5: forkları projeye ekleme ----

/// Seçilen forklar raporda var mı, aynı ana depoda mı; plan için fork kayıtlarını döndürür.
fn picked_forks(source: u64, forks: &[String]) -> Result<Vec<forks::ForkEntry>, String> {
    if forks.is_empty() {
        return Err(tr("Önce en az bir fork seç.").into());
    }
    if forks.len() > merge::FORKS_MAX {
        return Err(trf!("Bir seferde en çok {0} fork.", merge::FORKS_MAX));
    }
    let detail = defter().read_detail(source).ok_or(tr("Fork raporu açılamadı."))?;
    let report = detail.forks.ok_or(tr("Bu iş bir fork analizi değil."))?;
    let mut out: Vec<forks::ForkEntry> = Vec::new();
    for name in forks {
        if !valid_repo(name) {
            return Err(tr("Geçersiz fork adı.").into());
        }
        let e = report.forks.iter().find(|e| &e.name == name).ok_or(tr("Seçilen fork raporda yok."))?;
        if out.iter().any(|o| o.name == e.name) {
            continue;
        }
        if out.first().is_some_and(|f| f.base != e.base) {
            return Err(tr("Seçilen forklar aynı projeden olmalı.").into());
        }
        out.push(e.clone());
    }
    Ok(out)
}

/// Fork kaydından birleştirme girdisi (dal adı karşılaştırma başının son parçası).
fn merge_fork(e: &forks::ForkEntry) -> Result<merge::MergeFork, String> {
    let branch = e.head.rsplit(':').next().unwrap_or_default();
    if !valid_branch(branch) || !valid_branch(&e.base_branch) {
        return Err(tr("Forkun dalı okunamadı.").into());
    }
    if !forks::valid_sha(&e.head_sha) {
        return Err(trf!("{0} için incelenen commit kayıtlı değil; forkları yeniden analiz et.", e.name));
    }
    Ok(merge::MergeFork { name: e.name.clone(), branch: branch.to_owned(), sha: e.head_sha.clone(), risk: e.risk })
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct AskFork {
    name: String,
    risk: forks::Risk,
    importance: forks::Importance,
}

/// Adaya giden onay isteği: kart buradan kurulur, iş yalnız kartın Başlat düğmesiyle açılır.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct MergeAsk {
    source: u64,
    base: String,
    folder: String,
    folder_name: String,
    forks: Vec<AskFork>,
}

/// Defter'deki "Projeye ekle": seçimi ve klasörü doğrular, adaya onay kartı yollar. Hiçbir şey başlatmaz.
#[tauri::command]
pub async fn jobs_merge_ask(app: AppHandle, source: u64, forks: Vec<String>, folder: String) -> Result<(), String> {
    gate(&app)?;
    let picked = picked_forks(source, &forks)?;
    picked.iter().try_for_each(|e| merge_fork(e).map(|_| ()))?;
    let base = picked[0].base.clone();
    let check = base.clone();
    let root = tauri::async_runtime::spawn_blocking(move || merge::Git::new().and_then(|g| merge::check_folder(&g, std::path::Path::new(&folder), &check)))
        .await
        .map_err(|e| e.to_string())??;
    let ask = MergeAsk {
        source,
        base,
        folder_name: defter::folder_name(&root),
        folder: root.to_string_lossy().into_owned(),
        forks: picked.iter().map(|e| AskFork { name: e.name.clone(), risk: e.risk, importance: e.importance }).collect(),
    };
    app.emit_to(crate::island::LABEL, "zody://merge-ask", ask).map_err(|_| tr("Ada'ya ulaşılamadı.").to_owned())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MergeReq {
    source: u64,
    forks: Vec<String>,
    folder: String,
    model: Model,
    effort: Effort,
    /// "Tehlikeli" işaretli fork için kullanıcının ikinci onayı.
    #[serde(default)]
    danger_ok: bool,
}

/// Adadaki onay kartının Başlat'ı: Çalış seviyesinde birleştirme işi açar (projeye dokunmaz; ayrı dal).
#[tauri::command]
pub async fn jobs_merge_start(app: AppHandle, req: MergeReq) -> Result<u64, String> {
    gate(&app)?;
    crate::tasks::claude_exe().ok_or(tr("Claude Code bulunamadı (claude komutu yok)."))?;
    let picked = picked_forks(req.source, &req.forks)?;
    let list = picked.iter().map(merge_fork).collect::<Result<Vec<_>, _>>()?;
    let base = picked[0].base.clone();
    let base_branch = picked[0].base_branch.clone();
    let check = base.clone();
    let folder = req.folder.clone();
    let root = tauri::async_runtime::spawn_blocking(move || merge::Git::new().and_then(|g| merge::check_folder(&g, std::path::Path::new(&folder), &check)))
        .await
        .map_err(|e| e.to_string())??;
    let mut plan = merge::MergePlan { source: req.source, base: base.clone(), base_branch, forks: list, folder: root.to_string_lossy().into_owned(), branch: String::new() };
    if plan.danger() && !req.danger_ok {
        return Err(tr("Tehlikeli işaretli fork için ayrıca onay gerekiyor.").into());
    }
    let names: Vec<&str> = plan.forks.iter().map(|f| f.name.as_str()).collect();
    let prompt = format!("Şu forkları {base} projesine ayrı bir dalda ekle: {}", names.join(", "));
    let new = NewJob {
        title: defter::title_of(&trf!("Forkları ekle: {0}", names.join(", "))),
        level: Level::Calis,
        model: req.model,
        effort: req.effort,
        parent: Some(req.source),
        source: Some(trf!("GitHub · {0} forkları", base)),
        account: 0,
        guard: false,
        saved: None,
        voice: false,
        detail: Detail { prompt, folder: Some(plan.folder.clone()), ..Default::default() },
    };
    let hub = app.state::<Arc<JobHub>>().inner().clone();
    enqueue(&app, &hub, new, move |id, d| {
        plan.branch = merge::branch_name(id, now_ms());
        d.merge = Some(plan);
    })
}

/// Ayrıntı + plan + sonuç (karar komutları için). İş çalışıyorsa karar verilemez.
fn merge_state(hub: &JobHub, id: u64) -> Result<(Detail, merge::MergePlan), String> {
    {
        let mut inner = hub.lock();
        ensure(&mut inner);
        let m = inner.list.iter().find(|m| m.id == id).ok_or(tr("Bu iş Defter'de yok."))?;
        if m.state.active() {
            return Err(tr("İş hâlâ çalışıyor.").into());
        }
    }
    let detail = defter().read_detail(id).ok_or(tr("İşin kaydı açılamadı."))?;
    let plan = detail.merge.clone().ok_or(tr("Bu iş fork ekleme değil."))?;
    Ok((detail, plan))
}

fn ready(detail: &Detail) -> Result<(), String> {
    match detail.merge_out.as_ref().map(|o| o.stage) {
        Some(merge::Stage::Ready) if detail.merge_out.as_ref().is_some_and(|o| !o.merged.is_empty()) => Ok(()),
        Some(merge::Stage::Applied) => Err(tr("Bu dal zaten ana dala alındı.").into()),
        Some(merge::Stage::Pushed) => Err(tr("Bu dal zaten GitHub'a gönderildi.").into()),
        Some(merge::Stage::Dropped) => Err(tr("Bu daldan vazgeçilmişti.").into()),
        _ => Err(tr("Hazır bir dal yok.").into()),
    }
}

/// Kararı kaydeder ve dizindeki notu günceller.
fn set_stage(app: &AppHandle, hub: &JobHub, id: u64, mut detail: Detail, stage: merge::Stage, note: &str) {
    match detail.merge_out.as_mut() {
        Some(out) => out.stage = stage,
        // Yarıda kalan işin temizliği: karar kaydı yoksa boş bir kayıtla "vazgeçildi" yazılır.
        None => {
            detail.merge_out = Some(merge::MergeOut { stage, merged: Vec::new(), skipped: Vec::new(), by_ai: Vec::new(), commits: Vec::new(), stat: String::new(), base_commit: String::new() })
        }
    }
    let _ = defter().write_detail(id, &detail);
    let mut inner = hub.lock();
    if let Some(m) = inner.list.iter_mut().find(|m| m.id == id) {
        m.note = Some(note.to_owned());
        m.warn = false;
    }
    commit(app, &inner, None);
}

/// Dalı göster: worktree klasörünü Gezgin'de açar.
#[tauri::command]
pub fn jobs_merge_show(hub: TState<'_, Arc<JobHub>>, id: u64) -> Result<(), String> {
    let (detail, _) = merge_state(&hub, id)?;
    ready(&detail)?;
    let wt = merge::worktree(id);
    if !wt.is_dir() {
        return Err(tr("Dalın klasörü bulunamadı.").into());
    }
    if crate::win::shell_open(&wt.to_string_lossy()) { Ok(()) } else { Err(tr("Klasör açılamadı.").into()) }
}

/// Ana dala al (ayrı onay; tehlikeli forkta ikinci onay). Yalnız ileri sarma.
#[tauri::command]
pub async fn jobs_merge_apply(app: AppHandle, id: u64, danger_ok: bool) -> Result<(), String> {
    gate(&app)?;
    let hub = app.state::<Arc<JobHub>>().inner().clone();
    let (detail, plan) = merge_state(&hub, id)?;
    ready(&detail)?;
    if plan.danger() && !danger_ok {
        return Err(tr("Tehlikeli işaretli fork için ayrıca onay gerekiyor.").into());
    }
    let p = plan.clone();
    tauri::async_runtime::spawn_blocking(move || merge::apply(id, &p)).await.map_err(|e| e.to_string())??;
    crate::debuglog::line(format!("isler: #{id} ana dala alındı"));
    set_stage(&app, &hub, id, detail, merge::Stage::Applied, &trf!("{0} dalına alındı.", plan.base_branch));
    Ok(())
}

/// PR hazırla (ayrı onay): dalı kullanıcının girişiyle gönderir, GitHub'ın PR sayfasını açar. PR'ı kullanıcı açar.
#[tauri::command]
pub async fn jobs_merge_pr(app: AppHandle, id: u64, danger_ok: bool) -> Result<(), String> {
    gate(&app)?;
    let hub = app.state::<Arc<JobHub>>().inner().clone();
    let (detail, plan) = merge_state(&hub, id)?;
    ready(&detail)?;
    if plan.danger() && !danger_ok {
        return Err(tr("Tehlikeli işaretli fork için ayrıca onay gerekiyor.").into());
    }
    let p = plan.clone();
    let url = tauri::async_runtime::spawn_blocking(move || merge::push(id, &p)).await.map_err(|e| e.to_string())??;
    crate::debuglog::line(format!("isler: #{id} dal gönderildi"));
    set_stage(&app, &hub, id, detail, merge::Stage::Pushed, tr("Dal GitHub'da; PR sayfası açıldı."));
    let _ = crate::win::shell_open(&url);
    Ok(())
}

/// Vazgeç: worktree, dal ve geçici başvurular silinir. Projeye hiç dokunulmamıştır.
#[tauri::command]
pub async fn jobs_merge_drop(app: AppHandle, id: u64) -> Result<(), String> {
    let hub = app.state::<Arc<JobHub>>().inner().clone();
    let (detail, plan) = merge_state(&hub, id)?;
    if matches!(detail.merge_out.as_ref().map(|o| o.stage), Some(merge::Stage::Applied | merge::Stage::Dropped)) {
        return Err(tr("Silinecek dal yok.").into());
    }
    tauri::async_runtime::spawn_blocking(move || merge::drop_all(id, &plan)).await.map_err(|e| e.to_string())?;
    set_stage(&app, &hub, id, detail, merge::Stage::Dropped, tr("Vazgeçildi; ayrı dal silindi."));
    Ok(())
}

/// Silinen bir fork ekleme işinin hazır dalı arka planda temizlenir (projeye dokunulmaz).
fn forget_merge(id: u64) {
    let Some(plan) = defter().read_detail(id).and_then(|d| match d.merge_out.as_ref().map(|o| o.stage) {
        Some(merge::Stage::Applied | merge::Stage::Dropped) => None,
        _ => d.merge,
    }) else {
        return;
    };
    std::thread::spawn(move || merge::drop_all(id, &plan));
}

/// Oku seviyesi için klasör seçici (Ayarlar penceresinin üstünde).
#[tauri::command]
pub async fn jobs_pick_folder(app: AppHandle) -> Result<Option<String>, String> {
    let owner = app.get_webview_window("settings").and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize);
    tauri::async_runtime::spawn_blocking(move || crate::win::pick_folder(owner, tr("İşin okuyacağı klasörü seç"))).await.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta(id: u64, state: State, seen: bool) -> Meta {
        Meta {
            id,
            title: format!("iş {id}"),
            level: Level::Yaz,
            model: Model::Sonnet,
            effort: Effort::Medium,
            state,
            created: id,
            started: None,
            ended: None,
            folder_name: None,
            parent: None,
            pinned: false,
            archived: false,
            seen,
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
    fn chips_order_running_ready_failed_queued_and_cap_at_three() {
        let list = vec![meta(1, State::Queued, false), meta(2, State::Done, false), meta(3, State::Running, false), meta(4, State::Done, true), meta(5, State::Failed, false)];
        let c = chips(&list);
        assert_eq!(c.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["3", "2", "5"]);
        assert_eq!(c[0].dot, "calisiyor");
        assert!(c[1].ready && c[1].dot == "bildirim");
        assert_eq!(c[2].dot, "hata");
        assert!(chips(&[meta(1, State::Done, true), meta(2, State::Stopped, false)]).is_empty(), "boşta şerit yok");
    }

    #[test]
    fn validate_rejects_empty_long_folderless_and_calis() {
        let req = |prompt: &str, level, folder: Option<&str>| StartReq { prompt: prompt.into(), level, model: Model::Sonnet, effort: Effort::Medium, folder: folder.map(Into::into), parent: None, github: None, account: 0, after_reset: false, via: None };
        assert!(validate(&req("  ", Level::Yaz, None)).is_err());
        assert!(validate(&req(&"a".repeat(MAX_PROMPT + 1), Level::Yaz, None)).is_err());
        assert_eq!(validate(&req(" rapor ", Level::Yaz, None)).unwrap().0, "rapor");
        assert!(validate(&req("oku", Level::Oku, None)).is_err());
        assert!(validate(&req("oku", Level::Oku, Some("göreli"))).is_err());
        let tmp = std::env::temp_dir();
        assert!(validate(&req("oku", Level::Oku, Some(&tmp.to_string_lossy()))).unwrap().1.is_some());
        if let Some(home) = std::env::var_os("USERPROFILE").filter(|h| !h.is_empty()) {
            assert!(validate(&req("oku", Level::Oku, Some(&home.to_string_lossy()))).is_err(), "kullanıcı klasörü çok geniş");
        }
        assert!(too_wide(std::path::Path::new(if cfg!(windows) { "C:\\" } else { "/" })), "sürücü kökü");
        assert!(validate(&req("yap", Level::Calis, Some(&tmp.to_string_lossy()))).is_err(), "Çalış J5'e kadar kapalı");
    }

    #[test]
    fn sesle_gelen_is_yalniz_yaz() {
        let tmp = std::env::temp_dir().to_string_lossy().into_owned();
        let req = |level, folder: Option<&str>, parent: Option<u64>, via: Option<&str>| StartReq {
            prompt: "ilk 3 forku analiz et".into(),
            level,
            model: Model::Sonnet,
            effort: Effort::Medium,
            folder: folder.map(Into::into),
            parent,
            github: None,
            account: 0,
            after_reset: false,
            via: via.map(Into::into),
        };
        assert_eq!(voice_rule(&req(Level::Yaz, None, None, Some("voice"))), Ok(true));
        assert_eq!(voice_rule(&req(Level::Yaz, None, None, None)), Ok(false));
        assert_eq!(voice_rule(&req(Level::Oku, Some(&tmp), None, None)), Ok(false));
        assert!(voice_rule(&req(Level::Oku, Some(&tmp), None, Some("voice"))).is_err(), "ses Oku açamaz");
        assert!(voice_rule(&req(Level::Calis, Some(&tmp), None, Some("voice"))).is_err(), "ses Çalış açamaz");
        assert!(voice_rule(&req(Level::Yaz, None, Some(4), Some("voice"))).is_err(), "ses üst işe bağlanamaz");
        assert!(voice_rule(&req(Level::Yaz, None, None, Some("model"))).is_err(), "bilinmeyen kaynak");
        // Arayüzün gönderdiği biçim.
        let r: StartReq = serde_json::from_value(serde_json::json!({ "prompt": "x", "level": "yaz", "model": "sonnet", "effort": "medium", "via": "voice" })).unwrap();
        assert_eq!(voice_rule(&r), Ok(true));
    }

    #[test]
    fn parses_stream_lines() {
        assert!(matches!(parse(r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Merhaba"}]}}"#), Line::Assistant(t) if t == "Merhaba"));
        assert!(matches!(parse(r#"{"type":"result","is_error":true,"result":"Not logged in"}"#), Line::Result { error: true, .. }));
        assert!(matches!(parse("bozuk"), Line::Other));
    }
}
