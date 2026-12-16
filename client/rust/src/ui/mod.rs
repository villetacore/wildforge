//! Screen-space UI built from plain Godot controls. Widget signals push
//! `UiEvent`s into a shared queue that the app drains every frame, so UI code
//! never calls back into game logic directly.

pub mod bag;
pub mod crafting;
pub mod dialog;
pub mod hud;
pub mod icons;
pub mod login;
pub mod pause;
pub mod settings;
pub mod theme;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use godot::builtin::Side;
use godot::classes::control::{FocusMode, LayoutPreset};
use godot::classes::{Button, Control, Label, LineEdit, PanelContainer, ProgressBar, StyleBoxFlat};
use godot::prelude::*;

pub enum UiEvent {
    Login,
    Register,
    Chat(String),
    UseItem(i64),
    DropItem(i64),
    Swap(i64, i64),
    Unequip(String),
    Craft(String),
    CraftSelected,
    ToggleCrafting,
    ToggleInventory,
    ToggleMap,
    Cast(usize),
    Menu(&'static str),
    DialogOption(String),
    DialogSubmit(String),
    DialogClose,
    MenuPlay,
    MenuSettings,
    MenuBack,
    Quit,
    Resume,
    Logout,
    SettingsApply,
}

pub type UiQueue = Rc<RefCell<VecDeque<UiEvent>>>;

pub fn push(q: &UiQueue, ev: UiEvent) {
    q.borrow_mut().push_back(ev);
}

pub const SCREEN_W: f32 = 1280.0;
pub const SCREEN_H: f32 = 720.0;

pub fn panel(pos: Vector2, size: Vector2, alpha: f32) -> Gd<PanelContainer> {
    let mut p = PanelContainer::new_alloc();
    p.add_theme_stylebox_override("panel", &theme::plate(alpha));
    p.set_theme(&theme::theme());
    p.set_position(pos);
    p.set_size(size);
    p
}

/// Pins a control to a screen edge. Offsets are distances from that anchor,
/// so a top-right panel stays in the corner when the window grows.
pub fn pin(
    node: &mut Gd<Control>,
    preset: LayoutPreset,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
) {
    node.set_anchors_preset(preset);
    node.set_offset(Side::LEFT, left);
    node.set_offset(Side::TOP, top);
    node.set_offset(Side::RIGHT, right);
    node.set_offset(Side::BOTTOM, bottom);
}

pub fn label(text: &str, size: i32) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(&crate::i18n::tr(text));
    l.add_theme_font_size_override("font_size", size);
    l
}

pub fn line_edit(placeholder: &str, text: &str) -> Gd<LineEdit> {
    let mut e = LineEdit::new_alloc();
    e.set_placeholder(&crate::i18n::tr(placeholder));
    e.set_text(text);
    e.set_custom_minimum_size(Vector2::new(0.0, 34.0));
    e
}

pub fn button(text: &str) -> Gd<Button> {
    let mut b = Button::new_alloc();
    b.set_text(&crate::i18n::tr(text));
    b.set_focus_mode(FocusMode::NONE); // so Space never "clicks" a button
    b.set_custom_minimum_size(Vector2::new(0.0, 32.0));
    b
}

pub fn bar(color: Color) -> Gd<ProgressBar> {
    let mut b = ProgressBar::new_alloc();
    b.set_show_percentage(false);
    b.set_custom_minimum_size(Vector2::new(0.0, 14.0));
    let mut fill = StyleBoxFlat::new_gd();
    fill.set_bg_color(color);
    fill.set_corner_radius_all(3);
    let mut bg = StyleBoxFlat::new_gd();
    bg.set_bg_color(Color::from_rgba(0.0, 0.0, 0.0, 0.5));
    bg.set_corner_radius_all(3);
    b.add_theme_stylebox_override("fill", &fill);
    b.add_theme_stylebox_override("background", &bg);
    b
}

/// Escapes text for a BBCode RichTextLabel.
pub fn escape(s: &str) -> String {
    s.replace('[', "[lb]")
}
