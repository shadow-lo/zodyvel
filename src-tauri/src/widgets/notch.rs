//! Widget çentiği: her ekranın seçilen kenarında (sağ ya da sol) hep görünen küçük çıkıntı. Üzerine gidince (ya da
//! tıklayınca) çekmece o kenardan açılır; yukarı/aşağı sürüklenince yüksekliği değişir ve hatırlanır.
//!
//! - İki biçim: "slim" yalnız ince, ada renginde çıkıntı; "shortcuts" en çok dört simge ve sayı (yapılacaklar, müzik, sayaç,
//!   su), üzerine gelinen tek widget açılır. Modülü kapalı olanın simgesi yoktur; hepsi kapalıysa ince biçim çizilir.
//! - Çentik ray açıyorsa (`Kind::rail`) biçim ayarı beklemede kalır: ortasında nokta olan kısa, siyah bir çıkıntı. AI
//!   geçişinde onay ya da cevap bekleyen varken nokta sarıdır. Açık ray çıkıntının üstünü örter ve ona toplanarak kapanır.
//! - WebView değildir: ekran başına bir küçük katmanlı Win32 penceresi. Saydam pikseller tıklamayı alttaki uygulamaya
//!   geçirir, yalnız çizilen şekil fareyi alır.
//! - Tek iş parçacığı, Windows mesajlarıyla çalışır (fare yoklaması yok). Yarım saniyede bir yalnız "bu ekranda tam
//!   ekran uygulama var mı" sorulur. Modül, çekmece ya da çentik kapalıyken iş parçacığı ve pencere yoktur.
//! - Ekran, görev çubuğu ya da Dock değişince yeniden yerleşir; Dock'un şeridine ve başka kenar çubuklarına girmez.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use crate::parts::Part;
use tauri::AppHandle;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC, CreateDIBSection,
    CreateFontW, DEFAULT_CHARSET, DIB_RGB_COLORS, DT_CENTER, DT_NOCLIP, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW,
    FW_SEMIBOLD, GdiFlush, HDC, HGDIOBJ, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, IDC_HAND, LoadCursorW, MA_NOACTIVATE, MSG, MWMO_INPUTAVAILABLE,
    MsgWaitForMultipleObjectsEx, PM_NOREMOVE, PM_REMOVE, PeekMessageW, PostThreadMessageW, QS_ALLINPUT, RegisterClassW, SW_HIDE, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, ShowWindow, ULW_ALPHA, UpdateLayeredWindow, WM_APP, WM_CAPTURECHANGED, WM_DISPLAYCHANGE,
    WM_DPICHANGED, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_SETTINGCHANGE, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{PCWSTR, w};

use super::kind::Kind;
use crate::display::Monitor;
use crate::settings::Settings;
use crate::win::{self, Hwnd, Rect};

/// Tam ekran denetimi (ve sayaç dakikası) aralığı.
const TICK: Duration = Duration::from_millis(500);
/// Ekran ve Dock yeri mesaj gelmese de bu kadar tikte bir yeniden okunur (5 sn).
const RESCAN: u32 = 10;
/// Çentiğin üstünde bu kadar durunca açılır (geçip giden fare açmaz).
const HOVER: Duration = Duration::from_millis(140);
const SLIDE_MS: u64 = 200;
/// Bu kadar oynamadan sürükleme sayılmaz (mantıksal px).
const SLOP: f64 = 5.0;

// Ölçüler (mantıksal px, design/secilen-dock-widget-ada.html).
const SLIM: Body = Body { w: 12.0, radius: 6.0, shoulder: 7.0 };
const SLIM_H: f64 = 124.0;
/// Kısayollar gövdesinin genişliği; çekmece bunun yanında açılır.
pub const BAR_W: f64 = 42.0;
const BAR_PAD: f64 = 5.0;
const CELL_H: f64 = 41.5;
/// Gövdenin kenara bağlandığı içbükey omuz.
const SHOULDER: f64 = 12.0;
const BAR: Body = Body { w: BAR_W, radius: 13.0, shoulder: SHOULDER };
/// Rayın kapalı hâli ve omuzlarıyla boyu. Sayfa rayı bu şekilden büyütür, kapatırken tam buna toplar: ölçüler ve nokta
/// iki yerde aynı olmalı.
const NUB: Body = Body { w: 14.0, radius: 7.0, shoulder: 8.0 };
const NUB_H: f64 = 60.0;
/// Noktanın ortasının kenardan uzaklığı ve yarıçapı.
const DOT_AT: f64 = 7.0;
const DOT_R: f64 = 3.0;
/// Çentik ile kullanılabilir alanın üst/alt sınırı arası.
const MARGIN: f64 = 16.0;

// ── Yer ve karar (saf, testli) ──

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    Todos,
    Music,
    Timer,
    Water,
}

impl Cell {
    pub fn id(self) -> &'static str {
        match self {
            Cell::Todos => "todos",
            Cell::Music => "music",
            Cell::Timer => "timer",
            Cell::Water => "water",
        }
    }
}

/// Çentiğin ayarlardan gelen hâli.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// Üzerine gelince ne açılır.
    pub kind: Kind,
    pub side: Side,
    /// Kısayollar biçimindeki simgeler; boşsa ince biçim.
    pub cells: Vec<Cell>,
    /// Ortasının ekrandaki yüksekliği (yüzde).
    pub y: f64,
    /// Yalnız masaüstü görünürken.
    desktop_only: bool,
    animate: bool,
    palette: Palette,
}

impl Config {
    pub fn read(s: &Settings) -> Config {
        let f = &s.features;
        let kind = Kind::of(s);
        let shortcuts = f.notch_style == "shortcuts" && !kind.rail();
        let cells = [(Cell::Todos, Part::Todos), (Cell::Music, Part::Music), (Cell::Timer, Part::Meters), (Cell::Water, Part::Water)];
        Config {
            kind,
            side: if f.notch_side == "left" { Side::Left } else { Side::Right },
            cells: if shortcuts { cells.into_iter().filter(|(_, part)| s.widget_on(*part)).map(|(c, _)| c).collect() } else { Vec::new() },
            y: f.notch_y,
            desktop_only: f.drawer_scope == "desktop",
            animate: s.island.motion != "off",
            // Piksel temasının ada rengi kendinden ve siyah (src/lib/pixel.ts).
            palette: Palette::of(if s.appearance.layout == "pixel" { "siyah" } else { &s.appearance.surface }),
        }
    }

    /// Pencerenin boyu (mantıksal px).
    pub fn size(&self) -> (f64, f64) {
        match self.cells.len() {
            0 if self.kind.rail() => (NUB.w, NUB_H),
            0 => (SLIM.w, SLIM_H),
            n => (BAR_W, 2.0 * (BAR_PAD + SHOULDER) + CELL_H * n as f64),
        }
    }

