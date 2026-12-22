//! Building blocks of the interface: texts, flat buttons, scroll bars.

use super::Action;
use super::icons::{self, Icon};
use super::scene::{Area, Color, ImageKey, Item, Point, Rect, Scene, Scroll, Shape, Zone};
use super::text::{Font, Fonts, Text, icon_font, regular};
use super::theme::{GAP, SCROLL_BAR_WIDTH, Theme};
use std::rc::Rc;

const ICON_LABEL_GAP: f32 = 10.0;
/// Shortest handle of a scroll bar.
const MIN_HANDLE: f32 = 48.0;

/// Adds shapes and zones to a scene.
pub struct Builder<'a> {
    pub scene: Scene,
    pub fonts: &'a Fonts,
    pub theme: Theme,
    /// What is under the mouse, and what the mouse button was pressed on.
    pub hovered: Option<Action>,
    pub pressed: Option<Action>,
    /// What is added is cut outside of this rectangle.
    pub clip: Rect,
}

impl Builder<'_> {
    pub fn add(&mut self, shape: Shape) {
        let item = Item { shape, clip: self.clip };
        if !item.bounds().is_empty() {
            self.scene.items.push(item);
        }
    }

    pub fn fill(&mut self, rect: Rect, color: Color) {
        self.add(Shape::Fill(rect, color));
    }

    pub fn text(&mut self, text: &Rc<Text>, at: Point, color: Color) {
        self.add(Shape::Text(text.clone(), at, color));
    }

    /// A single line, vertically centered.
    pub fn line_centered(&mut self, text: &Rc<Text>, left: f32, center_y: f32, color: Color) {
        self.text(text, (left, center_y - text.height / 2.0), color);
    }

    pub fn image(&mut self, key: ImageKey, rect: Rect) {
        self.add(Shape::Image(key, rect));
    }

    pub fn zone(&mut self, action: Action, rect: Rect) {
        self.zone_with_tooltip(action, rect, None);
    }

    pub fn zone_with_tooltip(&mut self, action: Action, rect: Rect, tooltip: Option<&'static str>) {
        let rect = rect.intersect(&self.clip);
        if !rect.is_empty() {
            self.scene.zones.push(Zone { action, rect, tooltip });
        }
    }

    /// Color of something that lights up under the mouse.
    pub fn reactive(&self, action: Action, color: Color) -> Color {
        if self.hovered != Some(action) {
            color
        } else if self.pressed == Some(action) {
            self.theme.highlight(color, 0.05)
        } else {
            self.theme.highlight(color, 0.15)
        }
    }

    pub fn icon(&mut self, icon: Icon, rect: Rect, color: Color) {
        let glyph = icon.glyph();
        if self.fonts.has_icon(glyph) {
            let font = icon_font((rect.height() * icon.scale()).round());
            let text = self.fonts.line(glyph.encode_utf8(&mut [0; 4]), font);
            let (x, y) = rect.center();
            self.text(&text, (x - text.width / 2.0, y - text.height / 2.0), color);
        } else {
            self.add(Shape::Icon(icon, rect, color));
        }
    }

    /// Adds what `content` adds, in the visible part `view` of a scroll area. `content` gets the
    /// top of the content, which depends on the scroll position, and returns its height.
    /// `bar_right` is the right edge of the scroll bar.
    pub fn scroll(
        &mut self,
        area: Area,
        view: Rect,
        height: f32,
        wanted_offset: f32,
        bar_right: f32,
        content: impl FnOnce(&mut Self, f32),
    ) {
        let max_offset = (height - view.height()).max(0.0);
        let offset = wanted_offset.clamp(0.0, max_offset);
        let clip = self.clip;
        self.clip = clip.intersect(&view);
        content(self, view.top - offset);
        let bar = (max_offset > 0.0).then(|| {
            let rail = Rect::new(bar_right - SCROLL_BAR_WIDTH, view.top, bar_right, view.bottom);
            let length = (rail.height() * view.height() / height).max(MIN_HANDLE).min(rail.height());
            let top = rail.top + (rail.height() - length) * offset / max_offset;
            let handle = Rect::from_size(rail.left, top, SCROLL_BAR_WIDTH, length);
            let action = Action::ScrollBar(area);
            self.fill(rail, self.theme.rail());
            self.fill(handle, self.theme.handle(self.hovered == Some(action) || self.pressed == Some(action)));
            self.zone(action, rail);
            (rail, handle)
        });
        self.scene.scrolls.push(Scroll { area, view: view.intersect(&clip), bar, offset, max_offset });
        self.clip = clip;
    }

    pub fn button(&mut self, action: Action, rect: Rect, icon: Icon, font: Font) -> FlatButton {
        self.zone(action, rect);
        FlatButton { action, rect, icon, label: String::new(), fill: Color::TRANSPARENT, font, icon_after: false }
    }
}

/// Flat button with square corners; gets lighter when hovered. By default, an icon only,
/// without a background.
#[must_use]
pub struct FlatButton {
    action: Action,
    rect: Rect,
    icon: Icon,
    label: String,
    fill: Color,
    font: Font,
    icon_after: bool,
}

impl FlatButton {
    pub fn label(self, label: &str) -> Self {
        Self { label: label.to_string(), ..self }
    }

    pub fn fill(self, fill: Color) -> Self {
        Self { fill, ..self }
    }

    /// Puts the icon after the label.
    pub fn icon_after(self, icon_after: bool) -> Self {
        Self { icon_after, ..self }
    }

    pub fn show(self, ui: &mut Builder) {
        ui.fill(self.rect, ui.reactive(self.action, self.fill));

        // White on solid buttons (accent, red), otherwise the color of the theme.
        let color = if self.fill.is_opaque() { Color::WHITE } else { ui.theme.text() };
        let icon_size = icon_size(self.font.size);
        let (x, y) = self.rect.center();
        if self.label.is_empty() {
            ui.icon(self.icon, Rect::centered((x, y), icon_size, icon_size), color);
            return;
        }
        let label = ui.fonts.line(&self.label, self.font);
        let left = x - (icon_size + ICON_LABEL_GAP + label.width) / 2.0;
        let (icon_x, label_x) = if self.icon_after {
            (left + label.width + ICON_LABEL_GAP, left)
        } else {
            (left, left + icon_size + ICON_LABEL_GAP)
        };
        ui.icon(self.icon, Rect::centered((icon_x + icon_size / 2.0, y), icon_size, icon_size), color);
        ui.text(&label, (label_x, cap_centered_top(&label, self.font.size, y)), color);
    }
}

fn icon_size(font_size: f32) -> f32 {
    (font_size * 0.8).round()
}

/// Whether a label fits in an ordinary button of this width, next to its icon.
pub fn label_fits(ui: &Builder, label: &str, width: f32) -> bool {
    let size = ui.theme.body();
    let label_width = ui.fonts.line(label, regular(size)).width;
    label_width + icon_size(size) * icons::LARGEST_SCALE + ICON_LABEL_GAP + 2.0 * GAP <= width
}

/// Top of a single-line text whose capitals are centered on `center_y`. Centering the box of
/// the text puts it too high, as Segoe UI keeps a lot of room above the letters.
pub fn cap_centered_top(text: &Text, font_size: f32, center_y: f32) -> f32 {
    /// Height of the capitals of Segoe UI, relative to the font size.
    const CAP_HEIGHT: f32 = 0.70;
    center_y + CAP_HEIGHT / 2.0 * font_size - text.baseline
}
