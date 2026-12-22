//! Yapılacaklar dosyası (Z6, DERIN 6.2): `todos.dat`, Windows'un kullanıcıya bağlı şifrelemesiyle (DPAPI,
//! `CryptProtectData`) şifreli. Yalnız bu Windows hesabı açabilir; başka kullanıcı ya da başka bilgisayar
//! dosyayı kopyalasa da okuyamaz. Metin düz olarak diske, kayda ya da ağa gitmez.
//!
//! Biçim: `ZVT1` + DPAPI kutusu (içinde JSON dizi). Ek entropi sabiti, aynı hesaptaki başka bir uygulamanın
//! DPAPI kutusuyla karışmasını önler (gizlilik için değil).

use std::path::Path;

use super::Todo;
use crate::store::{self, Kind};

/// Z6 biçimi korunur (`ZVT1` + entropi): eski dosyalar aynen açılır.
const KIND: Kind = Kind { magic: b"ZVT1", entropy: b"Zodyvel.todos.v1" };
#[cfg(test)]
const MAGIC: &[u8; 4] = KIND.magic;

pub type Read = store::Read<Vec<Todo>>;

pub fn read(path: &Path) -> Read {
    store::read(KIND, path)
}

/// Geçici dosyaya yazıp yer değiştirir (yarım dosya kalmaz). Hata metninde içerik geçmez.
pub fn write(path: &Path, todos: &[Todo]) -> Result<(), String> {
    store::write(KIND, path, todos)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn todo(id: u64, text: &str, tag: &str) -> Todo {
        Todo { id, text: text.into(), done: false, tag: tag.into() }
    }

    #[test]
    fn round_trip_is_encrypted_on_disk() {
        let dir = std::env::temp_dir().join(format!("zodyvel-vault-{}", std::process::id()));
        let path = dir.join("todos.dat");
        let list = vec![todo(1, "Gizli market listesi", "Zodyvels"), todo(2, "İkinci", "")];
        write(&path, &list).unwrap();
        let raw = fs::read(&path).unwrap();
        assert!(raw.starts_with(MAGIC));
        assert!(!raw.windows(5).any(|w| w == b"Gizli"), "düz metin diske gitmemeli");
        assert!(!raw.windows(8).any(|w| w == b"Zodyvels"));
        match read(&path) {
            Read::Ok(back) => assert_eq!(back, list),
            other => panic!("{other:?}"),
        }
        // Bozuk dosya "Bad": üstüne yazılmamalı.
        fs::write(&path, b"ZVT1bozuk").unwrap();
        assert!(matches!(read(&path), Read::Bad));
        fs::write(&path, b"[]").unwrap();
        assert!(matches!(read(&path), Read::Bad));
        assert!(matches!(read(&dir.join("yok.dat")), Read::Missing));
        let _ = fs::remove_dir_all(dir);
    }
}
