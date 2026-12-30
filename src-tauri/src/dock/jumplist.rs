//! Windows atlama listesinin belgesiz kısmı (dock sağ tık menüsü): uygulamanın kendi görevleri ve kategorileri
//! (Chrome "Yeni gizli pencere", Steam "Son oynanan"…) ile kullanıcının sabitlediği öğeler.
//!
//! - Görevler/kategoriler: `%APPDATA%\Microsoft\Windows\Recent\CustomDestinations\<AppID>.customDestinations-ms`.
//!   Uygulama `ICustomDestinationList` ile yazar, Windows geri okuma API'si vermez. Biçim Windows 7'den beri aynı:
//!   başlık (sürüm 2, kategori sayısı), her kategori (0 özel adlı, 1 bilinen, 2 görevler) ve içinde art arda
//!   "CLSID + nesnenin kalıcı akışı" (çoğu kabuk kısayolu); her kategori 0xBABFFBAB ile biter. Öğe boyu yazılmadığı
//!   için akış Windows'un kendi nesnesine (`IPersistStream::Load`) okutulur, tüketilen bayt kadar ilerlenir.
//! - Sabitlenenler: `AutomaticDestinations\<AppID>.automaticDestinations-ms` (OLE bileşik dosya). `DestList`
//!   akışındaki kayıtların sabit sırası ve her kaydın kendi akışındaki .lnk.
//! - AppID: AUMID'nin büyük harf UTF-16LE halinin CRC-64'ü (yansıtılmış polinom 0x92C64265D32139A4, başlangıç
//!   tüm bitler 1, son XOR yok), küçük harf onaltılık, baştaki sıfırlar yazılmaz.
//!
//! Bozuk ya da tanınmayan dosyada sessizce boş döner; dosyaya yazılmaz. Öğeye tıklanınca kısayol geçici bir .lnk'ye
//! kaydedilip kabukla açılır (argümanlar, çalışma klasörü, Mağaza hedefleri Windows'taki gibi çalışır).

use std::path::PathBuf;

use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, StgOpenStorage};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IPersistFile, IPersistStream, STGM_READ, STGM_SHARE_DENY_WRITE, STGM_SHARE_EXCLUSIVE,
    STREAM_SEEK_CUR,
};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{
    IShellItem, IShellLinkW, SHCreateMemStream, SHGetNameFromIDList, SHLoadIndirectString, SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_NORMALDISPLAY,
    ShellLink,
};
use windows::core::{GUID, HSTRING, Interface};
use crate::lang::key;

/// System.Title.
const PKEY_TITLE: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xf29f85e0_4ff9_1068_ab91_08002b27b3d9), pid: 2 };
/// System.AppUserModel.IsDestListSeparator.
const PKEY_SEPARATOR: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 6 };
const FOOTER: u32 = 0xBABF_FBAB;
/// CLSID_ShellItem (özel kategorilerde dosya öğeleri).
const CLSID_SHELL_ITEM: GUID = GUID::from_u128(0x9ac9fbe1_e0a2_4ad6_b4ee_e212013ea917);
/// Menüyü uzatmamak için sınırlar.
const MAX_PER_SECTION: usize = 10;
const MAX_PINNED: usize = 12;

/// Windows'un atlama listesi dosya adı (AppID).
pub fn app_id(aumid: &str) -> String {
    let mut crc: u64 = u64::MAX;
    for unit in aumid.to_uppercase().encode_utf16() {
        for byte in unit.to_le_bytes() {
            crc ^= u64::from(byte);
            for _ in 0..8 {
                crc = if crc & 1 == 1 { (crc >> 1) ^ 0x92C6_4265_D321_39A4 } else { crc >> 1 };
            }
        }
    }
    format!("{crc:x}")
}

/// Menüdeki bir öğe. `open` tıklanınca açılacak şey.
#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub open: Open,
}