    /// Çekmecenin kenardan uzaklığı: Kısayollar açık kalır, çekmece yanında durur.
    pub fn offset(&self) -> f64 {
        if self.cells.is_empty() { 0.0 } else { BAR_W }
    }

    /// Çentiğin ekrandaki yeri; `area`: görev çubuğu ve Dock dışındaki alan.
    pub fn place(&self, m: &Monitor, area: Rect) -> Rect {
        let (w, h) = self.size();
        let (w, h) = ((w * m.scale).round() as i32, (h * m.scale).round() as i32);
        let center = f64::from(m.rect.top) + f64::from(m.rect.bottom - m.rect.top) * self.y / 100.0;
        let margin = (MARGIN * m.scale).round() as i32;
        let (lo, hi) = (area.top + margin, area.bottom - margin - h);
        let top = ((center - f64::from(h) / 2.0).round() as i32).min(hi).max(lo);
        let left = if self.side == Side::Right { area.right - w } else { area.left };
        Rect { left, top, right: left + w, bottom: top + h }
    }
}

/// Çentik ve çekmecenin kullanabileceği alan: Windows'un çalışma alanı, Dock varsa onun şeridinin üstü (Dock
/// çekilmişken de: çağrılınca altında kalmasın).
pub fn area(m: &Monitor) -> Rect {
    let work = win::work_area(m.rect).unwrap_or(m.rect);
    Rect { bottom: work.bottom.min(crate::dock::top_on(m.rect).unwrap_or(m.rect.bottom)), ..work }
}

/// Sürüklenen çentiğin yüksekliği, ekranın yüzdesi olarak.
fn percent(m: &Monitor, center: f64) -> f64 {
    let y = (center - f64::from(m.rect.top)) / f64::from((m.rect.bottom - m.rect.top).max(1)) * 100.0;
    (y.clamp(0.0, 100.0) * 10.0).round() / 10.0
}

/// Çentiğin içindeki yükseklikte (mantıksal px) hangi simge var; ince biçimde yok.
fn cell_at(y: f64, count: usize) -> Option<usize> {
    let i = ((y - SHOULDER - BAR_PAD) / CELL_H).floor().max(0.0) as usize;
    (count > 0).then(|| i.min(count - 1))
}

/// Çentiğin üstündeki farenin izlenmesi. Hedef: (ekran, simge).
type Target = (usize, Option<usize>);

#[derive(Default, Debug)]
struct Hover {
    over: Option<(Target, Instant)>,
    /// Zaten açılan hedef: fare ayrılana ya da başka simgeye geçene kadar yeniden açılmaz.
    spent: Option<Target>,
}

impl Hover {
    fn enter(&mut self, at: Target, now: Instant) {
        if self.over.is_none_or(|(t, _)| t != at) {
            self.over = Some((at, now));
            if self.spent != Some(at) {
                self.spent = None;
            }
        }
    }
    fn spend(&mut self) {
        self.spent = self.over.map(|(t, _)| t);
    }
    /// Açılmasına kalan süre; beklenen bir şey yoksa None.
    fn left(&self, now: Instant) -> Option<Duration> {
        let (at, since) = self.over?;
        (self.spent != Some(at)).then(|| HOVER.saturating_sub(now - since))
    }
}

/// Kısayollar'daki sayıların kaynağı.
#[derive(Clone, Debug, Default, PartialEq)]
struct Facts {
    todos: usize,
    playing: bool,
    /// Öndeki Zodymetre: (bitiş anı, duruyorsa kalan ms).
    meter: Option<(Option<u64>, u64)>,
    glasses: u32,
}

fn label(cell: Cell, facts: &Facts, now: u64) -> String {
    match cell {
        Cell::Todos => facts.todos.to_string(),
        Cell::Music => if facts.playing { "çalar" } else { "dur" }.into(),
        Cell::Timer => facts.meter.map_or(0, |(end, left)| end.map_or(left, |e| e.saturating_sub(now)).div_ceil(60_000)).to_string(),
        Cell::Water => facts.glasses.to_string(),
    }
}

// ── Çizim (saf, testli) ──

type Rgb = [f64; 3];

/// Temanın renkleri; değerler src/lib/theme.ts ve src/styles/base.css ile aynı (test denetler).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Palette {
    island: Rgb,
}
const TEXT: Rgb = [232.0, 232.0, 236.0];
const TEXT_2: Rgb = [177.0, 182.0, 196.0];
const WHITE: Rgb = [255.0; 3];
/// `--amber`
const AMBER: Rgb = [255.0, 200.0, 87.0];
/// `--surface-3`: beyazın bu kadarı.
const HOVER_FILL: f64 = 0.115;

impl Palette {
    fn of(surface: &str) -> Palette {
        Palette {
            island: match surface {
                "grafit" => [23.0, 25.0, 31.0],
                "lacivert" => [10.0, 16.0, 32.0],
                _ => [0.0; 3],
            },
        }
    }
}

/// Çıkıntıdaki nokta: beyaz, yalnız AI geçişinde `waiting` iken sarı. Widget çentiğinde nokta yok.
fn dot(kind: Kind, waiting: bool) -> Option<Rgb> {
    kind.rail().then_some(if kind == Kind::Ai && waiting { AMBER } else { WHITE })
}

fn cubic(p: [(f64, f64); 4], out: &mut Vec<(f64, f64)>) {
    const STEPS: usize = 12;
    for i in 0..=STEPS {
        let t = i as f64 / STEPS as f64;
        let u = 1.0 - t;
        let k = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
        out.push((0..4).fold((0.0, 0.0), |a, n| (a.0 + k[n] * p[n].0, a.1 + k[n] * p[n].1)));
    }
}

/// Yay: `from`..`to` tam turun kesri (0 sağ, 0,25 alt).
fn arc(cx: f64, cy: f64, r: f64, from: f64, to: f64, out: &mut Vec<(f64, f64)>) {
    for i in 0..=24 {
        let a = std::f64::consts::TAU * (from + (to - from) * f64::from(i) / 24.0);
        out.push((cx + r * a.cos(), cy + r * a.sin()));
    }
}

