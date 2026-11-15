//! In-game HUD: character frame, target frame, minimap and world map, spell
//! bar, item bar, inventory with equipment, and chat.

use godot::classes::control::{FocusMode, MouseFilter, SizeFlags};
use godot::classes::text_server::AutowrapMode;
use godot::classes::texture_rect::ExpandMode;
use godot::classes::{
    Button, CanvasLayer, ColorRect, Control, HBoxContainer, ImageTexture, Label, LineEdit,
    PanelContainer, ProgressBar, RichTextLabel, StyleBoxFlat, TextureRect, VBoxContainer,
};
use godot::prelude::*;

use super::{bar, button, label, line_edit, panel, push, UiEvent, UiQueue, SCREEN_H, SCREEN_W};
use crate::content::{parse_color, ContentLibrary};
use crate::i18n::tr;
use crate::net::protocol::Mark;
use crate::session::Session;

const MINIMAP: f32 = 190.0;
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
    stamina: Gd<ProgressBar>,
    combo: Gd<Label>,
    xp: Gd<ProgressBar>,
    mood: Gd<ProgressBar>,
    stats: Gd<Label>,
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
}

fn small_bar(color: Color, h: f32) -> Gd<ProgressBar> {
    let mut b = bar(color);
    b.set_custom_minimum_size(Vector2::new(0.0, h));
    b
}

