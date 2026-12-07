//! Settings: the on-disk model, per-app resolution and migration from Glide 1.x (.NET).

mod legacy;

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::engine::{Granularity, Model, Params};

pub const SCHEMA_VERSION: u32 = 2;

/// Virtual-key code of Alt, the default "hold to scroll natively" key.
pub const VK_MENU: u32 = 0x12;

/// A partial profile: every field left `None` inherits from the global profile.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfilePatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<Model>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accel_max: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accel_start: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accel_full: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub granularity: Option<Granularity>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reverse: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub smooth_horizontal: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shift_horizontal: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub click_to_stop: Option<bool>,
}

impl ProfilePatch {
    pub fn apply(&self, base: &Params) -> Params {
        Params {
            step: self.step.unwrap_or(base.step),
            duration_ms: self.duration_ms.unwrap_or(base.duration_ms),
            model: self.model.unwrap_or(base.model),
            accel_max: self.accel_max.unwrap_or(base.accel_max),
            accel_start: self.accel_start.unwrap_or(base.accel_start),
            accel_full: self.accel_full.unwrap_or(base.accel_full),
            granularity: self.granularity.unwrap_or(base.granularity),
            reverse: self.reverse.unwrap_or(base.reverse),
            smooth_horizontal: self.smooth_horizontal.unwrap_or(base.smooth_horizontal),
            shift_horizontal: self.shift_horizontal.unwrap_or(base.shift_horizontal),
            click_to_stop: self.click_to_stop.unwrap_or(base.click_to_stop),
        }
        .sanitized()
    }
}

/// The look of Glide's own windows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// Follow the Windows light/dark setting.
    #[default]
    System,
    Light,
    Dark,
}

/// What Glide does in one application.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppRule {
    /// `false` = leave this app's scrolling completely untouched.
    pub smooth: bool,
    pub profile: ProfilePatch,
}

impl Default for AppRule {
    fn default() -> Self {
        Self { smooth: true, profile: ProfilePatch::default() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    pub enabled: bool,
    pub start_minimized: bool,
    pub autostart: bool,
    /// Leave precision-touchpad scrolling alone (it already has its own inertia).
    pub touchpad_passthrough: bool,
    /// Never touch Ctrl+wheel, so zooming stays one notch = one zoom step.
    pub passthrough_zoom: bool,
    /// Cancel leftover motion when the wheel is used over a different window.
    pub stop_on_window_change: bool,
    /// Hold this virtual key to scroll natively. 0 = no bypass key.
    pub bypass_key: u32,
    /// Only smooth apps listed in `apps` with `smooth: true`.
    pub only_listed: bool,
    pub profile: Params,
    /// Keyed by normalized executable name (see [`normalize_app`]).
    pub apps: BTreeMap<String, AppRule>,
    pub theme: Theme,
    /// While paused from the tray: when to switch smoothing back on (Unix seconds).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resume_at: Option<u64>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SCHEMA_VERSION,
            enabled: true,
            start_minimized: true,
            autostart: false,
            touchpad_passthrough: true,
            passthrough_zoom: true,
            stop_on_window_change: true,
            bypass_key: VK_MENU,
            only_listed: false,
            profile: Params::default(),
            apps: BTreeMap::new(),
            theme: Theme::System,
            resume_at: None,
        }
    }
}

/// `C:\Program Files\Foo\Chrome.EXE` → `chrome`.
pub fn normalize_app(name: &str) -> String {
    let file = name.trim().rsplit(['\\', '/']).next().unwrap_or("");
    let lower = file.to_lowercase();
    lower.strip_suffix(".exe").unwrap_or(&lower).to_string()
}

impl Settings {
    /// Repair anything a hand-edited or imported file could have broken.
    pub fn sanitized(mut self) -> Self {
        self.version = SCHEMA_VERSION;
        if self.enabled {
            self.resume_at = None; // switched back on by hand: the pause is over
        }
        self.profile = self.profile.sanitized();
        self.apps = std::mem::take(&mut self.apps)
            .into_iter()
            .map(|(k, v)| (normalize_app(&k), v))
            .filter(|(k, _)| !k.is_empty())
            .collect();
        self
    }

    /// Parse either a current or a Glide 1.x settings document.
    pub fn from_json(text: &str) -> Result<(Self, bool), serde_json::Error> {
        let value: serde_json::Value = serde_json::from_str(text)?;
        if legacy::is_legacy(&value) {
            return Ok((legacy::migrate(&value), true));
        }
        Ok((serde_json::from_value::<Settings>(value)?.sanitized(), false))
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("settings always serialize")
    }

    /// Precompute everything the input hook needs, so a wheel event costs one hash lookup.
    pub fn compile(&self) -> Compiled {
        let default = Arc::new(self.profile.clone().sanitized());
        let apps = self
            .apps
            .iter()
            .map(|(k, rule)| {
                let p = rule.smooth.then(|| {
                    if rule.profile == ProfilePatch::default() {
                        default.clone()
                    } else {
                        Arc::new(rule.profile.apply(&default))
                    }
                });
                (k.clone(), p)
            })
            .collect();
        Compiled {
            enabled: self.enabled,
            touchpad_passthrough: self.touchpad_passthrough,
            passthrough_zoom: self.passthrough_zoom,
            stop_on_window_change: self.stop_on_window_change,
            bypass_key: self.bypass_key,
            only_listed: self.only_listed,
            default,
            apps,
        }
    }
}

