//! Eylem kaydı ve genel onay merkezi.
//!
//! Arayüzün çağırdığı her komut `spec::ACTIONS`'ta adı, argüman şeması ve risk düzeyiyle durur. Zody
//! (ileride kural ayrıştırıcı, ses ve model) bir şey yapmak istediğinde komutu doğrudan değil
//! `actions_request` ile ister: argümanlar denetlenir, `Read`/`Safe` eylem hemen çalışır, `Confirm`
//! eylem bekleyen istek olur ve `actions://pending` ile arayüze gider; kullanıcı `actions_decide` ile
//! onaylar ya da reddeder. `Internal` eylemler (ajan onayı dahil) Zody'ye hiç açılmaz.
//!
//! Arayüzün kendi düğmeleri eskisi gibi komutları doğrudan çağırır; tıklayan zaten kullanıcıdır.
//! Ajanların izin istekleri kendi onay kartında kalır (`agents::state`).

pub mod access;
pub mod audit;
pub mod ops;
pub mod rules;
pub mod spec;

use std::sync::{Arc, Mutex, MutexGuard};

use serde::Serialize;
use serde_json::{Map, Value};
use tauri::{AppHandle, Emitter, Manager};

use crate::lang::{tr, trf};
use crate::agents::{AgentHub, now_ms};
use crate::media::MediaHub;
use crate::shelf::ShelfHub;
use crate::today::{Op, TodayHub};
use crate::{agents, autostart, controls, media, power, settings, shelf, sound, sources, system, today};
use spec::{Action, Call, Pending, Queue, Risk};

#[derive(Default)]
pub struct Center {
    queue: Mutex<Queue>,
}

impl Center {
    fn lock(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(|p| p.into_inner())
    }
}

pub fn init(app: &AppHandle) {
    app.manage(Center::default());
}

#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum Outcome {
    /// Çalıştı; `result` komutun döndürdüğü.
    Done { result: Value },
    /// Onay bekliyor.
    Pending { request: Pending },
    /// Kullanıcı reddetti.
    Denied,
}

/// Süresi dolan (2 dk) ve kuyruk dolunca düşen kartları denetim kaydına "zaman aşımı" diye yazar.
fn suresi_dolanlari_kaydet(app: &AppHandle) {
    let dolan = app.state::<Center>().lock().take_expired(now_ms());
    let seviye = access::erisim_seviyesi(app);
    for p in dolan {
        kaydet(app, seviye, &p.istek, p.action, &p.summary, "zaman aşımı", now_ms(), "iptal");
    }
}

fn publish(app: &AppHandle) {
    suresi_dolanlari_kaydet(app);
    let list = app.state::<Center>().lock().list(now_ms());
    let _ = app.emit("actions://pending", &list);
}

/// Yeni kart için tek seferlik süre bekçisi: kimse cevap vermese de süre dolunca kart düşer, arayüze ve denetim
/// kaydına yansır. Kart yokken hiçbir zamanlayıcı çalışmaz; kart başına bir iş parçacığı, dolunca biter.
fn sure_bekcisi(app: &AppHandle) {
    let app = app.clone();
    let _ = std::thread::Builder::new().name("zody-kart-suresi".into()).spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(spec::PENDING_TTL_MS + 500));
        publish(&app);
    });
}

/// Bekleyen tüm kartları siler (seviye düştü ya da acil durdurma).
pub fn clear_pending(app: &AppHandle) {
    app.state::<Center>().lock().clear();
    publish(app);
}

fn audit_dir(app: &AppHandle) -> Option<std::path::PathBuf> {
    settings::data_dir(app).map(|d| d.join("denetim"))
}

/// Denetim satırı yazar; yazılamazsa eylemi engellemez (kayıt yardımcıdır, kapı değil).
#[allow(clippy::too_many_arguments)]
fn kaydet(app: &AppHandle, seviye: spec::Erisim, istek: &str, eylem: &str, ozet: &str, onay: &str, onay_ms: u64, sonuc: &str) {
    let Some(dir) = audit_dir(app) else { return };
    // Yazılan metin ve mail gövdesi parola içerebilir: kayda yalnız eylemin adı gider, içerik yazılmaz.
    // Z6: yapılacaklar diskte şifreli; metni ne istek ne özet olarak düz kayda girer.
    let todo = eylem.starts_with("today.todo_");
    let ozet = if todo || matches!(eylem, "window.type" | "mail.draft") { "içerik kayda yazılmaz" } else { ozet };
    let istek = if todo && !istek.is_empty() { "içerik kayda yazılmaz" } else { istek };
    let (y, mo, d, h, mi, s, _) = crate::win::local_time();
    let kayit = audit::Kayit {
        t: now_ms(),
        zaman: format!("{h:02}:{mi:02}:{s:02}"),
        istek: istek.to_owned(),
        seviye: seviye.as_str().to_owned(),
        eylem: eylem.to_owned(),
        ozet: ozet.to_owned(),
        onay: onay.to_owned(),
        onay_ms,
        sonuc: sonuc.to_owned(),
    };
    let _ = audit::yaz(&dir, &format!("{y:04}-{mo:02}-{d:02}"), &kayit);
}

