//! Discord ve WhatsApp'ın arama düğmeleri, UI Automation ile. Nesneler arama iş parçacığında (mod.rs) yaşar.
//!
//! - Hedef süreç her okumada ve her basıştan önce doğrulanır: Discord kurulum yolu ve imzasıyla, WhatsApp paket adıyla.
//! - Yalnız aranan düğmeler sorulur (ad ya da kimlik koşulu); pencere başlığı, kişi ve kanal adları okunmaz.
//! - Discord'un düğmeleri kimlik taşımaz, adla bulunur. Yalnız cihazda ölçülen Türkçe adlar var; başka dilde düğme
//!   bulunmaz ve arama görünmez.
//! - Yanıt vermeyen uygulama en çok `TIMEOUT` bekletir.

use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::Sender;
use std::time::SystemTime;

use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HWND, LPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Security::Cryptography::{CERT_NAME_ATTR_TYPE, CertGetNameStringW, szOID_ORGANIZATION_NAME};
use windows::Win32::Security::WinTrust::{
    WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO, WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_FILE,
    WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE, WTHelperGetProvSignerFromChain,
    WTHelperProvDataFromStateData, WinVerifyTrust,
};
use windows::Win32::Storage::Packaging::Appx::GetPackageFamilyName;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation, IUIAutomation2, IUIAutomationCondition, IUIAutomationElement, IUIAutomationInvokePattern,
    IUIAutomationPropertyChangedEventHandler, IUIAutomationPropertyChangedEventHandler_Impl, IUIAutomationTogglePattern,
    PropertyConditionFlags_IgnoreCase, ToggleState_Off, ToggleState_On, TreeScope_Descendants, TreeScope_Element,
    UIA_AutomationIdPropertyId, UIA_ButtonControlTypeId, UIA_ControlTypePropertyId, UIA_InvokePatternId, UIA_NamePropertyId,
    UIA_PROPERTY_ID, UIA_TogglePatternId, UIA_ToggleToggleStatePropertyId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
};
use windows::core::{BOOL, HSTRING, Interface, PCWSTR, PWSTR, Ref, implement};

use super::Msg;
use super::model::{App, Op, Reading};

const TIMEOUT: u32 = 1500;
const WHATSAPP_FAMILY: &str = "5319275A.WhatsAppDesktop_cv1g1gvanyjgm";
const WHATSAPP_MIC: &str = "MicMuteButton";
const DISCORD_SIGNER: &str = "Discord Inc.";

/// Büyük/küçük harf farkı UIA koşulunda yok sayılır; "ı/I" için iki yazım da durur.
const DISCORD_NAMES: [(&str, Op); 4] =
    [("Sustur", Op::Mic), ("Sağırlaştır", Op::Deaf), ("Bağlantıyı Kes", Op::Leave), ("Bağlantıyı kes", Op::Leave)];

/// Türkçe küçük harf: "I" noktasız, "İ" noktalı küçülür.
fn fold(text: &str) -> String {
    text.trim().replace('I', "ı").replace('İ', "i").to_lowercase()
}

fn discord_op(name: &str) -> Option<Op> {
    let name = fold(name);
    DISCORD_NAMES.iter().find(|(n, _)| fold(n) == name).map(|(_, op)| *op)
}

/// Simgesi sorulacak kabuk öğesi.
pub fn icon_item(app: App) -> Option<String> {
    match app {
        App::Discord => std::env::var("LOCALAPPDATA").ok().map(|local| format!(r"{local}\Discord\app.ico")),
        App::Whatsapp => Some(format!(r"shell:AppsFolder\{WHATSAPP_FAMILY}!App")),
    }
}

fn class_of(app: App) -> &'static str {
    match app {
        App::Discord => "Chrome_WidgetWin_1",
        App::Whatsapp => "WinUIDesktopWin32WindowClass",
    }
}

