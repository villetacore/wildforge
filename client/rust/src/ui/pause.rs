//! In-game menu (Esc): resume, settings, log out, quit.

use godot::classes::{CanvasLayer, PanelContainer, VBoxContainer};
use godot::prelude::*;

use super::settings::SettingsPanel;
use super::{button, label, panel, push, UiEvent, UiQueue, SCREEN_H, SCREEN_W};
use crate::i18n::tr;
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
        v.add_theme_constant_override("separation", 4);
        let title = label("Game", 18);
        v.add_child(&title);
        // Everything you can open, with the key that also opens it.
        for (text, key, ev) in [
            ("Resume", "", 0u8),
            ("Inventory", "I", 1),
            ("Character", "K", 2),
            ("Spellbook", "B", 3),
            ("Journal", "L", 4),
            ("Crafting", "C", 5),
            ("World map", "M", 6),
            ("Pets", "H", 7),
            ("Reputation", "J", 8),
            ("Settings", "", 9),
            ("Log out", "", 10),
            ("Quit", "", 11),
        ] {
            let mut b = button("");
            let caption = if key.is_empty() {
                tr(text)
            } else {
                format!("{}    {key}", tr(text))
            };
            b.set_text(&caption);
            b.set_text_alignment(godot::global::HorizontalAlignment::LEFT);
            b.set_custom_minimum_size(Vector2::new(0.0, 32.0));
            let qc = q.clone();
            b.signals().pressed().connect(move || {
                push(
                    &qc,
                    match ev {
                        0 => UiEvent::Resume,
                        1 => UiEvent::ToggleInventory,
                        2 => UiEvent::Menu("char"),
                        3 => UiEvent::Menu("spells"),
                        4 => UiEvent::Menu("journal"),
                        5 => UiEvent::ToggleCrafting,
                        6 => UiEvent::ToggleMap,
                        7 => UiEvent::Menu("pets"),
                        8 => UiEvent::Menu("rep"),
                        9 => UiEvent::MenuSettings,
                        10 => UiEvent::Logout,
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
        if on {
            self.root.reset_size();
            let size = self.root.get_size();
            let view = self.root.get_viewport_rect().size;
            self.root.set_position((view - size) / 2.0);
        }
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
