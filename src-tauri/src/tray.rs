//! Menu bar extra (FR-MB-1): status at a glance and quick controls without the window.

use std::sync::atomic::{AtomicBool, Ordering};

use em_core::router::OutgoingMode;
use parking_lot::Mutex;
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, Wry};

use crate::commands::{self, AppStatus};
use crate::state::{AppState, SessionState};

const TRAY_ID: &str = "main";

/// Last menu contents, so the menu is rebuilt only when something visible changed.
#[derive(Default)]
pub struct TrayState {
    key: Mutex<String>,
    /// Set by the UI after the user confirmed quitting during a session.
    pub allow_exit: AtomicBool,
}

struct Labels {
    idle: &'static str,
    starting: &'static str,
    live: &'static str,
    failed: &'static str,
    start: &'static str,
    stop: &'static str,
    original: &'static str,
    text: &'static str,
    voice: &'static str,
    mute: &'static str,
    private: &'static str,
    talk: &'static str,
    stop_talking: &'static str,
    show_overlay: &'static str,
    hide_overlay: &'static str,
    open: &'static str,
    quit: &'static str,
}

const ID: Labels = Labels {
    idle: "Belum mulai",
    starting: "Menyiapkan…",
    live: "Live",
    failed: "Gagal",
    start: "Mulai sesi",
    stop: "Hentikan sesi",
    original: "Asli",
    text: "Teks",
    voice: "Suara",
    mute: "Bisukan",
    private: "Mode privat",
    talk: "Bicara",
    stop_talking: "Selesai bicara",
    show_overlay: "Tampilkan overlay",
    hide_overlay: "Sembunyikan overlay",
    open: "Buka Easy Meeting",
    quit: "Keluar dari Easy Meeting",
};

const EN: Labels = Labels {
    idle: "Not started",
    starting: "Starting…",
    live: "Live",
    failed: "Failed",
    start: "Start session",
    stop: "Stop session",
    original: "Original",
    text: "Text",
    voice: "Voice",
    mute: "Mute",
    private: "Private mode",
    talk: "Talk",
    stop_talking: "Done talking",
    show_overlay: "Show overlay",
    hide_overlay: "Hide overlay",
    open: "Open Easy Meeting",
    quit: "Quit Easy Meeting",
};

/// "auto" follows the first macOS preferred language.
fn labels(ui_language: &str) -> &'static Labels {
    static SYSTEM_ID: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let system_id = *SYSTEM_ID.get_or_init(|| {
        std::process::Command::new("defaults")
            .args(["read", "-g", "AppleLanguages"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).split('"').nth(1).is_some_and(|l| l.starts_with("id")))
            .unwrap_or(false)
    });
    match ui_language {
        "id" => &ID,
        "en" => &EN,
        _ if system_id => &ID,
        _ => &EN,
    }
}

fn icon(st: &AppStatus) -> Image<'static> {
    let bytes: &'static [u8] = if matches!(st.session, SessionState::Failed { .. }) {
        include_bytes!("../icons/tray/error.png")
    } else if st.muted {
        include_bytes!("../icons/tray/muted.png")
    } else if matches!(st.session, SessionState::Live | SessionState::Connecting) {
        include_bytes!("../icons/tray/live.png")
    } else {
        include_bytes!("../icons/tray/idle.png")
    };
    Image::from_bytes(bytes).expect("bundled tray icon is a valid PNG")
}

fn build_menu(app: &AppHandle, st: &AppStatus, l: &Labels, overlay_visible: bool) -> tauri::Result<Menu<Wry>> {
    let running = matches!(st.session, SessionState::Live | SessionState::Connecting);
    let state_label = match st.session {
        SessionState::Idle => l.idle,
        SessionState::Connecting => l.starting,
        SessionState::Live => l.live,
        SessionState::Failed { .. } => l.failed,
    };
    let status = format!("{state_label} · {} → {}", st.my_lang.to_uppercase(), st.their_lang.to_uppercase());
    let mode = |id: &str, label: &str, m: OutgoingMode| {
        CheckMenuItem::with_id(
            app,
            id,
            label,
            st.blackhole_found || m == OutgoingMode::Text,
            st.chosen_mode == m,
            None::<&str>,
        )
    };
    let sep = || PredefinedMenuItem::separator(app);
    Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "status", status, false, None::<&str>)?,
            &sep()?,
            &MenuItem::with_id(app, "session", if running { l.stop } else { l.start }, true, None::<&str>)?,
            &MenuItem::with_id(
                app,
                "talk",
                if st.talking { l.stop_talking } else { l.talk },
                running && st.talk_mode == em_core::router::TalkMode::PushToTalk,
                None::<&str>,
            )?,
            &sep()?,
            &mode("mode_off", l.original, OutgoingMode::Off)?,
            &mode("mode_text", l.text, OutgoingMode::Text)?,
            &mode("mode_voice", l.voice, OutgoingMode::Voice)?,
            &CheckMenuItem::with_id(app, "mute", l.mute, true, st.muted, None::<&str>)?,
            &CheckMenuItem::with_id(app, "private", l.private, true, st.private_mode, None::<&str>)?,
            &sep()?,
            &MenuItem::with_id(
                app,
                "overlay",
                if overlay_visible { l.hide_overlay } else { l.show_overlay },
                true,
                None::<&str>,
            )?,
            &MenuItem::with_id(app, "open", l.open, true, None::<&str>)?,
            &sep()?,
            &MenuItem::with_id(app, "quit", l.quit, true, None::<&str>)?,
        ],
    )
}