/// G4: telefondan gelen doğrulanmış (parmak izi + Keystore imzalı) eylemin kalıcı denetim satırı (Plan 3 · 2.5/8).
/// İçerik yazılmaz: yalnız cihaz (ad · kimlik), eylemin adı ve sonuç. Reddedilen eylem de yazılır.
pub fn kaydet_telefon(app: &AppHandle, cihaz: &str, eylem: &str, sonuc: &str) {
    let Some(dir) = audit_dir(app) else { return };
    let (y, mo, d, h, mi, s, _) = crate::win::local_time();
    let t = now_ms();
    let kayit = audit::Kayit {
        t,
        zaman: format!("{h:02}:{mi:02}:{s:02}"),
        istek: "telefondan".into(),
        seviye: "telefon".into(),
        eylem: "phone.action".into(),
        ozet: format!("{cihaz} telefondan {eylem}"),
        onay: "telefon (parmak izi)".into(),
        onay_ms: t,
        sonuc: sonuc.to_owned(),
    };
    let _ = audit::yaz(&dir, &format!("{y:04}-{mo:02}-{d:02}"), &kayit);
}

/// Seviye değişimi ve acil durdurma gibi tek satırlık kayıtlar.
pub fn kaydet_not(app: &AppHandle, seviye: spec::Erisim, eylem: &str, ozet: &str, onay: &str, sonuc: &str) {
    kaydet(app, seviye, "", eylem, ozet, onay, now_ms(), sonuc);
}

fn sonuc_metni(r: &Result<Value, String>) -> String {
    match r {
        Ok(_) => "ok".into(),
        Err(e) => format!("hata: {e}"),
    }
}

/// Kaydın tamamı (ayarlar sayfası, kural ayrıştırıcı ve testler için).
#[tauri::command]
pub fn actions_list() -> Vec<Action> {
    spec::ACTIONS.to_vec()
}

#[tauri::command]
pub fn actions_pending(app: AppHandle) -> Vec<Pending> {
    app.state::<Center>().lock().list(now_ms())
}

/// Son denetim kayıtları (en yeni önce). Yalnız arayüz.
#[tauri::command]
pub fn audit_recent(app: AppHandle, limit: Option<usize>) -> Vec<audit::Kayit> {
    audit_dir(&app).map(|d| audit::son(&d, limit.unwrap_or(50).min(200))).unwrap_or_default()
}

/// Denetim kaydını siler; silinen dosya sayısı döner. Yalnız arayüz.
#[tauri::command]
pub fn audit_clear(app: AppHandle) -> usize {
    audit_dir(&app).map(|d| audit::temizle(&d)).unwrap_or(0)
}

/// Onay kartı gerekir mi: Confirm her zaman; tek istisna, kullanıcının Ayarlar'dan "Uygulama açarken onay iste"yi kapattığı
/// `app.open`. Dış içerik yüzünden zorunlu kart (`zorunlu`) bu ayarla da kalkmaz.
pub(crate) fn kart_gerekir_mi(action: &Action, zorunlu: bool, kartsiz_app_open: bool) -> bool {
    zorunlu || (action.risk == Risk::Confirm && !(action.name == "app.open" && kartsiz_app_open))
}

