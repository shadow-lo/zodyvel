//! Mesaj kartındaki fotoğraf: Discord ve WhatsApp'ın bildirime koyduğu kişi (ya da grup) resmi.
//!
//! - Resmin yeri bildirimin kendi kaydından okunur (`notif_open::xml`), resim uygulamanın bu bilgisayara yazdığı dosyadır.
//!   İnternet adresi ve ağ yolu kabul edilmez: hiçbir yere bağlanılmaz.
//! - Yalnız geçici klasörden ve uygulamanın kendi klasöründen, yalnız resim biçimindeki küçük dosya okunur.
//! - Resim ada penceresine gider, kart kapanınca unutulur; kopyası yazılmaz. Bulunamazsa uygulamanın simgesi kalır.

use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine;
use windows::Data::Xml::Dom::{XmlDocument, XmlElement};
use windows::core::{HSTRING, Interface};

/// Bundan büyük resim alınmaz (Discord'unki ≈60 KB).
const MAX_BYTES: u64 = 1024 * 1024;
/// Bildirim kaydı diske bir an geç yazılabilir.
const AGAIN: Duration = Duration::from_millis(150);

/// Fotoğrafın `data:` adresi. Dosya okur: arayüz iş parçacığında çağrılmaz, çağıran COM'a katılmış olmalı.
pub fn of(id: u32, aumid: &str) -> Option<String> {
    let xml = crate::notif_open::xml(id, aumid).or_else(|| {
        std::thread::sleep(AGAIN);
        crate::notif_open::xml(id, aumid)
    })?;
    let local = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    let mut roots = vec![std::env::temp_dir()];
    let package = aumid.split_once('!').map(|(family, _)| local.join("Packages").join(family));
    roots.extend(package.clone());
    let path = file_of(&source(&xml)?, package.as_deref())?;
    read(&path, &roots)
}

/// Bildirimin kişi resmi: `<image placement="appLogoOverride" src="…">`.
fn source(xml: &str) -> Option<String> {
    let doc = XmlDocument::new().ok()?;
    doc.LoadXml(&HSTRING::from(xml.trim_start_matches('\u{feff}').trim_end_matches('\0'))).ok()?;
    let all = doc.GetElementsByTagName(&HSTRING::from("image")).ok()?;
    (0..all.Length().ok()?).find_map(|i| {
        let image: XmlElement = all.Item(i).ok()?.cast().ok()?;
        let read = |name: &str| image.GetAttribute(&HSTRING::from(name)).map(|v| v.to_string()).unwrap_or_default();
        (read("placement").eq_ignore_ascii_case("appLogoOverride")).then(|| read("src")).filter(|s| !s.is_empty())
    })
}

