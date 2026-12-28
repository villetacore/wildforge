//! Painted loot with fallback procedural 64x64 item icons: a silhouette per item kind, filled with the
//! item's colour, shaded top-left to bottom-right, with a dark outline, a
//! highlight and a soft drop shadow. Cached per (kind, colour).

use std::cell::RefCell;
use std::collections::HashMap;

use godot::classes::image::Format;
use godot::classes::{Image, ImageTexture, Texture2D};
use godot::prelude::*;

use crate::content::parse_color;
use crate::net::protocol::Stack;
use crate::net::Catalog;

const N: i32 = 64;

thread_local! {
    static CACHE: RefCell<HashMap<String, Gd<Texture2D>>> = RefCell::new(HashMap::new());
}

pub fn clear() {
    CACHE.with(|c| c.borrow_mut().clear());
}

/// Which silhouette an inventory stack uses, and its main colour.
pub fn kind_of(st: &Stack, catalog: &Catalog) -> (String, Color) {
    if let Some(g) = &st.g {
        let kind = match (g.model.as_str(), g.slot.as_str()) {
            (_, "legs") => "legs",
            (_, "hands") => "hands",
            (_, "feet") => "feet",
            ("plate" | "leather" | "robe", _) => "chest",
            (m, _) => m,
        };
        return (
            kind.to_string(),
            parse_color(if g.tint.is_empty() { &g.color } else { &g.tint }),
        );
    }
    let id = st.item.as_str();
    let Some(def) = catalog.item(id) else {
        return ("gold".into(), Color::from_rgb(1.0, 0.82, 0.2));
    };
    let color = parse_color(&def.color);
    let kind = match def.kind.as_str() {
        "potion" => "potion",
        "food" => match id {
            "ale" => "mug",
            "stew" => "bowl",
            _ => "bread",
        },
        "weapon" => "sword",
        "armor" => "chest",
        "tool" => {
            if def.tool == "axe" {
                "axe"
            } else {
                "pickaxe"
            }
        }
        "tome" => "tome",
        "pet" => {
            if id.contains("egg") || id.contains("drake") || id.contains("vintokryl") {
                "egg"
            } else {
                "paw"
            }
        }
        _ => {
            if id.ends_with("_ore") || id == "stone" || id == "brimstone" {
                "ore"
            } else if matches!(id, "crystal" | "amber" | "sapphire" | "ruby" | "onyx") {
                "gem"
            } else if id.contains("wood") {
                "wood"
            } else if matches!(
                id,
                "hide" | "thick_hide" | "drake_scale" | "linen" | "wool" | "silk"
            ) {
                "cloth"
            } else if id == "bone" {
                "bone"
            } else if id == "raw_meat" {
                "meat"
            } else if id == "herb" {
                "herb"
            } else if id == "tame_rope" {
                "rope"
            } else if id == "steel_ingot" {
                "ingot"
            } else {
                "essence"
            }
        }
    };
    (kind.to_string(), color)
}

