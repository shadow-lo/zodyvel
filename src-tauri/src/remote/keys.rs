//! Faz 14a: Uzaktan Kontrol'ün saf yardımcıları (Windows/Tauri yok; `cargo test` ile sınanır):
//! tuş adı ayrıştırma, ekran görüntüsü ↔ gerçek ekran koordinatı dönüşümü, base64.

/// Tek tuş: sanal tuş kodu + genişletilmiş tuş mu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tus {
    pub vk: u16,
    pub uzanti: bool,
}

pub const VK_SHIFT: u16 = 0x10;
pub const VK_CONTROL: u16 = 0x11;
pub const VK_MENU: u16 = 0x12;

fn adlandirilmis(ad: &str) -> Option<Tus> {
    let (vk, uzanti) = match ad {
        "enter" | "return" => (0x0D, false),
        "esc" | "escape" => (0x1B, false),
        "tab" => (0x09, false),
        "space" | "bosluk" => (0x20, false),
        "backspace" => (0x08, false),
        "delete" | "del" => (0x2E, true),
        "home" => (0x24, true),
        "end" => (0x23, true),
        "pageup" => (0x21, true),
        "pagedown" => (0x22, true),
        "left" => (0x25, true),
        "up" => (0x26, true),
        "right" => (0x27, true),
        "down" => (0x28, true),
        _ => return None,
    };
    Some(Tus { vk, uzanti })
}

fn ana_tus(ad: &str) -> Option<Tus> {
    if let Some(t) = adlandirilmis(ad) {
        return Some(t);
    }
    let mut c = ad.chars();
    let (ilk, kalan) = (c.next()?, c.as_str());
    match (ilk, kalan) {
        (h @ 'a'..='z', "") => Some(Tus { vk: h.to_ascii_uppercase() as u16, uzanti: false }),
        (d @ '0'..='9', "") => Some(Tus { vk: d as u16, uzanti: false }),
        ('f', n) => n.parse::<u16>().ok().filter(|n| (1..=12).contains(n)).map(|n| Tus { vk: 0x6F + n, uzanti: false }),
        _ => None,
    }
}

/// "ctrl+shift+t" → [ctrl, shift, t] (önce düzenleyiciler, sonda ana tuş). Win tuşu, Alt+F4 ve her Ctrl+Alt
/// birleşimi (Ctrl+Alt+Del, Zodyvel kısayolları) reddedilir.
pub fn ayristir(girdi: &str) -> Result<Vec<Tus>, String> {
    let kucuk = girdi.trim().to_lowercase();
    if kucuk.is_empty() || kucuk.len() > 40 {
        return Err("Tuş boş ya da çok uzun.".into());
    }
    let (mut ctrl, mut shift, mut alt) = (false, false, false);
    let mut ana = None;
    for parca in kucuk.split('+').map(str::trim) {
        match parca {
            "ctrl" | "control" => ctrl = true,
            "shift" => shift = true,
            "alt" => alt = true,
            "win" | "windows" | "meta" | "cmd" | "super" => return Err("Windows tuşu kullanılamaz.".into()),
            p => {
                if ana.is_some() {
                    return Err("Tek ana tuş verilebilir (örn. ctrl+l).".into());
                }
                ana = Some((p, ana_tus(p).ok_or_else(|| format!("Bilinmeyen tuş: {p}"))?));
            }
        }
    }
    let (ad, ana) = ana.ok_or("Ana tuş yok.")?;
    if alt && ad == "f4" {
        return Err("Alt+F4 kullanılamaz.".into());
    }
    if ctrl && alt {
        return Err("Ctrl+Alt birleşimleri kullanılamaz (Zodyvel kısayolları).".into());
    }
    // W3: Ctrl+Esc Başlat menüsünü, Ctrl+Shift+Esc Görev Yöneticisi'ni açar.
    if ctrl && matches!(ad, "esc" | "escape") {
        return Err("Ctrl+Esc ve Ctrl+Shift+Esc kullanılamaz.".into());
    }
    let silme = (ad == "delete" || ad == "del") && shift;
    if (ctrl && matches!(ad, "v" | "x" | "c" | "s" | "o" | "p")) || silme {
        return Err("Pano/kaydet/yazdır/silme kısayolları kullanılamaz.".into());
    }
    let mut tuslar = Vec::new();
    for (var, vk) in [(ctrl, VK_CONTROL), (shift, VK_SHIFT), (alt, VK_MENU)] {
        if var {
            tuslar.push(Tus { vk, uzanti: false });
        }
    }
    tuslar.push(ana);
    Ok(tuslar)
}

