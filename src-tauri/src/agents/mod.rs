//! AI ajanları modülü: hook köprüsü, oturum durumu, onaylar ve bağlantı kurulumu.

mod brief;
mod content;
mod describe;
mod focus;
pub mod hookbin;
mod meta;
mod nameless;
mod pipe;
pub mod recall;
pub mod setup;
mod state;
pub mod statusline;

pub(crate) use brief::{Brief, Tone};
pub(crate) use focus::Place;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value};
use tauri::{AppHandle, Emitter, Manager, State};
use zodyvel_hook::{Decision, Mode, Provider};
use crate::lang::tr;

pub use state::Snapshot;

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

pub struct AgentHub {
    state: Mutex<state::State>,
    enabled: AtomicBool,
    /// Adada sekmesi var mı: yoksa hiçbir istek cevap için bekletilmez (`parts::sync`).
    answers: AtomicBool,
    app: AppHandle,
    publisher: Publisher,
    /// Ayrıntısı açık oturum (`agents_watch`); yalnız onun tam hâli `agents://session` ile gider.
    watched: Mutex<Option<String>>,
}

/// Anlık görüntü yayını için birleştirici (derin analiz 2-A1, 1-P1-08): yayın kendi iş parçacığında yapılır, böylece
/// hook olayı (ve onu bekleyen AI aracı) yayını beklemez. Sıradan olaylar en çok `PUBLISH_GAP`'te bir yayılır;
/// onay ve kullanıcı kararları (`urgent`) beklemeden yayılır. Boştayken iş parçacığı uyur, CPU harcamaz.
#[derive(Default)]
struct Publisher {
    /// (yayın bekliyor, acil)
    flags: Mutex<(bool, bool)>,
    wake: Condvar,
}

const PUBLISH_GAP: Duration = Duration::from_millis(100);
/// L1: limit yenilendikten sonra devam için beklenen pay (sunucu tarafı saat farkı).
const LIMIT_GRACE_MS: u64 = 2 * 60 * 1000;

impl Publisher {
    fn request(&self, urgent: bool) {
        let mut f = self.flags.lock().unwrap_or_else(|p| p.into_inner());
        f.0 = true;
        f.1 |= urgent;
        self.wake.notify_one();
    }

    /// Yayın gerektiğinde döner: acil değilse son yayından `PUBLISH_GAP` geçene kadar gelenler birleşir.
    fn next(&self, last: Option<Instant>) {
        let mut f = self.flags.lock().unwrap_or_else(|p| p.into_inner());
        while !f.0 {
            f = self.wake.wait(f).unwrap_or_else(|p| p.into_inner());
        }
        if let Some(last) = last {
            let until = last + PUBLISH_GAP;
            while !f.1 {
                let now = Instant::now();
                if now >= until {
                    break;
                }
                f = self.wake.wait_timeout(f, until - now).unwrap_or_else(|p| p.into_inner()).0;
            }
        }
        *f = (false, false);
    }
}

fn publish_loop(hub: Arc<AgentHub>) {
    let mut last = None;
    let mut sent = Sent::default();
    loop {
        hub.publisher.next(last);
        hub.emit_snapshot(&mut sent);
        last = Some(Instant::now());
    }
}

/// Yayın iş parçacığının son gönderdikleri: küçük olaylar yalnız değişince gider.
#[derive(Default)]
struct Sent {
    /// Son `agents://approval` içeriği (JSON); aynıysa yeniden gönderilmez.
    approvals: Option<String>,
    zody: Option<&'static str>,
    /// Widget çentiğinin "bekliyor" işareti.
    waiting: Option<bool>,
    /// Son `agents://summary` (JSON); aynı görüntü yeniden gönderilmez.
    summary: Option<String>,
    /// Son `agents://session` (oturum kimliği, JSON).
    session: Option<(String, String)>,
    /// Ayarlar penceresine giden son olay zamanları (Bağlantılar sayfası yalnız bunu okur).
    last: Option<String>,
}

/// Önceden üretilmiş JSON'u olay olarak gönderir (ikinci kez serileştirilmez); aynıysa hiçbir şey yapmaz.
fn emit_json(app: &AppHandle, target: &str, event: &str, json: String, sent: &mut Option<String>) {
    if sent.as_deref() == Some(json.as_str()) {
        return;
    }
    if let Ok(raw) = serde_json::value::RawValue::from_string(json.clone()) {
        let _ = app.emit_to(target, event, raw);
    }
    *sent = Some(json);
}

/// Hafif Zody durumu (`zody://state`, derin analiz 1-Y1-04): Zody Dots gibi yalnız "ne yapıyor" isteyen
/// arayüzler büyük anlık görüntüyü dinlemeden bundan türetir. Öncelik: onay/soru bekliyor > çalışıyor > boşta.
fn zody_state(snapshot: &Snapshot) -> &'static str {
    if !snapshot.approvals.is_empty() {
        "waiting"
    } else if snapshot.agents.iter().any(|a| a.status == state::Status::Running) {
        "working"
    } else {
        "idle"
    }
}

/// Çalışan oturumlardan gelen en son olayın anı (uyanık tutma); onay ya da cevap bekleyen oturum çalışıyor sayılmaz.
fn last_working(snapshot: &Snapshot) -> Option<u64> {
    snapshot.agents.iter().filter(|a| !a.demo && a.status == state::Status::Running).map(|a| a.last_seen).max()
}

