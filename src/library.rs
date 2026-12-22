//! Music library: walks the folder, reads the tags and groups the tracks into albums.

use crate::covers::{self, CoverSource};
use lofty::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const AUDIO_EXTENSIONS: &[&str] = &["mp3", "m4a", "aac", "flac", "ogg", "wav", "aiff", "aif"];

#[derive(Debug, Clone)]
pub struct Track {
    pub path: PathBuf,
    pub title: String,
    pub artist: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Album {
    pub name: String,
    pub artist: Option<String>,
    pub tracks: Vec<Track>,
    /// Loaded later, in the background.
    pub cover: CoverSource,
}

/// An audio file and its modification time.
pub type AudioFile = (PathBuf, Option<SystemTime>);

/// Every audio file of the folder and its subfolders. Comparing two lists tells whether the
/// music changed.
pub fn list_audio_files(dir: &Path) -> Vec<AudioFile> {
    let mut files = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(file_type) = entry.file_type() else { continue };
            if file_type.is_dir() {
                pending.push(path);
            } else if is_audio(&path) {
                let modified = entry.metadata().ok().and_then(|metadata| metadata.modified().ok());
                files.push((path, modified));
            }
        }
    }
    files.sort();
    files
}

fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| AUDIO_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str()))
}

/// What the tags of a file say.
struct TaggedFile {
    path: PathBuf,
    title: String,
    artist: Option<String>,
    album_artist: Option<String>,
    album: Option<String>,
    track_number: Option<u32>,
    has_picture: bool,
}

fn read_tags(path: &Path) -> TaggedFile {
    let mut file = TaggedFile {
        path: path.to_path_buf(),
        title: path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default(),
        artist: None,
        album_artist: None,
        album: None,
        track_number: None,
        has_picture: false,
    };
    let Ok(tagged) = lofty::read_from_path(path) else { return file };
    if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
        if let Some(title) = non_empty(tag.title().as_deref()) {
            file.title = title;
        }
        file.artist = non_empty(tag.artist().as_deref());
        file.album = non_empty(tag.album().as_deref());
        file.album_artist = non_empty(tag.get_string(ItemKey::AlbumArtist));
        file.track_number = tag.track();
    }
    file.has_picture = tagged.tags().iter().any(|tag| !tag.pictures().is_empty());
    file
}

fn non_empty(text: Option<&str>) -> Option<String> {
    text.map(str::trim).filter(|text| !text.is_empty()).map(str::to_string)
}

/// Reads the tags of the files and builds the albums, sorted by name.
pub fn build_albums(files: &[AudioFile]) -> Vec<Album> {
    group_into_albums(files.iter().map(|(path, _)| read_tags(path)))
}

/// One album per "album" tag, or per folder for files without that tag.
fn group_into_albums(files: impl Iterator<Item = TaggedFile>) -> Vec<Album> {
    #[derive(PartialEq, Eq, Hash)]
    enum Key {
        Tag(String),
        Folder(Option<PathBuf>),
    }
    let mut groups: HashMap<Key, Vec<TaggedFile>> = HashMap::new();
    for file in files {
        let key = match &file.album {
            Some(album) => Key::Tag(album.to_lowercase()),
            None => Key::Folder(file.path.parent().map(PathBuf::from)),
        };
        groups.entry(key).or_default().push(file);
    }
    let mut albums: Vec<Album> = groups.into_values().map(build_album).collect();
    // Albums of the same name (a tag and a folder) are told apart by their first file.
    albums.sort_by_cached_key(|album| (album.name.to_lowercase(), album.tracks[0].path.clone()));
    albums
}

