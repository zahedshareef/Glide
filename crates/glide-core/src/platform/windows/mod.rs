//! The Windows runtime: three dedicated threads, no shared locks on the hot path.
//!
//! ```text
//!  physical wheel ──► [hook]  WH_MOUSE_LL, TIME_CRITICAL. Classifies the event in
//!                     microseconds, swallows it and posts an impulse ─────────┐
//!                                                                             ▼
//!  [rawinput]  Raw Input sink. Knows which *device* is                    [render]
//!  scrolling (mouse vs precision touchpad) and notices if            sleeps while idle,
//!  Windows silently dropped our hook (then reinstalls it).           wakes on an impulse,
//!                                                                     integrates the engine
//!                                                                     once per vblank and
//!                                                                     injects tagged wheel
//!                                                                     deltas via SendInput.
//! ```

mod apps;
pub mod autostart;
mod hook;
mod rawinput;
mod render;

use std::io;
use std::sync::mpsc;
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;
use std::time::Instant;

use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_QUIT};

pub use apps::visible_apps;

use super::Shared;
use crate::engine::{Direction, Params};

/// `dwExtraInfo` stamped on every event Glide injects, so the hook can tell its own
/// output from the user's wheel and from other automation tools ("GLID").
pub(crate) const GLIDE_TAG: usize = 0x474C_4944;

/// Process-wide monotonic epoch shared by all threads (nanosecond timestamps in atomics).
static EPOCH: OnceLock<Instant> = OnceLock::new();

pub(crate) fn epoch() -> Instant {
    *EPOCH.get_or_init(Instant::now)
}

pub(crate) fn now_ns() -> u64 {
    epoch().elapsed().as_nanos() as u64
}

/// Hook → render thread.
pub(crate) enum Msg {
    Wheel {
        dir: Direction,
        delta: f64,
        at: Instant,
        window: usize,
        app: Arc<str>,
        profile: Arc<Params>,
        custom: bool,
    },
    /// A mouse button went down (honours the profile's click-to-stop).
    Click,
    /// Stop unconditionally.
    Stop,
    Quit,
}

pub struct Runtime {
    hook_tid: u32,
    raw_tid: u32,
    render_tx: mpsc::Sender<Msg>,
    threads: Vec<JoinHandle<()>>,
}

fn spawn_with_tid<F>(name: &str, body: F) -> io::Result<(u32, JoinHandle<()>)>
where
    F: FnOnce(&dyn Fn(io::Result<()>)) + Send + 'static,
{
    let (tx, rx) = mpsc::sync_channel::<io::Result<u32>>(1);
    let handle = std::thread::Builder::new().name(name.into()).spawn(move || {
        let tid = unsafe { GetCurrentThreadId() };
        let ready = |r: io::Result<()>| {
            let _ = tx.send(r.map(|_| tid));
        };
        body(&ready);
    })?;
    let tid = rx.recv().map_err(|_| io::Error::other(format!("{name} thread died during start-up")))??;
    Ok((tid, handle))
}

impl Runtime {
    /// Install the hook and start all threads. Only one runtime may exist per process.
    pub fn start(shared: Arc<Shared>) -> io::Result<Self> {
        epoch();
        let (render_tx, render_rx) = mpsc::channel();

        let render = {
            let shared = shared.clone();
            std::thread::Builder::new()
                .name("glide-render".into())
                .spawn(move || render::run(shared, render_rx))?
        };

        let (hook_tid, hook) = {
            let shared = shared.clone();
            let tx = render_tx.clone();
            spawn_with_tid("glide-hook", move |ready| hook::run(shared, tx, ready))?
        };
        hook::set_thread_id(hook_tid);

        // Raw input is an enhancement (touchpad detection, watchdog): failure is not fatal.
        let raw = {
            let shared = shared.clone();
            spawn_with_tid("glide-rawinput", move |ready| rawinput::run(shared, ready))
        };
        let (raw_tid, raw_handle) = match raw {
            Ok((tid, h)) => (tid, Some(h)),
            Err(_) => (0, None),
        };

        shared.telemetry.set_running(true);
        let mut threads = vec![render, hook];
        threads.extend(raw_handle);
        Ok(Self { hook_tid, raw_tid, render_tx, threads })
    }

    pub fn stop(self) {
        unsafe {
            PostThreadMessageW(self.hook_tid, WM_QUIT, 0, 0);
            if self.raw_tid != 0 {
                PostThreadMessageW(self.raw_tid, WM_QUIT, 0, 0);
            }
        }
        let _ = self.render_tx.send(Msg::Quit);
        for t in self.threads {
            let _ = t.join();
        }
    }
}
