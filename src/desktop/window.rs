//! Keeps the window "glued to the desktop".
//!
//! How it works:
//! - In the window procedure, every WM_WINDOWPOSCHANGING is rewritten to keep it in place
//!   (right-hand column) and, in the window stack, just above the desktop window (the one that
//!   holds the icons: Progman or a WorkerW). It is therefore behind every other window but in
//!   front of the wallpaper: when "Show desktop" (Win+D) minimizes all windows, it stays
//!   visible, and a second Win+D restores the windows as usual.
//!   (HWND_BOTTOM would not do: it would put the widget *below* the desktop.)
//! - Fallback option: "always on top" mode (permanent WS_EX_TOPMOST).
//! - Tool window (no button in the taskbar or in Alt+Tab), never activated by a click,
//!   impossible to move, minimize or close by mistake.

use super::{WINDOW_CLASS, WINDOW_TITLE};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, Ordering::Relaxed};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::{BLACK_BRUSH, GetStockObject};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

/// wParam value that lets a WM_CLOSE through (sent by `--quit` or by the menu).
pub const QUIT_MAGIC: usize = 0x534D_5751;
const TIMER_ID: usize = 0x534D;
const TIMER_MS: u32 = 500;
const MIN_WIDTH: i32 = 200;
/// DPI of a display at 100 % scaling.
pub const BASE_DPI: i32 = 96;

/// Frame styles that are permanently removed: no title bar, border or buttons.
const FRAME_STYLES: u32 =
    WS_CAPTION | WS_BORDER | WS_DLGFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU | WS_THICKFRAME;

// The window procedure is a plain function called by Windows, hence the global state.
static ALWAYS_ON_TOP: AtomicBool = AtomicBool::new(false);
/// True once closing was asked for on purpose (menu, `--quit`, end of session).
static QUIT_REQUESTED: AtomicBool = AtomicBool::new(false);
static WIDTH: AtomicI32 = AtomicI32::new(512);
static WINDOW: AtomicIsize = AtomicIsize::new(0);

fn window() -> HWND {
    WINDOW.load(Relaxed) as HWND
}

/// Handles the messages meant for the interface. `None`: let Windows handle the message.
pub type Handler = fn(HWND, u32, WPARAM, LPARAM) -> Option<LRESULT>;

static HANDLER: OnceLock<Handler> = OnceLock::new();

/// Sent by [`wake`].
pub const WM_WAKE: u32 = WM_APP + 1;

/// Sends [`WM_WAKE`] to the window, from any thread.
pub fn wake() {
    let hwnd = window();
    if !hwnd.is_null() {
        unsafe { PostMessageW(hwnd, WM_WAKE, 0, 0) };
    }
}

/// Creates the window, at its place but hidden: see [`show`].
pub fn create(width: i32, always_on_top: bool, handler: Handler) -> Option<HWND> {
    WIDTH.store(width.max(MIN_WIDTH), Relaxed);
    ALWAYS_ON_TOP.store(always_on_top, Relaxed);
    let _ = HANDLER.set(handler);
    let hwnd = unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = GetModuleHandleW(std::ptr::null());
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            // With the DWM frame extended over the whole window, black is transparent: only the
            // DirectX output (with its translucent parts) is laid over the Windows blur.
            hbrBackground: GetStockObject(BLACK_BRUSH),
            lpszClassName: WINDOW_CLASS,
            ..std::mem::zeroed()
        });
        CreateWindowExW(
            widget_ex_style(0),
            WINDOW_CLASS,
            WINDOW_TITLE,
            WS_POPUP | WS_CLIPSIBLINGS | WS_CLIPCHILDREN,
            0,
            0,
            MIN_WIDTH,
            MIN_WIDTH,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        )
    };
    if hwnd.is_null() {
        return None;
    }
    WINDOW.store(hwnd as isize, Relaxed);
    remove_dwm_decorations(hwnd);
    reposition();
    Some(hwnd)
}

/// Shows the window, and keeps it in place from now on.
pub fn show() {
    unsafe {
        ShowWindow(window(), SW_SHOWNOACTIVATE);
        SetTimer(window(), TIMER_ID, TIMER_MS, None);
    }
    reposition();
}

/// Runs until the window is destroyed.
pub fn run() {
    unsafe {
        let mut message = std::mem::zeroed();
        while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
            DispatchMessageW(&message);
        }
    }
}

/// Changes the width of the widget (pixels at 100 %) and moves it at once.
pub fn set_width(width: i32) {
    WIDTH.store(width.max(MIN_WIDTH), Relaxed);
    reposition();
}

