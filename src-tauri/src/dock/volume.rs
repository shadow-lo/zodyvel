//! Ses paneli açıkken canlı ses düzeyi: klavye, başka uygulama ya da Windows'un kaydırıcısı sesi değiştirince paneldeki
//! sürgü de kayar (`dock://volume-live`). Varsayılan çıkış değişince panel aygıtı yeniden okur (`dock://volume-device`).
//!
//! Yalnız ses paneli açıkken çalışır: panel açılınca tek iş parçacığı kurulur ve Core Audio'ya kaydolur, kapanınca kayıt
//! silinir ve iş parçacığı biter. Açıkken de yoklama yok; iş parçacığı bildirim gelene kadar uyur.
//! Ada'nın göstergesinden (`osd.rs`) bağımsızdır: o ayar kapalıyken de çalışır.

use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl};
use windows::Win32::Media::Audio::{
    AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE, EDataFlow, ERole, IMMDeviceEnumerator, IMMNotificationClient, IMMNotificationClient_Impl,
    MMDeviceEnumerator, eConsole, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};
use windows::core::{GUID, PCWSTR, implement};

/// Panelin kendi değişikliği: geri bildirilmez, yoksa sürüklenen sürgü eski değere sıçrar.
pub const FROM_PANEL: GUID = GUID::from_u128(0x3f1d_92c4_6b0e_4a57_9c38_71e5_d20b_84a6);
/// Dock'taki simgenin üstünde tekerlek: panel öğrenir ama Dock'a geri söylemez.
pub const FROM_DOCK: GUID = GUID::from_u128(0x3f1d_92c4_6b0e_4a57_9c38_71e5_d20b_84a7);

/// Kaydırıcı sürüklenince saniyede onlarca bildirim gelir: en çok bu sıklıkta gönderilir, son değer hiç atlanmaz.
const GAP: Duration = Duration::from_millis(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
struct Live {
    /// 0–100
    level: u8,
    muted: bool,
    /// Değişiklik Dock'tan geldi.
    dock: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Msg {
    Changed(Live),
    /// Varsayılan çıkış değişti.
    Device,
    Stop,
}

static RUNNING: Mutex<Option<Sender<Msg>>> = Mutex::new(None);

/// Değişikliği yapan pencerenin olay bağlamı; Dock ve paneli dışındakiler için boş.
pub fn origin(label: &str) -> Option<GUID> {
    if label == super::FLYOUT {
        Some(FROM_PANEL)
    } else {
        super::is_dock(label).then_some(FROM_DOCK)
    }
}

/// Panel açılınca ve kapanınca çağrılır. Dinleyip dinlemeyeceğine panelin o anki durumundan karar verir; art arda gelen
/// açılış ve kapanışın sırası karışsa da kapalı panel dinlemez.
pub fn sync(app: &AppHandle) {
    let mut running = RUNNING.lock().unwrap_or_else(|p| p.into_inner());
    let want = super::volume_panel_open();
    if !want {
        if let Some(tx) = running.take() {
            let _ = tx.send(Msg::Stop);
        }
    } else if running.is_none() {
        let (tx, rx) = mpsc::channel();
        let (app, notify) = (app.clone(), tx.clone());
        match thread::Builder::new().name("zodyvel-dock-volume".into()).spawn(move || listen(app, rx, notify)) {
            Ok(_) => *running = Some(tx),
            Err(e) => crate::debuglog::line(format!("dock ses paneli: dinleyici açılamadı: {e}")),
        }
    }
}

/// Biriken bildirimlerden geriye kalan iş (saf, testli).
#[derive(Debug, Default, PartialEq, Eq)]
struct Batch {
    last: Option<Live>,
    device: bool,
    stop: bool,
}

fn batch(msgs: impl IntoIterator<Item = Msg>) -> Batch {
    let mut b = Batch::default();
    for msg in msgs {
        match msg {
            Msg::Changed(live) => b.last = Some(live),
            // Önceki değerler eski aygıtındı.
            Msg::Device => {
                b.device = true;
                b.last = None;
            }
            Msg::Stop => b.stop = true,
        }
    }
    b
}

fn listen(app: AppHandle, rx: Receiver<Msg>, notify: Sender<Msg>) {
    let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    {
        let mut watch = Watch::new(notify);
        while let Ok(first) = rx.recv() {
            let b = batch(std::iter::once(first).chain(rx.try_iter()));
            if b.stop {
                break;
            }
            if b.device {
                watch.bind();
                let _ = app.emit_to(super::FLYOUT, "dock://volume-device", ());
            }
            if let Some(live) = b.last {
                let _ = app.emit_to(super::FLYOUT, "dock://volume-live", live);
            }
            thread::sleep(GAP);
        }
    }
    if com {
        unsafe { CoUninitialize() };
    }
}

struct Watch {
    enumerator: Option<IMMDeviceEnumerator>,
    client: Option<IMMNotificationClient>,
    callback: IAudioEndpointVolumeCallback,
    endpoint: Option<IAudioEndpointVolume>,
}

impl Watch {
    fn new(notify: Sender<Msg>) -> Self {
        let enumerator: Option<IMMDeviceEnumerator> = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok() };
        let client = enumerator.as_ref().and_then(|e| {
            let client: IMMNotificationClient = Devices { notify: notify.clone() }.into();
            unsafe { e.RegisterEndpointNotificationCallback(&client).ok()? };
            Some(client)
        });
        let mut watch = Self { enumerator, client, callback: Changes { notify }.into(), endpoint: None };
        watch.bind();
        watch
    }

    /// Varsayılan çıkışa kaydolur (öncekinden ayrılır).
    fn bind(&mut self) {
        self.unbind();
        let Some(enumerator) = &self.enumerator else { return };
        unsafe {
            let endpoint = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).and_then(|d| d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None));
            if let Ok(endpoint) = endpoint
                && endpoint.RegisterControlChangeNotify(&self.callback).is_ok()
            {
                self.endpoint = Some(endpoint);
            }
        }
    }

    fn unbind(&mut self) {
        if let Some(endpoint) = self.endpoint.take() {
            unsafe {
                let _ = endpoint.UnregisterControlChangeNotify(&self.callback);
            }
        }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.unbind();
        if let (Some(enumerator), Some(client)) = (&self.enumerator, self.client.take()) {
            unsafe {
                let _ = enumerator.UnregisterEndpointNotificationCallback(&client);
            }
        }
    }
}

