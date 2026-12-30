//! Dock ve panelinin buzlu cam zemini (D4): Windows acrylic (accent bulanıklığı), koyu ton.
//! WebView içindeki CSS `backdrop-filter` masaüstünü bulanıklaştıramaz; bu yüzden zemin DWM'den gelir.
//! Acrylic bütün pencere dikdörtgenini boyar: dock şeridi kapsülden geniş olduğu için pencere bölgesi
//! (SetWindowRgn) kapsülün yuvarlak dikdörtgenine kırpılır. Windows reddederse `false`
//! döner; arayüz o zaman daha koyu düz zemine düşer.

//!
//! D8 (18.12): D4b–D4f denemeleri (uyumlu ton, ekran örneğiyle cam: `dock_tint`, `dock_shot`, `dock_zoomed`,
//! `dock://shell`) D5'ten beri kullanılmıyordu, kaldırıldı. Dock düz koyu zemin çizer, ekran okumaz; burada yalnız
//! panelin acrylic zemini, kapsül kırpması ve ada camının ekran örneği (`sample`) kaldı.

use serde::Deserialize;
use tauri::WebviewWindow;

/// Dock küçültülmüşse geri getirir (etkinleştirmeden). "Masaüstünü göster", Win+D ya da pencere yakalama kısayolları
/// dock'u da simge durumuna küçültebiliyor; o zaman dock ekrandan kayboluyor ve şerit masaüstünü çıplak bırakıyordu (D4i).
pub fn unminimize(dock: crate::win::Hwnd) {
    imp::unminimize(dock.raw());
}

/// Kendi köşesini çizen saydam pencere: Windows'un köşe yuvarlaması ve çerçeve çizgisi kapanır.
pub fn bare(window: crate::win::Hwnd) {
    imp::bare(window.raw());
}

/// `bare` + Windows başlığı ve çerçeve çizimi tamamen kapalı (dock ve önizleme kartı): etkinlik değişince ya da pencere
/// boyutlanırken Windows'un açık renkli başlık şeridini çizmesi mümkün olmasın. Ana iş parçacığında.
pub fn frameless(window: crate::win::Hwnd) {
    imp::bare(window.raw());
    imp::no_caption(window.raw());
    imp::guard(window.raw());
}

/// Yalnız başlık şeridi engeli (dock paneli): köşe ve gölge ayarlarına dokunmaz. Ana iş parçacığında.
pub fn no_title_strip(window: crate::win::Hwnd) {
    imp::guard(window.raw());
}

/// Ekrandan bir dikdörtgen (BGRA, fiziksel piksel, sanal ekran koordinatı). Ada camı da kullanır (`island_glass.rs`).
pub(crate) fn sample(x: i32, y: i32, w: i32, h: i32) -> Option<Vec<u32>> {
    imp::sample(x, y, w, h)
}

/// Kapsülün yeri, pencerenin istemci alanında CSS pikseli.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct Pill {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
    pub radius: f64,
}

/// CSS pikselinden fiziksel piksele yuvarlak dikdörtgen (saf, testli): sol, üst, sağ, alt, köşe çapı.
pub fn region_px(p: Pill, scale: f64) -> (i32, i32, i32, i32, i32) {
    let s = |v: f64| (v * scale).round() as i32;
    let (l, t) = (s(p.left), s(p.top));
    // CreateRoundRectRgn sağ/alt kenarı dışarıda bırakır: +1.
    (l, t, s(p.left + p.width) + 1, s(p.top + p.height) + 1, s(p.radius * 2.0).max(0))
}

/// Zemini aç ya da kapat. `on` ve `pill` yoksa tüm pencere (panel), `pill` varsa yalnız kapsül.
/// `on == false`: zemin ve bölge kaldırılır (ör. dock çekilirken). Dönen: acrylic gerçekten açık mı.
#[tauri::command]
/// `tint`: bulanıklığın kendi tonu [r, g, b, a]; yoksa koyu varsayılan.
pub fn dock_backdrop(window: WebviewWindow, on: bool, pill: Option<Pill>, tint: Option<[u8; 4]>) -> bool {
    let Ok(hwnd) = window.hwnd() else { return false };
    let scale = window.scale_factor().unwrap_or(1.0);
    let tint = tint.map(abgr);
    let shown = imp::apply(hwnd.0 as isize, on, pill.map(|p| region_px(p, scale)), tint);
    // Zemin sıfırlanınca kırpma da kalkar; çekilmiş dock yeniden ince şeride kırpılır.
    crate::dock::appbar::reclip(crate::win::Hwnd::new(hwnd));
    shown
}

