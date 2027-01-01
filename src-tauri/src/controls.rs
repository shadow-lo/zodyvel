//! Kontroller (müzik ayrıntısı): Wi-Fi ve Bluetooth radyoları, ses düzeyi, koyu mod.
//!
//! - Radyolar: `Windows.Devices.Radios` (Ayarlar'daki anahtarlarla aynı; uçak modu değişmez).
//! - Ses: Core Audio, varsayılan çıkış aygıtının `IAudioEndpointVolume`'u.
//! - Koyu mod: kişiselleştirme kaydı + `WM_SETTINGCHANGE "ImmersiveColorSet"` (Ayarlar'ın yaptığı gibi).
//! - Ses çıkışı: etkin çıkış aygıtları `EnumAudioEndpoints` ile listelenir; varsayılanı değiştirmek için
//!   belgelenmemiş `IPolicyConfig` (Windows'un ses ayarlarının kullandığı arayüz) üç rol için çağrılır.
//! - Gece ışığı ve rahatsız etme için resmi API yok: Windows'un ayar sayfası açılır.
//!
//! - Ekran görüntüsü: bütün ekranlar tek PNG, Ekran Görüntüleri klasörüne; ada kendini çekimden çıkarır. Bölge seçimi
//!   için Windows'un ekran alıntısı (`ms-screenclip:`) açılır.
//!
//! Arka planda iş yok: durum yalnız Kontroller ekranı açılınca ve bir ayar değiştirilince okunur.
//! WinRT/COM çağrıları ana iş parçacığını bekletmesin diye engelleyici havuzda, MTA'da yapılır.

use std::ffi::c_void;

use serde::Serialize;
use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
use windows::Networking::Connectivity::NetworkInformation;
use windows::Win32::Devices::FunctionDiscovery::{PKEY_Device_DeviceDesc, PKEY_Device_FriendlyName};
use windows::Win32::Foundation::{ERROR_SUCCESS, LPARAM, PROPERTYKEY, WPARAM};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, ERole, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eCommunications, eConsole, eMultimedia, eRender,
};
use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PropVariantToBSTR};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, STGM_READ};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, RRF_RT_REG_DWORD, RegGetValueW, RegSetKeyValueW};
use windows::Win32::UI::WindowsAndMessaging::{HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE};
use windows::core::{GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface, PCWSTR, w};

use crate::lang::tr;
use crate::win;

const PERSONALIZE: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
const APPS_LIGHT: PCWSTR = w!("AppsUseLightTheme");
const SYSTEM_LIGHT: PCWSTR = w!("SystemUsesLightTheme");

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Volume {
    /// 0–100
    pub level: u8,
    pub muted: bool,
    /// Varsayılan çıkış aygıtının gerçek adı ("Realtek(R) Audio", "Razer Barracuda X (BT)"…).
    pub device: Option<String>,
}

/// `None`: bu bilgisayarda yok ya da okunamadı (anahtar pasif görünür).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Controls {
    pub wifi: Option<bool>,
    /// Bağlı kablosuz ağın adı (Windows izin vermezse profil adı, o da yoksa boş).
    pub wifi_name: Option<String>,
    pub bluetooth: Option<bool>,
    pub volume: Option<Volume>,
    pub dark: Option<bool>,
}

/// Bir çıkış aygıtı (liste için). `id`: Core Audio uç nokta kimliği.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub id: String,
    /// Aygıtın gerçek adı ("Razer Barracuda X (BT)").
    pub name: String,
    /// Aygıt türü ("Kulaklıklar", "Hoparlör"); addan ayrı gösterilir.
    pub kind: Option<String>,
    /// Şu an varsayılan olan.
    pub default: bool,
}

/// Çıkış değişince hem yeni durum (ses düzeyi aygıta göre değişir) hem güncel liste döner.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputSwitch {
    pub controls: Controls,
    pub outputs: Vec<Output>,
}

