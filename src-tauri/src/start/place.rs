//! Başlat menüsünün yeri: saf hesap (Win32 çağrısı yok, testli). Ölçüler `design/baslat-menusu/baslat-menusu-2.html`.
//!
//! Menünün iki tabanı var: Windows'un çubuğu (ya da ekranın kenarı, Dock'un "Çubuk" görünümü) düz bir kenardır,
//! kart ona bitişir; yüzen Dock'ta (Kapsül, Üç ada) Alttan ada Dock'un üstünde yüzer, Bant ekranın altına kadar iner
//! ve Dock onun üstünde durur.

use serde::Serialize;

use crate::display::Monitor;
use crate::win::Rect;

/// Alttan ada (mantıksal piksel).
const ISLAND_W: f64 = 820.0;
const ISLAND_H: f64 = 548.0;
/// Bandın içeriği; yüzen Dock'ta altına Dock'un yeri ve `BAND_GAP` eklenir.
const BAND_H: f64 = 376.0;
const BAND_GAP: f64 = 6.0;
/// Alttan ada ile Dock arası.
const DOCK_GAP: f64 = 12.0;
/// Kartın üstünde saydam pay: açılış yayı yukarı taşınca ve gölge için.
const HEAD: f64 = 20.0;
/// Alttan adanın iki yanındaki saydam pay; dar ekranda kartın iki yanında kalan boşluk da bu.
const SIDE: f64 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Island,
    Band,
}

impl Look {
    pub fn parse(name: &str) -> Look {
        if name == "band" { Look::Band } else { Look::Island }
    }
}

/// O ekrandaki Dock penceresinin alt ve üst kenarı (fiziksel piksel).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DockSpace {
    pub top: i32,
    pub bottom: i32,
    /// Kapsül ya da Üç ada; `false`: Windows çubuğu gibi düz bant.
    pub floating: bool,
}

/// Arayüzün bilmesi gereken yerleşim (mantıksal piksel).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Frame {
    /// "island" ya da "band".
    pub look: &'static str,
    /// Kart hiçbir kenara değmiyor: dört köşesi de yuvarlak.
    pub floating: bool,
    /// Pencerenin kartın çevresinde kalan saydam payı.
    pub head: f64,
    pub side: f64,
    pub foot: f64,
    /// Kartın altında Dock'a ayrılan yer (yalnız Bant).
    pub dock: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// Pencere (saydam payla).
    pub window: Rect,
    /// Görünen kart; cam örneği buradan alınır, dışına tıklamak kapatır.
    pub card: Rect,
    pub frame: Frame,
}