/// Yazı üreten tuş mu (harf, rakam, boşluk; Ctrl'siz). Gezinme, Enter, Esc, F tuşları ve Ctrl kısayolları değil.
pub fn karakter_tusu(tuslar: &[Tus]) -> bool {
    let ctrl = tuslar.iter().any(|t| t.vk == VK_CONTROL);
    matches!(tuslar.last(), Some(t) if !ctrl && (t.vk == 0x20 || (0x30..=0x5A).contains(&t.vk)))
}

/// Ekran görüntüsünün ölçeği: model görüntü pikseli verir, gerçek ekran pikseline çevrilir.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Olcek {
    pub ekran_w: i32,
    pub ekran_h: i32,
    pub goruntu_w: i32,
    pub goruntu_h: i32,
}

impl Olcek {
    /// Görüntü koordinatı → ekran piksel koordinatı. Görüntü dışı reddedilir.
    pub fn ekrana(&self, x: i64, y: i64) -> Result<(i32, i32), String> {
        if x < 0 || y < 0 || x >= i64::from(self.goruntu_w) || y >= i64::from(self.goruntu_h) {
            return Err(format!("Koordinat görüntünün dışında (0..{} x 0..{}).", self.goruntu_w - 1, self.goruntu_h - 1));
        }
        let e = |v: i64, g: i32, ek: i32| (((v * 2 + 1) * i64::from(ek)) / (i64::from(g) * 2)) as i32;
        Ok((e(x, self.goruntu_w, self.ekran_w), e(y, self.goruntu_h, self.ekran_h)))
    }
}

/// Mutlak fare koordinatı: ekran pikseli → SendInput'un 0..65535 aralığı.
pub fn mutlak(x: i32, y: i32, ekran_w: i32, ekran_h: i32) -> (i32, i32) {
    let f = |v: i32, n: i32| ((i64::from(v) * 65535 + i64::from(n.max(2) - 1) / 2) / i64::from(n.max(2) - 1)).clamp(0, 65535) as i32;
    (f(x, ekran_w), f(y, ekran_h))
}

/// Görüntü boyutu: genişlik `en_cok`'u aşmaz, oran korunur, küçültme tam sayı bölenle yapılabilsin diye en az 1.
pub fn kucult_boyut(w: i32, h: i32, en_cok: i32) -> (i32, i32) {
    if w <= en_cok {
        return (w, h);
    }
    (en_cok, ((i64::from(h) * i64::from(en_cok) / i64::from(w)) as i32).max(1))
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Standart base64 (dolgulu).
pub fn base64(bayt: &[u8]) -> String {
    let mut s = String::with_capacity(bayt.len().div_ceil(3) * 4);
    for k in bayt.chunks(3) {
        let n = (u32::from(k[0]) << 16) | (u32::from(*k.get(1).unwrap_or(&0)) << 8) | u32::from(*k.get(2).unwrap_or(&0));
        s.push(B64[(n >> 18) as usize & 63] as char);
        s.push(B64[(n >> 12) as usize & 63] as char);
        s.push(if k.len() > 1 { B64[(n >> 6) as usize & 63] as char } else { '=' });
        s.push(if k.len() > 2 { B64[n as usize & 63] as char } else { '=' });
    }
    s
}

// ---------------------------------------------------------------- ekran karartma (14c M1)

/// Ekran koordinatında dikdörtgen: `sol/ust` dahil, `sag/alt` hariç.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dikdortgen {
    pub sol: i32,
    pub ust: i32,
    pub sag: i32,
    pub alt: i32,
}

