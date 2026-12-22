//! Widget settings, in `simple-music-widget.json` (see [`crate::storage`] for the folder).
//!
//! The file is created with the default values on first launch, so that it can be edited
//! by hand if needed.

use crate::i18n::LanguageChoice;
use crate::storage;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const FILE_NAME: &str = "simple-music-widget.json";

/// The aliases are the names used by the first version, whose files must still be readable.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Music folder. `None` = "Music\Simple Music Widget".
    #[serde(alias = "dossier_musique")]
    pub music_dir: Option<PathBuf>,
    /// Language of the interface.
    pub language: LanguageChoice,
    /// Fallback: window always on top instead of glued to the desktop.
    #[serde(alias = "toujours_au_premier_plan")]
    pub always_on_top: bool,
    /// Start with the Windows session.
    #[serde(alias = "demarrage_automatique")]
    pub start_with_windows: bool,
    /// Width of the widget, in pixels at 100 % (follows display scaling).
    #[serde(alias = "largeur_px")]
    pub width_px: i32,
    /// When the music starts, raise the volume of Windows if it is at zero.
    pub raise_zero_volume: bool,
    /// Volume to reach in that case, in percent.
    pub start_volume: i32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            music_dir: None,
            language: LanguageChoice::Auto,
            always_on_top: false,
            start_with_windows: true,
            width_px: 512,
            raise_zero_volume: true,
            start_volume: 30,
        }
    }
}

pub fn path() -> PathBuf {
    storage::data_dir().join(FILE_NAME)
}

impl Config {
    pub fn load() -> Self {
        match std::fs::read_to_string(path()) {
            Ok(text) => Self::parse(&text),
            Err(_) => {
                let config = Self::default();
                config.save();
                config
            }
        }
    }

    fn parse(text: &str) -> Self {
        // Some editors, such as older versions of Notepad, add a byte order mark.
        serde_json::from_str(text.trim_start_matches('\u{FEFF}')).unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(text) = serde_json::to_string_pretty(self) {
            storage::save(&path(), &text);
        }
    }

    /// Volume that replaces zero when the music starts, as a fraction. `None`: leave it at zero.
    pub fn volume_from_zero(&self) -> Option<f32> {
        self.raise_zero_volume.then_some(self.start_volume.clamp(0, 100) as f32 / 100.0)
    }

    pub fn music_dir(&self) -> PathBuf {
        match &self.music_dir {
            Some(dir) if !dir.as_os_str().is_empty() => dir.clone(),
            _ => dirs::audio_dir()
                .unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join("Music"))
                .join("Simple Music Widget"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_french_keys_of_the_first_version() {
        let config = Config::parse(
            r#"{
              "dossier_musique": "D:\\Musique",
              "toujours_au_premier_plan": true,
              "demarrage_automatique": false,
              "largeur_px": 640
            }"#,
        );
        let expected = Config {
            music_dir: Some(PathBuf::from("D:\\Musique")),
            language: LanguageChoice::Auto,
            always_on_top: true,
            start_with_windows: false,
            width_px: 640,
            ..Config::default()
        };
        assert_eq!(config, expected);
    }

    #[test]
    fn survives_a_round_trip_and_writes_english_keys() {
        let config = Config { language: LanguageChoice::French, width_px: 700, ..Config::default() };
        let text = serde_json::to_string(&config).unwrap();
        assert!(text.contains(r#""language":"fr""#) && text.contains(r#""width_px":700"#), "{text}");
        assert!(!text.contains("largeur"));
        assert_eq!(Config::parse(&text), config);
    }

    #[test]
    fn missing_keys_byte_order_mark_and_unknown_language_are_accepted() {
        let config = Config::parse("\u{FEFF}{\"width_px\": 400, \"language\": \"de\"}");
        assert_eq!(config, Config { width_px: 400, ..Config::default() });
    }

    #[test]
    fn invalid_file_gives_the_defaults() {
        assert_eq!(Config::parse("{ oops"), Config::default());
    }

    #[test]
    fn volume_from_zero_can_be_turned_off_and_stays_in_range() {
        assert_eq!(Config::default().volume_from_zero(), Some(0.3));
        assert_eq!(Config { start_volume: 500, ..Config::default() }.volume_from_zero(), Some(1.0));
        assert_eq!(Config { raise_zero_volume: false, ..Config::default() }.volume_from_zero(), None);
    }

    #[test]
    fn empty_music_dir_means_default_folder() {
        let config = Config { music_dir: Some(PathBuf::new()), ..Config::default() };
        assert!(config.music_dir().ends_with("Simple Music Widget"));
    }
}
