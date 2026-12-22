//! List of albums: one card per album, whose track list opens under the card.

use super::cover::album_color;
use super::icons::Icon;
use super::scene::{Area, Color, ImageKey, Rect, Shape};
use super::text::{Text, regular, semibold};
use super::theme::{BUTTON_GAP, GAP, PAD, SCROLL_BAR_WIDTH};
use super::widgets::Builder;
use super::{Action, App};
use std::rc::Rc;

const COVER: f32 = 128.0;
const MIN_CARD_WIDTH: f32 = 200.0;
/// Longer track lists scroll.
const VISIBLE_TRACKS: usize = 8;
/// Width of the buttons shown when there is no music.
const EMPTY_BUTTON_WIDTH: f32 = 240.0;

impl App {
    pub(super) fn album_list(&self, ui: &mut Builder, view: Rect) {
        if self.library.albums.is_empty() {
            self.empty_library(ui, view);
            return;
        }
        // The margins are part of the content: when scrolling, the cards slide under the header
        // and the player.
        let heights: Vec<f32> = (0..self.library.albums.len()).map(|index| self.card_height(ui, index, view)).collect();
        let gaps = GAP * (heights.len() - 1) as f32;
        let height = heights.iter().sum::<f32>() + gaps + 2.0 * PAD;
        ui.scroll(Area::Albums, view, height, self.scroll_offset(Area::Albums), view.right, |ui, top| {
            let mut y = top + PAD;
            for (index, height) in heights.into_iter().enumerate() {
                let card = Rect::new(view.left + PAD, y, card_right(view), y + height);
                if !card.intersect(&view).is_empty() {
                    self.album_card(ui, index, card);
                }
                y += height + GAP;
            }
        });
    }

    /// A message in the middle of the list, with buttons to fix the problem.
    fn empty_library(&self, ui: &mut Builder, view: Rect) {
        let theme = ui.theme;
        let (left, right) = (view.left + PAD, view.right - PAD);
        let (body, dim) = (regular(theme.body()), theme.dim_text());
        let folder = self.music_dir.display().to_string();
        // Text, font, color, lines at most, space below.
        let texts = if self.scanned {
            vec![
                (self.strings.no_music, semibold(theme.subtitle()), theme.text(), 2, GAP),
                (self.strings.drop_albums_here, body, dim, 2, 0.0),
                (folder.as_str(), body, dim, 4, PAD),
            ]
        } else {
            vec![(self.strings.searching, body, dim, 2, 0.0)]
        };

        // Laid out from the top, then moved to the middle.
        let start = (ui.scene.items.len(), ui.scene.zones.len());
        let clip = std::mem::replace(&mut ui.clip, Rect::new(view.left, 0.0, view.right, f32::MAX));
        let mut y = 0.0;
        for (text, font, color, rows, gap) in texts {
            let text = ui.fonts.centered(text, font, right - left, rows);
            ui.text(&text, (left, y), color);
            y += text.height + gap;
        }
        if self.scanned {
            let buttons = [
                (Action::OpenMusicFolder, Icon::Folder, self.strings.open_folder, theme.accent),
                (Action::ChooseFolder, Icon::Settings, self.strings.change_folder, theme.neutral_button()),
            ];
            let width = (right - left).min(theme.scaled(EMPTY_BUTTON_WIDTH));
            for (index, (action, icon, label, fill)) in buttons.into_iter().enumerate() {
                y += if index == 0 { 0.0 } else { BUTTON_GAP };
                let rect = Rect::from_size((left + right - width) / 2.0, y, width, theme.button_height());
                ui.button(action, rect, icon, body).label(label).fill(fill).show(ui);
                y = rect.bottom;
            }
        }
        ui.scene.move_down_from(start, view.top + ((view.height() - y) / 2.0).max(0.0).round());
        ui.clip = clip;
    }

    /// Title and artist.
    fn card_texts(&self, ui: &Builder, index: usize, width: f32) -> [Option<Rc<Text>>; 2] {
        let album = &self.library.albums[index];
        let size = ui.theme.body();
        [
            Some(ui.fonts.wrapped(&album.name, semibold(size), width, 2)),
            album.artist.as_ref().map(|artist| ui.fonts.wrapped(artist, regular(size), width, 1)),
        ]
    }

    /// Height of the cover and of what is next to it.
    fn content_height(&self, ui: &Builder, index: usize, card_width: f32) -> f32 {
        let texts = self.card_texts(ui, index, text_width(card_width));
        let text_height: f32 = texts.iter().flatten().map(|text| text.height).sum();
        COVER.max(text_height + GAP + ui.theme.button_height())
    }

    fn list_height(&self, ui: &Builder, index: usize) -> f32 {
        self.library.albums[index].tracks.len().min(VISIBLE_TRACKS) as f32 * ui.theme.track_row_height()
    }

    fn card_height(&self, ui: &Builder, index: usize, view: Rect) -> f32 {
        let content = self.content_height(ui, index, card_right(view) - view.left - PAD);
        let tracks = if self.open_album == Some(index) { GAP + self.list_height(ui, index) } else { 0.0 };
        content + tracks + 2.0 * GAP
    }

