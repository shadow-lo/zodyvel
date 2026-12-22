//! G8a · Kayıpsız dosya aktarımı (telefon ↔ bilgisayar), mevcut Noise kanalı üzerinde parçalı.
//! Sözleşme `md/telefon-g8a.md`'de. Bu modül iki tarafın ortak mantığıdır (masaüstü sunucusu ve telefon çekirdeği):
//! ileti biçimi, dosya adı temizliği, yasaklı uzantılar, alıcı (geçici dosya → atomik yeniden adlandırma),
//! gönderici (pencereli, SHA-256) ve ikisini yöneten `Xfer` makinesi. Ağ ya da soket bilmez.
//! Güvenlik ilkeleri: dosya içeriği günlüğe girmez; yasaklı uzantı tek bayt yazılmadan reddedilir; boyut sınırı
//! tekliften ve alırken uygulanır; yarım dosya iptalde/kopmada/düşmede silinir; hiçbir şey otomatik açılmaz.
use crate::pairing::{hex, hex_decode};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Varsayılan parça boyutu (ham bayt). Şifreli çerçeve sınırı 65535; base64 + JSON ile ≈ 43,8 KB.
pub const CHUNK_SIZE: usize = 32 * 1024;
/// Onaysız (ack'siz) en çok kaç parça uçta olabilir (bellek ve kuyruk sınırı: ≈ 256 KB).
pub const WINDOW: u32 = 8;
/// Boyut sınırı varsayılanı (karar, 23.11.2026): 200 MB; ayardan değişir.
pub const DEFAULT_MAX_BYTES: u64 = 200 * 1024 * 1024;
/// Ayar ne olursa olsun mutlak tavan.
pub const HARD_MAX_BYTES: u64 = 4 * 1024 * 1024 * 1024;
/// Tek iletinin (JSON) en büyüğü; yalnız `xc` bu kadar olabilir, diğerleri `proto::MAX_INCOMING`.
pub const MAX_XFER_MSG: usize = 48 * 1024;
/// Bağlantı başına dakikada en çok teklif (gelen ve giden toplam).
pub const MAX_OFFERS_PER_MIN: usize = 20;
/// Aynı parçanın en çok kaç kez yeniden istenebileceği.
pub const MAX_CHUNK_RETRIES: u8 = 3;
/// Dosyanın tümü SHA-256'da tutmazsa en çok kaç kez baştan istenir.
pub const MAX_RESTARTS: u8 = 1;
/// Alırken parçalar arası, yollarken ack'ler arası en uzun sessizlik.
pub const IDLE_TIMEOUT: Duration = Duration::from_secs(30);
/// Bilgisayardan teklif edilen dosyaya telefonun (cihaz kilidiyle) cevap vermesi için bekleme.
pub const OFFER_WAIT: Duration = Duration::from_secs(180);
/// Geçici (yarım) dosya uzantısı; açılışta yetim kalanlar silinir.
pub const PART_EXT: &str = "zvpart";
pub const MAX_NAME_CHARS: usize = 120;

/// Aktarım ayarı (ana bilgisayar verir). `None` = aktarım kapalı (her teklif reddedilir).
#[derive(Debug, Clone)]
pub struct XferConfig {
    pub max_bytes: u64,
    /// Gelenler klasörü (var olmalı ya da oluşturulabilmeli).
    pub dir: PathBuf,
}