/// Bildirimden panele gidecek değer; panelin kendi değişikliğinde None (saf, testli).
fn live(context: GUID, level: f32, muted: bool) -> Option<Live> {
    (context != FROM_PANEL).then(|| Live { level: (level * 100.0).round().clamp(0.0, 100.0) as u8, muted, dock: context == FROM_DOCK })
}

#[implement(IAudioEndpointVolumeCallback)]
struct Changes {
    notify: Sender<Msg>,
}

impl IAudioEndpointVolumeCallback_Impl for Changes_Impl {
    fn OnNotify(&self, data: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows::core::Result<()> {
        if let Some(data) = unsafe { data.as_ref() }
            && let Some(live) = live(data.guidEventContext, data.fMasterVolume, data.bMuted.as_bool())
        {
            let _ = self.notify.send(Msg::Changed(live));
        }
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct Devices {
    notify: Sender<Msg>,
}

impl IMMNotificationClient_Impl for Devices_Impl {
    fn OnDeviceStateChanged(&self, _id: &PCWSTR, _state: DEVICE_STATE) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnDeviceAdded(&self, _id: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _id: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _id: &PCWSTR) -> windows::core::Result<()> {
        if flow == eRender && role == eConsole {
            let _ = self.notify.send(Msg::Device);
        }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _id: &PCWSTR, _key: &PROPERTYKEY) -> windows::core::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn at(level: u8) -> Live {
        Live { level, muted: false, dock: false }
    }

    #[test]
    fn own_change_is_not_echoed() {
        assert_eq!(live(FROM_PANEL, 0.4, false), None);
        assert_eq!(live(FROM_DOCK, 0.4, false), Some(Live { dock: true, ..at(40) }));
        assert_eq!(live(GUID::zeroed(), 0.426, true), Some(Live { muted: true, ..at(43) }));
    }

    #[test]
    fn only_dock_windows_have_an_origin() {
        assert_eq!(origin(super::super::FLYOUT), Some(FROM_PANEL));
        assert_eq!(origin("dock"), Some(FROM_DOCK));
        assert_eq!(origin("island"), None);
    }

    #[test]
    fn last_value_wins() {
        assert_eq!(batch([Msg::Changed(at(10)), Msg::Changed(at(12))]), Batch { last: Some(at(12)), ..Batch::default() });
        // Aygıt değişince eski aygıtın değeri gönderilmez.
        assert_eq!(batch([Msg::Changed(at(10)), Msg::Device]), Batch { device: true, ..Batch::default() });
        assert_eq!(batch([Msg::Changed(at(10)), Msg::Stop]), Batch { last: Some(at(10)), stop: true, ..Batch::default() });
    }
}
