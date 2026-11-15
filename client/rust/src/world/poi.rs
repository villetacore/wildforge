//! Points of interest in the wilds: camps with tents and fires, farmsteads
//! with windmills and fields, ruins, shrines, cauldrons, mine and cave
//! mouths, rifts into other dimensions and the waystones of fast travel.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::light_3d::Param;
use godot::classes::Node3D;
use godot::prelude::*;

use super::models::{self, at, cube, cylinder, rot, sphere, torus, trs};
use super::town::Ctx;
use crate::net::protocol::Structure;

fn hash(x: i32, y: i32, salt: i32) -> f32 {
    let mut h = (x as u32)
        .wrapping_mul(374761393)
        .wrapping_add((y as u32).wrapping_mul(668265263))
        .wrapping_add((salt as u32).wrapping_mul(2246822519));
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    (h ^ (h >> 16)) as f32 / u32::MAX as f32
}

/// Yaw that turns +Z toward a structure's door side.
fn door_yaw(door: i32) -> f32 {
    match door {
        0 => PI,
        1 => FRAC_PI_2,
        3 => -FRAC_PI_2,
        _ => 0.0,
    }
}

fn pivot(ctx: &mut Ctx, tf: Transform3D) -> Gd<Node3D> {
    let mut p = Node3D::new_alloc();
    p.set_transform(tf);
    ctx.root.add_child(&p);
    p
}

fn add_to(
    parent: &mut Gd<Node3D>,
    mesh: Gd<godot::classes::Mesh>,
    mat: &Gd<godot::classes::StandardMaterial3D>,
    tf: Transform3D,
) {
    parent.add_child(&models::instance(&mesh, mat, tf));
}

fn fire(ctx: &mut Ctx, pos: Vector3, scale: f32, color: Color) {
    let flame = models::glow_material(color, 5.0);
    let mut f = ctx.add(
        sphere(0.16 * scale, 0.5 * scale, 8, 4),
        &flame,
        at(pos + Vector3::UP * 0.2 * scale),
    );
    f.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    let mut core = ctx.add(
        sphere(0.09 * scale, 0.3 * scale, 6, 3),
        &models::glow_material(Color::from_rgb(1.0, 0.95, 0.6), 6.0),
        at(pos + Vector3::UP * 0.18 * scale),
    );
    core.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    let mut l = models::light(color, 1.8 * scale, 7.0 * scale);
    l.set_position(pos + Vector3::UP * 0.7 * scale);
    l.set_param(Param::ATTENUATION, 1.2);
    ctx.root.add_child(&l);
    ctx.flames.push((l, 1.8 * scale));
}

fn campfire(ctx: &mut Ctx, pos: Vector3) {
    let stone = ctx.mat("stone", "#8a8680", 1.0);
    for i in 0..9 {
        let a = i as f32 / 9.0 * TAU;
        ctx.add(
            sphere(0.13, 0.18, 6, 3),
            &stone,
            at(pos + Vector3::new(a.cos() * 0.5, 0.06, a.sin() * 0.5)),
        );
    }
    let wood = ctx.mat("wood", "#5a3a22", 1.0);
    for yaw in [0.3f32, 1.9, 3.3] {
        ctx.add(
            cylinder(0.06, 0.07, 0.8, 6),
            &wood,
            rot(
                pos + Vector3::UP * 0.12,
                Vector3::new(FRAC_PI_2 - 0.25, yaw, 0.0),
                Vector3::ONE,
            ),
        );
    }
    fire(
        ctx,
        pos + Vector3::UP * 0.05,
        1.0,
        Color::from_rgb(1.0, 0.55, 0.2),
    );
    // A log to sit on.
    ctx.add(
        cylinder(0.16, 0.16, 1.3, 8),
        &wood,
        rot(
            pos + Vector3::new(0.0, 0.16, 1.2),
            Vector3::new(0.0, 0.0, FRAC_PI_2),
            Vector3::ONE,
        ),
    );
}