#[derive(Clone, serde::Serialize)]
struct ZodyState {
    state: &'static str,
}

/// Telefona giden adım satırı (T4-c): tür, Türkçe fiil, maskeli kısa hedef. Ham veri (komut çıktısı, fark) gitmez.
fn phone_step(st: &state::Step) -> zodyvel_phone_proto::proto::StepView {
    use describe::Kind;
    let (kind, verb) = match st.kind {
        Kind::Read => ("read", tr("Okudu")),
        Kind::Edit => ("edit", tr("Düzenledi")),
        Kind::Write => ("edit", tr("Yazdı")),
        Kind::Bash => ("bash", tr("Çalıştırdı")),
        Kind::Search => ("search", tr("Aradı")),
        Kind::Web => ("search", tr("Web'de aradı")),
        Kind::Agent => ("other", tr("Alt ajan")),
        Kind::Plan => ("other", tr("Plan")),
        Kind::Question => ("other", tr("Soru")),
        Kind::Approval => ("other", tr("Onay")),
        Kind::Prompt => ("other", tr("İstek")),
        Kind::Done => ("other", tr("Bitti")),
        Kind::Error => ("other", tr("Hata")),
        Kind::Tool => ("other", tr("Araç")),
    };
    let redact = crate::redact::redact_snippet;
    // Etiket yalnız tür tek başına anlatmadığında doludur (bilinmeyen araç, onay kararı, tur özeti).
    let label = if st.label.trim().is_empty() { verb.to_owned() } else { redact(&st.label) };
    zodyvel_phone_proto::proto::StepView::new(kind, &label, &redact(&st.target))
}

impl AgentHub {
    /// Kategorisi ve adı koşula uyan ilk oturumun klasörü (Başlat menüsü, "Klasörü aç").
    pub fn folder_where(&self, fits: impl Fn(&str, &str) -> bool) -> Option<String> {
        self.lock().snapshot().agents.into_iter().filter(|s| fits(&s.category, &s.project)).find_map(|s| s.folder)
    }

    /// Adanın gördüğü: sekmesi kapalıyken oturum ve istek yoktur (hub yalnız widget için çalışıyordur).
    fn island_view(&self, mut snapshot: Snapshot) -> Snapshot {
        if !self.answers() {
            snapshot.agents.clear();
            snapshot.approvals.clear();
        }
        snapshot
    }

    /// Çember menünün oturum satırları; modül kapalıysa boş.
    pub(crate) fn briefs(&self) -> Vec<Brief> {
        if self.enabled() { brief::briefs(&self.lock().snapshot(), now_ms()) } else { Vec::new() }
    }

    fn lock(&self) -> MutexGuard<'_, state::State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Acil yayın (kullanıcı kararı, onay): beklemeden, ama çağıranı bekletmeden yayın iş parçacığında.
    fn publish(&self) {
        self.publisher.request(true);
    }

    /// Sıradan hook olayı: birleştirilerek yayılır.
    fn publish_soon(&self) {
        self.publisher.request(false);
    }

    fn emit_snapshot(&self, sent: &mut Sent) {
        let snapshot = self.lock().snapshot();
        crate::awake::working(last_working(&snapshot));
        let island = self.island_view(snapshot.clone());
        // Onaylar önce ve ayrı (küçük): ada kartı büyük görüntünün çözülmesini beklemez.
        let approvals = serde_json::to_string(&island.approvals).unwrap_or_default();
        if sent.approvals.as_deref() != Some(approvals.as_str()) {
            let _ = self.app.emit_to(crate::island::LABEL, "agents://approval", &island.approvals);
            sent.approvals = Some(approvals);
        }
        let waiting = zody_state(&snapshot) == "waiting";
        if sent.waiting != Some(waiting) {
            crate::widgets::waiting(waiting);
            sent.waiting = Some(waiting);
        }
        let zody = zody_state(&island);
        if sent.zody != Some(zody) {
            let _ = self.app.emit_to(crate::island::LABEL, "zody://state", ZodyState { state: zody });
            sent.zody = Some(zody);
        }
        // Açık oturumun tam hâli (W4b, derin analiz 4.3): yalnız ayrıntı ekranı açıkken ve değişince.
        let watched = self.watched.lock().unwrap_or_else(|p| p.into_inner()).clone();
        if let Some(full) = watched.and_then(|id| island.agents.iter().find(|s| s.id == id)) {
            let json = serde_json::to_string(full).unwrap_or_default();
            if sent.session.as_ref().is_none_or(|(id, last)| *id != full.id || *last != json) {
                if let Ok(raw) = serde_json::value::RawValue::from_string(json.clone()) {
                    let _ = self.app.emit_to(crate::island::LABEL, "agents://session", raw);
                }
                sent.session = Some((full.id.clone(), json));
            }
        }
        // Ayarlar penceresi (açıksa) yalnız son olay zamanlarını alır; güncelleme/çerçeve pencereleri hiçbir şey almaz.
        if self.app.get_webview_window(crate::settings::WINDOW_LABEL).is_some() {
            let json = serde_json::to_string(&snapshot.last_events).unwrap_or_default();
            emit_json(&self.app, crate::settings::WINDOW_LABEL, "agents://last", json, &mut sent.last);
        } else {
            sent.last = None;
        }
        // Masaüstü widget'ları (W3): pencere varsa asgari görüntü (onay, cevap, dosya yok); yoksa hiçbir iş yapılmaz.
        crate::widgets::fanout(&self.app, "agents://summary", || widget_agents(&snapshot, &slots(&self.app)));
        // Dock'un Zody paneli açıkken adsız satırlar (`nameless`).
        if crate::dock::panel_open("ai") {
            let _ = self.app.emit_to(crate::dock::FLYOUT, "dock://ai", nameless_rows(&snapshot));
        }
        // Çember menü açıkken durum noktaları; kapalıyken satırlar hiç kurulmaz.
        crate::cember::agents_changed(&self.app, || brief::briefs(&snapshot, now_ms()));
        // Ada her olayda yalnız özeti alır (son adımlar, cevabın başı); değişmediyse hiç gönderilmez.
        let json = serde_json::to_string(&island.into_summary()).unwrap_or_default();
        emit_json(&self.app, crate::island::LABEL, "agents://summary", json, &mut sent.summary);
        // Telefon köprüsü açıksa bağlı telefonlara değişen durum gider (kapalıyken hiçbir şey yapmaz).
        crate::phone::notify(&self.app);
    }

