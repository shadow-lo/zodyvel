//! Bir modülün iki yüzü: adadaki sekmesi ve widget'ı (çekmece, masaüstü, Dock, Başlat, Çember). İkisi ayrı açılıp
//! kapanır; modülün işi ikisinden biri kullanılıyorsa döner. Hiçbir yerde yoksa iş parçacığı ve veri de yoktur.
//! Arayüzdeki eşi: src/lib/parts.ts.

use std::sync::Mutex;

use tauri::{AppHandle, Manager};

use crate::settings::{self, Settings};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Todos,
    Meters,
    Music,
    System,
    Agenda,
    Agents,
    Water,
    Weather,
    Github,
    Usage,
}

impl Part {
    pub const ALL: [Part; 10] =
        [Part::Todos, Part::Meters, Part::Music, Part::System, Part::Agenda, Part::Agents, Part::Water, Part::Weather, Part::Github, Part::Usage];

    /// "AI kullanmıyorum" açıkken widget'ı da kapalıdır.
    fn is_ai(self) -> bool {
        matches!(self, Part::Agents | Part::Usage)
    }
}

impl Settings {
    /// Modül adada açık mı.
    pub fn part_on(&self, part: Part) -> bool {
        let (m, f) = (&self.modules, &self.features);
        match part {
            Part::Todos => m.todos_on(),
            Part::Meters => m.meters_on(),
            Part::Music => m.music,
            Part::System => m.system,
            Part::Agenda => m.agenda,
            Part::Agents => m.agents,
            Part::Water => f.water,
            Part::Weather => f.widget_weather,
            Part::Github => f.sources && f.source_github,
            Part::Usage => f.usage,
        }
    }

    fn widget_flag(&mut self, part: Part) -> &mut Option<bool> {
        let m = &mut self.modules;
        match part {
            Part::Todos => &mut m.todos_widget,
            Part::Meters => &mut m.meters_widget,
            Part::Music => &mut m.music_widget,
            Part::System => &mut m.system_widget,
            Part::Agenda => &mut m.agenda_widget,
            Part::Agents => &mut m.agents_widget,
            Part::Water => &mut m.water_widget,
            Part::Weather => &mut m.weather_widget,
            Part::Github => &mut m.github_widget,
            Part::Usage => &mut m.usage_widget,
        }
    }

    /// Modülün widget'ı kullanılabilir mi. Eski dosyada alan yoktur: modülün hâli geçerlidir.
    pub fn widget_on(&self, part: Part) -> bool {
        let m = &self.modules;
        let own = match part {
            Part::Todos => m.todos_widget,
            Part::Meters => m.meters_widget,
            Part::Music => m.music_widget,
            Part::System => m.system_widget,
            Part::Agenda => m.agenda_widget,
            Part::Agents => m.agents_widget,
            Part::Water => m.water_widget,
            Part::Weather => m.weather_widget,
            Part::Github => m.github_widget,
            Part::Usage => m.usage_widget,
        };
        own.unwrap_or_else(|| self.part_on(part)) && !(m.no_ai && part.is_ai())
    }

    /// Adada ya da widget olarak açık mı: verisi yalnız sorulunca okunan modüller (su, hava, yerel Git) için yeter.
    pub fn part_wanted(&self, part: Part) -> bool {
        self.part_on(part) || self.widget_on(part)
    }

    /// Ayar dosyasında olmayan widget alanlarını modülün hâliyle doldurur: güncellemeyle kimsede bir şey değişmez.
    pub(crate) fn fill_widget_flags(&mut self) {
        for part in Part::ALL {
            let on = self.part_on(part);
            self.widget_flag(part).get_or_insert(on);
        }
    }

    /// Modül adada açılınca widget'ı da açılır; adada kapanınca widget'ı olduğu gibi kalır.
    pub(crate) fn raise_widget_flags(&mut self, prev: &Settings) {
        for part in Part::ALL {
            if self.part_on(part) && !prev.part_on(part) {
                *self.widget_flag(part) = Some(true);
            }
        }
    }
}

