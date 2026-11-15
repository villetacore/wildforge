//! In-game menu (Esc): resume, settings, log out, quit.

use godot::classes::{CanvasLayer, PanelContainer, VBoxContainer};
use godot::prelude::*;

use super::settings::SettingsPanel;
use super::theme::serif;
use super::{button, label, panel, push, UiEvent, UiQueue, SCREEN_H, SCREEN_W};
use crate::settings::Settings;

pub struct PauseMenu {
    root: Gd<PanelContainer>,
    pub settings: SettingsPanel,
}

impl PauseMenu {
    pub fn build(layer: &mut Gd<CanvasLayer>, q: &UiQueue, s: &Settings) -> PauseMenu {
        let mut root = panel(
            Vector2::new(SCREEN_W / 2.0 - 160.0, SCREEN_H / 2.0 - 170.0),
            Vector2::new(320.0, 0.0),
            0.95,
        );
        let mut v = VBoxContainer::new_alloc();
        v.add_theme_constant_override("separation", 10);
        let mut title = label("Game", 26);
        title.add_theme_font_override("font", &serif());
        v.add_child(&title);
        for (text, ev) in [("Resume", 0), ("Settings", 1), ("Log out", 2), ("Quit", 3)] {
            let mut b = button(text);
            b.set_custom_minimum_size(Vector2::new(0.0, 44.0));
            b.add_theme_font_size_override("font_size", 18);
            let qc = q.clone();
            b.signals().pressed().connect(move || {
                push(
                    &qc,
                    match ev {
                        0 => UiEvent::Resume,
                        1 => UiEvent::MenuSettings,
                        2 => UiEvent::Logout,
                        _ => UiEvent::Quit,
                    },
                )
            });
            v.add_child(&b);
        }
        root.add_child(&v);
        root.set_visible(false);
        layer.add_child(&root);
        let settings =
            SettingsPanel::build(layer, q, s, Vector2::new(SCREEN_W / 2.0 - 210.0, 110.0));
        PauseMenu { root, settings }
    }

    pub fn visible(&self) -> bool {
        self.root.is_visible() || self.settings.visible()
    }

    pub fn toggle(&mut self) {
        let on = !self.visible();
        self.root.set_visible(on);
        self.settings.show(false);
    }

    pub fn show_settings(&mut self) {
        self.root.set_visible(false);
        self.settings.show(true);
    }

    pub fn back(&mut self) {
        self.settings.show(false);
        self.root.set_visible(true);
    }

    pub fn hide(&mut self) {
        self.root.set_visible(false);
        self.settings.show(false);
    }
}
