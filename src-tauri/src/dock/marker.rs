//! İşaret dosyası (`%LOCALAPPDATA%\Zodyvel\taskbar-hidden.txt`): Windows görev çubuğu gizliyken diskte durur ve
//! çubuğun eski otomatik gizleme ayarını tutar. Çubuğa dokunan **her** adımdan önce yazılır, geri getirilince
//! silinir (yalnız çubuğun gerçekten göründüğü doğrulanınca). Uygulama çökse ya da zorla kapatılsa bile bekçi süreç ve bir sonraki açılış bu dosyayı görüp çubuğu
//! eski hâline döndürür. Saf ayrıştırma testli; dosya işlemleri atomik (geçici dosya + yer değiştirme).

use std::path::{Path, PathBuf};

const HEADER: &str = "zodyvel-taskbar 1";

/// Gizlemeden önceki durum.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Marker {
    /// Kullanıcının çubuğu zaten "otomatik gizle" kipindeydi: geri getirirken bu kip korunur.
    pub autohide_was: bool,
    /// Çubuğu gizleyen sürecin kimliği (0: bilinmiyor, eski biçim). Eski bir bekçi, yeni açılan Zodyvel'in gizlediği
    /// çubuğa bununla dokunmaz.
    pub owner: u32,
    /// Geri getirme başladı: çubuk bir daha gizlenmez. İşaret, çubuk görünene kadar yine de durur; yarıda kalan
    /// kurtarmayı bir sonraki açılış tamamlar.
    pub restoring: bool,
}

impl Marker {
    pub fn to_text(self) -> String {
        format!("{HEADER}\nautohide={}\npid={}\nrestoring={}\n", u8::from(self.autohide_was), self.owner, u8::from(self.restoring))
    }

    /// Bozuk ya da yabancı içerik de "işaret var" sayılır (çubuk yine geri getirilmeli); bilinmeyen değer
    /// için güvenli varsayım otomatik gizlemenin kapalı olmasıdır (Windows'un varsayılanı).
    pub fn parse(text: &str) -> Marker {
        let value = |key: &str| text.lines().find_map(|line| line.trim().strip_prefix(key)?.strip_prefix('=')).map(str::trim);
        Marker {
            autohide_was: value("autohide") == Some("1"),
            owner: value("pid").and_then(|v| v.parse().ok()).unwrap_or(0),
            restoring: value("restoring") == Some("1"),
        }
    }
}

/// İşaret dosyasının yeri. Ayar klasöründen bağımsız: bekçi süreç Tauri kurmadan da bulabilmeli.
#[cfg(not(test))]
pub fn path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("Zodyvel").join("taskbar-hidden.txt"))
}

/// Testler gerçek işarete hiç dokunmaz.
#[cfg(test)]
pub fn path() -> Option<PathBuf> {
    Some(super::bar_test::dir().join("taskbar-hidden.txt"))
}

pub fn read_at(path: &Path) -> Option<Marker> {
    std::fs::read_to_string(path).ok().map(|text| Marker::parse(&text)).or_else(|| path.exists().then_some(Marker::default()))
}

pub fn write_at(path: &Path, marker: Marker) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!("txt.{}.tmp", std::process::id()));
    std::fs::write(&tmp, marker.to_text())?;
    std::fs::rename(&tmp, path)
}

pub fn remove_at(path: &Path) {
    let _ = std::fs::remove_file(path);
}

pub fn read() -> Option<Marker> {
    path().and_then(|p| read_at(&p))
}

pub fn write(marker: Marker) -> std::io::Result<()> {
    let path = path().ok_or_else(|| std::io::Error::other("LOCALAPPDATA yok"))?;
    write_at(&path, marker)
}

pub fn remove() {
    if let Some(path) = path() {
        remove_at(&path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        for autohide_was in [false, true] {
            for restoring in [false, true] {
                let m = Marker { autohide_was, owner: 4242, restoring };
                assert_eq!(Marker::parse(&m.to_text()), m);
            }
        }
    }

    #[test]
    fn old_and_broken_text() {
        assert_eq!(Marker::parse(""), Marker::default());
        assert_eq!(Marker::parse("çöp\nautohide=evet\npid=-3"), Marker::default());
        assert_eq!(Marker::parse("  autohide = 1"), Marker::default());
        // Eski sürümün yazdığı işaret (pid yok).
        assert_eq!(Marker::parse("zodyvel-taskbar 1\r\nautohide=1\r\n"), Marker { autohide_was: true, ..Marker::default() });
    }

    #[test]
    fn file_write_read_remove() {
        let dir = std::env::temp_dir().join(format!("zodyvel-marker-test-{}", std::process::id()));
        let path = dir.join("taskbar-hidden.txt");
        assert_eq!(read_at(&path), None);
        write_at(&path, Marker { autohide_was: true, ..Marker::default() }).unwrap();
        assert_eq!(read_at(&path), Some(Marker { autohide_was: true, ..Marker::default() }));
        // Üzerine yazma da atomik; geçici dosya kalmaz.
        write_at(&path, Marker::default()).unwrap();
        assert_eq!(read_at(&path), Some(Marker::default()));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        remove_at(&path);
        assert_eq!(read_at(&path), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
