//! Uygulama bazlı ses mikseri (deneme, Dock ses paneli için): varsayılan çıkış aygıtının ses oturumları.
//!
//! - Liste: `IAudioSessionManager2` → `IAudioSessionEnumerator`; her oturum için `IAudioSessionControl2`
//!   (süreç kimliği, görünen ad, durum, sistem sesleri mi) ve `ISimpleAudioVolume` (düzey, sessiz).
//! - Aynı süreç birden çok oturum açabilir (tarayıcılar); listede süreç başına tek satır olur, ayar o sürecin
//!   bütün oturumlarına uygulanır. Sistem sesleri oturumu (`IsSystemSoundsSession`) ayrı alanda döner.
//! - Arka planda iş yok: yalnız çağrıldığında okunur/yazılır. Çağıran iş parçacığı COM'a katılmış olmalı
//!   (`controls.rs`'teki gibi engelleyici havuzda MTA).
//!
//! Tauri komutları `widgets.rs`'te (Dock ses paneli, "Uygulama sesleri").

use serde::Serialize;
use windows::Win32::Foundation::{CloseHandle, S_OK};
use windows::Win32::Media::Audio::{
    AudioSessionStateActive, AudioSessionStateExpired, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
    ISimpleAudioVolume, MMDeviceEnumerator, eConsole, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows::core::{Interface, PWSTR};
use crate::lang::tr;

/// Tek satır: bir süreç (ya da sistem sesleri).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSession {
    pub pid: u32,
    /// Exe dosya adı ("Spotify.exe"); süreç açılamazsa `None`.
    pub exe: Option<String>,
    /// Gösterilecek ad: oturumun görünen adı, yoksa exe adı uzantısız.
    pub name: String,
    /// 0–100
    pub level: u8,
    pub muted: bool,
    /// Şu an ses çalıyor (oturum etkin).
    pub active: bool,
    pub system: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mixer {
    /// Sistem sesleri oturumu (ayrı gösterilir).
    pub system: Option<AppSession>,
    /// Uygulamalar: önce çalanlar, sonra ada göre.
    pub apps: Vec<AppSession>,
}

/// Ayarın hedefi.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    System,
    Pid(u32),
}

// ---------------------------------------------------------------------------------------------
// Saf mantık
// ---------------------------------------------------------------------------------------------

/// Görünen ad: oturumun adı (kaynak dizesi "@%SystemRoot%\…" değilse), yoksa exe adı uzantısız.
pub fn label(display: Option<&str>, exe: Option<&str>) -> String {
    if let Some(d) = display.map(str::trim).filter(|d| !d.is_empty() && !d.starts_with('@')) {
        return d.to_string();
    }
    match exe {
        Some(exe) => {
            let stem = exe.rsplit_once('.').filter(|(s, ext)| !s.is_empty() && ext.eq_ignore_ascii_case("exe")).map_or(exe, |(s, _)| s);
            stem.to_string()
        }
        None => tr("Uygulama").to_string(),
    }
}

/// 0.0–1.0 → 0–100 (yuvarlanır, taşmaz).
pub fn to_percent(scalar: f32) -> u8 {
    (scalar.clamp(0.0, 1.0) * 100.0).round() as u8
}

/// 0–100 → 0.0–1.0
pub fn to_scalar(level: u8) -> f32 {
    f32::from(level.min(100)) / 100.0
}

/// Ham oturumlar → liste: sistem seslerini ayırır, süreç başına birleştirir (biri çalıyorsa çalıyor, biri
/// sessiz değilse sessiz değil, düzey en yükseği), sıralar (çalanlar önce, sonra ada göre büyük/küçük harf
/// duyarsız, eşitse pid).
pub fn arrange(sessions: Vec<AppSession>) -> Mixer {
    let mut mixer = Mixer::default();
    for s in sessions {
        if s.system {
            match &mut mixer.system {
                Some(sys) => merge(sys, &s),
                None => mixer.system = Some(s),
            }
            continue;
        }
        match mixer.apps.iter_mut().find(|a| a.pid == s.pid) {
            Some(app) => merge(app, &s),
            None => mixer.apps.push(s),
        }
    }
    mixer.apps.sort_by(|a, b| b.active.cmp(&a.active).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())).then(a.pid.cmp(&b.pid)));
    mixer
}

