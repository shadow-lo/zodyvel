//! Raydaki halkalar: hangileri görünür, hangi sırayla (`features.rail_ai`, `features.rail_system`). Raydaki dişli
//! paneli değiştirir; o pencere ayarın geri kalanına dokunamaz. Gösterge widget'larının halkaları da aynı biçimdedir
//! (`features.gauges`), seçimi raydan bağımsızdır.

use serde::{Deserialize, Serialize};

use super::kind::Kind;
use crate::settings::Features;

/// AI geçişinin halkaları: iki AI aracı hesabı ve Codex (`src/widgets/rail/ai.ts` ile aynı adlar).
pub const AI: [&str; 3] = ["claude1", "claude2", "codex"];
/// Bilgisayar görünümünün halkaları (`src/widgets/rail/system.ts` ile aynı adlar).
pub const SYSTEM: [&str; 3] = ["cpu", "gpu", "ram"];

/// Bir halka; sırası listedeki yeridir. Kapalı olan da listede kalır: yeniden açılınca eski yerine döner.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ring {
    pub id: String,
    pub on: bool,
}

/// Hepsi açık, kendi sırasında.
pub fn all(known: &[&str]) -> Vec<Ring> {
    known.iter().map(|id| Ring { id: (*id).to_owned(), on: true }).collect()
}

/// "Göstergeler" kartının halkaları: bilgisayarınkiler ve AI'larınkiler. Kart orta boyda dördü rahat gösterir, ikinci
/// hesap ve Codex kapalı başlar.
pub fn gauges() -> Vec<Ring> {
    SYSTEM.iter().chain(&AI).map(|id| Ring { id: (*id).to_owned(), on: !matches!(*id, "claude2" | "codex") }).collect()
}

/// Bilinen her halka bir kez kalır; listede olmayan sona açık eklenir. Hepsi kapatılmışsa baştaki açılır.
pub fn clean(list: Vec<Ring>, known: &[&str]) -> Vec<Ring> {
    completed(list, all(known))
}

pub fn clean_gauges(list: Vec<Ring>) -> Vec<Ring> {
    completed(list, gauges())
}

/// Listede olmayan halka `known`'daki hâliyle sona eklenir.
fn completed(list: Vec<Ring>, known: Vec<Ring>) -> Vec<Ring> {
    let ids: Vec<String> = known.iter().map(|r| r.id.clone()).collect();
    let mut out: Vec<Ring> = Vec::with_capacity(known.len());
    for ring in list.into_iter().chain(known) {
        if ids.contains(&ring.id) && !out.iter().any(|r| r.id == ring.id) {
            out.push(ring);
        }
    }
    if !out.iter().any(|r| r.on)
        && let Some(first) = out.first_mut()
    {
        first.on = true;
    }
    out
}

/// Dişli panelindeki değişiklik; verilmeyen alan olduğu gibi kalır. Değerleri ayar denetimi temizler.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Change {
    rings: Option<Vec<Ring>>,
    /// Halkaların ortası (`rail_face` ya da `rail_system_face`).
    face: Option<String>,
    /// Çentikte bundan sonra ne açılacağı (`drawer_kind`).
    open: Option<String>,
}

impl Change {
    /// `kind`: paneli açık olan ray.
    pub fn apply(self, kind: Kind, f: &mut Features) {
        let (list, face) = match kind {
            Kind::Widgets => return,
            Kind::Ai => (&mut f.rail_ai, &mut f.rail_face),
            Kind::System => (&mut f.rail_system, &mut f.rail_system_face),
        };
        if let Some(rings) = self.rings {
            *list = rings;
        }
        if let Some(next) = self.face {
            *face = next;
        }
        if let Some(open) = self.open {
            f.drawer_kind = open;
        }
    }
}

/// Göstergelerin seçimi, kart düzenlenirken; verilmeyen alan olduğu gibi kalır.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct GaugeChange {
    rings: Option<Vec<Ring>>,
    face: Option<String>,
}

impl GaugeChange {
    pub fn apply(self, f: &mut Features) {
        if let Some(rings) = self.rings {
            f.gauges = rings;
        }
        if let Some(face) = self.face {
            f.gauges_face = face;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rings(list: &[(&str, bool)]) -> Vec<Ring> {
        list.iter().map(|(id, on)| Ring { id: (*id).into(), on: *on }).collect()
    }

    #[test]
    fn every_known_ring_stays_once_and_one_is_always_on() {
        assert_eq!(clean(Vec::new(), &SYSTEM), rings(&[("cpu", true), ("gpu", true), ("ram", true)]));
        let mixed = rings(&[("ram", true), ("?", true), ("cpu", false), ("ram", false)]);
        assert_eq!(clean(mixed, &SYSTEM), rings(&[("ram", true), ("cpu", false), ("gpu", true)]), "sıra ve kapalı olan korunur");
        let off = rings(&[("gpu", false), ("cpu", false), ("ram", false)]);
        assert_eq!(clean(off, &SYSTEM), rings(&[("gpu", true), ("cpu", false), ("ram", false)]));
    }

    #[test]
    fn gauges_have_their_own_choice() {
        assert_eq!(clean_gauges(rings(&[("codex", true)])), rings(&[("codex", true), ("cpu", true), ("gpu", true), ("ram", true), ("claude1", true), ("claude2", false)]));
        let none: Vec<Ring> = gauges().into_iter().map(|r| Ring { on: false, ..r }).collect();
        assert_eq!(clean_gauges(none).iter().filter(|r| r.on).map(|r| r.id.as_str()).collect::<Vec<_>>(), ["cpu"], "kart boş kalmaz");
        let before = Features::default();
        let mut f = before.clone();
        serde_json::from_str::<GaugeChange>(r#"{"face":"temp","rings":[{"id":"ram","on":true}],"open":"ai"}"#).unwrap().apply(&mut f);
        assert_eq!((f.gauges_face.as_str(), &f.gauges), ("temp", &rings(&[("ram", true)])));
        (f.gauges, f.gauges_face) = (before.gauges.clone(), before.gauges_face.clone());
        assert_eq!(f, before, "raya ve çentiğe dokunmaz");
    }

    #[test]
    fn panel_changes_only_its_own_rail() {
        let before = Features::default();
        let change = |json: &str| serde_json::from_str::<Change>(json).unwrap();
        let mut f = before.clone();
        change(r#"{"rings":[{"id":"codex","on":true}]}"#).apply(Kind::Ai, &mut f);
        assert_eq!((&f.rail_ai, &f.rail_system, &f.rail_face), (&rings(&[("codex", true)]), &before.rail_system, &before.rail_face));
        let mut f = before.clone();
        change(r#"{"face":"temp","open":"ai"}"#).apply(Kind::System, &mut f);
        assert_eq!((f.rail_system_face.as_str(), f.drawer_kind.as_str(), &f.rail_system), ("temp", "ai", &before.rail_system));
        let mut f = before.clone();
        change(r#"{"face":"temp","open":"ai"}"#).apply(Kind::Widgets, &mut f);
        assert_eq!(f, before, "widget panelinin rayı yok");
    }
}
