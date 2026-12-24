//! Dock'un saklanması (D3): saf karar mantığı, Win32 çağrısı yok, testli. Uygulayan taraf `tuck.rs`.
//!
//! - Öndeki uygulama tam ekransa (video, F11, sunum) dock **kenara çekilir**: fare alt kenara gidince çıkar.
//!   Oyunda **kaybolur** ve hiç çıkmaz (`Cover::Game`).
//! - Ayara göre büyütülmüş pencere varken (ya da her zaman) dock **kenara çekilir**: alt kenarda ince bir şerit
//!   kalır, fare oraya dayanınca dock çıkar, fare ayrılınca geri çekilir.
//! - Başlat ya da Windows araması açıkken dock her durumda **dışarıdadır** (Windows'un kendi çubuğu gibi).
//! - Sigorta: öndeki pencere masaüstüyse dock her zaman dışarıdadır; "dock gizli kaldı" durumu oluşmaz.
//!
//! - Karar pencere durulunca verilir (`Settle`): açılıp kapanan, büyürken ara boyda görünen pencereler dock'u titretmez.
//!
//! Yer ayırma: dock yalnız ekran boşken (`Cover::Clear`) ve dışarıdayken yer tutar. Pencerenin üstüne çağrılan dock
//! yer tutmaz; böylece büyütülmüş pencereler dock çıkıp girdikçe boyut değiştirmez.

use serde::{Deserialize, Serialize};

use crate::win::Rect;

/// Ayarlar › Dock › Otomatik sakla.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AutoHide {
    /// Hiç kenara çekilmez, Windows çubuğu gibi hep görünür (varsayılan; tam ekranda yine kaybolur).
    #[default]
    Off,
    /// Ekranda büyütülmüş bir pencere varken.
    Maximized,
    /// Her zaman; fare alt kenara gelince çıkar.
    Always,
}

/// Dock'un ekranını ne kaplıyor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cover {
    #[default]
    Clear,
    /// Yer isteyen pencere (büyütülmüş) ya da "her zaman sakla".
    Window,
    /// Tam ekran video, F11, sunum: dock alt kenardan çağrılabilir.
    Fullscreen,
    /// Tam ekran oyun: dock hiç çıkmaz.
    Game,
}

impl Cover {
    /// Fare alt kenara dayanınca dock çıkar mı.
    fn callable(self) -> bool {
        matches!(self, Cover::Window | Cover::Fullscreen)
    }
}

/// Dock nerede.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Shape {
    #[default]
    Out,
    /// Alt kenarda ince şerit; fareyi bekler.
    Tucked,
    /// Ekranda yok.
    Gone,
}

/// Öndeki pencere hakkında bilinenler (fiziksel piksel).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Front {
    pub rect: Rect,
    pub zoomed: bool,
    /// Başlık çubuğu ya da kalın kenarlık var (WS_CAPTION | WS_THICKFRAME). Tarayıcılar tam ekranda ikisini de kaldırır.
    pub framed: bool,
    /// Masaüstü (simgelerin penceresi).
    pub desktop: bool,
    /// Dock'un ekranında mı.
    pub here: bool,
    /// Bir oyunun penceresi (`is_game` ya da Windows'un Direct3D tam ekran bildirimi).
    pub game: bool,
}

/// Pencere büyütülmüş pencere ölçüsünde: ekranı kaplıyor ve kenarlığı en az bir yandan dışarı taşıyor.
fn overhangs(r: Rect, screen: Rect) -> bool {
    covers(r, screen) && r != screen
}

fn covers(r: Rect, screen: Rect) -> bool {
    r.left <= screen.left && r.top <= screen.top && r.right >= screen.right && r.bottom >= screen.bottom
}

/// Öndeki pencere bu ekranda tam ekran mı. Ekranı kaplayan başlıksız-kenarlıksız pencere (F11, YouTube tam ekran,
/// oyun) tam ekrandır; Chrome F11'de pencereyi büyütülmüş bırakıp WS_CAPTION ve WS_THICKFRAME'i kaldırır. Kenarlıklı
/// pencere yalnız büyütülmemişse ve ekranla **birebir** aynıysa tam ekrandır: kenarlığı ekrandan taşan pencere,
/// Windows "büyütülmüş" demese de büyütülmekte olan sıradan penceredir (16.12 kaydı: 25 tam ekran kararının 15'i
/// kenarlıklıydı, bunların çoğu böyleydi ve dock dakikalarca kayboluyordu). `forced`: Windows bir Direct3D oyununun ya da
/// sunumun ekranı tuttuğunu söylüyor.
pub fn is_fullscreen(front: &Front, screen: Rect, forced: bool) -> bool {
    if !front.here || front.desktop || !covers(front.rect, screen) {
        return false;
    }
    forced || !front.framed || (!front.zoomed && (front.rect == screen || front.game))
}

