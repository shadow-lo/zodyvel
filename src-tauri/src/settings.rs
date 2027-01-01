//! Kalıcı ayarlar ve ayarlar penceresi. Pencere yalnız istendiğinde oluşturulur, kapanınca yok edilir.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use crate::parts::Part;
use tauri::webview::Color;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use crate::lang::{tr, trf};
use crate::sound::{self, Cue};
use crate::{shortcuts, tray};

pub const WINDOW_LABEL: &str = "settings";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Modules {
    pub agents: bool,
    pub music: bool,
    pub system: bool,
    pub today: bool,
    /// Yapılacaklar; Bugün'den ayrı açılıp kapanır. Eski dosyada yok: `sanitized` Bugün'ün hâlini yazar (`todos_on`).
    pub todos: Option<bool>,
    /// Zodymetre; aynı kural (`meters_on`).
    pub meters: Option<bool>,
    /// Modüllerin widget'ları (çekmece, masaüstü, Dock, Başlat) kullanılabilir mi; adadaki anahtardan bağımsız
    /// (parts.rs). Eski dosyada yok: `sanitized` modülün hâlini yazar.
    pub todos_widget: Option<bool>,
    pub meters_widget: Option<bool>,
    pub music_widget: Option<bool>,
    pub system_widget: Option<bool>,
    pub agenda_widget: Option<bool>,
    pub agents_widget: Option<bool>,
    pub water_widget: Option<bool>,
    pub weather_widget: Option<bool>,
    pub github_widget: Option<bool>,
    pub usage_widget: Option<bool>,
    /// Sabitlenen uygulamalar adada; Dock'u ve ortak listeyi (`apps`) etkilemez.
    pub pins: bool,
    /// Modlar sekmesi (Faz 5a): Çalışma, Ders, Uyku, Oyun ve kullanıcının modları.
    pub modes: bool,
    /// Ajanda sekmesi (Faz 5b): saat saat planlar, tekrar, Gün/Ay görünümü ve plan hatırlatmaları.
    pub agenda: bool,
    /// Telefon köprüsü (Plan 3 · T2): varsayılan KAPALI ve arayüzde gizli; kapalıyken soket/iş parçacığı/RAM yok.
    pub phone: bool,
    /// Zody asistanı (Faz 12, Deneysel): varsayılan KAPALI; kapalıyken süreç ve bellek yok.
    pub brain: bool,
    /// T1 "AI kullanmıyorum": açıkken AI modülleri (ajanlar, asistan, Zody sohbeti, kullanım) kapalı tutulur.
    pub no_ai: bool,
    /// T1: "AI kullanmıyorum" açılmadan önce açık olan AI modülleri (src/lib/modules.ts kimlikleri).
    pub ai_restore: Vec<String>,
    /// T1: Modüller sayfasındaki sıra (modül kimlikleri); Sekmeler teması sekme sırasını buradan alır.
    pub order: Vec<String>,
}

impl Default for Modules {
    fn default() -> Self {
        Self {
            agents: true,
            music: true,
            system: true,
            today: true,
            todos: None,
            meters: None,
            todos_widget: None,
            meters_widget: None,
            music_widget: None,
            system_widget: None,
            agenda_widget: None,
            agents_widget: None,
            water_widget: None,
            weather_widget: None,
            github_widget: None,
            usage_widget: None,
            pins: true,
            modes: true,
            agenda: true,
            phone: false,
            brain: false,
            no_ai: false,
            ai_restore: Vec::new(),
            order: Vec::new(),
        }
    }
}

impl Modules {
    pub fn todos_on(&self) -> bool {
        self.todos.unwrap_or(self.today)
    }

    /// İş listesi adada kullanılıyor mu: kendi sekmesinde ya da Bugün'ün içinde. Yapılacaklar'ı kapatmak yalnız ayrı
    /// sekmeyi kaldırır.
    pub fn todo_list_on(&self) -> bool {
        self.today || self.todos_on()
    }

    pub fn meters_on(&self) -> bool {
        self.meters.unwrap_or(self.today)
    }
}

/// Zody asistanı (Faz 12): model seçimi. "auto" (kısa istek Haiku, uzun iş Sonnet), "fast" ya da "long".
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct BrainPrefs {
    pub model: String,
    /// Erişim seviyesi (Faz 13): "closed" | "low" | "mid". Yalnız `access_set` değiştirir; `update_settings` korur.
    pub access: String,
    /// Dosya kopyalama/taşıma eylemlerinin çalışabildiği klasörler (Faz 13b). Boşsa dosya eylemleri hata verir.
    /// Yalnız Ayarlar sayfası yazar (`update_settings` Zody'ye kapalı).
    pub allowed_folders: Vec<String>,
    /// Uzaktan Kontrol "Deneysel" anahtarı (Faz 14): kapalıyken modül hiç yüklenmez. Yalnız `remote::deneysel_ayarla` değiştirir; `update_settings` korur.
    pub remote_experimental: bool,
    /// "Uygulama açarken onay iste" kapalıysa (`true`) `app.open` onay kartı çıkarmadan çalışır. Varsayılan `false`: her açış kartlı.
    /// Engelli uygulamalar (kabuk, terminal, kayıt defteri…) iki durumda da açılmaz.
    pub app_open_no_confirm: bool,
    /// J3: Zody işleri GitHub verisi okuyabilir (varsayılan kapalı). Yalnız `zody_github_enable` değiştirir; `update_settings` korur.
    pub github_jobs: bool,
    /// Otomasyon N1: Zody'nin nöbeti (açılışta GitHub'a AI'sız bakış; varsayılan kapalı). Yalnız `zody_watch_enable`
    /// değiştirir; `update_settings` korur.
    pub auto_watch: bool,
    /// N2: nöbet yeni fork bulunca sormadan incelesin (varsayılan kapalı = "Sor"). Yalnız `zody_watch_auto_review`.
    pub auto_watch_review: bool,
    /// N3/N4: nöbetin neye baktığı (hepsi açık; nöbetin kendisi kapalıyken hiçbiri çalışmaz). Yalnız `zody_watch_checks`.
    pub watch_checks: WatchChecks,
}

impl Default for BrainPrefs {
    fn default() -> Self {
        Self {
            model: "auto".into(),
            access: "closed".into(),
            allowed_folders: Vec::new(),
            remote_experimental: false,
            app_open_no_confirm: false,
            github_jobs: false,
            auto_watch: false,
            auto_watch_review: false,
            watch_checks: WatchChecks::default(),
        }
    }
}

/// Nöbetin bakışları: yeni forklar, kırık CI, bekleyen istekler, push edilmemiş yerel iş.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct WatchChecks {
    pub forks: bool,
    pub ci: bool,
    pub requests: bool,
    pub local: bool,
}

impl Default for WatchChecks {
    fn default() -> Self {
        Self { forks: true, ci: true, requests: true, local: true }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct IslandPrefs {
    pub hover_delay_ms: u64,
    pub reduce_motion: bool,
    /// Animasyon düzeyi (G12): "full", "less" ya da "off". "off" ile `reduce_motion` hep aynı tutulur
    /// (eski dosyada `reduce_motion: true` varsa "off" olur).
    pub motion: String,
    /// Tüm seslerin ana anahtarı (sustur kısayolu ve tepsi bunu değiştirir); ayrıntı `Sounds`'ta.
    pub sound: bool,
    /// Bir ajanın turu bitince/hata verince 5 sn'lik çentik bildirimi.
    pub flash: bool,
    /// Üzerine gelince açılacak bölüm: "auto" (müzik çalıyorsa oynatıcı), "ai" ya da "last" (en son
    /// bırakılan bölüm).
    pub hover: String,
    /// Üzerine gelince mini açılmadan önce maskot kafasını çıkarıp selam verir (peek).
    pub peek: bool,
    /// Açılış: "hover" (üzerine gelince mini) ya da "click" (üzerine gelince yalnız Zody, tıkla mini,
    /// bir tık daha ayrıntı).
    pub reveal: String,
    /// Uygulama açılınca kısa selam.
    pub greet: bool,
    /// Tanıtım turu görüldü. Eski ayar dosyalarında yok: güncellemeden sonra tur bir kez görünür.
    pub welcomed: bool,
    /// Küçük görünümde simge çubuğunun boş yerine tıklayınca ayrıntı açılır.
    pub bar_open: bool,
    /// Hangi ekranda: "primary" (birincil), "fixed" (`screen_id` ekranı; yoksa birincil) ya da "cursor".
    pub screen: String,
    /// Seçilen ekranın Windows aygıt adı (`\\.\DISPLAY2`).
    pub screen_id: String,
    /// Ada boyutu yüzdesi, %85–%130 (adım 5).
    pub size: u32,
    /// Ses tuşlarında Zody göstergesi (Faz 10, osd.rs): açıkken Windows'un ses penceresi çıkmaz.
    pub volume_osd: bool,
    /// Müzik çalarken ses çubukları hareket eder; duraklatılınca düz durur (Ayarlar › Ada). Hareket "Kapalı" ise hep düz.
    pub eq_anim: bool,
    /// Mikrofon ve kamera noktası (privacy.rs): kapalıyken izleme iş parçacığı ve kayıtlar yok.
    pub privacy_dot: bool,
    /// En son açılışta görülen sürüm ("0.7.1"); güncelleme sonrası bir kereliğe "güncellendi" notu için. Boş: ilk açılış.
    pub last_seen_version: String,
    /// Kokpit'in her gün selam ekranının en son gösterildiği gün ("2026-12-05", yerel saat; K5). Boş: hiç
    /// gösterilmedi. Biçim tutmazsa boşalır (selam bir kez daha görünür, başka zarar yok).
    pub greet_day: String,
    /// Güncelleyene bir kez sorulan kış daveti (src/lib/winter.ts): "" bakılmadı, "due" sorulacak, "done" bitti.
    pub winter_ask: String,
    /// Kokpit kurulum listesinin biten satırları: "name", "agents", "practice", "reveal".
    pub setup: Vec<String>,
    /// Kurulum listesi açıldı ve henüz bitmedi: hapta mor nokta. Eski kurulumlarda yok (false): nokta çıkmaz.
    pub setup_pending: bool,
}

/// Kurulum listesinin satırları (src/lib/peek.ts SETUP_ROWS ile aynı).
pub const SETUP_ROWS: [&str; 4] = ["name", "agents", "practice", "reveal"];

/// "YYYY-MM-DD" biçimi (yalnız ASCII rakam ve tire, ay 01–12, gün 01–31); tutmazsa boş.
fn clean_day(day: &str) -> String {
    let d = day.trim();
    let b = d.as_bytes();
    let ok = b.len() == 10
        && b.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() })
        && matches!(d[5..7].parse::<u8>(), Ok(1..=12))
        && matches!(d[8..10].parse::<u8>(), Ok(1..=31));
    if ok { d.to_string() } else { String::new() }
}

impl Default for IslandPrefs {
    fn default() -> Self {
        Self {
            hover_delay_ms: 140,
            reduce_motion: false,
            motion: "full".into(),
            sound: true,
            flash: true,
            hover: "auto".into(),
            peek: true,
            reveal: "hover".into(),
            greet: true,
            welcomed: false,
            bar_open: true,
            screen: "primary".into(),
            screen_id: String::new(),
            size: 100,
            volume_osd: false,
            eq_anim: true,
            privacy_dot: true,
            last_seen_version: String::new(),
            greet_day: String::new(),
            winter_ask: String::new(),
            setup: Vec::new(),
            setup_pending: false,
        }
    }
}

/// Bildirim sesleri: hangi set, hangi olaylar ve kullanıcının kendi dosyaları.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Sounds {
    /// "zody" (kendi setimiz, uygulamaya gömülü) ya da "windows" (kullanıcının Windows ses düzeni).
    pub pack: String,
    pub attention: bool,
    pub done: bool,
    pub error: bool,
    pub timer: bool,
    /// Zodyvel açılınca kısa selam.
    pub hello: bool,
    /// Windows "Rahatsız etme" açıkken hiç ses çalınmaz.
    pub respect_quiet: bool,
    /// Kullanıcının yüklediği sesler: olay adı → özgün dosya adı (yalnız gösterim için). Dosyanın
    /// kendisi ayar klasöründe `sounds/<olay>.wav`; varsa setin yerine o çalar.
    pub custom: BTreeMap<String, String>,
}

impl Default for Sounds {
    fn default() -> Self {
        Self {
            pack: "zody".into(),
            attention: true,
            done: true,
            error: true,
            timer: true,
            hello: false,
            respect_quiet: true,
            custom: BTreeMap::new(),
        }
    }
}

impl Sounds {
    pub fn enabled(&self, cue: Cue) -> bool {
        match cue {
            Cue::Attention => self.attention,
            Cue::Done => self.done,
            Cue::Error => self.error,
            Cue::Timer => self.timer,
            Cue::Hello => self.hello,
        }
    }
}

const PACKS: [&str; 2] = ["zody", "windows"];

/// Masaüstü widget kimlikleri (W7); src/widgets/model.ts `WidgetId` ile aynı.
pub const WIDGET_IDS: [&str; 19] = [
    "ai", "limit", "clock", "todos", "music", "timer", "note", "system", "github", "weather", "calendar", "water", "gauges", "gauge-cpu",
    "gauge-gpu", "gauge-ram", "gauge-claude1", "gauge-claude2", "gauge-codex",
];
/// İlk kurulumda görünenler: baştaki on iki. Göstergeler sonradan geldi, kullanıcı isterse ekler.
const FIRST_WIDGETS: usize = 12;

