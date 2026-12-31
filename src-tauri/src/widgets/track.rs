//! Açık çekmecenin fare takibi: imleç üstünde mi, ne zaman kapanır, kapanırken geri dönülürse ne olur. Yalnız karar
//! (saf, testli); imlece ve tuşlara `widgets::watch` bakar.

use std::time::{Duration, Instant};

use super::kind::{Kind, LEAVE_WAIT};
use crate::win::Rect;

/// Fare hiç girmediyse (kısayolla açıldı) bu kadar sonra kapanır.
const NEVER_ENTERED: Duration = Duration::from_secs(4);
/// Açılışın ilk anında Esc ve dışarı tıklama sayılmaz.
const SETTLED: Duration = Duration::from_millis(300);
/// Kapanırken çıkıntıya dönen fare orada bu kadar durunca ray yeniden açılır.
const RETURN: Duration = Duration::from_millis(80);

/// İmleç sayfanın bildirdiği kutulardan birinin üstünde mi. Kutular pencereye göre, fiziksel piksel; ray, kart ve dişli
/// ayrı kutudur, aralarındaki boşluk sayılmaz.
pub fn on_boxes(boxes: &[[i32; 4]], window: Rect, (x, y): (i32, i32)) -> bool {
    boxes.iter().any(|&[left, top, right, bottom]| Rect { left, top, right, bottom }.offset(window.left, window.top).contains(x, y))
}

/// Bir bakışta görülenler.
#[derive(Clone, Copy, Debug, Default)]
pub struct Seen {
    /// İmleç çekmecenin ya da çentiğin üstünde.
    pub inside: bool,
    pub esc: bool,
    /// Sol düğme basılı.
    pub pressed: bool,
    /// Çekmecedeki bir yazı kutusu açık.
    pub typing: bool,
    /// Raydaki kart iğneli.
    pub pinned: bool,
}

/// Bir açılışın izlenmesi.
pub struct Track {
    /// Süreler buradan sayılır.
    opened: Instant,
    /// Fare en az bir kez üstüne geldi.
    entered: bool,
    left: Option<Instant>,
    /// Basılı tutulan Esc başka bir iş için kullanıldı; bırakılana kadar kapatmaz.
    esc_held: bool,
}

impl Track {
    pub fn new(kind: Kind, now: Instant) -> Track {
        // Ray yalnız çentikten açılır: fare açılırken oradaydı.
        Track { opened: now, entered: kind.rail(), left: None, esc_held: false }
    }

    /// Sayfa daha yükleniyor: süreler işlemez.
    pub fn loading(&mut self, now: Instant) {
        self.opened = now;
    }

    /// Düzenleme kipi: hiçbir şey kapatmaz, Esc yalnız düzenlemeyi bitirir (çekmece ikinci Esc'te kapanır).
    pub fn editing(&mut self, esc: bool) {
        (self.entered, self.left) = (true, None);
        self.esc_held |= esc;
    }

    /// Bu bakışta kapanmalı mı.
    pub fn step(&mut self, seen: Seen, now: Instant) -> bool {
        self.esc_held &= seen.esc;
        if seen.inside {
            (self.entered, self.left) = (true, None);
        } else if self.entered {
            self.left.get_or_insert(now);
        }
        // Yazılan kaybolmasın, iğnelenen kart gitmesin: fare çekilince kapanmaz.
        if seen.typing || seen.pinned {
            self.left = None;
        }
        let open = now - self.opened;
        let settled = open > SETTLED;
        self.left.is_some_and(|since| now - since >= LEAVE_WAIT)
            || (!self.entered && open >= NEVER_ENTERED)
            || (settled && seen.esc && !self.esc_held)
            || (settled && seen.pressed && !seen.inside && !seen.pinned)
    }
}

/// Süren bir kapanışın izlenmesi. Kapanan rayı sayfa çentiğin üstünde çizer, fare haberleri çentiğe ulaşmaz; geri dönen
/// fareye bu yüzden buradan bakılır.
pub struct Closing {
    since: Instant,
    /// Kapanış başladığında (Esc) imleç zaten çıkıntının üstündeydi ve hiç ayrılmadı.
    stay: bool,
    back: Option<Instant>,
}

impl Closing {
    pub fn new(on_nub: bool, now: Instant) -> Closing {
        Closing { since: now, stay: on_nub, back: None }
    }

    /// Fare çıkıntıya geri döndü: ray kapanmadan yeniden açılmalı.
    pub fn returned(&mut self, on_nub: bool, now: Instant) -> bool {
        self.stay &= on_nub;
        if !on_nub || self.stay {
            self.back = None;
            return false;
        }
        now - *self.back.get_or_insert(now) >= RETURN
    }

    pub fn stays(&self) -> bool {
        self.stay
    }

    pub fn elapsed(&self, now: Instant) -> Duration {
        now - self.since
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }
    const IN: Seen = Seen { inside: true, esc: false, pressed: false, typing: false, pinned: false };
    const OUT: Seen = Seen { inside: false, ..IN };

