//! Kabuk yardımcıları (dock D2, D2.5): simgeler (`IShellItemImageFactory`, Başlat menüsünün gösterdiği simge;
//! .lnk'de **kısayol oku olmadan**), .lnk kısayolunun hedefi ve AUMID'si, uygulamanın son/sık kullanılan dosyaları
//! (`IApplicationDocumentLists`, Windows atlama listesinin belgeli kısmı), yönetici olarak çalıştırma ve dosya
//! konumunu açma. Sonuçlar bellekte önbelleklenir; boşta iş yok.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use windows::Win32::Foundation::{PROPERTYKEY, SIZE};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDIBits, GetObjectW, HBITMAP,
    HGDIOBJ,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile, STGM_READ,
};
use windows::Win32::UI::Shell::Common::IObjectArray;
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{
    ADLT_FREQUENT, ADLT_RECENT, ApplicationDocumentLists, IApplicationDocumentLists, IShellItem, IShellItemImageFactory, IShellLinkW,
    SHCreateItemFromParsingName, SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_NORMALDISPLAY, SIIGBF_ICONONLY, ShellExecuteW, ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, Interface, PWSTR, w};

const PX: i32 = 96;
/// PKEY_AppUserModel_ID {9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3}, 5.
pub const PKEY_AUMID: PROPERTYKEY =
    PROPERTYKEY { fmtid: windows::core::GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3), pid: 5 };

pub struct Com(bool);
impl Com {
    fn init() -> Com {
        Com(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

/// Kabuk öğesinin (`shell:AppsFolder\<AUMID>`, .lnk ya da dosya yolu) simgesi, data:image/png. Kabuğun görüntü
/// fabrikası kısayol okunu eklemez (ok, Gezgin'in görünümünde ayrıca çizilir). Bulunamazsa None.
pub fn item_icon_url(parsing_name: &str) -> Option<String> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();
    let key = parsing_name.to_lowercase();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(hit) = cache.lock().unwrap_or_else(|p| p.into_inner()).get(&key) {
        return hit.clone();
    }
    let url = item_icon_fresh(parsing_name);
    cache.lock().unwrap_or_else(|p| p.into_inner()).insert(key, url.clone());
    url
}

/// `item_icon_url`, ama saklamadan: uzun listelerin simgeleri burada birikmesin (Başlat menüsü).
pub fn item_icon_fresh(parsing_name: &str) -> Option<String> {
    use base64::Engine;
    let png = item_png(parsing_name)?;
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)))
}

/// Kabuk öğesinin simgesi, PNG baytları; saklanmaz.
pub fn item_png(parsing_name: &str) -> Option<Vec<u8>> {
    let (w, h, rgba) = item_rgba(parsing_name)?;
    Some(crate::apps::png_rgba(w, h, &rgba))
}

fn item_rgba(parsing_name: &str) -> Option<(u32, u32, Vec<u8>)> {
    let _com = Com::init();
    unsafe {
        let factory: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(parsing_name), None).ok()?;
        // Bayraksız boyut "sığacak şekilde küçült" demek: en çok PX×PX.
        let bitmap = factory.GetImage(SIZE { cx: PX, cy: PX }, SIIGBF_ICONONLY).ok()?;
        let pixels = read_bitmap(bitmap);
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        pixels
    }
}