fn tent(ctx: &mut Ctx, s: &Structure, c: Vector3) {
    let color = match s.style.as_str() {
        "sandstone" => "#d8c49a",
        "basalt" => "#4a2e3a",
        "nordic" => "#8a7a6a",
        "stilts" => "#5a6a4a",
        _ => "#7a4a32",
    };
    let cloth = ctx.mat("cloth", color, 1.0);
    let size = s.w.min(s.h) as f32 * 0.95;
    let yaw = door_yaw(s.door);
    let mut p = pivot(ctx, trs(c, yaw, Vector3::ONE));
    // Ridge tent: two sloped panels and triangular ends.
    let h = size * 0.85;
    for side in [-1.0f32, 1.0] {
        add_to(
            &mut p,
            cube(Vector3::new(0.04, size * 0.78, size)),
            &cloth,
            rot(
                Vector3::new(side * size * 0.27, h * 0.48, 0.0),
                Vector3::new(0.0, 0.0, side * 0.72),
                Vector3::ONE,
            ),
        );
    }
    let back = ctx.mat("cloth", color, 1.0);
    add_to(
        &mut p,
        cylinder(0.0, size * 0.55, h, 3),
        &back,
        rot(
            Vector3::new(0.0, h * 0.5, -size * 0.47),
            Vector3::new(0.0, PI / 6.0, 0.0),
            Vector3::new(1.0, 1.0, 0.08),
        ),
    );
    let dark = ctx.mat("cloth", "#1a1410", 1.0);
    add_to(
        &mut p,
        cylinder(0.0, size * 0.3, h * 0.65, 3),
        &dark,
        rot(
            Vector3::new(0.0, h * 0.32, size * 0.48),
            Vector3::new(0.0, PI / 6.0, 0.0),
            Vector3::new(1.0, 1.0, 0.05),
        ),
    );
    let wood = ctx.mat("wood", "#6a4a2a", 1.0);
    for z in [-0.5f32, 0.5] {
        add_to(
            &mut p,
            cylinder(0.04, 0.04, h + 0.2, 6),
            &wood,
            at(Vector3::new(0.0, (h + 0.2) / 2.0, z * size)),
        );
    }
}

fn windmill(ctx: &mut Ctx, s: &Structure, c: Vector3) {
    let stone = ctx.mat(
        "stone_blocks",
        if s.wall.is_empty() {
            "#d8d0c0"
        } else {
            &s.wall
        },
        1.0,
    );
    let wood = ctx.mat("wood", "#6a4628", 1.0);
    let r = s.w as f32 * 0.42;
    ctx.add(
        cylinder(r * 0.78, r, 3.6, 12),
        &stone,
        at(c + Vector3::UP * 1.8),
    );
    ctx.add(
        cylinder(0.0, r * 0.95, 1.5, 12),
        &wood,
        at(c + Vector3::UP * 4.35),
    );
    let yaw = door_yaw(s.door);
    let out = Basis::from_axis_angle(Vector3::UP, yaw) * Vector3::new(0.0, 0.0, 1.0);
    let hub = c + Vector3::UP * 3.7 + out * (r * 0.95);
    let mut blades = pivot(ctx, trs(hub, yaw, Vector3::ONE));
    let sail = ctx.mat("cloth", "#e8e0c8", 1.0);
    add_to(
        &mut blades,
        cylinder(0.12, 0.12, 0.3, 8),
        &wood,
        rot(
            Vector3::ZERO,
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::ONE,
        ),
    );
    for i in 0..4 {
        let a = i as f32 * FRAC_PI_2;
        let dir = Vector3::new(a.cos(), a.sin(), 0.0);
        add_to(
            &mut blades,
            cube(Vector3::new(0.08, 2.4, 0.06)),
            &wood,
            rot(
                dir * 1.2 + Vector3::BACK * 0.12,
                Vector3::new(0.0, 0.0, a - FRAC_PI_2),
                Vector3::ONE,
            ),
        );
        add_to(
            &mut blades,
            cube(Vector3::new(0.55, 1.9, 0.02)),
            &sail,
            rot(
                dir * 1.35 + Vector3::new(-dir.y, dir.x, 0.0) * 0.3 + Vector3::BACK * 0.14,
                Vector3::new(0.0, 0.0, a - FRAC_PI_2),
                Vector3::ONE,
            ),
        );
    }
    ctx.spinners
        .push((blades, Vector3::new(0.0, 0.0, 1.0), 0.7));
    // Door.
    ctx.add(
        cube(Vector3::new(0.7, 1.2, 0.08)),
        &wood,
        trs(c + Vector3::UP * 0.6 + out * (r - 0.02), yaw, Vector3::ONE),
    );
}