impl XferConfig {
    pub fn limit(&self) -> u64 {
        self.max_bytes.clamp(1, HARD_MAX_BYTES)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    /// Telefondan bilgisayara.
    In,
    /// Bilgisayardan telefona.
    Out,
}

#[derive(Debug, Clone, PartialEq)]
pub enum XState {
    /// Karşı tarafın kabulü bekleniyor (giden: telefon cihaz kilidi onayı).
    Offered,
    Running,
    /// Başarılı. Gelen dosyada `path` dolu.
    Done,
    Cancelled,
    Failed(String),
}

/// Arayüz ve denetim için içeriksiz olay: ad, boyut, ilerleme, (bitince) SHA-256.
#[derive(Debug, Clone, PartialEq)]
pub struct XferEvent {
    pub id: String,
    pub dir: Dir,
    pub name: String,
    pub size: u64,
    pub done: u64,
    pub state: XState,
    pub sha: String,
    /// Gelen dosya bittiğinde son yolu.
    pub path: Option<PathBuf>,
}

// ---------------------------------------------------------------------------------------------- yardımcılar

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn b64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        out.push(B64[(n >> 18) as usize & 63] as char);
        out.push(B64[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { B64[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { B64[n as usize & 63] as char } else { '=' });
    }
    out
}

pub fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let b = s.as_bytes();
    if !b.len().is_multiple_of(4) {
        return None;
    }
    let val = |c: u8| -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some(u32::from(c - b'A')),
            b'a'..=b'z' => Some(u32::from(c - b'a') + 26),
            b'0'..=b'9' => Some(u32::from(c - b'0') + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::with_capacity(b.len() / 4 * 3);
    for (qi, q) in b.chunks(4).enumerate() {
        let last = (qi + 1) * 4 == b.len();
        let pad = q.iter().rev().take_while(|c| **c == b'=').count();
        if pad > 2 || (pad > 0 && !last) {
            return None;
        }
        let mut n = 0u32;
        for (i, c) in q.iter().enumerate() {
            let v = if i >= 4 - pad { 0 } else { val(*c)? };
            n = (n << 6) | v;
        }
        out.push((n >> 16) as u8);
        if pad < 2 {
            out.push((n >> 8) as u8);
        }
        if pad < 1 {
            out.push(n as u8);
        }
    }
    Some(out)
}

pub fn sha256_hex(data: &[u8]) -> String {
    hex(&Sha256::digest(data))
}

/// Parçanın kısa özeti (ilk 8 bayt, hex): hat bozulmasından çok, uygulama hatasını yakalar.
fn chunk_tag(data: &[u8]) -> String {
    hex(&Sha256::digest(data)[..8])
}

/// Windows'ta çalıştırılabilir ya da otomatik çalışabilen uzantılar (küçük harf, noktasız). Teklif bu uzantıyla
/// gelirse tek bayt yazılmadan reddedilir. Makrolu Office biçimleri de dahil.
pub const BLOCKED_EXT: &[&str] = &[
    "exe", "bat", "cmd", "ps1", "psm1", "psd1", "ps1xml", "lnk", "msi", "msp", "mst", "msix", "msixbundle", "appx", "appxbundle", "js", "jse", "vbs", "vbe", "wsf",
    "wsh", "ws", "wsc", "scr", "com", "pif", "jar", "hta", "reg", "dll", "sys", "cpl", "url", "scf", "inf", "ocx", "drv", "msc", "gadget", "application", "jnlp",
    "chm", "hlp", "diagcab", "settingcontent-ms", "library-ms", "xll", "wll", "docm", "dotm", "xlsm", "xltm", "xlam", "pptm", "potm", "ppam", "sldm", "iso", "vhd", "vhdx",
    "lib", "ade", "adp", "mde", "mdb", "bas", "cer", "crt", "der", "ps2", "ps2xml", "psc1", "psc2", "sct", "shb", "shs", "vb", "vbscript", "vxd",
];

/// Ad (herhangi bir noktadan sonraki HER uzantı) yasaklı mı? `a.pdf.exe` ve `a.exe.txt` ikisi de yakalanır.
pub fn blocked_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    let mut parts = lower.split('.');
    parts.next(); // ilk parça uzantı değil
    parts.any(|e| BLOCKED_EXT.contains(&e.trim()))
}

const RESERVED: &[&str] = &["con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9", "conin$", "conout$", "clock$"];

/// Dosya adını güvenli hale getirir: yol bileşenleri atılır (yalnız son parça kalır), denetim ve `<>:"|?*`
/// karakterleri silinir, uçlardaki nokta/boşluk kırpılır, Windows ayrılmış adları `_` ile önlenir, uzunluk sınırlanır.
/// Boş kalırsa `dosya`.
pub fn sanitize_name(raw: &str) -> String {
    let last = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let cleaned: String = last.chars().filter(|c| !c.is_control() && !matches!(*c, '<' | '>' | ':' | '"' | '|' | '?' | '*') && *c != '\u{202e}').collect();
    let mut name = cleaned.trim_matches(|c: char| c == '.' || c.is_whitespace()).to_owned();
    if name.is_empty() {
        name = "dosya".into();
    }
    // Ayrılmış ad: ilk noktadan önceki kısım (Windows "CON.txt"i de aygıt sayar).
    let stem = name.split('.').next().unwrap_or("").trim().to_lowercase();
    if RESERVED.contains(&stem.as_str()) {
        name = format!("_{name}");
    }
    if name.chars().count() > MAX_NAME_CHARS {
        // Uzantıyı koru, gövdeyi kısalt.
        let (stem, ext) = match name.rfind('.') {
            Some(i) if name.chars().count() - name[..i].chars().count() <= 16 => (name[..i].to_owned(), name[i..].to_owned()),
            _ => (name.clone(), String::new()),
        };
        let keep = MAX_NAME_CHARS.saturating_sub(ext.chars().count());
        name = format!("{}{}", stem.chars().take(keep).collect::<String>().trim_end_matches(['.', ' ']), ext);
    }
    name
}

/// Teklif doğrulaması: (temiz ad) ya da kısa neden kodu.
pub fn check_offer(cfg: &XferConfig, name: &str, size: u64, cs: usize) -> Result<String, &'static str> {
    if size == 0 {
        return Err("empty");
    }
    if size > cfg.limit() {
        return Err("size");
    }
    if cs == 0 || cs > CHUNK_SIZE {
        return Err("chunk");
    }
    let clean = sanitize_name(name);
    // Hem ham hem temiz ad yasaklı uzantı için sınanır (ham ad ters eğik çizgiyle gizlemeye çalışılmış olabilir).
    if blocked_name(&clean) || blocked_name(name.rsplit(['/', '\\']).next().unwrap_or(name)) {
        return Err("ext");
    }
    Ok(clean)
}

