//! Pil ve güç durumu: Bilgisayar ekranındaki pil, şarj ve düşük pil bildirimi; uyanık tutmanın (`awake`) pil eşiği.
//!
//! Yoklama yok. Windows güç değişikliğini (şarja takma/çıkarma, pil yüzdesi, pil tasarrufu) ada
//! penceresine `WM_POWERBROADCAST` ile bildirir; durum yalnız o an okunur (`GetSystemPowerStatus`, ucuz
//! bir çekirdek çağrısı). Özellik kapalıyken kayıt bırakılır, gelen ileti yok sayılır ve hiçbir şey
//! okunmaz. Pili olmayan bilgisayarda arayüze hiçbir şey gitmez (pil görünmez).
//!
//! `GetSystemPowerStatus` USB UPS'i de pil sayar; bu yüzden pil aygıtları bir kez (SetupAPI + pil IOCTL'leri)
//! sorulur ve yalnız gerçek sistem pili (dizüstü) olan bilgisayarda pil var sayılır.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, HDEVINFO, SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W, SetupDiDestroyDeviceInfoList,
    SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
};
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Storage::FileSystem::{CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Power::{
    BATTERY_INFORMATION, BATTERY_IS_SHORT_TERM, BATTERY_QUERY_INFORMATION, BATTERY_SYSTEM_BATTERY, BatteryInformation, GUID_DEVICE_BATTERY,
    GetSystemPowerStatus, HPOWERNOTIFY, IOCTL_BATTERY_QUERY_INFORMATION, IOCTL_BATTERY_QUERY_TAG, RegisterPowerSettingNotification,
    SYSTEM_POWER_STATUS, UnregisterPowerSettingNotification,
};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{DEVICE_NOTIFY_WINDOW_HANDLE, PBT_APMPOWERSTATUSCHANGE, PBT_POWERSETTINGCHANGE, WM_POWERBROADCAST};
use windows::core::{GUID, PCWSTR};

use crate::win::Hwnd;

/// Pil yüzdesi her değiştiğinde (Windows'un `GUID_BATTERY_PERCENTAGE_REMAINING`'i).
const BATTERY_PERCENT: GUID = GUID::from_u128(0xa7ad8041_b45a_4cae_87a3_eecbb468a9e1);
/// Güç kaynağı değişince (`GUID_ACDC_POWER_SOURCE`).
const POWER_SOURCE: GUID = GUID::from_u128(0x5d3e9a59_e9d5_4b00_a6bd_ff34ff516548);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Battery {
    /// 0–100
    pub percent: u8,
    /// Prize takılı.
    pub plugged: bool,
    /// Şu an şarj oluyor (takılı ama dolu olabilir).
    pub charging: bool,
    /// Windows pil tasarrufu açık.
    pub saver: bool,
    /// Windows'un tahmini kalan süresi (yalnız pilden çalışırken ve biliniyorsa).
    pub minutes_left: Option<u32>,
}

/// `GetSystemPowerStatus` sonucunu çevirir; pil yoksa ya da bilinmiyorsa `None`.
pub fn battery_from(status: &SYSTEM_POWER_STATUS) -> Option<Battery> {
    const NO_BATTERY: u8 = 128;
    const UNKNOWN: u8 = 255;
    const CHARGING: u8 = 8;
    if status.BatteryFlag == UNKNOWN || status.BatteryFlag & NO_BATTERY != 0 || status.BatteryLifePercent > 100 {
        return None;
    }
    let plugged = status.ACLineStatus == 1;
    Some(Battery {
        percent: status.BatteryLifePercent,
        plugged,
        charging: status.BatteryFlag & CHARGING != 0,
        saver: status.SystemStatusFlag == 1,
        minutes_left: (!plugged && status.BatteryLifeTime != u32::MAX).then_some(status.BatteryLifeTime / 60),
    })
}

/// Aygıtların `BATTERY_INFORMATION.Capabilities` değerlerinden karar: en az biri sistem pili mi.
/// UPS de `BATTERY_SYSTEM_BATTERY` bildirebilir; onu `BATTERY_IS_SHORT_TERM` (kısa kesintiler için) ayırır.
fn is_laptop(capabilities: &[u32]) -> bool {
    capabilities.iter().any(|c| c & BATTERY_SYSTEM_BATTERY != 0 && c & BATTERY_IS_SHORT_TERM == 0)
}

/// Takılı her pil aygıtının yetenekleri; sorulamayan aygıt atlanır.
fn battery_capabilities() -> Vec<u32> {
    let mut found = Vec::new();
    let flags = DIGCF_PRESENT | DIGCF_DEVICEINTERFACE;
    let Ok(set) = (unsafe { SetupDiGetClassDevsW(Some(&GUID_DEVICE_BATTERY), PCWSTR::null(), None, flags) }) else {
        return found;
    };
    for index in 0..32 {
        let mut interface = SP_DEVICE_INTERFACE_DATA { cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32, ..Default::default() };
        if unsafe { SetupDiEnumDeviceInterfaces(set, None, &GUID_DEVICE_BATTERY, index, &mut interface) }.is_err() {
            break;
        }
        found.extend(device_capabilities(set, &interface));
    }
    let _ = unsafe { SetupDiDestroyDeviceInfoList(set) };
    found
}

/// Aygıt yolunu bulur, açar ve pilin yeteneklerini sorar.
fn device_capabilities(set: HDEVINFO, interface: &SP_DEVICE_INTERFACE_DATA) -> Option<u32> {
    let mut needed = 0u32;
    // İlk çağrı yalnız gereken boyutu verir (hata döner).
    let _ = unsafe { SetupDiGetDeviceInterfaceDetailW(set, interface, None, 0, Some(&mut needed), None) };
    if (needed as usize) < size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() {
        return None;
    }
    // u32 dizisi: yapının hizası sağlanır.
    let mut buffer = vec![0u32; (needed as usize).div_ceil(4)];
    let detail = buffer.as_mut_ptr().cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
    unsafe {
        (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
        SetupDiGetDeviceInterfaceDetailW(set, interface, Some(detail), needed, None, None).ok()?;
    }
    let path = PCWSTR(unsafe { &raw const (*detail).DevicePath }.cast::<u16>());
    let access = (GENERIC_READ | GENERIC_WRITE).0;
    let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
    let device = unsafe { CreateFileW(path, access, share, None, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, None) }.ok()?;
    let capabilities = query_capabilities(device);
    let _ = unsafe { CloseHandle(device) };
    capabilities
}

/// Açık pil aygıtına etiketini, sonra bilgisini sorar (boş yuvada `None`).
fn query_capabilities(device: HANDLE) -> Option<u32> {
    let mut returned = 0u32;
    // Bekleme 0: boş yuva hemen döner.
    let wait = 0u32;
    let mut tag = 0u32;
    unsafe {
        DeviceIoControl(
            device,
            IOCTL_BATTERY_QUERY_TAG,
            Some((&raw const wait).cast()),
            size_of::<u32>() as u32,
            Some((&raw mut tag).cast()),
            size_of::<u32>() as u32,
            Some(&mut returned),
            None,
        )
    }
    .ok()?;
    if tag == 0 {
        return None;
    }
    let query = BATTERY_QUERY_INFORMATION { BatteryTag: tag, InformationLevel: BatteryInformation, AtRate: 0 };
    let mut info = BATTERY_INFORMATION::default();
    unsafe {
        DeviceIoControl(
            device,
            IOCTL_BATTERY_QUERY_INFORMATION,
            Some((&raw const query).cast()),
            size_of::<BATTERY_QUERY_INFORMATION>() as u32,
            Some((&raw mut info).cast()),
            size_of::<BATTERY_INFORMATION>() as u32,
            Some(&mut returned),
            None,
        )
    }
    .ok()?;
    Some(info.Capabilities)
}

/// Bu bilgisayarda sistem pili var mı. İlk soruda bir kez bakılır, sonra önbellekten (yoklama yok).
fn system_battery_present() -> bool {
    static PRESENT: OnceLock<bool> = OnceLock::new();
    *PRESENT.get_or_init(|| is_laptop(&battery_capabilities()))
}

/// O anki durum; sistem pili yoksa `None`.
pub fn read() -> Option<Battery> {
    if !system_battery_present() {
        return None;
    }
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut status) }.ok()?;
    battery_from(&status)
}

