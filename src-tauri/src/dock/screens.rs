//! Dock hangi ekranlarda (D3b): saf seçim, Win32 çağrısı yok, testli. Ekran listesini `win::monitors` okur.
//!
//! Ana ekranın dock'u her zaman `dock` etiketli penceredir; diğer ekranlarınki `dock-at-<aygıt adı>` (ör.
//! `dock-at-DISPLAY2`). Ana ekran değişirse `dock` penceresi yeni ana ekrana taşınır, eskisinin yerine o ekranın
//! etiketiyle yeni pencere açılır.

use serde::{Deserialize, Serialize};

use crate::display::Monitor;

/// İkincil ekran dock pencerelerinin etiket öneki (izinler `scripts/capabilities.mjs`'te bu önekle verilir).
pub const PREFIX: &str = "dock-at-";

/// Ayarlar › Dock › Ekranlar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Screens {
    /// Yalnız ana ekranda (varsayılan). Diğer ekranların Windows çubuğuna dokunulmaz.
    #[default]
    Primary,
    /// Her ekranda ayrı dock; ikincil ekranların Windows çubukları da gizlenir.
    All,
}

/// Pencere etiketi bir dock penceresi mi (ana ya da ikincil; panel değil).
pub fn is_dock_label(label: &str, main: &str) -> bool {
    label == main || label.starts_with(PREFIX)
}

/// İkincil ekranın etiketi: aygıt adının harf ve rakamları (`\\.\DISPLAY2` → `dock-at-DISPLAY2`). Ad boşsa sıra.
fn secondary_label(monitor: &Monitor, index: usize) -> String {
    let name: String = monitor.id.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if name.is_empty() { format!("{PREFIX}{index}") } else { format!("{PREFIX}{name}") }
}

/// İstenen dock pencereleri: (etiket, ekran). Ana ekran (işaretli yoksa ilk ekran) her zaman `main` etiketiyle başta.
pub fn wanted(monitors: &[Monitor], screens: Screens, main: &str) -> Vec<(String, Monitor)> {
    let primary = monitors.iter().position(|m| m.primary).unwrap_or(0);
    let Some(first) = monitors.get(primary) else { return Vec::new() };
    let mut out = vec![(main.to_owned(), first.clone())];
    if screens == Screens::All {
        for (index, monitor) in monitors.iter().enumerate() {
            if index == primary {
                continue;
            }
            let label = secondary_label(monitor, index);
            // Aynı ada düşen iki ekran (olmamalı) tek pencere alır.
            if !out.iter().any(|(l, _)| *l == label) {
                out.push((label, monitor.clone()));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::win::Rect;

    fn screen(id: &str, left: i32, primary: bool) -> Monitor {
        Monitor { id: id.into(), rect: Rect { left, top: 0, right: left + 1920, bottom: 1080 }, scale: 1.0, primary }
    }

    #[test]
    fn primary_only() {
        let list = [screen(r"\\.\DISPLAY1", 0, true), screen(r"\\.\DISPLAY2", 1920, false)];
        let w = wanted(&list, Screens::Primary, "dock");
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].0, "dock");
        assert_eq!(w[0].1.id, r"\\.\DISPLAY1");
    }

    #[test]
    fn all_screens() {
        let list = [screen(r"\\.\DISPLAY2", -1920, false), screen(r"\\.\DISPLAY1", 0, true), screen(r"\\.\DISPLAY3", 1920, false)];
        let w = wanted(&list, Screens::All, "dock");
        let labels: Vec<&str> = w.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(labels, ["dock", "dock-at-DISPLAY2", "dock-at-DISPLAY3"]);
        assert_eq!(w[0].1.id, r"\\.\DISPLAY1");
        assert_eq!(w[1].1.rect.left, -1920);
    }

    #[test]
    fn primary_moved() {
        // Ana ekran DISPLAY2 oldu: `dock` oraya geçer, DISPLAY1 ikincil etiket alır.
        let list = [screen(r"\\.\DISPLAY1", 0, false), screen(r"\\.\DISPLAY2", 1920, true)];
        let w = wanted(&list, Screens::All, "dock");
        assert_eq!(w[0], ("dock".to_owned(), list[1].clone()));
        assert_eq!(w[1].0, "dock-at-DISPLAY1");
    }

    #[test]
    fn no_flag_and_odd_names() {
        // Ana ekran işaretli değilse ilk ekran; adı boş ekran sırasıyla adlanır.
        let list = [screen(r"\\.\DISPLAY1", 0, false), screen("", 1920, false)];
        let w = wanted(&list, Screens::All, "dock");
        assert_eq!(w[0].1.id, r"\\.\DISPLAY1");
        assert_eq!(w[1].0, "dock-at-1");
        assert!(wanted(&[], Screens::All, "dock").is_empty());
    }

    #[test]
    fn labels() {
        assert!(is_dock_label("dock", "dock"));
        assert!(is_dock_label("dock-at-DISPLAY2", "dock"));
        assert!(!is_dock_label("dock-flyout", "dock"));
        assert!(!is_dock_label("island", "dock"));
    }
}
