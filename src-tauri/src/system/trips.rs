//! Hangi sıcaklık bölgesi işlemciyi koruyor: Windows'un açılış kaydı.
//!
//! Üretici her bölgeye sınırlar yazar. `_PSV`, Windows'un o bölge yüzünden işlemciyi yavaşlatmaya başladığı derecedir:
//! işlemciyi koruyan bölgede işlemcinin kendi sınırına yakındır, kasayı koruyanda çok daha düşüktür, ötekilerde yoktur.
//! BIOS'tan okumak yönetici izni ister; ama Windows bölgeleri sınırlarıyla birlikte her açılışta sistem günlüğüne yazar
//! (Kernel-Power, olay 125) ve günlüğü normal kullanıcı okuyabilir. Kayıt yalnız okunur.

use std::ops::RangeInclusive;
use std::sync::OnceLock;

use windows::Win32::System::EventLog::{
    EVT_HANDLE, EvtClose, EvtNext, EvtQuery, EvtQueryChannelPath, EvtQueryReverseDirection, EvtRender, EvtRenderEventXml,
};
use windows::core::{PCWSTR, w};

/// İşlemciyi koruyan bölgenin sınırı: 75-125 °C, Kelvin olarak.
const GUARD: RangeInclusive<i32> = 348..=398;
/// Günlükten en çok bu kadar kez dörder kayıt istenir; bir açılışta bölge başına bir kayıt vardır.
const ROUNDS: usize = 16;
/// Günlük bu kadar sürede yanıt vermezse vazgeçilir (ms).
const WAIT: u32 = 2000;

/// İşlemciyi koruyan bölgelerin adları. Program açıkken bir kez okunur.
pub fn guards() -> &'static [String] {
    static FOUND: OnceLock<Vec<String>> = OnceLock::new();
    FOUND.get_or_init(|| {
        let mut boot = Boot::default();
        each_record(|xml| boot.add(xml));
        boot.guards
    })
}

/// Son açılışın kayıtları; en yenisi önce gelir.
#[derive(Default)]
struct Boot {
    seen: Vec<String>,
    guards: Vec<String>,
}

impl Boot {
    /// Kaydı işler. Adı ikinci kez gelen bölge bir önceki açılışındır: `false` döner, daha eskisine bakılmaz.
    fn add(&mut self, xml: &str) -> bool {
        let Some(name) = field(xml, "ThermalZoneDeviceInstance") else { return true };
        if self.seen.iter().any(|seen| seen == name) {
            return false;
        }
        if field(xml, "_PSV").and_then(|kelvin| kelvin.parse().ok()).is_some_and(|kelvin| GUARD.contains(&kelvin)) {
            self.guards.push(name.to_owned());
        }
        self.seen.push(name.to_owned());
        true
    }
}

/// `<Data Name='_PSV'>383</Data>` içindeki değer.
fn field<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let (_, rest) = xml.split_once(format!("<Data Name='{name}'>").as_str())?;
    rest.split_once("</Data>").map(|(value, _)| value.trim())
}

/// Günlükteki bölge kayıtları (XML), en yeniden eskiye. `next` false deyince durur.
fn each_record(mut next: impl FnMut(&str) -> bool) {
    const QUERY: PCWSTR = w!("*[System[Provider[@Name='Microsoft-Windows-Kernel-Power'] and (EventID=125)]]");
    let flags = EvtQueryChannelPath.0 | EvtQueryReverseDirection.0;
    let Ok(query) = (unsafe { EvtQuery(None, w!("System"), QUERY, flags) }) else { return };
    let query = Handle(query);
    for _ in 0..ROUNDS {
        let mut found = [0isize; 4];
        let mut count = 0u32;
        if unsafe { EvtNext(query.0, &mut found, WAIT, 0, &mut count) }.is_err() {
            return;
        }
        let events: Vec<Handle> = found.iter().take(count as usize).map(|&event| Handle(EVT_HANDLE(event))).collect();
        if !events.iter().all(|event| event.xml().is_none_or(|xml| next(&xml))) {
            return;
        }
    }
}