/// Windows'un ses ayarlarının kullandığı belgelenmemiş `IPolicyConfig` (Vista sonrası düzen).
/// Yalnız `SetDefaultEndpoint` çağrılır; ondan önceki 10 metot (GetMixFormat … SetPropertyValue)
/// vtable sırasını korumak için yer tutar. Makro `windows_core` bağımlılığı istediğinden vtable elle yazıldı.
#[repr(C)]
struct PolicyConfigVtbl {
    base: IUnknown_Vtbl,
    _unused: [usize; 10],
    set_default_endpoint: unsafe extern "system" fn(this: *mut c_void, device: PCWSTR, role: ERole) -> HRESULT,
}

/// IPolicyConfig
const POLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
/// PolicyConfigClient
const POLICY_CONFIG_CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

/// `IPolicyConfig` işaretçisi; bırakılınca `Release` çağrılır.
struct PolicyConfig(IUnknown);

impl PolicyConfig {
    fn create() -> windows::core::Result<Self> {
        unsafe {
            let unknown: IUnknown = CoCreateInstance(&POLICY_CONFIG_CLIENT, None, CLSCTX_ALL)?;
            let mut raw = std::ptr::null_mut();
            unknown.query(&POLICY_CONFIG, &mut raw).ok()?;
            Ok(Self(IUnknown::from_raw(raw)))
        }
    }

    fn set_default(&self, id: &[u16], role: ERole) -> windows::core::Result<()> {
        debug_assert_eq!(id.last(), Some(&0));
        unsafe {
            let this = self.0.as_raw();
            let vtbl = *this.cast::<*const PolicyConfigVtbl>();
            ((*vtbl).set_default_endpoint)(this, PCWSTR(id.as_ptr()), role).ok()
        }
    }
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || {
        // Havuzdaki iş parçacığı daha önce katıldıysa çağrı zararsızdır.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        f()
    })
    .await
    .map_err(|_| tr("İşlem tamamlanamadı.").to_string())
}

fn radios() -> Vec<Radio> {
    let Ok(list) = Radio::GetRadiosAsync().and_then(|op| op.join()) else { return Vec::new() };
    (0..list.Size().unwrap_or(0)).filter_map(|i| list.GetAt(i).ok()).collect()
}

fn of_kind(radios: &[Radio], kind: RadioKind) -> Vec<&Radio> {
    radios.iter().filter(|r| r.Kind().is_ok_and(|k| k == kind)).collect()
}

/// Aynı türden birden çok radyo varsa biri açıksa açık sayılır.
fn radio_on(radios: &[Radio], kind: RadioKind) -> Option<bool> {
    let states: Vec<RadioState> = of_kind(radios, kind).iter().filter_map(|r| r.State().ok()).collect();
    (!states.is_empty()).then(|| states.contains(&RadioState::On))
}

fn wifi_name() -> Option<String> {
    let profile = NetworkInformation::GetInternetConnectionProfile().ok()?;
    if !profile.IsWlanConnectionProfile().ok()? {
        return None;
    }
    let ssid = profile.WlanConnectionProfileDetails().and_then(|d| d.GetConnectedSsid()).map(|s| s.to_string());
    ssid.ok().filter(|s| !s.is_empty()).or_else(|| profile.ProfileName().ok().map(|s| s.to_string()).filter(|s| !s.is_empty()))
}

fn endpoint() -> windows::core::Result<(IMMDevice, IAudioEndpointVolume)> {
    unsafe {
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let volume = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)?;
        Ok((device, volume))
    }
}

fn text_property(device: &IMMDevice, key: &PROPERTYKEY) -> Option<String> {
    unsafe {
        let store = device.OpenPropertyStore(STGM_READ).ok()?;
        let mut value = store.GetValue(key).ok()?;
        let text = PropVariantToBSTR(&value).ok().map(|b| b.to_string());
        let _ = PropVariantClear(&mut value);
        text.filter(|t| !t.is_empty())
    }
}

/// Aygıtın gerçek adı ("Razer Barracuda X (BT)") ve altına yazılacak türü ("Kulaklıklar").
/// Windows tam adı "tür (ad)" biçiminde verir; parantez içi gerçek addır.
fn split_name(kind: Option<&str>, full: Option<&str>) -> (String, Option<String>) {
    match (kind, full) {
        (Some(kind), Some(full)) => {
            let name = full.strip_prefix(kind).and_then(|r| r.strip_prefix(" (")).and_then(|r| r.strip_suffix(')')).filter(|n| !n.is_empty());
            match name {
                Some(name) => (name.to_string(), Some(kind.to_string())),
                None if full == kind => (full.to_string(), None),
                None => (full.to_string(), Some(kind.to_string())),
            }
        }
        (None, Some(text)) | (Some(text), None) => (text.to_string(), None),
        (None, None) => (tr("Ses aygıtı").to_string(), None),
    }
}

