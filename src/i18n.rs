//! Texts of the interface, in English and French.
//!
//! To add a language: a [`Language`] variant, a [`Strings`] constant, and the matching
//! [`LanguageChoice`]. The compiler points out every text that is missing.

use crate::desktop::system;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    English,
    French,
}

/// Value of the "language" setting. Unknown values count as `Auto`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "&'static str")]
pub enum LanguageChoice {
    /// Language of Windows, or English if it is not available.
    Auto,
    English,
    French,
}

impl From<String> for LanguageChoice {
    fn from(code: String) -> Self {
        match code.to_ascii_lowercase().as_str() {
            "en" => Self::English,
            "fr" => Self::French,
            _ => Self::Auto,
        }
    }
}

impl From<LanguageChoice> for &'static str {
    fn from(choice: LanguageChoice) -> Self {
        match choice {
            LanguageChoice::Auto => "auto",
            LanguageChoice::English => "en",
            LanguageChoice::French => "fr",
        }
    }
}

impl LanguageChoice {
    pub fn strings(self) -> &'static Strings {
        let language = match self {
            Self::Auto => language_from_windows(system::ui_language()),
            Self::English => Language::English,
            Self::French => Language::French,
        };
        match language {
            Language::English => &ENGLISH,
            Language::French => &FRENCH,
        }
    }
}

fn language_from_windows(primary_language: u16) -> Language {
    const LANG_FRENCH: u16 = 0x0C;
    if primary_language == LANG_FRENCH { Language::French } else { Language::English }
}

/// A button label, with a shorter version for a narrow widget.
pub struct Label {
    pub long: &'static str,
    pub short: &'static str,
}

pub struct Strings {
    language: Language,

    // Header
    pub my_music: &'static str,
    pub open_music_folder: &'static str,
    pub settings: &'static str,

    // Player
    pub play_music: &'static str,
    pub stop_music: &'static str,
    pub album_on_repeat: &'static str,
    pub shuffle: &'static str,
    pub previous_track: Label,
    pub next_track: Label,
    pub volume_down: Label,
    pub volume_up: Label,
    pub volume_muted: &'static str,
    pub no_sound_output: &'static str,
    pub file_not_found: &'static str,
    pub unreadable_file: &'static str,

    // Albums
    pub play: &'static str,
    pub show_tracks: &'static str,
    pub hide_tracks: &'static str,
    pub searching: &'static str,
    pub no_music: &'static str,
    pub drop_albums_here: &'static str,
    pub open_folder: &'static str,
    pub change_folder: &'static str,

    // Settings
    pub music_folder: &'static str,
    pub choose_folder: &'static str,
    pub widget_width: &'static str,
    pub language_label: &'static str,
    pub language_auto: &'static str,
    pub last_7_days: &'static str,
    pub nothing_played: &'static str,
    pub day: &'static str,
    pub plays: &'static str,
    pub tracks: &'static str,
    pub open_history: &'static str,
    pub always_on_top: &'static str,
    pub start_with_windows: &'static str,
    pub raise_zero_volume: &'static str,
    pub refresh_albums: &'static str,
    pub open_settings_folder: &'static str,
    pub quit: &'static str,
    pub version: &'static str,
}

impl Strings {
    pub fn volume(&self, percent: u32) -> String {
        let percent = self.percent(percent);
        match self.language {
            Language::English => format!("VOLUME: {percent}"),
            Language::French => format!("VOLUME : {percent}"),
        }
    }

    pub fn percent(&self, value: impl std::fmt::Display) -> String {
        match self.language {
            Language::English => format!("{value}%"),
            Language::French => format!("{value} %"),
        }
    }

    /// Date as shown on screen, from the YYYY-MM-DD of the statistics file.
    pub fn date(&self, iso: &str) -> String {
        match (self.language, iso.split('-').collect::<Vec<_>>().as_slice()) {
            (Language::French, [year, month, day]) => format!("{day}/{month}/{year}"),
            _ => iso.to_string(),
        }
    }
}

