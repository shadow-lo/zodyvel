//! G8a dosya aktarımı sınamaları: gerçek soketlerle iki yönde SHA-256 özdeş gidiş-dönüş, iptal, kopma, yasaklı uzantı,
//! yol atlatma adları, boyut sınırı, bozuk parça/özet, imzasız kabul.
use p256::ecdsa::{signature::Signer, Signature, SigningKey};
use serde_json::{json, Value};
use std::net::{IpAddr, Ipv4Addr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use zodyvel_phone_proto::devices::*;
use zodyvel_phone_proto::pairing::*;
use zodyvel_phone_proto::proto::*;
use zodyvel_phone_proto::server::*;
use zodyvel_phone_proto::session::*;
use zodyvel_phone_proto::xfer::*;

#[derive(Default)]
struct MemVault(Mutex<Option<String>>);
impl Vault for MemVault {
    fn load(&self) -> Option<String> { self.0.lock().unwrap().clone() }
    fn store(&self, b: &str) -> Result<(), String> { *self.0.lock().unwrap() = Some(b.into()); Ok(()) }
    fn wipe(&self) -> Result<(), String> { *self.0.lock().unwrap() = None; Ok(()) }
}

#[derive(Default)]
struct TestHost {
    code: Mutex<Option<String>>,
    cfg: Mutex<Option<XferConfig>>,
    events: Mutex<Vec<XferEvent>>,
    audits: Mutex<Vec<String>>,
}
impl Host for TestHost {
    fn state(&self) -> StateView { StateView::default() }
    fn act(&self, _d: &str, _a: Action) -> Result<(), String> { Ok(()) }
    fn folders(&self) -> Vec<FolderItem> { vec![] }
    fn audit(&self, d: &str, w: &str, r: &str) { self.audits.lock().unwrap().push(format!("{d}:{w}:{r}")); }
    fn event(&self, e: Event) { if let Event::PairCode { code, .. } = e { *self.code.lock().unwrap() = Some(code); } }
    fn network_ok(&self) -> bool { true }
    fn xfer_config(&self) -> Option<XferConfig> { self.cfg.lock().unwrap().clone() }
    fn xfer_event(&self, _device: &str, e: &XferEvent) { self.events.lock().unwrap().push(e.clone()); }
}

struct Phone { kp: Keypair, sk: SigningKey }
impl Phone {
    fn new() -> Self { Phone { kp: generate_keypair(), sk: SigningKey::random(&mut rand::rngs::OsRng) } }
    fn apub(&self) -> String { hex(self.sk.verifying_key().to_encoded_point(false).as_bytes()) }
}

fn conn(addr: std::net::SocketAddr, mode: u8) -> TcpStream {
    use std::io::Write;
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    s.write_all(&[mode]).unwrap();
    s
}
type Ch = Channel<TcpStream>;
fn rj(ch: &mut Ch) -> Value { serde_json::from_slice(&ch.recv().unwrap()).unwrap() }
fn sj(ch: &mut Ch, v: Value) { ch.send(v.to_string().as_bytes()).unwrap(); }

struct Env {
    b: Bridge,
    host: Arc<TestHost>,
    ph: Phone,
    dir: PathBuf,
    dev: String,
    fp: String,
    _tmp: Tmp,
}
struct Tmp(PathBuf);
impl Drop for Tmp { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

fn tmpdir(tag: &str) -> Tmp {
    let p = std::env::temp_dir().join(format!("zv-g8a-{tag}-{}", new_id()));
    std::fs::create_dir_all(&p).unwrap();
    Tmp(p)
}

/// Eşleşmiş, korumalı telefon ve Gelenler klasörü olan köprü.
fn env(tag: &str, max: u64) -> Env {
    let tmp = tmpdir(tag);
    let dir = tmp.0.join("Gelenler");
    let host = Arc::new(TestHost::default());
    *host.cfg.lock().unwrap() = Some(XferConfig { max_bytes: max, dir: dir.clone() });
    let b = Bridge::start(host.clone(), Arc::new(MemVault::default()), IpAddr::V4(Ipv4Addr::LOCALHOST), 0).unwrap();
    let ph = Phone::new();
    let qr = b.open_pairing().unwrap();
    let mut ch = connect(conn(b.addr(), MODE_PAIR), &ph.kp, &qr.token_bytes(), Trust::PinnedKey(&hex_decode(&qr.fp).unwrap())).unwrap();
    sj(&mut ch, json!({"t":"hello","name":"Deneme Telefonu","apub":ph.apub()}));
    let t0 = Instant::now();
    while host.code.lock().unwrap().is_none() { assert!(t0.elapsed() < Duration::from_secs(5)); std::thread::sleep(Duration::from_millis(20)); }
    { let c = host.code.lock().unwrap().clone().unwrap(); b.confirm_pairing_code(&c).unwrap(); }
    sj(&mut ch, json!({"t":"pc","ok":true}));
    assert_eq!(rj(&mut ch)["t"], "paired");
    let dev = b.devices()[0].id.clone();
    b.mark_protected_for_tests(&dev);
    Env { b, host, ph, dir, dev, fp: qr.fp, _tmp: tmp }
}

fn open_ch(e: &Env) -> Ch {
    let mut ch = connect(conn(e.b.addr(), MODE_NORMAL), &e.ph.kp, b"", Trust::PinnedKey(&hex_decode(&e.fp).unwrap())).unwrap();
    assert_eq!(rj(&mut ch)["t"], "device");
    ch
}

/// Yalnız aktarım iletilerini okur (durum/ping gibi diğerlerini atlar).
fn rx(ch: &mut Ch) -> Value {
    loop {
        let m = rj(ch);
        if m["t"].as_str().is_some_and(|t| t.len() == 2 && t.starts_with('x')) { return m; }
    }
}

fn data(n: usize) -> Vec<u8> {
    // Kendini tekrar etmeyen, deterministik sahte rastgele içerik.
    let mut x = 0x1234_5678_9abc_def0u64;
    (0..n).map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x >> 24) as u8 }).collect()
}

