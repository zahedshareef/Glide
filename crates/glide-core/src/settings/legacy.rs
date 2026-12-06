//! Import of Glide 1.x (.NET) `settings.json`, which used PascalCase keys.

use serde_json::Value;

use super::{normalize_app, AppRule, ProfilePatch, Settings};
use crate::engine::Params;

pub fn is_legacy(v: &Value) -> bool {
    v.get("version").is_none() && (v.get("GlobalProfile").is_some() || v.get("IsEnabled").is_some())
}

fn num(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::as_f64)
}

fn flag(v: &Value, k: &str) -> Option<bool> {
    v.get(k).and_then(Value::as_bool)
}

/// The 1.x acceleration multiplied by a notch *count* (up to 7×); the new curve is
/// velocity-based and far stronger per unit, so large old values are tamed.
fn patch(v: &Value) -> ProfilePatch {
    ProfilePatch {
        step: num(v, "StepSize"),
        duration_ms: num(v, "AnimationTime"),
        accel_max: num(v, "AccelerationMax").map(|m| m.clamp(1.0, 4.0)),
        reverse: flag(v, "ReverseDirection"),
        smooth_horizontal: flag(v, "HorizontalSmoothness"),
        shift_horizontal: flag(v, "ShiftKeyHorizontal"),
        click_to_stop: flag(v, "ClickToStop"),
        ..Default::default()
    }
}

pub fn migrate(v: &Value) -> Settings {
    let d = Settings::default();
    let global = v.get("GlobalProfile").map(patch).unwrap_or_default();
    let mut s = Settings {
        enabled: flag(v, "IsEnabled").unwrap_or(d.enabled),
        start_minimized: flag(v, "StartMinimized").unwrap_or(d.start_minimized),
        autostart: flag(v, "AutoStart").unwrap_or(d.autostart),
        touchpad_passthrough: flag(v, "DisableTouchpad").unwrap_or(d.touchpad_passthrough),
        bypass_key: num(v, "BypassHotkeyVk").map(|k| k as u32).unwrap_or(d.bypass_key),
        profile: global.apply(&Params::default()),
        ..d
    };

    if let Some(map) = v.get("AppOverrides").and_then(Value::as_object) {
        for (name, p) in map {
            s.apps.insert(normalize_app(name), AppRule { smooth: true, profile: patch(p) });
        }
    }

    let allow = v.get("FilterMode").and_then(Value::as_str) == Some("Whitelist");
    s.only_listed = allow;
    if let Some(list) = v.get("FilterList").and_then(Value::as_array) {
        for name in list.iter().filter_map(Value::as_str) {
            let rule = s.apps.entry(normalize_app(name)).or_default();
            rule.smooth = allow;
        }
    }
    s.sanitized()
}

#[cfg(test)]
mod tests {
    use super::*;

    const V1: &str = r#"{
        "IsEnabled": true, "StartMinimized": false, "AutoStart": true, "DisableTouchpad": false,
        "BypassHotkeyVk": 17,
        "GlobalProfile": { "StepSize": 150, "AnimationTime": 400, "AccelerationMax": 7.0, "ReverseDirection": true },
        "AppOverrides": { "Chrome": { "StepSize": 300 } },
        "FilterMode": "Blacklist", "FilterList": ["valorant.exe"]
    }"#;

    #[test]
    fn migrates_v1_documents() {
        let (s, migrated) = Settings::from_json(V1).unwrap();
        assert!(migrated);
        assert!(!s.start_minimized && s.autostart && !s.touchpad_passthrough);
        assert_eq!(s.bypass_key, 17);
        assert_eq!(s.profile.step, 150.0);
        assert_eq!(s.profile.duration_ms, 400.0);
        assert_eq!(s.profile.accel_max, 4.0);
        assert!(s.profile.reverse);
        assert_eq!(s.apps["chrome"].profile.step, Some(300.0));
        assert!(!s.apps["valorant"].smooth);
        let c = s.compile();
        assert!(c.resolve("valorant").is_none());
        assert_eq!(c.resolve("chrome").unwrap().step, 300.0);
    }

    #[test]
    fn migrates_whitelist_mode() {
        let (s, _) = Settings::from_json(r#"{"IsEnabled":true,"FilterMode":"Whitelist","FilterList":["code"]}"#).unwrap();
        let c = s.compile();
        assert!(c.resolve("code").is_some());
        assert!(c.resolve("notepad").is_none());
    }
}