    pub fn enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    /// Raftan bırakılan dosyanın yolu (K5): `(gerçekten eklenir mi, pencere)`; oturum yoksa `None`.
    pub(crate) fn drop_route(&self, session: &str) -> Option<(bool, Option<Place>)> {
        let state = self.lock();
        state.drop_route(session).map(|live| (live, state.window(session)))
    }

    /// Adada görünüyor ve oradan cevap verilebiliyor.
    pub fn answers(&self) -> bool {
        self.enabled() && self.answers.load(Ordering::Relaxed)
    }

    /// Ada sekmesi kapanınca bekleyen istekler araca bırakılır; oturumlar widget için izlenmeye devam eder.
    pub fn set_answers(&self, answers: bool) {
        if self.answers.swap(answers, Ordering::Relaxed) == answers {
            return;
        }
        if !answers {
            self.lock().release_requests();
        }
        self.publish();
    }

    /// Kapanınca bekleyen istekler araca bırakılır ve oturumlar silinir (modül kapalıyken hiçbir şey tutulmaz).
    pub fn set_enabled(&self, enabled: bool) {
        if self.enabled.swap(enabled, Ordering::Relaxed) && !enabled {
            self.lock().release_all();
            self.publish();
        }
    }

    pub(crate) fn ingest(&self, provider: Provider, mode: Mode, payload: &Value) -> Option<state::Pending> {
        // Modül tam o an kapandıysa olay durumu yeniden doldurmasın.
        if !self.enabled() {
            return None;
        }
        let now = now_ms();
        let claude = provider == Provider::Claude;
        // Oturum adı ve uzaktan oturum işareti diskten, kilit dışında okunur.
        let mut annotated = meta::annotate(claude, payload, now);
        // L1: limite takılan turun bekleyişi. Kapalıysa köprü beklemez (bağlantı kapanır, araç kendi hâlinde kalır).
        // Yenilenme anı köprüden değil, Zodyvel'in okuduğu hesap dosyasından gelir.
        let limit = payload.get("zodyvel_limit").and_then(Value::as_bool) == Some(true);
        if limit {
            if crate::settings::current(&self.app).features.limit_resume == "off" {
                return None;
            }
            let account = payload.get("zodyvel_account").and_then(Value::as_str).unwrap_or("");
            let resets = statusline::limit_reset(account, now);
            let mut owned = annotated.take().unwrap_or_else(|| payload.clone());
            if let Some(obj) = owned.as_object_mut() {
                obj.remove("zodyvel_resets_at");
                if let Some(at) = resets {
                    obj.insert("zodyvel_resets_at".into(), Value::from(at));
                }
            }
            annotated = Some(owned);
        }
        let annotated_at = now_ms();
        let plan_off = payload.get("tool_name").and_then(Value::as_str) == Some(zodyvel_hook::PLAN_TOOL)
            && !crate::settings::current(&self.app).features.plan_review;
        let pending = {
            let mut state = self.lock();
            state.plan_off = plan_off;
            // Adada görünmeyen istek beklemez: araç kendi penceresinde sorar, oturumun durumu yine işlenir. Kilit
            // içinde bakılır: sekme tam o an kapandıysa `set_answers` bu isteği de bırakır.
            let mode = if self.answers() { mode } else { Mode::Observe };
            state.ingest(provider, mode, annotated.as_ref().unwrap_or(payload), now)
        };
        // Onay bekleyen istek hemen, diğer olaylar birleştirilerek yayılır; ikisi de bu iş parçacığını bekletmez.
        if pending.is_some() { self.publish() } else { self.publish_soon() }
        timing(payload, now, annotated_at);
        if let Some(session) = meta::wants_retitle(claude, payload) {
            self.retitle_later(session);
        }
        if limit && pending.is_some() {
            let source = payload.get("session_id").and_then(Value::as_str).unwrap_or("");
            let session = format!("{}:{source}", provider.as_str());
            if let Some(at) = self.lock().limit_reset(&session) {
                self.limit_later(session, at);
            }
        }
        pending
    }

