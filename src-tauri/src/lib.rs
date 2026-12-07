//! Glide desktop app: one process hosting the scroll engine, a tray icon with a quick
//! controls flyout, and the settings UI.
//!
//! The engine runs on its own threads (see `glide_core::platform`); this file only wires
//! settings persistence, the tray, the two windows and the commands the Svelte UI calls.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use glide_core::engine::{simulate as run_simulation, Params, Sample};
use glide_core::platform::{autostart, visible_apps, AppInfo, Runtime, Shared};
use glide_core::settings::{LoadOutcome, Settings, Store, Theme};
use glide_core::telemetry::Snapshot;
use serde::Serialize;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
    Wry,
};

const AUTOSTART_ARG: &str = "--autostart";
const MAIN: &str = "main";
const FLYOUT: &str = "flyout";
/// Logical size the flyout starts with; the UI resizes it to fit its content.
const FLYOUT_SIZE: (f64, f64) = (360.0, 440.0);
/// A tray click this soon after the flyout lost focus is the click that closed it.
const REOPEN_GUARD: Duration = Duration::from_millis(300);

struct AppState {
    shared: Arc<Shared>,
    store: Store,
    settings: Mutex<Settings>,
    load: LoadOutcome,
    runtime: Mutex<Option<Runtime>>,
    runtime_error: Option<String>,
    tray_toggle: Mutex<Option<CheckMenuItem<Wry>>>,
    flyout_hidden_at: Mutex<Option<Instant>>,
}

