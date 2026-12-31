//! Aramadaki Windows ayarları: Denetim Masası'nın bölümleri ve görevleri ("Güç planı seçin"), Ayarlar uygulamasının
//! satırları. Adadaki arama çubuğu (`launcher.rs`) ve Başlat menüsü (`start/apps.rs`) aynı dizini kullanır.
//!
//! - Liste elle yazılmaz: görevler kabuğun kendi klasöründen, Ayarlar satırları Windows'un kendi dizin dosyasından
//!   okunur; adlar Windows'un dilindedir. Yeni bir Windows sürümünün satırları kendiliğinden gelir.
//! - Arama başlayınca bir kez okunur, arama kapanınca bırakılır (`release`). İzleyici ve zamanlayıcı yok.
//! - Arayüz yalnız kimlik verir; dizinde olmayan kimlik açılmaz.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard};

use serde::Serialize;

use crate::apps::fnv;
use crate::lang::tr;
use crate::{debuglog, dock::icons, win};

const CONTROL_PANEL: &str = r"shell:::{26EE0668-A00A-44D7-9371-BEB064C98683}\0";
const TASKS: &str = "shell:::{ED7BA470-8E54-465E-825C-99712043E01C}";
/// Bozuk ya da beklenmedik büyük bir listeye karşı üst sınır.
const MAX: usize = 4000;
const MAX_FILE: u64 = 16 << 20;

/// Ayarlar uygulamasının ana sayfası (Başlat menüsündeki düğme). Dizindeki kimlikler 16 haneli, karışmaz.
pub const HOME: &str = "home";

/// Bir kez okunup iş bitince bırakılan liste. Okuma sürerken bırakıldıysa sonuç saklanmaz ve `release` beklemez.
pub struct Cache<T> {
    slot: Mutex<(u64, Option<Arc<T>>)>,
    reading: Mutex<()>,
}

impl<T> Cache<T> {
    pub const fn new() -> Self {
        Self { slot: Mutex::new((0, None)), reading: Mutex::new(()) }
    }

    fn slot(&self) -> MutexGuard<'_, (u64, Option<Arc<T>>)> {
        self.slot.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn get(&self, read: impl FnOnce() -> T) -> Arc<T> {
        let ready = |slot: &(u64, Option<Arc<T>>)| slot.1.clone();
        if let Some(list) = ready(&self.slot()) {
            return list;
        }
        let _one = self.reading.lock().unwrap_or_else(|p| p.into_inner());
        let turn = {
            let slot = self.slot();
            if let Some(list) = ready(&slot) {
                return list;
            }
            slot.0
        };
        let list = Arc::new(read());
        let mut slot = self.slot();
        if slot.0 == turn {
            slot.1 = Some(list.clone());
        }
        list
    }

    pub fn release(&self) {
        let mut slot = self.slot();
        slot.0 += 1;
        slot.1 = None;
    }
}

enum Target {
    /// `ms-settings:` adresi.
    Page(String),
    /// Kabuk öğesinin kimlik listesi: Denetim Masası görevlerinin adresle açılan yolu yok.
    Item(Vec<u8>),
}

struct Entry {
    hit: Hit,
    target: Target,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Hit {
    pub id: String,
    pub name: String,
    /// Satırın sağındaki yer: "Güç Seçenekleri", "Denetim Masası", "Windows ayarı".
    pub hint: String,
    /// Windows'un bu ayar için tanıdığı öbür sözcükler (";" ile ayrılmış); yoksa boş.
    pub words: String,
}

static INDEX: Cache<Vec<Entry>> = Cache::new();

// ───────────────────────────── saf kısım ─────────────────────────────

/// Bir satırın dizin dosyasındaki hâli.
#[derive(Debug, PartialEq)]
struct Row<'a> {
    /// Adın kaynak adresi (`@{…}`).
    name: &'a str,
    page: &'a str,
}

fn tag<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let open = format!("<{name}>");
    let start = xml.find(&open)? + open.len();
    let len = xml[start..].find(&format!("</{name}>"))?;
    Some(xml[start..start + len].trim())
}

/// Aynı ayarın Windows'taki açık/kapalı özelliklere göre birkaç yazılışı var: özellik istemeyen ve hepsi kapalıyken
/// geçerli olan yazılış alınır.
fn applies(open_tag: &str) -> bool {
    !open_tag.contains("IncludeWithFeature=") || open_tag.contains("IncludeWithFeature=\"KeywordsCleanupOffRemoveActionWordsOff\"")
}