/// Dock penceresini görünen parçalarının alanına kırpar (D5): Kapsül'de bir, Üç ada ve Köşeler'de üç parça. Pencere ekran
/// genişliğinde bir şerit; kırpılmazsa yanlardaki ve aradaki boşluk da dock'a ait sayılıp alttaki uygulamaya
/// tıklanamıyordu. Boş liste: bütün pencere (Çubuk, çekilmiş dock, kayarken ya da simge sürüklenirken).
#[tauri::command]
pub fn dock_region(window: WebviewWindow, pills: Vec<Pill>) {
    let Ok(hwnd) = window.hwnd() else { return };
    // Çekilmiş dock'un kırpması Rust'ta (appbar.rs): geç gelen kapsül kırpması görünmez bir alanı tıklanır yapmasın.
    if crate::dock::appbar::clipped(crate::win::Hwnd::new(hwnd)) {
        return;
    }
    let scale = window.scale_factor().unwrap_or(1.0);
    let parts: Vec<_> = pills.into_iter().take(4).map(|p| region_px(p, scale)).collect();
    imp::region(hwnd.0 as isize, &parts);
}

/// [r, g, b, a] → accent rengi AABBGGRR (saf, testli).
pub fn abgr([r, g, b, a]: [u8; 4]) -> u32 {
    u32::from(a) << 24 | u32::from(b) << 16 | u32::from(g) << 8 | u32::from(r)
}

