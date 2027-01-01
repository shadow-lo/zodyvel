//! Çentikte ne açılır (`features.drawer_kind`): widget paneli, AI geçişi ya da bilgisayar görünümü.
//!
//! Panelin dışındakiler "ray"dır: kapalıyken kenarda noktalı kısa bir çıkıntı durur, açılınca halka, kart ve dişli ayrı
//! kutulardır, pencere kapanınca yok edilmez, hazır bekler. Yeni bir görünüm buraya bir seçenek, adı ve bağlı olduğu
//! modülle eklenir; ayar denetimi, çentik, fare takibi ve bekleme kuralı ona kendiliğinden uyar.

use std::time::Duration;

use serde::Serialize;

use crate::parts::Part;
use crate::settings::Settings;

/// Halkaların ortasında marka logosu bu derlemede var mı. Markaların izni netleşene kadar herkese açık sürüm onsuz
/// derlenir (Cargo'nun `logo` özelliği varsayılan kapalı); yokken ayar "zody"ye döner, seçeneği de gösterilmez.
pub const LOGO: bool = cfg!(feature = "logo");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Widgets,
    Ai,
    /// İşlemci, ekran kartı ve bellek.
    System,
}

impl Kind {
    const ALL: [Kind; 3] = [Kind::Widgets, Kind::Ai, Kind::System];

    /// Ayar dosyasındaki adı.
    pub fn id(self) -> &'static str {
        match self {
            Kind::Widgets => "widgets",
            Kind::Ai => "ai",
            Kind::System => "system",
        }
    }

    pub fn parse(id: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.id() == id)
    }

    /// Verisini aldığı modül açık mı.
    fn available(self, s: &Settings) -> bool {
        match self {
            Kind::Widgets => true,
            Kind::Ai => s.widget_on(Part::Agents),
            Kind::System => s.widget_on(Part::System),
        }
    }

    /// Çentiğin şimdi açacağı görünüm. Seçilenin modülü kapalıysa widget paneli; seçim ayarda kalır.
    pub fn of(s: &Settings) -> Kind {
        Kind::parse(&s.features.drawer_kind).filter(|k| k.available(s)).unwrap_or(Kind::Widgets)
    }

    pub fn rail(self) -> bool {
        self != Kind::Widgets
    }

}

/// Fare üstünden ayrıldıktan bu kadar sonra kapanır.
pub const LEAVE_WAIT: Duration = Duration::from_millis(450);
/// Kapat isteğine rağmen sayfa gizlemediyse bu kadar sonra zorla gizlenir. Gövde çentiğe ~0,9 saniyede oturur: yarıda
/// kesilip sıçramasın.
pub const FORCE_HIDE: Duration = Duration::from_millis(2000);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_the_same_in_settings_and_on_the_page() {
        for kind in Kind::ALL {
            assert_eq!(Kind::parse(kind.id()), Some(kind));
            assert_eq!(serde_json::to_value(kind).unwrap(), kind.id());
        }
        assert_eq!([Kind::parse("AI"), Kind::parse(""), Kind::parse("?")], [None; 3]);
        assert_eq!(Settings::default().features.drawer_kind, Kind::Widgets.id(), "varsayılan widget paneli");
    }

    #[test]
    fn falls_back_to_widgets_while_its_module_is_off() {
        let mut s = Settings::default();
        assert_eq!(Kind::of(&s), Kind::Widgets);
        s.features.drawer_kind = "ai".into();
        s.modules.agents = true;
        assert_eq!(Kind::of(&s), Kind::Ai);
        s.modules.agents = false;
        assert_eq!(Kind::of(&s), Kind::Widgets);
        assert_eq!(s.features.drawer_kind, "ai", "modül yeniden açılınca seçim durur");
        s.features.drawer_kind = "system".into();
        s.modules.system = true;
        assert_eq!(Kind::of(&s), Kind::System);
        s.modules.system = false;
        assert_eq!(Kind::of(&s), Kind::Widgets);
    }

    #[test]
    fn only_the_panel_is_not_a_rail() {
        assert_eq!(Kind::ALL.map(Kind::rail), [false, true, true]);
    }
}
