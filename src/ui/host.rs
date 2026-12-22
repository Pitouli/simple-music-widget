//! Connects the interface to the window: mouse, timers, painting.

use super::painter::{Bitmaps, Painter};
use super::scene::{ImageKey, Point, Rect};
use super::text::Fonts;
use super::{App, Effect, cover};
use crate::audio::Audio;
use crate::config::Config;
use crate::desktop::canvas::Canvas;
use crate::desktop::{blur, window};
use std::cell::RefCell;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT as PixelRect;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Time between two checks of the Windows settings the widget follows.
const THEME_INTERVAL: Duration = Duration::from_secs(5);
const TOOLTIP_TIMER: usize = 1;
const TOOLTIP_DELAY_MS: u32 = 500;
/// Distance for one line of the "lines to scroll" setting of Windows.
const WHEEL_LINE: f32 = 32.0;

struct Host {
    hwnd: HWND,
    app: App,
    /// Whether the window has the native Windows blur.
    blur: bool,
    /// `None` after a failure of the graphics driver, until it works again.
    canvas: Option<Canvas>,
    bitmaps: Bitmaps,
    /// Windows will tell when the mouse leaves the window.
    tracking: bool,
    theme_checked: Instant,
}

thread_local! {
    static HOST: RefCell<Option<Host>> = const { RefCell::new(None) };
}

/// Shows the widget until its window is destroyed. Returns `false` if it could not start.
pub fn run(config: Config) -> bool {
    let Some(hwnd) = window::create(config.width_px, config.always_on_top, on_message) else { return false };
    let Ok(fonts) = Fonts::new() else { return false };
    let blur = blur::enable(hwnd);
    let app = App::new(config, blur, Audio::new(window::wake), fonts);
    let mut host =
        Host { hwnd, app, blur, canvas: None, bitmaps: Bitmaps::new(), tracking: false, theme_checked: Instant::now() };
    host.refresh();
    if host.canvas.is_none() {
        return false;
    }
    HOST.set(Some(host));
    window::show();
    window::run();
    // Now rather than when the process ends: DirectX may already be unloaded by then.
    HOST.take();
    true
}

impl Host {
    /// Size of the window in pixels, and pixels per unit of the interface.
    fn geometry(&self) -> ((i32, i32), f32) {
        let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        let dpi = unsafe {
            GetClientRect(self.hwnd, &mut rect);
            GetDpiForWindow(self.hwnd).max(1)
        };
        ((rect.right.max(1), rect.bottom.max(1)), dpi as f32 / window::BASE_DPI as f32)
    }

    /// Puts on screen what changed.
    fn refresh(&mut self) {
        let (size, scale) = self.geometry();
        self.app.set_size((size.0 as f32 / scale, size.1 as f32 / scale));
        for _ in 0..2 {
            let changed = self.app.refresh();
            if self.paint(changed, size, scale).is_ok() || !self.drop_canvas() {
                break;
            }
        }
    }

    /// After a failure of the graphics driver: the next painting creates the canvas again. If the
    /// driver does not work yet, the timer of the window tries again later.
    /// Returns `false` if there was no canvas.
    fn drop_canvas(&mut self) -> bool {
        if self.canvas.take().is_none() {
            return false;
        }
        self.bitmaps.clear();
        self.app.reload_covers();
        true
    }

    fn paint(&mut self, changed: Option<Rect>, size: (i32, i32), scale: f32) -> windows::core::Result<()> {
        let all = PixelRect { left: 0, top: 0, right: size.0, bottom: size.1 };
        let mut part = changed.map(|r| PixelRect {
            left: (r.left * scale).floor() as i32 - 1,
            top: (r.top * scale).floor() as i32 - 1,
            right: (r.right * scale).ceil() as i32 + 1,
            bottom: (r.bottom * scale).ceil() as i32 + 1,
        });
        let canvas = match &mut self.canvas {
            Some(canvas) => {
                if canvas.size() != size {
                    canvas.resize(size)?;
                    part = Some(all);
                }
                canvas
            }
            None => {
                let canvas = Canvas::new(self.hwnd as isize, size)?;
                self.bitmaps.insert(ImageKey::DefaultCover, canvas.load_bitmap(&cover::default_drawing())?);
                part = Some(all);
                self.canvas.insert(canvas)
            }
        };
        for (key, image) in self.app.take_new_covers() {
            self.bitmaps.insert(key, canvas.load_bitmap(&image)?);
        }
        let app = &self.app;
        self.bitmaps.retain(|&key, _| app.needs_image(key));

        let Some(part) = part else { return Ok(()) };
        let visible = Rect::new(part.left as f32, part.top as f32, part.right as f32, part.bottom as f32);
        let visible =
            Rect::new(visible.left / scale, visible.top / scale, visible.right / scale, visible.bottom / scale);
        let bitmaps = &self.bitmaps;
        canvas.paint(part, scale, |context| {
            if let Ok(painter) = Painter::new(context, scale) {
                painter.paint(&app.scene, visible, bitmaps);
            }
        })
    }

    /// Position in the interface, from an `lParam` that holds pixels of the window.
    fn position(&self, lparam: LPARAM) -> Point {
        let scale = self.geometry().1;
        // Signed 16-bit coordinates.
        (f32::from(lparam as i16) / scale, f32::from((lparam >> 16) as i16) / scale)
    }

