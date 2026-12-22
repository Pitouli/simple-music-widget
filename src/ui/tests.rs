//! Tests of the whole interface, without a window: they read the texts of the scene and click on
//! them. The sound thread is left out: it would change the volume of the PC.

use super::scene::Shape;
use super::theme::PAD;
use super::*;
use crate::sound::{self, Command as SoundCommand};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

const SIZE: (f32, f32) = (512.0, 1200.0);

struct Screen {
    app: App,
    /// Ends of the channels of the missing sound thread.
    sound: (Receiver<SoundCommand>, Sender<sound::Event>),
}

impl Screen {
    /// The widget on a music folder with one album, "Waltzes", of two tracks.
    fn new(language: LanguageChoice) -> (Self, tempfile::TempDir) {
        Self::with_tracks(language, &["First waltz.mp3", "Second waltz.mp3"])
    }

    fn with_tracks(language: LanguageChoice, tracks: &[&str]) -> (Self, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("Waltzes")).unwrap();
        for track in tracks {
            std::fs::write(dir.path().join("Waltzes").join(track), "").unwrap();
        }
        (Self::on_folder(language, dir.path().to_path_buf()), dir)
    }

    fn on_folder(language: LanguageChoice, dir: PathBuf) -> Self {
        let (command_tx, commands) = channel();
        let (events, event_rx) = channel();
        let audio = Audio::with_channels(command_tx, event_rx);
        let config = Config { music_dir: Some(dir), language, ..Config::default() };
        let mut app = App::new(config, false, audio, Fonts::new().unwrap());
        app.set_size(SIZE);
        for _ in 0..200 {
            app.update();
            if app.scanned {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        app.refresh();
        Self { app, sound: (commands, events) }
    }

    fn texts(&self) -> Vec<(String, Rect)> {
        let text = |item: &scene::Item| match &item.shape {
            Shape::Text(text, (x, y), _) => {
                Some((text.source.clone(), Rect::from_size(*x, *y, text.width, text.height)))
            }
            _ => None,
        };
        self.app.scene.items.iter().filter_map(text).collect()
    }

    fn find(&self, text: &str) -> Rect {
        self.texts().iter().find(|(t, _)| t == text).unwrap_or_else(|| panic!("no {text:?} on screen")).1
    }

    fn shows(&self, text: &str) -> bool {
        self.texts().iter().any(|(t, _)| t == text)
    }

    fn move_to(&mut self, position: Point) -> Option<Rect> {
        if self.app.mouse_moved(position) { self.app.refresh() } else { None }
    }

    fn click(&mut self, position: Point) {
        self.move_to(position);
        self.app.mouse_pressed(position);
        self.app.refresh();
        self.app.mouse_released(position);
        self.app.refresh();
    }

    fn click_text(&mut self, text: &str) {
        self.click(self.find(text).center());
    }

    fn click_action(&mut self, action: Action) {
        self.click(self.zone(action).center());
    }

    fn zone(&self, action: Action) -> Rect {
        self.app.scene.zones.iter().find(|zone| zone.action == action).expect("zone on screen").rect
    }
}

#[test]
fn shows_the_albums_and_the_big_button_in_the_chosen_language() {
    let (english, _dir) = Screen::new(LanguageChoice::English);
    assert!(english.shows("Waltzes") && english.shows("My music"));
    assert!(english.shows("Play") && english.shows("Play music"));

    let (french, _dir) = Screen::new(LanguageChoice::French);
    assert!(french.shows("Waltzes") && french.shows("Ma musique"));
    assert!(french.shows("Écouter") && french.shows("Écouter de la musique"));
}

#[test]
fn language_changes_at_once_from_the_settings() {
    let (mut screen, _dir) = Screen::new(LanguageChoice::French);
    assert!(!screen.shows("Paramètres"));
    screen.click_action(Action::Settings);
    assert!(screen.shows("Paramètres") && screen.shows("Langue"));
    screen.click_text("English");
    assert!(screen.shows("Settings") && screen.shows("Language") && screen.shows("Play music"));
    assert!(!screen.shows("Paramètres"));
    assert_eq!(screen.app.config.language, LanguageChoice::English);
}

#[test]
fn settings_close_with_a_click_outside_that_does_nothing_else() {
    let (mut screen, _dir) = Screen::new(LanguageChoice::English);
    let play_music = screen.find("Play music").center();
    screen.app.right_clicked(screen.find("My music").center());
    screen.app.refresh();
    assert!(screen.shows("Settings"));
    screen.click(play_music);
    assert!(!screen.shows("Settings") && screen.shows("Play music"), "closed, and the music did not start");
}

#[test]
fn without_music_the_message_is_in_the_middle_with_buttons_to_fix_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut screen = Screen::on_folder(LanguageChoice::French, dir.path().to_path_buf());
    let (header, player) = (screen.zone(Action::Header), screen.zone(Action::PlayAll));
    let (top, bottom) = (screen.find("Aucune musique pour l'instant.").top, screen.find("Changer de dossier").bottom);
    let (above, below) = (top - header.bottom, player.top - PAD - bottom);
    assert!(above > 100.0 && (above - below).abs() < 15.0, "{above} above, {below} below");
    assert!(screen.shows("Ouvrir le dossier"));
    screen.click_text("Changer de dossier");
    assert_eq!(screen.app.take_effects(), [Effect::ChooseFolder]);

    // Everything stays under the header in a low window.
    screen.app.set_size((360.0, 300.0));
    screen.app.refresh();
    assert!(screen.find("Aucune musique pour l'instant.").top >= header.bottom);
}