/// Simgenin çizgileri, 24×24 kutuda.
fn icon(cell: Cell) -> Vec<Vec<(f64, f64)>> {
    let circle = |x, y, r| {
        let mut line = Vec::new();
        arc(x, y, r, 0.0, 1.0, &mut line);
        line
    };
    match cell {
        Cell::Todos => vec![
            vec![(4.0, 7.0), (5.5, 8.5), (8.0, 6.0)],
            vec![(4.0, 15.0), (5.5, 16.5), (8.0, 14.0)],
            vec![(11.0, 7.5), (20.0, 7.5)],
            vec![(11.0, 15.5), (20.0, 15.5)],
        ],
        Cell::Music => vec![vec![(10.0, 17.0), (10.0, 6.0), (19.0, 4.0), (19.0, 15.0)], circle(7.5, 17.0, 2.5), circle(16.5, 15.0, 2.5)],
        Cell::Timer => vec![circle(12.0, 12.0, 8.0), vec![(12.0, 8.0), (12.0, 12.5), (15.0, 14.5)]],
        Cell::Water => {
            let mut line = Vec::new();
            cubic([(12.0, 3.5), (16.0, 8.5), (18.0, 11.0), (18.0, 14.0)], &mut line);
            arc(12.0, 14.0, 6.0, 0.0, 0.5, &mut line);
            cubic([(6.0, 14.0), (6.0, 11.0), (8.0, 8.5), (12.0, 3.5)], &mut line);
            vec![line]
        }
    }
}

fn segment_distance(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx * dx + dy * dy;
    let t = if len == 0.0 { 0.0 } else { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len).clamp(0.0, 1.0) };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

/// Ekran kenarından çıkan yuvarlak köşeli gövde.
#[derive(Clone, Copy)]
struct Body {
    w: f64,
    radius: f64,
    shoulder: f64,
}

impl Body {
    /// `y` yüksekliğindeki eni (`h`: omuzlarla birlikte boy).
    fn reach(&self, y: f64, h: f64) -> f64 {
        let Body { w, radius, shoulder } = *self;
        let y = y.min(h - y).max(0.0);
        if y < shoulder {
            // Omuz: içbükey çeyrek daire, kenara teğet.
            shoulder - (shoulder * shoulder - y * y).max(0.0).sqrt()
        } else if y < shoulder + radius {
            let d = shoulder + radius - y;
            w - radius + (radius * radius - d * d).max(0.0).sqrt()
        } else {
            w
        }
    }
}

/// Saydam zemine sırayla katman koyan tuval (ön çarpımsız renk + saydamlık yerine doğrudan ön çarpımlı).
struct Canvas {
    w: i32,
    h: i32,
    px: Vec<[f64; 4]>,
}

impl Canvas {
    fn over(&mut self, x: i32, y: i32, color: Rgb, a: f64) {
        if a <= 0.0 || x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let p = &mut self.px[(y * self.w + x) as usize];
        for n in 0..3 {
            p[n] = color[n] * a + p[n] * (1.0 - a);
        }
        p[3] = a + p[3] * (1.0 - a);
    }
    /// Ön çarpımlı BGRA.
    fn pixels(&self) -> Vec<u32> {
        self.px
            .iter()
            .map(|p| {
                let a = (p[3] * 255.0).round() as u32;
                let c = |v: f64| (v.round() as u32).min(a);
                a << 24 | c(p[0]) << 16 | c(p[1]) << 8 | c(p[2])
            })
            .collect()
    }
}

/// Bir simgenin yazısı: kapsama maskesi (0..1) ve boyu.
struct Mask {
    w: i32,
    h: i32,
    px: Vec<f64>,
}

/// Çentiğin tam (kaymamış) görüntüsü. `texts` simgelerle aynı sırada; `active`: üzerinde durulan ya da açık olan.
fn render(config: &Config, scale: f64, texts: &[Mask], active: Option<usize>, dot: Option<Rgb>) -> (i32, i32, Vec<u32>) {
    let (lw, lh) = config.size();
    let (w, h) = ((lw * scale).round() as i32, (lh * scale).round() as i32);
    let (fw, fh) = (f64::from(w), f64::from(h));
    let (slim, nub) = (config.cells.is_empty(), config.kind.rail());
    let mut c = Canvas { w, h, px: vec![[0.0; 4]; (w * h) as usize] };
    // Ray her temada siyahtır; çekmece ada rengindedir, ince çıkıntı ona karışsın.
    let color = if nub { [0.0; 3] } else { config.palette.island };
    // Pikselin ekran kenarından uzaklığı (fiziksel px).
    let from_edge = |x: f64| if config.side == Side::Right { fw - x } else { x };
    const SUB: i32 = 4;
    for y in 0..h {
        for x in 0..w {
            let mut hits = 0;
            for s in 0..SUB * SUB {
                let at = |v: i32, sub: i32| f64::from(v) + (f64::from(sub) + 0.5) / f64::from(SUB);
                let (px, py) = (from_edge(at(x, s % SUB)), at(y, s / SUB));
                hits += i32::from(if slim {
                    // Kapanan ray ya da çekmece (sayfa) son karede bununla üst üste gelir: boy tam piksele esnetilmez.
                    px / scale <= if nub { NUB } else { SLIM }.reach((py - fh / 2.0) / scale + lh / 2.0, lh)
                } else {
                    let py = py / fh * lh;
                    px / fw * lw <= BAR.reach(py, lh)
                });
            }
            c.over(x, y, color, f64::from(hits) / f64::from(SUB * SUB));
        }
    }
    if let Some(ink) = dot {
        for y in 0..h {
            for x in 0..w {
                let d = (from_edge(f64::from(x) + 0.5) - DOT_AT * scale).hypot(f64::from(y) + 0.5 - fh / 2.0);
                c.over(x, y, ink, (0.5 + DOT_R * scale - d).clamp(0.0, 1.0));
            }
        }
    }
    for (i, cell) in config.cells.iter().enumerate() {
        let on = active == Some(i);
        let (cx, cy) = (lw / 2.0, SHOULDER + BAR_PAD + CELL_H * (i as f64 + 0.5));
        let ink = if on { TEXT } else { TEXT_2 };
        let lines = icon(*cell);
        // Simge 15 px; yazı altında.
        const ICON: f64 = 15.0;
        let k = 24.0 / ICON;
        let (y0, y1) = ((((cy - 20.0) * scale) as i32).max(0), ((cy + 20.5) * scale) as i32);
        for y in y0..=y1 {
            for x in 0..w {
                let (px, py) = ((f64::from(x) + 0.5) / scale - cx, (f64::from(y) + 0.5) / scale - cy);
                if on {
                    // 34×39, köşe 10.
                    let (dx, dy) = (px.abs() - 17.0 + 10.0, py.abs() - 19.5 + 10.0);
                    let d = dx.max(dy).min(0.0) + dx.max(0.0).hypot(dy.max(0.0)) - 10.0;
                    c.over(x, y, [255.0; 3], (0.5 - d * scale).clamp(0.0, 1.0) * HOVER_FILL);
                }
                let p = (px * k + 12.0, (py + 8.0) * k + 12.0);
                if (0.0..=24.0).contains(&p.0) && (0.0..=24.0).contains(&p.1) {
                    let d = lines.iter().flat_map(|l| l.windows(2)).map(|s| segment_distance(p, s[0], s[1])).fold(f64::MAX, f64::min);
                    c.over(x, y, ink, (0.5 - (d - 0.9) / k * scale).clamp(0.0, 1.0));
                }
            }
        }
        if let Some(text) = texts.get(i) {
            let (left, top) = ((w - text.w) / 2, ((cy + 9.0) * scale).round() as i32 - text.h / 2);
            for y in 0..text.h {
                for x in 0..text.w {
                    c.over(left + x, top + y, ink, text.px[(y * text.w + x) as usize]);
                }
            }
        }
    }
    (w, h, c.pixels())
}

