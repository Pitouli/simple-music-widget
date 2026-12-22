//! What the mouse does: hovering, clicks, scrolling, tooltips. Each event is to be followed by
//! [`App::refresh`].

use super::scene::{Area, Point, Scroll};
use super::settings::MenuPlace;
use super::{Action, App, Effect};

impl App {
    /// Returns whether something changes on screen.
    pub fn mouse_moved(&mut self, position: Point) -> bool {
        self.mouse = Some(position);
        match self.pressed {
            Some(Action::ScrollBar(area)) => self.drag_scroll_bar(area, position.1),
            Some(slider @ (Action::WidthSlider | Action::VolumeSlider)) => self.drag_slider(slider, position.0),
            _ => return self.hovered_now() != self.hovered,
        }
        true
    }

    pub fn mouse_left(&mut self) {
        self.mouse = None;
    }

    pub fn mouse_pressed(&mut self, position: Point) {
        self.mouse = Some(position);
        self.tooltip = None;
        self.pressed = self.scene.zone_at(position).map(|zone| zone.action);
        match self.pressed {
            Some(Action::ScrollBar(area)) => {
                if let Some((_, handle)) = self.scroll(area).and_then(|scroll| scroll.bar) {
                    // Next to the handle: brings it under the mouse.
                    let on_handle = handle.contains(position);
                    self.grab = if on_handle { position.1 - handle.top } else { handle.height() / 2.0 };
                    self.drag_scroll_bar(area, position.1);
                }
            }
            Some(slider @ (Action::WidthSlider | Action::VolumeSlider)) => self.drag_slider(slider, position.0),
            _ => {}
        }
    }

    pub fn mouse_released(&mut self, position: Point) {
        self.mouse = Some(position);
        let Some(pressed) = self.pressed.take() else { return };
        match pressed {
            Action::WidthSlider => {
                self.config.save();
                self.effects.push(Effect::SetWidth(self.config.width_px));
            }
            Action::VolumeSlider => {
                self.config.save();
                self.audio.set_volume_from_zero(self.config.volume_from_zero());
            }
            _ if self.scene.zone_at(position).is_some_and(|zone| zone.action == pressed) => self.act(pressed),
            _ => {}
        }
    }

    /// The button was released where we cannot know, or another window took the mouse.
    pub fn mouse_cancelled(&mut self) {
        self.pressed = None;
    }

    pub fn right_clicked(&mut self, position: Point) {
        let action = self.scene.zone_at(position).map(|zone| zone.action);
        match action {
            Some(Action::Header) => self.open_menu(MenuPlace::At(position)),
            Some(Action::CloseMenu) => self.menu = None,
            _ => {}
        }
    }

    /// `distance` is positive towards the bottom.
    pub fn wheel(&mut self, position: Point, distance: f32) {
        self.tooltip = None;
        let mut areas = self.scene.scrolls.iter().filter(|scroll| {
            let reachable = self.menu.is_none() || scroll.area == Area::Menu;
            reachable && scroll.view.contains(position)
        });
        // A track list comes before the list of albums. At its end, the other one scrolls.
        let can_move =
            |scroll: &&Scroll| if distance > 0.0 { scroll.offset < scroll.max_offset } else { scroll.offset > 0.0 };
        if let Some(scroll) = areas.find(can_move) {
            self.offsets.insert(scroll.area, (scroll.offset + distance).clamp(0.0, scroll.max_offset));
        }
    }

    fn scroll(&self, area: Area) -> Option<&Scroll> {
        self.scene.scrolls.iter().find(|scroll| scroll.area == area)
    }

    pub(super) fn scroll_offset(&self, area: Area) -> f32 {
        self.offsets.get(&area).copied().unwrap_or_default()
    }

    fn drag_scroll_bar(&mut self, area: Area, y: f32) {
        let Some(scroll) = self.scroll(area) else { return };
        let Some((rail, handle)) = scroll.bar else { return };
        let room = rail.height() - handle.height();
        if room > 0.0 {
            let offset = (y - self.grab - rail.top) / room * scroll.max_offset;
            self.offsets.insert(area, offset.clamp(0.0, scroll.max_offset));
        }
    }

    /// Text to show if the mouse stays where it is.
    pub fn waiting_tooltip(&self) -> bool {
        self.tooltip.is_none() && self.pressed.is_none() && self.tooltip_text().is_some()
    }

    pub fn show_tooltip(&mut self) {
        if self.waiting_tooltip() {
            self.tooltip = self.mouse;
        }
    }

    pub(super) fn tooltip_text(&self) -> Option<&'static str> {
        self.mouse.and_then(|position| self.scene.zone_at(position)).and_then(|zone| zone.tooltip)
    }

    pub fn on_clickable(&self) -> bool {
        self.hovered.is_some_and(Action::is_clickable)
    }

    /// While the button is down, only what it was pressed on reacts.
    pub(super) fn hovered_now(&self) -> Option<Action> {
        let action = self.scene.zone_at(self.mouse?)?.action;
        self.pressed.is_none_or(|pressed| pressed == action).then_some(action)
    }
}
