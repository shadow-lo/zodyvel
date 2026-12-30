//! Sağ tık menüsündeki "Görevi sonlandır" (Ayarlar › Dock, varsayılan kapalı): Windows 11 görev çubuğundaki gibi
//! uygulamayı sormadan kapatır; kaydedilmemiş iş kaybolur.
//!
//! Arayüz yalnız düğmenin anahtarını yollar. Süreçler o anda düğmenin pencerelerinden bulunur: pencerelerin sahipleri
//! ve onların aynı exe'den açtığı alt süreçler (tarayıcının bütün pencereleri böyle kapanır). Aynı exe'nin ayrı başlatılmış
//! kopyalarına ve başka exe'li alt süreçlere dokunulmaz.
//!
//! Süreç numarası yeniden kullanılabilir: her sürecin tanıtıcısı işin sonuna kadar açık tutulur (numara o sırada
//! başkasına geçemez), exe yolu ve başlangıç zamanı bu tanıtıcıdan okunur, üst-alt ilişkisine ondan sonra bakılır.

use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::AppHandle;
use windows::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED, ERROR_SUCCESS, FILETIME, HANDLE, HWND, LPARAM, WAIT_OBJECT_0};
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    GetProcessTimes, IsProcessCritical, OpenProcess, PROCESS_ACCESS_RIGHTS, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::EnumChildWindows;
use windows::core::{BOOL, PWSTR};

use super::{menu, winwatch};
use crate::lang::tr;

/// Menü satırının işi (`end|<anahtar>`); Menu.svelte `END` ile aynı.
pub const ROW: &str = "end";
/// Sonlandırılan süreçlerin gitmesi için toplam bekleme.
const WAIT: Duration = Duration::from_secs(3);
/// Mağaza uygulamalarının çerçevesi: pencere onundur, uygulama başka süreçtedir.
const FRAME: &str = "applicationframehost.exe";

/// Hiçbir zaman sonlandırılmayanlar: Windows oturumunu ayakta tutan süreçler ve masaüstünün parçaları. Kullanıcının
/// açtığı Windows programları (Komut İstemi, Not Defteri) burada değildir.
const SYSTEM: [&str; 32] = [
    "system", "registry", "smss.exe", "csrss.exe", "wininit.exe", "winlogon.exe", "services.exe", "lsass.exe", "lsaiso.exe", "svchost.exe",
    "dwm.exe", "fontdrvhost.exe", "sihost.exe", "taskhostw.exe", "ctfmon.exe", "userinit.exe", "logonui.exe", "lockapp.exe", "consent.exe",
    "conhost.exe", "dllhost.exe", "runtimebroker.exe", "backgroundtaskhost.exe", "explorer.exe", FRAME, "shellexperiencehost.exe",
    "shellhost.exe", "startmenuexperiencehost.exe", "searchhost.exe", "textinputhost.exe", "securityhealthsystray.exe",
    // Tek başına uygulama değildir; penceresi onu açan uygulamanındır (Zodyvel'inki de).
    "msedgewebview2.exe",
];

/// Sonlandırmanın sonucu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum End {
    Ended,
    /// Windows izin vermedi (yönetici olarak çalışıyor). Yetki yükseltme istenmez.
    Denied,
    /// İstek gitti ama süreç duruyor.
    Stuck,
}

/// Bir süreç. `exe` küçük harfle tam yol, `started` Windows'un verdiği başlangıç zamanı.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Proc {
    pid: u32,
    parent: u32,
    exe: String,
    started: u64,
}

fn file_name(exe: &str) -> &str {
    exe.rsplit('\\').next().unwrap_or_default()
}

/// Bu exe sonlandırılabilir mi (saf, testli): yolu bilinmeyen, Windows'un parçası ve Zodyvel (yardımcıları dahil) hariç.
fn allowed(exe: &str) -> bool {
    let exe = exe.to_lowercase();
    let name = file_name(&exe);
    exe.contains('\\') && !name.starts_with("zodyvel") && !SYSTEM.contains(&name)
}

/// Menüde görünür mü (saf, testli): ayar açık, açık penceresi var ve pencere sahiplerinin hepsi sonlandırılabilir.
fn offered(on: bool, owners: &[Proc]) -> bool {
    on && !owners.is_empty() && owners.iter().all(|p| allowed(&p.exe))
}

