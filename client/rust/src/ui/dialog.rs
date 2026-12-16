//! The server-driven dialog window: NPC conversations, shops, the smith's
//! forge, enchanting, the contract board and the player's own menus
//! (character, perks, spells, pets, reputation, contracts, appearance).

use godot::classes::control::{FocusMode, SizeFlags};
use godot::classes::text_server::AutowrapMode;
use godot::classes::{
    Button, CanvasLayer, Control, HBoxContainer, Label, LineEdit, PanelContainer, RichTextLabel,
    ScrollContainer, VBoxContainer,
};
use godot::prelude::*;

use super::{button, label, line_edit, panel, push, UiEvent, UiQueue, SCREEN_H};
use crate::content::parse_color;
use crate::i18n::tr;
use crate::net::protocol::{Dialog, DialogOption};

pub struct DialogPanel {
    root: Gd<PanelContainer>,
    title: Gd<Label>,
    sub: Gd<Label>,
    text: Gd<RichTextLabel>,
    options: Gd<VBoxContainer>,
    prompt_row: Gd<HBoxContainer>,
    pub prompt: Gd<LineEdit>,
    pub npc: i64,
    pub menu: String,
    q: UiQueue,
}

impl DialogPanel {
    pub fn build(layer: &mut Gd<CanvasLayer>, q: &UiQueue) -> DialogPanel {
        let mut root = panel(Vector2::new(330.0, 70.0), Vector2::new(560.0, 0.0), 0.95);
        let mut v = VBoxContainer::new_alloc();
        v.add_theme_constant_override("separation", 6);
        let mut head = HBoxContainer::new_alloc();
        let mut titles = VBoxContainer::new_alloc();
        titles.set_h_size_flags(SizeFlags::EXPAND_FILL);
        let title = label("", 20);
        let mut sub = label("", 12);
        sub.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.65));
        titles.add_child(&title);
        titles.add_child(&sub);
        head.add_child(&titles);
        let mut close = button("✕");
        close.set_custom_minimum_size(Vector2::new(34.0, 30.0));
        let qc = q.clone();
        close
            .signals()
            .pressed()
            .connect(move || push(&qc, UiEvent::DialogClose));
        head.add_child(&close);
        v.add_child(&head);

        let mut text = RichTextLabel::new_alloc();
        text.set_use_bbcode(true);
        text.set_fit_content(true);
        text.set_custom_minimum_size(Vector2::new(530.0, 0.0));
        text.add_theme_font_size_override("normal_font_size", 14);
        text.set_focus_mode(FocusMode::NONE);
        text.set_selection_enabled(false);
        let mut text_scroll = ScrollContainer::new_alloc();
        text_scroll.set_custom_minimum_size(Vector2::new(530.0, 40.0));
        text_scroll.add_child(&text);
        v.add_child(&text_scroll);

        let mut scroll = ScrollContainer::new_alloc();
        scroll.set_custom_minimum_size(Vector2::new(530.0, 300.0));
        scroll.set_v_size_flags(SizeFlags::EXPAND_FILL);
        let mut options = VBoxContainer::new_alloc();
        options.set_h_size_flags(SizeFlags::EXPAND_FILL);
        options.add_theme_constant_override("separation", 3);
        scroll.add_child(&options);
        v.add_child(&scroll);

        let mut prompt_row = HBoxContainer::new_alloc();
        let mut prompt = line_edit("", "");
        prompt.set_h_size_flags(SizeFlags::EXPAND_FILL);
        prompt_row.add_child(&prompt);
        let ok = button("OK");
        prompt_row.add_child(&ok);
        prompt_row.set_visible(false);
        v.add_child(&prompt_row);
        let qc = q.clone();
        let pc = prompt.clone();
        ok.signals()
            .pressed()
            .connect(move || push(&qc, UiEvent::DialogSubmit(pc.get_text().to_string())));
        let qc = q.clone();
        prompt
            .signals()
            .text_submitted()
            .connect(move |t: GString| push(&qc, UiEvent::DialogSubmit(t.to_string())));

        root.add_child(&v);
        root.set_visible(false);
        layer.add_child(&root);
        // Keep text area height sensible.
        let _ = SCREEN_H;
        let _ = text_scroll;
        DialogPanel {
            root,
            title,
            sub,
            text,
            options,
            prompt_row,
            prompt,
            npc: 0,
            menu: String::new(),
            q: q.clone(),
        }
    }

    pub fn visible(&self) -> bool {
        self.root.is_visible()
    }

    pub fn prompt_focused(&self) -> bool {
        self.prompt.has_focus()
    }

    pub fn show(&mut self, d: &Dialog) {
        self.npc = d.npc;
        self.menu = d.menu.clone();
        self.title.set_text(&d.title);
        self.sub.set_text(&d.sub);
        self.text.set_text(&d.text);
        let lines = if d.text.is_empty() {
            0
        } else {
            d.text.lines().count().max(1) + d.text.len() / 70
        };
        if let Some(mut sc) = self
            .text
            .get_parent()
            .and_then(|p| p.try_cast::<ScrollContainer>().ok())
        {
            let h = if lines == 0 {
                0.0
            } else {
                (lines as f32 * 18.0 + 4.0).min(150.0)
            };
            sc.set_custom_minimum_size(Vector2::new(500.0, h));
        }
        for mut c in self.options.get_children().iter_shared() {
            c.queue_free();
        }
        for o in &d.options {
            self.options.add_child(&option_row(&self.q, o));
        }
        let has_prompt = !d.prompt.is_empty();
        self.prompt_row.set_visible(has_prompt);
        if has_prompt {
            self.prompt.set_placeholder(&d.prompt);
            self.prompt.clear();
            self.prompt.grab_focus();
        }
        if let Some(mut sc) = self
            .options
            .get_parent()
            .and_then(|p| p.try_cast::<ScrollContainer>().ok())
        {
            let rows = d.options.len().clamp(1, 9) as f32;
            sc.set_custom_minimum_size(Vector2::new(500.0, rows * 34.0));
        }
        self.root.set_visible(true);
        self.root.reset_size();
        let size = self.root.get_size();
        let view = self.root.get_viewport_rect().size;
        self.root.set_position(Vector2::new(
            ((view.x - size.x) * 0.5).max(12.0),
            ((view.y - size.y) * 0.5).max(12.0),
        ));
    }

    pub fn hide(&mut self) {
        self.root.set_visible(false);
        self.npc = 0;
        self.menu.clear();
        self.prompt.release_focus();
    }
}