/// Küçük, tek tek açılıp kapanan özellikler (modüllerin içindeki eklemeler). Kural: kapalı özellik veri
/// okumaz, olay dinlemez, arayüzde yer kaplamaz. Bildirim yoran şeyler varsayılan kapalı.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Features {
    /// Onay/soru ya da yanıt `wait_alert_min` dakikadır bekliyorsa bir kez hatırlatır.
    pub wait_alert: bool,
    pub wait_alert_min: u32,
    /// "Bitti" bildiriminde tur süresi ve değişen dosya sayısı.
    pub done_summary: bool,
    /// Z8: bildirimler Zody'nin sıcak, kısa cümleleriyle ("Bitti! 🎉"); kapalıysa sade başlıklar.
    pub warm_notices: bool,
    /// Z8: Zody'den küçük motive edici dürtmeler (bugünkü işler). En çok `nudge_every_min`'de bir; 23–09 arası
    /// ve tam ekran/sunum/rahatsız etme açıkken hiç.
    pub nudges: bool,
    pub nudge_every_min: u32,
    /// Bilgisayar ekranında pil (yalnız pili olan bilgisayarda görünür).
    pub battery: bool,
    /// Şarja takılınca/çıkınca ve pil azalınca çentik bildirimi.
    pub battery_alerts: bool,
    /// Şarj anı: kablo takılınca/çıkınca ve dolunca çentik kısa bir an yıldırım, yüzde ve saat olur (dizüstü).
    pub charge_moment: bool,
    /// Uyanık tut: AI çalışırken bilgisayar kendiliğinden uyumaz (`awake.rs`); iş bitince istek bırakılır.
    pub keep_awake: bool,
    /// Uyanık tut pildeyken de geçerli; %20'de ve Windows pil tasarrufunda devreden çıkar. Varsayılan kapalı: pildeyken ekranı da açık tutabilir.
    pub keep_awake_battery: bool,
    /// Yeni görünümde müzik kartı kapağın baskın rengini alır (kapak değişince bir kez hesaplanır).
    pub cover_tint: bool,
    /// Zamanlayıcıda odak döngüsü: 25 dk odak, 5 dk mola; dördüncü odaktan sonra 15 dk uzun mola.
    pub focus: bool,
    /// AI aracı plan modunda planını sunduğunda planı adada okuyup onaylama kartı.
    pub plan_review: bool,
    /// L1: plan limitine takılan AI aracı oturumu limit yenilenince: "off" (bir şey yapılmaz), "ask" (adada
    /// "Devam" sorulur), "auto" (kendiliğinden devam; sınırlı).
    pub limit_resume: String,
    /// AI aracı kullanım ve tahmini maliyet özeti (yerel kayıtlardan; yalnız panel açıkken okunur).
    pub usage: bool,
    /// Pazartesi geçen haftanın özetini çentikte bir kez gösterir.
    pub weekly_recap: bool,
    /// Adaya bırakılan dosyalar rafta durur, oradan başka uygulamaya sürüklenir (yalnız yolları tutulur).
    pub shelf: bool,
    /// AI ayrıntısından çalışan AI aracı oturumuna not: tur biterken ya da bir sonraki araç çağrısında iletilir.
    pub agent_notes: bool,
    /// AI ayrıntısında oturumun modeli ve tahmini bağlam doluluğu (oturumun kendi kaydından, yalnız ayrıntı açıkken).
    pub agent_context: bool,
    /// Aynı komut art arda hata verince "döngüde olabilir" uyarısı.
    pub loop_alert: bool,
    /// Mini adada yazma sahnesi (✎ ve kısayol): açık oturuma not/görev; bugünkü "Ajana not" buraya taşınır.
    pub write_scene: bool,
    /// Yazma sahnesinden yeni AI aracı görevi başlatma ve kapanmış oturuma devam (`--resume`).
    pub new_task: bool,
    /// Onay/soru kartında "Sonra ⌄": kart cevaplanmadan katlanır, simge çubuğunda hap kalır.
    pub fold_card: bool,
    /// AI ayrıntısında AI aracı plan limiti hapı (5 saatlik ve haftalık; AI aracı durum satırı köprüsünden).
    pub plan_limit: bool,
    /// "Onaya git" ve "Terminale git" kısayolları (Kısayollar'dan değişir). Yalnız Yeni görünümde kaydedilir.
    pub jump_keys: bool,
    /// F6 arama çubuğu (kısayol Kısayollar'dan): hesap, Başlat menüsü uygulamaları, Zodyvel ayarları, web araması;
    /// Tab ile Zody. Kapalıyken kısayol kaydedilmez, dizin taranmaz.
    pub quick_search: bool,
    /// Rafta dosyaya "AI aracına sor": yazma sahnesi o dosya ekli açılır (yazma sahnesi açıkken).
    pub shelf_ask: bool,
    /// Kaynaklar (ana anahtar): AI sekmesi Yeni görünümde "Kaynaklar" olur; Mail ve GitHub gibi AI dışı
    /// kaynaklar adada. Kapalıyken hiçbir kaynak ağa çıkmaz.
    pub sources: bool,
    /// Kaynak: Gmail (IMAP, uygulama şifresi Windows Kimlik Bilgisi Yöneticisi'nde).
    pub source_mail: bool,
    /// Kaynak: GitHub (klasik token Windows Kimlik Bilgisi Yöneticisi'nde; PR, CI, bildirimler).
    pub source_github: bool,
    /// GitHub kaynağında "Depolarım": bilgisayardaki depolarda commitlenmemiş değişiklikler, adadan commit ve
    /// push (onaylı). Yalnız istenince `git status` çalışır; yoklama yok.
    pub local_git: bool,
    /// Ada açılırken en son etkinlik olan bölüm (son ajan değişikliği, yeni mail/CI, çalan şarkı,
    /// dolan zamanlayıcı) seçilir; bekleyen onay her zaman önce gelir.
    pub recent_tab: bool,
    /// Üst çubukta Zody sekmesi: Zody'ye yazarak komut (kural tabanlı, eylem kaydından; model yok). Yalnız Yeni görünümde.
    pub zody_chat: bool,
    /// Faz 5 F4: Gün sekmesinde sabah notu (06:00–11:00 arası, şablondan; yapay zekâ yok).
    pub morning_note: bool,
    /// Faz 5 F2: dosya değiştiren tur bitince sonuç çentikte Uygula/Vazgeç'e kadar bekler (yalnız işaret).
    pub result_hold: bool,
    /// Faz 5 F3: site izleme (Ayarlar › Özellikler; adresler Settings::sites). Kapalıyken iş parçacığı yok.
    pub site_watch: bool,
    /// Faz 5 F5: rafa sürüklenen dosya bir oturumun adına bırakılınca yalnız yolu yazma sahnesine eklenir (Enter yok).
    pub file_drop: bool,
    /// G5: ada açıkken başka bir oturum bitince/hata verince 2 sn o oturumun adı ve rengi görünür.
    pub other_glance: bool,
    /// Kokpit "Dünden kalan" (agents/recall.rs): biten son turların adı, klasörü, son sözün başı, durumu ve zamanı
    /// `%LOCALAPPDATA%\Zodyvel\recall.json`'a yazılır. Kapatılınca dosya silinir.
    pub recall: bool,
    /// Karşılamada mini menü (Zody teması): üzerine gelince ilk ekran küçük Kaynaklar menüsü. Yalnız arayüz;
    /// arka planda hiçbir şey çalıştırmaz. Varsayılan kapalı.
    pub mini_menu: bool,
    /// L1: Müzik ayrıntısında senkron şarkı sözleri (lyrics.rs, LRCLIB). Varsayılan KAPALI: açıkken ağa yalnız
    /// şarkı adı, sanatçı ve süre gider; sözler bellekte kalır, diske yazılmaz.
    pub lyrics: bool,
    /// "Zody'ye sor" mini çubuğu (ask.rs): kısayolla ada açılmadan tek satır; hesap yerel, gerisi Zody sohbet yolu.
    /// Kapalıyken kısayol kaydedilmez, pencere kurulmaz (açıksa kapanır), adadaki köprü kodu yüklenmez.
    pub ask_bar: bool,
    /// Çember menü (cember/mod.rs): kısayolla imlecin yerinde açılır. Varsayılan KAPALI; kapalıyken kısayol, pencere ve
    /// iş parçacığı yok. Listesi ayar klasöründeki `ring.json`'dadır.
    pub ring_menu: bool,
    /// Su ve mola modülü: hedef su saatlerine yayılır; geride kalınca Zody en çok `water_every_min`'de bir hatırlatır
    /// (tam ekran/sunum ve rahatsız etme açıkken hiç); çentikte "İçtim" ile bardak sayılır (water.rs, DPAPI). Kapalıyken zamanlama
    /// yok, dosyaya dokunulmaz.
    pub water: bool,
    pub water_every_min: u32,
    /// Günlük hedef (bardak).
    pub water_goal: u32,
    /// Su saatleri (5–14 ve 18–24): hedef bu aralığa yayılır, dışında hatırlatma gelmez.
    pub water_from: u32,
    pub water_to: u32,
    /// Masaüstü widget'ları (widgets.rs, W1): tek şeffaf pencere masaüstü katmanında. Varsayılan KAPALI;
    /// kapalıyken pencere hiç kurulmaz (RAM yok), kapanınca yok edilir.
    pub widgets: bool,
    /// Widget çentiği (widgets/notch.rs): ekran kenarında hep görünen çıkıntı, üzerine gidince çekmece açılır. Kapalıyken
    /// çentik penceresi ve iş parçacığı yok; çekmece yalnız kısayolla açılır.
    pub widgets_edge: bool,
    /// Çentik ve çekmecenin kenarı: "right" ya da "left".
    pub notch_side: String,
    /// Çentiğin biçimi: "slim" (ince siyah çıkıntı) ya da "shortcuts" (simge ve sayılar).
    pub notch_style: String,
    /// Çentiğin ortasının yüksekliği, ekranın yüzdesi (0 üst). Çentik sürüklenince de yazılır.
    pub notch_y: f64,
    /// Hava durumu widget'ı (weather.rs, W6): Open-Meteo'ya giden tek bilinçli dış istek. Varsayılan KAPALI; açık
    /// olsa bile şehir elle yazılmadıkça istek yok. Konum API'si kullanılmaz; yalnız yuvarlanmış koordinat gider.
    pub widget_weather: bool,
    /// Seçilen yer ("Ankara, Türkiye"), `weather_set_city` yazar. Boşsa widget "şehir seç" der.
    pub weather_city: String,
    /// Yuvarlanmış (2 basamak) koordinat; arayüz doğrudan yazmaz.
    pub weather_lat: f64,
    pub weather_lon: f64,
    /// Hangi widget'lar, hangi sırayla (W7). Bilinmeyen kimlik atılır, tekrar tek olur; varsayılan göstergeler dışında hepsi.
    pub widget_list: Vec<String>,
    /// Masaüstündeki yerler ve boyutlar (19.12.2026). Yeri olmayan widget boş bir yere kendiliğinden konur; eski
    /// ayar dosyasında alan yoktur, o widget'lar böylece sağ üstten dizilir.
    pub widget_places: Vec<crate::widgets::Place>,
    /// Widget görünümü: "island" (sade, varsayılan), "black" (siyah) ya da "color" (her widget kendi renginde). Dock karoları da uyar.
    pub widget_look: String,
    /// Widget'ların yeri tektir: `true` masaüstünde sabit, `false` kenardaki çentikten açılan çekmecede. Masaüstü
    /// penceresi yalnız `true` iken kurulur.
    pub widgets_desktop: bool,
    /// Hep `widgets_desktop`'ın tersi (`sanitized` kurar; doğrudan yazmak bir şey değiştirmez). Kapalıyken kısayol,
    /// çentik ve çekmece penceresi yok.
    pub widgets_drawer: bool,
    /// Kenar çentiği nerede görünür: "everywhere" (bütün uygulamaların üstünde) ya da "desktop" (yalnız ekranda açık
    /// uygulama penceresi yokken). Tam ekranda ikisinde de gizli.
    pub drawer_scope: String,
    /// Çentikte ne açılır: "widgets" (widget çekmecesi), "ai" (AI geçişi) ya da "system" (işlemci, ekran kartı, bellek).
    /// Seçenekler `widgets::Kind`'da.
    /// Seçilenin modülü kapalıyken widget çekmecesi açılır, seçim saklanır. Kısayol hep widget çekmecesini açar.
    pub drawer_kind: String,
    /// AI geçişinde halkaların ortası: "zody" ya da "logo". Logosuz derlemede hep "zody" (`widgets::LOGO`).
    pub rail_face: String,
    /// AI geçişinde hangi halkalar, hangi sırayla (`widgets::AI_RINGS`).
    pub rail_ai: Vec<crate::widgets::Ring>,
    /// Bilgisayar görünümünde halkaların ortası: "icon" (simge, derece altta) ya da "temp" (derece ortada).
    pub rail_system_face: String,
    /// Bilgisayar görünümünde hangi halkalar, hangi sırayla (`widgets::SYSTEM_RINGS`).
    pub rail_system: Vec<crate::widgets::Ring>,
    /// Gösterge widget'larının halkalarının ortası: "icon" ya da "temp". Raydan bağımsızdır, masaüstü ve çekmece ortak.
    pub gauges_face: String,
    /// "Göstergeler" kartında hangi halkalar, hangi sırayla (`widgets::gauges`).
    pub gauges: Vec<crate::widgets::Ring>,
    /// Çekmecenin kendi widget listesi; masaüstününkinden bağımsızdır. Eski ayar dosyasında yoktur: ilk okumada
    /// masaüstü listesinden kopyalanır, sonra ikisi ayrı yaşar.
    pub drawer_list: Option<Vec<String>>,
    /// Çekmecedeki yer ve boyutlar (`screen` hep "drawer"; src/widgets/drawer-layout.ts).
    pub drawer_places: Vec<crate::widgets::Place>,
}

impl Default for Features {
    fn default() -> Self {
        Self {
            wait_alert: false,
            wait_alert_min: 10,
            done_summary: true,
            warm_notices: true,
            nudges: true,
            nudge_every_min: 60,
            battery: true,
            battery_alerts: true,
            charge_moment: true,
            keep_awake: true,
            keep_awake_battery: false,
            cover_tint: true,
            focus: true,
            plan_review: true,
            limit_resume: "ask".into(),
            usage: true,
            weekly_recap: false,
            shelf: true,
            agent_notes: true,
            agent_context: true,
            loop_alert: true,
            write_scene: true,
            new_task: true,
            fold_card: true,
            plan_limit: false,
            jump_keys: true,
            quick_search: false,
            shelf_ask: true,
            sources: false,
            source_mail: false,
            source_github: false,
            local_git: false,
            recent_tab: false,
            zody_chat: true,
            morning_note: true,
            result_hold: false,
            site_watch: false,
            file_drop: false,
            other_glance: true,
            recall: true,
            mini_menu: false,
            lyrics: false,
            ask_bar: true,
            ring_menu: false,
            water: true,
            water_every_min: 60,
            water_goal: 8,
            water_from: 9,
            water_to: 21,
            widgets: false,
            widgets_edge: true,
            notch_side: "right".into(),
            notch_style: "slim".into(),
            notch_y: 46.0,
            widget_weather: false,
            weather_city: String::new(),
            weather_lat: 0.0,
            weather_lon: 0.0,
            widget_list: WIDGET_IDS[..FIRST_WIDGETS].iter().map(|s| s.to_string()).collect(),
            widget_places: Vec::new(),
            widget_look: "island".into(),
            widgets_desktop: true,
            widgets_drawer: false,
            drawer_scope: "everywhere".into(),
            drawer_kind: "widgets".into(),
            rail_face: "zody".into(),
            rail_ai: crate::widgets::all_rings(&crate::widgets::AI_RINGS),
            rail_system_face: "icon".into(),
            rail_system: crate::widgets::all_rings(&crate::widgets::SYSTEM_RINGS),
            gauges_face: "icon".into(),
            gauges: crate::widgets::gauges(),
            drawer_list: None,
            drawer_places: Vec::new(),
        }
    }
}

const WAIT_ALERT_MIN: [u32; 3] = [5, 10, 20];
/// Z8: dürtme aralığı (dk); en sık saatte bir.
const NUDGE_EVERY_MIN: [u32; 3] = [60, 120, 240];
/// Su ve mola hatırlatma aralığı (dk); dürtmeler gibi en sık saatte bir.
const WATER_EVERY_MIN: [u32; 3] = [60, 90, 120];

/// Yerel Git'in bakacağı klasörler (Ayarlar › Kaynaklar › GitHub). Klasör depo ise kendisi, değilse 2 kat
/// altındaki depolar. Yalnız yol tutulur.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct GitPrefs {
    pub folders: Vec<String>,
}

