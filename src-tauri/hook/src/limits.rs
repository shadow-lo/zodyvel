//! AI aracı plan limiti: AI aracı durum satırı (`statusLine`) köprüsü.
//!
//! AI aracı durum satırı komutuna her yanıttan sonra oturum JSON'unu stdin'den verir; Pro/Max
//! hesaplarda içinde `rate_limits.five_hour` ve `rate_limits.seven_day` (`used_percentage` 0–100,
//! `resets_at` Unix saniye) bulunur. Köprü bu iki pencereyi hesap başına `~/.zodyvel/limits/<anahtar>.json`a yazar; Zodyvel
//! oradan okur. Kullanıcının önceki durum satırı komutu kayıtta onaltılık (`--chain <hex>`) saklanır:
//! köprü aynı girdiyle onu çalıştırır ve çıktısını aynen basar. Önceki komut yoksa kısa bir limit
//! satırı basar. Saf kısım; dosya ve süreç işleri `main.rs`'tedir.

use serde_json::{Map, Value, json};

/// Ayar dosyasındaki durum satırı kaydımızı tanıyan işaret.
pub const STATUSLINE_MARKER: &str = "--zodyvel-statusline-v1";
/// Önceki durum satırı komutu (UTF-8, onaltılık) bu bayraktan sonra gelir.
pub const CHAIN_FLAG: &str = "--chain";
/// Z7'den önceki tek dosya (`%USERPROFILE%\.zodyvel\limits.json`); Zodyvel varsayılan hesap için yedek olarak okur.
pub const LIMITS_FILE: &str = "limits.json";
/// Z7 (DERIN 5.2): hesap başına dosyalar `%USERPROFILE%\.zodyvel\limits\<anahtar>.json`. Anahtar, AI aracı
/// ayar klasörünün (`*_CONFIG_DIR`, yoksa `%USERPROFILE%\.<araç>`) özetidir: AI aracı bir klasörde tek
/// hesap tutar, iki hesap = iki klasör. Hesap adı/e-posta, token okunmaz.
pub const LIMITS_DIR: &str = "limits";
/// Önceki komut en çok bu kadar bekletilir; sonra durdurulur (AI aracı da yeni güncellemede iptal eder).
pub const CHAIN_TIMEOUT_SECS: u64 = 8;