pub fn painted(id: &str) -> Option<Gd<Texture2D>> {
    let id = id.strip_prefix("gear:").unwrap_or(id);
    if let Some(t) = CACHE.with(|c| c.borrow().get(id).cloned()) {
        return Some(t);
    }
    macro_rules! images {
        ($($name:literal),*) => {
            match id {
                $($name => include_bytes!(concat!("../../../../content/icons/", $name, ".png")).as_slice(),)*
                _ => return None,
            }
        };
    }
    let bytes = images!(
        "wood",
        "yew_wood",
        "ironwood",
        "elderwood",
        "stone",
        "copper_ore",
        "iron_ore",
        "steel_ingot",
        "silver_ore",
        "mithril_ore",
        "adamant_ore",
        "crystal",
        "amber",
        "sapphire",
        "ruby",
        "onyx",
        "slime_gel",
        "hide",
        "thick_hide",
        "drake_scale",
        "bone",
        "linen",
        "wool",
        "silk",
        "venom_sac",
        "bat_wing",
        "grave_dust",
        "brimstone",
        "raw_meat",
        "herb",
        "arcane_dust",
        "fire_essence",
        "frost_essence",
        "storm_essence",
        "shadow_essence",
        "holy_relic",
        "blood_vial",
        "potion",
        "big_potion",
        "mana_potion",
        "antidote",
        "cure_disease",
        "ale",
        "stew",
        "bread",
        "pet_food",
        "tame_rope",
        "pet_wolf_pup",
        "pet_black_cat",
        "pet_raven",
        "pet_piglet",
        "pet_baby_drake",
        "pet_vintokryl",
        "wood_sword",
        "stone_sword",
        "iron_sword",
        "crystal_blade",
        "fire_blade",
        "leather_armor",
        "bone_armor",
        "iron_armor",
        "crystal_armor",
        "dragon_mail",
        "wood_pickaxe",
        "stone_axe",
        "iron_pickaxe",
        "iron_axe",
        "mithril_pickaxe",
        "mithril_axe",
        "tome_frost_shard",
        "tome_spark",
        "tome_ignite",
        "tome_poison_cloud",
        "tome_frost_nova",
        "tome_renew",
        "tome_arcane_shield",
        "tome_fireball",
        "tome_chain_lightning",
        "tome_shadow_bolt",
        "tome_drain_life",
        "tome_haste",
        "tome_smite",
        "tome_greater_heal",
        "tome_meteor",
        "tome_blizzard",
        "ashen_token",
        "prime_pelt",
        "hexweed_root",
        "waystone_charm",
        "sword",
        "longsword",
        "axe",
        "greataxe",
        "mace",
        "warhammer",
        "dagger",
        "spear",
        "staff",
        "wand",
        "shield",
        "buckler",
        "tome",
        "helm",
        "hood",
        "cuirass",
        "jerkin",
        "robe",
        "greaves",
        "breeches",
        "gauntlets",
        "gloves",
        "sabatons",
        "boots",
        "ring",
        "amulet",
        "gold",
        "chest",
        "key",
        "scroll",
        "bag",
        "torch"
    );
    let mut image = Image::new_gd();
    if image.load_png_from_buffer(&PackedByteArray::from(bytes)) != godot::global::Error::OK {
        return None;
    }
    image.fix_alpha_edges();
    image.generate_mipmaps();
    let tex: Gd<Texture2D> = ImageTexture::create_from_image(&image)?.upcast();
    CACHE.with(|c| c.borrow_mut().insert(id.into(), tex.clone()));
    Some(tex)
}

pub fn icon(st: &Stack, catalog: &Catalog) -> Gd<Texture2D> {
    let id = st.g.as_ref().map_or(st.item.as_str(), |g| g.base.as_str());
    if let Some(tex) = painted(id) {
        return tex;
    }
    let (kind, color) = kind_of(st, catalog);
    icon_of(&kind, color)
}

pub fn icon_of(kind: &str, color: Color) -> Gd<Texture2D> {
    let key = format!("{kind}|{}", color.to_html());
    if let Some(t) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return t;
    }
    let tex = render(kind, color);
    CACHE.with(|c| c.borrow_mut().insert(key, tex.clone()));
    tex
}

// ---- shape helpers in normalised coordinates (-1..1, y down)

fn seg(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (px, py) = (p.0 - a.0, p.1 - a.1);
    let (bx, by) = (b.0 - a.0, b.1 - a.1);
    let h = ((px * bx + py * by) / (bx * bx + by * by)).clamp(0.0, 1.0);
    ((px - bx * h).powi(2) + (py - by * h).powi(2)).sqrt()
}

fn circ(p: (f32, f32), c: (f32, f32), r: f32) -> bool {
    (p.0 - c.0).powi(2) + (p.1 - c.1).powi(2) < r * r
}