/// Sayfanın `ms-settings:` adı. Dosya sayfanın bütün alt adlarını alfabe sırasıyla verir; sayfanın kendisi çoğunlukla
/// en kısasıdır, öyle olmayanlar elle.
fn page_of<'a>(page_id: &str, ids: &'a str) -> Option<&'a str> {
    let known = match page_id {
        "SettingsPagePowerAndBattery" => "powersleep",
        "SettingsPageTimeRegionLanguage" => "regionlanguage",
        "SettingsPageNetworkManageAdapterOptions" => "network-advancedsettings",
        "SettingsPageNetworkAirplaneMode" => "network-airplanemode",
        _ => "",
    };
    let valid = |id: &&str| !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    let ids = || ids.split(';').map(str::trim).filter(valid);
    ids().find(|id| *id == known).or_else(|| ids().min_by_key(|id| id.len()))
}

/// Windows'un ayar dizininden Ayarlar uygulamasının satırları.
fn rows(xml: &str) -> Vec<Row<'_>> {
    let mut seen = HashSet::new();
    xml.split("<SearchableContent")
        .skip(1)
        .filter_map(|part| {
            let (open, body) = part.split_once('>')?;
            if !applies(open) {
                return None;
            }
            let page = page_of(tag(body, "PageID")?, tag(body, "PolicyIds")?)?;
            let name = tag(body, "Description").filter(|n| n.starts_with('@'))?;
            seen.insert((name, page)).then_some(Row { name, page })
        })
        .take(MAX)
        .collect()
}

/// Aynı adlı ve aynı yerdeki satır bir kez kalır.
fn build(list: Vec<(String, String, String, Target)>) -> Vec<Entry> {
    let mut seen = HashSet::new();
    list.into_iter()
        .map(|(name, hint, words, target)| (name.trim().to_owned(), hint, words, target))
        .filter(|(name, ..)| !name.is_empty() && !name.chars().any(char::is_control))
        .filter(|(name, hint, ..)| seen.insert((name.to_lowercase(), hint.clone())))
        // Kimlik ada bağlı: dizin arada yeniden okunsa da aynı satırı gösterir.
        .map(|(name, hint, words, target)| Entry { hit: Hit { id: format!("{:016x}", fnv(&format!("{name}\n{hint}"))), name, hint, words }, target })
        .collect()
}

// ───────────────────────────── Windows kısmı ─────────────────────────────

/// Kabuk klasöründeki öğeler: ad, bağlı olduğu bölüm, arama sözcükleri, kimlik listesi.
fn shell_items(folder: &str) -> Vec<(String, String, String, Vec<u8>)> {
    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{BHID_EnumItems, IEnumShellItems, IShellItem, IShellItem2, ILGetSize, SHCreateItemFromParsingName, SHGetIDListFromObject, SIGDN_NORMALDISPLAY};
    use windows::core::{GUID, HSTRING, Interface, PWSTR};
    const SUMMARY: GUID = GUID::from_u128(0xF29F85E0_4FF9_1068_AB91_08002B27B3D9);
    /// System.ApplicationName ve System.Keywords
    const PLACE: PROPERTYKEY = PROPERTYKEY { fmtid: SUMMARY, pid: 18 };
    const WORDS: PROPERTYKEY = PROPERTYKEY { fmtid: SUMMARY, pid: 5 };
    let _com = icons::com();
    // SAFETY: dönen dizgi CoTaskMem ile ayrılır, okunduktan sonra bırakılır.
    let take = |raw: PWSTR| unsafe {
        let text = raw.to_string().unwrap_or_default();
        CoTaskMemFree(Some(raw.0 as *const _));
        text
    };
    let mut out = Vec::new();
    // SAFETY: COM bu iş parçacığında açık; nesneler `_com`dan önce bırakılır. Kimlik listesi kopyalanıp bırakılır.
    unsafe {
        let Ok(folder) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(folder), None) else { return out };
        let Ok(items) = folder.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else { return out };
        while out.len() < MAX {
            let mut next = [None];
            if items.Next(&mut next, None).is_err() {
                break;
            }
            let Some(item) = next[0].take() else { break };
            let Ok(name) = item.GetDisplayName(SIGDN_NORMALDISPLAY).map(take) else { continue };
            let more = item.cast::<IShellItem2>().ok();
            let read = |key: &PROPERTYKEY| more.as_ref().and_then(|m| m.GetString(key).ok()).map(take).unwrap_or_default();
            let Ok(list) = SHGetIDListFromObject(&item) else { continue };
            let bytes = std::slice::from_raw_parts(list.cast::<u8>(), ILGetSize(Some(list)) as usize).to_vec();
            CoTaskMemFree(Some(list as *const _));
            out.push((name, read(&PLACE), read(&WORDS), bytes));
        }
    }
    out
}

