//! Painted terrain swatches and depth-sorted isometric scenery cards.

use godot::classes::base_material_3d::{
    CullMode, Flags, ShadingMode, TextureFilter, TextureParam, Transparency,
};
use godot::classes::{Image, ImageTexture, Mesh, QuadMesh, StandardMaterial3D, Texture2D};
use godot::global::Error;
use godot::prelude::*;

use super::{camera, models::Part};

const CELL: i32 = 256;
const PIVOT_OFFSET: f32 = 0.41;
const GROUND: &[u8] = include_bytes!("../../../../content/environment/ground.png");
const NATURE: &[u8] = include_bytes!("../../../../content/environment/nature.png");
const FACADES: &[u8] = include_bytes!("../../../../content/environment/facades.png");
const PANELS: &[u8] = include_bytes!("../../../../content/environment/panels.png");
const PROPS: &[u8] = include_bytes!("../../../../content/environment/props.png");

pub(crate) struct Scenery {
    ground: Vec<Gd<Texture2D>>,
    nature: Vec<Gd<StandardMaterial3D>>,
    facades: Vec<Gd<Texture2D>>,
    panels: Vec<Gd<Texture2D>>,
    props: Vec<Gd<StandardMaterial3D>>,
    card: Gd<Mesh>,
}

impl Scenery {
    pub fn new() -> Self {
        Self {
            ground: tiles(GROUND, 16),
            nature: tiles(NATURE, 12).into_iter().map(sprite_material).collect(),
            facades: tiles(FACADES, 16),
            panels: tiles(PANELS, 12),
            props: tiles(PROPS, 16).into_iter().map(sprite_material).collect(),
            card: QuadMesh::new_gd().upcast(),
        }
    }

    pub fn ground_texture(&self, index: usize) -> Gd<Texture2D> {
        self.ground[index].clone()
    }

    pub fn ground(&self, index: usize, tint: Color, vertex_tint: bool) -> Gd<StandardMaterial3D> {
        let mut mat = StandardMaterial3D::new_gd();
        mat.set_texture(TextureParam::ALBEDO, &self.ground[index]);
        mat.set_albedo(tint);
        mat.set_roughness(0.98);
        mat.set_specular(0.12);
        mat.set_cull_mode(CullMode::DISABLED);
        mat.set_texture_filter(TextureFilter::LINEAR_WITH_MIPMAPS_ANISOTROPIC);
        mat.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, vertex_tint);
        mat
    }

    pub fn terrain(&self, code: usize) -> Gd<StandardMaterial3D> {
        const SWATCH: [usize; 18] = [0, 1, 2, 3, 4, 5, 6, 7, 7, 7, 8, 9, 10, 11, 11, 13, 14, 11];
        self.ground(SWATCH[code], Color::WHITE, true)
    }

    pub fn nature(&self, index: usize, size: Vector2) -> Part {
        self.part(&self.nature[index], size)
    }

    pub fn module_mesh(&self) -> Gd<Mesh> {
        self.card.clone()
    }

    pub fn surface(&self, name: &str) -> Option<Gd<Texture2D>> {
        let index = match name {
            "plaster" => 0,
            "stone_blocks" | "stone" => 1,
            "wood" => 2,
            "sandstone" => 3,
            "basalt_wall" => 4,
            "moss" => 5,
            "timber" => 6,
            "rocky" => 7,
            "roof_tiles" => 8,
            "slate" => 9,
            "roof" => 10,
            "copper_roof" => 11,
            "marble" => 12,
            "basalt_roof" => 13,
            "cobble" => return Some(self.ground_texture(11)),
            "grass" => return Some(self.ground_texture(0)),
            "water" => return Some(self.ground_texture(1)),
            "sand" => return Some(self.ground_texture(2)),
            "forest" => return Some(self.ground_texture(3)),
            "road" => return Some(self.ground_texture(4)),
            "snow" | "ice" => return Some(self.ground_texture(8)),
            "swamp" => return Some(self.ground_texture(9)),
            "ash" => return Some(self.ground_texture(10)),
            "lava" => return Some(self.ground_texture(13)),
            _ => return None,
        };
        Some(self.facades[index].clone())
    }

    pub fn panel(&self, index: usize) -> Gd<StandardMaterial3D> {
        let mut mat = sprite_material(self.panels[index].clone());
        mat.set_shading_mode(ShadingMode::PER_PIXEL);
        mat.set_roughness(0.95);
        mat.set_specular(0.1);
        mat
    }

    pub fn prop(&self, index: usize, size: Vector2) -> Part {
        self.part(&self.props[index], size)
    }

    fn part(&self, material: &Gd<StandardMaterial3D>, size: Vector2) -> Part {
        let view = camera::isometric_basis();
        Part {
            mesh: self.card.clone(),
            material: material.clone(),
            local: Transform3D::new(
                view * Basis::from_scale(Vector3::new(size.x, size.y, 1.0)),
                view.col_b() * (size.y * PIVOT_OFFSET) + Vector3::UP * 0.045,
            ),
        }
    }
}

fn tiles(bytes: &[u8], count: i32) -> Vec<Gd<Texture2D>> {
    let mut image = Image::new_gd();
    assert_eq!(
        image.load_png_from_buffer(&PackedByteArray::from(bytes)),
        Error::OK
    );
    (0..count)
        .map(|index| {
            let origin = Vector2i::new(index % 4, index / 4) * CELL;
            let mut cell = image
                .get_region(Rect2i::new(origin, Vector2i::splat(CELL)))
                .expect("painted scenery cell");
            cell.generate_mipmaps();
            ImageTexture::create_from_image(&cell)
                .expect("painted scenery texture")
                .upcast()
        })
        .collect()
}

fn sprite_material(texture: Gd<Texture2D>) -> Gd<StandardMaterial3D> {
    let mut mat = StandardMaterial3D::new_gd();
    mat.set_texture(TextureParam::ALBEDO, &texture);
    mat.set_texture_filter(TextureFilter::LINEAR_WITH_MIPMAPS);
    mat.set_shading_mode(ShadingMode::UNSHADED);
    mat.set_transparency(Transparency::ALPHA_SCISSOR);
    mat.set_alpha_scissor_threshold(0.27);
    mat.set_cull_mode(CullMode::DISABLED);
    mat
}