fn write_file(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, bytes).unwrap();
    p
}

fn listing(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    v.sort();
    v
}

fn wait_for(what: &str, mut f: impl FnMut() -> bool) {
    let t0 = Instant::now();
    while !f() { assert!(t0.elapsed() < Duration::from_secs(10), "zaman aşımı: {what}"); std::thread::sleep(Duration::from_millis(20)); }
}

/// Telefon gönderici: `Xfer` makinesiyle teklif yollar, cevapları işler; sonuç `xf` ya da `xx`/ret.
fn phone_send(ch: &mut Ch, path: &Path) -> (String, Value) {
    let out = Outgoing::open(path, HARD_MAX_BYTES).unwrap();
    let id = out.id.clone();
    let mut x = Xfer::new();
    let offer = x.begin_send(out).unwrap();
    sj(ch, offer);
    loop {
        let m = rx(ch);
        let t = m["t"].as_str().unwrap().to_owned();
        if t == "xf" || t == "xx" || (t == "xy" && m["ok"] == false) { return (id, m); }
        for r in x.handle(None, &m, true) { sj(ch, r); }
    }
}

#[test]
fn phone_to_desktop_roundtrip_is_byte_identical() {
    let e = env("p2d", DEFAULT_MAX_BYTES);
    let mut ch = open_ch(&e);
    let bytes = data(CHUNK_SIZE * 20 + 777); // pencereyi aşar, son parça kısa
    let src = write_file(&e._tmp.0, "foto.jpg", &bytes);
    let (_, fin) = phone_send(&mut ch, &src);
    assert_eq!(fin["t"], "xf");
    assert_eq!(fin["ok"], true);
    let got = std::fs::read(e.dir.join("foto.jpg")).unwrap();
    assert_eq!(sha256_hex(&got), sha256_hex(&bytes));
    assert_eq!(got, bytes);
    assert_eq!(listing(&e.dir), vec!["foto.jpg"], "geçici dosya kalmadı");
    wait_for("olay", || e.host.events.lock().unwrap().iter().any(|x| x.state == XState::Done));
    let done = e.host.events.lock().unwrap().iter().find(|x| x.state == XState::Done).cloned().unwrap();
    assert_eq!((done.dir, done.size, done.sha.clone()), (Dir::In, bytes.len() as u64, sha256_hex(&bytes)));
    assert_eq!(done.path.as_deref(), Some(e.dir.join("foto.jpg").as_path()));
    // Denetim: ad + boyut + sha256, içerik yok.
    let a = e.host.audits.lock().unwrap().iter().find(|a| a.contains("dosya aldı")).cloned().unwrap();
    assert!(a.contains("foto.jpg") && a.contains(&sha256_hex(&bytes)) && a.ends_with(":ok"), "{a}");
}