/// Yazılan yerin dosya yolu; internet adresi, ağ yolu ve `..` için `None` (saf).
fn file_of(src: &str, package: Option<&Path>) -> Option<PathBuf> {
    let lower = src.to_ascii_lowercase();
    let path = if lower.starts_with("ms-appdata:///") {
        let (place, rest) = src["ms-appdata:///".len()..].split_once('/')?;
        let folder = match place.to_ascii_lowercase().as_str() {
            "local" => "LocalState",
            "localcache" => "LocalCache",
            "temp" => "TempState",
            _ => return None,
        };
        format!(r"{}\{folder}\{}", package?.display(), unescape(rest)?)
    } else if lower.starts_with("file:///") {
        unescape(&src["file:///".len()..])?
    } else {
        src.to_owned()
    };
    let path = path.replace('/', r"\");
    let b = path.as_bytes();
    let drive = b.len() > 3 && b[0].is_ascii_alphabetic() && &b[1..3] == br":\";
    let plain = !path[2.min(path.len())..].contains(':') && !path.split('\\').any(|part| part == "..") && !path.chars().any(char::is_control);
    (drive && plain).then(|| PathBuf::from(path))
}

/// `%20` gibi kaçışlar (saf).
fn unescape(text: &str) -> Option<String> {
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.bytes();
    while let Some(b) = bytes.next() {
        if b != b'%' {
            out.push(b);
            continue;
        }
        let hex = [bytes.next()?, bytes.next()?];
        out.push(u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?);
    }
    String::from_utf8(out).ok()
}

/// İlk baytlardan resmin türü; başka dosya gönderilmez (saf).
fn kind(data: &[u8]) -> Option<&'static str> {
    match data {
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("jpeg"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("webp"),
        _ => None,
    }
}

fn read(path: &Path, roots: &[PathBuf]) -> Option<String> {
    // Bağlantılar çözüldükten sonra da izinli klasörde olmalı.
    let real = path.canonicalize().ok()?;
    if !roots.iter().filter_map(|r| r.canonicalize().ok()).any(|r| real.starts_with(r)) {
        return None;
    }
    let size = std::fs::metadata(&real).ok().filter(|m| m.is_file())?.len();
    if size > MAX_BYTES {
        return None;
    }
    let data = std::fs::read(&real).ok()?;
    Some(format!("data:image/{};base64,{}", kind(&data)?, base64::engine::general_purpose::STANDARD.encode(&data)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_person_picture_is_taken() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let xml = r#"<toast><visual><binding template="ToastGeneric"><text>&lt;image placement="appLogoOverride" src="C:\sahte.png"/&gt;</text>
            <image placement="hero" src="C:\buyuk.png"/><image placement="appLogoOverride" src="C:\Temp/a&amp;b.png"/></binding></visual></toast>"#;
        assert_eq!(source(xml).as_deref(), Some(r"C:\Temp/a&b.png"));
        assert_eq!(source("<toast/>"), None);
        assert_eq!(source("bozuk"), None);
    }

    #[test]
    fn nothing_is_fetched_from_a_network() {
        let package = Path::new(r"C:\P");
        for bad in [
            "https://a.b/c.png",
            "http://a.b/c.png",
            r"\\sunucu\p\a.png",
            "//sunucu/p/a.png",
            "file://sunucu/p/a.png",
            "file:////sunucu/p/a.png",
            r"C:\Temp\..\gizli.png",
            "file:///C:/Temp/%2e%2e/gizli.png",
            r"C:\Temp\a.png:akis",
            "ms-appx:///a.png",
            "ms-appdata:///roaming/a.png",
            "a.png",
            "",
            "ğ",
        ] {
            assert_eq!(file_of(bad, Some(package)), None, "{bad}");
        }
        assert_eq!(file_of(r"C:\Temp/a.png", None), Some(r"C:\Temp\a.png".into()));
        assert_eq!(file_of("file:///C:/Temp/a%20b.png", None), Some(r"C:\Temp\a b.png".into()));
        assert_eq!(file_of("ms-appdata:///local/x/a.jpg", Some(package)), Some(r"C:\P\LocalState\x\a.jpg".into()));
        assert_eq!(file_of("ms-appdata:///local/a.jpg", None), None);
    }

    #[test]
    fn only_a_picture_in_the_allowed_folder_is_read() {
        let dir = std::env::temp_dir().join(format!("zodyvel-foto-{}", std::process::id()));
        let (inside, outside) = (dir.join("ic"), dir.join("dis"));
        std::fs::create_dir_all(&inside).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        let put = |p: PathBuf, data: &[u8]| {
            std::fs::write(&p, data).unwrap();
            p
        };
        let png = b"\x89PNG\r\n\x1a\n";
        let roots = [inside.clone()];
        assert!(read(&put(inside.join("a.png"), png), &roots).unwrap().starts_with("data:image/png;base64,"));
        assert_eq!(read(&put(inside.join("b.png"), b"metin"), &roots), None);
        assert_eq!(read(&put(outside.join("a.png"), png), &roots), None);
        let mut big = png.to_vec();
        big.resize(MAX_BYTES as usize + 1, 0);
        assert_eq!(read(&put(inside.join("c.png"), &big), &roots), None);
        assert_eq!(read(&inside.join("yok.png"), &roots), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Bu bilgisayarda duran mesaj bildirimlerinin fotoğrafı okunuyor mu; ad, metin ve yol yazılmaz.
    #[test]
    #[ignore = "cihaz: duran Discord ya da WhatsApp bildirimi ister"]
    fn real_photos() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let list = crate::notifs::list().unwrap();
        for n in list.iter().filter(|n| n.aumid.contains("Discord") || n.aumid.contains("WhatsApp")) {
            let started = std::time::Instant::now();
            let photo = of(n.id, &n.aumid);
            println!("{} | {} bayt | {} ms", n.aumid, photo.map_or(0, |p| p.len()), started.elapsed().as_millis());
        }
    }
}