#[derive(Clone, Debug)]
pub enum Open {
    /// Kabuk kısayolunun kalıcı akışı (IPersistStream biçimi = .lnk dosyası).
    Link(Vec<u8>),
    /// Kabuk ayrıştırma adı (dosya yolu ya da `::{...}`).
    Path(String),
}

/// Menü bölümü: başlık ("Görevler" ya da uygulamanın verdiği kategori adı) ve öğeleri. `None` öğesi ayraç.
#[derive(Clone, Debug, Default)]
pub struct Section {
    pub title: String,
    pub items: Vec<Option<Entry>>,
}

fn recent_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join(r"Microsoft\Windows\Recent"))
}

/// Uygulamanın kendi görevleri ve özel kategorileri (sırasıyla, Windows'un gösterdiği gibi görevler en sonda).
pub fn custom(aumid: &str) -> Vec<Section> {
    let _com = super::icons::com();
    let Some(dir) = recent_dir() else { return Vec::new() };
    let Ok(bytes) = std::fs::read(dir.join("CustomDestinations").join(format!("{}.customDestinations-ms", app_id(aumid)))) else {
        return Vec::new();
    };
    let mut sections = parse_custom(&bytes);
    // Görevler Windows'ta en altta durur.
    sections.sort_by_key(|s| s.title == TASKS);
    sections.retain(|s| s.items.iter().any(Option::is_some));
    sections
}

pub const TASKS: &str = key("Görevler");

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn u16(&mut self) -> Option<u16> {
        let v = self.bytes.get(self.at..self.at + 2)?;
        self.at += 2;
        Some(u16::from_le_bytes([v[0], v[1]]))
    }
    fn u32(&mut self) -> Option<u32> {
        let v = self.bytes.get(self.at..self.at + 4)?;
        self.at += 4;
        Some(u32::from_le_bytes([v[0], v[1], v[2], v[3]]))
    }
    fn utf16(&mut self, chars: usize) -> Option<String> {
        let v = self.bytes.get(self.at..self.at + chars * 2)?;
        self.at += chars * 2;
        let units: Vec<u16> = v.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        Some(String::from_utf16_lossy(&units))
    }
}

fn parse_custom(bytes: &[u8]) -> Vec<Section> {
    let mut r = Reader { bytes, at: 0 };
    let mut out = Vec::new();
    let (Some(2), Some(count)) = (r.u32(), r.u32()) else { return out };
    if r.u32().is_none() || count > 64 {
        return out;
    }
    for _ in 0..count {
        let Some(kind) = r.u32() else { break };
        let title = match kind {
            0 => {
                let Some(len) = r.u16() else { break };
                match r.utf16(len as usize) {
                    Some(name) => indirect(&name),
                    None => break,
                }
            }
            1 => {
                // Bilinen kategori (son/sık): içerik IApplicationDocumentLists'ten zaten geliyor.
                if r.u32().is_none() || r.u32() != Some(FOOTER) {
                    break;
                }
                continue;
            }
            2 => TASKS.to_owned(),
            _ => break,
        };
        let Some(n) = r.u32() else { break };
        let mut section = Section { title, items: Vec::new() };
        let mut ok = true;
        for _ in 0..n.min(256) {
            match read_object(&mut r) {
                Some(item) => section.items.push(item),
                None => {
                    ok = false;
                    break;
                }
            }
        }
        if !ok {
            // Öğe boyu bilinmediği için sonraki kategoriler okunamaz; okunanlar kalır.
            out.push(section);
            break;
        }
        section.items.truncate(MAX_PER_SECTION);
        out.push(section);
        if r.u32() != Some(FOOTER) {
            break;
        }
    }
    out
}

