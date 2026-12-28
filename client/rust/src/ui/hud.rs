//! In-game HUD: character frame, target frame, minimap and world map, spell
//! bar, item bar, inventory with equipment, and chat.

use godot::classes::control::{FocusMode, LayoutPreset, MouseFilter, SizeFlags};
use godot::classes::text_server::AutowrapMode;
use godot::classes::texture_rect::ExpandMode;
use godot::classes::{
    Button, CanvasLayer, ColorRect, Control, HBoxContainer, ImageTexture, Label, LineEdit,
    PanelContainer, ProgressBar, RichTextLabel, TextureRect, VBoxContainer,
};
use godot::prelude::*;

use super::{bar, button, label, line_edit, panel, pin, push, UiEvent, UiQueue};
use crate::content::{parse_color, ContentLibrary};
use crate::i18n::tr;
use crate::net::protocol::Mark;
use crate::session::Session;

const MINIMAP: f32 = 168.0;
const MINIMAP_SPAN: f32 = 140.0; // tiles shown across the minimap
const BIGMAP: f32 = 600.0;
const SPELL_KEYS: [&str; 6] = ["R", "F", "G", "T", "Z", "X"];

pub struct Hud {
    pub layer: Gd<CanvasLayer>,
    name: Gd<Label>,
    hp_label: Gd<Label>,
    hp: Gd<ProgressBar>,
    mana_label: Gd<Label>,
    mana: Gd<ProgressBar>,
    stamina_label: Gd<Label>,
    stamina: Gd<ProgressBar>,
    mood: Gd<Label>,
    combo: Gd<Label>,
    xp: Gd<ProgressBar>,
    points: Gd<Label>,
    statuses: Gd<RichTextLabel>,
    zone: Gd<Label>,
    clock: Gd<Label>,
    target_panel: Gd<PanelContainer>,
    target_name: Gd<Label>,
    target_hp: Gd<ProgressBar>,
    minimap: Gd<TextureRect>,
    minimap_tex: Option<Gd<ImageTexture>>,
    marker: Gd<ColorRect>,
    mark_dots: Vec<Gd<ColorRect>>,
    shown_marks: Vec<Mark>,
    bigmap: Gd<PanelContainer>,
    bigmap_rect: Gd<TextureRect>,
    bigmap_marker: Gd<ColorRect>,
    bigmap_dots: Vec<Gd<Control>>,
    pub bag: super::bag::Bag,
    tracker: Gd<RichTextLabel>,
    shown_quests: Vec<crate::net::protocol::QuestView>,
    event: Gd<Label>,
    shown_waystones: Vec<usize>,
    slots: Vec<Gd<Button>>,
    spell_buttons: Vec<Gd<Button>>,
    shown_version: u64,
    chat_log: Gd<RichTextLabel>,
    pub chat_input: Gd<LineEdit>,
    interact: Gd<Label>,
    death: Gd<PanelContainer>,
    death_text: Gd<Label>,
    death_t: f32,
    shown_hints: Vec<String>,
}

fn small_bar(color: Color, h: f32) -> Gd<ProgressBar> {
    let mut b = bar(color);
    b.set_custom_minimum_size(Vector2::new(0.0, h));
    b
}

