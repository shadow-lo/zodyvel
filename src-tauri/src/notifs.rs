//! Windows bildirimleri (deneme, Dock saat paneli için): `Windows.UI.Notifications.Management.UserNotificationListener`.
//!
//! Erişim kullanıcı onayına bağlı (`RequestAccessAsync`); onay verildiyse işlem merkezindeki tost bildirimleri
//! okunur: uygulama adı, başlık (ilk metin), metin (kalanlar), oluşturulma zamanı.
//! Arka planda iş yok, `NotificationChanged` aboneliği yok: yalnız çağrıldığında okunur.
//!
//! Paket kimliği konusu: sonuç `real_listener` (ignore) testinde gerçekten denendi; ayrıntı rapor/devir notunda.
//! Tauri komutları `widgets.rs`'te (Dock takvim paneli). Bildirim metni log'a yazılmaz (sert kural 6).

use std::sync::{Arc, Mutex, Once};

use serde::Serialize;
use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds, UserNotification};
use crate::lang::tr;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Access {
    Allowed,
    Denied,
    /// Kullanıcı henüz karar vermedi.
    Unspecified,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Notif {
    pub id: u32,
    pub app: String,
    /// Kaynak uygulamanın AppUserModelId'si (simge ve açma için; boş olabilir).
    pub aumid: String,
    pub title: String,
    pub body: String,
    /// Unix ms.
    pub at: i64,
}

/// 1601-01-01 ile 1970-01-01 arası, 100 ns biriminde.
const EPOCH_DIFF_TICKS: i64 = 116_444_736_000_000_000;

/// WinRT `DateTime.UniversalTime` (1601'den beri 100 ns) → Unix ms.
pub fn ticks_to_unix_ms(ticks: i64) -> i64 {
    (ticks - EPOCH_DIFF_TICKS) / 10_000
}

/// Tostun metin öğeleri: ilki başlık, kalanlar satır satır metin. Boşlar atlanır.
pub fn split_texts(texts: Vec<String>) -> (String, String) {
    let mut it = texts.into_iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    let title = it.next().unwrap_or_default();
    let body = it.collect::<Vec<_>>().join("\n");
    (title, body)
}

fn map_access(s: UserNotificationListenerAccessStatus) -> Access {
    match s {
        UserNotificationListenerAccessStatus::Allowed => Access::Allowed,
        UserNotificationListenerAccessStatus::Denied => Access::Denied,
        _ => Access::Unspecified,
    }
}

/// Hata metni: HRESULT onaltılık ve Windows'un iletisi (log/rapor için; içerik yok).
pub fn describe_error(e: &windows::core::Error) -> String {
    format!("0x{:08X} {}", e.code().0 as u32, e.message())
}

fn listener() -> Result<UserNotificationListener, String> {
    UserNotificationListener::Current().map_err(|e| describe_error(&e))
}

/// Şu anki izin durumu (soru sormaz).
pub fn access_status() -> Result<Access, String> {
    listener()?.GetAccessStatus().map(map_access).map_err(|e| describe_error(&e))
}

/// İzin ister (Windows'un onay penceresi/ayarı) ve kararı bekler. Uygulama `request_access_split` kullanır.
#[cfg(test)]
pub fn request_access() -> Result<Access, String> {
    request_access_split()?()
}

/// İzin ister (Windows'un onay penceresi/ayarı). Belgeye göre arayüz iş parçacığından çağrılmalı. İki adımda: bu fonksiyon isteği başlatır (arayüz iş parçacığında çağrılmalı), dönen bekleyici
/// sonucu başka bir iş parçacığında bekler; arayüz iş parçacığı kullanıcının kararını beklerken donmaz.
pub fn request_access_split() -> Result<impl FnOnce() -> Result<Access, String> + Send, String> {
    let op = listener()?.RequestAccessAsync().map_err(|e| describe_error(&e))?;
    Ok(move || op.join().map(map_access).map_err(|e| describe_error(&e)))
}

fn read_one(n: &UserNotification) -> windows::core::Result<Notif> {
    let id = n.Id()?;
    let info = n.AppInfo().ok();
    let app = info.as_ref().and_then(|a| a.DisplayInfo().ok()).and_then(|d| d.DisplayName().ok()).map(|s| s.to_string()).unwrap_or_default();
    let aumid = info.as_ref().and_then(|a| a.AppUserModelId().ok()).map(|s| s.to_string()).unwrap_or_default();
    let at = n.CreationTime().map(|t| ticks_to_unix_ms(t.UniversalTime)).unwrap_or(0);
    let texts = n
        .Notification()
        .and_then(|x| x.Visual())
        .and_then(|v| v.GetBinding(&KnownNotificationBindings::ToastGeneric()?))
        .and_then(|b| b.GetTextElements())
        .map(|list| list.into_iter().filter_map(|t| t.Text().ok()).map(|t| t.to_string()).collect())
        .unwrap_or_default();
    let (title, body) = split_texts(texts);
    Ok(Notif { id, app, aumid, title, body, at })
}

fn allowed_listener() -> Result<UserNotificationListener, String> {
    let l = listener()?;
    if l.GetAccessStatus().map(map_access).map_err(|e| describe_error(&e))? != Access::Allowed {
        return Err(tr("Bildirimlere erişim izni yok.").into());
    }
    Ok(l)
}

/// Tek bildirimi işlem merkezinden kaldırır.
pub fn remove(id: u32) -> Result<(), String> {
    allowed_listener()?.RemoveNotification(id).map_err(|e| describe_error(&e))
}

/// Bütün bildirimleri kaldırır. Windows'un toplu çağrısı (`ClearNotifications`) paketsiz uygulamada listeyi olduğu
/// gibi bırakıyordu; "x" ile aynı yoldan tek tek kaldırılır. Kaldırılamayan kalırsa hata döner.
pub fn clear() -> Result<(), String> {
    let l = allowed_listener()?;
    let ids = toast_ids(&l)?;
    let left = remove_each(&l, &ids)?;
    if left == 0 { Ok(()) } else { Err(format!("{left} bildirim kaldırılamadı")) }
}

fn toast_ids(l: &UserNotificationListener) -> Result<Vec<u32>, String> {
    let items = l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|op| op.join()).map_err(|e| describe_error(&e))?;
    Ok(items.into_iter().filter_map(|n| n.Id().ok()).collect())
}

