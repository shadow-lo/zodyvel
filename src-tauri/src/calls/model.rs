//! Aramanın saf durumu: Windows'a dokunmaz, zamanı dışarıdan alır.
//!
//! - Arama = uygulama mikrofonu kullanıyor **ve** arama düğmeleri görünüyor. Mikrofon tek başına ses kaydı ya da
//!   mikrofon denemesi olabilir.
//! - Düğmeler geç gelebilir: sınırlı sayıda, seyrekleşerek yeniden bakılır; sonra yalnız yeni bir pencere olayında.
//! - Mikrofonun açık olduğu yalnız kesinken söylenir. Discord küçükken okunan durum bir basış geriden gelir: pencere
//!   görünmüyorsa ya da basıştan sonra beklenen değer gelmediyse okunana güvenilmez.
//! - Discord görünmüyorken görünürken okunan son durum hatırlanır, adadan basınca çevrilir ve `sure: false` ile gider:
//!   uygulamanın içinden ya da kısayoluyla yapılan değişiklik hep fark edilemez. Kuşku doğarsa "bilinmiyor"a düşer.
//! - Discord tepsiye inince ağacı boşalır: arama sürer, son durum hatırlanır, düğmelere görev çubuğu yoluyla basılır.

use serde::{Deserialize, Serialize};

/// Mikrofon bırakılınca bu kadar beklenir: aygıt değişirken oturum bir an kapanıp açılır.
pub const GRACE: u64 = 1500;
/// Düğme bulunamayınca sıradaki bakışa kadar beklenen süreler (ms).
const RETRY: [u64; 6] = [300, 700, 1500, 3000, 6000, 12000];
/// Basıştan sonra yeni durum bu sürede gelmezse okunana güvenilmez.
const CONFIRM: u64 = 1200;
/// Pencere yeniden görününce ağacın tazelenmesi için beklenir.
pub const SETTLE: u64 = 400;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum App {
    Discord,
    Whatsapp,
}

pub const APPS: [App; 2] = [App::Discord, App::Whatsapp];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MicState {
    On,
    Off,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Op {
    Mic,
    Deaf,
    Leave,
    Open,
    /// Yalnız gelen aramada.
    Accept,
    Reject,
}

/// Adaya giden süren arama (src/lib/calls.ts Call ile aynı).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Call {
    pub app: App,
    /// Kişi ya da kanal adı ve kişi sayısı: güvenilir kaynağı henüz yok, `null`.
    pub name: Option<String>,
    pub people: Option<u32>,
    /// Başladığı an (ms). Zodyvel aramadan sonra başladıysa bilinmez: `null`.
    pub since: Option<u64>,
    /// `null`: bilinmiyor.
    pub mic: Option<MicState>,
    pub deaf: Option<bool>,
    /// `false`: `mic` ve `deaf` okunmadı, hatırlanıyor (ya da bilinmiyor); kesinmiş gibi gösterilmez.
    pub sure: bool,
    pub can: Vec<Op>,
}

/// Aynı işin birkaç düğmesi: hepsi aynıysa o durum, çelişiyorsa bilinmiyor.
pub fn agreed(states: impl IntoIterator<Item = Option<bool>>) -> Option<bool> {
    let mut all = states.into_iter();
    let first = all.next()??;
    all.all(|s| s == Some(first)).then_some(first)
}

/// Uygulamanın pencerelerinden tek bakışta okunan.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    /// Arama düğmesi var.
    pub call: bool,
    /// Düğmelerin penceresi ekranda (küçültülmemiş, gizli değil).
    pub live: bool,
    pub muted: Option<bool>,
    pub deaf: Option<bool>,
    pub can: Vec<Op>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Expect {
    op: Op,
    want: bool,
    until: u64,
}

/// Düğmelerin durumu: mikrofon kapalı mı, sağır mı. `None`: bilinmiyor.
type Toggles = (Option<bool>, Option<bool>);