/// `ad.ext` → `ad (1).ext`, `ad (2).ext`…; var olanın üstüne asla yazılmaz. Yer tutucu dosyayı `create_new` ile
/// oluşturur (yarış güvenli) ve yolunu döndürür.
fn reserve_unique(dir: &Path, name: &str) -> std::io::Result<PathBuf> {
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    for k in 0..1000u32 {
        let cand = if k == 0 { name.to_owned() } else { format!("{stem} ({k}){ext}") };
        let p = dir.join(&cand);
        match OpenOptions::new().write(true).create_new(true).open(&p) {
            Ok(_) => return Ok(p),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "ad bulunamadı"))
}

/// Açılışta: gelenler klasöründe yetim kalmış yarım dosyaları siler. Silinen sayısı.
pub fn cleanup_partials(dir: &Path) -> usize {
    let Ok(rd) = std::fs::read_dir(dir) else { return 0 };
    let mut n = 0;
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == PART_EXT) && std::fs::remove_file(&p).is_ok() {
            n += 1;
        }
    }
    n
}

fn valid_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 32 && s.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Rastgele aktarım kimliği (16 hex).
pub fn new_id() -> String {
    use rand::RngCore;
    let mut b = [0u8; 8];
    rand::rngs::OsRng.fill_bytes(&mut b);
    hex(&b)
}

// ------------------------------------------------------------------------------------------------ alıcı

pub enum ChunkOutcome {
    /// Parça alındı; ack gönder.
    Ack(u32),
    /// Parça bozuk: yeniden iste.
    Nak(u32),
    /// Sırasız/çift parça: sessizce yok sayıldı.
    Ignore,
    /// Dosya tümüyle alındı ve SHA-256 tuttu; dosya son adında.
    Complete(PathBuf, String),
    /// SHA-256 tutmadı: baştan istendi (bir kez).
    Restart,
}

/// Gelen dosya: geçici dosyaya yazılır, bitince SHA-256 doğrulanır ve atomik olarak son adına taşınır.
/// `Drop`'ta geçici dosya silinir (iptal, kopma, hata, düşme).
pub struct Incoming {
    pub id: String,
    pub name: String,
    pub size: u64,
    sha: Vec<u8>,
    cs: usize,
    n_chunks: u32,
    dir: PathBuf,
    tmp: PathBuf,
    file: Option<File>,
    hasher: Sha256,
    expected: u32,
    got: u64,
    nak: u8,
    restarts: u8,
    pub last: Instant,
}

impl Incoming {
    /// Teklifi doğrulanmış (ad temiz) dosya için geçici dosyayı açar.
    pub fn open(cfg: &XferConfig, id: &str, clean_name: &str, size: u64, sha_hex: &str, cs: usize) -> Result<Incoming, &'static str> {
        let sha = hex_decode(sha_hex).filter(|s| s.len() == 32).ok_or("hash")?;
        std::fs::create_dir_all(&cfg.dir).map_err(|_| "disk")?;
        let tmp = cfg.dir.join(format!(".zv-{id}.{PART_EXT}"));
        let file = OpenOptions::new().write(true).create_new(true).open(&tmp).map_err(|_| "disk")?;
        Ok(Incoming {
            id: id.to_owned(),
            name: clean_name.to_owned(),
            size,
            sha,
            cs,
            n_chunks: size.div_ceil(cs as u64) as u32,
            dir: cfg.dir.clone(),
            tmp,
            file: Some(file),
            hasher: Sha256::new(),
            expected: 0,
            got: 0,
            nak: 0,
            restarts: 0,
            last: Instant::now(),
        })
    }

    pub fn received(&self) -> u64 {
        self.got
    }

    fn restart(&mut self) -> Result<(), &'static str> {
        let f = self.file.as_mut().ok_or("io")?;
        f.set_len(0).map_err(|_| "io")?;
        f.seek(SeekFrom::Start(0)).map_err(|_| "io")?;
        self.hasher = Sha256::new();
        self.expected = 0;
        self.got = 0;
        self.nak = 0;
        Ok(())
    }

    /// `Err` = bu aktarım biter (neden kodu), çağıran iptal iletisi gönderir ve nesneyi düşürür.
    pub fn on_chunk(&mut self, i: u32, data: &[u8], tag: &str) -> Result<ChunkOutcome, &'static str> {
        self.last = Instant::now();
        if i < self.expected {
            return Ok(ChunkOutcome::Ignore);
        }
        if i > self.expected {
            // Bozuk parçadan sonra uçta kalanlar (yeniden gönderim başlayana dek) atılır.
            return Ok(ChunkOutcome::Ignore);
        }
        let is_last = i + 1 == self.n_chunks;
        let want = if is_last { (self.size - u64::from(i) * self.cs as u64) as usize } else { self.cs };
        // Boyut sınırı alırken de: bildirilenden fazla bayt asla yazılmaz.
        if data.len() > want || self.got + data.len() as u64 > self.size {
            return Err("size");
        }
        if data.len() != want || chunk_tag(data) != tag {
            self.nak += 1;
            if self.nak > MAX_CHUNK_RETRIES {
                return Err("chunk");
            }
            return Ok(ChunkOutcome::Nak(i));
        }
        self.nak = 0;
        let f = self.file.as_mut().ok_or("io")?;
        f.write_all(data).map_err(|_| "disk")?;
        self.hasher.update(data);
        self.got += data.len() as u64;
        self.expected += 1;
        if !is_last {
            return Ok(ChunkOutcome::Ack(i));
        }
        // Son parça: dosya özeti.
        let digest = self.hasher.clone().finalize();
        if digest[..] != self.sha[..] {
            if self.restarts >= MAX_RESTARTS {
                return Err("hash");
            }
            self.restarts += 1;
            self.restart()?;
            return Ok(ChunkOutcome::Restart);
        }
        self.finish().map(|(p, h)| ChunkOutcome::Complete(p, h))
    }

    fn finish(&mut self) -> Result<(PathBuf, String), &'static str> {
        let mut f = self.file.take().ok_or("io")?;
        f.flush().map_err(|_| "disk")?;
        let _ = f.sync_all();
        drop(f);
        let dest = reserve_unique(&self.dir, &self.name).map_err(|_| "disk")?;
        // Yer tutucunun üstüne atomik taşıma (aynı klasör/birim).
        if std::fs::rename(&self.tmp, &dest).is_err() {
            let _ = std::fs::remove_file(&dest);
            return Err("disk");
        }
        Ok((dest, hex(&self.sha)))
    }
}

