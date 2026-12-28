//! Terrain: textured ground tiles in 32x32 chunks (one mesh per terrain type
//! per chunk), coastline walls, an animated water surface, glowing lava,
//! painted ground swatches. Dungeon squares are skipped here;
//! `structures::DungeonView` draws (and redraws) them.

use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::mesh::PrimitiveType;
use godot::classes::{Material, MeshInstance3D, Node3D, Shader, ShaderMaterial, SurfaceTool};
use godot::prelude::*;

use crate::content::ContentLibrary;
use crate::net::protocol::DungeonInfo;

const MAX_CUT_ACTORS: usize = 16;

pub const WATER: u8 = 1;
pub const LAVA: u8 = 15;
const CHUNK: usize = 32;

/// Texture used for each terrain code sent by the server.
pub const TERRAIN_TEXTURES: [&str; 23] = [
    "grass",
    "water",
    "sand",
    "forest",
    "road",
    "rocky",
    "stone",
    "road",
    "road",
    "road",
    "snow",
    "swamp",
    "ash",
    "cobble",
    "cobble",
    "lava",
    "stone_blocks",
    "cobble",
    "grass",
    "forest",
    "grass",
    "sand",
    "rocky",
];

/// Relief-map palette shared by the inset and full world map.
pub fn terrain_color(code: u8) -> Color {
    let (r, g, b) = match code {
        0 => (116, 145, 85),
        1 => (37, 65, 77),
        2 => (191, 157, 110),
        3 => (62, 89, 72),
        4 => (198, 165, 111),
        5 => (119, 108, 99),
        6 => (34, 39, 43),
        7 => (83, 79, 74),
        8 => (146, 185, 193),
        9 => (170, 127, 69),
        10 => (218, 228, 223),
        11 => (76, 110, 97),
        12 => (126, 87, 77),
        13 => (194, 179, 150),
        14 => (135, 91, 73),
        15 => (164, 60, 39),
        16 => (234, 196, 124),
        17 => (141, 122, 102),
        18 => (138, 122, 158),
        19 => (58, 86, 78),
        20 => (176, 158, 78),
        21 => (168, 92, 62),
        22 => (132, 138, 136),
        _ => return Color::MAGENTA,
    };
    Color::from_rgba8(r, g, b, 255)
}

fn terrain_look(code: u8) -> (Color, f32, f32) {
    match code {
        10 => (Color::from_rgb(1.02, 1.04, 1.08), 0.35, 1.0),
        11 => (Color::from_rgb(0.92, 1.0, 0.9), 0.55, 0.0),
        12 => (Color::from_rgb(1.05, 0.92, 0.86), 0.05, 0.0),
        15 => (Color::WHITE, 0.0, 0.0),
        18 => (Color::from_rgb(1.08, 0.96, 1.16), 0.08, 0.0),
        19 => (Color::from_rgb(0.82, 0.96, 0.92), 0.18, 0.0),
        20 => (Color::from_rgb(1.18, 1.08, 0.72), 0.0, 0.0),
        21 => (Color::from_rgb(1.22, 0.86, 0.68), 0.0, 0.0),
        22 => (Color::from_rgb(0.92, 0.98, 1.02), 0.42, 0.0),
        2 => (Color::from_rgb(1.06, 1.0, 0.9), 0.0, 0.0),
        _ => (Color::WHITE, 0.0, 0.0),
    }
}

/// Shared by ground and lava: dither away fragments that sit in front of an
/// actor along the isometric view, so hills stay tall without swallowing mobs.
const CUT_GLSL: &str = r#"
uniform vec3 cam_right = vec3(0.7071, 0.0, -0.7071);
uniform vec3 cam_up = vec3(-0.4082, 0.8165, -0.4082);
uniform vec3 view_axis = vec3(0.5774, 0.5774, 0.5774);
uniform int actor_count = 0;
uniform vec3 actors[16];
varying vec3 world_pos;