fn field(ctx: &mut Ctx, s: &Structure, c: Vector3) {
    let soil = ctx.mat("swamp", "#5a4030", 1.0);
    let (w, d) = (s.w as f32, s.h as f32);
    ctx.add(
        cube(Vector3::new(w - 0.2, 0.06, d - 0.2)),
        &soil,
        at(c + Vector3::UP * 0.03),
    );
    let gold = hash(s.x, s.y, 4) < 0.5;
    let crop = ctx.mat("grass", if gold { "#d0b050" } else { "#6a9a3a" }, 1.0);
    let rows = (d / 0.7) as i32;
    for i in 0..rows {
        let z = -d / 2.0 + 0.45 + i as f32 * 0.7;
        ctx.add(
            cube(Vector3::new(w - 0.5, 0.45, 0.22)),
            &crop,
            at(c + Vector3::new(0.0, 0.25, z)),
        );
    }
    // A scarecrow.
    let wood = ctx.mat("wood", "#6a4a2a", 1.0);
    let rag = ctx.mat("cloth", "#7a5a3a", 1.0);
    let sp = c + Vector3::new(w * 0.3, 0.0, 0.0);
    ctx.add(
        cylinder(0.04, 0.04, 1.9, 6),
        &wood,
        at(sp + Vector3::UP * 0.95),
    );
    ctx.add(
        cube(Vector3::new(1.1, 0.06, 0.06)),
        &wood,
        at(sp + Vector3::UP * 1.45),
    );
    ctx.add(
        cube(Vector3::new(0.4, 0.6, 0.2)),
        &rag,
        at(sp + Vector3::UP * 1.3),
    );
    ctx.add(sphere(0.15, 0.3, 8, 4), &rag, at(sp + Vector3::UP * 1.78));
    ctx.add(
        cylinder(0.0, 0.3, 0.2, 10),
        &ctx.mat("cloth", "#c8a860", 1.0),
        at(sp + Vector3::UP * 1.95),
    );
}

fn rack(ctx: &mut Ctx, s: &Structure, c: Vector3) {
    let wood = ctx.mat("wood", "#6a4a2a", 1.0);
    let pelt = ctx.mat("leather", "#8a6a4a", 1.0);
    let long = s.h as f32;
    for z in [-0.45f32, 0.45] {
        ctx.add(
            cylinder(0.05, 0.06, 1.8, 6),
            &wood,
            at(c + Vector3::new(0.0, 0.9, z * long)),
        );
    }
    ctx.add(
        cube(Vector3::new(0.08, 0.08, long)),
        &wood,
        at(c + Vector3::UP * 1.75),
    );
    for i in 0..3 {
        let z = (i as f32 - 1.0) * long * 0.28;
        ctx.add(
            cube(Vector3::new(0.04, 0.9, 0.5)),
            &pelt,
            rot(
                c + Vector3::new(0.0, 1.25, z),
                Vector3::new(0.0, 0.0, 0.1 * (i as f32 - 1.0)),
                Vector3::ONE,
            ),
        );
    }
}

fn altar(ctx: &mut Ctx, c: Vector3) {
    let stone = ctx.mat("stone_blocks", "#3a3438", 1.0);
    ctx.add(
        cube(Vector3::new(1.6, 0.9, 1.0)),
        &stone,
        at(c + Vector3::UP * 0.45),
    );
    ctx.add(
        cube(Vector3::new(1.8, 0.12, 1.2)),
        &stone,
        at(c + Vector3::UP * 0.95),
    );
    let blood = models::glow_material(Color::from_rgb(0.9, 0.1, 0.05), 1.6);
    ctx.add(
        torus(0.42, 0.5),
        &blood,
        trs(c + Vector3::UP * 1.03, 0.0, Vector3::new(1.0, 0.1, 1.0)),
    );
    let wax = ctx.mat("cloth", "#d8c8b0", 1.0);
    for (x, z) in [(-0.7, -0.4), (0.7, -0.4), (-0.7, 0.4), (0.7, 0.4)] {
        let p = c + Vector3::new(x, 1.0, z);
        ctx.add(
            cylinder(0.04, 0.05, 0.25, 6),
            &wax,
            at(p + Vector3::UP * 0.12),
        );
        ctx.add(
            sphere(0.03, 0.08, 6, 3),
            &models::glow_material(Color::from_rgb(1.0, 0.7, 0.3), 5.0),
            at(p + Vector3::UP * 0.3),
        );
    }
    let mut l = models::light(Color::from_rgb(1.0, 0.25, 0.15), 1.4, 6.0);
    l.set_position(c + Vector3::UP * 1.6);
    ctx.root.add_child(&l);
    ctx.flames.push((l, 1.4));
}

