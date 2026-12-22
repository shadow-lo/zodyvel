//! G8b: telefon çekirdeğinin dosya aktarımı, gerçek `phone-proto` köprüsüne (masaüstü sunucusu) karşı.
//! İki yönde SHA-256 özdeş gidiş-dönüş, cihaz kilidi kuralı, iptal, kopma, yasaklı uzantı, boyut, yol atlatma.
use p256::ecdsa::{signature::Signer as _, Signature, SigningKey};
use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use zodyvel_phone_core::*;
use zodyvel_phone_proto::devices::Vault;
use zodyvel_phone_proto::proto::*;
use zodyvel_phone_proto::server::*;
use zodyvel_phone_proto::xfer::{sha256_hex, Dir, XState, XferConfig, XferEvent};

#[derive(Default)]
struct MemVault(Mutex<Option<String>>);
impl Vault for MemVault {
    fn load(&self) -> Option<String> { self.0.lock().unwrap().clone() }
    fn store(&self, b: &str) -> Result<(), String> { *self.0.lock().unwrap() = Some(b.into()); Ok(()) }
    fn wipe(&self) -> Result<(), String> { *self.0.lock().unwrap() = None; Ok(()) }
}

/// Masaüstü: Gelenler klasörü + olay/denetim kaydı.
struct H {
    code: Mutex<Option<String>>,
    dir: PathBuf,
    events: Mutex<Vec<XferEvent>>,
    audits: Mutex<Vec<String>>,
}
impl Host for H {
    fn state(&self) -> StateView { StateView::default() }
    fn act(&self, _: &str, _: Action) -> Result<(), String> { Ok(()) }
    fn folders(&self) -> Vec<FolderItem> { vec![] }
    fn audit(&self, d: &str, w: &str, r: &str) { self.audits.lock().unwrap().push(format!("{d}:{w}:{r}")); }
    fn event(&self, e: Event) { if let Event::PairCode { code, .. } = e { *self.code.lock().unwrap() = Some(code); } }
    fn network_ok(&self) -> bool { true }
    fn xfer_config(&self) -> Option<XferConfig> { Some(XferConfig { max_bytes: 1024 * 1024 * 1024, dir: self.dir.clone() }) }
    fn xfer_event(&self, _d: &str, e: &XferEvent) { self.events.lock().unwrap().push(e.clone()); }
}

#[derive(Clone)]
struct Fake {
    key: Arc<Mutex<Option<SigningKey>>>,
    auth_ok: Arc<Mutex<bool>>,
    signs: Arc<Mutex<Vec<String>>>,
    notices: Arc<Mutex<Vec<Notice>>>,
    saved: Arc<Mutex<Vec<(PathBuf, String)>>>,
}
impl Fake {
    fn new() -> Self { Fake { key: Default::default(), auth_ok: Arc::new(Mutex::new(true)), signs: Default::default(), notices: Default::default(), saved: Default::default() } }
}
impl Platform for Fake {
    fn device_secure(&self) -> bool { true }
    fn device_name(&self) -> String { "Deneme Telefonu".into() }
    fn create_signing_key(&self, _c: &[u8]) -> Result<KeyInfo, String> {
        let sk = SigningKey::random(&mut rand::rngs::OsRng);
        let apub = zodyvel_phone_proto::pairing::hex(sk.verifying_key().to_encoded_point(false).as_bytes());
        *self.key.lock().unwrap() = Some(sk);
        Ok(KeyInfo { apub, attestation: vec![] })
    }
    fn sign(&self, m: &[u8], p: &Prompt) -> Result<Vec<u8>, String> {
        self.signs.lock().unwrap().push(p.title.clone());
        if !*self.auth_ok.lock().unwrap() { return Err("İptal edildi.".into()); }
        let s: Signature = self.key.lock().unwrap().as_ref().ok_or("anahtar yok")?.sign(m);
        Ok(s.to_der().as_bytes().to_vec())
    }
    fn authenticate(&self, _p: &Prompt) -> Result<(), String> { Ok(()) }
    fn wrap(&self, d: &[u8]) -> Result<Vec<u8>, String> { Ok(d.iter().map(|b| b ^ 0x5a).collect()) }
    fn unwrap(&self, d: &[u8]) -> Result<Vec<u8>, String> { Ok(d.iter().map(|b| b ^ 0x5a).collect()) }
    fn delete_keys(&self) -> Result<(), String> { Ok(()) }
    fn notice(&self, n: &Notice) { self.notices.lock().unwrap().push(n.clone()); }
    fn save_file(&self, p: &Path, name: &str) -> Result<String, String> { self.saved.lock().unwrap().push((p.to_path_buf(), name.to_owned())); Ok("Kaydedildi".into()) }
}

