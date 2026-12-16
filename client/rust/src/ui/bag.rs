//! The bag: a WoW/Minecraft-style grid of item slots with icons, stack counts
//! and rarity borders, plus a paper-doll of the nine equipment slots.
//!
//! Right-click or double-click uses / equips, Shift+right-click drops,
//! right-click on equipment takes it off. Hover shows the item's tooltip.

use std::cell::RefCell;
use std::rc::Rc;

use godot::classes::control::{FocusMode, MouseFilter, SizeFlags};
use godot::classes::texture_rect::{ExpandMode, StretchMode};
use godot::classes::Input;
use godot::classes::{
    Button, CanvasLayer, GridContainer, HBoxContainer, InputEvent, InputEventMouseButton, Label,
    PanelContainer, StyleBoxFlat, TextureRect, VBoxContainer,
};
use godot::global::MouseButton;
use godot::prelude::*;

use super::icons;
use super::{label, panel, push, UiEvent, UiQueue};
use crate::content::parse_color;
use crate::i18n::tr;
use crate::net::protocol::Stack;
use crate::session::Session;

const COLS: i32 = 6;
const CELL: f32 = 50.0;
pub const SLOTS: [&str; 9] = [
    "head", "amulet", "chest", "weapon", "offhand", "hands", "ring", "legs", "feet",
];
const SLOT_ICONS: [&str; 9] = [
    "helm", "amulet", "chest", "sword", "shield", "hands", "ring", "legs", "feet",
];

struct Cell {
    button: Gd<Button>,
    icon: Gd<TextureRect>,
    count: Gd<Label>,
}

struct Drag {
    from: usize,
    origin: Vector2,
    moved: bool,
}

/// Shared with the slot signals so a drag can finish on the next frame,
/// after the mouse button is released, possibly over a different slot.
struct Pointer {
    drag: Option<Drag>,
}

fn frame(border: Color, width: i32, bg: Color) -> Gd<StyleBoxFlat> {
    let mut s = StyleBoxFlat::new_gd();
    s.set_bg_color(bg);
    s.set_border_color(border);
    s.set_border_width_all(width);
    s.set_corner_radius_all(3);
    s
}

fn cell(size: f32, on_press: impl Fn(MouseButton, Vector2) + 'static) -> Cell {
    let mut button = Button::new_alloc();
    button.set_custom_minimum_size(Vector2::new(size, size));
    button.set_focus_mode(FocusMode::NONE);
    let normal = frame(
        Color::from_rgba(0.35, 0.27, 0.17, 0.9),
        1,
        Color::from_rgba(0.04, 0.035, 0.03, 0.8),
    );
    button.add_theme_stylebox_override("normal", &normal);
    button.add_theme_stylebox_override(
        "hover",
        &frame(
            Color::from_rgb(0.95, 0.78, 0.45),
            2,
            Color::from_rgba(0.12, 0.09, 0.06, 0.9),
        ),
    );
    button.add_theme_stylebox_override(
        "pressed",
        &frame(
            Color::from_rgb(1.0, 0.9, 0.6),
            2,
            Color::from_rgba(0.2, 0.14, 0.08, 0.95),
        ),
    );
    let mut icon = TextureRect::new_alloc();
    icon.set_expand_mode(ExpandMode::IGNORE_SIZE);
    icon.set_stretch_mode(StretchMode::KEEP_ASPECT_CENTERED);
    icon.set_position(Vector2::new(4.0, 4.0));
    icon.set_size(Vector2::new(size - 8.0, size - 8.0));
    icon.set_mouse_filter(MouseFilter::IGNORE);
    button.add_child(&icon);
    let mut count = Label::new_alloc();
    count.add_theme_font_size_override("font_size", 12);
    count.add_theme_constant_override("outline_size", 4);
    count.add_theme_color_override("font_outline_color", Color::from_rgb(0.0, 0.0, 0.0));
    count.set_position(Vector2::new(2.0, size - 18.0));
    count.set_size(Vector2::new(size - 5.0, 16.0));
    count.set_horizontal_alignment(godot::global::HorizontalAlignment::RIGHT);
    count.set_mouse_filter(MouseFilter::IGNORE);
    button.add_child(&count);
    let source = button.clone();
    button
        .signals()
        .gui_input()
        .connect(move |ev: Gd<InputEvent>| {
            let Ok(mb) = ev.try_cast::<InputEventMouseButton>() else {
                return;
            };
            if mb.is_pressed() {
                let at = source
                    .get_viewport()
                    .map(|viewport| viewport.get_mouse_position())
                    .unwrap_or(Vector2::ZERO);
                on_press(mb.get_button_index(), at);
            }
        });
    Cell {
        button,
        icon,
        count,
    }
}