const SPELL_KEYS: [&str; 6] = ["R", "F", "G", "T", "Z", "X"];

/// Turns a server option into the control that actually matches the action.
/// Attributes get a plus, spells get key buttons, quests get a separate
/// abandon button. Conversation lines stay a single button.
fn option_row(q: &UiQueue, o: &DialogOption) -> Gd<Control> {
    let id = o.id.as_str();
    if let Some(spell) = id.strip_prefix("bind:") {
        return spell_row(q, o, spell);
    }
    if id.starts_with("attr:") {
        return plus_row(q, o);
    }
    if id.starts_with("qabandon:") || id.starts_with("abandon:") {
        return abandon_row(q, o);
    }
    if id.starts_with("perk:") {
        return perk_row(q, o);
    }
    choice_button(q, o, &o.label, true).upcast()
}

fn spell_row(q: &UiQueue, o: &DialogOption, spell: &str) -> Gd<Control> {
    let (bound, name, detail) = spell_parts(&o.label);
    let mut row = HBoxContainer::new_alloc();
    row.add_theme_constant_override("separation", 4);
    let mut title = label(&name, 14);
    if !o.color.is_empty() {
        title.add_theme_color_override("font_color", parse_color(&o.color));
    }
    title.set_h_size_flags(SizeFlags::EXPAND_FILL);
    title.set_tooltip_text(&if detail.is_empty() {
        o.hint.clone()
    } else {
        format!("{detail}\n{}", o.hint)
    });
    row.add_child(&title);
    for (i, key) in SPELL_KEYS.iter().enumerate() {
        let mut b = button(key);
        b.set_custom_minimum_size(Vector2::new(32.0, 28.0));
        if bound == Some(*key) {
            b.add_theme_color_override("font_color", Color::from_rgb(0.95, 0.82, 0.45));
        }
        let id = format!("slot:{spell}:{i}");
        wire(q, &mut b, id);
        row.add_child(&b);
    }
    row.upcast()
}

