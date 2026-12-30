//! Başlat menüsünün uygulama dizini, sabitleri ve açma komutları.
//!
//! - Dizin Windows'un kendi "Uygulamalar" klasöründen okunur (`shell:AppsFolder`): Başlat menüsündeki kısayollar ve
//!   Mağaza (MSIX) uygulamaları tek listede, adları Windows'un dilinde. İlk ihtiyaçta arka planda bir kez okunur, menü
//!   kapanınca bırakılır (`release_apps`). Dosya izleyici ve zamanlayıcı yok.
//! - Arayüz yol vermez, yalnız dizindeki kimliği verir; dizinde ya da sabitlerde olmayan kimlik açılmaz.
//! - "Yönetici olarak aç" Windows'un kendi onayını gösterir; Zodyvel yetki yükseltmez.
//! - Yazılan metin hiçbir yere kaydedilmez. Web araması varsayılan tarayıcıya devredilir (`launcher.rs`).

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, WebviewWindow};

use super::{LABEL, Msg, is_open, lock, send};
use crate::lang::{tr, trf};
use crate::dock::icons;
use crate::{debuglog, launcher, settings, widgets, win, winsettings};

/// En çok sabit: Bant hepsini, Alttan ada ilk 12'sini gösterir.
pub const MAX_PINS: usize = 14;
/// Kimlik ve ad için üst sınır (bozuk ayar dosyası).
const MAX_ID: usize = 600;
pub(super) const MAX_NAME: usize = 200;
/// Dizinde en çok bu kadar uygulama.
const MAX_APPS: usize = 2000;
pub(crate) const FOLDER: &str = r"shell:AppsFolder\";
const EXPLORER: &str = "Microsoft.Windows.Explorer";

/// Sabitlenen uygulama: Windows'un uygulama kimliği ve son bilinen adı (dizin okunmadan çizilebilsin).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Pin {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct App {
    pub id: String,
    pub name: String,
    /// Aynı adlı uygulamaları ayıran kısa bilgi (ör. sürüm klasörü); tek ise boş.
    pub note: String,
    /// "Yönetici olarak aç" sunulur.
    admin: bool,
    /// "Dosya konumunu aç" sunulur: açtığı dosya bu bilgisayarda duruyor (Mağaza uygulamalarında ve adreslerde yok).
    place: bool,
}

/// Windows'un listesinden bir kayıt: kimlik, görünen ad, gösterilebilir dosyası var mı.
type Raw = (String, String, bool);

/// Dizin yalnız menü açıkken bellekte durur.
static INDEX: Mutex<Option<Vec<App>>> = Mutex::new(None);

// ───────────────────────────── saf kısım ─────────────────────────────

pub(super) fn valid(text: &str, max: usize) -> bool {
    !text.trim().is_empty() && text.len() <= max && !text.chars().any(char::is_control)
}

/// Sabit listesi: bozuk ve yinelenen kayıtlar atılır, en çok `MAX_PINS` kalır.
pub fn clean_pins(pins: Vec<Pin>) -> Vec<Pin> {
    let mut seen = HashSet::new();
    pins.into_iter()
        .filter(|p| valid(&p.id, MAX_ID) && valid(&p.name, MAX_NAME))
        .filter(|p| seen.insert(p.id.to_lowercase()))
        .take(MAX_PINS)
        .collect()
}

/// Uygulama olmayan kayıtlar: kaldırma ve yardım kısayolları, belge ve site bağlantıları. Oyun adresleri (steam://) kalır.
fn noise(id: &str, name: &str) -> bool {
    let id = id.to_lowercase();
    launcher::noise(name) || ["http://", "https://"].iter().any(|p| id.starts_with(p)) || [".url", ".html", ".htm", ".txt", ".pdf", ".chm"].iter().any(|e| id.ends_with(e))
}

/// Tarayıcının kurduğu web uygulaması (Chrome, Edge).
fn web_app(id: &str) -> bool {
    id.contains("._crx_")
}

/// Yolun, aynı adlı öbür kayıtlarda bulunmayan ilk klasörü (ör. "6000.3.12f1"). Yol yoksa boş.
fn own_folder(id: &str, others: &[&str]) -> String {
    let parts = |path: &str| path.split('\\').map(str::to_lowercase).collect::<HashSet<_>>();
    let taken: Vec<HashSet<String>> = others.iter().map(|o| parts(o)).collect();
    let mut dirs: Vec<&str> = id.split('\\').collect();
    dirs.pop();
    dirs.into_iter().find(|d| !d.starts_with('{') && !taken.iter().any(|t| t.contains(&d.to_lowercase()))).unwrap_or_default().to_owned()
}