/// `@{…}` kaynak adresinin Windows'un dilindeki metni.
fn resource(address: &str) -> Option<String> {
    use windows::Win32::UI::Shell::SHLoadIndirectString;
    use windows::core::HSTRING;
    let mut buf = [0u16; 512];
    unsafe { SHLoadIndirectString(&HSTRING::from(address), &mut buf, None) }.ok()?;
    let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..end]))
}

/// Ayarlar uygulamasının satırları (ad, sayfa). Klasörde Windows'un özelliklerine göre birkaç dosya durur; sayfa adı
/// taşıyan ilki yeter.
fn settings_rows() -> Vec<(String, String)> {
    let dir = win::windows_dir().join(r"ImmersiveControlPanel\Settings");
    let mut files: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    files.sort();
    for file in files {
        if !file.extension().is_some_and(|e| e.eq_ignore_ascii_case("xml")) || file.metadata().map_or(true, |m| m.len() > MAX_FILE) {
            continue;
        }
        let Ok(xml) = std::fs::read_to_string(&file) else { continue };
        let rows = rows(&xml);
        if !rows.is_empty() {
            return rows.iter().filter_map(|r| Some((resource(r.name)?, format!("ms-settings:{}", r.page)))).collect();
        }
    }
    Vec::new()
}

fn scan() -> Vec<Entry> {
    let at = std::time::Instant::now();
    let panel = tr("Denetim Masası");
    let mut list = Vec::new();
    // Denetim Masası ve Ayarlar birbirini beklemesin.
    let pages = std::thread::scope(|s| {
        let pages = s.spawn(settings_rows);
        for (name, _, words, item) in shell_items(CONTROL_PANEL) {
            list.push((name, panel.to_owned(), words, Target::Item(item)));
        }
        for (name, place, words, item) in shell_items(TASKS) {
            list.push((name, if place.is_empty() { panel.to_owned() } else { place }, words, Target::Item(item)));
        }
        pages.join().unwrap_or_default()
    });
    let setting = tr("Windows ayarı");
    list.extend(pages.into_iter().map(|(name, page)| (name, setting.to_owned(), String::new(), Target::Page(page))));
    let index = build(list);
    debuglog::line(format!("windows ayarları: {} satır, {} ms", index.len(), at.elapsed().as_millis()));
    index
}

/// Bütün satırlar (eşleştirme arayüzde, src/lib/quick.ts).
pub fn list() -> Vec<Hit> {
    INDEX.get(scan).iter().map(|e| e.hit.clone()).collect()
}

/// Kimliği verilen ayarı açar. Ana sayfa için dizin okunmaz.
pub fn open(id: &str) -> Result<(), String> {
    if id == HOME {
        return if win::shell_open("ms-settings:") { Ok(()) } else { Err(tr("Ayar açılamadı.").into()) };
    }
    let index = INDEX.get(scan);
    let entry = index.iter().find(|e| e.hit.id == id).ok_or(tr("Ayar bulunamadı."))?;
    let ok = match &entry.target {
        Target::Page(page) => win::shell_open(page),
        Target::Item(item) => open_item(item),
    };
    if ok { Ok(()) } else { Err(tr("Ayar açılamadı.").into()) }
}

/// Kabuk öğesini varsayılan eylemiyle açar.
fn open_item(item: &[u8]) -> bool {
    use windows::Win32::UI::Shell::{SEE_MASK_FLAG_NO_UI, SEE_MASK_INVOKEIDLIST, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let _com = icons::com();
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_INVOKEIDLIST | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        nShow: SW_SHOWNORMAL.0,
        lpIDList: item.as_ptr().cast_mut().cast(),
        ..Default::default()
    };
    // SAFETY: `item` kabuğun verdiği kimlik listesinin tam kopyasıdır ve çağrı bitene kadar yaşar.
    unsafe { ShellExecuteExW(&mut info) }.is_ok()
}

