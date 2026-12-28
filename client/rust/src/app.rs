//! `WildforgeGame`, the root node of the client. It is a small state machine
//! (login screen <-> in game) that wires together networking, the session
//! data, the isometric world view, the UI and input.

use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, VecDeque};
use std::rc::Rc;

use godot::classes::display_server::WindowMode;
use godot::classes::input::MouseMode;
use godot::classes::DisplayServer;
use godot::classes::{INode3D, Input, InputEvent, InputEventMouseButton, Node3D};
use godot::global::MouseButton;
use godot::prelude::*;
use serde_json::json;

use crate::content::{parse_color, ContentLibrary};
use crate::input::{Command, InputState};
use crate::net::{Connection, NetEvent, ServerMsg};
use crate::session::Session;
use crate::settings::Settings;
use crate::ui::crafting::CraftingPanel;
use crate::ui::dialog::DialogPanel;
use crate::ui::hud::Hud;
use crate::ui::login::LoginUi;
use crate::ui::pause::PauseMenu;
use crate::ui::{escape, UiEvent, UiQueue};
use crate::world::camera::screen_ground;
use crate::world::entities::{Pick, RANK_COLORS};
use crate::world::terrain;
use crate::world::WorldView;

/// A click-to-move order. `follow` keeps the point under the cursor while
/// the button is held. `then_npc` talks once the hero is in range.
struct WalkOrder {
    dest: Vector2,
    follow: bool,
    then_npc: Option<i64>,
    best: f32,
    stuck: f32,
    /// Tile centers (the last one is `dest`) around blocked ground.
    path: Vec<Vector2>,
    repath: f32,
}

struct InGame {
    session: Session,
    world: WorldView,
    hud: Hud,
    crafting: CraftingPanel,
    dialog: DialogPanel,
    pause: PauseMenu,
    enemies: Vec<crate::net::protocol::EnemyState>,
}

#[derive(GodotClass)]
#[class(base=Node3D)]
pub struct WildforgeGame {
    base: Base<Node3D>,
    lib: Option<ContentLibrary>,
    queue: UiQueue,
    conn: Option<Connection>,
    connected: bool,
    pending: Vec<serde_json::Value>,
    login: Option<LoginUi>,
    game: Option<InGame>,
    input: InputState,
    walk: Option<WalkOrder>,
    sent_dir: Vector2,
    script: Option<Script>,
    settings: Settings,
    /// Enemy held under the left mouse button, for repeating light attacks.
    hold_enemy: Option<i64>,
    attack_repeat: f32,
}

/// Dev/docs helper: WILDFORGE_SCRIPT=<file> runs simple commands once in game
/// (wait s · shot path.png · chat text · zoom ortho-size ·
/// menu name · talk opt · move dx dy · target nearest · quit).
struct Script {
    lines: Vec<String>,
    next: usize,
    wait: f32,
}

#[godot_api]
impl INode3D for WildforgeGame {
    fn init(base: Base<Node3D>) -> Self {
        Self {
            base,
            lib: None,
            queue: Rc::new(RefCell::new(VecDeque::new())),
            conn: None,
            connected: false,
            pending: Vec::new(),
            login: None,
            game: None,
            input: InputState::default(),
            settings: Settings::default(),
            walk: None,
            sent_dir: Vector2::ZERO,
            hold_enemy: None,
            attack_repeat: 0.0,
            script: std::env::var("WILDFORGE_SCRIPT")
                .ok()
                .and_then(|p| std::fs::read_to_string(p).ok())
                .map(|t| Script {
                    lines: t.lines().map(str::to_string).collect(),
                    next: 0,
                    wait: 0.0,
                }),
        }
    }

    fn ready(&mut self) {
        self.lib = Some(ContentLibrary::new());
        self.settings = Settings::load();
        crate::i18n::set_language(&self.settings.lang);
        self.apply_display();
        self.show_login();

        // Dev helper: WILDFORGE_AUTOLOGIN="user:password[@ws://host:port/ws]"
        // registers (if needed) and logs in right away.
        if let Ok(spec) = std::env::var("WILDFORGE_AUTOLOGIN") {
            let (creds, server) = spec.split_once('@').unwrap_or((spec.as_str(), ""));
            if let (Some((user, pass)), Some(login)) = (creds.split_once(':'), &mut self.login) {
                login.username.set_text(user);
                login.password.set_text(pass);
                if !server.is_empty() {
                    login.server.set_text(server);
                }
                crate::ui::push(&self.queue, UiEvent::Register);
                crate::ui::push(&self.queue, UiEvent::Login);
            }
        }
    }

    fn process(&mut self, delta: f64) {
        let delta = delta as f32;
        self.poll_network();
        self.drain_ui();
        self.handle_input(delta);
        self.update_mouse_mode();
        self.run_script(delta);
        if let Some(login) = &mut self.login {
            login.update(delta);
        }
        if let (Some(g), Some(lib)) = (&mut self.game, &self.lib) {
            g.world.update(delta, &g.session);
            let talking = g.dialog.visible();
            g.hud
                .update(&g.session, lib, g.world.camera.yaw, talking, delta);
            g.crafting.update(&g.session, lib);
        }
    }