/// Günlüğün verdiği sorgu ya da kayıt; bırakılınca kapanır.
struct Handle(EVT_HANDLE);

impl Handle {
    /// Kaydın metni. Bölge kaydı yaklaşık 2000 karakterdir; sığmayan kayıt atlanır.
    fn xml(&self) -> Option<String> {
        let mut buf = vec![0u16; 8192];
        let (size, text) = (size_of_val(buf.as_slice()) as u32, buf.as_mut_ptr().cast());
        let (mut used, mut fields) = (0u32, 0u32);
        unsafe { EvtRender(None, self.0, EvtRenderEventXml.0, size, Some(text), &mut used, &mut fields) }.ok()?;
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..len]))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = EvtClose(self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gerçek kaydın kısaltılmışı.
    fn record(name: &str, passive: &str) -> String {
        format!(
            "<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'><System><EventID>125</EventID></System><EventData>\
             <Data Name='ThermalZoneDeviceInstanceLength'>9</Data><Data Name='ThermalZoneDeviceInstance'>{name}</Data>\
             <Data Name='_PSV'>{passive}</Data><Data Name='_TC1'>2</Data><Data Name='_CRT'>383</Data><Data Name='_HOT'>388</Data>\
             <Data Name='Description'></Data></EventData></Event>"
        )
    }

    fn guards_in(records: &[(&str, &str)]) -> (Vec<String>, usize) {
        let mut boot = Boot::default();
        let read = records.iter().take_while(|(name, passive)| boot.add(&record(name, passive))).count();
        (boot.guards, read)
    }

    #[test]
    fn the_zone_that_slows_the_cpu_near_its_own_limit_is_found() {
        assert_eq!(guards_in(&[("\\_TZ.TZ01", "0"), ("\\_TZ.THRM", "383")]), (vec!["\\_TZ.THRM".to_owned()], 2));
        let limits = [("SKNZ", "333"), ("A", "347"), ("B", "348"), ("C", "398"), ("D", "399")];
        assert_eq!(guards_in(&limits).0, ["B", "C"], "kasanın sınırı düşük");
        assert_eq!(guards_in(&[("A", ""), ("B", "110C")]).0, Vec::<String>::new());
        assert!(Boot::default().add("<Event></Event>"), "anlaşılmayan kayıt atlanır");
    }

    #[test]
    fn only_the_last_boot_counts() {
        // BIOS güncellemesinden önce sınır başkaydı.
        let records = [("TZ01", "0"), ("THRM", "0"), ("TZ01", "0"), ("THRM", "383")];
        assert_eq!(guards_in(&records), (Vec::new(), 2), "önceki açılışa gelince durulur");
    }

    #[test]
    fn fields_are_read_by_their_whole_name() {
        let xml = record("\\_TZ.THRM", " 383 ");
        assert_eq!(field(&xml, "ThermalZoneDeviceInstance"), Some("\\_TZ.THRM"));
        assert_eq!([field(&xml, "_PSV"), field(&xml, "Description"), field(&xml, "_AC0")], [Some("383"), Some(""), None]);
    }

    /// Bu bilgisayarın günlüğünü okur (yalnız yazdırır: kayıt silinmiş olabilir).
    #[test]
    fn real_log_is_readable() {
        let started = std::time::Instant::now();
        let mut names = Vec::new();
        each_record(|xml| {
            names.push(field(xml, "ThermalZoneDeviceInstance").unwrap_or("?").to_owned());
            true
        });
        println!("kayıt={} {names:?} koruyan={:?} {} ms", names.len(), guards(), started.elapsed().as_millis());
        assert!(!names.contains(&"?".to_owned()), "her kayıtta bölgenin adı var");
    }
}