pub struct Bag {
    pub root: Gd<PanelContainer>,
    cells: Vec<Cell>,
    equip: Vec<Cell>,
    gold: Gd<Label>,
    shown: u64,
    pointer: Rc<RefCell<Pointer>>,
    q: UiQueue,
}

impl Bag {
    pub fn build(layer: &mut Gd<CanvasLayer>, q: &UiQueue, slots: usize) -> Bag {
        let width = COLS as f32 * (CELL + 4.0) + 3.0 * (CELL + 12.0) + 52.0;
        let mut root = panel(
            Vector2::new(1280.0 - width - 16.0, 214.0),
            Vector2::new(width, 0.0),
            0.94,
        );
        let mut v = VBoxContainer::new_alloc();
        v.add_theme_constant_override("separation", 6);
        let mut head = HBoxContainer::new_alloc();
        let mut title = label("Inventory", 16);
        title.set_h_size_flags(SizeFlags::EXPAND_FILL);
        head.add_child(&title);
        let mut gold = label("", 15);
        gold.add_theme_color_override("font_color", Color::from_rgb(1.0, 0.84, 0.35));
        head.add_child(&gold);
        v.add_child(&head);

        // Paper-doll: three rows of three slots.
        let mut doll = GridContainer::new_alloc();
        doll.set_columns(3);
        doll.add_theme_constant_override("h_separation", 6);
        doll.add_theme_constant_override("v_separation", 4);
        let pointer = Rc::new(RefCell::new(Pointer { drag: None }));
        let mut equip = Vec::new();
        for slot in SLOTS {
            let s = slot.to_string();
            let qc = q.clone();
            let c = cell(CELL + 6.0, move |button, _at| {
                if button == MouseButton::LEFT {
                    push(&qc, UiEvent::Unequip(s.clone()));
                }
            });
            doll.add_child(&c.button);
            equip.push(c);
        }
        // Paper-doll on the left, bag grid on the right.
        let mut body = HBoxContainer::new_alloc();
        body.add_theme_constant_override("separation", 16);
        body.add_child(&doll);

        let mut hint = label(
            "Left click uses or equips. Drag to rearrange 1–9. Right click drops.",
            12,
        );
        hint.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.55));
        v.add_child(&hint);

        let mut grid = GridContainer::new_alloc();
        grid.set_columns(COLS);
        grid.add_theme_constant_override("h_separation", 4);
        grid.add_theme_constant_override("v_separation", 4);
        let mut cells = Vec::new();
        for i in 0..slots {
            let ptr = pointer.clone();
            let qc = q.clone();
            let mut c = cell(CELL, move |button, at| {
                if button == MouseButton::RIGHT {
                    push(&qc, UiEvent::DropItem(i as i64));
                    return;
                }
                if button == MouseButton::LEFT {
                    ptr.borrow_mut().drag = Some(Drag {
                        from: i,
                        origin: at,
                        moved: false,
                    });
                }
            });
            if i < 9 {
                let mut key = Label::new_alloc();
                key.set_text(&(i + 1).to_string());
                key.add_theme_font_size_override("font_size", 11);
                key.set_position(Vector2::new(3.0, 0.0));
                key.set_mouse_filter(MouseFilter::IGNORE);
                key.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.55));
                c.button.add_child(&key);
            }
            grid.add_child(&c.button);
            cells.push(c);
        }
        body.add_child(&grid);
        v.add_child(&body);
        root.add_child(&v);
        root.set_visible(false);
        layer.add_child(&root);
        Bag {
            root,
            cells,
            equip,
            gold,
            shown: u64::MAX,
            pointer,
            q: q.clone(),
        }
    }

    pub fn visible(&self) -> bool {
        self.root.is_visible()
    }

    pub fn toggle(&mut self) {
        let v = !self.root.is_visible();
        self.root.set_visible(v);
        if v {
            self.root.reset_size();
            let size = self.root.get_size();
            let view = self.root.get_viewport_rect().size;
            self.root
                .set_position(Vector2::new((view.x - size.x - 16.0).max(12.0), 214.0));
        }
    }

    fn fill(c: &mut Cell, st: Option<&Stack>, s: &Session, empty_icon: Option<&str>) {
        match st {
            Some(st) => {
                c.icon.set_texture(&icons::icon(st, &s.catalog));
                c.icon.set_modulate(Color::WHITE);
                c.count.set_text(&if st.qty > 1 {
                    st.qty.to_string()
                } else {
                    String::new()
                });
                let (name, lines, border) = match &st.g {
                    Some(g) => (g.name.clone(), g.lines.join("\n"), parse_color(&g.color)),
                    None => {
                        let desc = s
                            .catalog
                            .item(&st.item)
                            .map(|d| tr(&d.desc))
                            .unwrap_or_default();
                        (
                            s.stack_name(st),
                            desc,
                            Color::from_rgba(0.35, 0.27, 0.17, 0.9),
                        )
                    }
                };
                c.button.add_theme_stylebox_override(
                    "normal",
                    &frame(
                        border,
                        if st.g.is_some() { 2 } else { 1 },
                        Color::from_rgba(0.04, 0.035, 0.03, 0.85),
                    ),
                );
                c.button.set_tooltip_text(&format!("{name}\n{lines}"));
            }
            None => {
                match empty_icon {
                    Some(k) => {
                        c.icon
                            .set_texture(&icons::icon_of(k, Color::from_rgb(0.5, 0.5, 0.5)));
                        c.icon.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.18));
                    }
                    None => c
                        .icon
                        .set_texture(Gd::<godot::classes::Texture2D>::null_arg()),
                }
                c.count.set_text("");
                c.button.add_theme_stylebox_override(
                    "normal",
                    &frame(
                        Color::from_rgba(0.35, 0.27, 0.17, 0.9),
                        1,
                        Color::from_rgba(0.04, 0.035, 0.03, 0.8),
                    ),
                );
                c.button.set_tooltip_text("");
            }
        }
    }

    /// A left click uses the item. A drag onto another slot swaps them,
    /// which is how keys 1–9 get the items you want.
    fn finish_drag(&mut self, filled: usize) {
        if self.pointer.borrow().drag.is_none() {
            return;
        }
        let pos = self
            .root
            .get_viewport()
            .map(|viewport| viewport.get_mouse_position())
            .unwrap_or(Vector2::ZERO);
        if Input::singleton().is_mouse_button_pressed(MouseButton::LEFT) {
            let mut ptr = self.pointer.borrow_mut();
            if let Some(drag) = ptr.drag.as_mut() {
                if pos.distance_to(drag.origin) > 6.0 {
                    drag.moved = true;
                }
            }
            return;
        }
        let Some(drag) = self.pointer.borrow_mut().drag.take() else {
            return;
        };
        if drag.from >= filled {
            return;
        }
        if drag.moved {
            if let Some(to) = self
                .cells
                .iter()
                .position(|cell| cell.button.get_global_rect().contains_point(pos))
            {
                if to != drag.from && to < filled {
                    push(&self.q, UiEvent::Swap(drag.from as i64, to as i64));
                }
            }
        } else {
            push(&self.q, UiEvent::UseItem(drag.from as i64));
        }
    }

    pub fn update(&mut self, s: &Session) {
        self.finish_drag(s.inventory.len());
        self.gold
            .set_text(&format!("{} {}", s.you.gold, tr("Gold")));
        if s.inv_version == self.shown {
            return;
        }
        self.shown = s.inv_version;
        for (i, c) in self.cells.iter_mut().enumerate() {
            Self::fill(c, s.inventory.get(i), s, None);
        }
        for (i, c) in self.equip.iter_mut().enumerate() {
            Self::fill(c, s.equip.get(SLOTS[i]), s, Some(SLOT_ICONS[i]));
            if !s.equip.contains_key(SLOTS[i]) {
                c.button.set_tooltip_text(&tr(SLOTS[i]));
            }
        }
    }
}