/// Ekranın örtüsü. `front`: öndeki pencere (bilinmiyorsa None); `zoomed_here`: dock'un ekranında küçültülmemiş,
/// büyütülmüş bir pencere var.
pub fn cover_of(front: Option<&Front>, zoomed_here: bool, screen: Rect, mode: AutoHide, forced: bool) -> Cover {
    let mut zoomed = zoomed_here;
    if let Some(front) = front {
        if front.desktop {
            return Cover::Clear;
        }
        if is_fullscreen(front, screen, forced) {
            return if front.game { Cover::Game } else { Cover::Fullscreen };
        }
        // Yeni açılan pencere izleyicinin listesine daha girmemiş olabilir: öndeki pencerenin kendisine de bakılır.
        zoomed |= front.here && (front.zoomed || overhangs(front.rect, screen));
    }
    match mode {
        AutoHide::Always => Cover::Window,
        AutoHide::Maximized if zoomed => Cover::Window,
        _ => Cover::Clear,
    }
}

/// Dock saklanırken pencerenin durulması için beklenen süre (ms).
pub const HIDE_SETTLE_MS: u64 = 250;
/// Dock geri gelirken: yeni pencere önce küçük açılıp sonra büyütülüyor (kayıtta 430–550 ms), dock arada çıkmasın.
/// Masaüstüne geçince beklenmez (`HIDE_SETTLE_MS` yeter).
pub const OUT_SETTLE_MS: u64 = 600;

/// Bir bakışın sonucu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Örtü aynı.
    Keep,
    /// Yeni örtü bu kadar ms daha sürerse geçerli olacak: o zaman yeniden bakılsın.
    Wait(u64),
    /// Yeni örtü duruldu: uygula.
    Apply,
}

/// Titreme süzgeci (saf, testli): yeni örtü ancak kesintisiz sürerse uygulanır; eskisine dönerse unutulur.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settle(Option<(Cover, u64)>);

impl Settle {
    pub fn step(&mut self, current: Cover, next: Cover, desktop: bool, now: u64) -> Step {
        if next == current {
            self.0 = None;
            return Step::Keep;
        }
        let since = match self.0 {
            Some((cover, at)) if cover == next => at,
            _ => now,
        };
        let need = if next == Cover::Clear && !desktop { OUT_SETTLE_MS } else { HIDE_SETTLE_MS };
        let waited = now.saturating_sub(since);
        if waited >= need {
            self.0 = None;
            return Step::Apply;
        }
        self.0 = Some((next, since));
        Step::Wait(need - waited)
    }

    /// Geçici kaplama ya da kendi penceremiz öne geldi: bekleyen karar düşer.
    pub fn forget(&mut self) {
        self.0 = None;
    }
}

/// Pencere olayından değerlendirmeye kadar beklenen süre (ms): art arda gelen olaylar tek değerlendirmede toplanır.
pub const HIDE_DEBOUNCE_MS: u64 = 50;
/// Olaylar kesilmese de ilk olaydan bu kadar ms sonra zamanlayıcı artık ertelenmez, kurulu olan ateşlenir.
pub const HIDE_DEFER_MS: u64 = 250;

/// Bekleyen değerlendirme (saf, testli): her olay zamanlayıcıyı baştan kurar ama ancak bir süre. Sürekli yer değişimi
/// bildiren pencere değerlendirmeyi süresiz geciktiremez; en geç `HIDE_DEFER_MS + HIDE_DEBOUNCE_MS` içinde bakılır.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Deferral(Option<u64>);

impl Deferral {
    pub const fn new() -> Deferral {
        Deferral(None)
    }

    /// Bir olay geldi. `true`: zamanlayıcı `HIDE_DEBOUNCE_MS`'ye (yeniden) kurulsun; `false`: kurulu olan ateşlensin.
    pub fn event(&mut self, now: u64) -> bool {
        now.saturating_sub(*self.0.get_or_insert(now)) < HIDE_DEFER_MS
    }

    /// Bekleyen olay kalmadı: zamanlayıcı ateşlendi, kurulamadı ya da `again` için kuruldu (o bekleyiş olay sayılmaz,
    /// sonraki olay onu öne çeker).
    pub fn clear(&mut self) {
        self.0 = None;
    }
}

/// Oyun motorlarının pencere sınıfları.
const GAME_CLASSES: [&str; 9] =
    ["UnrealWindow", "UnityWndClass", "SDL_app", "GLFW30", "Valve001", "Engine", "grcWindow", "CryENGINE", "LWJGL"];
