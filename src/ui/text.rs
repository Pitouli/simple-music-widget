//! Text layout with DirectWrite, in the fonts of Windows: Segoe UI for the text and Segoe MDL2
//! Assets for the icons.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use windows::Win32::Graphics::DirectWrite::*;
use windows::core::{BOOL, Interface, PCWSTR, Result, w};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Face {
    Regular,
    Semibold,
    Icons,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Font {
    face: Face,
    pub size: f32,
}

pub fn regular(size: f32) -> Font {
    Font { face: Face::Regular, size }
}

pub fn semibold(size: f32) -> Font {
    Font { face: Face::Semibold, size }
}

pub fn icon_font(size: f32) -> Font {
    Font { face: Face::Icons, size }
}

const ICON_FAMILY: PCWSTR = w!("Segoe MDL2 Assets");

/// A text ready to be drawn.
#[derive(Debug)]
pub struct Text {
    pub layout: IDWriteTextLayout,
    pub width: f32,
    pub height: f32,
    /// Distance from the top to the baseline of the first line.
    pub baseline: f32,
    #[cfg(test)]
    pub source: String,
}

#[derive(PartialEq, Eq, Hash)]
struct Key {
    text: String,
    face: Face,
    size: u32,
    /// `None`: a single line, as wide as needed.
    width: Option<u32>,
    rows: u32,
    centered: bool,
}

struct Cached {
    text: Rc<Text>,
    used: bool,
}

pub struct Fonts {
    factory: IDWriteFactory,
    icon_font: Option<IDWriteFont>,
    cache: RefCell<HashMap<Key, Cached>>,
}

impl Fonts {
    pub fn new() -> Result<Self> {
        let factory: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
        let icon_font = find_icon_font(&factory).ok().flatten();
        Ok(Self { factory, icon_font, cache: RefCell::default() })
    }

    /// The version of the icon font depends on the version of Windows.
    pub fn has_icon(&self, glyph: char) -> bool {
        self.icon_font.as_ref().is_some_and(|font| unsafe { font.HasCharacter(glyph.into()) }.is_ok_and(BOOL::as_bool))
    }

    /// A text on a single line.
    pub fn line(&self, text: &str, font: Font) -> Rc<Text> {
        self.cached(text, font, None, 1, false)
    }

    /// A text cut after `rows` lines, with an ellipsis.
    pub fn wrapped(&self, text: &str, font: Font, width: f32, rows: u32) -> Rc<Text> {
        self.cached(text, font, Some(width.max(10.0)), rows, false)
    }

    /// Like [`Self::wrapped`], with each line in the middle of the width.
    pub fn centered(&self, text: &str, font: Font, width: f32, rows: u32) -> Rc<Text> {
        self.cached(text, font, Some(width.max(10.0)), rows, true)
    }

    fn cached(&self, text: &str, font: Font, width: Option<f32>, rows: u32, centered: bool) -> Rc<Text> {
        let key = Key {
            text: text.into(),
            face: font.face,
            size: font.size.to_bits(),
            width: width.map(f32::to_bits),
            rows,
            centered,
        };
        let mut cache = self.cache.borrow_mut();
        let cached = cache.entry(key).or_insert_with(|| {
            // Only fails when out of memory.
            let text = self.lay_out(text, font, width, rows, centered).expect("text layout");
            Cached { text: Rc::new(text), used: true }
        });
        cached.used = true;
        cached.text.clone()
    }

    /// Forgets the texts that were not used since the last call.
    pub fn forget_unused(&self) {
        self.cache.borrow_mut().retain(|_, cached| std::mem::take(&mut cached.used));
    }

    fn lay_out(&self, source: &str, font: Font, width: Option<f32>, rows: u32, centered: bool) -> Result<Text> {
        const UNLIMITED: f32 = 100_000.0;
        let (family, weight) = match font.face {
            Face::Regular => (w!("Segoe UI"), DWRITE_FONT_WEIGHT_NORMAL),
            Face::Semibold => (w!("Segoe UI"), DWRITE_FONT_WEIGHT_SEMI_BOLD),
            Face::Icons => (ICON_FAMILY, DWRITE_FONT_WEIGHT_NORMAL),
        };
        let utf16: Vec<u16> = source.encode_utf16().collect();
        unsafe {
            let (style, stretch) = (DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL);
            let format = self.factory.CreateTextFormat(family, None, weight, style, stretch, font.size, w!(""))?;
            let layout = self.factory.CreateTextLayout(&utf16, &format, width.unwrap_or(UNLIMITED), UNLIMITED)?;
            if rows == 1 {
                layout.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            }
            if centered {
                layout.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            }
            if width.is_some() {
                let sign = self.factory.CreateEllipsisTrimmingSign(&format)?;
                let trimming =
                    DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() };
                layout.SetTrimming(&trimming, &sign)?;
            }
            let mut metrics = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut metrics)?;
            let mut lines = vec![DWRITE_LINE_METRICS::default(); metrics.lineCount as usize];
            layout.GetLineMetrics(Some(&mut lines), &mut 0)?;
            let height = lines.iter().take(rows as usize).map(|line| line.height).sum();
            if lines.len() > rows as usize {
                // The last line that fits gets the ellipsis.
                layout.SetMaxHeight(height)?;
                layout.GetMetrics(&mut metrics)?;
            }
            Ok(Text {
                // Centered lines may be anywhere in the width.
                width: if centered { metrics.layoutWidth } else { metrics.width.min(width.unwrap_or(UNLIMITED)) },
                height,
                baseline: lines.first().map_or(0.0, |line| line.baseline),
                layout,
                #[cfg(test)]
                source: source.to_string(),
            })
        }
    }
}

fn find_icon_font(factory: &IDWriteFactory) -> Result<Option<IDWriteFont>> {
    unsafe {
        let mut fonts = None;
        factory.GetSystemFontCollection(&mut fonts, false)?;
        let Some(fonts) = fonts else { return Ok(None) };
        let (mut index, mut exists) = (0, BOOL::default());
        fonts.FindFamilyName(ICON_FAMILY, &mut index, &mut exists)?;
        if !exists.as_bool() {
            return Ok(None);
        }
        let font = fonts.GetFontFamily(index)?.GetFont(0)?;
        Ok(Some(font.cast()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_texts_are_cut_after_the_last_row() {
        let fonts = Fonts::new().unwrap();
        let one = fonts.wrapped("word", regular(14.0), 100.0, 2);
        let two = fonts.wrapped(&"word ".repeat(50), regular(14.0), 100.0, 2);
        assert!((two.height - 2.0 * one.height).abs() < 0.1, "{} {}", one.height, two.height);
        assert!(two.width <= 100.0);
        let single = fonts.wrapped(&"word ".repeat(50), regular(14.0), 100.0, 1);
        assert_eq!(single.height, one.height);
        assert!(single.width <= 100.0, "{}", single.width);
    }

    #[test]
    fn texts_are_kept_as_long_as_they_are_used() {
        let fonts = Fonts::new().unwrap();
        let first = fonts.line("text", regular(14.0));
        fonts.forget_unused();
        assert!(Rc::ptr_eq(&first, &fonts.line("text", regular(14.0))));
        assert!(!Rc::ptr_eq(&first, &fonts.line("text", semibold(14.0))));
        fonts.forget_unused();
        fonts.forget_unused();
        assert!(!Rc::ptr_eq(&first, &fonts.line("text", regular(14.0))));
    }
}