#[test]
fn track_list_opens_and_closes() {
    let (mut screen, _dir) = Screen::new(LanguageChoice::English);
    assert!(!screen.shows("First waltz"));
    screen.click_action(Action::Tracks(0));
    assert!(screen.shows("First waltz") && screen.shows("Second waltz"));
    screen.click_action(Action::Tracks(0));
    assert!(!screen.shows("First waltz"));
}

#[test]
fn long_track_list_scrolls_with_the_wheel_and_with_the_bar() {
    let names: Vec<String> = (1..=30).map(|i| format!("Track {i:02}.mp3")).collect();
    let (mut screen, _dir) =
        Screen::with_tracks(LanguageChoice::English, &names.iter().map(String::as_str).collect::<Vec<_>>());
    screen.click_action(Action::Tracks(0));
    assert!(screen.shows("Track 01") && !screen.shows("Track 30"));
    let position = screen.find("Track 02").center();
    for (distance, first) in [(10_000.0, false), (-10_000.0, true)] {
        screen.app.wheel(position, distance);
        screen.app.refresh();
        assert_eq!((screen.shows("Track 01"), screen.shows("Track 30")), (first, !first));
    }
    let bar = screen.zone(Action::ScrollBar(Area::Tracks(0)));
    screen.app.mouse_pressed((bar.center().0, bar.bottom - 1.0));
    screen.app.refresh();
    assert!(screen.shows("Track 30"));
    // The mouse may leave the bar while dragging.
    screen.move_to((0.0, bar.top - 50.0));
    assert!(screen.shows("Track 01"));
}

/// The longest texts of both languages stay on screen.
#[test]
fn no_text_goes_off_the_sides_with_the_settings_open() {
    for language in [LanguageChoice::English, LanguageChoice::French] {
        let (mut screen, _dir) = Screen::new(language);
        screen.click_action(Action::Settings);
        for (text, rect) in screen.texts() {
            assert!(rect.left >= 0.0 && rect.right <= SIZE.0, "{text:?} at {rect:?}");
        }
    }
}

#[test]
fn settings_scroll_in_a_low_window() {
    let (mut screen, _dir) = Screen::new(LanguageChoice::English);
    screen.app.set_size((SIZE.0, 400.0));
    screen.app.refresh();
    screen.click_action(Action::Settings);
    assert!(!screen.shows("Quit the widget"));
    screen.app.wheel((400.0, 200.0), 10_000.0);
    screen.app.refresh();
    assert!(screen.shows("Quit the widget"));
}

