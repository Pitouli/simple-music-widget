//! Bottom of the widget: the big button and, during playback, the current track and controls.

use super::icons::Icon;
use super::scene::Rect;
use super::text::{regular, semibold};
use super::theme::{BUTTON_GAP, ERROR_RED, GAP, PAD, STOP_RED};
use super::widgets::{Builder, label_fits};
use super::{Action, App};
use crate::audio;
use crate::i18n::Label;
use crate::queue::{Mode, Queue};

const COVER: f32 = 64.0;

impl App {
    /// Lays out the player from the top of the window, and returns its height.
    pub(super) fn player(&self, ui: &mut Builder, width: f32) -> f32 {
        let (left, right) = (PAD, width - PAD);
        let mut y = PAD;
        let (action, icon, label, fill) = if let Some(queue) = self.audio.queue() {
            y = self.current_track(ui, queue, left, right, y) + GAP;
            y = self.track_and_volume_buttons(ui, left, right, y) + BUTTON_GAP;
            (Action::Stop, Icon::Stop, self.strings.stop_music, STOP_RED)
        } else {
            let fill = if self.has_music() { ui.theme.accent } else { ui.theme.neutral_button() };
            (Action::PlayAll, Icon::Play, self.strings.play_music, fill)
        };
        let big_button = Rect::new(left, y, right, y + ui.theme.big_button_height());
        ui.button(action, big_button, icon, semibold(ui.theme.large())).label(label).fill(fill).show(ui);
        y = big_button.bottom;

        if let Some(error) = self.audio.error() {
            let text = match error {
                audio::Error::NoSoundOutput => self.strings.no_sound_output,
                audio::Error::FileNotFound => self.strings.file_not_found,
                audio::Error::UnreadableFile => self.strings.unreadable_file,
            };
            let text = ui.fonts.wrapped(text, regular(ui.theme.caption()), right - left, 2);
            ui.text(&text, (left, y + BUTTON_GAP), ERROR_RED);
            y += BUTTON_GAP + text.height;
        }
        y + PAD
    }

    /// Small cover on the left; on the right: mode and volume, title, album and artist.
    fn current_track(&self, ui: &mut Builder, queue: &Queue, left: f32, right: f32, y: f32) -> f32 {
        const LINE_GAP: f32 = 4.0;
        let theme = ui.theme;
        let (album_index, track_index) = queue.current();
        let album = &self.library.albums[album_index];
        let track = &album.tracks[track_index];
        let subtitle = match track.artist.as_ref().or(album.artist.as_ref()) {
            Some(artist) => format!("{} · {artist}", album.name),
            None => album.name.clone(),
        };

        let text_left = left + COVER + GAP;
        let text_width = right - text_left;
        let title = ui.fonts.wrapped(&track.title, semibold(theme.body()), text_width, 2);
        let subtitle = ui.fonts.wrapped(&subtitle, regular(theme.body()), text_width, 1);
        let mode_height = theme.caption() * 1.4;
        let text_height = mode_height + LINE_GAP + title.height + subtitle.height;
        let height = text_height.max(COVER);
        self.cover(ui, album_index, Rect::from_size(left, y, COVER, COVER));

        let top = y + (height - text_height) / 2.0;
        let caption = semibold(theme.caption());
        let mode = match queue.mode() {
            Mode::Album => self.strings.album_on_repeat,
            Mode::Shuffle => self.strings.shuffle,
        };
        let mode = ui.fonts.line(mode, caption);
        ui.line_centered(&mode, text_left, top + mode_height / 2.0, theme.accent_text());
        if let Some((percent, muted)) = self.audio.volume() {
            let volume = if muted { self.strings.volume_muted.to_string() } else { self.strings.volume(percent) };
            let volume = ui.fonts.line(&volume, caption);
            ui.line_centered(&volume, right - volume.width, top + mode_height / 2.0, theme.dim_text());
        }
        let title_top = top + mode_height + LINE_GAP;
        ui.text(&title, (text_left, title_top), theme.text());
        ui.text(&subtitle, (text_left, title_top + title.height), theme.dim_text());
        y + height
    }

    fn track_and_volume_buttons(&self, ui: &mut Builder, left: f32, right: f32, y: f32) -> f32 {
        let strings = self.strings;
        let tracks = [
            (Action::Previous, Icon::Previous, &strings.previous_track, false),
            (Action::Next, Icon::Next, &strings.next_track, true),
        ];
        let volume = [
            (Action::VolumeDown, Icon::VolumeDown, &strings.volume_down, false),
            (Action::VolumeUp, Icon::VolumeUp, &strings.volume_up, false),
        ];
        let y = button_pair(ui, tracks, left, right, y);
        button_pair(ui, volume, left, right, y + BUTTON_GAP)
    }
}

/// Two buttons side by side: action, icon, label, and whether the icon comes after the label.
fn button_pair(ui: &mut Builder, buttons: [(Action, Icon, &Label, bool); 2], left: f32, right: f32, y: f32) -> f32 {
    let (width, height) = ((right - left - BUTTON_GAP) / 2.0, ui.theme.button_height());
    let mut x = left;
    for (action, icon, label, icon_after) in buttons {
        let text = if label_fits(ui, label.long, width) { label.long } else { label.short };
        let font = regular(ui.theme.body());
        let fill = ui.theme.neutral_button();
        let button = ui.button(action, Rect::from_size(x, y, width, height), icon, font);
        button.label(text).fill(fill).icon_after(icon_after).show(ui);
        x += width + BUTTON_GAP;
    }
    y + height
}