impl Drop for Incoming {
    fn drop(&mut self) {
        // `finish` başarılıysa tmp artık yok; başka her durumda yarım dosya silinir.
        self.file = None;
        let _ = std::fs::remove_file(&self.tmp);
    }
}

// ---------------------------------------------------------------------------------------------- gönderici

/// Giden dosya: SHA-256 baştan hesaplanır (akıtarak), parçalar pencereyle okunup yollanır.
pub struct Outgoing {
    pub id: String,
    pub name: String,
    pub size: u64,
    pub sha: String,
    cs: usize,
    n_chunks: u32,
    file: File,
    next: u32,
    base: u32,
    retries: u8,
    restarts: u8,
    pub accepted: bool,
    pub offered_at: Instant,
    pub last: Instant,
}

impl Outgoing {
    /// Yalnız normal dosya; boş ya da `max` üstü reddedilir. Dosya yolu bu çağrıdan sonra tutulmaz (tanıtıcı açık kalır).
    pub fn open(path: &Path, max: u64) -> Result<Outgoing, String> {
        Self::open_named(path, None, max)
    }

    /// G8b: telefonda dosya uygulama içi geçici yoldadır (adı rastgele); teklifte gösterilecek özgün ad `name` ile verilir.
    pub fn open_named(path: &Path, name: Option<&str>, max: u64) -> Result<Outgoing, String> {
        let meta = std::fs::metadata(path).map_err(|_| "Dosya okunamadı.".to_string())?;
        if !meta.is_file() {
            return Err("Yalnız dosya gönderilebilir.".into());
        }
        let size = meta.len();
        if size == 0 {
            return Err("Dosya boş.".into());
        }
        if size > max.min(HARD_MAX_BYTES) {
            return Err("Dosya boyut sınırını aşıyor.".into());
        }
        let name = match name {
            Some(n) => n.to_owned(),
            None => path.file_name().and_then(|n| n.to_str()).ok_or("Dosya adı okunamadı.")?.to_owned(),
        };
        let mut file = File::open(path).map_err(|_| "Dosya okunamadı.".to_string())?;
        let mut h = Sha256::new();
        let mut buf = vec![0u8; 64 * 1024];
        let mut total = 0u64;
        loop {
            let n = file.read(&mut buf).map_err(|_| "Dosya okunamadı.".to_string())?;
            if n == 0 {
                break;
            }
            h.update(&buf[..n]);
            total += n as u64;
        }
        if total != size {
            return Err("Dosya hesaplama sırasında değişti.".into());
        }
        file.seek(SeekFrom::Start(0)).map_err(|_| "Dosya okunamadı.".to_string())?;
        let now = Instant::now();
        Ok(Outgoing {
            id: new_id(),
            name,
            size,
            sha: hex(&h.finalize()),
            cs: CHUNK_SIZE,
            n_chunks: size.div_ceil(CHUNK_SIZE as u64) as u32,
            file,
            next: 0,
            base: 0,
            retries: 0,
            restarts: 0,
            accepted: false,
            offered_at: now,
            last: now,
        })
    }

    pub fn offer(&self) -> Value {
        json!({"t": "xo", "id": self.id, "name": self.name, "size": self.size, "sha": self.sha, "cs": self.cs})
    }

    /// Telefonun cihaz kilidiyle imzalayacağı metin (kabul imzası bu dosyaya bağlanır).
    pub fn accept_text(&self) -> String {
        accept_text(&self.id, &self.sha, self.size)
    }

    pub fn sent(&self) -> u64 {
        (u64::from(self.base) * self.cs as u64).min(self.size)
    }

