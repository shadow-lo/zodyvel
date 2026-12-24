//! Başlat menüsünün widget'ları: hangi widget hangi alanda, hangi boyda. Görünüm ve sığma hesabı arayüzde
//! (src/start/widgets.ts); burada yalnız seçim saklanır.
//!
//! - Alttan adanın alanı `island`, Bandın kenarları `left` ve `right`. `None`: hiç düzenlenmedi, arayüz varsayılanı gösterir.
//! - Bozuk kayıt ayar dosyasının kalanını düşürmez: tanınmayan widget, boy ve yinelenen kayıt atılır.
//! - Kapalı modülün widget'ı silinmez (modül açılınca geri gelir). Bu yüzden toplam yer burada denetlenmez; sığmayanı
//!   arayüz küçültür ya da göstermez.
//! - Yazan tek komut `start_widgets_set`. Kartların kendi komutları `cards.rs`te.

use std::collections::HashSet;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use tauri::AppHandle;

use super::apps::{self, blocking};
use crate::settings;

/// Tanınan widget'lar (arayüzde WIDGETS, tests/start-widgets.test.ts eşitliği denetler).
const KNOWN: [&str; 12] = ["sessions", "limit", "usage", "changes", "calendar", "todos", "timer", "music", "weather", "system", "note", "clock"];

/// S 1x1, M 2x1, L 2x2 karo.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Size {
    S,
    M,
    L,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Tile {
    pub id: String,
    pub size: Size,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct StartWidgets {
    #[serde(deserialize_with = "tiles")]
    pub island: Option<Vec<Tile>>,
    #[serde(deserialize_with = "tiles")]
    pub left: Option<Vec<Tile>>,
    #[serde(deserialize_with = "tiles")]
    pub right: Option<Vec<Tile>>,
    /// "Boş kalsın": boş alan öneri göstermez.
    pub hidden: bool,
}

impl StartWidgets {
    pub fn clean(self) -> Self {
        // Bir widget bir görünümde bir kez durur; Bandın iki kenarı tek görünümdür.
        let mut band = HashSet::new();
        Self { island: unique(self.island, &mut HashSet::new()), left: unique(self.left, &mut band), right: unique(self.right, &mut band), hidden: self.hidden }
    }
}

fn unique(list: Option<Vec<Tile>>, seen: &mut HashSet<String>) -> Option<Vec<Tile>> {
    list.map(|tiles| tiles.into_iter().filter(|t| KNOWN.contains(&t.id.as_str()) && seen.insert(t.id.clone())).collect())
}

/// Okunamayan karo atlanır, liste olmayan değer "hiç düzenlenmedi" sayılır.
fn tiles<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Vec<Tile>>, D::Error> {
    Ok(match Value::deserialize(from)? {
        Value::Array(list) => Some(list.into_iter().filter_map(|t| serde_json::from_value(t).ok()).collect()),
        _ => None,
    })
}

/// Ayar dosyasındaki kayıt; okunamıyorsa varsayılan.
pub(super) fn lenient<'de, D: Deserializer<'de>>(from: D) -> Result<StartWidgets, D::Error> {
    Ok(serde_json::from_value(Value::deserialize(from)?).unwrap_or_default())
}

/// Düzenleme bitince yerleşimi kaydeder.
#[tauri::command]
pub async fn start_widgets_set(app: AppHandle, widgets: StartWidgets) -> Result<(), String> {
    apps::enabled(&app)?;
    blocking(move || settings::modify(&app, |s| s.start.widgets = widgets.clean()).map(|_| ())).await?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::start::StartPrefs;

    fn read(json: &str) -> StartWidgets {
        let mut prefs: StartPrefs = serde_json::from_str(json).unwrap();
        prefs.sanitize();
        prefs.widgets
    }

    fn tile(id: &str, size: Size) -> Tile {
        Tile { id: id.into(), size }
    }

    #[test]
    fn old_file_has_no_layout() {
        assert_eq!(read(r#"{"enabled":true,"look":"band"}"#), StartWidgets::default());
    }

    #[test]
    fn unknown_and_repeated_tiles_are_dropped() {
        let w = read(
            r#"{"widgets":{"island":[{"id":"music","size":"M"},{"id":"music","size":"L"},{"id":"yok","size":"S"},{"id":"clock","size":"XL"},{"id":"todos"},7],
                "left":[{"id":"clock","size":"S"}],"right":[{"id":"clock","size":"M"},{"id":"music","size":"L"}],"hidden":true}}"#,
        );
        assert_eq!(w.island, Some(vec![tile("music", Size::M)]));
        assert_eq!((w.left, w.right), (Some(vec![tile("clock", Size::S)]), Some(vec![tile("music", Size::L)])));
        assert!(w.hidden);
    }

    #[test]
    fn broken_layout_keeps_the_other_settings() {
        for bad in ["5", "null", "[]", r#"{"hidden":"evet"}"#] {
            let mut prefs: StartPrefs = serde_json::from_str(&format!(r#"{{"enabled":true,"look":"band","widgets":{bad}}}"#)).unwrap();
            prefs.sanitize();
            assert_eq!((prefs.enabled, prefs.look.as_str(), prefs.widgets), (true, "band", StartWidgets::default()), "{bad}");
        }
        assert_eq!(read(r#"{"widgets":{"island":"x","left":[]}}"#), StartWidgets { left: Some(vec![]), ..Default::default() });
    }

    #[test]
    fn layout_survives_a_round_trip() {
        let w = StartWidgets { island: Some(vec![tile("weather", Size::S), tile("calendar", Size::L)]), hidden: true, ..Default::default() };
        let prefs = StartPrefs { widgets: w.clone(), ..Default::default() };
        assert_eq!(read(&serde_json::to_string(&prefs).unwrap()), w);
    }
}