impl Hud {
    pub fn build(q: &UiQueue, minimap_tex: Option<Gd<ImageTexture>>) -> Hud {
        let mut layer = CanvasLayer::new_alloc();

        // Character frame, top left.
        let mut p = panel(Vector2::new(10.0, 10.0), Vector2::new(320.0, 0.0), 0.8);
        let mut v = VBoxContainer::new_alloc();
        v.add_theme_constant_override("separation", 2);
        let name = label("", 18);
        let hp_label = label("", 12);
        let hp = small_bar(Color::from_rgb(0.82, 0.18, 0.18), 16.0);
        let mana_label = label("", 12);
        let mana = small_bar(Color::from_rgb(0.22, 0.42, 0.9), 12.0);
        let stamina = small_bar(Color::from_rgb(0.86, 0.74, 0.28), 8.0);
        let xp = small_bar(Color::from_rgb(0.6, 0.38, 0.9), 6.0);
        let mood = small_bar(Color::from_rgb(1.0, 0.55, 0.75), 5.0);
        let mut stats = label("", 12);
        stats.set_autowrap_mode(AutowrapMode::WORD);
        let mut statuses = RichTextLabel::new_alloc();
        statuses.set_use_bbcode(true);
        statuses.set_fit_content(true);
        statuses.set_scroll_active(false);
        statuses.add_theme_font_size_override("normal_font_size", 11);
        statuses.set_mouse_filter(MouseFilter::IGNORE);
        for c in [
            name.clone().upcast::<Control>(),
            hp_label.clone().upcast(),
            hp.clone().upcast(),
            mana_label.clone().upcast(),
            mana.clone().upcast(),
            stamina.clone().upcast(),
            xp.clone().upcast(),
            mood.clone().upcast(),
            stats.clone().upcast(),
            statuses.clone().upcast(),
        ] {
            v.add_child(&c);
        }
        p.add_child(&v);
        layer.add_child(&p);

        // Zone name and target frame, top centre.
        let mut zone = label("", 20);
        zone.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        zone.set_position(Vector2::new(SCREEN_W / 2.0 - 250.0, 8.0));
        zone.set_size(Vector2::new(500.0, 28.0));
        zone.add_theme_constant_override("outline_size", 6);
        zone.add_theme_color_override("font_outline_color", Color::from_rgb(0.0, 0.0, 0.0));
        zone.set_mouse_filter(MouseFilter::IGNORE);
        layer.add_child(&zone);
        let mut target_panel = panel(
            Vector2::new(SCREEN_W / 2.0 - 160.0, 40.0),
            Vector2::new(320.0, 0.0),
            0.8,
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

        // Minimap, top right.
        let mut mm_panel = panel(
            Vector2::new(SCREEN_W - MINIMAP - 22.0, 10.0),
            Vector2::new(MINIMAP + 12.0, MINIMAP + 12.0),
            0.75,
        );
        let mut mm_style = StyleBoxFlat::new_gd();
        mm_style.set_bg_color(Color::from_rgba(0.0, 0.0, 0.0, 0.6));
        mm_style.set_content_margin_all(6.0);
        mm_style.set_corner_radius_all(MINIMAP as i32 / 2 + 6);
        mm_style.set_border_width_all(3);
        mm_style.set_border_color(Color::from_rgb(0.67, 0.49, 0.26));
        mm_panel.add_theme_stylebox_override("panel", &mm_style);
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
        mm_panel.add_child(&clip);
        layer.add_child(&mm_panel);
        let mut clock = label("", 12);
        clock.set_position(Vector2::new(SCREEN_W - MINIMAP - 18.0, MINIMAP + 26.0));
        clock.set_size(Vector2::new(MINIMAP, 18.0));
        clock.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        layer.add_child(&clock);

        // World map (M).
        let mut bigmap = panel(
            Vector2::new(
                SCREEN_W / 2.0 - BIGMAP / 2.0 - 8.0,
                SCREEN_H / 2.0 - BIGMAP / 2.0 - 8.0,
            ),
            Vector2::new(BIGMAP + 16.0, BIGMAP + 16.0),
            0.95,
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

        // Quest tracker under the minimap.
        let mut tracker = RichTextLabel::new_alloc();
        tracker.set_use_bbcode(true);
        tracker.set_fit_content(true);
        tracker.set_position(Vector2::new(SCREEN_W - 312.0, MINIMAP + 50.0));
        tracker.set_size(Vector2::new(300.0, 0.0));
        tracker.add_theme_font_size_override("normal_font_size", 12);
        tracker.add_theme_font_size_override("bold_font_size", 13);
        tracker.add_theme_constant_override("outline_size", 5);
        tracker
            .add_theme_color_override("font_outline_color", Color::from_rgba(0.0, 0.0, 0.0, 0.9));
        tracker.set_mouse_filter(MouseFilter::IGNORE);
        tracker.set_focus_mode(FocusMode::NONE);
        layer.add_child(&tracker);

        // World event banner, left of the minimap.
        let mut event = label("", 15);
        event.set_position(Vector2::new(SCREEN_W - MINIMAP - 372.0, 14.0));
        event.set_size(Vector2::new(340.0, 40.0));
        event.set_horizontal_alignment(godot::global::HorizontalAlignment::RIGHT);
        event.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD);
        event.add_theme_constant_override("outline_size", 7);
        event.add_theme_color_override("font_outline_color", Color::from_rgb(0.0, 0.0, 0.0));
        event.add_theme_color_override("font_color", Color::from_rgb(1.0, 0.45, 0.35));
        event.set_mouse_filter(MouseFilter::IGNORE);
        layer.add_child(&event);

        // The bag (I): grid inventory with icons and the equipment paper-doll.
        let bag = super::bag::Bag::build(&mut layer, q, 36);

        // Combo counter, right of centre.
        let mut combo = label("", 34);
        combo.set_position(Vector2::new(SCREEN_W / 2.0 + 120.0, SCREEN_H / 2.0 - 60.0));
        combo.add_theme_constant_override("outline_size", 8);
        combo.add_theme_color_override("font_outline_color", Color::from_rgb(0.0, 0.0, 0.0));
        combo.set_mouse_filter(MouseFilter::IGNORE);
        layer.add_child(&combo);

        // Chat, bottom left.
        let mut cp = panel(
            Vector2::new(10.0, SCREEN_H - 230.0),
            Vector2::new(420.0, 220.0),
            0.6,
        );
        let mut cv = VBoxContainer::new_alloc();
        let mut chat_log = RichTextLabel::new_alloc();
        chat_log.set_use_bbcode(true);
        chat_log.set_scroll_follow(true);
        chat_log.set_v_size_flags(SizeFlags::EXPAND_FILL);
        chat_log.add_theme_font_size_override("normal_font_size", 12);
        chat_log.set_focus_mode(FocusMode::NONE);
        cv.add_child(&chat_log);
        let chat_input = line_edit("Enter to chat  (/who /stats /help /stuck)", "");
        cv.add_child(&chat_input);
        cp.add_child(&cv);
        layer.add_child(&cp);

        // Action bars, bottom centre: spells above items.
        let mut bars = panel(Vector2::new(442.0, SCREEN_H - 118.0), Vector2::ZERO, 0.88);
        let mut bv = VBoxContainer::new_alloc();
        let mut spell_row = HBoxContainer::new_alloc();
        let mut spell_buttons = Vec::new();
        for i in 0..6 {
            let mut b = button(SPELL_KEYS[i]);
            b.set_custom_minimum_size(Vector2::new(88.0, 40.0));
            b.add_theme_font_size_override("font_size", 11);
            b.set_clip_text(true);
            let qc = q.clone();
            b.signals()
                .pressed()
                .connect(move || push(&qc, UiEvent::Cast(i)));
            spell_row.add_child(&b);
            spell_buttons.push(b);
        }
        bv.add_child(&spell_row);
        let mut row = HBoxContainer::new_alloc();
        let mut slots = Vec::new();
        for i in 0..9 {
            let mut slot = button(&(i + 1).to_string());
            slot.set_custom_minimum_size(Vector2::new(56.0, 36.0));
            slot.add_theme_constant_override("icon_max_width", 30);
            slot.set_icon_alignment(godot::global::HorizontalAlignment::CENTER);
            slot.set_disabled(true);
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

        let mut help = label("LMB light · RMB heavy · Q block/parry · Alt dodge · Space jump · Shift sprint · Tab lock · R F G T Z X spells · E interact · V potion · Ctrl cursor · I bag · M map", 11);
        help.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.7));
        help.set_position(Vector2::new(442.0, SCREEN_H - 20.0));
        help.set_mouse_filter(MouseFilter::IGNORE);
        layer.add_child(&help);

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
            stamina,
            combo,
            xp,
            mood,
            stats,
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
        }
    }

    pub fn chat_line(&mut self, bbcode: &str) {
        self.chat_log.append_text(&format!("{bbcode}\n"));
    }

    pub fn chat_focused(&self) -> bool {
        self.chat_input.has_focus()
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
                let icon = match e.kind.as_str() {
                    "bloodmoon" => "☾",
                    "goblin" => "$",
                    "rift" => "◎",
                    _ => "⚔",
                };
                let t = e.t.max(0.0) as i32;
                self.event.set_text(&format!(
                    "{icon} {}  ·  {}:{:02}",
                    tr(&e.name),
                    t / 60,
                    t % 60
                ));
            }
            None => self.event.set_text(""),
        }
        if you.quests == self.shown_quests {
            return;
        }
        self.shown_quests = you.quests.clone();
        let mut text = String::new();
        for q in you.quests.iter().take(5) {
            let color = if q.story { "#ffb040" } else { "#ffd870" };
            let progress = if q.progress.is_empty() {
                String::new()
            } else {
                format!("  [color=#ffffff]{}[/color]", q.progress)
            };
            text.push_str(&format!(
                "[b][color={color}]{}{}[/color][/b]\n[color=#e8e0d0]• {}[/color]{progress}\n",
                if q.story { "◆ " } else { "" },
                bb(&tr(&q.title)),
                bb(&tr(&q.step))
            ));
        }
        if you.quests.len() > 5 {
            text.push_str(&format!(
                "[color=#a09880]+{} {}[/color]",
                you.quests.len() - 5,
                tr("more in the journal (L)")
            ));
        }
        self.tracker.set_text(&text);
    }

    /// Refreshes all widgets from the latest server state.
    pub fn update(&mut self, s: &Session, lib: &ContentLibrary, yaw: f32) {
        let you = &s.you;
        let title = if you.title.is_empty() {
            String::new()
        } else {
            format!("  <{}>", you.title)
        };
        self.name.set_text(&format!(
            "{}  ·  {} {}{}",
            s.my_name,
            tr("Level"),
            you.level,
            title
        ));
        self.hp_label
            .set_text(&format!("{} {} / {}", tr("Health"), you.hp, you.max_hp));
        self.hp.set_max(you.max_hp.max(1.0) as f64);
        self.hp.set_value(you.hp as f64);
        self.mana_label.set_text(&format!(
            "{} {} / {}   ·   {} {} / {}",
            tr("Mana"),
            you.mana,
            you.max_mana,
            tr("XP"),
            you.xp,
            you.xp_next
        ));
        self.mana.set_max(you.max_mana.max(1.0) as f64);
        self.mana.set_value(you.mana as f64);
        self.stamina.set_max(you.max_stamina.max(1.0) as f64);
        self.stamina.set_value(you.stamina.max(0.0) as f64);
        self.combo.set_text(&if you.combo >= 2 {
            format!("{} {}", you.combo, tr("HIT COMBO"))
        } else {
            String::new()
        });
        self.xp.set_max(you.xp_next.max(1) as f64);
        self.xp.set_value(you.xp as f64);
        self.mood.set_max(100.0);
        self.mood.set_value(you.mood as f64);
        let points = if you.stat_points + you.perk_points > 0 {
            format!(
                "\n★ {} {}{} {}",
                you.stat_points,
                tr("attribute / "),
                you.perk_points,
                tr("perk points — press K")
            )
        } else {
            String::new()
        };
        self.stats.set_text(&format!(
            "{} {}  {} {}  {} {}  {} {}%  {} {}\n{} {}  {} {}  {} {}{}",
            tr("ATK"),
            you.attack,
            tr("DEF"),
            you.defense,
            tr("SP"),
            you.sp,
            tr("Crit"),
            you.crit,
            tr("Mood"),
            you.mood as i32,
            tr("Gold"),
            you.gold,
            tr("Kills"),
            you.kills,
            tr("Online"),
            you.online,
            points
        ));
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
        self.zone.set_text(&you.zone);
        let hours = (you.tod * 24.0) as i32;
        let mins = ((you.tod * 24.0 - hours as f32) * 60.0) as i32;
        let phase = if (0.25..0.75).contains(&you.tod) {
            "☀"
        } else {
            "☾"
        };
        self.clock
            .set_text(&format!("{phase} {hours:02}:{mins:02}"));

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
                    b.set_text(&format!("{} {}{}", SPELL_KEYS[i], sp.name, cd));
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
                match s.inventory.get(i) {
                    Some(st) => {
                        slot.set_disabled(false);
                        slot.set_button_icon(&super::icons::icon(st, &s.catalog));
                        let qty = if st.qty > 1 {
                            format!(" ×{}", st.qty)
                        } else {
                            String::new()
                        };
                        slot.set_tooltip_text(&format!("{}  {}{}", i + 1, s.stack_name(st), qty));
                    }
                    None => {
                        slot.set_disabled(true);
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