    /// L1: yenilenme anından 2 dk sonra bir kez uyanır (tek uyuyan iş parçacığı, yoklama yok) ve kipe göre
    /// devam eder ya da sorar. Bekleyiş o arada değiştiyse durum bir şey yapmaz.
    fn limit_later(&self, session: String, resets_at: u64) {
        let app = self.app.clone();
        let _ = std::thread::Builder::new().name("zodyvel-limit".into()).spawn(move || {
            let due = resets_at + LIMIT_GRACE_MS;
            loop {
                let now = now_ms();
                if now >= due {
                    break;
                }
                // Uyku saatlerce sürebilir; saat ileri alınır ya da bilgisayar uyursa en geç 10 dk'da bir yeniden bakılır.
                std::thread::sleep(Duration::from_millis((due - now).min(10 * 60 * 1000)));
                let Some(hub) = app.try_state::<Arc<AgentHub>>() else { return };
                if !hub.enabled() || hub.lock().limit_reset(&session) != Some(resets_at) {
                    return;
                }
            }
            let Some(hub) = app.try_state::<Arc<AgentHub>>() else { return };
            if !hub.enabled() {
                return;
            }
            let mode = crate::settings::current(&app).features.limit_resume;
            let changed = match mode.as_str() {
                "off" => {
                    hub.lock().limit_dismiss(&session);
                    true
                }
                _ => hub.lock().limit_due(&session, resets_at, mode == "auto", now_ms()),
            };
            if changed {
                hub.publish();
            }
        });
    }

    /// Masaüstü başlığı tur bittikten sonra yazılır: 3 sn ve 15 sn sonra birer kez okunur, sonra durur
    /// (sürekli yoklama yok). Bulununca ad hemen güncellenir.
    fn retitle_later(&self, session: String) {
        let app = self.app.clone();
        let _ = std::thread::Builder::new().name("zodyvel-retitle".into()).spawn(move || {
            for (wait, last) in [(3, false), (12, true)] {
                std::thread::sleep(std::time::Duration::from_secs(wait));
                let Some(hub) = app.try_state::<Arc<AgentHub>>() else { return };
                if !hub.enabled() {
                    return;
                }
                if let Some(title) = meta::retitle(&session, last) {
                    let renamed = hub.lock().rename(&format!("claude:{session}"), &title);
                    if renamed {
                        hub.publish();
                    }
                    return;
                }
            }
        });
    }

    /// Zodyvel bir AI aracı oturumu başlattı (`session`: aracın oturum kimliği).
    pub(crate) fn launch(&self, session: &str, no: Option<u32>) {
        self.lock().launch(&format!("claude:{session}"), no);
        self.publish();
    }

    pub(crate) fn launch_ended(&self, session: &str) {
        self.lock().launch_ended(&format!("claude:{session}"));
        self.publish();
    }

    /// Kullanıcı Zodyvel'in görevini durdurdu (Faz 9, mini AI): oturum "Durduruldu" ile biter.
    pub(crate) fn stopped(&self, session: &str) {
        self.lock().stopped(&format!("claude:{session}"), now_ms());
        self.publish();
    }

    /// Adada açık AI aracı oturumlarının araç kimlikleri.
    pub(crate) fn claude_session_ids(&self) -> Vec<String> {
        self.lock().snapshot().agents.iter().filter_map(|s| s.id.strip_prefix("claude:").map(str::to_owned)).collect()
    }

    /// Telefon köprüsü (T2): telefona giden en az veri: oturum adı/durum/kısa adım ve onay özeti.
    /// Komut çıktısı, dosya içeriği, fark ve plan metni dahil değildir.
    pub(crate) fn phone_view(&self) -> zodyvel_phone_proto::proto::StateView {
        use zodyvel_phone_proto::proto::{ApprovalView, MAX_STEPS_VIEW, QuestionView, SessionView, StateView, clip};
        if !self.answers() {
            return StateView::default();
        }
        let snap = self.lock().snapshot();
        let sessions = snap
            .agents
            .iter()
            .filter(|s| !s.demo)
            .take(20)
            .map(|s| SessionView {
                id: s.id.clone(),
                tool: s.tool.to_owned(),
                name: clip(&s.project, 60),
                status: match s.status {
                    state::Status::Running => "running",
                    state::Status::WaitingInput => "waiting_input",
                    state::Status::WaitingApproval => "waiting_approval",
                    state::Status::Done => "done",
                    state::Status::Error => "error",
                }
                .to_owned(),
                step: clip(&crate::redact::redact_snippet(&s.step), 80),
                reply: None,
                folder: s.folder.as_deref().map(|f| clip(f.trim_end_matches(['\\', '/']).rsplit(['\\', '/']).next().unwrap_or(""), 60)).unwrap_or_default(),
                started: i64::try_from(s.turn_started_at.unwrap_or(s.started_at) / 1000).ok().filter(|t| *t > 0),
                steps: {
                    let skip = s.steps.len().saturating_sub(MAX_STEPS_VIEW);
                    s.steps[skip..].iter().map(phone_step).collect()
                },
            })
            .collect();
        let approvals = snap
            .approvals
            .iter()
            .filter(|a| !a.demo && a.actionable && !a.native_only && !a.closed_early)
            .take(10)
            .map(|a| ApprovalView {
                id: a.id.clone(),
                session: a.session_id.clone(),
                kind: match a.kind {
                    state::RequestKind::Permission => "permission",
                    state::RequestKind::Question => "question",
                    state::RequestKind::Plan => "plan",
                }
                .to_owned(),
                action: clip(&crate::redact::redact_snippet(&a.action), 140),
                questions: a
                    .questions
                    .iter()
                    .take(4)
                    .map(|q| QuestionView {
                        q: clip(&crate::redact::redact_snippet(&q.question), 200),
                        options: q.options.iter().take(8).map(|o| clip(&crate::redact::redact_snippet(&o.label), 80)).collect(),
                        multi: q.multi_select,
                    })
                    .collect(),
            })
            .collect();
        StateView { sessions, approvals, remote: None }
    }