/// Read-optimised settings, shared lock-free with the input threads.
#[derive(Clone, Debug)]
pub struct Compiled {
    pub enabled: bool,
    pub touchpad_passthrough: bool,
    pub passthrough_zoom: bool,
    pub stop_on_window_change: bool,
    pub bypass_key: u32,
    pub only_listed: bool,
    pub default: Arc<Params>,
    apps: HashMap<String, Option<Arc<Params>>>,
}

impl Default for Compiled {
    fn default() -> Self {
        Settings::default().compile()
    }
}

impl Compiled {
    /// The profile to use for `app` (already normalized), or `None` to pass scrolling through.
    pub fn resolve(&self, app: &str) -> Option<Arc<Params>> {
        if !self.enabled {
            return None;
        }
        match self.apps.get(app) {
            Some(rule) => rule.clone(),
            None if self.only_listed => None,
            None => Some(self.default.clone()),
        }
    }
}

/// How [`Store::load`] got its settings, so the UI can tell the user.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "detail")]
pub enum LoadOutcome {
    Fresh,
    Loaded,
    /// Upgraded from Glide 1.x; the original was kept next to it.
    Migrated,
    /// The file was unreadable; it was moved aside and defaults were used.
    Recovered(String),
}

/// Settings persistence with atomic writes.
pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn sibling(&self, name: &str) -> PathBuf {
        self.path.with_file_name(name)
    }

    pub fn load(&self) -> (Settings, LoadOutcome) {
        let text = match fs::read_to_string(&self.path) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return (Settings::default(), LoadOutcome::Fresh),
            Err(e) => return (Settings::default(), LoadOutcome::Recovered(e.to_string())),
        };
        match Settings::from_json(&text) {
            Ok((s, false)) => (s, LoadOutcome::Loaded),
            Ok((s, true)) => {
                let _ = fs::write(self.sibling("settings.v1.json"), &text);
                let _ = self.save(&s);
                (s, LoadOutcome::Migrated)
            }
            Err(e) => {
                let _ = fs::rename(&self.path, self.sibling("settings.corrupt.json"));
                (Settings::default(), LoadOutcome::Recovered(e.to_string()))
            }
        }
    }

    /// Write to a temp file and rename over the original: a crash never leaves half a file.
    pub fn save(&self, s: &Settings) -> io::Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = self.sibling("settings.json.tmp");
        fs::write(&tmp, s.to_json())?;
        fs::rename(&tmp, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_app_names() {
        assert_eq!(normalize_app(r"C:\Program Files\Google\Chrome.EXE"), "chrome");
        assert_eq!(normalize_app("Code"), "code");
        assert_eq!(normalize_app("  firefox.exe "), "firefox");
    }

    #[test]
    fn resolves_overrides_exclusions_and_allowlist() {
        let mut s = Settings::default();
        s.apps.insert("chrome".into(), AppRule { smooth: true, profile: ProfilePatch { step: Some(240.0), ..Default::default() } });
        s.apps.insert("game".into(), AppRule { smooth: false, ..Default::default() });
        let c = s.compile();
        assert_eq!(c.resolve("chrome").unwrap().step, 240.0);
        assert_eq!(c.resolve("chrome").unwrap().duration_ms, s.profile.duration_ms);
        assert!(c.resolve("game").is_none());
        assert_eq!(c.resolve("notepad").unwrap().step, 120.0);

        s.only_listed = true;
        let c = s.compile();
        assert!(c.resolve("notepad").is_none());
        assert!(c.resolve("chrome").is_some());

        s.enabled = false;
        assert!(s.compile().resolve("chrome").is_none());
    }

    #[test]
    fn unmodified_rules_share_the_default_profile() {
        let mut s = Settings::default();
        s.apps.insert("code".into(), AppRule::default());
        let c = s.compile();
        assert!(Arc::ptr_eq(&c.resolve("code").unwrap(), &c.default));
    }

    #[test]
    fn round_trips_and_fills_missing_fields() {
        let s = Settings::default();
        let (back, migrated) = Settings::from_json(&s.to_json()).unwrap();
        assert!(!migrated);
        assert_eq!(back, s);
        let (partial, _) = Settings::from_json(r#"{"version":2,"enabled":false}"#).unwrap();
        assert!(!partial.enabled);
        assert_eq!(partial.profile, Params::default());
        assert_eq!(partial.theme, Theme::System);
    }

    #[test]
    fn turning_on_ends_a_pause() {
        let paused = Settings { enabled: false, resume_at: Some(1_900_000_000), theme: Theme::Dark, ..Settings::default() };
        let (back, _) = Settings::from_json(&paused.to_json()).unwrap();
        assert_eq!(back.resume_at, Some(1_900_000_000));
        assert_eq!(back.theme, Theme::Dark);
        let on = Settings { enabled: true, ..paused }.sanitized();
        assert_eq!(on.resume_at, None);
    }

    #[test]
    fn store_recovers_from_corruption() {
        let dir = std::env::temp_dir().join(format!("glide-test-{}", std::process::id()));
        let store = Store::new(dir.join("settings.json"));
        assert_eq!(store.load().1, LoadOutcome::Fresh);
        let mut s = Settings::default();
        s.profile.step = 200.0;
        store.save(&s).unwrap();
        assert_eq!(store.load(), (s, LoadOutcome::Loaded));
        fs::write(store.path(), "{ nope").unwrap();
        assert!(matches!(store.load().1, LoadOutcome::Recovered(_)));
        assert!(dir.join("settings.corrupt.json").exists());
        let _ = fs::remove_dir_all(dir);
    }
}
