//! Glide desktop app: one process hosting the scroll engine, a tray icon and the settings UI.
//!
//! The engine runs on its own threads (see `glide_core::platform`); this file only wires
//! settings persistence, the tray and the commands the Svelte UI calls.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use glide_core::engine::{simulate as run_simulation, Params, Sample};
use glide_core::platform::{autostart, visible_apps, AppInfo, Runtime, Shared};
use glide_core::settings::{LoadOutcome, Settings, Store};
use glide_core::telemetry::Snapshot;
use serde::Serialize;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, Wry};

const AUTOSTART_ARG: &str = "--autostart";

struct AppState {
    shared: Arc<Shared>,
    store: Store,
    settings: Mutex<Settings>,
    load: LoadOutcome,
    runtime: Mutex<Option<Runtime>>,
    runtime_error: Option<String>,
    tray_toggle: Mutex<Option<CheckMenuItem<Wry>>>,
}

impl AppState {
    fn snapshot(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    /// Persist, hot-swap into the engine and sync side effects (autostart, tray).
    fn apply(&self, app: &AppHandle, next: Settings) -> Result<Settings, String> {
        let next = next.sanitized();
        let prev = std::mem::replace(&mut *self.settings.lock().unwrap(), next.clone());
        self.shared.config.store(Arc::new(next.compile()));
        if prev.autostart != next.autostart || next.autostart != autostart::is_enabled() {
            autostart::set(next.autostart).map_err(|e| format!("Couldn't change start-at-login: {e}"))?;
        }
        if let Some(item) = self.tray_toggle.lock().unwrap().as_ref() {
            let _ = item.set_checked(next.enabled);
        }
        let _ = app.emit("settings-changed", &next);
        self.store.save(&next).map_err(|e| format!("Settings applied but not saved: {e}"))?;
        Ok(next)
    }
}

#[derive(Serialize)]
struct Boot {
    settings: Settings,
    defaults: Params,
    load: LoadOutcome,
    runtime_error: Option<String>,
    settings_path: String,
    version: &'static str,
    platform_supported: bool,
}

#[tauri::command]
fn boot(state: State<'_, AppState>) -> Boot {
    Boot {
        settings: state.snapshot(),
        defaults: Params::default(),
        load: state.load.clone(),
        runtime_error: state.runtime_error.clone(),
        settings_path: state.store.path().display().to_string(),
        version: env!("CARGO_PKG_VERSION"),
        platform_supported: cfg!(windows),
    }
}

#[tauri::command]
fn save_settings(app: AppHandle, state: State<'_, AppState>, settings: Settings) -> Result<Settings, String> {
    state.apply(&app, settings)
}

#[tauri::command]
fn reset_settings(app: AppHandle, state: State<'_, AppState>) -> Result<Settings, String> {
    let keep = state.snapshot();
    state.apply(&app, Settings { autostart: keep.autostart, ..Settings::default() })
}

#[tauri::command]
fn import_settings(app: AppHandle, state: State<'_, AppState>, path: PathBuf) -> Result<Settings, String> {
    let text = std::fs::read_to_string(&path).map_err(|e| format!("Couldn't read {}: {e}", path.display()))?;
    let (s, _) = Settings::from_json(&text).map_err(|e| format!("That file isn't a Glide settings file: {e}"))?;
    state.apply(&app, s)
}

#[tauri::command]
fn export_settings(state: State<'_, AppState>, path: PathBuf) -> Result<(), String> {
    std::fs::write(&path, state.snapshot().to_json()).map_err(|e| format!("Couldn't write {}: {e}", path.display()))
}

#[tauri::command]
fn simulate(params: Params, impulses: Vec<(f64, f64)>, hz: f64, until: f64) -> Vec<Sample> {
    run_simulation(&params, &impulses, hz, until.clamp(0.1, 5.0))
}

#[tauri::command]
fn telemetry(state: State<'_, AppState>, after: u64) -> Snapshot {
    state.shared.telemetry.snapshot(after)
}

#[tauri::command]
fn running_apps() -> Vec<AppInfo> {
    visible_apps()
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn build_tray(app: &AppHandle, enabled: bool) -> tauri::Result<CheckMenuItem<Wry>> {
    let toggle = CheckMenuItem::with_id(app, "toggle", "Smooth scrolling", true, enabled, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", "Open Glide…", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Glide", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&toggle, &open, &PredefinedMenuItem::separator(app)?, &quit])?;

    let mut tray = TrayIconBuilder::with_id("glide").tooltip("Glide").menu(&menu).show_menu_on_left_click(false);
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.on_menu_event(|app, event| match event.id().as_ref() {
        "toggle" => {
            let state = app.state::<AppState>();
            let mut s = state.snapshot();
            s.enabled = !s.enabled;
            let _ = state.apply(app, s);
        }
        "open" => show_main(app),
        "quit" => app.exit(0),
        _ => {}
    })
    .on_tray_icon_event(|tray, event| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
            show_main(tray.app_handle());
        }
    })
    .build(app)?;
    Ok(toggle)
}

fn settings_path(app: &AppHandle) -> PathBuf {
    // Same location as Glide 1.x, so existing settings migrate automatically.
    app.path()
        .config_dir()
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("Glide")
        .join("settings.json")
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let handle = app.handle().clone();
            let store = Store::new(settings_path(&handle));
            let (settings, load) = store.load();
            let shared = Shared::new(settings.compile());
            let (runtime, runtime_error) = match Runtime::start(shared.clone()) {
                Ok(r) => (Some(r), None),
                Err(e) => (None, Some(e.to_string())),
            };

            let from_login = std::env::args().any(|a| a == AUTOSTART_ARG);
            let first_run = load == LoadOutcome::Fresh;
            let show = first_run || runtime_error.is_some() || !(settings.start_minimized || from_login);
            let enabled = settings.enabled;

            app.manage(AppState {
                shared,
                store,
                settings: Mutex::new(settings),
                load,
                runtime: Mutex::new(runtime),
                runtime_error,
                tray_toggle: Mutex::new(None),
            });
            let toggle = build_tray(&handle, enabled)?;
            *app.state::<AppState>().tray_toggle.lock().unwrap() = Some(toggle);

            if show {
                show_main(&handle);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window keeps Glide running in the tray.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            boot,
            save_settings,
            reset_settings,
            import_settings,
            export_settings,
            simulate,
            telemetry,
            running_apps
        ])
        .build(tauri::generate_context!())
        .expect("failed to build Glide")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                if let Some(rt) = app.state::<AppState>().runtime.lock().unwrap().take() {
                    rt.stop();
                }
            }
        });
}
