//! Windows bildirimleri Ada'da (Ayarlar › Bildirimler; varsayılan kapalı). Kullanıcı açar, izni Windows'ta kendisi
//! verir ve uygulamaları tek tek seçer. Okuma `notifs.rs`'te; burada yalnız dinleme ve seçim var.
//!
//! - Kapalıyken, hiç uygulama seçilmemişken ya da izin yokken hiçbir şey çalışmaz: iş parçacığı ve abonelik yok.
//! - Açıkken tek iş parçacığı uyur; Windows "değişti" deyince işlem merkezini okur ve yalnız **yeni** ve **seçili
//!   uygulamadan** gelen bildirimi ada penceresine yollar. Açılışta duranlar eski sayılır, gösterilmez. Windows aboneliği
//!   reddederse (paketsiz exe) aynı iş parçacığı seyrek yoklar.
//! - Mesaj kartları (Ayarlar › Özellikler › Mesajlar; varsayılan kapalı) aynı dinleyiciyi kullanır: yalnız Discord ve
//!   WhatsApp, sabit kimlikleriyle. "Metni gizle" açıkken metin buradan hiç çıkmaz.
//! - Metinler kayda, diske ya da başka bir pencereye gitmez; bellekte yalnız bildirim kimlikleri tutulur. Metin
//!   güvenilmeyen içeriktir: gizli karakterleri ayıklanıp kısaltılır, arayüz düz yazı olarak çizer.
//! - Tam ekran uygulama ve Rahatsız etme sürerken gösterilmez (Windows da göstermez; işlem merkezinde durur).

use std::collections::HashSet;
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

use crate::dock::panels::{blocking, clip, valid_aumid};
use crate::notifs::{self, Access, Notif};

/// Ada penceresine giden olay (`Shown`).
pub const EVENT: &str = "winnotes://new";
const MAX_APPS: usize = 40;
const MAX_NAME: usize = 60;
/// Kart iki satır gösterir; fazlası taşınmaz.
const MAX_TITLE: usize = 80;
const MAX_BODY: usize = 200;
/// Art arda gelen değişiklikler tek okumada toplanır.
const SETTLE: Duration = Duration::from_millis(120);
/// Abonelik yoksa yoklama aralığı.
const POLL: Duration = Duration::from_secs(15);

/// Seçilen uygulama: kimliği (AUMID) ve listede görünen adı. Başka bir şey saklanmaz.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct NoteApp {
    pub id: String,
    pub name: String,
}

/// Ayarlar › Bildirimler › "Windows bildirimleri" (src/lib/types.ts WinNotePrefs).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct WinNotePrefs {
    pub on: bool,
    pub apps: Vec<NoteApp>,
}

impl WinNotePrefs {
    pub fn sanitize(&mut self) {
        let mut seen = HashSet::new();
        self.apps.retain(|a| valid_aumid(&a.id) && seen.insert(a.id.to_lowercase()));
        self.apps.truncate(MAX_APPS);
        for a in &mut self.apps {
            a.name = clip(&plain(&a.name), MAX_NAME);
        }
    }

    /// Dinleyici çalışsın mı.
    pub fn wanted(&self) -> bool {
        self.on && !self.apps.is_empty()
    }

    fn picked(&self, aumid: &str) -> bool {
        self.apps.iter().any(|a| a.id.eq_ignore_ascii_case(aumid))
    }
}

/// Mesaj kartı çıkan uygulamalar. Kimlikler Windows'un bildirim listesinden (28.12.2026).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MsgApp {
    Discord,
    Whatsapp,
}

impl MsgApp {
    const ALL: [MsgApp; 2] = [MsgApp::Discord, MsgApp::Whatsapp];

    fn aumid(self) -> &'static str {
        match self {
            MsgApp::Discord => "com.squirrel.Discord.Discord",
            MsgApp::Whatsapp => "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App",
        }
    }
}

/// Ayarlar › Özellikler › "Mesajlar" (src/lib/types.ts MessagePrefs).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct MessagePrefs {
    pub on: bool,
    pub discord: bool,
    pub whatsapp: bool,
    /// Kartta yalnız ad yazar.
    pub hide_text: bool,
}

impl Default for MessagePrefs {
    fn default() -> Self {
        MessagePrefs { on: false, discord: true, whatsapp: true, hide_text: false }
    }
}

impl MessagePrefs {
    pub fn wanted(&self) -> bool {
        self.on && (self.discord || self.whatsapp)
    }

