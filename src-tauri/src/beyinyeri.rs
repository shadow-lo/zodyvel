//! Zody beyninin çalışma klasörü (W3, DERIN 3.1 ve 3.7/#14): `%LOCALAPPDATA%\Zodyvel\beyin`.
//!
//! Beyin eskiden `%TEMP%`'te çalışıyordu; orası her programın yazdığı ortak bir alan ve oraya bırakılan
//! `.<araç>/settings.json` hook'u ya da `araç yönergesi` talimatı beyne girebilirdi. Bu klasör yalnız Zodyvel'indir,
//! kullanıcının profil ACL'ini miras alır ve her başlatmadan önce boşaltılır: beklenmeyen her şey silinir ve
//! kayda yalnız sayısı yazılır. Araç sunucusu yapılandırması (jeton içerir) komut satırı yerine buraya
//! `mcp.json` olarak yazılır; süreç kapanınca ve uygulama açılışında silinir.
//!
//! Bu modül `brain/` dışında durur: beyin modülü dosya sistemine hiç dokunmaz (bkz. `brain::tests`).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Once;

const MCP: &str = "mcp.json";
static ILK: Once = Once::new();

fn yol() -> PathBuf {
    crate::debuglog::dir().join("beyin")
}

/// Klasörü oluşturur ve beklenmeyen içeriği siler. Çalışan sürecin `mcp.json`'u korunur; yalnız uygulamanın
/// bu açılışındaki ilk çağrıda (önceki oturumdan kalmış olabilir) o da silinir. Oluşturulamazsa None: beyin o
/// zaman başlatılmaz (ortak geçici klasöre geri düşülmez).
pub fn hazirla() -> Option<PathBuf> {
    let dizin = yol();
    fs::create_dir_all(&dizin).ok()?;
    ILK.call_once(mcp_sil);
    let silinen = bosalt(&dizin);
    if silinen > 0 {
        crate::debuglog::line(format!("beyin: çalışma klasöründe beklenmeyen {silinen} öğe silindi"));
    }
    Some(dizin)
}

/// `mcp.json` dışındaki her şeyi siler, kaç öğe sildiğini döndürür.
fn bosalt(dizin: &Path) -> usize {
    let Ok(girdiler) = fs::read_dir(dizin) else { return 0 };
    let mut sayi = 0;
    for g in girdiler.flatten() {
        if g.file_name() == MCP && g.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        let p = g.path();
        // symlink/junction izlenmez: `remove_dir_all` bağlantının kendisini kaldırır, hedefine inmez.
        let _ = if g.file_type().is_ok_and(|t| t.is_dir()) { fs::remove_dir_all(&p) } else { fs::remove_file(&p) };
        sayi += 1;
    }
    sayi
}

/// Araç sunucusu yapılandırmasını dosyaya yazar, yolunu döndürür.
pub fn mcp_yaz(icerik: &str) -> Option<PathBuf> {
    let p = yol().join(MCP);
    fs::write(&p, icerik).ok()?;
    Some(p)
}

/// Jetonlu yapılandırmayı siler (süreç kapandı).
pub fn mcp_sil() {
    let _ = fs::remove_file(yol().join(MCP));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bosaltma_beklenmeyeni_siler_mcp_kalir() {
        let d = std::env::temp_dir().join(format!("zodyvel-beyin-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join(".claude")).unwrap();
        fs::write(d.join(".claude").join("settings.json"), "{}").unwrap();
        fs::write(d.join("CLAUDE.md"), "talimat").unwrap();
        fs::write(d.join(".mcp.json"), "{}").unwrap();
        fs::write(d.join(MCP), "{}").unwrap();
        assert_eq!(bosalt(&d), 3);
        let kalan: Vec<_> = fs::read_dir(&d).unwrap().flatten().map(|g| g.file_name()).collect();
        assert_eq!(kalan, vec![std::ffi::OsString::from(MCP)]);
        let _ = fs::remove_dir_all(&d);
    }
}
