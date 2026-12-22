//! Dock'un güç paneli (arayüz: src/dock/flyout/Power.svelte): kilitle, uyku, oturumu kapat, yeniden başlat, kapat ve
//! Windows görev çubuğunu geri getir. Açık işi kapatan seçenekler panelde ikinci basışta gelir; burada sorulmaz.
//! Yalnız belgeli yollar: `LockWorkStation` (user32, `rundll32` ile), `SetSuspendState`, Windows'un `shutdown.exe`'si.

use tauri::{AppHandle, WebviewWindow};

/// Paneldeki seçim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    Lock,
    SignOut,
    Sleep,
    Restart,
    Shutdown,
}

impl Power {
    pub const ALL: [Power; 5] = [Power::Lock, Power::SignOut, Power::Sleep, Power::Restart, Power::Shutdown];

    pub fn id(self) -> &'static str {
        match self {
            Power::Lock => "lock",
            Power::SignOut => "signout",
            Power::Sleep => "sleep",
            Power::Restart => "restart",
            Power::Shutdown => "shutdown",
        }
    }

    pub fn parse(id: &str) -> Option<Power> {
        Power::ALL.into_iter().find(|p| p.id() == id)
    }

    /// `shutdown.exe` argümanları (kilit ve uyku API ile yapılır). Kapatma Başlat'taki gibi hızlı başlatmalı
    /// (`/hybrid`); hiçbiri uygulamaları zorla kapatmaz (`/f` yok): kaydedilmemiş iş varsa Windows sorar.
    pub fn shutdown_args(self) -> Option<&'static [&'static str]> {
        match self {
            Power::SignOut => Some(&["/l"]),
            Power::Restart => Some(&["/r", "/t", "0"]),
            Power::Shutdown => Some(&["/s", "/hybrid", "/t", "0"]),
            Power::Lock | Power::Sleep => None,
        }
    }
}

/// Panelden seçim; yalnız dock paneli çağırabilir. "taskbar": Windows görev çubuğu gelir, dock kapanır (tepsiyle aynı yol).
#[tauri::command]
pub fn dock_power(app: AppHandle, window: WebviewWindow, choice: String) -> Result<(), String> {
    if window.label() != super::FLYOUT {
        return Err("Bu pencere güç seçeneklerini kullanamaz.".into());
    }
    let power = Power::parse(&choice);
    if power.is_none() && choice != "taskbar" {
        return Err("Geçersiz seçim.".into());
    }
    super::dock_flyout_hide(app.clone());
    match power {
        Some(p) => {
            let _ = std::thread::Builder::new().name("zodyvel-dock-power".into()).spawn(move || run(p));
        }
        None => super::restore_now(&app),
    }
    Ok(())
}

/// Seçimi uygular (ayrı iş parçacığında).
pub fn run(choice: Power) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let system32 = std::env::var_os("SystemRoot").map(|root| std::path::PathBuf::from(root).join("System32"));
    let tool = |name: &str| system32.as_ref().map(|dir| dir.join(name)).unwrap_or_else(|| name.into());
    match choice {
        Power::Lock => {
            let _ = std::process::Command::new(tool("rundll32.exe"))
                .arg("user32.dll,LockWorkStation")
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();
        }
        Power::Sleep => unsafe {
            // Uyku (hazırda bekletme değil), uyandırma olayları açık.
            let _ = windows::Win32::System::Power::SetSuspendState(false, false, false);
        },
        other => {
            if let Some(args) = other.shutdown_args() {
                let _ = std::process::Command::new(tool("shutdown.exe")).args(args).creation_flags(CREATE_NO_WINDOW).spawn();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip() {
        for p in Power::ALL {
            assert_eq!(Power::parse(p.id()), Some(p));
        }
        assert_eq!(Power::parse(""), None);
        assert_eq!(Power::parse("format"), None);
    }

    #[test]
    fn never_forces_apps_closed() {
        for p in Power::ALL {
            if let Some(args) = p.shutdown_args() {
                assert!(!args.contains(&"/f"), "{p:?} zorla kapatmamalı");
            }
        }
        assert_eq!(Power::Lock.shutdown_args(), None);
        assert_eq!(Power::Sleep.shutdown_args(), None);
    }
}