    /// Bekleyen istek riskli mi: kısayolla izin verilmez (shortcuts.rs).
    pub(crate) fn risky(&self, id: &str) -> bool {
        self.lock().risky(id)
    }

    /// Telefondan gelen karar (izin ver/reddet, soru cevabı): ada ile aynı yol, hangisi önce cevaplarsa o geçerli.
    /// Telefon riski ve gerçek hedefi göstermez: riskli isteğe oradan yalnız ret geçer.
    pub(crate) fn decide_external(&self, id: &str, decision: Decision) -> Result<(), String> {
        let result = {
            let mut state = self.lock();
            if decision == Decision::Allow && state.risky(id) {
                return Err(tr("Riskli istek: izni bilgisayarda ver.").into());
            }
            state.decide(id, decision)
        };
        self.publish();
        result
    }

    pub(crate) fn expire(&self, id: &str) {
        self.lock().expire(id, now_ms());
        self.publish();
    }
}

/// "Bitti" gecikmesi ölçümü (Faz 7.2, yalnız tanı kaydı açıkken): köprü başladı → köprü gönderdi →
/// Zodyvel aldı → ad okundu → anlık görüntü yayınlandı. İçerik yazılmaz, yalnız olay adı ve süreler.
fn timing(payload: &Value, received: u64, annotated: u64) {
    if !crate::debuglog::enabled() {
        return;
    }
    let event = payload.get("hook_event_name").and_then(Value::as_str).unwrap_or("?");
    if !matches!(event, "Stop" | "StopFailure" | "UserPromptSubmit" | "Notification") {
        return;
    }
    let at = |key: &str| payload.get(key).and_then(Value::as_u64);
    let (spawned, sent) = (at("zodyvel_spawned"), at("zodyvel_sent"));
    let published = now_ms();
    let ms = |from: Option<u64>, to: u64| from.map_or("?".to_owned(), |f| to.saturating_sub(f).to_string());
    crate::debuglog::line(format!(
        "olcum: {event} kopru_basladi→gonderdi {} ms, gonderdi→aldi {} ms, ad {} ms, yayin {} ms",
        sent.map_or("?".to_owned(), |s| ms(spawned, s)),
        ms(sent, received),
        annotated.saturating_sub(received),
        published.saturating_sub(annotated),
    ));
}

pub fn init(app: &AppHandle, enabled: bool) {
    let hub = Arc::new(AgentHub {
        state: Mutex::new(state::State::default()),
        enabled: AtomicBool::new(enabled),
        answers: AtomicBool::new(enabled),
        app: app.clone(),
        publisher: Publisher::default(),
        watched: Mutex::new(None),
    });
    app.manage(hub.clone());
    let publisher = hub.clone();
    let _ = std::thread::Builder::new().name("zodyvel-agents-publish".into()).spawn(move || publish_loop(publisher));
    app.manage(setup::Setup::default());
    hookbin::ensure();
    let sweeper = hub.clone();
    let _ = std::thread::Builder::new().name("zodyvel-agents-sweep".into()).spawn(move || loop {
        // Olay gelmese de eski oturumlar listeden kalksın (terminal kapanıp SessionEnd gelmeyenler).
        std::thread::sleep(std::time::Duration::from_secs(5 * 60));
        if sweeper.lock().prune(now_ms()) {
            sweeper.publish_soon();
        }
        // Uzun süre susan oturum bilgisayarı uyanık tutmasın.
        crate::awake::refresh();
    });
    pipe::spawn(hub);
}