#[test]
fn settings_show_the_version() {
    for language in [LanguageChoice::English, LanguageChoice::French] {
        let (mut screen, _dir) = Screen::new(language);
        screen.app.set_size((SIZE.0, 2000.0));
        screen.app.refresh();
        screen.click_action(Action::Settings);
        assert!(screen.shows(&format!("Version {}", env!("CARGO_PKG_VERSION"))));
    }
}

#[test]
fn width_changes_with_the_slider_only() {
    let (mut screen, _dir) = Screen::new(LanguageChoice::English);
    screen.click_action(Action::Settings);
    assert_eq!(screen.app.config.width_px, 512, "opening the settings changes nothing");
    let slider = screen.zone(Action::WidthSlider);
    screen.app.mouse_pressed(slider.center());
    assert!(screen.app.take_effects().is_empty(), "the window does not move while dragging");
    screen.app.mouse_released(slider.center());
    assert_eq!(screen.app.config.width_px, 580);
    assert_eq!(screen.app.take_effects(), [Effect::SetWidth(580)]);
}

#[test]
fn volume_that_replaces_zero_is_chosen_in_the_settings() {
    let (mut screen, _dir) = Screen::new(LanguageChoice::French);
    let launch_volume = |screen: &mut Screen| {
        // Next to the menu, to close it.
        screen.click((5.0, 5.0));
        screen.click_action(Action::PlayAll);
        screen.click_action(Action::Stop);
        let launch = |command| if let SoundCommand::Launch(volume) = command { Some(volume) } else { None };
        let volume = screen.sound.0.try_iter().find_map(launch).expect("the music starts");
        screen.click_action(Action::Settings);
        volume
    };
    screen.click_action(Action::Settings);
    assert!(screen.shows("30 %"));
    assert_eq!(launch_volume(&mut screen), Some(0.3));

    let slider = screen.zone(Action::VolumeSlider);
    screen.click((slider.right - 1.0, slider.center().1));
    assert!(screen.shows("100 %"));
    assert_eq!(launch_volume(&mut screen), Some(1.0));

    screen.click_text("Monter le son s'il est à zéro");
    assert!(!screen.shows("100 %"), "no slider when turned off");
    assert_eq!(launch_volume(&mut screen), None);
}

#[test]
fn the_player_opens_and_closes_at_once() {
    let (mut screen, _dir) = Screen::new(LanguageChoice::English);
    for (label, expected) in [("Play music", "Stop the music"), ("Stop the music", "Play music")] {
        screen.click_text(label);
        assert!(screen.shows(expected) && !screen.shows(label));
        assert_eq!(screen.app.refresh(), None, "everything is in place from the first image");
    }
}

#[test]
fn hovering_only_paints_the_button() {
    let (mut screen, _dir) = Screen::new(LanguageChoice::English);
    let button = screen.zone(Action::PlayAll);
    let (x, y) = button.center();
    let painted = screen.move_to((x, y)).expect("the button lights up");
    assert!(button.expand(1.0).contains_rect(&painted), "{painted:?} for {button:?}");
    assert_eq!(screen.move_to((x + 20.0, y + 5.0)), None, "moving inside a button paints nothing");
    screen.app.mouse_left();
    assert_eq!(screen.app.refresh(), Some(painted));
    assert_eq!(screen.move_to((x, screen.zone(Action::Header).bottom + 5.0)), None, "nothing there");
}

#[test]
fn releasing_the_button_elsewhere_does_nothing() {
    let (mut screen, _dir) = Screen::new(LanguageChoice::English);
    screen.app.mouse_pressed(screen.find("Play music").center());
    screen.app.refresh();
    screen.app.mouse_released(screen.find("Waltzes").center());
    screen.app.refresh();
    assert!(screen.shows("Play music"));
}