/// Sonlandırılacaklar (saf, testli): pencere sahipleri, sonra aynı exe'den gelen alt süreçleri. Üst sürecinden önce
/// başlamış görünen süreç onun çocuğu değildir (üst sürecin numarası yeniden kullanılmış).
fn select(roots: &[u32], procs: &[Proc], own: u32) -> Vec<u32> {
    let fit = |p: &Proc| p.pid != own && allowed(&p.exe);
    let mut out: Vec<&Proc> = procs.iter().filter(|p| roots.contains(&p.pid) && fit(p)).collect();
    let mut at = 0;
    while at < out.len() {
        let up = out[at];
        for p in procs {
            if p.parent == up.pid && p.exe == up.exe && p.started >= up.started && fit(p) && !out.iter().any(|o| o.pid == p.pid) {
                out.push(p);
            }
        }
        at += 1;
    }
    out.iter().map(|p| p.pid).collect()
}

/// Açık süreç tanıtıcısı; bırakılınca kapanır.
struct Held(HANDLE);

impl Drop for Held {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

impl Held {
    fn open(pid: u32, rights: PROCESS_ACCESS_RIGHTS) -> windows::core::Result<Self> {
        unsafe { OpenProcess(rights, false, pid) }.map(Self)
    }

    fn exe(&self) -> Option<String> {
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        unsafe { QueryFullProcessImageNameW(self.0, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len) }.ok()?;
        Some(String::from_utf16_lossy(&buf[..len as usize]).to_lowercase())
    }

    fn started(&self) -> Option<u64> {
        let (mut start, mut end, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        unsafe { GetProcessTimes(self.0, &mut start, &mut end, &mut kernel, &mut user) }.ok()?;
        Some(u64::from(start.dwHighDateTime) << 32 | u64::from(start.dwLowDateTime))
    }

    /// Sonlanırsa Windows'u çökerten süreç mi; okunamazsa öyle sayılır.
    fn critical(&self) -> bool {
        let mut critical = BOOL(1);
        unsafe { IsProcessCritical(self.0, &mut critical) }.is_err() || critical.as_bool()
    }

    fn aumid(&self) -> Option<String> {
        let mut buf = [0u16; 256];
        let mut len = buf.len() as u32;
        let result = unsafe { GetApplicationUserModelId(self.0, &mut len, Some(PWSTR(buf.as_mut_ptr()))) };
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        (result == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&buf[..end]))
    }