    fn exit_tree(&mut self) {
        // Cached meshes must be released while the engine is still alive.
        crate::world::models::clear_cache();
        crate::ui::theme::clear();
        crate::ui::icons::clear();
    }

    fn unhandled_input(&mut self, event: Gd<InputEvent>) {
        if self.game.is_none() {
            return;
        }
        let playing = self.playing();
        if let Ok(mb) = event.clone().try_cast::<InputEventMouseButton>() {
            let pressed = mb.is_pressed();
            match mb.get_button_index() {
                MouseButton::WHEEL_UP if pressed => {
                    self.game.as_mut().unwrap().world.camera.zoom(-1.0)
                }
                MouseButton::WHEEL_DOWN if pressed => {
                    self.game.as_mut().unwrap().world.camera.zoom(1.0)
                }
                MouseButton::RIGHT if playing && pressed => self.attack("heavy"),
                MouseButton::MIDDLE if playing && pressed => {
                    self.send(serde_json::json!({ "t": "gather" }));
                }
                MouseButton::LEFT if playing && pressed => self.press_world(mb.get_position()),
                MouseButton::LEFT if !pressed => {
                    self.hold_enemy = None;
                    if let Some(order) = &mut self.walk {
                        order.follow = false;
                    }
                }
                _ => {}
            }
        }
    }
}

impl WildforgeGame {
    // ------------------------------------------------------------ screens

    fn show_login(&mut self) {
        if let Some(g) = self.game.take() {
            let mut layer = g.hud.layer.clone();
            layer.queue_free();
            g.world.destroy();
        }
        Input::singleton().set_mouse_mode(MouseMode::VISIBLE);
        if self.login.is_none() {
            let login = LoginUi::build(&self.queue, self.lib.as_ref().unwrap(), &self.settings);
            self.base_mut().add_child(&login.layer);
            self.login = Some(login);
        }
    }

    fn start_game(&mut self, session: Session, depleted: Vec<usize>) {
        if let Some(mut login) = self.login.take() {
            login.layer.queue_free();
        }
        let lib = self.lib.as_ref().unwrap();
        let mut base = self.base().clone().upcast::<Node3D>();
        let world = WorldView::new(&mut base, &session, &depleted, lib);
        let mut hud = Hud::build(&self.queue, session.minimap_texture());
        let crafting = CraftingPanel::build(&mut hud.layer, &self.queue);
        crafting.connect(&self.queue, &session);
        let dialog = DialogPanel::build(&mut hud.layer, &self.queue);
        let pause = PauseMenu::build(&mut hud.layer, &self.queue, &self.settings);
        self.base_mut().add_child(&hud.layer);
        let mut world = world;
        world.grade.set_enabled(self.settings.grading);
        self.game = Some(InGame {
            session,
            world,
            hud,
            crafting,
            dialog,
            pause,
            enemies: Vec::new(),
        });
    }

    fn apply_display(&mut self) {
        let mode = if self.settings.fullscreen {
            WindowMode::FULLSCREEN
        } else {
            WindowMode::WINDOWED
        };
        let mut ds = DisplayServer::singleton();
        if ds.window_get_mode() != mode {
            ds.window_set_mode(mode);
        }
    }

    /// Reads the open settings window, applies and saves it. A language change
    /// rebuilds the interface and tells the server.
    fn apply_settings(&mut self) {
        let new = if let Some(g) = &self.game {
            g.pause.settings.read(&self.settings)
        } else if let Some(l) = &self.login {
            l.settings.read(&self.settings)
        } else {
            return;
        };
        let lang_changed = new.lang != self.settings.lang;
        self.settings = new;
        self.settings.save();
        crate::i18n::set_language(&self.settings.lang);
        self.apply_display();
        if let Some(g) = &mut self.game {
            g.world.grade.set_enabled(self.settings.grading);
        }
        if lang_changed {
            let lang = self.settings.lang.clone();
            if self.game.is_some() {
                self.send(json!({ "t": "lang", "opt": lang }));
                self.rebuild_hud();
            } else if let Some(mut l) = self.login.take() {
                l.layer.queue_free();
                self.show_login();
                if let Some(l) = &mut self.login {
                    l.show_settings();
                }
            }
        } else if let Some(g) = &mut self.game {
            g.pause.back();
        } else if let Some(l) = &mut self.login {
            l.back();
        }
    }

    /// Rebuilds the in-game interface (after a language change).
    fn rebuild_hud(&mut self) {
        let Some(g) = &mut self.game else { return };
        let mut old = g.hud.layer.clone();
        old.queue_free();
        let mut hud = Hud::build(&self.queue, g.session.minimap_texture());
        let crafting = CraftingPanel::build(&mut hud.layer, &self.queue);
        crafting.connect(&self.queue, &g.session);
        let dialog = DialogPanel::build(&mut hud.layer, &self.queue);
        let pause = PauseMenu::build(&mut hud.layer, &self.queue, &self.settings);
        g.hud = hud;
        g.crafting = crafting;
        g.dialog = dialog;
        g.pause = pause;
        let layer = g.hud.layer.clone();
        self.base_mut().add_child(&layer);
        if let Some(g) = &mut self.game {
            g.pause.back();
            g.session.inv_version += 1;
        }
    }

