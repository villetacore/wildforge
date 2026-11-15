//! One look for every window: dark leather panels, brass borders, a serif
//! face for text, and clear hover/pressed/disabled states.

use std::cell::RefCell;

use godot::builtin::Side;
use godot::classes::{Font, StyleBoxFlat, SystemFont, Theme};
use godot::prelude::*;

thread_local! {
    static THEME: RefCell<Option<Gd<Theme>>> = const { RefCell::new(None) };
    static SERIF: RefCell<Option<Gd<Font>>> = const { RefCell::new(None) };
}

pub const GOLD: Color = Color::from_rgb(0.95, 0.78, 0.45);
pub const INK: Color = Color::from_rgb(0.93, 0.89, 0.8);

/// A serif system font (Cinzel, Georgia, Times...), falling back to the default.
pub fn serif() -> Gd<Font> {
    SERIF.with(|c| {
        c.borrow_mut()
            .get_or_insert_with(|| {
                let mut f = SystemFont::new_gd();
                let names: PackedStringArray = [
                    "Cinzel",
                    "Trajan Pro",
                    "Georgia",
                    "Palatino",
                    "Times New Roman",
                    "Liberation Serif",
                    "DejaVu Serif",
                    "serif",
                ]
                .iter()
                .map(|s| GString::from(*s))
                .collect();
                f.set_font_names(&names);
                f.set_antialiasing(godot::classes::text_server::FontAntialiasing::LCD);
                f.upcast()
            })
            .clone()
    })
}

fn sb(bg: Color, border: Color, width: i32) -> Gd<StyleBoxFlat> {
    let mut s = StyleBoxFlat::new_gd();
    s.set_bg_color(bg);
    s.set_border_color(border);
    s.set_border_width_all(width);
    s.set_corner_radius_all(4);
    s.set_content_margin(Side::LEFT, 12.0);
    s.set_content_margin(Side::RIGHT, 12.0);
    s.set_content_margin(Side::TOP, 6.0);
    s.set_content_margin(Side::BOTTOM, 6.0);
    s
}

pub fn theme() -> Gd<Theme> {
    THEME.with(|c| {
        c.borrow_mut()
            .get_or_insert_with(|| {
                let mut t = Theme::new_gd();
                t.set_default_font(&serif());
                t.set_default_font_size(15);
                let brass = Color::from_rgba(0.73, 0.54, 0.29, 0.9);
                for (state, bg, border) in [
                    (
                        "normal",
                        Color::from_rgba(0.13, 0.1, 0.08, 0.92),
                        Color::from_rgba(0.55, 0.4, 0.22, 0.8),
                    ),
                    ("hover", Color::from_rgba(0.24, 0.17, 0.1, 0.96), brass),
                    ("pressed", Color::from_rgba(0.35, 0.24, 0.12, 1.0), GOLD),
                    (
                        "disabled",
                        Color::from_rgba(0.1, 0.09, 0.08, 0.7),
                        Color::from_rgba(0.3, 0.27, 0.22, 0.6),
                    ),
                    (
                        "focus",
                        Color::from_rgba(0.0, 0.0, 0.0, 0.0),
                        Color::from_rgba(0.0, 0.0, 0.0, 0.0),
                    ),
                ] {
                    t.set_stylebox(state, "Button", &sb(bg, border, 1));
                    t.set_stylebox(state, "OptionButton", &sb(bg, border, 1));
                }
                t.set_color("font_color", "Button", INK);
                t.set_color("font_hover_color", "Button", GOLD);
                t.set_color(
                    "font_pressed_color",
                    "Button",
                    Color::from_rgb(1.0, 0.92, 0.7),
                );
                t.set_color(
                    "font_disabled_color",
                    "Button",
                    Color::from_rgba(0.6, 0.57, 0.5, 0.6),
                );
                t.set_color("font_color", "Label", INK);
                for state in ["normal", "focus", "read_only"] {
                    t.set_stylebox(
                        state,
                        "LineEdit",
                        &sb(
                            Color::from_rgba(0.04, 0.035, 0.03, 0.85),
                            Color::from_rgba(0.55, 0.4, 0.22, 0.7),
                            1,
                        ),
                    );
                }
                t.set_color("font_color", "LineEdit", INK);
                t.set_color("caret_color", "LineEdit", GOLD);
                t.set_stylebox(
                    "panel",
                    "ItemList",
                    &sb(
                        Color::from_rgba(0.04, 0.035, 0.03, 0.6),
                        Color::from_rgba(0.4, 0.3, 0.18, 0.6),
                        1,
                    ),
                );
                t.set_color("font_color", "ItemList", INK);
                t.set_stylebox(
                    "panel",
                    "TooltipPanel",
                    &sb(Color::from_rgba(0.06, 0.05, 0.04, 0.97), brass, 1),
                );
                t.set_color("font_color", "TooltipLabel", INK);
                t.set_color("default_color", "RichTextLabel", INK);
                t
            })
            .clone()
    })
}

/// Releases the cached theme and font before the engine shuts down.
pub fn clear() {
    THEME.with(|c| c.borrow_mut().take());
    SERIF.with(|c| c.borrow_mut().take());
}