/// En çok bu kadar klasör.
const MAX_GIT_FOLDERS: usize = 20;

/// Tema (vurgu rengi), ada zemini ve görünüm; değerler src/lib/theme.ts ile aynı.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Appearance {
    pub theme: String,
    pub surface: String,
    /// Faz 2a'dan (K2) beri tek görünüm var: her zaman "new". Eski dosyalarla uyum için alan duruyor.
    pub look: String,
    /// Eski görünüm sorusu kalktı; her zaman true.
    pub look_asked: bool,
    /// Tema = düzen (Faz 2b, K1): "zody" (üzerine gelince mini AI), "clock" (Saat ana ekranı), "cockpit" (AI oturumları
    /// önde; sayfa sırası src/lib/groups.ts) "tabs" (Sekmeler, varsayılan), "sade" (Sekmeler'in küçük hâli)
    /// ya da "pixel" (Sekmeler düzeni, piksel çizim). Bilinmeyen değer "tabs" olur.
    pub layout: String,
    /// Piksel temasının rengi (Görünüm › Renk): `PIXEL_TONES`. Yalnız o temada etkili; yoksa ya da bilinmiyorsa "silver".
    pub pixel_tone: String,
    /// Çember menünün teması (Ayarlar › Çember menü): `RING_THEMES`. "same" Zodyvel'in temasını izler.
    pub ring_theme: String,
    /// Kokpit selamındaki ad (K2); boş: yalnız selam. Kırpılır, en çok MAX_NAME karakter.
    pub name: String,
    /// Ada zemini (Görünüm › Ada zemini): `true` buzlu cam, `false` düz. Şimdilik yalnız camı olan temada
    /// (Sekmeler) etkili; eski dosyalarda yok, varsayılan cam.
    pub glass: bool,
    /// Sekmeler geçişi yapıldı mı (17.12.2026): güncellemeden sonraki ilk açılışta herkes bir kez Sekmeler'e
    /// alınır (`Settings::migrate_tabs`), sonraki seçim korunur. Eski dosyada yok: `false` (alan düzeyi varsayılan);
    /// yeni kurulumda `true` (zaten Sekmeler).
    #[serde(default)]
    pub tabs_migrated: bool,
    /// Sekmeler teması › Açılış ekranı (Görünüm): "ai" AI Yöneticisi (varsayılan, eski davranış) ya da "welcome"
    /// Karşılama Ekranı. Yalnız Sekmeler'de etkili; bilinmeyen değer "ai" olur.
    pub tabs_home: String,
    /// Tatlı Zody'ler: her AI ve servis kendi karakteriyle çizilir (src/mascot/characters.ts). Kapalıyken (varsayılan,
    /// eski dosyada da) bugünkü Zody görünür.
    pub cute_zody: bool,
    /// Karşılama Ekranı'nın parçaları (src/lib/home.ts): seçili diziliş ve iki dizilişin parçaları, sırayla.
    #[serde(default)]
    pub home: HomePrefs,
}

/// src/ring/types.ts `RingThemeId` ve "same".
const RING_THEMES: [&str; 3] = ["same", "kara", "piksel"];

/// Karşılama Ekranı'nda seçilebilen parçalar; kimlikler src/lib/home.ts ile aynı.
const HOME_PIECES: [&str; 6] = ["music", "day", "weather", "water", "ai", "limit"];
/// Bir dizilişte en çok bu kadar parça.
const HOME_MAX: usize = 4;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct HomePrefs {
    /// "daily" (Günlük) ya da "work" (İş).
    pub preset: String,
    pub daily: Vec<String>,
    pub work: Vec<String>,
}

impl Default for HomePrefs {
    fn default() -> Self {
        let list = |ids: [&str; 4]| ids.map(String::from).to_vec();
        Self { preset: "daily".into(), daily: list(["music", "day", "weather", "water"]), work: list(["ai", "day", "limit", "music"]) }
    }
}

impl HomePrefs {
    /// Bilinmeyen ve yinelenen parçalar atılır, en çok `HOME_MAX` kalır. Boş liste geçerlidir (kullanıcı boşalttı).
    fn sanitize(&mut self) {
        if !matches!(self.preset.as_str(), "daily" | "work") {
            self.preset = "daily".into();
        }
        for list in [&mut self.daily, &mut self.work] {
            let mut seen = Vec::with_capacity(HOME_MAX);
            for id in list.drain(..) {
                if seen.len() < HOME_MAX && HOME_PIECES.contains(&id.as_str()) && !seen.contains(&id) {
                    seen.push(id);
                }
            }
            *list = seen;
        }
    }
}

/// Selamdaki adın en uzun hâli (karakter).
pub const MAX_NAME: usize = 24;

impl Default for Appearance {
    fn default() -> Self {
        Self { theme: "gece".into(), surface: "siyah".into(), look: "new".into(), look_asked: true, layout: "tabs".into(), name: String::new(), glass: true, tabs_migrated: true, tabs_home: "ai".into(), cute_zody: false, home: HomePrefs::default(), pixel_tone: PIXEL_TONES[0].into(), ring_theme: RING_THEMES[0].into() }
    }
}


/// Saat ana ekranının kartları (Faz 3); kimlikler src/lib/clock-cards.ts ile aynı.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct ClockPrefs {
    /// Seçilen kartlar, gösterim sırasıyla (en çok MAX_CLOCK_CARDS, tekrar yok).
    pub cards: Vec<String>,
    /// Büyük saat görünsün mü; kapalıysa kartlar bütün genişliği kullanır.
    pub show_time: bool,
    /// Not kartının metni (en çok MAX_NOTE karakter).
    pub note: String,
}

impl Default for ClockPrefs {
    fn default() -> Self {
        Self { cards: ["music", "ai", "agenda", "shelf"].map(String::from).to_vec(), show_time: true, note: String::new() }
    }
}

pub const CLOCK_CARDS: [&str; 8] = ["music", "meter", "ai", "agenda", "mail", "shelf", "note", "pc"];
pub const MAX_CLOCK_CARDS: usize = 6;
pub const MAX_NOTE: usize = 280;

impl ClockPrefs {
    fn sanitize(&mut self) {
        let mut seen: Vec<String> = Vec::new();
        for card in self.cards.drain(..) {
            if CLOCK_CARDS.contains(&card.as_str()) && !seen.contains(&card) && seen.len() < MAX_CLOCK_CARDS {
                seen.push(card);
            }
        }
        self.cards = seen;
        self.note = self.note.trim().chars().take(MAX_NOTE).collect();
    }
}

/// Canlı çentik (Faz 4, Ayarlar › Bildirimler › Çentik); alanlar src/lib/types.ts NotchPrefs ile aynı.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct NotchPrefs {
    /// Süren etkinlikler (Zodymetre, AI çalışıyor, müzik) ada kapalıyken çentikte kalıcı görünür.
    pub live: bool,
    /// Fare gelince: "peek" ara boy, "open" ilgili sekme, "click" yalnız tıklayınca, "mini" mini pencere (Faz 9).
    pub hover: String,
    pub timer: bool,
    /// Açık mod (Faz 5a).
    pub mode: bool,
    pub ai: bool,
    pub music: bool,
    /// "Mini pencere" kipinde hangi haplar mini pencere açar (Faz 9); kapalı olan ara boyda kalır.
    pub mini_ai: bool,
    pub mini_music: bool,
    pub mini_timer: bool,
    /// Minimal mod (4.12.2026): çentik yalnız Zody; gözler durumu, yanlarda müzik ve sayaç çentiği.
    pub minimal: bool,
}

impl Default for NotchPrefs {
    fn default() -> Self {
        Self { live: true, hover: "peek".into(), timer: true, mode: true, ai: true, music: true, mini_ai: true, mini_music: true, mini_timer: true, minimal: false }
    }
}

impl NotchPrefs {
    fn sanitize(&mut self) {
        if !matches!(self.hover.as_str(), "peek" | "open" | "click" | "mini") {
            self.hover = Self::default().hover;
        }
    }
}

const THEMES: [&str; 6] = ["gece", "okyanus", "gunbatimi", "orman", "gul", "grafit"];
/// src/lib/pixel.ts `PIXEL_TONES` ile aynı; ilki varsayılan.
const PIXEL_TONES: [&str; 3] = ["silver", "candy", "winter"];
const SURFACES: [&str; 3] = ["siyah", "grafit", "lacivert"];

/// Genel kısayollar ("Ctrl+Alt+Z" biçiminde; boş: kapalı).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Shortcuts {
    pub toggle: String,
    pub approve: String,
    pub deny: String,
    /// Tüm sesleri kapat/aç (her zaman kayıtlı).
    pub mute: String,
    /// Yazma sahnesini aç (her zaman kayıtlı; Özellikler → Yazma sahnesi kapalıyken kaydedilmez).
    pub write: String,
    /// Bekleyen onay kartını aç (katlanmışsa açar). Özellikler → Onaya/terminale git kısayolları.
    pub approval: String,
    /// Dikkat isteyen oturumun penceresini öne getir. Aynı özellik anahtarına bağlı.
    pub terminal: String,
    /// Acil durdurma (her zaman kayıtlı): bekleyen kartları siler, beyin isteğini iptal eder, seviyeyi bu oturum için Kapalı yapar.
    pub stop: String,
    /// Arama çubuğunu aç (Özellikler → Arama çubuğu kapalıyken kaydedilmez). Alt+Space/Win+Space önerilmez.
    pub search: String,
    /// Z5: üst barda sıradaki sekme (Shift ile önceki). Yalnız ada açıkken kaydedilir.
    pub tabs: String,
    /// "Zody'ye sor" çubuğu (Özellikler kapalıyken kaydedilmez).
    pub ask: String,
    /// Masaüstü widget çekmecesi (modül kapalıyken kaydedilmez).
    pub widgets: String,
    /// Çember menü (özellik kapalıyken kaydedilmez). Ctrl+Alt+Q olmaz: Türkçe Q klavyede AltGr+Q `@` yazar.
    pub ring: String,
    /// Adada profil şeridi (profiles.rs).
    pub profiles: String,
}

impl Default for Shortcuts {
    fn default() -> Self {
        Self {
            toggle: "Ctrl+Alt+Z".into(),
            approve: "Ctrl+Alt+Enter".into(),
            deny: "Ctrl+Alt+Backspace".into(),
            mute: "Ctrl+Alt+M".into(),
            write: "Ctrl+Alt+Y".into(),
            approval: "Ctrl+Alt+O".into(),
            terminal: "Ctrl+Alt+T".into(),
            stop: "Ctrl+Alt+X".into(),
            search: "Ctrl+Shift+Space".into(),
            tabs: "Ctrl+Tab".into(),
            ask: "Ctrl+Alt+A".into(),
            widgets: "Ctrl+Alt+W".into(),
            ring: "Alt+Q".into(),
            profiles: "Ctrl+Alt+P".into(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub version: u32,
    /// Arayüz dili (lang.rs): "auto" ya da dil kimliği. Alanı olmayan eski dosya Türkçe kalır.
    pub language: String,
    pub modules: Modules,
    pub island: IslandPrefs,
    pub sounds: Sounds,
    pub appearance: Appearance,
    pub shortcuts: Shortcuts,
    pub features: Features,
    pub git: GitPrefs,
    /// Sekme çubuğundaki uygulama kısayolları (apps.rs).
    pub apps: Vec<crate::apps::AppShortcut>,
    /// Saat ana ekranı: kartlar, büyük saat, not (Faz 3).
    pub clock: ClockPrefs,
    /// Canlı çentik: kalıcılık, fare davranışı, hangi etkinlikler (Faz 4).
    pub notch: NotchPrefs,
    /// Windows bildirimleri Ada'da: varsayılan kapalı, uygulamalar tek tek seçilir (win_notes.rs).
    pub win_notes: crate::win_notes::WinNotePrefs,
    /// Adada Discord ve WhatsApp mesaj kartları: varsayılan kapalı (win_notes.rs).
    pub messages: crate::win_notes::MessagePrefs,
    /// Adada Discord ve WhatsApp aramaları: varsayılan kapalı (calls).
    pub calls: crate::calls::CallPrefs,
    /// Zody asistanı ayarları (Faz 12).
    pub brain: BrainPrefs,
    /// Telefon ↔ bilgisayar dosya aktarımı (G8a).
    pub phone_files: PhoneFiles,
    /// İzlenen siteler (Faz 5 F3, en çok 5 adres; yalnız `features.site_watch` açıkken yoklanır).
    pub sites: SitesPrefs,
    /// Z7: iki hesabın limit kartları (adlar, 2. hesabın klasörü).
    pub limits: LimitPrefs,
    /// Başlat menüsü (start/mod.rs): varsayılan kapalı; kapalıyken kanca, pencere ve iş parçacığı yok.
    pub start: crate::start::StartPrefs,
}

/// Z7: iki AI aracı hesabının limit kartları. 1. kart varsayılan AI aracı klasörü; 2. kart `second_dir`
/// (`*_CONFIG_DIR` ile ayrı klasörde giriş yapılan hesap), boşsa en son görülen diğer hesap. Ad ve yol
/// dışında bir şey tutulmaz (e-posta, token yok).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct LimitPrefs {
    /// Kart adları ("İş", "Kişisel"); boşsa "1. hesap", "2. hesap".
    pub first: String,
    pub second: String,
    pub second_dir: String,
}

/// Site izleme adresleri (sites.rs). Yalnız adres tutulur.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct SitesPrefs {
    pub urls: Vec<String>,
}

/// Telefon dosya aktarımı (G8a). Modül kapalıyken hiçbir şey çalışmaz; bu yalnız boyut sınırıdır.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct PhoneFiles {
    /// Tek dosyanın en büyük boyutu (MB). Varsayılan 200 (karar); 1–4096 arası uygulanır.
    pub max_mb: u32,
}

impl Default for PhoneFiles {
    fn default() -> Self {
        Self { max_mb: 200 }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 1,
            language: "tr".into(),
            modules: Modules::default(),
            island: IslandPrefs::default(),
            sounds: Sounds::default(),
            appearance: Appearance::default(),
            shortcuts: Shortcuts::default(),
            features: Features::default(),
            git: GitPrefs::default(),
            apps: Vec::new(),
            clock: ClockPrefs::default(),
            notch: NotchPrefs::default(),
            win_notes: crate::win_notes::WinNotePrefs::default(),
            messages: crate::win_notes::MessagePrefs::default(),
            calls: crate::calls::CallPrefs::default(),
            brain: BrainPrefs::default(),
            phone_files: PhoneFiles::default(),
            sites: SitesPrefs::default(),
            limits: LimitPrefs::default(),
            start: crate::start::StartPrefs::default(),
        }
    }
}

impl Settings {
    /// Mikrofon izleyicisinin tüketicileri (privacy.rs).
    pub fn privacy_wants(&self) -> crate::privacy::Wants {
        crate::privacy::Wants { dot: self.island.privacy_dot, calls: self.calls.wanted() }
    }

    /// Hiç ayar dosyası yokken (yeni kurulum). Görünüm tek (K2), varsayılanla aynı; dil Windows'unkidir.
    fn fresh() -> Self {
        Self { language: "auto".into(), ..Self::default() }
    }