impl Dikdortgen {
    /// Ekran sınırlarına (0..w, 0..h) kırpar; boş kalırsa `None`.
    pub fn kirp(self, w: i32, h: i32) -> Option<Self> {
        let k = Self { sol: self.sol.max(0), ust: self.ust.max(0), sag: self.sag.min(w), alt: self.alt.min(h) };
        (k.sol < k.sag && k.ust < k.alt).then_some(k)
    }
}

/// Görünür bir üst düzey pencere: uygulama adı + ekran dikdörtgeni.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PencereKutusu {
    pub exe: String,
    pub kutu: Dikdortgen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Boya {
    /// İzinli olmayan pencere: siyaha boya.
    Kara,
    /// İzinli pencere: özgün görüntüyü geri yükle (üstündeki alttakini örtmesin diye alttan üste sırayla).
    Geri,
}

/// `ustten_alta` pencereler (EnumWindows sırası) için boyama planı, alttan üste: izinli olmayan karartılır,
/// izinli olan özgün görüntüyle geri yüklenir; Zodyvel'in kendi pencereleri (çerçeve/ada) olduğu gibi kalır.
pub fn boyama_plani(ustten_alta: &[PencereKutusu], izinli: &[String], w: i32, h: i32) -> Vec<(Dikdortgen, Boya)> {
    ustten_alta
        .iter()
        .rev()
        .filter(|p| p.exe != "zodyvel")
        .filter_map(|p| {
            let k = p.kutu.kirp(w, h)?;
            Some((k, if izinli.contains(&p.exe) { Boya::Geri } else { Boya::Kara }))
        })
        .collect()
}

