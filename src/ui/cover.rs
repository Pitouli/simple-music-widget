//! The default cover: a drawing on a colored background.

use super::scene::Color;
use image::RgbaImage;

/// Drawing of the default cover on a transparent background, made from
/// `assets/default-cover.svg` by `examples/make_assets.rs`.
const DEFAULT_COVER: &[u8] = include_bytes!("../../assets/default-cover.png");

pub fn default_drawing() -> RgbaImage {
    image::load_from_memory(DEFAULT_COVER).expect("built-in image").into_rgba8()
}

/// Background color of an album without a cover. Depends only on the name: adding music never
/// changes the color of an album.
pub fn album_color(name: &str) -> Color {
    let hue = fnv1a(&name.trim().to_lowercase()) % 360;
    let [r, g, b] = hsl_to_rgb(hue as f32, 0.50, 0.42);
    Color::rgb(r, g, b)
}

/// 32-bit FNV-1a hash.
fn fnv1a(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5, |hash, byte| (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193))
}

/// `hue` in degrees (0 to 360), `saturation` and `lightness` from 0 to 1.
fn hsl_to_rgb(hue: f32, saturation: f32, lightness: f32) -> [u8; 3] {
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let second = chroma * (1.0 - ((hue / 60.0) % 2.0 - 1.0).abs());
    let rgb = match (hue / 60.0) as u32 {
        0 => [chroma, second, 0.0],
        1 => [second, chroma, 0.0],
        2 => [0.0, chroma, second],
        3 => [0.0, second, chroma],
        4 => [second, 0.0, chroma],
        _ => [chroma, 0.0, second],
    };
    rgb.map(|channel| ((channel + lightness - chroma / 2.0) * 255.0).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_matches_the_reference_values() {
        assert_eq!(fnv1a(""), 0x811c_9dc5);
        assert_eq!(fnv1a("a"), 0xe40c_292c);
        assert_eq!(fnv1a("foobar"), 0xbf9c_f968);
    }

    #[test]
    fn color_ignores_case_and_surrounding_spaces() {
        assert_eq!(album_color("  Édith Piaf "), album_color("édith piaf"));
        assert_ne!(album_color("Édith Piaf"), album_color("Ragtime"));
    }

    #[test]
    fn converts_primary_colors() {
        assert_eq!(hsl_to_rgb(0.0, 1.0, 0.5), [255, 0, 0]);
        assert_eq!(hsl_to_rgb(120.0, 1.0, 0.5), [0, 255, 0]);
        assert_eq!(hsl_to_rgb(240.0, 1.0, 0.5), [0, 0, 255]);
        assert_eq!(hsl_to_rgb(200.0, 0.0, 0.5), [128, 128, 128]);
    }
}
