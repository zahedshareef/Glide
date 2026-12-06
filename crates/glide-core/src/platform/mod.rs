//! OS integration. The real implementation is Windows-only; elsewhere a no-op runtime lets
//! the settings UI and the engine tests run on any machine.

use std::sync::Arc;

use arc_swap::ArcSwap;
use serde::Serialize;

use crate::settings::Compiled;
use crate::telemetry::Telemetry;

/// State shared between the UI and the input threads.
#[derive(Default)]
pub struct Shared {
    /// Swapped atomically when settings change; the hook never takes a lock to read it.
    pub config: ArcSwap<Compiled>,
    pub telemetry: Telemetry,
}

impl Shared {
    pub fn new(config: Compiled) -> Arc<Self> {
        Arc::new(Self { config: ArcSwap::from_pointee(config), telemetry: Telemetry::default() })
    }
}

/// A top-level window the user can see, for the "add app" picker.
#[derive(Clone, Debug, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct AppInfo {
    /// Normalized executable name, the key used in settings.
    pub app: String,
    pub title: String,
    pub path: String,
}

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::{autostart, visible_apps, Runtime};

#[cfg(not(windows))]
mod stub {
    use super::*;

    /// No-op runtime for non-Windows development builds.
    pub struct Runtime;

    impl Runtime {
        pub fn start(shared: Arc<Shared>) -> std::io::Result<Self> {
            shared.telemetry.set_running(false);
            Ok(Runtime)
        }
        pub fn stop(self) {}
    }

    pub fn visible_apps() -> Vec<AppInfo> {
        Vec::new()
    }

    pub mod autostart {
        pub fn is_enabled() -> bool {
            false
        }
        pub fn set(_enabled: bool) -> std::io::Result<()> {
            Ok(())
        }
    }
}
#[cfg(not(windows))]
pub use stub::{autostart, visible_apps, Runtime};