/// `%LOCALAPPDATA%\Discord\app-<sürüm>\Discord.exe` mi (saf).
fn discord_path(path: &str, local: &str) -> bool {
    let lower = path.to_lowercase();
    let root = format!(r"{}\discord\app-", local.trim_end_matches('\\').to_lowercase());
    lower.strip_prefix(&root).and_then(|rest| rest.split_once('\\')).is_some_and(|(version, exe)| {
        version.split('.').all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) && exe == "discord.exe"
    })
}

// ---------------------------------------------------------------------------------------------
// Süreç kimliği
// ---------------------------------------------------------------------------------------------

/// İmza denetimi dosyayı baştan sona okur: sonuç, dosya değişmedikçe saklanır.
#[derive(Default)]
pub struct Identity {
    signed: HashMap<String, (Option<(SystemTime, u64)>, bool)>,
}

impl Identity {
    pub fn app(&mut self, pid: u32) -> Option<App> {
        if package_family(pid).is_some_and(|f| f == WHATSAPP_FAMILY) {
            return Some(App::Whatsapp);
        }
        let path = crate::mixer::exe_path(pid)?;
        let local = std::env::var("LOCALAPPDATA").ok()?;
        (discord_path(&path, &local) && self.signed(&path)).then_some(App::Discord)
    }

    fn signed(&mut self, path: &str) -> bool {
        let stamp = std::fs::metadata(path).ok().and_then(|m| Some((m.modified().ok()?, m.len())));
        if let Some((at, ok)) = self.signed.get(path)
            && stamp.is_some()
            && *at == stamp
        {
            return *ok;
        }
        let ok = signer(Path::new(path)).is_some_and(|s| s == DISCORD_SIGNER);
        self.signed.insert(path.to_owned(), (stamp, ok));
        ok
    }
}

fn package_family(pid: u32) -> Option<String> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 256];
        let mut len = buf.len() as u32;
        let ok = GetPackageFamilyName(process, &mut len, Some(PWSTR(buf.as_mut_ptr()))) == ERROR_SUCCESS;
        let _ = CloseHandle(process);
        // Uzunluk sondaki sıfırı da sayar.
        ok.then(|| String::from_utf16_lossy(&buf[..(len as usize).saturating_sub(1).min(buf.len())]))
    }
}

/// Geçerli Authenticode imzasının sahibi (kuruluş adı). İnternete çıkmaz: iptal listesi sorulmaz.
fn signer(path: &Path) -> Option<String> {
    unsafe {
        let file_name = HSTRING::from(path);
        let mut file = WINTRUST_FILE_INFO {
            cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
            pcwszFilePath: PCWSTR(file_name.as_ptr()),
            ..Default::default()
        };
        let mut data = WINTRUST_DATA {
            cbStruct: size_of::<WINTRUST_DATA>() as u32,
            dwUIChoice: WTD_UI_NONE,
            fdwRevocationChecks: WTD_REVOKE_NONE,
            dwUnionChoice: WTD_CHOICE_FILE,
            Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
            dwStateAction: WTD_STATEACTION_VERIFY,
            dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL,
            ..Default::default()
        };
        let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let valid = WinVerifyTrust(HWND::default(), &mut action, (&raw mut data).cast()) == 0;
        let name = if valid { organization(&data) } else { None };
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        let _ = WinVerifyTrust(HWND::default(), &mut action, (&raw mut data).cast());
        name
    }
}

/// `data` doğrulanmış ve henüz kapatılmamış olmalı.
unsafe fn organization(data: &WINTRUST_DATA) -> Option<String> {
    unsafe {
        let provider = WTHelperProvDataFromStateData(data.hWVTStateData);
        if provider.is_null() {
            return None;
        }
        let signer = WTHelperGetProvSignerFromChain(provider, 0, false, 0).as_ref()?;
        if signer.csCertChain == 0 {
            return None;
        }
        let cert = signer.pasCertChain.as_ref()?.pCert;
        if cert.is_null() {
            return None;
        }
        let mut buf = [0u16; 256];
        let len = CertGetNameStringW(cert, CERT_NAME_ATTR_TYPE, 0, Some(szOID_ORGANIZATION_NAME.0.cast()), Some(&mut buf));
        (len > 1).then(|| String::from_utf16_lossy(&buf[..len as usize - 1]))
    }
}