/// `files` is never empty.
fn build_album(mut files: Vec<TaggedFile>) -> Album {
    files.sort_by_cached_key(|file| {
        let file_name = file.path.file_name().map(|name| name.to_string_lossy().to_lowercase());
        (file.track_number.unwrap_or(u32::MAX), file_name)
    });

    let first = &files[0];
    let folder_name = || first.path.parent()?.file_name().map(|name| name.to_string_lossy().into_owned());
    let name = first.album.clone().or_else(folder_name).unwrap_or_else(|| "Music".to_string());

    // Artist of the album: "album artist" tag, or the artist if it is the same everywhere.
    let artist = files.iter().find_map(|file| file.album_artist.clone()).or_else(|| {
        let same = files.iter().all(|file| file.artist == first.artist);
        first.artist.clone().filter(|_| same)
    });

    let cover = CoverSource {
        file: files.iter().find_map(|file| covers::find_file(file.path.parent()?)),
        embedded: files.iter().find(|file| file.has_picture).map(|file| file.path.clone()),
    };

    let tracks =
        files.into_iter().map(|file| Track { path: file.path, title: file.title, artist: file.artist }).collect();
    Album { name, artist, tracks, cover }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// An album with `tracks` tracks, for the tests of other modules.
    pub fn album(name: &str, tracks: usize) -> Album {
        let track =
            |i: usize| Track { path: PathBuf::from(format!("{name}/{i}.mp3")), title: i.to_string(), artist: None };
        Album {
            name: name.to_string(),
            artist: None,
            tracks: (0..tracks).map(track).collect(),
            cover: CoverSource::default(),
        }
    }

    fn file(path: &str, album: Option<&str>, artist: Option<&str>, track_number: Option<u32>) -> TaggedFile {
        TaggedFile {
            path: PathBuf::from(path),
            title: Path::new(path).file_stem().unwrap().to_string_lossy().into_owned(),
            artist: artist.map(str::to_string),
            album_artist: None,
            album: album.map(str::to_string),
            track_number,
            has_picture: false,
        }
    }

    fn titles(album: &Album) -> Vec<&str> {
        album.tracks.iter().map(|track| track.title.as_str()).collect()
    }

    #[test]
    fn groups_by_album_tag_whatever_the_case_or_the_folder() {
        let albums = group_into_albums(
            [file("x/a.mp3", Some("Waltzes"), None, None), file("y/b.mp3", Some("WALTZES"), None, None)].into_iter(),
        );
        assert_eq!(albums.len(), 1);
        assert_eq!(titles(&albums[0]), ["a", "b"]);
    }

    #[test]
    fn groups_by_folder_without_a_tag_and_sorts_albums_by_name() {
        let albums = group_into_albums(
            [file("z/tango/a.mp3", None, None, None), file("z/Blues/b.mp3", None, None, None)].into_iter(),
        );
        let names: Vec<_> = albums.iter().map(|album| album.name.as_str()).collect();
        assert_eq!(names, ["Blues", "tango"]);
    }

    #[test]
    fn orders_tracks_by_number_then_file_name() {
        let albums = group_into_albums(
            [
                file("d/c.mp3", None, None, None),
                file("d/B.mp3", None, None, None),
                file("d/z.mp3", None, None, Some(1)),
                file("d/y.mp3", None, None, Some(2)),
            ]
            .into_iter(),
        );
        assert_eq!(titles(&albums[0]), ["z", "y", "B", "c"]);
    }

    #[test]
    fn album_artist_is_the_tag_or_the_only_artist() {
        let artist_of = |files: Vec<TaggedFile>| build_album(files).artist;
        let same = || vec![file("d/a.mp3", None, Some("Fréhel"), None), file("d/b.mp3", None, Some("Fréhel"), None)];
        assert_eq!(artist_of(same()).as_deref(), Some("Fréhel"));

        let mut mixed = same();
        mixed[1].artist = Some("Damia".to_string());
        assert_eq!(artist_of(mixed), None);

        let mut tagged = same();
        tagged[1].album_artist = Some("Various".to_string());
        assert_eq!(artist_of(tagged).as_deref(), Some("Various"));
    }

    #[test]
    fn lists_audio_files_recursively_and_ignores_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("Album").join("CD 1");
        std::fs::create_dir_all(&sub).unwrap();
        for path in [dir.path().join("a.MP3"), dir.path().join("notes.txt"), sub.join("b.flac"), sub.join("cover.jpg")]
        {
            std::fs::write(path, "").unwrap();
        }
        let names: Vec<_> = list_audio_files(dir.path())
            .into_iter()
            .map(|(path, _)| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["b.flac", "a.MP3"]);
        assert!(list_audio_files(&dir.path().join("missing")).is_empty());
    }

    #[test]
    fn unreadable_tags_fall_back_to_file_and_folder_names() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("Old songs");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("01 - Song.mp3"), "not really music").unwrap();
        std::fs::write(folder.join("cover.png"), "").unwrap();
        let albums = build_albums(&list_audio_files(dir.path()));
        assert_eq!(albums[0].name, "Old songs");
        assert_eq!(titles(&albums[0]), ["01 - Song"]);
        assert_eq!(albums[0].cover.file, Some(folder.join("cover.png")));
    }
}
