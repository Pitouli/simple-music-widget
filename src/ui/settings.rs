//! Settings menu.

use super::scene::{Area, Color, Point, Rect, Shape};
use super::text::{regular, semibold};
use super::theme::{GAP, PAD, SCROLL_BAR_WIDTH};
use super::widgets::Builder;
use super::{Action, App};
use crate::i18n::LanguageChoice;
use crate::stats;

/// Allowed widths of the widget.
const WIDTHS: Range = Range { min: 360, max: 800, step: 5 };
/// Volumes, in percent, that can replace zero when the music starts.
const VOLUMES: Range = Range { min: 5, max: 100, step: 5 };
const SLIDER_WIDTH: f32 = 220.0;
const SLIDER_HANDLE: f32 = 12.0;

/// Where the settings are open.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MenuPlace {
    /// Under the button.
    Button,
    /// Where the user clicked with the right button.
    At(Point),
}

/// Values of a slider.
struct Range {
    min: i32,
    max: i32,
    step: i32,
}

impl Range {
    /// Value for a position on the slider, from 0 to 1.
    fn value_at(&self, position: f32) -> i32 {
        let steps = ((self.max - self.min) / self.step) as f32;
        self.min + (position.clamp(0.0, 1.0) * steps).round() as i32 * self.step
    }

    /// Position of a value on the slider, from 0 to 1.
    fn position_of(&self, value: i32) -> f32 {
        ((value - self.min) as f32 / (self.max - self.min) as f32).clamp(0.0, 1.0)
    }
}

/// Lays out the lines of the menu from top to bottom.
struct Column<'a, 'b> {
    ui: &'a mut Builder<'b>,
    left: f32,
    right: f32,
    y: f32,
}

impl Column<'_, '_> {
    fn space(&mut self, height: f32) {
        self.y += height;
    }

    fn label(&mut self, text: &str, color: Color) {
        let text = self.ui.fonts.wrapped(text, regular(self.ui.theme.body()), self.right - self.left, 4);
        self.ui.text(&text, (self.left, self.y), color);
        self.y += text.height;
    }

    fn title(&mut self, text: &str) {
        self.label(text, self.ui.theme.dim_text());
        self.space(2.0);
    }

    fn separator(&mut self) {
        self.space(8.0);
        let line = Rect::from_size(self.left, self.y, self.right - self.left, 1.0);
        self.ui.fill(line, self.ui.theme.separator());
        self.space(9.0);
    }

    fn row(&mut self) -> Rect {
        let rect = Rect::from_size(self.left, self.y, self.right - self.left, self.ui.theme.track_row_height());
        self.y = rect.bottom;
        rect
    }

    fn button(&mut self, action: Action, label: &str) {
        let row = self.row().expand(-1.0);
        self.ui.zone(action, row);
        self.ui.fill(row, self.ui.reactive(action, self.ui.theme.neutral_button()));
        let label = self.ui.fonts.line(label, regular(self.ui.theme.body()));
        self.ui.line_centered(&label, row.left + GAP, row.center().1, self.ui.theme.text());
    }

    /// Box or circle with its label, from `left` on. Returns where it ends.
    fn choice(&mut self, action: Action, label: &str, on: bool, round: bool, left: f32, row: Rect) -> f32 {
        let theme = self.ui.theme;
        let label = self.ui.fonts.line(label, regular(theme.body()));
        let size = theme.scaled(18.0);
        let mark = Rect::from_size(left, (row.center().1 - size / 2.0).round(), size, size);
        let label_left = mark.right + 8.0;
        let zone = Rect::new(left, row.top, label_left + label.width, row.bottom);
        self.ui.zone(action, zone);
        let hovered = self.ui.hovered == Some(action);
        let outline = if hovered { theme.text() } else { theme.dim_text() };
        let at = |x: f32, y: f32| (mark.left + x * size, mark.top + y * size);
        match (round, on) {
            (true, on) => {
                self.ui.add(Shape::Circle(mark, 1.5, if on { theme.accent } else { outline }));
                let dot = if on { theme.accent } else { Color::TRANSPARENT };
                self.ui.add(Shape::Disc(mark.expand(-size * 0.25), dot));
            }
            (false, true) => {
                self.ui.fill(mark, self.ui.reactive(action, theme.accent));
                let check = vec![at(0.2, 0.52), at(0.42, 0.73), at(0.8, 0.3)];
                self.ui.add(Shape::Lines(check, size * 0.1, Color::WHITE));
            }
            (false, false) => self.ui.add(Shape::Border(mark, 1.5, outline)),
        }
        self.ui.line_centered(&label, label_left, row.center().1, theme.text());
        zone.right
    }

