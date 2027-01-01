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
    static CACHE: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    let key = parsing_name.to_lowercase();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(hit) = cache.lock().unwrap_or_else(|p| p.into_inner()).get(&key) {
        return Some(hit.clone());
    }
    // Bulunamayan simge saklanmaz: Mağaza uygulaması güncellenirken bir an yoktur, sonra yeniden sorulunca gelir.
    let url = item_icon_fresh(parsing_name)?;
    cache.lock().unwrap_or_else(|p| p.into_inner()).insert(key, url.clone());
    Some(url)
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

type Image = (u32, u32, Vec<u8>);

/// Windows bazı uygulamalar için simge yerine saydam bir kare verir (Minecraft Launcher'ın Mağaza sürümü: kendi görev
/// çubuğunda da boş görünür). Böyle bir kare "simge yok" sayılır; sırayla öbür boyutlar, paketin kendi logosu ve
/// uygulamanın dosyası denenir.
fn item_rgba(parsing_name: &str) -> Option<Image> {
    let _com = Com::init();
    let drawn = |image: &Image| !blank(&image.2);
    let factory = unsafe { SHCreateItemFromParsingName::<_, _, IShellItemImageFactory>(&HSTRING::from(parsing_name), None) }.ok();
    factory
        .and_then(|f| [PX, 256, 48].into_iter().find_map(|px| shell_image(&f, px).filter(drawn)))
        .or_else(|| package_logo(crate::apps::store_aumid(parsing_name)?).filter(drawn))
        .or_else(|| {
            let exe = link_target(parsing_name)?;
            crate::apps::own_icon_rgba(&exe, PX).map(|rgba| (PX as u32, PX as u32, rgba)).filter(drawn)
        })
}

/// Bayraksız boyut "sığacak şekilde küçült" demek: en çok `px`×`px`.
fn shell_image(factory: &IShellItemImageFactory, px: i32) -> Option<Image> {
    unsafe {
        let bitmap = factory.GetImage(SIZE { cx: px, cy: px }, SIIGBF_ICONONLY).ok()?;
        let pixels = read_bitmap(bitmap);
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        pixels
    }
}

/// Görünen pikseli yok denecek kadar az (200'de 1'in altı) olan resim boştur.
pub fn blank(rgba: &[u8]) -> bool {
    let seen = rgba.as_chunks::<4>().0.iter().filter(|p| p[3] > 16).count();
    seen == 0 || seen * 200 < rgba.len() / 4
}

/// Mağaza paketinin kendi logosu (paket bildirimindeki resim; ağa çıkılmaz).
fn package_logo(aumid: &str) -> Option<Image> {
    use windows::ApplicationModel::AppInfo;
    use windows::Foundation::Size;
    use windows::Storage::Streams::DataReader;
    /// Bozuk pakette belleği doldurmasın.
    const MAX_BYTES: u64 = 4 * 1024 * 1024;
    let info = AppInfo::GetFromAppUserModelId(&HSTRING::from(aumid)).ok()?.DisplayInfo().ok()?;
    [PX as f32, 44.0].into_iter().find_map(|px| {
        let stream = info.GetLogo(Size { Width: px, Height: px }).ok()?.OpenReadAsync().ok()?.join().ok()?;
        let size = stream.Size().ok().filter(|s| (1..=MAX_BYTES).contains(s))? as u32;
        let reader = DataReader::CreateDataReader(&stream).ok()?;
        let read = reader.LoadAsync(size).ok()?.join().ok()?;
        let mut bytes = vec![0u8; read as usize];
        reader.ReadBytes(&mut bytes).ok()?;
        decode_png(&bytes).filter(|image| !blank(&image.2))
    })
}

fn decode_png(bytes: &[u8]) -> Option<Image> {
    const MAX_SIDE: u32 = 1024;
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().ok()?;
    if reader.info().width > MAX_SIDE || reader.info().height > MAX_SIDE {
        return None;
    }
    let mut buf = vec![0; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut buf).ok()?;
    buf.truncate(frame.buffer_size());
    let rgba = match frame.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::GrayscaleAlpha => buf.as_chunks::<2>().0.iter().flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        _ => return None,
    };
    Some((frame.width, frame.height, rgba))
}