/// Telefon tarafı: bilgisayardan gelen teklifi alır, cihaz kilidi imzasıyla kabul eder, dosyayı yazar.
fn phone_receive(e: &Env, ch: &mut Ch, save: &Path, sign: bool) -> Value {
    let mut x = Xfer::new();
    let cfg = XferConfig { max_bytes: DEFAULT_MAX_BYTES, dir: save.to_path_buf() };
    loop {
        let m = rx(ch);
        let t = m["t"].as_str().unwrap().to_owned();
        if t == "xx" { return m; }
        if t == "xo" {
            let mut replies = x.handle(Some(&cfg), &m, false);
            // Cihaz kilidi onayı: kabul, dosyaya bağlı metinle imzalanır.
            let r = replies.remove(0);
            assert_eq!(r["ok"], true);
            let id = m["id"].as_str().unwrap();
            let text = accept_text(id, m["sha"].as_str().unwrap(), m["size"].as_u64().unwrap());
            let n = 1;
            let mut r = r;
            if sign {
                let sig: Signature = e.ph.sk.sign(&signing_bytes(&ch.handshake_hash, n, &text));
                r["n"] = json!(n);
                r["sig"] = json!(hex(sig.to_der().as_bytes()));
            }
            sj(ch, r);
            continue;
        }
        let replies = x.handle(Some(&cfg), &m, false);
        let fin = replies.iter().any(|r| r["t"] == "xf");
        for r in replies { sj(ch, r); }
        if fin { return json!({"t": "done"}); }
    }
}

#[test]
fn desktop_to_phone_roundtrip_requires_signed_accept_and_is_identical() {
    let e = env("d2p", DEFAULT_MAX_BYTES);
    let mut ch = open_ch(&e);
    let bytes = data(CHUNK_SIZE * 9 + 5);
    let src = write_file(&e._tmp.0, "belge.pdf", &bytes);
    let save = e._tmp.0.join("telefon");
    let id = e.b.send_file(&e.dev, &src).unwrap();
    assert_eq!(id.len(), 16);
    let r = phone_receive(&e, &mut ch, &save, true);
    assert_eq!(r["t"], "done");
    assert_eq!(std::fs::read(save.join("belge.pdf")).unwrap(), bytes);
    wait_for("gönderim bitti", || e.host.events.lock().unwrap().iter().any(|x| x.dir == Dir::Out && x.state == XState::Done));
    let a = e.host.audits.lock().unwrap().iter().find(|a| a.contains("dosya gönderdi")).cloned().unwrap();
    assert!(a.contains("belge.pdf") && a.contains(&sha256_hex(&bytes)) && a.ends_with(":ok"), "{a}");
}

#[test]
fn desktop_to_phone_without_device_lock_signature_is_denied() {
    let e = env("d2p-nosig", DEFAULT_MAX_BYTES);
    let mut ch = open_ch(&e);
    let src = write_file(&e._tmp.0, "a.png", &data(5000));
    e.b.send_file(&e.dev, &src).unwrap();
    let save = e._tmp.0.join("telefon");
    // İmzasız kabul: masaüstü hiçbir parça yollamadan iptal eder.
    let r = phone_receive(&e, &mut ch, &save, false);
    assert_eq!((r["t"].as_str(), r["why"].as_str()), (Some("xx"), Some("denied")));
    assert!(listing(&save).is_empty());
    wait_for("olay", || e.host.events.lock().unwrap().iter().any(|x| x.dir == Dir::Out && x.state == XState::Failed("denied".into())));
}

#[test]
fn wrong_signature_for_other_file_is_denied() {
    let e = env("d2p-badsig", DEFAULT_MAX_BYTES);
    let mut ch = open_ch(&e);
    let src = write_file(&e._tmp.0, "a.png", &data(5000));
    e.b.send_file(&e.dev, &src).unwrap();
    let offer = rx(&mut ch);
    let text = accept_text(offer["id"].as_str().unwrap(), &sha256_hex(b"baska dosya"), 5000);
    let sig: Signature = e.ph.sk.sign(&signing_bytes(&ch.handshake_hash, 1, &text));
    sj(&mut ch, json!({"t":"xy","id":offer["id"],"ok":true,"n":1,"sig":hex(sig.to_der().as_bytes())}));
    let r = rx(&mut ch);
    assert_eq!((r["t"].as_str(), r["why"].as_str()), (Some("xx"), Some("denied")));
}