/// Ham listeden dizin: gürültü ve yinelenen kimlik atılır, aynı adlı uygulamalar ayırt edilir.
fn build(raw: Vec<Raw>) -> Vec<App> {
    let mut seen = HashSet::new();
    let list: Vec<Raw> = raw
        .into_iter()
        .map(|(id, name, place)| (id, name.trim().to_owned(), place))
        .filter(|(id, name, _)| valid(id, MAX_ID) && valid(name, MAX_NAME) && !noise(id, name))
        .filter(|(id, ..)| seen.insert(id.to_lowercase()))
        .take(MAX_APPS)
        .collect();
    let mut same: HashMap<String, Vec<&str>> = HashMap::new();
    for (id, name, _) in &list {
        same.entry(name.to_lowercase()).or_default().push(id);
    }
    list.iter()
        .map(|(id, name, place)| {
            let others: Vec<&str> = same[&name.to_lowercase()].iter().copied().filter(|o| *o != id).collect();
            let note = if others.is_empty() {
                String::new()
            } else if web_app(id) {
                tr("Web uygulaması").into()
            } else {
                own_folder(id, &others)
            };
            App { id: id.clone(), name: name.clone(), note, admin: !id.contains("://") && id != EXPLORER, place: *place }
        })
        .collect()
}

/// Hiç sabit seçilmemişken gelen ilk liste: kullanıcının ada kısayolları, sonra her Windows'ta bulunan birkaçı.
pub(crate) fn suggest(apps: &[App], shortcuts: &[String]) -> Vec<Pin> {
    const KNOWN: [&str; 10] = [
        "Chrome",
        "MSEdge",
        EXPLORER,
        "Microsoft.VisualStudioCode",
        "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App",
        "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App",
        "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
        "Microsoft.ScreenSketch_8wekyb3d8bbwe!App",
        "Microsoft.WindowsStore_8wekyb3d8bbwe!App",
        "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel",
    ];
    let own = shortcuts.iter().filter_map(|name| apps.iter().find(|a| a.name.to_lowercase() == name.to_lowercase()));
    let known = KNOWN.iter().filter_map(|id| apps.iter().find(|a| a.id.eq_ignore_ascii_case(id)));
    clean_pins(own.chain(known).map(|a| Pin { id: a.id.clone(), name: a.name.clone() }).collect())
}

/// Arayüzün verdiği sıra. Dizinde de eski listede de olmayan kimlik yok sayılır; ad dizindekine tazelenir.
pub(super) fn arrange(ids: &[String], apps: &[App], old: &[Pin]) -> Vec<Pin> {
    clean_pins(
        ids.iter()
            .filter_map(|id| {
                let name = apps.iter().find(|a| a.id == *id).map(|a| &a.name).or_else(|| old.iter().find(|p| p.id == *id).map(|p| &p.name))?;
                Some(Pin { id: id.clone(), name: name.clone() })
            })
            .collect(),
    )
}

// ───────────────────────────── Windows kısmı ─────────────────────────────

/// Uygulamanın açtığı dosya (kısayolun hedefi). Mağaza uygulamasında, adreste, ağda ve silinmiş dosyada None.
fn target(item: &windows::Win32::UI::Shell::IShellItem) -> Option<std::path::PathBuf> {
    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::IShellItem2;
    use windows::core::{GUID, Interface};
    /// System.Link.TargetParsingPath
    const TARGET: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xB9B4B3FC_2B51_4A42_B5D8_324146AFCF25), pid: 2 };
    // SAFETY: dönen dizgi CoTaskMem ile ayrılır, okunduktan sonra bırakılır.
    let path = unsafe {
        let raw = item.cast::<IShellItem2>().ok()?.GetString(&TARGET).ok()?;
        let path = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0 as *const _));
        path?
    };
    super::files::local_file(&path)
}

/// Kimliği verilen uygulamanın dosyası.
fn target_of(id: &str) -> Option<std::path::PathBuf> {
    use windows::Win32::UI::Shell::{IShellItem, SHCreateItemFromParsingName};
    use windows::core::HSTRING;
    let _com = icons::com();
    // SAFETY: COM bu iş parçacığında açık; nesne `_com`dan önce bırakılır.
    let item: IShellItem = unsafe { SHCreateItemFromParsingName(&HSTRING::from(format!("{FOLDER}{id}")), None) }.ok()?;
    target(&item)
}