fn brazier(ctx: &mut Ctx, c: Vector3) {
    let iron = ctx.mat("steel", "#3a3434", 1.0);
    for i in 0..3 {
        let a = i as f32 / 3.0 * TAU;
        ctx.add(
            cylinder(0.03, 0.03, 1.0, 5),
            &iron,
            rot(
                c + Vector3::new(a.cos() * 0.18, 0.48, a.sin() * 0.18),
                Vector3::new(0.25 * a.sin(), 0.0, -0.25 * a.cos()),
                Vector3::ONE,
            ),
        );
    }
    ctx.add(
        cylinder(0.38, 0.22, 0.28, 10),
        &iron,
        at(c + Vector3::UP * 1.05),
    );
    fire(
        ctx,
        c + Vector3::UP * 1.12,
        1.0,
        Color::from_rgb(1.0, 0.4, 0.15),
    );
}

fn ruin(ctx: &mut Ctx, s: &Structure, base: f32) {
    let stone = ctx.mat("stone_blocks", "#a8a298", 1.0);
    let moss = ctx.mat("moss", "#8a9a7a", 1.0);
    for y in s.y..s.y + s.h {
        for x in s.x..s.x + s.w {
            let h = 0.6 + hash(x, y, 1) * 2.4;
            let p = Vector3::new(x as f32 + 0.5, base, y as f32 + 0.5);
            let mat = if hash(x, y, 2) < 0.35 { &moss } else { &stone };
            ctx.add(
                cube(Vector3::new(1.0, h, 0.8)),
                mat,
                rot(
                    p + Vector3::UP * h / 2.0,
                    Vector3::new(0.0, if s.w > s.h { 0.0 } else { FRAC_PI_2 }, 0.0),
                    Vector3::ONE,
                ),
            );
            if hash(x, y, 3) < 0.3 {
                ctx.add(
                    cube(Vector3::new(0.5, 0.35, 0.45)),
                    &stone,
                    rot(
                        p + Vector3::new(hash(x, y, 4) - 0.5, 0.17, 0.9),
                        Vector3::new(0.2, hash(x, y, 5) * 3.0, 0.1),
                        Vector3::ONE,
                    ),
                );
            }
        }
    }
}

fn pillar(ctx: &mut Ctx, c: Vector3) {
    let marble = ctx.mat("marble", "#d8d4cc", 1.0);
    ctx.add(
        cube(Vector3::new(0.9, 0.25, 0.9)),
        &marble,
        at(c + Vector3::UP * 0.12),
    );
    ctx.add(
        cylinder(0.32, 0.36, 1.9, 12),
        &marble,
        at(c + Vector3::UP * 1.2),
    );
    ctx.add(
        cylinder(0.32, 0.32, 1.1, 12),
        &marble,
        rot(
            c + Vector3::new(1.0, 0.32, 0.6),
            Vector3::new(0.0, 0.7, FRAC_PI_2),
            Vector3::ONE,
        ),
    );
}