/// Verilen bildirimleri kaldırır; hâlâ duranların sayısı. Biri kaldırılamasa da öbürleri denenir, bu arada yeni gelen
/// bildirime dokunulmaz.
fn remove_each(l: &UserNotificationListener, ids: &[u32]) -> Result<usize, String> {
    for id in ids {
        let _ = l.RemoveNotification(*id);
    }
    // Windows listeyi biraz sonra günceller.
    let mut left = 0;
    for _ in 0..10 {
        let now = toast_ids(l)?;
        left = ids.iter().filter(|id| now.contains(id)).count();
        if left == 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Ok(left)
}

/// İşlem merkezindeki tost bildirimleri, yeniden eskiye. İzin yoksa hata.
pub fn list() -> Result<Vec<Notif>, String> {
    let l = allowed_listener()?;
    let items = l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|op| op.join()).map_err(|e| describe_error(&e))?;
    let mut out: Vec<Notif> = items.into_iter().filter_map(|n| read_one(&n).ok()).collect();
    out.sort_by_key(|n| std::cmp::Reverse(n.at));
    Ok(out)
}

type OnChange = Arc<dyn Fn() + Send + Sync>;

/// Windows'taki tek `NotificationChanged` aboneliği; tüketicisi kalmayınca kaldırılır.
struct Hub {
    listener: UserNotificationListener,
    token: i64,
}

/// Abonelik ve sıradaki tüketici numarası. Windows'un çağrısı bu kilidi almaz (`SUBS` yeter): kaldırırken beklenmez.
static HUB: Mutex<(Option<Hub>, u64)> = Mutex::new((None, 0));
static SUBS: Mutex<Vec<(u64, OnChange)>> = Mutex::new(Vec::new());

/// Bildirim değişikliği dinleyicisi. İki tüketicisi var (Dock rozetleri ve adadaki bildirimler), Windows'ta tek
/// abonelik kullanırlar; bırakılınca dinleyici, sonuncusu bırakılınca abonelik kalkar.
/// Paketsiz exe'de Windows aboneliği reddedebilir; o zaman `start` hata döner, çağıran seyrek yoklamaya geçer.
pub struct Watch {
    id: u64,
}

impl Watch {
    /// İzin varsa abone olur; `changed` her bildirim eklenip kaldırılınca (Windows iş parçacığında) çağrılır.
    pub fn start(changed: impl Fn() + Send + Sync + 'static) -> Result<Watch, String> {
        let mut hub = HUB.lock().unwrap_or_else(|p| p.into_inner());
        // İzin geri alınmış olabilir: abonelik dursa da yeniden bakılır.
        let listener = allowed_listener()?;
        if hub.0.is_none() {
            hub.0 = Some(subscribe(listener)?);
        }
        hub.1 += 1;
        let id = hub.1;
        SUBS.lock().unwrap_or_else(|p| p.into_inner()).push((id, Arc::new(changed)));
        Ok(Watch { id })
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        let mut hub = HUB.lock().unwrap_or_else(|p| p.into_inner());
        let empty = {
            let mut subs = SUBS.lock().unwrap_or_else(|p| p.into_inner());
            subs.retain(|(id, _)| *id != self.id);
            subs.is_empty()
        };
        if empty && let Some(h) = hub.0.take() {
            let _ = h.listener.RemoveNotificationChanged(h.token);
        }
    }
}