/// `shell:AppsFolder` içeriği.
fn scan() -> Vec<Raw> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{
        BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, KF_FLAG_DEFAULT, SHGetKnownFolderItem, SIGDN, SIGDN_NORMALDISPLAY,
        SIGDN_PARENTRELATIVEPARSING,
    };
    let _com = icons::com();
    let text = |item: &IShellItem, kind: SIGDN| {
        // SAFETY: dönen dizgi CoTaskMem ile ayrılır, okunduktan sonra bırakılır.
        unsafe {
            let raw = item.GetDisplayName(kind).ok()?;
            let text = raw.to_string().ok();
            CoTaskMemFree(Some(raw.0 as *const _));
            text
        }
    };
    let mut out = Vec::new();
    // SAFETY: COM bu iş parçacığında açık; nesneler `_com`dan önce bırakılır.
    unsafe {
        let Ok(folder) = SHGetKnownFolderItem::<IShellItem>(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None) else { return out };
        let Ok(items) = folder.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else { return out };
        while out.len() < MAX_APPS {
            let mut next = [None];
            if items.Next(&mut next, None).is_err() {
                break;
            }
            let Some(item) = next[0].take() else { break };
            if let (Some(id), Some(name)) = (text(&item, SIGDN_PARENTRELATIVEPARSING), text(&item, SIGDN_NORMALDISPLAY)) {
                let place = target(&item).is_some();
                out.push((id, name, place));
            }
        }
    }
    out
}

/// Bütün uygulamalar, şimdi okunur (adadaki arama çubuğu da bunu kullanır).
pub(crate) fn read() -> Vec<App> {
    build(scan())
}

/// Dizin; yoksa okunur. Okuma sürerken menü kapandıysa sonuç saklanmaz.
pub(super) fn index() -> Vec<App> {
    let mut slot = lock(&INDEX);
    if let Some(apps) = slot.as_ref() {
        return apps.clone();
    }
    let at = std::time::Instant::now();
    let apps = read();
    debuglog::line(format!("başlat menüsü: {} uygulama, {} ms", apps.len(), at.elapsed().as_millis()));
    if is_open() {
        *slot = Some(apps.clone());
    }
    apps
}

/// Menü kapandı: dizin bellekten bırakılır.
pub fn release_apps() {
    lock(&INDEX).take();
    winsettings::release();
}

pub(super) fn enabled(app: &AppHandle) -> Result<settings::Settings, String> {
    let current = settings::current(app);
    if current.start.enabled { Ok(current) } else { Err(tr("Başlat menüsü kapalı.").into()) }
}

fn pins_of(current: &settings::Settings) -> &[Pin] {
    current.start.pins.as_deref().unwrap_or_default()
}

pub(crate) async fn blocking<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(job).await.map_err(|_| tr("İş tamamlanamadı.").into())
}

/// Kimlik sabitlerde ya da dizinde var mı.
async fn known(current: &settings::Settings, id: &str) -> Result<(), String> {
    if pins_of(current).iter().any(|p| p.id == id) {
        return Ok(());
    }
    let id = id.to_owned();
    if blocking(move || index().iter().any(|a| a.id == id)).await? { Ok(()) } else { Err(tr("Uygulama bulunamadı.").into()) }
}

/// Bütün uygulamalar (sıralama ve eşleştirme arayüzde).
#[tauri::command]
pub async fn start_apps(app: AppHandle) -> Result<Vec<App>, String> {
    enabled(&app)?;
    blocking(index).await
}

/// İlk açılışta sabit listesi hiç yoksa önerilenler yazılır; arayüz listeyi ayar olayıyla alır.
#[tauri::command]
pub async fn start_pins_seed(app: AppHandle) -> Result<(), String> {
    let current = enabled(&app)?;
    if current.start.pins.is_some() {
        return Ok(());
    }
    let shortcuts: Vec<String> = current.apps.iter().map(|a| a.name.clone()).collect();
    blocking(move || {
        let pins = suggest(&index(), &shortcuts);
        // Dizin okunamadıysa boş liste kalıcı olmasın.
        if pins.is_empty() {
            return Ok(());
        }
        settings::modify(&app, |s| {
            s.start.pins.get_or_insert(pins);
        })
        .map(|_| ())
    })
    .await?
}

