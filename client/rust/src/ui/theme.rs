//! One look for every window: a dark plate, a thin border, and a plain UI face.
//! The serif is only for the title on the login screen.

use std::cell::RefCell;

use godot::builtin::Side;
use godot::classes::{Font, StyleBoxFlat, SystemFont, Theme};
use godot::prelude::*;

thread_local! {
    static THEME: RefCell<Option<Gd<Theme>>> = const { RefCell::new(None) };
    static SERIF: RefCell<Option<Gd<Font>>> = const { RefCell::new(None) };
    static SANS: RefCell<Option<Gd<Font>>> = const { RefCell::new(None) };
}

pub const GOLD: Color = Color::from_rgb(0.95, 0.78, 0.45);
pub const INK: Color = Color::from_rgb(0.93, 0.89, 0.8);

/// The UI face. Serif at 12px is hard to read, so windows use a system sans.
pub fn sans() -> Gd<Font> {
    SANS.with(|c| {
        c.borrow_mut()
            .get_or_insert_with(|| {
                let mut f = SystemFont::new_gd();
                let names: PackedStringArray = [
                    ".AppleSystemUIFont",
                    "Segoe UI",
                    "Helvetica Neue",
                    "Ubuntu",
                    "Noto Sans",
                    "DejaVu Sans",
                    "sans-serif",
                ]
                .iter()
                .map(|s| GString::from(*s))
                .collect();
                f.set_font_names(&names);
                f.set_antialiasing(godot::classes::text_server::FontAntialiasing::GRAY);
                f.upcast()
            })
            .clone()
    })
}

/// A serif system font, used for the game title only.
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
    s.set_corner_radius_all(2);
    s.set_content_margin(Side::LEFT, 10.0);
    s.set_content_margin(Side::RIGHT, 10.0);
    s.set_content_margin(Side::TOP, 5.0);
    s.set_content_margin(Side::BOTTOM, 5.0);
    s
}

/// Flat plate used by every window. `alpha` is the fill.
pub fn plate(alpha: f32) -> Gd<StyleBoxFlat> {
    let mut s = StyleBoxFlat::new_gd();
    s.set_bg_color(Color::from_rgba(0.07, 0.07, 0.08, alpha));
    s.set_border_color(Color::from_rgba(0.42, 0.38, 0.32, 0.85));
    s.set_border_width_all(1);
    s.set_corner_radius_all(2);
    s.set_content_margin_all(8.0);
    s
}

pub fn theme() -> Gd<Theme> {
    THEME.with(|c| {
        c.borrow_mut()
            .get_or_insert_with(|| {
                let mut t = Theme::new_gd();
                t.set_default_font(&sans());
                t.set_default_font_size(14);
                let edge = Color::from_rgba(0.55, 0.5, 0.42, 0.9);
                for (state, bg, border) in [
                    (
                        "normal",
                        Color::from_rgba(0.14, 0.14, 0.15, 0.94),
                        Color::from_rgba(0.32, 0.3, 0.27, 0.9),
                    ),
                    ("hover", Color::from_rgba(0.22, 0.21, 0.19, 0.98), edge),
                    ("pressed", Color::from_rgba(0.28, 0.25, 0.2, 1.0), GOLD),
                    (
                        "disabled",
                        Color::from_rgba(0.1, 0.1, 0.1, 0.55),
                        Color::from_rgba(0.24, 0.23, 0.21, 0.5),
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
                            Color::from_rgba(0.05, 0.05, 0.06, 0.9),
                            Color::from_rgba(0.4, 0.37, 0.32, 0.8),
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
                        Color::from_rgba(0.05, 0.05, 0.06, 0.6),
                        Color::from_rgba(0.32, 0.3, 0.26, 0.6),
                        1,
                    ),
                );
                t.set_color("font_color", "ItemList", INK);
                t.set_stylebox(
                    "panel",
                    "TooltipPanel",
                    &sb(
                        Color::from_rgba(0.07, 0.07, 0.08, 0.97),
                        Color::from_rgba(0.42, 0.38, 0.32, 0.9),
                        1,
                    ),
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
    SANS.with(|c| c.borrow_mut().take());
}