struct Power {
    app: AppHandle,
    hwnd: Hwnd,
    /// Kayıtlı bildirimler (sayı olarak; iş parçacıkları arasında taşınır).
    handles: Mutex<Vec<isize>>,
    last: Mutex<Option<Battery>>,
}

static POWER: OnceLock<Power> = OnceLock::new();
static ENABLED: AtomicBool = AtomicBool::new(false);

/// Ada penceresine güç iletisi dinleyicisi takar; kayıt yalnız özellik açıkken yapılır.
pub fn init(app: &AppHandle, hwnd: Hwnd, enabled: bool) {
    unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, _data: usize) -> LRESULT {
        if msg == WM_POWERBROADCAST
            && matches!(wparam.0 as u32, PBT_APMPOWERSTATUSCHANGE | PBT_POWERSETTINGCHANGE)
            && ENABLED.load(Ordering::Relaxed)
        {
            publish();
            crate::awake::refresh();
        }
        unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
    }
    if POWER.set(Power { app: app.clone(), hwnd, handles: Mutex::new(Vec::new()), last: Mutex::new(None) }).is_err() {
        return;
    }
    unsafe {
        let _ = SetWindowSubclass(hwnd.raw(), Some(proc), 2, 0);
    }
    set_enabled(app, enabled);
}