    fn app(&self, aumid: &str) -> Option<MsgApp> {
        let app = MsgApp::ALL.into_iter().find(|a| a.aumid().eq_ignore_ascii_case(aumid))?;
        let picked = match app {
            MsgApp::Discord => self.discord,
            MsgApp::Whatsapp => self.whatsapp,
        };
        (self.on && picked).then_some(app)
    }
}

/// Adaya giden bildirim.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    pub id: u32,
    pub app: String,
    pub aumid: String,
    pub title: String,
    pub body: String,
    /// Mesaj kartı: hangi uygulamadan; yoksa sıradan Windows bildirimi.
    pub msg: Option<MsgApp>,
    /// Mesaj kartı: yazan kişinin fotoğrafı (`data:` adresi). Bellekte kalır.
    pub photo: Option<String>,
}

/// Denetim karakterleri, sıfır genişlikliler ve yazı yönünü değiştirenler (sahte ad/metin göstermek için kullanılır).
fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{ad}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{feff}' | '\u{ffa0}')
}

/// Tek satır düz yazı: gizli karakterler boşluk olur, boşluklar teklenir (saf).
pub fn plain(text: &str) -> String {
    text.chars().map(|c| if hidden(c) { ' ' } else { c }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Yeni ve seçili olanlar, eskiden yeniye; `seen` şimdiki listeye eşitlenir (kapananlar unutulur, bellek büyümez). Saf.
/// Aynı uygulama iki listede de seçiliyse mesaj kartının kuralı geçer: gizlenen metin öbür yoldan görünmesin.
fn fresh(list: &[Notif], seen: &mut HashSet<u32>, prefs: &WinNotePrefs, messages: &MessagePrefs) -> Vec<Shown> {
    let mut out: Vec<(&Notif, Option<MsgApp>)> = list
        .iter()
        .filter(|n| !seen.contains(&n.id))
        .map(|n| (n, messages.app(&n.aumid)))
        .filter(|(n, msg)| msg.is_some() || (prefs.on && prefs.picked(&n.aumid)))
        .collect();
    out.sort_by_key(|(n, _)| (n.at, n.id));
    *seen = list.iter().map(|n| n.id).collect();
    out.into_iter()
        .map(|(n, msg)| {
            let app = clip(&plain(&n.app), MAX_NAME);
            let mut title = clip(&plain(&n.title), MAX_TITLE);
            let mut body = clip(&plain(&n.body), MAX_BODY);
            if msg.is_some() && messages.hide_text {
                // Tek satırlık bildirimde o satır ad değil metin olabilir: yalnız uygulamanın adı kalır.
                if body.is_empty() {
                    title = app.clone();
                }
                body.clear();
            }
            Shown { id: n.id, app, aumid: n.aumid.clone(), title, body, msg, photo: None }
        })
        .collect()
}

enum Msg {
    Changed,
    Stop,
}

struct Running {
    /// Kaçıncı çalıştırma: kendi kendine biten iş parçacığı yalnız kendi kaydını siler.
    run: u64,
    tx: Sender<Msg>,
}

static RUNNING: Mutex<Option<Running>> = Mutex::new(None);
static RUNS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Ayara göre başlatır ya da durdurur; zaten doğru durumdaysa bir şey yapmaz. Açılışta, ayar değişince ve izin
/// verilince çağrılır.
pub fn configure(app: &AppHandle) {
    let now = crate::settings::current(app);
    let wanted = now.win_notes.wanted() || now.messages.wanted();
    let mut slot = RUNNING.lock().unwrap_or_else(|p| p.into_inner());
    if !wanted {
        if let Some(r) = slot.take() {
            let _ = r.tx.send(Msg::Stop);
        }
        return;
    }
    if slot.is_some() {
        return;
    }
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    let (tx, rx) = mpsc::channel();
    let (handle, notify) = (app.clone(), tx.clone());
    let spawned = std::thread::Builder::new().name("zodyvel-win-bildirim".into()).spawn(move || {
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        listen(&handle, &rx, notify);
        if com {
            unsafe { CoUninitialize() };
        }
        // İzin yok ya da geri alındı: kayıt silinir, izin verilince `configure` yeniden başlatır.
        let mut slot = RUNNING.lock().unwrap_or_else(|p| p.into_inner());
        if slot.as_ref().is_some_and(|r| r.run == run) {
            *slot = None;
        }
    });
    if spawned.is_ok() {
        *slot = Some(Running { run, tx });
    }
}

/// Uygulama kapanırken: abonelik bırakılır.
pub fn stop() {
    if let Some(r) = RUNNING.lock().unwrap_or_else(|p| p.into_inner()).take() {
        let _ = r.tx.send(Msg::Stop);
    }
}

fn listen(app: &AppHandle, rx: &Receiver<Msg>, notify: Sender<Msg>) {
    if !matches!(notifs::access_status(), Ok(Access::Allowed)) {
        return;
    }
    // Önce abonelik, sonra ilk okuma: arada gelen bildirim kaçmaz.
    let watch = notifs::Watch::start(move || {
        let _ = notify.send(Msg::Changed);
    });
    let Ok(first) = notifs::list() else { return };
    let mut seen: HashSet<u32> = first.iter().map(|n| n.id).collect();
    drop(first);
    loop {
        let msg = if watch.is_ok() { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) } else { rx.recv_timeout(POLL) };
        match msg {
            Ok(Msg::Stop) | Err(RecvTimeoutError::Disconnected) => return,
            Ok(Msg::Changed) | Err(RecvTimeoutError::Timeout) => {}
        }
        // Aynı anda gelen değişiklikleri topla.
        loop {
            match rx.recv_timeout(SETTLE) {
                Ok(Msg::Changed) => {}
                Ok(Msg::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => break,
            }
        }
        // İzin geri alındıysa okuma hata verir ve dinleme biter.
        let Ok(list) = notifs::list() else { return };
        let now = crate::settings::current(app);
        let news = fresh(&list, &mut seen, &now.win_notes, &now.messages);
        if news.is_empty() || crate::system::system_quiet() || crate::win::do_not_disturb() {
            continue;
        }
        for mut n in news {
            if n.msg.is_some() {
                n.photo = crate::msg_photo::of(n.id, &n.aumid);
            }
            let _ = app.emit_to(crate::island::LABEL, EVENT, n);
        }
    }
}

/// Mesaj kartındaki "Aç": yalnız uygulamayı öne getirir. Bildirim kalkmış olsa da çalışır; arayüz adres vermez.
#[tauri::command]
pub async fn messages_open(app: MsgApp) -> Result<(), String> {
    let opened = blocking(move || crate::win::shell_open(&format!("shell:AppsFolder\\{}", app.aumid()))).await?;
    if opened { Ok(()) } else { Err(crate::lang::tr("Uygulama açılamadı.").into()) }
}

/// Ayarlar listesi: Windows'ta bildirim göndermiş uygulamalar (kayıt defterindeki bildirim ayarları, salt okunur) ve
/// şu an işlem merkezinde bildirimi olanlar. Adı bulunamayan (sistem parçası) listelenmez.
#[tauri::command]
pub async fn win_notes_apps(app: AppHandle) -> Result<Vec<NoteApp>, String> {
    let handle = app.clone();
    blocking(move || {
        // İzin bu sırada Windows Ayarları'ndan verilmiş olabilir.
        configure(&handle);
        known_apps()
    })
    .await
}

fn known_apps() -> Vec<NoteApp> {
    let mut out: Vec<NoteApp> = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |id: String, name: Option<String>| {
        if !valid_aumid(&id) || seen.contains(&id.to_lowercase()) {
            return;
        }
        let Some(name) = name.or_else(|| shell_name(&id)).map(|n| clip(&plain(&n), MAX_NAME)).filter(|n| !n.is_empty()) else { return };
        seen.insert(id.to_lowercase());
        out.push(NoteApp { id, name });
    };
    for n in notifs::list().unwrap_or_default() {
        add(n.aumid, Some(n.app).filter(|a| !a.trim().is_empty()));
    }
    for id in registered() {
        add(id, None);
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

/// Bildirim göndermiş uygulamaların kimlikleri (Windows Ayarları › Bildirimler listesinin kaynağı).
fn registered() -> Vec<String> {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, KEY_READ, RegCloseKey, RegEnumKeyExW, RegOpenKeyExW};
    use windows::core::{PWSTR, w};
    let mut out = Vec::new();
    let mut key = HKEY::default();
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings"), None, KEY_READ, &mut key) != ERROR_SUCCESS {
            return out;
        }
        for i in 0..400 {
            let mut buf = [0u16; 256];
            let mut len = buf.len() as u32;
            if RegEnumKeyExW(key, i, Some(PWSTR(buf.as_mut_ptr())), &mut len, None, None, None, None) != ERROR_SUCCESS {
                break;
            }
            out.push(String::from_utf16_lossy(&buf[..len as usize]));
        }
        let _ = RegCloseKey(key);
    }
    out
}

/// Uygulamanın Başlat menüsündeki adı.
fn shell_name(aumid: &str) -> Option<String> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{IShellItem, SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY};
    use windows::core::HSTRING;
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(format!("shell:AppsFolder\\{aumid}")), None).ok()?;
        let raw = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?;
        let name = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0.cast()));
        name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(id: u32, aumid: &str, title: &str) -> Notif {
        Notif { id, app: "Uygulama".into(), aumid: aumid.into(), title: title.into(), body: "metin".into(), at: i64::from(id) }
    }

    fn prefs(on: bool, ids: &[&str]) -> WinNotePrefs {
        WinNotePrefs { on, apps: ids.iter().map(|id| NoteApp { id: (*id).into(), name: "Ad".into() }).collect() }
    }

    #[test]
    fn off_by_default_and_needs_an_app() {
        assert!(!WinNotePrefs::default().wanted());
        assert!(!prefs(true, &[]).wanted());
        assert!(!prefs(false, &["a"]).wanted());
        assert!(prefs(true, &["a"]).wanted());
    }

    #[test]
    fn only_new_notes_from_picked_apps() {
        let p = prefs(true, &["Discord.App"]);
        let mut seen: HashSet<u32> = [1].into();
        let list = [note(3, "discord.app", "üç"), note(2, "discord.app", "iki"), note(4, "Baska.App", "dört"), note(1, "discord.app", "eski")];
        let got = fresh(&list, &mut seen, &p, &off());
        assert_eq!(got.iter().map(|n| n.id).collect::<Vec<_>>(), [2, 3]);
        // Aynı liste bir daha: yeni yok. Kapanan bildirimin kimliği unutulur.
        assert!(fresh(&list, &mut seen, &p, &off()).is_empty());
        assert!(fresh(&list[..1], &mut seen, &p, &off()).is_empty());
        assert_eq!(seen, [3].into());
    }

    #[test]
    fn unpicked_notes_do_not_appear_when_the_app_is_picked_later() {
        let mut seen = HashSet::new();
        let list = [note(7, "b", "x")];
        assert!(fresh(&list, &mut seen, &prefs(true, &["a"]), &off()).is_empty());
        assert!(fresh(&list, &mut seen, &prefs(true, &["a", "b"]), &off()).is_empty());
    }

    #[test]
    fn texts_are_flattened_and_clipped() {
        let mut n = note(1, "a", "Ali\u{202e}gnp.exe\n\tmerhaba\u{200b}");
        n.body = "x".repeat(900);
        let got = fresh(&[n], &mut HashSet::new(), &prefs(true, &["a"]), &off());
        assert_eq!(got[0].title, "Ali gnp.exe merhaba");
        assert_eq!(got[0].body.chars().count(), MAX_BODY);
    }

    fn off() -> MessagePrefs {
        MessagePrefs::default()
    }

    const DISCORD: &str = "com.squirrel.Discord.Discord";
    const WHATSAPP: &str = "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App";

    #[test]
    fn messages_are_off_by_default_and_need_an_app() {
        assert!(!off().wanted());
        assert!(MessagePrefs { on: true, ..off() }.wanted());
        assert!(!MessagePrefs { on: true, discord: false, whatsapp: false, ..off() }.wanted());
    }

    #[test]
    fn messages_come_only_from_the_picked_two_apps() {
        let list = [note(1, DISCORD, "Ali"), note(2, WHATSAPP, "Ece"), note(3, "Baska.App", "x")];
        let on = MessagePrefs { on: true, whatsapp: false, ..off() };
        let got = fresh(&list, &mut HashSet::new(), &prefs(false, &["Baska.App", WHATSAPP]), &on);
        assert_eq!(got.iter().map(|n| (n.id, n.msg)).collect::<Vec<_>>(), [(1, Some(MsgApp::Discord))]);
        assert!(fresh(&list, &mut HashSet::new(), &prefs(false, &[]), &off()).is_empty());
    }

    #[test]
    fn hidden_text_never_leaves_even_if_the_app_is_also_picked() {
        let hide = MessagePrefs { on: true, hide_text: true, ..off() };
        let mut single = note(2, DISCORD, "gizli metin");
        single.body = String::new();
        let got = fresh(&[note(1, DISCORD, "Ali"), single], &mut HashSet::new(), &prefs(true, &[DISCORD]), &hide);
        assert_eq!(got.iter().map(|n| (n.title.as_str(), n.body.as_str())).collect::<Vec<_>>(), [("Ali", ""), ("Uygulama", "")]);
    }

    #[test]
    fn sanitize_drops_bad_and_repeated_ids() {
        let mut p = prefs(true, &["a", "A", "", "..\\x", "b"]);
        p.apps[0].name = " Ad\u{0}\u{202e} ".into();
        p.sanitize();
        assert_eq!(p.apps.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(p.apps[0].name, "Ad");
    }
}
