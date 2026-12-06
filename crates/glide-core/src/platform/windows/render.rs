//! Render thread: integrates the engine once per display refresh and injects the result.
//!
//! * Idle costs nothing: the thread blocks on the channel until a wheel event arrives.
//! * The first frame after waking is emitted *immediately* (no wait for vblank), so Glide
//!   adds zero perceptible latency to the start of a scroll.
//! * After that, frames are aligned to DWM composition (`DwmFlush`), which is exactly when
//!   apps get a chance to paint. A high-resolution waitable timer is the fallback.

use std::mem::size_of;
use std::ptr::null;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Graphics::Dwm::{DwmFlush, DwmGetCompositionTimingInfo, DWM_TIMING_INFO};
use windows_sys::Win32::System::Threading::{
    CreateWaitableTimerExW, GetCurrentThread, SetThreadPriority, SetWaitableTimer, WaitForSingleObject,
    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, INFINITE, THREAD_PRIORITY_HIGHEST, TIMER_ALL_ACCESS,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_WHEEL, MOUSEINPUT,
};

use super::{epoch, hook, Msg, GLIDE_TAG};
use crate::engine::{Direction, Engine, Output};
use crate::platform::Shared;
use crate::telemetry::Pacing;

/// Longest frame step the integrator will take; protects against sleep/resume gaps.
const MAX_DT: f64 = 0.1;

struct Pacer {
    timer: HANDLE,
    period: f64,
    vsync: bool,
    fast_returns: u32,
}

impl Pacer {
    fn new() -> Self {
        let mut timer =
            unsafe { CreateWaitableTimerExW(null(), null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS) };
        if timer.is_null() {
            // Pre-1803 Windows: a normal timer still works, just coarser.
            timer = unsafe { CreateWaitableTimerExW(null(), null(), 0, TIMER_ALL_ACCESS) };
        }
        let mut p = Self { timer, period: 1.0 / 60.0, vsync: true, fast_returns: 0 };
        p.refresh();
        p
    }

    /// Re-read the refresh rate (cheap; done every time the thread wakes from idle).
    fn refresh(&mut self) -> f64 {
        let mut info: DWM_TIMING_INFO = unsafe { std::mem::zeroed() };
        info.cbSize = size_of::<DWM_TIMING_INFO>() as u32;
        if unsafe { DwmGetCompositionTimingInfo(std::ptr::null_mut(), &mut info) } >= 0 {
            let r = info.rateRefresh;
            let (num, den) = (r.uiNumerator, r.uiDenominator);
            if num > 0 && den > 0 {
                self.period = den as f64 / num as f64;
            }
        }
        1.0 / self.period
    }

    fn pacing(&self) -> Pacing {
        if self.vsync {
            Pacing::Vsync
        } else {
            Pacing::Timer
        }
    }

    fn wait(&mut self) {
        if self.vsync {
            let t0 = Instant::now();
            let hr = unsafe { DwmFlush() };
            let took = t0.elapsed();
            if hr >= 0 && took > Duration::from_micros(500) {
                self.fast_returns = 0;
                return;
            }
            // DwmFlush returned instantly (composition off, remote session, ...).
            self.fast_returns += 1;
            if self.fast_returns > 8 {
                self.vsync = false;
            }
        }
        if self.timer.is_null() {
            std::thread::sleep(Duration::from_secs_f64(self.period));
            return;
        }
        let due = -((self.period * 1e7) as i64); // relative, 100 ns units
        unsafe {
            SetWaitableTimer(self.timer, &due, 0, None, null(), 0);
            WaitForSingleObject(self.timer, INFINITE);
        }
    }
}

impl Drop for Pacer {
    fn drop(&mut self) {
        if !self.timer.is_null() {
            unsafe { CloseHandle(self.timer) };
        }
    }
}

fn wheel_input(flags: u32, delta: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: delta as u32, dwFlags: flags, time: 0, dwExtraInfo: GLIDE_TAG },
        },
    }
}

fn inject(out: Output) {
    let mut inputs = [wheel_input(0, 0), wheel_input(0, 0)];
    let mut n = 0;
    if out.vertical != 0 {
        inputs[n] = wheel_input(MOUSEEVENTF_WHEEL, out.vertical);
        n += 1;
    }
    if out.horizontal != 0 {
        inputs[n] = wheel_input(MOUSEEVENTF_HWHEEL, out.horizontal);
        n += 1;
    }
    if n > 0 {
        unsafe { SendInput(n as u32, inputs.as_ptr(), size_of::<INPUT>() as i32) };
    }
}

struct State {
    engine: Engine,
    window: usize,
}

impl State {
    /// Returns `false` on quit.
    fn handle(&mut self, shared: &Shared, msg: Msg) -> bool {
        match msg {
            Msg::Quit => return false,
            Msg::Stop => self.engine.stop(),
            Msg::Click => {
                if self.engine.params().click_to_stop {
                    self.engine.stop();
                }
            }
            Msg::Wheel { dir, delta, at, window, app, profile, custom } => {
                if window != self.window {
                    if !self.engine.is_idle() && shared.config.load().stop_on_window_change {
                        self.engine.stop();
                    }
                    self.window = window;
                }
                if !Arc::ptr_eq(self.engine.params(), &profile) {
                    self.engine.set_params(profile);
                }
                shared.telemetry.set_app(&app, custom);
                let t = at.saturating_duration_since(epoch()).as_secs_f64();
                self.engine.impulse(dir, delta, t);
            }
        }
        true
    }
}

pub(crate) fn run(shared: Arc<Shared>, rx: Receiver<Msg>) {
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
    let telemetry = &shared.telemetry;
    let mut pacer = Pacer::new();
    let mut state = State { engine: Engine::default(), window: 0 };
    let mut last = Instant::now();

    loop {
        if state.engine.is_idle() {
            telemetry.set_pacing(Pacing::Idle);
            let Ok(msg) = rx.recv() else { return };
            if !state.handle(&shared, msg) {
                return;
            }
            telemetry.set_refresh_hz(pacer.refresh());
            telemetry.set_pacing(pacer.pacing());
            // Pretend one frame already elapsed so the first output goes out right now.
            last = Instant::now() - Duration::from_secs_f64(pacer.period);
        } else {
            pacer.wait();
        }

        loop {
            match rx.try_recv() {
                Ok(msg) => {
                    if !state.handle(&shared, msg) {
                        return;
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        if state.engine.is_idle() {
            continue;
        }

        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f64().min(MAX_DT);
        last = now;

        // Ctrl pressed mid-glide: the rest would turn into zoom. Stop instead.
        if shared.config.load().passthrough_zoom && hook::ctrl_down() {
            state.engine.stop();
            continue;
        }

        let out = state.engine.tick(dt);
        inject(out);
        let remaining =
            state.engine.remaining(Direction::Vertical).abs() + state.engine.remaining(Direction::Horizontal).abs();
        telemetry.frame(now, dt, out.vertical, out.horizontal, remaining);
    }
}