impl Hud {
    pub fn build(q: &UiQueue, minimap_tex: Option<Gd<ImageTexture>>) -> Hud {
        let mut layer = CanvasLayer::new_alloc();

        // Character plate, top left: who you are, then the three resources.
        let mut p = panel(Vector2::new(12.0, 12.0), Vector2::new(312.0, 0.0), 0.78);
        let mut v = VBoxContainer::new_alloc();
        v.add_theme_constant_override("separation", 3);
        let mut name = label("", 16);
        name.set_autowrap_mode(AutowrapMode::WORD);
        let mut zone = label("", 12);
        zone.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.62));
        zone.set_autowrap_mode(AutowrapMode::WORD);
        let hp_label = meter_readout();
        let mut hp = small_bar(Color::from_rgb(0.75, 0.22, 0.2), 14.0);
        hp.set_tooltip_text(&tr("Health"));
        let mana_label = meter_readout();
        let mut mana = small_bar(Color::from_rgb(0.25, 0.42, 0.78), 10.0);
        mana.set_tooltip_text(&tr("Mana"));
        let stamina_label = meter_readout();
        let mut stamina = small_bar(Color::from_rgb(0.78, 0.64, 0.28), 8.0);
        stamina.set_tooltip_text(&tr("Stamina"));
        let mut mood = label("", 12);
        mood.set_modulate(Color::from_rgba(0.92, 0.78, 0.55, 0.95));
        let xp = small_bar(Color::from_rgb(0.55, 0.42, 0.78), 3.0);
        let mut points = label("", 12);
        points.set_modulate(Color::from_rgba(0.95, 0.82, 0.45, 0.95));
        points.set_visible(false);
        let mut statuses = RichTextLabel::new_alloc();
        statuses.set_use_bbcode(true);
        statuses.set_fit_content(true);
        statuses.set_scroll_active(false);
        statuses.add_theme_font_size_override("normal_font_size", 12);
        statuses.set_mouse_filter(MouseFilter::IGNORE);
        v.add_child(&name);
        v.add_child(&zone);
        v.add_child(&meter_row(hp.clone(), hp_label.clone()));
        v.add_child(&meter_row(mana.clone(), mana_label.clone()));
        v.add_child(&meter_row(stamina.clone(), stamina_label.clone()));
        v.add_child(&mood);
        v.add_child(&xp);
        v.add_child(&points);
        v.add_child(&statuses);
        p.add_child(&v);
        layer.add_child(&p);

        // Target frame, top centre. Hidden until something is selected.
        let mut target_panel = panel(Vector2::ZERO, Vector2::ZERO, 0.78);
        pin(
            &mut target_panel.clone().upcast(),
            LayoutPreset::CENTER_TOP,
            -150.0,
            12.0,
            150.0,
            78.0,
        );
        let mut tv = VBoxContainer::new_alloc();
        let mut target_name = label("", 14);
        target_name.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        let target_hp = small_bar(Color::from_rgb(0.85, 0.22, 0.18), 14.0);
        tv.add_child(&target_name);
        tv.add_child(&target_hp);
        target_panel.add_child(&tv);
        target_panel.set_visible(false);
        layer.add_child(&target_panel);

        // Minimap, top right. Square: the map itself is square.
        let mut mm_panel = panel(Vector2::ZERO, Vector2::ZERO, 0.78);
        pin(
            &mut mm_panel.clone().upcast(),
            LayoutPreset::TOP_RIGHT,
            -MINIMAP - 28.0,
            12.0,
            -12.0,
            12.0 + MINIMAP + 40.0,
        );
        let mut clip = Control::new_alloc();
        clip.set_custom_minimum_size(Vector2::new(MINIMAP, MINIMAP));
        clip.set_clip_contents(true);
        let mut minimap = TextureRect::new_alloc();
        minimap.set_expand_mode(ExpandMode::IGNORE_SIZE);
        minimap.set_texture_filter(godot::classes::canvas_item::TextureFilter::NEAREST);
        if let Some(t) = &minimap_tex {
            minimap.set_texture(t);
        }
        clip.add_child(&minimap);
        let mut marker = ColorRect::new_alloc();
        marker.set_color(Color::from_rgb(1.0, 0.95, 0.3));
        marker.set_size(Vector2::new(7.0, 7.0));
        marker.set_position(Vector2::new(MINIMAP / 2.0 - 3.5, MINIMAP / 2.0 - 3.5));
        clip.add_child(&marker);
        let mut map_col = VBoxContainer::new_alloc();
        map_col.add_theme_constant_override("separation", 2);
        map_col.add_child(&clip);
        let mut clock = label("", 12);
        clock.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        map_col.add_child(&clock);
        mm_panel.add_child(&map_col);
        layer.add_child(&mm_panel);

        // World map (M), centred.
        let mut bigmap = panel(Vector2::ZERO, Vector2::ZERO, 0.94);
        let map_half = (BIGMAP + 16.0) / 2.0;
        pin(
            &mut bigmap.clone().upcast(),
            LayoutPreset::CENTER,
            -map_half,
            -map_half,
            map_half,
            map_half,
        );
        let mut big_inner = Control::new_alloc();
        big_inner.set_custom_minimum_size(Vector2::new(BIGMAP, BIGMAP));
        let mut bigmap_rect = TextureRect::new_alloc();
        bigmap_rect.set_expand_mode(ExpandMode::IGNORE_SIZE);
        bigmap_rect.set_size(Vector2::new(BIGMAP, BIGMAP));
        if let Some(t) = &minimap_tex {
            bigmap_rect.set_texture(t);
        }
        big_inner.add_child(&bigmap_rect);
        let mut bigmap_marker = ColorRect::new_alloc();
        bigmap_marker.set_color(Color::from_rgb(1.0, 0.95, 0.3));
        bigmap_marker.set_size(Vector2::new(8.0, 8.0));
        big_inner.add_child(&bigmap_marker);
        bigmap.add_child(&big_inner);
        bigmap.set_visible(false);
        layer.add_child(&bigmap);

        // Quests sit under the minimap, in the same column.
        let mut tracker = RichTextLabel::new_alloc();
        tracker.set_use_bbcode(true);
        tracker.set_scroll_active(false);
        tracker.add_theme_font_size_override("normal_font_size", 13);
        tracker.add_theme_font_size_override("bold_font_size", 13);
        tracker.add_theme_constant_override("outline_size", 4);
        tracker
            .add_theme_color_override("font_outline_color", Color::from_rgba(0.0, 0.0, 0.0, 0.8));
        tracker.set_mouse_filter(MouseFilter::IGNORE);
        tracker.set_focus_mode(FocusMode::NONE);
        pin(
            &mut tracker.clone().upcast(),
            LayoutPreset::TOP_RIGHT,
            -260.0,
            MINIMAP + 56.0,
            -14.0,
            MINIMAP + 250.0,
        );
        layer.add_child(&tracker);

        // A world event, just left of the minimap, one line.
        let mut event = label("", 14);
        event.set_horizontal_alignment(godot::global::HorizontalAlignment::RIGHT);
        event.add_theme_constant_override("outline_size", 4);
        event.add_theme_color_override("font_outline_color", Color::from_rgba(0.0, 0.0, 0.0, 0.85));
        event.add_theme_color_override("font_color", Color::from_rgb(0.95, 0.55, 0.42));
        event.set_mouse_filter(MouseFilter::IGNORE);
        pin(
            &mut event.clone().upcast(),
            LayoutPreset::TOP_RIGHT,
            -MINIMAP - 280.0,
            16.0,
            -MINIMAP - 36.0,
            40.0,
        );
        layer.add_child(&event);

        // The bag (I): grid inventory with icons and the equipment paper-doll.
        let bag = super::bag::Bag::build(&mut layer, q, 36);

        // Combo count, just above the action bar. Empty unless a chain is going.
        let mut combo = label("", 18);
        combo.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        combo.add_theme_constant_override("outline_size", 4);
        combo.add_theme_color_override("font_outline_color", Color::from_rgba(0.0, 0.0, 0.0, 0.85));
        combo.set_mouse_filter(MouseFilter::IGNORE);
        pin(
            &mut combo.clone().upcast(),
            LayoutPreset::CENTER_BOTTOM,
            -40.0,
            -132.0,
            40.0,
            -108.0,
        );
        layer.add_child(&combo);

        // Shown only while something in front of you can be used with E.
        let mut interact = label("", 16);
        interact.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        interact.add_theme_constant_override("outline_size", 4);
        interact
            .add_theme_color_override("font_outline_color", Color::from_rgba(0.0, 0.0, 0.0, 0.85));
        interact.set_mouse_filter(MouseFilter::IGNORE);
        pin(
            &mut interact.clone().upcast(),
            LayoutPreset::CENTER_BOTTOM,
            -180.0,
            -168.0,
            180.0,
            -140.0,
        );
        layer.add_child(&interact);

        let mut death = panel(Vector2::ZERO, Vector2::ZERO, 0.92);
        pin(
            &mut death.clone().upcast(),
            LayoutPreset::CENTER,
            -210.0,
            -70.0,
            210.0,
            70.0,
        );
        let mut death_col = VBoxContainer::new_alloc();
        death_col.add_theme_constant_override("separation", 8);
        let mut death_title = label("You fell", 22);
        death_title.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        death_title.add_theme_color_override("font_color", Color::from_rgb(0.95, 0.42, 0.36));
        let mut death_text = label("", 14);
        death_text.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        death_text.set_autowrap_mode(AutowrapMode::WORD);
        let mut death_hint = label("Press Esc to continue", 12);
        death_hint.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        death_hint.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.7));
        death_col.add_child(&death_title);
        death_col.add_child(&death_text);
        death_col.add_child(&death_hint);
        death.add_child(&death_col);
        death.set_visible(false);
        layer.add_child(&death);

        // Chat is text over the world. The input line appears only while typing.
        let mut chat_log = RichTextLabel::new_alloc();
        chat_log.set_use_bbcode(true);
        chat_log.set_scroll_follow(true);
        chat_log.add_theme_font_size_override("normal_font_size", 13);
        chat_log.add_theme_constant_override("outline_size", 4);
        chat_log
            .add_theme_color_override("font_outline_color", Color::from_rgba(0.0, 0.0, 0.0, 0.85));
        chat_log.set_focus_mode(FocusMode::NONE);
        chat_log.set_mouse_filter(MouseFilter::IGNORE);
        pin(
            &mut chat_log.clone().upcast(),
            LayoutPreset::BOTTOM_LEFT,
            14.0,
            -156.0,
            400.0,
            -44.0,
        );
        layer.add_child(&chat_log);
        let mut chat_input = line_edit("Message", "");
        chat_input.set_tooltip_text("/who   /stats   /help   /stuck");
        chat_input.set_visible(false);
        pin(
            &mut chat_input.clone().upcast(),
            LayoutPreset::BOTTOM_LEFT,
            14.0,
            -40.0,
            400.0,
            -8.0,
        );
        layer.add_child(&chat_input);

        // Spells, then the nine item keys, centred on the bottom edge.
        let mut bars = panel(Vector2::ZERO, Vector2::ZERO, 0.82);
        pin(
            &mut bars.clone().upcast(),
            LayoutPreset::CENTER_BOTTOM,
            -330.0,
            -104.0,
            330.0,
            -8.0,
        );
        let mut bv = VBoxContainer::new_alloc();
        bv.add_theme_constant_override("separation", 4);
        let mut spell_row = HBoxContainer::new_alloc();
        spell_row.set_alignment(godot::classes::box_container::AlignmentMode::CENTER);
        spell_row.add_theme_constant_override("separation", 4);
        let mut spell_buttons = Vec::new();
        for i in 0..6 {
            let mut b = button(SPELL_KEYS[i]);
            b.set_custom_minimum_size(Vector2::new(100.0, 32.0));
            b.add_theme_font_size_override("font_size", 12);
            b.set_clip_text(true);
            b.set_text_alignment(godot::global::HorizontalAlignment::LEFT);
            let qc = q.clone();
            b.signals()
                .pressed()
                .connect(move || push(&qc, UiEvent::Cast(i)));
            spell_row.add_child(&b);
            spell_buttons.push(b);
        }
        bv.add_child(&spell_row);
        let mut row = HBoxContainer::new_alloc();
        row.set_alignment(godot::classes::box_container::AlignmentMode::CENTER);
        row.add_theme_constant_override("separation", 4);
        let mut slots = Vec::new();
        for i in 0..9 {
            let mut slot = button(&(i + 1).to_string());
            slot.set_custom_minimum_size(Vector2::new(44.0, 36.0));
            slot.add_theme_font_size_override("font_size", 11);
            slot.add_theme_constant_override("icon_max_width", 26);
            slot.set_icon_alignment(godot::global::HorizontalAlignment::CENTER);
            let qc = q.clone();
            slot.signals()
                .pressed()
                .connect(move || push(&qc, UiEvent::UseItem(i)));
            row.add_child(&slot);
            slots.push(slot);
        }
        bv.add_child(&row);
        bars.add_child(&bv);
        layer.add_child(&bars);
        // The bag opens over the corner widgets, so it has to be drawn last.
        let bag_node = bag.root.clone().upcast::<Node>();
        let last = layer.get_child_count() - 1;
        layer.move_child(&bag_node, last);

        let qc = q.clone();
        chat_input
            .signals()
            .text_submitted()
            .connect(move |t: GString| push(&qc, UiEvent::Chat(t.to_string())));

        Hud {
            layer,
            name,
            hp_label,
            hp,
            mana_label,
            mana,
            stamina_label,
            stamina,
            mood,
            combo,
            xp,
            points,
            statuses,
            zone,
            clock,
            target_panel,
            target_name,
            target_hp,
            minimap,
            minimap_tex,
            marker,
            mark_dots: Vec::new(),
            shown_marks: Vec::new(),
            bigmap,
            bigmap_rect,
            bigmap_marker,
            bigmap_dots: Vec::new(),
            bag,
            tracker,
            shown_quests: Vec::new(),
            event,
            shown_waystones: Vec::new(),
            slots,
            spell_buttons,
            shown_version: u64::MAX,
            chat_log,
            chat_input,
            interact,
            death,
            death_text,
            death_t: 0.0,
            shown_hints: Vec::new(),
        }
    }

    pub fn chat_line(&mut self, bbcode: &str) {
        self.chat_log.append_text(&format!("{bbcode}\n"));
    }

    pub fn chat_focused(&self) -> bool {
        self.chat_input.has_focus()
    }

    /// Shows the chat line and focuses it. Enter does this.
    pub fn open_chat(&mut self) {
        self.chat_input.set_visible(true);
        self.chat_input.grab_focus();
    }

    /// Hides the chat line. The draft stays for the next time it opens.
    pub fn dismiss_chat(&mut self) {
        self.chat_input.release_focus();
        self.chat_input.set_visible(false);
    }

    pub fn finish_chat(&mut self) {
        self.chat_input.clear();
        self.dismiss_chat();
    }

    /// Windows that need a free mouse cursor.
    pub fn cursor_wanted(&self) -> bool {
        self.bag.visible() || self.bigmap.is_visible()
    }

    pub fn toggle_inventory(&mut self) {
        self.bag.toggle();
    }

    pub fn toggle_map(&mut self) {
        let v = !self.bigmap.is_visible();
        self.bigmap.set_visible(v);
    }

    pub fn close_map(&mut self) -> bool {
        let was = self.bigmap.is_visible();
        self.bigmap.set_visible(false);
        was
    }

    pub fn close_bag(&mut self) -> bool {
        let was = self.bag.visible();
        if was {
            self.bag.toggle();
        }
        was
    }

    pub fn show_death(&mut self, lost_gold: i32) {
        self.death_text.set_text(&format!(
            "{} {lost_gold} {}",
            tr("You died and lost"),
            tr("gold. Respawned in Velhrad.")
        ));
        self.death.set_visible(true);
        self.death_t = 5.0;
    }

    pub fn death_visible(&self) -> bool {
        self.death.is_visible()
    }

    pub fn hide_death(&mut self) {
        self.death.set_visible(false);
        self.death_t = 0.0;
    }

    /// Shows the target frame for an enemy (name, hp).
    pub fn set_target(&mut self, target: Option<(String, f32, f32, Color)>) {
        match target {
            Some((name, hp, max, color)) => {
                self.target_panel.set_visible(true);
                self.target_name.set_text(&name);
                self.target_name
                    .add_theme_color_override("font_color", color);
                self.target_hp.set_max(max.max(1.0) as f64);
                self.target_hp.set_value(hp as f64);
            }
            None => self.target_panel.set_visible(false),
        }
    }

    fn update_marks(&mut self, s: &Session) {
        if s.you.marks == self.shown_marks && s.you.waystones == self.shown_waystones {
            return;
        }
        self.shown_waystones = s.you.waystones.clone();
        for mut d in self.mark_dots.drain(..) {
            d.queue_free();
        }
        for mut d in self.bigmap_dots.drain(..) {
            d.queue_free();
        }
        let n = s.size.max(1) as f32;
        for m in &s.you.marks {
            let mut dot = ColorRect::new_alloc();
            dot.set_color(parse_color(&m.color));
            dot.set_size(Vector2::new(6.0, 6.0));
            dot.set_mouse_filter(MouseFilter::IGNORE);
            dot.set_tooltip_text(&m.label);
            self.minimap.add_child(&dot);
            self.mark_dots.push(dot);
            let mut big = ColorRect::new_alloc();
            big.set_color(parse_color(&m.color));
            big.set_size(Vector2::new(9.0, 9.0));
            big.set_position(Vector2::new(m.x / n * BIGMAP - 4.5, m.y / n * BIGMAP - 4.5));
            big.set_tooltip_text(&m.label);
            self.bigmap_rect.add_child(&big);
            let mut text = label(&tr(&m.label), 10);
            text.set_position(Vector2::new(m.x / n * BIGMAP + 6.0, m.y / n * BIGMAP - 7.0));
            text.add_theme_constant_override("outline_size", 4);
            text.add_theme_color_override("font_outline_color", Color::from_rgb(0.0, 0.0, 0.0));
            text.set_mouse_filter(MouseFilter::IGNORE);
            self.bigmap_rect.add_child(&text);
            self.bigmap_dots.push(big.upcast());
            self.bigmap_dots.push(text.upcast());
        }
        // Points of interest and waystones on the world map.
        for p in &s.pois {
            let (glyph, color) = match p.kind.as_str() {
                "farm" | "lodge" | "hermit" | "witch_hut" | "nomads" => ("⌂", "#e8d8a8"),
                "bandit_camp" | "cult_camp" => ("✕", "#ff7a5a"),
                "ruins" => ("▲", "#c8c0b0"),
                "shrine" => ("✦", "#ffe8a0"),
                "mine" | "cave" => ("●", "#c8a878"),
                "rift" => ("◎", "#c88aff"),
                _ => ("•", "#ffffff"),
            };
            let mut g = label(glyph, 11);
            g.set_position(Vector2::new(p.x / n * BIGMAP - 4.0, p.y / n * BIGMAP - 9.0));
            g.add_theme_color_override("font_color", parse_color(color));
            g.add_theme_constant_override("outline_size", 4);
            g.add_theme_color_override("font_outline_color", Color::from_rgb(0.0, 0.0, 0.0));
            g.set_tooltip_text(&tr(&p.name));
            self.bigmap_rect.add_child(&g);
            self.bigmap_dots.push(g.upcast());
            if p.dungeon >= 0 {
                let mut t = label(&tr(&p.name), 9);
                t.set_position(Vector2::new(p.x / n * BIGMAP + 7.0, p.y / n * BIGMAP - 7.0));
                t.add_theme_color_override("font_color", parse_color(color));
                t.add_theme_constant_override("outline_size", 4);
                t.add_theme_color_override("font_outline_color", Color::from_rgb(0.0, 0.0, 0.0));
                t.set_mouse_filter(MouseFilter::IGNORE);
                self.bigmap_rect.add_child(&t);
                self.bigmap_dots.push(t.upcast());
            }
        }
        for (i, w) in s.waystones.iter().enumerate() {
            let known = s.you.waystones.contains(&i);
            let mut g = label("◆", 12);
            g.set_position(Vector2::new(w.x / n * BIGMAP - 4.0, w.y / n * BIGMAP - 9.0));
            g.add_theme_color_override(
                "font_color",
                if known {
                    Color::from_rgb(0.45, 0.8, 1.0)
                } else {
                    Color::from_rgba(0.5, 0.6, 0.7, 0.55)
                },
            );
            g.add_theme_constant_override("outline_size", 4);
            g.add_theme_color_override("font_outline_color", Color::from_rgb(0.0, 0.0, 0.0));
            g.set_tooltip_text(&format!("{} · {}", tr("Waystone"), tr(&w.name)));
            self.bigmap_rect.add_child(&g);
            self.bigmap_dots.push(g.upcast());
        }
        // Town names on the world map.
        for t in &s.towns {
            let mut text = label(&tr(&t.name), 13);
            text.set_position(Vector2::new(
                t.x / n * BIGMAP - 30.0,
                t.y / n * BIGMAP - 8.0,
            ));
            text.add_theme_constant_override("outline_size", 6);
            text.add_theme_color_override("font_outline_color", Color::from_rgb(0.0, 0.0, 0.0));
            text.set_mouse_filter(MouseFilter::IGNORE);
            self.bigmap_rect.add_child(&text);
            self.bigmap_dots.push(text.upcast());
        }
        self.shown_marks = s.you.marks.clone();
    }

    fn update_tracker(&mut self, s: &Session) {
        let you = &s.you;
        match you.events.first() {
            Some(e) => {
                let t = e.t.max(0.0) as i32;
                self.event
                    .set_text(&format!("{}  {}:{:02}", tr(&e.name), t / 60, t % 60));
            }
            None => self.event.set_text(""),
        }
        if you.quests == self.shown_quests && you.hints == self.shown_hints {
            return;
        }
        self.shown_quests = you.quests.clone();
        self.shown_hints = you.hints.clone();
        let mut text = String::new();
        for hint in &you.hints {
            text.push_str(&format!("[color=#ffe08a]{}[/color]\n", bb(&tr(hint))));
        }
        for q in you.quests.iter().take(5) {
            let color = if q.story { "#ffb040" } else { "#ffd870" };
            let progress = if q.progress.is_empty() {
                String::new()
            } else {
                format!("  [color=#ffffff]{}[/color]", q.progress)
            };
            text.push_str(&format!(
                "[b][color={color}]{}[/color][/b]\n[color=#d9d3c7]{}[/color]{progress}\n",
                bb(&tr(&q.title)),
                bb(&tr(&q.step))
            ));
        }
        if you.quests.len() > 5 {
            text.push_str(&format!("[color=#a09880]+{}[/color]", you.quests.len() - 5));
        }
        self.tracker.set_text(&text);
    }

    /// Refreshes all widgets from the latest server state.
    pub fn update(
        &mut self,
        s: &Session,
        lib: &ContentLibrary,
        yaw: f32,
        talking: bool,
        delta: f32,
    ) {
        if self.death_t > 0.0 {
            self.death_t -= delta;
            if self.death_t <= 0.0 {
                self.hide_death();
            }
        }
        let you = &s.you;
        let title = if you.title.is_empty() {
            String::new()
        } else {
            format!("  <{}>", you.title)
        };
        self.name.set_text(&format!(
            "{}   {} {}{}",
            s.my_name,
            tr("Level"),
            you.level,
            title
        ));
        self.hp_label.set_text(&format!(
            "{} / {}",
            you.hp.round() as i32,
            you.max_hp.round() as i32
        ));
        self.hp.set_max(you.max_hp.max(1.0) as f64);
        self.hp.set_value(you.hp as f64);
        self.mana_label.set_text(&format!(
            "{} / {}",
            you.mana.round() as i32,
            you.max_mana.round() as i32
        ));
        self.mana.set_max(you.max_mana.max(1.0) as f64);
        self.mana.set_value(you.mana as f64);
        self.stamina_label.set_text(&format!(
            "{} / {}",
            you.stamina.max(0.0).round() as i32,
            you.max_stamina.round() as i32
        ));
        self.stamina.set_max(you.max_stamina.max(1.0) as f64);
        self.stamina.set_value(you.stamina.max(0.0) as f64);
        self.mood
            .set_text(&format!("{}  {}", tr("Mood"), you.mood.round() as i32));
        self.combo.set_text(&if you.combo >= 2 {
            format!("×{}", you.combo)
        } else {
            String::new()
        });
        self.xp.set_max(you.xp_next.max(1) as f64);
        self.xp.set_value(you.xp as f64);
        self.xp
            .set_tooltip_text(&format!("{} {} / {}", tr("XP"), you.xp, you.xp_next));
        let mut spend = Vec::new();
        if you.stat_points > 0 {
            spend.push(format!("{} {}", you.stat_points, tr("attribute points")));
        }
        if you.perk_points > 0 {
            spend.push(format!("{} {}", you.perk_points, tr("perk points")));
        }
        self.points.set_visible(!spend.is_empty());
        self.points.set_text(&if spend.is_empty() {
            String::new()
        } else {
            format!("{} — {}", spend.join(" · "), tr("Press K to spend"))
        });
        let st: Vec<String> = you
            .statuses
            .iter()
            .map(|x| {
                let t = if x.t > 0.0 {
                    format!(" {}s", x.t as i32)
                } else {
                    String::new()
                };
                format!("[color={}]■ {}{}[/color]", x.color, x.name, t)
            })
            .collect();
        self.statuses.set_text(&st.join("   "));
        self.statuses.set_visible(!st.is_empty());
        self.zone.set_text(&you.zone);
        self.interact.set_text(&if talking {
            String::new()
        } else {
            nearest_npc(s)
                .map(|name| format!("E    {name}"))
                .unwrap_or_default()
        });
        let hours = (you.tod * 24.0) as i32;
        let mins = ((you.tod * 24.0 - hours as f32) * 60.0) as i32;
        self.clock.set_text(&format!("{hours:02}:{mins:02}"));

        // Minimap follows the player, centred.
        let n = s.size.max(1) as f32;
        let scale = MINIMAP / MINIMAP_SPAN;
        self.minimap.set_size(Vector2::new(n * scale, n * scale));
        self.minimap.set_position(Vector2::new(
            MINIMAP / 2.0 - you.x * scale,
            MINIMAP / 2.0 - you.y * scale,
        ));
        self.marker.set_rotation(-yaw);
        self.update_marks(s);
        for (dot, m) in self.mark_dots.iter_mut().zip(s.you.marks.iter()) {
            dot.set_position(Vector2::new(m.x * scale - 3.0, m.y * scale - 3.0));
        }
        if self.bigmap.is_visible() {
            self.bigmap_marker.set_position(Vector2::new(
                you.x / n * BIGMAP - 4.0,
                you.y / n * BIGMAP - 4.0,
            ));
        }
        let _ = &self.minimap_tex;

        // Spell bar.
        for (i, b) in self.spell_buttons.iter_mut().enumerate() {
            match you.spells.get(i).filter(|sp| !sp.id.is_empty()) {
                Some(sp) => {
                    let cd = if sp.cd > 0.05 {
                        format!(" {:.1}", sp.cd)
                    } else {
                        String::new()
                    };
                    b.set_text(&format!("{}  {}{}", SPELL_KEYS[i], sp.name, cd));
                    let ready = sp.cd <= 0.05 && you.mana >= sp.mana;
                    let c = parse_color(&sp.color);
                    b.add_theme_color_override(
                        "font_color",
                        if ready { c } else { c.darkened(0.55) },
                    );
                    b.set_tooltip_text(&format!("{} — {} {}", sp.name, sp.mana, tr("mana")));
                }
                None => {
                    b.set_text(SPELL_KEYS[i]);
                    b.add_theme_color_override("font_color", Color::from_rgba(1.0, 1.0, 1.0, 0.35));
                }
            }
        }

        if s.inv_version != self.shown_version {
            self.shown_version = s.inv_version;
            for (i, slot) in self.slots.iter_mut().enumerate() {
                match s
                    .inventory
                    .get(i)
                    .filter(|st| st.qty > 0 && !st.item.is_empty())
                {
                    Some(st) => {
                        slot.set_button_icon(&super::icons::icon(st, &s.catalog));
                        let qty = if st.qty > 1 {
                            format!(" ×{}", st.qty)
                        } else {
                            String::new()
                        };
                        slot.set_tooltip_text(&format!("{}{}", s.stack_name(st), qty));
                    }
                    None => {
                        slot.set_button_icon(Gd::<godot::classes::Texture2D>::null_arg());
                        slot.set_tooltip_text("");
                    }
                }
            }
        }
        self.bag.update(s);
        self.update_tracker(s);
        let _ = lib;
    }
}

/// Escapes BBCode brackets in server text.
fn bb(s: &str) -> String {
    s.replace('[', "[lb]")
}

fn nearest_npc(s: &Session) -> Option<String> {
    let mut best: Option<(f32, String)> = None;
    for npc in &s.npcs {
        let distance = (npc.x - s.you.x).hypot(npc.y - s.you.y);
        if distance <= 2.6 && best.as_ref().is_none_or(|found| distance < found.0) {
            best = Some((distance, tr(&npc.name)));
        }
    }
    best.map(|(_, name)| name)
}

fn meter_readout() -> Gd<Label> {
    let mut l = label("", 12);
    l.set_custom_minimum_size(Vector2::new(72.0, 0.0));
    l.set_horizontal_alignment(godot::global::HorizontalAlignment::RIGHT);
    l
}

fn meter_row(bar: Gd<ProgressBar>, readout: Gd<Label>) -> Gd<HBoxContainer> {
    let mut row = HBoxContainer::new_alloc();
    row.add_theme_constant_override("separation", 6);
    let mut bar = bar;
    bar.set_h_size_flags(SizeFlags::EXPAND_FILL);
    row.add_child(&bar);
    row.add_child(&readout);
    row
}