/// Görünmeyen pencerenin hatırlanan durumu; yalnız bellekte, aramayla biter.
#[derive(Debug, Default)]
struct Memory {
    /// Son güvenilir durum ve üstüne adadan yapılan basışlar.
    now: Toggles,
    /// Son basıştan önceki `now`: ağaç bir basış geriden gelebilir.
    before: Toggles,
    /// Ağaçtan en son okunan.
    tree: Toggles,
    /// Bu ana kadar gelen değişiklik adadan yapılan basışındır.
    own: Option<u64>,
    /// Adadan yapılmayan bir değişiklik oldu, pencere görünürken okunmadı.
    foreign: bool,
}

impl Memory {
    /// Pencere görünürken okundu.
    fn trust(&mut self, seen: Toggles) {
        *self = Memory { now: seen, before: seen, tree: seen, own: self.own, foreign: false };
    }

    fn forget(&mut self) {
        (self.now, self.before) = Default::default();
    }

    fn ours(&self, now: u64) -> bool {
        self.own.is_some_and(|until| now <= until)
    }

    /// Pencere görünmüyorken basıldı. Sustur ile sağırlaştır birbirini etkiler: ölçülmeyen sonuç bilinmez sayılır.
    fn press(&mut self, op: Op) {
        let (muted, deaf) = self.now;
        self.before = self.now;
        self.now = match (op, deaf) {
            (Op::Mic, Some(false)) => (muted.map(|m| !m), deaf),
            (Op::Mic, _) => (None, None),
            (Op::Deaf, _) => (None, deaf.map(|d| !d)),
            _ => self.now,
        };
    }

    /// Pencere görünmüyorken okunan ağaç hatırlananla çelişiyorsa unutur.
    fn compare(&mut self, seen: Toggles, now: u64) {
        // Arama boyunca ilk bakış: elde yalnız bu var, kesin değil diye gösterilir.
        let nothing = (None, None);
        if [self.now, self.before, self.tree] == [nothing; 3] && !self.foreign && !self.ours(now) {
            (self.now, self.before, self.tree) = (seen, seen, seen);
            return;
        }
        let fits =
            |seen: Option<bool>, now: Option<bool>, before: Option<bool>| seen.is_none() || now.is_none() || seen == now || seen == before;
        let clash = if self.ours(now) {
            !fits(seen.0, self.now.0, self.before.0) || !fits(seen.1, self.now.1, self.before.1)
        } else {
            seen != self.tree
        };
        if clash || std::mem::take(&mut self.foreign) {
            self.forget();
        }
        self.tree = seen;
    }
}

/// Bir uygulamanın aramasının izi.
#[derive(Debug, Default)]
pub struct Track {
    /// Mikrofon kullanılıyor; içindeki, kullanımın başladığı an (bilinmiyorsa `None`).
    recording: Option<Option<u64>>,
    /// Mikrofon bırakıldı, arama bu anda biter.
    ends: Option<u64>,
    shown: Option<(Option<u64>, Reading)>,
    tries: usize,
    /// Sıradaki bakış; `None` iken uyunur.
    due: Option<u64>,
    /// Son basış doğrulanamadı: pencere öne gelene kadar durum bilinmiyor.
    doubt: bool,
    expect: Option<Expect>,
    /// Pencere son bakışta gizliydi ya da okunan kuşkuluydu: ağaç `fresh_at`e kadar eski durumu gösterebilir.
    stale: bool,
    fresh_at: Option<u64>,
    /// Görünmeyen pencerenin durumu hatırlansın ve düğmesi bulunmadan da basılsın mı: yalnız Discord.
    remember: bool,
    memory: Memory,
}

impl Track {
    pub fn new(app: App) -> Self {
        Track { remember: app == App::Discord, ..Default::default() }
    }

