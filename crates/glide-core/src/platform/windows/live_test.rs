//! End-to-end check of the Windows input path, on a real desktop session.
//!
//! Feeds fabricated *physical* wheel events straight into the real hook callback and runs
//! the real render thread with its real `SendInput` and vsync pacing. What was emitted is
//! read from this runtime's own telemetry frame log, so a Glide app running at the same
//! time cannot skew the numbers. A second low-level hook confirms the frames really reach
//! the input stream and swallows every Glide-tagged event, so nothing on the desktop
//! actually scrolls while the test runs.
//!
//! Opt-in (it needs an interactive desktop, shows two small windows for ~7 s and briefly
//! presses F24):
//!
//! ```text
//! cargo test -p glide-core live_windows -- --ignored --nocapture
//! ```
//!
//! While it runs, keep your hands off Ctrl and Alt (it reads the real key state), and expect
//! a running Glide to stop scrolling (its output is swallowed too).

use std::ptr::null_mut;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::super::render;
use super::*;
use crate::settings::{AppRule, ProfilePatch, Settings};
use crate::telemetry::{Frame, Pacing, Route};

/// Glide-tagged wheel events seen in the system input stream (from any process).
static CAPTURED: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn capture(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let info = unsafe { &*(lparam as *const MSLLHOOKSTRUCT) };
        let msg = wparam as u32;
        if (msg == WM_MOUSEWHEEL || msg == WM_MOUSEHWHEEL) && info.dwExtraInfo == GLIDE_TAG {
            CAPTURED.fetch_add(1, Relaxed);
            return 1; // swallow: nothing on the desktop scrolls
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }
}

fn start_capture() {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || unsafe {
        let h = SetWindowsHookExW(WH_MOUSE_LL, Some(capture), GetModuleHandleW(null_mut()), 0);
        tx.send(!h.is_null()).unwrap();
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {}
    });
    assert!(rx.recv().unwrap(), "capture hook failed to install");
}

unsafe extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, w, l) }
}

/// A topmost popup on its own pumping thread; returns its handle and centre point.
fn test_window(x: i32, title: &str) -> (usize, POINT) {
    let (tx, rx) = mpsc::channel();
    let title: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
    std::thread::spawn(move || unsafe {
        let class: Vec<u16> = "GlideLiveTest\0".encode_utf16().collect();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: GetModuleHandleW(null_mut()),
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
        let h = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_VISIBLE,
            x,
            40,
            160,
            120,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null_mut()),
            null_mut(),
        );
        tx.send(h as usize).unwrap();
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&msg);
        }
    });
    let h = rx.recv().unwrap();
    assert!(h != 0, "test window not created");
    std::thread::sleep(Duration::from_millis(150));
    let mut r: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetWindowRect(h as HWND, &mut r) };
    (h, POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 })
}

fn fire(msg: u32, delta: i16, pt: POINT, flags: u32, extra: usize) -> LRESULT {
    let info = MSLLHOOKSTRUCT { pt, mouseData: (delta as u16 as u32) << 16, flags, time: 0, dwExtraInfo: extra };
    unsafe { proc(0, msg as WPARAM, &info as *const _ as LPARAM) }
}

fn wheel_at(pt: POINT, delta: i16) -> LRESULT {
    fire(WM_MOUSEWHEEL, delta, pt, 0, 0)
}

fn key(vk: u16, up: bool) {
    let i = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { 0 }, time: 0, dwExtraInfo: 0 },
        },
    };
    unsafe { SendInput(1, &i, std::mem::size_of::<INPUT>() as i32) };
}

/// The runtime under test, read through its own telemetry.
struct Probe {
    shared: Arc<Shared>,
    seq: u64,
}

impl Probe {
    fn set(&self, s: &Settings) {
        self.shared.config.store(Arc::new(s.compile()));
    }

    /// Milliseconds on the telemetry clock (the one frames are stamped with).
    fn ms(&self, at: Instant) -> f64 {
        at.duration_since(self.shared.telemetry.start()).as_secs_f64() * 1e3
    }

    fn route(&self, r: Route) -> u64 {
        self.shared.telemetry.snapshot(u64::MAX).routes.iter().find(|(x, _)| *x == r).map_or(0, |(_, n)| *n)
    }

