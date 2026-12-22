//! Widget'ın masaüstündeki yeri ve boyutu (ayarda saklanır) ile ekranların arayüze giden görüntüsü. Saf, testli.
//! Yerleşim kuralları (ızgara, boş yer bulma, sığdırma) arayüzde: `src/widgets/layout.ts`.

use serde::{Deserialize, Serialize};

use crate::display::Monitor;
use crate::settings::WIDGET_IDS;
use crate::win::Rect;

/// Ekranının sol üstüne göre mantıksal piksel (ekran ölçeği hariç); ekran adı Windows'un aygıt adıdır.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Place {
    pub id: String,
    pub screen: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// Yerin ait olduğu ekran düzeni (arayüz verir, `layout.ts` `setupOf`); her düzenin yerleri ayrı saklanır:
    /// çözünürlük değişip geri gelince ya da ikinci ekran yeniden takılınca widget eski yerindedir. Eski kayıtta boş.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub setup: String,
    /// Kullanıcı yerine sabitledi.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
}

/// En çok bu kadar ekran düzeni saklanır (en yeni başta; layout.ts MAX_SETUPS ile aynı).
const MAX_SETUPS: usize = 6;
const MAX_SETUP_LEN: usize = 640;
const MAX_POS: f64 = 20_000.0;
const MIN_SIZE: f64 = 96.0;
const MAX_SIZE: f64 = 4_000.0;

/// Bilinmeyen kimlik, sayı olmayan değer, aynı düzende tekrar ve fazla düzen atılır; gerisi makul aralığa çekilir. Ekranı takılı olmayan
/// kayıt **kalır** (ekran geri takılınca widget yerine döner).
pub fn clean_places(places: Vec<Place>) -> Vec<Place> {
    let mut out: Vec<Place> = Vec::new();
    let mut setups: Vec<String> = Vec::new();
    for mut p in places {
        let finite = [p.x, p.y, p.w, p.h].iter().all(|v| v.is_finite());
        if !finite || !WIDGET_IDS.contains(&p.id.as_str()) || p.screen.len() > 64 || p.setup.len() > MAX_SETUP_LEN || out.iter().any(|o| o.id == p.id && o.setup == p.setup) {
            continue;
        }
        if !setups.contains(&p.setup) {
            if setups.len() == MAX_SETUPS {
                continue;
            }
            setups.push(p.setup.clone());
        }
        p.x = p.x.clamp(0.0, MAX_POS);
        p.y = p.y.clamp(0.0, MAX_POS);
        p.w = p.w.clamp(MIN_SIZE, MAX_SIZE);
        p.h = p.h.clamp(MIN_SIZE, MAX_SIZE);
        out.push(p);
    }
    out
}

/// Bir ekran: fiziksel piksel, widget penceresinin sol üstüne göre.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Screen {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub scale: f64,
    pub primary: bool,
}

/// Bütün ekranları kapsayan dikdörtgen (widget penceresinin yeri). Ekran yoksa None.
pub fn union(monitors: &[Monitor]) -> Option<Rect> {
    monitors.iter().map(|m| m.rect).reduce(|a, b| Rect {
        left: a.left.min(b.left),
        top: a.top.min(b.top),
        right: a.right.max(b.right),
        bottom: a.bottom.max(b.bottom),
    })
}

pub fn screens(monitors: &[Monitor]) -> Vec<Screen> {
    let Some(all) = union(monitors) else { return Vec::new() };
    monitors
        .iter()
        .map(|m| Screen {
            id: m.id.clone(),
            x: m.rect.left - all.left,
            y: m.rect.top - all.top,
            w: m.rect.right - m.rect.left,
            h: m.rect.bottom - m.rect.top,
            scale: m.scale,
            primary: m.primary,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(id: &str, x: f64, w: f64) -> Place {
        Place { id: id.into(), screen: r"\\.\DISPLAY1".into(), x, y: 10.0, w, h: 160.0, ..Place::default() }
    }

    #[test]
    fn bad_places_are_dropped_and_sizes_clamped() {
        let out = clean_places(vec![
            place("clock", -5.0, 10.0),
            place("clock", 50.0, 200.0),
            place("yok", 0.0, 200.0),
            place("music", f64::NAN, 200.0),
            place("ai", 40.0, 1e9),
        ]);
        assert_eq!(out.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["clock", "ai"]);
        assert_eq!((out[0].x, out[0].w), (0.0, MIN_SIZE));
        assert_eq!(out[1].w, MAX_SIZE);
    }

    #[test]
    fn each_screen_setup_keeps_its_own_place() {
        let at = |setup: &str, x| Place { setup: setup.into(), pinned: true, ..place("clock", x, 200.0) };
        let out = clean_places(vec![at("a", 1.0), at("b", 2.0), at("a", 3.0)]);
        assert_eq!(out.iter().map(|p| p.x).collect::<Vec<_>>(), [1.0, 2.0], "aynı düzende ikinci kayıt atılır");
        assert!(out[0].pinned);
        let many = clean_places((0..10).map(|n| at(&n.to_string(), 1.0)).collect());
        assert_eq!(many.len(), MAX_SETUPS);
        assert_eq!(many[0].setup, "0", "en yeni düzen kalır");
        assert!(clean_places(vec![at(&"x".repeat(MAX_SETUP_LEN + 1), 1.0)]).is_empty());
    }

    #[test]
    fn old_record_without_setup_still_loads() {
        let old: Place = serde_json::from_str(r#"{"id":"clock","screen":"A","x":1,"y":2,"w":176,"h":176}"#).unwrap();
        assert!(old.setup.is_empty() && !old.pinned);
        assert!(!serde_json::to_string(&old).unwrap().contains("setup"));
    }

    #[test]
    fn screens_are_relative_to_the_whole_desktop() {
        let at = |id: &str, left, right, primary| Monitor {
            id: id.into(),
            rect: Rect { left, top: 0, right, bottom: 1080 },
            scale: 1.0,
            primary,
        };
        let list = [at("a", 0, 1920, true), at("b", -1280, 0, false)];
        assert_eq!(union(&list), Some(Rect { left: -1280, top: 0, right: 1920, bottom: 1080 }));
        let out = screens(&list);
        assert_eq!((out[0].x, out[0].w), (1280, 1920));
        assert_eq!((out[1].x, out[1].w), (0, 1280));
        assert!(screens(&[]).is_empty());
    }
}
