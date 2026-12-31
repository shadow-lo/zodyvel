//! Sabitlenen uygulama neyle açılır? Pencerenin süreci her zaman uygulamanın kendisi değildir:
//! - Steam'in penceresi `steamwebhelper.exe`'nindir; o tek başına çalıştırılınca hiçbir şey açılmaz. Böyle
//!   uygulamalar açılış komutunu pencerelerine yazar (`System.AppUserModel.RelaunchCommand`), Windows'un görev
//!   çubuğu da sabitlerken onu kullanır.
//! - Tarayıcıdan kurulan web uygulaması açılırken argüman ister; Başlat menüsündeki öğesiyle açılır.
//! - Discord, GitHub Desktop gibi uygulamalar her güncellemede yeni bir `app-1.2.3` klasörüne geçer; bir üst
//!   klasördeki aynı adlı başlatıcı kalıcıdır.
//!
//! Karar saf ve testlidir; Windows'tan okuma altta. Komutun argümanları hiçbir zaman çalıştırılmaz ve saklanmaz.

use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;

use tauri::AppHandle;
use windows::Win32::Foundation::{HWND, PROPERTYKEY};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::{IShellItem2, SHCreateItemFromParsingName};
use windows::core::{GUID, HSTRING};

use super::{icons, winwatch};

const APP_MODEL: GUID = GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3);
const PKEY_COMMAND: PROPERTYKEY = PROPERTYKEY { fmtid: APP_MODEL, pid: 2 };
const PKEY_NAME: PROPERTYKEY = PROPERTYKEY { fmtid: APP_MODEL, pid: 4 };
/// System.Link.TargetParsingPath
const PKEY_LINK_TARGET: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xB9B4B3FC_2B51_4A42_B5D8_324146AFCF25), pid: 2 };

/// Pencerenin bildirdiği açılış komutu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub exe: String,
    /// Argümansız: exe tek başına aynı uygulamayı açar.
    pub plain: bool,
}

/// `"C:\A B\x.exe" --a` ya da tırnaksız `C:\A B\x.exe --a`. Yalnız yerel sürücüdeki .exe kabul edilir (ağ yolu değil).
pub fn parse(command: &str) -> Option<Command> {
    let text = expand(command.trim());
    let (exe, rest) = if let Some(quoted) = text.strip_prefix('"') {
        quoted.split_once('"')?
    } else {
        // Tırnaksız yolda boşluk olabilir: ardından boşluk ya da son gelen ilk ".exe".
        let lower = text.to_ascii_lowercase();
        let end = lower.match_indices(".exe").map(|(i, m)| i + m.len()).find(|&e| text[e..].is_empty() || text[e..].starts_with(' '))?;
        text.split_at(end)
    };
    let b = exe.as_bytes();
    let local = b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\';
    (local && exe.to_ascii_lowercase().ends_with(".exe") && crate::apps::is_program(exe))
        .then(|| Command { exe: exe.to_owned(), plain: rest.trim().is_empty() })
}

/// Baştaki `%ProgramFiles%` gibi ortam değişkeni.
fn expand(text: &str) -> String {
    let (quote, body) = text.strip_prefix('"').map_or(("", text), |b| ("\"", b));
    body.strip_prefix('%')
        .and_then(|b| b.split_once('%'))
        .and_then(|(name, rest)| Some(format!("{quote}{}{rest}", std::env::var(name).ok()?)))
        .unwrap_or_else(|| text.to_owned())
}

/// `...\Discord\app-1.0.9275\Discord.exe` → `...\Discord\Discord.exe` (yalnız ad hesabı, diske bakmaz).
pub fn launcher(exe: &str) -> Option<String> {
    let (dir, file) = exe.rsplit_once('\\')?;
    let (base, version) = dir.rsplit_once('\\')?;
    let number = version.get(..4).filter(|p| p.eq_ignore_ascii_case("app-")).map(|_| &version[4..])?;
    (number.starts_with(|c: char| c.is_ascii_digit()) && number.contains('.')).then(|| format!("{base}\\{file}"))
}

/// Eşleşme anahtarı: güncellenince değişen sürüm klasörü atılır.
pub fn exe_key(exe: &str) -> String {
    format!("exe:{}", launcher(exe).as_deref().unwrap_or(exe).to_lowercase())
}

