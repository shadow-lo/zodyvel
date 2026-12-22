//! Çoklu ekran (deneme): "her dock'ta yalnız o ekranın pencereleri". `tasks.rs`'e dokunmaz; hazır düğme listesini
//! dock'un ekranına göre süzer. Ekran kimliği `display::Monitor::id` ile aynıdır (`\\.\DISPLAY2`), böylece
//! `screens::wanted`'in verdiği ekranla doğrudan karşılaştırılır.
//!
//! Küçültülmüş pencerede `MonitorFromWindow` küçültülmeden önceki yeri kullanır: pencere eski ekranının dock'unda kalır.

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFOEXW, MonitorFromWindow};

use super::tasks::Item;

/// Pencerenin bulunduğu (en çok örtüştüğü) ekranın aygıt adı.
pub fn monitor_id_of(hwnd: u64) -> Option<String> {
    unsafe {
        let monitor = MonitorFromWindow(HWND(hwnd as isize as *mut _), MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if !GetMonitorInfoW(monitor, &mut info.monitorInfo).as_bool() {
            return None;
        }
        let len = info.szDevice.iter().position(|&c| c == 0).unwrap_or(info.szDevice.len());
        Some(String::from_utf16_lossy(&info.szDevice[..len]))
    }
}

/// Bir ekranın dock'unun düğmeleri (saf, testli): her düğmeden başka ekrandaki pencereler çıkar; sabitler pencereleri
/// kalmasa da durur, sabitlenmemiş düğme penceresi kalmazsa düşer. `active`/`flashing` kalan pencerelere göre
/// yeniden hesaplanır. Ekranı okunamayan pencere (`monitor_of` → `None`) ana ekranda sayılır.
pub fn items_for(items: &[Item], monitor: &str, primary: bool, active: Option<u64>, flashing: &[u64], monitor_of: impl Fn(u64) -> Option<String>) -> Vec<Item> {
    let here = |hwnd: u64| match monitor_of(hwnd) {
        Some(id) => id == monitor,
        None => primary,
    };
    items
        .iter()
        .filter_map(|item| {
            let windows: Vec<u64> = item.windows.iter().copied().filter(|h| here(*h)).collect();
            if windows.is_empty() && item.pin_id.is_none() {
                return None;
            }
            Some(Item {
                active: active.is_some_and(|a| windows.contains(&a)),
                flashing: windows.iter().any(|h| flashing.contains(h)),
                windows,
                ..item.clone()
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(key: &str, pin: bool, windows: &[u64]) -> Item {
        Item {
            key: key.into(),
            pin_id: pin.then(|| key.into()),
            name: key.into(),
            windows: windows.to_vec(),
            active: false,
            flashing: false,
        }
    }

    // 1x → DISPLAY1, 2x → DISPLAY2, 9x → okunamaz.
    fn screen(hwnd: u64) -> Option<String> {
        match hwnd / 10 {
            1 => Some(r"\\.\DISPLAY1".into()),
            2 => Some(r"\\.\DISPLAY2".into()),
            _ => None,
        }
    }

    #[test]
    fn splits_by_monitor() {
        let items = [item("pin:a", true, &[11, 21]), item("exe:b", false, &[22]), item("exe:c", false, &[12, 13]), item("pin:d", true, &[])];
        let one = items_for(&items, r"\\.\DISPLAY1", true, Some(21), &[13], screen);
        let keys: Vec<&str> = one.iter().map(|i| i.key.as_str()).collect();
        assert_eq!(keys, ["pin:a", "exe:c", "pin:d"]);
        assert_eq!(one[0].windows, [11]);
        assert!(!one[0].active); // öndeki pencere öbür ekranda
        assert!(one[1].flashing);

        let two = items_for(&items, r"\\.\DISPLAY2", false, Some(21), &[13], screen);
        let keys: Vec<&str> = two.iter().map(|i| i.key.as_str()).collect();
        assert_eq!(keys, ["pin:a", "exe:b", "pin:d"]);
        assert!(two[0].active);
        assert!(!two[0].flashing);
    }

    #[test]
    fn unknown_goes_primary() {
        let items = [item("exe:x", false, &[91])];
        assert_eq!(items_for(&items, r"\\.\DISPLAY1", true, None, &[], screen).len(), 1);
        assert!(items_for(&items, r"\\.\DISPLAY2", false, None, &[], screen).is_empty());
    }

    /// Gerçek deneme: öndeki pencerenin ekranı okunuyor ve `win::monitors` kimliklerinden biri mi.
    #[test]
    #[ignore]
    fn real_monitor_id() {
        let fg = unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
        let id = monitor_id_of(fg.0 as usize as u64);
        let all: Vec<String> = crate::win::monitors().into_iter().map(|m| m.id).collect();
        eprintln!("öndeki pencere: {id:?}, ekranlar: {all:?}");
        assert!(id.is_some_and(|i| all.contains(&i)));
    }
}