fn merge(into: &mut AppSession, other: &AppSession) {
    into.active |= other.active;
    into.muted &= other.muted;
    into.level = into.level.max(other.level);
    if into.exe.is_none() {
        into.exe.clone_from(&other.exe);
    }
}

// ---------------------------------------------------------------------------------------------
// Core Audio
// ---------------------------------------------------------------------------------------------

/// Bir oturum: kontrol + ses arayüzü.
struct Raw {
    control: IAudioSessionControl2,
    volume: ISimpleAudioVolume,
    pid: u32,
    system: bool,
}

fn sessions() -> windows::core::Result<Vec<Raw>> {
    unsafe {
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let manager = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)?;
        let list = manager.GetSessionEnumerator()?;
        let mut out = Vec::new();
        for i in 0..list.GetCount()? {
            let Ok(session) = list.GetSession(i) else { continue };
            let Ok(control) = session.cast::<IAudioSessionControl2>() else { continue };
            // Süreci kapanmış oturumlar bir süre listede kalır.
            if control.GetState().is_ok_and(|s| s == AudioSessionStateExpired) {
                continue;
            }
            let Ok(volume) = control.cast::<ISimpleAudioVolume>() else { continue };
            let pid = control.GetProcessId().unwrap_or(0);
            // S_OK: sistem sesleri; S_FALSE: değil.
            let system = control.IsSystemSoundsSession() == S_OK;
            out.push(Raw { control, volume, pid, system });
        }
        Ok(out)
    }
}

fn take_pwstr(raw: PWSTR) -> Option<String> {
    if raw.is_null() {
        return None;
    }
    unsafe {
        let text = raw.to_string().ok();
        CoTaskMemFree(Some(raw.as_ptr().cast()));
        text.filter(|t| !t.is_empty())
    }
}

/// Sürecin exe dosyasının tam yolu (simge için).
pub fn exe_path(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(process);
        if !ok {
            return None;
        }
        Some(String::from_utf16_lossy(&buf[..len as usize])).filter(|p| !p.is_empty())
    }
}

/// Sürecin exe dosya adı ("Spotify.exe").
fn exe_name(pid: u32) -> Option<String> {
    exe_path(pid)?.rsplit(['\\', '/']).next().map(str::to_string).filter(|n| !n.is_empty())
}

fn describe(raw: &Raw) -> AppSession {
    unsafe {
        let display = raw.control.GetDisplayName().ok().and_then(take_pwstr);
        let exe = exe_name(raw.pid);
        let name = if raw.system { tr("Sistem sesleri").to_string() } else { label(display.as_deref(), exe.as_deref()) };
        AppSession {
            pid: raw.pid,
            exe,
            name,
            level: raw.volume.GetMasterVolume().map(to_percent).unwrap_or(0),
            muted: raw.volume.GetMute().is_ok_and(|m| m.as_bool()),
            active: raw.control.GetState().is_ok_and(|s| s == AudioSessionStateActive),
            system: raw.system,
        }
    }
}

/// Varsayılan çıkış aygıtının oturumları.
pub fn list() -> Result<Mixer, String> {
    let raw = sessions().map_err(|_| tr("Ses oturumları okunamadı.").to_string())?;
    Ok(arrange(raw.iter().map(describe).collect()))
}

fn matches(raw: &Raw, target: Target) -> bool {
    match target {
        Target::System => raw.system,
        Target::Pid(pid) => !raw.system && raw.pid == pid,
    }
}

