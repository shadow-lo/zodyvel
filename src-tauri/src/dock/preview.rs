//! Dock önizlemesi (deneme): simgenin üstüne gelince pencerenin **canlı** görüntüsü. DWM küçük resmi
//! (`DwmRegisterThumbnail`) kullanılır: görüntüyü kopyalamayız, DWM hedef pencerenin verilen dikdörtgenine kendisi
//! çizer, kaynak pencere değiştikçe kendiliğinden güncellenir (yoklama yok, CPU maliyeti yok).
//!
//! Kurallar (DWM): hedef **bizim süreçte üst düzey** pencere olmalı; çocuk pencereye kaydedilemez. Görüntü hedefin
//! içeriğinin (çocuk pencereler dahil) **üstüne** bindirilir; dikdörtgen hedefin istemci alanına göre fiziksel
//! pikseldir. Kaynak küçültülmüşse DWM son çizilen kareyi gösterir (bkz. `#[ignore]` deneme `live_thumbnail`).
//!
//! Hedef, arayüzün çizdiği önizleme kartı (ayrı küçük Tauri penceresi, `peek.rs`); Svelte kartın çerçevesini ve
//! başlığını çizer, görüntü yuvalarının yerini bildirir, `peek` her yuvaya `Thumb` kaydeder (kart yan yana dizimi
//! arayüzde).

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION, DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE,
    DwmQueryThumbnailSourceSize, DwmRegisterThumbnail, DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
};

use crate::win::{Hwnd, Rect};

/// Bir pencerenin canlı küçük resmi. Düşünce (`Drop`) DWM kaydı silinir, görüntü kaybolur.
pub struct Thumb {
    id: isize,
    source: u64,
    opacity: u8,
}

impl Thumb {
    /// `source` penceresinin görüntüsünü `dest` penceresinin `slot` dikdörtgenine (istemci alanına göre, fiziksel
    /// piksel) en-boy oranını koruyarak çizer. Kaynak yoksa ya da hedef üst düzey değilse `None`.
    pub fn show(dest: Hwnd, source: u64, slot: Rect, opacity: u8) -> Option<Thumb> {
        let id = unsafe { DwmRegisterThumbnail(dest.raw(), HWND(source as isize as *mut _)) }.ok()?;
        let thumb = Thumb { id, source, opacity };
        thumb.place(slot, opacity, true).then_some(thumb)
    }

    pub fn source(&self) -> u64 {
        self.source
    }

    /// Kaynağın DWM'deki boyutu (küçültülmüş pencerede de son boyutu verir).
    pub fn source_size(&self) -> Option<(i32, i32)> {
        let size = unsafe { DwmQueryThumbnailSourceSize(self.id) }.ok()?;
        (size.cx > 0 && size.cy > 0).then_some((size.cx, size.cy))
    }

    /// Yuvayı taşır/boyutlandırır (kart kaydı, hedef pencere büyüdü vb.).
    pub fn move_to(&self, slot: Rect) -> bool {
        self.place(slot, self.opacity, true)
    }

    /// Kaydı silmeden gizler/gösterir (hızlı simgeden simgeye geçişte yeniden kayıt gerekmez).
    pub fn set_visible(&self, visible: bool) -> bool {
        let props = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_VISIBLE, fVisible: visible.into(), ..Default::default() };
        unsafe { DwmUpdateThumbnailProperties(self.id, &props) }.is_ok()
    }

    pub fn hide(self) {}

    fn place(&self, slot: Rect, opacity: u8, visible: bool) -> bool {
        let target = match self.source_size() {
            Some(size) => fit(size, slot),
            None => slot,
        };
        let props = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_OPACITY | DWM_TNP_VISIBLE | DWM_TNP_SOURCECLIENTAREAONLY,
            rcDestination: RECT { left: target.left, top: target.top, right: target.right, bottom: target.bottom },
            opacity,
            fVisible: visible.into(),
            // Çerçeve ve gölge dahil tüm pencere: Windows çubuğunun önizlemesi gibi.
            fSourceClientAreaOnly: false.into(),
            ..Default::default()
        };
        unsafe { DwmUpdateThumbnailProperties(self.id, &props) }.is_ok()
    }
}

impl Drop for Thumb {
    fn drop(&mut self) {
        unsafe {
            let _ = DwmUnregisterThumbnail(self.id);
        }
    }
}