pub fn spot(look: Look, monitor: &Monitor, work: Rect, dock: Option<DockSpace>) -> Spot {
    let px = |v: f64| (v * monitor.scale).round() as i32;
    let over = dock.filter(|d| d.floating);
    // Düz taban: çalışma alanının altı; yer ayırmayan düz Dock varsa onun üstü.
    let floor = dock.filter(|d| !d.floating).map_or(work.bottom, |d| work.bottom.min(d.top));
    let (bottom, height, foot, room) = match (look, over) {
        (Look::Island, Some(d)) => (d.top - px(DOCK_GAP), px(ISLAND_H), DOCK_GAP, 0),
        (Look::Island, None) => (floor, px(ISLAND_H), 0.0, 0),
        (Look::Band, Some(d)) => {
            let room = d.bottom - d.top + px(BAND_GAP);
            (d.bottom, px(BAND_H) + room, 0.0, room)
        }
        (Look::Band, None) => (floor, px(BAND_H), 0.0, 0),
    };
    let top = (bottom - height).max(work.top + px(HEAD));
    let (left, right, side) = match look {
        Look::Band => (work.left, work.right, 0.0),
        Look::Island => {
            let screen = monitor.rect.right - monitor.rect.left;
            let w = px(ISLAND_W).min(screen - 2 * px(SIDE));
            let left = monitor.rect.left + (screen - w) / 2;
            (left, left + w, SIDE)
        }
    };
    let card = Rect { left, top, right, bottom };
    let window = Rect { left: left - px(side), top: top - px(HEAD), right: right + px(side), bottom: bottom + px(foot) };
    let look = if look == Look::Band { "band" } else { "island" };
    let floating = look == "island" && over.is_some();
    Spot { window, card, frame: Frame { look, floating, head: HEAD, side, foot, dock: f64::from(room) / monitor.scale } }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TASKBAR: f64 = 48.0;

    fn monitor(left: i32, w: i32, h: i32, scale: f64) -> Monitor {
        Monitor { id: "m".into(), rect: Rect { left, top: 0, right: left + w, bottom: h }, scale, primary: true }
    }

    fn work(m: &Monitor, bar: f64) -> Rect {
        Rect { bottom: m.rect.bottom - (bar * m.scale).round() as i32, ..m.rect }
    }

    fn dock(m: &Monitor, height: f64, floating: bool) -> DockSpace {
        DockSpace { top: m.rect.bottom - (height * m.scale).round() as i32, bottom: m.rect.bottom, floating }
    }

    fn size(r: Rect) -> (i32, i32) {
        (r.right - r.left, r.bottom - r.top)
    }

    /// Yaygın ekranlar ve ölçekler.
    fn screens() -> Vec<Monitor> {
        let mut all = Vec::new();
        for (w, h) in [(1366, 768), (1920, 1080), (2560, 1440)] {
            for scale in [1.0, 1.25, 1.5] {
                all.push(monitor(0, w, h, scale));
                // Soldaki ikinci ekran (eksi koordinat).
                all.push(monitor(-w, w, h, scale));
            }
        }
        all
    }

    #[test]
    fn island_sits_on_the_taskbar() {
        let m = monitor(0, 1920, 1080, 1.0);
        let s = spot(Look::Island, &m, work(&m, TASKBAR), None);
        assert_eq!(s.card, Rect { left: 550, top: 484, right: 1370, bottom: 1032 });
        assert_eq!(s.window, Rect { left: 534, top: 464, right: 1386, bottom: 1032 });
        assert!(!s.frame.floating);
        let m = monitor(0, 2560, 1440, 1.5);
        let s = spot(Look::Island, &m, work(&m, TASKBAR), None);
        assert_eq!((size(s.card), s.card.bottom), ((1230, 822), 1368));
    }

    #[test]
    fn island_floats_over_a_floating_dock() {
        let m = monitor(0, 1920, 1080, 1.25);
        // Kapsül yer ayırmaz: çalışma alanı bütün ekran.
        let s = spot(Look::Island, &m, m.rect, Some(dock(&m, 88.0, true)));
        assert_eq!(s.card.bottom, 1080 - 110 - 15);
        assert_eq!(s.window.bottom, 1080 - 110, "pencere Dock'un üstüne binmez");
        assert!(s.frame.floating);
    }

    #[test]
    fn band_reaches_the_screen_edge_under_a_floating_dock() {
        let m = monitor(0, 1920, 1080, 1.0);
        let s = spot(Look::Band, &m, work(&m, TASKBAR), None);
        assert_eq!(s.card, Rect { left: 0, top: 656, right: 1920, bottom: 1032 });
        assert_eq!(s.frame.dock, 0.0);
        let s = spot(Look::Band, &m, m.rect, Some(dock(&m, 88.0, true)));
        assert_eq!(s.card, Rect { left: 0, top: 610, right: 1920, bottom: 1080 });
        assert_eq!(s.frame.dock, 94.0);
        let s = spot(Look::Band, &m, m.rect, Some(dock(&m, 60.0, true)));
        assert_eq!(s.card.top, 638, "küçük Dock'ta bant da kısalır");
    }

    #[test]
    fn flat_dock_is_a_taskbar() {
        let m = monitor(0, 1920, 1080, 1.0);
        for look in [Look::Island, Look::Band] {
            // Yer ayıran ve (önizlemede) ayırmayan düz Dock aynı yeri verir.
            let reserved = spot(look, &m, work(&m, 76.0), Some(dock(&m, 76.0, false)));
            assert_eq!(reserved, spot(look, &m, m.rect, Some(dock(&m, 76.0, false))));
            assert_eq!(reserved, spot(look, &m, work(&m, 76.0), None));
        }
    }

    #[test]
    fn stays_inside_every_screen() {
        for m in screens() {
            let docks = [None, Some(dock(&m, 48.0, false)), Some(dock(&m, 76.0, false)), Some(dock(&m, 60.0, true)), Some(dock(&m, 88.0, true))];
            for dock in docks {
                let area = if dock.is_some() { m.rect } else { work(&m, TASKBAR) };
                for look in [Look::Island, Look::Band] {
                    let s = spot(look, &m, area, dock);
                    let (win, card, all) = (s.window, s.card, m.rect);
                    let why = format!("{look:?} {m:?} {dock:?}");
                    assert!(win.left >= all.left && win.right <= all.right && win.top >= all.top && win.bottom <= all.bottom, "{why}");
                    assert!(card.top >= win.top && card.bottom <= win.bottom && card.left >= win.left && card.right <= win.right, "{why}");
                    // En dar ekranda bile (1366, %150: 910 × 512) içeriğe yer kalır.
                    let content = f64::from(size(card).1) / m.scale - s.frame.dock;
                    assert!(content >= 370.0, "{why} içerik {content}");
                }
            }
        }
    }

    #[test]
    fn narrow_screen_keeps_side_space() {
        let m = monitor(0, 800, 600, 1.0);
        let s = spot(Look::Island, &m, Rect { bottom: 500, ..m.rect }, None);
        assert_eq!(s.card, Rect { left: 16, top: 20, right: 784, bottom: 500 });
        assert_eq!((s.window.left, s.window.top, s.window.right), (0, 0, 800));
    }

    #[test]
    fn unknown_look_is_the_island() {
        assert_eq!((Look::parse("duvar"), Look::parse("band")), (Look::Island, Look::Band));
    }
}