/// CLSID + nesne akışı. Dönüş: Some(None) ayraç ya da gösterilemeyen öğe, Some(Some) öğe, None okunamadı.
fn read_object(r: &mut Reader) -> Option<Option<Entry>> {
    let raw = r.bytes.get(r.at..r.at + 16)?;
    // GUID bellekte karışık sıralı: ilk üç alan little-endian, son 8 bayt olduğu gibi.
    let clsid = GUID {
        data1: u32::from_le_bytes(raw[0..4].try_into().ok()?),
        data2: u16::from_le_bytes(raw[4..6].try_into().ok()?),
        data3: u16::from_le_bytes(raw[6..8].try_into().ok()?),
        data4: raw[8..16].try_into().ok()?,
    };
    // Yalnız kabuk kısayolu ve kabuk öğesi yüklenir: dosyadaki rastgele bir CLSID için nesne oluşturulmaz.
    if clsid != ShellLink && clsid != CLSID_SHELL_ITEM {
        return None;
    }
    let start = r.at + 16;
    let rest = r.bytes.get(start..)?;
    unsafe {
        let stream = SHCreateMemStream(Some(rest))?;
        let object: IPersistStream = CoCreateInstance(&clsid, None, CLSCTX_INPROC_SERVER).ok()?;
        object.Load(&stream).ok()?;
        let mut used = 0u64;
        stream.Seek(0, STREAM_SEEK_CUR, Some(&mut used)).ok()?;
        let used = usize::try_from(used).ok().filter(|u| *u > 0 && *u <= rest.len())?;
        r.at = start + used;
        Some(describe(&object, &rest[..used]))
    }
}

/// Yüklenmiş nesneden menü öğesi.
unsafe fn describe(object: &IPersistStream, data: &[u8]) -> Option<Entry> {
    if let Ok(link) = object.cast::<IShellLinkW>() {
        let store = link.cast::<IPropertyStore>().ok();
        if let Some(store) = &store
            && unsafe { store.GetValue(&PKEY_SEPARATOR) }.ok().is_some_and(|v| is_true(&v))
        {
            return None;
        }
        let name = store
            .as_ref()
            .and_then(|s| unsafe { s.GetValue(&PKEY_TITLE) }.ok())
            .map(|v| indirect(&v.to_string()))
            .filter(|t| !t.trim().is_empty())
            .or_else(|| unsafe { link_name(&link) })?;
        return Some(Entry { name, open: Open::Link(data.to_vec()) });
    }
    let item = object.cast::<IShellItem>().ok()?;
    let name = unsafe { item_name(&item, SIGDN_NORMALDISPLAY) }?;
    let path = unsafe { item_name(&item, SIGDN_DESKTOPABSOLUTEPARSING) }?;
    Some(Entry { name, open: Open::Path(path) })
}

fn is_true(v: &PROPVARIANT) -> bool {
    bool::try_from(v).unwrap_or(false)
}

/// Kısayolun adı: açıklaması ya da hedefinin görünen adı.
unsafe fn link_name(link: &IShellLinkW) -> Option<String> {
    let mut buf = [0u16; 512];
    if unsafe { link.GetDescription(&mut buf) }.is_ok() {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let text = indirect(&String::from_utf16_lossy(&buf[..len]));
        if !text.trim().is_empty() {
            return Some(text);
        }
    }
    let pidl = unsafe { link.GetIDList() }.ok()?;
    let name = unsafe { SHGetNameFromIDList(pidl, SIGDN_NORMALDISPLAY) }.ok();
    unsafe { CoTaskMemFree(Some(pidl as *const _)) };
    let name = name?;
    let text = unsafe { name.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(name.0 as *const _)) };
    text.filter(|t| !t.is_empty())
}

unsafe fn item_name(item: &IShellItem, kind: windows::Win32::UI::Shell::SIGDN) -> Option<String> {
    let name = unsafe { item.GetDisplayName(kind) }.ok()?;
    let text = unsafe { name.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(name.0 as *const _)) };
    text.filter(|t| !t.is_empty())
}