/// Modülün widget'ı bir yüzeyde duruyor mu.
fn shown(app: &AppHandle, s: &Settings, part: Part) -> bool {
    let anywhere = |id: &str| crate::widgets::uses(s, id) || s.start.uses(id) || crate::dock::uses(app, id);
    match part {
        Part::Todos => anywhere("todos"),
        Part::Meters => anywhere("timer"),
        Part::Music => anywhere("music"),
        // Dock'un takvimi karosuz da açılır ve planları gösterir.
        Part::Agenda => anywhere("calendar") || crate::dock::enabled(app),
        // Başlat'ın araması ve Projeler sekmesi, Çember'in Oturumlar dilimi de oturumları gösterir.
        Part::Agents => {
            s.start.enabled || s.features.ring_menu || crate::widgets::shows_ai_rail(s) || ["ai", "gauges", "gauge-claude1", "gauge-claude2", "gauge-codex"].into_iter().any(anywhere)
        }
        // Yalnız sorulunca ya da kart görünürken çalışırlar.
        Part::System | Part::Water | Part::Weather | Part::Github | Part::Usage => true,
    }
}

/// Sürekli çalışan modülleri kullanıldıkları yere göre başlatır ya da durdurur. Ayar ve Dock değişince, açılışta da
/// bir kez çağrılır.
pub fn sync(app: &AppHandle) {
    // Ayar ve Dock aynı anda değişirse son hâl geçerli olsun: okuma ve uygulama tek sırada.
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(|p| p.into_inner());
    let s = settings::current(app);
    let needed = |part: Part| s.part_on(part) || (s.widget_on(part) && shown(app, &s, part));
    crate::today::set_needed(app, s.modules.todo_list_on() || needed(Part::Todos), needed(Part::Meters), needed(Part::Agenda));
    if let Some(hub) = app.try_state::<std::sync::Arc<crate::media::MediaHub>>() {
        crate::media::set_enabled(&hub, needed(Part::Music));
    }
    if let Some(hub) = app.try_state::<std::sync::Arc<crate::agents::AgentHub>>() {
        // Adada sekmesi yokken onay ve soru adada görünmez: istekler bekletilmez, araç kendi penceresinde sorar.
        hub.set_answers(s.part_on(Part::Agents));
        hub.set_enabled(needed(Part::Agents));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(json: &str) -> Settings {
        let mut s: Settings = serde_json::from_str(json).unwrap();
        s.fill_widget_flags();
        s
    }

    #[test]
    fn old_file_keeps_every_widget_as_its_module() {
        for on in [true, false] {
            let s = read(&format!(
                r#"{{"version":1,"modules":{{"today":{on},"music":{on},"system":{on},"agenda":{on},"agents":{on}}},"features":{{"water":{on},"widgetWeather":{on},"sources":{on},"sourceGithub":{on},"usage":{on}}}}}"#
            ));
            for part in Part::ALL {
                assert_eq!((s.part_on(part), s.widget_on(part)), (on, on), "{part:?}");
            }
        }
    }

    #[test]
    fn closing_on_the_island_keeps_the_widget_and_opening_brings_both() {
        let prev = read(r#"{"version":1,"modules":{"music":true},"features":{"water":true}}"#);
        let mut next = prev.clone();
        next.modules.music = false;
        next.features.water = false;
        next.raise_widget_flags(&prev);
        assert!(!next.part_on(Part::Music) && next.widget_on(Part::Music) && next.part_wanted(Part::Water));
        let mut closed = next.clone();
        closed.modules.music_widget = Some(false);
        assert!(!closed.part_wanted(Part::Music));
        let mut again = closed.clone();
        again.modules.music = true;
        again.raise_widget_flags(&closed);
        assert!(again.widget_on(Part::Music));
    }

    #[test]
    fn no_ai_closes_ai_widgets_and_keeps_the_choice() {
        let mut s = read(r#"{"version":1,"modules":{"agents":true},"features":{"usage":true}}"#);
        s.modules.agents = false;
        assert!(s.widget_on(Part::Agents), "yalnız ada sekmesi kapalı");
        s.modules.no_ai = true;
        assert!(!s.widget_on(Part::Agents) && !s.widget_on(Part::Usage) && s.widget_on(Part::Music));
        s.modules.no_ai = false;
        assert!(s.widget_on(Part::Agents));
    }
}
