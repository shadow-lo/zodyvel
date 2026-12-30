//! Faz 14a: Uzaktan Kontrol'ün Windows tarafı. Karar vermez; yalnız yapar: ekran görüntüsü (yalnız bellekte),
//! fare/klavye girdisi (`SendInput`, her olayda Zody damgası), pencere bilgisi ve görev sürerken çalışan
//! düşük seviye fare/klavye kancası. Kanca yalnız `Kanca::baslat` ile açılır, görev bitince kapanır; boşta iş parçacığı yok.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleBitmap, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject,
    GetDC, GetDIBits, HGDIOBJ, ReleaseDC, ROP_CODE, SRCCOPY, SelectObject,
};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    GetCurrentThreadId, OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, MOUSE_EVENT_FLAGS, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE,
    MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, MOUSEINPUT, SendInput, VIRTUAL_KEY, VK_CONTROL, VK_MENU, VK_RETURN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, EnumWindows, GA_ROOT, GWL_EXSTYLE, GetAncestor, GetForegroundWindow, GetMessageW, GetSystemMetrics, GetWindowLongPtrW,
    GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, HHOOK, IsIconic, IsWindowVisible, KBDLLHOOKSTRUCT, KillTimer, MSG, MSLLHOOKSTRUCT, PM_NOREMOVE,
    PeekMessageW, PostThreadMessageW, SM_CXSCREEN, SM_CYSCREEN, SetTimer, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx,
    WH_KEYBOARD_LL, WH_MOUSE_LL, WINDOW_EX_STYLE, WM_APP, WM_KEYDOWN, WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_TIMER, WM_USER,
    WS_EX_TOOLWINDOW, WindowFromPoint,
};
use windows::core::{BOOL, PWSTR};

use super::keys::{self, Dikdortgen, PencereKutusu, Tus};
use super::limits::{Pencere, exe_adi};

/// Zody'nin kendi `SendInput` olaylarının `dwExtraInfo` damgası: kanca yalnız bunu "Zody'nin" sayar
/// (başka bir uygulamanın enjekte ettiği girdi gerçek girdi gibi duraklatır). Her görevde yeniden rastgele (14c L1).
static DAMGA: AtomicUsize = AtomicUsize::new(0);

/// Sıfır olmayan rastgele damga (sıfır: damgasız girdinin varsayılanı).
fn yeni_damga() -> usize {
    (rand::random::<u32>() | 1) as usize
}

fn damga() -> usize {
    DAMGA.load(Ordering::SeqCst)
}

/// Bu damga Uzaktan Kontrol'ün gönderdiği bir girdinin mi (Windows tuşu kancası bunları yok sayar).
pub fn zodynin(damga_bilgisi: usize) -> bool {
    damga_bilgisi != 0 && damga_bilgisi == damga()
}

/// Kancanın Ctrl+Alt+Z ile görevi bitirdiği an (`saat_ms`); 0 = hiç. Aynı basışın genel kısayolu yutulur (14c L5).
static DUR_Z_ANI: AtomicUsize = AtomicUsize::new(0);
const DUR_Z_PENCERE_MS: usize = 1000;

fn saat_ms() -> usize {
    static BASLANGIC: OnceLock<Instant> = OnceLock::new();
    BASLANGIC.get_or_init(Instant::now).elapsed().as_millis() as usize + 1
}

/// Kanca az önce Ctrl+Alt+Z ile "durdur" mu dedi (aynı basış kayıtlı genel kısayola da gider).
pub fn dur_z_yakinda() -> bool {
    let an = DUR_Z_ANI.load(Ordering::SeqCst);
    an != 0 && saat_ms().saturating_sub(an) < DUR_Z_PENCERE_MS
}
const LLMHF_INJECTED: u32 = 0x01;
const LLKHF_INJECTED: u32 = 0x10;