/// "@dosya.dll,-123" biçimindeki dolaylı metni çözer.
fn indirect(text: &str) -> String {
    if !text.starts_with('@') {
        return text.to_owned();
    }
    let mut buf = [0u16; 512];
    match unsafe { SHLoadIndirectString(&HSTRING::from(text), &mut buf, None) } {
        Ok(()) => {
            let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            String::from_utf16_lossy(&buf[..len])
        }
        Err(_) => String::new(),
    }
}

// --- Sabitlenenler ---------------------------------------------------------------------------------------------

/// DestList kaydı: akış numarası ve sabit sırası (sabit değilse None).
#[derive(Debug, PartialEq)]
struct DestEntry {
    stream: u32,
    pin: Option<i32>,
}

/// DestList akışı. Başlık 32 bayt (sürüm, kayıt sayısı, sabit sayısı…). Kayıt: 0x58 akış no, 0x6C sabit sırası
/// (-1 sabit değil); yol uzunluğu sürüm 1'de 0x70'te, sonraki sürümlerde 0x80'de ve yoldan sonra 4 bayt var.
fn parse_destlist(bytes: &[u8]) -> Vec<DestEntry> {
    let rd32 = |at: usize| bytes.get(at..at + 4).map(|v| u32::from_le_bytes([v[0], v[1], v[2], v[3]]));
    let rd16 = |at: usize| bytes.get(at..at + 2).map(|v| u16::from_le_bytes([v[0], v[1]]));
    let mut out = Vec::new();
    let (Some(version), Some(count)) = (rd32(0), rd32(4)) else { return out };
    if !(1..=6).contains(&version) || count > 4096 {
        return out;
    }
    let (len_at, tail) = if version == 1 { (0x70, 0) } else { (0x80, 4) };
    let mut at = 32;
    for _ in 0..count {
        let (Some(stream), Some(pin), Some(chars)) = (rd32(at + 0x58), rd32(at + 0x6C), rd16(at + len_at)) else { break };
        let next = at + len_at + 2 + chars as usize * 2 + tail;
        if next > bytes.len() {
            break;
        }
        let pin = pin as i32;
        out.push(DestEntry { stream, pin: (pin >= 0).then_some(pin) });
        at = next;
    }
    out
}

/// Kullanıcının atlama listesine sabitlediği öğeler, sabit sırasıyla.
pub fn pinned(aumid: &str) -> Vec<Entry> {
    let _com = super::icons::com();
    let Some(dir) = recent_dir() else { return Vec::new() };
    let file = dir.join("AutomaticDestinations").join(format!("{}.automaticDestinations-ms", app_id(aumid)));
    if !file.is_file() {
        return Vec::new();
    }
    // Explorer dosyayı açık tutabilir: kopyası okunur.
    let copy = std::env::temp_dir().join(format!("zodyvel-dest-{}.tmp", std::process::id()));
    if std::fs::copy(&file, &copy).is_err() {
        return Vec::new();
    }
    let out = unsafe { read_pinned(&copy) }.unwrap_or_default();
    let _ = std::fs::remove_file(&copy);
    out
}

unsafe fn read_stream(storage: &windows::Win32::System::Com::StructuredStorage::IStorage, name: &str) -> Option<Vec<u8>> {
    let stream = unsafe { storage.OpenStream(&HSTRING::from(name), None, STGM_READ | STGM_SHARE_EXCLUSIVE, 0) }.ok()?;
    let mut out = Vec::new();
    let mut buf = [0u8; 16384];
    loop {
        let mut read = 0u32;
        let hr = unsafe { stream.Read(buf.as_mut_ptr().cast(), buf.len() as u32, Some(&mut read)) };
        if hr.is_err() {
            return None;
        }
        if read == 0 {
            break;
        }
        out.extend_from_slice(&buf[..read as usize]);
        if out.len() > 4 << 20 {
            return None;
        }
    }
    Some(out)
}

