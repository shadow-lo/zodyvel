//! G8b · Telefon tarafı dosya aktarımı (sözleşme: md/telefon-g8a.md). Ortak mantık `zodyvel_phone_proto::xfer`'dedir;
//! burası onu canlı bağlantıya, uygulama içi depoya ve cihaz kilidi kuralına bağlar.
//!
//! Kurallar:
//! - Gelen dosyalar uygulamanın ÖZEL klasörüne (`inbox`) iner; asla otomatik açılmaz. Galeri/İndirilenler'e yalnız
//!   kullanıcı dokununca (`xfer_save`) kopyalanır (Android tarafı).
//! - Giden dosyalar önce `outbox`a (özgün baytlarıyla) hazırlanır (Kotlin ContentResolver akışı), "hazırlananlar"
//!   listesinde bekler; gönder denince TEK cihaz kilidi doğrulaması (BiometricPrompt + Keystore imzası) istenir ve
//!   ancak ondan sonra teklif gider (protokol bunu zorlayamaz; burada zorlanır ve sınanır).
//! - Bilgisayardan gelen teklif kullanıcı dokunana dek bekler; kabulde cihaz kilidiyle imzalanır (`xy` + `n` + `sig`).
//! - Yarım dosyalar iptalde/kopmada silinir (alıcı `Drop`); dosya içeriği ve adı günlüğe/bildirime yazılmaz.
use super::live::{Cmd, Mem, Reply, ERR_CANCELED, ERR_DROPPED};
use super::*;
use std::sync::mpsc::channel;
use zodyvel_phone_proto::proto::{clip, RESTRICT_UNPROTECTED};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use zodyvel_phone_proto::client::Link;
use zodyvel_phone_proto::xfer::{accept_text, blocked_name, check_offer, cleanup_partials, sanitize_name, Dir, Outgoing, XState, Xfer, XferConfig, XferEvent};

/// Tek dosyanın en büyük boyutu (karar: 200 MB).
pub const XFER_MAX: u64 = 200 * 1024 * 1024;
/// Hazırlanan (gönderilmeyi bekleyen) en çok dosya.
pub const MAX_STAGED: usize = 20;
/// Bekleyen bilgisayar teklifleri (kullanıcı dokunana dek); fazlası `busy` ile reddedilir.
const MAX_OFFERS: usize = 3;
/// Arayüzde tutulan en çok aktarım satırı.
const KEEP_XFERS: usize = 8;

/// Arayüze giden aktarım satırı. Ad yalnız uygulama içinde görünür (ekran FLAG_SECURE; bildirimde yok).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct XferInfo {
    pub id: String,
    /// "in" (bilgisayardan) | "out" (bilgisayara)
    pub dir: &'static str,
    pub name: String,
    pub size: u64,
    pub done: u64,
    /// "offered" (kullanıcı kabulü bekleniyor) | "running" | "done" | "cancelled" | "failed"
    pub state: &'static str,
    pub why: Option<String>,
}

/// Gönderilmeyi bekleyen, hazırlanmış dosya.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct StagedInfo {
    pub id: String,
    pub name: String,
    pub size: u64,
}

#[derive(Clone, Debug)]
pub(crate) struct Staged {
    pub info: StagedInfo,
    pub path: PathBuf,
}

