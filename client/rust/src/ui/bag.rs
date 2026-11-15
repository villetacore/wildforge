//! The bag: a WoW/Minecraft-style grid of item slots with icons, stack counts
//! and rarity borders, plus a paper-doll of the nine equipment slots.
//!
//! Right-click or double-click uses / equips, Shift+right-click drops,
//! right-click on equipment takes it off. Hover shows the item's tooltip.

use godot::classes::control::{FocusMode, MouseFilter, SizeFlags};
use godot::classes::texture_rect::{ExpandMode, StretchMode};
use godot::classes::{
    Button, CanvasLayer, GridContainer, HBoxContainer, InputEvent, InputEventMouseButton, Label,
    PanelContainer, StyleBoxFlat, TextureRect, VBoxContainer,
};
use godot::global::MouseButton;
use godot::prelude::*;

use super::icons;
use super::{button, label, panel, push, UiEvent, UiQueue, SCREEN_H, SCREEN_W};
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

fn frame(border: Color, width: i32, bg: Color) -> Gd<StyleBoxFlat> {
    let mut s = StyleBoxFlat::new_gd();
    s.set_bg_color(bg);
    s.set_border_color(border);
    s.set_border_width_all(width);
    s.set_corner_radius_all(3);
    s
}

fn cell(q: &UiQueue, size: f32, on_click: impl Fn(&UiQueue, bool, bool) + 'static) -> Cell {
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
    let qc = q.clone();
    button
        .signals()
        .gui_input()
        .connect(move |ev: Gd<InputEvent>| {
            let Ok(mb) = ev.try_cast::<InputEventMouseButton>() else {
                return;
            };
            if !mb.is_pressed() {
                return;
            }
            let right = mb.get_button_index() == MouseButton::RIGHT;
            let double = mb.get_button_index() == MouseButton::LEFT && mb.is_double_click();
            if right || double {
                on_click(&qc, mb.is_shift_pressed() && right, true);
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
}

impl Bag {
    pub fn build(layer: &mut Gd<CanvasLayer>, q: &UiQueue, slots: usize) -> Bag {
        let width = COLS as f32 * (CELL + 4.0) + 3.0 * (CELL + 12.0) + 52.0;
        let mut root = panel(
            Vector2::new(SCREEN_W - width - 12.0, 120.0),
            Vector2::new(width, 0.0),
            0.92,
        );
        let mut v = VBoxContainer::new_alloc();
        v.add_theme_constant_override("separation", 6);
        let mut head = HBoxContainer::new_alloc();
        let mut title = label("Inventory", 20);
        title.add_theme_font_override("font", &super::theme::serif());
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
        let mut equip = Vec::new();
        for (i, slot) in SLOTS.iter().enumerate() {
            let s = slot.to_string();
            let c = cell(q, CELL + 6.0, move |q, _drop, _| {
                push(q, UiEvent::Unequip(s.clone()))
            });
            doll.add_child(&c.button);
            equip.push(c);
            let _ = i;
        }
        // Paper-doll on the left, bag grid on the right.
        let mut body = HBoxContainer::new_alloc();
        body.add_theme_constant_override("separation", 16);
        body.add_child(&doll);

        let mut hint = label("RMB / double-click: use · Shift+RMB: drop", 11);
        hint.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.55));
        v.add_child(&hint);

        let mut grid = GridContainer::new_alloc();
        grid.set_columns(COLS);
        grid.add_theme_constant_override("h_separation", 4);
        grid.add_theme_constant_override("v_separation", 4);
        let mut cells = Vec::new();
        for i in 0..slots {
            let c = cell(q, CELL, move |q, drop, _| {
                push(
                    q,
                    if drop {
                        UiEvent::DropItem(i as i64)
                    } else {
                        UiEvent::UseItem(i as i64)
                    },
                )
            });
            grid.add_child(&c.button);
            cells.push(c);
        }
        body.add_child(&grid);
        v.add_child(&body);

        let mut row1 = HBoxContainer::new_alloc();
        let mut row2 = HBoxContainer::new_alloc();
        for (i, (text, ev)) in [
            ("Craft C", 0usize),
            ("Hero K", 1),
            ("Spells B", 2),
            ("Pets H", 3),
            ("Rep J", 4),
            ("Jobs L", 5),
        ]
        .into_iter()
        .enumerate()
        {
            let mut b = button(text);
            b.set_h_size_flags(SizeFlags::EXPAND_FILL);
            b.add_theme_font_size_override("font_size", 12);
            let qc = q.clone();
            b.signals().pressed().connect(move || {
                push(
                    &qc,
                    match ev {
                        0 => UiEvent::ToggleCrafting,
                        1 => UiEvent::Menu("char"),
                        2 => UiEvent::Menu("spells"),
                        3 => UiEvent::Menu("pets"),
                        4 => UiEvent::Menu("rep"),
                        _ => UiEvent::Menu("journal"),
                    },
                )
            });
            if i < 3 {
                row1.add_child(&b)
            } else {
                row2.add_child(&b)
            }
        }
        v.add_child(&row1);
        v.add_child(&row2);
        root.add_child(&v);
        root.set_visible(false);
        layer.add_child(&root);
        let _ = SCREEN_H;
        Bag {
            root,
            cells,
            equip,
            gold,
            shown: u64::MAX,
        }
    }

    pub fn visible(&self) -> bool {
        self.root.is_visible()
    }

    pub fn toggle(&mut self) {
        let v = !self.root.is_visible();
        self.root.set_visible(v);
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

    pub fn update(&mut self, s: &Session) {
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