fn data(n: usize) -> Vec<u8> {
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    (0..n).map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x >> 24) as u8 }).collect()
}

fn wait_for(what: &str, f: impl Fn() -> bool) {
    let t0 = Instant::now();
    while !f() { assert!(t0.elapsed() < Duration::from_secs(15), "zaman aşımı: {what}"); std::thread::sleep(Duration::from_millis(25)); }
}

fn listing(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    v.sort();
    v
}

struct Env {
    b: Bridge,
    host: Arc<H>,
    core: Arc<Core>,
    fake: Fake,
    pc_dir: PathBuf,
    root: PathBuf,
    dev: String,
}
impl Drop for Env { fn drop(&mut self) { self.core.live_stop(); let _ = std::fs::remove_dir_all(&self.root); } }

/// Eşleşmiş, korumalı (donanım kanıtlı sayılan) telefon + canlı bağlantı.
fn env(tag: &str, protected: bool) -> Env {
    let root = std::env::temp_dir().join(format!("zv-g8b-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let pc_dir = root.join("pc-gelenler");
    std::fs::create_dir_all(&pc_dir).unwrap();
    let host = Arc::new(H { code: Default::default(), dir: pc_dir.clone(), events: Default::default(), audits: Default::default() });
    let b = Bridge::start(host.clone(), Arc::new(MemVault::default()), IpAddr::V4(Ipv4Addr::LOCALHOST), 0).unwrap();
    let fake = Fake::new();
    let core = Arc::new(Core::new(Box::new(fake.clone()), root.join("phone")));
    let mut q = b.open_pairing().unwrap();
    q.addr = b.addr().to_string();
    let begin = core.pair_begin(&q.to_json()).unwrap();
    wait_for("kod", || host.code.lock().unwrap().is_some());
    b.confirm_pairing_code(&begin.code).unwrap();
    core.pair_finish(true).unwrap();
    let dev = b.devices()[0].id.clone();
    if protected { b.mark_protected_for_tests(&dev); }
    core.live_start().unwrap();
    wait_for("bağlantı", || core.live_state().link == "connected" && core.live_state().hw.is_some());
    Env { b, host, core, fake, pc_dir, root, dev }
}

/// Kotlin'in yaptığını yapar: özgün baytları `outbox`a rastgele adla yazar.
fn stage(e: &Env, name: &str, bytes: &[u8]) -> StageFile {
    let out = e.core.outbox_dir();
    std::fs::create_dir_all(&out).unwrap();
    let p = out.join(format!("{:x}.bin", rand_id()));
    std::fs::write(&p, bytes).unwrap();
    StageFile { path: p.to_string_lossy().into_owned(), name: name.into(), size: bytes.len() as u64 }
}
fn rand_id() -> u64 { zodyvel_phone_proto::xfer::new_id().bytes().fold(7u64, |a, b| a.wrapping_mul(131).wrapping_add(u64::from(b))) }

#[test]
fn phone_to_pc_requires_device_lock_before_any_offer_then_roundtrips() {
    let e = env("p2pc", true);
    let bytes = data(300_000);
    let res = e.core.xfer_stage(vec![stage(&e, "IMG_4021.jpg", &bytes)]);
    assert_eq!((res.staged.len(), res.rejected.len()), (1, 0));
    assert_eq!(res.staged[0].name, "IMG_4021.jpg");

    // Cihaz kilidi iptal edilirse HİÇBİR teklif gitmez; dosya hazırlananlarda kalır.
    *e.fake.auth_ok.lock().unwrap() = false;
    assert_eq!(e.core.xfer_send_staged().unwrap_err(), ERR_CANCELED);
    std::thread::sleep(Duration::from_millis(600));
    assert!(e.host.events.lock().unwrap().is_empty(), "doğrulama olmadan masaüstü hiçbir teklif görmemeli");
    assert!(listing(&e.pc_dir).is_empty());
    assert_eq!(e.core.xfer_staged().len(), 1);

    *e.fake.auth_ok.lock().unwrap() = true;
    let before = e.fake.signs.lock().unwrap().len();
    assert_eq!(e.core.xfer_send_staged().unwrap(), 1);
    assert_eq!(e.fake.signs.lock().unwrap().len(), before + 1, "bir gönderi, bir doğrulama");
    wait_for("masaüstüne indi", || e.host.events.lock().unwrap().iter().any(|x| x.dir == Dir::In && x.state == XState::Done));
    assert_eq!(std::fs::read(e.pc_dir.join("IMG_4021.jpg")).unwrap(), bytes, "özgün baytlar, kayıpsız");
    let done = e.host.events.lock().unwrap().iter().find(|x| x.state == XState::Done).cloned().unwrap();
    assert_eq!(done.sha, sha256_hex(&bytes));
    wait_for("telefonda bitti", || e.core.live_state().xfers.iter().any(|x| x.dir == "out" && x.state == "done"));
    assert!(e.core.xfer_staged().is_empty());
    wait_for("geçici kopya silindi", || listing(&e.core.outbox_dir()).is_empty());
}

#[test]
fn multi_select_asks_device_lock_once() {
    let e = env("multi", true);
    let files: Vec<StageFile> = (0..3).map(|i| stage(&e, &format!("f{i}.png"), &data(5000 + i))).collect();
    assert_eq!(e.core.xfer_stage(files).staged.len(), 3);
    let before = e.fake.signs.lock().unwrap().len();
    assert_eq!(e.core.xfer_send_staged().unwrap(), 3);
    wait_for("üçü de indi", || listing(&e.pc_dir).len() == 3);
    assert_eq!(e.fake.signs.lock().unwrap().len(), before + 1, "çok dosyada tek doğrulama");
    assert_eq!(listing(&e.pc_dir), vec!["f0.png", "f1.png", "f2.png"]);
}

#[test]
fn pc_to_phone_needs_user_accept_with_device_lock_and_roundtrips() {
    let e = env("pc2p", true);
    let bytes = data(250_000);
    let src = e.root.join("belge.pdf");
    std::fs::write(&src, &bytes).unwrap();
    e.b.send_file(&e.dev, &src).unwrap();
    // Teklif kullanıcı dokunana dek bekler; hiçbir şey diske inmez.
    wait_for("teklif göründü", || e.core.live_state().xfers.iter().any(|x| x.dir == "in" && x.state == "offered"));
    assert!(listing(&e.core.inbox_dir()).is_empty());
    assert!(e.fake.notices.lock().unwrap().iter().any(|n| matches!(n, Notice::Info(t) if t.contains("dosya"))));
    assert!(!format!("{:?}", e.fake.notices.lock().unwrap()).contains("belge"), "dosya adı bildirimde yok");

    // İlk deneme: cihaz kilidi iptal → reddedilir, masaüstü "declined" görür.
    let id = e.core.live_state().xfers[0].id.clone();
    *e.fake.auth_ok.lock().unwrap() = false;
    assert_eq!(e.core.xfer_accept(&id).unwrap_err(), ERR_CANCELED);
    wait_for("masaüstü reddi", || e.host.events.lock().unwrap().iter().any(|x| x.dir == Dir::Out && matches!(&x.state, XState::Failed(w) if w == "declined")));
    assert!(listing(&e.core.inbox_dir()).is_empty(), "red sonrası dosya ya da yarım dosya yok");

    // İkinci teklif: kabul.
    *e.fake.auth_ok.lock().unwrap() = true;
    e.b.send_file(&e.dev, &src).unwrap();
    wait_for("ikinci teklif", || e.core.live_state().xfers.iter().any(|x| x.dir == "in" && x.state == "offered"));
    let id2 = e.core.live_state().xfers.iter().find(|x| x.state == "offered").unwrap().id.clone();
    e.core.xfer_accept(&id2).unwrap();
    wait_for("telefona indi", || e.core.inbox_list().iter().any(|f| f.name == "belge.pdf"));
    assert_eq!(std::fs::read(e.core.inbox_dir().join("belge.pdf")).unwrap(), bytes);
    wait_for("bildirim", || e.fake.notices.lock().unwrap().iter().any(|n| matches!(n, Notice::FileReceived)));
    assert!(!format!("{:?}", e.fake.notices.lock().unwrap()).contains("belge.pdf"));
    assert!(e.core.inbox_list().iter().all(|f| !f.name.ends_with(".zvpart")));
    // Dosyayı Galeri/İndirilenler'e kaydetmek kullanıcı dokunuşuyla olur.
    assert!(e.fake.saved.lock().unwrap().is_empty());
    e.core.xfer_save("belge.pdf").unwrap();
    assert_eq!(e.fake.saved.lock().unwrap()[0].1, "belge.pdf");
    assert!(e.core.xfer_save("../pair.json").is_err() && e.core.xfer_delete("..\\x").is_err() && e.core.xfer_save("yok.pdf").is_err());
    e.core.xfer_delete("belge.pdf").unwrap();
    assert!(e.core.inbox_list().is_empty());
}

#[test]
fn pc_offer_can_be_declined_and_blocked_names_never_reach_the_prompt() {
    let e = env("decline", true);
    let bad = e.root.join("kurulum.exe");
    std::fs::write(&bad, b"MZ...").unwrap();
    // Masaüstü tarafı engellemez (yalnız telefona gönderiyor), telefon çekirdeği teklifi tek bayt yazmadan reddeder.
    e.b.send_file(&e.dev, &bad).unwrap();
    wait_for("engellendi", || e.core.live_state().xfers.iter().any(|x| x.dir == "in" && x.state == "failed" && x.why.as_deref() == Some("ext")));
    assert!(listing(&e.core.inbox_dir()).is_empty());
    assert!(e.fake.signs.lock().unwrap().is_empty(), "yasaklı teklif için doğrulama sorulmaz");
    let ok = e.root.join("a.png");
    std::fs::write(&ok, data(4000)).unwrap();
    e.b.send_file(&e.dev, &ok).unwrap();
    wait_for("teklif", || e.core.live_state().xfers.iter().any(|x| x.state == "offered"));
    let id = e.core.live_state().xfers.iter().find(|x| x.state == "offered").unwrap().id.clone();
    e.core.xfer_decline(&id).unwrap();
    wait_for("red", || e.host.events.lock().unwrap().iter().any(|x| x.name == "a.png" && matches!(&x.state, XState::Failed(w) if w == "declined")));
    assert!(listing(&e.core.inbox_dir()).is_empty());
}

#[test]
fn stage_rejects_blocked_oversize_empty_and_outside_paths() {
    let e = env("stage", true);
    let evil = stage(&e, "virus.exe", b"MZ");
    let double = stage(&e, "x.pdf.exe", b"MZ");
    let empty = stage(&e, "bos.txt", b"");
    let big = stage(&e, "buyuk.bin", b"x");
    // 200 MB + 1 (seyrek dosya; yalnız boyut denetlenir)
    std::fs::OpenOptions::new().write(true).open(&big.path).unwrap().set_len(XFER_MAX + 1).unwrap();
    let outside_path = e.root.join("disarida.txt");
    std::fs::write(&outside_path, b"gizli").unwrap();
    let outside = StageFile { path: outside_path.to_string_lossy().into_owned(), name: "disarida.txt".into(), size: 5 };
    let traversal = StageFile { path: format!("{}/../../disarida.txt", e.core.outbox_dir().display()), name: "t.txt".into(), size: 5 };
    let ok = stage(&e, "..\\..\\Windows\\rapor.pdf", &data(2000));
    let r = e.core.xfer_stage(vec![evil.clone(), double, empty, big.clone(), outside, traversal, ok]);
    let why = |n: &str| r.rejected.iter().find(|x| x.name == n).map(|x| x.why.clone());
    assert_eq!(why("virus.exe").as_deref(), Some("ext"));
    assert_eq!(why("x.pdf.exe").as_deref(), Some("ext"));
    assert_eq!(why("bos.txt").as_deref(), Some("empty"));
    assert_eq!(why("buyuk.bin").as_deref(), Some("size"));
    assert_eq!(why("disarida.txt").as_deref(), Some("path"));
    assert_eq!(why("t.txt").as_deref(), Some("path"));
    assert_eq!(r.staged.len(), 1);
    assert_eq!(r.staged[0].name, "rapor.pdf", "ad temizlendi: yol parçaları atıldı");
    assert!(!Path::new(&evil.path).exists() && !Path::new(&big.path).exists(), "reddedilen geçici kopyalar silinir");
    assert!(outside_path.exists(), "outbox dışındaki dosyaya dokunulmaz");
}

#[test]
fn unprotected_phone_cannot_send_files() {
    let e = env("unprot", false);
    e.core.xfer_stage(vec![stage(&e, "a.png", &data(3000))]);
    let err = e.core.xfer_send_staged().unwrap_err();
    assert_eq!(err, zodyvel_phone_proto::devices::UNPROTECTED_DENIED);
    assert!(e.fake.signs.lock().unwrap().is_empty(), "korumasızda doğrulama bile sorulmaz");
}

#[test]
fn cancel_mid_transfer_leaves_no_partial_file_on_either_side() {
    let e = env("cancel", true);
    // Telefondan bilgisayara: iptal.
    let big = data(8 * 1024 * 1024);
    e.core.xfer_stage(vec![stage(&e, "buyuk.bin", &big)]);
    e.core.xfer_send_staged().unwrap();
    wait_for("başladı", || e.core.live_state().xfers.iter().any(|x| x.dir == "out" && x.state == "running" && x.done > 0) || !listing(&e.pc_dir).is_empty());
    let id = e.core.live_state().xfers.iter().find(|x| x.dir == "out").map(|x| x.id.clone()).unwrap();
    e.core.xfer_cancel(&id).unwrap();
    wait_for("iptal", || e.core.live_state().xfers.iter().any(|x| x.id == id && (x.state == "cancelled" || x.state == "done")));
    std::thread::sleep(Duration::from_millis(400));
    let l = listing(&e.pc_dir);
    assert!(l.iter().all(|n| !n.ends_with(".zvpart")), "yarım dosya kalmadı: {l:?}");
    wait_for("outbox boş", || listing(&e.core.outbox_dir()).is_empty());
}

#[test]
fn disconnect_mid_transfer_deletes_partial_files() {
    let e = env("drop", true);
    let bytes = data(12 * 1024 * 1024);
    let src = e.root.join("dev.bin");
    std::fs::write(&src, &bytes).unwrap();
    e.b.send_file(&e.dev, &src).unwrap();
    wait_for("teklif", || e.core.live_state().xfers.iter().any(|x| x.state == "offered"));
    let id = e.core.live_state().xfers[0].id.clone();
    e.core.xfer_accept(&id).unwrap();
    wait_for("yarım dosya var", || listing(&e.core.inbox_dir()).iter().any(|n| n.ends_with(".zvpart")));
    e.core.live_stop(); // bağlantı kopar
    wait_for("temizlik", || listing(&e.core.inbox_dir()).is_empty());
    assert!(e.core.inbox_list().is_empty());
}

#[test]
fn startup_removes_leftovers() {
    let root = std::env::temp_dir().join(format!("zv-g8b-left-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dir = root.join("phone");
    std::fs::create_dir_all(dir.join("inbox")).unwrap();
    std::fs::create_dir_all(dir.join("outbox")).unwrap();
    std::fs::write(dir.join("inbox").join(".zv-abc.zvpart"), b"yarim").unwrap();
    std::fs::write(dir.join("inbox").join("tam.png"), b"tam").unwrap();
    std::fs::write(dir.join("outbox").join("eski.bin"), b"x").unwrap();
    let core = Core::new(Box::new(Fake::new()), dir.clone());
    assert_eq!(listing(&dir.join("inbox")), vec!["tam.png"]);
    assert!(!dir.join("outbox").exists());
    assert_eq!(core.inbox_list()[0].name, "tam.png");
    let _ = std::fs::remove_dir_all(&root);
}