    /// Bir kerelik Sekmeler geçişi (17.12.2026): eski dosyada `tabs_migrated` yoksa tema ne olursa olsun
    /// Sekmeler olur ve bayrak kalkar. `true` dönerse çağıran dosyayı hemen yazar (bir daha geçilmesin).
    fn migrate_tabs(&mut self) -> bool {
        if self.appearance.tabs_migrated {
            return false;
        }
        self.appearance.layout = "tabs".into();
        self.appearance.tabs_migrated = true;
        true
    }

    /// AI çalışırken bilgisayar uyanık tutulacak mı (ajan modülü kapalıyken çalışan oturum bilinmez).
    pub fn awake_wanted(&self) -> bool {
        self.modules.agents && self.features.keep_awake
    }

    /// Pil okunacak mı: Bilgisayar ekranındaki pil (modül açıksa), pil bildirimleri, şarj anı ya da uyanık tutma.
    pub fn power_wanted(&self) -> bool {
        (self.modules.system && self.features.battery) || self.features.battery_alerts || self.features.charge_moment || self.awake_wanted()
    }

    /// Kaydedilecek kısayollar: kapalı özelliğin kısayolu (yazma sahnesi, onaya/terminale git) tuş çalmaz.
    pub fn active_shortcuts(&self) -> Shortcuts {
        let mut keys = self.shortcuts.clone();
        if !self.features.write_scene {
            keys.write.clear();
        }
        if !self.features.jump_keys {
            keys.approval.clear();
            keys.terminal.clear();
        }
        if !self.features.quick_search {
            keys.search.clear();
        }
        if !self.features.ask_bar {
            keys.ask.clear();
        }
        if !(self.features.widgets && self.features.widgets_drawer) {
            keys.widgets.clear();
        }
        if !self.features.ring_menu {
            keys.ring.clear();
        }
        keys
    }

    pub(crate) fn sanitized(mut self) -> Self {
        self.version = 1;
        if !crate::lang::valid(&self.language) {
            self.language = "tr".into();
        }
        self.modules.phone &= crate::phone::AVAILABLE;
        self.modules.todos = Some(self.modules.todos_on());
        self.modules.meters = Some(self.modules.meters_on());
        self.fill_widget_flags();
        self.island.hover_delay_ms = self.island.hover_delay_ms.clamp(60, 800);
        if !matches!(self.island.hover.as_str(), "auto" | "ai" | "last") {
            self.island.hover = "auto".into();
        }
        if !matches!(self.island.reveal.as_str(), "hover" | "click") {
            self.island.reveal = "hover".into();
        }
        if !matches!(self.island.motion.as_str(), "full" | "less" | "off") {
            self.island.motion = "full".into();
        }
        if self.island.reduce_motion && self.island.motion == "full" {
            self.island.motion = "off".into();
        }
        self.island.reduce_motion = self.island.motion == "off";
        if !crate::display::Mode::NAMES.contains(&self.island.screen.as_str()) {
            self.island.screen = "primary".into();
        }
        self.island.screen_id = self.island.screen_id.trim().chars().take(64).collect();
        self.island.last_seen_version = self.island.last_seen_version.trim().chars().take(32).collect();
        self.island.size = crate::display::clamp_size(self.island.size);
        self.island.greet_day = clean_day(&self.island.greet_day);
        if !["", "due", "done"].contains(&self.island.winter_ask.as_str()) {
            self.island.winter_ask = "done".into();
        }
        let mut rows: Vec<String> = Vec::new();
        for row in std::mem::take(&mut self.island.setup) {
            if SETUP_ROWS.contains(&row.as_str()) && !rows.contains(&row) {
                rows.push(row);
            }
        }
        self.island.setup = rows;
        if self.island.setup.len() == SETUP_ROWS.len() {
            self.island.setup_pending = false;
        }
        if !PACKS.contains(&self.sounds.pack.as_str()) {
            self.sounds.pack = Sounds::default().pack;
        }
        self.sounds.custom.retain(|cue, _| Cue::parse(cue).is_some());
        for name in self.sounds.custom.values_mut() {
            *name = name.trim().chars().take(80).collect();
        }
        let defaults = Appearance::default();
        if !THEMES.contains(&self.appearance.theme.as_str()) {
            self.appearance.theme = defaults.theme;
        }
        if !SURFACES.contains(&self.appearance.surface.as_str()) {
            self.appearance.surface = defaults.surface;
        }
        // Eski "Klasik" görünüm kalktı (K2): kim ne seçmiş olursa olsun tek görünüm.
        self.appearance.look = defaults.look;
        self.appearance.look_asked = true;
        if !matches!(self.appearance.tabs_home.as_str(), "ai" | "welcome") {
            self.appearance.tabs_home = "ai".into();
        }
        self.appearance.home.sanitize();
        if !matches!(self.appearance.layout.as_str(), "zody" | "clock" | "cockpit" | "tabs" | "sade" | "pixel") {
            self.appearance.layout = defaults.layout;
        }
        if !PIXEL_TONES.contains(&self.appearance.pixel_tone.as_str()) {
            self.appearance.pixel_tone = defaults.pixel_tone;
        }
        if !RING_THEMES.contains(&self.appearance.ring_theme.as_str()) {
            self.appearance.ring_theme = defaults.ring_theme;
        }
        let name: String = self.appearance.name.chars().filter(|c| !c.is_control()).collect();
        self.appearance.name = name.trim().chars().take(MAX_NAME).collect::<String>().trim_end().to_string();
        self.apps = crate::apps::sanitize(std::mem::take(&mut self.apps));
        self.clock.sanitize();
        self.notch.sanitize();
        self.win_notes.sanitize();
        self.start.sanitize();
        self.sites.urls = crate::sites::clean(std::mem::take(&mut self.sites.urls));
        self.limits.first = self.limits.first.trim().chars().take(24).collect();
        self.limits.second = self.limits.second.trim().chars().take(24).collect();
        self.limits.second_dir = self.limits.second_dir.trim().chars().filter(|c| !c.is_control()).take(400).collect();
        if !matches!(self.brain.model.as_str(), "auto" | "fast" | "long") {
            self.brain.model = "auto".into();
        }
        if crate::actions::spec::Erisim::parse(&self.brain.access).is_none() {
            self.brain.access = "closed".into();
        }
        self.brain.allowed_folders = crate::actions::ops::izinli_klasorleri_ayikla(std::mem::take(&mut self.brain.allowed_folders));
        if !NUDGE_EVERY_MIN.contains(&self.features.nudge_every_min) {
            self.features.nudge_every_min = Features::default().nudge_every_min;
        }
        if !WATER_EVERY_MIN.contains(&self.features.water_every_min) {
            self.features.water_every_min = Features::default().water_every_min;
        }
        self.features.water_goal = self.features.water_goal.clamp(4, 16);
        self.features.water_from = self.features.water_from.clamp(5, 14);
        self.features.water_to = self.features.water_to.clamp(18, 24);
        // W6: yer adı temizlenir, koordinat aralığa çekilip yuvarlanır; yer yoksa koordinat da sıfırlanır.
        self.features.weather_city = crate::weather::clean_city(&self.features.weather_city);
        let finite = self.features.weather_lat.is_finite() && self.features.weather_lon.is_finite();
        if self.features.weather_city.is_empty() || !finite {
            self.features.weather_city.clear();
            self.features.weather_lat = 0.0;
            self.features.weather_lon = 0.0;
        } else {
            self.features.weather_lat = (self.features.weather_lat.clamp(-90.0, 90.0) * 100.0).round() / 100.0;
            self.features.weather_lon = (self.features.weather_lon.clamp(-180.0, 180.0) * 100.0).round() / 100.0;
        }
        // W7: widget listesi yalnız bilinen kimlikler, her biri en çok bir kez (kullanıcı sırası korunur).
        let known = |list: Vec<String>| {
            let mut seen: Vec<String> = Vec::new();
            for id in list {
                if WIDGET_IDS.contains(&id.as_str()) && !seen.contains(&id) {
                    seen.push(id);
                }
            }
            seen
        };
        self.features.widget_list = known(std::mem::take(&mut self.features.widget_list));
        let drawer = self.features.drawer_list.take().unwrap_or_else(|| self.features.widget_list.clone());
        self.features.drawer_list = Some(known(drawer));
        self.features.widget_places = crate::widgets::clean_places(std::mem::take(&mut self.features.widget_places));
        self.features.drawer_places = crate::widgets::clean_places(std::mem::take(&mut self.features.drawer_places));
        // Yer tektir. Eski ayarda ikisi de açık olabilir: masaüstü kalır.
        self.features.widgets_drawer = !self.features.widgets_desktop;
        if !matches!(self.features.widget_look.as_str(), "island" | "black" | "color") {
            self.features.widget_look = Features::default().widget_look;
        }
        if !matches!(self.features.drawer_scope.as_str(), "everywhere" | "desktop") {
            self.features.drawer_scope = Features::default().drawer_scope;
        }
        if crate::widgets::Kind::parse(&self.features.drawer_kind).is_none() {
            self.features.drawer_kind = Features::default().drawer_kind;
        }
        if !(crate::widgets::LOGO && self.features.rail_face == "logo") {
            self.features.rail_face = Features::default().rail_face;
        }
        if !matches!(self.features.rail_system_face.as_str(), "icon" | "temp") {
            self.features.rail_system_face = Features::default().rail_system_face;
        }
        if !matches!(self.features.gauges_face.as_str(), "icon" | "temp") {
            self.features.gauges_face = Features::default().gauges_face;
        }
        self.features.gauges = crate::widgets::clean_gauges(std::mem::take(&mut self.features.gauges));
        self.features.rail_ai = crate::widgets::clean_rings(std::mem::take(&mut self.features.rail_ai), &crate::widgets::AI_RINGS);
        self.features.rail_system = crate::widgets::clean_rings(std::mem::take(&mut self.features.rail_system), &crate::widgets::SYSTEM_RINGS);
        if !matches!(self.features.notch_side.as_str(), "right" | "left") {
            self.features.notch_side = Features::default().notch_side;
        }
        if !matches!(self.features.notch_style.as_str(), "slim" | "shortcuts") {
            self.features.notch_style = Features::default().notch_style;
        }
        let y = self.features.notch_y;
        self.features.notch_y = if y.is_finite() { y.clamp(0.0, 100.0) } else { Features::default().notch_y };
        if !matches!(self.features.limit_resume.as_str(), "off" | "ask" | "auto") {
            self.features.limit_resume = Features::default().limit_resume;
        }
        // T1: kimlikler kısa düz metin; aynı kimlik bir kez, en çok 32 tane.
        for list in [&mut self.modules.ai_restore, &mut self.modules.order] {
            let mut seen = std::collections::HashSet::new();
            list.retain(|id| id.len() <= 24 && id.chars().all(|c| c.is_ascii_alphanumeric()) && seen.insert(id.clone()));
            list.truncate(32);
        }
        // "AI kullanmıyorum" açıkken AI modülleri elle ya da eski bir yazımla açılamaz.
        if self.modules.no_ai {
            self.modules.agents = false;
            self.modules.brain = false;
            self.features.zody_chat = false;
            self.features.usage = false;
        }
        if !WAIT_ALERT_MIN.contains(&self.features.wait_alert_min) {
            self.features.wait_alert_min = Features::default().wait_alert_min;
        }
        let mut seen = std::collections::BTreeSet::new();
        self.git.folders = std::mem::take(&mut self.git.folders)
            .iter()
            .filter_map(|f| crate::localgit::core::clean_folder(f))
            .filter(|f| seen.insert(f.to_lowercase()))
            .take(MAX_GIT_FOLDERS)
            .collect();
        let keys = &mut self.shortcuts;
        keys.toggle = shortcuts::normalize(&keys.toggle);
        keys.approve = shortcuts::normalize(&keys.approve);
        keys.deny = shortcuts::normalize(&keys.deny);
        keys.mute = shortcuts::normalize(&keys.mute);
        keys.write = shortcuts::normalize(&keys.write);
        keys.approval = shortcuts::normalize(&keys.approval);
        keys.terminal = shortcuts::normalize(&keys.terminal);
        keys.stop = shortcuts::normalize(&keys.stop);
        // Aynı birleşim iki işe atanamaz; sonraki kapatılır.
        if !keys.approve.is_empty() && keys.approve == keys.toggle {
            keys.approve.clear();
        }
        if !keys.deny.is_empty() && (keys.deny == keys.toggle || keys.deny == keys.approve) {
            keys.deny.clear();
        }
        if !keys.mute.is_empty() && [&keys.toggle, &keys.approve, &keys.deny].contains(&&keys.mute) {
            keys.mute.clear();
        }
        if !keys.write.is_empty() && [&keys.toggle, &keys.approve, &keys.deny, &keys.mute].contains(&&keys.write) {
            keys.write.clear();
        }
        if !keys.approval.is_empty() && [&keys.toggle, &keys.approve, &keys.deny, &keys.mute, &keys.write].contains(&&keys.approval) {
            keys.approval.clear();
        }
        if !keys.terminal.is_empty()
            && [&keys.toggle, &keys.approve, &keys.deny, &keys.mute, &keys.write, &keys.approval].contains(&&keys.terminal)
        {
            keys.terminal.clear();
        }
        if !keys.stop.is_empty()
            && [&keys.toggle, &keys.approve, &keys.deny, &keys.mute, &keys.write, &keys.approval, &keys.terminal].contains(&&keys.stop)
        {
            keys.stop.clear();
        }
        keys.search = shortcuts::normalize(&keys.search);
        if !keys.search.is_empty()
            && [&keys.toggle, &keys.approve, &keys.deny, &keys.mute, &keys.write, &keys.approval, &keys.terminal, &keys.stop].contains(&&keys.search)
        {
            keys.search.clear();
        }
        keys.tabs = shortcuts::normalize(&keys.tabs);
        if !keys.tabs.is_empty()
            && [&keys.toggle, &keys.approve, &keys.deny, &keys.mute, &keys.write, &keys.approval, &keys.terminal, &keys.stop, &keys.search]
                .contains(&&keys.tabs)
        {
            keys.tabs.clear();
        }
        keys.ask = shortcuts::normalize(&keys.ask);
        if !keys.ask.is_empty()
            && [&keys.toggle, &keys.approve, &keys.deny, &keys.mute, &keys.write, &keys.approval, &keys.terminal, &keys.stop, &keys.search, &keys.tabs]
                .contains(&&keys.ask)
        {
            keys.ask.clear();
        }
        keys.widgets = shortcuts::normalize(&keys.widgets);
        if !keys.widgets.is_empty()
            && [&keys.toggle, &keys.approve, &keys.deny, &keys.mute, &keys.write, &keys.approval, &keys.terminal, &keys.stop, &keys.search, &keys.tabs, &keys.ask]
                .contains(&&keys.widgets)
        {
            keys.widgets.clear();
        }
        keys.ring = shortcuts::normalize(&keys.ring);
        if !keys.ring.is_empty()
            && [
                &keys.toggle, &keys.approve, &keys.deny, &keys.mute, &keys.write, &keys.approval, &keys.terminal, &keys.stop, &keys.search, &keys.tabs, &keys.ask,
                &keys.widgets,
            ]
            .contains(&&keys.ring)
        {
            keys.ring.clear();
        }
        keys.profiles = shortcuts::normalize(&keys.profiles);
        if [
            &keys.toggle, &keys.approve, &keys.deny, &keys.mute, &keys.write, &keys.approval, &keys.terminal, &keys.stop, &keys.search, &keys.tabs, &keys.ask,
            &keys.widgets, &keys.ring,
        ]
        .contains(&&keys.profiles)
        {
            keys.profiles.clear();
        }
        self
    }
}