    /// Wait until the render thread has been idle for 100 ms, then return the new frames.
    fn settle(&mut self) -> Vec<Frame> {
        let deadline = Instant::now() + Duration::from_secs(5);
        std::thread::sleep(Duration::from_millis(30));
        let mut idle_since: Option<Instant> = None;
        while Instant::now() < deadline {
            if self.shared.telemetry.snapshot(u64::MAX).pacing == Pacing::Idle {
                let since = *idle_since.get_or_insert_with(Instant::now);
                if since.elapsed() >= Duration::from_millis(100) {
                    break;
                }
            } else {
                idle_since = None;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let frames = self.shared.telemetry.snapshot(self.seq).frames;
        if let Some(f) = frames.last() {
            self.seq = f.seq;
        }
        frames
    }
}

fn sum_v(f: &[Frame]) -> i32 {
    f.iter().map(|f| f.vertical).sum()
}

fn sum_h(f: &[Frame]) -> i32 {
    f.iter().map(|f| f.horizontal).sum()
}

macro_rules! check {
    ($all:ident, $ok:expr, $($fmt:tt)*) => {{
        let ok = $ok;
        println!("[{}] {}", if ok { "PASS" } else { "FAIL" }, format!($($fmt)*));
        $all &= ok;
    }};
}

#[test]
#[ignore = "needs an interactive desktop; run with --ignored"]
fn live_windows_input_path() {
    let mut all = true;
    start_capture();
    let (win_a, pt_a) = test_window(60, "glide-live-a");
    let (_win_b, pt_b) = test_window(260, "glide-live-b");
    let me = target_of(win_a as HWND).app.to_string();
    println!("test app name = {me}");

    let shared = Shared::new(Settings::default().compile());
    let (tx, rx) = mpsc::channel();
    {
        let s = shared.clone();
        std::thread::spawn(move || render::run(s, rx));
    }
    let _ = CTX.set(Ctx { shared: shared.clone(), tx });
    let mut p = Probe { shared, seq: 0 };
    let base = Settings::default();

    // 1. One notch: swallowed, first frame immediate, exact distance, vsync paced, ends.
    let captured0 = CAPTURED.load(Relaxed);
    let t0 = Instant::now();
    let r = wheel_at(pt_a, -120);
    std::thread::sleep(Duration::from_millis(60));
    let mid = p.shared.telemetry.snapshot(u64::MAX);
    let f = p.settle();
    let captured = CAPTURED.load(Relaxed) - captured0;
    check!(all, r == 1, "physical notch is swallowed by the hook (ret {r})");
    check!(all, p.route(Route::Smoothed) == 1, "route counted as Smoothed");
    let first = f.first().map_or(f64::NAN, |x| x.t_ms - p.ms(t0));
    check!(all, first < 4.0, "first frame emitted {first:.2} ms after the notch");
    check!(all, sum_v(&f) == -120, "one notch delivers exactly -120 units (got {}) in {} frames", sum_v(&f), f.len());
    let moving = f.iter().filter(|x| x.vertical != 0).count();
    check!(all, captured >= moving, "SendInput delivered: {captured} tagged events seen for {moving} non-empty frames");
    let span = f.last().map_or(0.0, |l| l.t_ms - f[0].t_ms);
    check!(all, span > 150.0 && span < 600.0, "glide lasts {span:.0} ms for duration_ms=320");
    let mut dts: Vec<f64> = f.iter().skip(1).map(|x| x.dt_ms).collect();
    dts.sort_by(|a, b| a.total_cmp(b));
    let med = dts.get(dts.len() / 2).copied().unwrap_or(f64::NAN);
    let period = 1e3 / mid.refresh_hz;
    check!(
        all,
        mid.pacing == Pacing::Vsync && (med - period).abs() < period * 0.35,
        "pacing {:?} at {:.1} Hz, median frame step {med:.2} ms vs period {period:.2} ms",
        mid.pacing,
        mid.refresh_hz
    );
    let snap = p.shared.telemetry.snapshot(u64::MAX);
    check!(all, snap.pacing == Pacing::Idle, "render thread idle after glide ({:?})", snap.pacing);
    check!(
        all,
        snap.app.as_ref().is_some_and(|a| a.name == me && !a.custom),
        "live monitor shows app {:?}",
        snap.app.as_ref().map(|a| (&a.name, a.custom))
    );

    // 2. Software-generated wheel passes through untouched.
    let r = fire(WM_MOUSEWHEEL, -120, pt_a, LLMHF_INJECTED, 0);
    let f = p.settle();
    check!(all, r == 0 && f.is_empty() && p.route(Route::Foreign) == 1, "foreign injected wheel passed through (ret {r}, frames {})", f.len());
    let r = fire(WM_MOUSEWHEEL, -120, pt_a, LLMHF_INJECTED, GLIDE_TAG);
    check!(all, r == 0 && p.route(Route::Foreign) == 1, "Glide-tagged events pass and are not counted as foreign");

    // 3. Switched off.
    p.set(&Settings { enabled: false, ..base.clone() });
    let r = wheel_at(pt_a, -120);
    let f = p.settle();
    check!(all, r == 0 && f.is_empty() && p.route(Route::Disabled) == 1, "disabled: passed through");

    // 4. Per-app: excluded, allowlist, override.
    let mut s = base.clone();
    s.apps.insert(me.clone(), AppRule { smooth: false, profile: ProfilePatch::default() });
    p.set(&s);
    let r = wheel_at(pt_a, -120);
    check!(all, r == 0 && p.route(Route::Excluded) == 1, "excluded app: passed through");
    p.set(&Settings { only_listed: true, ..base.clone() });
    let r = wheel_at(pt_a, -120);
    check!(all, r == 0 && p.route(Route::Excluded) == 2, "only-listed mode skips unlisted app");
    let mut s = base.clone();
    s.apps.insert(me.clone(), AppRule { smooth: true, profile: ProfilePatch { step: Some(360.0), ..Default::default() } });
    p.set(&s);
    let r = wheel_at(pt_a, -120);
    let f = p.settle();
    let app = p.shared.telemetry.snapshot(u64::MAX).app;
    check!(all, r == 1 && sum_v(&f) == -360, "per-app step 360 delivers {} units", sum_v(&f));
    check!(all, app.is_some_and(|a| a.custom), "live monitor marks the per-app rule as custom");
    p.set(&base);

    // 5. Horizontal wheel.
    let r = fire(WM_MOUSEHWHEEL, 120, pt_a, 0, 0);
    let f = p.settle();
    check!(all, r == 1 && sum_h(&f) == 120 && sum_v(&f) == 0, "horizontal wheel smoothed: {} units", sum_h(&f));
    let mut s = base.clone();
    s.profile.smooth_horizontal = false;
    p.set(&s);
    let r = fire(WM_MOUSEHWHEEL, 120, pt_a, 0, 0);
    check!(all, r == 0, "smooth_horizontal off: horizontal passed through");
    p.set(&base);

    // 6. Reverse direction setting.
    let mut s = base.clone();
    s.profile.reverse = true;
    p.set(&s);
    wheel_at(pt_a, -120);
    let f = p.settle();
    check!(all, sum_v(&f) == 120, "reverse: wheel down scrolls +{}", sum_v(&f));
    p.set(&base);

    // 7. Slow notches add up exactly; a fast spin accelerates.
    for _ in 0..3 {
        wheel_at(pt_a, -120);
        std::thread::sleep(Duration::from_millis(400));
    }
    let f = p.settle();
    check!(all, sum_v(&f) == -360, "3 slow notches = {} (expect -360, no boost)", sum_v(&f));
    for _ in 0..20 {
        wheel_at(pt_a, -120);
        std::thread::sleep(Duration::from_millis(10));
    }
    let f = p.settle();
    check!(all, sum_v(&f) < -3600, "20-notch fast spin = {} units (unboosted would be -2400)", sum_v(&f));

    // 8. Reversal turns instantly.
    for _ in 0..4 {
        wheel_at(pt_a, -120);
        std::thread::sleep(Duration::from_millis(15));
    }
    std::thread::sleep(Duration::from_millis(30));
    let flip = Instant::now();
    wheel_at(pt_a, 120);
    let f = p.settle();
    let flip_ms = p.ms(flip);
    let after: Vec<&Frame> = f.iter().filter(|x| x.t_ms >= flip_ms && x.vertical != 0).collect();
    let wrong = after.iter().filter(|x| x.vertical < 0).count();
    check!(all, !after.is_empty() && wrong == 0, "after reversal every frame goes the new way ({} frames, {wrong} old-direction)", after.len());

    // Boost off below, so the undisturbed totals are known (6 notches = -720).
    let mut noacc = base.clone();
    noacc.profile.accel_max = 1.0;
    p.set(&noacc);

    // 9. Click stops a glide.
    for _ in 0..6 {
        wheel_at(pt_a, -120);
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(40));
    let click = Instant::now();
    let r = fire(WM_LBUTTONDOWN, 0, pt_a, 0, 0);
    let f = p.settle();
    let click_ms = p.ms(click);
    let late = f.iter().filter(|x| x.t_ms > click_ms + 3.0 && x.vertical != 0).count();
    check!(all, r == 0 && late == 0 && sum_v(&f) > -720, "click stops the glide (moved {} of -720, {late} frames after; click passed on)", sum_v(&f));

    // 10. Moving to another window drops the leftover.
    for _ in 0..6 {
        wheel_at(pt_a, -120);
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(40));
    wheel_at(pt_b, -120);
    let f = p.settle();
    check!(all, sum_v(&f) > -840, "window change cancels leftover: total {} (without the stop: -840)", sum_v(&f));
    p.set(&base);

    // 11. Bypass key (F24 stands in for Alt so nothing else reacts).
    p.set(&Settings { bypass_key: 0x87, ..base.clone() });
    key(0x87, false);
    std::thread::sleep(Duration::from_millis(30));
    let r = wheel_at(pt_a, -120);
    key(0x87, true);
    check!(all, r == 0 && p.route(Route::Bypassed) == 1, "holding the bypass key passes the wheel through");
    p.set(&base);

    // 12. Elevated targets are left alone (Task Manager, if running elevated).
    let tm: Vec<u16> = "TaskManagerWindow\0".encode_utf16().collect();
    let h = unsafe { FindWindowW(tm.as_ptr(), std::ptr::null()) };
    if h.is_null() {
        println!("[SKIP] no Task Manager window to test the elevated route");
    } else {
        let t = target_of(h);
        println!("[INFO] Task Manager: app={:?} elevated={}", t.app, t.elevated);
    }

    // 13. Idle: no frames once everything has settled.
    p.settle();
    std::thread::sleep(Duration::from_millis(500));
    let f = p.settle();
    check!(all, f.is_empty() && p.shared.telemetry.snapshot(u64::MAX).pacing == Pacing::Idle, "idle: no frames, render thread asleep");

    assert!(all, "some live checks failed");
}
