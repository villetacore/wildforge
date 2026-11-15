//! Title screen: a slowly drifting view of Velhrad at night, the game title,
//! Play / Settings / Quit, the login form and the settings window.

use godot::classes::control::{LayoutPreset, MouseFilter, SizeFlags};
use godot::classes::text_server::AutowrapMode;
use godot::classes::texture_rect::{ExpandMode, StretchMode};
use godot::classes::{
    CanvasLayer, ColorRect, Label, LineEdit, PanelContainer, TextureRect, VBoxContainer,
};
use godot::global::HorizontalAlignment;
use godot::prelude::*;

use super::settings::SettingsPanel;
use super::theme::{serif, GOLD};
use super::{button, label, line_edit, panel, push, UiEvent, UiQueue, SCREEN_H, SCREEN_W};
use crate::content::ContentLibrary;
use crate::settings::Settings;

pub struct LoginUi {
    pub layer: Gd<CanvasLayer>,
    pub server: Gd<LineEdit>,
    pub username: Gd<LineEdit>,
    pub password: Gd<LineEdit>,
    status: Gd<Label>,
    bg: Gd<TextureRect>,
    main: Gd<VBoxContainer>,
    form: Gd<PanelContainer>,
    pub settings: SettingsPanel,
    t: f32,
}