float actor_cut() {
    float cut = 0.0;
    for (int i = 0; i < 16; i++) {
        if (i >= actor_count) {
            break;
        }
        vec3 feet = actors[i];
        vec3 chest = feet + vec3(0.0, 0.95, 0.0);
        vec3 delta = world_pos - chest;
        float along = dot(delta, view_axis);
        if (along < 0.22 || along > 20.0) {
            continue;
        }
        float sx = dot(delta, cam_right);
        float sy = dot(delta, cam_up);
        float feet_sy = dot(feet - chest, cam_up) - 0.18;
        float head_sy = dot(feet + vec3(0.0, 2.15, 0.0) - chest, cam_up);
        vec2 p = vec2(sx, sy - 0.5 * (feet_sy + head_sy));
        vec2 half_size = vec2(1.12, 0.5 * (head_sy - feet_sy));
        vec2 d = abs(p) - half_size;
        float sdf = length(max(d, vec2(0.0))) + min(max(d.x, d.y), 0.0);
        cut = max(cut, 1.0 - smoothstep(-0.08, 0.42, sdf));
    }
    return cut;
}

void cut_occluder(vec2 pixel) {
    float cut = actor_cut();
    if (cut <= 0.02) {
        return;
    }
    float dither = fract(sin(dot(pixel, vec2(12.9898, 78.233))) * 43758.5453);
    if (cut > 0.97 || dither < cut) {
        discard;
    }
}
"#;

const TERRAIN_SHADER: &str = r#"
shader_type spatial;
render_mode cull_disabled, specular_schlick_ggx;
uniform sampler2D albedo_tex : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
uniform vec3 tint = vec3(1.0);
uniform float wet = 0.0;
uniform float sparkle = 0.0;
CUT_PLACEHOLDER
void vertex() {
    world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}
void fragment() {
    vec3 tex = texture(albedo_tex, UV).rgb;
    float macro = 0.90 + 0.10 * sin(world_pos.x * 0.19 + world_pos.z * 0.14)
        * cos(world_pos.z * 0.11 - world_pos.x * 0.07);
    float slope = 1.0 - clamp(NORMAL.y, 0.0, 1.0);
    ALBEDO = tex * COLOR.rgb * tint * macro * (1.0 - slope * 0.32);
    if (sparkle > 0.5) {
        float n = fract(sin(dot(floor(world_pos.xz * 7.0), vec2(12.9898, 78.233))) * 43758.5453);
        ALBEDO += vec3(0.22, 0.24, 0.28) * step(0.965, n);
    }
    ROUGHNESS = mix(0.96, 0.38, wet);
    SPECULAR = mix(0.14, 0.62, wet);
    METALLIC = 0.0;
    cut_occluder(FRAGCOORD.xy);
}
"#;

const WATER_SHADER: &str = r#"
shader_type spatial;
render_mode blend_mix, cull_back, specular_schlick_ggx;
uniform sampler2D river : source_color, filter_linear_mipmap, repeat_enable;
varying float wave;
void vertex() {
    float t = TIME;
    vec3 w = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
    wave = sin(w.x * 0.7 + t * 1.2) * 0.5 + cos(w.z * 0.55 + t * 0.9) * 0.5;
    VERTEX.y += wave * 0.05;
}
void fragment() {
    vec2 uv = UV;
    vec2 shift = vec2(sin(uv.y * 8.0 + TIME * 0.8) * 0.012, -TIME * 0.021);
    vec3 paint = texture(river, uv * 1.6 + shift).rgb;
    float fres = pow(1.0 - clamp(dot(NORMAL, VIEW), 0.0, 1.0), 2.2);
    vec3 deep = paint * vec3(0.42, 0.62, 0.72);
    vec3 sky = vec3(0.55, 0.72, 0.84);
    ALBEDO = mix(deep, sky, fres * 0.55) * (0.92 + wave * 0.12);
    float foam = smoothstep(0.28, 0.78, wave) * 0.22;
    ALBEDO = mix(ALBEDO, vec3(0.86, 0.92, 0.95), foam);
    ROUGHNESS = mix(0.08, 0.22, foam);
    METALLIC = 0.0;
    SPECULAR = 0.9;
}
"#;

const LAVA_SHADER: &str = r#"
shader_type spatial;
render_mode cull_back;
uniform sampler2D lava : source_color, filter_linear_mipmap, repeat_enable;
CUT_PLACEHOLDER
void vertex() {
    world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}
