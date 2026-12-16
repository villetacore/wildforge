//! Dungeons (rebuilt whenever the server reshuffles one) and the portal
//! arches that lead into them from the surface.

use godot::classes::base_material_3d::BillboardMode;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::label_3d::DrawFlags;
use godot::classes::light_3d::Param;
use godot::classes::mesh::PrimitiveType;
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{
    Label3D, Material, MeshInstance3D, MultiMesh, MultiMeshInstance3D, Node3D, SurfaceTool,
};
use godot::prelude::*;

use super::models::{self, at, cube, cylinder};
use super::terrain;
use crate::content::ContentLibrary;
use crate::net::protocol::{DungeonInfo, PortalLink};

fn theme(t: &str) -> (&'static str, &'static str, Color, Color) {
    // wall texture, floor texture, wall tint, torch color
    match t {
        "nest" => (
            "rocky",
            "forest",
            Color::from_rgb(0.55, 0.5, 0.45),
            Color::from_rgb(0.6, 1.0, 0.4),
        ),
        "ice" => (
            "ice",
            "snow",
            Color::from_rgb(0.8, 0.9, 1.0),
            Color::from_rgb(0.5, 0.8, 1.0),
        ),
        "forge" => (
            "stone_blocks",
            "ash",
            Color::from_rgb(0.45, 0.38, 0.35),
            Color::from_rgb(1.0, 0.45, 0.15),
        ),
        "sunken" => (
            "moss",
            "swamp",
            Color::from_rgb(0.6, 0.7, 0.55),
            Color::from_rgb(0.4, 0.9, 0.7),
        ),
        "mine" => (
            "rocky",
            "cobble",
            Color::from_rgb(0.62, 0.55, 0.48),
            Color::from_rgb(1.0, 0.7, 0.35),
        ),
        "cave" => (
            "rocky",
            "forest",
            Color::from_rgb(0.5, 0.48, 0.42),
            Color::from_rgb(0.95, 0.6, 0.3),
        ),
        "shadow" => (
            "rocky",
            "ash",
            Color::from_rgb(0.28, 0.22, 0.38),
            Color::from_rgb(0.6, 0.3, 1.0),
        ),
        "ember" => (
            "rocky",
            "lava",
            Color::from_rgb(0.38, 0.22, 0.18),
            Color::from_rgb(1.0, 0.42, 0.1),
        ),
        "tomb" => (
            "sandstone",
            "sand",
            Color::from_rgb(0.9, 0.8, 0.65),
            Color::from_rgb(1.0, 0.75, 0.35),
        ),
        _ => (
            "stone_blocks",
            "cobble",
            Color::from_rgb(0.62, 0.6, 0.58),
            Color::from_rgb(1.0, 0.62, 0.3),
        ),
    }
}

fn portal_arch(root: &mut Gd<Node3D>, lib: &ContentLibrary, p: Vector3, label: &str, color: Color) {
    let stone = lib.material_world("stone_blocks", Color::from_rgb(0.7, 0.68, 0.64), 0.45);
    for off in [-0.95, 0.95] {
        root.add_child(&models::instance(
            &cube(Vector3::new(0.45, 2.8, 0.55)),
            &stone,
            at(p + Vector3::new(off, 1.4, 0.0)),
        ));
    }
    root.add_child(&models::instance(
        &cube(Vector3::new(2.4, 0.45, 0.6)),
        &stone,
        at(p + Vector3::UP * 2.85),
    ));
    let mut veil = models::instance(
        &cube(Vector3::new(1.45, 2.5, 0.05)),
        &models::ghost_material(Color::from_rgba(color.r, color.g, color.b, 0.45)),
        at(p + Vector3::UP * 1.3),
    );
    veil.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    root.add_child(&veil);
    let mut l = models::light(color, 1.6, 8.0);
    l.set_position(p + Vector3::UP * 2.0);
    root.add_child(&l);
    let mut text = Label3D::new_alloc();
    text.set_text(label);
    text.set_billboard_mode(BillboardMode::ENABLED);
    text.set_draw_flag(DrawFlags::DISABLE_DEPTH_TEST, true);
    text.set_position(p + Vector3::UP * 3.5);
    text.set_font_size(28);
    text.set_outline_size(9);
    text.set_draw_flag(DrawFlags::FIXED_SIZE, true);
    text.set_pixel_size(0.0012);
    text.set_visibility_range_end(40.0);
    text.set_modulate(Color::from_rgb(0.75, 0.95, 1.0));
    root.add_child(&text);
}