pub struct Store {
    path: PathBuf,
    current: Mutex<Settings>,
    /// Oku-değiştir-yaz tek sırada: arayüz yaması, tepsi, sustur kısayolu, erişim seviyesi aynı anda
    /// yazsa da biri diğerini ezmez (derin analiz 1-H1-01). `current` yalnız kısa okuma için.
    write: Mutex<()>,
}

pub fn init(app: &AppHandle) -> tauri::Result<Settings> {
    let path = app.path().app_config_dir()?.join("settings.json");
    let mut current = load(&path).sanitized();
    if current.migrate_tabs() && let Err(e) = save(&path, &current) {
        crate::debuglog::line(format!("Sekmeler geçişi kaydedilemedi: {e}"));
    }
    crate::lang::set(&current.language);
    if let Some(dir) = path.parent() {
        app.manage(crate::profiles::open(dir, &mut current, |s| save(&path, s)));
    }
    app.manage(Store { path, current: Mutex::new(current.clone()), write: Mutex::new(()) });
    Ok(current)
}

/// Son sağlam ayar dosyasının kopyası (her açılışta, okunabilen dosyadan).
const BACKUP: &str = "settings.yedek.json";
/// Okunamayan dosyadan en çok bu kadar kopya saklanır (`settings.bozuk-1.json`…).
const MAX_BAD: u32 = 5;

/// Ayar dosyasını okur. Dosya yoksa yeni kurulum. Bozuksa üstüne yazılmadan önce kenara alınır ve son sağlam
/// kopya yüklenir; o da yoksa varsayılanlar.
fn load(path: &Path) -> Settings {
    let backup = path.with_file_name(BACKUP);
    match read_patiently(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Settings::fresh(),
        Err(e) => crate::debuglog::line(format!("Ayar dosyası okunamadı: {:?}", e.kind())),
        Ok(bytes) => match serde_json::from_slice::<Settings>(&bytes) {
            Ok(settings) => {
                if fs::read(&backup).ok().as_deref() != Some(&bytes[..]) && let Err(e) = write_whole(&backup, &bytes) {
                    crate::debuglog::line(format!("Ayar yedeği yazılamadı: {:?}", e.kind()));
                }
                return settings;
            }
            Err(e) => crate::debuglog::line(format!("Ayar dosyası bozuk (satır {}, sütun {})", e.line(), e.column())),
        },
    }
    set_aside(path, "settings");
    let saved = fs::read(&backup).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok());
    crate::debuglog::line(if saved.is_some() { "Ayarlar son sağlam kopyadan yüklendi" } else { "Sağlam ayar kopyası yok; varsayılanlar yüklendi" });
    saved.unwrap_or_default()
}

/// Dosya o an başka bir programca (virüs tarayıcısı, eşitleme) tutuluyorsa bozuk sayılmasın diye kısa süre dener.
pub(crate) fn read_patiently(path: &Path) -> std::io::Result<Vec<u8>> {
    for _ in 0..4 {
        match fs::read(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => std::thread::sleep(std::time::Duration::from_millis(50)),
            done => return done,
        }
    }
    fs::read(path)
}

/// Okunamayan dosyayı yanına kopyalar (olmazsa taşır): sonraki kayıt onu ezse de içeriği kurtarılabilir. `stem`:
/// dosyanın uzantısız adı.
pub(crate) fn set_aside(path: &Path, stem: &str) {
    let slot = |n: u32| path.with_file_name(format!("{stem}.bozuk-{n}.json"));
    let to = (1..MAX_BAD).map(slot).find(|p| !p.exists()).unwrap_or_else(|| slot(MAX_BAD));
    if fs::copy(path, &to).is_err() && let Err(e) = fs::rename(path, &to) {
        crate::debuglog::line(format!("Bozuk ayar dosyası kenara alınamadı: {:?}", e.kind()));
    }
}

fn save(path: &Path, settings: &Settings) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    write_whole(path, &serde_json::to_vec_pretty(settings)?)
}

/// Önce geçici dosyaya yaz, sonra yer değiştir: yarım kalmış dosya oluşmaz.
pub(crate) fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)
}

/// Geçerli ayarlar (Rust'ta karar verenler için: sesler).
pub fn current(app: &AppHandle) -> Settings {
    app.try_state::<Store>().map(|store| store.current.lock().unwrap_or_else(|p| p.into_inner()).clone()).unwrap_or_default()
}

/// Ayar klasörü (kullanıcının yüklediği sesler burada durur).
pub fn data_dir(app: &AppHandle) -> Option<PathBuf> {
    app.try_state::<Store>().and_then(|store| store.path.parent().map(PathBuf::from))
}

/// Geçerli ayarları değiştirip kaydeder ve her yere yayar (arayüz dışından: sustur kısayolu, tepsi, ses yükleme).
pub fn modify(app: &AppHandle, change: impl FnOnce(&mut Settings)) -> Result<Settings, String> {
    let store = app.try_state::<Store>().ok_or(tr("Ayarlar hazır değil."))?;
    let _turn = store.write.lock().unwrap_or_else(|p| p.into_inner());
    let prev = current(app);
    let mut next = prev.clone();
    change(&mut next);
    apply(app, &store, &prev, next)
}

/// Sustur: tüm seslerin ana anahtarını çevirir; yeni durumu döndürür.
pub fn toggle_sound(app: &AppHandle) -> Result<bool, String> {
    modify(app, |s| s.island.sound = !s.island.sound).map(|s| s.island.sound)
}

#[tauri::command]
pub fn get_settings(store: State<'_, Store>) -> Settings {
    store.current.lock().unwrap_or_else(|p| p.into_inner()).clone()
}

/// Arayüzden ayar yazımı: **yalnız değişen alanlar** (JSON yaması, `merge_patch`). Tam nesne gönderilmez;
/// ada ve ayarlar penceresi aynı anda (ya da bayat kopyayla) yazsa da birbirinin alanını ezmez.
/// Async: disk yazma ve modül yeniden ayarı ana iş parçacığını tutmaz (derin analiz 1-P1-03).
#[tauri::command]
pub async fn update_settings(app: AppHandle, patch: serde_json::Value) -> Result<Settings, String> {
    tauri::async_runtime::spawn_blocking(move || apply_patch(&app, &patch)).await.map_err(|e| e.to_string())?
}

fn apply_patch(app: &AppHandle, patch: &serde_json::Value) -> Result<Settings, String> {
    if !patch.is_object() {
        return Err(tr("Geçersiz ayar yaması.").into());
    }
    let store = app.try_state::<Store>().ok_or(tr("Ayarlar hazır değil."))?;
    let _turn = store.write.lock().unwrap_or_else(|p| p.into_inner());
    let prev = current(app);
    let next = patched(&prev, patch)?;
    apply(app, &store, &prev, next)
}

/// Yamayı geçerli ayarlara uygular. Erişim seviyesini yalnız `access_set`, Uzaktan Kontrol "Deneysel"
/// anahtarını yalnız kendi komutu değiştirir: yamada gelseler de yok sayılır.
fn patched(prev: &Settings, patch: &serde_json::Value) -> Result<Settings, String> {
    let mut value = serde_json::to_value(prev).map_err(|e| e.to_string())?;
    merge_patch(&mut value, patch);
    let mut next: Settings = serde_json::from_value(value).map_err(|_| tr("Ayar yaması okunamadı.").to_owned())?;
    next.brain.access = prev.brain.access.clone();
    next.brain.remote_experimental = prev.brain.remote_experimental;
    next.brain.github_jobs = prev.brain.github_jobs;
    next.brain.auto_watch = prev.brain.auto_watch;
    next.brain.auto_watch_review = prev.brain.auto_watch_review;
    next.brain.watch_checks = prev.brain.watch_checks;
    Ok(next)
}

/// Nesneler alan alan birleşir; dizi, sayı, metin ve `null` olduğu gibi yerini alır (alan silinmez:
/// silinen alan varsayılana dönerdi). Derinlik sınırlı (ayar ağacı 4 düzeyi geçmez).
fn merge_patch(target: &mut serde_json::Value, patch: &serde_json::Value) {
    fn merge(target: &mut serde_json::Value, patch: &serde_json::Value, depth: u8) {
        match (target, patch) {
            (serde_json::Value::Object(t), serde_json::Value::Object(p)) if depth < 8 => {
                for (key, value) in p {
                    match t.get_mut(key) {
                        Some(slot) => merge(slot, value, depth + 1),
                        None => {
                            t.insert(key.clone(), value.clone());
                        }
                    }
                }
            }
            (target, patch) => *target = patch.clone(),
        }
    }
    merge(target, patch, 0);
}

/// Kaydeder ve yalnız **değişen bölümün** modüllerini yeniden ayarlar. Çağıran `Store::write`'ı tutar.
fn apply(app: &AppHandle, store: &Store, prev: &Settings, next: Settings) -> Result<Settings, String> {
    let mut next = next.sanitized();
    next.raise_widget_flags(prev);
    if next == *prev {
        return Ok(next);
    }
    // Yüklenen ses kaldırıldıysa dosyası da silinir.
    let dropped: Vec<Cue> =
        sound::CUES.into_iter().filter(|c| prev.sounds.custom.contains_key(c.name()) && !next.sounds.custom.contains_key(c.name())).collect();
    save(&store.path, &next).map_err(|e| trf!("Ayarlar kaydedilemedi: {0}", e))?;
    *store.current.lock().unwrap_or_else(|p| p.into_inner()) = next.clone();
    for cue in dropped {
        sound::remove_custom(app, cue);
    }
    crate::lang::changed(app, &next.language);
    reconfigure(app, prev, &next);
    let _ = app.emit("settings://changed", &next);
    Ok(next)
}

/// Değişen ayarın modülü: tek anahtar değişince ~15 modülün hepsi baştan kurulmaz.
fn reconfigure(app: &AppHandle, prev: &Settings, next: &Settings) {
    let (m, pm) = (&next.modules, &prev.modules);
    let (f, pf) = (&next.features, &prev.features);
    if f.recall != pf.recall && !f.recall {
        crate::agents::recall::forget();
    }
    if next.island.sound != prev.island.sound {
        tray::sync_sound(app, next.island.sound);
    }
    // Modül kapalıyken köprü olayları hiç işlenmez; araçlar kendi akışında devam eder.
    // Müzik, Yapılacaklar, Zodymetre ve Ajanda da öyle: adada ya da bir widget'ta kullanılıyorsa çalışır.
    if m != pm || f != pf || next.start != prev.start {
        crate::parts::sync(app);
    }
    if next.active_shortcuts() != prev.active_shortcuts() {
        shortcuts::configure(app, &next.active_shortcuts());
    }
    if next.island != prev.island {
        crate::island::configure(app, &next.island);
    }
    if next.island.volume_osd != prev.island.volume_osd {
        crate::osd::configure(app, next.island.volume_osd);
    }
    // Önce arama izleyicisi: mikrofon bilgisi açılır açılmaz ona gelir.
    if next.calls != prev.calls {
        crate::calls::configure(app, &next.calls);
    }
    if next.privacy_wants() != prev.privacy_wants() {
        crate::privacy::configure(app, next.privacy_wants());
    }
    if next.win_notes != prev.win_notes || next.messages != prev.messages {
        crate::win_notes::configure(app);
    }
    if next.start.enabled != prev.start.enabled {
        crate::start::configure(app, next.start.enabled);
    }
    if next.power_wanted() != prev.power_wanted() {
        crate::power::set_enabled(app, next.power_wanted());
    }
    if (next.awake_wanted(), f.keep_awake_battery) != (prev.awake_wanted(), pf.keep_awake_battery) {
        crate::awake::configure(app);
    }
    if m.phone != pm.phone {
        crate::phone::set_enabled(app, m.phone);
    }
    if m.brain != pm.brain {
        crate::brain::set_enabled(app, m.brain);
    }
    if m.modes != pm.modes {
        crate::today::set_modes_enabled(app, m.modes);
    }
    if prev.part_wanted(Part::System) && !next.part_wanted(Part::System) {
        crate::system::stop(app);
    } else if pm.system && !m.system {
        crate::system::stop_island(app);
    }
    if prev.part_wanted(Part::Usage) && !next.part_wanted(Part::Usage) {
        crate::usage::forget(app);
    }
    // Raf kapalıyken shelf.json okunmaz, bellekteki raf boşalır.
    if f.shelf != pf.shelf {
        crate::shelf::set_enabled(app, f.shelf);
    }
    // Denetim O1: Zody'nin işleri Zody sohbetiyle açılıp kapanır (çalışan iş durur, zamanlayıcı çıkar).
    // Zody'ye sor kapanınca çubuk penceresi hemen kapanır (kısayol yukarıda bırakıldı).
    if pf.ask_bar && !f.ask_bar {
        crate::ask::close(app);
    }
    if f.ring_menu != pf.ring_menu {
        crate::cember::configure(app, f.ring_menu);
    } else if f.ring_menu && crate::cember::offered(prev) != crate::cember::offered(next) {
        crate::cember::reload();
    }
    // Masaüstü widget'ları: kapanınca pencere yok edilir.
    if f.widgets != pf.widgets || (f.widgets && f.widgets_desktop != pf.widgets_desktop) {
        crate::widgets::apply(app, f.widgets);
    } else if f.widgets && (f.widgets_edge != pf.widgets_edge || f.widgets_drawer != pf.widgets_drawer) {
        crate::widgets::edge(app);
    } else if f.widgets && crate::widgets::notch_differs(prev, next) {
        crate::widgets::notch_config(app, prev, next);
    }
    if f.zody_chat != pf.zody_chat {
        crate::jobs::set_enabled(app, f.zody_chat);
    }
    // Denetim D10: kapanan özelliğin bellekteki verisi atılır.
    if (prev.part_wanted(Part::Github) && pf.local_git) && !(next.part_wanted(Part::Github) && f.local_git) {
        crate::localgit::forget();
    }
    if prev.brain.github_jobs && !next.brain.github_jobs {
        crate::sources::github::zody::forget();
    }
    // Denetim 18.12: sözler kapanınca (ya da Müzik modülü) bellekteki söz önbelleği atılır.
    if (pf.lyrics && !f.lyrics) || (prev.modules.music && !next.modules.music) {
        crate::lyrics::forget();
    }
    // N1: nöbet açılınca zamanlayıcı uyanır; kapanınca uyanan iş parçacığı yapacak şey yoksa biter.
    if (prev.brain.github_jobs, prev.brain.auto_watch) != (next.brain.github_jobs, next.brain.auto_watch) {
        if !next.brain.auto_watch {
            crate::jobs::nobet::forget();
        }
        crate::jobs::sched::kick(app);
    }
    if (f.sources, f.source_mail, f.source_github) != (pf.sources, pf.source_mail, pf.source_github) {
        crate::sources::configure(app, next);
    }
    if (f.plan_limit, &next.limits) != (pf.plan_limit, &prev.limits) {
        crate::agents::statusline::configure(app);
    }
    if (f.site_watch, &next.sites) != (pf.site_watch, &prev.sites) {
        crate::sites::configure(app, next);
    }
}

