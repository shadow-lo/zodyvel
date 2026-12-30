//! Arayüz dili. Ayar `language`: "auto" (Windows ile aynı) ya da `LANGS` kimliği. Pencereler metni kendi sözlüğünden
//! okur (src/lib/i18n); dil değişince `lang://changed` ile yenilenirler.
//!
//! Rust'ta kurulan arayüz cümleleri: `tr("…")`, değer taşıyorsa `trf!("{0} iş", n)`. Anahtar Türkçe metnin kendisidir,
//! sözlük `src-tauri/lang/<dil>.json` (`node scripts/dil/rust.mjs`). Günlük, denetim kaydı ve yapay zekâya giden
//! metin çevrilmez. Metin üretildiği andaki dilde kalır: karşılaştırma çevrilmiş metinle yapılmaz.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

use tauri::{AppHandle, Emitter, Manager};

/// src/lib/i18n/index.ts `LANGS` ile aynı; ikinci değer Windows'un birincil dil numarası (LANGID'in alt 10 biti).
pub const LANGS: [(&str, u16); 12] = [
    ("tr", 0x1f),
    ("en", 0x09),
    ("de", 0x07),
    ("fr", 0x0c),
    ("es", 0x0a),
    ("pt", 0x16),
    ("it", 0x10),
    ("pl", 0x15),
    ("ru", 0x19),
    ("ja", 0x11),
    ("ko", 0x12),
    ("zh", 0x04),
];

/// Yazılmış sözlükler. Yeni dil: `src-tauri/lang/<dil>.json` + bu listeye satır (tests/dil-rust.test.ts denetler).
const FILES: [(&str, &str); 11] = [
    ("de", include_str!("../lang/de.json")),
    ("en", include_str!("../lang/en.json")),
    ("es", include_str!("../lang/es.json")),
    ("fr", include_str!("../lang/fr.json")),
    ("it", include_str!("../lang/it.json")),
    ("ja", include_str!("../lang/ja.json")),
    ("ko", include_str!("../lang/ko.json")),
    ("pl", include_str!("../lang/pl.json")),
    ("pt", include_str!("../lang/pt.json")),
    ("ru", include_str!("../lang/ru.json")),
    ("zh", include_str!("../lang/zh.json")),
];

type Dict = HashMap<String, String>;
/// Yalnız kullanılan dilin sözlüğü çözülür; Türkçede hiçbiri.
static DICTS: [OnceLock<Dict>; FILES.len()] = [const { OnceLock::new() }; FILES.len()];

/// Geçerli dilin `LANGS` sırası.
static NOW: AtomicU8 = AtomicU8::new(0);

pub fn valid(setting: &str) -> bool {
    setting == "auto" || LANGS.iter().any(|(id, _)| *id == setting)
}

/// Windows'un dili listede yoksa İngilizce.
fn from_windows(langid: u16) -> usize {
    LANGS.iter().position(|(_, primary)| *primary == langid & 0x3ff).unwrap_or(1)
}

fn resolve(setting: &str) -> usize {
    if setting == "auto" {
        // SAFETY: bağımsız değişken almaz, yalnız oturumun arayüz dilini okur.
        return from_windows(unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() });
    }
    LANGS.iter().position(|(id, _)| *id == setting).unwrap_or(0)
}

/// Türkçede `None`. Sözlüğü henüz yazılmamış dilde İngilizce (arayüzle aynı kural).
fn dict() -> Option<&'static Dict> {
    let lang = now();
    if lang == "tr" {
        return None;
    }
    let find = |lang: &str| FILES.iter().position(|(id, _)| *id == lang);
    let i = find(lang).or_else(|| find("en"))?;
    Some(DICTS[i].get_or_init(|| serde_json::from_str(FILES[i].1).unwrap_or_default()))
}

