//! Offline art test using a crop of Velhrad and two baked directional sprites.

use godot::classes::environment::{AmbientSource, BgMode, ToneMapper};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{
    Camera3D, DirectionalLight3D, Environment, Input, MeshInstance3D, PlaneMesh, Shader,
    ShaderMaterial, Sprite3D, WorldEnvironment,
};
use godot::global::Key;
use godot::prelude::*;
use serde::Deserialize;

use super::{camera, models, painted, terrain, town::Town};
use crate::content::ContentLibrary;
use crate::net::protocol::Structure;

const MAP: &str = include_str!("../../../../content/bridge_test/map.json");
const FRAME_SIZE: f32 = 144.0;
const FRAME_COLUMNS: i32 = 22;
const RIG_SCALE: f32 = 0.78;
const PIVOT_OFFSET_PX: f32 = 34.0;
const BAKE_VIEW_SIZE: f32 = 4.7;
const DECK_HEIGHT: f32 = 0.08;
const CONTACT_DISTANCE: f32 = 1.65;

#[derive(Deserialize)]
struct BridgeMap {
    size: usize,
    terrain: Vec<Vec<u8>>,
    heights: Vec<Vec<f32>>,
    structures: Vec<Structure>,
}

#[derive(GodotClass)]
#[class(init, base=Node3D)]
struct BridgeTest {
    base: Base<Node3D>,
    arena: Option<Arena>,
    attack_held: bool,
    reset_held: bool,
}

#[godot_api]
impl INode3D for BridgeTest {
    fn ready(&mut self) {
        let map: BridgeMap = serde_json::from_str(MAP).expect("embedded bridge map");
        let lib = ContentLibrary::new();
        let mut root = self.to_gd().upcast::<Node3D>();
        terrain::set_heights(
            map.size,
            &map.heights.into_iter().flatten().collect::<Vec<_>>(),
        );
        let codes: Vec<_> = map.terrain.into_iter().flatten().collect();
        let mut terrain = terrain::Terrain::build(&mut root, map.size, &codes, &[], &lib);
        let mut town = Town::build(&mut root, &map.structures, map.size, &codes, &lib);
        town.update(0.72, 0.50);
        terrain.show_water_from_both_sides();

        let bridge = map
            .structures
            .iter()
            .find(|s| s.kind == "kings_bridge")
            .expect("bridge in arena map");
        self.arena = Some(Arena::build(&mut root, bridge, terrain, town));
    }

    fn physics_process(&mut self, delta: f64) {
        let input = Input::singleton();
        let held = |key| input.is_physical_key_pressed(key);
        let axis = |positive, negative| i32::from(positive) as f32 - i32::from(negative) as f32;
        let movement = Vector2::new(
            axis(
                held(Key::D) || held(Key::RIGHT),
                held(Key::A) || held(Key::LEFT),
            ),
            axis(
                held(Key::S) || held(Key::DOWN),
                held(Key::W) || held(Key::UP),
            ),
        );
        let attack = held(Key::SPACE);
        let reset = held(Key::R);
        let attack_pressed = attack && !self.attack_held;
        let reset_pressed = reset && !self.reset_held;
        self.attack_held = attack;
        self.reset_held = reset;
        if let Some(arena) = &mut self.arena {
            if reset_pressed {
                arena.reset();
            }
            arena.update(delta as f32, movement, attack_pressed);
        }
    }

    fn exit_tree(&mut self) {
        self.arena = None;
        terrain::set_heights(0, &[]);
        models::clear_cache();
    }
}

struct Arena {
    hero: Fighter,
    skeleton: Fighter,
    terrain: terrain::Terrain,
    center: Vector2,
    half_bounds: Vector2,
    town: Town,
    view_axis: Vector3,
    enemy_cooldown: f32,
}

impl Arena {
    fn build(
        root: &mut Gd<Node3D>,
        bridge: &Structure,
        terrain: terrain::Terrain,
        town: Town,
    ) -> Self {
        let center = Vector2::new(
            bridge.x as f32 + bridge.w as f32 * 0.5,
            bridge.y as f32 + bridge.h as f32 * 0.5,
        );
        let basis = mount_camera(root, center);
        light_bridge(root);

        let mut arena = Self {
            hero: Fighter::build(root, "Hero", painted::HERO_SHEET, basis, 0.64, 0.24),
            skeleton: Fighter::build(root, "Skeleton", painted::SKELETON_SHEET, basis, 0.80, 0.33),
            terrain,
            center,
            half_bounds: Vector2::new(bridge.w as f32 * 0.5 - 0.30, bridge.h as f32 * 0.5 - 0.58),
            town,
            view_axis: basis.col_c(),
            enemy_cooldown: 0.0,
        };
        arena.reset();
        arena
    }

    fn reset(&mut self) {
        self.hero
            .reset(self.center + Vector2::new(-1.55, -0.42), Facing::East);
        self.skeleton
            .reset(self.center + Vector2::new(1.55, 0.34), Facing::West);
        self.enemy_cooldown = 0.0;
    }

