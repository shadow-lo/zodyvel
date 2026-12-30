//! Dock'un ekranda yer ayırması: Windows'a **app bar** olarak kaydolur (`SHAppBarMessage`). Böylece büyütülmüş
//! pencereler dock'un üstüne binmez, Windows'un kendi çubuğu gibi alt kenarda bir şerit ayrılır. Dikdörtgen hesabı
//! saf ve testli; Win32 kısmı dock penceresinin iş parçacığında (ana iş parçacığı) çalışmalı, çünkü Windows'un
//! bildirimleri (`ABN_POSCHANGED`) pencereye alt sınıf (subclass) yordamıyla gelir.
//!
//! D3b: her ekranın kendi dock penceresi ve kendi app bar kaydı olabilir (ekran başına bir kayıt).

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::UI::Shell::{
    ABE_BOTTOM, ABM_ACTIVATE, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, ABM_WINDOWPOSCHANGED, ABN_POSCHANGED, APPBARDATA,
    DefSubclassProc, RemoveWindowSubclass, SHAppBarMessage, SetWindowSubclass,
};
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_TOPMOST, SW_HIDE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowPos, ShowWindow, WM_ACTIVATE, WM_APP, WM_DISPLAYCHANGE,
    WM_DPICHANGED, WM_WINDOWPOSCHANGED,
};

use super::hide::{self, Shape};
use crate::win::{Hwnd, Rect};

/// Dock şeridinin mantıksal yüksekliği (src/dock/Dock.svelte'deki `--dock-h` ile aynı). İnce boy Windows 11 görev
/// çubuğuyla aynı 48 px: büyütülmüş pencereler küçülmez. Yüksek boyda (76 px) renkli widget karoları sığar; Kapsül
/// büyütülmüş pencerede zaten alta çekildiği için orada da pencere küçülmez. Önizleme, menü ve paneller ayrı penceredir.
pub const DOCK_LOW: f64 = 48.0;
pub const DOCK_TALL: f64 = 76.0;
/// Yüzen görünümlerde (Kapsül, Üç ada, Köşeler) dock ile ekranın alt kenarı arasındaki boşluk; pencere bu kadar uzar.
pub const DOCK_GAP: f64 = 12.0;
static LOGICAL: AtomicU32 = AtomicU32::new((DOCK_TALL + DOCK_GAP) as u32);
static FLOATING: AtomicBool = AtomicBool::new(true);

/// Pencerenin mantıksal yüksekliği (saf, testli).
pub fn logical_h(tall: bool, floating: bool) -> f64 {
    (if tall { DOCK_TALL } else { DOCK_LOW }) + if floating { DOCK_GAP } else { 0.0 }
}

/// Boy ve görünüm ayarı; açık dock'lar sonraki `update`'te yeni yüksekliğe geçer.
pub fn set_size(tall: bool, floating: bool) {
    LOGICAL.store(logical_h(tall, floating) as u32, Ordering::Release);
    FLOATING.store(floating, Ordering::Release);
}

pub fn dock_h() -> f64 {
    f64::from(LOGICAL.load(Ordering::Acquire))
}
const CALLBACK: u32 = WM_APP + 0x5A;
const SUBCLASS_ID: usize = 0x2D0C;
/// Tam ekran uygulama açıldı/kapandı bildirimi (shellapi.h `ABN_FULLSCREENAPP`).
const ABN_FULLSCREENAPP: u32 = 2;

/// Fiziksel piksel yüksekliği (ekran ölçeğiyle; en az 1).
pub fn height_px(logical: f64, scale: f64) -> i32 {
    let scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    ((logical * scale).round() as i32).max(1)
}

/// Windows'a ilk öneri: ekranın alt kenarında tam genişlik, `height` yükseklik.
pub fn proposal(monitor: Rect, height: i32) -> Rect {
    let height = height.min(monitor.bottom - monitor.top).max(0);
    Rect { left: monitor.left, top: monitor.bottom - height, right: monitor.right, bottom: monitor.bottom }
}

/// `ABM_QUERYPOS` cevabını yerleştirir: Windows alt kenarı başka bir app bar yüzünden yukarı çekmiş olabilir;
/// yükseklik korunur, şerit o kenara oturur.
pub fn settle(queried: Rect, height: i32) -> Rect {
    Rect { left: queried.left, top: queried.bottom - height, right: queried.right, bottom: queried.bottom }
}

#[derive(Clone)]
struct Bar {
    hwnd: Hwnd,
    /// Pencere etiketi (`dock` ya da `dock-at-...`): arayüze olaylar bu etiketle gider.
    label: String,
    monitor: Rect,
    height: i32,
    /// Çekilmiş şeridin kalınlığı.
    thin: i32,
    /// Saklanma (D3): dock dışarıda mı, çekilmiş mi, kayıp mı; yer tutuyor mu.
    shape: Shape,
    reserve: bool,
}