/// Çevrilecek sabit: metin burada kalır, gösterilirken `tr(SABIT)` çağrılır. Sözlük aracı anahtarı buradan bulur.
pub const fn key(text: &'static str) -> &'static str {
    text
}

/// Seçili dildeki karşılığı; sözlükte yoksa Türkçesi. Aynı Türkçe kelime iki ayrı şey demekse anahtarın sonuna
/// `@@ayırıcı` yazılır ("Açık@@hava"); gösterilmez.
pub fn tr(key: &'static str) -> &'static str {
    dict().and_then(|d| d.get(key)).map_or_else(|| key.split("@@").next().unwrap_or(key), String::as_str)
}

/// Başka süreçten ya da kutudan (köprü, telefon) gelen hazır Türkçe metin; tanınmıyorsa olduğu gibi kalır.
pub fn text(shown: &str) -> String {
    dict().and_then(|d| d.get(shown)).map_or(shown, String::as_str).to_owned()
}

/// Yapay zekâ talimatlarındaki dil adı (talimatın kendisi Türkçedir).
const NAMES: [&str; LANGS.len()] =
    ["Türkçe", "İngilizce", "Almanca", "Fransızca", "İspanyolca", "Brezilya Portekizcesi", "İtalyanca", "Lehçe", "Rusça", "Japonca", "Korece", "Basitleştirilmiş Çince"];

/// Yapay zekâya giden talimat: "Türkçe cevap ver" seçili dilin adını, "Sıradaki adım" o dildeki karşılığını alır.
pub fn prompt(instruction: &str) -> String {
    prompt_in(NAMES[NOW.load(Ordering::Relaxed) as usize], tr("Sıradaki adım"), instruction)
}

fn prompt_in(name: &str, next: &str, instruction: &str) -> String {
    instruction.replace("Türkçe", name).replace("Sıradaki adım", next)
}

/// Çoğul biçim sırası, src/lib/i18n/index.ts `format` ile aynı: "tekil|çoğul" ya da "tekil|az|çok".
fn form(lang: &str, n: f64, forms: usize) -> usize {
    let whole = n.fract() == 0.0;
    let (d, h) = ((n.abs() % 10.0) as u32, (n.abs() % 100.0) as u32);
    let few = whole && (2..=4).contains(&d) && !(12..=14).contains(&h);
    let last = forms - 1;
    match lang {
        "fr" | "pt" if (0.0..2.0).contains(&n) => 0,
        "ru" if whole && d == 1 && h != 11 => 0,
        "pl" | "ru" if few && forms > 2 => 1,
        "fr" | "pt" | "ru" | "ja" | "ko" | "zh" => last,
        _ if n == 1.0 => 0,
        _ => last,
    }
}

/// `trf!` arkası: `{0}` yer tutucularını doldurur; çoğul biçimi ilk sayı değeri seçer.
pub fn fill(key: &'static str, args: &[&dyn Display]) -> String {
    fill_in(now(), tr(key), args)
}

fn fill_in(lang: &str, template: &str, args: &[&dyn Display]) -> String {
    let args: Vec<String> = args.iter().map(ToString::to_string).collect();
    let forms: Vec<&str> = template.split('|').collect();
    let mut rest = if forms.len() > 1 {
        let n = args.iter().find_map(|a| a.parse::<f64>().ok().filter(|n| n.is_finite())).unwrap_or(0.0);
        forms[form(lang, n, forms.len())]
    } else {
        template
    };
    // Tek geçiş: değerin içindeki "{0}" yer tutucu sayılmaz.
    let mut out = String::with_capacity(rest.len() + 32);
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        let slot = &rest.as_bytes()[at..];
        if slot.len() > 2 && slot[1].is_ascii_digit() && slot[2] == b'}' {
            out.push_str(args.get(usize::from(slot[1] - b'0')).map_or("", String::as_str));
            rest = &rest[at + 3..];
        } else {
            out.push('{');
            rest = &rest[at + 1..];
        }
    }
    out.push_str(rest);
    out
}

/// Değerli metin: `trf!("{0} pencere açık", n)`.
macro_rules! trf {
    ($key:literal, $($arg:expr),+ $(,)?) => { $crate::lang::fill($key, &[$(&$arg),+]) };
}
pub(crate) use trf;

pub fn now() -> &'static str {
    LANGS[NOW.load(Ordering::Relaxed) as usize].0
}

/// Ayarı uygular; dil gerçekten değiştiyse `true`.
pub fn set(setting: &str) -> bool {
    let next = resolve(setting) as u8;
    NOW.swap(next, Ordering::Relaxed) != next
}

pub fn changed(app: &AppHandle, setting: &str) {
    if set(setting) {
        let _ = app.emit("lang://changed", now());
        crate::tray::sync_lang(app);
        // Görev çubuğunda adı görünen açık pencereler.
        for (label, title) in [(crate::settings::WINDOW_LABEL, tr("Zodyvel · Ayarlar")), (crate::updater::LABEL, tr("Zodyvel · Güncelleme"))] {
            if let Some(window) = app.get_webview_window(label) {
                let _ = window.set_title(title);
            }
        }
    }
}

#[tauri::command]
pub fn lang_get() -> &'static str {
    now()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_language_picks_a_known_one() {
        assert_eq!(LANGS[from_windows(0x041f)].0, "tr");
        assert_eq!(LANGS[from_windows(0x0416)].0, "pt", "Brezilya");
        assert_eq!(LANGS[from_windows(0x0c07)].0, "de", "Avusturya Almancası");
        assert_eq!(LANGS[from_windows(0x041d)].0, "en", "listede olmayan dil İngilizce olur");
    }

    #[test]
    fn fills_slots_and_picks_plural() {
        assert_eq!(trf!("{0} · {1}", "{1}", 2), "{1} · 2", "değerin içi yer tutucu değil");
        assert_eq!(fill_in("en", "{1} of {0}", &[&3, &"a"]), "a of 3");
        let en = |n: i32| fill_in("en", "{0} file|{0} files", &[&n]);
        assert_eq!([en(0), en(1), en(2)], ["0 files", "1 file", "2 files"]);
        let pl = |n: i32| fill_in("pl", "{0} plik|{0} pliki|{0} plików", &[&n]);
        assert_eq!([pl(1), pl(3), pl(5), pl(13), pl(22)], ["1 plik", "3 pliki", "5 plików", "13 plików", "22 pliki"]);
        assert_eq!([form("ru", 21.0, 3), form("ru", 11.0, 3), form("fr", 0.0, 2), form("ja", 1.0, 1)], [0, 2, 0, 0]);
    }

    #[test]
    fn prompts_ask_for_the_chosen_language() {
        assert_eq!(prompt("Türkçe cevap ver"), "Türkçe cevap ver");
        assert_eq!(prompt_in(NAMES[1], "Next step", "Türkçe yaz, sonda 'Sıradaki adım'"), "İngilizce yaz, sonda 'Next step'");
    }

    #[test]
    fn marker_is_not_shown() {
        assert_eq!(tr("Açık@@hava"), "Açık");
    }

    #[test]
    fn dictionaries_are_readable() {
        for (id, json) in FILES {
            assert!(LANGS.iter().any(|(l, _)| *l == id));
            assert!(serde_json::from_str::<Dict>(json).is_ok(), "{id}");
        }
    }

    #[test]
    fn unknown_setting_is_turkish() {
        assert_eq!(LANGS[resolve("xx")].0, "tr");
        assert!(valid("auto") && valid("ja") && !valid("xx"));
    }
}