void fragment() {
    vec2 uv = UV * 0.5 + vec2(TIME * 0.01, sin(TIME * 0.2) * 0.02);
    vec3 c = texture(lava, uv).rgb;
    float pulse = 0.8 + 0.2 * sin(TIME * 1.5 + UV.x * 3.0);
    ALBEDO = c * 0.3;
    EMISSION = c * c * 3.0 * pulse;
    ROUGHNESS = 0.9;
    cut_occluder(FRAGCOORD.xy);
}
"#;

fn with_cut(shader: &str) -> String {
    shader.replace("CUT_PLACEHOLDER", CUT_GLSL)
}

fn cut_material(
    shader: &Gd<Shader>,
    texture_param: &str,
    texture: &Gd<godot::classes::Texture2D>,
) -> Gd<ShaderMaterial> {
    let mut mat = ShaderMaterial::new_gd();
    mat.set_shader(shader);
    mat.set_shader_parameter(texture_param, &texture.to_variant());
    mat
}

fn paint_ground(mat: &mut Gd<ShaderMaterial>, code: u8) {
    let (tint, wet, sparkle) = terrain_look(code);
    mat.set_shader_parameter("tint", &tint.to_variant());
    mat.set_shader_parameter("wet", &wet.to_variant());
    mat.set_shader_parameter("sparkle", &sparkle.to_variant());
}

fn apply_cut(mat: &mut Gd<ShaderMaterial>, actors: &PackedVector3Array, count: i32, view: Basis) {
    mat.set_shader_parameter("cam_right", &view.col_a().to_variant());
    mat.set_shader_parameter("cam_up", &view.col_b().to_variant());
    mat.set_shader_parameter("view_axis", &view.col_c().to_variant());
    mat.set_shader_parameter("actor_count", &count.to_variant());
    mat.set_shader_parameter("actors", &actors.to_variant());
}

fn shade(x: usize, y: usize) -> f32 {
    let h = (x as u32).wrapping_mul(73_856_093) ^ (y as u32).wrapping_mul(19_349_663);
    let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    let grain = 0.9 + ((h >> 16) & 0xFF) as f32 / 255.0 * 0.16;
    let dx = height(x as f32 + 1.0, y as f32) - height(x as f32 - 1.0, y as f32);
    let dy = height(x as f32, y as f32 + 1.0) - height(x as f32, y as f32 - 1.0);
    let slope = (dx * dx + dy * dy).sqrt();
    (grain * (1.0 - (slope * 0.18).min(0.28))).clamp(0.62, 1.08)
}

pub fn in_dungeon(dungeons: &[DungeonInfo], x: usize, y: usize) -> bool {
    dungeons
        .iter()
        .any(|d| x >= d.x && y >= d.y && x < d.x + d.size && y < d.y + d.size)
}

pub struct Terrain {
    t: f32,
    water_shader: Gd<Shader>,
    cut_mats: Vec<Gd<ShaderMaterial>>,
}