/// Gerçek (Zody'nin olmayan) fare/klavye girdisi geldi; görev katmanı temizleyene kadar `true` kalır.
static GIRDI_BEKLIYOR: AtomicBool = AtomicBool::new(false);
static GIRDI_POSTA: AtomicBool = AtomicBool::new(false);
static ESC_BASILI: AtomicBool = AtomicBool::new(false);
static KANCA_IS_PARCACIGI: AtomicU32 = AtomicU32::new(0);

pub fn girdi_bekliyor() -> bool {
    GIRDI_BEKLIYOR.load(Ordering::SeqCst)
}

pub fn girdi_temizle() {
    GIRDI_BEKLIYOR.store(false, Ordering::SeqCst);
}

// ---------------------------------------------------------------- pencere bilgisi

fn surec_bilgisi(pid: u32) -> (String, bool) {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return (String::new(), true) };
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let exe = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len)
            .ok()
            .map(|_| exe_adi(&String::from_utf16_lossy(&buf[..len as usize])))
            .unwrap_or_default();
        let mut jeton = HANDLE::default();
        // Jetona erişilemezse (daha yetkili süreç) güvenli taraf: yükseltilmiş say.
        let yuk = if OpenProcessToken(h, TOKEN_QUERY, &mut jeton).is_ok() {
            let mut e = TOKEN_ELEVATION::default();
            let mut donen = 0u32;
            let ok = GetTokenInformation(jeton, TokenElevation, Some((&mut e as *mut TOKEN_ELEVATION).cast::<c_void>()), size_of::<TOKEN_ELEVATION>() as u32, &mut donen).is_ok();
            let _ = CloseHandle(jeton);
            !ok || e.TokenIsElevated != 0
        } else {
            true
        };
        let _ = CloseHandle(h);
        (exe, yuk)
    }
}

fn pencere_bilgisi(hwnd: HWND) -> Pencere {
    let mut buf = [0u16; 256];
    let n = unsafe { GetWindowTextW(hwnd, &mut buf) };
    let baslik = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    let (exe, yukseltilmis) = surec_bilgisi(pid);
    Pencere { exe, baslik, yukseltilmis }
}

/// Ön plandaki pencere (üst düzey). Masaüstü/yok ise `None`.
pub fn on_plan() -> Option<Pencere> {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_invalid() {
        return None;
    }
    let kok = unsafe { GetAncestor(hwnd, GA_ROOT) };
    Some(pencere_bilgisi(if kok.is_invalid() { hwnd } else { kok }))
}

/// Ekran noktasındaki pencerenin üst düzey sahibi (tıklamanın gerçekten gideceği yer).
pub fn noktada(x: i32, y: i32) -> Option<Pencere> {
    let hwnd = unsafe { WindowFromPoint(POINT { x, y }) };
    if hwnd.is_invalid() {
        return None;
    }
    let kok = unsafe { GetAncestor(hwnd, GA_ROOT) };
    Some(pencere_bilgisi(if kok.is_invalid() { hwnd } else { kok }))
}

unsafe extern "system" fn liste_cb(hwnd: HWND, lp: LPARAM) -> BOOL {
    let liste = unsafe { &mut *(lp.0 as *mut Vec<HWND>) };
    unsafe {
        let gorunur = IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool();
        let arac = WINDOW_EX_STYLE(GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32).0 & WS_EX_TOOLWINDOW.0 != 0;
        let mut gizli = 0u32;
        let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&mut gizli as *mut u32).cast::<c_void>(), size_of::<u32>() as u32);
        if gorunur && !arac && gizli == 0 && liste.len() < 60 {
            liste.push(hwnd);
        }
    }
    BOOL(1)
}

/// Ekranda görünen (simge durumunda/gizli olmayan), başlıklı üst düzey pencereler.
pub fn gorunen_pencereler() -> Vec<Pencere> {
    let mut pencereler: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(liste_cb), LPARAM((&mut pencereler as *mut Vec<HWND>) as isize));
    }
    pencereler.into_iter().map(pencere_bilgisi).filter(|p| !p.baslik.trim().is_empty()).collect()
}