    fn checkbox(&mut self, action: Action, label: &str, on: bool) {
        let row = self.row();
        self.choice(action, label, on, false, self.left, row);
    }

    /// Wide, with a big handle: easy to grab.
    fn slider(&mut self, action: Action, position: f32, label: &str) {
        let row = self.row();
        let ui = &mut *self.ui;
        let theme = ui.theme;
        let center_y = row.center().1;
        let label = ui.fonts.line(label, regular(theme.body()));
        let rail_right = (row.left + SLIDER_WIDTH).min(row.right - label.width - GAP);
        let rail = Rect::new(row.left, center_y - 3.0, rail_right, center_y + 3.0);
        ui.zone(action, Rect::new(rail.left, row.top, rail.right, row.bottom));
        let x = rail.left + SLIDER_HANDLE / 2.0 + position * (rail.width() - SLIDER_HANDLE);
        ui.fill(rail, theme.neutral_button());
        ui.fill(Rect { right: x, ..rail }, theme.accent);
        let handle = Rect::centered((x, center_y), SLIDER_HANDLE, 26.0);
        ui.fill(handle, ui.reactive(action, theme.accent));
        ui.line_centered(&label, rail.right + GAP, center_y, theme.text());
    }
}

impl App {
    /// Shows the menu over everything else, in a window of this size.
    pub(super) fn settings_menu(&self, ui: &mut Builder, place: MenuPlace, (width, height): (f32, f32)) {
        const MARGIN: f32 = 8.0;
        let window = Rect::new(0.0, 0.0, width, height);
        // What is under the menu does not react any more: a click there closes the menu.
        ui.zone(Action::CloseMenu, window);

        let menu_width = (ui.theme.menu_width() + 2.0 * PAD).min(width - 2.0 * MARGIN);
        let (left, top) = match place {
            MenuPlace::Button => (width - PAD - menu_width, GAP + ui.theme.button_height() + 4.0),
            MenuPlace::At(position) => position,
        };
        let left = left.min(width - MARGIN - menu_width).max(MARGIN);

        // The height is only known at the end.
        let start = (ui.scene.items.len(), ui.scene.zones.len());
        let content_height = self.menu_content(ui, left, menu_width, 0.0);
        ui.scene.items.truncate(start.0);
        ui.scene.zones.truncate(start.1);

        // Scrolls if the window is too small.
        let menu_height = content_height.min(height - 2.0 * MARGIN);
        let top = top.min(height - MARGIN - menu_height).max(MARGIN);
        let menu = Rect::from_size(left, top, menu_width, menu_height);
        ui.fill(menu, ui.theme.menu_background());
        ui.zone(Action::Menu, menu);
        ui.scroll(Area::Menu, menu, content_height, self.scroll_offset(Area::Menu), menu.right, |ui, top| {
            self.menu_content(ui, left, menu_width, top);
        });
        ui.add(Shape::Border(menu, 1.0, ui.theme.separator()));
    }

