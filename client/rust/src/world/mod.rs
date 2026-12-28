//! The isometric world view: everything drawn in the scene for one game session.
//! It owns Godot nodes under a single root and is rebuilt on every login.

pub mod anim;
mod bridge_test;
pub mod camera;
pub mod effects;
pub mod entities;
pub mod environment;
pub mod grade;
pub mod models;
mod painted;
mod poi;
pub mod resources;
pub mod rig;
pub(crate) mod scenery;
pub mod structures;
pub mod terrain;
pub mod town;

use godot::classes::base_material_3d::{ShadingMode, Transparency};
use godot::classes::{CylinderMesh, Material, MeshInstance3D, StandardMaterial3D};
use godot::prelude::*;

use crate::content::{parse_color, ContentLibrary};
use crate::net::protocol::{Fx, PortalLink};
use crate::net::Catalog;
use crate::session::Session;
use camera::CameraRig;
use effects::Effects;
use entities::{to_world, Entities};
use resources::ResourceField;
use structures::DungeonView;
use terrain::Terrain;
use town::Town;

pub struct WorldView {
    root: Gd<Node3D>,
    terrain: Terrain,
    lighting: environment::Lighting,
    resources: ResourceField,
    town: Town,
    dungeons: Vec<DungeonView>,
    pub entities: Entities,
    effects: Effects,
    pub camera: CameraRig,
    pub grade: grade::Grade,
    destination: Gd<MeshInstance3D>,
}

impl WorldView {
    pub fn new(
        parent: &mut Gd<Node3D>,
        session: &Session,
        depleted: &[usize],
        lib: &ContentLibrary,
    ) -> WorldView {
        let mut root = Node3D::new_alloc();
        root.set_name("World");
        parent.add_child(&root);
        let lighting = environment::build(&mut root);
        terrain::set_heights(session.size, &session.heights);
        let mut terrain = Terrain::build(
            &mut root,
            session.size,
            &session.terrain,
            &session.dungeons,
            lib,
        );
        terrain.show_water_from_both_sides();
        let resources = ResourceField::build(
            &mut root,
            session.size,
            &session.nodes,
            depleted,
            &session.catalog,
            lib,
        );
        let town = Town::build(
            &mut root,
            &session.structures,
            session.size,
            &session.terrain,
            lib,
        );
        structures::build_surface_portals(&mut root, &session.dungeons, lib);
        let mut dungeons: Vec<DungeonView> = session
            .dungeons
            .iter()
            .cloned()
            .map(DungeonView::new)
            .collect();
        for d in &mut dungeons {
            d.rebuild(
                &mut root,
                session.size,
                &session.terrain,
                &session.portals,
                lib,
            );
        }
        let mut entities = Entities::new(&mut root);
        entities.spawn_npcs(&session.npcs, lib);
        let effects = Effects::new(&mut root);
        let camera = CameraRig::new(&mut root);
        let grade = grade::Grade::build(&mut root);
        let destination = move_marker(&mut root);
        WorldView {
            root,
            terrain,
            lighting,
            resources,
            town,
            dungeons,
            entities,
            effects,
            camera,
            grade,
            destination,
        }
    }

    /// Shows or hides the ring under a click-to-move destination.
    pub fn show_destination(&mut self, point: Option<Vector2>) {
        match point {
            Some(p) => {
                let y = terrain::height(p.x, p.y);
                self.destination
                    .set_position(Vector3::new(p.x, y + 0.06, p.y));
                self.destination.set_visible(true);
            }
            None => self.destination.set_visible(false),
        }
    }

    pub fn set_node_alive(&mut self, tile: usize, alive: bool) {
        self.resources.set_alive(tile, alive);
    }

    pub fn rebuild_dungeon(
        &mut self,
        index: usize,
        size: usize,
        codes: &[u8],
        portals: &[PortalLink],
        lib: &ContentLibrary,
    ) {
        let mut root = self.root.clone();
        if let Some(d) = self.dungeons.iter_mut().find(|d| d.info.index == index) {
            d.rebuild(&mut root, size, codes, portals, lib);
        }
    }