unsafe extern "system" fn kutu_cb(hwnd: HWND, lp: LPARAM) -> BOOL {
    let liste = unsafe { &mut *(lp.0 as *mut Vec<HWND>) };
    unsafe {
        let gorunur = IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool();
        let mut gizli = 0u32;
        let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&mut gizli as *mut u32).cast::<c_void>(), size_of::<u32>() as u32);
        if gorunur && gizli == 0 && liste.len() < 300 {
            liste.push(hwnd);
        }
    }
    BOOL(1)
}

/// Karartma için görünür tüm üst düzey pencereler, üstten alta (EnumWindows sırası). Başlık/araç penceresi süzgeci yok.
pub fn pencere_kutulari() -> Vec<PencereKutusu> {
    let mut pencereler: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(kutu_cb), LPARAM((&mut pencereler as *mut Vec<HWND>) as isize));
    }
    pencereler
        .into_iter()
        .filter_map(|h| {
            let mut r = RECT::default();
            unsafe { GetWindowRect(h, &mut r).ok()? };
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
            Some(PencereKutusu { exe: surec_bilgisi(pid).0, kutu: Dikdortgen { sol: r.left, ust: r.top, sag: r.right, alt: r.bottom } })
        })
        .collect()
}

// ---------------------------------------------------------------- ekran görüntüsü

/// Ana ekran boyutu (piksel).
pub fn ekran_boyutu() -> (i32, i32) {
    unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) }
}

/// Ana ekranın RGB görüntüsü, `en_cok` genişliğe küçültülmüş. Yalnız bellekte; diske yazılmaz.
/// `izinli` dışındaki uygulamaların pencereleri karartılır (Zodyvel hariç); bkz. `keys::boyama_plani`.
pub fn ekran_goruntusu(en_cok: i32, izinli: &[String]) -> Result<(Vec<u8>, i32, i32), String> {
    let (w, h) = ekran_boyutu();
    if w <= 0 || h <= 0 {
        return Err("Ekran boyutu okunamadı.".into());
    }
    let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
    unsafe {
        let ekran = GetDC(None);
        if ekran.is_invalid() {
            return Err("Ekran alınamadı.".into());
        }
        let bellek = CreateCompatibleDC(Some(ekran));
        let bmp = CreateCompatibleBitmap(ekran, w, h);
        let eski = SelectObject(bellek, HGDIOBJ(bmp.0));
        let kopya = BitBlt(bellek, 0, 0, w, h, Some(ekran), 0, 0, ROP_CODE(SRCCOPY.0 | CAPTUREBLT.0));
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // yukarıdan aşağı
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let satir = GetDIBits(bellek, bmp, 0, h as u32, Some(bgra.as_mut_ptr().cast::<c_void>()), &mut bi, DIB_RGB_COLORS);
        SelectObject(bellek, eski);
        let _ = DeleteObject(HGDIOBJ(bmp.0));
        let _ = DeleteDC(bellek);
        ReleaseDC(None, ekran);
        if kopya.is_err() || satir == 0 {
            return Err("Ekran görüntüsü alınamadı.".into());
        }
    }
    keys::boya_uygula(&mut bgra, w, h, &keys::boyama_plani(&pencere_kutulari(), izinli, w, h));
    let (kw, kh) = keys::kucult_boyut(w, h, en_cok);
    Ok((kucult_rgb(&bgra, w as usize, h as usize, kw as usize, kh as usize), kw, kh))
}

/// Kutu süzgeciyle küçültür; BGRA → RGB.
fn kucult_rgb(bgra: &[u8], w: usize, h: usize, kw: usize, kh: usize) -> Vec<u8> {
    let mut rgb = Vec::with_capacity(kw * kh * 3);
    for ky in 0..kh {
        let (y0, y1) = (ky * h / kh, ((ky + 1) * h / kh).max(ky * h / kh + 1).min(h));
        for kx in 0..kw {
            let (x0, x1) = (kx * w / kw, ((kx + 1) * w / kw).max(kx * w / kw + 1).min(w));
            let (mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32);
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = (y * w + x) * 4;
                    b += u32::from(bgra[i]);
                    g += u32::from(bgra[i + 1]);
                    r += u32::from(bgra[i + 2]);
                    n += 1;
                }
            }
            rgb.extend_from_slice(&[(r / n) as u8, (g / n) as u8, (b / n) as u8]);
        }
    }
    rgb
}