/// Penceresi `exe`'nin olan uygulamanın açılacak hedefi. `start_item` Başlat menüsünde aynı kimlikli öğe varsa
/// `Some(öğenin hedef yolu)` döndürür ve yalnız gerekince çağrılır.
fn choose(
    exe: &str,
    aumid: Option<&str>,
    declared: Option<&Command>,
    start_item: impl FnOnce(&str) -> Option<Option<String>>,
    exists: impl Fn(&str) -> bool,
) -> String {
    let own = || launcher(exe).filter(|l| exists(l)).unwrap_or_else(|| exe.to_owned());
    if let Some(cmd) = declared {
        if cmd.exe.eq_ignore_ascii_case(exe) {
            return own();
        }
        if cmd.plain && exists(&cmd.exe) {
            return cmd.exe.clone();
        }
    }
    let store = aumid.map(|id| (id, format!("shell:AppsFolder\\{id}"))).filter(|(_, t)| crate::apps::store_aumid(t).is_some());
    if let Some((id, target)) = store
        && let Some(link) = start_item(id)
        && !link.is_some_and(|l| l.eq_ignore_ascii_case(exe))
    {
        return target;
    }
    own()
}

/// Pencerenin açılış hedefi (exe yolu ya da `shell:AppsFolder\…`).
pub fn target(hwnd: u64, exe: &str, aumid: Option<&str>) -> String {
    let _com = icons::com();
    let declared = store_of(hwnd).and_then(|s| command(&s));
    choose(exe, aumid, declared.as_ref(), start_item, |p| Path::new(p).exists())
}

/// Sabitin adı: exe kendi değilse (`steamwebhelper`) uygulamanın bildirdiği ya da Başlat menüsündeki ad.
pub fn name(hwnd: u64, exe: &str, target: &str) -> Option<String> {
    if target.eq_ignore_ascii_case(exe) {
        return None;
    }
    let _com = icons::com();
    if crate::apps::store_aumid(target).is_some() {
        return icons::display_name(target);
    }
    Some(told_name(hwnd).unwrap_or_else(|| crate::apps::default_name(target)))
}

/// Eski sürümde yanlış exe'yle sabitlenmiş hedefin doğrusu; hedef zaten doğruysa None.
/// Uygulama açıkken (tepside gizliyken de) pencerelerinin bildirdiği komuttan okunur.
fn corrected(target: &str) -> Option<(String, String)> {
    if !target.to_ascii_lowercase().ends_with(".exe") {
        return None;
    }
    let exists = |p: &str| Path::new(p).exists();
    if !exists(target) {
        return launcher(target).filter(|l| exists(l)).map(|l| (l.clone(), crate::apps::default_name(&l)));
    }
    let _com = icons::com();
    let windows = winwatch::windows_of_exe(target);
    let declared: Vec<Command> = windows.iter().filter_map(|&h| command(&store_of(h)?)).collect();
    let right = agreed(target, &declared).filter(|exe| exists(exe))?;
    let told = windows.iter().find_map(|&h| told_name(h));
    Some((right.clone(), told.unwrap_or_else(|| crate::apps::default_name(&right))))
}

/// Uygulamanın bildirdiği ad. "@dosya.dll,-12" biçimindeki dolaylı ad çözülmez.
fn told_name(hwnd: u64) -> Option<String> {
    text(&store_of(hwnd)?, &PKEY_NAME).filter(|n| !n.starts_with('@'))
}

/// Bütün pencereler aynı argümansız başka exe'yi bildiriyorsa o. Tarayıcıda web uygulamasının penceresi başka
/// komut bildirir ama tarayıcının sabiti değişmemelidir.
fn agreed(target: &str, declared: &[Command]) -> Option<String> {
    let first = declared.first()?;
    let same = declared.iter().all(|c| c.plain && c.exe.eq_ignore_ascii_case(&first.exe));
    (same && !first.exe.eq_ignore_ascii_case(target)).then(|| first.exe.clone())
}

