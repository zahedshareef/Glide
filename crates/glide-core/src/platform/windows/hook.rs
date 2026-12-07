//! The low-level mouse hook. Windows gives every WH_MOUSE_LL callback a hard time budget
//! (LowLevelHooksTimeout) and *silently uninstalls* hooks that exceed it, so this callback
//! does the minimum: a few key-state reads, one cached window→app lookup, one lock-free
//! config load and a channel send. All physics happens on the render thread.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::Sender;
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetAncestor, GetMessageW, GetWindowThreadProcessId, SetWindowsHookExW, UnhookWindowsHookEx,
    WindowFromPoint, GA_ROOT, HHOOK, LLMHF_INJECTED, MSG, MSLLHOOKSTRUCT, WH_MOUSE_LL, WM_APP, WM_LBUTTONDOWN,
    WM_MBUTTONDOWN, WM_MOUSEHWHEEL, WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_XBUTTONDOWN,
};

use super::{apps, now_ns, rawinput, Msg, GLIDE_TAG};
use crate::engine::Direction;
use crate::platform::Shared;
use crate::telemetry::Route;

/// Posted by the watchdog when Windows has dropped our hook.
pub(crate) const WM_REINSTALL: u32 = WM_APP + 1;

const VK_SHIFT: i32 = 0x10;
const VK_CONTROL: i32 = 0x11;

/// Last time the hook saw a physical wheel event (for the watchdog).
pub(crate) static LAST_WHEEL_NS: AtomicU64 = AtomicU64::new(0);
static THREAD_ID: AtomicU32 = AtomicU32::new(0);

struct Ctx {
    shared: Arc<Shared>,
    tx: Sender<Msg>,
}

static CTX: OnceLock<Ctx> = OnceLock::new();

pub(crate) fn set_thread_id(tid: u32) {
    THREAD_ID.store(tid, Relaxed);
}

pub(crate) fn thread_id() -> u32 {
    THREAD_ID.load(Relaxed)
}

pub(crate) fn key_down(vk: i32) -> bool {
    vk != 0 && unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000 != 0
}

pub(crate) fn ctrl_down() -> bool {
    key_down(VK_CONTROL)
}

fn install() -> io::Result<HHOOK> {
    let hook = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(proc), GetModuleHandleW(null_mut()), 0) };
    if hook.is_null() {
        Err(io::Error::last_os_error())
    } else {
        Ok(hook)
    }
}

pub(crate) fn run(shared: Arc<Shared>, tx: Sender<Msg>, ready: &dyn Fn(io::Result<()>)) {
    if CTX.set(Ctx { shared: shared.clone(), tx }).is_err() {
        ready(Err(io::Error::other("Glide's input hook is already running")));
        return;
    }
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) };
    let mut hook = match install() {
        Ok(h) => h,
        Err(e) => return ready(Err(e)),
    };
    ready(Ok(()));

    let mut msg: MSG = unsafe { std::mem::zeroed() };
    while unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) } > 0 {
        if msg.message == WM_REINSTALL {
            unsafe { UnhookWindowsHookEx(hook) };
            if let Ok(h) = install() {
                hook = h;
                shared.telemetry.hook_reinstalled();
            }
        }
    }
    unsafe { UnhookWindowsHookEx(hook) };
}

/// The app that owns a top-level window, cached per window and validated by process id.
#[derive(Clone)]
struct Target {
    pid: u32,
    app: Arc<str>,
    /// Higher integrity than Glide (e.g. Task Manager, an admin console). UIPI would
    /// silently drop our injected events there, so its scrolling is passed through.
    elevated: bool,
}

thread_local! {
    static TARGETS: RefCell<HashMap<usize, Target>> = RefCell::new(HashMap::new());
}

fn target_of(root: HWND) -> Target {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(root, &mut pid) };
    TARGETS.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(t) = cache.get(&(root as usize)).filter(|t| t.pid == pid) {
            return t.clone();
        }
        let info = apps::process_info(pid);
        let t = Target { pid, app: info.app.into(), elevated: info.elevated };
        if cache.len() > 512 {
            cache.clear();
        }
        cache.insert(root as usize, t.clone());
        t
    })
}

unsafe extern "system" fn proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let pass = || unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) };
    if code < 0 {
        return pass();
    }
    let Some(ctx) = CTX.get() else { return pass() };
    let info = unsafe { &*(lparam as *const MSLLHOOKSTRUCT) };
    let injected = info.flags & LLMHF_INJECTED != 0;
    let msg = wparam as u32;

    match msg {
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            if injected {
                if info.dwExtraInfo != GLIDE_TAG {
                    ctx.shared.telemetry.count(Route::Foreign);
                }
                return pass();
            }
            if wheel(ctx, msg == WM_MOUSEHWHEEL, info.pt, (info.mouseData >> 16) as u16 as i16) {
                1
            } else {
                pass()
            }
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN if !injected => {
            let _ = ctx.tx.send(Msg::Click);
            pass()
        }
        _ => pass(),
    }
}

/// Decide what to do with one physical wheel event. `true` = swallowed and queued.
fn wheel(ctx: &Ctx, horizontal: bool, pt: POINT, raw: i16) -> bool {
    let at = Instant::now();
    let now = now_ns();
    LAST_WHEEL_NS.store(now, Relaxed);
    let t = &ctx.shared.telemetry;
    let cfg = ctx.shared.config.load();

    let route = |r: Route| {
        t.count(r);
        false
    };
    if !cfg.enabled {
        return route(Route::Disabled);
    }
    if raw == 0 {
        return false;
    }
    if cfg.passthrough_zoom && ctrl_down() {
        let _ = ctx.tx.send(Msg::Stop); // a glide in flight would otherwise become zoom
        return route(Route::Zoom);
    }
    if key_down(cfg.bypass_key as i32) {
        return route(Route::Bypassed);
    }
    if cfg.touchpad_passthrough && rawinput::is_touchpad(now, raw) {
        return route(Route::Touchpad);
    }

    let root = unsafe { GetAncestor(WindowFromPoint(pt), GA_ROOT) };
    if root.is_null() {
        return false;
    }
    let target = target_of(root);
    if target.elevated {
        return route(Route::Elevated);
    }
    let Some(profile) = cfg.resolve(&target.app) else {
        return route(Route::Excluded);
    };

    let (dir, delta) = if horizontal {
        if !profile.smooth_horizontal {
            return route(Route::Excluded);
        }
        (Direction::Horizontal, raw as f64)
    } else if profile.shift_horizontal && key_down(VK_SHIFT) {
        if !profile.smooth_horizontal {
            return false;
        }
        // Wheel down (negative) with Shift scrolls right (positive HWHEEL).
        (Direction::Horizontal, -(raw as f64))
    } else {
        (Direction::Vertical, raw as f64)
    };

    let custom = !Arc::ptr_eq(&profile, &cfg.default);
    let sent = ctx.tx.send(Msg::Wheel { dir, delta, at, window: root as usize, app: target.app, profile, custom });
    if sent.is_err() {
        return false; // render thread gone: never eat input we cannot replay
    }
    t.count(Route::Smoothed);
    true
}

#[cfg(test)]
#[path = "live_test.rs"]
mod live_test;
