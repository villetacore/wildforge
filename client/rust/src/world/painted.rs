//! Directional raster actors placed in the 3D world from a fixed camera angle.

use std::cell::OnceCell;
use std::f32::consts::{FRAC_PI_2, TAU};

use godot::classes::base_material_3d::TextureFilter;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::sprite_base_3d::AlphaCutMode;
use godot::classes::{
    Image, ImageTexture, MeshInstance3D, PlaneMesh, Shader, ShaderMaterial, Sprite3D, Texture2D,
};
use godot::global::Error;
use godot::prelude::*;

use super::{anim, camera, models::ActorModel};

pub(super) const HERO_SHEET: &[u8] =
    include_bytes!("../../../../content/bridge_test/hero-painted.png");
pub(super) const SKELETON_SHEET: &[u8] =
    include_bytes!("../../../../content/bridge_test/skeleton-painted.png");

const FRAME: f32 = 144.0;
const WORLD_SPAN: f32 = 3.666;
const FOOT_Y: f32 = 106.0;
struct EnemyArt {
    id: &'static str,
    height: f32,
    hover: f32,
    frames: &'static [u8],
}

macro_rules! art {
    ($id:literal, $height:literal, $hover:literal) => {
        EnemyArt {
            id: $id,
            height: $height,
            hover: $hover,
            frames: include_bytes!(concat!("../../../../content/enemies/", $id, ".png")),
        }
    };
}

const ENEMIES: [EnemyArt; 15] = [
    art!("wolf", 1.2, 0.0),
    art!("bear", 1.42, 0.0),
    art!("boar", 1.22, 0.0),
    art!("spider", 1.08, 0.0),
    art!("ghoul", 1.77, 0.0),
    art!("bandit", 1.88, 0.0),
    art!("cultist", 1.92, 0.0),
    art!("ogre", 1.8, 0.0),
    art!("slime", 0.79, 0.0),
    art!("golem", 1.83, 0.0),
    art!("wisp", 1.2, 0.65),
    art!("bat", 1.23, 0.65),
    art!("imp", 1.5, 0.35),
    art!("drake", 1.42, 0.0),
    art!("skeleton", 1.65, 0.0),
];

pub(super) struct Sheets {
    residents: Gd<Texture2D>,
    knight: Gd<Texture2D>,
    enemies: [OnceCell<Gd<Texture2D>>; ENEMIES.len()],
    shadow: Gd<ShaderMaterial>,
}

impl Sheets {
    pub fn new() -> Self {
        Self {
            residents: load_sheet(include_bytes!(
                "../../../../content/environment/residents.png"
            )),
            knight: load_sheet(HERO_SHEET),
            enemies: std::array::from_fn(|_| OnceCell::new()),
            shadow: shadow_material(),
        }
    }

    pub fn knight(&self, tint: Color) -> (ActorModel, PaintedActor) {
        self.build(&self.knight, Sheet::Knight, 1.85, 0.0, tint)
    }

    pub fn monster(&self, id: &str, tint: Color) -> Option<(ActorModel, PaintedActor)> {
        let (index, art) = ENEMIES.iter().enumerate().find(|(_, art)| art.id == id)?;
        let texture = self.enemies[index].get_or_init(|| {
            let mut atlas = load_sheet(art.frames);
            atlas.set_name(art.id);
            atlas
        });
        Some(self.build(texture, Sheet::Monster, art.height, art.hover, tint))
    }

    pub fn resident(&self, id: &str) -> Option<(ActorModel, PaintedActor)> {
        const ROLES: &[&str] = &[
            "innkeeper",
            "board",
            "courtesan",
            "merchant",
            "blacksmith",
            "enchanter",
            "trainer",
            "healer",
            "barber",
            "stablemaster",
            "exotic",
            "quartermaster",
            "guard",
            "citizen",
            "farmer",
            "hunter",
            "witch",
            "nomad",
            "miner",
            "hermit",
            "pilgrim",
            "peddler",
            "warden",
            "riftwarden",
            "waystone",
            "shrine",
            "king",
            "wolf",
            "cat",
            "bird",
            "boar",
            "drake",
            "vintokryl",
            "chicken",
            "goat",
            "sheep",
        ];
        let index = ROLES.iter().position(|v| *v == id)? as i32;
        let hover = if matches!(id, "bird" | "vintokryl") {
            0.9
        } else {
            0.0
        };
        let height = if index >= 27 { 1.35 } else { 2.0 };
        Some(self.build(
            &self.residents,
            Sheet::Resident(index),
            height,
            hover,
            Color::WHITE,
        ))
    }