fn device_labels(device: &IMMDevice) -> (String, Option<String>) {
    let kind = text_property(device, &PKEY_Device_DeviceDesc);
    let full = text_property(device, &PKEY_Device_FriendlyName);
    split_name(kind.as_deref(), full.as_deref())
}

/// Varsayılan çıkış aygıtının gerçek adı (karonun alt satırı, oynatıcı şeridi).
fn device_name(device: &IMMDevice) -> String {
    device_labels(device).0
}

fn device_id(device: &IMMDevice) -> Option<String> {
    unsafe {
        let raw = device.GetId().ok()?;
        let id = raw.to_string().ok();
        CoTaskMemFree(Some(raw.as_ptr().cast()));
        id.filter(|i| !i.is_empty())
    }
}

fn outputs() -> windows::core::Result<Vec<Output>> {
    unsafe {
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let default = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok().and_then(|d| device_id(&d));
        let list = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let mut outputs = Vec::new();
        for i in 0..list.GetCount()? {
            let Ok(device) = list.Item(i) else { continue };
            let Some(id) = device_id(&device) else { continue };
            let (name, kind) = device_labels(&device);
            let default = default.as_deref() == Some(id.as_str());
            outputs.push(Output { id, name, kind, default });
        }
        Ok(outputs)
    }
}

/// Yalnız listedeki (etkin) bir aygıt seçilebilir; başka dizeler Windows'a hiç ulaşmaz.
fn listed<'a>(outputs: &'a [Output], id: &str) -> Option<&'a Output> {
    outputs.iter().find(|o| o.id == id)
}

fn set_output(id: &str) -> Result<(), String> {
    let list = outputs().map_err(|_| tr("Ses aygıtları okunamadı.").to_string())?;
    if listed(&list, id).is_none() {
        return Err(tr("Bu ses aygıtı artık kullanılamıyor.").into());
    }
    let failed = |_| tr("Ses çıkışı değiştirilemedi.").to_string();
    let policy = PolicyConfig::create().map_err(failed)?;
    let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
    for role in [eConsole, eMultimedia, eCommunications] {
        policy.set_default(&wide, role).map_err(failed)?;
    }
    Ok(())
}

fn volume() -> Option<Volume> {
    let (device, endpoint) = endpoint().ok()?;
    unsafe {
        let level = endpoint.GetMasterVolumeLevelScalar().ok()?;
        let muted = endpoint.GetMute().ok()?.as_bool();
        Some(Volume { level: (level * 100.0).round().clamp(0.0, 100.0) as u8, muted, device: Some(device_name(&device)) })
    }
}

fn read_dword(name: PCWSTR) -> Option<u32> {
    let mut value = 0u32;
    let mut size = 4u32;
    let status = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, PERSONALIZE, name, RRF_RT_REG_DWORD, None, Some((&raw mut value).cast()), Some(&mut size))
    };
    (status == ERROR_SUCCESS).then_some(value)
}

fn dark() -> Option<bool> {
    read_dword(APPS_LIGHT).map(|light| light == 0)
}

fn read() -> Controls {
    let radios = radios();
    let wifi = radio_on(&radios, RadioKind::WiFi);
    Controls {
        wifi,
        wifi_name: if wifi == Some(true) { wifi_name() } else { None },
        bluetooth: radio_on(&radios, RadioKind::Bluetooth),
        volume: volume(),
        dark: dark(),
    }
}