fn subscribe(listener: UserNotificationListener) -> Result<Hub, String> {
    use windows::Foundation::TypedEventHandler;
    // Abonelik, onu kuran iş parçacığından uzun yaşayabilir: COM alanı o bitince kapanmasın (bir kez, uygulama boyunca).
    static MTA: Once = Once::new();
    MTA.call_once(|| {
        let _ = unsafe { windows::Win32::System::Com::CoIncrementMTAUsage() };
    });
    let handler = TypedEventHandler::new(|_, _| {
        // Kilit altında çağrılmaz: tüketici bu sırada kendini bırakabilir.
        let subs: Vec<OnChange> = SUBS.lock().unwrap_or_else(|p| p.into_inner()).iter().map(|(_, f)| f.clone()).collect();
        for changed in subs {
            changed();
        }
        Ok(())
    });
    let token = listener.NotificationChanged(&handler).map_err(|e| describe_error(&e))?;
    Ok(Hub { listener, token })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_convert_to_unix_ms() {
        assert_eq!(ticks_to_unix_ms(EPOCH_DIFF_TICKS), 0);
        // 2026-12-16T00:00:00Z = 1_797_379_200_000 ms
        assert_eq!(ticks_to_unix_ms(EPOCH_DIFF_TICKS + 1_797_379_200_000 * 10_000), 1_797_379_200_000);
    }

    #[test]
    fn texts_split_into_title_and_body() {
        let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(split_texts(v(&["Ali", "Merhaba", " nasılsın "])), ("Ali".into(), "Merhaba\nnasılsın".into()));
        assert_eq!(split_texts(v(&["", "Başlık"])), ("Başlık".into(), String::new()));
        assert_eq!(split_texts(Vec::new()), (String::new(), String::new()));
    }

    /// "Tümünü temizle"nin yolu, yalnız testin kendi gönderdiği sessiz bildirimlerle: başka bildirime dokunulmaz.
    #[test]
    #[ignore]
    fn clears_every_given_note() {
        use windows::Data::Xml::Dom::XmlDocument;
        use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
        use windows::core::{HSTRING, h};
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let sender = HSTRING::from(r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe");
        let l = allowed_listener().unwrap();
        let before = toast_ids(&l).unwrap();
        let notifier = ToastNotificationManager::CreateToastNotifierWithId(&sender).unwrap();
        for _ in 0..6 {
            let xml = XmlDocument::new().unwrap();
            xml.LoadXml(h!("<toast><visual><binding template='ToastGeneric'><text>Deneme</text></binding></visual></toast>")).unwrap();
            let toast = ToastNotification::CreateToastNotification(&xml).unwrap();
            toast.SetSuppressPopup(true).unwrap();
            notifier.Show(&toast).unwrap();
        }
        std::thread::sleep(std::time::Duration::from_secs(2));
        let mine: Vec<u32> = list().unwrap().into_iter().filter(|n| sender == n.aumid.as_str() && !before.contains(&n.id)).map(|n| n.id).collect();
        assert_eq!(mine.len(), 6);
        assert_eq!(remove_each(&l, &mine).unwrap(), 0);
        let after = toast_ids(&l).unwrap();
        assert!(before.iter().all(|id| after.contains(id)), "başka bildirime dokunuldu");
    }

    /// Kurulu olmayan (unpackaged) exe'de dinleyici çalışıyor mu: `cargo test --lib notifs -- --ignored --nocapture`.
    /// Her adımın sonucunu yazar; çökmeden hata kodunu görmek için `expect` kullanılmaz.
    #[test]
    #[ignore]
    fn real_listener() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        println!("Current: {:?}", listener().map(|_| "tamam"));
        println!("GetAccessStatus: {:?}", access_status());
        println!("RequestAccessAsync: {:?}", request_access());
        match list() {
            Ok(items) => {
                println!("GetNotificationsAsync: {} bildirim", items.len());
                for n in items.iter().take(5) {
                    // Yalnız yerel denemede ekrana; log'a yazılmaz.
                    println!("  {} | {} | {} | {}", n.at, n.app, n.title, n.body.chars().take(40).collect::<String>());
                }
            }
            Err(e) => println!("GetNotificationsAsync: hata {e}"),
        }
    }
}
