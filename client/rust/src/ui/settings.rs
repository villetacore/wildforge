//! The settings window, shared by the main menu and the in-game menu.

use godot::classes::control::SizeFlags;
use godot::classes::{
    CanvasLayer, CheckBox, HBoxContainer, HSlider, OptionButton, PanelContainer, VBoxContainer,
};
use godot::prelude::*;

use super::{button, label, panel, push, UiEvent, UiQueue, SCREEN_W};
use crate::i18n::{tr, LANGUAGES};
use crate::settings::Settings;

pub struct SettingsPanel {
    pub root: Gd<PanelContainer>,
    lang: Gd<OptionButton>,
    sensitivity: Gd<HSlider>,
    invert: Gd<CheckBox>,
    grading: Gd<CheckBox>,
    fullscreen: Gd<CheckBox>,
}

fn check(text: &str, on: bool) -> Gd<CheckBox> {
    let mut c = CheckBox::new_alloc();
    c.set_text(&tr(text));
    c.set_pressed(on);
    c.set_focus_mode(godot::classes::control::FocusMode::NONE);
    c
}

impl SettingsPanel {
    pub fn build(
        layer: &mut Gd<CanvasLayer>,
        q: &UiQueue,
        s: &Settings,
        pos: Vector2,
    ) -> SettingsPanel {
        let mut root = panel(pos, Vector2::new(420.0, 0.0), 0.94);
        let mut v = VBoxContainer::new_alloc();
        v.add_theme_constant_override("separation", 10);
        let mut title = label("Settings", 26);
        title.add_theme_font_override("font", &super::theme::serif());
        v.add_child(&title);

        v.add_child(&label("Language", 14));
        let mut lang = OptionButton::new_alloc();
        for (i, (code, name)) in LANGUAGES.iter().enumerate() {
            lang.add_item(*name);
            if *code == s.lang {
                lang.select(i as i32);
            }
        }
        v.add_child(&lang);

        v.add_child(&label("Mouse sensitivity", 14));
        let mut sensitivity = HSlider::new_alloc();
        sensitivity.set_min(0.2);
        sensitivity.set_max(3.0);
        sensitivity.set_step(0.05);
        sensitivity.set_value(s.sensitivity as f64);
        sensitivity.set_h_size_flags(SizeFlags::EXPAND_FILL);
        v.add_child(&sensitivity);

        let invert = check("Invert camera Y", s.invert_y);
        let grading = check("Cinematic colour grading", s.grading);
        let fullscreen = check("Fullscreen", s.fullscreen);
        v.add_child(&invert);
        v.add_child(&grading);
        v.add_child(&fullscreen);

        let mut row = HBoxContainer::new_alloc();
        row.add_theme_constant_override("separation", 10);
        let mut apply = button("Apply");
        let mut back = button("Back.");
        apply.set_h_size_flags(SizeFlags::EXPAND_FILL);
        back.set_h_size_flags(SizeFlags::EXPAND_FILL);
        row.add_child(&apply);
        row.add_child(&back);
        v.add_child(&row);
        root.add_child(&v);
        root.set_visible(false);
        layer.add_child(&root);

        let qc = q.clone();
        apply
            .signals()
            .pressed()
            .connect(move || push(&qc, UiEvent::SettingsApply));
        let qc = q.clone();
        back.signals()
            .pressed()
            .connect(move || push(&qc, UiEvent::MenuBack));
        let _ = SCREEN_W;
        SettingsPanel {
            root,
            lang,
            sensitivity,
            invert,
            grading,
            fullscreen,
        }
    }

    /// The settings currently shown in the widgets.
    pub fn read(&self, base: &Settings) -> Settings {
        let mut s = base.clone();
        let i = self.lang.get_selected().max(0) as usize;
        s.lang = LANGUAGES.get(i).map(|l| l.0).unwrap_or("en").to_string();
        s.sensitivity = self.sensitivity.get_value() as f32;
        s.invert_y = self.invert.is_pressed();
        s.grading = self.grading.is_pressed();
        s.fullscreen = self.fullscreen.is_pressed();
        s
    }

    pub fn show(&mut self, on: bool) {
        self.root.set_visible(on);
    }

    pub fn visible(&self) -> bool {
        self.root.is_visible()
    }
}