    /// Uygulamanın mikrofon kullanımı.
    pub fn recording(&mut self, on: Option<Option<u64>>, now: u64) {
        match (self.recording.is_some(), on) {
            (false, Some(since)) => {
                self.recording = Some(since);
                self.ends = None;
                self.tries = 0;
                self.due = Some(now);
            }
            (true, None) => {
                self.recording = None;
                self.expect = None;
                self.ends = self.shown.is_some().then_some(now + GRACE);
                self.due = self.ends;
            }
            _ => {}
        }
    }

    /// Bir şey değişti (düğme, pencere): `after` ms sonra yeniden bakılır. Arka arkaya gelenler tek bakışta toplanır.
    pub fn changed(&mut self, now: u64, after: u64) {
        if self.recording.is_some() {
            let at = now + after;
            self.due = Some(self.due.map_or(at, |due| due.min(at)));
        }
    }

    /// Düğmenin durumu değişti: adadan mı, uygulamadan mı.
    pub fn toggled(&mut self, now: u64, after: u64) {
        if !self.memory.ours(now) {
            self.memory.foreign = true;
        }
        self.changed(now, after);
    }

    /// Uygulamanın penceresi yeniden göründü ya da öne geldi: okunan artık taze.
    pub fn surfaced(&mut self, now: u64) {
        if std::mem::take(&mut self.doubt) {
            self.stale = true;
        }
        self.fresh_at = self.stale.then_some(now + SETTLE);
        self.tries = 0;
        self.changed(now, SETTLE);
    }

    /// Düğmeye basıldı; `before` basıştan hemen önce okunan durum, `done` basışın hatasız döndüğü.
    pub fn pressed(&mut self, op: Op, before: Option<bool>, done: bool, now: u64) {
        if matches!(op, Op::Mic | Op::Deaf) {
            self.memory.own = Some(now + CONFIRM);
            if !done {
                self.memory.forget();
            } else if self.shown.as_ref().is_some_and(|(_, r)| r.live) {
                self.expect = before.map(|before| Expect { op, want: !before, until: now + CONFIRM });
            } else {
                self.memory.press(op);
                // Yeni görünen pencere bu basışı da göstermeden ona güvenilmez.
                self.fresh_at = self.fresh_at.map(|at| at.max(now + SETTLE));
            }
        }
        self.changed(now, 60);
    }

    pub fn due(&self) -> Option<u64> {
        self.due
    }

    /// Bakış zamanı geldi mi: mikrofon bırakıldıysa aramayı bitirir, yoksa pencerelere bakılsın diye `true` döner.
    pub fn tick(&mut self, now: u64) -> bool {
        if self.due.is_none_or(|due| due > now) {
            return false;
        }
        self.due = None;
        if self.recording.is_some() {
            return true;
        }
        if self.ends.is_some_and(|at| at <= now) {
            *self = Track { remember: self.remember, ..Default::default() };
        }
        false
    }

    /// Bakışın sonucu.
    pub fn read(&mut self, mut reading: Reading, now: u64) {
        let Some(since) = self.recording else { return };
        if !reading.call {
            return self.missing(reading.live, now);
        }
        self.tries = 0;
        let on_screen = reading.live;
        self.freshen(&mut reading, now);
        if let Some(e) = self.expect {
            let got = if e.op == Op::Deaf { reading.deaf } else { reading.muted };
            if !reading.live {
                // Görünürken yapılan basışın sonucu görülemedi.
                self.memory.forget();
                self.expect = None;
            } else if now >= e.until {
                if got != Some(e.want) {
                    self.doubt = true;
                    self.memory.forget();
                }
                self.expect = None;
            } else if got == Some(e.want) {
                self.expect = None;
            } else {
                self.changed(now, 150);
            }
        }
        let seen = (reading.muted, reading.deaf);
        if !self.remember {
            self.memory.forget();
        } else if !on_screen {
            self.memory.compare(seen, now);
        } else if reading.live && !self.doubt && self.expect.is_none() {
            self.memory.trust(seen);
        }
        let since = self.shown.as_ref().map_or(since, |(since, _)| *since);
        self.shown = Some((since, reading));
    }