/// Oyun mağazalarının kurulum klasörleri (yolun içinde, küçük harf).
const GAME_FOLDERS: [&str; 8] = [
    r"\steamapps\common\",
    r"\epic games\",
    r"\xboxgames\",
    r"\riot games\",
    r"\gog galaxy\games\",
    r"\gog games\",
    r"\ubisoft game launcher\games\",
    r"\ea games\",
];
/// Hiçbir zaman oyun sayılmayanlar: tarayıcılar ve oynatıcılar (oyun klasöründe dursa da).
const NEVER_GAMES: [&str; 12] = [
    "chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe", "vlc.exe", "mpv.exe", "mpc-hc64.exe",
    "potplayermini64.exe", "applicationframehost.exe", "powerpnt.exe",
];

/// Tam ekran pencere bir oyunun mu (saf, testli). `known`: Windows'un oyun kaydındaki klasör adları (küçük harf,
/// `GameConfigStore`). Kesin bir Windows bilgisi yok; bilinmeyen uygulama oyun sayılmaz (dock çağrılabilir).
pub fn is_game(exe: &str, class: &str, known: &[String]) -> bool {
    let path = exe.replace('/', "\\").to_lowercase();
    let mut parts: Vec<&str> = path.split('\\').collect();
    let name = parts.pop().unwrap_or_default();
    if NEVER_GAMES.contains(&name) {
        return false;
    }
    GAME_CLASSES.contains(&class)
        || class.starts_with("SDL_")
        || GAME_FOLDERS.iter().any(|f| path.contains(f))
        || parts.iter().any(|p| known.iter().any(|k| k == p))
}

/// Öndeki pencere gerçek masaüstü mü: kabuğun masaüstü penceresi (`GetShellWindow`) ya da simgelerin penceresi.
/// `NonRudeHWND` özelliğine bakılmaz: Gezgin onu kendi klasör pencerelerine, bazı uygulamalar da kendi pencerelerine
/// koyar; masaüstü sayılınca büyütülmüş Gezgin'de dock inmiyordu. Kendi widget katmanımız buraya hiç gelmez
/// (`tuck::front` kendi sürecimizin pencerelerini daha önce ayırır).
pub fn is_desktop_front(shell_window: bool, class: &str) -> bool {
    shell_window || matches!(class, "WorkerW" | "Progman")
}

/// Başlat ya da Windows araması (öndeki pencerenin süreç adı, küçük harf). Açıkken dock dışarıdadır.
pub fn is_shell_panel(exe_name: &str) -> bool {
    let name = exe_name.rsplit(['\\', '/']).next().unwrap_or(exe_name).to_ascii_lowercase();
    matches!(name.as_str(), "startmenuexperiencehost.exe" | "searchhost.exe" | "searchapp.exe" | "searchui.exe")
}

/// Geçici kabuk kaplaması öndeyse dock kararını değiştirmez (olduğu gibi kalır): ekran alıntısı (Win+Shift+S,
/// `ScreenClippingHost.exe`, Ekran Alıntısı Aracı), Alt+Tab ve Görev görünümü (Gezgin'in `XamlExplorerHostIslandWindow`,
/// `MultitaskingViewFrame`). Bunlar ekranı kaplayan kenarlıksız pencere olduğu için tam ekran video sanılıyordu (15.12).
pub fn is_overlay(exe_name: &str, class: &str) -> bool {
    let name = exe_name.rsplit(['\\', '/']).next().unwrap_or(exe_name).to_ascii_lowercase();
    matches!(name.as_str(), "screenclippinghost.exe" | "snippingtool.exe" | "screensketch.exe")
        || matches!(class, "XamlExplorerHostIslandWindow" | "MultitaskingViewFrame" | "TaskSwitcherWnd" | "ForegroundStaging")
}

/// Dock'taki Başlat düğmesi Windows tuşu göndersin mi (D6, saf, testli). Başlat açıksa gönderir (Windows tuşu
/// kapatır). Az önce kapandıysa göndermez: menü, düğmeye basan farenin inişiyle kendiliğinden kapanmıştır;
/// yeniden açılırsa "aç/kapa" bozulur. Aksi hâlde açar.
pub fn start_press(open_now: bool, closed_just_now: bool) -> bool {
    open_now || !closed_just_now
}

/// Fare dock'tan arka arkaya kaç bakışta uzak bulunursa dock çekilir (bakış aralığı `tuck::AWAY_MS`).
pub const AWAY_LOOKS: u32 = 2;

/// Bir dock'un saklanma durumu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hiding {
    cover: Cover,
    /// Fare kenara dayanıp çağırdı: pencerenin üstünde dışarıda.
    called: bool,
    away: u32,
    /// Başlat ya da arama açık.
    panel: bool,
}

