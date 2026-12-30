//! Menünün ekrandaki yeri. Fiziksel piksel; ekranlar eksi koordinatta ve farklı ölçekte olabilir.

/// Menünün en dış yarıçapı (src/ring/geometry.ts `EXTENT`), mantıksal piksel.
const EXTENT: f64 = 296.0;
/// Halkanın çevresinde gölge için pay.
const SHADOW: f64 = 44.0;
/// Halka ile ekran kenarı arasındaki en az boşluk.
const GAP: f64 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
    pub fn width(&self) -> i32 {
        self.right - self.left
    }
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// Pencere: hep ekranın içinde kalır, komşu ekrana taşmaz (orada ölçek farklı olabilir).
    pub window: Rect,
    /// Menünün merkezi, pencerenin sol üstüne göre, mantıksal piksel.
    pub cx: f64,
    pub cy: f64,
    /// Küçük ekranda küçültme, en çok 1.
    pub scale: f64,
}

/// `dpi`: ekranın ölçeği (1.5 = %150).
pub fn spot(monitor: Rect, dpi: f64, cursor: (i32, i32)) -> Spot {
    let short = f64::from(monitor.width().min(monitor.height())) / dpi;
    let scale = (short / (2.0 * (EXTENT + GAP))).min(1.0);
    let keep = (EXTENT + GAP) * scale * dpi;
    let size = (2.0 * (EXTENT + SHADOW) * scale * dpi).round() as i32;
    let axis = |lo: i32, hi: i32, at: i32| {
        let (from, to) = (f64::from(lo) + keep, f64::from(hi) - keep);
        let center = if from >= to { f64::from(lo + hi) / 2.0 } else { f64::from(at).clamp(from, to) };
        let size = size.min(hi - lo);
        let start = ((center - f64::from(size) / 2.0).round() as i32).clamp(lo, hi - size);
        (start, start + size, (center - f64::from(start)) / dpi)
    };
    let (left, right, cx) = axis(monitor.left, monitor.right, cursor.0);
    let (top, bottom, cy) = axis(monitor.top, monitor.bottom, cursor.1);
    Spot { window: Rect { left, top, right, bottom }, cx, cy, scale }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL_HD: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };

    /// Halka bütünüyle pencerenin, pencere de ekranın içinde.
    fn fits(m: Rect, dpi: f64, s: Spot) {
        assert!(s.window.left >= m.left && s.window.top >= m.top && s.window.right <= m.right && s.window.bottom <= m.bottom, "{s:?}");
        let r = EXTENT * s.scale;
        let (w, h) = (f64::from(s.window.width()) / dpi, f64::from(s.window.height()) / dpi);
        assert!(s.cx - r >= 0.0 && s.cy - r >= 0.0 && s.cx + r <= w && s.cy + r <= h, "{s:?}");
    }

    #[test]
    fn opens_at_the_cursor() {
        let s = spot(FULL_HD, 1.0, (900, 500));
        assert_eq!(s, Spot { window: Rect { left: 560, top: 160, right: 1240, bottom: 840 }, cx: 340.0, cy: 340.0, scale: 1.0 });
    }

    #[test]
    fn slides_in_from_every_edge_and_stays_whole() {
        let left_screen = Rect { left: -2560, top: -200, right: 0, bottom: 1240 };
        for (m, dpi) in [(FULL_HD, 1.0), (FULL_HD, 1.25), (left_screen, 1.5), (Rect { left: 0, top: 0, right: 3840, bottom: 2160 }, 2.0)] {
            for x in [m.left, m.left + 200, (m.left + m.right) / 2, m.right - 1] {
                for y in [m.top, m.top + 330, m.bottom - 1] {
                    let s = spot(m, dpi, (x, y));
                    assert_eq!(s.scale, 1.0);
                    fits(m, dpi, s);
                }
            }
        }
    }

    #[test]
    fn shrinks_on_a_short_screen() {
        // 1080 satır, %200: 540 mantıksal piksel.
        let s = spot(FULL_HD, 2.0, (10, 10));
        assert!((s.scale - 0.9).abs() < 1e-9);
        fits(FULL_HD, 2.0, s);
    }
}
