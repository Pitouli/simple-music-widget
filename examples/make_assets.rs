//! Generates the images built into the exe from the SVG files of the `assets` folder:
//! `icon.ico` and `default-cover.png`.
//! Usage: cargo run --example make_assets

use image::{ImageFormat, RgbaImage};
use resvg::{tiny_skia, usvg};
use std::io::Cursor;

const ICON_SIZES: [u32; 6] = [16, 24, 32, 48, 64, 256];
const COVER_SIZE: u32 = 256;

fn main() {
    let icon = parse("assets/icon.svg");
    std::fs::write("assets/icon.ico", ico(&ICON_SIZES.map(|size| (size, png(&icon, size))))).unwrap();
    std::fs::write("assets/default-cover.png", png(&parse("assets/default-cover.svg"), COVER_SIZE)).unwrap();
}

fn parse(path: &str) -> usvg::Tree {
    let svg = std::fs::read_to_string(path).unwrap();
    usvg::Tree::from_str(&svg, &usvg::Options::default(), &usvg::Resolvers::default()).unwrap()
}

fn png(tree: &usvg::Tree, size: u32) -> Vec<u8> {
    let mut pixmap = tiny_skia::Pixmap::new(size, size).unwrap();
    let scale = size as f32 / tree.size().width();
    resvg::render(tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    let rgba = pixmap.pixels().iter().flat_map(|pixel| {
        let color = pixel.demultiply();
        [color.red(), color.green(), color.blue(), color.alpha()]
    });
    let mut png = Cursor::new(Vec::new());
    RgbaImage::from_raw(size, size, rgba.collect()).unwrap().write_to(&mut png, ImageFormat::Png).unwrap();
    png.into_inner()
}

/// ICO file: header, directory, then the PNG files.
fn ico(images: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut ico = vec![0, 0, 1, 0];
    ico.extend((images.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * images.len();
    for (size, png) in images {
        let side = u8::try_from(*size).unwrap_or(0); // 0 means 256
        ico.extend([side, side, 0, 0]);
        ico.extend(1u16.to_le_bytes()); // color planes
        ico.extend(32u16.to_le_bytes()); // bits per pixel
        ico.extend((png.len() as u32).to_le_bytes());
        ico.extend((offset as u32).to_le_bytes());
        offset += png.len();
    }
    for (_, png) in images {
        ico.extend(png);
    }
    ico
}