/// Hakkında → "Klasörü aç": ayarlar ve Bugün verisinin durduğu klasör.
#[tauri::command]
pub fn open_data_folder(app: AppHandle) -> Result<(), String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    if crate::win::shell_open(&dir.to_string_lossy()) { Ok(()) } else { Err(tr("Klasör açılamadı.").into()) }
}

/// Async olmalı: Windows'ta eşzamanlı komut ana iş parçacığında çalışır ve orada pencere kurmak
/// WebView2'yi kilitler, uygulama donup kapanır (Tauri'nin belgelediği durum). Tepsi ve tek örnek
/// yolları olay döngüsünden çağırdığı için onlarda sorun yok.
#[tauri::command]
pub async fn open_settings(app: AppHandle, page: Option<String>) {
    // Arama çubuğundan bir ayar sayfası (F6): pencere açıksa sayfaya geçer; yeni açılıyorsa sayfayı ada önceden
    // ortak localStorage'a yazmıştır. Kimlik yalnız küçük ASCII harf (sayfa listesini Settings doğrular).
    if let Some(page) = page.filter(|p| !p.is_empty() && p.len() <= 16 && p.bytes().all(|b| b.is_ascii_lowercase()))
        && app.get_webview_window(WINDOW_LABEL).is_some()
    {
        let _ = app.emit_to(WINDOW_LABEL, "settings://goto", page);
    }
    open_window(&app);
}

/// WebView2 bayrakları; ada penceresindekiyle (tauri.conf.json additionalBrowserArgs) aynı olmalı, yoksa
/// ikinci pencerenin WebView2 ortamı kurulamaz. İlk üçü Tauri'nin varsayılanı. CalculateNativeWinOcclusion
/// kapalı: Chromium başka bir pencere (ör. bu ayarlar penceresi) adanın pencere dikdörtgenini örtünce adayı
/// "görünmüyor" sayıp çizimi ve zamanlayıcıları kısıyordu; ada bölgesi büyük kalıp boş bir şerit kalıyordu.
pub const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,CalculateNativeWinOcclusion";