/// Ekran başına bir dock (D3b). Kilit Win32 çağrıları sırasında tutulmaz: `ABM_SETPOS` öbür dock'lara
/// `ABN_POSCHANGED` gönderebilir, o da bu listeyi okur.
static BARS: Mutex<Vec<Bar>> = Mutex::new(Vec::new());

fn bars_lock() -> std::sync::MutexGuard<'static, Vec<Bar>> {
    BARS.lock().unwrap_or_else(|p| p.into_inner())
}

fn find(hwnd: Hwnd) -> Option<Bar> {
    bars_lock().iter().find(|b| b.hwnd == hwnd).cloned()
}

fn data(hwnd: HWND) -> APPBARDATA {
    APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: hwnd, ..Default::default() }
}

fn to_win(r: Rect) -> RECT {
    RECT { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
}

/// Yer ister ve pencereyi şekline göre yerleştirir. Yer tutmayan dock (çekilmiş, kayıp ya da pencerenin üstüne
/// çağrılmış) sıfır yükseklik bildirir: büyütülmüş pencereler tam boy olur.
fn place(bar: &Bar) {
    let hwnd = bar.hwnd.raw();
    let reserved = if bar.reserve && bar.shape == Shape::Out { bar.height } else { 0 };
    let mut d = data(hwnd);
    d.uEdge = ABE_BOTTOM;
    d.rc = to_win(proposal(bar.monitor, reserved));
    unsafe { SHAppBarMessage(ABM_QUERYPOS, &mut d) };
    d.rc = to_win(settle(d.rc.into(), reserved));
    unsafe { SHAppBarMessage(ABM_SETPOS, &mut d) };
    let settled: Rect = d.rc.into();
    // Yer tutmayan dock ekranın en altında durur (başka bir app bar'ın üstüne değil, onun üstünde yüzer).
    let bottom = if reserved > 0 { settled.bottom } else { bar.monitor.bottom };
    // Çekilirken pencere küçülmez, ince şeride kırpılır (hide::window_rect notu): önce kırpma, sonra yer.
    if bar.shape == Shape::Tucked {
        clip(hwnd, Some(hide::strip_region(bar.monitor.right - bar.monitor.left, bar.height, bar.thin)));
    }
    match hide::window_rect(bar.shape, bar.monitor, bottom, bar.height) {
        Some(rect) => unsafe {
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        },
        None => unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        },
    }
}

/// Pencereyi bir dikdörtgene kırpar (pencerenin sol üst köşesine göre); `None`: kırpma yok.
fn clip(hwnd: HWND, rect: Option<Rect>) {
    use windows::Win32::Graphics::Gdi::{CreateRectRgn, SetWindowRgn};
    // SAFETY: bu sürecin penceresi; bölgenin sahipliği SetWindowRgn ile sisteme geçer.
    unsafe {
        match rect {
            Some(r) => {
                let region = CreateRectRgn(r.left, r.top, r.right, r.bottom);
                if !region.is_invalid() {
                    SetWindowRgn(hwnd, Some(region), true);
                }
            }
            None => {
                SetWindowRgn(hwnd, None, true);
            }
        }
    }
}

/// Dock'un görünen, fareyi alan alanı (ekran koordinatı). Çekilmişken yalnız ince şerit; kayıpken `None`.
pub fn visible_rect(hwnd: Hwnd) -> Option<Rect> {
    let rect = crate::win::window_rect(hwnd)?;
    match find(hwnd) {
        Some(bar) if bar.shape == Shape::Tucked => Some(Rect { top: rect.bottom - bar.thin, ..rect }),
        Some(bar) if bar.shape == Shape::Gone => None,
        _ => Some(rect),
    }
}

/// Dock dışarıda değil: kırpmayı `place` yönetir, arayüzden gelen (geç kalmış) kapsül kırpması uygulanmaz.
pub fn clipped(hwnd: Hwnd) -> bool {
    find(hwnd).is_some_and(|b| b.shape != Shape::Out)
}

/// Kırpma başka bir işle kalktıysa (zemin sıfırlama) şekline göre yeniden kurulur.
pub fn reclip(hwnd: Hwnd) {
    if clipped(hwnd) {
        place_one(hwnd);
    }
}