impl Terrain {
    pub fn build(
        parent: &mut Gd<Node3D>,
        size: usize,
        codes: &[u8],
        dungeons: &[DungeonInfo],
        lib: &ContentLibrary,
    ) -> Terrain {
        let mut root = Node3D::new_alloc();
        root.set_name("Terrain");
        let at = |x: i64, y: i64| -> u8 {
            if x < 0 || y < 0 || x >= size as i64 || y >= size as i64 {
                WATER
            } else {
                codes[y as usize * size + x as usize]
            }
        };
        let mut terrain_shader = Shader::new_gd();
        terrain_shader.set_code(&with_cut(TERRAIN_SHADER));
        let mats: Vec<_> = (0..TERRAIN_TEXTURES.len())
            .map(|code| {
                let mut mat = cut_material(
                    &terrain_shader,
                    "albedo_tex",
                    &lib.scenery().terrain_texture(code),
                );
                paint_ground(&mut mat, code as u8);
                mat
            })
            .collect();
        let mut lava_shader = Shader::new_gd();
        lava_shader.set_code(&with_cut(LAVA_SHADER));
        let lava_mat = cut_material(&lava_shader, "lava", &lib.scenery().ground_texture(13));
        let mut cut_mats = mats.clone();
        cut_mats.push(lava_mat.clone());

        for cy in (0..size).step_by(CHUNK) {
            for cx in (0..size).step_by(CHUNK) {
                for (code, mat) in mats.iter().enumerate() {
                    let code = code as u8;
                    if code == WATER || code == 6 {
                        continue;
                    }
                    let mut st = SurfaceTool::new_gd();
                    st.begin(PrimitiveType::TRIANGLES);
                    let mut quads = 0;
                    for y in cy..(cy + CHUNK).min(size) {
                        for x in cx..(cx + CHUNK).min(size) {
                            let c = codes[y * size + x];
                            if c != code || in_dungeon(dungeons, x, y) {
                                continue;
                            }
                            quads += 1;
                            let (fx, fy) = (x as f32, y as f32);
                            let v = |st: &mut Gd<SurfaceTool>, vx: usize, vy: usize| {
                                let s = shade(vx, vy);
                                st.set_color(Color::from_rgb(s, s, s));
                                st.set_uv(Vector2::new(vx as f32 * 0.5, vy as f32 * 0.5));
                                st.add_vertex(Vector3::new(
                                    vx as f32,
                                    height(vx as f32, vy as f32),
                                    vy as f32,
                                ));
                            };
                            for (vx, vy) in [
                                (x, y),
                                (x + 1, y),
                                (x + 1, y + 1),
                                (x, y),
                                (x + 1, y + 1),
                                (x, y + 1),
                            ] {
                                v(&mut st, vx, vy);
                            }
                            // Coast walls where land meets water.
                            let (ix, iy) = (x as i64, y as i64);
                            let shore = |ax: f32, az: f32| Vector3::new(ax, height(ax, az), az);
                            let walls = [
                                (at(ix, iy - 1), shore(fx, fy), shore(fx + 1.0, fy)),
                                (
                                    at(ix, iy + 1),
                                    shore(fx, fy + 1.0),
                                    shore(fx + 1.0, fy + 1.0),
                                ),
                                (at(ix - 1, iy), shore(fx, fy), shore(fx, fy + 1.0)),
                                (
                                    at(ix + 1, iy),
                                    shore(fx + 1.0, fy),
                                    shore(fx + 1.0, fy + 1.0),
                                ),
                            ];
                            for (n, a, b) in walls {
                                if n != WATER {
                                    continue;
                                }
                                let foot = |p: Vector3| Vector3::new(p.x, -0.28, p.z);
                                let (af, bf) = (foot(a), foot(b));
                                for (p, uv) in [
                                    (a, Vector2::new(0.0, 0.0)),
                                    (b, Vector2::new(0.5, 0.0)),
                                    (bf, Vector2::new(0.5, 0.5)),
                                    (a, Vector2::new(0.0, 0.0)),
                                    (bf, Vector2::new(0.5, 0.5)),
                                    (af, Vector2::new(0.0, 0.5)),
                                ] {
                                    st.set_color(Color::from_rgb(0.7, 0.66, 0.6));
                                    st.set_uv(uv);
                                    st.add_vertex(p);
                                }
                            }
                        }
                    }
                    if quads == 0 {
                        continue;
                    }
                    st.index();
                    st.generate_normals();
                    st.generate_tangents();
                    if let Some(mesh) = st.commit() {
                        let mut mi = MeshInstance3D::new_alloc();
                        mi.set_mesh(&mesh);
                        if code == LAVA {
                            mi.set_material_override(&lava_mat.clone().upcast::<Material>());
                        } else {
                            mi.set_material_override(&mat.clone().upcast::<Material>());
                        }
                        root.add_child(&mi);
                    }
                }
            }
        }

        // Water: one surface with a ripple shader, slightly below the land.
        let mut shader = Shader::new_gd();
        shader.set_code(WATER_SHADER);
        let mut water = ShaderMaterial::new_gd();
        water.set_shader(&shader);
        water.set_shader_parameter("river", &lib.scenery().ground_texture(1).to_variant());
        let mut ocean_mesh = SurfaceTool::new_gd();
        ocean_mesh.begin(PrimitiveType::TRIANGLES);
        let mut any = false;
        for y in 0..size {
            for x in 0..size {
                if codes[y * size + x] != WATER && codes[y * size + x] != 16 {
                    continue;
                }
                any = true;
                for (dx, dy) in [(0, 0), (1, 1), (1, 0), (0, 0), (0, 1), (1, 1)] {
                    ocean_mesh.set_normal(Vector3::UP);
                    ocean_mesh.set_uv(Vector2::new((x + dx) as f32 / 6.0, (y + dy) as f32 / 6.0));
                    ocean_mesh.add_vertex(Vector3::new((x + dx) as f32, -0.28, (y + dy) as f32));
                }
            }
        }
        // A wide sea beyond the map edge so the island floats in an ocean.
        let n = size as f32;
        for (x0, z0, x1, z1) in [
            (-200.0, -200.0, n + 200.0, 0.0),
            (-200.0, n, n + 200.0, n + 200.0),
            (-200.0, 0.0, 0.0, n),
            (n, 0.0, n + 200.0, n),
        ] {
            for (vx, vz) in [(x0, z0), (x1, z1), (x1, z0), (x0, z0), (x0, z1), (x1, z1)] {
                ocean_mesh.set_normal(Vector3::UP);
                ocean_mesh.set_uv(Vector2::new(vx / 6.0, vz / 6.0));
                ocean_mesh.add_vertex(Vector3::new(vx, -0.28, vz));
            }
        }
        if any || size > 0 {
            ocean_mesh.generate_tangents();
            if let Some(mesh) = ocean_mesh.commit() {
                let mut ocean = MeshInstance3D::new_alloc();
                ocean.set_mesh(&mesh);
                ocean.set_material_override(&water.upcast::<Material>());
                ocean.set_cast_shadows_setting(ShadowCastingSetting::OFF);
                root.add_child(&ocean);
            }
        }
        parent.add_child(&root);
        Terrain {
            t: 0.0,
            water_shader: shader,
            cut_mats,
        }
    }