pub fn open_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(WINDOW_LABEL) {
        let _ = window.unminimize();
        let _ = window.set_focus();
        return;
    }
    let built = WebviewWindowBuilder::new(app, WINDOW_LABEL, WebviewUrl::App("settings.html".into()))
        .title(tr("Zodyvel · Ayarlar"))
        .inner_size(1000.0, 680.0)
        .min_inner_size(760.0, 520.0)
        // Küçük ekranda çalışma alanına sığar.
        .prevent_overflow()
        .background_color(Color(16, 17, 25, 255))
        .additional_browser_args(BROWSER_ARGS)
        .center()
        .build();
    match built {
        Ok(window) => {
            crate::dock::winwatch::show_own(&window);
            // Kısayol kaydı sırasında pencere kapanırsa kısayollar bırakılmış kalmasın.
            let app = app.clone();
            window.on_window_event(move |event| match event {
                WindowEvent::Destroyed => {
                    shortcuts::set_paused(&app, false);
                    crate::cember::edit::close();
                }
                WindowEvent::DragDrop(drag) => crate::cember::edit::on_drag(&app, drag),
                _ => {}
            });
        }
        Err(error) => eprintln!("Ayarlar penceresi açılamadı: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broken_settings_file_is_kept_and_the_last_good_copy_returns() {
        let dir = std::env::temp_dir().join(format!("zodyvel-ayar-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        assert_eq!(load(&path), Settings::fresh(), "dosya yoksa yeni kurulum");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0, "yeni kurulumda ek dosya yok");

        // Kopya yokken bozuk dosya: varsayılanlar, ama içerik saklanır.
        fs::write(&path, b"{ yarim").unwrap();
        assert_eq!(load(&path), Settings::default());
        assert_eq!(fs::read(dir.join("settings.bozuk-1.json")).unwrap(), b"{ yarim");

        let mut mine = Settings::default();
        mine.appearance.name = "Deneme".into();
        save(&path, &mine).unwrap();
        assert_eq!(load(&path).appearance.name, "Deneme");
        assert!(dir.join(BACKUP).exists(), "okunabilen dosyanın kopyası alınır");

        fs::write(&path, b"").unwrap();
        assert_eq!(load(&path).appearance.name, "Deneme", "son sağlam kopya yüklenir");
        assert_eq!(fs::read(dir.join("settings.bozuk-1.json")).unwrap(), b"{ yarim", "eski kopya ezilmez");
        assert!(dir.join("settings.bozuk-2.json").exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn widget_list_keeps_order_drops_unknown_and_duplicates() {
        let mut s = Settings::default();
        assert_eq!(s.features.widget_list.len(), 12, "göstergeler dışında hepsi");
        s.features.widget_list = vec!["system".into(), "x".into(), "ai".into(), "system".into(), "".into()];
        let mut s = s.sanitized();
        assert_eq!(s.features.widget_list, vec!["system".to_string(), "ai".to_string()]);
        let mut gauges = s.clone();
        gauges.features.widget_list = vec!["gauges".into(), "gauge-cpu".into(), "gauge-x".into()];
        assert_eq!(gauges.sanitized().features.widget_list, vec!["gauges".to_string(), "gauge-cpu".to_string()]);
        s.features.widget_list.clear();
        let s = s.sanitized();
        assert_eq!(s.features.drawer_list.as_ref().map(Vec::len), Some(2), "çekmece listesi ayrı: masaüstü boşalınca değişmez");
        assert!(s.features.widget_list.is_empty(), "boş liste boş kalır (widget yok)");
    }

    #[test]
    fn drawer_starts_as_a_copy_then_lives_alone() {
        // Eski ayar dosyası: çekmece alanları yok, masaüstü listesi kısaltılmış.
        let s: Settings = serde_json::from_str(r#"{"features":{"widgets":true,"widgetList":["clock","music"]}}"#).unwrap();
        let mut s = s.sanitized();
        assert_eq!(s.features.drawer_list, Some(vec!["clock".to_string(), "music".to_string()]));
        assert_eq!((s.features.widget_look.as_str(), s.features.drawer_scope.as_str()), ("island", "everywhere"));
        s.features.drawer_list = Some(vec!["water".into(), "x".into(), "water".into()]);
        s.features.widget_look = "black".into();
        let mut s = s.sanitized();
        assert_eq!(s.features.widget_look, "black");
        s.features.widget_look = "?".into();
        s.features.drawer_scope = "desktop".into();
        let s = s.sanitized();
        assert_eq!(s.features.drawer_list, Some(vec!["water".to_string()]));
        assert_eq!(s.features.widget_list, vec!["clock".to_string(), "music".to_string()]);
        assert_eq!((s.features.widget_look.as_str(), s.features.drawer_scope.as_str()), ("island", "desktop"));
    }

    #[test]
    fn widgets_live_in_one_place() {
        let read = |json: &str| serde_json::from_str::<Settings>(json).unwrap().sanitized();
        let place = |s: &Settings| (s.features.widgets_desktop, s.features.widgets_drawer);
        // Eski dosyalar: alan yok, ikisi açık, yalnız çekmece, ikisi kapalı.
        assert_eq!(place(&read(r#"{"features":{"widgets":true}}"#)), (true, false));
        let both = read(r#"{"features":{"widgets":true,"widgetsDesktop":true,"widgetsDrawer":true}}"#);
        assert_eq!(place(&both), (true, false));
        assert_eq!(both.active_shortcuts().widgets, "", "masaüstündeyken çekmecenin kısayolu kaydedilmez");
        assert_eq!(place(&read(r#"{"features":{"widgetsDesktop":false,"widgetsDrawer":true}}"#)), (false, true));
        assert_eq!(place(&read(r#"{"features":{"widgetsDesktop":false,"widgetsDrawer":false}}"#)), (false, true));
        // Ayarlar'daki seçim iki yöne de geçer, listeler ve yerler değişmez.
        let notch = patched(&both, &serde_json::json!({"features":{"widgetsDesktop":false}})).unwrap().sanitized();
        assert_eq!(place(&notch), (false, true));
        assert_eq!(notch.active_shortcuts().widgets, "Ctrl+Alt+W");
        assert_eq!((&notch.features.widget_list, &notch.features.drawer_list), (&both.features.widget_list, &both.features.drawer_list));
        let back = patched(&notch, &serde_json::json!({"features":{"widgetsDesktop":true}})).unwrap().sanitized();
        assert_eq!(back, both);
    }

    #[test]
    fn notch_defaults_and_bad_values() {
        // Eski ayar dosyası: çentik alanları yok.
        let s: Settings = serde_json::from_str(r#"{"features":{"widgets":true}}"#).unwrap();
        let mut s = s.sanitized();
        assert_eq!((s.features.notch_side.as_str(), s.features.notch_style.as_str(), s.features.notch_y), ("right", "slim", 46.0));
        (s.features.notch_side, s.features.notch_style, s.features.notch_y) = ("left".into(), "shortcuts".into(), 140.0);
        let mut s = s.sanitized();
        assert_eq!((s.features.notch_side.as_str(), s.features.notch_style.as_str(), s.features.notch_y), ("left", "shortcuts", 100.0));
        (s.features.notch_side, s.features.notch_style, s.features.notch_y) = ("top".into(), "?".into(), f64::NAN);
        let s = s.sanitized();
        assert_eq!((s.features.notch_side.as_str(), s.features.notch_style.as_str(), s.features.notch_y), ("right", "slim", 46.0));
    }

    #[test]
    fn notch_opens_widgets_until_the_user_picks_another_view() {
        // Eski ayar dosyası: alanlar yok.
        let old: Settings = serde_json::from_str(r#"{"features":{"widgets":true,"notchStyle":"shortcuts"}}"#).unwrap();
        let old = old.sanitized();
        assert_eq!((old.features.drawer_kind.as_str(), old.features.rail_face.as_str()), ("widgets", "zody"));
        let pick = |s: &Settings, kind: &str| patched(s, &serde_json::json!({"features":{"drawerKind": kind}})).unwrap().sanitized();
        let ai = pick(&old, "ai");
        assert_eq!((ai.features.drawer_kind.as_str(), ai.features.notch_style.as_str()), ("ai", "shortcuts"), "çentiğin biçimi saklanır");
        assert_eq!(pick(&ai, "widgets"), old, "geri dönünce her şey eskisi gibi");
        assert_eq!(pick(&ai, "?").features.drawer_kind, "widgets");
        // AI kapatılınca seçim silinmez.
        let mut off = ai.clone();
        off.modules.no_ai = true;
        assert_eq!(off.sanitized().features.drawer_kind, "ai");
    }

    #[test]
    fn rail_logo_only_where_it_is_built_in() {
        let read = |face: &str| {
            let s: Settings = serde_json::from_value(serde_json::json!({"features":{"railFace": face}})).unwrap();
            s.sanitized().features.rail_face
        };
        assert_eq!(read("logo"), if crate::widgets::LOGO { "logo" } else { "zody" });
        assert_eq!([read("zody"), read("?"), read("")], ["zody"; 3]);
    }

    #[test]
    fn rail_rings_and_faces_survive_bad_values() {
        // Eski ayar dosyası: alanlar yok.
        let old: Settings = serde_json::from_str(r#"{"features":{"widgets":true}}"#).unwrap();
        let old = old.sanitized();
        let ids = |rings: &[crate::widgets::Ring]| rings.iter().map(|r| format!("{}{}", if r.on { "" } else { "-" }, r.id)).collect::<Vec<_>>().join(" ");
        assert_eq!((ids(&old.features.rail_ai), ids(&old.features.rail_system)), ("claude1 claude2 codex".into(), "cpu gpu ram".into()));
        assert_eq!(old.features.rail_system_face, "icon");
        let json = serde_json::json!({"features":{"railSystemFace":"temp","railSystem":[{"id":"ram","on":true},{"id":"x","on":true},{"id":"cpu","on":false}]}});
        let picked = patched(&old, &json).unwrap().sanitized();
        assert_eq!((picked.features.rail_system_face.as_str(), ids(&picked.features.rail_system)), ("temp", "ram -cpu gpu".into()));
        let bad = patched(&picked, &serde_json::json!({"features":{"railSystemFace":"?","railAi":[]}})).unwrap().sanitized();
        assert_eq!((bad.features.rail_system_face.as_str(), ids(&bad.features.rail_ai)), ("icon", "claude1 claude2 codex".into()));
        assert_eq!((old.features.gauges_face.as_str(), ids(&old.features.gauges)), ("icon", "cpu gpu ram claude1 -claude2 -codex".into()));
        let bad = patched(&old, &serde_json::json!({"features":{"gaugesFace":"logo","gauges":[{"id":"ram","on":true},{"id":"?","on":true}]}})).unwrap().sanitized();
        assert_eq!((bad.features.gauges_face.as_str(), ids(&bad.features.gauges)), ("icon", "ram cpu gpu claude1 -claude2 -codex".into()));
    }

    #[test]
    fn widgets_key_follows_module_and_default_is_ctrl_alt_w() {
        let mut s = Settings::default();
        assert!(!s.features.widgets);
        assert_eq!(s.active_shortcuts().widgets, "", "modül kapalıyken kısayol kaydedilmez");
        s.features.widgets = true;
        s.features.widgets_desktop = false;
        let s = s.sanitized();
        assert_eq!(s.active_shortcuts().widgets, "Ctrl+Alt+W");
        assert!(s.features.widgets_edge);
    }

    #[test]
    fn ring_menu_is_off_by_default_and_key_follows_switch() {
        let old: Settings = serde_json::from_str(r#"{"version":1,"features":{"askBar":true}}"#).unwrap();
        let mut s = old.sanitized();
        assert!(!s.features.ring_menu);
        assert_eq!((s.shortcuts.ring.as_str(), s.active_shortcuts().ring.as_str()), ("Alt+Q", ""));
        s.features.ring_menu = true;
        assert_eq!(s.active_shortcuts().ring, "Alt+Q");
        // Kullanıcı bu birleşimi daha önce başka işe verdiyse o iş onda kalır.
        s.shortcuts.widgets = "alt+q".into();
        let s = s.sanitized();
        assert_eq!((s.shortcuts.widgets.as_str(), s.shortcuts.ring.as_str()), ("Alt+Q", ""));
    }

    #[test]
    fn phone_stays_off_while_unavailable() {
        let old: Settings = serde_json::from_str(r#"{"modules":{"phone":true}}"#).unwrap();
        assert_eq!(old.sanitized().modules.phone, crate::phone::AVAILABLE);
    }

    #[test]
    fn weather_is_off_by_default_and_place_is_sanitized() {
        let mut s = Settings::default();
        assert!(!s.features.widget_weather && s.features.weather_city.is_empty(), "varsayılan kapalı, yer yok");
        s.features.weather_city = " Ankara\n, Türkiye ".into();
        s.features.weather_lat = 39.91987;
        s.features.weather_lon = 999.0;
        let s = s.sanitized();
        assert_eq!(s.features.weather_city, "Ankara, Türkiye");
        assert_eq!((s.features.weather_lat, s.features.weather_lon), (39.92, 180.0));
        let mut gone = Settings::default();
        gone.features.weather_lat = 10.0;
        let gone = gone.sanitized();
        assert_eq!((gone.features.weather_lat, gone.features.weather_lon), (0.0, 0.0), "yer adı yoksa koordinat da atılır");
    }

    #[test]
    fn ask_bar_default_on_and_key_follows_switch() {
        let mut s = Settings::default();
        assert!(s.features.ask_bar);
        assert_eq!(s.active_shortcuts().ask, "Ctrl+Alt+A");
        s.features.ask_bar = false;
        assert_eq!(s.active_shortcuts().ask, "", "kapalıyken kısayol kaydedilmez");
        let old: Settings = serde_json::from_str(r#"{"version":1,"shortcuts":{"ask":"ctrl+alt+z"}}"#).unwrap();
        assert_eq!(old.sanitized().shortcuts.ask, "", "adayı aç ile aynı birleşim kapanır");
    }

    #[test]
    fn patch_changes_only_given_fields_and_keeps_guarded_ones() {
        let mut prev = Settings::default();
        prev.island.size = 120;
        prev.brain.access = "mid".into();
        prev.brain.remote_experimental = true;
        // Ayarlar penceresi yalnız sesi, ada yalnız `welcomed`'ı değiştirir: ikisi de kalır.
        let a = patched(&prev, &serde_json::json!({ "island": { "sound": !prev.island.sound } })).unwrap();
        let b = patched(&a, &serde_json::json!({ "island": { "welcomed": true }, "brain": { "access": "low", "remoteExperimental": false, "githubJobs": true, "autoWatch": true, "autoWatchReview": true } })).unwrap();
        assert!(!b.brain.auto_watch_review);
        assert_eq!((b.island.sound, b.island.welcomed, b.island.size), (!prev.island.sound, true, 120));
        assert_eq!((b.brain.access.as_str(), b.brain.remote_experimental, b.brain.github_jobs, b.brain.auto_watch), ("mid", true, false, false));
        // Dizi bütün olarak yerini alır; bozuk tür hata verir, hiçbir şey değişmez.
        let c = patched(&b, &serde_json::json!({ "sites": { "urls": ["https://a.example"] } })).unwrap();
        assert_eq!(c.sites.urls, vec!["https://a.example".to_owned()]);
        assert!(patched(&c, &serde_json::json!({ "island": { "size": "büyük" } })).is_err());
    }

    #[test]
    fn no_ai_keeps_ai_modules_off_and_lists_are_clean() {
        let old: Settings = serde_json::from_str(r#"{"version":1,"modules":{"agents":true}}"#).unwrap();
        assert!(!old.modules.no_ai && old.modules.order.is_empty(), "eski dosyada T1 alanları boş");
        let mut s = Settings::default();
        s.modules.no_ai = true;
        s.modules.brain = true;
        s.modules.order = vec!["music".into(), "music".into(), "kötü id".into(), "agenda".into()];
        let s = s.sanitized();
        assert!(!s.modules.agents && !s.modules.brain && !s.features.zody_chat && !s.features.usage);
        assert_eq!(s.modules.order, vec!["music".to_string(), "agenda".to_string()]);
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert!(back.modules.no_ai, "noAi diske yazılıp geri okunur");
    }

    #[test]
    fn todos_and_meters_follow_today_until_set_on_their_own() {
        let read = |s: &str| serde_json::from_str::<Settings>(s).unwrap().sanitized().modules;
        for on in [true, false] {
            let old = read(&format!(r#"{{"version":1,"modules":{{"today":{on}}}}}"#));
            assert_eq!((old.today, old.todos, old.meters), (on, Some(on), Some(on)), "eski dosyada üçü aynı");
            assert!(old.pins, "Sabitlenenler eski dosyada açık");
        }
        let split = read(r#"{"version":1,"modules":{"today":true,"todos":false}}"#);
        assert!(split.today && !split.todos_on() && split.meters_on());
        assert!(split.todo_list_on(), "liste Bugün'ün içinde kalır");
        assert!(!read(r#"{"version":1,"modules":{"today":false,"todos":false}}"#).todo_list_on());
        // Yalnız Bugün kapanınca Yapılacaklar ve Zodymetre yerinde kalır; diske yazılıp geri okununca da.
        let prev = Settings::default().sanitized();
        let next = patched(&prev, &serde_json::json!({ "modules": { "today": false } })).unwrap().sanitized();
        assert!(!next.modules.today && next.modules.todos_on() && next.modules.meters_on());
        assert_eq!(read(&serde_json::to_string(&next).unwrap()), next.modules);
    }

    #[test]
    fn closing_on_the_island_keeps_the_widget() {
        let read = |s: &str| serde_json::from_str::<Settings>(s).unwrap().sanitized();
        // Eski dosyada widget modülle aynı hâlde başlar.
        for on in [true, false] {
            let m = read(&format!(r#"{{"version":1,"modules":{{"today":{on}}}}}"#)).modules;
            assert_eq!((m.todos_widget, m.meters_widget), (Some(on), Some(on)));
        }
        let next = patched(&Settings::default().sanitized(), &serde_json::json!({ "modules": { "todos": false, "meters": false } })).unwrap().sanitized();
        assert!(!next.part_on(Part::Todos) && next.widget_on(Part::Todos));
        assert!(!next.part_on(Part::Meters) && next.widget_on(Part::Meters));
    }

    #[test]
    fn old_settings_file_gets_default_shortcuts() {
        let old: Settings = serde_json::from_str(r#"{"version":1,"modules":{"agents":true,"music":false,"system":true}}"#).unwrap();
        assert!(!old.modules.music);
        assert!(old.modules.modes, "Modlar modülü eski dosyada varsayılan açık");
        assert!(old.modules.agenda, "Ajanda modülü eski dosyada varsayılan açık");
        assert_eq!(old.shortcuts, Shortcuts::default());
    }

    #[test]
    fn shortcuts_are_normalized_and_deduplicated() {
        let shortcuts = Shortcuts {
            toggle: "alt+ctrl+z".into(),
            approve: "Ctrl+Alt+Z".into(),
            deny: "Shift+X".into(),
            mute: "ctrl+alt+z".into(),
            write: "Alt+Ctrl+z".into(),
            approval: "ctrl+alt+o".into(),
            terminal: "Alt+Ctrl+O".into(),
            stop: "Ctrl+alt+Z".into(),
            search: "ctrl+alt+o".into(),
            tabs: "ctrl+TAB".into(),
            ask: "ctrl+alt+O".into(),
            widgets: "ctrl+alt+o".into(),
            ring: "ALT+ctrl+o".into(),
            profiles: "ctrl+ALT+o".into(),
        };
        let s = Settings { shortcuts, ..Settings::default() }.sanitized();
        assert_eq!(
            s.shortcuts,
            Shortcuts {
                toggle: "Ctrl+Alt+Z".into(),
                approve: String::new(),
                deny: String::new(),
                mute: String::new(),
                write: String::new(),
                approval: "Ctrl+Alt+O".into(),
                terminal: String::new(),
                stop: String::new(),
                search: String::new(),
                tabs: "Ctrl+Tab".into(),
                ask: String::new(),
                widgets: String::new(),
                ring: String::new(),
                profiles: String::new(),
            }
        );
    }

    #[test]
    fn eski_ses_alani_sessizce_yok_sayilir() {
        // Ses bu sürümde yok (ses-beklemede dalı): eski dosyadaki `voice` ve `shortcuts.voice` hata vermez, kaydedilmez.
        let old: Settings = serde_json::from_str(
            r#"{"version":1,"voice":{"mode":"shortcut","press":"hold","model":"small"},"shortcuts":{"voice":"Ctrl+Alt+V"}}"#,
        )
        .unwrap();
        assert_eq!(old.shortcuts, Shortcuts::default());
        let saved = serde_json::to_string(&old.sanitized()).unwrap();
        assert!(!saved.contains("voice"), "ses alanı geri yazılmaz");
    }

    #[test]
    fn search_shortcut_only_when_feature_on() {
        let mut s = Settings::default();
        assert!(!s.features.quick_search, "arama çubuğu varsayılan kapalı");
        assert_eq!(s.shortcuts.search, "Ctrl+Shift+Space");
        assert_eq!(s.active_shortcuts().search, "", "kapalıyken kısayol kaydedilmez");
        s.features.quick_search = true;
        assert_eq!(s.active_shortcuts().search, "Ctrl+Shift+Space");
    }

    #[test]
    fn access_defaults_closed_and_bad_values_fall_back() {
        let old: Settings = serde_json::from_str(r#"{"version":1,"brain":{"model":"fast"}}"#).unwrap();
        assert_eq!(old.brain.access, "closed");
        assert!(!old.brain.app_open_no_confirm, "eski ayar dosyasında uygulama açma kartlı kalır");
        assert_eq!(old.phone_files.max_mb, 200, "eski ayar dosyasında telefon dosya sınırı 200 MB");
        let mut s = Settings::default();
        s.brain.access = "root".into();
        assert_eq!(s.sanitized().brain.access, "closed");
        let mut s = Settings::default();
        s.brain.access = "mid".into();
        assert_eq!(s.sanitized().brain.access, "mid");
        assert_eq!(Shortcuts::default().stop, "Ctrl+Alt+X");
    }
    #[test]
    fn notch_prefs_default_and_sanitize() {
        let old: Settings = serde_json::from_str(r#"{"version":1}"#).unwrap();
        assert_eq!(old.notch, NotchPrefs::default(), "eski dosya varsayılan çentikle açılır");
        let odd = Settings { notch: NotchPrefs { hover: "wheel".into(), live: false, ..NotchPrefs::default() }, ..Settings::default() }.sanitized();
        assert_eq!(odd.notch.hover, "peek", "bilinmeyen fare davranışı varsayılana döner");
        assert!(!odd.notch.live);
        let mini = Settings { notch: NotchPrefs { hover: "mini".into(), ..NotchPrefs::default() }, ..Settings::default() }.sanitized();
        assert_eq!(mini.notch.hover, "mini", "mini pencere kipi geçerli (Faz 9)");
        let old_notch: NotchPrefs = serde_json::from_str(r#"{"live":true,"hover":"peek"}"#).unwrap();
        assert!(old_notch.mini_ai && old_notch.mini_music && old_notch.mini_timer, "eski dosyada mini anahtarları açık gelir");
    }

    #[test]
    fn clock_prefs_default_and_sanitize() {
        let old: Settings = serde_json::from_str(r#"{"version":1}"#).unwrap();
        assert_eq!(old.clock, ClockPrefs::default(), "eski dosya varsayılan kartlarla açılır");
        assert!(old.clock.show_time);
        let odd = Settings {
            clock: ClockPrefs {
                cards: ["ai", "ai", "hava", "music", "meter", "mail", "note", "pc", "shelf"].map(String::from).to_vec(),
                show_time: false,
                note: format!("  {}  ", "a".repeat(400)),
            },
            ..Settings::default()
        }
        .sanitized();
        assert_eq!(odd.clock.cards, ["ai", "music", "meter", "mail", "note", "pc"], "bilinmeyen ve tekrar atılır, en çok 6");
        assert!(!odd.clock.show_time);
        assert_eq!(odd.clock.note.chars().count(), MAX_NOTE);
        let empty = Settings { clock: ClockPrefs { cards: vec![], ..ClockPrefs::default() }, ..Settings::default() }.sanitized();
        assert!(empty.clock.cards.is_empty(), "hiç kart seçmemek geçerli");
    }

    #[test]
    fn appearance_and_new_island_prefs_default_and_sanitize() {
        let old: Settings = serde_json::from_str(r#"{"version":1,"island":{"hoverDelayMs":200}}"#).unwrap();
        assert_eq!(old.appearance, Appearance::default());
        assert!(old.island.flash && old.island.sound);
        assert_eq!(old.island.hover, "auto");
        assert!(old.island.peek && old.island.greet && !old.island.welcomed);
        assert_eq!(old.island.reveal, "hover");
        assert!(old.island.bar_open);
        let odd = Settings {
            appearance: Appearance { theme: "neon".into(), surface: "lacivert".into(), ..Appearance::default() },
            island: IslandPrefs { hover: "music".into(), reveal: "double".into(), ..IslandPrefs::default() },
            ..Settings::default()
        }
        .sanitized();
        assert_eq!((odd.appearance.theme.as_str(), odd.appearance.surface.as_str(), odd.island.hover.as_str()), ("gece", "lacivert", "auto"));
        assert_eq!(odd.island.reveal, "hover");
        // G12: eski "hareketleri azalt" Kapalı'ya döner; bilinmeyen değer Tam olur.
        let reduced = Settings { island: IslandPrefs { reduce_motion: true, ..IslandPrefs::default() }, ..Settings::default() }.sanitized();
        assert_eq!((reduced.island.motion.as_str(), reduced.island.reduce_motion), ("off", true));
        let less = Settings { island: IslandPrefs { motion: "less".into(), ..IslandPrefs::default() }, ..Settings::default() }.sanitized();
        assert_eq!((less.island.motion.as_str(), less.island.reduce_motion), ("less", false));
        let bad = Settings { island: IslandPrefs { motion: "turbo".into(), ..IslandPrefs::default() }, ..Settings::default() }.sanitized();
        assert_eq!(bad.island.motion, "full");
    }

    #[test]
    fn sekmeler_gecisi_bir_kez() {
        // Güncellemeden önceki dosya, Kokpit seçili: ilk açılışta bir kez Sekmeler'e geçer.
        let old: Settings = serde_json::from_str(r#"{"version":1,"appearance":{"layout":"cockpit","glass":false}}"#).unwrap();
        let mut old = old.sanitized();
        assert!(old.migrate_tabs(), "eski dosya geçirilir");
        assert_eq!(old.appearance.layout, "tabs");
        assert!(!old.appearance.glass, "diğer görünüm ayarlarına dokunulmaz");
        // Kaydedilen dosya bayrağı taşır; kullanıcı sonra Zody seçerse bir daha geçilmez.
        let saved = serde_json::to_string(&old).unwrap();
        let mut again: Settings = serde_json::from_str(&saved).unwrap();
        again.appearance.layout = "zody".into();
        let mut again = again.sanitized();
        assert!(!again.migrate_tabs(), "ikinci açılışta geçiş yok");
        assert_eq!(again.appearance.layout, "zody", "sonraki seçim korunur");
        // Yeni kurulum zaten Sekmeler, geçiş gerekmez.
        let mut fresh = Settings::fresh().sanitized();
        assert_eq!(fresh.appearance.layout, "tabs");
        assert!(!fresh.migrate_tabs());
        // `appearance` bölümü hiç olmayan eski dosya da Sekmeler'le açılır.
        let mut bare: Settings = serde_json::from_str(r#"{"version":1}"#).unwrap();
        bare.migrate_tabs();
        assert_eq!(bare.appearance.layout, "tabs");
    }

    #[test]
    fn charge_moment_alone_keeps_power_listener() {
        let mut s = Settings::default();
        s.features.battery = false;
        s.features.battery_alerts = false;
        s.features.keep_awake = false;
        assert!(s.power_wanted(), "şarj anı açıkken güç olayı dinlenir");
        s.features.charge_moment = false;
        assert!(!s.power_wanted(), "hepsi kapalıysa Windows kaydı bırakılır");
    }

    #[test]
    fn keep_awake_needs_the_agents_module() {
        let mut s = Settings::default();
        s.features.battery = false;
        s.features.battery_alerts = false;
        s.features.charge_moment = false;
        assert!(s.awake_wanted() && s.power_wanted(), "uyanık tutma pil eşiği için güç olayını dinler");
        assert!(!s.features.keep_awake_battery, "pildeyken uyanık tutma kullanıcının açmasını bekler");
        s.modules.agents = false;
        assert!(!s.awake_wanted() && !s.power_wanted());
    }

    #[test]
    fn features_and_look_default_for_old_files_and_sanitize() {
        // Bu alanlar eklenmeden önceki dosya: tek görünüm (K2), soru yok; özellikler varsayılanla açılır.
        let old: Settings = serde_json::from_str(r#"{"version":1,"appearance":{"theme":"gul","surface":"siyah"}}"#).unwrap();
        assert_eq!(old.appearance.look, "new");
        assert!(old.appearance.look_asked, "görünüm sorusu kalktı");
        assert_eq!(old.appearance.theme, "gul");
        assert_eq!(old.features, Features::default());
        assert!(!old.features.wait_alert, "bildirim yoran uyarı varsayılan kapalı");
        assert!(old.features.done_summary && old.features.battery && old.features.battery_alerts && old.features.charge_moment);
        assert!(old.features.cover_tint && old.features.focus && old.features.shelf, "Dalga C özellikleri eski dosyada açık gelir");
        let odd = Settings {
            appearance: Appearance { look: "classic".into(), look_asked: false, ..Appearance::default() },
            features: Features { wait_alert_min: 7, limit_resume: "always".into(), nudge_every_min: 5, ..Features::default() },
            ..Settings::default()
        }
        .sanitized();
        assert_eq!((odd.appearance.look.as_str(), odd.appearance.look_asked), ("new", true), "eski Klasik seçimi tek görünüme taşınır");
        assert_eq!(odd.features.wait_alert_min, 10);
        assert_eq!(odd.features.limit_resume, "ask", "L1: bilinmeyen kip Sor'a döner");
        assert_eq!(odd.features.nudge_every_min, 60, "Z8: saatte birden sık dürtme yok");
        let fresh = Settings::fresh().sanitized();
        assert_eq!((fresh.appearance.look.as_str(), fresh.appearance.look_asked), ("new", true), "yeni kurulum Yeni görünümle, sorusuz");
        assert_eq!(old.appearance.layout, "tabs", "temasız eski dosya Sekmeler'le açılır");
        assert!(!old.appearance.tabs_migrated, "eski dosyada geçiş bayrağı yok");
        assert!(!old.appearance.cute_zody && !fresh.appearance.cute_zody, "Tatlı Zody'ler kapalı gelir");
        assert!(old.apps.is_empty());
        let odd = Settings { appearance: Appearance { layout: "grid".into(), ..Appearance::default() }, ..Settings::default() }.sanitized();
        assert_eq!(odd.appearance.layout, "tabs", "bilinmeyen tema Sekmeler olur");
        let cockpit = Settings { appearance: Appearance { layout: "cockpit".into(), ..Appearance::default() }, ..Settings::default() }.sanitized();
        assert_eq!(cockpit.appearance.layout, "cockpit", "Kokpit teması korunur");
        let tabs = Settings { appearance: Appearance { layout: "tabs".into(), ..Appearance::default() }, ..Settings::default() }.sanitized();
        assert_eq!(tabs.appearance.layout, "tabs", "Sekmeler teması (T2) korunur");
        let sade: Settings = serde_json::from_str(r#"{"version":1,"appearance":{"layout":"sade","theme":"orman"}}"#).unwrap();
        let sade = sade.sanitized();
        assert_eq!((sade.appearance.layout.as_str(), sade.appearance.theme.as_str()), ("sade", "orman"), "Sade teması ve vurgu rengi korunur");
        assert_eq!(tabs.appearance.pixel_tone, "silver", "Piksel rengi varsayılanı Gümüş");
        assert_eq!(old.appearance.pixel_tone, "silver", "alanı olmayan eski dosya açılır");
        let pixel: Settings = serde_json::from_str(r#"{"version":1,"appearance":{"layout":"pixel","pixelTone":"candy"}}"#).unwrap();
        let pixel = pixel.sanitized();
        assert_eq!((pixel.appearance.layout.as_str(), pixel.appearance.pixel_tone.as_str()), ("pixel", "candy"), "Piksel teması ve rengi korunur");
        let odd_tone: Settings = serde_json::from_str(r#"{"version":1,"appearance":{"layout":"pixel","pixelTone":"neon"}}"#).unwrap();
        assert_eq!(odd_tone.sanitized().appearance.pixel_tone, "silver", "bilinmeyen Piksel rengi Gümüş olur");
        for tone in PIXEL_TONES {
            let kept = Settings { appearance: Appearance { pixel_tone: tone.into(), ..Appearance::default() }, ..Settings::default() }.sanitized();
            assert_eq!(kept.appearance.pixel_tone, tone, "her Piksel rengi korunur");
        }
        let ring = |theme: &str| Settings { appearance: Appearance { ring_theme: theme.into(), ..Appearance::default() }, ..Settings::default() }.sanitized().appearance.ring_theme;
        assert_eq!(["same", "kara", "piksel", "buz", ""].map(ring), ["same", "kara", "piksel", "same", "same"], "çember menünün teması");
        assert_eq!(tabs.appearance.tabs_home, "ai", "açılış ekranı varsayılanı AI Yöneticisi");
        let home: Settings = serde_json::from_str(r#"{"version":1,"appearance":{"tabsHome":"welcome"}}"#).unwrap();
        assert_eq!(home.sanitized().appearance.tabs_home, "welcome", "Karşılama Ekranı korunur");
        let odd_home: Settings = serde_json::from_str(r#"{"version":1,"appearance":{"tabsHome":"saat"}}"#).unwrap();
        assert_eq!(odd_home.sanitized().appearance.tabs_home, "ai", "bilinmeyen açılış ekranı AI olur");
        assert_eq!(tabs.appearance.home, HomePrefs::default(), "eski dosyada karşılama parçaları varsayılan");
        let pieces: Settings = serde_json::from_str(r#"{"version":1,"appearance":{"home":{"preset":"x","daily":["ai","ai","foo","music"],"work":[]}}}"#).unwrap();
        let pieces = pieces.sanitized().appearance.home;
        assert_eq!((pieces.preset.as_str(), pieces.daily, pieces.work), ("daily", vec!["ai".to_string(), "music".to_string()], vec![]), "bilinmeyen ve yinelenen parça atılır, boş liste kalır");
        let named = Settings { appearance: Appearance { name: "  Deniz
 ".into(), ..Appearance::default() }, ..Settings::default() }.sanitized();
        assert_eq!(named.appearance.name, "Deniz", "ad kırpılır, satır sonu atılır");
        let long = Settings { appearance: Appearance { name: "ş".repeat(40), ..Appearance::default() }, ..Settings::default() }.sanitized();
        assert_eq!(long.appearance.name.chars().count(), MAX_NAME);
    }

    #[test]
    fn start_menu_is_off_in_old_files() {
        let old: Settings = serde_json::from_str(r#"{"version":1}"#).unwrap();
        assert_eq!(old.sanitized().start, crate::start::StartPrefs::default());
        assert!(!Settings::default().start.enabled);
        let odd: Settings = serde_json::from_str(r#"{"version":1,"start":{"enabled":true,"look":"x"}}"#).unwrap();
        let odd = odd.sanitized().start;
        assert_eq!((odd.enabled, odd.look.as_str()), (true, "island"));
    }

    #[test]
    fn winter_ask_defaults_empty_and_sanitizes() {
        let read = |json: &str| serde_json::from_str::<Settings>(json).unwrap().sanitized().island.winter_ask;
        assert_eq!(read(r#"{"version":1,"island":{"lastSeenVersion":"0.13.0"}}"#), "", "eski dosyada yok");
        assert_eq!(read(r#"{"version":1,"island":{"winterAsk":"due"}}"#), "due");
        assert_eq!(read(r#"{"version":1,"island":{"winterAsk":"done"}}"#), "done");
        assert_eq!(read(r#"{"version":1,"island":{"winterAsk":"x"}}"#), "done", "bozuk kayıt soruyu yeniden açmaz");
    }

    #[test]
    fn greet_day_defaults_empty_and_sanitizes() {
        // K5: Kokpit'in günlük selam günü. Eski dosyada yok: boş gelir, selam bir kez görünür.
        let old: Settings = serde_json::from_str(r#"{"version":1,"island":{"welcomed":true}}"#).unwrap();
        assert_eq!(old.island.greet_day, "");
        let day = |d: &str| Settings { island: IslandPrefs { greet_day: d.into(), ..IslandPrefs::default() }, ..Settings::default() }.sanitized().island.greet_day;
        assert_eq!(day(" 2026-12-05 "), "2026-12-05");
        for bad in ["2026-13-01", "2026-12-00", "2026/12/05", "26-12-05", "2026-1a-05", "dün", "2026-12-055", "２026-12-05", ""] {
            assert_eq!(day(bad), "", "{bad} boşalmalı");
        }
    }

    #[test]
    fn setup_rows_sanitize_and_old_files_show_no_dot() {
        // Kurulum listesi: eski dosyada alan yok, nokta çıkmaz; "dünden kalan" varsayılan açık.
        let old: Settings = serde_json::from_str(r#"{"version":1,"island":{"welcomed":true}}"#).unwrap();
        assert!(old.island.setup.is_empty() && !old.island.setup_pending);
        assert!(old.features.recall);
        let rows = |r: &[&str], pending: bool| {
            let island = IslandPrefs { setup: r.iter().map(|s| s.to_string()).collect(), setup_pending: pending, ..IslandPrefs::default() };
            Settings { island, ..Settings::default() }.sanitized().island
        };
        let s = rows(&["agents", "bilinmez", "agents", "name"], true);
        assert_eq!(s.setup, ["agents", "name"]);
        assert!(s.setup_pending, "yarım kurulum noktası kalır");
        let all = rows(&["reveal", "practice", "agents", "name"], true);
        assert!(!all.setup_pending, "dört satır bitince nokta kalkar");
    }

    #[test]
    fn plan_review_and_usage_default_for_old_files() {
        // Dalga B'den önceki dosya: plan kartı ve kullanım özeti açık, Pazartesi özeti kapalı gelir.
        let old: Settings = serde_json::from_str(r#"{"version":1,"features":{"waitAlert":true}}"#).unwrap();
        assert!(old.features.wait_alert);
        assert!(old.features.plan_review && old.features.usage);
        assert!(!old.features.weekly_recap, "bildirim yoran özet varsayılan kapalı");
        assert!(old.features.write_scene && old.features.new_task && old.features.fold_card, "Dalga 1 özellikleri eski dosyada açık gelir");
        assert_eq!(old.shortcuts.write, "Ctrl+Alt+Y");
        let off = Settings { features: Features { write_scene: false, ..Features::default() }, ..Settings::default() };
        assert_eq!(off.active_shortcuts().write, "");
    }

    #[test]
    fn jump_keys_default_on_and_registered_unless_off() {
        // Kısayollar/raftan sor eklenmeden önceki dosya: ikisi açık, varsayılan birleşimler gelir.
        let old: Settings = serde_json::from_str(r#"{"version":1,"shortcuts":{"toggle":"Ctrl+Alt+Z"}}"#).unwrap();
        assert!(old.features.jump_keys && old.features.shelf_ask);
        assert_eq!((old.shortcuts.approval.as_str(), old.shortcuts.terminal.as_str()), ("Ctrl+Alt+O", "Ctrl+Alt+T"));
        // Açıkken kaydedilir; özellik kapalıyken hiç kaydedilmez.
        let new = Settings::default();
        assert_eq!((new.active_shortcuts().approval.as_str(), new.active_shortcuts().terminal.as_str()), ("Ctrl+Alt+O", "Ctrl+Alt+T"));
        let off = Settings { features: Features { jump_keys: false, ..Features::default() }, ..new };
        assert_eq!((off.active_shortcuts().approval.as_str(), off.active_shortcuts().terminal.as_str()), ("", ""));
    }

    #[test]
    fn sources_default_off_for_old_files() {
        // Kaynaklar eklenmeden önceki dosya: ağa çıkan hiçbir şey kendiliğinden açılmaz.
        let old: Settings = serde_json::from_str(r#"{"version":1,"features":{"shelf":true}}"#).unwrap();
        assert!(!old.features.sources && !old.features.source_mail && !old.features.source_github);
        let on: Settings = serde_json::from_str(r#"{"features":{"sources":true,"sourceMail":true,"sourceGithub":true}}"#).unwrap();
        assert!(on.features.sources && on.features.source_mail && on.features.source_github);
    }

    #[test]
    fn island_screen_and_size_default_and_sanitize() {
        // Dalga D'den önceki dosya: birincil ekran, %100.
        let old: Settings = serde_json::from_str(r#"{"version":1,"island":{"hoverDelayMs":200}}"#).unwrap();
        assert_eq!((old.island.screen.as_str(), old.island.screen_id.as_str(), old.island.size), ("primary", "", 100));
        let odd = Settings {
            island: IslandPrefs { screen: "tv".into(), screen_id: format!(" {} ", "x".repeat(90)), size: 400, ..IslandPrefs::default() },
            ..Settings::default()
        }
        .sanitized();
        assert_eq!(odd.island.screen, "primary");
        assert_eq!(odd.island.screen_id.len(), 64);
        assert_eq!(odd.island.size, 130);
        let fixed: Settings = serde_json::from_str(r#"{"island":{"screen":"fixed","screenId":"\\\\.\\DISPLAY2","size":85}}"#).unwrap();
        let fixed = fixed.sanitized();
        assert_eq!((fixed.island.screen.as_str(), fixed.island.screen_id.as_str(), fixed.island.size), ("fixed", r"\\.\DISPLAY2", 85));
    }

    #[test]
    fn sounds_default_for_old_files_and_sanitize() {
        let old: Settings = serde_json::from_str(r#"{"version":1,"island":{"sound":false}}"#).unwrap();
        assert!(!old.island.sound);
        assert_eq!(old.sounds, Sounds::default());
        assert_eq!(old.shortcuts.mute, "Ctrl+Alt+M");
        let mut sounds = Sounds { pack: "mp3".into(), ..Sounds::default() };
        sounds.custom.insert("timer".into(), "  zil.wav ".into());
        sounds.custom.insert("../x".into(), "kötü.wav".into());
        let s = Settings { sounds, ..Settings::default() }.sanitized();
        assert_eq!(s.sounds.pack, "zody");
        assert_eq!(s.sounds.custom.into_iter().collect::<Vec<_>>(), vec![("timer".to_string(), "zil.wav".to_string())]);
    }
}
