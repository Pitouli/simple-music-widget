//! Interface of the widget, in the style of Windows 10: translucent panel, Segoe UI font, square
//! corners, flat buttons in the accent color of Windows.
//!
//! This file holds the state and runs the actions; [`mouse`] finds out which ones, and each part of
//! the screen has its own module. [`host`] connects all this to the window. Nothing else needs a
//! window: see the tests.

mod albums;
mod cover;
mod header;
mod host;
mod icons;
mod mouse;
mod painter;
mod player;
mod scene;
mod settings;
#[cfg(test)]
mod tests;
mod text;
mod theme;
mod widgets;

use crate::audio::Audio;
use crate::config::{self, Config};
use crate::desktop::{instance, window};
use crate::i18n::{LanguageChoice, Strings};
use crate::library::Album;
use crate::scanner::{Message, Scanner};
use crate::stats;
use image::RgbaImage;
use scene::{Area, ImageKey, Point, Rect, Scene};
use settings::MenuPlace;
use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use text::Fonts;
use theme::Theme;
use widgets::Builder;

pub use host::run;

const VOLUME_STEP: f32 = 0.1;

/// What the mouse can be on, and what a click there does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    // Header
    /// The title: nothing, but a right click opens the settings.
    Header,
    OpenMusicFolder,
    Settings,
    // Albums
    Cover(usize),
    PlayAlbum(usize),
    /// Open or close the track list of an album.
    Tracks(usize),
    PlayTrack(usize, usize),
    ScrollBar(Area),
    // Player
    PlayAll,
    Stop,
    Previous,
    Next,
    VolumeDown,
    VolumeUp,
    // Settings
    /// The background of the menu: nothing.
    Menu,
    CloseMenu,
    ChooseFolder,
    WidthSlider,
    Language(LanguageChoice),
    OpenHistory,
    AlwaysOnTop,
    StartWithWindows,
    RaiseZeroVolume,
    VolumeSlider,
    Rescan,
    OpenMusicFolderFromMenu,
    OpenSettingsFolder,
    Quit,
}

impl Action {
    fn is_clickable(self) -> bool {
        !matches!(self, Self::Header | Self::Menu | Self::CloseMenu | Self::ScrollBar(_))
    }
}

/// What must wait until the interface is done with an event, because Windows sends other events
/// in the meantime.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Effect {
    ChooseFolder,
    SetWidth(i32),
    SetAlwaysOnTop(bool),
}

/// A version of the music library.
struct Library {
    version: u64,
    albums: Vec<Album>,
    /// Whether the cover of each album is loaded.
    covers: Vec<bool>,
}

impl Library {
    fn new(version: u64, albums: Vec<Album>) -> Self {
        let covers = vec![false; albums.len()];
        Self { version, albums, covers }
    }

    fn empty() -> Self {
        Self::new(0, Vec::new())
    }
}

pub struct App {
    config: Config,
    strings: &'static Strings,
    fonts: Fonts,
    theme: Theme,

    music_dir: PathBuf,
    scanner: Scanner,
    /// Tells apart the libraries of the successive music folders.
    first_version: u64,
    /// The music folder was read at least once.
    scanned: bool,
    library: Library,
    /// Library received during playback: applied when the music stops.
    pending_library: Option<Library>,
    /// Covers that the window did not take yet.
    new_covers: Vec<(ImageKey, RgbaImage)>,

    audio: Audio,

    /// Size of the window, in pixels at 100 % scaling.
    size: (f32, f32),
    /// What is on screen.
    scene: Scene,
    /// Album whose track list is open.
    open_album: Option<usize>,
    menu: Option<MenuPlace>,
    offsets: HashMap<Area, f32>,
    mouse: Option<Point>,
    hovered: Option<Action>,
    pressed: Option<Action>,
    /// Distance between the mouse and the top of the scroll bar handle being dragged.
    grab: f32,
    /// Where the tooltip of the hovered button is shown.
    tooltip: Option<Point>,
    effects: Vec<Effect>,
}

impl App {
    /// `blur`: whether the window has the native Windows blur.
    pub fn new(config: Config, blur: bool, mut audio: Audio, fonts: Fonts) -> Self {
        audio.set_volume_from_zero(config.volume_from_zero());
        let music_dir = config.music_dir();
        Self {
            strings: config.language.strings(),
            config,
            fonts,
            theme: Theme::from_windows(blur),
            scanner: Scanner::spawn(music_dir.clone(), window::wake),
            music_dir,
            first_version: 0,
            scanned: false,
            library: Library::empty(),
            pending_library: None,
            new_covers: Vec::new(),
            audio,
            size: (0.0, 0.0),
            scene: Scene::default(),
            open_album: None,
            menu: None,
            offsets: HashMap::new(),
            mouse: None,
            hovered: None,
            pressed: None,
            grab: 0.0,
            tooltip: None,
            effects: Vec::new(),
        }
    }