fn offer(ch: &mut Ch, id: &str, name: &str, size: u64, sha: &str) -> Value {
    sj(ch, json!({"t":"xo","id":id,"name":name,"size":size,"sha":sha,"cs":CHUNK_SIZE}));
    rx(ch)
}

#[test]
fn blocked_extensions_are_rejected_before_any_byte() {
    let e = env("ext", DEFAULT_MAX_BYTES);
    let mut ch = open_ch(&e);
    let sha = sha256_hex(b"x");
    for (i, name) in ["virus.exe", "a.PS1", "kisayol.lnk", "x.pdf.exe", "..\\..\\evil.bat", "m.msi", "s.vbs", "d.dll"].iter().enumerate() {
        let r = offer(&mut ch, &format!("b{i}"), name, 10, &sha);
        assert_eq!((r["t"].as_str(), r["ok"].as_bool(), r["why"].as_str()), (Some("xy"), Some(false), Some("ext")), "{name}");
    }
    assert!(listing(&e.dir).is_empty(), "tek bayt/geçici dosya yazılmadı: {:?}", listing(&e.dir));
}

#[test]
fn path_traversal_names_stay_inside_incoming_dir() {
    let e = env("trav", DEFAULT_MAX_BYTES);
    let mut ch = open_ch(&e);
    let bytes = data(3000);
    for (i, raw) in ["..\\..\\x.txt", "../../y.txt", "C:\\Windows\\z.txt", "CON", "a<b>.txt"].iter().enumerate() {
        let src = write_file(&e._tmp.0, &format!("src{i}.bin"), &bytes);
        // Teklifteki adı doğrudan yolla (Outgoing adı dosyadan alır, bu yüzden elle teklif).
        let id = format!("t{i}");
        sj(&mut ch, json!({"t":"xo","id":id,"name":raw,"size":bytes.len(),"sha":sha256_hex(&bytes),"cs":CHUNK_SIZE}));
        let y = rx(&mut ch);
        assert_eq!(y["ok"], true, "{raw}");
        sj(&mut ch, json!({"t":"xc","id":id,"i":0,"d":b64_encode(&bytes),"h":hex(&sha2_prefix(&bytes))}));
        let _ = src;
        loop { let m = rx(&mut ch); if m["t"] == "xf" { assert_eq!(m["ok"], true); break; } }
    }
    let l = listing(&e.dir);
    assert_eq!(l, vec!["_CON", "ab.txt", "x.txt", "y.txt", "z.txt"]);
    // Gelenler'in üstünde hiçbir şey oluşmadı.
    let parent = e.dir.parent().unwrap();
    for n in ["x.txt", "y.txt", "z.txt"] { assert!(!parent.join(n).exists()); }
}

fn sha2_prefix(b: &[u8]) -> Vec<u8> {
    // Parça etiketi: SHA-256'nın ilk 8 baytı (hex olarak yollanır).
    let full = hex_decode(&sha256_hex(b)).unwrap();
    full[..8].to_vec()
}

#[test]
fn oversize_offer_is_rejected_and_oversize_stream_is_cut() {
    let e = env("size", 10_000);
    let mut ch = open_ch(&e);
    let r = offer(&mut ch, "o1", "buyuk.png", 10_001, &sha256_hex(b"x"));
    assert_eq!((r["ok"].as_bool(), r["why"].as_str()), (Some(false), Some("size")));
    // Boyut sınırı alırken de: bildirilenden büyük parça gelirse aktarım kesilir, hiçbir şey kalmaz.
    let r = offer(&mut ch, "o2", "kucuk.png", 100, &sha256_hex(b"x"));
    assert_eq!(r["ok"], true);
    let big = data(5000);
    sj(&mut ch, json!({"t":"xc","id":"o2","i":0,"d":b64_encode(&big),"h":hex(&sha2_prefix(&big))}));
    let m = rx(&mut ch);
    assert_eq!((m["t"].as_str(), m["why"].as_str()), (Some("xx"), Some("size")));
    wait_for("temizlik", || listing(&e.dir).is_empty());
}