pub fn png_kodla(rgb: &[u8], w: i32, h: i32) -> Result<Vec<u8>, String> {
    let mut cikis = Vec::new();
    let mut e = png::Encoder::new(&mut cikis, w as u32, h as u32);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    e.set_compression(png::Compression::Fast);
    let mut yaz = e.write_header().map_err(|_| "PNG yazılamadı.".to_owned())?;
    yaz.write_image_data(rgb).map_err(|_| "PNG yazılamadı.".to_owned())?;
    drop(yaz);
    Ok(cikis)
}

// ---------------------------------------------------------------- girdi gönderme

fn gonder(girdiler: &[INPUT]) -> Result<(), String> {
    if girdi_bekliyor() {
        return Err("Kullanıcı girdisi algılandı; eylem yarıda kesildi.".into());
    }
    let n = unsafe { SendInput(girdiler, size_of::<INPUT>() as i32) };
    if n as usize == girdiler.len() { Ok(()) } else { Err("Girdi gönderilemedi (başka bir uygulama engelliyor olabilir).".into()) }
}

fn fare(dx: i32, dy: i32, veri: i32, bayrak: MOUSE_EVENT_FLAGS) -> INPUT {
    INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy, mouseData: veri as u32, dwFlags: bayrak, time: 0, dwExtraInfo: damga() } } }
}

fn tus_girdisi(vk: u16, scan: u16, bayrak: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: scan, dwFlags: bayrak, time: 0, dwExtraInfo: damga() } } }
}

fn imlec_tasi(x: i32, y: i32) -> Result<(), String> {
    let (w, h) = ekran_boyutu();
    let (ax, ay) = keys::mutlak(x, y, w, h);
    gonder(&[fare(ax, ay, 0, MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE)])
}

/// Girdiden hemen önce yapılan son denetim (14c L3): onayla `SendInput` arasında pencere ya da odak değiştiyse hata.
pub type Denetim<'a> = &'a dyn Fn() -> Result<(), String>;

/// Ekran pikselinde tıklama. `sag`: sağ düğme; `cift`: çift tıklama.
pub fn tikla(x: i32, y: i32, sag: bool, cift: bool, denetle: Denetim) -> Result<(), String> {
    imlec_tasi(x, y)?;
    std::thread::sleep(Duration::from_millis(40));
    let (asagi, yukari) = if sag { (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP) } else { (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP) };
    for _ in 0..if cift { 2 } else { 1 } {
        denetle()?;
        gonder(&[fare(0, 0, 0, asagi)])?;
        std::thread::sleep(Duration::from_millis(30));
        gonder(&[fare(0, 0, 0, yukari)])?;
        std::thread::sleep(Duration::from_millis(60));
    }
    Ok(())
}

/// Fare tekerleği: `dikey`/`yatay` çentik (artı = yukarı/sağa). İmleç önce noktaya gider.
pub fn kaydir(x: i32, y: i32, dikey: i32, yatay: i32, denetle: Denetim) -> Result<(), String> {
    imlec_tasi(x, y)?;
    std::thread::sleep(Duration::from_millis(40));
    denetle()?;
    if dikey != 0 {
        gonder(&[fare(0, 0, dikey * 120, MOUSEEVENTF_WHEEL)])?;
    }
    if yatay != 0 {
        gonder(&[fare(0, 0, yatay * 120, MOUSEEVENTF_HWHEEL)])?;
    }
    Ok(())
}