fn rect(p: (f32, f32), x0: f32, y0: f32, x1: f32, y1: f32) -> bool {
    p.0 > x0 && p.0 < x1 && p.1 > y0 && p.1 < y1
}

fn ell(p: (f32, f32), c: (f32, f32), rx: f32, ry: f32) -> bool {
    ((p.0 - c.0) / rx).powi(2) + ((p.1 - c.1) / ry).powi(2) < 1.0
}

/// Returns 0 = outside, 1 = main colour, 2 = secondary (metal/wood), 3 = accent glow.
fn shape(kind: &str, p: (f32, f32)) -> u8 {
    let (x, y) = p;
    match kind {
        "sword" | "dagger" => {
            let tip = if kind == "dagger" {
                (0.25, -0.25)
            } else {
                (0.72, -0.72)
            };
            if seg(p, (-0.3, 0.3), tip)
                < 0.11 - 0.05 * ((x - (-0.3)) / (tip.0 + 0.3)).clamp(0.0, 1.0)
            {
                return 1;
            }
            if seg(p, (-0.52, 0.12), (-0.12, 0.52)) < 0.08 {
                return 2;
            }
            if seg(p, (-0.38, 0.38), (-0.7, 0.7)) < 0.07 {
                return 2;
            }
            if circ(p, (-0.76, 0.76), 0.1) {
                return 3;
            }
            0
        }
        "axe" => {
            if seg(p, (-0.6, 0.75), (0.35, -0.55)) < 0.07 {
                return 2;
            }
            if ell(p, (0.25, -0.35), 0.5, 0.42) && x + y > -0.3 && !(x < 0.05 && y < -0.5) {
                return 1;
            }
            0
        }
        "pickaxe" => {
            if seg(p, (-0.6, 0.75), (0.25, -0.35)) < 0.07 {
                return 2;
            }
            let d = ((x - 0.1).powi(2) + (y - 0.15).powi(2)).sqrt();
            if (d - 0.72).abs() < 0.1 && y < -0.2 {
                return 1;
            }
            0
        }
        "mace" => {
            if seg(p, (-0.55, 0.7), (0.2, -0.2)) < 0.07 {
                return 2;
            }
            if circ(p, (0.3, -0.32), 0.33) {
                return 1;
            }
            for k in 0..8 {
                let a = k as f32 / 8.0 * std::f32::consts::TAU;
                if seg(
                    p,
                    (0.3, -0.32),
                    (0.3 + a.cos() * 0.5, -0.32 + a.sin() * 0.5),
                ) < 0.05
                {
                    return 1;
                }
            }
            0
        }
        "spear" => {
            if seg(p, (-0.75, 0.75), (0.4, -0.4)) < 0.06 {
                return 2;
            }
            if seg(p, (0.35, -0.35), (0.75, -0.75))
                < 0.14 - 0.12 * ((x - 0.35) / 0.4).clamp(0.0, 1.0)
            {
                return 1;
            }
            0
        }
        "staff" | "wand" => {
            let top = if kind == "wand" {
                (0.3, -0.3)
            } else {
                (0.45, -0.45)
            };
            let bottom = if kind == "wand" {
                (-0.45, 0.45)
            } else {
                (-0.75, 0.75)
            };
            if seg(p, bottom, top) < 0.065 {
                return 2;
            }
            if circ(
                p,
                (top.0 + 0.12, top.1 - 0.12),
                if kind == "wand" { 0.17 } else { 0.24 },
            ) {
                return 3;
            }
            0
        }
        "shield" => {
            let inside = (y < 0.05 && x.abs() < 0.68 && y > -0.75)
                || ell(p, (0.0, 0.05), 0.68, 0.78) && y >= 0.05;
            if inside {
                if x.abs() < 0.08 || (y + 0.3).abs() < 0.08 {
                    return 2;
                }
                return 1;
            }
            0
        }
        "tome" => {
            if rect(p, -0.55, -0.7, 0.6, 0.7) {
                if x < -0.38 {
                    return 2;
                }
                if circ(p, (0.1, 0.0), 0.18) {
                    return 3;
                }
                return 1;
            }
            0
        }
        "helm" | "hood" => {
            if kind == "hood" {
                if ell(p, (0.0, 0.0), 0.7, 0.8) && !ell(p, (0.0, 0.25), 0.35, 0.4) {
                    return 1;
                }
                return 0;
            }
            if ell(p, (0.0, 0.05), 0.68, 0.72) && y < 0.55 {
                if rect(p, -0.45, -0.05, 0.45, 0.08) || rect(p, -0.06, -0.05, 0.06, 0.55) {
                    return 2;
                }
                return 1;
            }
            0
        }
        "chest" => {
            let body = rect(p, -0.5, -0.4, 0.5, 0.75);
            let shoulders = ell(p, (-0.5, -0.4), 0.3, 0.22) || ell(p, (0.5, -0.4), 0.3, 0.22);
            let neck = ell(p, (0.0, -0.45), 0.2, 0.15);
            if (body || shoulders) && !neck {
                if rect(p, -0.5, 0.3, 0.5, 0.42) {
                    return 2;
                }
                return 1;
            }
            0
        }
        "legs" => {
            if rect(p, -0.5, -0.7, 0.5, -0.4)
                || rect(p, -0.5, -0.4, -0.05, 0.75)
                || rect(p, 0.05, -0.4, 0.5, 0.75)
            {
                if rect(p, -0.5, -0.7, 0.5, -0.58) {
                    return 2;
                }
                return 1;
            }
            0
        }
        "hands" => {
            if ell(p, (0.0, 0.15), 0.45, 0.5)
                || rect(p, -0.45, -0.7, -0.25, 0.0)
                || rect(p, -0.18, -0.8, 0.02, 0.0)
                || rect(p, 0.09, -0.75, 0.29, 0.0)
                || seg(p, (0.4, 0.15), (0.7, -0.15)) < 0.12
            {
                if rect(p, -0.45, 0.45, 0.45, 0.7) {
                    return 2;
                }
                return 1;
            }
            0
        }
        "feet" => {
            if rect(p, -0.4, -0.75, 0.15, 0.45) || ell(p, (0.15, 0.48), 0.6, 0.28) {
                if y > 0.62 {
                    return 2;
                }
                return 1;
            }
            0
        }
        "ring" => {
            let d = ((x).powi(2) + (y - 0.15).powi(2)).sqrt();
            if (d - 0.48).abs() < 0.11 {
                return 2;
            }
            if circ(p, (0.0, -0.4), 0.22) {
                return 3;
            }
            0
        }
        "amulet" => {
            let d = (x.powi(2) + (y + 0.2).powi(2)).sqrt();
            if (d - 0.6).abs() < 0.05 && y < 0.2 {
                return 2;
            }
            if circ(p, (0.0, 0.45), 0.3) {
                return if circ(p, (0.0, 0.45), 0.17) { 3 } else { 2 };
            }
            0
        }
        "potion" => {
            if rect(p, -0.14, -0.85, 0.14, -0.62) {
                return 2; // cork
            }
            if rect(p, -0.2, -0.62, 0.2, -0.25) || circ(p, (0.0, 0.25), 0.55) {
                if y > 0.0 {
                    return 1;
                }
                return 4;
            }
            0
        }
        "mug" => {
            if rect(p, -0.45, -0.5, 0.35, 0.75) {
                if y < -0.25 {
                    return 3; // foam
                }
                return 2;
            }
            let d = ((x - 0.4).powi(2) + (y - 0.1).powi(2)).sqrt();
            if (d - 0.28).abs() < 0.08 && x > 0.35 {
                return 2;
            }
            0
        }
        "bowl" => {
            if ell(p, (0.0, 0.1), 0.75, 0.55) && y > 0.1 {
                return 2;
            }
            if ell(p, (0.0, 0.1), 0.7, 0.2) {
                return 1;
            }
            0
        }
        "bread" | "meat" => {
            if ell(p, (0.0, 0.1), 0.75, 0.48) {
                if kind == "bread" && ((x * 4.0).sin() > 0.8 && y < 0.0) {
                    return 2;
                }
                if kind == "meat" && circ(p, (0.55, 0.1), 0.15) {
                    return 3;
                }
                return 1;
            }
            if kind == "meat" && seg(p, (0.6, 0.1), (0.85, 0.1)) < 0.08 {
                return 3;
            }
            0
        }
        "ore" | "gem" => {
            if kind == "gem" {
                let r = 0.7 - y.abs() * 0.4;
                if x.abs() < r && y.abs() < 0.7 && x.abs() + y.abs() * 0.8 < 0.85 {
                    return if x < 0.0 { 1 } else { 3 };
                }
                return 0;
            }
            let rock = ell(p, (0.0, 0.1), 0.75, 0.6) && x + y * 0.3 < 0.7;
            if rock {
                if circ(p, (-0.2, -0.05), 0.15)
                    || circ(p, (0.25, 0.25), 0.12)
                    || circ(p, (0.1, -0.25), 0.1)
                {
                    return 1;
                }
                return 2;
            }
            0
        }
        "ingot" => {
            if y > -0.25 && y < 0.35 && x.abs() < 0.75 - (0.35 - y) * 0.3 {
                return 1;
            }
            0
        }
        "wood" => {
            if rect(p, -0.75, -0.3, 0.5, 0.35) || ell(p, (0.5, 0.025), 0.2, 0.325) {
                if ell(p, (0.5, 0.025), 0.12, 0.2) {
                    return 3;
                }
                return 2;
            }
            0
        }
        "cloth" => {
            if rect(p, -0.65, -0.55, 0.65, 0.55) && (y < 0.4 || ((x * 9.0).sin() * 0.12 + 0.45) > y)
            {
                if (x + y).abs() < 0.06 {
                    return 2;
                }
                return 1;
            }
            0
        }
        "bone" => {
            if seg(p, (-0.5, 0.5), (0.5, -0.5)) < 0.12
                || circ(p, (-0.6, 0.45), 0.16)
                || circ(p, (-0.45, 0.6), 0.16)
                || circ(p, (0.6, -0.45), 0.16)
                || circ(p, (0.45, -0.6), 0.16)
            {
                return 1;
            }
            0
        }
        "herb" => {
            if seg(p, (0.0, 0.8), (0.0, -0.2)) < 0.05 {
                return 2;
            }
            if ell(p, (-0.3, 0.1), 0.3, 0.15)
                || ell(p, (0.3, -0.1), 0.3, 0.15)
                || circ(p, (0.0, -0.45), 0.25)
            {
                return 1;
            }
            0
        }
        "rope" => {
            let d = (x.powi(2) + y.powi(2)).sqrt();
            if ((d - 0.5).abs() < 0.1) || ((d - 0.25).abs() < 0.08) {
                return 1;
            }
            0
        }
        "egg" => {
            if ell(p, (0.0, 0.1), 0.52, 0.72) {
                if circ(p, (-0.2, -0.1), 0.1)
                    || circ(p, (0.2, 0.3), 0.12)
                    || circ(p, (0.15, -0.35), 0.07)
                {
                    return 2;
                }
                return 1;
            }
            0
        }
        "paw" => {
            if ell(p, (0.0, 0.3), 0.38, 0.32)
                || circ(p, (-0.45, -0.15), 0.16)
                || circ(p, (-0.17, -0.45), 0.16)
                || circ(p, (0.17, -0.45), 0.16)
                || circ(p, (0.45, -0.15), 0.16)
            {
                return 1;
            }
            0
        }
        "essence" => {
            if circ(p, (0.0, 0.0), 0.55) {
                return if circ(p, (-0.12, -0.12), 0.25) { 3 } else { 1 };
            }
            0
        }
        "gold" => {
            for (i, c) in [(-0.25, 0.3), (0.25, 0.3), (0.0, -0.05)].iter().enumerate() {
                if ell(p, *c, 0.38, 0.22) {
                    return if i == 2 { 3 } else { 1 };
                }
            }
            0
        }
        _ => {
            // A sack.
            if ell(p, (0.0, 0.2), 0.62, 0.55) || rect(p, -0.2, -0.6, 0.2, -0.2) {
                if (y + 0.25).abs() < 0.06 {
                    return 2;
                }
                return 1;
            }
            0
        }
    }
}

