//! Adanın buzlu cam zemini (Sekmeler teması, ada camı).
//!
//! Windows bulanıklığı (accent) bu pencerede pencere bölgesini yok sayıyor: canlı denendi, bölge ne olursa olsun
//! bütün 740 × 460 pencereyi boyayıp adanın dışında kare bir çerçeve bırakıyordu. Bu yüzden cam DWM'den gelmez:
//! ada açılmaya başlarken (bölge daha küçük çentikken) pencerenin arkasındaki ekran küçük bir örnek olarak alınır,
//! arayüz onu CSS ile bulanıklaştırıp adanın kendi şeklinin içine çizer. Şekle tam uyar, açılışta siyah görünmez;
//! arkada uygulama varsa cam onun rengini kendiliğinden alır. Örnek ada açıkken yenilenmez (ada onu örterdi).

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;

/// Örnek bu oranda küçültülür: bulanıklaşacağı için ayrıntı gerekmez, arayüze giden veri küçük kalır.
const DOWN: i32 = 8;

/// Küçültülmüş ekran örneği (RGBA, satır satır).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Shot {
    pub w: u32,
    pub h: u32,
    /// Her açılışta bir artar: arayüz eski örneği yeniden çizmesin.
    pub seq: u32,
    pub rgba: Vec<u8>,
}

/// Cam bu temada seçili mi (arayüz bildirir). Kapalıyken açılışta ekran okunmaz.
static ON: AtomicBool = AtomicBool::new(false);
static SHOT: Mutex<Option<Shot>> = Mutex::new(None);

/// BGRA pikselleri `down` × `down` kutularının ortalamasıyla küçültür, RGBA döner (saf, testli).
pub fn downscale(px: &[u32], w: i32, h: i32, down: i32) -> (u32, u32, Vec<u8>) {
    let (ow, oh) = ((w / down).max(1), (h / down).max(1));
    let mut out = Vec::with_capacity((ow * oh * 4) as usize);
    for oy in 0..oh {
        for ox in 0..ow {
            let (mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32);
            for y in (oy * down)..((oy + 1) * down).min(h) {
                for x in (ox * down)..((ox + 1) * down).min(w) {
                    let p = px[(y * w + x) as usize];
                    r += (p >> 16) & 0xFF;
                    g += (p >> 8) & 0xFF;
                    b += p & 0xFF;
                    n += 1;
                }
            }
            let n = n.max(1);
            out.extend_from_slice(&[(r / n) as u8, (g / n) as u8, (b / n) as u8, 255]);
        }
    }
    (ow as u32, oh as u32, out)
}

/// `island_update` ada kapalıyken açılmaya başladığında, bölge büyümeden önce çağırır.
pub fn capture(hwnd: crate::win::Hwnd) {
    if !ON.load(Ordering::Relaxed) {
        return;
    }
    let Some(r) = crate::win::window_rect(hwnd) else { return };
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 {
        return;
    }
    let Some(px) = sample_behind(hwnd, r.left, r.top, w, h) else { return };
    let (sw, sh, rgba) = downscale(&px, w, h, DOWN);
    let mut slot = SHOT.lock().unwrap_or_else(|p| p.into_inner());
    // Arka plan değişmediyse sıra numarası da değişmez: arayüz yeniden çizmez (çentikte ara sıra yenileme).
    if slot.as_ref().is_some_and(|s| s.w == sw && s.h == sh && s.rgba == rgba) {
        return;
    }
    let seq = slot.as_ref().map_or(1, |s| s.seq.wrapping_add(1));
    *slot = Some(Shot { w: sw, h: sh, seq, rgba });
}

/// Ekranı adanın kendisi olmadan okur: okuma süresince pencere ekran yakalamasından çıkarılır
/// (`WDA_EXCLUDEFROMCAPTURE`; ekranda görünmeye devam eder), sonra geri alınır. Böylece çentik ve mini pencere
/// açıkken de arkalarındaki gerçek ekran alınır; kullanıcının ekran görüntülerinde ada yine görünür.
fn sample_behind(hwnd: crate::win::Hwnd, x: i32, y: i32, w: i32, h: i32) -> Option<Vec<u32>> {
    use windows::Win32::Graphics::Dwm::DwmFlush;
    use windows::Win32::UI::WindowsAndMessaging::{SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE};
    // SAFETY: yalnız kendi penceremizin görüntü yakınlığı değişir; her yolda eski hâline döner.
    unsafe {
        let hidden = SetWindowDisplayAffinity(hwnd.raw(), WDA_EXCLUDEFROMCAPTURE).is_ok();
        if hidden {
            let _ = DwmFlush();
        }
        let px = crate::backdrop::sample(x, y, w, h);
        if hidden {
            let _ = SetWindowDisplayAffinity(hwnd.raw(), WDA_NONE);
        }
        px
    }
}

/// Camı bu temada aç ya da kapat (Görünüm › Ada zemini ve tema). Kapatınca eski örnek bırakılır.
#[tauri::command]
pub fn island_glass(on: bool) {
    ON.store(on, Ordering::Relaxed);
    if !on {
        *SHOT.lock().unwrap_or_else(|p| p.into_inner()) = None;
    }
}

/// Son açılıştaki örnek; `after` ile aynı ya da daha eskiyse boş (yeniden gönderilmez). `fresh`: ada kapalıyken
/// (çentik, mini pencere) örnek şimdi yeniden alınır; arka plan değişmediyse yine boş döner.
#[tauri::command]
pub fn island_shot(shared: tauri::State<'_, crate::island::Shared>, after: u32, fresh: Option<bool>) -> Option<Shot> {
    if fresh == Some(true)
        && let Some(hwnd) = shared.with(|s| s.hwnd)
    {
        capture(hwnd);
    }
    SHOT.lock().unwrap_or_else(|p| p.into_inner()).as_ref().filter(|s| s.seq != after).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downscale_averages_boxes_into_rgba() {
        // 4×2 BGRA: sol 2×2 kırmızı ve siyah karışık, sağ 2×2 mavi.
        let red = 0x00FF_0000;
        let blue = 0x0000_00FF;
        let px = [red, 0, blue, blue, 0, red, blue, blue];
        let (w, h, rgba) = downscale(&px, 4, 2, 2);
        assert_eq!((w, h), (2, 1));
        assert_eq!(rgba, vec![127, 0, 0, 255, 0, 0, 255, 255]);
    }

    #[test]
    fn downscale_never_empty() {
        let (w, h, rgba) = downscale(&[0x0010_2030], 1, 1, 8);
        assert_eq!((w, h), (1, 1));
        assert_eq!(rgba, vec![0x10, 0x20, 0x30, 255]);
    }
}
