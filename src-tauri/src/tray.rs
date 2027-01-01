//! Sistem tepsisi: ayarlar, adayı gizle/göster, sesler, Windows ile başlat, Windows görev çubuğunu geri getir ve çıkış.

use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::lang::tr;
use crate::autostart::{self, Autostart};
use crate::{debuglog, island, profiles, settings, sound, sources};

/// Ayarlar penceresinden yapılan değişikliğin menüdeki işarete yansıması için.
struct AutostartItem(CheckMenuItem<Wry>);
struct SoundItem(CheckMenuItem<Wry>);
struct SourcesItem(CheckMenuItem<Wry>);
/// Görünüm profilleri (profiles.rs); öğeler her değişiklikte yeniden kurulur.
struct ProfilesItem(Submenu<Wry>);
/// Profil öğesinin kimliği: bu ön ek ve profilin numarası.
const PROFILE: &str = "profile-";
/// İşareti olmayan öğeler: ayarlar, adayı gizle/göster, görev çubuğu, çıkış (dil değişince yazıları yenilenir).
struct PlainItems([MenuItem<Wry>; 4]);

fn toggle_text(hidden: bool) -> &'static str {
    if hidden { tr("Adayı göster") } else { tr("Adayı gizle") }
}

pub fn init(app: &AppHandle, sound_on: bool) -> tauri::Result<()> {
    let start = autostart::status();
    let open = MenuItem::with_id(app, "settings", tr("Ayarlar…"), true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", toggle_text(false), true, None::<&str>)?;
    let login = CheckMenuItem::with_id(app, "autostart", tr("Windows ile başlat"), start.available, start.enabled, None::<&str>)?;
    let sound = CheckMenuItem::with_id(app, "sound", tr("Sesler"), true, sound_on, None::<&str>)?;
    // Kaynaklar (Mail, GitHub) açıkken: işaretliyken hiçbir kaynak ağa çıkmaz (bu oturum için).
    let sources_on = settings::current(app).features.sources;
    let pause = CheckMenuItem::with_id(app, "sources", tr("Kaynakları duraklat"), sources_on, false, None::<&str>)?;
    // Kaçış yolu: dock Windows görev çubuğunu gizlediyse her durumda geri getirir.
    let taskbar = MenuItem::with_id(app, "taskbar", tr("Windows görev çubuğunu geri getir"), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", tr("Çıkış"), true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let looks = Submenu::with_id(app, "profiles", tr("Profil"), true)?;
    fill_profiles(app, &looks)?;
    let menu = Menu::with_items(app, &[&open, &toggle, &looks, &sound, &pause, &login, &taskbar, &separator, &quit])?;
    app.manage(AutostartItem(login));
    app.manage(SoundItem(sound));
    app.manage(SourcesItem(pause));
    app.manage(ProfilesItem(looks));
    app.manage(PlainItems([open, toggle.clone(), taskbar, quit]));

    let mut builder = TrayIconBuilder::with_id("zodyvel").tooltip("Zodyvel").menu(&menu).show_menu_on_left_click(false);
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "settings" => settings::open_window(app),
            "toggle" => {
                let hidden = island::toggle_user_hidden(app);
                let _ = toggle.set_text(toggle_text(hidden));
            }
            "autostart" => {
                // Menü işareti tıklamayla zaten değişti; gerçek durum kayıttan okunup geri yazılır.
                let wanted = !autostart::status().enabled;
                let _ = autostart::apply(app, wanted);
            }
            // İşaret, ayar kaydedilince `sync_sound` ile gerçek duruma getirilir.
            "sound" => sound::toggle(app),
            "sources" => {
                let paused = sources::toggle_paused(app);
                sync_sources(app, settings::current(app).features.sources, paused);
            }
            "taskbar" => crate::dock::restore_now(app),
            "quit" => app.exit(0),
            id => {
                if let Some(id) = id.strip_prefix(PROFILE).and_then(|id| id.parse().ok()) {
                    let app = app.clone();
                    std::thread::spawn(move || {
                        if let Err(e) = profiles::switch_to(&app, id) {
                            debuglog::line(format!("profil: tepsiden geçilemedi: {e}"));
                        }
                    });
                }
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                settings::open_window(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// Menü öğelerine ana iş parçacığında dokunulur.
fn fill_profiles(app: &AppHandle, menu: &Submenu<Wry>) -> tauri::Result<()> {
    while menu.remove_at(0)?.is_some() {}
    let (active, list) = profiles::names(app);
    for (id, name) in &list {
        // "&" Windows menüsünde kısayol harfi sayılır.
        menu.append(&CheckMenuItem::with_id(app, format!("{PROFILE}{id}"), name.replace('&', "&&"), true, *id == active, None::<&str>)?)?;
    }
    menu.set_enabled(list.len() > 1)
}

/// Profil eklendi, silindi, adı ya da seçimi değişti.
pub fn sync_profiles(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(item) = handle.try_state::<ProfilesItem>() {
            let _ = fill_profiles(&handle, &item.0);
        }
    });
}

/// Dil değişti: menünün yazıları yeniden yazılır (ana iş parçacığında, beklemeden).
pub fn sync_lang(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(PlainItems([open, toggle, taskbar, quit])) = handle.try_state::<PlainItems>().as_deref() {
            let _ = open.set_text(tr("Ayarlar…"));
            let _ = toggle.set_text(toggle_text(island::user_hidden(&handle)));
            let _ = taskbar.set_text(tr("Windows görev çubuğunu geri getir"));
            let _ = quit.set_text(tr("Çıkış"));
        }
        if let Some(item) = handle.try_state::<AutostartItem>() {
            let _ = item.0.set_text(tr("Windows ile başlat"));
        }
        if let Some(item) = handle.try_state::<SoundItem>() {
            let _ = item.0.set_text(tr("Sesler"));
        }
        if let Some(item) = handle.try_state::<SourcesItem>() {
            let _ = item.0.set_text(tr("Kaynakları duraklat"));
        }
        if let Some(item) = handle.try_state::<ProfilesItem>() {
            let _ = item.0.set_text(tr("Profil"));
        }
    });
}

pub fn sync_autostart(app: &AppHandle, state: &Autostart) {
    if let Some(item) = app.try_state::<AutostartItem>() {
        let _ = item.0.set_checked(state.enabled);
    }
}

pub fn sync_sound(app: &AppHandle, on: bool) {
    if let Some(item) = app.try_state::<SoundItem>() {
        let _ = item.0.set_checked(on);
    }
}

/// Kaynaklar kapalıyken "Kaynakları duraklat" soluk durur.
pub fn sync_sources(app: &AppHandle, enabled: bool, paused: bool) {
    if let Some(item) = app.try_state::<SourcesItem>() {
        let _ = item.0.set_enabled(enabled);
        let _ = item.0.set_checked(paused);
    }
}