const ENGLISH: Strings = Strings {
    language: Language::English,

    my_music: "My music",
    open_music_folder: "Open the music folder",
    settings: "Settings",

    play_music: "Play music",
    stop_music: "Stop the music",
    album_on_repeat: "ALBUM ON REPEAT",
    shuffle: "SHUFFLE",
    previous_track: Label { long: "Previous track", short: "Previous" },
    next_track: Label { long: "Next track", short: "Next" },
    volume_down: Label { long: "Volume down", short: "Quieter" },
    volume_up: Label { long: "Volume up", short: "Louder" },
    volume_muted: "VOLUME: MUTED",
    no_sound_output: "No sound output",
    file_not_found: "File not found",
    unreadable_file: "Unreadable file",

    play: "Play",
    show_tracks: "Show the tracks",
    hide_tracks: "Hide the tracks",
    searching: "Looking for music…",
    no_music: "No music yet.",
    drop_albums_here: "Put your albums in this folder:",
    open_folder: "Open the folder",
    change_folder: "Change folder",

    music_folder: "Music folder",
    choose_folder: "Choose another folder…",
    widget_width: "Widget width",
    language_label: "Language",
    language_auto: "Automatic",
    last_7_days: "Listening over the last 7 days",
    nothing_played: "Nothing played yet.",
    day: "Day",
    plays: "Plays",
    tracks: "Tracks",
    open_history: "Open the full history",
    always_on_top: "Always on top",
    start_with_windows: "Start with Windows",
    raise_zero_volume: "Turn the sound up if it is at zero",
    refresh_albums: "Refresh the album list",
    open_settings_folder: "Open the settings folder",
    quit: "Quit the widget",
    version: "Version",
};

const FRENCH: Strings = Strings {
    language: Language::French,

    my_music: "Ma musique",
    open_music_folder: "Ouvrir le dossier de musique",
    settings: "Paramètres",

    play_music: "Écouter de la musique",
    stop_music: "Arrêter la musique",
    album_on_repeat: "ALBUM EN BOUCLE",
    shuffle: "LECTURE AU HASARD",
    previous_track: Label { long: "Morceau précédent", short: "Précédent" },
    next_track: Label { long: "Morceau suivant", short: "Suivant" },
    volume_down: Label { long: "Son moins fort", short: "Moins fort" },
    volume_up: Label { long: "Son plus fort", short: "Plus fort" },
    volume_muted: "VOLUME : MUET",
    no_sound_output: "Pas de sortie son",
    file_not_found: "Fichier introuvable",
    unreadable_file: "Fichier illisible",

    play: "Écouter",
    show_tracks: "Voir la liste des morceaux",
    hide_tracks: "Fermer la liste des morceaux",
    searching: "Recherche de la musique…",
    no_music: "Aucune musique pour l'instant.",
    drop_albums_here: "Déposez les albums dans le dossier :",
    open_folder: "Ouvrir le dossier",
    change_folder: "Changer de dossier",

    music_folder: "Dossier de musique",
    choose_folder: "Choisir un autre dossier…",
    widget_width: "Largeur du widget",
    language_label: "Langue",
    language_auto: "Automatique",
    last_7_days: "Écoute des 7 derniers jours",
    nothing_played: "Pas encore d'écoute.",
    day: "Jour",
    plays: "Lancements",
    tracks: "Morceaux",
    open_history: "Ouvrir l'historique complet",
    always_on_top: "Toujours au premier plan",
    start_with_windows: "Lancer au démarrage de Windows",
    raise_zero_volume: "Monter le son s'il est à zéro",
    refresh_albums: "Actualiser la liste des albums",
    open_settings_folder: "Ouvrir le dossier des réglages",
    quit: "Quitter le widget",
    version: "Version",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_language_selects_french_or_falls_back_to_english() {
        assert_eq!(language_from_windows(0x0C), Language::French);
        assert_eq!(language_from_windows(0x09), Language::English);
        assert_eq!(language_from_windows(0x07), Language::English, "German is not available");
    }

    #[test]
    fn explicit_choice_wins_over_windows() {
        assert_eq!(LanguageChoice::French.strings().settings, "Paramètres");
        assert_eq!(LanguageChoice::English.strings().settings, "Settings");
    }

    #[test]
    fn volume_and_dates_follow_the_language() {
        assert_eq!(FRENCH.volume(30), "VOLUME : 30 %");
        assert_eq!(ENGLISH.volume(30), "VOLUME: 30%");
        assert_eq!(FRENCH.date("2026-12-21"), "21/12/2026");
        assert_eq!(ENGLISH.date("2026-12-21"), "2026-12-21");
        assert_eq!(FRENCH.date("garbage"), "garbage");
    }
}
