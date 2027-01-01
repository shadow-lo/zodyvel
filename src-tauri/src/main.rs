#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod agents;
mod apps;
mod ask;
mod autostart;
mod awake;
mod beyinyeri;
mod brain;
mod calls;
mod cember;
mod controls;
mod debuglog;
mod display;
mod dock;
mod island;
mod backdrop;
mod island_glass;
mod lang;
mod jobs;
mod launcher;
mod localgit;
mod lyrics;
mod media;
mod media_focus;
mod mixer;
mod msg_photo;
mod notif_open;
mod notifs;
mod osd;
mod parts;
mod phone;
mod pointer;
mod power;
mod privacy;
mod profiles;
mod redact;
mod remote;
mod report;
mod secrets;
mod settings;
mod shelf;
mod shortcuts;
mod sites;
mod sound;
mod sources;
mod start;
mod store;
mod system;
mod takeover;
mod tasks;
mod today;
mod tray;
mod updater;
mod usage;
mod water;
mod weather;
mod widgets;
mod win;
mod win_notes;
mod winkey;
mod winsettings;

use tauri::RunEvent;

fn main() {
    // Dock bekçisi (`Zodyvel.exe --watchdog <pid>`): ayrı, küçük bir süreç; tek örnek kilidine girmez.
    if let Some(pid) = dock::watchdog::parse_args(std::env::args()) {
        dock::watchdog::run(pid);
        return;
    }
    // Elle kurtarma (`Zodyvel.exe --taskbar-restore`, D6): Windows görev çubuğunu geri getirir ve çıkar. Çalışan
    // Zodyvel'e dokunmaz; o işaretin silindiğini görüp dock'u kendisi kapatır.
    if dock::watchdog::is_restore(std::env::args()) {
        // Çıkış kodu kurulum ve `pnpm yenile` için: 0 çubuk görünüyor.
        std::process::exit(i32::from(!dock::watchdog::restore_now()));
    }
    takeover::close_other_copies();
    let app = tauri::Builder::default()
        // Ham fare/klavye kaydı kapalı (kullanılmıyor): kayıt varken Zodyvel'in bir penceresi odaktaysa Windows kendi
        // klavye kancalarımızı çağırmaz; Win tuşu Windows'un menüsünü açar, ses tuşları ve Win+1…9 bize gelmez.
        .device_event_filter(tauri::DeviceEventFilter::Always)
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            // `Zodyvel.exe --kis-daveti`: açık Zodyvel kış davetini gösterir (src/island/shell/winter.svelte.ts).
            if args.iter().any(|a| a == "--kis-daveti") {
                let _ = tauri::Emitter::emit_to(app, "island", "island://winter", ());
            } else {
                settings::open_window(app);
            }
        }))
        .manage(island::Shared::default())
        .manage(usage::UsageHub::default())
        .manage(updater::Pending::default())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .register_uri_scheme_protocol("zart", media::art_protocol)
        .invoke_handler(tauri::generate_handler![
            island::island_update,
            island::island_typing,
            island::island_prewarm,
            island::island_pointer_inside,
            island::island_screens,
            island::island_place,
            island_glass::island_glass,
            island_glass::island_shot,
            dock::dock_get,
            dock::dock_set,
            dock::dock_start_menu,
            dock::dock_show_desktop,
            dock::guard::dock_pong,
            dock::power::dock_power,
            dock::dock_zody_set,
            dock::dock_zody_get,
            dock::dock_pixel,
            dock::dock_zody_open,
            dock::dock_zody_at,
            dock::dock_search,
            dock::dock_tasks,
            dock::dock_click,
            dock::dock_new,
            dock::dock_close,
            dock::dock_pin,
            dock::dock_unpin,
            dock::dock_move,
            dock::dock_icon,
            dock::dock_layout,
            dock::menu::dock_menu,
            dock::menu::dock_menu_get,
            dock::menu::dock_menu_pick,
            dock::menu::dock_menu_close,
            dock::dock_flyout,
            dock::dock_flyout_kind,
            dock::dock_flyout_hide,
            backdrop::dock_backdrop,
            backdrop::dock_region,
            dock::dock_windows_calendar,
            dock::panels::dock_flyout_fit,
            dock::panels::weather_get,
            dock::panels::notifs_status,
            dock::panels::notifs_request_access,
            dock::panels::notifs_list,
            dock::panels::notifs_remove,
            dock::panels::notifs_clear,
            dock::panels::notifs_open,
            dock::panels::notifs_icon,
            win_notes::win_notes_apps,
            win_notes::messages_open,
            dock::panels::mixer_list,
            dock::panels::mixer_level,
            dock::panels::mixer_mute,
            dock::panels::mixer_icon,
            dock::dock_reveal,
            dock::dock_shape,
            dock::peek::dock_preview_show,
            dock::peek::dock_preview_hover,
            dock::peek::dock_preview_slots,
            dock::peek::dock_preview_focus,
            dock::peek::dock_preview_close,
            dock::peek::dock_preview_hide,
            dock::peek::dock_preview_state,
            dock::tray::dock_tray_list,
            dock::tray::dock_tray_click,
            dock::quit::dock_tray_quit,
            dock::endtask::dock_end_task,
            dock::badges::dock_badges,
            start::start_close,
            start::start_view,
            start::start_shot,
            start::start_frame,
            start::start_focus,
            start::start_apps,
            start::start_open,
            start::start_reveal,
            start::start_icon,
            start::start_pins_seed,
            start::start_pins_set,
            start::start_settings,
            start::start_setting_open,
            start::start_web,
            start::start_url,
            start::start_island,
            start::start_ask,
            start::start_files,
            start::start_file,
            start::start_folder,
            start::start_project_set,
            start::start_project_open,
            start::start_project_folder,
            start::start_power,
            start::start_widgets_set,
            start::start_todo,
            start::start_timer,
            start::start_note,
            start::start_usage,
            start::start_changes,
            settings::get_settings,
            settings::update_settings,
            settings::open_settings,
            settings::open_data_folder,
            profiles::profiles_get,
            profiles::profiles_use,
            profiles::profiles_add,
            profiles::profiles_rename,
            profiles::profiles_remove,
            profiles::profiles_restore,
            updater::update_check,
            updater::update_state,
            updater::update_download,
            updater::update_install,
            updater::update_dismiss,
            cember::cember_content,
            cember::cember_opening,
            cember::cember_close,
            cember::cember_frame,
            cember::cember_icon,
            cember::cember_pick,
            cember::cember_live,
            cember::edit::cember_edit_open,
            cember::edit::cember_edit_apps,
            cember::edit::cember_edit_icon,
            cember::edit::cember_edit_pick,
            cember::edit::cember_edit_web,
            cember::edit::cember_edit_first,
            cember::edit::cember_edit_save,
            cember::edit::cember_edit_close,
            ask::ask_hide,
            ask::ask_size,
            ask::ask_send,
            ask::ask_decide,
            ask::ask_island,
            apps::apps_pick,
            apps::apps_add,
            apps::apps_launch,
            apps::apps_import_windows,
            actions::ops::brain_pick_folder,
            apps::apps_icon,
            launcher::launcher_apps,
            launcher::launcher_open,
            launcher::launcher_icon,
            launcher::launcher_settings,
            launcher::launcher_setting_open,
            launcher::launcher_release,
            launcher::launcher_web,
            launcher::launcher_url,
            lang::lang_get,
            autostart::autostart_get,
            autostart::autostart_set,
            shortcuts::shortcuts_status,
            shortcuts::shortcuts_arm,
            shortcuts::shortcuts_pause,
            sound::sound_play,
            sound::sound_preview,
            sound::sound_quiet,
            sound::sound_upload,
            system::open_task_manager,
            system::system_quiet,
            system::input_away,
            system::input_back,
            power::power_status,
            power::power_present,
            calls::calls_now,
            calls::calls_ringing,
            calls::calls_action,
            calls::calls_icon,
            privacy::privacy_now,
            report::report_info,
            report::report_debug,
            report::report_mark,
            system::system_watch,
            system::widgets_system,
            today::today_snapshot,
            today::today_apply,
            today::modes_pick_app,
            usage::usage_summary,
            water::water_get,
            water::water_days,
            water::water_log,
            widgets::widgets_region,
            widgets::widgets_edit,
            widgets::widgets_editing,
            dock::dock_editing,
            dock::dock_tiles,
            agents::dock_ai_focus,
            agents::dock_ai_rows,
            agents::dock_ai_go,
            agents::widgets_agents,
            widgets::widgets_drawer_hidden,
            widgets::widgets_drawer_pin,
            widgets::widgets_rail,
            widgets::widgets_gauges,
            widgets::widgets_drawer_view,
            widgets::widgets_screens,
            widgets::widgets_map,
            widgets::widgets_notch_live,
            widgets::widgets_drag,
            widgets::widgets_layout,
            widgets::widgets_note,
            widgets::widgets_typing,
            widgets::widgets_open,
            shelf::shelf_snapshot,
            shelf::shelf_remove,
            shelf::shelf_reveal,
            shelf::shelf_drag_out,
            shelf::shelf_target,
            shelf::shelf_send,
            media::music_snapshot,
            media::music_control,
            media::music_seek,
            media::music_focus,
            controls::controls_read,
            controls::controls_radio,
            controls::controls_volume,
            controls::controls_dark,
            controls::controls_outputs,
            controls::controls_output,
            controls::controls_open,
            controls::controls_screenshot,
            controls::controls_screenshot_open,
            agents::agents_snapshot,
            agents::agents_watch,
            agents::zody_state_now,
            agents::agents_decide,
            agents::agents_demo,
            lyrics::music_lyrics,
            agents::agents_answer,
            agents::agents_pass,
            agents::agents_step,
            agents::agents_request_diff,
            agents::agents_focus,
            agents::agents_note,
            agents::agents_task,
            agents::agents_note_remove,
            agents::agents_limit_resume,
            agents::agents_limit_dismiss,
            agents::agents_denied_retry,
            agents::agents_denied_dismiss,
            agents::agents_open,
            brain::brain_status,
            brain::brain_check_login,
            brain::brain_ask,
            brain::brain_stop,
            phone::phone_status,
            phone::phone_pair_start,
            phone::phone_pair_confirm,
            phone::phone_pair_cancel,
            phone::phone_revoke,
            phone::phone_revoke_all,
            phone::phone_retry,
            phone::phone_send_file,
            phone::phone_xfer_cancel,
            agents::agents_editor_present,
            usage::usage_session,
            agents::recall::recall_list,
            agents::recall::recall_put,
            agents::setup::connections_inspect,
            agents::setup::connections_prepare,
            agents::setup::connections_apply,
            agents::statusline::statusline_inspect,
            agents::statusline::statusline_prepare,
            agents::statusline::plan_accounts,
            agents::statusline::plan_usage_open,
            actions::actions_list,
            actions::actions_pending,
            actions::actions_request,
            actions::actions_decide,
            actions::access::access_get,
            actions::access::access_set,
            remote::ui::remote_info,
            remote::ui::remote_state,
            remote::ui::remote_set_experimental,
            remote::ui::remote_candidates,
            remote::ui::remote_start,
            remote::ui::remote_resume,
            remote::ui::remote_allow_app,
            remote::ui::remote_confirm_card,
            remote::ui::remote_remove_app,
            remote::ui::remote_stop,
            remote::ui::remote_startup_note,
            actions::audit_recent,
            actions::audit_clear,
            tasks::list_recent_projects,
            tasks::list_closed_sessions,
            tasks::pick_folder,
            tasks::start_task,
            tasks::resume_session,
            tasks::task_stop,
            jobs::jobs_start,
            jobs::jobs_list,
            jobs::jobs_chips,
            jobs::jobs_get,
            jobs::jobs_stop,
            jobs::jobs_pin,
            jobs::jobs_delete,
            jobs::jobs_clear,
            jobs::jobs_pick_folder,
            jobs::jobs_fork_link,
            jobs::jobs_merge_ask,
            jobs::jobs_merge_start,
            jobs::jobs_merge_show,
            jobs::jobs_merge_apply,
            jobs::jobs_merge_pr,
            jobs::jobs_merge_drop,
            jobs::small::jobs_saved_list,
            jobs::small::jobs_saved_save,
            jobs::small::jobs_saved_remove,
            sources::github::zody::zody_github_status,
            sources::github::zody::zody_github_enable,
            sources::github::zody::zody_github_check,
            sources::github::zody::zody_github_token_save,
            sources::github::zody::zody_github_token_forget,
            sources::github::zody::zody_github_repos,
            sources::github::zody::zody_github_repo_stats,
            jobs::nobet::zody_watch_enable,
            jobs::nobet::zody_watch_review,
            jobs::nobet::zody_watch_auto_review,
            jobs::nobet::zody_watch_checks,
            jobs::nobet::widgets_nobet,
            weather::widgets_weather,
            weather::weather_set_city,
            sources::sources_snapshot,
            sources::source_action,
            sources::source_preview,
            sources::source_refresh,
            sources::source_connect,
            sources::source_disconnect,
            sources::source_open_link,
            sites::sites_status,
            localgit::git_overview,
            localgit::git_commit,
            localgit::git_push,
            localgit::git_discard,
            localgit::git_fetch,
            localgit::git_pull,
            localgit::git_open_folder,
            localgit::git_pick_folder,
            localgit::git_desktop_repos,
        ])
        .setup(|app| {
            let handle = app.handle();
            let current = settings::init(handle)?;
            agents::init(handle, current.modules.agents);
            awake::configure(handle);
            tasks::init(handle);
            jobs::init(handle);
            phone::init(handle, current.modules.phone);
            brain::init(handle, current.modules.brain);
            media::init(handle, current.modules.music);
            system::init(handle);
            today::init(handle)?;
            shelf::init(handle, current.features.shelf)?;
            widgets::init(handle, current.features.widgets);
            island::init(handle)?;
            actions::init(handle);
            remote::ui::init(handle);
            sources::init(handle);
            sites::configure(handle, &current);
            agents::statusline::configure(handle);
            shortcuts::init(handle, &current.active_shortcuts());
            osd::configure(handle, current.island.volume_osd);
            win_notes::configure(handle);
            calls::configure(handle, &current.calls);
            privacy::configure(handle, current.privacy_wants());
            dock::init(handle);
            start::configure(handle, current.start.enabled);
            // Dock ve Başlat okundu: yalnız widget'ta kullanılan modüller şimdi açılır.
            parts::sync(handle);
            cember::init(handle, current.features.ring_menu);
            tray::init(handle, current.island.sound)?;
            updater::init(handle);
            if let Some(dir) = settings::data_dir(handle).map(|d| d.join("icons")) {
                let _ = std::thread::Builder::new().name("zodyvel-icon-prune".into()).spawn(move || apps::prune_icon_cache(&dir));
            }
            sound::play(handle, sound::Cue::Hello);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Zodyvel başlatılamadı");

    app.run(|app, event| match event {
        // Ayarlar penceresi kapanınca uygulama kapanmasın; çıkış yalnız tepsiden.
        RunEvent::ExitRequested { api, code: None, .. } => api.prevent_exit(),
        RunEvent::Exit => shutdown(app),
        _ => {}
    });
}

/// Düzenli kapanış (1-H1-06): Zody beyninin AI aracı süreci kapanır, telefon köprüsü dinlemeyi bırakıp duyurusunu
/// geri çeker, ses kancası ve medya abonelikleri bırakılır. En çok 2 sn beklenir; takılan modül çıkışı tutmaz.
fn shutdown(app: &tauri::AppHandle) {
    use tauri::Manager;
    // Windows görev çubuğu ve dock yeri: önce, ana iş parçacığında (app bar kaydı ona bağlı).
    dock::shutdown(app);
    let app = app.clone();
    let (done, wait) = std::sync::mpsc::channel();
    let spawned = std::thread::Builder::new().name("zodyvel-exit".into()).spawn(move || {
        brain::set_enabled(&app, false);
        phone::set_enabled(&app, false);
        osd::configure(&app, false);
        win_notes::stop();
        calls::stop();
        privacy::stop();
        if let Some(hub) = app.try_state::<std::sync::Arc<media::MediaHub>>() {
            media::set_enabled(&hub, false);
        }
        let _ = done.send(());
    });
    if spawned.is_ok() {
        let _ = wait.recv_timeout(std::time::Duration::from_secs(2));
    }
}