    /// Yeni görünen pencerenin ağacı tazelenene kadar okunan, gizliyken okunmuş sayılır.
    fn freshen(&mut self, reading: &mut Reading, now: u64) {
        if !reading.live {
            self.stale = true;
            self.fresh_at = None;
        } else if self.stale {
            let at = *self.fresh_at.get_or_insert(now + SETTLE);
            if now < at {
                reading.live = false;
                self.changed(now, at - now);
            } else {
                self.stale = false;
                self.fresh_at = None;
            }
        }
    }

    fn missing(&mut self, live: bool, now: u64) {
        let tray = self.remember && !live;
        let unseen = self.expect.take().is_some() | std::mem::take(&mut self.memory.foreign);
        if !tray || unseen {
            self.memory.forget();
        }
        if tray && self.shown.is_some() {
            self.stale = true;
            self.fresh_at = None;
        }
        if let Some((_, shown)) = &mut self.shown {
            // Düğme yokken ne durum bilinir ne de basılır; tepsideki Discord'a görev çubuğu yoluyla basılır.
            let can = if tray { vec![Op::Mic, Op::Deaf, Op::Leave] } else { Vec::new() };
            *shown = Reading { call: true, can, ..Default::default() };
        }
        if let Some(wait) = RETRY.get(self.tries) {
            self.tries += 1;
            self.changed(now, *wait);
        } else if live {
            // Pencere ekranda ve düğme hâlâ yok: arama bitti, mikrofon başka işte.
            self.shown = None;
        }
    }

    /// Mikrofon kullanılmıyor ve biten arama da kapandı: izlenecek bir şey yok.
    pub fn idle(&self) -> bool {
        self.recording.is_none() && self.shown.is_none()
    }

    pub fn is_recording(&self) -> bool {
        self.recording.is_some()
    }

    pub fn in_call(&self) -> bool {
        self.shown.is_some()
    }