/// Başlat menüsü öğesinin açtığı, bu bilgisayardaki .exe (System.Link.TargetParsingPath).
fn link_target(parsing_name: &str) -> Option<String> {
    use windows::Win32::UI::Shell::IShellItem2;
    const TARGET: PROPERTYKEY = PROPERTYKEY { fmtid: windows::core::GUID::from_u128(0xB9B4B3FC_2B51_4A42_B5D8_324146AFCF25), pid: 2 };
    let path = unsafe {
        let item: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(parsing_name), None).ok()?;
        let raw = item.GetString(&TARGET).ok()?;
        let path = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0 as *const _));
        path?
    };
    (path.to_ascii_lowercase().ends_with(".exe") && !path.starts_with(r"\\") && crate::apps::is_program(&path)).then_some(path)
}

/// Pencerenin kendi simgesi (başlık çubuğundaki), data:image/png. Saklanmaz. Donmuş pencere bekletmez.
pub fn window_icon_url(hwnd: u64) -> Option<String> {
    use base64::Engine;
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        GCLP_HICON, GetClassLongPtrW, HICON, ICON_BIG, ICON_SMALL2, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_GETICON,
    };
    let hwnd = HWND(hwnd as *mut _);
    let ask = |kind: u32| {
        let mut out = 0usize;
        unsafe { SendMessageTimeoutW(hwnd, WM_GETICON, WPARAM(kind as usize), LPARAM(0), SMTO_ABORTIFHUNG, 200, Some(&mut out)) };
        out
    };
    // Simge pencerenin malıdır, burada yok edilmez.
    let draw = |raw: usize| (raw != 0).then(|| unsafe { crate::apps::icon_rgba(HICON(raw as *mut _), PX) }).flatten().filter(|p| !blank(p));
    let rgba = draw(ask(ICON_BIG)).or_else(|| draw(unsafe { GetClassLongPtrW(hwnd, GCLP_HICON) })).or_else(|| draw(ask(ICON_SMALL2)))?;
    let png = crate::apps::png_rgba(PX as u32, PX as u32, &rgba);
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)))
}

/// Başka programları çalıştıran süreç: dosyasının simgesi uygulamanınki değildir (Minecraft oyunu `javaw.exe`'dir).
pub fn runs_others(exe: &str) -> bool {
    let file = exe.rsplit(['\\', '/']).next().unwrap_or_default();
    ["javaw.exe", "java.exe", "pythonw.exe", "python.exe"].iter().any(|h| file.eq_ignore_ascii_case(h))
}

/// Kurulu paketin içindeki program mı? Xbox oyunları `WindowsApps` yerine seçilen klasöre kurulur
/// (`C:\XboxGames\<ad>\Content`); paketin bildirimi exe'nin yanında ya da birkaç klasör yukarıdadır.
pub fn in_package(exe: &str, exists: impl Fn(&std::path::Path) -> bool) -> bool {
    exe.to_lowercase().contains(r"\windowsapps\")
        || std::path::Path::new(exe).ancestors().skip(1).take(4).any(|dir| exists(&dir.join("AppxManifest.xml")) || exists(&dir.join("MicrosoftGame.config")))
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

/// Başlat menüsündeki kısayollar (kullanıcının ve ortak klasörün).
pub fn start_menu_links() -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for var in ["APPDATA", "ProgramData"] {
        let Some(base) = std::env::var_os(var) else { continue };
        let mut stack = vec![std::path::PathBuf::from(base).join(r"Microsoft\Windows\Start Menu\Programs")];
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
                    out.push(path);
                }
            }
        }
    }
    out
}