/// Sabitin hedefi yanlışsa ayarda düzeltir ve doğru hedefi döndürür.
pub fn repair(app: &AppHandle, pin: &crate::apps::AppShortcut) -> Option<String> {
    let (right, name) = corrected(&pin.target)?;
    let _ = crate::settings::modify(app, |s| {
        if s.apps.iter().any(|a| a.target.eq_ignore_ascii_case(&right)) {
            return;
        }
        if let Some(a) = s.apps.iter_mut().find(|a| a.id == pin.id && a.target == pin.target) {
            if a.name.eq_ignore_ascii_case(&crate::apps::default_name(&pin.target)) {
                a.name = name;
            }
            a.target = right.clone();
        }
    });
    Some(right)
}

/// Dock sayımında yanlış sabit görülünce arka planda bir kez düzeltilir (uygulama sonra tümüyle kapansa da açılsın).
pub fn repair_later(app: &AppHandle, pin: crate::apps::AppShortcut) {
    static TRIED: Mutex<Option<HashSet<String>>> = Mutex::new(None);
    if !TRIED.lock().unwrap_or_else(|p| p.into_inner()).get_or_insert_default().insert(format!("{}|{}", pin.id, pin.target)) {
        return;
    }
    let app = app.clone();
    let _ = std::thread::Builder::new().name("zodyvel-sabit".into()).spawn(move || repair(&app, &pin));
}

// --- Windows ---------------------------------------------------------------------------------------------

pub fn store_of(hwnd: u64) -> Option<IPropertyStore> {
    unsafe { SHGetPropertyStoreForWindow(HWND(hwnd as *mut _)) }.ok()
}

pub fn text(store: &IPropertyStore, key: &PROPERTYKEY) -> Option<String> {
    let text = unsafe { store.GetValue(key) }.ok()?.to_string();
    (!text.trim().is_empty()).then_some(text)
}

pub fn command(store: &IPropertyStore) -> Option<Command> {
    parse(&text(store, &PKEY_COMMAND)?)
}