/// Turns the "always on top" fallback mode on or off.
pub fn set_always_on_top(on: bool) {
    ALWAYS_ON_TOP.store(on, Relaxed);
    reposition();
}

pub fn quit_requested() -> bool {
    QUIT_REQUESTED.load(Relaxed)
}

/// Closes the widget cleanly (the only way past the WM_CLOSE lock).
pub fn request_quit() {
    let hwnd = window();
    if !hwnd.is_null() {
        unsafe { PostMessageW(hwnd, WM_CLOSE, QUIT_MAGIC, 0) };
    }
}

fn widget_ex_style(ex_style: u32) -> u32 {
    (ex_style | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) & !WS_EX_APPWINDOW
}

/// Square corners, no outline, no shadow: flat, like the Windows 10 taskbar.
/// Windows 10 windows are already square and simply ignore the first two attributes.
fn remove_dwm_decorations(hwnd: HWND) {
    const DWMWA_NCRENDERING_POLICY: u32 = 2;
    const DWMNCRP_DISABLED: u32 = 1;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWCP_DONOTROUND: u32 = 1;
    const DWMWA_BORDER_COLOR: u32 = 34;
    const DWMWA_COLOR_NONE: u32 = 0xFFFF_FFFE;
    for (attribute, value) in [
        (DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND),
        (DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE),
        (DWMWA_NCRENDERING_POLICY, DWMNCRP_DISABLED),
    ] {
        unsafe { DwmSetWindowAttribute(hwnd, attribute, (&raw const value).cast(), size_of::<u32>() as u32) };
    }
}

/// Right-hand column of the work area. `width` is given at 100 % and follows display scaling.
fn column_rect(work_area: RECT, width: i32, dpi: i32) -> RECT {
    let width = (width * dpi / BASE_DPI).min(work_area.right - work_area.left);
    RECT { left: work_area.right - width, ..work_area }
}

fn target_rect() -> RECT {
    let mut work_area = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
    let hwnd = window();
    let dpi = unsafe {
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut work_area).cast(), 0);
        if hwnd.is_null() { 0 } else { GetDpiForWindow(hwnd) as i32 }
    };
    column_rect(work_area, WIDTH.load(Relaxed), if dpi == 0 { BASE_DPI } else { dpi })
}

/// Puts the window back in its column, at the right level of the stack.
fn reposition() {
    let hwnd = window();
    if hwnd.is_null() {
        return;
    }
    let always_on_top = ALWAYS_ON_TOP.load(Relaxed);
    let r = target_rect();
    // HWND_NOTOPMOST leaves the "always on top" mode if needed; WM_WINDOWPOSCHANGING then
    // takes care of the right place in the stack.
    let after = if always_on_top { HWND_TOPMOST } else { HWND_NOTOPMOST };
    unsafe {
        SetWindowPos(hwnd, after, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | SWP_FRAMECHANGED);
    }
    if !always_on_top {
        send_to_desktop_level(hwnd);
    }
}

/// Any z-order request will do: WM_WINDOWPOSCHANGING rewrites it to "just above the desktop".
fn send_to_desktop_level(hwnd: HWND) {
    unsafe { SetWindowPos(hwnd, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE) };
}

/// The desktop window that holds the icons (Progman, or a WorkerW in some cases).
fn desktop_window() -> HWND {
    unsafe extern "system" fn find(hwnd: HWND, out: LPARAM) -> windows_sys::core::BOOL {
        unsafe {
            if FindWindowExW(hwnd, std::ptr::null_mut(), w!("SHELLDLL_DefView"), std::ptr::null()).is_null() {
                return 1;
            }
            *(out as *mut HWND) = hwnd;
        }
        0
    }
    let mut found: HWND = std::ptr::null_mut();
    unsafe {
        EnumWindows(Some(find), &raw mut found as LPARAM);
        if found.is_null() {
            found = FindWindowW(w!("Progman"), std::ptr::null());
        }
    }
    found
}

/// Window after which to insert the widget so that it sits just above the desktop.
/// `None`: it is already there, leave the stack alone.
fn insert_after_for_desktop_level(hwnd: HWND) -> Option<HWND> {
    let desktop = desktop_window();
    if desktop.is_null() {
        return Some(HWND_BOTTOM);
    }
    let above = unsafe { GetWindow(desktop, GW_HWNDPREV) };
    if above == hwnd {
        None
    } else if above.is_null() {
        Some(HWND_TOP)
    } else {
        Some(above)
    }
}