#[cfg(windows)]
mod imp {
    use windows::Win32::Foundation::{HWND, TRUE};
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMSBT_NONE, DWMWA_SYSTEMBACKDROP_TYPE,
        DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DWMWCP_ROUND,
    };
    use windows::Win32::Graphics::Gdi::{CreateRectRgn, CreateRoundRectRgn, SetWindowRgn, HRGN};

    fn set<T>(hwnd: HWND, attr: windows::Win32::Graphics::Dwm::DWMWINDOWATTRIBUTE, value: &T) -> bool {
        // SAFETY: değer, öznitelik için beklenen boyutta yerel bir değişken.
        unsafe { DwmSetWindowAttribute(hwnd, attr, value as *const T as *const _, std::mem::size_of::<T>() as u32).is_ok() }
    }

    // Belgesiz ama kararlı (Windows 10 1803+): SetWindowCompositionAttribute + ACCENT_ENABLE_ACRYLICBLURBEHIND.
    // DWM'nin sistem zemini (DWMWA_SYSTEMBACKDROP_TYPE) pencere bölgesini yok sayıp bütün şeridi boyuyor;
    // accent bulanıklığı ise bölgeye uyar. Bu yüzden kapsül accent ile, tam pencere panel sistem zeminiyle.
    #[repr(C)]
    struct AccentPolicy {
        state: u32,
        flags: u32,
        /// AABBGGRR
        gradient: u32,
        animation: u32,
    }
    #[repr(C)]
    struct CompositionData {
        attribute: u32,
        data: *mut std::ffi::c_void,
        size: usize,
    }
    const WCA_ACCENT_POLICY: u32 = 19;
    const ACCENT_DISABLED: u32 = 0;
    const ACCENT_ENABLE_ACRYLICBLURBEHIND: u32 = 4;
    /// Koyu ton accent'in kendisinde (AABBGGRR, ~%55 koyu lacivert-siyah); CSS tonu üstüne biner.
    const TINT: u32 = 0x8C14_0E0C;
    type SetComposition = unsafe extern "system" fn(HWND, *mut CompositionData) -> i32;

    fn accent(hwnd: HWND, state: u32, gradient: u32) -> bool {
        use windows::core::s;
        use windows::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
        // SAFETY: user32 süreçte hep yüklü; işlev imzası Windows'un yıllardır değişmeyen ABI'si. Veri yerel.
        unsafe {
            let Ok(user32) = GetModuleHandleA(s!("user32.dll")) else { return false };
            let Some(f) = GetProcAddress(user32, s!("SetWindowCompositionAttribute")) else { return false };
            let f: SetComposition = std::mem::transmute(f);
            let mut policy = AccentPolicy { state, flags: 0, gradient, animation: 0 };
            let mut data = CompositionData {
                attribute: WCA_ACCENT_POLICY,
                data: &mut policy as *mut _ as *mut _,
                size: std::mem::size_of::<AccentPolicy>(),
            };
            f(hwnd, &mut data) != 0
        }
    }

    pub fn apply(raw: isize, on: bool, region: Option<(i32, i32, i32, i32, i32)>, tint: Option<u32>) -> bool {
        let hwnd = HWND(raw as *mut _);
        let tint = tint.unwrap_or(TINT);
        if !on {
            set(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, &DWMSBT_NONE);
            accent(hwnd, ACCENT_DISABLED, 0);
            bare(hwnd);
            // SAFETY: geçerli pencere; boş bölge = bütün pencere.
            unsafe { SetWindowRgn(hwnd, None, true) };
            return false;
        }
        match region {
            Some((l, t, r, b, d)) => {
                no_caption(hwnd);
                set(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, &DWMSBT_NONE);
                // Bölge kenarı yumuşatılmaz; köşeyi Windows yuvarlamasın, CSS kenarlığı örter.
                set(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_DONOTROUND);
                // SAFETY: bölge oluşturulur ve sahipliği SetWindowRgn ile sisteme geçer.
                unsafe {
                    let rgn: HRGN = CreateRoundRectRgn(l, t, r, b, d, d);
                    if !rgn.is_invalid() {
                        SetWindowRgn(hwnd, Some(rgn), true);
                    }
                }
                accent(hwnd, ACCENT_ENABLE_ACRYLICBLURBEHIND, tint)
            }
            None => {
                // Sistem zemini çerçeveyi istemci alanına yaymayı ister; o da başlık düğmesini (×) çizdiriyor.
                // Panel de accent ile: çerçevesiz, köşesini Windows 11 yuvarlar.
                set(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, &DWMSBT_NONE);
                set(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &TRUE);
                set(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND);
                // SAFETY: geçerli pencere.
                unsafe { SetWindowRgn(hwnd, None, true) };
                accent(hwnd, ACCENT_ENABLE_ACRYLICBLURBEHIND, tint)
            }
        }
    }

    /// Pencerenin başlığını tamamen kaldırır. Tauri çerçevesiz pencerede WS_CAPTION bırakıyor ve gölge için çerçeveyi
    /// istemci alanına yayıyor (DwmExtendFrameIntoClientArea); bulanıklık açılınca Windows bu yayılmış çerçevede
    /// başlığı ("Zodyvel Dock", ×) pencerenin üstüne açık renkli bir şerit olarak çiziyordu. Kapsülün "üstü beyaz altı
    /// siyah" görünmesinin asıl sebebi buydu (D4g): stil bitleri ve yayılma sıfırlanır.
    pub fn no_caption(hwnd: HWND) {
        use windows::Win32::UI::WindowsAndMessaging::{
            GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_STYLE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
            SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, WS_CAPTION, WS_SYSMENU,
        };
        // SAFETY: bu sürecin penceresi; yalnız stil bitleri değişir, konum ve sıra korunur.
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            let strip = (WS_CAPTION.0 | WS_SYSMENU.0) as isize;
            let margins = windows::Win32::UI::Controls::MARGINS::default();
            let _ = windows::Win32::Graphics::Dwm::DwmExtendFrameIntoClientArea(hwnd, &margins);
            // Etkinlik değişince (Başlat açılınca) Windows başlığı yeniden çizmesin: DWM çerçeve çizimi kapalı.
            let policy = windows::Win32::Graphics::Dwm::DWMNCRP_DISABLED;
            let _ = windows::Win32::Graphics::Dwm::DwmSetWindowAttribute(
                hwnd,
                windows::Win32::Graphics::Dwm::DWMWA_NCRENDERING_POLICY,
                &policy as *const _ as *const _,
                std::mem::size_of_val(&policy) as u32,
            );
            if style & strip != 0 {
                SetWindowLongPtrW(hwnd, GWL_STYLE, style & !strip);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE,
                );
            }
        }
    }

    const CAPTION: u32 = {
        use windows::Win32::UI::WindowsAndMessaging::{WS_CAPTION, WS_SYSMENU};
        WS_CAPTION.0 | WS_SYSMENU.0
    };

    /// Başlık şeridi engeli. Windows, başlığı saydam pencerenin kendi yüzeyine boyar; yüzeyi kimse temizlemediği için
    /// şerit, pencere yeniden kırpılınca da parçaların arkasında kalıyordu ("her etkileşimden sonra beyaz alan").
    /// Üç kat: başlık biti stile geri dönemez (tao her bayrak değişikliğinde stili baştan yazar), çerçeve boyama
    /// iletileri yutulur, zemin silinirken yüzey saydama döner (başka bir yoldan boyanmışsa iz kalmasın).
    pub fn guard(hwnd: HWND) {
        use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
        use windows::Win32::Graphics::Gdi::{GetClipBox, PatBlt, BLACKNESS, HDC};
        use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
        use windows::Win32::UI::WindowsAndMessaging::{
            GetWindowLongPtrW, SetWindowLongPtrW, GWL_STYLE, STYLESTRUCT, WM_ERASEBKGND, WM_NCACTIVATE, WM_NCPAINT, WM_STYLECHANGING,
        };
        /// Belgesiz: tema motorunun başlık ve çerçeve çizimi.
        const WM_NCUAHDRAWCAPTION: u32 = 0xAE;
        const WM_NCUAHDRAWFRAME: u32 = 0xAF;

        unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, _data: usize) -> LRESULT {
            match msg {
                WM_STYLECHANGING if wparam.0 as i32 == GWL_STYLE.0 && lparam.0 != 0 => {
                    // SAFETY: Windows bu iletide değiştirilebilir bir STYLESTRUCT gösterir.
                    unsafe { (*(lparam.0 as *mut STYLESTRUCT)).styleNew &= !CAPTION };
                }
                // Odak takibi tao'da bu iletiyle yapılır, yutulmaz; -1: çerçeve yeniden boyanmaz.
                WM_NCACTIVATE => return unsafe { DefSubclassProc(hwnd, msg, wparam, LPARAM(-1)) },
                WM_NCPAINT | WM_NCUAHDRAWCAPTION | WM_NCUAHDRAWFRAME => return LRESULT(0),
                WM_ERASEBKGND => {
                    let dc = HDC(wparam.0 as *mut _);
                    let mut r = windows::Win32::Foundation::RECT::default();
                    // SAFETY: Windows'un verdiği çizim yüzeyi; siyah + sıfır alfa saydam demektir.
                    unsafe {
                        GetClipBox(dc, &mut r);
                        let _ = PatBlt(dc, r.left, r.top, r.right - r.left, r.bottom - r.top, BLACKNESS);
                    }
                    return LRESULT(1);
                }
                _ => {}
            }
            unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
        }
        // SAFETY: bu sürecin penceresi, kendi iş parçacığında. Stil yazımı engelden geçer ve başlık bitleri düşer.
        unsafe {
            if SetWindowSubclass(hwnd, Some(proc), 0x2D0E, 0).as_bool() {
                SetWindowLongPtrW(hwnd, GWL_STYLE, GetWindowLongPtrW(hwnd, GWL_STYLE));
            }
        }
    }

    /// Kırpma değişince yüzeydeki iz silinir (alt pencerelere dokunmadan, hemen).
    pub fn wipe(hwnd: HWND) {
        use windows::Win32::Graphics::Gdi::{RedrawWindow, RDW_ERASE, RDW_ERASENOW, RDW_INVALIDATE, RDW_NOCHILDREN};
        // SAFETY: bu sürecin penceresi.
        unsafe {
            let _ = RedrawWindow(Some(hwnd), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_ERASENOW | RDW_NOCHILDREN);
        }
    }

    /// Windows 11'in kendi köşe yuvarlaması ve 1 px çerçevesi kapanır: köşeyi CSS çizer, ikisi üst üste binince köşede
    /// ikinci bir çizgi görünüyordu.
    pub fn bare(hwnd: HWND) {
        use windows::Win32::Graphics::Dwm::{DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE};
        set(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_DONOTROUND);
        set(hwnd, DWMWA_BORDER_COLOR, &DWMWA_COLOR_NONE);
    }

    /// Parçaların çevresindeki dikdörtgenler. Yuvarlak bölge kullanılmaz: bölge kenarı yumuşatılmadığı için CSS'in
    /// yumuşak köşesini tırtıklı kesiyordu. Pay, yumuşak kenar ve düzenleme düğmeleri için.
    pub fn region(raw: isize, parts: &[(i32, i32, i32, i32, i32)]) {
        use windows::Win32::Graphics::Gdi::{CombineRgn, DeleteObject, RGN_OR};
        const PAD: i32 = 4;
        let hwnd = HWND(raw as *mut _);
        // SAFETY: bu sürecin penceresi; bölge oluşturulur ve sahipliği SetWindowRgn ile sisteme geçer.
        unsafe {
            if parts.is_empty() {
                SetWindowRgn(hwnd, None, true);
                wipe(hwnd);
                return;
            }
            let all: HRGN = CreateRectRgn(0, 0, 0, 0);
            if all.is_invalid() {
                return;
            }
            for &(l, t, r, b, _) in parts {
                let part = CreateRectRgn(l - PAD, t - PAD, r + PAD, b + PAD);
                CombineRgn(Some(all), Some(all), Some(part), RGN_OR);
                let _ = DeleteObject(part.into());
            }
            SetWindowRgn(hwnd, Some(all), true);
            wipe(hwnd);
        }
    }

    pub fn unminimize(hwnd: HWND) {
        use windows::Win32::UI::WindowsAndMessaging::{IsIconic, ShowWindow, SW_SHOWNOACTIVATE};
        // SAFETY: bu sürecin penceresi; yalnız küçültülmüşse gösterilir, odak alınmaz.
        unsafe {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
        }
    }

    /// Ekrandan küçük bir dikdörtgen okur (BGRA). Fiziksel piksel, sanal ekran koordinatı.
    pub fn sample(x: i32, y: i32, w: i32, h: i32) -> Option<Vec<u32>> {
        use windows::Win32::Graphics::Gdi::{
            BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SelectObject,
            BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, SRCCOPY,
        };
        let mut out = vec![0u32; (w * h) as usize];
        // SAFETY: GDI nesneleri burada oluşturulup burada bırakılır; tampon w*h piksel.
        unsafe {
            let screen = GetDC(None);
            if screen.is_invalid() {
                return None;
            }
            let mem = CreateCompatibleDC(Some(screen));
            let bmp = CreateCompatibleBitmap(screen, w, h);
            let old = SelectObject(mem, bmp.into());
            let copied = BitBlt(mem, 0, 0, w, h, Some(screen), x, y, SRCCOPY).is_ok();
            SelectObject(mem, old);
            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let lines = if copied { GetDIBits(mem, bmp, 0, h as u32, Some(out.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS) } else { 0 };
            let _ = DeleteObject(bmp.into());
            let _ = DeleteDC(mem);
            ReleaseDC(None, screen);
            (lines > 0).then_some(out)
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn apply(_: isize, _: bool, _: Option<(i32, i32, i32, i32, i32)>, _: Option<u32>) -> bool {
        false
    }
    pub fn sample(_: i32, _: i32, _: i32, _: i32) -> Option<Vec<u32>> {
        None
    }
    pub fn unminimize<T>(_: T) {}
    pub fn region(_: isize, _: &[(i32, i32, i32, i32, i32)]) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_scales_and_includes_edges() {
        let p = Pill { left: 10.0, top: 6.0, width: 300.0, height: 52.0, radius: 18.0 };
        assert_eq!(region_px(p, 1.0), (10, 6, 311, 59, 36));
        assert_eq!(region_px(p, 1.5), (15, 9, 466, 88, 54));
    }

    /// Gerçek (görünmeyen) bir pencerede: başlık biti silinir, sonradan yazılsa da geri dönemez.
    #[cfg(windows)]
    #[test]
    fn caption_cannot_return() {
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, GetWindowLongPtrW, SetWindowLongPtrW, GWL_STYLE, WS_CAPTION, WS_EX_TOOLWINDOW, WS_POPUP, WS_SYSMENU,
        };
        use windows::core::w;
        let caption = (WS_CAPTION.0 | WS_SYSMENU.0) as isize;
        let hwnd = unsafe { CreateWindowExW(WS_EX_TOOLWINDOW, w!("STATIC"), w!(""), WS_POPUP | WS_CAPTION | WS_SYSMENU, 0, 0, 400, 60, None, None, None, None) }.unwrap();
        frameless(crate::win::Hwnd::new(hwnd));
        let style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) };
        assert_eq!(style & caption, 0);
        unsafe { SetWindowLongPtrW(hwnd, GWL_STYLE, style | caption) };
        assert_eq!(unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) } & caption, 0, "başlık geri yazılamaz");
        unsafe { DestroyWindow(hwnd) }.unwrap();
    }

    #[test]
    fn accent_color() {
        assert_eq!(abgr([0x0C, 0x0E, 0x14, 0x8C]), 0x8C14_0E0C);
    }
}