    fn update(&mut self, delta: f32, input: Vector2, attack: bool) {
        self.terrain.update(delta);
        let movement = input.limit_length(None);
        let min = self.center - self.half_bounds;
        let max = self.center + self.half_bounds;

        if !self.hero.is_attacking() {
            if movement != Vector2::ZERO {
                self.hero.face(movement);
            }
            if attack {
                self.hero.play(Clip::Attack);
            } else {
                self.hero
                    .walk(movement * (4.4 * delta), self.skeleton.position, min, max);
            }
        }

        self.enemy_cooldown = (self.enemy_cooldown - delta).max(0.0);
        let to_hero = self.hero.position - self.skeleton.position;
        if !self.skeleton.is_attacking() {
            let distance = to_hero.length();
            if distance < 2.96 {
                self.skeleton.face(to_hero);
                if distance > 1.22 {
                    self.skeleton.walk(
                        to_hero.normalized() * (2.65 * delta),
                        self.hero.position,
                        min,
                        max,
                    );
                } else if self.enemy_cooldown == 0.0 {
                    self.skeleton.play(Clip::Attack);
                    self.enemy_cooldown = 1.6;
                } else {
                    self.skeleton.play(Clip::Idle);
                }
            } else {
                self.skeleton.play(Clip::Idle);
            }
        }

        let hero_strikes = self.hero.advance(delta);
        let skeleton_strikes = self.skeleton.advance(delta);
        if hero_strikes && self.hero.reaches(self.skeleton.position) {
            self.skeleton.flash();
        }
        if skeleton_strikes && self.skeleton.reaches(self.hero.position) {
            self.hero.flash();
        }
        self.hero.draw();
        self.skeleton.draw();
        let ground = |point: Vector2| Vector3::new(point.x, DECK_HEIGHT, point.y);
        self.town.reveal_actors(
            &[ground(self.hero.position), ground(self.skeleton.position)],
            self.view_axis,
            delta,
        );
    }
}

#[derive(Clone, Copy)]
enum Facing {
    South,
    East,
    North,
    West,
}

impl Facing {
    fn vector(self) -> Vector2 {
        match self {
            Self::South => Vector2::DOWN,
            Self::East => Vector2::RIGHT,
            Self::North => Vector2::UP,
            Self::West => Vector2::LEFT,
        }
    }