fn shrine(ctx: &mut Ctx, s: &Structure, c: Vector3) {
    let stone = ctx.mat("stone_blocks", "#b8b0a0", 1.0);
    let marble = ctx.mat("marble", "#e8e2d6", 1.0);
    let wood = ctx.mat("wood", "#5a3a22", 1.0);
    let roof = ctx.mat(
        "roof_tiles",
        if s.roof.is_empty() {
            "#8a3a28"
        } else {
            &s.roof
        },
        1.0,
    );
    ctx.add(
        cube(Vector3::new(1.9, 0.3, 1.9)),
        &stone,
        at(c + Vector3::UP * 0.15),
    );
    for (x, z) in [(-0.8, -0.8), (0.8, -0.8), (-0.8, 0.8), (0.8, 0.8)] {
        ctx.add(
            cylinder(0.07, 0.08, 2.0, 6),
            &wood,
            at(c + Vector3::new(x, 1.3, z)),
        );
    }
    let yaw = door_yaw(s.door);
    let mut r = pivot(
        ctx,
        trs(c + Vector3::UP * 2.3, yaw + FRAC_PI_2, Vector3::ONE),
    );
    for side in [-1.0f32, 1.0] {
        add_to(
            &mut r,
            cube(Vector3::new(1.35, 0.06, 2.3)),
            &roof,
            rot(
                Vector3::new(side * 0.55, 0.3, 0.0),
                Vector3::new(0.0, 0.0, -side * 0.55),
                Vector3::ONE,
            ),
        );
    }
    // Idol on a plinth.
    ctx.add(
        cube(Vector3::new(0.6, 0.7, 0.6)),
        &stone,
        at(c + Vector3::UP * 0.65),
    );
    ctx.add(
        cylinder(0.15, 0.22, 0.8, 8),
        &marble,
        at(c + Vector3::UP * 1.4),
    );
    ctx.add(
        sphere(0.15, 0.3, 10, 5),
        &marble,
        at(c + Vector3::UP * 1.92),
    );
    let halo = models::glow_material(Color::from_rgb(1.0, 0.88, 0.5), 2.5);
    let mut h = ctx.add(
        torus(0.2, 0.24),
        &halo,
        rot(
            c + Vector3::UP * 1.98,
            Vector3::new(FRAC_PI_2, yaw, 0.0),
            Vector3::ONE,
        ),
    );
    h.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    let wax = ctx.mat("cloth", "#e8dcc0", 1.0);
    for i in 0..5 {
        let a = i as f32 / 5.0 * TAU;
        let p = c + Vector3::new(a.cos() * 0.45, 0.3, a.sin() * 0.45);
        ctx.add(
            cylinder(0.03, 0.04, 0.2 + hash(i, 0, 9) * 0.15, 6),
            &wax,
            at(p + Vector3::UP * 0.1),
        );
        ctx.add(
            sphere(0.025, 0.07, 6, 3),
            &models::glow_material(Color::from_rgb(1.0, 0.75, 0.35), 5.0),
            at(p + Vector3::UP * 0.3),
        );
    }
    let mut l = models::light(Color::from_rgb(1.0, 0.82, 0.5), 1.0, 6.0);
    l.set_position(c + Vector3::UP * 1.2);
    ctx.root.add_child(&l);
    ctx.flames.push((l, 1.0));
}

fn cauldron(ctx: &mut Ctx, c: Vector3) {
    let iron = ctx.mat("steel", "#1e1c1c", 1.0);
    ctx.add(sphere(0.48, 0.7, 12, 6), &iron, at(c + Vector3::UP * 0.42));
    let brew = models::glow_material(Color::from_rgb(0.35, 1.0, 0.3), 2.5);
    let mut b = ctx.add(
        cylinder(0.4, 0.4, 0.04, 14),
        &brew,
        at(c + Vector3::UP * 0.66),
    );
    b.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    fire(ctx, c, 0.7, Color::from_rgb(1.0, 0.5, 0.2));
    let mut l = models::light(Color::from_rgb(0.4, 1.0, 0.35), 1.2, 5.0);
    l.set_position(c + Vector3::UP * 1.2);
    ctx.root.add_child(&l);
    ctx.flames.push((l, 1.2));
}