    fn build(
        &self,
        texture: &Gd<Texture2D>,
        sheet: Sheet,
        height: f32,
        hover: f32,
        tint: Color,
    ) -> (ActorModel, PaintedActor) {
        let mut model = ActorModel::empty(height);
        model.float = hover;
        let (columns, rows) = match sheet {
            Sheet::Knight => (22, 4),
            Sheet::Monster => (10, 4),
            Sheet::Resident(_) => (6, 6),
        };
        let mut sprite = sprite_from_texture(texture, columns, rows, WORLD_SPAN / FRAME);
        let basis = camera::isometric_basis();
        let up = basis.col_b();
        let right = basis.col_a();
        let toward_camera = basis.col_c();
        model.root.add_child(&sprite);
        sprite.set_basis(basis);

        let mut plane = PlaneMesh::new_gd();
        plane.set_size(Vector2::new(1.54, 1.03));
        let mut shadow = MeshInstance3D::new_alloc();
        shadow.set_mesh(&plane);
        shadow.set_material_override(&self.shadow);
        shadow.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        shadow.set_position(Vector3::UP * 0.068);
        model.root.add_child(&shadow);
        let actor = PaintedActor {
            sprite,
            sheet,
            up,
            right,
            toward_camera,
            hover,
            tint,
        };
        (model, actor)
    }
}

pub(super) fn load_sheet(bytes: &[u8]) -> Gd<Texture2D> {
    let mut image = Image::new_gd();
    assert_eq!(
        image.load_png_from_buffer(&PackedByteArray::from(bytes)),
        Error::OK
    );
    image.fix_alpha_edges();
    image.generate_mipmaps();
    ImageTexture::create_from_image(&image)
        .expect("painted sprite atlas")
        .upcast()
}

pub(super) fn sprite_from_texture(
    texture: &Gd<Texture2D>,
    columns: i32,
    rows: i32,
    pixel_size: f32,
) -> Gd<Sprite3D> {
    let mut sprite = Sprite3D::new_alloc();
    sprite.set_texture(texture);
    sprite.set_hframes(columns);
    sprite.set_vframes(rows);
    sprite.set_pixel_size(pixel_size);
    sprite.set_texture_filter(TextureFilter::LINEAR_WITH_MIPMAPS);
    sprite.set_alpha_cut_mode(AlphaCutMode::DISCARD);
    sprite.set_alpha_scissor_threshold(0.24);
    sprite.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    sprite
}

fn shadow_material() -> Gd<ShaderMaterial> {
    let mut shader = Shader::new_gd();
    shader.set_code(
        "shader_type spatial;
        render_mode unshaded, shadows_disabled;
        void fragment() {
            float radius = length((UV - vec2(0.5)) * 2.0);
            ALBEDO = vec3(0.025, 0.029, 0.036);
            ALPHA = 0.52 * (1.0 - smoothstep(0.12, 1.0, radius));
        }",
    );
    let mut material = ShaderMaterial::new_gd();
    material.set_shader(&shader);
    material
}

#[derive(Clone, Copy)]
enum Sheet {
    Knight,
    Monster,
    Resident(i32),
}

pub(super) struct PaintedActor {
    sprite: Gd<Sprite3D>,
    sheet: Sheet,
    up: Vector3,
    right: Vector3,
    /// View axis, from the actor toward the camera. A short step along it
    /// keeps the card in front of the ground and tree it stands on.
    toward_camera: Vector3,
    hover: f32,
    tint: Color,
}

pub(super) struct Motion<'a> {
    pub yaw: f32,
    pub speed: f32,
    pub clock: f32,
    pub walk: f32,
    pub action: &'a str,
    pub elapsed: f32,
    pub swing: f32,
    pub impact: f32,
    pub frozen: bool,
    pub pose: Option<&'a anim::Pose>,
}