/// Masaüstü widget'larına giden asgari ajan görüntüsü (W3): yalnız ad, durum, adım başlığı ve zamanlar. Onay
/// istekleri, son cevap, değişen dosyalar ve adım ayrıntıları widget penceresine hiç gitmez. Son adımın yalnız
/// durumu kalır (`liveAgent` süren adımı buradan anlar). `account`: AI aracı oturumunun limit kartı (1 ya da 2).
/// `waiting`: onay ya da cevap bekleyen var (çentikteki sarı nokta ile aynı kural).
fn widget_agents(snapshot: &Snapshot, slot: &dyn Fn(Option<&str>) -> u8) -> Value {
    const KEEP: [&str; 12] = [
        "id", "tool", "project", "category", "status", "step", "startedAt", "lastSeen", "asleep", "demo", "statusSince", "turnStartedAt",
    ];
    let list = match serde_json::to_value(&snapshot.agents) {
        Ok(Value::Array(list)) => list,
        _ => Vec::new(),
    };
    let agents: Vec<Value> = list
        .into_iter()
        .zip(&snapshot.agents)
        .map(|(session, full)| {
            let mut slim = Map::new();
            if full.tool == "claude" {
                slim.insert("account".to_string(), slot(full.account.as_deref()).into());
            }
            for key in KEEP {
                if let Some(value) = session.get(key) {
                    slim.insert(key.to_string(), value.clone());
                }
            }
            let last = session.get("steps").and_then(Value::as_array).and_then(|steps| steps.last()).and_then(|step| step.get("state")).cloned();
            let mut step = Map::new();
            if let Some(state) = last {
                step.insert("state".to_string(), state);
            }
            slim.insert("steps".to_string(), Value::Array(if step.is_empty() { Vec::new() } else { vec![Value::Object(step)] }));
            Value::Object(slim)
        })
        .collect();
    let mut out = Map::new();
    out.insert("agents".to_string(), Value::Array(agents));
    out.insert("waiting".to_string(), Value::Bool(zody_state(snapshot) == "waiting"));
    Value::Object(out)
}

/// Hesap anahtarından limit kartının numarası, şu anki ayarlarla.
fn slots(app: &AppHandle) -> impl Fn(Option<&str>) -> u8 + use<> {
    let (prefs, first) = (crate::settings::current(app).limits, statusline::default_dir());
    move |key| statusline::slot_of(&prefs, &first, key)
}

/// Widget penceresi açılışta ister (sonrası `agents://summary`). Widget pencereleri ve modül açıkken Başlat menüsü çağırabilir.
#[tauri::command]
pub fn widgets_agents(window: tauri::WebviewWindow, hub: State<'_, Arc<AgentHub>>) -> Value {
    let widget = window.label() == crate::widgets::LABEL || window.label() == crate::widgets::DRAWER;
    if !widget && !crate::start::sees_agents(&window, window.app_handle()) {
        return Value::Null;
    }
    let slots = slots(window.app_handle());
    widget_agents(&hub.lock().snapshot(), &slots)
}

#[tauri::command]
pub fn agents_snapshot(hub: State<'_, Arc<AgentHub>>) -> Snapshot {
    let snapshot = hub.lock().snapshot();
    hub.island_view(snapshot)
}

/// Ayrıntısı açılan oturumu bildirir (`None`: ayrıntı kapandı) ve tam hâlini döndürür. Sonraki
/// değişiklikler yalnız bu oturum için `agents://session` ile gelir; özet her olayda hafif kalır.
#[tauri::command]
pub fn agents_watch(hub: State<'_, Arc<AgentHub>>, id: Option<String>) -> Option<state::Session> {
    let full = id.as_ref().and_then(|id| hub.lock().snapshot().agents.into_iter().find(|s| s.id == *id));
    *hub.watched.lock().unwrap_or_else(|p| p.into_inner()) = id;
    full
}