/// Başlat menüsündeki öğe ve kısayolunun hedefi.
fn start_item(aumid: &str) -> Option<Option<String>> {
    let item: IShellItem2 = unsafe { SHCreateItemFromParsingName(&HSTRING::from(format!("shell:AppsFolder\\{aumid}")), None) }.ok()?;
    let link = unsafe { item.GetString(&PKEY_LINK_TARGET) }.ok().and_then(|p| {
        let text = unsafe { p.to_string() }.ok();
        unsafe { windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _)) };
        text.filter(|t| !t.is_empty())
    });
    Some(link)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELPER: &str = r"C:\Program Files (x86)\Steam\bin\cef\cef.win64\steamwebhelper.exe";
    const STEAM: &str = r"C:\Program Files (x86)\Steam\steam.exe";

    fn cmd(exe: &str, plain: bool) -> Command {
        Command { exe: exe.into(), plain }
    }

    #[test]
    fn parses_commands() {
        assert_eq!(parse(STEAM), Some(cmd(STEAM, true)), "tırnaksız, boşluklu yol");
        assert_eq!(parse(r#""C:\B 5\blender-launcher.exe""#), Some(cmd(r"C:\B 5\blender-launcher.exe", true)));
        assert_eq!(parse(r#""C:\G\chrome.exe" --profile-directory=Default"#), Some(cmd(r"C:\G\chrome.exe", false)));
        assert_eq!(parse(r"C:\A B\x.exe --a y.exe"), Some(cmd(r"C:\A B\x.exe", false)));
        assert_eq!(parse(r"C:\a.exe.d\x.exe"), Some(cmd(r"C:\a.exe.d\x.exe", true)));
        for bad in ["", "x.exe", r"\\sunucu\p\x.exe", r"C:\x.cmd", r#""C:\x.exe"#, "https://x/y.exe", r"%YOKBOYLE%\x.exe"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
        let root = std::env::var("SystemRoot").unwrap();
        assert_eq!(parse(r"%SystemRoot%\notepad.exe"), Some(cmd(&format!(r"{root}\notepad.exe"), true)));
    }

    #[test]
    fn launcher_skips_version_folder() {
        assert_eq!(launcher(r"C:\L\Discord\app-1.0.9275\Discord.exe").as_deref(), Some(r"C:\L\Discord\Discord.exe"));
        assert_eq!(launcher(r"C:\L\app-data\X.exe"), None);
        assert_eq!(launcher(r"C:\L\Discord\Discord.exe"), None);
        assert_eq!(launcher("x.exe"), None);
        assert_eq!(exe_key(r"C:\L\Discord\app-1.0.9\Discord.exe"), exe_key(r"C:\L\discord\Discord.exe"));
    }

    #[test]
    fn chooses_what_really_opens() {
        let none = |_: &str| None;
        let all = |_: &str| true;
        // Steam: yardımcı süreç yerine bildirdiği exe.
        assert_eq!(choose(HELPER, Some("Valve.Steam.Client"), Some(&cmd(STEAM, true)), none, all), STEAM);
        assert_eq!(choose(HELPER, None, Some(&cmd(STEAM, true)), none, |_| false), HELPER, "bildirilen dosya yoksa eskisi gibi");
        // Chrome'un kendisi: exe aynı, Başlat menüsüne bakılmaz.
        let chrome = r"C:\G\chrome.exe";
        assert_eq!(choose(chrome, Some("Chrome"), Some(&cmd(chrome, false)), |_| panic!("gerek yok"), all), chrome);
        // Web uygulaması: argüman ister, Başlat menüsündeki öğe açılır; öğe yoksa eskisi gibi.
        let proxy = cmd(r"C:\G\chrome_proxy.exe", false);
        let item = |_: &str| Some(Some(r"C:\G\chrome_proxy.exe".to_owned()));
        assert_eq!(choose(chrome, Some("Chrome._crx_abc"), Some(&proxy), item, all), r"shell:AppsFolder\Chrome._crx_abc");
        assert_eq!(choose(chrome, Some("Chrome._crx_abc"), Some(&proxy), none, all), chrome);
        // Kimliği var, komutu yok: Başlat menüsü başka bir programı açıyorsa o, aynıysa exe.
        assert_eq!(choose(r"C:\J\javaw.exe", Some("Oyun"), None, |_| Some(Some(r"C:\O\oyun.exe".into())), all), r"shell:AppsFolder\Oyun");
        assert_eq!(choose(r"C:\O\oyun.exe", Some("Oyun"), None, |_| Some(Some(r"C:\o\Oyun.exe".into())), all), r"C:\O\oyun.exe");
        // Sürüm klasörü.
        assert_eq!(choose(r"C:\D\app-1.2.3\D.exe", None, None, none, all), r"C:\D\D.exe");
        assert_eq!(choose(r"C:\D\app-1.2.3\D.exe", None, None, none, |_| false), r"C:\D\app-1.2.3\D.exe");
    }

    #[test]
    fn repairs_only_when_windows_agree() {
        let steam = cmd(STEAM, true);
        assert_eq!(agreed(HELPER, &[steam.clone(), steam.clone()]).as_deref(), Some(STEAM));
        assert_eq!(agreed(STEAM, std::slice::from_ref(&steam)), None);
        assert_eq!(agreed(HELPER, &[]), None);
        // Tarayıcı ve web uygulaması aynı exe'de: tarayıcının sabiti yerinde kalır.
        assert_eq!(agreed(r"C:\G\chrome.exe", &[cmd(r"C:\G\chrome_proxy.exe", false)]), None);
        assert_eq!(agreed(HELPER, &[steam, cmd(HELPER, true)]), None);
    }

    /// Elle: bu bilgisayardaki pencerelerin neyle açılacağını yazar (hiçbir şeyi açmaz).
    #[test]
    #[ignore = "gerçek pencereleri okur"]
    fn canli_hedefler() {
        let _com = icons::com();
        let mut seen = HashSet::new();
        for (hwnd, exe) in winwatch::windows_with_exe() {
            let store = store_of(hwnd);
            let aumid = store.as_ref().and_then(|s| text(s, &icons::PKEY_AUMID));
            let to = target(hwnd, &exe, aumid.as_deref());
            if seen.insert((exe.clone(), to.clone())) && (aumid.is_some() || to != exe) {
                println!("{exe}\n   kimlik {aumid:?}\n   açılır {to}\n   ad {:?}\n   düzeltme {:?}", name(hwnd, &exe, &to), corrected(&exe));
            }
        }
        for id in ["Chrome", "com.squirrel.Discord.Discord", "Valve.Steam.Client"] {
            println!("Başlat menüsü {id}: {:?}", start_item(id));
        }
    }
}
