//! Gelen aramanın saf durumu: Windows'a dokunmaz, zamanı dışarıdan alır.
//!
//! - Discord çalarken pencere başlığını saniyede bir "Gelen Arama" ile değiştirir; gizliyken de. WhatsApp'ta haber,
//!   penceresinin görünmesidir.
//! - Düğmelere yalnız haberden sonra ve çaldığı sürece bakılır. Başka zaman hiçbir şey çalışmaz.
//! - Tepsideki Discord'un düğmeleri okunamaz: o zaman yalnız "aç" kalır, bitişini başlığın susması söyler.

use serde::Serialize;

use super::model::{App, Op};

/// Çalarken iki bakış arası (ms).
const RECHECK: u64 = 1000;
/// Başlık bu kadar susarsa arama kesilmiştir (bir saniye yanar, bir saniye söner).
const QUIET: u64 = 5000;
/// Haberden sonra düğmeler geç kurulabilir: sıradaki bakışa kadar beklenen süreler.
const RETRY: [u64; 4] = [300, 700, 1500, 3000];
/// Discord'un penceresi ekrandayken düğmesiz kart göstermeden önceki bakış sayısı.
const PATIENCE: usize = 2;
/// Cevaplanan ya da biten aramanın son başlığı kartı geri getirmesin.
const HUSH: u64 = 2500;
/// Haber kaçarsa kart en çok bu kadar kalır.
const LONGEST: u64 = 120_000;

/// Adaya giden gelen arama (src/lib/calls.ts Incoming ile aynı).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Incoming {
    pub app: App,
    /// Arayanın adı; yalnız WhatsApp verir. Kaydedilmez.
    pub name: Option<String>,
    /// `Accept` ve `Reject`; boşsa yalnız uygulama açılabilir.
    pub can: Vec<Op>,
}

/// Uygulamanın pencerelerinde görülen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    /// Kabul ya da ret düğmesi bulundu.
    pub can: Vec<Op>,
    pub name: Option<String>,
    /// Uygulamanın penceresi ekranda.
    pub live: bool,
}

#[derive(Debug)]
pub struct Ring {
    app: App,
    /// "Gelen arama" başlığının son görüldüğü an.
    heard: Option<u64>,
    since: u64,
    shown: Option<Look>,
    tries: usize,
    due: Option<u64>,
    hush: u64,
}

impl Ring {
    pub fn new(app: App) -> Self {
        Ring { app, heard: None, since: 0, shown: None, tries: 0, due: None, hush: 0 }
    }

    /// Discord'un başlığı "gelen arama" oldu.
    pub fn heard(&mut self, now: u64) {
        if now < self.hush {
            return;
        }
        if self.heard.replace(now).is_none() && self.shown.is_none() {
            self.start(now, 0);
        }
    }

    /// Uygulamanın penceresi göründü, gizlendi ya da öne geldi.
    pub fn stirred(&mut self, now: u64) {
        if self.shown.is_some() {
            self.due = Some(now + RETRY[0]);
        } else if self.app == App::Whatsapp && now >= self.hush {
            self.start(now, 100);
        }
    }

    fn start(&mut self, now: u64, after: u64) {
        self.since = now;
        self.tries = 0;
        self.due = Some(now + after);
    }

    pub fn due(&self) -> Option<u64> {
        self.due
    }

    /// Bakış zamanı geldiyse `true`.
    pub fn tick(&mut self, now: u64) -> bool {
        let go = self.due.is_some_and(|due| due <= now);
        if go {
            self.due = None;
        }
        go
    }