    fn set_status(&mut self, text: &str, error: bool) {
        if let Some(login) = &mut self.login {
            login.set_status(text, error);
        }
    }

    fn chat_line(&mut self, bbcode: &str) {
        if let Some(g) = &mut self.game {
            g.hud.chat_line(bbcode);
        }
    }

    /// World clicks attack and pick targets. Menus and chat take the cursor.
    fn playing(&self) -> bool {
        let Some(g) = &self.game else { return false };
        !(g.dialog.visible()
            || g.pause.visible()
            || g.crafting.visible()
            || g.hud.cursor_wanted()
            || g.hud.chat_focused())
    }

    fn update_mouse_mode(&mut self) {
        let mut input = Input::singleton();
        if input.get_mouse_mode() != MouseMode::VISIBLE {
            input.set_mouse_mode(MouseMode::VISIBLE);
        }
    }

    /// Aim at the cursor on the ground plane through the local character.
    fn aim(&self) -> Vector2 {
        let Some(g) = &self.game else {
            return Vector2::UP;
        };
        let camera = &g.world.camera;
        let fallback = self.sent_dir.try_normalized().unwrap_or(Vector2::UP);
        let Some(player) = g.world.entities.player_position(g.session.my_id) else {
            return fallback;
        };
        let Some(viewport) = camera.cam.get_viewport() else {
            return fallback;
        };
        let mouse = viewport.get_mouse_position();
        let origin = camera.cam.project_ray_origin(mouse);
        let ray = camera.cam.project_ray_normal(mouse);
        let target = origin + ray * ((player.y - origin.y) / ray.y);
        let direction = Vector2::new(target.x - player.x, target.z - player.z);
        if direction.length_squared() < 0.01 {
            fallback
        } else {
            direction.normalized()
        }
    }

    /// Dodge along held movement keys, otherwise toward the cursor.
    fn dodge_dir(&self) -> Vector2 {
        let keys = self.input.direction();
        if keys != (0, 0) {
            let (axis_right, axis_up) = screen_ground();
            let dir = axis_right * keys.0 as f32 + axis_up * keys.1 as f32;
            if dir.length_squared() > 0.01 {
                return dir.normalized();
            }
        }
        if self.sent_dir.length_squared() > 0.01 {
            return self.sent_dir.normalized();
        }
        self.aim()
    }

    fn attack(&mut self, kind: &str) {
        self.clear_walk();
        let f = self.aim();
        self.send(json!({ "t": "attack", "opt": kind, "dx": f.x, "dy": f.y }));
    }

    /// Left press: walk to empty ground, walk up to an NPC, or strike an enemy.
    fn press_world(&mut self, pos: Vector2) {
        let hit = self.game.as_ref().and_then(|g| {
            let cam = g.world.camera.cam.clone();
            g.world.entities.pick(&cam, pos)
        });
        match hit {
            Some(Pick::Enemy(id)) => {
                self.clear_walk();
                let Some(g) = &mut self.game else { return };
                g.world.entities.target = id;
                self.send(json!({ "t": "target", "target": id }));
                self.hold_enemy = Some(id);
                self.attack_repeat = 0.28;
                let f = self.aim();
                self.send(json!({ "t": "attack", "opt": "light", "dx": f.x, "dy": f.y }));
            }
            Some(Pick::Npc(id)) => self.approach_npc(id),
            _ => {
                if let Some(ground) = self.ground_at(pos) {
                    self.walk = Some(WalkOrder::to(ground, true, None));
                    self.show_walk_marker();
                }
            }
        }
    }

    /// Walk into talk range, then open the conversation. A nearby NPC talks at once.
    fn approach_npc(&mut self, id: i64) {
        let at = self
            .game
            .as_ref()
            .and_then(|g| g.world.entities.actor_ground(Pick::Npc(id)));
        let Some(at) = at else { return };
        if self.player_xz().is_some_and(|p| p.distance_to(at) <= 1.85) {
            self.clear_walk();
            self.send(json!({ "t": "target", "target": id }));
            return;
        }
        self.walk = Some(WalkOrder::to(at, false, Some(id)));
        self.show_walk_marker();
    }

    fn clear_walk(&mut self) {
        self.walk = None;
        self.show_walk_marker();
    }

    fn show_walk_marker(&mut self) {
        let point = self.walk.as_ref().map(|order| order.dest);
        if let Some(g) = &mut self.game {
            g.world.show_destination(point);
        }
    }

    fn player_xz(&self) -> Option<Vector2> {
        let g = self.game.as_ref()?;
        g.world
            .entities
            .player_position(g.session.my_id)
            .map(|p| Vector2::new(p.x, p.z))
    }

    /// Where the cursor meets the terrain, in ground coordinates.
    fn ground_at(&self, screen: Vector2) -> Option<Vector2> {
        let cam = &self.game.as_ref()?.world.camera.cam;
        let origin = cam.project_ray_origin(screen);
        let ray = cam.project_ray_normal(screen);
        if ray.y.abs() < 1e-4 {
            return None;
        }
        let mut t = 8.0;
        for _ in 0..24 {
            let p = origin + ray * t;
            let gap = p.y - terrain::height(p.x, p.z);
            if gap.abs() < 0.2 {
                return Some(Vector2::new(p.x, p.z));
            }
            t -= gap / ray.y;
            if !(0.2..500.0).contains(&t) {
                return None;
            }
        }
        None
    }