fn place_one(hwnd: Hwnd) {
    if let Some(bar) = find(hwnd) {
        place(&bar);
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, _data: usize) -> LRESULT {
    match msg {
        CALLBACK if wparam.0 as u32 == ABN_POSCHANGED => place_one(Hwnd::new(hwnd)),
        // Windows: bu ekranda tam ekran uygulama açıldı ya da kapandı. Saklanma yeniden değerlendirilir.
        CALLBACK if wparam.0 as u32 == ABN_FULLSCREENAPP => super::winwatch::poke_hide(),
        WM_ACTIVATE => {
            let mut d = data(hwnd);
            unsafe { SHAppBarMessage(ABM_ACTIVATE, &mut d) };
        }
        // Pencere başka ölçekli bir ekrana geçti: önce varsayılan işlem boyutlar, sonra dock yerine oturur.
        WM_DPICHANGED => {
            let result = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
            place_one(Hwnd::new(hwnd));
            super::display_changed();
            return result;
        }
        // Çözünürlük değişti, ekran takıldı/çıkarıldı: dock'lar ekranlara yeniden dağıtılır (yoklama yok; her dock
        // penceresi bu mesajı alır, iş gecikmeli ve tek sefer yapılır).
        WM_DISPLAYCHANGE => {
            super::display_changed();
            super::winwatch::poke_hide();
        }
        WM_WINDOWPOSCHANGED => {
            let mut d = data(hwnd);
            unsafe { SHAppBarMessage(ABM_WINDOWPOSCHANGED, &mut d) };
        }
        _ => {}
    }
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

/// Dock penceresini app bar yapar (ana iş parçacığında). Aynı pencerenin önceki kaydı varsa önce kaldırılır.
/// `reserve`: yer ayırsın mı. Kendini gizleyen dock hiç ayırmaz; açılışta bir an ayırıp bırakması büyütülmüş
/// pencereleri iki kez boyutlandırıyordu.
pub fn register(hwnd: Hwnd, label: &str, monitor: Rect, scale: f64, reserve: bool) {
    unregister(hwnd);
    let height = height_px(dock_h(), scale);
    let mut d = data(hwnd.raw());
    d.uCallbackMessage = CALLBACK;
    unsafe {
        SHAppBarMessage(ABM_NEW, &mut d);
        let _ = SetWindowSubclass(hwnd.raw(), Some(proc), SUBCLASS_ID, 0);
    }
    let bar = Bar { hwnd, label: label.to_owned(), monitor, height, thin: hide::thin_px(scale), shape: Shape::Out, reserve };
    bars_lock().push(bar.clone());
    place(&bar);
}

/// Ekran değişince (çözünürlük, ölçek, ana ekran) yeniden yerleştirir.
pub fn update(hwnd: Hwnd, monitor: Rect, scale: f64) {
    if let Some(bar) = bars_lock().iter_mut().find(|b| b.hwnd == hwnd) {
        bar.monitor = monitor;
        bar.height = height_px(dock_h(), scale);
        bar.thin = hide::thin_px(scale);
    }
    place_one(hwnd);
}

/// Saklanma (D3, ana iş parçacığında): dock'u dışarı çıkarır, şeride çeker ya da gizler; yer tutup tutmayacağı.
pub fn set_shape(hwnd: Hwnd, shape: Shape, reserve: bool) {
    let mut from = shape;
    if let Some(bar) = bars_lock().iter_mut().find(|b| b.hwnd == hwnd) {
        from = std::mem::replace(&mut bar.shape, shape);
        bar.reserve = reserve;
    }
    place_one(hwnd);
    // Çıkarken kırpma kalkar; kayma bitince arayüz kapsülün alanını bildirir (`dock_region`).
    if shape == Shape::Out && from != Shape::Out {
        clip(hwnd.raw(), None);
    }
}

/// Dock yer ayırıyor mu.
pub fn reserves(hwnd: Hwnd) -> bool {
    find(hwnd).is_some_and(|b| b.reserve)
}

/// Kayıtlı dock'lar: (pencere, etiket, ekran).
pub fn bars() -> Vec<(Hwnd, String, Rect)> {
    bars_lock().iter().map(|b| (b.hwnd, b.label.clone(), b.monitor)).collect()
}

/// Bu ekrandaki dock'un dışarıdayken kapladığı şeridin üst kenarı; dock yoksa `None`.
pub fn top_on(monitor: Rect) -> Option<i32> {
    bars_lock().iter().find(|b| b.monitor == monitor).map(|b| b.monitor.bottom - b.height)
}

/// Bu ekrandaki dock ve kapladığı şerit (Başlat menüsü üstünde ya da arkasında durur). Alta çekilmiş dock da sayılır:
/// menü açılınca dışarı çıkar (`tuck::front`). Oyun yüzünden kaybolmuşsa `None`.
pub fn space_on(monitor: Rect) -> Option<(Hwnd, crate::start::DockSpace)> {
    let bar = bars_lock().iter().find(|b| b.monitor == monitor && b.shape != Shape::Gone).cloned()?;
    let rect = crate::win::window_rect(bar.hwnd)?;
    let floating = FLOATING.load(Ordering::Acquire);
    Some((bar.hwnd, crate::start::DockSpace { top: rect.top, bottom: rect.bottom, floating }))
}

/// Ayrılan yeri Windows'a geri verir (pencere kapanmadan önce, ana iş parçacığında).
pub fn unregister(hwnd: Hwnd) {
    let removed = {
        let mut bars = bars_lock();
        let before = bars.len();
        bars.retain(|b| b.hwnd != hwnd);
        before != bars.len()
    };
    if !removed {
        return;
    }
    let mut d = data(hwnd.raw());
    unsafe {
        let _ = RemoveWindowSubclass(hwnd.raw(), Some(proc), SUBCLASS_ID);
        SHAppBarMessage(ABM_REMOVE, &mut d);
    }
    // Ada bu dock'un yanındaysa ("Zody'yi Dock'ta aç") erişilmez kalmasın: başka dock'a ya da ekranın üstüne geçer.
    crate::island::dock_changed(true);
}

/// Bütün dock'ların yerini iade eder (kapanışta).
pub fn unregister_all() {
    for (hwnd, ..) in bars() {
        unregister(hwnd);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };

    #[test]
    fn height_follows_scale() {
        // Windows 11 görev çubuğuyla aynı: 48 mantıksal piksel.
        assert_eq!(height_px(DOCK_LOW, 1.0), 48);
        assert_eq!(height_px(DOCK_LOW, 1.25), 60);
        assert_eq!(height_px(DOCK_TALL, 1.25), 95);
        assert_eq!(height_px(DOCK_TALL, 2.0), 152);
        assert_eq!(height_px(DOCK_LOW, 0.0), 48);
        assert_eq!(height_px(DOCK_LOW, f64::NAN), 48);
        // Çubuk kenara yapışık; yüzen görünümler alttan 12 px boşluk bırakır.
        assert_eq!((logical_h(false, false), logical_h(true, false)), (48.0, 76.0));
        assert_eq!((logical_h(false, true), logical_h(true, true)), (60.0, 88.0));
    }

    #[test]
    fn bottom_strip() {
        assert_eq!(proposal(SCREEN, 64), Rect { left: 0, top: 1016, right: 1920, bottom: 1080 });
        // İkinci ekran (solda, eksi koordinat).
        let left = Rect { left: -1280, top: 120, right: 0, bottom: 1144 };
        assert_eq!(proposal(left, 80), Rect { left: -1280, top: 1064, right: 0, bottom: 1144 });
        // Ekrandan yüksek olamaz.
        assert_eq!(proposal(Rect { left: 0, top: 0, right: 100, bottom: 50 }, 64).top, 0);
    }

    /// Gerçek (görünmeyen) bir pencerede: çekilince boy değişmez, yalnız alttaki şerit kalır; çıkınca kırpma kalkar.
    #[test]
    fn tucking_clips_instead_of_resizing() {
        use windows::Win32::Graphics::Gdi::{GetWindowRgnBox, RGN_ERROR};
        use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, GetClientRect, WS_EX_TOOLWINDOW, WS_POPUP};
        use windows::core::w;
        let hwnd = unsafe { CreateWindowExW(WS_EX_TOOLWINDOW, w!("STATIC"), w!(""), WS_POPUP, 0, 0, 800, 76, None, None, None, None) }.unwrap();
        let mut region = RECT::default();
        clip(hwnd, Some(hide::strip_region(800, 76, 2)));
        assert_ne!(unsafe { GetWindowRgnBox(hwnd, &mut region) }, RGN_ERROR);
        assert_eq!((region.left, region.top, region.right, region.bottom), (0, 74, 800, 76));
        let mut client = RECT::default();
        unsafe { GetClientRect(hwnd, &mut client) }.unwrap();
        assert_eq!((client.right, client.bottom), (800, 76));
        clip(hwnd, None);
        assert_eq!(unsafe { GetWindowRgnBox(hwnd, &mut region) }, RGN_ERROR, "kırpma yok");
        unsafe { DestroyWindow(hwnd) }.unwrap();
    }

    #[test]
    fn settle_keeps_height_on_raised_edge() {
        // Windows başka bir app bar için alt kenarı 40 px yukarı çekti.
        let queried = Rect { left: 0, top: 1016, right: 1920, bottom: 1040 };
        assert_eq!(settle(queried, 64), Rect { left: 0, top: 976, right: 1920, bottom: 1040 });
    }
}