impl AppState {
    fn snapshot(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    /// Persist, hot-swap into the engine and sync side effects (autostart, tray, theme, pause).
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
        if prev.theme != next.theme {
            apply_theme(app, next.theme);
        }
        if let Some(at) = next.resume_at.filter(|_| next.resume_at != prev.resume_at) {
            schedule_resume(app.clone(), at);
        }
        let _ = app.emit("settings-changed", &next);
        self.store.save(&next).map_err(|e| format!("Settings applied but not saved: {e}"))?;
        Ok(next)
    }
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn window_theme(t: Theme) -> Option<tauri::Theme> {
    match t {
        Theme::System => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    }
}

/// Title bars and native controls follow the app theme; the pages theme themselves.
fn apply_theme(app: &AppHandle, theme: Theme) {
    for label in [MAIN, FLYOUT] {
        if let Some(w) = app.get_webview_window(label) {
            let _ = w.set_theme(window_theme(theme));
        }
    }
}

/// Switch smoothing back on when a pause ends, unless something else changed it meanwhile.
/// Checks the wall clock in short naps, so time spent asleep or hibernating counts.
fn schedule_resume(app: AppHandle, at: u64) {
    std::thread::spawn(move || {
        while unix_now() < at {
            std::thread::sleep(Duration::from_secs((at - unix_now()).clamp(1, 30)));
        }
        let state = app.state::<AppState>();
        let mut s = state.snapshot();
        if !s.enabled && s.resume_at == Some(at) {
            s.enabled = true;
            let _ = state.apply(&app, s);
        }
    });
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

/// Switch smoothing off for `minutes`, then back on by itself.
#[tauri::command]
fn pause(app: AppHandle, state: State<'_, AppState>, minutes: u64) -> Result<Settings, String> {
    let mut s = state.snapshot();
    s.enabled = false;
    s.resume_at = Some(unix_now() + minutes.clamp(1, 24 * 60) * 60);
    state.apply(&app, s)
}

#[derive(Clone, Serialize)]
struct Navigate {
    page: Option<String>,
    app: Option<String>,
}

/// Open the settings window, optionally on a page and with one app's rule open.
#[tauri::command]
fn open_main(app: AppHandle, page: Option<String>, app_name: Option<String>) {
    hide_flyout(app.clone());
    show_main(&app);
    let _ = app.emit_to(MAIN, "navigate", Navigate { page, app: app_name });
}

#[tauri::command]
fn hide_flyout(app: AppHandle) {
    if let Some(w) = app.get_webview_window(FLYOUT) {
        let _ = w.hide();
    }
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(MAIN) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Windows 11 rounds a borderless window's corners only when asked to.
#[cfg(windows)]
fn round_corners(w: &WebviewWindow) {
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
    if let Ok(hwnd) = w.hwnd() {
        let pref = DWMWCP_ROUND;
        unsafe {
            DwmSetWindowAttribute(
                hwnd.0 as _,
                DWMWA_WINDOW_CORNER_PREFERENCE as _,
                &pref as *const _ as *const _,
                std::mem::size_of_val(&pref) as u32,
            );
        }
    }
}

#[cfg(not(windows))]
fn round_corners(_: &WebviewWindow) {}

fn build_flyout(app: &AppHandle, theme: Theme) -> tauri::Result<()> {
    let w = WebviewWindowBuilder::new(app, FLYOUT, WebviewUrl::App("index.html".into()))
        .title("Glide quick controls")
        .inner_size(FLYOUT_SIZE.0, FLYOUT_SIZE.1)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .decorations(false)
        .shadow(true)
        .skip_taskbar(true)
        .always_on_top(true)
        .visible(false)
        .theme(window_theme(theme))
        .build()?;
    round_corners(&w);
    Ok(())
}

/// Show the flyout just above (or below) the tray icon that was clicked, like Windows' own.
fn toggle_flyout(app: &AppHandle, at: PhysicalPosition<f64>) {
    let Some(w) = app.get_webview_window(FLYOUT) else { return show_main(app) };
    if w.is_visible().unwrap_or(false) {
        let _ = w.hide();
        return;
    }
    let state = app.state::<AppState>();
    if state.flyout_hidden_at.lock().unwrap().is_some_and(|t| t.elapsed() < REOPEN_GUARD) {
        return;
    }
    if let (Ok(Some(m)), Ok(size)) = (w.monitor_from_point(at.x, at.y), w.outer_size()) {
        let area = m.work_area();
        let margin = (12.0 * m.scale_factor()).round() as i32;
        let (width, height) = (size.width as i32, size.height as i32);
        let (left, top) = (area.position.x, area.position.y);
        let (right, bottom) = (left + area.size.width as i32, top + area.size.height as i32);
        let x = (at.x as i32 - width / 2).min(right - width - margin).max(left + margin);
        let taskbar_on_top = (at.y as i32) < top + (bottom - top) / 2;
        let y = if taskbar_on_top { top + margin } else { bottom - height - margin };
        let _ = w.set_position(PhysicalPosition::new(x, y));
    }
    let _ = w.show();
    let _ = w.set_focus();
    let _ = w.emit("flyout-shown", ());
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
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, position, .. } =
            event
        {
            toggle_flyout(tray.app_handle(), position);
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
            let (mut settings, load) = store.load();
            // A pause that ran out while Glide wasn't running.
            if settings.resume_at.is_some_and(|at| at <= unix_now()) {
                settings.enabled = true;
                settings.resume_at = None;
                let _ = store.save(&settings);
            }
            // Start-at-login is one registry value, shared with Glide 1.x (and any other copy of
            // Glide). If it's on but starts some other exe, as after an upgrade from 1.x or a
            // moved install, point it at this one. Otherwise Windows starts the old version.
            if settings.autostart && !autostart::is_enabled() {
                if let Err(e) = autostart::set(true) {
                    eprintln!("Glide: couldn't update start-at-login: {e}");
                }
            }
            let shared = Shared::new(settings.compile());
            let (runtime, runtime_error) = match Runtime::start(shared.clone()) {
                Ok(r) => (Some(r), None),
                Err(e) => (None, Some(e.to_string())),
            };

            let from_login = std::env::args().any(|a| a == AUTOSTART_ARG);
            let first_run = load == LoadOutcome::Fresh;
            let show = first_run || runtime_error.is_some() || !(settings.start_minimized || from_login);
            let (enabled, theme, resume_at) = (settings.enabled, settings.theme, settings.resume_at);

            app.manage(AppState {
                shared,
                store,
                settings: Mutex::new(settings),
                load,
                runtime: Mutex::new(runtime),
                runtime_error,
                tray_toggle: Mutex::new(None),
                flyout_hidden_at: Mutex::new(None),
            });
            let toggle = build_tray(&handle, enabled)?;
            *app.state::<AppState>().tray_toggle.lock().unwrap() = Some(toggle);
            build_flyout(&handle, theme)?;
            apply_theme(&handle, theme);
            if let Some(at) = resume_at {
                schedule_resume(handle.clone(), at);
            }

            if show {
                show_main(&handle);
            }
            Ok(())
        })
        .on_window_event(|window, event| match event {
            // Closing a window keeps Glide running in the tray.
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                let _ = window.hide();
            }
            // The flyout behaves like Windows' own: click anywhere else and it goes away.
            WindowEvent::Focused(false) if window.label() == FLYOUT => {
                let _ = window.hide();
                *window.state::<AppState>().flyout_hidden_at.lock().unwrap() = Some(Instant::now());
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            boot,
            save_settings,
            reset_settings,
            import_settings,
            export_settings,
            simulate,
            telemetry,
            running_apps,
            pause,
            open_main,
            hide_flyout,
            quit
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