    /// Keyboard moves in screen space. With the keys released, a click order
    /// steers toward its point and stops on arrival or when the way is blocked.
    fn steer(&mut self, delta: f32, keys: (i32, i32)) -> Vector2 {
        let (axis_right, axis_up) = screen_ground();
        let keyed = (axis_right * keys.0 as f32 + axis_up * keys.1 as f32).limit_length(None);
        if keyed.length_squared() > 0.01 {
            self.clear_walk();
            return keyed;
        }
        let Some(mut order) = self.walk.take() else {
            return Vector2::ZERO;
        };
        if order.follow
            && !(self.playing() && Input::singleton().is_mouse_button_pressed(MouseButton::LEFT))
        {
            order.follow = false;
        }
        if order.follow {
            if let Some(screen) = self
                .game
                .as_ref()
                .and_then(|g| g.world.camera.cam.get_viewport())
                .map(|viewport| viewport.get_mouse_position())
            {
                if let Some(ground) = self.ground_at(screen) {
                    order.dest = ground;
                }
            }
        } else if let Some(id) = order.then_npc {
            if let Some(at) = self
                .game
                .as_ref()
                .and_then(|g| g.world.entities.actor_ground(Pick::Npc(id)))
            {
                order.dest = at;
            }
        }
        let Some(here) = self.player_xz() else {
            self.walk = Some(order);
            self.show_walk_marker();
            return Vector2::ZERO;
        };
        order.repath -= delta;
        let underground = self
            .game
            .as_ref()
            .and_then(|g| g.world.entities.player_position(g.session.my_id))
            .is_some_and(|p| p.y < -5.0);
        if !underground && order.repath <= 0.0 {
            if let Some(g) = self.game.as_ref() {
                order.path = route(&g.session, here, order.dest);
            }
            order.repath = 0.3;
        }
        while order
            .path
            .first()
            .is_some_and(|point| here.distance_to(*point) < 0.4 && order.path.len() > 1)
        {
            order.path.remove(0);
        }
        let aim = order.path.first().copied().unwrap_or(order.dest);
        let to = aim - here;
        let dist = to.length();
        let goal = here.distance_to(order.dest);
        let stop = if order.then_npc.is_some() { 1.85 } else { 0.42 };
        if goal <= stop {
            if let Some(id) = order.then_npc {
                self.send(json!({ "t": "target", "target": id }));
            }
            self.show_walk_marker();
            return Vector2::ZERO;
        }
        if dist < 0.001 {
            if !order.path.is_empty() {
                order.path.remove(0);
            }
            self.walk = Some(order);
            self.show_walk_marker();
            return Vector2::ZERO;
        }
        order.stuck += delta;
        if dist + 0.05 < order.best {
            order.best = dist;
            order.stuck = 0.0;
        }
        if order.stuck > 0.7 {
            self.show_walk_marker();
            return Vector2::ZERO;
        }
        let dir = to / dist;
        self.walk = Some(order);
        self.show_walk_marker();
        dir
    }