/// 32 bit DIB'i RGBA olarak okur (kabuk önceden çarpılmış alfa verir; `bgra_to_rgba` düzeltir). En çok 256×256.
unsafe fn read_bitmap(bitmap: HBITMAP) -> Option<(u32, u32, Vec<u8>)> {
    let mut info = BITMAP::default();
    let got = unsafe { GetObjectW(HGDIOBJ(bitmap.0), size_of::<BITMAP>() as i32, Some((&raw mut info).cast())) };
    let (w, h) = (info.bmWidth, info.bmHeight.abs());
    if got == 0 || !(1..=256).contains(&w) || !(1..=256).contains(&h) {
        return None;
    }
    let mut header = BITMAPINFO {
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
    let mut buf = vec![0u8; (w * h * 4) as usize];
    let dc = unsafe { CreateCompatibleDC(None) };
    let lines = unsafe { GetDIBits(dc, bitmap, 0, h as u32, Some(buf.as_mut_ptr().cast()), &mut header, DIB_RGB_COLORS) };
    unsafe {
        let _ = DeleteDC(dc);
    }
    (lines == h).then(|| (w as u32, h as u32, crate::apps::bgra_to_rgba(buf)))
}

/// .lnk'nin hedefi ve AUMID'si (kısayol dosyasının kendi özelliği; Chrome/Office kısayolları taşır).
#[derive(Clone, Default)]
pub struct LinkInfo {
    pub target: Option<String>,
    pub aumid: Option<String>,
}

pub fn link_info(path: &str) -> LinkInfo {
    static CACHE: OnceLock<Mutex<HashMap<String, LinkInfo>>> = OnceLock::new();
    let key = path.to_lowercase();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(hit) = cache.lock().unwrap_or_else(|p| p.into_inner()).get(&key) {
        return hit.clone();
    }
    let info = resolve(path);
    cache.lock().unwrap_or_else(|p| p.into_inner()).insert(key, info.clone());
    info
}

/// .lnk kısayolunun hedef yolu (ör. `C:\...\Code.exe`). Mağaza kısayolu ya da çözülemeyen kısayol için None.
pub fn lnk_target(path: &str) -> Option<String> {
    link_info(path).target
}

/// `lnk_target`, ama saklamadan: son açılan dosyaların yolları burada birikmesin (Başlat menüsü).
pub fn lnk_target_fresh(path: &std::path::Path) -> Option<String> {
    resolve(&path.to_string_lossy()).target
}

/// Kabuk öğesinin Windows'taki görünen adı ("İndirilenler", "Yerel Disk (C:)").
pub fn display_name(path: &str) -> Option<String> {
    let _com = Com::init();
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
        display(&item, SIGDN_NORMALDISPLAY)
    }
}

fn resolve(path: &str) -> LinkInfo {
    let _com = Com::init();
    let mut out = LinkInfo::default();
    unsafe {
        let Ok(link) = CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER) else { return out };
        let Ok(file) = link.cast::<IPersistFile>() else { return out };
        if file.Load(&HSTRING::from(path), STGM_READ).is_err() {
            return out;
        }
        let mut buf = [0u16; 1024];
        // Çözme (Resolve) yapılmaz: taşınmış hedefi aramak için diske/ağa çıkabilirdi.
        if link.GetPath(&mut buf, std::ptr::null_mut(), 0).is_ok() {
            let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            let target = String::from_utf16_lossy(&buf[..len]);
            out.target = (!target.is_empty()).then_some(target);
        }
        if let Ok(store) = link.cast::<IPropertyStore>()
            && let Ok(value) = store.GetValue(&PKEY_AUMID)
        {
            let text = value.to_string();
            out.aumid = (!text.trim().is_empty()).then_some(text);
        }
    }
    out
}

/// Atlama listesinden bir öğe.
#[derive(Clone, Debug)]
pub struct DocItem {
    pub name: String,
    pub path: String,
}

/// Uygulamanın son ve sık kullanılan öğeleri (Windows'un tuttuğu liste; AUMID gerekir). Her biri en çok `max`.
pub fn documents(aumid: &str, max: u32) -> (Vec<DocItem>, Vec<DocItem>) {
    let _com = Com::init();
    let read = |kind| -> Vec<DocItem> {
        unsafe {
            let Ok(lists) = CoCreateInstance::<_, IApplicationDocumentLists>(&ApplicationDocumentLists, None, CLSCTX_INPROC_SERVER) else {
                return Vec::new();
            };
            if lists.SetAppID(&HSTRING::from(aumid)).is_err() {
                return Vec::new();
            }
            let Ok(array) = lists.GetList::<IObjectArray>(kind, max) else { return Vec::new() };
            let count = array.GetCount().unwrap_or(0);
            (0..count)
                .filter_map(|i| {
                    let item: IShellItem = array.GetAt(i).ok()?;
                    Some(DocItem { name: display(&item, SIGDN_NORMALDISPLAY)?, path: display(&item, SIGDN_DESKTOPABSOLUTEPARSING)? })
                })
                .collect()
        }
    };
    let recent = read(ADLT_RECENT);
    let frequent: Vec<DocItem> = read(ADLT_FREQUENT).into_iter().filter(|f| !recent.iter().any(|r| r.path == f.path)).collect();
    (recent, frequent)
}

