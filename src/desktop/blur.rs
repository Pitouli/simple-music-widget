//! Native Windows blur ("acrylic") behind the window.

use std::ffi::c_void;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Dwm::DwmExtendFrameIntoClientArea;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::UI::Controls::MARGINS;
use windows_sys::core::w;

#[repr(C)]
struct AccentPolicy {
    state: u32,
    flags: u32,
    gradient_color: u32,
    animation_id: u32,
}

#[repr(C)]
struct WindowCompositionAttribData {
    attrib: u32,
    data: *mut c_void,
    size: usize,
}

type SetWindowCompositionAttribute = unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> i32;

const WCA_ACCENT_POLICY: u32 = 19;
const ACCENT_ENABLE_BLURBEHIND: u32 = 3;
const ACCENT_ENABLE_ACRYLICBLURBEHIND: u32 = 4;

/// Enables the acrylic blur behind the window (Windows 10 1803+), or the plain blur.
/// Returns `false` if Windows refuses: the widget then uses an opaque background.
pub fn enable(hwnd: HWND) -> bool {
    // The DirectX output sits on top of the window's GDI surface: the DWM frame is extended
    // over the whole window and that surface is black (= transparent, see `window::create`), so
    // that the translucent parts of the output let the blur through.
    let margins = MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
    unsafe {
        DwmExtendFrameIntoClientArea(hwnd, &margins);

        let user32 = GetModuleHandleW(w!("user32.dll"));
        if user32.is_null() {
            return false;
        }
        let Some(proc) = GetProcAddress(user32, c"SetWindowCompositionAttribute".as_ptr().cast()) else {
            return false;
        };
        let set_attribute: SetWindowCompositionAttribute = std::mem::transmute(proc);
        [ACCENT_ENABLE_ACRYLICBLURBEHIND, ACCENT_ENABLE_BLURBEHIND].into_iter().any(|state| {
            // Almost no tint: the UI paints its own.
            let mut policy = AccentPolicy { state, flags: 2, gradient_color: 0x0100_0000, animation_id: 0 };
            let mut data = WindowCompositionAttribData {
                attrib: WCA_ACCENT_POLICY,
                data: (&raw mut policy).cast(),
                size: size_of::<AccentPolicy>(),
            };
            set_attribute(hwnd, &mut data) != 0
        })
    }
}