fn mouth(ctx: &mut Ctx, s: &Structure, c: Vector3, mine: bool) {
    let rock = ctx.mat("rocky", "#8a8278", 1.0);
    let (w, d) = (s.w as f32, s.h as f32);
    let yaw = door_yaw(s.door);
    let out = Basis::from_axis_angle(Vector3::UP, yaw) * Vector3::new(0.0, 0.0, 1.0);
    // A hill of boulders around the opening.
    for i in 0..9 {
        let a = i as f32 / 9.0 * PI + PI;
        let r = w * 0.55;
        let local = Vector3::new(a.cos() * r, 0.0, a.sin() * r * 0.7 - d * 0.1);
        let p = c + Basis::from_axis_angle(Vector3::UP, yaw) * local;
        let sz = 1.0 + hash(s.x + i, s.y, 7) * 1.1;
        ctx.add(
            sphere(sz, sz * 1.6, 8, 5),
            &rock,
            rot(
                p + Vector3::UP * sz * 0.5,
                Vector3::new(0.0, hash(i, s.y, 8) * 3.0, 0.0),
                Vector3::ONE,
            ),
        );
    }
    ctx.add(
        sphere(w * 0.6, 3.6, 12, 6),
        &rock,
        at(c + Vector3::UP * 0.6 - out * 0.5),
    );
    let dark = models::glow_material(Color::from_rgb(0.0, 0.0, 0.0), 0.0);
    ctx.add(
        cube(Vector3::new(1.5, 1.9, 0.1)),
        &dark,
        trs(
            c + Vector3::UP * 0.95 + out * (d * 0.5 + 0.02),
            yaw,
            Vector3::ONE,
        ),
    );
    if mine {
        let wood = ctx.mat("timber", "#6a4a2a", 1.0);
        for side in [-1.0f32, 1.0] {
            let p = c
                + out * (d * 0.5 + 0.1)
                + Basis::from_axis_angle(Vector3::UP, yaw) * Vector3::new(side * 0.85, 0.0, 0.0);
            ctx.add(
                cube(Vector3::new(0.2, 2.2, 0.2)),
                &wood,
                trs(p + Vector3::UP * 1.1, yaw, Vector3::ONE),
            );
        }
        ctx.add(
            cube(Vector3::new(2.1, 0.22, 0.25)),
            &wood,
            trs(
                c + out * (d * 0.5 + 0.1) + Vector3::UP * 2.2,
                yaw,
                Vector3::ONE,
            ),
        );
        // Rails and a lantern.
        let iron = ctx.mat("steel", "#5a5450", 1.0);
        for side in [-0.35f32, 0.35] {
            let p = c
                + out * (d * 0.5 + 1.4)
                + Basis::from_axis_angle(Vector3::UP, yaw) * Vector3::new(side, 0.0, 0.0);
            ctx.add(
                cube(Vector3::new(0.05, 0.05, 2.6)),
                &iron,
                trs(p + Vector3::UP * 0.05, yaw, Vector3::ONE),
            );
        }
        let lp = c
            + out * (d * 0.5 + 0.3)
            + Vector3::UP * 1.9
            + Basis::from_axis_angle(Vector3::UP, yaw) * Vector3::new(1.0, 0.0, 0.0);
        let lantern = ctx.lantern_mat.clone();
        ctx.add(cube(Vector3::new(0.18, 0.26, 0.18)), &lantern, at(lp));
        ctx.lamp(lp, Color::from_rgb(1.0, 0.72, 0.38), 7.0);
    }
}

fn rift(ctx: &mut Ctx, s: &Structure, c: Vector3) {
    let ember = s.style == "basalt";
    let color = if ember {
        Color::from_rgb(1.0, 0.45, 0.12)
    } else {
        Color::from_rgb(0.62, 0.3, 1.0)
    };
    let yaw = door_yaw(s.door);
    let mut ring = pivot(ctx, trs(c + Vector3::UP * 1.7, yaw, Vector3::ONE));
    let glow = models::glow_material(color, 1.5);
    add_to(
        &mut ring,
        torus(1.45, 1.6),
        &glow,
        rot(
            Vector3::ZERO,
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::ONE,
        ),
    );
    let mut veil = models::ghost_material(Color::from_rgba(
        color.r * 0.4,
        color.g * 0.25,
        color.b * 0.5,
        0.3,
    ));
    veil.set_emission_energy_multiplier(0.35);
    add_to(
        &mut ring,
        cylinder(1.35, 1.35, 0.04, 24),
        &veil,
        rot(
            Vector3::ZERO,
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::ONE,
        ),
    );
    ctx.spinners.push((ring, Vector3::new(0.0, 0.0, 1.0), 0.25));
    // Orbiting shards.
    let mut orbit = pivot(ctx, at(c + Vector3::UP * 1.7));
    let shard = models::glow_material(color, 1.8);
    let rock = ctx.mat("rocky", if ember { "#3a2018" } else { "#2a2038" }, 1.0);
    for i in 0..8 {
        let a = i as f32 / 8.0 * TAU;
        let r = 2.1 + hash(i, 1, 3) * 0.6;
        let p = Vector3::new(a.cos() * r, (hash(i, 2, 3) - 0.5) * 1.8, a.sin() * r);
        add_to(
            &mut orbit,
            cube(Vector3::splat(0.12 + hash(i, 3, 3) * 0.18)),
            if i % 2 == 0 { &shard } else { &rock },
            rot(p, Vector3::new(a, a * 2.0, 0.3), Vector3::ONE),
        );
    }
    ctx.spinners.push((orbit, Vector3::UP, 0.4));
    // Scorched, cracked ground.
    let scorch = ctx.mat("ash", if ember { "#2a1a14" } else { "#1e1824" }, 1.0);
    ctx.add(
        cylinder(3.2, 3.4, 0.05, 20),
        &scorch,
        at(c + Vector3::UP * 0.02),
    );
    for i in 0..6 {
        let a = i as f32 / 6.0 * TAU + 0.3;
        let mut crack = ctx.add(
            cube(Vector3::new(0.08, 0.04, 2.6)),
            &models::glow_material(color, 2.0),
            rot(
                c + Vector3::new(a.cos() * 1.6, 0.05, a.sin() * 1.6),
                Vector3::new(0.0, -a + FRAC_PI_2, 0.0),
                Vector3::ONE,
            ),
        );
        crack.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    }
    let mut l = models::light(color, 2.2, 12.0);
    l.set_position(c + Vector3::UP * 2.0);
    ctx.root.add_child(&l);
    ctx.flames.push((l, 2.2));
}