unsafe fn display(item: &IShellItem, kind: windows::Win32::UI::Shell::SIGDN) -> Option<String> {
    let name: PWSTR = unsafe { item.GetDisplayName(kind) }.ok()?;
    let text = unsafe { name.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(name.0 as *const _)) };
    text.filter(|t| !t.is_empty())
}

/// "Yönetici olarak çalıştır": Windows'un UAC onayı çıkar (Zodyvel yetki yükseltmez, kullanıcı onaylar).
pub fn run_as_admin(file: &str) -> bool {
    let _com = Com::init();
    let result = unsafe { ShellExecuteW(None, w!("runas"), &HSTRING::from(file), None, None, SW_SHOWNORMAL) };
    result.0 as isize > 32
}

/// "Dosya konumunu aç": Gezgin dosyayı seçili olarak açar.
pub fn reveal(file: &str) -> bool {
    let explorer = crate::win::windows_dir().join("explorer.exe");
    use std::os::windows::process::CommandExt;
    // Gezgin kendi ayrıştırıcısını kullanır: yol tırnakla, argüman olduğu gibi verilir.
    std::process::Command::new(explorer).raw_arg(format!("/select,\"{file}\"")).spawn().is_ok()
}

/// Paketli (Mağaza/MSIX) uygulamanın AUMID'si, penceresinin sürecinden. Yeni WhatsApp gibi uygulamalar penceresine
/// AUMID yazmaz; exe'si WindowsApps altında olduğundan simgesi de oradan okunamaz. Paketsiz süreçte None.
pub fn package_aumid(hwnd: u64) -> Option<String> {
    use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HWND};
    use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(HWND(hwnd as *mut _), Some(&mut pid)) };
    if pid == 0 {
        return None;
    }
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buf = [0u16; 256];
    let mut len = buf.len() as u32;
    let result = unsafe { GetApplicationUserModelId(process, &mut len, Some(PWSTR(buf.as_mut_ptr()))) };
    unsafe {
        let _ = CloseHandle(process);
    }
    if result != ERROR_SUCCESS {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let text = String::from_utf16_lossy(&buf[..end]);
    (!text.trim().is_empty()).then_some(text)
}

/// Başlat menüsü kısayollarından exe → AUMID (Chrome gibi uygulamalar kimliğini pencereye değil kısayola yazar).
/// İlk çağrıda bir kez taranır.
pub fn start_menu_aumid(exe: &str) -> Option<String> {
    static MAP: OnceLock<HashMap<String, String>> = OnceLock::new();
    let map = MAP.get_or_init(|| {
        let mut map = HashMap::new();
        let roots = [("APPDATA", r"Microsoft\Windows\Start Menu\Programs"), ("ProgramData", r"Microsoft\Windows\Start Menu\Programs")];
        for (var, sub) in roots {
            let Some(base) = std::env::var_os(var) else { continue };
            let mut stack = vec![std::path::PathBuf::from(base).join(sub)];
            let mut seen = 0;
            while let Some(dir) = stack.pop() {
                let Ok(entries) = std::fs::read_dir(&dir) else { continue };
                for entry in entries.flatten() {
                    seen += 1;
                    if seen > 4000 {
                        break;
                    }
                    let path = entry.path();
                    if path.is_dir() {
                        stack.push(path);
                    } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
                        let info = link_info(&path.to_string_lossy());
                        if let (Some(target), Some(aumid)) = (info.target, info.aumid) {
                            map.entry(target.to_lowercase()).or_insert(aumid);
                        }
                    }
                }
            }
        }
        map
    });
    map.get(&exe.to_lowercase()).cloned()
}

/// Bu iş parçacığında COM (tek iş parçacıklı daire); düşünce bırakılır. Zaten açıksa dokunmaz.
pub fn com() -> Com {
    Com::init()
}
