//! Şifreli küçük dosyalar (W6a, DERIN 6.2): Windows'un kullanıcıya bağlı şifrelemesiyle (DPAPI,
//! `CryptProtectData`) yazılan JSON. Yalnız bu Windows hesabı açabilir; dosyayı başka kullanıcı ya da başka
//! bilgisayar kopyalasa da okuyamaz. Yapılacaklar, Bugün (ajanda, Zodymetre, modlar), "dünden kalan" ve sonra
//! Zody Defteri buradan geçer. Not: aynı hesapta çalışan zararlı yazılıma karşı koruma değildir.
//!
//! Biçim: 4 baytlık tür imi + DPAPI kutusu (içinde JSON). Ek entropi her tür için ayrıdır; aynı hesaptaki başka
//! bir dosya ya da uygulamanın kutusuyla karışmayı önler (gizlilik için değil). Yazma geçici dosya + yer
//! değiştirmeyle yapılır (yarım dosya kalmaz); hata metinlerinde içerik geçmez.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

/// Bir dosya türü: imi ve entropisi.
#[derive(Clone, Copy, Debug)]
pub struct Kind {
    pub magic: &'static [u8; 4],
    pub entropy: &'static [u8],
}

/// Okuma sonucu. `Bad`: dosya var ama açılamadı (bozuk ya da başka hesaba ait); üstüne yazılmamalı.
#[derive(Debug)]
pub enum Read<T> {
    Missing,
    Ok(T),
    Bad,
}

pub fn read<T: DeserializeOwned>(kind: Kind, path: &Path) -> Read<T> {
    let Ok(bytes) = fs::read(path) else { return Read::Missing };
    match open(kind, &bytes).and_then(|json| serde_json::from_slice::<T>(&json).ok()) {
        Some(value) => Read::Ok(value),
        None => Read::Bad,
    }
}

pub fn write<T: Serialize + ?Sized>(kind: Kind, path: &Path, value: &T) -> Result<(), String> {
    let json = serde_json::to_vec(value).map_err(|_| "veri biçimlenemedi".to_string())?;
    let mut sealed = kind.magic.to_vec();
    sealed.extend(dpapi::protect(&json, kind.entropy).ok_or("veri şifrelenemedi")?);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, sealed).map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e.to_string()
    })
}

/// Açılamayan dosyayı silmeden kenara alır (`<ad>.bad`): veri kaybolmaz, yeni liste boş başlar.
pub fn set_aside(path: &Path) {
    let mut bad = path.as_os_str().to_owned();
    bad.push(".bad");
    let _ = fs::rename(path, PathBuf::from(bad));
}

/// Eski düz JSON dosyasından bir kez taşıma: şifreli dosya yoksa ve eski dosya okunabiliyorsa şifreliye yazılır,
/// sonra eski dosya silinir. Şifrelenemezse eski dosya olduğu gibi kalır (veri kaybolmaz). Dönen değer, eski
/// dosyadan gelen içerik (taşındıysa).
pub fn migrate_plain<T: Serialize + DeserializeOwned>(kind: Kind, sealed: &Path, plain: &Path) -> Option<T> {
    if sealed.exists() {
        // Şifreli olan asıl; açılabiliyorsa eski düz dosya diskte kalmasın (açılamıyorsa eskisi yedek kalır).
        if matches!(read::<T>(kind, sealed), Read::Ok(_)) {
            let _ = fs::remove_file(plain);
        }
        return None;
    }
    let value: T = serde_json::from_slice(&fs::read(plain).ok()?).ok()?;
    write(kind, sealed, &value).ok()?;
    let _ = fs::remove_file(plain);
    Some(value)
}

fn open(kind: Kind, bytes: &[u8]) -> Option<Vec<u8>> {
    dpapi::unprotect(bytes.strip_prefix(kind.magic.as_slice())?, kind.entropy)
}

mod dpapi {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData};

    fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 }
    }

    /// Çıkan kutuyu kopyalayıp Windows'un ayırdığı belleği sıfırlayarak bırakır.
    fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
        // SAFETY: başarılı çağrıda pbData, cbData uzunluğunda geçerli bir LocalAlloc bloğu.
        let slice = unsafe { std::slice::from_raw_parts_mut(out.pbData, out.cbData as usize) };
        let bytes = slice.to_vec();
        slice.fill(0);
        unsafe {
            let _ = LocalFree(Some(HLOCAL(out.pbData.cast())));
        }
        bytes
    }

    pub fn protect(plain: &[u8], entropy: &[u8]) -> Option<Vec<u8>> {
        let (input, entropy) = (blob(plain), blob(entropy));
        let mut out = CRYPT_INTEGER_BLOB::default();
        // SAFETY: giriş blokları çağrı boyunca yaşar; çıkış `take` ile bırakılır.
        unsafe { CryptProtectData(&input, None, Some(&entropy), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out) }.ok()?;
        Some(take(out))
    }

    pub fn unprotect(sealed: &[u8], entropy: &[u8]) -> Option<Vec<u8>> {
        let (input, entropy) = (blob(sealed), blob(entropy));
        let mut out = CRYPT_INTEGER_BLOB::default();
        // SAFETY: yukarıdakiyle aynı.
        unsafe { CryptUnprotectData(&input, None, Some(&entropy), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out) }.ok()?;
        Some(take(out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Kind = Kind { magic: b"ZVXA", entropy: b"Zodyvel.test.a" };
    const B: Kind = Kind { magic: b"ZVXA", entropy: b"Zodyvel.test.b" };

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("zodyvel-store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn round_trip_is_encrypted_and_kinds_do_not_mix() {
        let d = dir("rt");
        let path = d.join("x.dat");
        write(A, &path, &vec!["Gizli not".to_string()]).unwrap();
        let raw = fs::read(&path).unwrap();
        assert!(raw.starts_with(b"ZVXA") && !raw.windows(5).any(|w| w == b"Gizli"));
        assert!(matches!(read::<Vec<String>>(A, &path), Read::Ok(v) if v == ["Gizli not"]));
        assert!(matches!(read::<Vec<String>>(B, &path), Read::Bad), "başka türün entropisiyle açılmaz");
        assert!(matches!(read::<Vec<String>>(A, &d.join("yok.dat")), Read::Missing));
        set_aside(&path);
        assert!(d.join("x.dat.bad").exists() && !path.exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn plain_file_migrates_once_and_is_removed() {
        let d = dir("mig");
        fs::create_dir_all(&d).unwrap();
        let (plain, sealed) = (d.join("a.json"), d.join("a.dat"));
        fs::write(&plain, r#"["eski"]"#).unwrap();
        assert_eq!(migrate_plain::<Vec<String>>(A, &sealed, &plain), Some(vec!["eski".to_string()]));
        assert!(!plain.exists() && sealed.exists());
        assert!(matches!(read::<Vec<String>>(A, &sealed), Read::Ok(v) if v == ["eski"]));
        // Şifreli varken gelen eski dosya yalnız silinir, şifreliyi ezmez.
        fs::write(&plain, r#"["daha eski"]"#).unwrap();
        assert_eq!(migrate_plain::<Vec<String>>(A, &sealed, &plain), None);
        assert!(!plain.exists());
        assert!(matches!(read::<Vec<String>>(A, &sealed), Read::Ok(v) if v == ["eski"]));
        let _ = fs::remove_dir_all(&d);
    }
}