    /// Pencere dolana ya da dosya bitene dek sıradaki parçalar.
    pub fn pump(&mut self) -> Result<Vec<Value>, String> {
        let mut out = Vec::new();
        while self.next < self.n_chunks && self.next - self.base < WINDOW {
            let off = u64::from(self.next) * self.cs as u64;
            let len = (self.size - off).min(self.cs as u64) as usize;
            let mut buf = vec![0u8; len];
            self.file.seek(SeekFrom::Start(off)).map_err(|_| "Dosya okunamadı.".to_string())?;
            self.file.read_exact(&mut buf).map_err(|_| "Dosya okunamadı.".to_string())?;
            out.push(json!({"t": "xc", "id": self.id, "i": self.next, "d": b64_encode(&buf), "h": chunk_tag(&buf)}));
            self.next += 1;
        }
        Ok(out)
    }

    /// `xa`: olumlu → pencere ilerler; olumsuz → o parçadan geri sar (en çok `MAX_CHUNK_RETRIES`).
    pub fn on_ack(&mut self, i: u32, ok: bool, restart: bool) -> Result<(), &'static str> {
        self.last = Instant::now();
        if restart {
            if self.restarts >= MAX_RESTARTS {
                return Err("hash");
            }
            self.restarts += 1;
            self.base = 0;
            self.next = 0;
            self.retries = 0;
            return Ok(());
        }
        if ok {
            if i >= self.base && i < self.next {
                self.base = i + 1;
                self.retries = 0;
            }
            return Ok(());
        }
        if i < self.base || i >= self.next {
            return Ok(());
        }
        self.retries += 1;
        if self.retries > MAX_CHUNK_RETRIES {
            return Err("chunk");
        }
        self.base = i;
        self.next = i;
        Ok(())
    }
}

/// Kabul imzasının metni (gönderici ve doğrulayıcı aynı dizgiyi üretir).
pub fn accept_text(id: &str, sha: &str, size: u64) -> String {
    format!("xfer-accept:{id}:{sha}:{size}")
}

// ----------------------------------------------------------------------------------------------- makine

/// Bir bağlantının aktarım durumu: en çok bir gelen + bir giden dosya. İletileri alır, cevap iletilerini döndürür;
/// olaylar `take_events` ile alınır.
#[derive(Default)]
pub struct Xfer {
    incoming: Option<Incoming>,
    outgoing: Option<Outgoing>,
    offers: VecDeque<Instant>,
    events: Vec<XferEvent>,
    last_progress: Option<Instant>,
}

fn cancel_msg(id: &str, why: &str) -> Value {
    json!({"t": "xx", "id": id, "why": why})
}
fn reject_msg(id: &str, why: &str) -> Value {
    json!({"t": "xy", "id": id, "ok": false, "why": why})
}

impl Xfer {
    pub fn new() -> Xfer {
        Xfer::default()
    }

    pub fn take_events(&mut self) -> Vec<XferEvent> {
        std::mem::take(&mut self.events)
    }

    /// Süren bir giden aktarım (kabul bekleyen dahil) var mı.
    pub fn sending(&self) -> bool {
        self.outgoing.is_some()
    }

    pub fn busy(&self) -> bool {
        self.incoming.is_some() || self.outgoing.is_some()
    }

    #[allow(clippy::too_many_arguments)]
    fn ev(&mut self, id: &str, dir: Dir, name: &str, size: u64, done: u64, state: XState, sha: &str, path: Option<PathBuf>) {
        self.events.push(XferEvent { id: id.to_owned(), dir, name: name.to_owned(), size, done, state, sha: sha.to_owned(), path });
    }

    /// İlerleme olayı en çok 200 ms'de bir (arayüz seli olmasın); durum değişimleri her zaman gider.
    fn progress_due(&mut self) -> bool {
        let due = self.last_progress.is_none_or(|t| t.elapsed() >= Duration::from_millis(200));
        if due {
            self.last_progress = Some(Instant::now());
        }
        due
    }

    fn offer_rate_ok(&mut self) -> bool {
        let now = Instant::now();
        while self.offers.front().is_some_and(|t| now.duration_since(*t) > Duration::from_secs(60)) {
            self.offers.pop_front();
        }
        if self.offers.len() >= MAX_OFFERS_PER_MIN {
            return false;
        }
        self.offers.push_back(now);
        true
    }

    // ---- bilgisayardan telefona

    /// Yeni giden dosya (hash'i çağıran önceden hesapladı: `Outgoing::open`). Döner: telefona gidecek teklif.
    pub fn begin_send(&mut self, out: Outgoing) -> Result<Value, String> {
        if self.outgoing.is_some() {
            return Err("Bir gönderim zaten sürüyor.".into());
        }
        if !self.offer_rate_ok() {
            return Err("Çok fazla dosya teklifi; biraz bekle.".into());
        }
        let offer = out.offer();
        self.ev(&out.id.clone(), Dir::Out, &out.name.clone(), out.size, 0, XState::Offered, &out.sha.clone(), None);
        self.outgoing = Some(out);
        Ok(offer)
    }

    /// Kabul imzasının doğrulanacağı metin (bekleyen giden teklif için).
    pub fn accept_text_for(&self, id: &str) -> Option<String> {
        self.outgoing.as_ref().filter(|o| o.id == id && !o.accepted).map(Outgoing::accept_text)
    }

