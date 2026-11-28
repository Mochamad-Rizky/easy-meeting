mod audio_io;
mod commands;
mod engine;
mod outgoing;
mod providers;
mod shortcuts;
mod state;
mod tray;
mod voice;

use tauri::{LogicalPosition, Manager};

use crate::state::AppState;

/// Place the overlay centred near the bottom of the primary monitor.
fn position_overlay(app: &tauri::App) {
    let Some(win) = app.get_webview_window("overlay") else { return };
    let Ok(Some(mon)) = win.primary_monitor() else { return };
    let scale = mon.scale_factor();
    let size = mon.size().to_logical::<f64>(scale);
    let (w, h) = (900.0, 160.0);
    let _ = win.set_position(LogicalPosition::new((size.width - w) / 2.0, size.height - h - 80.0));
}

/// Log to ~/Library/Logs/dev.easymeeting.app/app.log (best effort).
fn init_logging(app: &tauri::App) {
    let Ok(dir) = app.path().app_log_dir() else { return };
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let Ok(file) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("app.log")) else {
        return;
    };
    let _ = tracing_subscriber::fmt()
        .with_writer(std::sync::Mutex::new(file))
        .with_ansi(false)
        .with_max_level(tracing::Level::INFO)
        .try_init();
}

pub fn run() {
    tauri::Builder::default()
        .plugin(shortcuts::plugin())
        .manage(shortcuts::Registered::default())
        .setup(|app| {
            init_logging(app);
            let settings_path = app.path().app_data_dir().ok().map(|d| d.join(em_core::settings::FILE_NAME));
            let (settings, outcome) = match &settings_path {
                Some(p) => em_core::settings::load(p),
                None => (Default::default(), em_core::settings::LoadOutcome::Missing),
            };
            tracing::info!("settings: {outcome:?}");
            commands::apply_overlay_settings(app.handle(), &settings);
            app.manage(AppState::new(settings, settings_path, providers::secret_store(app.handle())));
            position_overlay(app);
            let state = app.state::<AppState>();
            state.apply_probe(&audio_io::probe());
            // With BlackHole present, start passthrough right away so a meeting
            // that already uses the virtual mic hears the user before any session.
            let blackhole_found = state.runtime.lock().blackhole_found;
            if blackhole_found {
                if let Err(e) = state.ensure_engine(app.handle()) {
                    state.runtime.lock().last_error =
                        Some(em_core::error::AppError::from_anyhow(&e, em_core::error::ErrorCode::AudioOpen));
                }
            }
            {
                let has_voice = voice::has_reference(app.handle());
                let clone_chosen = state.voice.lock().source == voice::VoiceSource::Clone;
                state.voice.lock().enrolled = has_voice;
                if clone_chosen && has_voice {
                    if let Err(e) = voice::start_engine(app.handle(), &state.voice) {
                        tracing::warn!("voice engine autostart: {e}");
                    }
                }
            }
            if let Err(e) = tray::init(app.handle()) {
                tracing::warn!("menu bar icon unavailable: {e}");
            }
            let bad = shortcuts::apply(app.handle());
            if !bad.is_empty() {
                tracing::warn!("hotkeys not active: {bad:?}");
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_status,
            commands::start_session,
            commands::stop_session,
            commands::set_mode,
            commands::set_muted,
            commands::cancel_playback,
            commands::toggle_my_lang,
            commands::set_pace,
            commands::export_transcript,
            commands::start_voice_engine,
            commands::set_voice_source,
            commands::start_voice_recording,
            commands::cancel_voice_recording,
            commands::stop_voice_recording,
            commands::test_voice,
            commands::get_settings,
            commands::update_settings,
            commands::open_folder,
            commands::reveal_export,
            commands::open_system_settings,
            commands::get_diagnostics,
            commands::set_overlay_visible,
            commands::delete_voice,
            commands::stop_voice_engine,
            commands::play_reference,
            commands::list_voice_models,
            commands::install_voice_model,
            commands::cancel_voice_model_install,
            commands::uninstall_voice_model,
            commands::set_voice_model,
            commands::remove_voice_packages,
            commands::list_providers,
            commands::set_provider_key,
            commands::delete_provider_key,
            commands::test_provider,
            commands::set_private_mode,
            commands::open_provider_link,
            commands::set_subtitles,
            commands::meeting_apps,
            commands::set_hotkeys,
            commands::quit_app,
            commands::refresh_devices,
            commands::request_mic,
            commands::set_talk_mode,
            commands::set_talking,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Easy Meeting")
        .run(|app, event| match event {
            // Closing the window keeps the app (and a running session) in the menu bar.
            tauri::RunEvent::WindowEvent { label, event: tauri::WindowEvent::CloseRequested { api, .. }, .. }
                if label == "main" =>
            {
                api.prevent_close();
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.hide();
                }
            }
            tauri::RunEvent::ExitRequested { api, .. } => {
                if tray::should_block_exit(app) {
                    api.prevent_exit();
                }
            }
            tauri::RunEvent::Reopen { .. } => tray::show_main(app),
            tauri::RunEvent::Exit => {
                // Never leave the Python voice sidecar running after the app quits.
                let state = app.state::<AppState>();
                let mut v = state.voice.lock();
                v.kill();
                v.cancel_download();
            }
            _ => {}
        });
}