    /// Returns the height.
    fn menu_content(&self, ui: &mut Builder, left: f32, width: f32, top: f32) -> f32 {
        let strings = self.strings;
        let text = ui.theme.text();
        let mut column = Column {
            ui,
            left: left + PAD - SCROLL_BAR_WIDTH,
            right: left + width - PAD + SCROLL_BAR_WIDTH,
            y: top + GAP,
        };
        let (left, right) = (column.left, column.right);

        let title = column.ui.fonts.line(strings.settings, semibold(column.ui.theme.body()));
        column.ui.text(&title, (left, column.y), text);
        column.space(title.height);
        column.separator();

        column.title(strings.music_folder);
        column.label(&self.music_dir.display().to_string(), text);
        column.space(4.0);
        column.button(Action::ChooseFolder, strings.choose_folder);
        column.space(8.0);

        column.title(strings.widget_width);
        let width_px = self.config.width_px;
        column.slider(Action::WidthSlider, WIDTHS.position_of(width_px), &format!("{width_px} px"));
        column.space(6.0);

        column.title(strings.language_label);
        // Each language is named in that language, whatever the current one.
        let mut row = column.row();
        let mut x = left;
        for (choice, name) in [
            (LanguageChoice::Auto, strings.language_auto),
            (LanguageChoice::French, "Français"),
            (LanguageChoice::English, "English"),
        ] {
            let name_width = column.ui.fonts.line(name, regular(column.ui.theme.body())).width;
            if x > left && x + column.ui.theme.scaled(18.0) + 8.0 + name_width > right {
                (row, x) = (column.row(), left);
            }
            let on = self.config.language == choice;
            x = column.choice(Action::Language(choice), name, on, true, x, row) + 16.0;
        }
        column.separator();

        column.title(strings.last_7_days);
        self.statistics(&mut column);
        column.space(4.0);
        column.button(Action::OpenHistory, strings.open_history);
        column.separator();

        column.checkbox(Action::AlwaysOnTop, strings.always_on_top, self.config.always_on_top);
        column.checkbox(Action::StartWithWindows, strings.start_with_windows, self.config.start_with_windows);
        column.checkbox(Action::RaiseZeroVolume, strings.raise_zero_volume, self.config.raise_zero_volume);
        if self.config.raise_zero_volume {
            let volume = self.config.start_volume;
            column.slider(Action::VolumeSlider, VOLUMES.position_of(volume), &strings.percent(volume));
        }
        column.separator();

        column.button(Action::Rescan, strings.refresh_albums);
        column.button(Action::OpenMusicFolderFromMenu, strings.open_music_folder);
        column.button(Action::OpenSettingsFolder, strings.open_settings_folder);
        column.separator();
        column.button(Action::Quit, strings.quit);
        column.space(8.0);
        let dim = column.ui.theme.dim_text();
        column.label(&format!("{} {}", strings.version, env!("CARGO_PKG_VERSION")), dim);
        column.y + GAP - top
    }

    /// Sets the value of a slider from the mouse. Only applied on release: the window must not
    /// move under the mouse.
    pub(super) fn drag_slider(&mut self, slider: Action, x: f32) {
        let Some(zone) = self.scene.zones.iter().find(|zone| zone.action == slider) else { return };
        let left = zone.rect.left + SLIDER_HANDLE / 2.0;
        let position = (x - left) / (zone.rect.width() - SLIDER_HANDLE);
        match slider {
            Action::WidthSlider => self.config.width_px = WIDTHS.value_at(position),
            Action::VolumeSlider => self.config.start_volume = VOLUMES.value_at(position),
            _ => {}
        }
    }

    fn statistics(&self, column: &mut Column) {
        let strings = self.strings;
        let (text, dim) = (column.ui.theme.text(), column.ui.theme.dim_text());
        let days = stats::recent(7);
        if days.is_empty() {
            column.label(strings.nothing_played, text);
            return;
        }
        let titles = [strings.day, strings.plays, strings.tracks].map(str::to_string);
        let mut rows = vec![(titles, dim)];
        rows.extend(
            days.iter().map(|(date, day)| ([strings.date(date), day.plays.to_string(), day.tracks.to_string()], text)),
        );
        let font = regular(column.ui.theme.body());
        let rows: Vec<_> = rows
            .iter()
            .map(|(cells, color)| (cells.each_ref().map(|cell| column.ui.fonts.line(cell, font)), *color))
            .collect();
        let widths = [0, 1].map(|i| rows.iter().map(|(cells, _)| cells[i].width).fold(0.0, f32::max) + 16.0);
        for (cells, color) in &rows {
            let mut x = column.left;
            for (cell, width) in cells.iter().zip(widths.into_iter().chain([0.0])) {
                column.ui.text(cell, (x, column.y), *color);
                x += width;
            }
            column.space(cells[0].height + 2.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_goes_by_steps_and_stays_in_range() {
        assert_eq!([-1.0, 0.0, 0.5, 1.0, 2.0].map(|x| WIDTHS.value_at(x)), [360, 360, 580, 800, 800]);
        assert_eq!(WIDTHS.value_at(0.503) % WIDTHS.step, 0);
        assert_eq!([0.0, 1.0].map(|x| VOLUMES.value_at(x)), [5, 100]);
        assert_eq!(VOLUMES.value_at(VOLUMES.position_of(30)), 30);
        assert_eq!([0, 500].map(|value| VOLUMES.position_of(value)), [0.0, 1.0]);
    }
}