/// Sabitleri verilen sıraya getirir (sabitle, kaldır, sürükle).
#[tauri::command]
pub async fn start_pins_set(app: AppHandle, ids: Vec<String>) -> Result<(), String> {
    let current = enabled(&app)?;
    if ids.len() > MAX_PINS {
        return Err(trf!("En çok {0} uygulama sabitlenebilir.", MAX_PINS));
    }
    blocking(move || {
        let old = pins_of(&current);
        // Yalnız sıralama ve kaldırmada dizin gerekmez.
        let apps = if ids.iter().all(|id| old.iter().any(|p| p.id == *id)) { Vec::new() } else { index() };
        settings::modify(&app, |s| {
            let pins = arrange(&ids, &apps, s.start.pins.as_deref().unwrap_or_default());
            s.start.pins = Some(pins);
        })
        .map(|_| ())
    })
    .await?
}

/// Uygulamanın simgesi (yalnız görünenler için istenir). Burada saklanmaz, arayüz menü kapanınca bırakır.
#[tauri::command]
pub async fn start_icon(app: AppHandle, id: String) -> Result<Option<String>, String> {
    known(&enabled(&app)?, &id).await?;
    blocking(move || icons::item_icon_fresh(&format!("{FOLDER}{id}"))).await
}

/// Uygulamayı açar ve menüyü kapatır. `admin`: Windows'un onay penceresiyle yönetici olarak.
#[tauri::command]
pub async fn start_open(app: AppHandle, id: String, admin: bool) -> Result<(), String> {
    known(&enabled(&app)?, &id).await?;
    let target = format!("{FOLDER}{id}");
    if admin {
        // Menü hep üstte: Windows'un onayı çıkmadan kapanır. Onay reddedilirse söylenecek bir şey yok.
        send(Msg::Close { restore: false });
        blocking(move || icons::run_as_admin(&target)).await?;
        return Ok(());
    }
    if !blocking(move || win::shell_open(&target)).await? {
        return Err(tr("Uygulama açılamadı.").into());
    }
    send(Msg::Close { restore: false });
    Ok(())
}

/// Uygulamanın dosyasını klasöründe gösterir ve menüyü kapatır.
#[tauri::command]
pub async fn start_reveal(app: AppHandle, id: String) -> Result<(), String> {
    known(&enabled(&app)?, &id).await?;
    if !blocking(move || target_of(&id).is_some_and(|path| icons::reveal(&path.to_string_lossy()))).await? {
        return Err(tr("Dosya konumu bulunamadı.").into());
    }
    send(Msg::Close { restore: false });
    Ok(())
}

/// Windows ayarları ve Denetim Masası (arama yazılınca bir kez istenir).
#[tauri::command]
pub async fn start_settings(app: AppHandle) -> Result<Vec<winsettings::Hit>, String> {
    enabled(&app)?;
    blocking(winsettings::list).await
}

/// Seçilen Windows ayarını açar ve menüyü kapatır.
#[tauri::command]
pub async fn start_setting_open(app: AppHandle, id: String) -> Result<(), String> {
    enabled(&app)?;
    blocking(move || winsettings::open(&id)).await??;
    send(Msg::Close { restore: false });
    Ok(())
}

/// Yazılan metni varsayılan tarayıcıda arar.
#[tauri::command]
pub async fn start_web(app: AppHandle, query: String) -> Result<(), String> {
    enabled(&app)?;
    blocking(move || launcher::search_web(&query)).await??;
    send(Msg::Close { restore: false });
    Ok(())
}

/// Yazılan adresi açar.
#[tauri::command]
pub async fn start_url(app: AppHandle, url: String) -> Result<(), String> {
    enabled(&app)?;
    blocking(move || launcher::open_address(&url)).await??;
    send(Msg::Close { restore: false });
    Ok(())
}

/// "Adada gör": ada ilgili sekmede açılır, menü kapanır. Onay menüden verilmez.
#[tauri::command]
pub fn start_island(app: AppHandle, target: String) -> Result<(), String> {
    enabled(&app)?;
    if widgets::open_on_island(&app, &target) {
        send(Msg::Close { restore: true });
    }
    Ok(())
}

/// Zody'ye sor (Tab): metin adadaki sohbet yoluna gider, cevap `ask://reply` ile döner.
#[tauri::command]
pub fn start_ask(app: AppHandle, text: String, fresh: bool) -> Result<(), String> {
    if enabled(&app)?.modules.no_ai {
        return Err(tr("AI kapalı (Ayarlar › Modüller).").into());
    }
    crate::ask::say(&app, &text, fresh, LABEL)
}