#[test]
fn corrupted_chunk_is_rerequested_then_succeeds_and_repeated_corruption_fails() {
    let e = env("corrupt", DEFAULT_MAX_BYTES);
    let mut ch = open_ch(&e);
    let bytes = data(CHUNK_SIZE + 100);
    let sha = sha256_hex(&bytes);
    assert_eq!(offer(&mut ch, "c1", "a.png", bytes.len() as u64, &sha)["ok"], true);
    let (c0, c1) = (&bytes[..CHUNK_SIZE], &bytes[CHUNK_SIZE..]);
    // Parça 0 bozuk etiketle: yeniden istenir.
    sj(&mut ch, json!({"t":"xc","id":"c1","i":0,"d":b64_encode(c0),"h":"0000000000000000"}));
    let m = rx(&mut ch);
    assert_eq!((m["t"].as_str(), m["i"].as_u64(), m["ok"].as_bool()), (Some("xa"), Some(0), Some(false)));
    // Doğru gönderilince devam eder.
    sj(&mut ch, json!({"t":"xc","id":"c1","i":0,"d":b64_encode(c0),"h":hex(&sha2_prefix(c0))}));
    assert_eq!(rx(&mut ch)["ok"], true);
    sj(&mut ch, json!({"t":"xc","id":"c1","i":1,"d":b64_encode(c1),"h":hex(&sha2_prefix(c1))}));
    let mut fin = false;
    for _ in 0..2 { if rx(&mut ch)["t"] == "xf" { fin = true; } }
    assert!(fin);
    assert_eq!(std::fs::read(e.dir.join("a.png")).unwrap(), bytes);
    // Aynı parça üst üste bozuk: aktarım biter, dosya kalmaz.
    assert_eq!(offer(&mut ch, "c2", "b.png", bytes.len() as u64, &sha)["ok"], true);
    let mut last = Value::Null;
    for _ in 0..4 {
        sj(&mut ch, json!({"t":"xc","id":"c2","i":0,"d":b64_encode(c0),"h":"ffffffffffffffff"}));
        last = rx(&mut ch);
    }
    assert_eq!((last["t"].as_str(), last["why"].as_str()), (Some("xx"), Some("chunk")));
    assert_eq!(listing(&e.dir), vec!["a.png"]);
}

#[test]
fn wrong_file_hash_restarts_once_then_fails_and_leaves_nothing() {
    let e = env("hash", DEFAULT_MAX_BYTES);
    let mut ch = open_ch(&e);
    let bytes = data(3000);
    assert_eq!(offer(&mut ch, "h1", "a.png", 3000, &sha256_hex(b"yanlis ozet"))["ok"], true);
    let tag = hex(&sha2_prefix(&bytes));
    sj(&mut ch, json!({"t":"xc","id":"h1","i":0,"d":b64_encode(&bytes),"h":tag}));
    let m = rx(&mut ch);
    assert_eq!((m["t"].as_str(), m["restart"].as_bool()), (Some("xa"), Some(true)), "ilk uyuşmazlıkta baştan istenir");
    sj(&mut ch, json!({"t":"xc","id":"h1","i":0,"d":b64_encode(&bytes),"h":tag}));
    let m = rx(&mut ch);
    assert_eq!((m["t"].as_str(), m["why"].as_str()), (Some("xx"), Some("hash")));
    wait_for("temizlik", || listing(&e.dir).is_empty());
}

#[test]
fn cancel_and_disconnect_mid_transfer_leave_no_partial_file() {
    let e = env("cancel", DEFAULT_MAX_BYTES);
    let bytes = data(CHUNK_SIZE * 4);
    let sha = sha256_hex(&bytes);
    // 1) Telefon iptal eder.
    let mut ch = open_ch(&e);
    assert_eq!(offer(&mut ch, "k1", "a.png", bytes.len() as u64, &sha)["ok"], true);
    let c0 = &bytes[..CHUNK_SIZE];
    sj(&mut ch, json!({"t":"xc","id":"k1","i":0,"d":b64_encode(c0),"h":hex(&sha2_prefix(c0))}));
    assert_eq!(rx(&mut ch)["ok"], true);
    assert!(listing(&e.dir).iter().any(|n| n.ends_with(".zvpart")), "yarım dosya var");
    sj(&mut ch, json!({"t":"xx","id":"k1","why":"cancelled"}));
    wait_for("iptal temizliği", || listing(&e.dir).is_empty());
    // 2) Masaüstü iptal eder.
    assert_eq!(offer(&mut ch, "k2", "a.png", bytes.len() as u64, &sha)["ok"], true);
    sj(&mut ch, json!({"t":"xc","id":"k2","i":0,"d":b64_encode(c0),"h":hex(&sha2_prefix(c0))}));
    assert_eq!(rx(&mut ch)["ok"], true);
    assert!(e.b.cancel_transfer(&e.dev, "k2"));
    let m = rx(&mut ch);
    assert_eq!((m["t"].as_str(), m["id"].as_str()), (Some("xx"), Some("k2")));
    wait_for("masaüstü iptal temizliği", || listing(&e.dir).is_empty());
    // 3) Bağlantı kopar.
    assert_eq!(offer(&mut ch, "k3", "a.png", bytes.len() as u64, &sha)["ok"], true);
    sj(&mut ch, json!({"t":"xc","id":"k3","i":0,"d":b64_encode(c0),"h":hex(&sha2_prefix(c0))}));
    assert_eq!(rx(&mut ch)["ok"], true);
    assert!(!listing(&e.dir).is_empty());
    drop(ch);
    wait_for("kopma temizliği", || listing(&e.dir).is_empty());
    assert!(e.host.events.lock().unwrap().iter().any(|x| x.id == "k3" && matches!(x.state, XState::Failed(_))));
}