/// BGRA tamponuna planı uygular (satır uzunluğu `w * 4`). `Geri` için tamponun başlangıç kopyası kullanılır.
pub fn boya_uygula(bgra: &mut [u8], w: i32, h: i32, plan: &[(Dikdortgen, Boya)]) {
    if plan.is_empty() || bgra.len() < (w as usize) * (h as usize) * 4 {
        return;
    }
    let orig = plan.iter().any(|(_, b)| *b == Boya::Geri).then(|| bgra.to_vec());
    for (k, boya) in plan {
        for y in k.ust..k.alt {
            let (bas, son) = ((y as usize * w as usize + k.sol as usize) * 4, (y as usize * w as usize + k.sag as usize) * 4);
            match (boya, &orig) {
                (Boya::Geri, Some(o)) => bgra[bas..son].copy_from_slice(&o[bas..son]),
                _ => bgra[bas..son].fill(0), // alfa kanalı sonraki RGB dönüşümde yok sayılır
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kutu(exe: &str, sol: i32, ust: i32, sag: i32, alt: i32) -> PencereKutusu {
        PencereKutusu { exe: exe.into(), kutu: Dikdortgen { sol, ust, sag, alt } }
    }

    #[test]
    fn karartma_plani_alttan_uste_ve_kirpilir() {
        // Üstten alta: chrome (üstte), discord (altta, ekrandan taşıyor), zodyvel.
        let liste = [kutu("chrome", 0, 0, 2, 2), kutu("zodyvel", 0, 0, 4, 1), kutu("discord", -5, -5, 100, 100)];
        let plan = boyama_plani(&liste, &["chrome".into()], 4, 4);
        assert_eq!(plan.len(), 2, "zodyvel plana girmez");
        assert_eq!(plan[0], (Dikdortgen { sol: 0, ust: 0, sag: 4, alt: 4 }, Boya::Kara), "alttaki önce, ekrana kırpılmış");
        assert_eq!(plan[1].1, Boya::Geri);
        assert!(kutu("x", 5, 5, 9, 9).kutu.kirp(4, 4).is_none());
    }

    #[test]
    fn karartma_uygular_ve_izinliyi_geri_yukler() {
        let (w, h) = (4, 4);
        let mut b: Vec<u8> = (0..(w * h * 4) as usize).map(|i| (i % 250 + 1) as u8).collect();
        let orig = b.clone();
        let liste = [kutu("chrome", 1, 1, 3, 3), kutu("discord", 0, 0, 4, 4)];
        boya_uygula(&mut b, w, h, &boyama_plani(&liste, &["chrome".into()], w, h));
        let px = |t: &[u8], x: usize, y: usize| t[(y * 4 + x) * 4..(y * 4 + x) * 4 + 4].to_vec();
        assert_eq!(px(&b, 0, 0), [0, 0, 0, 0], "izinsiz karardı");
        assert_eq!(px(&b, 3, 3), [0, 0, 0, 0]);
        assert_eq!(px(&b, 1, 1), px(&orig, 1, 1), "izinli pencere özgün kaldı");
        assert_eq!(px(&b, 2, 2), px(&orig, 2, 2));
    }

    #[test]
    fn tus_ayristirma() {
        let t = ayristir("Ctrl+Shift+T").unwrap();
        assert_eq!(t.iter().map(|x| x.vk).collect::<Vec<_>>(), [VK_CONTROL, VK_SHIFT, 0x54]);
        assert_eq!(ayristir("enter").unwrap(), [Tus { vk: 0x0D, uzanti: false }]);
        assert_eq!(ayristir("F11").unwrap()[0].vk, 0x7A);
        assert_eq!(ayristir("f1").unwrap()[0].vk, 0x70);
        assert_eq!(ayristir("right").unwrap()[0], Tus { vk: 0x27, uzanti: true });
        assert_eq!(ayristir("5").unwrap()[0].vk, 0x35);
    }

    #[test]
    fn yasak_tuslar_reddedilir() {
        for y in ["win+r", "meta", "alt+f4", "ctrl+alt+delete", "ctrl+alt+z", "ctrl+alt+enter", "ctrl+alt+x", "alt+ctrl+backspace", "ctrl+shift+alt+m", "", "f13", "ctrl", "a+b", "ctrl+bilinmeyen", "ctrl+"] {
            assert!(ayristir(y).is_err(), "{y}");
        }
        for y in ["ctrl+v", "ctrl+shift+v", "ctrl+x", "ctrl+c", "ctrl+s", "ctrl+o", "ctrl+p", "ctrl+shift+delete", "ctrl+shift+del", "shift+delete"] {
            assert!(ayristir(y).is_err(), "{y}");
        }
        for s in ["ctrl+a", "ctrl+l", "ctrl+f", "ctrl+t", "alt+left", "f11", "delete", "ctrl+z"] {
            assert!(ayristir(s).is_ok(), "{s}");
        }
        assert!(ayristir("ctrl+z").is_ok(), "Ctrl+Z serbest");
        assert!(ayristir("ctrl+esc").is_err() && ayristir("ctrl+shift+esc").is_err() && ayristir("esc").is_ok());
        let k = |x: &str| karakter_tusu(&ayristir(x).unwrap());
        assert!(k("a") && k("shift+p") && k("5") && k("space"));
        assert!(!k("enter") && !k("ctrl+l") && !k("tab") && !k("f5") && !k("left") && !k("backspace"));
        assert!(ayristir("alt+left").is_ok());
    }

    #[test]
    fn koordinat_olcegi_ve_sinirlar() {
        let o = Olcek { ekran_w: 2560, ekran_h: 1440, goruntu_w: 1280, goruntu_h: 720 };
        assert_eq!(o.ekrana(0, 0), Ok((1, 1)));
        assert_eq!(o.ekrana(640, 360), Ok((1281, 721)));
        let (x, y) = o.ekrana(1279, 719).unwrap();
        assert!(x < 2560 && y < 1440);
        assert!(o.ekrana(1280, 0).is_err() && o.ekrana(-1, 5).is_err() && o.ekrana(5, 720).is_err());
        let bir = Olcek { ekran_w: 1920, ekran_h: 1080, goruntu_w: 1920, goruntu_h: 1080 };
        assert_eq!(bir.ekrana(100, 200), Ok((100, 200)));
    }

    #[test]
    fn mutlak_aralik() {
        assert_eq!(mutlak(0, 0, 1920, 1080), (0, 0));
        assert_eq!(mutlak(1919, 1079, 1920, 1080), (65535, 65535));
        let (x, _) = mutlak(960, 0, 1920, 1080);
        assert!((32000..33500).contains(&x));
    }

    #[test]
    fn kucultme_ve_base64() {
        assert_eq!(kucult_boyut(2560, 1440, 1280), (1280, 720));
        assert_eq!(kucult_boyut(1024, 768, 1280), (1024, 768));
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }
}