/// Yalnız Zody durumu (ilk açılışta; sonrası `zody://state`).
#[tauri::command]
pub fn zody_state_now(hub: State<'_, Arc<AgentHub>>) -> &'static str {
    let snapshot = hub.lock().snapshot();
    zody_state(&hub.island_view(snapshot))
}

/// `note`: yalnız "revise"da (plan: "şunu değiştir"); araca kullanıcının notu olarak gider.
#[tauri::command]
pub fn agents_decide(hub: State<'_, Arc<AgentHub>>, id: String, decision: String, note: Option<String>) -> Result<(), String> {
    let decision = match decision.as_str() {
        "allow" => Decision::Allow,
        // Hangi kuralın kaydedileceğini istek kaydı belirler (aracın kendi önerisi).
        "always" => Decision::AllowAlways(0),
        "deny" => Decision::Deny,
        "revise" => Decision::Revise(note.unwrap_or_default()),
        _ => return Err(tr("Geçersiz karar.").into()),
    };
    let result = hub.lock().decide(&id, decision);
    hub.publish();
    result
}

/// Seçenekli sorunun cevapları (soru metni → seçilen etiket[ler]).
#[tauri::command]
pub fn agents_answer(hub: State<'_, Arc<AgentHub>>, id: String, answers: Map<String, Value>) -> Result<(), String> {
    let result = hub.lock().decide(&id, Decision::Answer(answers));
    hub.publish();
    result
}

/// "Araçta cevapla": soru (ya da onay) aracın kendi penceresine bırakılır.
#[tauri::command]
pub fn agents_pass(hub: State<'_, Arc<AgentHub>>, id: String) -> Result<(), String> {
    let result = hub.lock().pass(&id);
    hub.publish();
    result
}

/// Ayrıntı ekranı: bir adımın içeriği. Dosya okuma kilit dışında yapılır.
/// Dosya OneDrive'da ve bulutta bekliyorsa okuma saniyeler sürebilir: ana iş parçacığında değil, bloklayan havuzda (2-A4).
#[tauri::command]
pub async fn agents_step(hub: State<'_, Arc<AgentHub>>, session: String, step: u64) -> Result<Option<content::StepContent>, String> {
    let Some(raw) = hub.lock().step_raw(&session, step) else { return Ok(None) };
    tauri::async_runtime::spawn_blocking(move || Some(content::build(&raw))).await.map_err(|e| e.to_string())
}

/// Onay kartındaki dosyaya tıklanınca: isteğin tam farkı (dosya henüz değişmedi).
#[tauri::command]
pub async fn agents_request_diff(hub: State<'_, Arc<AgentHub>>, id: String) -> Result<Option<content::StepContent>, String> {
    let Some(raw) = hub.lock().request_raw(&id) else { return Ok(None) };
    tauri::async_runtime::spawn_blocking(move || Some(content::build_request(&raw))).await.map_err(|e| e.to_string())
}

/// "Terminale git": oturumun çalıştığı pencereyi öne getirir, Windows Terminal'de sekmesini de seçer.
/// Sekme aranırken kısa süre beklenir: ana iş parçacığında değil, bloklayan havuzda.
#[tauri::command]
pub async fn agents_focus(hub: State<'_, Arc<AgentHub>>, session: String) -> Result<(), String> {
    let place = hub.lock().window(&session).ok_or(tr("Bu oturumun penceresi bilinmiyor."))?;
    bring(place).await
}

async fn bring(place: Place) -> Result<(), String> {
    let done = tauri::async_runtime::spawn_blocking(move || place.focus()).await.map_err(|e| e.to_string())?;
    if done { Ok(()) } else { Err(tr("Pencere bulunamadı ya da öne getirilemedi.").into()) }
}

/// Dock'un Zody karosu: ilgi isteyen oturumun penceresi öne gelir. Hangisi olduğu burada seçilir, dock'a oturum bilgisi
/// gitmez.
#[tauri::command]
pub async fn dock_ai_focus(hub: State<'_, Arc<AgentHub>>) -> Result<(), String> {
    let place = {
        let state = hub.lock();
        urgent(state.snapshot().agents.iter().map(|s| (s.id.as_str(), s.status, s.last_seen))).and_then(|id| state.window(&id))
    };
    bring(place.ok_or(tr("Öne getirilecek oturum yok."))?).await
}

/// Dock'un Zody panelindeki satırlar. Panele oturum kimliği, adı, projesi ya da onay metni gitmez (nameless.rs).
#[tauri::command]
pub fn dock_ai_rows(hub: State<'_, Arc<AgentHub>>) -> Vec<nameless::Row> {
    let snapshot = hub.lock().snapshot();
    nameless_rows(&snapshot)
}

/// Paneldeki "Oturuma git": anahtarın hangi oturum olduğu yalnız burada bilinir.
#[tauri::command]
pub async fn dock_ai_go(hub: State<'_, Arc<AgentHub>>, key: u32) -> Result<(), String> {
    let place = nameless::session_of(key).and_then(|id| hub.lock().window(&id));
    bring(place.ok_or(tr("Öne getirilecek oturum yok."))?).await
}

fn nameless_rows(snapshot: &Snapshot) -> Vec<nameless::Row> {
    nameless::rows(snapshot.agents.iter().map(|s| nameless::Seen {
        id: &s.id,
        started_at: s.started_at,
        status: s.status,
        status_since: s.status_since,
        last_seen: s.last_seen,
        holding: s.holding,
        busy: s.steps.last().is_some_and(|step| step.state == state::StepState::Now),
    }))
}

/// En çok ilgi isteyen oturum: onay, cevap bekleyen, hata, çalışan, biten; eşitse en son görülen (saf, testli).
fn urgent<'a>(sessions: impl Iterator<Item = (&'a str, state::Status, u64)>) -> Option<String> {
    use state::Status::*;
    let rank = |status| match status {
        WaitingApproval => 0,
        WaitingInput => 1,
        Error => 2,
        Running => 3,
        Done => 4,
    };
    sessions.min_by_key(|&(_, status, seen)| (rank(status), std::cmp::Reverse(seen))).map(|(id, ..)| id.to_owned())
}

/// Ajana not: `now` true ise bir sonraki araç çağrısında, değilse tur biterken iletilir.
#[tauri::command]
pub fn agents_note(app: AppHandle, hub: State<'_, Arc<AgentHub>>, session: String, text: String, now: bool) -> Result<(), String> {
    if !crate::settings::current(&app).features.agent_notes {
        return Err(tr("Ajana not kapalı (Ayarlar › Yapay zekâ).").into());
    }
    let result = hub.lock().add_note(&session, &text, now, now_ms());
    hub.publish();
    result
}

/// Boştaki AI aracı oturumuna adadan görev: tur sonunda bekleyen köprü AI aracını uyandırır.
#[tauri::command]
pub fn agents_task(app: AppHandle, hub: State<'_, Arc<AgentHub>>, session: String, text: String) -> Result<(), String> {
    if !crate::settings::current(&app).features.agent_notes {
        return Err(tr("Ajana not kapalı (Ayarlar › Yapay zekâ).").into());
    }
    let result = give_task(&app, &hub, &session, &text);
    hub.publish();
    result
}