fn entrance_label(root: &mut Gd<Node3D>, p: Vector3, name: &str) {
    let mut text = Label3D::new_alloc();
    text.set_text(&format!(
        "{}\n{}",
        crate::i18n::tr(name),
        crate::i18n::tr("E · Enter")
    ));
    text.set_billboard_mode(BillboardMode::ENABLED);
    text.set_draw_flag(DrawFlags::DISABLE_DEPTH_TEST, true);
    text.set_position(p + Vector3::UP * 3.9);
    text.set_font_size(28);
    text.set_outline_size(9);
    text.set_draw_flag(DrawFlags::FIXED_SIZE, true);
    text.set_pixel_size(0.0012);
    text.set_visibility_range_end(40.0);
    text.set_modulate(Color::from_rgb(0.9, 0.8, 1.0));
    root.add_child(&text);
}

/// Builds the surface arches leading into each dungeon.
pub fn build_surface_portals(
    parent: &mut Gd<Node3D>,
    dungeons: &[DungeonInfo],
    lib: &ContentLibrary,
) {
    let mut root = Node3D::new_alloc();
    root.set_name("Portals");
    for d in dungeons {
        let p = Vector3::new(
            d.surface_x,
            terrain::height(d.surface_x, d.surface_y),
            d.surface_y,
        );
        // Caves and rifts have their own entrance models (see poi.rs).
        if d.kind == "cave" || d.kind == "dimension" {
            entrance_label(&mut root, p, &d.name);
            continue;
        }
        portal_arch(
            &mut root,
            lib,
            p,
            &format!(
                "{}\n{}",
                crate::i18n::tr(&d.name),
                crate::i18n::tr("E · Enter")
            ),
            Color::from_rgb(0.4, 0.75, 1.0),
        );
    }
    parent.add_child(&root);
}

pub struct DungeonView {
    pub info: DungeonInfo,
    root: Option<Gd<Node3D>>,
    /// Wall cubes, so the camera-facing ones can drop while the player is inside.
    walls: Vec<Transform3D>,
    wall_mesh: Option<Gd<MultiMesh>>,
    caps: Vec<Option<(i32, Transform3D)>>,
    cap_mesh: Option<Gd<MultiMesh>>,
    wall_hidden: Vec<bool>,
}

impl DungeonView {
    pub fn new(info: DungeonInfo) -> DungeonView {
        DungeonView {
            info,
            root: None,
            walls: Vec::new(),
            wall_mesh: None,
            caps: Vec::new(),
            cap_mesh: None,
            wall_hidden: Vec::new(),
        }
    }

    /// Hides masonry that sits between the isometric camera and the player.
    /// Walls on the far side stay, so a corridor still reads as a room.
    pub fn reveal(&mut self, player: Vector2, back: Vector2) {
        if self.wall_mesh.is_none() {
            return;
        }
        let d = &self.info;
        let inside = player.x >= d.x as f32
            && player.y >= d.y as f32
            && player.x < (d.x + d.size) as f32
            && player.y < (d.y + d.size) as f32;
        let mut changes = Vec::new();
        for (i, base) in self.walls.iter().enumerate() {
            let to_wall = Vector2::new(base.origin.x, base.origin.z) - player;
            let hide = inside && to_wall.length_squared() < 5.5 * 5.5 && to_wall.dot(back) > 0.2;
            if self.wall_hidden.get(i).copied() == Some(hide) {
                continue;
            }
            let tf = if hide {
                // Wall cubes are 3.8 tall and centered 1.9 above the floor.
                let floor = base.origin.y - 1.9;
                Transform3D::new(
                    Basis::from_scale(Vector3::new(1.0, 0.05, 1.0)),
                    Vector3::new(base.origin.x, floor + 0.025, base.origin.z),
                )
            } else {
                *base
            };
            changes.push((i, hide, tf));
        }
        for (i, hide, tf) in changes {
            self.wall_hidden[i] = hide;
            if let Some(mesh) = &mut self.wall_mesh {
                mesh.set_instance_transform(i as i32, tf);
            }
            if let (Some(mesh), Some((index, base))) = (&mut self.cap_mesh, self.caps[i]) {
                let cap = if hide {
                    Transform3D::new(Basis::from_scale(Vector3::splat(0.01)), tf.origin)
                } else {
                    base
                };
                mesh.set_instance_transform(index, cap);
            }
        }
    }