    fn nearest(movement: Vector2) -> Self {
        if movement.x.abs() > movement.y.abs() {
            if movement.x >= 0.0 {
                Self::East
            } else {
                Self::West
            }
        } else if movement.y >= 0.0 {
            Self::South
        } else {
            Self::North
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Clip {
    Idle,
    Run,
    Attack,
}

impl Clip {
    fn frames(self) -> (i32, i32) {
        match self {
            Self::Idle => (0, 6),
            Self::Run => (6, 8),
            Self::Attack => (14, 8),
        }
    }
}

struct Fighter {
    sprite: Gd<Sprite3D>,
    shadow: Gd<MeshInstance3D>,
    camera_up: Vector3,
    position: Vector2,
    facing: Facing,
    clip: Clip,
    time: f32,
    hit_time: f32,
    attack_duration: f32,
    strike_time: f32,
}

impl Fighter {
    fn build(
        root: &mut Gd<Node3D>,
        name: &str,
        sheet: &[u8],
        basis: Basis,
        attack_duration: f32,
        strike_time: f32,
    ) -> Self {
        let mut sprite = painted::sprite_from_texture(
            &painted::load_sheet(sheet),
            FRAME_COLUMNS,
            4,
            BAKE_VIEW_SIZE * RIG_SCALE / FRAME_SIZE,
        );
        sprite.set_name(name);
        root.add_child(&sprite);
        sprite.set_basis(basis);

        let shadow = contact_shadow(root);
        Self {
            sprite,
            shadow,
            camera_up: basis.col_b(),
            position: Vector2::ZERO,
            facing: Facing::South,
            clip: Clip::Idle,
            time: 0.0,
            hit_time: 0.0,
            attack_duration,
            strike_time,
        }
    }

    fn reset(&mut self, position: Vector2, facing: Facing) {
        self.position = position;
        self.facing = facing;
        self.clip = Clip::Idle;
        self.time = 0.0;
        self.hit_time = 0.0;
        self.draw();
    }

    fn is_attacking(&self) -> bool {
        self.clip == Clip::Attack
    }

    fn face(&mut self, movement: Vector2) {
        if movement.length_squared() > 0.0001 {
            self.facing = Facing::nearest(movement);
        }
    }

    fn play(&mut self, clip: Clip) {
        if self.clip != clip {
            self.clip = clip;
            self.time = 0.0;
        }
    }

    fn walk(&mut self, offset: Vector2, other: Vector2, min: Vector2, max: Vector2) {
        let next = (self.position + offset).clamp(min, max);
        let near = next.distance_squared_to(other) < 0.72_f32.powi(2);
        if near && next.distance_squared_to(other) < self.position.distance_squared_to(other) {
            self.play(Clip::Idle);
            return;
        }
        if next.distance_squared_to(self.position) > 0.000001 {
            self.position = next;
            self.play(Clip::Run);
        } else {
            self.play(Clip::Idle);
        }
    }

    fn advance(&mut self, delta: f32) -> bool {
        let previous = self.time;
        self.time += delta;
        self.hit_time = (self.hit_time - delta).max(0.0);
        if !self.is_attacking() {
            return false;
        }
        let strike = previous < self.strike_time && self.time >= self.strike_time;
        if self.time >= self.attack_duration {
            self.play(Clip::Idle);
        }
        strike
    }

    fn reaches(&self, other: Vector2) -> bool {
        let to_other = other - self.position;
        to_other.length_squared() <= CONTACT_DISTANCE.powi(2)
            && to_other.normalized().dot(self.facing.vector()) > 0.42
    }

    fn flash(&mut self) {
        self.hit_time = 0.20;
    }

    fn draw(&mut self) {
        let (start, count) = self.clip.frames();
        let duration = match self.clip {
            Clip::Idle => 1.10,
            Clip::Run => 0.65,
            Clip::Attack => self.attack_duration,
        };
        let frame = ((self.time / duration * count as f32) as i32) % count;
        self.sprite
            .set_frame_coords(Vector2i::new(start + frame, self.facing as i32));
        let ground = Vector3::new(self.position.x, DECK_HEIGHT, self.position.y);
        let pivot = PIVOT_OFFSET_PX * BAKE_VIEW_SIZE * RIG_SCALE / FRAME_SIZE;
        self.sprite.set_position(ground + self.camera_up * pivot);
        self.shadow.set_position(ground - Vector3::UP * 0.02);
        let flash = (self.hit_time * 5.0).clamp(0.0, 1.0);
        self.sprite.set_modulate(
            Color::from_rgb(0.78, 0.78, 0.78).lerp(Color::from_rgb(0.88, 0.35, 0.30), flash as f64),
        );
    }
}

fn mount_camera(root: &mut Gd<Node3D>, center: Vector2) -> Basis {
    let basis = camera::isometric_basis();
    let aim = Vector3::new(center.x, 0.90, center.y);
    let mut camera = Camera3D::new_alloc();
    camera.set_name("FixedCamera");
    camera.set_orthogonal(10.4, 0.1, 84.0);
    root.add_child(&camera);
    camera.set_basis(basis);
    camera.set_position(aim + basis.col_c() * 25.0);
    camera.make_current();
    basis
}

fn light_bridge(root: &mut Gd<Node3D>) {
    let mut env = Environment::new_gd();
    env.set_background(BgMode::COLOR);
    env.set_bg_color(Color::from_rgb(0.19, 0.25, 0.29));
    env.set_ambient_source(AmbientSource::COLOR);
    env.set_ambient_light_color(Color::from_rgb(0.61, 0.72, 0.90));
    env.set_ambient_light_energy(0.56);
    env.set_tonemapper(ToneMapper::ACES);
    env.set_fog_enabled(true);
    env.set_fog_density(0.009);
    env.set_fog_light_color(Color::from_rgb(0.36, 0.46, 0.53));
    env.set_ssao_enabled(true);
    env.set_ssao_intensity(1.2);
    let mut world = WorldEnvironment::new_alloc();
    world.set_environment(&env);
    root.add_child(&world);

    let mut sun = DirectionalLight3D::new_alloc();
    sun.set_rotation_degrees(Vector3::new(-43.0, 37.0, 0.0));
    sun.set_color(Color::from_rgb(1.0, 0.82, 0.63));
    sun.set_param(godot::classes::light_3d::Param::ENERGY, 1.05);
    sun.set_shadow(true);
    root.add_child(&sun);
}

fn contact_shadow(root: &mut Gd<Node3D>) -> Gd<MeshInstance3D> {
    let mut mesh = PlaneMesh::new_gd();
    mesh.set_size(Vector2::new(1.38, 0.93));
    let mut shader = Shader::new_gd();
    shader.set_code(
        "shader_type spatial;
        render_mode unshaded, shadows_disabled;
        void fragment() {
            float radius = length((UV - vec2(0.5)) * 2.0);
            ALBEDO = vec3(0.045, 0.050, 0.065);
            ALPHA = 0.53 * (1.0 - smoothstep(0.15, 1.0, radius));
        }",
    );
    let mut material = ShaderMaterial::new_gd();
    material.set_shader(&shader);
    let mut instance = MeshInstance3D::new_alloc();
    instance.set_mesh(&mesh);
    instance.set_material_override(&material);
    instance.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    root.add_child(&instance);
    instance
}