fn overlay_visible(app: &AppHandle) -> bool {
    app.get_webview_window("overlay").and_then(|w| w.is_visible().ok()).unwrap_or(false)
}

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn on_menu(app: &AppHandle, ev: MenuEvent) {
    let state = app.state::<AppState>();
    match ev.id().as_ref() {
        "session" => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                let state = app.state::<AppState>();
                if state.session.lock().await.is_some() {
                    let _ = commands::stop_session(app.clone(), state).await;
                } else {
                    let s = state.settings.lock().clone();
                    let cfg = crate::outgoing::SessionConfig { my_lang: s.my_lang, their_lang: s.their_lang };
                    if commands::start_session(app.clone(), state, cfg).await.is_err() {
                        show_main(&app);
                    }
                }
            });
        }
        "mode_off" => drop(commands::set_mode(app.clone(), state, OutgoingMode::Off)),
        "mode_text" => drop(commands::set_mode(app.clone(), state, OutgoingMode::Text)),
        "mode_voice" => drop(commands::set_mode(app.clone(), state, OutgoingMode::Voice)),
        "talk" => {
            let talking = !state.router.lock().talking;
            commands::apply_talking(app.clone(), state, talking);
        }
        "mute" => {
            let muted = !state.router.lock().muted;
            commands::set_muted(app.clone(), state, muted);
        }
        "private" => {
            let on = !state.settings.lock().providers.private_mode;
            commands::set_private_mode(app.clone(), state, on);
        }
        "overlay" => {
            let _ = commands::set_overlay_visible(app.clone(), !overlay_visible(app));
            refresh(app, &commands::current_status(&state), true);
        }
        "open" => show_main(app),
        "quit" => app.exit(0),
        _ => {}
    }
}

pub fn init(app: &AppHandle) -> tauri::Result<()> {
    app.manage(TrayState::default());
    let st = commands::current_status(&app.state::<AppState>());
    let l = labels(&app.state::<AppState>().settings.lock().ui_language);
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon(&st))
        .icon_as_template(true)
        .tooltip("Easy Meeting")
        .menu(&build_menu(app, &st, l, overlay_visible(app))?)
        .show_menu_on_left_click(true)
        .on_menu_event(on_menu)
        .build(app)?;
    Ok(())
}

/// Update icon and menu when what they show changed (called on every status publish).
pub fn refresh(app: &AppHandle, st: &AppStatus, force: bool) {
    let Some(ts) = app.try_state::<TrayState>() else { return };
    let ui = app.state::<AppState>().settings.lock().ui_language.clone();
    let ov = overlay_visible(app);
    let key = format!(
        "{:?}|{:?}|{:?}|{}|{}|{}|{}|{}|{}|{}|{ui}",
        st.session,
        st.chosen_mode,
        st.talk_mode,
        st.talking,
        st.muted,
        st.private_mode,
        st.blackhole_found,
        st.my_lang,
        st.their_lang,
        ov
    );
    {
        let mut k = ts.key.lock();
        if !force && *k == key {
            return;
        }
        *k = key;
    }
    let Some(tray) = app.tray_by_id(TRAY_ID) else { return };
    let _ = tray.set_icon(Some(icon(st)));
    let _ = tray.set_icon_as_template(true);
    if let Ok(menu) = build_menu(app, st, labels(&ui), ov) {
        let _ = tray.set_menu(Some(menu));
    }
}

/// Quitting during a session asks first (FR-SES-9); the UI calls `quit_app` after confirming.
pub fn should_block_exit(app: &AppHandle) -> bool {
    let Some(ts) = app.try_state::<TrayState>() else { return false };
    if ts.allow_exit.load(Ordering::SeqCst) {
        return false;
    }
    let running =
        matches!(app.state::<AppState>().runtime.lock().session, SessionState::Live | SessionState::Connecting);
    if running {
        show_main(app);
        let _ = app.emit("confirm-quit", ());
    }
    running
}