    pub fn play_fx(&mut self, fx: &[Fx], _catalog: &Catalog) {
        for f in fx {
            let pos = to_world(f.x, f.y);
            let custom = (!f.color.is_empty()).then(|| parse_color(&f.color));
            let (color, big) = match f.kind.as_str() {
                "swing" => {
                    self.entities.swing_at(f.x, f.y);
                    self.effects.ring(pos, Color::from_rgba(1.0, 1.0, 1.0, 0.5));
                    continue;
                }
                "bolt" => {
                    self.effects.bolt(
                        pos,
                        to_world(f.x2, f.y2),
                        custom.unwrap_or(Color::from_rgb(1.0, 0.6, 0.2)),
                    );
                    continue;
                }
                "nova" => {
                    self.effects
                        .nova(pos, f.r, custom.unwrap_or(Color::from_rgb(1.0, 0.8, 0.4)));
                    continue;
                }
                "shake" => {
                    self.camera.shake(f.r);
                    continue;
                }
                "cast" => {
                    self.entities.swing_at(f.x, f.y);
                    continue;
                }
                "gather" => {
                    self.resources.shake_at(f.x, f.y);
                    (Color::from_rgb(0.75, 1.0, 0.6), false)
                }
                "hit" => (Color::WHITE, f.text.ends_with('!')),
                "hit_fire" => (Color::from_rgb(1.0, 0.55, 0.2), f.text.ends_with('!')),
                "hit_frost" => (Color::from_rgb(0.6, 0.85, 1.0), f.text.ends_with('!')),
                "hit_poison" => (Color::from_rgb(0.6, 1.0, 0.3), f.text.ends_with('!')),
                "hit_shadow" => (Color::from_rgb(0.7, 0.5, 1.0), f.text.ends_with('!')),
                "hit_storm" => (Color::from_rgb(1.0, 0.95, 0.4), f.text.ends_with('!')),
                "hit_holy" => (Color::from_rgb(1.0, 0.95, 0.75), f.text.ends_with('!')),
                "hit_arcane" => (Color::from_rgb(0.75, 0.6, 1.0), f.text.ends_with('!')),
                "hurt" => (Color::from_rgb(1.0, 0.35, 0.3), false),
                "heal" => (Color::from_rgb(0.4, 1.0, 0.4), false),
                "xp" => (Color::from_rgb(0.5, 0.75, 1.0), false),
                "gold" => (Color::from_rgb(1.0, 0.85, 0.2), false),
                "status" => (Color::from_rgb(1.0, 0.75, 1.0), false),
                "level" => (Color::from_rgb(1.0, 0.9, 0.3), true),
                _ => (Color::from_rgb(0.95, 0.95, 0.95), false),
            };
            if f.kind == "level" {
                self.effects
                    .nova(pos, 1.5, Color::from_rgba(1.0, 0.9, 0.3, 0.9));
            }
            if !f.text.is_empty() {
                self.effects.text(pos, &f.text, color, big);
            }
        }
    }

    pub fn update(&mut self, delta: f32, session: &Session) {
        self.terrain.update(delta);
        self.resources.update(delta);
        self.entities.update(delta);
        for (pos, yaw, vertical, delay, color) in self.entities.slashes.drain(..) {
            self.effects.slash(pos, yaw, vertical, delay, color);
        }
        self.effects.update(delta);
        if let Some(p) = self.entities.player_position(session.my_id) {
            let underground = p.y < -5.0;
            let (fog, ambient, density) = match session
                .zone_at(p.x, p.z)
                .and_then(|z| session.catalog.zone(z))
            {
                Some(z) => {
                    let d = match z.biome.as_str() {
                        "swamp" => 0.02,
                        "ash" => 0.016,
                        "coast" => 0.014,
                        "taiga" => 0.013,
                        "snow" => 0.011,
                        "forest" | "highland" => 0.01,
                        "badlands" => 0.009,
                        "savanna" => 0.007,
                        _ => 0.006,
                    };
                    (parse_color(&z.fog), parse_color(&z.ambient), d)
                }
                None => (
                    Color::from_rgb(0.72, 0.75, 0.8),
                    Color::from_rgb(0.55, 0.6, 0.7),
                    0.006,
                ),
            };
            self.lighting.realm = session
                .dungeons
                .iter()
                .find(|d| {
                    d.kind == "dimension"
                        && p.x >= d.x as f32
                        && p.z >= d.y as f32
                        && p.x < (d.x + d.size) as f32
                        && p.z < (d.y + d.size) as f32
                })
                .map(|d| match d.theme.as_str() {
                    "ember" => (
                        Color::from_rgb(0.9, 0.5, 0.35),
                        Color::from_rgb(0.35, 0.1, 0.04),
                    ),
                    _ => (
                        Color::from_rgb(0.55, 0.4, 0.85),
                        Color::from_rgb(0.12, 0.06, 0.2),
                    ),
                });
            let moon = session.you.events.iter().any(|e| e.kind == "bloodmoon");
            let k = (delta * 0.5).min(1.0);
            self.lighting.blood += ((moon as i32 as f32) - self.lighting.blood) * k;
            self.lighting
                .update(delta, session.you.tod, underground, fog, ambient, density);
            self.town.update(session.you.tod, self.lighting.night);
            self.town.animate(delta);
            self.grade.update(self.lighting.night);
            let back = self.camera.back_xz();
            let xz = Vector2::new(p.x, p.z);
            for d in &mut self.dungeons {
                d.reveal(xz, back);
            }
            self.camera.update(delta, p);
            let visible = self.entities.visible_positions(p);
            let view = self.camera.cam.get_basis();
            self.resources.reveal_actors(&visible, view);
            self.town.reveal_actors(&visible, view.col_c(), delta);
            self.terrain.reveal_actors(p, &visible, view);
        }
    }

    pub fn destroy(mut self) {
        self.entities.clear();
        self.root.queue_free();
    }
}

fn move_marker(parent: &mut Gd<Node3D>) -> Gd<MeshInstance3D> {
    let mut mesh = CylinderMesh::new_gd();
    mesh.set_top_radius(0.46);
    mesh.set_bottom_radius(0.46);
    mesh.set_height(0.03);
    mesh.set_radial_segments(24);
    let mut material = StandardMaterial3D::new_gd();
    material.set_shading_mode(ShadingMode::UNSHADED);
    material.set_transparency(Transparency::ALPHA);
    material.set_albedo(Color::from_rgba(0.95, 0.78, 0.35, 0.55));
    let mut marker = MeshInstance3D::new_alloc();
    marker.set_name("MoveMarker");
    marker.set_mesh(&mesh);
    marker.set_material_override(&material.upcast::<Material>());
    marker
        .set_cast_shadows_setting(godot::classes::geometry_instance_3d::ShadowCastingSetting::OFF);
    marker.set_visible(false);
    parent.add_child(&marker);
    marker
}