    // --- News from the other threads and from Windows

    /// Takes the news of the scanner and of the sound into account.
    pub fn update(&mut self) {
        self.audio.update(&self.library.albums);
        self.receive_library();
    }

    fn receive_library(&mut self) {
        while let Some(message) = self.scanner.try_recv() {
            match message {
                Message::Albums(version, albums) => {
                    self.scanned = true;
                    self.pending_library = Some(Library::new(self.first_version + version, albums));
                }
                Message::Cover(version, index, image) => {
                    let version = self.first_version + version;
                    let libraries = [Some(&mut self.library), self.pending_library.as_mut()];
                    if let Some(library) = libraries.into_iter().flatten().find(|library| library.version == version) {
                        library.covers[index] = true;
                        self.new_covers.push((ImageKey::Cover(version, index), image));
                    }
                }
            }
        }
        // The play queue refers to the current albums: do not replace them while it plays.
        if !self.audio.is_playing()
            && let Some(library) = self.pending_library.take()
        {
            self.open_album = None;
            self.offsets.retain(|area, _| !matches!(area, Area::Tracks(_)));
            self.library = library;
        }
    }

    /// Covers to load for the screen.
    pub fn take_new_covers(&mut self) -> Vec<(ImageKey, RgbaImage)> {
        std::mem::take(&mut self.new_covers)
    }

    /// Whether an image may still be shown.
    pub fn needs_image(&self, key: ImageKey) -> bool {
        match key {
            ImageKey::DefaultCover => true,
            ImageKey::Cover(version, _) => {
                version == self.library.version
                    || self.pending_library.as_ref().is_some_and(|library| library.version == version)
            }
        }
    }

    /// The screen lost its images: asks for the covers again.
    pub fn reload_covers(&mut self) {
        for library in [Some(&mut self.library), self.pending_library.as_mut()].into_iter().flatten() {
            library.covers.fill(false);
        }
        self.scanner.resend_covers();
    }

    pub fn set_theme(&mut self, blur: bool) {
        self.theme = Theme::from_windows(blur);
    }

    pub fn set_size(&mut self, size: (f32, f32)) {
        self.size = size;
    }

    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    // --- Actions

    fn has_music(&self) -> bool {
        self.library.albums.iter().any(|album| !album.tracks.is_empty())
    }

    fn open_menu(&mut self, place: MenuPlace) {
        self.offsets.remove(&Area::Menu);
        self.menu = Some(place);
    }

    fn act(&mut self, action: Action) {
        let albums = &self.library.albums;
        match action {
            Action::Header | Action::Menu | Action::ScrollBar(_) => {}
            Action::WidthSlider | Action::VolumeSlider => {}
            Action::OpenMusicFolder => self.open_music_folder(),
            Action::Settings => self.open_menu(MenuPlace::Button),

            Action::Cover(album) | Action::PlayAlbum(album) => self.audio.play_album(albums, album, 0),
            Action::PlayTrack(album, track) => self.audio.play_album(albums, album, track),
            Action::Tracks(album) => {
                self.open_album = (self.open_album != Some(album)).then_some(album);
            }

            Action::PlayAll => self.audio.play_shuffle(albums),
            Action::Stop => {
                self.audio.stop();
                // A library may have been waiting for this.
                self.receive_library();
            }
            Action::Previous => self.audio.previous(albums),
            Action::Next => self.audio.next(albums),
            Action::VolumeDown => self.audio.change_volume(-VOLUME_STEP),
            Action::VolumeUp => self.audio.change_volume(VOLUME_STEP),

            Action::CloseMenu => self.menu = None,
            Action::ChooseFolder => {
                self.menu = None;
                self.effects.push(Effect::ChooseFolder);
            }
            Action::Language(choice) => {
                self.config.language = choice;
                self.config.save();
                self.strings = choice.strings();
            }
            Action::OpenHistory => {
                self.menu = None;
                let _ = Command::new("notepad").arg(stats::path()).spawn();
            }
            Action::AlwaysOnTop => {
                self.config.always_on_top = !self.config.always_on_top;
                self.config.save();
                self.effects.push(Effect::SetAlwaysOnTop(self.config.always_on_top));
            }
            Action::StartWithWindows => {
                self.config.start_with_windows = !self.config.start_with_windows;
                self.config.save();
                instance::set_autostart(self.config.start_with_windows);
            }
            Action::RaiseZeroVolume => {
                self.config.raise_zero_volume = !self.config.raise_zero_volume;
                self.config.save();
                self.audio.set_volume_from_zero(self.config.volume_from_zero());
            }
            Action::Rescan => {
                self.menu = None;
                self.scanner.rescan();
            }
            Action::OpenMusicFolderFromMenu => {
                self.menu = None;
                self.open_music_folder();
            }
            Action::OpenSettingsFolder => {
                self.menu = None;
                // Opens the folder with the settings file selected.
                let select = format!("/select,\"{}\"", config::path().display());
                let _ = Command::new("explorer").raw_arg(select).spawn();
            }
            Action::Quit => {
                self.audio.stop();
                window::request_quit();
            }
        }
    }