/// Pil durumunu okur ve değiştiyse arayüze gönderir.
fn publish() {
    let Some(power) = POWER.get() else { return };
    let next = read();
    let mut last = power.last.lock().unwrap_or_else(|p| p.into_inner());
    if *last == next {
        return;
    }
    *last = next;
    let _ = power.app.emit_to("island", "power://battery", next);
}

/// Ayarlardan: pil özelliklerinden biri açıksa Windows'a kayıt olunur, hepsi kapalıysa kayıt bırakılır.
pub fn set_enabled(_app: &AppHandle, on: bool) {
    let Some(power) = POWER.get() else { return };
    // Sistem pili olmayan bilgisayarda özellik hep kapalı gibi davranır.
    let on = on && system_battery_present();
    if ENABLED.swap(on, Ordering::Relaxed) == on {
        return;
    }
    let mut handles = power.handles.lock().unwrap_or_else(|p| p.into_inner());
    if on {
        for guid in [BATTERY_PERCENT, POWER_SOURCE] {
            let recipient = HANDLE(power.hwnd.raw().0);
            if let Ok(handle) = unsafe { RegisterPowerSettingNotification(recipient, &guid, DEVICE_NOTIFY_WINDOW_HANDLE) } {
                handles.push(handle.0);
            }
        }
        drop(handles);
        publish();
    } else {
        for handle in handles.drain(..) {
            let _ = unsafe { UnregisterPowerSettingNotification(HPOWERNOTIFY(handle as _)) };
        }
        *power.last.lock().unwrap_or_else(|p| p.into_inner()) = None;
    }
}

/// Ayarlar → Özellikler: bu bilgisayarda sistem pili var mı (yoksa Pil bölümü gizlenir).
#[tauri::command]
pub fn power_present() -> bool {
    system_battery_present()
}

/// Geçerli pil durumu; özellik kapalıysa ya da pil yoksa `None`.
#[tauri::command]
pub fn power_status() -> Option<Battery> {
    if !ENABLED.load(Ordering::Relaxed) {
        return None;
    }
    let next = read();
    if let Some(power) = POWER.get() {
        *power.last.lock().unwrap_or_else(|p| p.into_inner()) = next;
    }
    next
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(ac: u8, flag: u8, percent: u8, saver: u8, life: u32) -> SYSTEM_POWER_STATUS {
        SYSTEM_POWER_STATUS {
            ACLineStatus: ac,
            BatteryFlag: flag,
            BatteryLifePercent: percent,
            SystemStatusFlag: saver,
            BatteryLifeTime: life,
            BatteryFullLifeTime: u32::MAX,
        }
    }

    #[test]
    fn desktop_without_battery_has_no_battery() {
        assert_eq!(battery_from(&status(1, 128, 255, 0, u32::MAX)), None);
        assert_eq!(battery_from(&status(1, 255, 255, 0, u32::MAX)), None);
    }

    #[test]
    fn system_battery_means_laptop() {
        assert!(is_laptop(&[BATTERY_SYSTEM_BATTERY]));
        // Göreli kapasite gibi başka bitler sonucu değiştirmez; yanında UPS olsa da dizüstü.
        assert!(is_laptop(&[BATTERY_SYSTEM_BATTERY | 0x4000_0000]));
        assert!(is_laptop(&[BATTERY_SYSTEM_BATTERY | BATTERY_IS_SHORT_TERM, BATTERY_SYSTEM_BATTERY]));
    }

    #[test]
    fn no_system_battery_means_desktop() {
        assert!(!is_laptop(&[]));
        // Sistemi beslemeyen pil (ör. çevre birimi).
        assert!(!is_laptop(&[0, 0x4000_0000]));
    }

    #[test]
    fn ups_alone_is_not_a_battery() {
        assert!(!is_laptop(&[BATTERY_SYSTEM_BATTERY | BATTERY_IS_SHORT_TERM]));
        assert!(!is_laptop(&[BATTERY_IS_SHORT_TERM]));
    }

    /// Gerçek donanım yoklaması (elle): `cargo test probe_batteries -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn probe_batteries() {
        let found = battery_capabilities();
        println!("capabilities: {found:08x?}, laptop: {}", is_laptop(&found));
    }

    #[test]
    fn laptop_on_battery_and_charging() {
        let on_battery = battery_from(&status(0, 1, 64, 0, 2 * 3600 + 15 * 60)).unwrap();
        assert_eq!(on_battery, Battery { percent: 64, plugged: false, charging: false, saver: false, minutes_left: Some(135) });
        let charging = battery_from(&status(1, 8, 40, 0, u32::MAX)).unwrap();
        assert!(charging.plugged && charging.charging && charging.minutes_left.is_none());
        let saver = battery_from(&status(0, 2, 18, 1, u32::MAX)).unwrap();
        assert!(saver.saver && saver.minutes_left.is_none());
    }
}