/// AI şeridi: yalnız menünün penceresi ve modül açıkken (`widgets_agents`).
pub fn sees_agents(window: &WebviewWindow, app: &AppHandle) -> bool {
    let current = settings::current(app);
    window.label() == LABEL && current.modules.agents && !current.modules.no_ai
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(list: &[(&str, &str)]) -> Vec<Raw> {
        list.iter().map(|(id, name)| ((*id).to_owned(), (*name).to_owned(), id.ends_with(".exe"))).collect()
    }

    fn pin(id: &str) -> Pin {
        Pin { id: id.into(), name: id.to_uppercase() }
    }

    #[test]
    fn index_drops_duplicates_links_and_uninstallers() {
        let apps = build(raw(&[
            ("Chrome", "Google Chrome"),
            ("chrome", "Google Chrome"),
            ("https://nodejs.org/", "Node.js website"),
            (r"{7C5A}\Kits\Docs.url", "Documentation"),
            (r"C:\Python\Doc\index.html", "Python Manuals"),
            ("Auto.{1}", "Uninstall Node.js"),
            ("steam://rungameid/1", "Oyun"),
            ("  ", "Boş"),
            ("x", " \n"),
        ]));
        assert_eq!(apps.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Google Chrome", "Oyun"]);
        assert!(apps[0].admin);
        assert!(!apps[1].admin);
    }

    #[test]
    fn twins_stay_and_say_what_differs() {
        let apps = build(raw(&[
            (r"{6D}\Unity\Editor\6000.3\Unity.exe", "Unity"),
            (r"{6D}\Unity\Editor\6000.7\Unity.exe", "Unity"),
            ("Chrome._crx_abc", "Posta"),
            ("Posta_x!App", "Posta"),
            ("tek", "Tek"),
        ]));
        assert_eq!(apps.iter().map(|a| a.note.as_str()).collect::<Vec<_>>(), ["6000.3", "6000.7", "Web uygulaması", "", ""]);
        assert_eq!(apps.iter().map(|a| a.place).collect::<Vec<_>>(), [true, true, false, false, false]);
    }

    #[test]
    fn pins_are_unique_and_limited() {
        let many: Vec<Pin> = (0..30).map(|i| pin(&format!("a{i}"))).collect();
        assert_eq!(clean_pins(many).len(), MAX_PINS);
        let odd = clean_pins(vec![pin("a"), pin("A"), pin(" "), pin("b\n"), Pin { id: "c".into(), name: "".into() }]);
        assert_eq!(odd, [pin("a")]);
    }

    #[test]
    fn order_keeps_only_known_apps() {
        let apps = build(raw(&[("yeni", "Yeni")]));
        let old = [pin("a"), pin("b")];
        let ids = ["b", "yeni", "yabancı", "a"].map(String::from);
        let out = arrange(&ids, &apps, &old);
        assert_eq!(out.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["b", "yeni", "a"]);
        assert_eq!(out[1].name, "Yeni");
    }

    #[test]
    #[ignore = "canlı: bu bilgisayarın uygulama listesini okur, hiçbir şey açmaz"]
    fn live_index_and_icons() {
        let at = std::time::Instant::now();
        let apps = build(scan());
        println!("{} uygulama, {} ms", apps.len(), at.elapsed().as_millis());
        assert!(apps.len() > 20);
        assert!(apps.iter().any(|a| a.id.contains('!')), "Mağaza uygulaması yok");
        println!("{} uygulamanın dosyası gösterilebilir", apps.iter().filter(|a| a.place).count());
        assert!(apps.iter().filter(|a| a.place).count() * 4 >= apps.len());
        assert!(apps.iter().filter(|a| a.place).all(|a| target_of(&a.id).is_some()), "kimlikten bulunamayan var");
        for a in apps.iter().filter(|a| !a.place) {
            println!("konumsuz: {}", a.id.contains('!'));
        }
        let at = std::time::Instant::now();
        let icons = apps.iter().filter(|a| icons::item_icon_fresh(&format!("{FOLDER}{}", a.id)).is_some()).count();
        println!("{icons} simge, {} ms", at.elapsed().as_millis());
        assert!(icons * 10 >= apps.len() * 9);
    }

    #[test]
    fn first_pins_start_with_the_users_shortcuts() {
        let apps = build(raw(&[("Chrome", "Google Chrome"), ("disc", "Discord"), (EXPLORER, "Dosya Gezgini"), ("z", "Başka")]));
        let pins = suggest(&apps, &["discord".into(), "yok".into()]);
        assert_eq!(pins.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["disc", "Chrome", EXPLORER]);
        assert!(suggest(&[], &[]).is_empty());
    }
}