    /// Kullanıcı (bilgisayarda) ya da kod iptal eder.
    pub fn cancel(&mut self, id: &str, why: &str) -> Vec<Value> {
        let mut out = Vec::new();
        if self.outgoing.as_ref().is_some_and(|o| o.id == id) {
            let o = self.outgoing.take().unwrap();
            self.ev(&o.id, Dir::Out, &o.name, o.size, o.sent(), XState::Cancelled, &o.sha, None);
            out.push(cancel_msg(id, why));
        }
        if self.incoming.as_ref().is_some_and(|i| i.id == id) {
            let i = self.incoming.take().unwrap();
            self.ev(&i.id, Dir::In, &i.name, i.size, i.received(), XState::Cancelled, &hex(&i.sha), None);
            out.push(cancel_msg(id, why));
        }
        out
    }

    /// Bağlantı koptu/oturum bitti: her şey sessizce iptal (yarım dosya silinir).
    pub fn abort_all(&mut self, why: &str) {
        if let Some(o) = self.outgoing.take() {
            self.ev(&o.id, Dir::Out, &o.name, o.size, o.sent(), XState::Failed(why.into()), &o.sha, None);
        }
        if let Some(i) = self.incoming.take() {
            self.ev(&i.id, Dir::In, &i.name, i.size, i.received(), XState::Failed(why.into()), &hex(&i.sha), None);
        }
    }

    /// Süre aşımları (oturum döngüsü birkaç saniyede bir çağırır).
    pub fn tick(&mut self) -> Vec<Value> {
        let mut out = Vec::new();
        if self.outgoing.as_ref().is_some_and(|o| if o.accepted { o.last.elapsed() > IDLE_TIMEOUT } else { o.offered_at.elapsed() > OFFER_WAIT }) {
            let o = self.outgoing.take().unwrap();
            self.ev(&o.id, Dir::Out, &o.name, o.size, o.sent(), XState::Failed("timeout".into()), &o.sha, None);
            out.push(cancel_msg(&o.id, "timeout"));
        }
        if self.incoming.as_ref().is_some_and(|i| i.last.elapsed() > IDLE_TIMEOUT) {
            let i = self.incoming.take().unwrap();
            self.ev(&i.id, Dir::In, &i.name, i.size, i.received(), XState::Failed("timeout".into()), &hex(&i.sha), None);
            out.push(cancel_msg(&i.id, "timeout"));
        }
        out
    }

    // ---- gelen iletiler