impl Hiding {
    pub fn cover(&self) -> Cover {
        self.cover
    }

    /// Fareyle pencerenin üstüne çağrılmış (tanı kaydı için).
    pub fn called(&self) -> bool {
        self.called
    }

    pub fn shape(&self) -> Shape {
        if self.panel {
            return Shape::Out;
        }
        match self.cover {
            Cover::Clear => Shape::Out,
            Cover::Window | Cover::Fullscreen if self.called => Shape::Out,
            Cover::Window | Cover::Fullscreen => Shape::Tucked,
            Cover::Game => Shape::Gone,
        }
    }

    /// Dock yer tutsun mu: yalnız ekran boşken. Pencerenin üstüne çağrılmış ya da panel için çıkmış dock tutmaz.
    pub fn reserves(&self) -> bool {
        self.cover == Cover::Clear
    }

    /// Pencerenin üstünde dışarıda: farenin ayrılması izlenmeli (yalnız bu sırada zamanlayıcı çalışır).
    pub fn watching(&self) -> bool {
        self.cover.callable() && self.called && !self.panel
    }

    /// Pencereler değişti. Kullanımdaki dock (`busy`: fare üstünde, menüsü ya da paneli açık) farenin altından
    /// çekilmez. Pencerenin üstüne çağrılmış dock, o pencere tam ekrana geçince iner.
    pub fn with_cover(self, cover: Cover, busy: bool) -> Hiding {
        if cover == self.cover {
            return self;
        }
        Hiding { cover, called: cover.callable() && (busy || (self.called && cover == Cover::Window)), away: 0, ..self }
    }

    /// Başlat/arama açıldı ya da kapandı. Kapanırken fare dock'taysa dock fare gidene kadar kalır.
    pub fn with_panel(self, open: bool, busy: bool) -> Hiding {
        if open == self.panel {
            return self;
        }
        let called = if open { self.called } else { self.cover.callable() && (busy || self.called) };
        Hiding { panel: open, called, away: 0, ..self }
    }

    /// Fare alt kenara dayandı.
    pub fn call(self) -> Hiding {
        Hiding { called: self.cover.callable(), away: 0, ..self }
    }

    /// Dock pencerenin üstünde dışarıdayken bir bakış.
    pub fn look(self, busy: bool) -> Hiding {
        let away = if busy { 0 } else { self.away + 1 };
        Hiding { away, called: self.called && away < AWAY_LOOKS, ..self }
    }
}

/// Çekilmiş dock'un ince şeridinin kalınlığı (fiziksel piksel, en az 2).
pub fn thin_px(scale: f64) -> i32 {
    let scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    ((2.0 * scale).round() as i32).max(2)
}

/// Dock penceresinin yeri. `bottom`: Windows'un app bar için verdiği alt kenar (başka bir app bar varsa yukarıda
/// olabilir). Çekilmiş dock'un penceresi **küçülmez**, ekranın en altında tam boyda kalır ve `strip_region` ile ince
/// şeride kırpılır: pencere boy değiştirince sayfa yeni boyutta boyanana kadar beyaz bir alan görünüyordu.
/// Kaybolmuş dock'un yeri yok.
pub fn window_rect(shape: Shape, monitor: Rect, bottom: i32, height: i32) -> Option<Rect> {
    let bottom = match shape {
        Shape::Out => bottom,
        Shape::Tucked => monitor.bottom,
        Shape::Gone => return None,
    };
    Some(Rect { left: monitor.left, top: bottom - height, right: monitor.right, bottom })
}

