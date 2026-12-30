//! Dock kısayolları: Win+1…9 dock'taki n. öğeyi açar/öne getirir, Win+Shift+n yeni örnek açar. Tuşları ortak
//! `winkey` modülü yakalar; burada yalnız basışın hangi öğeye ne yapacağı var.

use super::tasks::{self, Click, Item};
use crate::winkey::Press;

/// Basışta yapılacak iş: hangi düğme ve ne (dock'un tıklama kuralıyla aynı).
#[derive(Debug, PartialEq, Eq)]
pub struct Act {
    pub key: String,
    pub click: Click,
}

/// n. öğe ve yapılacak iş (saf). Yeni örnek her zaman açmadır; değilse dock düğmesine tıklanmış gibi.
pub fn act(items: &[Item], press: Press, foreground: Option<u64>, recent: &[u64]) -> Option<Act> {
    let item = items.get(press.slot)?;
    let click = if press.shift { Click::Launch } else { tasks::click(&item.windows, foreground, recent) };
    Some(Act { key: item.key.clone(), click })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(key: &str, windows: &[u64]) -> Item {
        Item { key: key.into(), pin_id: None, name: key.into(), windows: windows.to_vec(), active: false, flashing: false }
    }

    #[test]
    fn acts() {
        let items = [item("pin:a", &[]), item("exe:b", &[10]), item("exe:c", &[20, 21])];
        let at = |slot, shift, fg| act(&items, Press { slot, shift }, fg, &[21, 20]);
        assert_eq!(at(0, false, None), Some(Act { key: "pin:a".into(), click: Click::Launch }));
        assert_eq!(at(1, false, None).unwrap().click, Click::Focus(10));
        assert_eq!(at(1, false, Some(10)).unwrap().click, Click::Minimize(10));
        assert_eq!(at(2, false, Some(20)).unwrap().click, Click::Focus(21));
        assert_eq!(at(2, false, None).unwrap().click, Click::Focus(21), "son kullanılan");
        assert_eq!(at(1, true, Some(10)).unwrap().click, Click::Launch);
        assert_eq!(at(3, false, None), None); // o kadar öğe yok
    }
}