/// Görüntüyü kenara doğru kaydırır; taşan kısım çizilmez (yandaki ekrana geçmez). `reveal` 0..1.
fn shifted(px: &[u32], w: i32, side: Side, reveal: f64) -> Vec<u32> {
    let off = (f64::from(w) * (1.0 - reveal.clamp(0.0, 1.0))).round() as i32 * if side == Side::Right { 1 } else { -1 };
    (0..px.len() as i32)
        .map(|i| {
            let from = i % w - off;
            if (0..w).contains(&from) { px[(i / w * w + from) as usize] } else { 0 }
        })
        .collect()
}

/// Yavaşlayarak oturan eğri.
fn ease(t: f64) -> f64 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

// ── GDI ──

/// `w`×`h` 32 bit tuval açar, `draw`'a verir (piksel dizisi yukarıdan aşağı). Nesneler burada açılıp kapanır.
fn with_bitmap<T>(w: i32, h: i32, draw: impl FnOnce(HDC, &mut [u32]) -> T) -> Option<T> {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: bit alanı w*h pikseldir ve bitmap silinene kadar geçerlidir.
    unsafe {
        let dc = CreateCompatibleDC(None);
        let mut bits = std::ptr::null_mut();
        let out = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).ok().and_then(|bitmap| {
            let out = (!bits.is_null()).then(|| {
                let old = SelectObject(dc, HGDIOBJ(bitmap.0));
                let out = draw(dc, std::slice::from_raw_parts_mut(bits.cast::<u32>(), (w * h) as usize));
                SelectObject(dc, old);
                out
            });
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
            out
        });
        let _ = DeleteDC(dc);
        out
    }
}

/// Yazıyı beyaz üstü siyah çizip kapsama maskesi çıkarır (10,5 px, yarı kalın).
fn text_mask(text: &str, scale: f64) -> Mask {
    let (w, h) = ((40.0 * scale).round() as i32, (15.0 * scale).round() as i32);
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    let px = with_bitmap(w, h, |dc, px| unsafe {
        let font = CreateFontW(
            -(10.5 * scale).round() as i32,
            0,
            0,
            0,
            FW_SEMIBOLD.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            Default::default(),
            Default::default(),
            ANTIALIASED_QUALITY,
            0,
            w!("Segoe UI"),
        );
        let old = SelectObject(dc, HGDIOBJ(font.0));
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLORREF(0x00FF_FFFF));
        let mut r = RECT { left: 0, top: 0, right: w, bottom: h };
        DrawTextW(dc, &mut wide, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOCLIP | DT_NOPREFIX);
        let _ = GdiFlush();
        SelectObject(dc, old);
        let _ = DeleteObject(HGDIOBJ(font.0));
        px.iter().map(|p| f64::from(p >> 8 & 0xFF) / 255.0).collect()
    });
    Mask { w, h, px: px.unwrap_or_else(|| vec![0.0; (w * h) as usize]) }
}

// ── Pencere ──

/// İş parçacığına gönderilen haber; `wparam` aşağıdaki bitlerden biri.
const POKE: u32 = WM_APP + 0x31;
/// Ayar değişti.
pub const CONFIG: usize = 1;
/// Kısayollar'daki sayılar değişmiş olabilir.
pub const DATA: usize = 2;
/// Çekmece açıldı, kapandı ya da düzenleme başladı: sıra ve vurgu tazelenir.
pub const LOOK: usize = 4;
const SCREENS: usize = 8;
/// Windows fareyi bizden aldı.
const LOST: usize = 16;
/// Noktanın rengi değişti.
const DOT: usize = 32;
/// Ray, imleç çıkıntının üstündeyken kapandı.
pub const STAY: usize = 64;

/// Çalışan çentiğin iş parçacığı (yoksa 0).
static THREAD: AtomicU32 = AtomicU32::new(0);
/// Fare çentiğin üstünde ya da çentik tutuluyor: çekmece kapanmaz.
static OVER: AtomicBool = AtomicBool::new(false);
/// Kısayollar biçimi çizili: sayı haberleri yalnız o zaman gönderilir.
static WANTS_DATA: AtomicBool = AtomicBool::new(false);
/// Onay ya da cevap bekleyen oturum var.
static WAITING: AtomicBool = AtomicBool::new(false);

pub fn poke(what: usize) {
    let id = THREAD.load(Ordering::Acquire);
    if id != 0 && (what != DATA || WANTS_DATA.load(Ordering::Acquire)) {
        // Kuyruk yoksa iş parçacığı zaten bitmiştir.
        let _ = unsafe { PostThreadMessageW(id, POKE, WPARAM(what), LPARAM(0)) };
    }
}

pub fn over() -> bool {
    OVER.load(Ordering::Acquire)
}