fn set_radio(kind: RadioKind, on: bool) -> Result<(), String> {
    let denied = || tr("Windows bu ayarı değiştirmeye izin vermedi.").to_string();
    let access = Radio::RequestAccessAsync().and_then(|op| op.join()).map_err(|_| denied())?;
    if access != RadioAccessStatus::Allowed {
        return Err(denied());
    }
    let radios = radios();
    let targets = of_kind(&radios, kind);
    if targets.is_empty() {
        return Err(tr("Bu bilgisayarda bulunamadı.").into());
    }
    let state = if on { RadioState::On } else { RadioState::Off };
    for radio in targets {
        let status = radio.SetStateAsync(state).and_then(|op| op.join()).map_err(|_| denied())?;
        if status != RadioAccessStatus::Allowed {
            return Err(denied());
        }
    }
    Ok(())
}

/// `from`: değişikliği yapanın olay bağlamı (dock/volume.rs); ses bildirimi onunla geri gelir.
fn set_volume(level: Option<u8>, muted: Option<bool>, from: Option<GUID>) -> Result<(), String> {
    let context = from.as_ref().map_or(std::ptr::null(), std::ptr::from_ref);
    let (_, endpoint) = endpoint().map_err(|_| tr("Ses aygıtı bulunamadı.").to_string())?;
    unsafe {
        if let Some(level) = level {
            endpoint.SetMasterVolumeLevelScalar(f32::from(level.min(100)) / 100.0, context).map_err(|e| e.message())?;
        }
        if let Some(muted) = muted {
            endpoint.SetMute(muted, context).map_err(|e| e.message())?;
        }
    }
    Ok(())
}

fn set_dark(on: bool) -> Result<(), String> {
    let light: u32 = if on { 0 } else { 1 };
    for name in [APPS_LIGHT, SYSTEM_LIGHT] {
        let status = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, PERSONALIZE, name, REG_DWORD.0, Some((&raw const light).cast()), 4) };
        if status != ERROR_SUCCESS {
            return Err(tr("Tema ayarı yazılamadı.").into());
        }
    }
    // Açık pencereler (Explorer, görev çubuğu, uygulamalar) yeni temaya geçsin; asılı pencere beklenmez.
    unsafe {
        SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(w!("ImmersiveColorSet").as_ptr() as isize), SMTO_ABORTIFHUNG, 200, None);
    }
    Ok(())
}

fn settings_page(page: &str) -> Option<&'static str> {
    Some(match page {
        "wifi" => "ms-settings:network-wifi",
        "bluetooth" => "ms-settings:bluetooth",
        "sound" => "ms-settings:sound",
        "nightlight" => "ms-settings:nightlight",
        "notifications" => "ms-settings:notifications",
        // Ekran görüntüsü › Bölge seç: Windows'un kendi ekran alıntısı (Win+Shift+S ile aynı).
        "screenclip" => "ms-screenclip:",
        _ => return None,
    })
}

#[tauri::command]
pub async fn controls_read() -> Result<Controls, String> {
    blocking(read).await
}

#[tauri::command]
pub async fn controls_radio(kind: String, on: bool) -> Result<Controls, String> {
    let kind = match kind.as_str() {
        "wifi" => RadioKind::WiFi,
        "bluetooth" => RadioKind::Bluetooth,
        _ => return Err(tr("Geçersiz radyo.").into()),
    };
    blocking(move || set_radio(kind, on).map(|()| read())).await?
}

#[tauri::command]
pub async fn controls_volume(window: tauri::WebviewWindow, level: Option<u8>, muted: Option<bool>) -> Result<(), String> {
    change_volume(level, muted, crate::dock::volume::origin(window.label())).await
}

pub async fn change_volume(level: Option<u8>, muted: Option<bool>, from: Option<GUID>) -> Result<(), String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    // Kaydırıcı sürüklenirken çağrılar sırasız işleyebilir (her biri ayrı iş parçacığı): sıra numarası ve tek kilitle
    // yalnız en son ses düzeyi uygulanır, eski değer yenisini ezmez (1-P1-11). Sessize alma hiç atlanmaz.
    static SEQ: AtomicU64 = AtomicU64::new(0);
    static APPLY: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let seq = SEQ.fetch_add(1, Ordering::SeqCst) + 1;
    blocking(move || {
        let _turn = APPLY.lock().unwrap_or_else(|p| p.into_inner());
        if muted.is_none() && SEQ.load(Ordering::SeqCst) != seq {
            return Ok(());
        }
        set_volume(level, muted, from)
    })
    .await?
}

