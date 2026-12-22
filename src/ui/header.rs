//! Header: title, shortcut to the music folder, settings.

use super::icons::Icon;
use super::scene::Rect;
use super::text::{regular, semibold};
use super::theme::{GAP, PAD};
use super::widgets::{Builder, cap_centered_top};
use super::{Action, App};

impl App {
    /// Returns the bottom of the header.
    pub(super) fn header(&self, ui: &mut Builder, width: f32) -> f32 {
        const BUTTON_GAP: f32 = 4.0;
        let theme = ui.theme;
        let size = theme.subtitle();
        let title = ui.fonts.line(self.strings.my_music, semibold(size));
        let button = theme.button_height();
        let rect = Rect::new(0.0, 0.0, width, 2.0 * GAP + title.height.max(button));
        let center_y = rect.center().1;
        ui.fill(rect, theme.header_background());
        ui.fill(Rect { top: rect.bottom - 1.0, ..rect }, theme.separator());
        // A right click opens the settings.
        ui.zone(Action::Header, rect);
        ui.text(&title, (PAD, cap_centered_top(&title, size, center_y)), theme.text());

        let settings = Rect::centered((width - PAD - button / 2.0, center_y), button, button);
        let left = settings.left - BUTTON_GAP - button;
        let folder = Rect::from_size(left, settings.top, button, button);
        for (action, rect, icon, tooltip) in [
            (Action::OpenMusicFolder, folder, Icon::Folder, self.strings.open_music_folder),
            (Action::Settings, settings, Icon::Settings, self.strings.settings),
        ] {
            ui.button(action, rect, icon, regular(size)).show(ui);
            ui.zone_with_tooltip(action, rect, Some(tooltip));
        }
        rect.bottom
    }
}