    pub fn call(&self, app: App) -> Option<Call> {
        let (since, r) = self.shown.as_ref()?;
        let sure = r.live && !self.doubt;
        let (muted, deaf) = if sure { (r.muted, r.deaf) } else { self.memory.now };
        // Sağırken Discord sesi de göndermez.
        let muted = if deaf == Some(true) { Some(true) } else { muted };
        Some(Call {
            app,
            name: None,
            people: None,
            since: *since,
            mic: muted.map(|m| if m { MicState::Off } else { MicState::On }),
            deaf,
            sure,
            can: r.can.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(muted: bool) -> Reading {
        Reading { call: true, live: true, muted: Some(muted), deaf: Some(false), can: vec![Op::Mic, Op::Deaf, Op::Leave] }
    }

    /// Mikrofonu 100. ms'de açılmış, düğmeleri okunmuş arama.
    fn call(muted: bool) -> Track {
        let mut t = Track::new(App::Discord);
        t.recording(Some(Some(100)), 100);
        assert!(t.tick(100));
        t.read(seen(muted), 100);
        t
    }

    fn mic(t: &Track) -> Option<MicState> {
        t.call(App::Discord).unwrap().mic
    }

    fn sure(t: &Track) -> bool {
        t.call(App::Discord).unwrap().sure
    }

    fn hidden(muted: bool, deaf: bool) -> Reading {
        Reading { live: false, deaf: Some(deaf), ..seen(muted) }
    }

    /// 500. ms'de küçültülmüş arama.
    fn minimised(muted: bool) -> Track {
        let mut t = call(muted);
        t.read(hidden(muted, false), 500);
        t
    }

    #[test]
    fn memory_follows_presses_while_the_tree_lags() {
        let mut t = minimised(false);
        t.pressed(Op::Mic, Some(false), true, 1000);
        t.read(hidden(false, false), 1060);
        assert_eq!((mic(&t), sure(&t)), (Some(MicState::Off), false));
        t.pressed(Op::Mic, Some(false), true, 5000);
        t.toggled(5200, 0);
        t.read(hidden(true, false), 5200);
        assert_eq!(mic(&t), Some(MicState::On), "ağaç bir basış geriden gelir");
    }

    #[test]
    fn change_made_in_the_app_clears_the_memory() {
        let mut t = minimised(false);
        t.toggled(3000, 80);
        t.read(hidden(false, false), 3080);
        assert_eq!(mic(&t), None, "olay var, basış yok");
        t.pressed(Op::Mic, Some(false), true, 4000);
        assert_eq!(mic(&t), None, "bilinmeyen çevrilmez");
        t.surfaced(6000);
        t.read(seen(true), 6000 + SETTLE);
        assert_eq!((mic(&t), sure(&t)), (Some(MicState::Off), true), "görününce düzelir");

        let mut t = minimised(false);
        t.read(hidden(true, false), 3000);
        assert_eq!(mic(&t), None, "olay kaçsa da ağaç çelişti");
    }

    #[test]
    fn change_just_before_hiding_is_not_remembered() {
        let mut t = call(true);
        t.toggled(400, 80);
        t.read(hidden(true, false), 420);
        assert_eq!(mic(&t), None);
    }

    #[test]
    fn failed_or_unseen_press_clears_the_memory() {
        let mut t = minimised(true);
        t.pressed(Op::Mic, Some(true), false, 1000);
        assert_eq!(mic(&t), None);

        let mut t = call(true);
        t.pressed(Op::Mic, Some(true), true, 400);
        t.read(hidden(true, false), 460);
        assert_eq!(mic(&t), None, "görünürken basıldı, sonucu görülmeden küçüldü");
    }

    #[test]
    fn deafen_and_mute_affect_each_other() {
        let state = |t: &Track| t.call(App::Discord).map(|c| (c.mic, c.deaf)).unwrap();
        let mut t = minimised(false);
        t.pressed(Op::Deaf, Some(false), true, 1000);
        assert_eq!(state(&t), (Some(MicState::Off), Some(true)));
        t.pressed(Op::Deaf, Some(false), true, 1300);
        assert_eq!(state(&t), (None, Some(false)), "mikrofonun neye döndüğü ölçülmedi");

        let mut t = minimised(false);
        t.pressed(Op::Deaf, Some(false), true, 1000);
        t.pressed(Op::Mic, Some(false), true, 1300);
        assert_eq!(state(&t), (None, None), "sağırken sustur ikisini de değiştirebilir");
    }

    #[test]
    fn memory_ends_with_the_call_and_is_discord_only() {
        let mut t = minimised(false);
        t.recording(None, 1000);
        assert!(!t.tick(1000 + GRACE));
        t.recording(Some(Some(9000)), 9000);
        assert!(t.tick(9000));
        // Eski aramanın durumu değil, yeni aramanın ilk bakışı.
        t.read(hidden(true, false), 9000);
        assert_eq!((mic(&t), sure(&t)), (Some(MicState::Off), false));

        let mut t = Track::new(App::Whatsapp);
        t.recording(Some(None), 0);
        t.read(seen(false), 0);
        t.read(hidden(false, false), 500);
        assert_eq!(t.call(App::Whatsapp).unwrap().mic, None);
    }

    #[test]
    fn microphone_alone_is_not_a_call() {
        let mut t = Track::new(App::Discord);
        t.recording(Some(Some(0)), 0);
        let mut now = 0;
        let mut looks = 0;
        while let Some(due) = t.due() {
            now = due;
            assert!(t.tick(now));
            t.read(Reading { live: true, ..Default::default() }, now);
            looks += 1;
        }
        assert_eq!(looks, RETRY.len() + 1, "sınırlı sayıda bakılır, sonra uyunur");
        assert_eq!(t.call(App::Discord), None);
        t.changed(now + 5000, 0);
        assert!(t.tick(now + 5000), "yeni pencere olayı yeniden baktırır");
        t.read(seen(false), now + 5000);
        assert!(t.in_call());
    }

    #[test]
    fn late_button_still_becomes_a_call() {
        let mut t = Track::new(App::Discord);
        t.recording(Some(Some(50)), 50);
        assert!(t.tick(50));
        t.read(Reading::default(), 50);
        assert!(!t.in_call());
        assert!(!t.tick(100));
        assert!(t.tick(350));
        t.read(seen(false), 350);
        let c = t.call(App::Whatsapp).unwrap();
        assert_eq!((c.since, c.mic, c.deaf), (Some(50), Some(MicState::On), Some(false)));
        assert_eq!(t.due(), None);
    }

    #[test]
    fn call_that_was_running_has_no_start() {
        let mut t = Track::new(App::Discord);
        t.recording(Some(None), 10);
        assert!(t.tick(10));
        t.read(seen(true), 10);
        assert_eq!(t.call(App::Discord).unwrap().since, None);
    }

    #[test]
    fn two_buttons_count_only_when_they_agree() {
        assert_eq!(agreed([Some(true), Some(true)]), Some(true));
        assert_eq!(agreed([Some(false)]), Some(false));
        for unsure in [vec![], vec![None], vec![Some(true), Some(false)], vec![Some(true), None]] {
            assert_eq!(agreed(unsure.clone()), None, "{unsure:?}");
        }
    }

    /// Zodyvel arama sürerken ve Discord küçükken açıldı.
    #[test]
    fn first_look_at_a_hidden_window_is_a_guess() {
        let mut t = Track::new(App::Discord);
        t.recording(Some(None), 100);
        t.read(hidden(false, false), 100);
        assert_eq!((mic(&t), sure(&t)), (Some(MicState::On), false));
        // Uygulamanın içinden değişti: artık bilinmiyor.
        t.toggled(5000, 80);
        t.read(hidden(true, false), 5080);
        assert_eq!(mic(&t), None);
    }

    #[test]
    fn hidden_window_is_only_remembered() {
        let mut t = call(false);
        assert_eq!(mic(&t), Some(MicState::On));
        t.read(Reading { live: false, ..seen(false) }, 200);
        let c = t.call(App::Discord).unwrap();
        assert_eq!((c.mic, c.deaf, c.sure), (Some(MicState::On), Some(false), false), "hatırlanan, kesin değil");
        assert_eq!(c.can, [Op::Mic, Op::Deaf, Op::Leave], "basılabilir");
    }

    #[test]
    fn press_that_does_not_show_is_unknown_until_the_window_surfaces() {
        let mut t = call(true);
        t.pressed(Op::Mic, Some(true), true, 1000);
        assert!(t.tick(1060));
        t.read(seen(true), 1060);
        assert_eq!(mic(&t), Some(MicState::Off), "süre dolmadan eski değer durur");
        assert!(t.tick(1210));
        t.read(seen(true), 2300);
        assert_eq!(mic(&t), None);
        t.read(seen(false), 2400);
        assert_eq!(mic(&t), None, "geriden gelen değere güvenilmez");
        t.surfaced(3000);
        assert!(t.tick(3000 + SETTLE));
        t.read(seen(false), 3400);
        assert_eq!(mic(&t), Some(MicState::On));
    }

    #[test]
    fn press_that_shows_is_trusted() {
        let mut t = call(true);
        t.pressed(Op::Mic, Some(true), true, 1000);
        t.read(seen(false), 1230);
        assert_eq!(mic(&t), Some(MicState::On));
        t.read(seen(true), 9000);
        assert_eq!(mic(&t), Some(MicState::Off), "sonraki değişiklik kuşku doğurmaz");
    }

    #[test]
    fn press_on_a_hidden_window_turns_the_memory() {
        let mut t = call(false);
        t.read(hidden(false, false), 500);
        t.pressed(Op::Mic, Some(false), true, 1000);
        t.read(hidden(false, false), 1060);
        t.read(seen(false), 1500);
        assert_eq!((mic(&t), sure(&t)), (Some(MicState::Off), false), "pencere açıldı ama ağaç daha tazelenmedi");
        t.surfaced(1500);
        t.read(seen(true), 1900);
        assert_eq!(mic(&t), Some(MicState::Off));
    }

    #[test]
    fn restored_window_is_not_believed_at_once() {
        let mut t = call(true);
        t.read(Reading { live: false, ..seen(true) }, 500);
        // Olay gelmese de: eski ağaç "açık" diyebilir.
        t.read(seen(false), 1000);
        assert!(!sure(&t));
        assert_eq!(t.due(), Some(1000 + SETTLE));
        t.read(seen(true), 1000 + SETTLE);
        assert_eq!(mic(&t), Some(MicState::Off));
    }

    #[test]
    fn deafened_means_the_microphone_is_off() {
        let mut t = call(false);
        t.read(Reading { deaf: Some(true), ..seen(false) }, 300);
        assert_eq!(mic(&t), Some(MicState::Off));
    }

    #[test]
    fn call_ends_shortly_after_the_microphone() {
        let mut t = call(false);
        t.recording(None, 1000);
        assert!(!t.tick(1000 + GRACE - 1));
        assert!(t.in_call());
        t.recording(Some(Some(1200)), 1200);
        assert!(t.tick(1200));
        t.read(seen(false), 1200);
        assert_eq!(t.call(App::Discord).unwrap().since, Some(100), "aygıt değişimi aramayı bölmez");
        t.recording(None, 5000);
        assert!(!t.tick(5000 + GRACE));
        assert!(!t.in_call());
        assert_eq!(t.due(), None);
    }

    #[test]
    fn missing_buttons_end_a_call_only_when_the_window_is_visible() {
        for (live, ended) in [(true, true), (false, false)] {
            let mut t = call(false);
            t.changed(1000, 0);
            let mut first = true;
            while let Some(due) = t.due() {
                assert!(t.tick(due));
                t.read(Reading { live, ..Default::default() }, due);
                if std::mem::take(&mut first) {
                    let c = t.call(App::Discord).unwrap();
                    let want = if live { (None, 0) } else { (Some(MicState::On), 3) };
                    assert_eq!((c.mic, c.can.len(), c.sure), (want.0, want.1, false));
                }
            }
            assert_eq!(!t.in_call(), ended);
        }
    }

    #[test]
    fn tray_keeps_the_memory_and_the_buttons() {
        let gone = Reading::default;
        let mut t = call(false);
        t.read(gone(), 500);
        t.pressed(Op::Mic, None, true, 1000);
        t.read(gone(), 1060);
        assert_eq!((mic(&t), sure(&t)), (Some(MicState::Off), false), "basış hatırlananı çevirir");
        t.surfaced(5000);
        t.read(seen(false), 5000);
        assert_eq!((mic(&t), sure(&t)), (Some(MicState::Off), false), "ağaç daha tazelenmedi");
        t.read(seen(true), 5000 + SETTLE);
        assert_eq!((mic(&t), sure(&t)), (Some(MicState::Off), true));

        let mut t = call(false);
        t.pressed(Op::Mic, Some(false), true, 400);
        t.read(gone(), 460);
        assert_eq!(mic(&t), None, "sonucu görülmeden tepsiye indi");

        let mut t = call(false);
        t.toggled(400, 80);
        t.read(gone(), 480);
        assert_eq!(mic(&t), None, "inmeden hemen önce değişti");

        let mut t = Track::new(App::Whatsapp);
        t.recording(Some(None), 0);
        t.read(seen(false), 0);
        t.read(gone(), 500);
        let c = t.call(App::Whatsapp).unwrap();
        assert_eq!((c.mic, c.can.len()), (None, 0));
    }

    #[test]
    fn page_shape() {
        let c = call(true).call(App::Discord).unwrap();
        assert_eq!(
            serde_json::to_string(&c).unwrap(),
            r#"{"app":"discord","name":null,"people":null,"since":100,"mic":"off","deaf":false,"sure":true,"can":["mic","deaf","leave"]}"#
        );
    }
}