    #[test]
    fn rail_card_and_gear_all_count() {
        // Ray 64×248, solunda 200×96 kart, altında dişli; ikinci ekran solda, pencere sağ kenarında.
        let window = Rect { left: -450, top: -200, right: 0, bottom: 1240 };
        let (rail, card, gear) = ([386, 300, 450, 548], [186, 376, 386, 472], [396, 554, 440, 598]);
        let boxes = [rail, card, gear];
        let on = |x, y| on_boxes(&boxes, window, (x, y));
        assert!(on(-1, 200) && on(-64, 200), "ray");
        assert!(on(-65, 200) && on(-264, 271), "kart, raya bitişik");
        assert!(on(-30, 380), "dişli");
        assert!(!on(-265, 200) && !on(-65, 150), "kartın solu ve üstü");
        assert!(!on(-30, 350), "ray ile dişlinin arası");
        assert!(!on(0, 200), "komşu ekran");
        assert!(!on_boxes(&[], window, (-1, 200)), "kutu bildirilmediyse hiçbir yer sayılmaz");
        assert!(!on_boxes(&[rail], window, (-100, 200)), "kart kapanınca yeri sayılmaz");
    }

    #[test]
    fn closes_after_the_mouse_leaves_for_long_enough() {
        for kind in [Kind::Widgets, Kind::Ai] {
            let t = Instant::now();
            let mut track = Track::new(kind, t);
            assert!(!track.step(IN, t));
            let out = t + ms(1000);
            assert!(!track.step(OUT, out) && !track.step(OUT, out + LEAVE_WAIT - ms(1)));
            // Kısa bir çıkış sayılmaz: geri gelince süre baştan başlar.
            assert!(!track.step(IN, out + LEAVE_WAIT));
            let again = out + ms(2000);
            assert!(!track.step(OUT, again) && track.step(OUT, again + LEAVE_WAIT));
        }
    }

    #[test]
    fn only_the_panel_waits_for_a_mouse_that_never_came() {
        let t = Instant::now();
        let mut panel = Track::new(Kind::Widgets, t);
        assert!(!panel.step(OUT, t + ms(3900)) && panel.step(OUT, t + NEVER_ENTERED), "kısayolla açıldı, fare gelmedi");
        // Ray üstüne gelinince açılır; fare o sırada gittiyse 4 saniye durmaz.
        let mut rail = Track::new(Kind::Ai, t);
        assert!(!rail.step(OUT, t + ms(80)) && rail.step(OUT, t + ms(80) + LEAVE_WAIT));
        // Sayfa yüklenirken süre işlemez.
        let mut slow = Track::new(Kind::Widgets, t);
        slow.loading(t + ms(9000));
        assert!(!slow.step(OUT, t + ms(9100)));
    }

    #[test]
    fn escape_and_outside_clicks_close_once_settled() {
        let t = Instant::now();
        let esc = Seen { esc: true, ..IN };
        let click = Seen { pressed: true, ..OUT };
        let mut track = Track::new(Kind::Ai, t);
        assert!(!track.step(esc, t + ms(100)) && !track.step(click, t + ms(200)), "açılışın ilk anı");
        assert!(track.step(esc, t + ms(400)));
        assert!(Track::new(Kind::Ai, t).step(click, t + ms(400)));
        assert!(!Track::new(Kind::Ai, t).step(Seen { pressed: true, ..IN }, t + ms(400)), "içine tıklamak kapatmaz");
    }

    #[test]
    fn a_pinned_card_stays_until_escape_or_unpin() {
        let t = Instant::now();
        let away = Seen { pinned: true, ..OUT };
        let mut track = Track::new(Kind::Ai, t);
        assert!(!track.step(Seen { pinned: true, ..IN }, t + ms(400)));
        assert!(!track.step(away, t + ms(60_000)), "fare gitse de durur");
        assert!(!track.step(Seen { pressed: true, ..away }, t + ms(61_000)), "başka yere tıklansa da durur");
        assert!(track.step(Seen { esc: true, ..away }, t + ms(62_000)));
        // İğne kalkınca bekleme baştan başlar.
        let mut track = Track::new(Kind::Ai, t);
        assert!(!track.step(away, t + ms(9000)) && !track.step(OUT, t + ms(9080)));
        assert!(track.step(OUT, t + ms(9080) + LEAVE_WAIT));
    }

    #[test]
    fn typing_and_editing_keep_it_open() {
        let t = Instant::now();
        let mut track = Track::new(Kind::Widgets, t);
        assert!(!track.step(IN, t) && !track.step(Seen { typing: true, ..OUT }, t + ms(9000)));
        // Düzenlemeyi bitiren Esc basılı kaldıkça çekmeceyi kapatmaz, ikinci basış kapatır.
        let esc = Seen { esc: true, ..IN };
        track.editing(true);
        assert!(!track.step(esc, t + ms(9100)) && !track.step(IN, t + ms(9200)));
        assert!(track.step(esc, t + ms(9300)));
    }

    #[test]
    fn coming_back_reopens_a_closing_rail_but_escape_does_not() {
        let t = Instant::now();
        // Fare gitti, kapanırken döndü.
        let mut closing = Closing::new(false, t);
        assert!(!closing.returned(false, t + ms(80)));
        assert!(!closing.returned(true, t + ms(160)) && closing.returned(true, t + ms(160) + RETURN));
        // Üstünden geçip giden fare açmaz.
        let mut closing = Closing::new(false, t);
        assert!(!closing.returned(true, t + ms(80)) && !closing.returned(false, t + ms(160)) && !closing.returned(true, t + ms(240)));
        // Esc: imleç çıkıntının üstünde duruyor; ayrılıp dönerse açılır.
        let mut closing = Closing::new(true, t);
        assert!(!closing.returned(true, t + ms(800)) && closing.stays());
        assert!(!closing.returned(false, t + ms(880)) && !closing.stays());
        assert!(!closing.returned(true, t + ms(960)) && closing.returned(true, t + ms(1040)));
        assert_eq!(closing.elapsed(t + ms(1040)), ms(1040));
    }
}