/// Repairs whatever Explorer or another application did to the window.
fn on_timer(hwnd: HWND) {
    let is_topmost = unsafe {
        // Never minimized nor hidden.
        if IsIconic(hwnd) != 0 || IsWindowVisible(hwnd) == 0 {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0
    };
    if ALWAYS_ON_TOP.load(Relaxed) != is_topmost {
        reposition();
    } else if !is_topmost && insert_after_for_desktop_level(hwnd).is_some() {
        send_to_desktop_level(hwnd);
    }
}

fn on_position_changing(hwnd: HWND, pos: &mut WINDOWPOS) {
    let r = target_rect();
    pos.x = r.left;
    pos.y = r.top;
    pos.cx = r.right - r.left;
    pos.cy = r.bottom - r.top;
    pos.flags &= !(SWP_NOMOVE | SWP_NOSIZE | SWP_HIDEWINDOW);
    if ALWAYS_ON_TOP.load(Relaxed) {
        // Nobody can push the widget down the stack.
        if pos.flags & SWP_NOZORDER == 0 {
            pos.hwndInsertAfter = HWND_TOPMOST;
        }
    } else if pos.hwndInsertAfter != HWND_NOTOPMOST {
        match insert_after_for_desktop_level(hwnd) {
            Some(after) => {
                pos.hwndInsertAfter = after;
                pos.flags &= !SWP_NOZORDER;
            }
            None => pos.flags |= SWP_NOZORDER,
        }
    }
    pos.flags |= SWP_NOACTIVATE;
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_WINDOWPOSCHANGING => on_position_changing(hwnd, &mut *(lparam as *mut WINDOWPOS)),
            // Whatever changes the window styles: enforce ours.
            WM_STYLECHANGING => {
                let styles = &mut *(lparam as *mut STYLESTRUCT);
                match wparam as i32 {
                    GWL_EXSTYLE => styles.styleNew = widget_ex_style(styles.styleNew),
                    GWL_STYLE => styles.styleNew &= !FRAME_STYLES,
                    _ => {}
                }
            }
            // End of session or shutdown: above all, do not relaunch.
            WM_QUERYENDSESSION => QUIT_REQUESTED.store(true, Relaxed),
            // Zero: another program cancelled it, and the widget goes on.
            WM_ENDSESSION => QUIT_REQUESTED.store(wparam != 0, Relaxed),
            WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
            // Never a frame: the whole window is client area, even if a title bar style
            // comes back (for instance while the folder picker is open).
            WM_NCCALCSIZE if wparam != 0 => return 0,
            // Windows must never draw a "classic" title bar on the widget (it would otherwise
            // show up when a dialog box opens or closes).
            WM_NCPAINT => return 0,
            WM_NCACTIVATE => return 1,
            WM_SYSCOMMAND
                if matches!((wparam & 0xFFF0) as u32, SC_MINIMIZE | SC_MAXIMIZE | SC_CLOSE | SC_MOVE | SC_SIZE) =>
            {
                return 0;
            }
            WM_CLOSE if wparam != QUIT_MAGIC => return 0,
            WM_CLOSE => QUIT_REQUESTED.store(true, Relaxed),
            WM_SIZE if wparam == SIZE_MINIMIZED as usize => {
                ShowWindowAsync(hwnd, SW_SHOWNOACTIVATE);
            }
            // Then goes on to the interface, which uses it too.
            WM_TIMER if wparam == TIMER_ID => on_timer(hwnd),
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_DPICHANGED => {
                let result = DefWindowProcW(hwnd, msg, wparam, lparam);
                reposition();
                if let Some(handler) = HANDLER.get() {
                    handler(hwnd, msg, wparam, lparam);
                }
                return result;
            }
            WM_DESTROY => PostQuitMessage(0),
            _ => {}
        }
        if let Some(result) = HANDLER.get().and_then(|handler| handler(hwnd, msg, wparam, lparam)) {
            return result;
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK_AREA: RECT = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };

    fn edges(r: RECT) -> [i32; 4] {
        [r.left, r.top, r.right, r.bottom]
    }

    #[test]
    fn column_is_on_the_right_and_as_tall_as_the_work_area() {
        assert_eq!(edges(column_rect(WORK_AREA, 512, 96)), [1408, 0, 1920, 1040]);
    }

    #[test]
    fn column_follows_display_scaling() {
        assert_eq!(edges(column_rect(WORK_AREA, 512, 144)), [1152, 0, 1920, 1040]);
    }

    #[test]
    fn column_never_exceeds_the_work_area() {
        assert_eq!(edges(column_rect(RECT { left: 100, ..WORK_AREA }, 5000, 96)), [100, 0, 1920, 1040]);
    }
}
