//! Raw Input sink: device attribution and hook health.
//!
//! The low-level hook cannot see which device produced a wheel event. Raw Input can:
//! precision touchpads report HID digitizer frames (usage page 0x0D, usage 0x05) while
//! fingers are down, and mice report RI_MOUSE_WHEEL. We timestamp both and let the hook
//! classify events from those timestamps (see [`is_touchpad`]).
//!
//! It also doubles as a watchdog: Windows silently removes a low-level hook that ever runs
//! too long (e.g. the machine was swapping). If the mouse keeps reporting wheel motion but
//! the hook stopped seeing any, we ask the hook thread to reinstall itself.

use std::io;
use std::mem::size_of;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::Arc;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::{
    GetRawInputData, RegisterRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RIDEV_INPUTSINK,
    RID_HEADER, RID_INPUT, RIM_TYPEHID, RIM_TYPEMOUSE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, PostThreadMessageW,
    RegisterClassExW, HWND_MESSAGE, MSG, WM_INPUT, WNDCLASSEXW,
};

use super::{hook, now_ns};
use crate::platform::Shared;

const RI_MOUSE_WHEEL: u16 = 0x0400;
const RI_MOUSE_HWHEEL: u16 = 0x0800;
const HID_USAGE_PAGE_GENERIC: u16 = 0x01;
const HID_USAGE_MOUSE: u16 = 0x02;
const HID_USAGE_PAGE_DIGITIZER: u16 = 0x0D;
const HID_USAGE_TOUCHPAD: u16 = 0x05;

/// Fingers on the pad within this window: the wheel event is the touchpad's.
const CONTACT_NS: u64 = 80_000_000;
/// After lift-off the touchpad keeps sending inertia (fractional deltas) for a while.
const INERTIA_NS: u64 = 2_000_000_000;
/// The hook should see a wheel event before its raw report; allow generous slack.
const WATCHDOG_SLACK_NS: u64 = 400_000_000;
const WATCHDOG_STRIKES: u32 = 3;

static LAST_TOUCH_NS: AtomicU64 = AtomicU64::new(0);
static LAST_MOUSE_WHEEL_NS: AtomicU64 = AtomicU64::new(0);
static STRIKES: AtomicU32 = AtomicU32::new(0);

fn age(now: u64, then: &AtomicU64) -> u64 {
    let t = then.load(Relaxed);
    if t == 0 {
        u64::MAX
    } else {
        now.saturating_sub(t)
    }
}

/// Is this wheel event (raw delta) coming from a precision touchpad?
pub(crate) fn is_touchpad(now: u64, delta: i16) -> bool {
    let touch = age(now, &LAST_TOUCH_NS);
    if touch < CONTACT_NS {
        return true;
    }
    // Touchpad inertia: fingers lifted recently, delta not a whole notch, and no mouse
    // wheel report since the touchpad was last touched.
    let fractional = delta % 120 != 0;
    fractional && touch < INERTIA_NS && age(now, &LAST_MOUSE_WHEEL_NS) > touch
}

fn on_input(lparam: LPARAM) {
    let handle = lparam as HRAWINPUT;
    let mut header: RAWINPUTHEADER = unsafe { std::mem::zeroed() };
    let mut size = size_of::<RAWINPUTHEADER>() as u32;
    let hsize = size_of::<RAWINPUTHEADER>() as u32;
    if unsafe { GetRawInputData(handle, RID_HEADER, &mut header as *mut _ as *mut _, &mut size, hsize) } == u32::MAX {
        return;
    }
    let now = now_ns();
    match header.dwType {
        RIM_TYPEHID => LAST_TOUCH_NS.store(now, Relaxed),
        // Injected events (ours and others') carry no device handle.
        RIM_TYPEMOUSE if !header.hDevice.is_null() => {
            let mut raw: RAWINPUT = unsafe { std::mem::zeroed() };
            let mut size = size_of::<RAWINPUT>() as u32;
            if unsafe { GetRawInputData(handle, RID_INPUT, &mut raw as *mut _ as *mut _, &mut size, hsize) } == u32::MAX {
                return;
            }
            let flags = unsafe { raw.data.mouse.Anonymous.Anonymous.usButtonFlags };
            if flags & (RI_MOUSE_WHEEL | RI_MOUSE_HWHEEL) != 0 {
                LAST_MOUSE_WHEEL_NS.store(now, Relaxed);
                watchdog(now);
            }
        }
        _ => {}
    }
}

fn watchdog(now: u64) {
    let seen = hook::LAST_WHEEL_NS.load(Relaxed);
    if now.saturating_sub(seen) > WATCHDOG_SLACK_NS {
        if STRIKES.fetch_add(1, Relaxed) + 1 >= WATCHDOG_STRIKES {
            STRIKES.store(0, Relaxed);
            unsafe { PostThreadMessageW(hook::thread_id(), hook::WM_REINSTALL, 0, 0) };
        }
    } else {
        STRIKES.store(0, Relaxed);
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_INPUT {
        on_input(lparam);
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub(crate) fn run(_shared: Arc<Shared>, ready: &dyn Fn(io::Result<()>)) {
    let class = wide("GlideRawInputSink");
    let hinst = unsafe { GetModuleHandleW(null_mut()) };
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(wndproc),
        hInstance: hinst,
        lpszClassName: class.as_ptr(),
        ..unsafe { std::mem::zeroed() }
    };
    unsafe { RegisterClassExW(&wc) };
    let hwnd = unsafe {
        CreateWindowExW(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0, HWND_MESSAGE, null_mut(), hinst, null_mut())
    };
    if hwnd.is_null() {
        return ready(Err(io::Error::last_os_error()));
    }

    let mouse = RAWINPUTDEVICE {
        usUsagePage: HID_USAGE_PAGE_GENERIC,
        usUsage: HID_USAGE_MOUSE,
        dwFlags: RIDEV_INPUTSINK,
        hwndTarget: hwnd,
    };
    let touchpad = RAWINPUTDEVICE { usUsagePage: HID_USAGE_PAGE_DIGITIZER, usUsage: HID_USAGE_TOUCHPAD, ..mouse };
    let size = size_of::<RAWINPUTDEVICE>() as u32;
    if unsafe { RegisterRawInputDevices(&mouse, 1, size) } == 0 {
        unsafe { DestroyWindow(hwnd) };
        return ready(Err(io::Error::last_os_error()));
    }
    // Machines without a precision touchpad simply never deliver these.
    unsafe { RegisterRawInputDevices(&touchpad, 1, size) };
    ready(Ok(()));

    let mut msg: MSG = unsafe { std::mem::zeroed() };
    while unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) } > 0 {
        unsafe { DispatchMessageW(&msg) };
    }
    unsafe { DestroyWindow(hwnd) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_by_device_activity() {
        LAST_TOUCH_NS.store(0, Relaxed);
        assert!(!is_touchpad(1_000_000_000, -120));
        LAST_TOUCH_NS.store(1_000_000_000, Relaxed);
        assert!(is_touchpad(1_010_000_000, -120), "fingers down");
        assert!(is_touchpad(1_500_000_000, -37), "inertia tail");
        assert!(!is_touchpad(1_500_000_000, -120), "whole notch after lift-off is a mouse");
        LAST_MOUSE_WHEEL_NS.store(1_400_000_000, Relaxed);
        assert!(!is_touchpad(1_500_000_000, -37), "hi-res mouse used after touchpad");
    }
}
