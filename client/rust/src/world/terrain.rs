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

pub const WATER: u8 = 1;
pub const LAVA: u8 = 15;
const CHUNK: usize = 32;

/// Texture used for each terrain code sent by the server.
pub const TERRAIN_TEXTURES: [&str; 18] = [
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
        _ => return Color::MAGENTA,
    };
    Color::from_rgba8(r, g, b, 255)
}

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
    ALBEDO = paint * (0.9 + wave * 0.10);
    ROUGHNESS = 0.06;
    METALLIC = 0.0;
    SPECULAR = 0.8;
}
"#;

const LAVA_SHADER: &str = r#"
shader_type spatial;
render_mode cull_back;
uniform sampler2D lava : source_color, filter_linear_mipmap, repeat_enable;
void fragment() {
    vec2 uv = UV * 0.5 + vec2(TIME * 0.01, sin(TIME * 0.2) * 0.02);
    vec3 c = texture(lava, uv).rgb;
    float pulse = 0.8 + 0.2 * sin(TIME * 1.5 + UV.x * 3.0);
    ALBEDO = c * 0.3;
    EMISSION = c * c * 3.0 * pulse;
    ROUGHNESS = 0.9;
}
"#;

fn shade(x: usize, y: usize) -> f32 {
    let h = (x as u32).wrapping_mul(73_856_093) ^ (y as u32).wrapping_mul(19_349_663);
    let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    0.9 + ((h >> 16) & 0xFF) as f32 / 255.0 * 0.16
}

pub fn in_dungeon(dungeons: &[DungeonInfo], x: usize, y: usize) -> bool {
    dungeons
        .iter()
        .any(|d| x >= d.x && y >= d.y && x < d.x + d.size && y < d.y + d.size)
}

pub struct Terrain {
    t: f32,
    water_shader: Gd<Shader>,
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
        let mats: Vec<_> = (0..TERRAIN_TEXTURES.len())
            .map(|code| lib.scenery().terrain(code))
            .collect();
        let mut lava_shader = Shader::new_gd();
        lava_shader.set_code(LAVA_SHADER);
        let mut lava_mat = ShaderMaterial::new_gd();
        lava_mat.set_shader(&lava_shader);
        lava_mat.set_shader_parameter("lava", &lib.scenery().ground_texture(13).to_variant());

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
