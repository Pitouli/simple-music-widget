//! Album covers: where to find them, and how to load them at display size.

use image::DynamicImage;
use lofty::picture::PictureType;
use lofty::prelude::*;
use std::path::{Path, PathBuf};

/// Accepted file names, by order of preference ("pochette" is French for "cover").
const NAMES: &[&str] = &["cover", "folder", "front", "albumart", "album", "pochette"];
const EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp", "bmp", "gif"];
/// Largest side of the covers kept in memory, in pixels: sharp up to 200 % scaling.
const SIZE: u32 = 256;

/// Where to look for the cover of an album: first an image of the folder (cover.jpg,
/// folder.jpg…), then the image embedded in a track.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CoverSource {
    pub file: Option<PathBuf>,
    pub embedded: Option<PathBuf>,
}

impl CoverSource {
    /// Loads the cover, reduced to display size. `None`: use the default cover.
    pub fn load(&self) -> Option<image::RgbaImage> {
        let from_file = || decode(&std::fs::read(self.file.as_ref()?).ok()?);
        let from_track = || decode(&embedded_picture(self.embedded.as_ref()?)?);
        from_file().or_else(from_track)
    }
}

/// The best cover image of a folder, if any.
pub fn find_file(dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let stem = path.file_stem()?.to_str()?.to_lowercase();
            let extension = path.extension()?.to_str()?.to_lowercase();
            let rank = NAMES.iter().position(|name| *name == stem)?;
            EXTENSIONS.contains(&extension.as_str()).then_some((rank, path))
        })
        .min()
        .map(|(_, path)| path)
}

fn embedded_picture(path: &Path) -> Option<Vec<u8>> {
    let file = lofty::read_from_path(path).ok()?;
    let pictures = || file.tags().iter().flat_map(|tag| tag.pictures());
    let picture = pictures().find(|p| p.pic_type() == PictureType::CoverFront).or_else(|| pictures().next())?;
    Some(picture.data().to_vec())
}

fn decode(bytes: &[u8]) -> Option<image::RgbaImage> {
    Some(shrink(image::load_from_memory(bytes).ok()?).into_rgba8())
}

fn shrink(image: DynamicImage) -> DynamicImage {
    if image.width().max(image.height()) <= SIZE { image } else { image.thumbnail(SIZE, SIZE) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::RgbImage;

    #[test]
    fn folder_image_is_chosen_by_name_then_extension() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["photo.jpg", "cover.txt", "Folder.PNG", "front.jpg"] {
            std::fs::write(dir.path().join(name), "").unwrap();
        }
        assert_eq!(find_file(dir.path()), Some(dir.path().join("Folder.PNG")));
        std::fs::write(dir.path().join("cover.webp"), "").unwrap();
        assert_eq!(find_file(dir.path()), Some(dir.path().join("cover.webp")));
    }

    #[test]
    fn folder_without_cover() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(find_file(dir.path()), None);
        assert_eq!(find_file(&dir.path().join("missing")), None);
    }

    #[test]
    fn unreadable_cover_gives_none() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("cover.jpg");
        std::fs::write(&file, "not an image").unwrap();
        assert!(CoverSource { file: Some(file), embedded: None }.load().is_none());
        assert!(CoverSource::default().load().is_none());
    }

    #[test]
    fn large_covers_are_reduced_and_keep_their_proportions() {
        let reduced = shrink(RgbImage::new(1000, 500).into());
        assert_eq!((reduced.width(), reduced.height()), (256, 128));
        let small = shrink(RgbImage::new(100, 80).into());
        assert_eq!((small.width(), small.height()), (100, 80));
    }
}
