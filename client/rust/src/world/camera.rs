//! Fixed isometric camera. Orthographic, locked to one pitch and yaw — the
//! same angles the bridge sprites were baked with — and it follows the
//! player. The wheel changes how much ground is in frame.

use godot::classes::{Camera3D, Node3D};
use godot::prelude::*;

const YAW: f32 = std::f32::consts::FRAC_PI_4;

/// The view ray lies along (1, 1, 1), which foreshortens all three axes equally.
pub(super) fn isometric_basis() -> Basis {
    let right = Vector3::new(1.0, 0.0, -1.0).normalized();
    let back = Vector3::ONE.normalized();
    Basis::from_cols(right, back.cross(right), back)
}

const MIN_SIZE: f32 = 7.0;
const MAX_SIZE: f32 = 32.0;
const DEFAULT_SIZE: f32 = 14.0;
/// Distance from the look point along the view axis. Framing comes from the
/// orthographic size; this only keeps the near plane clear of the scene.
const ARM: f32 = 33.0;
const DUNGEON_ARM: f32 = 18.0;

pub struct CameraRig {
    pub cam: Gd<Camera3D>,
    /// Locked horizontal angle, in radians. The minimap marker reads it.
    pub yaw: f32,
    focus: Vector3,
    size: f32,
    target_size: f32,
    snapped: bool,
    trauma: f32,
    t: f32,
}

impl CameraRig {
    pub fn new(parent: &mut Gd<Node3D>) -> CameraRig {
        let mut cam = Camera3D::new_alloc();
        cam.set_orthogonal(DEFAULT_SIZE, 0.2, 480.0);
        parent.add_child(&cam);
        cam.set_basis(isometric_basis());
        cam.make_current();
        CameraRig {
            cam,
            yaw: YAW,
            focus: Vector3::ZERO,
            size: DEFAULT_SIZE,
            target_size: DEFAULT_SIZE,
            snapped: false,
            trauma: 0.0,
            t: 0.0,
        }
    }

    pub fn zoom(&mut self, steps: f32) {
        self.target_size = (self.target_size * 1.08f32.powf(steps)).clamp(MIN_SIZE, MAX_SIZE);
    }

    /// Adds screen shake (0..1).
    pub fn shake(&mut self, amount: f32) {
        self.trauma = (self.trauma + amount).min(1.0);
    }

    /// Scripted screenshots can change the frame size (`zoom`).
    /// Yaw and pitch stay locked to the isometric view.
    pub fn set_view(&mut self, what: &str, v: f32) {
        if what == "zoom" {
            let size = v.clamp(MIN_SIZE, MAX_SIZE);
            self.target_size = size;
            self.size = size;
        }
    }

    /// Ground direction from the player back toward the camera.
    pub fn back_xz(&self) -> Vector2 {
        Vector2::new(self.yaw.sin(), self.yaw.cos())
    }

    pub fn update(&mut self, delta: f32, target: Vector3) {
        if !self.snapped || self.focus.distance_to(target) > 20.0 {
            self.focus = target;
            self.snapped = true;
        }
        self.focus = self.focus.lerp(target, 1.0 - (-delta * 14.0).exp());
        let underground = target.y < -5.0;
        let want = if underground {
            self.target_size.min(10.0)
        } else {
            self.target_size
        };
        self.size += (want - self.size) * (1.0 - (-delta * 8.0).exp());
        let look = self.focus + Vector3::new(0.0, if underground { 1.1 } else { 1.4 }, 0.0);
        self.t += delta;
        self.trauma = (self.trauma - delta * 2.2).max(0.0);
        let shake = self.trauma * self.trauma * 0.35;
        let jitter = Vector3::new(
            (self.t * 47.0).sin(),
            (self.t * 53.0).cos(),
            (self.t * 41.0).sin(),
        ) * shake;
        self.cam.set_size(self.size);
        let dir = self.cam.get_basis().col_c();
        let arm = if underground { DUNGEON_ARM } else { ARM };
        self.cam.set_position(look + dir * arm + jitter);
    }
}

/// Screen-right and screen-up, projected onto the ground and normalized.
/// WASD uses these so W moves up the frame and D moves to the right.
pub(crate) fn screen_ground() -> (Vector2, Vector2) {
    let basis = isometric_basis();
    let flat = |v: Vector3| Vector2::new(v.x, v.z).normalized();
    (flat(basis.col_a()), flat(basis.col_b()))
}
