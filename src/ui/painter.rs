//! Paints a scene with Direct2D.

use super::icons;
use super::scene::{Color, ImageKey, Point, Rect, Scene, Shape};
use std::collections::HashMap;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_ELLIPSE,
    D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, ID2D1Bitmap1, ID2D1DeviceContext, ID2D1Factory, ID2D1SolidColorBrush,
};
use windows::core::Result;
use windows_numerics::Vector2;

pub type Bitmaps = HashMap<ImageKey, ID2D1Bitmap1>;

pub struct Painter<'a> {
    context: &'a ID2D1DeviceContext,
    brush: ID2D1SolidColorBrush,
    scale: f32,
}

impl<'a> Painter<'a> {
    /// `scale`: pixels per unit, already applied to the context. Edges are put on whole pixels.
    pub fn new(context: &'a ID2D1DeviceContext, scale: f32) -> Result<Self> {
        let brush = unsafe { context.CreateSolidColorBrush(&color_f(Color::BLACK), None)? };
        Ok(Self { context, brush, scale })
    }

    /// Paints what is visible in `part`.
    pub fn paint(&self, scene: &Scene, part: Rect, bitmaps: &Bitmaps) {
        for item in &scene.items {
            if item.bounds().intersect(&part).is_empty() {
                continue;
            }
            let cut = !item.clip.contains_rect(&item.shape.bounds());
            unsafe {
                if cut {
                    self.context.PushAxisAlignedClip(&self.snapped(&item.clip), D2D1_ANTIALIAS_MODE_ALIASED);
                }
                self.shape(&item.shape, bitmaps);
                if cut {
                    self.context.PopAxisAlignedClip();
                }
            }
        }
    }

    fn snap(&self, x: f32) -> f32 {
        (x * self.scale).round() / self.scale
    }

    fn snapped(&self, r: &Rect) -> D2D_RECT_F {
        D2D_RECT_F {
            left: self.snap(r.left),
            top: self.snap(r.top),
            right: self.snap(r.right),
            bottom: self.snap(r.bottom),
        }
    }

    unsafe fn shape(&self, shape: &Shape, bitmaps: &Bitmaps) {
        unsafe {
            match shape {
                Shape::Fill(rect, color) => {
                    if color.a > 0 {
                        self.context.FillRectangle(&self.snapped(rect), self.brush(*color));
                    }
                }
                Shape::Border(rect, width, color) => {
                    let mut r = self.snapped(rect);
                    let width = (width * self.scale).round().max(1.0) / self.scale;
                    // Direct2D centers the line on the edge.
                    r.left += width / 2.0;
                    r.top += width / 2.0;
                    r.right -= width / 2.0;
                    r.bottom -= width / 2.0;
                    self.context.DrawRectangle(&r, self.brush(*color), width, None);
                }
                Shape::Text(text, (x, y), color) => {
                    let top = self.snap(y + text.baseline) - text.baseline;
                    let origin = Vector2 { X: self.snap(*x), Y: top };
                    let options = D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
                    self.context.DrawTextLayout(origin, &text.layout, self.brush(*color), options);
                }
                Shape::Image(key, rect) => {
                    if let Some(bitmap) = bitmaps.get(key) {
                        let size = bitmap.GetSize();
                        let source = central_square(size.width, size.height);
                        self.context.DrawBitmap(
                            bitmap,
                            Some(&self.snapped(rect)),
                            1.0,
                            D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                            Some(&D2D_RECT_F {
                                left: source.left,
                                top: source.top,
                                right: source.right,
                                bottom: source.bottom,
                            }),
                            None,
                        );
                    }
                }
                Shape::Icon(icon, rect, color) => icons::draw(self, *icon, *rect, *color),
                Shape::Lines(points, width, color) => self.lines(points, *width, *color),
                Shape::Disc(rect, color) => self.disc(rect.center(), rect.width() / 2.0, *color),
                Shape::Circle(rect, width, color) => {
                    self.circle(rect.center(), (rect.width() - width) / 2.0, *width, *color);
                }
            }
        }
    }

    pub fn lines(&self, points: &[Point], width: f32, color: Color) {
        for segment in points.windows(2) {
            unsafe {
                self.context.DrawLine(vector(segment[0]), vector(segment[1]), self.brush(color), width, None);
            }
        }
    }

    pub fn disc(&self, center: Point, radius: f32, color: Color) {
        unsafe { self.context.FillEllipse(&ellipse(center, radius), self.brush(color)) };
    }

    pub fn circle(&self, center: Point, radius: f32, width: f32, color: Color) {
        unsafe { self.context.DrawEllipse(&ellipse(center, radius), self.brush(color), width, None) };
    }

    pub fn polygon(&self, points: &[Point], color: Color) {
        let fill = || unsafe {
            let factory: ID2D1Factory = self.context.GetFactory()?;
            let geometry = factory.CreatePathGeometry()?;
            let sink = geometry.Open()?;
            sink.BeginFigure(vector(points[0]), D2D1_FIGURE_BEGIN_FILLED);
            points[1..].iter().for_each(|&point| sink.AddLine(vector(point)));
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            sink.Close()?;
            self.context.FillGeometry(&geometry, self.brush(color), None);
            Result::Ok(())
        };
        let _ = fill();
    }

    fn brush(&self, color: Color) -> &ID2D1SolidColorBrush {
        unsafe { self.brush.SetColor(&color_f(color)) };
        &self.brush
    }
}

fn vector((x, y): Point) -> Vector2 {
    Vector2 { X: x, Y: y }
}

fn ellipse(center: Point, radius: f32) -> D2D1_ELLIPSE {
    D2D1_ELLIPSE { point: vector(center), radiusX: radius, radiusY: radius }
}

fn color_f(color: Color) -> D2D1_COLOR_F {
    let [r, g, b, a] = [color.r, color.g, color.b, color.a].map(|channel| f32::from(channel) / 255.0);
    D2D1_COLOR_F { r, g, b, a }
}

/// The largest centered square of an image.
fn central_square(width: f32, height: f32) -> Rect {
    let side = width.min(height);
    Rect::centered((width / 2.0, height / 2.0), side, side)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crops_to_the_central_square() {
        assert_eq!(central_square(200.0, 100.0), Rect::new(50.0, 0.0, 150.0, 100.0));
        assert_eq!(central_square(100.0, 200.0), Rect::new(0.0, 50.0, 100.0, 150.0));
        assert_eq!(central_square(100.0, 100.0), Rect::new(0.0, 0.0, 100.0, 100.0));
    }
}