/// Ortak yol: onay gerekiyorsa sıraya, değilse çalıştır. Hem arayüz/sohbet isteği hem araç çağrısı buradan geçer.
async fn dispatch(app: &AppHandle, action: &'static Action, args: Map<String, Value>, source: &str, istek: &str, zorunlu_kart: bool) -> Result<Outcome, String> {
    let seviye = access::erisim_seviyesi(app);
    let call = spec::plan(action, args.clone())?;
    // Engelli uygulama (kabuk, terminal…) iki modda da karta bile girmeden reddedilir.
    if action.name == "app.open" && let Some(ad) = args.get("name").and_then(Value::as_str) && ops::acma_yasak(ad) {
        return Err(trf!("\"{0}\" Zody tarafından açılmaz (kabuk ve sistem araçları).", ad));
    }
    let kartsiz_app_open = action.name == "app.open" && settings::current(app).brain.app_open_no_confirm;
    if kart_gerekir_mi(action, zorunlu_kart, kartsiz_app_open) {
        let request = app.state::<Center>().lock().push(action, args, source, istek, now_ms());
        publish(app);
        sure_bekcisi(app);
        kaydet(app, seviye, istek, action.name, &request.summary, "bekliyor", 0, "bekliyor");
        return Ok(Outcome::Pending { request });
    }
    let ozet = spec::describe(action, &args);
    let sonuc = run(app, call).await;
    kaydet(app, seviye, istek, action.name, &ozet, "gerekmedi", 0, &sonuc_metni(&sonuc));
    sonuc.map(|result| Outcome::Done { result })
}

/// Arayüzün/sohbetin eylem isteği (kullanıcının yazdığı komutlar). Onay gerekmiyorsa hemen çalışır, gerekiyorsa
/// sıraya girer. Zody'nin araç çağrıları buradan değil `arac_calistir`'dan geçer (seviye kapısı orada).
#[tauri::command]
pub async fn actions_request(app: AppHandle, action: String, args: Option<Value>, source: Option<String>) -> Result<Outcome, String> {
    let action = spec::find(&action).ok_or(tr("Bilinmeyen eylem."))?;
    let args = spec::validate(action, &args.unwrap_or(Value::Null))?;
    let source = source.unwrap_or_else(|| "zody".into());
    let zorunlu = ses_karti(&source, action);
    dispatch(&app, action, args, &source, &source, zorunlu).await
}

/// Sesle gelen istek (SES_PLANI §6 kural 5): ses onay vermez ve ek yetki sağlamaz. Yalnız okuma eylemleri doğrudan
/// çalışır; Güvenli (müzik, zamanlayıcı…) dahil her değişiklik kart ister. Ayarlardaki "kartsız uygulama aç" da
/// sese uygulanmaz.
pub(crate) fn ses_karti(source: &str, action: &Action) -> bool {
    source == "voice" && action.risk != Risk::Read
}

/// Zody'nin araç çağrısı (araç sunucusundan). `rules::hazirla` kapısından geçmiş olmalıdır; burada seviye
/// bir kez daha denetlenir. Dış içerik bayrağı varsa Güvenli eylemler de kart ister.
pub async fn arac_calistir(app: &AppHandle, tur: &rules::Tur, action: &'static Action, args: Map<String, Value>) -> Result<Outcome, String> {
    if !rules::izinli(access::erisim_seviyesi(app), action) {
        return Err(rules::Red::Izinsiz.ileti());
    }
    let kaynak = if tur.ses { "voice" } else { "zody" };
    dispatch(app, action, args, kaynak, &tur.istek, rules::kart_gerekir(action, tur.dis_icerik || tur.ses)).await
}

/// Bekleyen isteğe kullanıcının kararı. Yalnız arayüzün onay kartı çağırır; Zody ve ses çağırmaz.
#[tauri::command]
pub async fn actions_decide(app: AppHandle, window: tauri::WebviewWindow, id: u64, allow: bool) -> Result<Outcome, String> {
    // Onay yalnız adadaki karttan verilir (derin analiz 3-#12): başka pencere onay kapısını atlayamaz.
    if window.label() != crate::island::LABEL {
        return Err(tr("Bu pencereden kullanılamaz.").into());
    }
    let pending = app.state::<Center>().lock().take(id, now_ms());
    publish(&app);
    let pending = pending.ok_or(tr("Bu istek artık geçerli değil."))?;
    let seviye = access::erisim_seviyesi(&app);
    let kim_ne_zaman = now_ms();
    if !allow {
        kaydet(&app, seviye, &pending.istek, pending.action, &pending.summary, "reddedildi", kim_ne_zaman, "reddedildi");
        return Ok(Outcome::Denied);
    }
    let action = spec::find(pending.action).ok_or(tr("Bilinmeyen eylem."))?;
    let sonuc = run(&app, spec::plan(action, pending.args)?).await;
    kaydet(&app, seviye, &pending.istek, pending.action, &pending.summary, "kullanıcı", kim_ne_zaman, &sonuc_metni(&sonuc));
    sonuc.map(|result| Outcome::Done { result })
}

fn text(args: &Map<String, Value>, name: &str) -> String {
    args.get(name).and_then(Value::as_str).unwrap_or_default().to_owned()
}