unsafe fn read_pinned(file: &std::path::Path) -> Option<Vec<Entry>> {
    let storage = unsafe { StgOpenStorage(&HSTRING::from(file.as_os_str()), None, STGM_READ | STGM_SHARE_DENY_WRITE, None, 0) }.ok()?;
    let dest = unsafe { read_stream(&storage, "DestList") }?;
    let mut pins: Vec<(i32, u32)> = parse_destlist(&dest).into_iter().filter_map(|e| e.pin.map(|p| (p, e.stream))).collect();
    pins.sort();
    let mut out = Vec::new();
    for (_, stream) in pins.into_iter().take(MAX_PINNED) {
        let Some(data) = (unsafe { read_stream(&storage, &format!("{stream:x}")) }) else { continue };
        let Some(link) = (unsafe { load_link(&data) }) else { continue };
        if let Some(name) = unsafe { link_name(&link) } {
            out.push(Entry { name, open: Open::Link(data) });
        }
    }
    Some(out)
}

unsafe fn load_link(data: &[u8]) -> Option<IShellLinkW> {
    let link: IShellLinkW = unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }.ok()?;
    let stream = unsafe { SHCreateMemStream(Some(data)) }?;
    unsafe { link.cast::<IPersistStream>().ok()?.Load(&stream) }.ok()?;
    Some(link)
}

/// Menü öğesini açar. Kısayol geçici .lnk'ye yazılıp kabukla açılır.
pub fn open(open: &Open) -> bool {
    match open {
        Open::Path(path) => crate::win::shell_open(path),
        Open::Link(data) => unsafe {
            let Some(link) = load_link(data) else { return false };
            let Ok(file) = link.cast::<IPersistFile>() else { return false };
            // Her açılış kendi dosyasını yazar (art arda iki seçim birbirini ezmesin); kabuk okuduktan sonra silinir.
            static SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("zodyvel-jumplist-{}-{n}.lnk", std::process::id()));
            if file.Save(&HSTRING::from(path.as_os_str()), true).is_err() {
                return false;
            }
            let ok = crate::win::shell_open(&path.to_string_lossy());
            let _ = std::fs::remove_file(&path);
            ok
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_id_matches_windows() {
        // Windows'ta bilinen dosya adları.
        assert_eq!(app_id("Microsoft.Windows.Explorer"), "f01b4d95cf55d32a");
        assert_eq!(app_id("Chrome"), "5d696d521de238c3");
        assert_eq!(app_id("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App"), "16f2f0042ddbe0e8");
        assert_eq!(app_id("chrome"), app_id("CHROME"));
    }

    #[test]
    fn custom_rejects_garbage() {
        assert!(parse_custom(&[]).is_empty());
        assert!(parse_custom(&[1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]).is_empty());
        // Yalnız bilinen kategori (son kullanılanlar): bölüm yok.
        let mut known = vec![2, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0];
        known.extend_from_slice(&FOOTER.to_le_bytes());
        assert!(parse_custom(&known).is_empty());
    }

    #[test]
    fn destlist_pins() {
        let mut bytes = vec![0u8; 32];
        bytes[0] = 4;
        bytes[4] = 2;
        for (stream, pin, path) in [(0x1a_u32, -1_i32, "C:\\a"), (0x2b, 0, "C:\\bb")] {
            let mut entry = vec![0u8; 0x82];
            entry[0x58..0x5C].copy_from_slice(&stream.to_le_bytes());
            entry[0x6C..0x70].copy_from_slice(&pin.to_le_bytes());
            entry[0x80..0x82].copy_from_slice(&(path.len() as u16).to_le_bytes());
            for u in path.encode_utf16() {
                entry.extend_from_slice(&u.to_le_bytes());
            }
            entry.extend_from_slice(&[0; 4]);
            bytes.extend(entry);
        }
        assert_eq!(parse_destlist(&bytes), vec![DestEntry { stream: 0x1a, pin: None }, DestEntry { stream: 0x2b, pin: Some(0) }]);
        assert!(parse_destlist(&bytes[..40]).is_empty());
    }
}
