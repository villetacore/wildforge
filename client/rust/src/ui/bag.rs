//! The bag: a fixed grid of slots that stay where the player puts them,
//! plus a paper-doll of the nine equipment slots.
//!
//! Left click picks up or places a stack. Drag rearranges. Right click uses
//! or equips. Shift+right-click drops. Right-click on equipment takes it off.

use std::cell::RefCell;
use std::rc::Rc;

use godot::classes::control::{FocusMode, MouseFilter, SizeFlags};
use godot::classes::texture_rect::{ExpandMode, StretchMode};
use godot::classes::Input;
use godot::classes::{
    Button, CanvasLayer, Control, GridContainer, HBoxContainer, InputEvent, InputEventMouseButton,
    Label, PanelContainer, StyleBoxFlat, Texture2D, TextureRect, VBoxContainer,
};
use godot::global::{Key, MouseButton};
use godot::prelude::*;

use super::icons;
use super::{label, panel, push, UiEvent, UiQueue};
use crate::content::parse_color;
use crate::i18n::tr;
use crate::net::protocol::Stack;
use crate::session::Session;

const COLS: i32 = 6;
const CELL: f32 = 48.0;
pub const SLOTS: [&str; 9] = [
    "head", "amulet", "chest", "weapon", "offhand", "hands", "ring", "legs", "feet",
];
const SLOT_ICONS: [&str; 9] = [
    "helm", "amulet", "chest", "sword", "shield", "hands", "ring", "legs", "feet",
];
/// Paper-doll layout: 3 columns, empty cells are spacers.
const DOLL: [Option<usize>; 15] = [
    None,
    Some(0),
    None, // head
    Some(1),
    Some(2),
    Some(6), // amulet chest ring
    Some(3),
    Some(5),
    Some(4), // weapon hands offhand
    None,
    Some(7),
    None, // legs
    None,
    Some(8),
    None, // feet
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

struct Pointer {
    drag: Option<Drag>,
    held: Option<usize>,
}

fn filled(st: &Stack) -> bool {
    st.qty > 0 && !st.item.is_empty()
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
    icon.set_texture_filter(godot::classes::canvas_item::TextureFilter::LINEAR_WITH_MIPMAPS);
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
    slots_label: Gd<Label>,
    cursor: Gd<TextureRect>,
    shown: u64,
    shown_held: Option<usize>,
    pointer: Rc<RefCell<Pointer>>,
    q: UiQueue,
}

impl Bag {
    pub fn build(layer: &mut Gd<CanvasLayer>, q: &UiQueue, slots: usize) -> Bag {
        let mut root = panel(Vector2::new(280.0, 80.0), Vector2::new(620.0, 0.0), 0.96);
        let mut v = VBoxContainer::new_alloc();
        v.add_theme_constant_override("separation", 8);
        let mut head = HBoxContainer::new_alloc();
        let mut title = label("Inventory", 18);
        title.set_h_size_flags(SizeFlags::EXPAND_FILL);
        head.add_child(&title);
        let mut slots_label = label("", 14);
        slots_label.add_theme_color_override("font_color", Color::from_rgba(0.9, 0.86, 0.75, 0.9));
        head.add_child(&slots_label);
        let mut gold = label("", 15);
        gold.add_theme_color_override("font_color", Color::from_rgb(1.0, 0.84, 0.35));
        head.add_child(&gold);
        v.add_child(&head);

        let pointer = Rc::new(RefCell::new(Pointer {
            drag: None,
            held: None,
        }));
        let mut body = HBoxContainer::new_alloc();
        body.add_theme_constant_override("separation", 18);

        let mut left = VBoxContainer::new_alloc();
        left.add_theme_constant_override("separation", 6);
        let equip_title = label("Equipment", 14);
        left.add_child(&equip_title);
        let mut doll = GridContainer::new_alloc();
        doll.set_columns(3);
        doll.add_theme_constant_override("h_separation", 6);
        doll.add_theme_constant_override("v_separation", 6);
        let mut equip: Vec<Option<Cell>> = (0..SLOTS.len()).map(|_| None).collect();
        for entry in DOLL {
            match entry {
                Some(i) => {
                    let slot = SLOTS[i].to_string();
                    let qc = q.clone();
                    let ptr = pointer.clone();
                    let c = cell(CELL + 8.0, move |button, _at| {
                        if button == MouseButton::RIGHT || button == MouseButton::LEFT {
                            if ptr.borrow().held.is_some() {
                                return;
                            }
                            push(&qc, UiEvent::Unequip(slot.clone()));
                        }
                    });
                    doll.add_child(&c.button);
                    equip[i] = Some(c);
                }
                None => {
                    let mut spacer = Control::new_alloc();
                    spacer.set_custom_minimum_size(Vector2::new(CELL + 8.0, CELL + 8.0));
                    spacer.set_mouse_filter(MouseFilter::IGNORE);
                    doll.add_child(&spacer);
                }
            }
        }
        left.add_child(&doll);
        body.add_child(&left);

        let mut right = VBoxContainer::new_alloc();
        right.add_theme_constant_override("separation", 6);
        let mut hint = label(
            "LMB pick up / place · drag to move · RMB use or equip · Shift+RMB drop",
            12,
        );
        hint.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.6));
        right.add_child(&hint);

        let mut grid = GridContainer::new_alloc();
        grid.set_columns(COLS);
        grid.add_theme_constant_override("h_separation", 4);
        grid.add_theme_constant_override("v_separation", 4);
        let mut cells = Vec::new();
        for i in 0..slots {
            let ptr = pointer.clone();
            let qc = q.clone();
            let mut c = cell(CELL, move |button, at| {
                let shift = Input::singleton().is_physical_key_pressed(Key::SHIFT);
                if button == MouseButton::RIGHT {
                    if shift {
                        push(&qc, UiEvent::DropItem(i as i64));
                    } else {
                        ptr.borrow_mut().held = None;
                        push(&qc, UiEvent::UseItem(i as i64));
                    }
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
        right.add_child(&grid);
        body.add_child(&right);
        v.add_child(&body);
        root.add_child(&v);
        root.set_visible(false);
        layer.add_child(&root);

        let mut cursor = TextureRect::new_alloc();
        cursor.set_expand_mode(ExpandMode::IGNORE_SIZE);
        cursor.set_stretch_mode(StretchMode::KEEP_ASPECT_CENTERED);
        cursor.set_size(Vector2::new(40.0, 40.0));
        cursor.set_mouse_filter(MouseFilter::IGNORE);
        cursor.set_visible(false);
        layer.add_child(&cursor);

        Bag {
            root,
            cells,
            equip: equip
                .into_iter()
                .map(|c| c.expect("paper-doll slot"))
                .collect(),
            gold,
            slots_label,
            cursor,
            shown: u64::MAX,
            shown_held: None,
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
            self.root.set_position(Vector2::new(
                ((view.x - size.x) * 0.5).max(12.0),
                ((view.y - size.y) * 0.5).max(48.0),
            ));
        } else {
            self.clear_held();
        }
    }

    fn clear_held(&mut self) {
        self.pointer.borrow_mut().held = None;
        self.pointer.borrow_mut().drag = None;
        self.cursor.set_visible(false);
    }

    fn fill(c: &mut Cell, st: Option<&Stack>, s: &Session, empty_icon: Option<&str>) {
        match st.filter(|st| filled(st)) {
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
                    None => c.icon.set_texture(Gd::<Texture2D>::null_arg()),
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

    fn slot_at(&self, pos: Vector2) -> Option<usize> {
        self.cells
            .iter()
            .position(|cell| cell.button.get_global_rect().contains_point(pos))
    }

    fn finish_pointer(&mut self, inventory: &[Stack]) {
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
        if drag.moved {
            if let Some(to) = self.slot_at(pos) {
                if to != drag.from {
                    push(&self.q, UiEvent::Swap(drag.from as i64, to as i64));
                    self.pointer.borrow_mut().held = None;
                }
            }
            return;
        }
        let held = self.pointer.borrow().held;
        match held {
            Some(from) if from == drag.from => {
                self.pointer.borrow_mut().held = None;
            }
            Some(from) => {
                push(&self.q, UiEvent::Swap(from as i64, drag.from as i64));
                self.pointer.borrow_mut().held = None;
            }
            None => {
                if inventory.get(drag.from).is_some_and(filled) {
                    self.pointer.borrow_mut().held = Some(drag.from);
                }
            }
        }
    }

    fn refresh_cursor(&mut self, s: &Session) {
        let held = self.pointer.borrow().held;
        let Some(i) = held else {
            self.cursor.set_visible(false);
            return;
        };
        let Some(st) = s.inventory.get(i).filter(|st| filled(st)) else {
            self.pointer.borrow_mut().held = None;
            self.cursor.set_visible(false);
            return;
        };
        if !self.root.is_visible() {
            self.clear_held();
            return;
        }
        self.cursor.set_texture(&icons::icon(st, &s.catalog));
        if let Some(view) = self.root.get_viewport() {
            let mouse = view.get_mouse_position();
            self.cursor.set_position(mouse + Vector2::new(10.0, 10.0));
        }
        self.cursor.set_visible(true);
    }

    pub fn update(&mut self, s: &Session) {
        if self.root.is_visible() {
            self.finish_pointer(&s.inventory);
        } else {
            self.clear_held();
        }
        let used = s.inventory.iter().filter(|st| filled(st)).count();
        self.slots_label.set_text(&format!(
            "{used}/{}",
            s.inventory.len().max(self.cells.len())
        ));
        self.gold
            .set_text(&format!("  {} {}", s.you.gold, tr("Gold")));
        self.refresh_cursor(s);
        let held = self.pointer.borrow().held;
        if s.inv_version == self.shown && held == self.shown_held {
            return;
        }
        self.shown = s.inv_version;
        self.shown_held = held;
        for (i, c) in self.cells.iter_mut().enumerate() {
            Self::fill(c, s.inventory.get(i), s, None);
            if held == Some(i) {
                c.icon.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.35));
            }
        }
        for (i, c) in self.equip.iter_mut().enumerate() {
            Self::fill(c, s.equip.get(SLOTS[i]), s, Some(SLOT_ICONS[i]));
            if !s.equip.contains_key(SLOTS[i]) {
                c.button.set_tooltip_text(&tr(SLOTS[i]));
            }
        }
    }
}
