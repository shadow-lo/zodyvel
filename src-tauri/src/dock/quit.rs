//! Gizli simge menüsündeki "Uygulamayı kapat": önce nazikçe, zorla kapatma yalnız kullanıcı onaylarsa.
//!
//! Tepsi uygulamaları pencereleri kapanınca durmaz. Sıra: (1) görünen pencerelere normal kapatma isteği (uygulama
//! "kaydedilsin mi" diye sorabilir; pencere açık kaldıkça sonraki adıma geçilmez), (2) pencere kalmayınca Windows'un
//! oturum kapanış sorusu (`WM_QUERYENDSESSION`), yalnız uygulamanın bütün pencereleri kabul ederse `WM_ENDSESSION`.
//! Restart Manager (`RmShutdown`) denendi ve seçilmedi: zorlama istenmese de "hayır" diyen uygulamayı kapatıyordu.
//!
//! `NAZIK` içinde kapanmayan uygulama için arayüz sorar; `force` ancak o sorunun sorulduğu simge için kabul edilir.

use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::AppHandle;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
use windows::Win32::UI::WindowsAndMessaging::{SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_ENDSESSION, WM_QUERYENDSESSION};

use super::{menu, peek, tray, winwatch};
use crate::lang::tr;

/// Nazik isteğe tanınan süre; sonra kullanıcıya sorulur.
const NAZIK: Duration = Duration::from_secs(5);
/// Zorla sonlandırmadan sonra süreçlerin gitmesi için bekleme.
const ZORLA: Duration = Duration::from_secs(2);
const ADIM: Duration = Duration::from_millis(200);
/// `ENDSESSION_CLOSEAPP` (WinUser.h): oturum değil, yalnız uygulama kapanıyor.
const CLOSEAPP: LPARAM = LPARAM(1);

/// "Zorla kapatılsın mı?" sorusu gösterilen simge.
static ASKED: Mutex<Option<String>> = Mutex::new(None);

fn asked() -> std::sync::MutexGuard<'static, Option<String>> {
    ASKED.lock().unwrap_or_else(|p| p.into_inner())
}

/// Menü kapandı: soru da düşer.
pub fn forget() {
    *asked() = None;
}

/// Bu uygulama buradan kapatılabilir mi: Windows'un kendi parçaları ve Zodyvel hariç (saf, testli).
pub fn allowed(path: &str, own: &Path, windows_dir: &Path) -> bool {
    let path = path.to_lowercase();
    let own = own.to_string_lossy().to_lowercase();
    let system = format!("{}\\", windows_dir.to_string_lossy().to_lowercase().trim_end_matches('\\'));
    path.contains('\\') && path != own && !path.starts_with(&system)
}

pub fn can_quit(path: &str) -> bool {
    std::env::current_exe().is_ok_and(|own| allowed(path, &own, &crate::win::windows_dir()))
}

/// Zodyvel'in kendisi mi: menüdeki satır onu tepsideki "Çıkış" gibi kapatır.
pub fn is_own(path: &str) -> bool {
    std::env::current_exe().is_ok_and(|own| own.to_string_lossy().to_lowercase() == path.to_lowercase())
}

/// Uygulamayı kapatır. Dönüş: kapandı mı. `force` yalnız nazik istek başarısız olup soru gösterildikten sonra.
#[tauri::command]
pub async fn dock_tray_quit(app: AppHandle, id: String, force: bool) -> Result<bool, String> {
    if !super::current_prefs(&app).enabled {
        return Err(tr("Dock kapalı.").into());
    }
    let row = format!("tray-quit|{id}");
    if !menu::shows(&row) {
        return Err(tr("Menü öğesi bulunamadı.").into());
    }
    let was_asked = asked().take().is_some_and(|a| a == id);
    if force && !was_asked {
        return Err(tr("Önce nazikçe kapatılmalı.").into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let path = tray::path_of(&id).ok_or(tr("Simge bulunamadı."))?;
        if is_own(&path) {
            // Görev çubuğu ve pencereler olağan çıkış yolunda geri verilir (main.rs).
            app.exit(0);
            return Ok(true);
        }
        if !can_quit(&path) {
            return Err(tr("Simge bulunamadı.").into());
        }
        let closed = if force { terminate(&path) } else { ask_to_close(&path) };
        if !closed && menu::shows(&row) {
            *asked() = Some(id);
        }
        Ok(closed)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// `pids` içinden hâlâ çalışan var mı (uygulama kendini yeniden başlattıysa yeni süreç sayılmaz).
fn alive(path: &str, pids: &[u32]) -> bool {
    tray::pids_of(path).iter().any(|p| pids.contains(p))
}

fn wait_gone(path: &str, pids: &[u32], limit: Duration) -> bool {
    let start = Instant::now();
    while alive(path, pids) {
        if start.elapsed() >= limit {
            return false;
        }
        std::thread::sleep(ADIM);
    }
    true
}

fn ask_to_close(path: &str) -> bool {
    let start = Instant::now();
    let pids = tray::pids_of(path);
    let windows = winwatch::windows_of(path);
    for &hwnd in &windows {
        peek::request_close(hwnd);
    }
    winwatch::expect_gone(&windows);
    while alive(path, &pids) && start.elapsed() < NAZIK {
        std::thread::sleep(ADIM);
        if winwatch::windows_of(path).is_empty() {
            end_session(&winwatch::all_windows_of(&pids));
            return wait_gone(path, &pids, NAZIK.saturating_sub(start.elapsed()).max(ZORLA));
        }
    }
    !alive(path, &pids)
}

/// Windows'un oturum kapanışındaki soru ve bildirim. Bir pencere bile kabul etmezse (ya da yanıt vermezse) kapanış
/// bildirilmez, soruyu kabul edenlere vazgeçildiği söylenir.
fn end_session(windows: &[u64]) {
    let send = |hwnd: u64, msg: u32, wparam: usize| {
        let mut answer = 0usize;
        let sent = unsafe {
            SendMessageTimeoutW(HWND(hwnd as *mut _), msg, WPARAM(wparam), CLOSEAPP, SMTO_ABORTIFHUNG, 1000, Some(&raw mut answer))
        };
        sent.0 != 0 && answer != 0
    };
    let agreed = windows.iter().take_while(|&&hwnd| send(hwnd, WM_QUERYENDSESSION, 0)).count();
    let all = agreed == windows.len();
    for &hwnd in &windows[..agreed] {
        send(hwnd, WM_ENDSESSION, usize::from(all));
    }
}

/// Yalnız kullanıcı onayıyla: uygulamanın süreçlerini sonlandırır.
fn terminate(path: &str) -> bool {
    let pids = tray::pids_of(path);
    for &pid in &pids {
        if let Ok(process) = unsafe { OpenProcess(PROCESS_TERMINATE, false, pid) } {
            unsafe {
                let _ = TerminateProcess(process, 1);
                let _ = CloseHandle(process);
            }
        }
    }
    wait_gone(path, &pids, ZORLA)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_parcalari_ve_zodyvel_kapatilmaz() {
        let own = Path::new(r"C:\Apps\Zodyvel.exe");
        let win = Path::new(r"C:\Windows");
        assert!(allowed(r"C:\Apps\Discord.exe", own, win));
        assert!(allowed(r"C:\WindowsOyun\Oyun.exe", own, win));
        assert!(!allowed(r"c:\apps\zodyvel.exe", own, win));
        assert!(!allowed(r"C:\WINDOWS\System32\SecurityHealthSystray.exe", own, win));
        assert!(!allowed("", own, win) && !allowed("Discord.exe", own, win));
    }
}