/// Durum satırı girdisinden yalnız geçerli pencereler: `{"fiveHour": {"pct", "resetsAt"}, "sevenDay": …}`.
/// Hesapta limit yoksa (API anahtarı) ya da ilk yanıttan önce `None`.
pub fn windows(payload: &Value) -> Option<Map<String, Value>> {
    let limits = payload.get("rate_limits")?.as_object()?;
    let mut out = Map::new();
    for (key, name) in [("five_hour", "fiveHour"), ("seven_day", "sevenDay")] {
        let Some(window) = limits.get(key) else { continue };
        let pct = window.get("used_percentage").and_then(Value::as_f64).filter(|p| p.is_finite());
        let resets = window.get("resets_at").and_then(Value::as_f64).filter(|r| r.is_finite() && *r > 0.0);
        if let (Some(pct), Some(resets)) = (pct, resets) {
            out.insert(name.to_owned(), json!({ "pct": pct.clamp(0.0, 100.0), "resetsAt": resets as u64 }));
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Klasör yolunun karşılaştırma biçimi: düz bölü, sondaki bölüler yok, küçük harf (Windows yolları harf
/// duyarsız).
pub fn normalize_dir(dir: &str) -> String {
    dir.trim().replace('\\', "/").trim_end_matches('/').to_lowercase()
}

/// Hesap anahtarı: normalleşmiş klasör yolunun FNV-1a 64 özeti, 16 onaltılık hane. Gizlilik için değil, dosya
/// adı olsun ve Zodyvel aynı klasörden aynı anahtarı hesaplasın diye.
pub fn account_key(dir: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in normalize_dir(dir).bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// AI aracının ayar klasörü: `*_CONFIG_DIR` (boş değilse), yoksa `<home>\.<araç>`.
pub fn config_dir(env_dir: Option<&str>, home: &str) -> String {
    match env_dir.map(str::trim).filter(|d| !d.is_empty()) {
        Some(dir) => dir.to_owned(),
        None => format!("{}\\.claude", home.trim_end_matches(['\\', '/'])),
    }
}

/// Hesap dosyasının içeriği (v2). `at`: son yazım (değişince ya da en çok `SEEN_REFRESH_MS`de bir; ms); `dir`: ayar klasörü; `entry`:
/// `*_CODE_ENTRYPOINT` (ör. "cli", masaüstü uygulamasınınki ayrı; masaüstü Code sekmesi durum satırını
/// çalıştırıyor mu sorusunun cevabı da bu alandan okunur).
pub fn record(windows: &Map<String, Value>, at_ms: u64, dir: &str, entry: &str) -> String {
    let mut root = windows.clone();
    root.insert("v".to_owned(), json!(2));
    root.insert("at".to_owned(), json!(at_ms));
    root.insert("dir".to_owned(), json!(dir));
    root.insert("entry".to_owned(), json!(entry));
    let mut text = Value::Object(root).to_string();
    text.push('\n');
    text
}

/// DERIN 5.2: aynı pencerede (aynı `resetsAt`) yüzde yalnız artar. Aynı hesaptaki iki oturumdan biri eski
/// değeri bildirirse kart geri gitmez. Pencere yenilendiyse (farklı `resetsAt`) yeni değer geçer.
pub fn merge(existing: &str, mut windows: Map<String, Value>) -> Map<String, Value> {
    let Ok(Value::Object(old)) = serde_json::from_str::<Value>(existing) else { return windows };
    for key in ["fiveHour", "sevenDay"] {
        let (Some(new), Some(prev)) = (windows.get(key), old.get(key)) else { continue };
        let same_window = new.get("resetsAt").is_some() && new.get("resetsAt") == prev.get("resetsAt");
        let pct = |w: &Value| w.get("pct").and_then(Value::as_f64).unwrap_or(0.0);
        if same_window && pct(prev) > pct(new) {
            windows.insert(key.to_owned(), prev.clone());
        }
    }
    windows
}

/// Aynı değerler en çok bu sıklıkla yeniden yazılır (`at` = son görülme, en çok bu kadar eski).
pub const SEEN_REFRESH_MS: u64 = 5 * 60_000;

/// Dosyadaki `at` (son yazım, ms); yoksa 0.
pub fn seen_at(existing: &str) -> u64 {
    serde_json::from_str::<Value>(existing).ok().and_then(|v| v.get("at").and_then(Value::as_u64)).unwrap_or(0)
}

/// Dosyadaki pencereler ve giriş noktası yenileriyle aynı mı (aynıysa dosya yeniden yazılmaz).
pub fn same_windows(existing: &str, windows: &Map<String, Value>, entry: &str) -> bool {
    let Ok(Value::Object(old)) = serde_json::from_str::<Value>(existing) else { return false };
    ["fiveHour", "sevenDay"].iter().all(|k| old.get(*k) == windows.get(*k)) && old.get("entry").and_then(Value::as_str).unwrap_or("") == entry
}

/// Önceki komut yokken basılan satır: "AI aracı %23 · hafta %41".
pub fn line(windows: &Map<String, Value>) -> String {
    let pct = |k: &str| windows.get(k).and_then(|w| w.get("pct")).and_then(Value::as_f64).map(|p| p.round() as u64);
    match (pct("fiveHour"), pct("sevenDay")) {
        (Some(five), Some(week)) => format!("Claude %{five} · hafta %{week}"),
        (Some(five), None) => format!("Claude %{five}"),
        (None, Some(week)) => format!("Claude hafta %{week}"),
        (None, None) => String::new(),
    }
}

pub fn hex_encode(text: &str) -> String {
    text.bytes().map(|b| format!("{b:02x}")).collect()
}

pub fn hex_decode(hex: &str) -> Option<String> {
    if !hex.len().is_multiple_of(2) || !hex.is_ascii() {
        return None;
    }
    let bytes: Option<Vec<u8>> = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok()).collect();
    String::from_utf8(bytes?).ok()
}

/// Kayıttaki komut metninden önceki komut (`--chain <hex>`).
pub fn chained(command: &str) -> Option<String> {
    let mut parts = command.split_whitespace();
    parts.by_ref().find(|p| *p == CHAIN_FLAG)?;
    hex_decode(parts.next()?).filter(|c| !c.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_both_windows_and_skips_missing_or_bad_ones() {
        let payload = json!({ "rate_limits": {
            "five_hour": { "used_percentage": 23.5, "resets_at": 1738425600 },
            "seven_day": { "used_percentage": 141.2, "resets_at": 1738857600 },
            "spend_limit": { "used_percentage": 5, "resets_at": 1 }
        }});
        let w = windows(&payload).unwrap();
        assert_eq!(w["fiveHour"], json!({ "pct": 23.5, "resetsAt": 1738425600u64 }));
        assert_eq!(w["sevenDay"]["pct"], 100.0);
        assert_eq!(w.len(), 2);
        assert_eq!(line(&w), "Claude %24 · hafta %100");

        let only_week = json!({ "rate_limits": { "five_hour": { "used_percentage": 3 }, "seven_day": { "used_percentage": 41, "resets_at": 9 } } });
        assert_eq!(line(&windows(&only_week).unwrap()), "Claude hafta %41");
        assert!(windows(&json!({ "model": {} })).is_none());
        assert!(windows(&json!({ "rate_limits": {} })).is_none());
    }

    #[test]
    fn record_round_trips_and_detects_change() {
        let w = windows(&json!({ "rate_limits": { "five_hour": { "used_percentage": 10, "resets_at": 5 } } })).unwrap();
        let text = record(&w, 42, r"C:\Users\a\.claude", "cli");
        assert!(text.contains(r#""v":2"#) && text.contains(r#""entry":"cli""#));
        assert!(same_windows(&text, &w, "cli"));
        assert!(!same_windows(&text, &w, "claude-desktop"), "giriş noktası değişince yazılır");
        let other = windows(&json!({ "rate_limits": { "five_hour": { "used_percentage": 11, "resets_at": 5 } } })).unwrap();
        assert!(!same_windows(&text, &other, "cli"));
        assert!(!same_windows("bozuk", &w, "cli"));
    }

    #[test]
    fn percent_only_grows_within_a_window() {
        let old = record(&windows(&json!({ "rate_limits": { "five_hour": { "used_percentage": 40, "resets_at": 5 } } })).unwrap(), 1, "d", "cli");
        let stale = windows(&json!({ "rate_limits": { "five_hour": { "used_percentage": 30, "resets_at": 5 }, "seven_day": { "used_percentage": 9, "resets_at": 7 } } })).unwrap();
        let merged = merge(&old, stale);
        assert_eq!(merged["fiveHour"]["pct"], 40.0);
        assert_eq!(merged["sevenDay"]["pct"], 9.0);
        // Yeni pencere: düşük değer geçer.
        let reset = windows(&json!({ "rate_limits": { "five_hour": { "used_percentage": 2, "resets_at": 99 } } })).unwrap();
        assert_eq!(merge(&old, reset)["fiveHour"]["pct"], 2.0);
        assert_eq!(merge("bozuk", windows(&json!({ "rate_limits": { "five_hour": { "used_percentage": 1, "resets_at": 1 } } })).unwrap())["fiveHour"]["pct"], 1.0);
    }

    #[test]
    fn account_key_ignores_case_and_slashes() {
        assert_eq!(account_key(r"C:\Users\A\.claude\"), account_key("c:/users/a/.claude"));
        assert_ne!(account_key(r"C:\Users\A\.claude"), account_key(r"C:\Users\A\.claude-is"));
        assert_eq!(account_key("x").len(), 16);
        assert_eq!(config_dir(None, r"C:\Users\A"), r"C:\Users\A\.claude");
        assert_eq!(config_dir(Some("  "), r"C:\Users\A\"), r"C:\Users\A\.claude");
        assert_eq!(config_dir(Some(r"D:\cc2"), r"C:\Users\A"), r"D:\cc2");
    }

    #[test]
    fn chain_survives_quotes_spaces_and_turkish() {
        let original = r#"bash -c "echo 'Şu an' | jq -r '.model.display_name'""#;
        let command = format!("C:/Users/a/.zodyvel/bin/zodyvel-hook.exe {STATUSLINE_MARKER} {CHAIN_FLAG} {}", hex_encode(original));
        assert_eq!(chained(&command).as_deref(), Some(original));
        assert_eq!(chained(&format!("x {STATUSLINE_MARKER}")), None);
        assert_eq!(hex_decode("zz"), None);
        assert_eq!(hex_decode("abc"), None);
    }
}
