//! Su ve mola modülü: bugün içilen bardak sayısı (çentikteki "İçtim 💧" düğmesi). Hatırlatmanın zamanlaması
//! arayüzde (src/lib/water.ts); burada yalnız sayaç durur.
//!
//! Veri `water.dat`: Windows'un kullanıcıya bağlı şifrelemesiyle (DPAPI, store.rs). Son 14 günün sayısı, başka
//! hiçbir şey. İş parçacığı, zamanlayıcı ve bellekte durum yok: her çağrı dosyayı okur/yazar. Modül kapalıyken
//! komutlar hata döner ve dosyaya dokunmaz. Ağ yok.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use crate::parts::Part;
use tauri::{AppHandle, Emitter, Manager};

use crate::lang::tr;
use crate::store::{self, Kind};

const KIND: Kind = Kind { magic: b"ZVW1", entropy: b"Zodyvel.water.v1" };
/// Bir günde sayılan en çok bardak (yanlışlıkla çok tıklamaya karşı).
const MAX_GLASSES: u32 = 40;
/// Saklanan gün sayısı (widget'taki haftalık görünüm); eskiler düşer.
const KEEP_DAYS: usize = 14;

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Day {
    /// Yerel tarih, "YYYY-MM-DD" (arayüz verir; gece yarısı orada belli).
    day: String,
    glasses: u32,
}

/// "YYYY-MM-DD" mi (yalnız rakam ve tire). Dosyaya başka bir şey yazılmasın.
fn valid_day(day: &str) -> bool {
    let b = day.as_bytes();
    b.len() == 10 && b.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() })
}

fn path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_config_dir().map(|d| d.join("water.dat")).map_err(|_| tr("Klasör bulunamadı.").to_string())
}

fn ready(app: &AppHandle, day: &str) -> Result<PathBuf, String> {
    if !crate::settings::current(app).part_wanted(Part::Water) {
        return Err(tr("Su ve mola kapalı.").into());
    }
    if !valid_day(day) {
        return Err(tr("Geçersiz gün.").into());
    }
    path(app)
}

fn read(path: &std::path::Path) -> Vec<Day> {
    match store::read::<Vec<Day>>(KIND, path) {
        store::Read::Ok(days) => days,
        store::Read::Missing => Vec::new(),
        store::Read::Bad => {
            // Açılamayan dosya silinmez, kenara alınır; sayaç sıfırdan başlar (yalnız su sayısı).
            store::set_aside(path);
            Vec::new()
        }
    }
}

/// Saf: `day` gününe `delta` ekler (0..MAX_GLASSES), en yeni KEEP_DAYS gün kalır. Yeni sayı döner.
fn bump(days: &mut Vec<Day>, day: &str, delta: i32) -> u32 {
    let at = match days.iter().position(|d| d.day == day) {
        Some(i) => i,
        None => {
            days.push(Day { day: day.into(), glasses: 0 });
            days.len() - 1
        }
    };
    let next = (days[at].glasses as i64 + delta as i64).clamp(0, MAX_GLASSES as i64) as u32;
    days[at].glasses = next;
    days.sort_by(|a, b| b.day.cmp(&a.day));
    days.truncate(KEEP_DAYS);
    next
}

/// Bugün içilen bardak.
#[tauri::command]
pub fn water_get(app: AppHandle, day: String) -> Result<u32, String> {
    let path = ready(&app, &day)?;
    Ok(read(&path).iter().find(|d| d.day == day).map_or(0, |d| d.glasses))
}

/// Saklanan son günler, yeniden eskiye (widget'taki hafta); kayıt olmayan gün listede yoktur.
#[tauri::command]
pub fn water_days(app: AppHandle, day: String) -> Result<Vec<Day>, String> {
    let path = ready(&app, &day)?;
    Ok(read(&path))
}

/// Bugünün bardakları (widget çentiği); modül kapalıysa 0.
pub fn today(app: &AppHandle) -> u32 {
    water_get(app.clone(), crate::today::local_day()).unwrap_or(0)
}

/// Bardak ekle (+1) ya da geri al (-1); yeni sayıyı döndürür.
#[tauri::command]
pub fn water_log(app: AppHandle, day: String, delta: i32) -> Result<u32, String> {
    let path = ready(&app, &day)?;
    let mut days = read(&path);
    let next = bump(&mut days, &day, delta.clamp(-1, 1));
    store::write(KIND, &path, &days)?;
    // Ada, widget ve Dock aynı sayacı gösterir.
    let _ = app.emit("water://changed", next);
    crate::widgets::data_changed();
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_format() {
        assert!(valid_day("2026-12-18"));
        for bad in ["2026-1-18", "2026/12/18", "../../x.dat", "2026-12-1a", ""] {
            assert!(!valid_day(bad), "{bad}");
        }
    }

    #[test]
    fn bump_clamps_and_keeps_recent_days() {
        let mut days = Vec::new();
        assert_eq!(bump(&mut days, "2026-12-18", -1), 0);
        assert_eq!(bump(&mut days, "2026-12-18", 1), 1);
        assert_eq!(bump(&mut days, "2026-12-18", 1), 2);
        for _ in 0..60 {
            bump(&mut days, "2026-12-18", 1);
        }
        assert_eq!(days[0].glasses, MAX_GLASSES);
        for d in 1..=20 {
            bump(&mut days, &format!("2026-11-{d:02}"), 1);
        }
        assert_eq!(days.len(), KEEP_DAYS);
        assert_eq!(days[0].day, "2026-12-18", "bugün düşmemeli");
    }

    #[test]
    fn file_is_encrypted() {
        let dir = std::env::temp_dir().join(format!("zodyvel-water-{}", std::process::id()));
        let file = dir.join("water.dat");
        let mut days = Vec::new();
        bump(&mut days, "2026-12-18", 1);
        store::write(KIND, &file, &days).unwrap();
        let raw = std::fs::read(&file).unwrap();
        assert!(raw.starts_with(KIND.magic));
        assert!(!raw.windows(10).any(|w| w == b"2026-12-18"), "düz metin diske gitmemeli");
        assert_eq!(read(&file), days);
        let _ = std::fs::remove_dir_all(dir);
    }
}