impl LoginUi {
    pub fn build(q: &UiQueue, lib: &ContentLibrary, s: &Settings) -> LoginUi {
        let mut layer = CanvasLayer::new_alloc();
        layer.set_layer(5);
        let mut base = ColorRect::new_alloc();
        base.set_color(Color::from_rgb(0.02, 0.025, 0.04));
        base.set_size(Vector2::new(SCREEN_W, SCREEN_H));
        layer.add_child(&base);

        // Background: Velhrad at night, slowly drifting (Ken Burns).
        let mut bg = TextureRect::new_alloc();
        bg.set_expand_mode(ExpandMode::IGNORE_SIZE);
        bg.set_stretch_mode(StretchMode::KEEP_ASPECT_COVERED);
        bg.set_size(Vector2::new(SCREEN_W * 1.15, SCREEN_H * 1.15));
        if let Some(t) = lib.ui_texture("menu") {
            bg.set_texture(&t);
        }
        bg.set_mouse_filter(MouseFilter::IGNORE);
        layer.add_child(&bg);
        // Darken the left side where the menu sits.
        let mut shade = ColorRect::new_alloc();
        shade.set_color(Color::from_rgba(0.0, 0.0, 0.0, 0.55));
        shade.set_size(Vector2::new(470.0, SCREEN_H));
        shade.set_mouse_filter(MouseFilter::IGNORE);
        layer.add_child(&shade);
        let mut bar = ColorRect::new_alloc();
        bar.set_color(Color::from_rgba(0.95, 0.78, 0.45, 0.55));
        bar.set_position(Vector2::new(470.0, 0.0));
        bar.set_size(Vector2::new(2.0, SCREEN_H));
        bar.set_mouse_filter(MouseFilter::IGNORE);
        layer.add_child(&bar);

        // Title and main buttons.
        let mut main = VBoxContainer::new_alloc();
        main.set_position(Vector2::new(64.0, 120.0));
        main.set_size(Vector2::new(340.0, 0.0));
        main.add_theme_constant_override("separation", 14);
        main.set_theme(&super::theme::theme());
        let mut title = Label::new_alloc();
        title.set_text("WILDFORGE");
        title.add_theme_font_override("font", &serif());
        title.add_theme_font_size_override("font_size", 64);
        title.add_theme_color_override("font_color", GOLD);
        title.add_theme_constant_override("outline_size", 10);
        title.add_theme_color_override("font_outline_color", Color::from_rgba(0.0, 0.0, 0.0, 0.85));
        main.add_child(&title);
        let mut sub = label("A world above. Secrets below.", 17);
        sub.add_theme_color_override("font_color", Color::from_rgba(0.93, 0.89, 0.8, 0.8));
        main.add_child(&sub);
        let mut gap = Label::new_alloc();
        gap.set_custom_minimum_size(Vector2::new(0.0, 40.0));
        main.add_child(&gap);
        for (text, ev) in [("Play", 0), ("Settings", 1), ("Quit", 2)] {
            let mut b = button(text);
            b.set_custom_minimum_size(Vector2::new(300.0, 52.0));
            b.add_theme_font_size_override("font_size", 22);
            b.set_text_alignment(HorizontalAlignment::LEFT);
            let qc = q.clone();
            b.signals().pressed().connect(move || {
                push(
                    &qc,
                    match ev {
                        0 => UiEvent::MenuPlay,
                        1 => UiEvent::MenuSettings,
                        _ => UiEvent::Quit,
                    },
                )
            });
            main.add_child(&b);
        }
        layer.add_child(&main);
        let mut foot = label("v0.5 · villetacore · CC0 models by Kay Lousberg", 11);
        foot.set_position(Vector2::new(64.0, SCREEN_H - 34.0));
        foot.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.5));
        layer.add_child(&foot);

        // Login form, right of the divider.
        let mut form = panel(
            Vector2::new(SCREEN_W - 480.0, 150.0),
            Vector2::new(400.0, 0.0),
            0.92,
        );
        let mut v = VBoxContainer::new_alloc();
        v.add_theme_constant_override("separation", 8);
        let mut ft = label("Play", 26);
        ft.add_theme_font_override("font", &serif());
        v.add_child(&ft);
        v.add_child(&label("Server", 13));
        let server = line_edit("ws://host:7777/ws", &s.server);
        v.add_child(&server);
        v.add_child(&label("Username", 13));
        let username = line_edit("3-16 letters, digits or _", &s.username);
        v.add_child(&username);
        v.add_child(&label("Password", 13));
        let mut password = line_edit("at least 4 characters", "");
        password.set_secret(true);
        v.add_child(&password);
        let mut login = button("Log in");
        login.set_custom_minimum_size(Vector2::new(0.0, 42.0));
        login.add_theme_font_size_override("font_size", 18);
        let register = button("Create account");
        let back = button("Back.");
        v.add_child(&login);
        v.add_child(&register);
        v.add_child(&back);
        let mut status = label("", 14);
        status.set_autowrap_mode(AutowrapMode::WORD);
        status.set_custom_minimum_size(Vector2::new(0.0, 40.0));
        status.set_h_size_flags(SizeFlags::EXPAND_FILL);
        v.add_child(&status);
        form.add_child(&v);
        form.set_visible(false);
        layer.add_child(&form);

        let settings =
            SettingsPanel::build(&mut layer, q, s, Vector2::new(SCREEN_W - 500.0, 130.0));

        let qc = q.clone();
        login
            .signals()
            .pressed()
            .connect(move || push(&qc, UiEvent::Login));
        let qc = q.clone();
        register
            .signals()
            .pressed()
            .connect(move || push(&qc, UiEvent::Register));
        let qc = q.clone();
        back.signals()
            .pressed()
            .connect(move || push(&qc, UiEvent::MenuBack));
        let qc = q.clone();
        password
            .signals()
            .text_submitted()
            .connect(move |_t: GString| push(&qc, UiEvent::Login));
        let _ = LayoutPreset::FULL_RECT;

        LoginUi {
            layer,
            server,
            username,
            password,
            status,
            bg,
            main,
            form,
            settings,
            t: 0.0,
        }
    }

    pub fn show_form(&mut self) {
        self.settings.show(false);
        self.form.set_visible(true);
        let mut field = if self.username.get_text().is_empty() {
            self.username.clone()
        } else {
            self.password.clone()
        };
        // Focus on the next frame, once the panel is laid out.
        field.call_deferred("grab_focus", &[]);
    }

    pub fn show_settings(&mut self) {
        self.form.set_visible(false);
        self.settings.show(true);
    }

    pub fn back(&mut self) {
        self.form.set_visible(false);
        self.settings.show(false);
    }

    /// Drifts the background.
    pub fn update(&mut self, delta: f32) {
        self.t += delta;
        let k = (self.t * 0.04).sin() * 0.5 + 0.5;
        let scale = 1.0 + 0.06 * k;
        self.bg.set_scale(Vector2::splat(scale));
        self.bg.set_position(Vector2::new(
            -SCREEN_W * 0.08 * k,
            -SCREEN_H * 0.05 * (1.0 - k),
        ));
        let _ = &self.main;
    }

    pub fn set_status(&mut self, text: &str, error: bool) {
        self.status.set_text(&crate::i18n::tr(text));
        let c = if error {
            Color::from_rgb(1.0, 0.45, 0.4)
        } else {
            Color::from_rgb(0.6, 1.0, 0.6)
        };
        self.status.add_theme_color_override("font_color", c);
        if !self.form.is_visible() && !text.is_empty() {
            self.form.set_visible(true);
            self.settings.show(false);
        }
    }

    /// (server url, username, password) with the url normalized to ws://host:port/ws.
    pub fn credentials(&self) -> (String, String, String) {
        let mut url = self.server.get_text().to_string().trim().to_string();
        if !url.contains("://") {
            url = format!("ws://{url}");
        }
        if url.matches('/').count() < 3 {
            url.push_str("/ws");
        }
        (
            url,
            self.username.get_text().to_string().trim().to_string(),
            self.password.get_text().to_string(),
        )
    }
}