fn give_task(app: &AppHandle, hub: &AgentHub, session: &str, text: &str) -> Result<(), String> {
    // Zodyvel'in başlattığı oturumda köprü beklemez: görev sürecin girdisine yazılır.
    // Karar ve durum değişimi tek kilit altında: arada süreç biterse kapanmış girdiye yazılmaz.
    let direct = {
        let mut state = hub.lock();
        if state.launched_live(session) { Some(state.direct_task(session, text, now_ms())) } else { None }
    };
    match direct {
        Some(text) => {
            let tool_id = session.strip_prefix("claude:").unwrap_or(session);
            text.and_then(|text| crate::tasks::send(app, tool_id, &text))
        }
        None => hub.lock().send_task(session, text, now_ms()),
    }
}

/// Otomatik modun engellediği işlem için "Yeniden denesin": çalışan oturuma not, boştakine görev. İzin vermez.
#[tauri::command]
pub fn agents_denied_retry(app: AppHandle, hub: State<'_, Arc<AgentHub>>, session: String, id: u64) -> Result<(), String> {
    if !crate::settings::current(&app).features.agent_notes {
        return Err(tr("Ajana not kapalı (Ayarlar › Yapay zekâ).").into());
    }
    let (text, as_note) = hub.lock().retry_text(&session, id)?;
    let result = if as_note { hub.lock().add_note(&session, &text, true, now_ms()) } else { give_task(&app, &hub, &session, &text) };
    if result.is_ok() {
        hub.lock().retry_sent(&session, id, as_note);
    }
    hub.publish();
    result
}

/// "Kalsın": engellenen işlem listeden çıkar.
#[tauri::command]
pub fn agents_denied_dismiss(hub: State<'_, Arc<AgentHub>>, session: String, id: u64) {
    hub.lock().denied_dismiss(&session, id);
    hub.publish();
}

/// L1: limite takılan oturuma "Devam".
#[tauri::command]
pub fn agents_limit_resume(hub: State<'_, Arc<AgentHub>>, session: String) -> Result<(), String> {
    let result = hub.lock().limit_resume(&session, now_ms());
    hub.publish();
    result
}

/// L1: limit bekleyişini bırak (AI aracı araçta kendi hâlinde kalır).
#[tauri::command]
pub fn agents_limit_dismiss(hub: State<'_, Arc<AgentHub>>, session: String) {
    hub.lock().limit_dismiss(&session);
    hub.publish();
}

/// Sıradaki notu geri al (henüz iletilmediyse).
#[tauri::command]
pub fn agents_note_remove(hub: State<'_, Arc<AgentHub>>, session: String, id: u64) -> Result<(), String> {
    let result = hub.lock().remove_note(&session, id);
    hub.publish();
    result
}

/// VS Code'un kurulu yeri (kullanıcı ya da makine kurulumu).
fn vscode() -> Option<std::path::PathBuf> {
    let under = |var: &str, rest: &[&str]| {
        let mut path = std::path::PathBuf::from(std::env::var_os(var)?);
        path.extend(rest);
        path.is_file().then_some(path)
    };
    under("LOCALAPPDATA", &["Programs", "Microsoft VS Code", "Code.exe"]).or_else(|| under("ProgramFiles", &["Microsoft VS Code", "Code.exe"]))
}

/// "VS Code ↗" düğmesi yalnız VS Code kuruluysa görünür.
#[tauri::command]
pub fn agents_editor_present() -> bool {
    vscode().is_some()
}

/// Oturumun klasörünü Gezgin'de (`folder`) ya da VS Code'da (`code`) açar. Yalnız var olan bir klasör açılır.
#[tauri::command]
pub fn agents_open(hub: State<'_, Arc<AgentHub>>, session: String, target: String) -> Result<(), String> {
    let folder = hub.lock().folder(&session).ok_or(tr("Bu oturumun klasörü bilinmiyor."))?;
    if !std::path::Path::new(&folder).is_dir() {
        return Err(tr("Klasör bulunamadı.").into());
    }
    match target.as_str() {
        "code" => {
            let code = vscode().ok_or(tr("VS Code bulunamadı."))?;
            std::process::Command::new(code).arg(&folder).spawn().map(|_| ()).map_err(|_| tr("VS Code açılamadı.").into())
        }
        _ if crate::win::shell_open(&folder) => Ok(()),
        _ => Err(tr("Klasör açılamadı.").into()),
    }
}

/// `kind`: "question", "plan" ya da (varsayılan) onay.
#[tauri::command]
pub fn agents_demo(hub: State<'_, Arc<AgentHub>>, kind: Option<String>) {
    let kind = match kind.as_deref() {
        Some("question") => state::RequestKind::Question,
        Some("plan") => state::RequestKind::Plan,
        _ => state::RequestKind::Permission,
    };
    hub.lock().demo_request(now_ms(), kind);
    hub.publish();
}

#[cfg(test)]
mod dock_tests {
    use super::state::Status;
    use super::urgent;

    #[test]
    fn dock_focus_picks_most_urgent() {
        let pick = |list: &[(&str, Status, u64)]| urgent(list.iter().copied());
        assert_eq!(pick(&[]), None);
        assert_eq!(pick(&[("a", Status::Running, 9), ("b", Status::WaitingApproval, 1), ("c", Status::Error, 5)]).as_deref(), Some("b"));
        // Aynı durumda en son görülen.
        assert_eq!(pick(&[("a", Status::Done, 2), ("b", Status::Done, 7)]).as_deref(), Some("b"));
    }
}
