//! Faz 14c-2: UI Automation ile yalnız iki soru: odaktaki / imlecin altındaki öğe şifre alanı mı, basılacak düğmenin adı ne.
//! Salt okur; öğeye dokunmaz. Öğe adı dış içeriktir: yalnız hassas kelime eşleşmesinde kullanılır, kaydedilmez.
//! Her soru kendi kısa ömürlü iş parçacığında sorulur: yanıt vermeyen uygulama araç sunucusunu kilitleyemez.

use std::sync::mpsc;
use std::time::Duration;

use windows::Win32::Foundation::POINT;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, UIA_ButtonControlTypeId, UIA_HyperlinkControlTypeId, UIA_MenuItemControlTypeId,
    UIA_SplitButtonControlTypeId,
};

const ZAMAN_ASIMI: Duration = Duration::from_millis(1500);
/// Düğmenin içindeki yazı/simge öğesinden yukarı en çok bu kadar çıkılır.
const UST_SINIRI: usize = 4;
/// Bundan uzun bağlantı adı düğme değil içerik başlığıdır (video, haber).
const BAGLANTI_EN_COK_KELIME: usize = 3;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Oge {
    pub sifre: bool,
    /// Öğe (ya da yakın üstü) düğme, menü öğesi ya da kısa bağlantıysa adı.
    pub dugme: Option<String>,
}

/// Ekran noktasındaki öğe. Okunamazsa `None`.
pub fn noktada(x: i32, y: i32) -> Option<Oge> {
    sor(Some((x, y)))
}

/// Klavye odağındaki öğe. Okunamazsa `None`.
pub fn odak() -> Option<Oge> {
    sor(None)
}

fn sor(nokta: Option<(i32, i32)>) -> Option<Oge> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("zody-uzaktan-uia".into())
        .spawn(move || unsafe {
            let com = CoInitializeEx(None, COINIT_MULTITHREADED);
            let _ = tx.send(oku(nokta).ok().flatten());
            if com.is_ok() {
                CoUninitialize();
            }
        })
        .ok()?;
    rx.recv_timeout(ZAMAN_ASIMI).ok().flatten()
}

unsafe fn oku(nokta: Option<(i32, i32)>) -> windows::core::Result<Option<Oge>> {
    unsafe {
        let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let oge = match nokta {
            Some((x, y)) => uia.ElementFromPoint(POINT { x, y })?,
            None => uia.GetFocusedElement()?,
        };
        // Kendi penceremiz (ör. ekran çerçevesi) yanıt verdiyse alttaki uygulama okunmamıştır.
        if oge.CurrentProcessId()? as u32 == std::process::id() {
            return Ok(None);
        }
        let sifre = oge.CurrentIsPassword()?.as_bool();
        let yuruyucu = uia.ControlViewWalker()?;
        let mut simdiki: Option<IUIAutomationElement> = Some(oge);
        let mut dugme = None;
        for _ in 0..=UST_SINIRI {
            let Some(e) = simdiki else { break };
            if let Some(ad) = dugme_adi(&e) {
                dugme = Some(ad);
                break;
            }
            simdiki = yuruyucu.GetParentElement(&e).ok();
        }
        Ok(Some(Oge { sifre, dugme }))
    }
}

unsafe fn dugme_adi(e: &IUIAutomationElement) -> Option<String> {
    unsafe {
        let tur = e.CurrentControlType().ok()?;
        let baglanti = tur == UIA_HyperlinkControlTypeId;
        if !(baglanti || tur == UIA_ButtonControlTypeId || tur == UIA_SplitButtonControlTypeId || tur == UIA_MenuItemControlTypeId) {
            return None;
        }
        let ad: String = e.CurrentName().ok()?.to_string().chars().take(80).collect();
        let kisa = !baglanti || ad.split_whitespace().count() <= BAGLANTI_EN_COK_KELIME;
        (kisa && !ad.trim().is_empty()).then_some(ad)
    }
}

#[cfg(test)]
mod tanilama {
    #[test]
    #[ignore = "canlı ekranı okur; elle: UIA_NOKTA=x,y cargo test uia::tanilama -- --ignored --nocapture"]
    fn ogeyi_yaz() {
        if let Ok(n) = std::env::var("UIA_NOKTA") {
            for parca in n.split(';') {
                let mut s = parca.split(',').filter_map(|v| v.trim().parse::<i32>().ok());
                if let (Some(x), Some(y)) = (s.next(), s.next()) {
                    println!("nokta {x},{y}: {:?}", super::noktada(x, y));
                }
            }
        }
        println!("odak: {:?}", super::odak());
    }
}