    /// `cfg`: `None` → aktarım kapalı (teklifler reddedilir). `accept_verified`: `xy` kabulünün cihaz imzası
    /// çağıran tarafından doğrulandı mı (yalnız giden teklif kabulü için anlamlı). Döner: karşıya gidecek iletiler.
    pub fn handle(&mut self, cfg: Option<&XferConfig>, msg: &Value, accept_verified: bool) -> Vec<Value> {
        let t = msg.get("t").and_then(Value::as_str).unwrap_or("");
        let id = msg.get("id").and_then(Value::as_str).unwrap_or("");
        if !valid_id(id) {
            return Vec::new();
        }
        match t {
            "xo" => self.on_offer(cfg, msg, id),
            "xy" => self.on_accept(msg, id, accept_verified),
            "xc" => self.on_chunk(msg, id),
            "xa" => self.on_ack(msg, id),
            "xf" => self.on_final(msg, id),
            "xx" => {
                let why = msg.get("why").and_then(Value::as_str).unwrap_or("cancelled");
                self.on_peer_cancel(id, why);
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    fn on_offer(&mut self, cfg: Option<&XferConfig>, msg: &Value, id: &str) -> Vec<Value> {
        let name = msg.get("name").and_then(Value::as_str).unwrap_or("");
        let size = msg.get("size").and_then(Value::as_u64).unwrap_or(0);
        let sha = msg.get("sha").and_then(Value::as_str).unwrap_or("");
        let cs = msg.get("cs").and_then(Value::as_u64).unwrap_or(0) as usize;
        let ev_name = sanitize_name(name);
        let Some(cfg) = cfg else {
            return vec![reject_msg(id, "disabled")];
        };
        if self.incoming.is_some() {
            return vec![reject_msg(id, "busy")];
        }
        if !self.offer_rate_ok() {
            return vec![reject_msg(id, "rate")];
        }
        if name.chars().count() > 1024 {
            return vec![reject_msg(id, "name")];
        }
        let clean = match check_offer(cfg, name, size, cs) {
            Ok(c) => c,
            Err(why) => {
                self.ev(id, Dir::In, &ev_name, size, 0, XState::Failed(why.into()), sha, None);
                return vec![reject_msg(id, why)];
            }
        };
        match Incoming::open(cfg, id, &clean, size, sha, cs) {
            Ok(inc) => {
                self.ev(id, Dir::In, &clean, size, 0, XState::Running, sha, None);
                self.incoming = Some(inc);
                vec![json!({"t": "xy", "id": id, "ok": true})]
            }
            Err(why) => vec![reject_msg(id, why)],
        }
    }

    fn on_accept(&mut self, msg: &Value, id: &str, verified: bool) -> Vec<Value> {
        let ok = msg.get("ok").and_then(Value::as_bool).unwrap_or(false);
        let Some(o) = self.outgoing.as_mut().filter(|o| o.id == id && !o.accepted) else { return Vec::new() };
        if !ok {
            let why = msg.get("why").and_then(Value::as_str).unwrap_or("declined").to_owned();
            let o = self.outgoing.take().unwrap();
            self.ev(&o.id, Dir::Out, &o.name, o.size, 0, XState::Failed(why), &o.sha, None);
            return Vec::new();
        }
        if !verified {
            // Cihaz kilidi imzası yok/yanlış: bilgisayardan telefona gönderme onaysız başlamaz.
            let o = self.outgoing.take().unwrap();
            self.ev(&o.id, Dir::Out, &o.name, o.size, 0, XState::Failed("denied".into()), &o.sha, None);
            return vec![cancel_msg(id, "denied")];
        }
        o.accepted = true;
        o.last = Instant::now();
        let (oid, oname, osize, osha) = (o.id.clone(), o.name.clone(), o.size, o.sha.clone());
        let chunks = match o.pump() {
            Ok(c) => c,
            Err(_) => {
                self.outgoing = None;
                self.ev(&oid, Dir::Out, &oname, osize, 0, XState::Failed("io".into()), &osha, None);
                return vec![cancel_msg(id, "io")];
            }
        };
        self.ev(&oid, Dir::Out, &oname, osize, 0, XState::Running, &osha, None);
        chunks
    }

    fn on_chunk(&mut self, msg: &Value, id: &str) -> Vec<Value> {
        if !self.incoming.as_ref().is_some_and(|i| i.id == id) {
            return Vec::new();
        }
        let i = msg.get("i").and_then(Value::as_u64).unwrap_or(u64::MAX);
        let data = msg.get("d").and_then(Value::as_str).and_then(b64_decode);
        let tag = msg.get("h").and_then(Value::as_str).unwrap_or("");
        let (Some(data), true) = (data, i <= u64::from(u32::MAX)) else {
            return self.fail_incoming(id, "chunk");
        };
        let Some(inc) = self.incoming.as_mut() else { return Vec::new() };
        let res = inc.on_chunk(i as u32, &data, tag);
        match res {
            Ok(ChunkOutcome::Ack(k)) => {
                let (name, size, got, sha) = (inc.name.clone(), inc.size, inc.received(), hex(&inc.sha));
                if self.progress_due() {
                    self.ev(id, Dir::In, &name, size, got, XState::Running, &sha, None);
                }
                vec![json!({"t": "xa", "id": id, "i": k, "ok": true})]
            }
            Ok(ChunkOutcome::Nak(k)) => vec![json!({"t": "xa", "id": id, "i": k, "ok": false})],
            Ok(ChunkOutcome::Ignore) => Vec::new(),
            Ok(ChunkOutcome::Restart) => vec![json!({"t": "xa", "id": id, "restart": true})],
            Ok(ChunkOutcome::Complete(path, sha)) => {
                let inc = self.incoming.take().unwrap();
                let final_name = path.file_name().and_then(|n| n.to_str()).unwrap_or(&inc.name).to_owned();
                self.ev(id, Dir::In, &final_name, inc.size, inc.size, XState::Done, &sha, Some(path));
                vec![json!({"t": "xa", "id": id, "i": inc.size.div_ceil(inc.cs as u64) - 1, "ok": true}), json!({"t": "xf", "id": id, "ok": true})]
            }
            Err(why) => self.fail_incoming(id, why),
        }
    }

    fn fail_incoming(&mut self, id: &str, why: &'static str) -> Vec<Value> {
        if let Some(i) = self.incoming.take() {
            self.ev(&i.id, Dir::In, &i.name, i.size, i.received(), XState::Failed(why.into()), &hex(&i.sha), None);
        }
        vec![cancel_msg(id, why)]
    }

    fn on_ack(&mut self, msg: &Value, id: &str) -> Vec<Value> {
        let Some(o) = self.outgoing.as_mut().filter(|o| o.id == id && o.accepted) else { return Vec::new() };
        let i = msg.get("i").and_then(Value::as_u64).unwrap_or(0).min(u64::from(u32::MAX)) as u32;
        let ok = msg.get("ok").and_then(Value::as_bool).unwrap_or(true);
        let restart = msg.get("restart").and_then(Value::as_bool).unwrap_or(false);
        if let Err(why) = o.on_ack(i, ok, restart) {
            let o = self.outgoing.take().unwrap();
            self.ev(&o.id, Dir::Out, &o.name, o.size, o.sent(), XState::Failed(why.into()), &o.sha, None);
            return vec![cancel_msg(id, why)];
        }
        match o.pump() {
            Ok(c) => {
                let (name, size, sent, sha) = (o.name.clone(), o.size, o.sent(), o.sha.clone());
                if self.progress_due() {
                    self.ev(id, Dir::Out, &name, size, sent, XState::Running, &sha, None);
                }
                c
            }
            Err(_) => {
                let o = self.outgoing.take().unwrap();
                self.ev(&o.id, Dir::Out, &o.name, o.size, o.sent(), XState::Failed("io".into()), &o.sha, None);
                vec![cancel_msg(id, "io")]
            }
        }
    }

    fn on_final(&mut self, msg: &Value, id: &str) -> Vec<Value> {
        if !self.outgoing.as_ref().is_some_and(|o| o.id == id && o.accepted) {
            return Vec::new();
        }
        let o = self.outgoing.take().unwrap();
        if msg.get("ok").and_then(Value::as_bool).unwrap_or(false) {
            self.ev(&o.id, Dir::Out, &o.name, o.size, o.size, XState::Done, &o.sha, None);
        } else {
            let why = msg.get("why").and_then(Value::as_str).unwrap_or("failed").to_owned();
            self.ev(&o.id, Dir::Out, &o.name, o.size, o.sent(), XState::Failed(why), &o.sha, None);
        }
        Vec::new()
    }

    fn on_peer_cancel(&mut self, id: &str, why: &str) {
        if self.outgoing.as_ref().is_some_and(|o| o.id == id) {
            let o = self.outgoing.take().unwrap();
            self.ev(&o.id, Dir::Out, &o.name, o.size, o.sent(), XState::Cancelled, &o.sha, None);
        }
        if self.incoming.as_ref().is_some_and(|i| i.id == id) {
            let i = self.incoming.take().unwrap();
            let _ = why;
            self.ev(&i.id, Dir::In, &i.name, i.size, i.received(), XState::Cancelled, &hex(&i.sha), None);
        }
    }
}

impl Drop for Xfer {
    fn drop(&mut self) {
        self.abort_all("closed");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_roundtrip_all_lengths() {
        for n in 0..70usize {
            let d: Vec<u8> = (0..n).map(|i| (i * 7 + 3) as u8).collect();
            assert_eq!(b64_decode(&b64_encode(&d)).unwrap(), d, "n={n}");
        }
        assert_eq!(b64_encode(b"Man"), "TWFu");
        assert_eq!(b64_encode(b"Ma"), "TWE=");
        assert!(b64_decode("TW=u").is_none());
        assert!(b64_decode("TWF").is_none());
        assert!(b64_decode("T!Fu").is_none());
    }

    #[test]
    fn sanitize_strips_paths_reserved_and_long_names() {
        assert_eq!(sanitize_name("..\\..\\Windows\\system32\\evil.txt"), "evil.txt");
        assert_eq!(sanitize_name("../../etc/passwd"), "passwd");
        assert_eq!(sanitize_name("a/b/c.png"), "c.png");
        assert_eq!(sanitize_name(".."), "dosya");
        assert_eq!(sanitize_name("   "), "dosya");
        assert_eq!(sanitize_name("CON"), "_CON");
        assert_eq!(sanitize_name("nul.txt"), "_nul.txt");
        assert_eq!(sanitize_name("Com1.pdf"), "_Com1.pdf");
        assert_eq!(sanitize_name("a<b>c:d|e?f*.txt"), "abcdef.txt");
        assert_eq!(sanitize_name("rapor.pdf. "), "rapor.pdf");
        assert_eq!(sanitize_name("a.txt:evil.exe"), "a.txtevil.exe", ":'dan sonrası ad akışı değil, düz metin olur");
        let long = format!("{}.pdf", "ğ".repeat(500));
        let s = sanitize_name(&long);
        assert!(s.chars().count() <= MAX_NAME_CHARS && s.ends_with(".pdf"));
        assert!(!sanitize_name("x\u{202e}fdp.exe").contains('\u{202e}'));
    }

    #[test]
    fn blocked_extensions_include_double_and_case() {
        for n in ["a.exe", "A.EXE", "a.pdf.exe", "a.exe.txt", "x.Ps1", "kisayol.lnk", "m.msi", "a.docm", "s.vbs", "a.js", "d.dll", "r.reg", "h.hta", "p.jar"] {
            assert!(blocked_name(n), "{n}");
        }
        for n in ["foto.jpg", "rapor.pdf", "not.txt", "exe", "arşiv.zip", "a.png"] {
            assert!(!blocked_name(n), "{n}");
        }
    }

    #[test]
    fn offer_limits() {
        let dir = std::env::temp_dir().join("zv-xfer-unit");
        let cfg = XferConfig { max_bytes: 1000, dir };
        assert_eq!(check_offer(&cfg, "a.png", 0, CHUNK_SIZE), Err("empty"));
        assert_eq!(check_offer(&cfg, "a.png", 1001, CHUNK_SIZE), Err("size"));
        assert_eq!(check_offer(&cfg, "a.png", 10, 0), Err("chunk"));
        assert_eq!(check_offer(&cfg, "a.png", 10, CHUNK_SIZE + 1), Err("chunk"));
        assert_eq!(check_offer(&cfg, "a\\b.exe", 10, CHUNK_SIZE), Err("ext"));
        assert_eq!(check_offer(&cfg, "..\\x.png", 10, CHUNK_SIZE), Ok("x.png".into()));
    }
}