/// Writes images of the interface, to look at them: `SMW_SHOTS` is the output folder and
/// `SMW_MUSIC` a music folder.
#[test]
#[ignore = "writes images"]
fn screenshots() {
    let folder = |name: &str| PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("{name} is not set")));
    let (output, music) = (folder("SMW_SHOTS"), folder("SMW_MUSIC"));
    let mut screen = Screen::on_folder(LanguageChoice::French, music);
    std::thread::sleep(Duration::from_secs(2));
    screen.app.update();
    let mut bitmaps = Vec::new();
    let mut shot = |screen: &mut Screen, name: &str, size: (f32, f32), scale: f32| {
        screen.app.set_size(size);
        screen.app.refresh();
        bitmaps.extend(screen.app.take_new_covers());
        shots::save(&screen.app.scene, size, scale, &bitmaps, &output.join(name));
    };
    let size = (512.0, 900.0);
    shot(&mut screen, "albums.png", size, 1.0);
    screen.click_action(Action::Tracks(0));
    screen.click_action(Action::PlayTrack(0, 1));
    screen.move_to(screen.zone(Action::Next).center());
    shot(&mut screen, "playing.png", size, 1.0);
    shot(&mut screen, "playing-150.png", (400.0, 700.0), 1.5);
    screen.click_action(Action::Settings);
    shot(&mut screen, "settings.png", size, 1.0);
    let empty = tempfile::tempdir().unwrap();
    let mut screen = Screen::on_folder(LanguageChoice::French, empty.path().to_path_buf());
    shot(&mut screen, "empty.png", size, 1.0);
}

/// Draws a scene in an image file.
mod shots {
    use super::super::painter::{Bitmaps, Painter};
    use super::*;
    use crate::desktop::canvas::{d3d_device, load_bitmap};
    use windows::Win32::Graphics::Direct2D::Common::*;
    use windows::Win32::Graphics::Direct2D::*;
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
    use windows::Win32::Graphics::Dxgi::Common::*;
    use windows::Win32::Graphics::Dxgi::IDXGIDevice;
    use windows::core::Interface;
    use windows_numerics::Matrix3x2;

    pub fn save(scene: &Scene, size: (f32, f32), scale: f32, covers: &[(ImageKey, RgbaImage)], path: &std::path::Path) {
        let (width, height) = ((size.0 * scale) as u32, (size.1 * scale) as u32);
        unsafe {
            let d3d = d3d_device(D3D_DRIVER_TYPE_WARP).unwrap();
            let d2d = D2D1CreateDevice(&d3d.cast::<IDXGIDevice>().unwrap(), None).unwrap();
            let context = d2d.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE).unwrap();
            let bitmap = |options| {
                let format =
                    D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED };
                let properties = D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: format,
                    dpiX: 96.0,
                    dpiY: 96.0,
                    bitmapOptions: options,
                    ..Default::default()
                };
                context.CreateBitmap(D2D_SIZE_U { width, height }, None, 0, &properties).unwrap()
            };
            let target = bitmap(D2D1_BITMAP_OPTIONS_TARGET);
            let readable = bitmap(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW);
            let mut bitmaps = Bitmaps::new();
            bitmaps.insert(ImageKey::DefaultCover, load_bitmap(&context, &cover::default_drawing()).unwrap());
            for (key, image) in covers {
                bitmaps.insert(*key, load_bitmap(&context, image).unwrap());
            }
            context.SetTarget(&target);
            context.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            context.BeginDraw();
            context.SetTransform(&Matrix3x2::scale(scale, scale));
            let all = Rect::new(0.0, 0.0, size.0, size.1);
            Painter::new(&context, scale).unwrap().paint(scene, all, &bitmaps);
            context.EndDraw(None, None).unwrap();
            readable.CopyFromBitmap(None, &target, None).unwrap();
            let mapped = readable.Map(D2D1_MAP_OPTIONS_READ).unwrap();
            let image = image::RgbImage::from_fn(width, height, |x, y| {
                let pixel = mapped.bits.add((y * mapped.pitch + x * 4) as usize);
                image::Rgb([*pixel.add(2), *pixel.add(1), *pixel])
            });
            image.save(path).unwrap();
        }
    }
}
