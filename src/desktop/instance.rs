//! Single instance, remote shutdown and automatic start.

use super::{WINDOW_CLASS, WINDOW_TITLE, window::QUIT_MAGIC};
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_CLOSE};
use windows_sys::core::{PCWSTR, w};

/// Classes of the window of the widget, now and in the versions up to 0.2 (which used winit).
/// Needed to find it: an Explorer window open on the default music folder has the same title.
const WINDOW_CLASSES: [PCWSTR; 2] = [WINDOW_CLASS, w!("Window Class")];

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE: PCWSTR = w!("SimpleMusicWidget");

/// Returns `false` if another instance is already running.
pub fn acquire_single_instance() -> bool {
    unsafe {
        // The mutex is deliberately never closed: it lives as long as the process.
        let mutex = CreateMutexW(std::ptr::null(), 0, w!("Local\\SimpleMusicWidget.Instance"));
        !(mutex.is_null() || GetLastError() == ERROR_ALREADY_EXISTS)
    }
}

/// Asks the running instance, if any, to close.
pub fn quit_running_instance() {
    for class in WINDOW_CLASSES {
        unsafe {
            let hwnd = FindWindowW(class, WINDOW_TITLE);
            if !hwnd.is_null() {
                PostMessageW(hwnd, WM_CLOSE, QUIT_MAGIC, 0);
            }
        }
    }
}

/// Adds the widget to (or removes it from) the programs started with the user session.
pub fn set_autostart(enabled: bool) {
    unsafe {
        if enabled {
            let Ok(exe) = std::env::current_exe() else { return };
            let command: Vec<u16> = format!("\"{}\"\0", exe.display()).encode_utf16().collect();
            let size = size_of_val(command.as_slice()) as u32;
            RegSetKeyValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE, REG_SZ, command.as_ptr().cast(), size);
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE);
        }
    }
}
