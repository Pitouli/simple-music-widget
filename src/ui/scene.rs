//! What is on screen: a flat list of shapes, and the zones that react to the mouse. The scene is
//! built again after each event, which is cheap; only the shapes that changed are painted.

use super::Action;
use super::icons::Icon;
use super::text::Text;
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const TRANSPARENT: Self = Self::rgba(0, 0, 0, 0);
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    pub const WHITE: Self = Self::rgb(255, 255, 255);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self::rgba(r, g, b, 255)
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn gray(level: u8) -> Self {
        Self::rgb(level, level, level)
    }

    pub const fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    pub fn is_opaque(self) -> bool {
        self.a == 255
    }

    /// Mixes two opaque colors.
    pub fn lerp(self, other: Self, amount: f32) -> Self {
        let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * amount).round() as u8;
        Self::rgb(mix(self.r, other.r), mix(self.g, other.g), mix(self.b, other.b))
    }
}

/// Rectangle, in pixels at 100 % scaling, like all the sizes of the interface.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

pub type Point = (f32, f32);

impl Rect {
    pub const fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self { left, top, right, bottom }
    }

    pub fn from_size(left: f32, top: f32, width: f32, height: f32) -> Self {
        Self::new(left, top, left + width, top + height)
    }

    pub fn centered((x, y): Point, width: f32, height: f32) -> Self {
        Self::from_size(x - width / 2.0, y - height / 2.0, width, height)
    }

    pub fn width(&self) -> f32 {
        self.right - self.left
    }

    pub fn height(&self) -> f32 {
        self.bottom - self.top
    }

    pub fn center(&self) -> Point {
        ((self.left + self.right) / 2.0, (self.top + self.bottom) / 2.0)
    }

    pub fn is_empty(&self) -> bool {
        self.left >= self.right || self.top >= self.bottom
    }

    pub fn contains(&self, (x, y): Point) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }

    pub fn contains_rect(&self, other: &Self) -> bool {
        other.left >= self.left && other.right <= self.right && other.top >= self.top && other.bottom <= self.bottom
    }

    pub fn expand(&self, by: f32) -> Self {
        Self::new(self.left - by, self.top - by, self.right + by, self.bottom + by)
    }

    pub fn intersect(&self, other: &Self) -> Self {
        Self::new(
            self.left.max(other.left),
            self.top.max(other.top),
            self.right.min(other.right),
            self.bottom.min(other.bottom),
        )
    }

    pub fn union(&self, other: &Self) -> Self {
        Self::new(
            self.left.min(other.left),
            self.top.min(other.top),
            self.right.max(other.right),
            self.bottom.max(other.bottom),
        )
    }

    fn move_down(&mut self, by: f32) {
        self.top += by;
        self.bottom += by;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageKey {
    DefaultCover,
    /// Version of the library, index of the album.
    Cover(u64, usize),
}

#[derive(Debug, Clone)]
pub enum Shape {
    Fill(Rect, Color),
    /// Outline drawn inside the rectangle, and its width.
    Border(Rect, f32, Color),
    Text(Rc<Text>, Point, Color),
    /// Central square of an image.
    Image(ImageKey, Rect),
    /// Drawing that stands in for a glyph missing from the icon font.
    Icon(Icon, Rect, Color),
    /// Thick line through the points.
    Lines(Vec<Point>, f32, Color),
    Disc(Rect, Color),
    /// Circle drawn inside the rectangle, and its width.
    Circle(Rect, f32, Color),
}

impl Shape {
    /// Area that the shape may touch.
    pub fn bounds(&self) -> Rect {
        match self {
            Self::Fill(rect, _)
            | Self::Border(rect, ..)
            | Self::Image(_, rect)
            | Self::Icon(_, rect, _)
            | Self::Disc(rect, _)
            | Self::Circle(rect, ..) => *rect,
            // Slanted letters may go a little beyond the text.
            Self::Text(text, (x, y), _) => Rect::from_size(*x, *y, text.width, text.height).expand(3.0),
            Self::Lines(points, width, _) => points
                .iter()
                .map(|&(x, y)| Rect::new(x, y, x, y).expand(*width))
                .reduce(|a, b| a.union(&b))
                .unwrap_or_default(),
        }
    }

    fn move_down(&mut self, by: f32) {
        match self {
            Self::Fill(rect, _)
            | Self::Border(rect, ..)
            | Self::Image(_, rect)
            | Self::Icon(_, rect, _)
            | Self::Disc(rect, _)
            | Self::Circle(rect, ..) => rect.move_down(by),
            Self::Text(_, (_, y), _) => *y += by,
            Self::Lines(points, ..) => points.iter_mut().for_each(|(_, y)| *y += by),
        }
    }
}

impl PartialEq for Shape {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Fill(a, b), Self::Fill(c, d)) | (Self::Disc(a, b), Self::Disc(c, d)) => (a, b) == (c, d),
            (Self::Border(a, b, c), Self::Border(d, e, f)) | (Self::Circle(a, b, c), Self::Circle(d, e, f)) => {
                (a, b, c) == (d, e, f)
            }
            // Texts are cached: the same text is the same object.
            (Self::Text(a, b, c), Self::Text(d, e, f)) => Rc::ptr_eq(a, d) && (b, c) == (e, f),
            (Self::Image(a, b), Self::Image(c, d)) => (a, b) == (c, d),
            (Self::Icon(a, b, c), Self::Icon(d, e, f)) => (a, b, c) == (d, e, f),
            (Self::Lines(a, b, c), Self::Lines(d, e, f)) => (a, b, c) == (d, e, f),
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub shape: Shape,
    /// The shape is cut outside of this rectangle.
    pub clip: Rect,
}

