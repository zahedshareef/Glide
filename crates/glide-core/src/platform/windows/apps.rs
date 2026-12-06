//! Process identity: executable name and integrity level, plus the visible-app picker.

use std::collections::BTreeMap;
use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::null_mut;
use std::sync::OnceLock;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM};
use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows_sys::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TokenIntegrityLevel, TOKEN_MANDATORY_LABEL,
    TOKEN_QUERY,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, OpenProcessToken, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindow, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, GW_OWNER,
};

use crate::platform::AppInfo;
use crate::settings::normalize_app;

pub(crate) struct ProcessInfo {
    pub app: String,
    pub path: String,
    pub elevated: bool,
}

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CloseHandle(self.0) };
        }
    }
}

fn integrity_of(process: HANDLE) -> Option<u32> {
    let mut token: HANDLE = null_mut();
    if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } == 0 {
        return None;
    }
    let token = Handle(token);
    let mut buf = [0u64; 16];
    let mut len = 0u32;
    let ok = unsafe {
        GetTokenInformation(token.0, TokenIntegrityLevel, buf.as_mut_ptr() as *mut c_void, size_of::<[u64; 16]>() as u32, &mut len)
    };
    if ok == 0 {
        return None;
    }
    let label = unsafe { &*(buf.as_ptr() as *const TOKEN_MANDATORY_LABEL) };
    let sid = label.Label.Sid;
    unsafe {
        let count = *GetSidSubAuthorityCount(sid);
        if count == 0 {
            return None;
        }
        Some(*GetSidSubAuthority(sid, count as u32 - 1))
    }
}

fn own_integrity() -> u32 {
    static OWN: OnceLock<u32> = OnceLock::new();
    *OWN.get_or_init(|| {
        let h = Handle(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, GetCurrentProcessId()) });
        integrity_of(h.0).unwrap_or(0x2000) // medium
    })
}

pub(crate) fn process_info(pid: u32) -> ProcessInfo {
    let h = Handle(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) });
    if h.0.is_null() {
        // Protected or system process: we could not inject into it anyway.
        return ProcessInfo { app: String::new(), path: String::new(), elevated: true };
    }
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let path = if unsafe { QueryFullProcessImageNameW(h.0, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) } != 0 {
        String::from_utf16_lossy(&buf[..len as usize])
    } else {
        String::new()
    };
    let elevated = integrity_of(h.0).is_some_and(|il| il > own_integrity());
    ProcessInfo { app: normalize_app(&path), path, elevated }
}

fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
    let hr = unsafe {
        DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as u32, &mut cloaked as *mut u32 as *mut c_void, size_of::<u32>() as u32)
    };
    hr >= 0 && cloaked != 0
}

unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> i32 {
    let out = unsafe { &mut *(lparam as *mut Vec<(u32, String)>) };
    unsafe {
        if IsWindowVisible(hwnd) == 0 || !GetWindow(hwnd, GW_OWNER).is_null() || is_cloaked(hwnd) {
            return 1;
        }
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return 1;
        }
        let mut buf = vec![0u16; len as usize + 1];
        let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        out.push((pid, String::from_utf16_lossy(&buf[..n.max(0) as usize])));
    }
    1
}

/// Apps that currently have a visible top-level window, one entry per executable.
pub fn visible_apps() -> Vec<AppInfo> {
    let mut windows: Vec<(u32, String)> = Vec::new();
    unsafe { EnumWindows(Some(collect), &mut windows as *mut _ as LPARAM) };
    let own = unsafe { GetCurrentProcessId() };
    let mut by_app: BTreeMap<String, AppInfo> = BTreeMap::new();
    for (pid, title) in windows {
        if pid == own {
            continue;
        }
        let info = process_info(pid);
        if info.app.is_empty() {
            continue;
        }
        by_app.entry(info.app.clone()).or_insert(AppInfo { app: info.app, title, path: info.path });
    }
    by_app.into_values().collect()
}
