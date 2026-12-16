//! Client-side content: finds the shared `content/` folder, loads textures
//! from it and caches materials and item icons built from them.

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use godot::classes::base_material_3d::{Feature, Flags, TextureFilter, TextureParam};
use godot::classes::{
    GltfDocument, GltfState, Image, ImageTexture, Node3D, Os, ProjectSettings, StandardMaterial3D,
    Texture2D,
};
use godot::prelude::*;

/// Parses "#rrggbb" (or "rrggbb") into a color; magenta on error.
pub fn parse_color(hex: &str) -> Color {
    let h = hex.trim_start_matches('#');
    let v = u32::from_str_radix(h, 16).unwrap_or(0xFF00FF);
    Color::from_rgb(
        ((v >> 16) & 0xFF) as f32 / 255.0,
        ((v >> 8) & 0xFF) as f32 / 255.0,
        (v & 0xFF) as f32 / 255.0,
    )
}

/// Locates the content directory: $WILDFORGE_CONTENT, then the repository
/// layout (client/godot/../../content), then `content/` next to the binary.
pub fn find_content_dir() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(dir) = std::env::var("WILDFORGE_CONTENT") {
        candidates.push(PathBuf::from(dir));
    }
    let res = ProjectSettings::singleton()
        .globalize_path("res://")
        .to_string();
    if !res.is_empty() {
        candidates.push(Path::new(&res).join("../../content"));
    }
    let exe = Os::singleton().get_executable_path().to_string();
    if let Some(dir) = Path::new(&exe).parent() {
        candidates.push(dir.join("content"));
        candidates.push(dir.join("../Resources/content")); // macOS .app bundle
    }
    candidates.into_iter().find(|d| d.join("textures").is_dir())
}

pub struct ContentLibrary {
    scenery: OnceCell<crate::world::scenery::Scenery>,
    dir: Option<PathBuf>,
    textures: RefCell<HashMap<String, Option<Gd<Texture2D>>>>,
    normals: RefCell<HashMap<String, Option<Gd<Texture2D>>>>,
    materials: RefCell<HashMap<String, Gd<StandardMaterial3D>>>,
    gltf: RefCell<HashMap<String, Option<Gd<GltfState>>>>,
}

impl ContentLibrary {
    pub fn new() -> ContentLibrary {
        let dir = find_content_dir();
        match &dir {
            Some(d) => godot_print!("wildforge: content from {}", d.display()),
            None => {
                godot_warn!("wildforge: content/ folder not found, using flat colors (set WILDFORGE_CONTENT)");
            }
        }
        ContentLibrary {
            scenery: OnceCell::new(),
            dir,
            textures: RefCell::default(),
            normals: RefCell::default(),
            materials: RefCell::default(),
            gltf: RefCell::default(),
        }
    }

    pub(crate) fn scenery(&self) -> &crate::world::scenery::Scenery {
        self.scenery
            .get_or_init(crate::world::scenery::Scenery::new)
    }

    /// Loads content/textures/<name>.png (cached). None if missing.
    pub fn texture(&self, name: &str) -> Option<Gd<Texture2D>> {
        if let Some(t) = self.textures.borrow().get(name) {
            return t.clone();
        }
        let tex = self.dir.as_ref().and_then(|d| {
            let path = d.join("textures").join(format!("{name}.png"));
            let mut img = Image::load_from_file(path.to_string_lossy().as_ref())?;
            img.generate_mipmaps();
            ImageTexture::create_from_image(&img).map(|t| t.upcast::<Texture2D>())
        });
        self.textures
            .borrow_mut()
            .insert(name.to_string(), tex.clone());
        tex
    }

    /// An interface image from content/ui/<name>.png.
    pub fn ui_texture(&self, name: &str) -> Option<Gd<Texture2D>> {
        let path = self.dir.as_ref()?.join("ui").join(format!("{name}.png"));
        if !path.exists() {
            return None;
        }
        let mut img = Image::load_from_file(path.to_string_lossy().as_ref())?;
        img.generate_mipmaps();
        ImageTexture::create_from_image(&img).map(|t| t.upcast::<Texture2D>())
    }