// ---------------------------------------------------------------------------------------------
// Pencereler
// ---------------------------------------------------------------------------------------------

pub fn pid_of(hwnd: HWND) -> u32 {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
    pid
}

pub fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 64];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..len.min(buf.len())])
}

/// Sınıfı bu iki uygulamanınkiyle aynı mı (başka uygulamalar da kullanır; kimlik ayrıca doğrulanır).
pub fn known_class(name: &str) -> bool {
    super::model::APPS.iter().any(|&a| class_of(a) == name)
}

fn windows(app: App, ids: &mut Identity) -> Vec<HWND> {
    unsafe extern "system" fn each(hwnd: HWND, out: LPARAM) -> BOOL {
        let out = unsafe { &mut *(out.0 as *mut Vec<HWND>) };
        out.push(hwnd);
        true.into()
    }
    let mut all: Vec<HWND> = Vec::new();
    let _ = unsafe { EnumWindows(Some(each), LPARAM((&raw mut all) as isize)) };
    let class = class_of(app);
    // Discord'un başlıksız yardımcı pencereleri atlanır; başlığın kendisi okunmaz.
    all.retain(|&h| class_name(h) == class && (app != App::Discord || unsafe { GetWindowTextLengthW(h) } > 0));
    all.retain(|&h| ids.app(pid_of(h)) == Some(app));
    all
}

/// Pencere ekranda mı: küçültülmemiş, tepside değil, başka masaüstünde değil.
fn on_screen(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
    unsafe {
        let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&raw mut cloaked).cast(), size_of::<u32>() as u32);
        IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() && cloaked == 0
    }
}

// ---------------------------------------------------------------------------------------------
// Düğmeler
// ---------------------------------------------------------------------------------------------

/// Bulunan düğmeler; aynı işten birden çok varsa o iş yok sayılır (yanlış düğmeye basılmaz).
#[derive(Default)]
pub struct Buttons {
    /// Düğmelerin durduğu pencere.
    pub window: Option<HWND>,
    mic: Option<(IUIAutomationElement, IUIAutomationTogglePattern)>,
    deaf: Option<(IUIAutomationElement, IUIAutomationTogglePattern)>,
    leave: Option<IUIAutomationInvokePattern>,
}

fn state(button: Option<&(IUIAutomationElement, IUIAutomationTogglePattern)>) -> Option<bool> {
    match unsafe { button?.1.CurrentToggleState() } {
        Ok(s) if s == ToggleState_On => Some(true),
        Ok(s) if s == ToggleState_Off => Some(false),
        _ => None,
    }
}

impl Buttons {
    pub fn state(&self, op: Op) -> Option<bool> {
        match op {
            Op::Mic => state(self.mic.as_ref()),
            Op::Deaf => state(self.deaf.as_ref()),
            Op::Leave | Op::Open => None,
        }
    }

    /// Bir kez basar.
    pub fn press(&self, op: Op) -> windows::core::Result<()> {
        let missing = || windows::core::Error::from(windows::Win32::Foundation::E_FAIL);
        unsafe {
            match op {
                Op::Mic => self.mic.as_ref().ok_or_else(missing)?.1.Toggle(),
                Op::Deaf => self.deaf.as_ref().ok_or_else(missing)?.1.Toggle(),
                Op::Leave => self.leave.as_ref().ok_or_else(missing)?.Invoke(),
                Op::Open => Err(missing()),
            }
        }
    }

    pub fn has(&self, op: Op) -> bool {
        match op {
            Op::Mic => self.mic.is_some(),
            Op::Deaf => self.deaf.is_some(),
            Op::Leave => self.leave.is_some(),
            Op::Open => self.window.is_some(),
        }
    }
}