    /// Small cover, title, artist, "Play" and track list buttons.
    fn album_card(&self, ui: &mut Builder, index: usize, card: Rect) {
        let theme = ui.theme;
        let is_open = self.open_album == Some(index);
        ui.fill(card, theme.card_background());

        let (left, right, top) = (card.left + GAP, card.right - GAP, card.top + GAP);
        let bottom = top + self.content_height(ui, index, card.width());
        // Clicking the cover plays the album, like "Play".
        let cover = Rect::from_size(left, top, COVER, COVER);
        self.cover(ui, index, cover);
        ui.zone(Action::Cover(index), cover);

        let text_left = left + COVER + GAP;
        let mut y = top;
        let texts = self.card_texts(ui, index, text_width(card.width()));
        for (text, color) in texts.iter().zip([theme.text(), theme.dim_text()]) {
            if let Some(text) = text {
                ui.text(text, (text_left, y), color);
                y += text.height;
            }
        }

        // Buttons aligned with the bottom of the cover.
        let button = theme.button_height();
        let list_rect = Rect::new(right - button, bottom - button, right, bottom);
        let play_rect = Rect::new(text_left, bottom - button, list_rect.left - BUTTON_GAP, bottom);
        ui.button(Action::PlayAlbum(index), play_rect, Icon::Play, regular(theme.body()))
            .label(self.strings.play)
            .fill(theme.accent)
            .show(ui);
        let fill = if is_open { theme.accent.with_alpha(140) } else { theme.neutral_button() };
        ui.button(Action::Tracks(index), list_rect, Icon::List, regular(theme.subtitle())).fill(fill).show(ui);
        let tooltip = if is_open { self.strings.hide_tracks } else { self.strings.show_tracks };
        ui.zone_with_tooltip(Action::Tracks(index), list_rect, Some(tooltip));

        if is_open {
            let list_top = bottom + GAP;
            self.track_list(ui, index, Rect::new(left, list_top, right, list_top + self.list_height(ui, index)));
        }
        if self.audio.queue().is_some_and(|queue| queue.current().0 == index) {
            ui.add(Shape::Border(card, 2.0, theme.accent));
        }
    }

    fn track_list(&self, ui: &mut Builder, album_index: usize, list: Rect) {
        let theme = ui.theme;
        let tracks = &self.library.albums[album_index].tracks;
        let current = self.audio.queue().map(|queue| queue.current());
        let row_height = theme.track_row_height();
        ui.fill(list, theme.track_list_background());

        let font = regular(theme.body());
        let number_width = ui.fonts.line(&tracks.len().to_string(), font).width;
        let height = tracks.len() as f32 * row_height;
        // The text stops before the scroll bar; the highlight goes on under it.
        let text_right = if tracks.len() > VISIBLE_TRACKS { list.right - PAD } else { list.right };
        let area = Area::Tracks(album_index);
        ui.scroll(area, list, height, self.scroll_offset(area), list.right, |ui, top| {
            for (index, track) in tracks.iter().enumerate() {
                let row = Rect::from_size(list.left, top + index as f32 * row_height, list.width(), row_height);
                if row.intersect(&ui.clip).is_empty() {
                    continue;
                }
                let action = Action::PlayTrack(album_index, index);
                let playing = current == Some((album_index, index));
                let highlight = if playing {
                    theme.accent
                } else if ui.hovered == Some(action) {
                    theme.card_background()
                } else {
                    Color::TRANSPARENT
                };
                let (title_color, number_color) =
                    if playing { (Color::WHITE, Color::WHITE) } else { (theme.text(), theme.dim_text()) };
                ui.fill(row, highlight);
                ui.zone(action, row);
                let center_y = row.center().1;
                let number = ui.fonts.line(&(index + 1).to_string(), font);
                let number_right = row.left + GAP + number_width;
                ui.line_centered(&number, number_right - number.width, center_y, number_color);
                let title_left = number_right + GAP;
                let title = ui.fonts.wrapped(&track.title, font, text_right - GAP - title_left, 1);
                ui.line_centered(&title, title_left, center_y, title_color);
            }
        });
    }

    pub(super) fn cover(&self, ui: &mut Builder, album_index: usize, rect: Rect) {
        if self.library.covers[album_index] {
            ui.image(ImageKey::Cover(self.library.version, album_index), rect);
        } else {
            ui.fill(rect, album_color(&self.library.albums[album_index].name));
            ui.image(ImageKey::DefaultCover, rect);
        }
    }
}

/// The cards always end at `PAD` from the edge, with or without the scroll bar, which sits in
/// the right margin.
fn card_right(view: Rect) -> f32 {
    (view.right - PAD).max(view.left + PAD + MIN_CARD_WIDTH)
}

fn text_width(card_width: f32) -> f32 {
    card_width - 3.0 * GAP - COVER
}

const _: () = assert!(SCROLL_BAR_WIDTH < PAD);
