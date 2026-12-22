use std::path::Path;

/// Ada geometrisi tek kaynaktan (DERIN 4.6): `src/lib/geometry.json` arayüzle ortak; buradan Rust sabitleri üretilir
/// (`island.rs` içine alır). Düz bir nesne, yalnız sayı alanları okunur; eksik alan derlemeyi durdurur.
fn geometry() {
    const SOURCE: &str = "../src/lib/geometry.json";
    println!("cargo:rerun-if-changed={SOURCE}");
    let text = std::fs::read_to_string(SOURCE).expect("src/lib/geometry.json okunamadı");
    let num = |key: &str| -> f64 {
        let at = text.find(&format!("\"{key}\"")).unwrap_or_else(|| panic!("geometry.json: {key} yok"));
        let rest = &text[at + key.len() + 2..];
        let rest = rest.trim_start().strip_prefix(':').unwrap_or_else(|| panic!("geometry.json: {key} sonrası ':' yok")).trim_start();
        let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).unwrap_or(rest.len());
        rest[..end].parse().unwrap_or_else(|_| panic!("geometry.json: {key} sayı değil"))
    };
    let consts = [
        ("WINDOW_W", "windowW", true),
        ("WINDOW_H", "windowH", true),
        ("NOTCH_W", "notchW", false),
        ("NOTCH_H", "notchH", false),
        ("RADIUS_THIN_MAX_H", "radiusThinMaxH", false),
        ("RADIUS_THIN", "radiusThin", false),
        ("RADIUS_MAX", "radiusMax", false),
    ];
    let mut out = String::from("// src-tauri/build.rs üretir (src/lib/geometry.json). Elle değiştirme.\n");
    for (name, key, public) in consts {
        let vis = if public { "pub " } else { "" };
        out.push_str(&format!("{vis}const {name}: f64 = {:?};\n", num(key)));
    }
    let dir = std::env::var("OUT_DIR").expect("OUT_DIR yok");
    std::fs::write(Path::new(&dir).join("geometry.rs"), out).expect("geometry.rs yazılamadı");
}

/// W6a (DERIN 6.1): `generate_handler![...]` içindeki komut adları. AppManifest'e verilince her komut için
/// `allow-<komut>` izni üretilir ve komutlar yalnız bir izin dosyasında (`capabilities/<pencere>.json`) adı geçen
/// pencereden çağrılabilir. İzin dosyalarını `node scripts/capabilities.mjs` üretir.
fn handler_commands() -> &'static [&'static str] {
    println!("cargo:rerun-if-changed=src/main.rs");
    let main = std::fs::read_to_string("src/main.rs").expect("src/main.rs okunamadı");
    let start = main.find("generate_handler![").expect("generate_handler! yok");
    let end = start + main[start..].find("])").expect("generate_handler! kapanmıyor");
    let names: Vec<&'static str> = main[start + "generate_handler![".len()..end]
        .split(',')
        .filter_map(|p| p.trim().rsplit("::").next().map(str::trim))
        .filter(|n| !n.is_empty())
        .map(|n| &*Box::leak(n.to_owned().into_boxed_str()))
        .collect();
    assert!(names.len() > 50, "komut listesi okunamadı");
    Box::leak(names.into_boxed_slice())
}

fn main() {
    geometry();
    println!("cargo:rerun-if-changed=capabilities");
    // Bildirimdeki Windows 8+ beyanı olmadan katmanlı alt pencere (dosya rafının bırakma penceresi) kurulamaz.
    // Bildirim yalnız ASCII olmalı; Türkçe harf Windows'un okuyamadığı bir bildirim üretiyor.
    let windows = tauri_build::WindowsAttributes::new().app_manifest(include_str!("app.manifest"));
    let manifest = tauri_build::AppManifest::new().commands(handler_commands());
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows).app_manifest(manifest)).expect("tauri build betiği çalışamadı");
}