    /// A new instance of content/models/<name>.glb, parsed once and cached.
    pub fn model_scene(&self, name: &str) -> Option<Gd<Node3D>> {
        let state = {
            let cached = self.gltf.borrow().get(name).cloned();
            match cached {
                Some(s) => s,
                None => {
                    let state = self.dir.as_ref().and_then(|d| {
                        let path = d.join("models").join(format!("{name}.glb"));
                        if !path.exists() {
                            return None;
                        }
                        let mut doc = GltfDocument::new_gd();
                        let state = GltfState::new_gd();
                        let err = doc.append_from_file(path.to_string_lossy().as_ref(), &state);
                        (err == godot::global::Error::OK).then_some(state)
                    });
                    if state.is_none() {
                        godot_warn!("wildforge: model {name} not found, using a procedural one");
                    }
                    self.gltf
                        .borrow_mut()
                        .insert(name.to_string(), state.clone());
                    state
                }
            }
        }?;
        let mut doc = GltfDocument::new_gd();
        doc.generate_scene(&state)?.try_cast::<Node3D>().ok()
    }

    /// A normal map derived from the texture's brightness (cached).
    pub fn normal_map(&self, name: &str) -> Option<Gd<Texture2D>> {
        if let Some(t) = self.normals.borrow().get(name) {
            return t.clone();
        }
        let tex = self.dir.as_ref().and_then(|d| {
            let path = d.join("textures").join(format!("{name}.png"));
            let mut img = Image::load_from_file(path.to_string_lossy().as_ref())?;
            img.bump_map_to_normal_map_ex().bump_scale(3.0).done();
            img.generate_mipmaps();
            ImageTexture::create_from_image(&img).map(|t| t.upcast::<Texture2D>())
        });
        self.normals
            .borrow_mut()
            .insert(name.to_string(), tex.clone());
        tex
    }

    /// A lit material with an optional texture multiplied by `tint`.
    /// `uv_scale` repeats the texture; `vertex_color` multiplies by mesh colors.
    pub fn material(
        &self,
        texture: &str,
        tint: Color,
        uv_scale: f32,
        vertex_color: bool,
    ) -> Gd<StandardMaterial3D> {
        let key = format!("{texture}|{}|{uv_scale}|{vertex_color}", tint.to_html());
        if let Some(m) = self.materials.borrow().get(&key) {
            return m.clone();
        }
        let mut m = StandardMaterial3D::new_gd();
        m.set_albedo(tint);
        m.set_roughness(match texture {
            "metal" | "rusted_iron" => 0.45,
            "steel" => 0.32,
            "slime" | "crystal" | "ice" => 0.15,
            "marble" => 0.35,
            "water" => 0.1,
            _ => 0.88,
        });
        if texture == "metal" || texture == "steel" {
            m.set_metallic(if texture == "steel" { 0.75 } else { 0.55 });
            m.set_specular(0.7);
        }
        m.set_texture_filter(TextureFilter::LINEAR_WITH_MIPMAPS_ANISOTROPIC);
        let painted = self.scenery().surface(texture);
        if let Some(tex) = painted.clone().or_else(|| self.texture(texture)) {
            m.set_texture(TextureParam::ALBEDO, &tex);
            let bumpy = painted.is_none()
                && !matches!(
                    texture,
                    "slime" | "crystal" | "water" | "skin" | "window" | "lava"
                );
            if bumpy {
                if let Some(n) = self.normal_map(texture) {
                    m.set_feature(Feature::NORMAL_MAPPING, true);
                    m.set_texture(TextureParam::NORMAL, &n);
                    m.set_normal_scale(match texture {
                        "cobble" | "stone_blocks" | "rocky" | "stone" | "bark" | "roof_tiles"
                        | "slate" => 1.4,
                        _ => 0.8,
                    });
                }
            }
        }
        if uv_scale != 1.0 {
            m.set_uv1_scale(Vector3::new(uv_scale, uv_scale, uv_scale));
        }
        if vertex_color {
            m.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);
        }
        self.materials.borrow_mut().insert(key, m.clone());
        m
    }

    /// Like `material`, but textured with world-space triplanar mapping so
    /// large walls tile evenly instead of stretching one texture.
    pub fn material_world(&self, texture: &str, tint: Color, scale: f32) -> Gd<StandardMaterial3D> {
        let key = format!("world|{texture}|{}|{scale}", tint.to_html());
        if let Some(m) = self.materials.borrow().get(&key) {
            return m.clone();
        }
        let mut m = self
            .material(texture, tint, 1.0, false)
            .duplicate_resource();
        m.set_flag(Flags::UV1_USE_TRIPLANAR, true);
        m.set_flag(Flags::UV1_USE_WORLD_TRIPLANAR, true);
        m.set_uv1_triplanar_blend_sharpness(4.0);
        m.set_uv1_scale(Vector3::splat(scale));
        self.materials.borrow_mut().insert(key, m.clone());
        m
    }
}