    fn run_script(&mut self, delta: f32) {
        let Some(sc) = &mut self.script else { return };
        if sc.wait > 0.0 {
            sc.wait -= delta;
            return;
        }
        let Some(line) = sc.lines.get(sc.next).cloned() else {
            return;
        };
        sc.next += 1;
        let (cmd, arg) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
        let num = |i: usize| {
            arg.split_whitespace()
                .nth(i)
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(0.0)
        };
        match cmd {
            "wait" => sc.wait = num(0),
            "shot" => {
                if let Some(img) = self
                    .base()
                    .get_viewport()
                    .and_then(|v| v.get_texture())
                    .and_then(|t| t.get_image())
                {
                    img.save_png(arg);
                    godot_print!("wildforge: screenshot {arg}");
                }
            }
            "chat" => self.send(json!({ "t": "chat", "text": arg })),
            "menu" => self.send(json!({ "t": "menu", "menu": arg })),
            "talk" => self.talk(arg, None),
            "move" => {
                self.send(json!({ "t": "move", "dx": num(0), "dy": num(1) }));
            }
            "target" => self.next_target(),
            "ui" => crate::ui::push(
                &self.queue,
                match arg {
                    "play" => UiEvent::MenuPlay,
                    "settings" => UiEvent::MenuSettings,
                    "pause" => UiEvent::Resume,
                    _ => UiEvent::MenuBack,
                },
            ),
            "bag" => {
                if let Some(g) = &mut self.game {
                    g.hud.toggle_inventory();
                }
            }
            "map" => {
                if let Some(g) = &mut self.game {
                    g.hud.toggle_map();
                }
            }
            "pause" => {
                if let Some(g) = &mut self.game {
                    g.pause.toggle();
                }
            }
            "login" => {
                if let (Some((user, pass)), Some(login)) = (arg.split_once(':'), &mut self.login) {
                    login.username.set_text(user);
                    login.password.set_text(pass);
                    crate::ui::push(&self.queue, UiEvent::Register);
                    crate::ui::push(&self.queue, UiEvent::Login);
                }
            }
            "hud" => {
                if let Some(g) = &mut self.game {
                    g.hud.layer.set_visible(arg != "off");
                }
            }
            "attack" => self.attack(if arg == "heavy" { "heavy" } else { "light" }),
            "act" => {
                let (kind, opt) = arg.split_once(' ').unwrap_or((arg, ""));
                self.send(json!({ "t": kind, "opt": opt }));
            }
            "yaw" | "pitch" | "zoom" => {
                if let Some(g) = &mut self.game {
                    g.world.camera.set_view(cmd, num(0));
                }
            }
            "quit" => {
                self.base().get_tree().quit();
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------ network

    fn send(&mut self, v: serde_json::Value) {
        match &self.conn {
            Some(c) if self.connected => c.send(v),
            _ => self.pending.push(v),
        }
    }

    fn auth(&mut self, kind: &str) {
        let Some(login) = &self.login else { return };
        let (url, user, pass) = login.credentials();
        if user.is_empty() || pass.is_empty() {
            self.set_status("Enter a username and password.", true);
            return;
        }
        if self.conn.is_none() {
            self.connected = false;
            self.conn = Some(Connection::open(url.clone()));
            self.set_status("Connecting...", false);
        }
        self.settings.server = url.clone();
        self.settings.username = user.clone();
        self.settings.save();
        let lang = self.settings.lang.clone();
        self.send(json!({ "t": kind, "username": user, "password": pass, "lang": lang }));
    }

    fn poll_network(&mut self) {
        let events = match &self.conn {
            Some(c) => c.poll(),
            None => return,
        };
        for ev in events {
            match ev {
                NetEvent::Connected => {
                    self.connected = true;
                    for m in std::mem::take(&mut self.pending) {
                        if let Some(c) = &self.conn {
                            c.send(m);
                        }
                    }
                }
                NetEvent::Disconnected(reason) => {
                    self.conn = None;
                    self.connected = false;
                    self.pending.clear();
                    self.show_login();
                    self.set_status(&reason, true);
                }
                NetEvent::Msg(m) => self.on_message(*m),
            }
        }
    }

    fn on_message(&mut self, m: ServerMsg) {
        match m {
            ServerMsg::Registered { username } => {
                self.set_status(
                    &format!(
                        "{}{username}{}",
                        crate::i18n::tr("Account '"),
                        crate::i18n::tr("' created! Logging in...")
                    ),
                    false,
                );
                self.auth("login");
            }
            ServerMsg::Error { message } => {
                if self.game.is_some() {
                    self.chat_line(&format!("[color=#ff7766]{}[/color]", escape(&message)));
                } else {
                    self.set_status(&message, true);
                }
            }
            ServerMsg::Welcome(w) => {
                if self.game.is_none() {
                    self.set_status("Building the world...", false);
                    let depleted = w.depleted.clone();
                    let session = Session::new(*w);
                    self.start_game(session, depleted);
                }
            }
            ServerMsg::State {
                you,
                players,
                enemies,
                pets,
                items,
                fx,
            } => {
                let (Some(g), Some(lib)) = (&mut self.game, &self.lib) else {
                    return;
                };
                g.session.set_you(*you);
                g.world.entities.target = g.session.you.target;
                let cat = &g.session.catalog;
                g.world
                    .entities
                    .sync_players(&players, g.session.my_id, cat, lib);
                g.world.entities.sync_enemies(&enemies, lib);
                g.world.entities.sync_pets(&pets, lib);
                g.world.entities.sync_items(&items, cat, lib);
                g.world.play_fx(&fx, cat);
                let target = enemies
                    .iter()
                    .find(|e| e.id == g.session.you.target)
                    .map(|e| {
                        (
                            format!("{} — {} {}", e.name, crate::i18n::tr("level"), e.level),
                            e.hp,
                            e.max_hp,
                            parse_color(RANK_COLORS[e.rank.clamp(0, 5) as usize]),
                        )
                    });
                g.hud.set_target(target);
                g.enemies = enemies;
            }
            ServerMsg::Node { i, alive } => {
                if let Some(g) = &mut self.game {
                    g.world.set_node_alive(i, alive);
                }
            }
            ServerMsg::Dungeon {
                index,
                x,
                y,
                size,
                terrain,
                portals,
            } => {
                if let (Some(g), Some(lib)) = (&mut self.game, &self.lib) {
                    g.session.apply_dungeon(x, y, size, &terrain, portals);
                    g.world.rebuild_dungeon(
                        index,
                        g.session.size,
                        &g.session.terrain,
                        &g.session.portals,
                        lib,
                    );
                }
            }
            ServerMsg::Dialog(d) => {
                if let Some(g) = &mut self.game {
                    g.dialog.show(&d);
                }
            }
            ServerMsg::DialogClose => {
                if let Some(g) = &mut self.game {
                    g.dialog.hide();
                }
            }
            ServerMsg::Chat {
                from,
                text,
                id,
                whisper,
            } => {
                if let Some(g) = &mut self.game {
                    if id != 0 {
                        g.world.entities.say(id, &text);
                    }
                }
                let me = self
                    .game
                    .as_ref()
                    .map(|g| g.session.my_name.clone())
                    .unwrap_or_default();
                let line = if from.is_empty() {
                    format!("[color=#f2d16b]{}[/color]", escape(&text))
                } else if whisper {
                    format!(
                        "[color=#d89aff]{} {}:[/color] [color=#ead0ff]{}[/color]",
                        crate::i18n::tr("[whisper]"),
                        escape(&from),
                        escape(&text)
                    )
                } else {
                    let color = if from == me { "#ffd27a" } else { "#8fc8ff" };
                    format!(
                        "[color={color}]{}:[/color] {}",
                        escape(&from),
                        escape(&text)
                    )
                };
                self.chat_line(&line);
            }
            ServerMsg::Died { lost_gold } => {
                self.chat_line(&format!(
                    "[color=#ff5544]{} {lost_gold} {}[/color]",
                    crate::i18n::tr("You died and lost"),
                    crate::i18n::tr("gold. Respawned in Velhrad.")
                ));
                if let Some(g) = &mut self.game {
                    g.hud.show_death(lost_gold);
                }
            }
            ServerMsg::Unknown => {}
        }
    }

    // ----------------------------------------------------------- ui/input

    fn talk(&mut self, opt: &str, text: Option<String>) {
        let Some(g) = &self.game else { return };
        let (npc, menu) = (g.dialog.npc, g.dialog.menu.clone());
        let mut msg = json!({ "t": "talk", "npc": npc, "opt": opt, "menu": menu });
        if let Some(t) = text {
            msg["text"] = json!(t);
        }
        self.send(msg);
    }

    fn drain_ui(&mut self) {
        loop {
            let ev = self.queue.borrow_mut().pop_front();
            let Some(ev) = ev else { break };
            match ev {
                UiEvent::Login => self.auth("login"),
                UiEvent::Register => self.auth("register"),
                UiEvent::Chat(text) => {
                    if !text.trim().is_empty() {
                        self.send(json!({ "t": "chat", "text": text }));
                    }
                    if let Some(g) = &mut self.game {
                        g.hud.finish_chat();
                    }
                    self.input.chat_block = 0.2;
                }
                UiEvent::UseItem(i) => self.send(json!({ "t": "use", "index": i })),
                UiEvent::DropItem(i) => self.send(json!({ "t": "drop", "index": i })),
                UiEvent::Swap(from, to) => {
                    self.send(json!({ "t": "swap", "index": from, "opt": to.to_string() }))
                }
                UiEvent::Unequip(slot) => self.send(json!({ "t": "unequip", "slot": slot })),
                UiEvent::Craft(id) => self.send(json!({ "t": "craft", "recipe": id })),
                UiEvent::CraftSelected => {
                    if let Some(id) = self.game.as_ref().and_then(|g| g.crafting.selected()) {
                        self.send(json!({ "t": "craft", "recipe": id }));
                    }
                }
                UiEvent::ToggleCrafting => {
                    if let Some(g) = &mut self.game {
                        g.pause.hide();
                        g.crafting.toggle();
                    }
                }
                UiEvent::ToggleInventory => {
                    if let Some(g) = &mut self.game {
                        g.pause.hide();
                        g.hud.toggle_inventory();
                    }
                }
                UiEvent::ToggleMap => {
                    if let Some(g) = &mut self.game {
                        g.pause.hide();
                        g.hud.toggle_map();
                    }
                }
                UiEvent::Cast(i) => self.send(json!({ "t": "cast", "spell": i })),
                UiEvent::Menu(m) => {
                    if let Some(g) = &mut self.game {
                        g.pause.hide();
                    }
                    self.send(json!({ "t": "menu", "menu": m }));
                }
                UiEvent::DialogOption(id) => self.talk(&id, None),
                UiEvent::DialogSubmit(text) => {
                    self.talk("submit", Some(text));
                    self.input.chat_block = 0.2;
                }
                UiEvent::DialogClose => {
                    if let Some(g) = &mut self.game {
                        g.dialog.hide();
                    }
                    self.send(json!({ "t": "close" }));
                }
                UiEvent::MenuPlay => {
                    if let Some(l) = &mut self.login {
                        l.show_form();
                    }
                }
                UiEvent::MenuSettings => {
                    if let Some(g) = &mut self.game {
                        g.pause.show_settings();
                    } else if let Some(l) = &mut self.login {
                        l.show_settings();
                    }
                }
                UiEvent::MenuBack => {
                    if let Some(g) = &mut self.game {
                        g.pause.back();
                    } else if let Some(l) = &mut self.login {
                        l.back();
                    }
                }
                UiEvent::Resume => {
                    if let Some(g) = &mut self.game {
                        g.pause.hide();
                    }
                }
                UiEvent::Logout => {
                    self.conn = None;
                    self.connected = false;
                    self.pending.clear();
                    self.show_login();
                }
                UiEvent::Quit => {
                    self.settings.save();
                    self.base().get_tree().quit();
                }
                UiEvent::SettingsApply => self.apply_settings(),
            }
        }
    }

    fn next_target(&mut self) {
        let Some(g) = &mut self.game else { return };
        let me = (g.session.you.x, g.session.you.y);
        let mut list: Vec<(f32, i64)> = g
            .enemies
            .iter()
            .map(|e| (((e.x - me.0).powi(2) + (e.y - me.1).powi(2)).sqrt(), e.id))
            .filter(|(d, _)| *d < 20.0)
            .collect();
        list.sort_by(|a, b| a.0.total_cmp(&b.0));
        if list.is_empty() {
            return;
        }
        let cur = list
            .iter()
            .position(|(_, id)| *id == g.world.entities.target);
        let next = list[cur.map(|i| (i + 1) % list.len()).unwrap_or(0)].1;
        g.world.entities.target = next;
        self.send(json!({ "t": "target", "target": next }));
    }

    fn handle_input(&mut self, delta: f32) {
        let Some(g) = &mut self.game else { return };
        let typing = g.hud.chat_focused() || g.dialog.prompt_focused();
        let blocked = g.dialog.visible() || g.pause.visible() || g.crafting.visible();
        let dismissed_death = g.hud.death_visible()
            && Input::singleton().is_physical_key_pressed(godot::global::Key::ESCAPE);
        if dismissed_death {
            g.hud.hide_death();
        }
        let commands: Vec<Command> = if typing {
            let godot_input = Input::singleton();
            if godot_input.is_physical_key_pressed(godot::global::Key::ESCAPE) {
                g.hud.dismiss_chat();
                g.dialog.prompt.release_focus();
            }
            self.input.release().into_iter().collect()
        } else {
            self.input.poll(delta)
        };
        if blocked {
            self.clear_walk();
        }
        let dir = if blocked {
            self.hold_enemy = None;
            Vector2::ZERO
        } else {
            self.steer(delta, self.input.direction())
        };
        self.attack_repeat -= delta;
        if !blocked
            && self.hold_enemy.is_some()
            && self.playing()
            && Input::singleton().is_mouse_button_pressed(MouseButton::LEFT)
            && self.attack_repeat <= 0.0
        {
            self.attack_repeat = 0.28;
            self.attack("light");
        } else if !Input::singleton().is_mouse_button_pressed(MouseButton::LEFT) {
            self.hold_enemy = None;
        }
        let changed = (dir - self.sent_dir).length() > 0.06
            || (dir.length() < 0.01) != (self.sent_dir.length() < 0.01);
        if changed {
            self.sent_dir = dir;
            self.send(json!({ "t": "move", "dx": dir.x, "dy": dir.y }));
        }
        for c in commands {
            if blocked && !matches!(c, Command::Escape | Command::FocusChat | Command::Move) {
                continue;
            }
            let msg = match c {
                Command::Move => continue,
                Command::Jump => {
                    self.clear_walk();
                    json!({ "t": "jump" })
                }
                Command::Dodge => {
                    self.clear_walk();
                    let d = self.dodge_dir();
                    json!({ "t": "dodge", "dx": d.x, "dy": d.y })
                }
                Command::Block(on) => json!({ "t": "block", "opt": if on { "on" } else { "off" } }),
                Command::Sprint(on) => {
                    json!({ "t": "sprint", "opt": if on { "on" } else { "off" } })
                }
                Command::Gather => json!({ "t": "gather" }),
                Command::Potion => json!({ "t": "potion" }),
                Command::Tame => json!({ "t": "tame" }),
                Command::UseSlot(i) => json!({ "t": "use", "index": i }),
                Command::Cast(i) => json!({ "t": "cast", "spell": i }),
                Command::Menu(m) => json!({ "t": "menu", "menu": m }),
                Command::NextTarget => {
                    self.next_target();
                    continue;
                }
                Command::ToggleCrafting => {
                    if let Some(g) = &mut self.game {
                        g.crafting.toggle();
                    }
                    continue;
                }
                Command::ToggleInventory => {
                    if let Some(g) = &mut self.game {
                        g.hud.toggle_inventory();
                    }
                    continue;
                }
                Command::ToggleMap => {
                    if let Some(g) = &mut self.game {
                        g.hud.toggle_map();
                    }
                    continue;
                }
                Command::Escape => {
                    if dismissed_death {
                        continue;
                    }
                    if let Some(g) = &mut self.game {
                        if g.dialog.visible() {
                            g.dialog.hide();
                            self.send(json!({ "t": "close" }));
                        } else if g.crafting.visible() {
                            g.crafting.toggle();
                        } else if !g.hud.close_bag() && !g.hud.close_map() {
                            g.pause.toggle();
                        }
                    }
                    continue;
                }
                Command::FocusChat => {
                    if let Some(g) = &mut self.game {
                        g.hud.open_chat();
                    }
                    continue;
                }
            };
            self.send(msg);
        }
    }
}

impl WalkOrder {
    fn to(dest: Vector2, follow: bool, then_npc: Option<i64>) -> Self {
        Self {
            dest,
            follow,
            then_npc,
            best: f32::MAX,
            stuck: 0.0,
            path: Vec::new(),
            repath: 0.0,
        }
    }
}

/// Water, walls, buildings, lava and city walls. Matches the server's blocked set,
/// aside from living resource nodes, which the hero can slide past.
fn tile_open(session: &Session, x: i32, y: i32) -> bool {
    if x < 0 || y < 0 || x >= session.size as i32 || y >= session.size as i32 {
        return false;
    }
    let i = y as usize * session.size + x as usize;
    !matches!(
        session.terrain.get(i).copied().unwrap_or(1),
        1 | 6 | 13 | 14 | 16
    )
}

fn nearest_open(session: &Session, to: Vector2) -> (i32, i32) {
    let x = to.x.floor() as i32;
    let y = to.y.floor() as i32;
    if tile_open(session, x, y) {
        return (x, y);
    }
    for radius in 1i32..=8 {
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                if dx.abs() != radius && dy.abs() != radius {
                    continue;
                }
                if tile_open(session, x + dx, y + dy) {
                    return (x + dx, y + dy);
                }
            }
        }
    }
    (x, y)
}

/// Waypoints from `from` to `to`, pulled straight wherever the tiles allow.
/// A direct line is used when no route is found.
fn route(session: &Session, from: Vector2, to: Vector2) -> Vec<Vector2> {
    let start = (from.x.floor() as i32, from.y.floor() as i32);
    let goal = nearest_open(session, to);
    if start == goal {
        return vec![to];
    }
    let heuristic = |x: i32, y: i32| {
        let dx = (x - goal.0).abs();
        let dy = (y - goal.1).abs();
        10 * dx.max(dy) + 4 * dx.min(dy)
    };
    let mut heap = BinaryHeap::new();
    let mut best: HashMap<(i32, i32), i32> = HashMap::new();
    let mut came: HashMap<(i32, i32), (i32, i32)> = HashMap::new();
    best.insert(start, 0);
    heap.push((Reverse(heuristic(start.0, start.1)), 0, start));
    let steps = [
        (1, 0, 10),
        (-1, 0, 10),
        (0, 1, 10),
        (0, -1, 10),
        (1, 1, 14),
        (1, -1, 14),
        (-1, 1, 14),
        (-1, -1, 14),
    ];
    let mut found = false;
    let mut expanded = 0;
    while let Some((Reverse(_), cost, node)) = heap.pop() {
        if best.get(&node) != Some(&cost) {
            continue;
        }
        if node == goal {
            found = true;
            break;
        }
        expanded += 1;
        if expanded > 6000 {
            break;
        }
        for (dx, dy, step) in steps {
            let next = (node.0 + dx, node.1 + dy);
            if !tile_open(session, next.0, next.1) {
                continue;
            }
            if dx != 0
                && dy != 0
                && (!tile_open(session, node.0 + dx, node.1)
                    || !tile_open(session, node.0, node.1 + dy))
            {
                continue;
            }
            let next_cost = cost + step;
            if best.get(&next).is_some_and(|old| *old <= next_cost) {
                continue;
            }
            best.insert(next, next_cost);
            came.insert(next, node);
            heap.push((
                Reverse(next_cost + heuristic(next.0, next.1)),
                next_cost,
                next,
            ));
        }
    }
    if !found {
        return vec![to];
    }
    let mut chain = vec![goal];
    let mut cursor = goal;
    while cursor != start {
        let Some(prev) = came.get(&cursor).copied() else {
            return vec![to];
        };
        cursor = prev;
        chain.push(cursor);
        if chain.len() > 2048 {
            return vec![to];
        }
    }
    chain.reverse();
    let mut smooth = Vec::new();
    let mut i = 0;
    while i < chain.len() - 1 {
        let mut far = i + 1;
        let mut j = chain.len() - 1;
        while j > i + 1 {
            if line_clear(session, chain[i], chain[j]) {
                far = j;
                break;
            }
            j -= 1;
        }
        let tile = chain[far];
        let exact = (to.x.floor() as i32, to.y.floor() as i32);
        if far == chain.len() - 1 && tile == exact {
            smooth.push(to);
        } else {
            smooth.push(Vector2::new(tile.0 as f32 + 0.5, tile.1 as f32 + 0.5));
        }
        i = far;
    }
    if smooth.is_empty() {
        smooth.push(to);
    }
    smooth
}

fn line_clear(session: &Session, a: (i32, i32), b: (i32, i32)) -> bool {
    let mut x = a.0;
    let mut y = a.1;
    let dx = (b.0 - a.0).abs();
    let dy = (b.1 - a.1).abs();
    let sx = (b.0 - a.0).signum();
    let sy = (b.1 - a.1).signum();
    let mut err = dx - dy;
    loop {
        if (x, y) != a && (x, y) != b && !tile_open(session, x, y) {
            return false;
        }
        if x == b.0 && y == b.1 {
            return true;
        }
        let doubled = 2 * err;
        let step_x = doubled > -dy;
        let step_y = doubled < dx;
        if step_x && step_y && (!tile_open(session, x + sx, y) || !tile_open(session, x, y + sy)) {
            return false;
        }
        if step_x {
            err -= dy;
            x += sx;
        }
        if step_y {
            err += dx;
            y += sy;
        }
    }
}