    pub fn read(&mut self, look: Look, now: u64) {
        let had = self.shown.as_ref().is_some_and(|s| !s.can.is_empty());
        let heard = self.heard.is_some_and(|at| now < at + QUIET);
        if !look.can.is_empty() && now < self.since + LONGEST {
            self.shown = Some(look);
            self.due = Some(now + RECHECK);
        } else if had && (look.live || !heard) || self.shown.is_some() && !heard || now >= self.since + LONGEST {
            self.end(now);
        } else if heard {
            // Düğmeler okunamıyor: ekrandaki pencerede gecikmiş olabilir, tepsidekinde hiç gelmez.
            if self.shown.is_some() || !look.live || self.tries >= PATIENCE {
                self.shown = Some(look);
                self.due = Some(now + RECHECK);
            } else {
                self.due = Some(now + RETRY[self.tries]);
                self.tries += 1;
            }
        } else {
            self.heard = None;
            self.due = RETRY.get(self.tries).map(|wait| now + wait);
            self.tries += 1;
        }
    }

    /// Cevaplandı, reddedildi ya da kesildi.
    pub fn end(&mut self, now: u64) {
        *self = Ring { hush: now + HUSH, ..Ring::new(self.app) };
    }

    pub fn ringing(&self) -> bool {
        self.shown.is_some()
    }

    pub fn incoming(&self) -> Option<Incoming> {
        let s = self.shown.as_ref()?;
        Some(Incoming { app: self.app, name: s.name.clone(), can: s.can.clone() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn both() -> Look {
        Look { can: vec![Op::Accept, Op::Reject], name: None, live: true }
    }
    fn none(live: bool) -> Look {
        Look { live, ..Default::default() }
    }

    #[test]
    fn discord_shows_the_buttons_and_ends_with_them() {
        let mut r = Ring::new(App::Discord);
        r.heard(1000);
        assert!(r.tick(1000));
        r.read(none(true), 1000);
        assert!(!r.ringing(), "düğmeler gecikti, yarım kart gösterilmez");
        assert!(r.tick(1300));
        r.read(both(), 1300);
        assert_eq!(r.incoming().unwrap().can, [Op::Accept, Op::Reject]);
        r.heard(3000);
        assert!(r.tick(3300));
        r.read(none(true), 3300);
        assert!(!r.ringing());
        r.heard(4000);
        assert_eq!((r.ringing(), r.due()), (false, None), "biten aramanın son başlığı geri getirmez");
        r.heard(9000);
        assert!(r.tick(9000), "yeni arama");
    }

    #[test]
    fn discord_in_the_tray_can_only_be_opened() {
        let mut r = Ring::new(App::Discord);
        r.heard(1000);
        assert!(r.tick(1000));
        r.read(none(false), 1000);
        assert!(r.incoming().unwrap().can.is_empty());
        r.heard(3000);
        for now in [2000, 4000, 7900] {
            r.read(none(false), now);
            assert!(r.ringing(), "{now}");
        }
        r.stirred(7950);
        r.read(both(), 7960);
        assert!(!r.incoming().unwrap().can.is_empty(), "pencere açılınca düğmeler gelir");
        r.read(none(false), 8100);
        assert!(!r.ringing(), "başlık sustu");
    }

    #[test]
    fn whatsapp_window_without_a_call_is_left_alone() {
        let mut r = Ring::new(App::Whatsapp);
        r.stirred(0);
        let mut looks = 0;
        while let Some(due) = r.due() {
            assert!(r.tick(due));
            r.read(none(true), due);
            looks += 1;
        }
        assert_eq!((looks, r.ringing()), (RETRY.len() + 1, false));
        r.stirred(20_000);
        assert!(r.tick(20_100));
        r.read(Look { name: Some("Deniz".into()), ..both() }, 20_100);
        assert_eq!(r.incoming().unwrap().name.as_deref(), Some("Deniz"));
        r.read(none(false), 21_100);
        assert!(!r.ringing());
    }

    #[test]
    fn answered_call_goes_at_once_and_nothing_stays_forever() {
        let mut r = Ring::new(App::Discord);
        r.heard(0);
        r.read(both(), 0);
        r.end(500);
        r.heard(1000);
        assert!(!r.ringing() && r.due().is_none());
        r.heard(10_000);
        r.read(both(), 10_000);
        r.read(both(), 10_000 + LONGEST);
        assert!(!r.ringing());
    }
}