/// Hedefin bütün oturumlarına uygular; hiç oturum yoksa ya da hepsi başarısızsa hata.
fn apply(target: Target, f: impl Fn(&ISimpleAudioVolume) -> windows::core::Result<()>) -> Result<(), String> {
    let raw = sessions().map_err(|_| tr("Ses oturumları okunamadı.").to_string())?;
    let targets: Vec<&Raw> = raw.iter().filter(|r| matches(r, target)).collect();
    if targets.is_empty() {
        return Err(tr("Bu uygulama artık ses çalmıyor.").into());
    }
    let ok = targets.iter().filter(|r| f(&r.volume).is_ok()).count();
    if ok == 0 { Err(tr("Ses düzeyi değiştirilemedi.").into()) } else { Ok(()) }
}

/// Tek uygulamanın (ya da sistem seslerinin) düzeyi, 0–100.
pub fn set_level(target: Target, level: u8) -> Result<(), String> {
    let scalar = to_scalar(level);
    apply(target, |v| unsafe { v.SetMasterVolume(scalar, std::ptr::null()) })
}

/// Sessize al / aç.
pub fn set_mute(target: Target, muted: bool) -> Result<(), String> {
    apply(target, |v| unsafe { v.SetMute(muted, std::ptr::null()) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(pid: u32, name: &str, active: bool) -> AppSession {
        AppSession { pid, exe: Some(format!("{name}.exe")), name: name.into(), level: 50, muted: false, active, system: false }
    }

    #[test]
    fn label_prefers_display_name() {
        assert_eq!(label(Some("Spotify"), Some("Spotify.exe")), "Spotify");
        assert_eq!(label(Some("  "), Some("chrome.exe")), "chrome");
        assert_eq!(label(Some("@%SystemRoot%\\System32\\AudioSrv.Dll,-202"), Some("x.EXE")), "x");
        assert_eq!(label(None, Some("noext")), "noext");
        assert_eq!(label(None, Some(".exe")), ".exe");
        assert_eq!(label(None, None), "Uygulama");
    }

    #[test]
    fn percent_round_trip() {
        assert_eq!(to_percent(0.0), 0);
        assert_eq!(to_percent(0.505), 51);
        assert_eq!(to_percent(1.7), 100);
        assert_eq!(to_percent(-1.0), 0);
        assert_eq!(to_scalar(150), 1.0);
        assert_eq!(to_percent(to_scalar(37)), 37);
    }

    #[test]
    fn arrange_separates_system_and_sorts() {
        let mut sys = s(0, "Sistem sesleri", false);
        sys.system = true;
        let list = vec![s(30, "zoom", false), sys.clone(), s(20, "Brave", false), s(10, "spotify", true)];
        let m = arrange(list);
        assert_eq!(m.system, Some(sys));
        let names: Vec<&str> = m.apps.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["spotify", "Brave", "zoom"]);
    }

    #[test]
    fn arrange_merges_same_process() {
        let mut a = s(5, "chrome", false);
        a.muted = true;
        a.level = 20;
        let mut b = s(5, "chrome", true);
        b.level = 80;
        b.muted = false;
        let m = arrange(vec![a, b, s(6, "chrome", false)]);
        assert_eq!(m.apps.len(), 2);
        let first = &m.apps[0];
        assert_eq!((first.pid, first.active, first.muted, first.level), (5, true, false, 80));
    }

    /// Gerçek aygıt: `cargo test --lib mixer -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_device_list() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let m = list().expect("liste");
        println!("sistem: {:?}", m.system);
        for a in &m.apps {
            println!("{a:?}");
        }
        // Yazma yolu: değeri değiştirmeden aynısını geri yazar (kullanıcının sesi oynamaz).
        if let Some(a) = m.apps.first() {
            println!("set_level aynı değer: {:?}", set_level(Target::Pid(a.pid), a.level));
            println!("set_mute aynı değer: {:?}", set_mute(Target::Pid(a.pid), a.muted));
        }
        if let Some(sys) = &m.system {
            println!("sistem set_level aynı değer: {:?}", set_level(Target::System, sys.level));
        }
        println!("olmayan pid: {:?}", set_level(Target::Pid(u32::MAX), 50));
    }
}
