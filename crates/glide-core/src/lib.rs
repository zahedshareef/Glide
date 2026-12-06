//! Glide core.
//!
//! * [`engine`] — frame-rate independent scroll physics. Pure, deterministic, unit tested.
//! * [`settings`] — the on-disk settings model, legacy migration and per-app resolution.
//! * [`telemetry`] — lock-free counters and a frame ring the UI reads for its live views.
//! * [`platform`] — the Windows input layer (low-level hook, raw input, injection, vsync pacing).
//!   On other targets it compiles to a no-op runtime so the UI can be developed anywhere.

pub mod engine;
pub mod platform;
pub mod settings;
pub mod telemetry;

/// Native wheel delta for one detent ("notch"), as defined by Win32 `WHEEL_DELTA`.
pub const WHEEL_DELTA: f64 = 120.0;