/// Tuş birleşimi: sırayla bas, ters sırayla bırak.
pub fn tus(tuslar: &[Tus], denetle: Denetim) -> Result<(), String> {
    let bayrak = |t: &Tus, yukari: bool| {
        let mut b = if yukari { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
        if t.uzanti {
            b |= KEYEVENTF_EXTENDEDKEY;
        }
        b
    };
    let girdiler: Vec<INPUT> =
        tuslar.iter().map(|t| tus_girdisi(t.vk, 0, bayrak(t, false))).chain(tuslar.iter().rev().map(|t| tus_girdisi(t.vk, 0, bayrak(t, true)))).collect();
    denetle()?;
    gonder(&girdiler)
}

/// Metin yazar (Unicode olayları; klavye düzenine bağlı değil). Satır sonu Enter olur.
/// `denetle` başta, her 20 karakterde ve odağı değiştirebilen satır sonu/sekmeden sonra çağrılır.
pub fn yaz(metin: &str, denetle: Denetim) -> Result<(), String> {
    let mut odak_degisti = false;
    for (i, c) in metin.chars().enumerate() {
        if i % 20 == 0 && girdi_bekliyor() {
            return Err("Kullanıcı girdisi algılandı; yazma yarıda kesildi.".into());
        }
        if odak_degisti {
            std::thread::sleep(Duration::from_millis(80));
        }
        if odak_degisti || i % 20 == 0 {
            denetle()?;
        }
        odak_degisti = matches!(c, '\n' | '\t');
        if c == '\n' {
            gonder(&[tus_girdisi(VK_RETURN.0, 0, KEYBD_EVENT_FLAGS(0)), tus_girdisi(VK_RETURN.0, 0, KEYEVENTF_KEYUP)])?;
            continue;
        }
        let mut u = [0u16; 2];
        for birim in c.encode_utf16(&mut u).iter().copied() {
            gonder(&[tus_girdisi(0, birim, KEYEVENTF_UNICODE), tus_girdisi(0, birim, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP)])?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- kanca

/// Kanca iş parçacığının bildirdikleri. İşleyici kanca geri çağrısının *dışında* (ileti döngüsünde) çalışır.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Olay {
    /// Zody'nin olmayan fare/klavye girdisi.
    GercekGirdi,
    /// Ctrl+Alt+Z ya da Esc 1 sn basılı (görevi bitir).
    DurIstegi(&'static str),
    /// `Kanca::zamanlayici` ile kurulan tek atımlık zamanlayıcı doldu.
    Zaman(usize),
}

pub const ZAMAN_SURE: usize = 0;
pub const ZAMAN_DURAKLAMA: usize = 1;
const ZAMAN_ESC: usize = 2;
const ZAMAN_SAYISI: usize = 3;
const ESC_SURESI_MS: u32 = 1000;

const MSG_ZAMAN_KUR: u32 = WM_APP + 1;
const MSG_ZAMAN_IPTAL: u32 = WM_APP + 2;
const MSG_GIRDI: u32 = WM_APP + 3;
const MSG_DUR_Z: u32 = WM_APP + 4;

fn kendine_gonder(ileti: u32, w: usize, l: isize) {
    let t = KANCA_IS_PARCACIGI.load(Ordering::SeqCst);
    if t != 0 {
        unsafe {
            let _ = PostThreadMessageW(t, ileti, WPARAM(w), LPARAM(l));
        }
    }
}

fn gercek_girdi_isaretle() {
    GIRDI_BEKLIYOR.store(true, Ordering::SeqCst);
    if !GIRDI_POSTA.swap(true, Ordering::SeqCst) {
        kendine_gonder(MSG_GIRDI, 0, 0);
    }
}

unsafe extern "system" fn fare_proc(kod: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if kod >= 0 {
        let bilgi = unsafe { &*(l.0 as *const MSLLHOOKSTRUCT) };
        let zodynin = bilgi.flags & LLMHF_INJECTED != 0 && bilgi.dwExtraInfo == damga();
        if !zodynin {
            gercek_girdi_isaretle();
        }
    }
    unsafe { CallNextHookEx(None, kod, w, l) }
}

unsafe extern "system" fn tus_proc(kod: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if kod >= 0 {
        let bilgi = unsafe { &*(l.0 as *const KBDLLHOOKSTRUCT) };
        let zodynin = bilgi.flags.0 & LLKHF_INJECTED != 0 && bilgi.dwExtraInfo == damga();
        if !zodynin {
            gercek_girdi_isaretle();
            let asagi = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
            let yukari = matches!(w.0 as u32, WM_KEYUP | WM_SYSKEYUP);
            if bilgi.vkCode == 0x1B {
                if asagi && !ESC_BASILI.swap(true, Ordering::SeqCst) {
                    kendine_gonder(MSG_ZAMAN_KUR, ZAMAN_ESC, ESC_SURESI_MS as isize);
                } else if yukari {
                    ESC_BASILI.store(false, Ordering::SeqCst);
                    kendine_gonder(MSG_ZAMAN_IPTAL, ZAMAN_ESC, 0);
                }
            } else if asagi && bilgi.vkCode == u32::from(b'Z') {
                let basili = |vk: u16| (unsafe { GetAsyncKeyState(i32::from(vk)) } as u16 & 0x8000) != 0;
                if basili(VK_CONTROL.0) && basili(VK_MENU.0) {
                    // Kanca, genel kısayol iletisinden önce çalışır: işaret burada konur.
                    DUR_Z_ANI.store(saat_ms(), Ordering::SeqCst);
                    kendine_gonder(MSG_DUR_Z, 0, 0);
                }
            }
        }
    }
    unsafe { CallNextHookEx(None, kod, w, l) }
}

/// Çalışan kanca iş parçacığı. `durdur` (ya da düşürme) kancaları kaldırır ve iş parçacığını kapatır.
pub struct Kanca {
    is_parcacigi: u32,
    tutamac: Option<JoinHandle<()>>,
}

impl Kanca {
    pub fn baslat(isleyici: Arc<dyn Fn(Olay) + Send + Sync>) -> Result<Self, String> {
        girdi_temizle();
        DAMGA.store(yeni_damga(), Ordering::SeqCst);
        GIRDI_POSTA.store(false, Ordering::SeqCst);
        ESC_BASILI.store(false, Ordering::SeqCst);
        let (tx, rx) = mpsc::channel::<Result<u32, String>>();
        let tutamac = std::thread::Builder::new()
            .name("zody-uzaktan-kanca".into())
            .spawn(move || dongu(&tx, &isleyici))
            .map_err(|_| crate::lang::tr("Girdi kancası başlatılamadı.").to_owned())?;
        match rx.recv_timeout(Duration::from_secs(3)) {
            Ok(Ok(id)) => Ok(Self { is_parcacigi: id, tutamac: Some(tutamac) }),
            Ok(Err(e)) => Err(e),
            Err(_) => Err(crate::lang::tr("Girdi kancası zamanında başlamadı.").into()),
        }
    }

    /// Tek atımlık zamanlayıcı (kanca iş parçacığında kurulur; boşta tur atmaz).
    pub fn zamanlayici(&self, id: usize, ms: u32) {
        unsafe {
            let _ = PostThreadMessageW(self.is_parcacigi, MSG_ZAMAN_KUR, WPARAM(id), LPARAM(ms as isize));
        }
    }

    pub fn zamanlayici_iptal(&self, id: usize) {
        unsafe {
            let _ = PostThreadMessageW(self.is_parcacigi, MSG_ZAMAN_IPTAL, WPARAM(id), LPARAM(0));
        }
    }

    /// Kancaları kaldırır. Kanca iş parçacığının kendisinden çağrılırsa beklemez (kendini bekleyemez).
    pub fn durdur(&mut self) {
        unsafe {
            let _ = PostThreadMessageW(self.is_parcacigi, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        if let Some(t) = self.tutamac.take()
            && t.thread().id() != std::thread::current().id()
        {
            let _ = t.join();
        }
    }
}

impl Drop for Kanca {
    fn drop(&mut self) {
        self.durdur();
    }
}

fn dongu(hazir: &mpsc::Sender<Result<u32, String>>, isleyici: &Arc<dyn Fn(Olay) + Send + Sync>) {
    unsafe {
        let mut msg = MSG::default();
        // İleti kuyruğunu oluştur (PostThreadMessage'ın hedefi olabilsin).
        let _ = PeekMessageW(&mut msg, None, WM_USER, WM_USER, PM_NOREMOVE);
        let Ok(modul) = GetModuleHandleW(None) else {
            let _ = hazir.send(Err(crate::lang::tr("Modül tutamacı alınamadı.").into()));
            return;
        };
        let hinst = HINSTANCE(modul.0);
        let fare_kanca: Result<HHOOK, _> = SetWindowsHookExW(WH_MOUSE_LL, Some(fare_proc), Some(hinst), 0);
        let tus_kanca: Result<HHOOK, _> = SetWindowsHookExW(WH_KEYBOARD_LL, Some(tus_proc), Some(hinst), 0);
        let (fk, tk) = match (fare_kanca, tus_kanca) {
            (Ok(f), Ok(t)) => (f, t),
            (f, t) => {
                if let Ok(h) = f {
                    let _ = UnhookWindowsHookEx(h);
                }
                if let Ok(h) = t {
                    let _ = UnhookWindowsHookEx(h);
                }
                let _ = hazir.send(Err(crate::lang::tr("Girdi kancası kurulamadı.").into()));
                return;
            }
        };
        let kimlik = GetCurrentThreadId();
        KANCA_IS_PARCACIGI.store(kimlik, Ordering::SeqCst);
        let _ = hazir.send(Ok(kimlik));

        // Mantıksal zamanlayıcı → sistemin verdiği kimlik (SetTimer(NULL, …) kimliği kendisi seçer).
        let mut sistem_kimlik = [0usize; ZAMAN_SAYISI];
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            match msg.message {
                MSG_ZAMAN_KUR if msg.wParam.0 < ZAMAN_SAYISI => {
                    let m = msg.wParam.0;
                    if sistem_kimlik[m] != 0 {
                        let _ = KillTimer(None, sistem_kimlik[m]);
                    }
                    sistem_kimlik[m] = SetTimer(None, 0, msg.lParam.0 as u32, None);
                }
                MSG_ZAMAN_IPTAL if msg.wParam.0 < ZAMAN_SAYISI => {
                    let m = msg.wParam.0;
                    if sistem_kimlik[m] != 0 {
                        let _ = KillTimer(None, sistem_kimlik[m]);
                        sistem_kimlik[m] = 0;
                    }
                }
                WM_TIMER => {
                    if let Some(m) = sistem_kimlik.iter().position(|&k| k != 0 && k == msg.wParam.0) {
                        let _ = KillTimer(None, sistem_kimlik[m]);
                        sistem_kimlik[m] = 0;
                        if m == ZAMAN_ESC {
                            if ESC_BASILI.load(Ordering::SeqCst) {
                                isleyici(Olay::DurIstegi("Esc"));
                            }
                        } else {
                            isleyici(Olay::Zaman(m));
                        }
                    }
                }
                MSG_GIRDI => {
                    GIRDI_POSTA.store(false, Ordering::SeqCst);
                    isleyici(Olay::GercekGirdi);
                }
                MSG_DUR_Z => isleyici(Olay::DurIstegi("Ctrl+Alt+Z")),
                _ => {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
        for k in sistem_kimlik.into_iter().filter(|&k| k != 0) {
            let _ = KillTimer(None, k);
        }
        let _ = UnhookWindowsHookEx(fk);
        let _ = UnhookWindowsHookEx(tk);
        KANCA_IS_PARCACIGI.store(0, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn damga_sifir_degil_ve_degisir() {
        let d: Vec<usize> = (0..8).map(|_| super::yeni_damga()).collect();
        assert!(d.iter().all(|&x| x != 0));
        assert!(d.windows(2).any(|w| w[0] != w[1]));
    }
}

#[cfg(test)]
mod tanilama {
    #[test]
    #[ignore = "canlı ekranı okur; elle: cargo test tanilama -- --ignored --nocapture"]
    fn pencereleri_yaz() {
        for p in super::gorunen_pencereler() {
            println!("exe={:?} yuk={} baslik={:?} engel={:?}", p.exe, p.yukseltilmis, p.baslik, super::super::limits::engel(&p));
        }
    }
}
