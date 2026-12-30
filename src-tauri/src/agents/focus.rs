//! "Terminale git": oturumun penceresi ve Windows Terminal'deki sekmesi.
//!
//! Sekmeyi köprü exe'si kısa ömürlü ayrı bir süreçte seçer (neden ve nasıl: `hook/src/tab.rs`); burada yalnız
//! çalıştırılır ve pencere öne getirilir. Sekme bulunamazsa eskisi gibi yalnız pencere öne gelir.

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::debuglog;

/// Yardımcı en geç 1,5 saniyede kendisi çıkar; bu yalnız son çare.
const HELPER_WAIT: Duration = Duration::from_millis(2500);

/// Oturumun yeri: pencere tutamacı ve (konsoldaysa) sekmedeki kabuğun süreç numarası ile başlama anı.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub hwnd: u64,
    pub shell: Option<(u32, u64)>,
}

impl Place {
    /// Köprünün `window` alanından; eski köprü kabuğu göndermez.
    pub fn parse(window: &Value) -> Option<Self> {
        let number = |key: &str| window.get(key).and_then(Value::as_u64);
        let shell = number("shell").and_then(|pid| u32::try_from(pid).ok()).zip(number("born"));
        Some(Self { hwnd: number("hwnd")?, shell })
    }

    /// Sekmeyi seçer, pencereyi öne getirir. En çok birkaç yüz ms sürer: ana iş parçacığında çağrılmaz.
    pub fn focus(self) -> bool {
        let found = self.shell.and_then(|(pid, born)| select_tab(pid, born));
        if let Some((_, tab)) = found {
            debuglog::line(format!("agents: terminal sekmesi seçildi: {tab}"));
        }
        // Sekme başka pencereye taşınmış olabilir: yardımcının bulduğu pencere önceliklidir.
        crate::win::bring_to_front(found.map_or(self.hwnd, |(hwnd, _)| hwnd))
    }
}

/// `(pencere, sekme seçildi mi)`; kabuk kapanmışsa ya da yardımcı çalışmazsa `None`.
fn select_tab(pid: u32, born: u64) -> Option<(u64, bool)> {
    let mut child = Command::new(super::hookbin::installed_path())
        .args([zodyvel_hook::TAB_MARKER, &pid.to_string(), &born.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let until = Instant::now() + HELPER_WAIT;
    while child.try_wait().ok()?.is_none() {
        if Instant::now() > until {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let mut text = String::new();
    child.stdout.take()?.take(256).read_to_string(&mut text).ok()?;
    parse_report(&text)
}

fn parse_report(text: &str) -> Option<(u64, bool)> {
    let value: Value = serde_json::from_str(text).ok()?;
    Some((value.get("hwnd")?.as_u64()?, value.get("tab")?.as_bool()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn place_needs_a_whole_shell() {
        assert_eq!(Place::parse(&json!({ "hwnd": 5, "shell": 7, "born": 9 })), Some(Place { hwnd: 5, shell: Some((7, 9)) }));
        assert_eq!(Place::parse(&json!({ "hwnd": 5, "shell": 7 })), Some(Place { hwnd: 5, shell: None }));
        assert_eq!(Place::parse(&json!({ "hwnd": 5, "shell": 4294967296u64, "born": 9 })), Some(Place { hwnd: 5, shell: None }));
        assert_eq!(Place::parse(&json!({ "shell": 7, "born": 9 })), None);
    }

    #[test]
    fn helper_report() {
        assert_eq!(parse_report(r#"{"hwnd":42,"tab":true}"#), Some((42, true)));
        assert_eq!(parse_report(""), None);
        assert_eq!(parse_report(r#"{"hwnd":42}"#), None);
    }
}