    fn mouse_moved(&mut self, position: Point) {
        if !self.tracking {
            let mut event = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.hwnd,
                dwHoverTime: 0,
            };
            self.tracking = unsafe { TrackMouseEvent(&mut event) } != 0;
        }
        if self.app.mouse_moved(position) {
            self.refresh();
            self.set_cursor();
        }
        // The delay starts again at each move.
        if self.app.waiting_tooltip() {
            unsafe { SetTimer(self.hwnd, TOOLTIP_TIMER, TOOLTIP_DELAY_MS, None) };
        }
    }

    fn set_cursor(&self) {
        let cursor = if self.app.on_clickable() { IDC_HAND } else { IDC_ARROW };
        unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), cursor)) };
    }

    fn check_theme(&mut self) {
        self.theme_checked = Instant::now();
        self.app.set_theme(self.blur);
        self.refresh();
    }
}

/// Distance to scroll for one notch of the wheel.
fn wheel_notch(view_height: f32) -> f32 {
    let mut lines: u32 = 3;
    unsafe { SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, (&raw mut lines).cast(), 0) };
    // u32::MAX means a whole page.
    if lines > 100 { view_height * 0.8 } else { lines as f32 * WHEEL_LINE }
}

/// `None`: let Windows handle the message.
fn on_message(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
    let effects = HOST.with(|host| {
        // Busy: a message sent by Windows during a call made by the interface itself.
        let mut host = host.try_borrow_mut().ok()?;
        let host = host.as_mut()?;
        match msg {
            WM_MOUSEMOVE => host.mouse_moved(host.position(lparam)),
            WM_MOUSELEAVE => {
                host.tracking = false;
                host.app.mouse_left();
                host.refresh();
            }
            WM_LBUTTONDOWN => {
                unsafe { SetCapture(hwnd) };
                host.app.mouse_pressed(host.position(lparam));
                host.refresh();
            }
            WM_LBUTTONUP => {
                host.app.mouse_released(host.position(lparam));
                unsafe { ReleaseCapture() };
                host.refresh();
                host.set_cursor();
            }
            WM_CAPTURECHANGED => {
                host.app.mouse_cancelled();
                host.refresh();
            }
            WM_RBUTTONUP => {
                host.app.right_clicked(host.position(lparam));
                host.refresh();
            }
            WM_MOUSEWHEEL => {
                // In screen coordinates.
                let mut point = POINT { x: i32::from(lparam as i16), y: i32::from((lparam >> 16) as i16) };
                unsafe { ScreenToClient(hwnd, &mut point) };
                let ((_, height), scale) = host.geometry();
                let notches = f32::from((wparam >> 16) as i16) / WHEEL_DELTA as f32;
                let distance = -notches * wheel_notch(height as f32 / scale);
                host.app.wheel((point.x as f32 / scale, point.y as f32 / scale), distance);
                host.refresh();
            }
            WM_SETCURSOR if lparam as u32 & 0xFFFF == HTCLIENT => {
                host.set_cursor();
                return Some((1, Vec::new()));
            }
            WM_TIMER if wparam == TOOLTIP_TIMER => {
                unsafe { KillTimer(hwnd, TOOLTIP_TIMER) };
                host.app.show_tooltip();
                host.refresh();
            }
            window::WM_WAKE => {
                host.app.update();
                host.refresh();
            }
            WM_SIZE => host.refresh(),
            // Theme, accent color, text size…
            WM_SETTINGCHANGE | WM_DWMCOLORIZATIONCOLORCHANGED | WM_DPICHANGED => {
                host.check_theme();
                return None;
            }
            // The timer of the window, which runs all the time.
            WM_TIMER => {
                // Without this check, the widget would stay blank until something changes.
                if host.canvas.as_ref().is_some_and(Canvas::is_lost) {
                    host.drop_canvas();
                }
                if host.theme_checked.elapsed() >= THEME_INTERVAL || host.canvas.is_none() {
                    host.check_theme();
                }
            }
            _ => return None,
        }
        Some((0, host.app.take_effects()))
    });
    let (result, effects) = effects?;
    for effect in effects {
        run_effect(effect);
    }
    Some(result)
}

/// Called without holding the interface: Windows sends messages in the meantime.
fn run_effect(effect: Effect) {
    match effect {
        Effect::SetWidth(width) => window::set_width(width),
        Effect::SetAlwaysOnTop(on) => window::set_always_on_top(on),
        Effect::ChooseFolder => {
            let with_app = |f: &mut dyn FnMut(&mut App)| {
                HOST.with_borrow_mut(|host| {
                    if let Some(host) = host {
                        f(&mut host.app);
                        host.refresh();
                    }
                });
            };
            let mut dialog = rfd::FileDialog::new();
            with_app(&mut |app| {
                dialog = std::mem::take(&mut dialog).set_title(app.strings.music_folder).set_directory(&app.music_dir);
            });
            if let Some(dir) = dialog.pick_folder() {
                with_app(&mut |app| app.set_music_dir(dir.clone()));
            }
        }
    }
}
