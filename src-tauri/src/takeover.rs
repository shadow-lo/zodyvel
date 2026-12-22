//! Son açılan kazanır: başka konumdaki bir Zodyvel (kurulu sürüm, eski kopya, başlangıç kaydının
//! gösterdiği klasör) çalışırken bu exe açılırsa, tek örnek kilidi yeni sürümü sessizce kapatıp eskisinin
//! penceresini gösterirdi. Kilide ulaşmadan önce farklı yoldaki `zodyvel.exe` süreçleri kapatılır.
//! Aynı yoldaki ikinci açılış etkilenmez: o yine eldeki pencereyi öne getirir.

use std::path::Path;

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
};
use windows::core::PWSTR;

fn image_path(process: HANDLE) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    unsafe { QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len) }.ok()?;
    Some(String::from_utf16_lossy(&buf[..len as usize]))
}

fn is_app_name(entry: &PROCESSENTRY32W) -> bool {
    let end = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
    String::from_utf16_lossy(&entry.szExeFile[..end]).eq_ignore_ascii_case("zodyvel.exe")
}

pub fn close_other_copies() {
    let Ok(me) = std::env::current_exe() else { return };
    let me = me.to_string_lossy().to_string();
    let own_pid = unsafe { GetCurrentProcessId() };
    let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else { return };
    let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    let mut more = unsafe { Process32FirstW(snapshot, &mut entry) }.is_ok();
    while more {
        if entry.th32ProcessID != own_pid && is_app_name(&entry) {
            stop_if_elsewhere(entry.th32ProcessID, &me);
        }
        more = unsafe { Process32NextW(snapshot, &mut entry) }.is_ok();
    }
    let _ = unsafe { CloseHandle(snapshot) };
}

fn stop_if_elsewhere(pid: u32, me: &str) {
    let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE | PROCESS_SYNCHRONIZE;
    let Ok(process) = (unsafe { OpenProcess(access, false, pid) }) else { return };
    if image_path(process).is_some_and(|path| !same_path(&path, me)) {
        unsafe {
            let _ = TerminateProcess(process, 0);
            WaitForSingleObject(process, 3000);
        }
    }
    let _ = unsafe { CloseHandle(process) };
}

fn same_path(a: &str, b: &str) -> bool {
    Path::new(a) == Path::new(b) || a.eq_ignore_ascii_case(b)
}

#[cfg(test)]
mod tests {
    use super::same_path;

    #[test]
    fn path_comparison_ignores_case() {
        assert!(same_path(r"C:\Apps\Zodyvel.exe", r"c:\apps\zodyvel.exe"));
        assert!(!same_path(r"C:\Apps\Zodyvel.exe", r"C:\Users\x\AppData\Local\Zodyvel\zodyvel.exe"));
    }
}