/// `size` boyutlu görüntüyü `slot` içine en-boy oranını koruyarak sığdırır ve ortalar (saf, testli). Kaynak yuvadan
/// küçükse büyütülmez.
pub fn fit(size: (i32, i32), slot: Rect) -> Rect {
    let (sw, sh) = (f64::from(size.0.max(1)), f64::from(size.1.max(1)));
    let (w, h) = (f64::from((slot.right - slot.left).max(0)), f64::from((slot.bottom - slot.top).max(0)));
    let scale = (w / sw).min(h / sh).min(1.0);
    let (fw, fh) = ((sw * scale).round() as i32, (sh * scale).round() as i32);
    let left = slot.left + ((w as i32 - fw) / 2);
    let top = slot.top + ((h as i32 - fh) / 2);
    Rect { left, top, right: left + fw, bottom: top + fh }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect { left, top, right, bottom }
    }

    #[test]
    fn fit_keeps_aspect() {
        // 1920×1080 → 200×200 yuvaya: 200×113, dikeyde ortada.
        assert_eq!(fit((1920, 1080), r(0, 0, 200, 200)), r(0, 43, 200, 156));
        // Uzun pencere: yükseklik sınırlar.
        assert_eq!(fit((500, 1000), r(10, 10, 210, 110)), r(85, 10, 135, 110));
    }

    #[test]
    fn fit_never_upscales() {
        assert_eq!(fit((100, 50), r(0, 0, 300, 300)), r(100, 125, 200, 175));
        // Boş boyutlar çökertmez.
        assert_eq!(fit((0, 0), r(0, 0, 0, 0)), r(0, 0, 0, 0));
    }

    /// Gerçek DWM denemesi: kendi iki penceremiz. Kaynak mavi; hedef kırmızı ve tamamını yeşil bir **çocuk** pencere
    /// kaplıyor (WebView2'nin çocuk HWND'si gibi). Ekrandan piksel okunur: mavi görünürse küçük resim çocuğun
    /// üstünde çiziliyor demektir. Sonra kaynak küçültülür, yine bakılır.
    /// `cargo test --lib dock::preview -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_thumbnail() {
        use windows::Win32::Graphics::Dwm::DwmFlush;
        use windows::Win32::Graphics::Gdi::{CreateSolidBrush, GetDC, GetPixel, HBRUSH, ReleaseDC};
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, RegisterClassW, SW_MINIMIZE,
            ShowWindow, TranslateMessage, WINDOW_EX_STYLE, WNDCLASSW, WS_CHILD, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
        };
        use windows::core::{PCWSTR, w};

        unsafe extern "system" fn proc(h: HWND, m: u32, wp: windows::Win32::Foundation::WPARAM, lp: windows::Win32::Foundation::LPARAM) -> windows::Win32::Foundation::LRESULT {
            unsafe { DefWindowProcW(h, m, wp, lp) }
        }
        unsafe fn class(name: PCWSTR, rgb: u32) {
            let module = unsafe { GetModuleHandleW(None) }.unwrap_or_default();
            let wc = WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: module.into(),
                lpszClassName: name,
                hbrBackground: HBRUSH(unsafe { CreateSolidBrush(windows::Win32::Foundation::COLORREF(rgb)) }.0),
                ..Default::default()
            };
            unsafe { RegisterClassW(&wc) };
        }
        fn pump(ms: u64) {
            let end = std::time::Instant::now() + std::time::Duration::from_millis(ms);
            while std::time::Instant::now() < end {
                let mut msg = MSG::default();
                unsafe {
                    while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                    let _ = DwmFlush();
                }
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
        }
        fn pixel(x: i32, y: i32) -> u32 {
            unsafe {
                let dc = GetDC(None);
                let c = GetPixel(dc, x, y).0;
                ReleaseDC(None, dc);
                c
            }
        }
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            // COLORREF = 0x00BBGGRR
            class(w!("ZvPrevSrc"), 0x00FF0000); // mavi
            class(w!("ZvPrevDst"), 0x000000FF); // kırmızı
            class(w!("ZvPrevKid"), 0x0000FF00); // yeşil
            let ex = WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
            let src = CreateWindowExW(ex, w!("ZvPrevSrc"), w!("kaynak"), WS_POPUP | WS_VISIBLE, 100, 100, 400, 300, None, None, None, None).unwrap();
            let dst = CreateWindowExW(ex, w!("ZvPrevDst"), w!("hedef"), WS_POPUP | WS_VISIBLE, 600, 100, 400, 300, None, None, None, None).unwrap();
            let kid = CreateWindowExW(WINDOW_EX_STYLE(0), w!("ZvPrevKid"), w!(""), WS_CHILD | WS_VISIBLE, 0, 0, 400, 300, Some(dst), None, None, None).unwrap();
            pump(300);
            let before = pixel(800, 250);

            let child_reg = DwmRegisterThumbnail(kid, src);
            eprintln!("çocuk pencereye kayıt: {:?}", child_reg.as_ref().map(|_| "başarılı").map_err(|e| e.code()));
            if let Ok(id) = child_reg {
                let _ = DwmUnregisterThumbnail(id);
            }

            let thumb = Thumb::show(Hwnd::new(dst), src.0 as u64, r(0, 0, 400, 300), 255).expect("kayıt");
            pump(300);
            let over_child = pixel(800, 250);
            eprintln!("kaynak boyutu: {:?}", thumb.source_size());
            eprintln!("önce {before:06X}, küçük resimle {over_child:06X} (mavi=FF0000, yeşil=00FF00)");

            let _ = ShowWindow(src, SW_MINIMIZE);
            pump(500);
            let minimized = pixel(800, 250);
            eprintln!("küçültülmüş kaynak: boyut {:?}, piksel {minimized:06X}", thumb.source_size());

            thumb.hide();
            pump(200);
            let after = pixel(800, 250);
            eprintln!("kayıt silindi: piksel {after:06X}");

            let _ = DestroyWindow(src);
            let _ = DestroyWindow(dst);
            assert_eq!(before, 0x0000FF00, "çocuk pencere hedefi kaplamalı");
            assert_eq!(over_child, 0x00FF0000, "küçük resim çocuk pencerenin üstünde çizilmeli");
        }
    }
}