fn int(args: &Map<String, Value>, name: &str) -> Option<u64> {
    args.get(name).and_then(Value::as_u64)
}

fn flag(args: &Map<String, Value>, name: &str) -> Option<bool> {
    args.get(name).and_then(Value::as_bool)
}

fn json<T: Serialize>(value: T) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|e| e.to_string())
}

/// Engelleyici işi Tauri'nin bloklayan havuzunda çalıştırır (async iş parçacıkları tıkanmasın).
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|_| tr("İş yarıda kaldı.").to_owned())?
}

/// Denetlenmiş çağrıyı arkasındaki komutla çalıştırır; komutun kendi denetimleri (özellik kapalı vb.)
/// aynen geçerli. Argümanlar `spec::validate`'ten geçtiği için burada tür ve sınır sorunu yoktur.
async fn run(app: &AppHandle, call: Call) -> Result<Value, String> {
    let (command, a) = match call {
        Call::Today(op) => {
            let op: Op = serde_json::from_value(op).map_err(|e| e.to_string())?;
            return json(today::today_apply(app.state::<Arc<TodayHub>>(), op)?);
        }
        Call::Direct { command, args } => (command, args),
    };
    let agents = || app.state::<Arc<AgentHub>>();
    match command {
        "music_snapshot" => json(media::music_snapshot(app.state::<Arc<MediaHub>>())),
        "music_control" => json(media::music_control(app.state::<Arc<MediaHub>>(), text(&a, "action"))?),
        "music_seek" => json(media::music_seek(app.state::<Arc<MediaHub>>(), int(&a, "positionMs").unwrap_or(0))?),
        "controls_read" => json(controls::controls_read().await?),
        "controls_volume" => {
            let level = int(&a, "level").map(|n| n.min(100) as u8);
            json(controls::change_volume(level, flag(&a, "muted"), None).await?)
        }
        "controls_radio" => json(controls::controls_radio(text(&a, "kind"), flag(&a, "on").unwrap_or(false)).await?),
        "controls_dark" => json(controls::controls_dark(flag(&a, "on").unwrap_or(false)).await?),
        "controls_outputs" => json(controls::controls_outputs().await?),
        "controls_output" => json(controls::controls_output(text(&a, "id")).await?),
        "controls_open" => json(controls::controls_open(text(&a, "page"))?),
        "open_task_manager" => json(system::open_task_manager()?),
        "apps_launch" => json(crate::apps::apps_launch(app.clone(), text(&a, "id"))?),
        "power_status" => json(power::power_status()),
        "sound_quiet" => json(sound::sound_quiet()),
        "today_snapshot" => json(today::today_snapshot(app.state::<Arc<TodayHub>>())),
        "shelf_snapshot" => json(shelf::shelf_snapshot(app.state::<Arc<ShelfHub>>())),
        "shelf_remove" => json(shelf::shelf_remove(app.state::<Arc<ShelfHub>>(), int(&a, "id"))),
        "shelf_reveal" => json(shelf::shelf_reveal(app.state::<Arc<ShelfHub>>(), int(&a, "id").unwrap_or(0))?),
        "agents_snapshot" => json(agents::agents_snapshot(agents())),
        "agents_focus" => json(agents::agents_focus(agents(), text(&a, "session")).await?),
        "agents_open" => json(agents::agents_open(agents(), text(&a, "session"), text(&a, "target"))?),
        "agents_note" => json(agents::agents_note(app.clone(), agents(), text(&a, "session"), text(&a, "text"), flag(&a, "now").unwrap_or(false))?),
        "agents_note_remove" => json(agents::agents_note_remove(agents(), text(&a, "session"), int(&a, "id").unwrap_or(0))?),
        "agents_task" => json(agents::agents_task(app.clone(), agents(), text(&a, "session"), text(&a, "text"))?),
        "agents_limit_resume" => json(agents::agents_limit_resume(agents(), text(&a, "session"))?),
        "agents_limit_dismiss" => {
            agents::agents_limit_dismiss(agents(), text(&a, "session"));
            Ok(Value::Null)
        }
        "sources_snapshot" => json(sources::sources_snapshot()),
        "source_action" => json(sources::source_action(text(&a, "id"), text(&a, "itemId"), text(&a, "action")).await?),
        "source_preview" => json(sources::source_preview(text(&a, "id"), text(&a, "itemId")).await?),
        "source_refresh" => json(sources::source_refresh(app.clone(), text(&a, "id")).await?),
        "get_settings" => json(settings::get_settings(app.state())),
        "open_settings" => {
            settings::open_settings(app.clone(), None).await;
            Ok(Value::Null)
        }
        "open_data_folder" => json(settings::open_data_folder(app.clone())?),
        "lang_get" => json(crate::lang::lang_get()),
        "autostart_get" => json(autostart::autostart_get()),
        "autostart_set" => json(autostart::autostart_set(app.clone(), flag(&a, "enabled").unwrap_or(false))?),
        // Faz 13b
        "web_open" => json(ops::web_open(text(&a, "url"))?),
        "web_search" => json(ops::web_search(text(&a, "query"), a.get("engine").and_then(Value::as_str).map(str::to_owned))?),
        "claude_chat" => json(ops::claude_chat(text(&a, "text"))?),
        // Başlat menüsü taraması + PowerShell (~1 sn) ve dosya kopyalama engelleyicidir: async iş parçacığı yerine bloklayan havuzda (1-P1-02, 3-#11).
        "app_open" => {
            let name = text(&a, "name");
            json(blocking(move || ops::app_open(name)).await?)
        }
        "app_close" => json(ops::app_close(text(&a, "name"))?),
        "files_copy" => {
            let (app, source, target) = (app.clone(), text(&a, "source"), text(&a, "targetDir"));
            json(blocking(move || ops::files_copy(app, source, target)).await?)
        }
        "files_move" => {
            let (app, source, target) = (app.clone(), text(&a, "source"), text(&a, "targetDir"));
            json(blocking(move || ops::files_move(app, source, target)).await?)
        }
        "window_type" => json(ops::window_type(text(&a, "text"))?),
        "mail_draft" => json(ops::mail_draft(a.get("to").and_then(Value::as_str).map(str::to_owned), text(&a, "subject"), text(&a, "body"))?),
        _ => Err(tr("Bu eylem Zody'ye kapalı.").into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sesle_gelen_istek_okuma_disinda_kart_ister() {
        for action in spec::ACTIONS.iter() {
            assert_eq!(ses_karti("voice", action), action.risk != Risk::Read, "{}", action.name);
            assert!(!ses_karti("zody", action));
        }
        // Model beyninin sesli turu: araç çağrıları da aynı kurala uyar (dış içerik bayrağı sonradan değişse bile).
        let mut sesli = rules::Tur::yeni("ilk 3 forku analiz et", true);
        sesli.ses = true;
        // (Internal eylemler araç listesinde hiç yok: `rules::izinli` hiçbir seviyede geçirmez.)
        for action in spec::ACTIONS.iter().filter(|a| a.risk != Risk::Internal) {
            assert_eq!(rules::kart_gerekir(action, sesli.dis_icerik || sesli.ses), action.risk != Risk::Read, "{}", action.name);
        }
        let app_open = spec::find("app.open").expect("var");
        assert!(kart_gerekir_mi(app_open, ses_karti("voice", app_open), true), "kartsız açma ayarı sese uygulanmaz");
    }

    /// Yalnız Windows'ta derlenir (Tauri): `today.*` eylemlerinin planı gerçek `today::Op`'a çevrilmeli.
    #[test]
    fn today_plans_parse_as_ops() {
        for action in spec::ACTIONS.iter().filter(|a| a.command == "today_apply") {
            let args: Map<String, Value> = action
                .args
                .iter()
                .map(|arg| {
                    let value = match arg.name {
                        "date" => Value::from("2026-10-21"),
                        "time" => Value::from("10:00"),
                        "id" | "minutes" => Value::from(5),
                        _ => Value::from("deneme"),
                    };
                    (arg.name.to_owned(), value)
                })
                .collect();
            let Call::Today(op) = spec::plan(action, args).unwrap() else { panic!("{}", action.name) };
            serde_json::from_value::<Op>(op).unwrap_or_else(|e| panic!("{}: {e}", action.name));
        }
    }
}

#[cfg(test)]
mod app_open_ayari {
    use super::*;

    #[test]
    fn app_open_karti_yalniz_ayarla_kalkar() {
        let a = spec::find("app.open").unwrap();
        assert!(kart_gerekir_mi(a, false, false), "varsayılan: kartlı");
        assert!(!kart_gerekir_mi(a, false, true), "ayar açık: kartsız");
        assert!(kart_gerekir_mi(a, true, true), "dış içerik zorunlu kartı ayarla kalkmaz");
        let kapat = spec::find("app.close").unwrap();
        assert!(kart_gerekir_mi(kapat, false, true), "ayar yalnız app.open için");
    }
}