impl PaintedActor {
    pub fn draw(&mut self, motion: Motion<'_>) {
        let mut direction = ((motion.yaw / FRAC_PI_2).round() as i32).rem_euclid(4);
        let action_progress = attack_progress(motion.action, motion.elapsed, motion.swing);
        let lift = motion.pose.map_or(0.0, |pose| pose.lift);
        let run = motion.speed > 0.3;
        let enemy = matches!(self.sheet, Sheet::Monster);
        let phase = (motion.walk / TAU).rem_euclid(1.0);
        let frame = match self.sheet {
            Sheet::Knight => {
                if let Some(progress) = action_progress {
                    14 + (progress * 8.0).floor().min(7.0) as i32
                } else if run {
                    6 + (phase * 8.0) as i32
                } else {
                    (motion.clock / 1.1 * 6.0) as i32 % 6
                }
            }
            Sheet::Resident(index) => {
                direction = index / 6;
                self.sprite.set_flip_h(motion.yaw.sin() > motion.yaw.cos());
                index % 6
            }
            Sheet::Monster => monster_frame(&motion, run, phase),
        };
        let lift = lift
            + if matches!(self.sheet, Sheet::Resident(27..)) && run {
                (phase * TAU).sin().abs() * 0.13
            } else {
                0.0
            };
        let hover = self.hover * (1.0 + (motion.clock * 4.7).sin() * 0.20);
        let ahead = Vector3::new(motion.yaw.sin(), 0.0, motion.yaw.cos());
        let windup = if enemy && frame == 6 {
            (motion.elapsed * 7.0).min(1.0)
        } else {
            0.0
        };
        let recoil = if enemy && frame == 9 {
            (motion.impact / 0.20).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let contact = if enemy && frame == 7 {
            (1.0 - motion.elapsed * 5.5).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let offset = contact * 0.28 - windup * 0.095 - recoil * 0.15;
        let anchor = (FOOT_Y - FRAME / 2.0) * WORLD_SPAN / FRAME;
        self.sprite
            .set_frame_coords(Vector2i::new(frame, direction));
        self.sprite.set_position(
            self.up * anchor
                + self.toward_camera * 0.42
                + Vector3::UP * (0.12 + lift + hover)
                + ahead * offset
                + self.right
                    * (if enemy && run && frame < 6 {
                        (phase * TAU).sin() * 0.028
                    } else {
                        0.0
                    }),
        );
        let hit = if enemy {
            (motion.impact / 0.20).clamp(0.0, 1.0) * 0.65
        } else {
            0.0
        };
        self.sprite.set_modulate(
            self.tint
                .lerp(Color::from_rgb(0.96, 0.48, 0.42), hit as f64),
        );
    }
}

fn monster_frame(motion: &Motion<'_>, moving: bool, phase: f32) -> i32 {
    match motion.action {
        "windup" if motion.elapsed < 0.95 => 6,
        "attack" if motion.elapsed < 0.14 => 7,
        "attack" if motion.elapsed < 0.40 => 8,
        "stagger" => 9,
        _ if motion.impact > 0.0 || motion.frozen => 9,
        _ if moving => 2 + (phase * 4.0) as i32,
        _ => ((motion.clock * 1.6) as i32).rem_euclid(2),
    }
}

fn attack_progress(action: &str, elapsed: f32, swing: f32) -> Option<f32> {
    let duration = anim::duration(action);
    if action == "windup" && elapsed < duration {
        return Some(elapsed / duration * 0.375);
    }
    if action == "attack" && elapsed < duration {
        return Some(0.375 + elapsed / duration * 0.625);
    }
    if let Some((contact, _)) = anim::is_slash(action) {
        if elapsed < duration {
            return Some(if elapsed < contact {
                0.375 * elapsed / contact
            } else {
                0.375 + 0.625 * (elapsed - contact) / (duration - contact)
            });
        }
    }
    (swing > 0.0).then(|| (1.0 - swing / 0.3).clamp(0.0, 1.0))
}