    /// Punch a dithered window through hills that stand between the camera and
    /// nearby actors. The landform itself stays as uneven as the heightmap.
    pub fn reveal_actors(&mut self, origin: Vector3, positions: &[Vector3], view: Basis) {
        let mut nearest: Vec<Vector3> = positions.to_vec();
        nearest.sort_by(|a, b| {
            a.distance_squared_to(origin)
                .total_cmp(&b.distance_squared_to(origin))
        });
        nearest.truncate(MAX_CUT_ACTORS);
        let count = nearest.len() as i32;
        let mut packed = PackedVector3Array::new();
        for pos in nearest {
            packed.push(pos);
        }
        while packed.len() < MAX_CUT_ACTORS {
            packed.push(Vector3::ZERO);
        }
        for mat in &mut self.cut_mats {
            apply_cut(mat, &packed, count, view);
        }
    }

    pub(super) fn show_water_from_both_sides(&mut self) {
        self.water_shader
            .set_code(&WATER_SHADER.replace("cull_back", "cull_disabled"));
    }

    pub fn update(&mut self, delta: f32) {
        self.t += delta;
    }
}

// Height data belongs to the currently displayed world on Godot's main thread.
// Shared sampling keeps entities, resources, effects and mesh vertices aligned.
thread_local! {
    static HEIGHTS: std::cell::RefCell<(usize, Vec<f32>)> = const { std::cell::RefCell::new((0, Vec::new())) };
}

pub fn set_heights(size: usize, values: &[f32]) {
    HEIGHTS.with(|h| *h.borrow_mut() = (size, values.to_vec()));
}

pub fn height(x: f32, y: f32) -> f32 {
    HEIGHTS.with(|h| {
        let h = h.borrow();
        let n = h.0;
        if n == 0 || h.1.len() != (n + 1) * (n + 1) {
            return 0.0;
        }
        let x = x.clamp(0.0, n as f32 - 0.001);
        let y = y.clamp(0.0, n as f32 - 0.001);
        let ix = x.floor() as usize;
        let iy = y.floor() as usize;
        let u = x - ix as f32;
        let v = y - iy as f32;
        let a = h.1[iy * (n + 1) + ix];
        let b = h.1[iy * (n + 1) + ix + 1];
        let c = h.1[(iy + 1) * (n + 1) + ix + 1];
        let d = h.1[(iy + 1) * (n + 1) + ix];
        if u >= v {
            a + u * (b - a) + v * (c - b)
        } else {
            a + u * (c - d) + v * (d - a)
        }
    })
}