/// Başlat menüsü kısayollarından exe → AUMID (Chrome gibi uygulamalar kimliğini pencereye değil kısayola yazar).
/// İlk çağrıda bir kez taranır.
pub fn start_menu_aumid(exe: &str) -> Option<String> {
    static MAP: OnceLock<HashMap<String, String>> = OnceLock::new();
    let map = MAP.get_or_init(|| {
        let mut map = HashMap::new();
        for path in start_menu_links() {
            let info = link_info(&path.to_string_lossy());
            if let (Some(target), Some(aumid)) = (info.target, info.aumid) {
                map.entry(target.to_lowercase()).or_insert(aumid);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn square(side: usize, seen: usize) -> Vec<u8> {
        (0..side * side).flat_map(|i| [9, 9, 9, if i < seen { 255 } else { 0 }]).collect()
    }

    #[test]
    fn transparent_picture_is_no_icon() {
        assert!(blank(&square(96, 0)));
        assert!(blank(&square(96, 5)), "birkaç nokta da boş sayılır");
        assert!(!blank(&square(96, 96)), "ince çizgi simgedir");
        assert!(blank(&[]));
    }

    #[test]
    fn package_logo_formats() {
        let encode = |color, data: &[u8]| {
            let mut out = Vec::new();
            let mut enc = png::Encoder::new(&mut out, 1, 1);
            enc.set_color(color);
            enc.write_header().unwrap().write_image_data(data).unwrap();
            out
        };
        assert_eq!(decode_png(&encode(png::ColorType::Rgb, &[1, 2, 3])), Some((1, 1, vec![1, 2, 3, 255])));
        assert_eq!(decode_png(&encode(png::ColorType::Rgba, &[1, 2, 3, 4])), Some((1, 1, vec![1, 2, 3, 4])));
        assert_eq!(decode_png(&encode(png::ColorType::Grayscale, &[7])), Some((1, 1, vec![7, 7, 7, 255])));
        assert_eq!(decode_png(b"bozuk"), None);
    }

    #[test]
    fn xbox_folder_is_a_package() {
        let config = std::path::Path::new(r"D:\Oyunlar\Minecraft Launcher\Content\MicrosoftGame.config");
        assert!(in_package(r"D:\Oyunlar\Minecraft Launcher\Content\Minecraft.exe", |p| p == config));
        assert!(in_package(r"C:\Program Files\WindowsApps\X_1\x.exe", |_| false));
        assert!(!in_package(r"C:\Program Files (x86)\Minecraft Launcher\MinecraftLauncher.exe", |_| false));
        assert!(!in_package("", |_| false));
    }

    #[test]
    fn game_runs_inside_java() {
        assert!(runs_others(r"C:\L\runtime\bin\JAVAW.exe"));
        assert!(!runs_others(r"C:\XboxGames\Minecraft Launcher\Content\Minecraft.exe"));
    }

    #[test]
    #[ignore = "canlı: bu bilgisayardaki uygulamaların simgelerini okur, hiçbir şey açmaz"]
    fn live_fallbacks() {
        let apps = crate::start::apps::read();
        let (mut store, mut logos, mut desktop, mut own) = (0, 0, 0, 0);
        let mut empty = Vec::new();
        let _com = com();
        for app in &apps {
            let name = format!(r"shell:AppsFolder\{}", app.id);
            if item_rgba(&name).is_none() {
                empty.push(app.name.clone());
            }
            if app.id.contains('!') {
                store += 1;
                match package_logo(&app.id) {
                    Some(_) => logos += 1,
                    None => println!("logosuz: {}", app.id),
                }
            } else if let Some(exe) = link_target(&name) {
                desktop += 1;
                own += usize::from(crate::apps::own_icon_rgba(&exe, PX).is_some_and(|p| !blank(&p)));
            }
        }
        println!("{} uygulama; Mağaza {logos}/{store} logo, masaüstü {own}/{desktop} dosya simgesi; boş: {empty:?}", apps.len());
        for hwnd in crate::dock::winwatch::windows_with_exe().into_iter().filter(|(_, e)| !e.to_lowercase().contains(r"\windows\")) {
            if let Some(url) = window_icon_url(hwnd.0) {
                println!("pencere simgesi: {} ({} bayt)", hwnd.1.rsplit('\\').next().unwrap_or_default(), url.len());
            }
        }
        assert!(empty.is_empty());
        assert!(logos * 10 >= store * 9);
    }
}