#[tauri::command]
pub async fn controls_dark(on: bool) -> Result<Controls, String> {
    blocking(move || set_dark(on).map(|()| read())).await?
}

#[tauri::command]
pub async fn controls_outputs() -> Result<Vec<Output>, String> {
    blocking(|| outputs().map_err(|_| tr("Ses aygıtları okunamadı.").to_string())).await?
}

#[tauri::command]
pub async fn controls_output(id: String) -> Result<OutputSwitch, String> {
    blocking(move || {
        set_output(&id)?;
        Ok(OutputSwitch { controls: read(), outputs: outputs().unwrap_or_default() })
    })
    .await?
}

#[tauri::command]
pub fn controls_open(page: String) -> Result<(), String> {
    let uri = settings_page(&page).ok_or(tr("Geçersiz sayfa."))?;
    if win::shell_open(uri) { Ok(()) } else { Err(tr("Ayarlar açılamadı.").into()) }
}

// ---------------------------------------------------------------- ekran görüntüsü
//
// Kontroller › Ekran görüntüsü: bütün ekranlar (sanal masaüstü) tek PNG olarak Windows'un "Ekran Görüntüleri"
// klasörüne yazılır (Win+PrtScn ile aynı yer). Ada çekim anında kendini görüntüden çıkarır
// (`WDA_EXCLUDEFROMCAPTURE`, Windows 10 2004+; desteklenmezse ada da görüntüde kalır, başka bir şey bozulmaz).
// Dosya yolu arayüze gitmez: arayüz yalnız adı görür; "Aç" ve "Klasörde göster" son çekilen dosyada çalışır,
// başka bir yol verilemez. Ağ yok, arka planda iş yok: yalnız düğmeye basınca.

static LAST_SHOT: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);

/// Windows'un Ekran Görüntüleri klasörü (yoksa oluşturulur); okunamazsa Resimler\Ekran Görüntüleri.
fn screenshots_dir() -> Option<std::path::PathBuf> {
    use windows::Win32::UI::Shell::{FOLDERID_Pictures, FOLDERID_Screenshots, KF_FLAG_CREATE, SHGetKnownFolderPath};
    let known = |id: &GUID| -> Option<std::path::PathBuf> {
        unsafe {
            let p = SHGetKnownFolderPath(id, KF_FLAG_CREATE, None).ok()?;
            let path = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as *const c_void));
            path.map(std::path::PathBuf::from)
        }
    };
    known(&FOLDERID_Screenshots).or_else(|| {
        let dir = known(&FOLDERID_Pictures)?.join("Screenshots");
        std::fs::create_dir_all(&dir).ok()?;
        Some(dir)
    })
}

/// "Zodyvel 2026-12-18 19.42.05.png"; aynı saniyede ikinci çekim " (2)" alır.
fn shot_name(t: (i32, u32, u32, u32, u32, u32), n: u32) -> String {
    let (y, mo, d, h, mi, s) = t;
    let extra = if n > 1 { format!(" ({n})") } else { String::new() };
    format!("Zodyvel {y:04}-{mo:02}-{d:02} {h:02}.{mi:02}.{s:02}{extra}.png")
}

/// Sanal masaüstünün (bütün ekranlar) RGB görüntüsü.
fn grab_screen() -> Result<(Vec<u8>, i32, i32), String> {
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleBitmap, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
        DeleteObject, GetDC, GetDIBits, HGDIOBJ, ROP_CODE, ReleaseDC, SRCCOPY, SelectObject,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN};
    let (x, y, w, h) = unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    };
    if w <= 0 || h <= 0 {
        return Err(tr("Ekran boyutu okunamadı.").into());
    }
    let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
    unsafe {
        let screen = GetDC(None);
        if screen.is_invalid() {
            return Err(tr("Ekran alınamadı.").into());
        }
        let mem = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(mem, HGDIOBJ(bmp.0));
        let copied = BitBlt(mem, 0, 0, w, h, Some(screen), x, y, ROP_CODE(SRCCOPY.0 | CAPTUREBLT.0));
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let rows = GetDIBits(mem, bmp, 0, h as u32, Some(bgra.as_mut_ptr().cast::<c_void>()), &mut bi, DIB_RGB_COLORS);
        SelectObject(mem, old);
        let _ = DeleteObject(HGDIOBJ(bmp.0));
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        if copied.is_err() || rows == 0 {
            return Err(tr("Ekran görüntüsü alınamadı.").into());
        }
    }
    let rgb = bgra.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0]]).collect();
    Ok((rgb, w, h))
}