pub fn waiting(on: bool) {
    if WAITING.swap(on, Ordering::AcqRel) != on {
        poke(DOT);
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        // Çalışma alanı da `WM_SETTINGCHANGE` ile değişir (Dock ya da görev çubuğu yer tutunca).
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE => poke(SCREENS),
        WM_CAPTURECHANGED => poke(LOST),
        // Yeri ve boyu biz veririz; Windows'un önerdiği boy uygulanmaz.
        WM_DPICHANGED => {
            poke(SCREENS);
            return LRESULT(0);
        }
        _ => {}
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Bir ekranın çentiği; düşünce penceresi yok edilir. Kuran iş parçacığında kullanılır.
struct Strip {
    hwnd: HWND,
    monitor: Monitor,
    area: Rect,
    rect: Rect,
    shown: bool,
    /// Son çizilen görüntü.
    art: Vec<u32>,
}

impl Strip {
    fn new(monitor: Monitor) -> Option<Strip> {
        const CLASS: PCWSTR = w!("ZodyvelWidgetNotch");
        // SAFETY: sınıf ve pencere bu iş parçacığında kurulur; ikinci sınıf kaydı zararsızca başarısız olur.
        let hwnd = unsafe {
            let instance = GetModuleHandleW(None).ok()?.into();
            let class = WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: instance,
                hCursor: LoadCursorW(None, IDC_HAND).unwrap_or_default(),
                lpszClassName: CLASS,
                ..Default::default()
            };
            RegisterClassW(&class);
            let style = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
            CreateWindowExW(style, CLASS, w!(""), WS_POPUP, monitor.rect.left, monitor.rect.top, 1, 1, None, None, Some(instance), None).ok()?
        };
        Some(Strip { hwnd, area: monitor.rect, rect: monitor.rect, monitor, shown: false, art: Vec::new() })
    }

    /// Yeniden çizer; görünüyorsa hemen yansır.
    fn draw(&mut self, config: &Config, labels: &[String], active: Option<usize>, dot: Option<Rgb>) {
        let texts: Vec<Mask> = labels.iter().map(|t| text_mask(t, self.monitor.scale)).collect();
        self.art = render(config, self.monitor.scale, &texts, active, dot).2;
        if self.shown {
            self.paint(config.side, 1.0);
        }
    }

    fn paint(&self, side: Side, reveal: f64) {
        let (w, h) = (self.rect.right - self.rect.left, self.rect.bottom - self.rect.top);
        if self.art.len() != (w * h) as usize {
            return;
        }
        let px = shifted(&self.art, w, side, reveal);
        with_bitmap(w, h, |dc, bits| {
            bits.copy_from_slice(&px);
            let at = POINT { x: self.rect.left, y: self.rect.top };
            let size = SIZE { cx: w, cy: h };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
            let zero = POINT::default();
            let _ = unsafe { UpdateLayeredWindow(self.hwnd, None, Some(&at), Some(&size), Some(dc), Some(&zero), COLORREF(0), Some(&blend), ULW_ALPHA) };
        });
    }

    /// Kenardan kayarak çıkar ya da girer; hareket kapalıysa hemen.
    fn show(&mut self, on: bool, config: &Config) {
        if self.shown == on {
            return;
        }
        self.shown = on;
        if on {
            self.paint(config.side, 0.0);
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
            self.raise();
        }
        let start = Instant::now();
        while config.animate && start.elapsed().as_millis() < u128::from(SLIDE_MS) {
            let t = ease(start.elapsed().as_millis() as f64 / SLIDE_MS as f64);
            self.paint(config.side, if on { t } else { 1.0 - t });
            std::thread::sleep(Duration::from_millis(16));
        }
        if on {
            self.paint(config.side, 1.0);
        } else {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }

    fn move_to(&mut self, rect: Rect) {
        self.rect = rect;
        unsafe {
            let _ = SetWindowPos(self.hwnd, None, rect.left, rect.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }

    /// En öne alır; bu ekranda ray açıkken almaz (sayfa çıkıntının üstünü örter, fareyi de o alır).
    fn raise(&self) {
        if !super::rail_on(&self.monitor.id) {
            win::raise_topmost(Hwnd::new(self.hwnd));
        }
    }
}

impl Drop for Strip {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

struct Press {
    strip: usize,
    /// Basıldığı andaki imleç ve çentik ortası (fiziksel px).
    from: i32,
    center: f64,
    cell: Option<usize>,
    moved: bool,
}

struct Notch<'a> {
    app: &'a AppHandle,
    config: Config,
    strips: Vec<Strip>,
    hover: Hover,
    press: Option<Press>,
    facts: Facts,
    /// Son çizilen yazılar, vurgu ve nokta.
    drawn: (Vec<String>, Vec<Option<usize>>, Option<Rgb>),
}

impl Notch<'_> {
    fn labels(&self) -> Vec<String> {
        let now = crate::agents::now_ms();
        self.config.cells.iter().map(|c| label(*c, &self.facts, now)).collect()
    }

    fn read_facts(&mut self) {
        let want = !self.config.cells.is_empty();
        WANTS_DATA.store(want, Ordering::Release);
        if want {
            let (todos, meter) = crate::today::glance(self.app);
            let glasses = if self.config.cells.contains(&Cell::Water) { crate::water::today(self.app) } else { 0 };
            self.facts = Facts { todos, meter, playing: crate::media::playing(self.app), glasses };
        }
    }

    /// Ekranların çentikleri: eksik olan kurulur, giden yok edilir, yeri değişen taşınır.
    fn place(&mut self) {
        let monitors = win::monitors();
        let same = monitors.len() == self.strips.len() && monitors.iter().zip(&self.strips).all(|(m, s)| *m == s.monitor);
        if !same {
            self.forget_mouse();
            self.press = None;
            self.strips = monitors.into_iter().filter_map(Strip::new).collect();
            self.drawn = Default::default();
        }
        // Açık ray çıkıntıya toplanarak kapanır: çıkıntı gittiyse ya da yer değiştirdiyse eski yerinde kalmasın.
        let mut astray = !same && super::open_view().is_some_and(|(_, kind)| kind.rail());
        for s in &mut self.strips {
            s.area = area(&s.monitor);
            let rect = self.config.place(&s.monitor, s.area);
            if rect != s.rect {
                s.move_to(rect);
                astray |= super::rail_on(&s.monitor.id);
            }
        }
        if astray {
            super::hide_open(self.app);
        }
    }

    /// Yazı, vurgu ya da nokta değiştiyse yeniden çizer.
    fn draw(&mut self) {
        let labels = self.labels();
        let open = super::open_cell();
        let find = |id: &str| self.config.cells.iter().position(|c| c.id() == id);
        let active: Vec<Option<usize>> = (0..self.strips.len())
            .map(|i| {
                let hovered = self.hover.over.and_then(|((strip, cell), _)| cell.filter(|_| strip == i));
                hovered.or_else(|| open.as_ref().filter(|(m, _)| *m == self.strips[i].monitor.id).and_then(|(_, id)| find(id)))
            })
            .collect();
        let next = (labels, active, dot(self.config.kind, WAITING.load(Ordering::Acquire)));
        if self.drawn == next && self.strips.iter().all(|s| !s.art.is_empty()) {
            return;
        }
        for (s, a) in self.strips.iter_mut().zip(&next.1) {
            s.draw(&self.config, &next.0, *a, next.2);
        }
        self.drawn = next;
    }

    /// Tam ekranda ve masaüstü düzenlenirken gizli; "yalnız masaüstünde" seçiliyse o ekranda açık bir uygulama
    /// penceresi varken de (pencere nerede durursa dursun).
    fn visibility(&mut self) {
        if self.press.is_some() {
            return;
        }
        let (mut lost, mut rail) = (false, false);
        for (i, s) in self.strips.iter_mut().enumerate() {
            let blocked = super::EDIT.load(Ordering::Acquire)
                || win::covered(s.monitor.rect)
                || (self.config.desktop_only
                    && !super::OPEN.load(Ordering::Acquire)
                    && !super::notch_dragged()
                    && super::layer::app_on(s.monitor.rect));
            lost |= blocked && s.shown && self.hover.over.is_some_and(|((strip, _), _)| strip == i);
            // İğneli kart tam ekran uygulamanın üstünde kalmasın.
            rail |= blocked && s.shown && super::rail_on(&s.monitor.id);
            s.show(!blocked, &self.config);
        }
        if lost {
            self.forget_mouse();
        }
        if rail {
            super::drawer_close(self.app);
        }
    }

    fn target(&self, hwnd: HWND, y: i32) -> Option<Target> {
        let i = self.strips.iter().position(|s| s.hwnd == hwnd)?;
        let s = &self.strips[i];
        Some((i, cell_at(f64::from(y - s.rect.top) / s.monitor.scale, self.config.cells.len())))
    }

    /// `pressed`: basıldı; üstünde durunca açılanda yanlış.
    fn open(&mut self, (strip, cell): Target, pressed: bool) {
        self.hover.spend();
        // Çekmece düzenlenirken çentik onu değiştirmez.
        if super::DRAWER_EDIT.load(Ordering::Acquire) || (!pressed && super::keeps(self.config.kind)) {
            return;
        }
        if let Some(s) = self.strips.get(strip) {
            super::drawer_open(self.app, &s.monitor, self.config.kind, cell.and_then(|c| self.config.cells.get(c)).map(|c| c.id()));
            s.raise();
        }
    }

    /// Ray, imleç çıkıntının üstündeyken kapandı (Esc): fare ayrılıp dönene kadar yeniden açılmaz.
    fn stay(&mut self) {
        let Some((x, y)) = win::cursor() else { return };
        let Some(i) = self.strips.iter().position(|s| s.shown && s.rect.contains(x, y)) else { return };
        self.hover.enter((i, None), Instant::now());
        self.hover.spend();
        OVER.store(true, Ordering::Release);
        Self::track(self.strips[i].hwnd);
    }

    fn mouse(&mut self, msg: &MSG) {
        let Some((x, y)) = win::cursor() else { return };
        match msg.message {
            WM_MOUSEMOVE => {
                if let Some(p) = &mut self.press {
                    let Some(s) = self.strips.get(p.strip) else { return };
                    let dy = y - p.from;
                    if !p.moved && f64::from(dy.abs()) < SLOP * s.monitor.scale {
                        return;
                    }
                    if !p.moved {
                        p.moved = true;
                        super::hide_open(self.app);
                    }
                    self.config.y = percent(&s.monitor, p.center + f64::from(dy));
                    // Bütün ekranlarda aynı yükseklik.
                    for s in &mut self.strips {
                        let rect = self.config.place(&s.monitor, s.area);
                        s.move_to(rect);
                    }
                    return;
                }
                let Some(at) = self.target(msg.hwnd, y) else { return };
                if self.hover.over.is_none() {
                    Self::track(msg.hwnd);
                }
                self.hover.enter(at, Instant::now());
                OVER.store(true, Ordering::Release);
                self.draw();
            }
            WM_MOUSELEAVE if self.press.is_none() => {
                self.forget_mouse();
                self.draw();
            }
            WM_LBUTTONDOWN if !super::DRAWER_EDIT.load(Ordering::Acquire) => {
                let Some((strip, cell)) = self.target(msg.hwnd, y) else { return };
                let rect = self.strips[strip].rect;
                self.press = Some(Press { strip, from: y, center: f64::from(rect.top + rect.bottom) / 2.0, cell, moved: false });
                unsafe { SetCapture(msg.hwnd) };
            }
            WM_LBUTTONUP => {
                let Some(p) = self.press.take() else { return };
                let over = self.strips.get(p.strip).is_some_and(|s| s.rect.contains(x, y));
                self.release(&p, over);
                if !p.moved && over {
                    self.open((p.strip, p.cell), true);
                }
                let _ = unsafe { ReleaseCapture() };
            }
            _ => {}
        }
    }

    /// Fare ayrılınca haber iste.
    fn track(hwnd: HWND) {
        let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
        let _ = unsafe { TrackMouseEvent(&mut track) };
    }

    fn forget_mouse(&mut self) {
        self.hover = Hover::default();
        OVER.store(false, Ordering::Release);
    }

    /// Tutma bitti: yeni yükseklik kaydedilir; çentik fare ayrılana kadar kendiliğinden açılmaz.
    fn release(&mut self, p: &Press, over: bool) {
        if over {
            self.hover.spend();
            // Tutarken gelen "ayrıldı" haberi sayılmadı; izleme yeniden kurulur.
            if let Some(s) = self.strips.get(p.strip) {
                Self::track(s.hwnd);
            }
        } else {
            self.forget_mouse();
        }
        if p.moved
            && let Some(s) = self.strips.get(p.strip)
        {
            // Dock'a ya da ekran sonuna dayandıysa görünen yer kaydedilir.
            let y = percent(&s.monitor, f64::from(s.rect.top + s.rect.bottom) / 2.0);
            self.config.y = y;
            super::save_notch_y(self.app, y);
        }
    }
}

/// İş parçacığının gövdesi: `alive` false olup haber gelene kadar döner.
pub fn run(app: &AppHandle, alive: impl Fn() -> bool) {
    let id = unsafe {
        // İleti kuyruğu, kimlik duyurulmadan önce kurulur.
        let _ = PeekMessageW(&mut MSG::default(), None, 0, 0, PM_NOREMOVE);
        GetCurrentThreadId()
    };
    THREAD.store(id, Ordering::Release);
    let config = super::notch_now(app);
    let mut n = Notch { app, config, strips: Vec::new(), hover: Hover::default(), press: None, facts: Facts::default(), drawn: Default::default() };
    let mut day = win::local_time().2;
    let mut flags = SCREENS | DATA;
    let mut ticks = 0;
    let mut next = Instant::now();
    while alive() {
        let now = Instant::now();
        if flags & CONFIG != 0 {
            let config = super::notch_now(app);
            // Kenar ya da biçim değişince açık çekmece eski yerinde kalmaz.
            if (config.kind, config.side, &config.cells) != (n.config.kind, n.config.side, &n.config.cells) {
                super::hide_open(app);
                n.strips.clear();
            }
            // Yalnız yükseklik değiştiyse (Ayarlar'daki modelde sürüklerken) yeniden çizilmez; yoksa renk ve hareket de
            // değişmiş olabilir.
            if (Config { y: config.y, ..n.config.clone() }) != config {
                n.drawn = Default::default();
                flags |= DATA;
            }
            n.config = config;
            flags |= SCREENS;
        }
        if flags & LOST != 0
            && let Some(p) = n.press.take()
        {
            n.release(&p, false);
        }
        if now >= next {
            next = now + TICK;
            ticks += 1;
            super::drop_stale_live(app);
            let today = win::local_time().2;
            if today != day {
                day = today;
                flags |= DATA;
            }
            if ticks % RESCAN == 0 {
                flags |= SCREENS;
            }
        }
        if flags & SCREENS != 0 && n.press.is_none() {
            n.place();
        }
        if flags & DATA != 0 {
            n.read_facts();
        }
        n.draw();
        n.visibility();
        if flags & LOOK != 0 {
            n.strips.iter().filter(|s| s.shown).for_each(Strip::raise);
        }
        if flags & STAY != 0 {
            n.stay();
        }
        if n.press.is_none()
            && n.hover.left(Instant::now()).is_some_and(|d| d.is_zero())
            && let Some((at, _)) = n.hover.over
        {
            n.open(at, false);
        }
        flags = 0;
        // Bekleme: tik ya da açılma anı; araya giren ileti hemen uyandırır.
        loop {
            let now = Instant::now();
            let mut wait = next.saturating_duration_since(now);
            if n.press.is_none()
                && let Some(left) = n.hover.left(now)
            {
                wait = wait.min(left);
            }
            if wait.is_zero() {
                break;
            }
            unsafe { MsgWaitForMultipleObjectsEx(None, wait.as_millis() as u32 + 1, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
            let mut msg = MSG::default();
            while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
                if msg.message == POKE {
                    flags |= msg.wParam.0;
                } else {
                    n.mouse(&msg);
                    unsafe { DispatchMessageW(&msg) };
                }
            }
            if flags != 0 || !alive() {
                break;
            }
        }
    }
    drop(n);
    // Yerine yenisi geldiyse onun kimliğine ve durumuna dokunulmaz.
    if THREAD.compare_exchange(id, 0, Ordering::AcqRel, Ordering::Acquire).is_ok() {
        OVER.store(false, Ordering::Release);
        WANTS_DATA.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Cell; 4] = [Cell::Todos, Cell::Music, Cell::Timer, Cell::Water];

    fn monitor(left: i32, top: i32, w: i32, h: i32, scale: f64) -> Monitor {
        Monitor { id: format!("{left}"), rect: Rect { left, top, right: left + w, bottom: top + h }, scale, primary: left == 0 }
    }
    fn config(side: Side, cells: &[Cell], y: f64) -> Config {
        Config { kind: Kind::Widgets, side, cells: cells.to_vec(), y, desktop_only: false, animate: true, palette: Palette::of("lacivert") }
    }
    fn nub(side: Side, y: f64) -> Config {
        Config { kind: Kind::Ai, ..config(side, &[], y) }
    }
    fn alpha(px: &[u32], w: i32, x: i32, y: i32) -> u32 {
        px[(y * w + x) as usize] >> 24
    }

    #[test]
    fn sits_on_the_chosen_edge_of_every_screen() {
        // İkinci ekran solda, %150 ölçekli.
        for m in [monitor(0, 0, 1920, 1080, 1.0), monitor(-2560, -200, 2560, 1440, 1.5)] {
            for of in [|side| config(side, &[], 46.0), |side| config(side, &ALL, 46.0), |side| nub(side, 46.0)] {
                let right = of(Side::Right).place(&m, m.rect);
                let left = of(Side::Left).place(&m, m.rect);
                assert_eq!((right.right, left.left), (m.rect.right, m.rect.left));
                assert_eq!((right.top, right.bottom), (left.top, left.bottom));
                assert_eq!(right.right - right.left, (of(Side::Right).size().0 * m.scale).round() as i32);
                let center = f64::from(right.top + right.bottom) / 2.0;
                assert!((percent(&m, center) - 46.0).abs() < 0.2, "yükseklik ekranın aynı yüzdesi");
            }
        }
    }

    #[test]
    fn never_enters_the_dock_or_leaves_the_screen() {
        let m = monitor(0, 0, 1366, 768, 1.25);
        let area = Rect { bottom: 768 - 110, ..m.rect };
        for y in [0.0, 50.0, 100.0] {
            let r = config(Side::Right, &ALL, y).place(&m, area);
            assert!(r.top >= area.top + 20 && r.bottom <= area.bottom - 20, "{y}: {r:?}");
        }
        // Sığmayacak kadar alçak alan: üstten başlar, panik yok.
        let tiny = Rect { bottom: 90, ..m.rect };
        assert_eq!(config(Side::Right, &ALL, 50.0).place(&m, tiny).top, 20);
    }

    #[test]
    fn cells_cover_the_whole_bar() {
        assert_eq!(cell_at(50.0, 0), None, "ince biçimde simge yok");
        assert_eq!((cell_at(0.0, 4), cell_at(17.0, 4), cell_at(17.0 + CELL_H, 4), cell_at(999.0, 4)), (Some(0), Some(0), Some(1), Some(3)));
    }

    #[test]
    fn hover_opens_once_until_the_mouse_leaves() {
        let t = Instant::now();
        let mut h = Hover::default();
        assert_eq!(h.left(t), None);
        h.enter((0, None), t);
        assert_eq!(h.left(t), Some(HOVER));
        h.enter((0, None), t + HOVER / 2);
        assert_eq!(h.left(t + HOVER), Some(Duration::ZERO), "çentiğin üstünde gezinmek beklemeyi baştan başlatmaz");
        h.spend();
        assert_eq!(h.left(t + HOVER * 5), None, "Esc ile kapanınca kendiliğinden yeniden açılmaz");
        // Kısayollar: başka simgeye geçince o açılır, ilkine dönünce yine açılır.
        let mut h = Hover::default();
        h.enter((0, Some(0)), t);
        h.spend();
        h.enter((0, Some(1)), t);
        assert_eq!(h.left(t), Some(HOVER));
        h.spend();
        h.enter((0, Some(0)), t);
        assert_eq!(h.left(t), Some(HOVER));
    }

    #[test]
    fn labels_follow_the_facts() {
        let facts = Facts { todos: 5, playing: true, meter: Some((Some(100_000), 0)), glasses: 4 };
        assert_eq!(ALL.map(|c| label(c, &facts, 30_000)), ["5", "çalar", "2", "4"]);
        assert_eq!(label(Cell::Timer, &facts, 500_000), "0", "dolan sayaç eksiye inmez");
        let paused = Facts { meter: Some((None, 25 * 60_000)), ..Facts::default() };
        assert_eq!((label(Cell::Timer, &paused, 0), label(Cell::Music, &paused, 0)), ("25".into(), "dur".into()));
        assert_eq!(label(Cell::Timer, &Facts::default(), 0), "0");
    }

    #[test]
    fn slim_is_one_plain_colour_and_lets_clicks_through_around_it() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let (w, h, px) = render(&config(Side::Right, &[], 46.0), scale, &[], None, None);
            assert_eq!((w, h), ((SLIM.w * scale).round() as i32, (SLIM_H * scale).round() as i32));
            assert!(px.iter().filter(|p| *p >> 24 == 255).all(|p| *p == 0xFF0A_1020), "çekmecenin renginden başka renk yok");
            assert_eq!(alpha(&px, w, 0, h / 2), 255);
            assert_eq!((alpha(&px, w, 0, 0), alpha(&px, w, 0, h - 1)), (0, 0), "köşeler saydam: tıklama alttaki uygulamaya geçer");
            // Sol kenarda ayna görüntüsü.
            let (_, _, left) = render(&config(Side::Left, &[], 46.0), scale, &[], None, None);
            for y in 0..h {
                for x in 0..w {
                    assert!(alpha(&px, w, x, y).abs_diff(alpha(&left, w, w - 1 - x, y)) <= 1);
                }
            }
        }
    }

    #[test]
    fn shortcuts_take_the_theme_colour_and_mark_the_active_cell() {
        let c = config(Side::Right, &ALL, 46.0);
        let texts: Vec<Mask> = ["5", "çalar", "25", "4"].iter().map(|t| text_mask(t, 1.0)).collect();
        assert!(texts.iter().all(|t| t.px.iter().any(|p| *p > 0.5)), "yazı çizildi");
        let (w, h, px) = render(&c, 1.0, &texts, None, None);
        assert_eq!((w, h), (42, 200));
        assert_eq!(px[(100 * w + 1) as usize], 0xFF0A_1020, "zemin ada rengi");
        assert_eq!(alpha(&px, w, 0, 0), 0);
        assert!(px.iter().all(|p| [p >> 16, p >> 8, *p].iter().all(|v| v & 0xFF <= p >> 24)), "ön çarpımlı");
        let (_, _, on) = render(&c, 1.0, &texts, Some(1), None);
        let changed: Vec<i32> = (0..h).filter(|y| (0..w).any(|x| px[(y * w + x) as usize] != on[(y * w + x) as usize])).collect();
        let cell = (SHOULDER + BAR_PAD + CELL_H) as i32;
        assert!(!changed.is_empty() && changed.iter().all(|y| (cell..=cell + CELL_H as i32 + 1).contains(y)), "yalnız o simge değişir");
    }

    #[test]
    fn sliding_stays_inside_the_window() {
        let (w, h, px) = render(&config(Side::Right, &[], 46.0), 1.0, &[], None, None);
        assert_eq!(shifted(&px, w, Side::Right, 1.0), px);
        for side in [Side::Left, Side::Right] {
            assert!(shifted(&px, w, side, 0.0).iter().all(|p| *p == 0));
        }
        let half = shifted(&px, w, Side::Right, 0.5);
        assert_eq!((alpha(&half, w, 0, h / 2), alpha(&half, w, w - 1, h / 2)), (0, 255));
    }

    #[test]
    fn colours_match_the_page() {
        let theme = include_str!("../../../src/lib/theme.ts");
        for id in ["grafit", "lacivert"] {
            let [r, g, b] = Palette::of(id).island.map(|v| v as u8);
            let line = theme.lines().find(|l| l.contains(&format!("id: '{id}'")) && l.contains("island:")).unwrap();
            assert!(line.contains(&format!("island: '#{r:02x}{g:02x}{b:02x}'")), "{line}");
        }
        let base = include_str!("../../../src/styles/base.css");
        for (name, c) in [("text", TEXT), ("text-2", TEXT_2)] {
            let [r, g, b] = c.map(|v| v as u8);
            assert!(base.contains(&format!("--{name}: #{r:02x}{g:02x}{b:02x}")), "{name}");
        }
        assert!(base.contains(&format!("--surface-3: rgb(255 255 255 / {HOVER_FILL})")));
        let [r, g, b] = AMBER.map(|v| v as u8);
        assert!(base.contains(&format!("--amber: #{r:02x}{g:02x}{b:02x}")), "bekleyen onayın noktası");
    }

    #[test]
    fn rail_takes_over_the_shape_and_gives_it_back() {
        let mut s = Settings::default();
        (s.modules.agents, s.modules.today, s.modules.music, s.features.water) = (true, true, true, true);
        s.features.notch_style = "shortcuts".into();
        let bar = Config::read(&s);
        assert_eq!((bar.kind, bar.cells.len(), bar.offset()), (Kind::Widgets, 4, BAR_W));
        s.features.drawer_kind = "ai".into();
        let rail = Config::read(&s);
        assert_eq!((rail.kind, rail.cells.len(), rail.offset(), rail.size()), (Kind::Ai, 0, 0.0, (14.0, 60.0)));
        s.modules.agents = false;
        assert_eq!(Config::read(&s), bar, "AI kapalıyken çentik eski hâlinde");
    }

    #[test]
    fn nub_is_black_with_one_dot_and_lets_clicks_through_around_it() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
            let white = dot(Kind::Ai, false);
            let (w, h, px) = render(&nub(Side::Right, 46.0), scale, &[], None, white);
            assert_eq!((w, h), ((14.0 * scale).round() as i32, (60.0 * scale).round() as i32));
            assert_eq!((alpha(&px, w, 0, 0), alpha(&px, w, 0, h - 1)), (0, 0), "köşeler saydam: tıklama alttaki uygulamaya geçer");
            assert_eq!(alpha(&px, w, w - 1, h / 2), 255, "kenara bitişik");
            // Nokta ortada, 6 px; dışında siyahtan başka renk yok.
            let (cx, cy) = (f64::from(w) - 7.0 * scale, f64::from(h) / 2.0);
            let ink = |x: i32, y: i32| px[(y * w + x) as usize] & 0x00FF_FFFF;
            for y in 0..h {
                for x in 0..w {
                    let d = (f64::from(x) + 0.5 - cx).hypot(f64::from(y) + 0.5 - cy);
                    if d <= 3.0 * scale - 0.5 {
                        assert_eq!(ink(x, y), 0x00FF_FFFF, "{scale}: {x},{y}");
                    } else if d >= 3.0 * scale + 0.5 {
                        assert_eq!(ink(x, y), 0, "{scale}: {x},{y}");
                    }
                }
            }
            // Sol kenarda ayna görüntüsü.
            let (_, _, left) = render(&nub(Side::Left, 46.0), scale, &[], None, white);
            for y in 0..h {
                for x in 0..w {
                    let (a, b) = (px[(y * w + x) as usize], left[(y * w + w - 1 - x) as usize]);
                    assert!([24, 16, 8, 0].iter().all(|n| (a >> n & 0xFF).abs_diff(b >> n & 0xFF) <= 1), "{scale}: {x},{y}");
                }
            }
        }
    }

    #[test]
    fn dot_turns_amber_only_while_the_ai_waits() {
        assert_eq!([dot(Kind::Widgets, false), dot(Kind::Widgets, true)], [None; 2], "widget çentiği değişmez");
        assert_eq!((dot(Kind::Ai, false), dot(Kind::Ai, true)), (Some(WHITE), Some(AMBER)));
        let (w, h, px) = render(&nub(Side::Right, 46.0), 1.0, &[], None, dot(Kind::Ai, true));
        assert_eq!(px[(h / 2 * w + w - 7) as usize], 0xFFFF_C857);
    }
}