    fn proc(&self, pid: u32) -> Option<Proc> {
        Some(Proc { pid, parent: 0, exe: self.exe()?, started: self.started()? })
    }
}

/// Çalışan süreçler: (numara, üst sürecin numarası, küçük harfle exe adı).
fn running() -> Vec<(u32, u32, String)> {
    let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else { return Vec::new() };
    let snapshot = Held(snapshot);
    let mut out = Vec::new();
    let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    let mut ok = unsafe { Process32FirstW(snapshot.0, &mut entry) }.is_ok();
    while ok {
        let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
        out.push((entry.th32ProcessID, entry.th32ParentProcessID, String::from_utf16_lossy(&entry.szExeFile[..len]).to_lowercase()));
        ok = unsafe { Process32NextW(snapshot.0, &mut entry) }.is_ok();
    }
    out
}

/// Çerçeve penceresinin içindeki uygulamanın süreci. Uygulama küçültülmüşken içi çerçeveden ayrılır: None.
fn inside_frame(hwnd: u64, frame: u32) -> Option<u32> {
    unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> BOOL {
        let (frame, found) = unsafe { &mut *(data.0 as *mut (u32, u32)) };
        let pid = winwatch::pid_of(hwnd.0 as u64);
        if pid != 0 && pid != *frame {
            *found = pid;
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut data = (frame, 0u32);
    unsafe {
        let _ = EnumChildWindows(Some(HWND(hwnd as *mut _)), Some(each), LPARAM(&raw mut data as isize));
    }
    (data.1 != 0).then_some(data.1)
}

fn read(pid: u32) -> Option<Proc> {
    Held::open(pid, PROCESS_QUERY_LIMITED_INFORMATION).ok()?.proc(pid)
}

/// Bu kimlikle çalışan Mağaza uygulamasının süreçleri (Windows'un aracı süreçleri hariç).
fn with_aumid(aumid: &str) -> Vec<Proc> {
    let own_app = |pid: u32| {
        let held = Held::open(pid, PROCESS_QUERY_LIMITED_INFORMATION).ok()?;
        held.aumid().filter(|id| id.eq_ignore_ascii_case(aumid))?;
        held.proc(pid).filter(|p| allowed(&p.exe))
    };
    running().into_iter().filter_map(|(pid, ..)| own_app(pid)).collect()
}

/// Pencerelerin asıl sahipleri. Sahibi okunamayan ya da bulunamayan pencere korunan süreç gibi döner (`exe` boş):
/// seçenek o uygulamada görünmez.
fn owners(windows: &[u64], aumid: Option<&str>) -> Vec<Proc> {
    let mut out: Vec<Proc> = Vec::new();
    let mut add = |p: Proc| {
        if !out.iter().any(|o| o.pid == p.pid) {
            out.push(p);
        }
    };
    for &hwnd in windows {
        let pid = winwatch::pid_of(hwnd);
        if pid == 0 {
            // Pencere bu arada kapandı.
            continue;
        }
        let unknown = Proc { pid, parent: 0, exe: String::new(), started: 0 };
        let owner = read(pid).unwrap_or_else(|| unknown.clone());
        if file_name(&owner.exe) != FRAME {
            add(owner);
        } else if let Some(app) = inside_frame(hwnd, pid).and_then(read) {
            add(app);
        } else {
            let apps = aumid.map(with_aumid).unwrap_or_default();
            if apps.is_empty() {
                add(unknown);
            }
            apps.into_iter().for_each(&mut add);
        }
    }
    out
}

/// Düğmenin bütün ekranlardaki pencereleri ve sahipleri.
fn owners_of(key: &str) -> (Vec<u64>, Vec<Proc>) {
    let windows = winwatch::item(key).map(|i| i.windows).unwrap_or_default();
    let aumid = winwatch::source(key).and_then(|(_, aumid)| aumid);
    let owners = owners(&windows, aumid.as_deref());
    (windows, owners)
}

/// Menü satırı: seçenek kapalıysa ya da uygulama korunuyorsa None.
pub fn row(on: bool, key: &str) -> Option<menu::Row> {
    (on && offered(on, &owners_of(key).1)).then(|| menu::Row::new(ROW, key, "end", tr("Görevi sonlandır")).danger())
}

/// Pencere sahiplerini ve aynı exe'li alt süreçlerini sonlandırır.
fn end(roots: &[Proc]) -> End {
    let rights = PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
    let (mut denied, mut refused) = (false, false);
    let mut held: Vec<(Proc, Held)> = Vec::new();
    for root in roots {
        match Held::open(root.pid, rights) {
            // Numara bu arada başka sürece geçtiyse asıl süreç zaten kapanmıştır.
            Ok(h) if h.proc(root.pid).is_none_or(|p| p.exe != root.exe || p.started != root.started) => {}
            Ok(h) if h.critical() => refused = true,
            Ok(h) => held.push((root.clone(), h)),
            Err(e) if e.code() == ERROR_ACCESS_DENIED.to_hresult() => denied = true,
            Err(_) => {}
        }
    }
    let ids: Vec<u32> = held.iter().map(|(p, _)| p.pid).collect();
    for (pid, _, name) in running() {
        if held.iter().any(|(p, _)| p.pid == pid) || !roots.iter().any(|r| file_name(&r.exe) == name) {
            continue;
        }
        if let Ok(h) = Held::open(pid, rights)
            && let Some(p) = h.proc(pid)
            && !h.critical()
        {
            held.push((p, h));
        }
    }
    // Üst süreçler tanıtıcılar açıldıktan sonra okunur: numaralar artık değişemez.
    let parents = running();
    let procs: Vec<Proc> = held
        .iter()
        .map(|(p, _)| Proc { parent: parents.iter().find(|(pid, ..)| *pid == p.pid).map_or(0, |(_, up, _)| *up), ..p.clone() })
        .collect();
    let chosen = select(&ids, &procs, std::process::id());
    let chosen: Vec<&Held> = chosen.iter().filter_map(|pid| held.iter().find(|(p, _)| p.pid == *pid).map(|(_, h)| h)).collect();
    for h in &chosen {
        unsafe {
            let _ = TerminateProcess(h.0, 1);
        }
    }
    let start = Instant::now();
    let gone = chosen.iter().all(|h| {
        let left = WAIT.saturating_sub(start.elapsed()).as_millis() as u32;
        unsafe { WaitForSingleObject(h.0, left) == WAIT_OBJECT_0 }
    });
    match (denied, gone && !refused) {
        (true, _) => End::Denied,
        (false, true) => End::Ended,
        (false, false) => End::Stuck,
    }
}

/// "Görevi sonlandır": ayar, menüdeki satır ve korunan süreçler burada yeniden denetlenir.
#[tauri::command]
pub async fn dock_end_task(app: AppHandle, key: String) -> Result<End, String> {
    let prefs = super::current_prefs(&app);
    if !prefs.enabled || !prefs.end_task || !menu::shows(&format!("{ROW}|{key}")) {
        return Err(tr("Menü öğesi bulunamadı.").into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let (windows, owners) = owners_of(&key);
        if owners.is_empty() {
            // Uygulama menü açıkken kendisi kapandı.
            return Ok(End::Ended);
        }
        if !offered(true, &owners) {
            return Err(tr("Menü öğesi bulunamadı.").into());
        }
        let result = end(&owners);
        winwatch::expect_gone(&windows);
        Ok(result)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::process::CommandExt;
    use std::process::{Child, Command, Stdio};

    const CHROME: &str = r"c:\program files\google\chrome\application\chrome.exe";

    fn proc(pid: u32, parent: u32, exe: &str, started: u64) -> Proc {
        Proc { pid, parent, exe: exe.into(), started }
    }

    #[test]
    fn sistem_ve_zodyvel_korunur() {
        for exe in [
            r"C:\Windows\explorer.exe",
            r"C:\Windows\System32\ApplicationFrameHost.exe",
            r"C:\Windows\System32\csrss.exe",
            r"C:\Windows\System32\dwm.exe",
            r"C:\Apps\Zodyvel.exe",
            r"C:\Users\a\AppData\Local\Zodyvel\bekci\zodyvel-bekci.exe",
            r"C:\Apps\zodyvel-hook.exe",
            r"C:\Program Files (x86)\Microsoft\EdgeWebView\msedgewebview2.exe",
            "",
            "chrome.exe",
        ] {
            assert!(!allowed(exe), "{exe}");
        }
        for exe in [CHROME, r"C:\Windows\System32\cmd.exe", r"C:\Windows\System32\notepad.exe", r"C:\Zodyvel\Oyun.exe"] {
            assert!(allowed(exe), "{exe}");
        }
    }

    #[test]
    fn yalniz_ayar_acik_ve_pencere_varken_gorunur() {
        let chrome = proc(10, 1, CHROME, 5);
        assert!(offered(true, std::slice::from_ref(&chrome)));
        assert!(!offered(false, std::slice::from_ref(&chrome)), "ayar kapalı");
        assert!(!offered(true, &[]), "açık pencere yok");
        assert!(!offered(true, &[chrome.clone(), proc(11, 1, r"c:\windows\explorer.exe", 5)]), "korunan sahip");
        assert!(!offered(true, &[chrome, proc(12, 1, "", 0)]), "sahibi okunamayan pencere");
    }

    #[test]
    fn ayni_exe_li_alt_surecler_secilir() {
        let procs = [
            proc(10, 1, CHROME, 100),
            proc(11, 10, CHROME, 110),
            proc(12, 11, CHROME, 120),
            // Başka exe'li alt süreç ve onun altındakiler kalır.
            proc(20, 10, r"c:\apps\indirici.exe", 130),
            proc(21, 20, CHROME, 140),
            // Ayrı başlatılmış kopya ve sahibin üst süreci kalır.
            proc(30, 1, CHROME, 90),
            // Üstünden önce başlamış: numara yeniden kullanılmış.
            proc(40, 10, CHROME, 50),
        ];
        assert_eq!(select(&[10], &procs, 999), [10, 11, 12]);
        assert_eq!(select(&[10, 30], &procs, 999), [10, 30, 11, 12]);
        assert_eq!(select(&[77], &procs, 999), [0u32; 0]);
    }

    #[test]
    fn korunan_surec_secilmez() {
        let explorer = r"c:\windows\explorer.exe";
        let procs = [proc(10, 1, explorer, 1), proc(11, 10, explorer, 2), proc(12, 1, r"c:\apps\zodyvel.exe", 1), proc(13, 1, CHROME, 1), proc(14, 13, CHROME, 2)];
        assert_eq!(select(&[10, 12], &procs, 999), [0u32; 0]);
        assert_eq!(select(&[13], &procs, 14), [13], "kendi sürecimiz");
        // Birbirini üst gösteren kayıtlar sonsuz döngü yapmaz.
        let ring = [proc(1, 2, CHROME, 5), proc(2, 1, CHROME, 5)];
        assert_eq!(select(&[1], &ring, 999), [1, 2]);
    }

    fn start(args: &[&str]) -> Child {
        const NO_WINDOW: u32 = 0x0800_0000;
        Command::new("cmd.exe").args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(NO_WINDOW).spawn().unwrap()
    }

    fn child_of(parent: u32, name: &str) -> u32 {
        for _ in 0..50 {
            if let Some((pid, ..)) = running().into_iter().find(|(_, up, n)| *up == parent && n == name) {
                return pid;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("alt süreç başlamadı: {name}");
    }

    fn alive(pid: u32) -> bool {
        running().iter().any(|(p, ..)| *p == pid)
    }

    /// Yalnız kendi başlattığı süreçlerle.
    #[test]
    #[ignore = "cihaz testi: kendi başlattığı cmd ve ping süreçlerini sonlandırır"]
    fn kendi_actigi_surec_agacini_sonlandirir() {
        let mut app = start(&["/c", "cmd /c ping -n 40 127.0.0.1 & rem"]);
        let mut other = start(&["/c", "ping -n 40 127.0.0.1 & rem"]);
        let inner = child_of(app.id(), "cmd.exe");
        let ping = child_of(inner, "ping.exe");
        let other_ping = child_of(other.id(), "ping.exe");
        let root = read(app.id()).unwrap();
        // Başlangıç zamanı tutmayan kayıt: numara yeniden kullanılmış sayılır, dokunulmaz.
        assert_eq!(end(&[Proc { started: root.started + 1, ..root.clone() }]), End::Ended);
        let untouched = app.try_wait().unwrap().is_none();
        let result = end(&[root]);
        let seen = (untouched, result, app.try_wait().unwrap().is_some(), alive(inner), alive(ping), other.try_wait().unwrap().is_none());
        for pid in [ping, other_ping] {
            if let Ok(h) = Held::open(pid, PROCESS_TERMINATE) {
                let _ = unsafe { TerminateProcess(h.0, 0) };
            }
        }
        let _ = other.wait();
        assert_eq!(seen, (true, End::Ended, true, false, true, true));
    }

    /// Penceresinden sahibini bulup sonlandırır: önce masaüstü programı, sonra Mağaza uygulaması (açık ve küçültülmüş).
    #[test]
    #[ignore = "cihaz testi: Karakter Eşlem ve Hesap Makinesi'ni açıp sonlandırır; ikisi de önceden kapalı olmalı"]
    fn pencereden_sahibini_bulur() {
        use windows::Win32::UI::WindowsAndMessaging::{SW_MINIMIZE, ShowWindow};
        let names = ["charmap.exe", "calculatorapp.exe"];
        assert!(!running().iter().any(|(.., n)| names.contains(&n.as_str())), "biri zaten açık; kullanıcınınkine dokunulmaz");
        let windows_dir = crate::win::windows_dir().to_string_lossy().into_owned();
        let poll = |f: &dyn Fn() -> Option<u64>| {
            (0..100).find_map(|_| f().or_else(|| {
                std::thread::sleep(Duration::from_millis(100));
                None
            }))
        };

        let path = format!(r"{windows_dir}\System32\charmap.exe");
        let mut app = Command::new(&path).spawn().unwrap();
        let hwnd = poll(&|| winwatch::windows_of(&path).first().copied()).expect("charmap penceresi");
        let found = owners(&[hwnd], None);
        assert_eq!(found.iter().map(|p| p.pid).collect::<Vec<_>>(), [app.id()]);
        assert!(offered(true, &found));
        assert_eq!(end(&found), End::Ended);
        assert!(app.try_wait().unwrap().is_some());

        let frame = format!(r"{windows_dir}\System32\ApplicationFrameHost.exe");
        let aumid = "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App";
        for minimized in [false, true] {
            let before = winwatch::windows_of(&frame);
            Command::new(format!(r"{windows_dir}\explorer.exe")).arg(format!(r"shell:AppsFolder\{aumid}")).spawn().unwrap();
            let hwnd = poll(&|| winwatch::windows_of(&frame).into_iter().find(|h| !before.contains(h))).expect("hesap makinesi penceresi");
            std::thread::sleep(Duration::from_millis(1500));
            if minimized {
                let _ = unsafe { ShowWindow(HWND(hwnd as *mut _), SW_MINIMIZE) };
                std::thread::sleep(Duration::from_millis(1500));
            }
            let found = owners(&[hwnd], Some(aumid));
            assert!(!found.is_empty() && found.iter().all(|p| p.exe.ends_with("calculatorapp.exe")), "{minimized} {found:?}");
            assert_eq!(end(&found), End::Ended);
            assert!(!running().iter().any(|(.., n)| n == "calculatorapp.exe"));
            assert!(running().iter().any(|(.., n)| n == FRAME), "çerçeve süreci kalır");
            std::thread::sleep(Duration::from_millis(1000));
        }
    }
}