fn encode_png(rgb: &[u8], w: i32, h: i32) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, w as u32, h as u32);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    e.set_compression(png::Compression::Fast);
    let mut writer = e.write_header().map_err(|_| tr("PNG yazılamadı.").to_owned())?;
    writer.write_image_data(rgb).map_err(|_| tr("PNG yazılamadı.").to_owned())?;
    drop(writer);
    Ok(out)
}

/// Adayı çekimden çıkarır, ekranı alır, eski hâline döndürür ve dosyayı yazar.
fn take_shot(island: Option<win::Hwnd>) -> Result<std::path::PathBuf, String> {
    use windows::Win32::UI::WindowsAndMessaging::{SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE};
    let dir = screenshots_dir().ok_or(tr("Ekran Görüntüleri klasörü bulunamadı."))?;
    let hidden = island.is_some_and(|h| unsafe { SetWindowDisplayAffinity(h.raw(), WDA_EXCLUDEFROMCAPTURE) }.is_ok());
    if hidden {
        // DWM yeni ayarı bir sonraki karede uygular.
        std::thread::sleep(std::time::Duration::from_millis(60));
    }
    let grabbed = grab_screen();
    if let (true, Some(h)) = (hidden, island) {
        let _ = unsafe { SetWindowDisplayAffinity(h.raw(), WDA_NONE) };
    }
    let (rgb, w, h) = grabbed?;
    let bytes = encode_png(&rgb, w, h)?;
    let (y, mo, d, hh, mi, s, _) = win::local_time();
    for n in 1..100 {
        let path = dir.join(shot_name((y, mo, d, hh, mi, s), n));
        // create_new: var olan dosyanın üstüne asla yazılmaz.
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                use std::io::Write;
                file.write_all(&bytes).map_err(|_| tr("Dosya yazılamadı.").to_owned())?;
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return Err(tr("Dosya yazılamadı.").into()),
        }
    }
    Err(tr("Dosya yazılamadı.").into())
}

/// Tam ekran görüntüsü alır; dönen değer yalnız dosya adıdır (yol arayüze gitmez).
#[tauri::command]
pub async fn controls_screenshot(window: tauri::WebviewWindow) -> Result<String, String> {
    let island = window.hwnd().ok().map(win::Hwnd::new);
    let path = blocking(move || take_shot(island)).await??;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    *LAST_SHOT.lock().unwrap_or_else(|p| p.into_inner()) = Some(path);
    Ok(name)
}