fn waystone(ctx: &mut Ctx, s: &Structure, c: Vector3) {
    let stone = ctx.mat("stone", "#8a8a90", 1.0);
    let blue = Color::from_rgb(0.45, 0.75, 1.0);
    ctx.add(
        cube(Vector3::new(1.1, 0.25, 1.1)),
        &stone,
        at(c + Vector3::UP * 0.12),
    );
    ctx.add(
        cylinder(0.2, 0.36, 2.5, 4),
        &stone,
        rot(
            c + Vector3::UP * 1.5,
            Vector3::new(0.0, FRAC_PI_4, 0.0),
            Vector3::ONE,
        ),
    );
    ctx.add(
        cylinder(0.0, 0.2, 0.35, 4),
        &stone,
        rot(
            c + Vector3::UP * 2.92,
            Vector3::new(0.0, FRAC_PI_4, 0.0),
            Vector3::ONE,
        ),
    );
    let rune = models::glow_material(blue, 3.0);
    for (i, h) in [0.9f32, 1.5, 2.1].iter().enumerate() {
        let r = 0.36 - h * 0.064;
        let mut band = ctx.add(
            cylinder(r + 0.015, r + 0.015, 0.06, 4),
            &rune,
            rot(
                c + Vector3::UP * *h,
                Vector3::new(0.0, FRAC_PI_4, 0.0),
                Vector3::ONE,
            ),
        );
        band.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        let _ = i;
    }
    let mut gem = pivot(ctx, at(c + Vector3::UP * 3.5));
    add_to(
        &mut gem,
        sphere(0.16, 0.42, 4, 2),
        &models::glow_material(blue.lightened(0.3), 5.0),
        at(Vector3::ZERO),
    );
    ctx.spinners.push((gem, Vector3::UP, 1.2));
    let mut l = models::light(blue, 1.2, 7.0);
    l.set_position(c + Vector3::UP * 2.6);
    ctx.root.add_child(&l);
    let _ = s;
}

/// Builds a point-of-interest structure. Returns false for unknown kinds.
pub(super) fn build(ctx: &mut Ctx, s: &Structure, center: Vector3, base: f32) -> bool {
    match s.kind.as_str() {
        "tent" => tent(ctx, s, center),
        "campfire" => campfire(ctx, center),
        "mill" => windmill(ctx, s, center),
        "field" => field(ctx, s, center),
        "rack" => rack(ctx, s, center),
        "altar" => altar(ctx, center),
        "brazier" => brazier(ctx, center),
        "ruin" => ruin(ctx, s, base),
        "pillar" => pillar(ctx, center),
        "shrine" => shrine(ctx, s, center),
        "cauldron" => cauldron(ctx, center),
        "mine" => mouth(ctx, s, center, true),
        "cave" => mouth(ctx, s, center, false),
        "rift" => rift(ctx, s, center),
        "waystone" => waystone(ctx, s, center),
        _ => return false,
    }
    true
}