#[test]
fn name_collisions_get_a_counter_and_never_overwrite() {
    let e = env("dup", DEFAULT_MAX_BYTES);
    let mut ch = open_ch(&e);
    let src = write_file(&e._tmp.0, "ayni.png", &data(4000));
    std::fs::create_dir_all(&e.dir).unwrap();
    std::fs::write(e.dir.join("ayni.png"), b"onceki").unwrap();
    for _ in 0..2 { assert_eq!(phone_send(&mut ch, &src).1["t"], "xf"); }
    assert_eq!(listing(&e.dir), vec!["ayni (1).png", "ayni (2).png", "ayni.png"]);
    assert_eq!(std::fs::read(e.dir.join("ayni.png")).unwrap(), b"onceki");
}

#[test]
fn only_one_incoming_at_a_time_and_disabled_config_rejects() {
    let e = env("busy", DEFAULT_MAX_BYTES);
    let mut ch = open_ch(&e);
    let sha = sha256_hex(b"x");
    assert_eq!(offer(&mut ch, "m1", "a.png", 100, &sha)["ok"], true);
    let r = offer(&mut ch, "m2", "b.png", 100, &sha);
    assert_eq!((r["ok"].as_bool(), r["why"].as_str()), (Some(false), Some("busy")));
    sj(&mut ch, json!({"t":"xx","id":"m1"}));
    *e.host.cfg.lock().unwrap() = None;
    let r = offer(&mut ch, "m3", "a.png", 100, &sha);
    assert_eq!((r["ok"].as_bool(), r["why"].as_str()), (Some(false), Some("disabled")));
    assert!(e.b.send_file(&e.dev, &write_file(&e._tmp.0, "q.png", b"abc")).is_err());
}

#[test]
fn unprotected_phone_cannot_transfer() {
    let e = env("unprot", DEFAULT_MAX_BYTES);
    e.b.set_attest_for_tests(&e.dev, false, "", vec![], false);
    let mut ch = open_ch(&e);
    let r = offer(&mut ch, "u1", "a.png", 100, &sha256_hex(b"x"));
    assert_eq!((r["ok"].as_bool(), r["why"].as_str()), (Some(false), Some("disabled")));
    assert!(e.b.send_file(&e.dev, &write_file(&e._tmp.0, "q.png", b"abc")).is_err());
}

#[test]
fn leftover_partials_are_removed_on_start() {
    let tmp = tmpdir("clean");
    let dir = tmp.0.join("Gelenler");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(".zv-abc.zvpart"), b"yarim").unwrap();
    std::fs::write(dir.join("gercek.png"), b"tam").unwrap();
    let host = Arc::new(TestHost::default());
    *host.cfg.lock().unwrap() = Some(XferConfig { max_bytes: 100, dir: dir.clone() });
    let _b = Bridge::start(host, Arc::new(MemVault::default()), IpAddr::V4(Ipv4Addr::LOCALHOST), 0).unwrap();
    assert_eq!(listing(&dir), vec!["gercek.png"]);
}

#[test]
fn file_content_never_appears_in_audit_or_events() {
    let e = env("log", DEFAULT_MAX_BYTES);
    let mut ch = open_ch(&e);
    let secret = b"SIR-ICERIK-1234567890".repeat(200);
    let src = write_file(&e._tmp.0, "not.txt", &secret);
    assert_eq!(phone_send(&mut ch, &src).1["t"], "xf");
    wait_for("denetim", || !e.host.audits.lock().unwrap().is_empty());
    let all = format!("{:?}{:?}", e.host.audits.lock().unwrap(), e.host.events.lock().unwrap());
    assert!(!all.contains("SIR-ICERIK"));
}