pub struct Reader {
    uia: IUIAutomation,
    discord: IUIAutomationCondition,
    whatsapp: IUIAutomationCondition,
    pub ids: Identity,
}

impl Reader {
    /// COM bu iş parçacığında açılmış olmalı.
    pub fn new() -> windows::core::Result<Self> {
        unsafe {
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            let limits: IUIAutomation2 = uia.cast()?;
            limits.SetConnectionTimeout(TIMEOUT)?;
            limits.SetTransactionTimeout(TIMEOUT)?;

            let mut names: Option<IUIAutomationCondition> = None;
            for (name, _) in DISCORD_NAMES {
                let one = uia.CreatePropertyConditionEx(UIA_NamePropertyId, &VARIANT::from(name), PropertyConditionFlags_IgnoreCase)?;
                names = Some(match names {
                    Some(all) => uia.CreateOrCondition(&all, &one)?,
                    None => one,
                });
            }
            let button = uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ButtonControlTypeId.0))?;
            let names = names.ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))?;
            let discord = uia.CreateAndCondition(&button, &names)?;
            let whatsapp = uia.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(WHATSAPP_MIC))?;
            Ok(Reader { uia, discord, whatsapp, ids: Identity::default() })
        }
    }

    /// Uygulamanın doğrulanmış pencerelerindeki düğmeler ve durumları. `pids`: o pencerelerin süreçleri.
    pub fn read(&mut self, app: App) -> (Reading, Buttons, Vec<u32>) {
        let windows = windows(app, &mut self.ids);
        let mut pids: Vec<u32> = windows.iter().map(|&h| pid_of(h)).collect();
        pids.sort_unstable();
        pids.dedup();
        let mut found: Vec<(HWND, Op, IUIAutomationElement)> = Vec::new();
        for &hwnd in &windows {
            // Okunurken kapanan ya da yanıt vermeyen pencere atlanır.
            let _ = self.collect(app, hwnd, &mut found);
        }
        let only = |op: Op| {
            let mut all = found.iter().filter(|(_, o, _)| *o == op);
            all.next().filter(|_| all.next().is_none())
        };
        let toggle = |op: Op| {
            only(op).and_then(|(_, _, e)| {
                let pattern = unsafe { e.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) }.ok()?;
                Some((e.clone(), pattern))
            })
        };
        // Discord'da susturma düğmesi arama yokken de durur; aramayı "bağlantıyı kes" gösterir.
        let sign = if app == App::Discord { Op::Leave } else { Op::Mic };
        let window = found.iter().find(|(_, op, _)| *op == sign).map(|(h, ..)| *h);
        let buttons = Buttons {
            window,
            mic: toggle(Op::Mic),
            deaf: toggle(Op::Deaf),
            leave: only(Op::Leave).and_then(|(_, _, e)| unsafe { e.GetCurrentPatternAs(UIA_InvokePatternId) }.ok()),
        };
        let shown = window.or(windows.iter().copied().find(|&h| on_screen(h)));
        let reading = Reading {
            call: window.is_some(),
            live: shown.is_some_and(on_screen),
            muted: buttons.state(Op::Mic),
            deaf: buttons.state(Op::Deaf),
            can: [Op::Mic, Op::Deaf, Op::Leave].into_iter().filter(|&op| buttons.has(op)).collect(),
        };
        (reading, buttons, pids)
    }

    fn collect(&self, app: App, hwnd: HWND, out: &mut Vec<(HWND, Op, IUIAutomationElement)>) -> windows::core::Result<()> {
        unsafe {
            let root = self.uia.ElementFromHandle(hwnd)?;
            let wanted = if app == App::Discord { &self.discord } else { &self.whatsapp };
            let all = root.FindAll(TreeScope_Descendants, wanted)?;
            for i in 0..all.Length()? {
                let e = all.GetElement(i)?;
                let op = match app {
                    App::Discord => discord_op(&e.CurrentName()?.to_string()),
                    App::Whatsapp => Some(Op::Mic),
                };
                if let Some(op) = op {
                    out.push((hwnd, op, e));
                }
            }
        }
        Ok(())
    }

    /// Düğmelerin durumu değişince `Msg::Changed` gönderir; bırakılınca abonelik kalkar.
    pub fn watch(&self, app: App, buttons: &Buttons, tx: &Sender<Msg>) -> Option<Watch> {
        let handler: IUIAutomationPropertyChangedEventHandler = Changed { app, tx: tx.clone() }.into();
        let mut watch = Watch { uia: self.uia.clone(), handler, on: Vec::new() };
        for (e, _) in buttons.mic.iter().chain(&buttons.deaf) {
            let added = unsafe {
                self.uia.AddPropertyChangedEventHandlerNativeArray(
                    e,
                    TreeScope_Element,
                    None,
                    &watch.handler,
                    &[UIA_ToggleToggleStatePropertyId],
                )
            };
            if added.is_ok() {
                watch.on.push(e.clone());
            }
        }
        (!watch.on.is_empty()).then_some(watch)
    }

    /// Abonelik hâlâ bu düğmelerde mi (uygulama düğmeyi yeniden kurmuş olabilir).
    pub fn same(&self, watch: &Watch, buttons: &Buttons) -> bool {
        let now: Vec<_> = buttons.mic.iter().chain(&buttons.deaf).map(|(e, _)| e).collect();
        now.len() == watch.on.len()
            && now.iter().zip(&watch.on).all(|(a, b)| unsafe { self.uia.CompareElements(*a, b) }.is_ok_and(|same| same.as_bool()))
    }
}