    /// (Re)builds the dungeon from the current terrain codes.
    pub fn rebuild(
        &mut self,
        parent: &mut Gd<Node3D>,
        size: usize,
        codes: &[u8],
        portals: &[PortalLink],
        lib: &ContentLibrary,
    ) {
        if let Some(mut r) = self.root.take() {
            r.queue_free();
        }
        self.walls.clear();
        self.wall_mesh = None;
        self.caps.clear();
        self.cap_mesh = None;
        self.wall_hidden.clear();
        let d = &self.info;
        let (wall_tex, floor_tex, tint, torch) = theme(&d.theme);
        let mut root = Node3D::new_alloc();
        root.set_name(&format!("Dungeon{}", d.index));
        let wall_mat = lib.material_world(wall_tex, tint, 0.45);
        let floor_mat = lib.material(floor_tex, tint.lightened(0.1), 1.0, true);
        let dimension = d.kind == "dimension";
        let code = |x: usize, y: usize| -> u8 {
            if x >= size || y >= size {
                6
            } else {
                codes[y * size + x]
            }
        };
        let floor_y = terrain::height(d.x as f32 + 1.0, d.y as f32 + 1.0);
        let mut st = SurfaceTool::new_gd();
        st.begin(PrimitiveType::TRIANGLES);
        let mut walls = Vec::new();
        let mut caps = Vec::new();
        let mut torches = 0;
        for y in d.y..d.y + d.size {
            for x in d.x..d.x + d.size {
                let c = code(x, y);
                let open = |cc: u8| matches!(cc, 7..=9);
                if open(c) {
                    for (vx, vy) in [
                        (x, y),
                        (x + 1, y),
                        (x + 1, y + 1),
                        (x, y),
                        (x + 1, y + 1),
                        (x, y + 1),
                    ] {
                        st.set_color(Color::from_rgb(0.95, 0.95, 0.95));
                        st.set_normal(Vector3::UP);
                        st.set_uv(Vector2::new(vx as f32 * 0.5, vy as f32 * 0.5));
                        st.add_vertex(Vector3::new(vx as f32, floor_y, vy as f32));
                    }
                    let p = Vector3::new(x as f32 + 0.5, floor_y, y as f32 + 0.5);
                    // Other dimensions: floating glowing shards above the floor.
                    if dimension && c == 7 && (x * 13 + y * 7) % 41 == 0 {
                        let h = 1.8 + ((x * 31 + y * 17) % 10) as f32 * 0.22;
                        let mut shard = models::instance(
                            &cube(Vector3::new(0.14, 0.38, 0.14)),
                            &models::glow_material(torch, 1.3),
                            Transform3D::new(
                                Basis::from_euler(
                                    godot::builtin::EulerOrder::YXZ,
                                    Vector3::new(0.5, (x + y) as f32, 0.3),
                                ),
                                p + Vector3::UP * h,
                            ),
                        );
                        shard.set_cast_shadows_setting(ShadowCastingSetting::OFF);
                        root.add_child(&shard);
                        if (x + y) % 3 == 0 {
                            let mut l = models::light(torch, 1.6, 8.0);
                            l.set_position(p + Vector3::UP * h);
                            root.add_child(&l);
                        }
                    }
                    if c == 9 {
                        let part = lib.scenery().prop(15, Vector2::new(1.1, 0.95));
                        root.add_child(&models::instance(
                            &part.mesh,
                            &part.material,
                            at(p) * part.local,
                        ));
                        let mut l = models::light(Color::from_rgb(1.0, 0.75, 0.3), 0.9, 4.0);
                        l.set_position(p + Vector3::UP * 1.2);
                        root.add_child(&l);
                    }
                    continue;
                }
                if c != 6 {
                    continue;
                }
                // Only expose masonry adjacent to playable floor.
                let neighbours = [(1isize, 0isize), (-1, 0), (0, 1), (0, -1)];
                let exposed: Vec<(isize, isize)> = neighbours
                    .iter()
                    .copied()
                    .filter(|(dx, dy)| {
                        let xx = x as isize + dx;
                        let yy = y as isize + dy;
                        xx >= 0 && yy >= 0 && open(code(xx as usize, yy as usize))
                    })
                    .collect();
                if exposed.is_empty() {
                    continue;
                }
                let p = Vector3::new(x as f32 + 0.5, floor_y, y as f32 + 0.5);
                walls.push(at(p + Vector3::UP * 1.9));
                let cap = ((x + y) % 2 == 0).then(|| {
                    let tf = at(p + Vector3::UP * 3.95);
                    let index = caps.len() as i32;
                    caps.push(tf);
                    (index, tf)
                });
                self.caps.push(cap);
                // Torches on some exposed faces.
                if (x * 7 + y * 13) % 11 == 0 && torches < if dimension { 25 } else { 40 } {
                    torches += 1;
                    let (dx, dy) = exposed[0];
                    let tp = p + Vector3::new(dx as f32 * 0.55, 1.9, dy as f32 * 0.55);
                    root.add_child(&models::instance(
                        &cylinder(0.04, 0.03, 0.4, 6),
                        &lib.material("wood", Color::WHITE, 1.0, false),
                        at(tp),
                    ));
                    root.add_child(&models::instance(
                        &models::sphere(0.09, 0.18, 8, 4),
                        &models::glow_material(torch, 4.0),
                        at(tp + Vector3::UP * 0.25),
                    ));
                    let mut l = models::light(torch, 2.2, 9.0);
                    l.set_position(tp + Vector3::UP * 0.4);
                    l.set_param(Param::ATTENUATION, 1.3);
                    root.add_child(&l);
                }
            }
        }
        st.generate_tangents();
        if let Some(mesh) = st.commit() {
            let mut mi = MeshInstance3D::new_alloc();
            mi.set_mesh(&mesh);
            mi.set_material_override(&floor_mat.upcast::<Material>());
            root.add_child(&mi);
        }
        for (kind, tfs, mesh) in [
            ("wall", &walls, cube(Vector3::new(1.0, 3.8, 1.0))),
            ("cap", &caps, cube(Vector3::new(0.6, 0.4, 0.6))),
        ] {
            if tfs.is_empty() {
                continue;
            }
            let mut mm = MultiMesh::new_gd();
            mm.set_transform_format(TransformFormat::TRANSFORM_3D);
            mm.set_mesh(&mesh);
            mm.set_instance_count(tfs.len() as i32);
            for (i, tf) in tfs.iter().enumerate() {
                mm.set_instance_transform(i as i32, *tf);
            }
            let mut mmi = MultiMeshInstance3D::new_alloc();
            mmi.set_multimesh(&mm);
            mmi.set_material_override(&wall_mat.clone().upcast::<Material>());
            root.add_child(&mmi);
            if kind == "wall" {
                self.walls.clone_from(tfs);
                self.wall_hidden = vec![false; tfs.len()];
                self.wall_mesh = Some(mm);
            } else {
                self.cap_mesh = Some(mm);
            }
        }
        // Exit arch: the portal link whose source lies inside this dungeon.
        for link in portals {
            let inside = link.x >= d.x as f32
                && link.y >= d.y as f32
                && link.x < (d.x + d.size) as f32
                && link.y < (d.y + d.size) as f32;
            if inside {
                portal_arch(
                    &mut root,
                    lib,
                    Vector3::new(link.x, floor_y, link.y),
                    &format!(
                        "{}\n{}",
                        crate::i18n::tr(&d.name),
                        crate::i18n::tr(if dimension {
                            "E · Return to your world"
                        } else {
                            "E · Return to the surface"
                        })
                    ),
                    Color::from_rgb(0.35, 0.65, 0.8),
                );
            }
        }
        parent.add_child(&root);
        self.root = Some(root);
    }
}