fn plus_row(q: &UiQueue, o: &DialogOption) -> Gd<Control> {
    let mut row = HBoxContainer::new_alloc();
    let mut name = label(&o.label, 14);
    name.set_h_size_flags(SizeFlags::EXPAND_FILL);
    if !o.hint.is_empty() {
        name.set_tooltip_text(&o.hint);
    }
    row.add_child(&name);
    let mut plus = button("+");
    plus.set_custom_minimum_size(Vector2::new(36.0, 28.0));
    plus.set_disabled(o.disabled);
    plus.set_tooltip_text(&o.hint);
    wire(q, &mut plus, o.id.clone());
    row.add_child(&plus);
    row.upcast()
}

fn abandon_row(q: &UiQueue, o: &DialogOption) -> Gd<Control> {
    let mut row = HBoxContainer::new_alloc();
    row.add_theme_constant_override("separation", 8);
    let mut name = label(&strip_abandon(&o.label), 14);
    name.set_h_size_flags(SizeFlags::EXPAND_FILL);
    name.set_autowrap_mode(AutowrapMode::WORD_SMART);
    if !o.color.is_empty() {
        name.add_theme_color_override("font_color", parse_color(&o.color));
    }
    if !o.hint.is_empty() {
        name.set_tooltip_text(&strip_abandon(&o.hint));
    }
    row.add_child(&name);
    let mut abandon = button(&tr("Abandon"));
    abandon.set_custom_minimum_size(Vector2::new(110.0, 28.0));
    wire(q, &mut abandon, o.id.clone());
    row.add_child(&abandon);
    row.upcast()
}

fn perk_row(q: &UiQueue, o: &DialogOption) -> Gd<Control> {
    let (name, detail) = o.label.split_once(" — ").unwrap_or((o.label.as_str(), ""));
    let mut col = VBoxContainer::new_alloc();
    col.add_theme_constant_override("separation", 0);
    let mut b = choice_button(q, o, name, false);
    b.set_custom_minimum_size(Vector2::new(500.0, 28.0));
    col.add_child(&b);
    if !detail.is_empty() {
        let mut desc = label(detail, 12);
        desc.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.62));
        desc.set_autowrap_mode(AutowrapMode::WORD_SMART);
        col.add_child(&desc);
    }
    col.upcast()
}

fn choice_button(q: &UiQueue, o: &DialogOption, text: &str, wide: bool) -> Gd<Button> {
    let mut b = button("");
    b.set_text(&tr(text));
    b.set_text_alignment(godot::global::HorizontalAlignment::LEFT);
    b.set_autowrap_mode(AutowrapMode::WORD_SMART);
    if wide {
        b.set_custom_minimum_size(Vector2::new(500.0, 30.0));
    }
    if !o.hint.is_empty() {
        b.set_tooltip_text(&o.hint);
    }
    if !o.color.is_empty() {
        let c = parse_color(&o.color);
        b.add_theme_color_override("font_color", c);
        b.add_theme_color_override("font_hover_color", c.lightened(0.3));
    }
    b.set_disabled(o.disabled);
    wire(q, &mut b, o.id.clone());
    b
}

fn wire(q: &UiQueue, button: &mut Gd<Button>, id: String) {
    let qc = q.clone();
    button
        .signals()
        .pressed()
        .connect(move || push(&qc, UiEvent::DialogOption(id.clone())));
}

/// `[R] Firebolt — 12 mana` → bound key, name, the rest.
fn spell_parts(label: &str) -> (Option<&str>, String, String) {
    let (bound, rest) = if label.starts_with('[') {
        label
            .split_once("] ")
            .map(|(key, rest)| (Some(key.trim_start_matches('[')), rest))
            .unwrap_or((None, label))
    } else {
        (None, label)
    };
    let (name, detail) = rest.split_once(" — ").unwrap_or((rest, ""));
    (bound, name.to_string(), detail.to_string())
}

fn strip_abandon(s: &str) -> String {
    s.replace(" (click to abandon)", "")
        .replace("(click to abandon)", "")
}