/// Kotlin'in hazırladığı dosya (özgün baytlar `outbox` altında rastgele adla).
#[derive(Deserialize, Debug, Clone)]
pub struct StageFile {
    pub path: String,
    pub name: String,
    #[serde(default)]
    pub size: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Rejected {
    pub name: String,
    pub why: String,
}

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct StageResult {
    pub staged: Vec<StagedInfo>,
    pub rejected: Vec<Rejected>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct InboxFile {
    pub name: String,
    pub size: u64,
    /// Unix saniye.
    pub modified: u64,
}

/// Canlı iş parçacığının aktarım belleği.
#[derive(Default)]
pub(crate) struct XMem {
    xfer: Xfer,
    /// Sırada bekleyen (kabul edilmemiş ya da önceki bitmemiş) giden dosyalar.
    queue: VecDeque<(Outgoing, PathBuf)>,
    /// Kimlik → outbox yolu (bitince silinir).
    paths: HashMap<String, PathBuf>,
    /// Kullanıcı kabulü bekleyen bilgisayar teklifleri: kimlik → `xo` iletisi.
    offers: HashMap<String, Value>,
}

fn cfg(core: &Core) -> XferConfig {
    XferConfig { max_bytes: XFER_MAX, dir: core.inbox_dir() }
}

fn state_str(s: &XState) -> (&'static str, Option<String>) {
    match s {
        XState::Offered => ("offered", None),
        XState::Running => ("running", None),
        XState::Done => ("done", None),
        XState::Cancelled => ("cancelled", None),
        XState::Failed(w) => ("failed", Some(w.clone())),
    }
}

impl Core {
    pub fn inbox_dir(&self) -> PathBuf {
        self.dir.join("inbox")
    }
    pub fn outbox_dir(&self) -> PathBuf {
        self.dir.join("outbox")
    }

    /// Süreç başında: önceki süreçten kalan hazırlanmış dosyalar ve yarım gelenler silinir.
    pub(crate) fn xfer_startup(&self) {
        let _ = std::fs::remove_dir_all(self.outbox_dir());
        cleanup_partials(&self.inbox_dir());
    }

    fn shared(&self) -> std::sync::MutexGuard<'_, live::Shared> {
        self.live_shared.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Kotlin'in `outbox`a kopyaladığı dosyaları hazırlar: yol `outbox` altında olmalı; yasaklı uzantı, boş ya da
    /// büyük dosya reddedilir ve silinir. Dosya adı temizlenir.
    pub fn xfer_stage(&self, files: Vec<StageFile>) -> StageResult {
        let out = self.outbox_dir();
        let mut res = StageResult::default();
        for f in files {
            let shown = sanitize_name(&f.name);
            let p = PathBuf::from(&f.path);
            // Yol atlatma: yalnız `outbox`un doğrudan çocuğu kabul edilir; başka yere işaret eden hiçbir şeye dokunulmaz.
            let inside = p.parent() == Some(out.as_path()) && p.file_name().is_some_and(|n| !n.to_string_lossy().contains(['/', '\\']));
            if !inside {
                res.rejected.push(Rejected { name: shown, why: "path".into() });
                continue;
            }
            let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            let why = if blocked_name(&shown) || blocked_name(&f.name) {
                Some("ext")
            } else if size == 0 {
                Some("empty")
            } else if size > XFER_MAX {
                Some("size")
            } else if self.shared().staged.len() >= MAX_STAGED {
                Some("many")
            } else {
                None
            };
            if let Some(why) = why {
                let _ = std::fs::remove_file(&p);
                res.rejected.push(Rejected { name: shown, why: why.into() });
                continue;
            }
            let info = StagedInfo { id: zodyvel_phone_proto::xfer::new_id(), name: shown, size };
            self.shared().staged.push(Staged { info: info.clone(), path: p });
        }
        res.staged = self.xfer_staged();
        self.platform.changed();
        res
    }

    /// Kotlin'den gelen (seçici ya da paylaşım) JSON: `files` hazırlanır, `rejected` (kaynak/okuma/boyut) sonuca eklenir.
    pub fn xfer_share(&self, files: Value, rejected: Value) -> StageResult {
        let files: Vec<StageFile> = serde_json::from_value(files).unwrap_or_default();
        let pre: Vec<Rejected> = serde_json::from_value::<Vec<Rejected>>(rejected).unwrap_or_default();
        let mut res = self.xfer_stage(files);
        let mut all = pre;
        all.append(&mut res.rejected);
        res.rejected = all;
        res
    }

    pub fn xfer_staged(&self) -> Vec<StagedInfo> {
        self.shared().staged.iter().map(|s| s.info.clone()).collect()
    }

    /// Bir (ya da hepsini) hazırlanmış dosyayı atar ve siler.
    pub fn xfer_unstage(&self, id: Option<&str>) {
        let gone: Vec<Staged> = {
            let mut s = self.shared();
            let (gone, keep): (Vec<_>, Vec<_>) = s.staged.drain(..).partition(|x| id.is_none_or(|i| x.info.id == i));
            s.staged = keep;
            gone
        };
        for g in gone {
            let _ = std::fs::remove_file(g.path);
        }
        self.platform.changed();
    }

    /// Hazırlanan dosyaları bilgisayara yollar: TEK cihaz kilidi doğrulaması, sonra teklifler sırayla gider.
    /// Korumasız telefonda (O9) aktarım kapalıdır. Dönen sayı: kuyruğa alınan dosya.
    pub fn xfer_send_staged(&self) -> Result<usize, String> {
        let staged: Vec<Staged> = self.shared().staged.clone();
        if staged.is_empty() {
            return Err("Gönderilecek dosya yok.".into());
        }
        if RESTRICT_UNPROTECTED && self.shared().hw == Some(false) {
            return Err(zodyvel_phone_proto::devices::UNPROTECTED_DENIED.into());
        }
        let mut files = Vec::new();
        for s in &staged {
            let out = Outgoing::open_named(&s.path, Some(&s.info.name), XFER_MAX).map_err(|e| format!("{}: {e}", s.info.name))?;
            files.push((out, s.path.clone()));
        }
        let n = files.len();
        let sub = if n == 1 { clip(&staged[0].info.name, 40) } else { format!("{n} dosya") };
        let (tx, rx) = channel();
        self.send_cmd(Cmd::XSend { files, prompt: Prompt { title: "Zodyvel · Dosya gönder".into(), subtitle: format!("{sub} bilgisayara gönderilecek") }, reply: tx })?;
        Self::wait(rx)?;
        // Dosyalar artık aktarımın (kuyruğun) elinde; hazırlananlar listesi boşalır, dosyaları aktarım siler.
        self.shared().staged.retain(|s| !staged.iter().any(|x| x.info.id == s.info.id));
        self.platform.changed();
        Ok(n)
    }

    /// Bilgisayarın teklifini kabul eder: dosyaya bağlı imza için cihaz kilidi sorulur. İptal edilirse teklif reddedilir.
    pub fn xfer_accept(&self, id: &str) -> Result<(), String> {
        let (tx, rx) = channel();
        self.send_cmd(Cmd::XAccept { id: id.to_owned(), reply: tx })?;
        Self::wait(rx)
    }
    pub fn xfer_decline(&self, id: &str) -> Result<(), String> {
        self.send_cmd(Cmd::XDecline { id: id.to_owned() })
    }
    /// Süren aktarımı (her iki yön) iptal eder; yarım dosya silinir.
    pub fn xfer_cancel(&self, id: &str) -> Result<(), String> {
        self.send_cmd(Cmd::XCancel { id: id.to_owned() })
    }

    /// Gelen kutusu (uygulamanın özel klasörü), en yeni başta.
    pub fn inbox_list(&self) -> Vec<InboxFile> {
        let Ok(rd) = std::fs::read_dir(self.inbox_dir()) else { return Vec::new() };
        let mut v: Vec<InboxFile> = rd
            .flatten()
            .filter(|e| e.path().extension().is_none_or(|x| x != zodyvel_phone_proto::xfer::PART_EXT))
            .filter_map(|e| {
                let m = e.metadata().ok().filter(|m| m.is_file())?;
                let modified = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
                Some(InboxFile { name: e.file_name().to_string_lossy().into_owned(), size: m.len(), modified })
            })
            .collect();
        v.sort_by(|a, b| b.modified.cmp(&a.modified).then(a.name.cmp(&b.name)));
        v
    }

    /// Gelen kutusundaki dosya yolu; ad düz dosya adı olmalı (yol atlatma yok).
    fn inbox_path(&self, name: &str) -> Result<PathBuf, String> {
        if name.is_empty() || name.contains(['/', '\\']) || name == "." || name == ".." || sanitize_name(name) != name {
            return Err("Geçersiz dosya adı.".into());
        }
        let p = self.inbox_dir().join(name);
        if p.is_file() { Ok(p) } else { Err("Dosya bulunamadı.".into()) }
    }

    /// Kullanıcı dokununca: dosya Galeri/İndirilenler'e kopyalanır (Android). Özgün dosya gelen kutusunda kalır.
    pub fn xfer_save(&self, name: &str) -> Result<String, String> {
        let p = self.inbox_path(name)?;
        self.platform.save_file(&p, name)
    }

    pub fn xfer_delete(&self, name: &str) -> Result<(), String> {
        let p = self.inbox_path(name)?;
        std::fs::remove_file(p).map_err(|_| "Dosya silinemedi.".to_string())?;
        self.platform.changed();
        Ok(())
    }

    pub(crate) fn xfer_lists(&self) -> (Vec<XferInfo>, Vec<StagedInfo>, Vec<InboxFile>) {
        let (xfers, staged) = {
            let s = self.shared();
            (s.xfers.clone(), s.staged.iter().map(|x| x.info.clone()).collect())
        };
        (xfers, staged, self.inbox_list())
    }
}

// ---------------------------------------------------------------------------------- canlı iş parçacığı

fn upsert(core: &Core, e: &XferEvent) {
    let (state, why) = state_str(&e.state);
    let info = XferInfo { id: e.id.clone(), dir: if e.dir == Dir::In { "in" } else { "out" }, name: e.name.clone(), size: e.size, done: e.done, state, why };
    let mut s = core.shared();
    s.xfers.retain(|x| x.id != info.id);
    s.xfers.insert(0, info);
    while s.xfers.len() > KEEP_XFERS {
        // Bitmişler önce düşer; süren satır korunur.
        let at = s.xfers.iter().rposition(|x| x.state != "running" && x.state != "offered").unwrap_or(s.xfers.len() - 1);
        s.xfers.remove(at);
    }
}

fn set_info(core: &Core, id: &str, name: &str, size: u64, dir: &'static str, state: &'static str, why: Option<&str>) {
    let mut s = core.shared();
    s.xfers.retain(|x| x.id != id);
    s.xfers.insert(0, XferInfo { id: id.to_owned(), dir, name: name.to_owned(), size, done: 0, state, why: why.map(str::to_owned) });
    s.xfers.truncate(KEEP_XFERS);
}

/// Motorun olaylarını arayüze ve platforma iletir; biten gelen dosya bildirilir; biten giden dosyanın geçici kopyası silinir;
/// sıradaki dosya başlar. `Err(())`: bağlantı koptu.
fn flush(core: &Core, link: &mut Link, mem: &mut Mem) -> Result<(), ()> {
    let evs = mem.x.xfer.take_events();
    let any = !evs.is_empty();
    for e in &evs {
        upsert(core, e);
        let ended = matches!(e.state, XState::Done | XState::Cancelled | XState::Failed(_));
        if e.dir == Dir::In && e.state == XState::Done {
            // İçeriksiz: dosya adı bildirime girmez.
            core.platform.notice(&Notice::FileReceived);
        }
        if e.dir == Dir::Out && ended {
            if let Some(p) = mem.x.paths.remove(&e.id) {
                let _ = std::fs::remove_file(p);
            }
        }
    }
    pump_queue(core, link, mem)?;
    if any {
        core.platform.changed();
    }
    Ok(())
}

/// Önceki giden aktarım bitince sıradaki dosyanın teklifini yollar.
fn pump_queue(core: &Core, link: &mut Link, mem: &mut Mem) -> Result<(), ()> {
    while !mem.x.xfer.sending() {
        let Some((out, path)) = mem.x.queue.pop_front() else { break };
        let (id, name, size) = (out.id.clone(), out.name.clone(), out.size);
        match mem.x.xfer.begin_send(out) {
            Ok(offer) => {
                mem.x.paths.insert(id, path);
                if link.send(offer).is_err() {
                    return Err(());
                }
                // `begin_send` bir "offered" olayı üretti.
                for e in mem.x.xfer.take_events() {
                    upsert(core, &e);
                }
            }
            Err(why) => {
                let _ = std::fs::remove_file(path);
                set_info(core, &id, &name, size, "out", "failed", Some(&clip(&why, 60)));
            }
        }
    }
    Ok(())
}

/// `Err(())`: bağlantı koptu.
pub(crate) fn run_send(core: &Core, link: &mut Link, mem: &mut Mem, files: Vec<(Outgoing, PathBuf)>, prompt: Prompt, reply: Reply<()>) -> Result<(), ()> {
    // Cihaz kilidi kuralı: HİÇBİR teklif, bu doğrulama olmadan gitmez (çok dosyada tek doğrulama).
    let ids: Vec<&str> = files.iter().map(|(o, _)| o.id.as_str()).collect();
    let challenge = format!("zodyvel-xfer-send-v1:{}", ids.join(","));
    if let Err(e) = core.signer(prompt).sign(challenge.as_bytes()) {
        let _ = reply.send(Err(if e.contains("İptal") { ERR_CANCELED.into() } else { e }));
        return Ok(());
    }
    mem.x.queue.extend(files);
    let r = pump_queue(core, link, mem);
    let _ = reply.send(if r.is_ok() { Ok(()) } else { Err(ERR_DROPPED.into()) });
    r?;
    core.platform.changed();
    Ok(())
}

pub(crate) fn run_accept(core: &Core, link: &mut Link, mem: &mut Mem, id: &str, reply: Reply<()>) -> Result<(), ()> {
    let Some(offer) = mem.x.offers.remove(id) else {
        let _ = reply.send(Err("Bu teklif artık yok.".into()));
        return Ok(());
    };
    let replies = mem.x.xfer.handle(Some(&cfg(core)), &offer, false);
    let Some(mut xy) = replies.into_iter().next() else {
        let _ = reply.send(Err("Teklif işlenemedi.".into()));
        return Ok(());
    };
    if xy.get("ok").and_then(Value::as_bool) == Some(true) {
        let (sha, size, name) = (str_of(&offer, "sha"), offer.get("size").and_then(Value::as_u64).unwrap_or(0), sanitize_name(&str_of(&offer, "name")));
        let prompt = Prompt { title: "Zodyvel · Dosya kabul".into(), subtitle: format!("{} · {} bayt", clip(&name, 40), size) };
        match link.sign_text(&accept_text(id, &sha, size), &core.signer(prompt)) {
            Ok((n, sig)) => {
                xy["n"] = json!(n);
                xy["sig"] = json!(hex(&sig));
            }
            Err(e) => {
                // Doğrulama iptal/hata: kabul edilmedi; bilgisayara red gider, geçici dosya silinir.
                let _ = mem.x.xfer.cancel(id, "declined");
                let _ = mem.x.xfer.take_events();
                set_info(core, id, &name, size, "in", "cancelled", None);
                let _ = reply.send(Err(if e.contains("İptal") { ERR_CANCELED.into() } else { e }));
                core.platform.changed();
                return link.send(json!({"t": "xy", "id": id, "ok": false, "why": "declined"})).map_err(|_| ());
            }
        }
    }
    let sent = link.send(xy).map_err(|_| ());
    let _ = reply.send(if sent.is_ok() { Ok(()) } else { Err(ERR_DROPPED.into()) });
    sent?;
    flush(core, link, mem)
}

pub(crate) fn run_decline(core: &Core, link: &mut Link, mem: &mut Mem, id: &str) -> Result<(), ()> {
    if mem.x.offers.remove(id).is_some() {
        set_info(core, id, "", 0, "in", "cancelled", None);
        core.platform.changed();
        return link.send(json!({"t": "xy", "id": id, "ok": false, "why": "declined"})).map_err(|_| ());
    }
    run_cancel(core, link, mem, id)
}

pub(crate) fn run_cancel(core: &Core, link: &mut Link, mem: &mut Mem, id: &str) -> Result<(), ()> {
    // Sıradaki (henüz teklif edilmemiş) dosya: kuyruktan çıkar.
    if let Some(at) = mem.x.queue.iter().position(|(o, _)| o.id == id) {
        if let Some((o, p)) = mem.x.queue.remove(at) {
            let _ = std::fs::remove_file(p);
            set_info(core, id, &o.name, o.size, "out", "cancelled", None);
        }
        core.platform.changed();
        return Ok(());
    }
    for m in mem.x.xfer.cancel(id, "cancelled") {
        link.send(m).map_err(|_| ())?;
    }
    flush(core, link, mem)
}

/// Bilgisayardan gelen aktarım iletisi (`xo xy xc xa xf xx`).
pub(crate) fn on_message(core: &Core, link: &mut Link, mem: &mut Mem, m: &Value) -> Result<(), ()> {
    let t = m.get("t").and_then(Value::as_str).unwrap_or("");
    let id = m.get("id").and_then(Value::as_str).unwrap_or("").to_owned();
    match t {
        "xo" => {
            let name = sanitize_name(&str_of(m, "name"));
            let size = m.get("size").and_then(Value::as_u64).unwrap_or(0);
            let cs = m.get("cs").and_then(Value::as_u64).unwrap_or(0) as usize;
            let reject = |why: &str| json!({"t": "xy", "id": id, "ok": false, "why": why});
            let bad_id = id.is_empty() || id.len() > 32 || !id.bytes().all(|b| b.is_ascii_alphanumeric());
            if bad_id {
                return Ok(());
            }
            if mem.x.offers.len() >= MAX_OFFERS || mem.x.offers.contains_key(&id) {
                return link.send(reject("busy")).map_err(|_| ());
            }
            if let Err(why) = check_offer(&cfg(core), &str_of(m, "name"), size, cs) {
                set_info(core, &id, &name, size, "in", "failed", Some(why));
                core.platform.changed();
                return link.send(reject(why)).map_err(|_| ());
            }
            mem.x.offers.insert(id.clone(), m.clone());
            set_info(core, &id, &name, size, "in", "offered", None);
            // İçeriksiz: dosya adı bildirimde yok.
            core.platform.notice(&Notice::Info("Bilgisayar dosya göndermek istiyor.".into()));
            core.platform.changed();
            Ok(())
        }
        "xx" if mem.x.offers.remove(&id).is_some() => {
            set_info(core, &id, "", 0, "in", "cancelled", None);
            core.platform.changed();
            Ok(())
        }
        _ => {
            // `xy` (bilgisayarın kabulü) imza taşımaz: telefon göndericidir, doğrulanmış sayılır.
            for r in mem.x.xfer.handle(Some(&cfg(core)), m, true) {
                link.send(r).map_err(|_| ())?;
            }
            flush(core, link, mem)
        }
    }
}

/// Zaman aşımı denetimi (oturum döngüsü uyandıkça).
pub(crate) fn tick(core: &Core, link: &mut Link, mem: &mut Mem) -> Result<(), ()> {
    for m in mem.x.xfer.tick() {
        link.send(m).map_err(|_| ())?;
    }
    flush(core, link, mem)
}

/// Bağlantı bitti: aktarımlar iptal, yarım dosyalar ve sıradaki geçici kopyalar silinir.
pub(crate) fn drop_all(core: &Core, mem: &mut Mem) {
    mem.x.xfer.abort_all("disconnected");
    for e in mem.x.xfer.take_events() {
        upsert(core, &e);
    }
    for (_, p) in mem.x.queue.drain(..) {
        let _ = std::fs::remove_file(p);
    }
    for (_, p) in mem.x.paths.drain() {
        let _ = std::fs::remove_file(p);
    }
    for (id, _) in mem.x.offers.drain() {
        set_info(core, &id, "", 0, "in", "cancelled", None);
    }
    core.platform.changed();
}

fn str_of(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or_default().to_owned()
}


impl XMem {
    /// Süren ya da sıradaki aktarım var mı (oturum döngüsü sessizlik denetimi için uyanır).
    pub(crate) fn busy(&self) -> bool {
        self.xfer.busy() || !self.queue.is_empty()
    }
}