/// Son çekilen görüntüyü açar (`file`) ya da Gezgin'de seçili gösterir (`folder`). Başka yol kabul edilmez.
#[tauri::command]
pub fn controls_screenshot_open(target: String) -> Result<(), String> {
    let path = LAST_SHOT.lock().unwrap_or_else(|p| p.into_inner()).clone().ok_or(tr("Görüntü bulunamadı."))?;
    if !path.is_file() {
        return Err(tr("Görüntü taşınmış ya da silinmiş.").into());
    }
    match target.as_str() {
        "file" => {
            if win::shell_open(&path.to_string_lossy()) { Ok(()) } else { Err(tr("Görüntü açılamadı.").into()) }
        }
        "folder" => {
            use std::os::windows::process::CommandExt;
            std::process::Command::new(win::windows_dir().join("explorer.exe"))
                .raw_arg(format!("/select,\"{}\"", path.display()))
                .spawn()
                .map(|_| ())
                .map_err(|_| tr("Klasör açılamadı.").into())
        }
        _ => Err(tr("Geçersiz istek.").into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_settings_pages_open() {
        assert_eq!(settings_page("nightlight"), Some("ms-settings:nightlight"));
        assert_eq!(settings_page("sound"), Some("ms-settings:sound"));
        assert_eq!(settings_page("notifications"), Some("ms-settings:notifications"));
        assert_eq!(settings_page("ms-settings:privacy"), None);
        assert_eq!(settings_page(""), None);
        assert_eq!(settings_page("screenclip"), Some("ms-screenclip:"));
    }

    #[test]
    fn screenshot_names_are_sortable_and_unique() {
        assert_eq!(shot_name((2026, 12, 18, 9, 4, 5), 1), "Zodyvel 2026-12-18 09.04.05.png");
        assert_eq!(shot_name((2026, 12, 18, 9, 4, 5), 2), "Zodyvel 2026-12-18 09.04.05 (2).png");
    }

    fn out(id: &str, name: &str) -> Output {
        Output { id: id.into(), name: name.into(), kind: None, default: false }
    }

    #[test]
    fn only_listed_outputs_are_selectable() {
        let list = vec![out("{0.0.0.00000000}.{aaa}", "Hoparlör"), out("{0.0.0.00000000}.{bbb}", "Kulaklık")];
        assert!(listed(&list, "{0.0.0.00000000}.{bbb}").is_some());
        assert!(listed(&list, "{0.0.0.00000000}.{ccc}").is_none());
        assert!(listed(&list, "").is_none());
        assert!(listed(&[], "{0.0.0.00000000}.{aaa}").is_none());
    }

    #[test]
    fn real_device_name_is_split_from_kind() {
        let check = |kind, full, name: &str, expected: Option<&str>| {
            assert_eq!(split_name(kind, full), (name.to_string(), expected.map(String::from)));
        };
        check(Some("Speaker"), Some("Speaker (Realtek(R) Audio)"), "Realtek(R) Audio", Some("Speaker"));
        check(Some("Kulaklıklar"), Some("Kulaklıklar (Razer Barracuda X (BT))"), "Razer Barracuda X (BT)", Some("Kulaklıklar"));
        // Parantezsiz ya da tür adıyla başlamayan tam ad olduğu gibi kalır.
        check(Some("Hoparlör"), Some("Hoparlör"), "Hoparlör", None);
        check(Some("Hoparlör"), Some("USB Ses Aygıtı"), "USB Ses Aygıtı", Some("Hoparlör"));
        check(Some("Hoparlör"), Some("Hoparlör ()"), "Hoparlör ()", Some("Hoparlör"));
        check(None, Some("Monitör (HDMI)"), "Monitör (HDMI)", None);
        check(Some("Hoparlör"), None, "Hoparlör", None);
        check(None, None, "Ses aygıtı", None);
    }

    /// Çıkış aygıtlarını yalnız listeler (varsayılanı DEĞİŞTİRMEZ); adlar yazdırılır, kimlikler yazdırılmaz.
    #[test]
    #[ignore]
    fn lists_real_outputs() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let list = outputs().expect("aygıtlar listelenmeli");
        println!("çıkış_sayısı={} varsayılan_var={}", list.len(), list.iter().any(|o| o.default));
        for o in &list {
            println!("aygıt ad={:?} tür={:?} varsayılan={}", o.name, o.kind, o.default);
        }
        assert!(list.iter().filter(|o| o.default).count() <= 1);
        // Arayüz kaydı var mı: nesne yaratılır, hiçbir metot çağrılmaz.
        let created = PolicyConfig::create().is_ok();
        println!("policy_config_oluştu={created}");
    }

    /// Bu bilgisayardaki durumu yalnız okur (hiçbir ayarı değiştirmez); ağ adı yazdırılmaz.
    #[test]
    #[ignore]
    fn reads_real_controls() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let c = read();
        // İzin istemek bir şey değiştirmez; masaüstü uygulamasına Windows'un ne dediğini gösterir.
        let access = Radio::RequestAccessAsync().and_then(|op| op.join()).map(|a| a == RadioAccessStatus::Allowed);
        println!("radyo_izni={access:?}");
        println!(
            "wifi={:?} ağ_adı_var={} bluetooth={:?} ses={:?} koyu={:?}",
            c.wifi,
            c.wifi_name.is_some(),
            c.bluetooth,
            c.volume.as_ref().map(|v| (v.level, v.muted, v.device.clone())),
            c.dark
        );
    }
}