impl Item {
    pub fn bounds(&self) -> Rect {
        self.shape.bounds().intersect(&self.clip)
    }
}

/// Something that reacts to the mouse.
#[derive(Debug, Clone, Copy)]
pub struct Zone {
    pub action: Action,
    pub rect: Rect,
    pub tooltip: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Area {
    Albums,
    /// Track list of an album.
    Tracks(usize),
    Menu,
}

/// An area that scrolls.
#[derive(Debug, Clone, Copy)]
pub struct Scroll {
    pub area: Area,
    pub view: Rect,
    /// Where the scroll bar slides, and its handle, if everything does not fit.
    pub bar: Option<(Rect, Rect)>,
    pub offset: f32,
    pub max_offset: f32,
}

#[derive(Default)]
pub struct Scene {
    pub items: Vec<Item>,
    /// From back to front.
    pub zones: Vec<Zone>,
    pub scrolls: Vec<Scroll>,
}

impl Scene {
    pub fn zone_at(&self, position: Point) -> Option<&Zone> {
        self.zones.iter().rev().find(|zone| zone.rect.contains(position))
    }

    /// Moves everything added since `(items, zones)`.
    pub fn move_down_from(&mut self, (items, zones): (usize, usize), by: f32) {
        for item in &mut self.items[items..] {
            item.shape.move_down(by);
            item.clip.move_down(by);
        }
        for zone in &mut self.zones[zones..] {
            zone.rect.move_down(by);
        }
    }

    /// The area that is not the same in both scenes, if any.
    pub fn difference(&self, other: &Self) -> Option<Rect> {
        let (mut a, mut b) = (self.items.as_slice(), other.items.as_slice());
        if a.len() != b.len() {
            // Shapes were added or removed: leave out what is the same before and after them.
            let start = a.iter().zip(b).take_while(|(a, b)| a == b).count();
            (a, b) = (&a[start..], &b[start..]);
            let end = a.iter().rev().zip(b.iter().rev()).take_while(|(a, b)| a == b).count();
            (a, b) = (&a[..a.len() - end], &b[..b.len() - end]);
        }
        let same_length = a.len() == b.len();
        let changed = |item: &(usize, &Item), others: &[Item]| !same_length || others[item.0] != *item.1;
        let old = a.iter().enumerate().filter(|item| changed(item, b));
        let new = b.iter().enumerate().filter(|item| changed(item, a));
        old.chain(new).map(|(_, item)| item.bounds()).filter(|r| !r.is_empty()).reduce(|a, b| a.union(&b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(fills: &[(f32, Color)]) -> Scene {
        let item = |&(top, color): &(f32, Color)| Item {
            shape: Shape::Fill(Rect::from_size(0.0, top, 10.0, 10.0), color),
            clip: Rect::new(0.0, 0.0, 100.0, 100.0),
        };
        Scene { items: fills.iter().map(item).collect(), ..Scene::default() }
    }

    #[test]
    fn only_what_changed_is_different() {
        let (black, white) = (Color::BLACK, Color::WHITE);
        let before = scene(&[(0.0, black), (20.0, black), (40.0, black)]);
        assert_eq!(before.difference(&scene(&[(0.0, black), (20.0, black), (40.0, black)])), None);
        let hovered = scene(&[(0.0, black), (20.0, white), (40.0, black)]);
        assert_eq!(before.difference(&hovered), Some(Rect::new(0.0, 20.0, 10.0, 30.0)));
        let added = scene(&[(0.0, black), (20.0, black), (30.0, white), (40.0, black)]);
        assert_eq!(before.difference(&added), Some(Rect::new(0.0, 30.0, 10.0, 40.0)));
        assert_eq!(added.difference(&before), Some(Rect::new(0.0, 30.0, 10.0, 40.0)));
    }

    #[test]
    fn what_is_cut_does_not_count() {
        let before = scene(&[(95.0, Color::BLACK), (200.0, Color::BLACK)]);
        let after = scene(&[(95.0, Color::WHITE), (200.0, Color::WHITE)]);
        assert_eq!(before.difference(&after), Some(Rect::new(0.0, 95.0, 10.0, 100.0)));
    }
}