    fn open_music_folder(&self) {
        let _ = std::fs::create_dir_all(&self.music_dir);
        let _ = Command::new("explorer").arg(&self.music_dir).spawn();
    }

    /// Changes the music folder: stops the music and reads the new folder at once.
    pub fn set_music_dir(&mut self, dir: PathBuf) {
        if dir == self.music_dir {
            self.scanner.rescan();
            return;
        }
        self.config.music_dir = Some(dir.clone());
        self.config.save();
        self.audio.stop();
        self.open_album = None;
        self.offsets.clear();
        // Far above any version of the previous folder.
        self.first_version += 1 << 32;
        self.library = Library::empty();
        self.pending_library = None;
        self.scanned = false;
        self.scanner = Scanner::spawn(dir.clone(), window::wake);
        self.music_dir = dir;
    }

    // --- Screen

    /// Builds the scene again. Returns the area to paint, if something changed.
    pub fn refresh(&mut self) -> Option<Rect> {
        let mut scene = self.build();
        std::mem::swap(&mut self.scene, &mut scene);
        // What is under the mouse may not be the same any more.
        let hovered = self.hovered_now();
        if hovered != self.hovered {
            self.hovered = hovered;
            self.tooltip = None;
            self.scene = self.build();
        }
        for scroll in &self.scene.scrolls {
            self.offsets.insert(scroll.area, scroll.offset);
        }
        self.fonts.forget_unused();
        scene.difference(&self.scene)
    }

    fn build(&self) -> Scene {
        let (width, height) = self.size;
        let window = Rect::new(0.0, 0.0, width, height);
        let mut ui = Builder {
            scene: Scene::default(),
            fonts: &self.fonts,
            theme: self.theme,
            hovered: self.hovered,
            pressed: self.pressed,
            clip: Rect::new(0.0, 0.0, width, f32::MAX),
        };
        let theme = self.theme;
        ui.fill(window, theme.panel_background());
        let list_top = self.header(&mut ui, width);

        // The height of the player is only known at the end: laid out at the top, then moved.
        let start = (ui.scene.items.len(), ui.scene.zones.len());
        ui.fill(Rect::new(0.0, 0.0, width, height), theme.player_background());
        // A single thin line, like the one under the header.
        ui.fill(Rect::new(0.0, 0.0, width, 1.0), theme.separator());
        let player_height = self.player(&mut ui, width);
        let list_bottom = (height - player_height).max(list_top);
        ui.scene.move_down_from(start, list_bottom);

        ui.clip = window;
        self.album_list(&mut ui, Rect::new(0.0, list_top, width, list_bottom));
        if let Some(place) = self.menu {
            self.settings_menu(&mut ui, place, self.size);
        }
        self.show_tooltip_box(&mut ui);
        ui.scene
    }

    fn show_tooltip_box(&self, ui: &mut Builder) {
        let (Some((x, y)), Some(text)) = (self.tooltip, self.tooltip_text()) else { return };
        const MARGIN: f32 = 8.0;
        let text = ui.fonts.line(text, text::regular(ui.theme.caption()));
        let (width, height) = (text.width + 2.0 * MARGIN, text.height + MARGIN);
        // Under the mouse pointer, or above it at the bottom of the window.
        let top = if y + 20.0 + height > self.size.1 { y - height - 4.0 } else { y + 20.0 };
        let rect = Rect::from_size(x.min(self.size.0 - width - 4.0).max(4.0), top, width, height);
        ui.fill(rect, ui.theme.menu_background());
        ui.add(scene::Shape::Border(rect, 1.0, ui.theme.dim_text()));
        ui.text(&text, (rect.left + MARGIN, rect.top + MARGIN / 2.0), ui.theme.text());
    }
}
