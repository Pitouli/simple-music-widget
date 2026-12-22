//! Icons: glyphs of Segoe MDL2 Assets, the icon font of Windows, or equivalent drawings.

use super::painter::Painter;
use super::scene::{Color, Point, Rect};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Icon {
    Settings,
    VolumeDown,
    VolumeUp,
    Play,
    Stop,
    Previous,
    Next,
    List,
    Folder,
}

/// Largest value of [`Icon::scale`].
pub const LARGEST_SCALE: f32 = 1.45;

impl Icon {
    pub fn glyph(self) -> char {
        match self {
            Self::Play => '\u{F5B0}',
            Self::Stop => '\u{E73B}',
            Self::Previous => '\u{F8AC}',
            Self::Next => '\u{F8AD}',
            Self::List => '\u{E8FD}',
            Self::Folder => '\u{ED25}',
            Self::Settings => '\u{E713}',
            Self::VolumeDown => '\u{E993}',
            Self::VolumeUp => '\u{E995}',
        }
    }

    /// The speakers only exist as thin outlines: a little larger, they have the same visual
    /// weight as the solid icons.
    pub fn scale(self) -> f32 {
        if matches!(self, Self::VolumeDown | Self::VolumeUp) { LARGEST_SCALE } else { 1.0 }
    }
}

/// Draws the icon on a 24 × 24 grid.
pub fn draw(painter: &Painter, icon: Icon, rect: Rect, color: Color) {
    let unit = rect.width() / 24.0;
    let at = |&(x, y): &Point| (rect.left + x * unit, rect.top + y * unit);
    let polygon = |points: &[Point]| painter.polygon(&points.iter().map(at).collect::<Vec<_>>(), color);
    let lines =
        |points: &[Point], width: f32| painter.lines(&points.iter().map(at).collect::<Vec<_>>(), width * unit, color);
    match icon {
        Icon::Play => polygon(&[(7.0, 4.0), (20.0, 12.0), (7.0, 20.0)]),
        Icon::Stop => polygon(&[(5.0, 5.0), (19.0, 5.0), (19.0, 19.0), (5.0, 19.0)]),
        Icon::Previous => {
            lines(&[(6.0, 5.0), (6.0, 19.0)], 2.5);
            polygon(&[(19.0, 5.0), (19.0, 19.0), (9.0, 12.0)]);
        }
        Icon::Next => {
            lines(&[(18.0, 5.0), (18.0, 19.0)], 2.5);
            polygon(&[(5.0, 5.0), (15.0, 12.0), (5.0, 19.0)]);
        }
        Icon::VolumeDown | Icon::VolumeUp => {
            // A speaker, then "−" or "+".
            polygon(&[(2.0, 9.0), (6.0, 9.0), (11.0, 4.0), (11.0, 20.0), (6.0, 15.0), (2.0, 15.0)]);
            lines(&[(14.0, 12.0), (22.0, 12.0)], 2.0);
            if icon == Icon::VolumeUp {
                lines(&[(18.0, 8.0), (18.0, 16.0)], 2.0);
            }
        }
        Icon::Settings => {
            // A gear with eight teeth.
            painter.circle(rect.center(), 6.0 * unit, 2.0 * unit, color);
            for tooth in 0..8 {
                let (sin, cos) = (tooth as f32 * std::f32::consts::TAU / 8.0).sin_cos();
                lines(&[(12.0 + 7.0 * cos, 12.0 + 7.0 * sin), (12.0 + 10.5 * cos, 12.0 + 10.5 * sin)], 3.0);
            }
        }
        Icon::Folder => {
            lines(&[(2.0, 6.0), (9.0, 6.0), (11.0, 8.0), (22.0, 8.0), (22.0, 19.0), (2.0, 19.0), (2.0, 6.0)], 2.0)
        }
        Icon::List => {
            // Three lines and a note.
            lines(&[(2.0, 7.0), (14.0, 7.0)], 2.0);
            lines(&[(2.0, 12.5), (14.0, 12.5)], 2.0);
            lines(&[(2.0, 18.0), (9.0, 18.0)], 2.0);
            lines(&[(20.0, 19.0), (20.0, 5.0), (23.5, 6.5)], 2.0);
            painter.disc(at(&(17.5, 19.0)), 2.8 * unit, color);
        }
    }
}
