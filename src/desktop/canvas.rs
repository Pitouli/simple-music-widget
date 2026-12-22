//! Drawing surface of a window: Direct2D on Direct3D 11, shown through DirectComposition.
//!
//! The surface keeps what was drawn: only the part that changes is painted again, and Windows
//! is only told about that part.

use windows::Win32::Foundation::{HMODULE, HWND, POINT, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_BITMAP_PROPERTIES1, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateDevice, ID2D1Bitmap1, ID2D1Device, ID2D1DeviceContext,
};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CREATE_DEVICE_SINGLETHREADED, D3D11_SDK_VERSION, D3D11CreateDevice,
    ID3D11Device,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice2, IDCompositionDesktopDevice, IDCompositionSurface, IDCompositionTarget,
    IDCompositionVisual2,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::core::{Interface, Result};
use windows_numerics::Matrix3x2;

pub struct Canvas {
    d3d: ID3D11Device,
    device: IDCompositionDesktopDevice,
    /// Keeps the visual on the window.
    _target: IDCompositionTarget,
    visual: IDCompositionVisual2,
    surface: IDCompositionSurface,
    size: (i32, i32),
    /// Only used to load bitmaps.
    loader: ID2D1DeviceContext,
}

impl Canvas {
    /// `size` in pixels.
    pub fn new(hwnd: isize, size: (i32, i32)) -> Result<Self> {
        // The second one draws with the processor: for a PC without a working graphics driver.
        let d3d = d3d_device(D3D_DRIVER_TYPE_HARDWARE).or_else(|_| d3d_device(D3D_DRIVER_TYPE_WARP))?;
        unsafe {
            let d2d: ID2D1Device = D2D1CreateDevice(&d3d.cast::<IDXGIDevice>()?, None)?;
            let device: IDCompositionDesktopDevice = DCompositionCreateDevice2(&d2d)?;
            let target = device.CreateTargetForHwnd(HWND(hwnd as _), true)?;
            let visual = device.CreateVisual()?;
            let surface = create_surface(&device, size)?;
            visual.SetContent(&surface)?;
            target.SetRoot(&visual)?;
            let loader = d2d.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            Ok(Self { d3d, device, _target: target, visual, surface, size, loader })
        }
    }

    pub fn size(&self) -> (i32, i32) {
        self.size
    }

    /// The driver was updated or crashed: what was drawn is gone, and the canvas must be created
    /// again.
    pub fn is_lost(&self) -> bool {
        unsafe { self.d3d.GetDeviceRemovedReason() }.is_err()
    }

    /// The new surface is empty: everything must be painted again.
    pub fn resize(&mut self, size: (i32, i32)) -> Result<()> {
        self.surface = create_surface(&self.device, size)?;
        self.size = size;
        unsafe { self.visual.SetContent(&self.surface) }
    }

    pub fn load_bitmap(&self, image: &image::RgbaImage) -> Result<ID2D1Bitmap1> {
        load_bitmap(&self.loader, image)
    }

    /// Paints a part of the window again, in pixels. `paint` draws at the given scale, and may
    /// draw anything: what lies outside of that part is cut. An error means that the canvas must
    /// be created again.
    pub fn paint(&self, part: RECT, scale: f32, paint: impl FnOnce(&ID2D1DeviceContext)) -> Result<()> {
        let part = RECT {
            left: part.left.max(0),
            top: part.top.max(0),
            right: part.right.min(self.size.0),
            bottom: part.bottom.min(self.size.1),
        };
        if part.left >= part.right || part.top >= part.bottom {
            return Ok(());
        }
        unsafe {
            let mut offset = POINT::default();
            let context: ID2D1DeviceContext = self.surface.BeginDraw(Some(&part), &mut offset)?;
            context.SetDpi(96.0, 96.0);
            let offset = Matrix3x2::translation((offset.x - part.left) as f32, (offset.y - part.top) as f32);
            context.SetTransform(&offset);
            // ClearType needs an opaque background.
            context.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let clip = D2D_RECT_F {
                left: part.left as f32,
                top: part.top as f32,
                right: part.right as f32,
                bottom: part.bottom as f32,
            };
            context.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_ALIASED);
            context.Clear(Some(&D2D1_COLOR_F::default()));
            context.SetTransform(&(Matrix3x2::scale(scale, scale) * offset));
            paint(&context);
            context.PopAxisAlignedClip();
            self.surface.EndDraw()?;
            self.device.Commit()
        }
    }
}

pub fn d3d_device(driver: D3D_DRIVER_TYPE) -> Result<ID3D11Device> {
    let mut device = None;
    unsafe {
        D3D11CreateDevice(
            None,
            driver,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_SINGLETHREADED,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            None,
        )?;
    }
    device.ok_or_else(windows::core::Error::empty)
}

fn create_surface(device: &IDCompositionDesktopDevice, (width, height): (i32, i32)) -> Result<IDCompositionSurface> {
    let (width, height) = (width.max(1) as u32, height.max(1) as u32);
    unsafe { device.CreateSurface(width, height, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_PREMULTIPLIED) }
}

/// Bitmap for the contexts of the same device.
pub fn load_bitmap(context: &ID2D1DeviceContext, image: &image::RgbaImage) -> Result<ID2D1Bitmap1> {
    let (width, height) = image.dimensions();
    let premultiplied = |channel: u8, alpha: u8| (u16::from(channel) * u16::from(alpha) / 255) as u8;
    let pixels: Vec<u8> = image
        .pixels()
        .flat_map(|pixel| {
            let [r, g, b, a] = pixel.0;
            [premultiplied(b, a), premultiplied(g, a), premultiplied(r, a), a]
        })
        .collect();
    let properties = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
        dpiX: 96.0,
        dpiY: 96.0,
        ..Default::default()
    };
    unsafe { context.CreateBitmap(D2D_SIZE_U { width, height }, Some(pixels.as_ptr().cast()), width * 4, &properties) }
}