/// Çekilmiş dock'un görünen ve fareyi alan kısmı, pencerenin sol üst köşesine göre: en alttaki ince şerit.
pub fn strip_region(width: i32, height: i32, thin: i32) -> Rect {
    Rect { left: 0, top: (height - thin).max(0), right: width, bottom: height }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };

    fn front(rect: Rect, zoomed: bool, framed: bool) -> Front {
        Front { rect, zoomed, framed, here: true, ..Front::default() }
    }

    #[test]
    fn fullscreen_needs_whole_screen_and_no_mere_maximize() {
        // F11 tarayıcı, video: kenarlıksız, ekranı kaplıyor.
        assert!(is_fullscreen(&front(SCREEN, false, false), SCREEN, false));
        // Büyütülmüş pencere birkaç piksel taşar ama yalnız yer ister.
        let max = Rect { left: -8, top: -8, right: 1928, bottom: 1088 };
        assert!(!is_fullscreen(&front(max, true, true), SCREEN, false));
        // Kendi başlığını çizen uygulama (VS Code) çekilmiş dock'la ekranla birebir: yine tam ekran değil.
        assert!(!is_fullscreen(&front(SCREEN, true, true), SCREEN, false));
        // Chrome F11 / YouTube tam ekran: büyütülmüş kalır ama başlıksız-kenarlıksız: tam ekran.
        assert!(is_fullscreen(&front(SCREEN, true, false), SCREEN, false));
        // Aynı tarayıcı F11 ile: büyütülmüş değil, ekranı kaplıyor.
        assert!(is_fullscreen(&front(SCREEN, false, false), SCREEN, false));
        // Windows oyun/sunum diyorsa kenarlıklı büyütülmüş pencere de.
        assert!(is_fullscreen(&front(SCREEN, true, true), SCREEN, true));
        // Büyütülürken: Windows daha "büyütülmüş" demiyor ama kenarlık ekrandan taşıyor (16.12 kaydındaki ölçüler).
        for rect in [Rect { left: -9, top: -9, right: 1929, bottom: 1089 }, Rect { left: -9, top: 0, right: 1929, bottom: 1098 }] {
            let growing = front(rect, false, true);
            assert!(!is_fullscreen(&growing, SCREEN, false));
            assert_eq!(cover_of(Some(&growing), false, SCREEN, AutoHide::Maximized, false), Cover::Window);
            assert_eq!(cover_of(Some(&growing), false, SCREEN, AutoHide::Off, false), Cover::Clear);
        }
        // Kenarlıklı ama ekranla birebir (bazı Mağaza uygulamaları): tam ekran.
        assert!(is_fullscreen(&front(SCREEN, false, true), SCREEN, false));
        // Küçük pencere hiçbir zaman.
        let small = Rect { left: 100, top: 100, right: 900, bottom: 700 };
        assert!(!is_fullscreen(&front(small, false, false), SCREEN, true));
    }

    #[test]
    fn other_screen_and_desktop_never_fullscreen() {
        let mut f = front(SCREEN, false, false);
        f.here = false;
        assert!(!is_fullscreen(&f, SCREEN, true));
        let desk = Front { desktop: true, ..front(SCREEN, false, false) };
        assert!(!is_fullscreen(&desk, SCREEN, true));
    }

    #[test]
    fn cover_by_mode() {
        let small = front(Rect { left: 100, top: 100, right: 900, bottom: 700 }, false, true);
        assert_eq!(cover_of(Some(&small), false, SCREEN, AutoHide::Maximized, false), Cover::Clear);
        assert_eq!(cover_of(Some(&small), true, SCREEN, AutoHide::Maximized, false), Cover::Window);
        assert_eq!(cover_of(Some(&small), true, SCREEN, AutoHide::Off, false), Cover::Clear);
        assert_eq!(cover_of(Some(&small), false, SCREEN, AutoHide::Always, false), Cover::Window);
        assert_eq!(cover_of(None, true, SCREEN, AutoHide::Maximized, false), Cover::Window);
        // Öndeki büyütülmüş pencere listede daha yokken de yer ister.
        let max = front(Rect { left: -8, top: -8, right: 1928, bottom: 1088 }, true, true);
        assert_eq!(cover_of(Some(&max), false, SCREEN, AutoHide::Maximized, false), Cover::Window);
        // Oyun ayrı.
        let game = Front { game: true, ..front(SCREEN, false, false) };
        assert_eq!(cover_of(Some(&game), false, SCREEN, AutoHide::Off, false), Cover::Game);
        // Tam ekran her kipte örter.
        let full = front(SCREEN, false, false);
        for mode in [AutoHide::Off, AutoHide::Maximized, AutoHide::Always] {
            assert_eq!(cover_of(Some(&full), false, SCREEN, mode, false), Cover::Fullscreen);
        }
    }

    #[test]
    fn desktop_in_front_always_brings_dock_out() {
        let desk = Front { desktop: true, ..front(SCREEN, false, false) };
        for mode in [AutoHide::Off, AutoHide::Maximized, AutoHide::Always] {
            assert_eq!(cover_of(Some(&desk), true, SCREEN, mode, true), Cover::Clear);
        }
    }

    #[test]
    fn only_the_real_desktop_counts_as_desktop() {
        assert!(is_desktop_front(true, ""));
        assert!(is_desktop_front(false, "Progman"));
        assert!(is_desktop_front(false, "WorkerW"));
        for class in ["CabinetWClass", "WinUIDesktopWin32WindowClass", "Chrome_WidgetWin_1", "Zed::Window"] {
            assert!(!is_desktop_front(false, class));
        }

        let explorer = |rect, zoomed, framed| Front { desktop: is_desktop_front(false, "CabinetWClass"), ..front(rect, zoomed, framed) };
        // Büyütülmüş Gezgin: dock iner.
        let max = explorer(Rect { left: -8, top: -8, right: 1928, bottom: 1088 }, true, true);
        assert_eq!(cover_of(Some(&max), true, SCREEN, AutoHide::Maximized, false), Cover::Window);
        // F11 Gezgin: kenarlık kalksa da kalkmasa da iner.
        for framed in [false, true] {
            assert_eq!(cover_of(Some(&explorer(SCREEN, false, framed)), false, SCREEN, AutoHide::Maximized, false), Cover::Fullscreen);
        }
        // Küçük Gezgin penceresi: dock açık kalır.
        let small = explorer(Rect { left: 485, top: 33, right: 1909, bottom: 771 }, false, true);
        assert_eq!(cover_of(Some(&small), false, SCREEN, AutoHide::Maximized, false), Cover::Clear);
        // Masaüstü önde: arkada büyütülmüş pencere olsa da dock dışarıda.
        let desk = Front { desktop: is_desktop_front(false, "Progman"), ..front(SCREEN, false, false) };
        assert_eq!(cover_of(Some(&desk), true, SCREEN, AutoHide::Maximized, false), Cover::Clear);
    }

    #[test]
    fn overlays_are_ignored() {
        assert!(is_overlay(r"C:\Windows\SystemApps\MicrosoftWindows.Client.CBS_cw5n1h2txyewy\ScreenClippingHost.exe", ""));
        assert!(is_overlay(r"C:\Program Files\WindowsApps\Microsoft.ScreenSketch_11.2409.25.0_x64__8wekyb3d8bbwe\SnippingTool\SnippingTool.exe", ""));
        assert!(is_overlay(r"C:\Windows\explorer.exe", "XamlExplorerHostIslandWindow"));
        assert!(!is_overlay(r"C:\Windows\explorer.exe", "CabinetWClass"));
        assert!(!is_overlay(r"C:\Program Files\Google\Chrome\Application\chrome.exe", "Chrome_WidgetWin_1"));
    }

    #[test]
    fn start_button_toggles() {
        assert!(start_press(false, false), "kapalı: açar");
        assert!(start_press(true, false), "açık ve önde: Windows tuşu kapatır");
        assert!(!start_press(false, true), "az önce fareyle kapandı: yeniden açmaz");
        assert!(start_press(true, true));
    }

    #[test]
    fn shell_panels() {
        assert!(is_shell_panel(r"C:\Windows\SystemApps\Microsoft.Windows.StartMenuExperienceHost_cw5n1h2txyewy\StartMenuExperienceHost.exe"));
        assert!(is_shell_panel("SearchHost.exe"));
        assert!(is_shell_panel("searchapp.exe"));
        assert!(!is_shell_panel(r"C:\Windows\explorer.exe"));
        assert!(!is_shell_panel(""));
    }

    #[test]
    fn tucks_and_comes_back_with_the_pointer() {
        let h = Hiding::default();
        assert_eq!(h.shape(), Shape::Out);
        assert!(h.reserves());
        let h = h.with_cover(Cover::Window, false);
        assert_eq!(h.shape(), Shape::Tucked);
        assert!(!h.reserves());
        assert!(!h.watching());
        let h = h.call();
        assert_eq!(h.shape(), Shape::Out);
        assert!(!h.reserves(), "pencere üstüne çağrılan dock yer tutmaz");
        assert!(h.watching());
        // Fare dock'ta: kalır.
        let h = h.look(true).look(true).look(true);
        assert_eq!(h.shape(), Shape::Out);
        // Bir bakış uzak: hâlâ kalır; ikincide çekilir.
        let h = h.look(false);
        assert_eq!(h.shape(), Shape::Out);
        let h = h.look(false);
        assert_eq!(h.shape(), Shape::Tucked);
        assert!(!h.watching());
    }

    #[test]
    fn busy_dock_is_not_pulled_from_under_the_pointer() {
        let h = Hiding::default().with_cover(Cover::Window, true);
        assert_eq!(h.shape(), Shape::Out);
        assert!(h.watching());
        // Aynı örtü tekrar gelirse durum değişmez.
        assert_eq!(h.with_cover(Cover::Window, false), h);
    }

    #[test]
    fn fullscreen_video_can_call_the_dock() {
        let h = Hiding::default().with_cover(Cover::Window, false).call();
        // Çağrılmış dock tam ekrana geçince iner.
        let full = h.with_cover(Cover::Fullscreen, false);
        assert_eq!(full.shape(), Shape::Tucked);
        assert!(!full.reserves() && !full.watching());
        // Fare alt kenarda: çıkar, yer tutmaz, fare ayrılınca iner.
        let out = full.call();
        assert_eq!(out.shape(), Shape::Out);
        assert!(!out.reserves() && out.watching());
        assert_eq!(out.look(false).look(false).shape(), Shape::Tucked);
        assert_eq!(out.with_cover(Cover::Clear, false).shape(), Shape::Out);
    }

    #[test]
    fn game_removes_and_clear_restores() {
        let h = Hiding::default().with_cover(Cover::Window, false).call();
        let gone = h.with_cover(Cover::Game, true);
        assert_eq!(gone.shape(), Shape::Gone);
        assert!(!gone.watching());
        // Oyunda hiçbir çağrı dock'u çıkarmaz.
        assert_eq!(gone.call().shape(), Shape::Gone);
        let back = gone.with_cover(Cover::Clear, false);
        assert_eq!(back.shape(), Shape::Out);
        assert!(back.reserves());
    }

    #[test]
    fn start_menu_brings_dock_out_even_over_a_game() {
        let h = Hiding::default().with_cover(Cover::Game, false).with_panel(true, false);
        assert_eq!(h.shape(), Shape::Out);
        assert!(!h.reserves());
        assert_eq!(h.with_panel(false, false).shape(), Shape::Gone);
        // Pencere üstünde: Başlat kapanırken fare dock'taysa dock kalır, değilse çekilir.
        let w = Hiding::default().with_cover(Cover::Window, false).with_panel(true, false);
        assert_eq!(w.shape(), Shape::Out);
        assert!(!w.watching());
        assert_eq!(w.with_panel(false, true).shape(), Shape::Out);
        assert_eq!(w.with_panel(false, false).shape(), Shape::Tucked);
    }

    /// Zaman çizelgesini süzgeçten geçirir: (an, örtü, masaüstü). Dönüş: uygulanan değişiklikler.
    fn replay(start: Cover, events: &[(u64, Cover, bool)], end: u64) -> Vec<(u64, Cover)> {
        let (mut current, mut settle, mut out) = (start, Settle::default(), Vec::new());
        let mut wake: Option<u64> = None;
        let (mut seen, mut i, mut now) = ((start, false), 0, 0);
        while now <= end {
            let event = events.get(i).filter(|e| e.0 == now);
            if let Some(e) = event {
                seen = (e.1, e.2);
                i += 1;
            }
            if event.is_some() || wake == Some(now) {
                wake = None;
                match settle.step(current, seen.0, seen.1, now) {
                    Step::Keep => {}
                    Step::Wait(ms) => wake = Some(now + ms),
                    Step::Apply => {
                        current = seen.0;
                        out.push((now, current));
                    }
                }
            }
            now += 1;
        }
        out
    }

    #[test]
    fn short_flickers_never_move_the_dock() {
        use Cover::{Clear, Fullscreen, Window};
        // Kayıttaki aralıklar: örtü kısa süre değişip geri geliyor.
        for gap in [69, 127, 188, 228, 236] {
            assert!(replay(Window, &[(10, Clear, true), (10 + gap, Window, false)], 3000).is_empty(), "{gap}");
            assert!(replay(Clear, &[(10, Fullscreen, false), (10 + gap, Clear, false)], 3000).is_empty(), "{gap}");
        }
        // Yeni pencere önce küçük, sonra büyük: dock arada çıkmaz.
        for gap in [429, 485, 551] {
            assert!(replay(Window, &[(10, Clear, false), (10 + gap, Window, false)], 3000).is_empty(), "{gap}");
        }
        // Art arda gidip gelme de geçmez.
        let burst: Vec<_> = (0..20).map(|n| (10 + n * 120, if n % 2 == 0 { Fullscreen } else { Clear }, false)).collect();
        assert!(replay(Clear, &burst, 5000).is_empty());
    }

    #[test]
    fn lasting_changes_apply_once_in_time() {
        use Cover::{Clear, Window};
        assert_eq!(replay(Clear, &[(10, Window, false)], 3000), [(10 + HIDE_SETTLE_MS, Window)]);
        assert_eq!(replay(Window, &[(10, Clear, false)], 3000), [(10 + OUT_SETTLE_MS, Clear)]);
        // Masaüstüne geçince dock çabuk gelir.
        assert_eq!(replay(Window, &[(10, Clear, true)], 3000), [(10 + HIDE_SETTLE_MS, Clear)]);
        // Aynı örtüyü bildiren olaylar beklemeyi baştan başlatmaz.
        let steady: Vec<_> = (0..10).map(|n| (10 + n * 60, Window, false)).collect();
        assert_eq!(replay(Clear, &steady, 3000), [(10 + HIDE_SETTLE_MS, Window)]);
    }

    /// `run` ms boyunca `gap` ms'de bir olay gönderir. Dönüş: değerlendirme anları.
    fn evaluations(gap: u64, run: u64) -> Vec<u64> {
        let (mut wait, mut timer, mut out) = (Deferral::default(), None, Vec::new());
        for now in 0..=run + 1_000 {
            if timer == Some(now) {
                timer = None;
                wait.clear();
                out.push(now);
            }
            if now <= run && now % gap == 0 && wait.event(now) {
                timer = Some(now + HIDE_DEBOUNCE_MS);
            }
        }
        out
    }

    #[test]
    fn endless_events_cannot_postpone_the_decision() {
        for gap in [1, 7, 16, 33, 49] {
            let at = evaluations(gap, 3_000);
            assert!(at[0] <= HIDE_DEFER_MS + HIDE_DEBOUNCE_MS, "{gap}: {}", at[0]);
            // Bir sonraki de aynı sınırda; saniyede birkaç kezden çok değil.
            for pair in at.windows(2) {
                assert!(pair[1] - pair[0] <= HIDE_DEFER_MS + HIDE_DEBOUNCE_MS + gap, "{gap}: {pair:?}");
            }
            assert!(at.len() <= 14, "{gap}: {}", at.len());
        }
    }

    #[test]
    fn single_event_keeps_the_short_delay() {
        assert_eq!(evaluations(10_000, 0), [HIDE_DEBOUNCE_MS]);
        // Kısa bir olay dizisi tek değerlendirme olur, son olaydan 50 ms sonra.
        assert_eq!(evaluations(20, 100), [100 + HIDE_DEBOUNCE_MS]);
    }

    #[test]
    fn a_later_look_is_not_a_pending_event() {
        let mut wait = Deferral::default();
        assert!(wait.event(0));
        assert!(!wait.event(HIDE_DEFER_MS));
        // Ateşlendi ve 700 ms sonrası için yeniden kuruldu: arada gelen olay onu yine öne çeker.
        wait.clear();
        assert!(wait.event(600));
        assert!(wait.event(600 + HIDE_DEFER_MS - 1));
    }

    #[test]
    fn games_are_told_from_videos() {
        let known = ["grid".to_owned()];
        assert!(is_game(r"D:\SteamLibrary\steamapps\common\Oyun\oyun.exe", "Oyun", &[]));
        assert!(is_game(r"C:\X\a.exe", "UnityWndClass", &[]));
        assert!(is_game(r"C:\X\a.exe", "SDL_app", &[]));
        assert!(is_game(r"D:\Oyunlar\GRID\grid.exe", "x", &known));
        // Klasör adı tam eşleşmeli.
        assert!(!is_game(r"D:\Gridler\a.exe", "x", &known));
        assert!(!is_game(r"C:\Program Files\Google\Chrome\Application\chrome.exe", "Chrome_WidgetWin_1", &known));
        assert!(!is_game(r"D:\SteamLibrary\steamapps\common\X\vlc.exe", "Qt5QWindowIcon", &[]));
        assert!(!is_game("", "", &known));
    }

    #[test]
    fn thin_strip_and_rects() {
        assert_eq!(thin_px(1.0), 2);
        assert_eq!(thin_px(1.5), 3);
        assert_eq!(thin_px(0.0), 2);
        assert_eq!(thin_px(f64::NAN), 2);
        assert_eq!(window_rect(Shape::Out, SCREEN, 1080, 64), Some(Rect { left: 0, top: 1016, right: 1920, bottom: 1080 }));
        // Başka bir app bar alt kenarı yukarı çekmiş.
        assert_eq!(window_rect(Shape::Out, SCREEN, 1040, 64).unwrap().top, 976);
        // Çekilmiş dock aynı boyda kalır (yeniden boyanma yok), yalnız en alttaki şerit görünür.
        assert_eq!(window_rect(Shape::Tucked, SCREEN, 1040, 64), window_rect(Shape::Out, SCREEN, 1080, 64));
        assert_eq!(strip_region(1920, 64, 2), Rect { left: 0, top: 62, right: 1920, bottom: 64 });
        assert_eq!(strip_region(1920, 1, 2).top, 0);
        assert_eq!(window_rect(Shape::Gone, SCREEN, 1080, 64), None);
        // İkinci ekran (eksi koordinat).
        let left = Rect { left: -1280, top: 120, right: 0, bottom: 1144 };
        assert_eq!(window_rect(Shape::Tucked, left, 1100, 80), Some(Rect { left: -1280, top: 1064, right: 0, bottom: 1144 }));
    }
}