fn render(kind: &str, color: Color) -> Gd<Texture2D> {
    let mut data = PackedByteArray::new();
    data.resize((N * N * 4) as usize);
    let at = |x: i32, y: i32| -> u8 {
        if x < 0 || y < 0 || x >= N || y >= N {
            return 0;
        }
        let p = (
            (x as f32 + 0.5) / N as f32 * 2.0 - 1.0,
            (y as f32 + 0.5) / N as f32 * 2.0 - 1.0,
        );
        shape(kind, (p.0 * 1.12, p.1 * 1.12))
    };
    let secondary = match kind {
        "sword" | "dagger" | "axe" | "mace" | "spear" | "pickaxe" | "staff" | "wand" => {
            Color::from_rgb(0.45, 0.3, 0.18)
        }
        "ring" | "amulet" => Color::from_rgb(0.95, 0.78, 0.35),
        "mug" | "bowl" | "wood" => Color::from_rgb(0.55, 0.38, 0.22),
        "ore" => Color::from_rgb(0.42, 0.4, 0.38),
        "potion" => Color::from_rgb(0.62, 0.45, 0.3),
        _ => color.darkened(0.35),
    };
    let glow = color.lightened(0.45);
    let bytes = data.as_mut_slice();
    for y in 0..N {
        for x in 0..N {
            let i = ((y * N + x) * 4) as usize;
            let s = at(x, y);
            let mut c = Color::from_rgba(0.0, 0.0, 0.0, 0.0);
            if s == 0 {
                // Drop shadow down-right.
                if at(x - 3, y - 3) != 0 {
                    c = Color::from_rgba(0.0, 0.0, 0.0, 0.45);
                }
            } else {
                let base = match s {
                    1 => color,
                    2 => secondary,
                    3 => glow,
                    _ => Color::from_rgba(0.85, 0.92, 1.0, 0.55), // glass
                };
                // Diagonal light from the top-left.
                let shade = 1.15 - (x + y) as f32 / (2 * N) as f32 * 0.55;
                c = Color::from_rgba(
                    (base.r * shade).min(1.0),
                    (base.g * shade).min(1.0),
                    (base.b * shade).min(1.0),
                    base.a,
                );
                let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|(dx, dy)| at(x + dx, y + dy) == 0);
                let inner = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|(dx, dy)| at(x + dx, y + dy) != s && at(x + dx, y + dy) != 0);
                if edge {
                    c = Color::from_rgba(0.06, 0.04, 0.03, 1.0);
                } else if inner {
                    c = c.darkened(0.35);
                } else if at(x - 2, y - 2) == 0 || at(x - 1, y - 2) == 0 {
                    c = c.lightened(0.35); // rim highlight
                }
            }
            bytes[i] = (c.r.clamp(0.0, 1.0) * 255.0) as u8;
            bytes[i + 1] = (c.g.clamp(0.0, 1.0) * 255.0) as u8;
            bytes[i + 2] = (c.b.clamp(0.0, 1.0) * 255.0) as u8;
            bytes[i + 3] = (c.a.clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
    let img = Image::create_from_data(N, N, false, Format::RGBA8, &data).unwrap();
    ImageTexture::create_from_image(&img).unwrap().upcast()
}