/// Arama kapandı: dizin bellekten bırakılır.
pub fn release() {
    INDEX.release();
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<PCSettings>
<SearchableContent><Filename>a</Filename><SettingIdentity><PageID>SettingsPagePowerAndBattery</PageID><PolicyIds>batterysaver;powersleep;presence</PolicyIds></SettingIdentity><SettingInformation><Description>@{guc}</Description></SettingInformation></SearchableContent>
<SearchableContent ExcludeWithFeature="X"><SettingIdentity><PageID>SettingsPageAudio</PageID><PolicyIds>apps-volume;sound;sound-devices</PolicyIds></SettingIdentity><SettingInformation><Description>@{ses}</Description></SettingInformation></SearchableContent>
<SearchableContent IncludeWithFeature="X"><SettingIdentity><PageID>SettingsPageAudio</PageID><PolicyIds>sound</PolicyIds></SettingIdentity><SettingInformation><Description>@{ses-yeni}</Description></SettingInformation></SearchableContent>
<SearchableContent><SettingIdentity><PageID>SettingsPageAudio</PageID><PolicyIds>sound</PolicyIds></SettingIdentity><SettingInformation><Description>@{ses}</Description></SettingInformation></SearchableContent>
<SearchableContent><SettingIdentity><PageID>{12B1}</PageID></SettingIdentity><SettingInformation><Description>@shell32.dll,-1</Description></SettingInformation></SearchableContent>
</PCSettings>"#;

    #[test]
    fn rows_come_from_the_windows_index() {
        assert_eq!(rows(XML), [Row { name: "@{guc}", page: "powersleep" }, Row { name: "@{ses}", page: "sound" }]);
        assert!(rows("").is_empty());
        assert!(rows("<SearchableContent").is_empty());
    }

    #[test]
    fn page_is_only_a_plain_name() {
        assert_eq!(page_of("x", "display;display-advanced"), Some("display"));
        assert_eq!(page_of("x", "a b;c:\\d;"), None);
    }

    #[test]
    fn same_name_in_the_same_place_once() {
        let row = |name: &str, hint: &str| (name.to_owned(), hint.to_owned(), String::new(), Target::Page(String::new()));
        let list = build(vec![row("Fare", "a"), row(" fare ", "a"), row("Fare", "b"), row("", "a"), row("x\ny", "a")]);
        assert_eq!(list.iter().map(|e| (e.hit.name.as_str(), e.hit.hint.as_str())).collect::<Vec<_>>(), [("Fare", "a"), ("Fare", "b")]);
        assert_ne!(list[0].hit.id, list[1].hit.id);
        assert!(list.iter().all(|e| e.hit.id != HOME));
    }

    #[test]
    fn released_while_reading_is_not_kept() {
        let cache: Cache<u8> = Cache::new();
        assert_eq!(*cache.get(|| { cache.release(); 1 }), 1);
        assert_eq!(*cache.get(|| 2), 2);
        assert_eq!(*cache.get(|| 3), 2);
        cache.release();
        assert_eq!(*cache.get(|| 4), 4);
    }

    #[test]
    #[ignore = "canlı: bu bilgisayarın Windows ayarlarını okur, hiçbir şey açmaz"]
    fn live_settings() {
        let at = std::time::Instant::now();
        let index = scan();
        println!("{} satır, {} ms", index.len(), at.elapsed().as_millis());
        let (pages, items): (Vec<_>, Vec<_>) = index.iter().partition(|e| matches!(e.target, Target::Page(_)));
        println!("{} ayar, {} Denetim Masası", pages.len(), items.len());
        assert!(pages.len() > 300 && items.len() > 100);
        if let Some(file) = std::env::var_os("ZODYVEL_AYAR_CIKTI") {
            std::fs::write(file, serde_json::to_string(&list()).unwrap()).unwrap();
        }
    }

    #[test]
    #[ignore = "canlı: ZODYVEL_AYAR_AC adlı Denetim Masası satırını gerçekten açar"]
    fn live_open() {
        let name = std::env::var("ZODYVEL_AYAR_AC").unwrap();
        let hit = list().into_iter().find(|h| h.name == name).unwrap();
        println!("{} | {}", hit.name, hit.hint);
        open(&hit.id).unwrap();
        std::thread::sleep(std::time::Duration::from_secs(4));
    }
}