pub struct Watch {
    uia: IUIAutomation,
    handler: IUIAutomationPropertyChangedEventHandler,
    on: Vec<IUIAutomationElement>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        for e in self.on.drain(..) {
            let _ = unsafe { self.uia.RemovePropertyChangedEventHandler(&e, &self.handler) };
        }
    }
}

// Geri çağrı UI Automation'ın iş parçacığında gelir: yalnız haber bırakır.
#[implement(IUIAutomationPropertyChangedEventHandler)]
struct Changed {
    app: App,
    tx: Sender<Msg>,
}

impl IUIAutomationPropertyChangedEventHandler_Impl for Changed_Impl {
    fn HandlePropertyChangedEvent(
        &self,
        _sender: Ref<IUIAutomationElement>,
        _id: UIA_PROPERTY_ID,
        _value: &VARIANT,
    ) -> windows::core::Result<()> {
        let _ = self.tx.send(Msg::Changed(self.app));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_measured_names_match() {
        assert_eq!(discord_op("Sustur"), Some(Op::Mic));
        assert_eq!(discord_op("SAĞIRLAŞTIR"), Some(Op::Deaf));
        assert_eq!(discord_op("bağlantıyı kes"), Some(Op::Leave));
        assert_eq!(discord_op("BAĞLANTIYI KES"), Some(Op::Leave));
        for other in ["Mute", "Susturmayı kaldır", "Kanalı sustur", ""] {
            assert_eq!(discord_op(other), None, "{other}");
        }
    }

    #[test]
    fn only_the_installed_discord_counts() {
        let local = r"C:\Users\a\AppData\Local";
        assert!(discord_path(r"C:\Users\a\AppData\Local\Discord\app-1.0.9275\Discord.exe", local));
        assert!(discord_path(r"c:\users\A\appdata\local\discord\APP-1.0.1\discord.EXE", local));
        for bad in [
            r"C:\Users\a\Downloads\Discord.exe",
            r"C:\Users\a\AppData\Local\Discord\Update.exe",
            r"C:\Users\a\AppData\Local\Discord\app-1.0\x\Discord.exe",
            r"C:\Users\a\AppData\Local\Discord\app-\Discord.exe",
            r"C:\Users\a\AppData\Local\Discord\app-..\Discord.exe",
            r"C:\Users\a\AppData\Local\DiscordPTB\app-1.0\DiscordPTB.exe",
        ] {
            assert!(!discord_path(bad, local), "{bad}");
        }
    }
}
