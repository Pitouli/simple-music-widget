//! Look of the widget: colors and sizes, following the Windows settings.

use super::scene::Color;
use crate::desktop::system;

/// Outer margin, the same on all sides. On the right, it holds the scroll bar.
pub const PAD: f32 = 20.0;
/// Space between two elements (cards, blocks) and inner margin of the cards.
pub const GAP: f32 = 12.0;
/// Space between two buttons side by side.
pub const BUTTON_GAP: f32 = 8.0;

pub const STOP_RED: Color = Color::rgb(0xC4, 0x2B, 0x1C);
pub const ERROR_RED: Color = Color::rgb(0xFF, 0x99, 0xA4);
const DEFAULT_ACCENT: Color = Color::rgb(0x00, 0x78, 0xD7);

pub const SCROLL_BAR_WIDTH: f32 = 8.0;

/// The Windows settings that change the look of the widget.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    /// Light or dark, like the taskbar.
    pub light: bool,
    /// The native blur is visible: translucent backgrounds. Otherwise everything is opaque,
    /// as plain transparency without blur would be unreadable.
    pub frosted: bool,
    /// Accent color of Windows, used for the buttons.
    pub accent: Color,
    /// "Make text bigger" factor. Display scaling is separate: it enlarges the whole widget.
    text_scale: f32,
}

impl Theme {
    /// `blur`: whether the window has the native blur.
    pub fn from_windows(blur: bool) -> Self {
        Self {
            light: system::light_theme(),
            frosted: blur && system::transparency_enabled(),
            accent: system::accent_color().map_or(DEFAULT_ACCENT, |[r, g, b]| Color::rgb(r, g, b)),
            text_scale: system::text_scale(),
        }
    }

    fn pick(&self, light: Color, dark: Color) -> Color {
        if self.light { light } else { dark }
    }

    // --- Backgrounds. On the blur, there are three levels, from the most transparent to the
    // most opaque: widget < cards < header and player.

    pub fn panel_background(&self) -> Color {
        if self.frosted {
            self.pick(translucent(230, 60), translucent(31, 60))
        } else {
            self.pick(Color::gray(0xE4), Color::gray(0x1F))
        }
    }

    /// A little lighter than the panel, like the tiles of the Start menu.
    pub fn card_background(&self) -> Color {
        if self.frosted {
            self.pick(translucent(245, 140), translucent(40, 140))
        } else {
            self.pick(Color::gray(0xF2), Color::gray(0x2B))
        }
    }

    pub fn header_background(&self) -> Color {
        if self.frosted { self.player_background() } else { Color::TRANSPARENT }
    }

    pub fn player_background(&self) -> Color {
        if self.frosted {
            self.pick(translucent(242, 190), translucent(20, 190))
        } else {
            self.pick(Color::gray(0xDA), Color::gray(0x17))
        }
    }

    pub fn track_list_background(&self) -> Color {
        self.pick(black(13), black(64))
    }

    // --- Foregrounds

    pub fn text(&self) -> Color {
        self.pick(Color::BLACK, Color::WHITE)
    }

    pub fn dim_text(&self) -> Color {
        self.pick(black(158), white(184))
    }

    /// Accent color made readable as text.
    pub fn accent_text(&self) -> Color {
        if self.light { self.accent.lerp(Color::BLACK, 0.2) } else { self.accent.lerp(Color::WHITE, 0.45) }
    }

    pub fn separator(&self) -> Color {
        self.pick(black(26), white(26))
    }

    /// Secondary buttons.
    pub fn neutral_button(&self) -> Color {
        self.pick(black(20), white(26))
    }

    /// Button color when hovered or pressed: opaque colors get lighter, translucent ones
    /// get denser.
    pub fn highlight(&self, color: Color, amount: f32) -> Color {
        if color.is_opaque() {
            return color.lerp(Color::WHITE, amount);
        }
        let alpha = |factor: f32| (f32::from(color.a) + 255.0 * amount * factor).min(255.0) as u8;
        self.pick(black(alpha(0.3)), white(alpha(0.6)))
    }

    // --- Text sizes: those of Windows 10 applications, in pixels at 100 % scaling.

    pub fn caption(&self) -> f32 {
        12.0 * self.text_scale
    }

    pub fn body(&self) -> f32 {
        14.0 * self.text_scale
    }

    /// Label of the big button.
    pub fn large(&self) -> f32 {
        18.0 * self.text_scale
    }

    pub fn subtitle(&self) -> f32 {
        20.0 * self.text_scale
    }

    // --- Heights that follow the text size.

    /// A length that follows the text size.
    pub fn scaled(&self, length: f32) -> f32 {
        (length * self.text_scale).round()
    }

    pub fn button_height(&self) -> f32 {
        self.scaled(36.0)
    }

    pub fn big_button_height(&self) -> f32 {
        self.scaled(48.0)
    }

    pub fn track_row_height(&self) -> f32 {
        self.scaled(32.0)
    }

    pub fn menu_width(&self) -> f32 {
        self.scaled(300.0)
    }

    /// Background of the settings and of the tooltips.
    pub fn menu_background(&self) -> Color {
        self.pick(Color::gray(0xF2), Color::gray(0x2B))
    }

    /// Where the handles of the scroll bars and of the slider slide.
    pub fn rail(&self) -> Color {
        self.pick(black(20), black(60))
    }

    /// Handle of the scroll bars.
    pub fn handle(&self, active: bool) -> Color {
        if active {
            self.pick(Color::gray(165), Color::gray(110))
        } else {
            self.pick(Color::gray(200), Color::gray(75))
        }
    }
}

fn translucent(gray: u8, alpha: u8) -> Color {
    Color::rgba(gray, gray, gray, alpha)
}

fn black(alpha: u8) -> Color {
    Color::BLACK.with_alpha(alpha)
}

fn white(alpha: u8) -> Color {
    Color::WHITE.with_alpha(alpha)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme(light: bool, frosted: bool) -> Theme {
        Theme { light, frosted, accent: DEFAULT_ACCENT, text_scale: 1.5 }
    }

    #[test]
    fn backgrounds_are_translucent_only_on_the_blur() {
        for light in [false, true] {
            let opaque = theme(light, false);
            assert!(opaque.panel_background().is_opaque());
            assert!(opaque.card_background().is_opaque());
            assert!(opaque.player_background().is_opaque());

            let frosted = theme(light, true);
            let levels =
                [frosted.panel_background(), frosted.card_background(), frosted.player_background()].map(|c| c.a);
            assert!(levels.is_sorted() && levels[2] < 255, "{levels:?}");
        }
    }

    #[test]
    fn highlight_keeps_opaque_colors_opaque_and_makes_others_denser() {
        for light in [false, true] {
            let theme = theme(light, false);
            assert!(theme.highlight(STOP_RED, 0.15).is_opaque());
            assert!(theme.highlight(theme.neutral_button(), 0.15).a > theme.neutral_button().a);
        }
    }

    #[test]
    fn sizes_follow_the_text_size_setting() {
        assert_eq!(theme(true, true).body(), 21.0);
        assert_eq!(theme(true, true).button_height(), 54.0);
    }
}
