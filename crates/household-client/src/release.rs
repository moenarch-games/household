//! The game's models, `assets/kits/household-kit`, which `kits/household-kit.ts` makes. Natively they
//! are read from that folder, in the browser from an archive of it beside the page, which
//! `scripts/pack-kits.sh` packs.

use render_engine::glam::Vec3;
use render_engine::material::{StandardMaterial, TextureData};
use render_engine::mesh::MeshData;
use render_engine::world::{MaterialId, World};
use render_engine_animation::{Clip, Skeleton};
use render_engine_kits::scene::{KitMaterial, TextureRef};
use render_engine_kits::texture::Encoding;
use render_engine_kits::{Files, Kit};
use std::collections::HashMap;

#[cfg(target_arch = "wasm32")]
const BUILD: &str = include_str!("../../../assets/kits/household-kit/export.ref.json");
/// Every key of the kit begins with it.
const PREFIX: &str = "household-kit.kit.";
/// The movements of a body are with the piece of its name and this, which shows nothing itself.
const CLIPS: &str = ".clips";

/// The kit's materials that shine while what they belong to is on, and with how much light
/// (cd/m²).
const SHINING: [(&str, [f32; 3]); 2] = [
    ("glow", [270.0, 175.0, 88.0]),
    ("screen", [55.0, 100.0, 160.0]),
];

/// A model: its meshes, each with the number of its material.
pub struct Piece {
    pub parts: Vec<(MeshData, usize)>,
    /// What a garment or a body is moved by.
    pub skeleton: Option<Skeleton>,
}

/// The kit, read: the pieces by their short names and what they share.
pub struct Release {
    pub pieces: HashMap<String, Piece>,
    /// Each body's movements, by the body's name.
    pub clips: HashMap<String, Vec<Clip>>,
    materials: Vec<KitMaterial>,
    textures: HashMap<String, TextureData>,
}

impl Release {
    pub fn read(files: impl Files, encoding: Encoding) -> Result<Self, String> {
        let kit = Kit::open(files).map_err(|error| error.to_string())?;
        let mut this = Self {
            pieces: HashMap::new(),
            clips: HashMap::new(),
            materials: Vec::new(),
            textures: HashMap::new(),
        };
        for key in kit.keys() {
            let scene = kit.scene(key, "default").map_err(|e| e.to_string())?;
            let name = key.strip_prefix(PREFIX).unwrap_or(key);
            let mut skins = scene.skins.into_iter();
            let skin = skins.next();
            if let Some(body) = name.strip_suffix(CLIPS) {
                let clips = skin.ok_or("the kit's clips move nothing")?.clips;
                this.clips.insert(body.to_owned(), clips);
                continue;
            }
            let mut parts = Vec::new();
            for part in scene.parts {
                for texture in part.material.textures() {
                    if !this.textures.contains_key(&texture.path) {
                        let read = kit.texture_data(texture, encoding);
                        let mut data = read.map_err(|error| error.to_string())?;
                        data.sampler.anisotropy_clamp = Some(8);
                        this.textures.insert(texture.path.clone(), data);
                    }
                }
                let known = this
                    .materials
                    .iter()
                    .position(|m| m.name == part.material.name);
                let material = known.unwrap_or_else(|| {
                    this.materials.push(part.material.clone());
                    this.materials.len() - 1
                });
                parts.push((part.mesh, material));
            }
            let skeleton = skin.map(|skin| skin.skeleton);
            this.pieces
                .insert(name.to_owned(), Piece { parts, skeleton });
        }
        if this.pieces.is_empty() {
            return Err("the kit is empty".into());
        }
        Ok(this)
    }

    /// The number of a material by its name in the kit.
    pub fn material_named(&self, name: &str) -> Option<usize> {
        self.materials.iter().position(|m| m.name == name)
    }

    /// Puts the materials into the world, in the pieces' numbering.
    /// Those of [`SHINING`] are dark; the second list has them again as they are when lit.
    pub fn materials(&self, world: &mut World) -> (Vec<MaterialId>, Vec<(MaterialId, MaterialId)>) {
        let ids: HashMap<&str, _> = (self.textures.iter())
            .map(|(path, texture)| (path.as_str(), world.add_texture(texture)))
            .collect();
        let of = |texture: &Option<TextureRef>| {
            texture
                .as_ref()
                .and_then(|t| ids.get(t.path.as_str()).copied())
        };
        let materials = self.materials.iter().map(|m| StandardMaterial {
            base_color_texture: of(&m.base_color_texture),
            normal_map_texture: of(&m.normal_map_texture),
            metallic_roughness_texture: of(&m.metallic_roughness_texture),
            occlusion_texture: of(&m.occlusion_texture),
            emissive_texture: of(&m.emissive_texture),
            ..m.material
        });
        let materials: Vec<StandardMaterial> = materials.collect();
        let mut lit = Vec::new();
        let ids = (materials.iter().zip(&self.materials)).map(|(material, named)| {
            let Some((_, light)) = SHINING.iter().find(|(name, _)| *name == named.name) else {
                return world.add_material(material);
            };
            let dark = world.add_material(&StandardMaterial {
                emissive: Vec3::ZERO,
                ..*material
            });
            let shining = world.add_material(&StandardMaterial {
                emissive: Vec3::from(*light),
                ..*material
            });
            lit.push((dark, shining));
            dark
        });
        (ids.collect(), lit)
    }
}

/// Reads the kit from `$HOUSEHOLD_KIT`, any build of it, or from the game's own `assets`.
#[cfg(not(target_arch = "wasm32"))]
pub fn read(encoding: Encoding) -> Result<Release, String> {
    let folder = std::env::var_os("HOUSEHOLD_KIT").map_or_else(
        || {
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../assets/kits/household-kit"
            )
            .into()
        },
        std::path::PathBuf::from,
    );
    Release::read(render_engine_kits::Dir(folder), encoding)
        .map_err(|error| format!("no kit: {error}"))
}

/// Fetches the kit's archive from beside the page.
#[cfg(target_arch = "wasm32")]
pub async fn fetch(encoding: Encoding) -> Result<Release, String> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    let failed = |error: JsValue| format!("the kit did not come: {error:?}");
    let window = web_sys::window().ok_or("no window")?;
    // The hash in the address keeps a cached older release away.
    let build: serde_json::Value = serde_json::from_str(BUILD).map_err(|e| e.to_string())?;
    let build = build["sha256"].as_str().ok_or("the kit has no name")?;
    let address = format!("household-kit.kit.tar?{build}");
    let answer = JsFuture::from(window.fetch_with_str(&address)).await;
    let answer: web_sys::Response = answer.map_err(failed)?.dyn_into().map_err(failed)?;
    if !answer.ok() {
        return Err(format!("the kit did not come: HTTP {}", answer.status()));
    }
    let body = JsFuture::from(answer.array_buffer().map_err(failed)?).await;
    let bytes = js_sys::Uint8Array::new(&body.map_err(failed)?).to_vec();
    Release::read(untar(&bytes)?, encoding)
}

/// The files of a plain tar archive.
#[cfg(any(target_arch = "wasm32", test))]
fn untar(tar: &[u8]) -> Result<HashMap<String, Vec<u8>>, String> {
    const DAMAGED: &str = "the kit's archive is damaged";
    let mut files = HashMap::new();
    let mut at = 0;
    while let Some(header) = tar.get(at..at + 512) {
        if header.iter().all(|byte| *byte == 0) {
            break;
        }
        let text = |from: usize, long: usize| {
            let field = &header[from..from + long];
            let end = field.iter().position(|byte| *byte == 0).unwrap_or(long);
            std::str::from_utf8(&field[..end]).map_err(|_| DAMAGED)
        };
        let size = usize::from_str_radix(text(124, 12)?.trim(), 8).map_err(|_| DAMAGED)?;
        let (name, folder) = (text(0, 100)?, text(345, 155)?);
        let name = if folder.is_empty() {
            name.to_owned()
        } else {
            format!("{folder}/{name}")
        };
        let start = at + 512;
        let bytes = start.checked_add(size).and_then(|end| tar.get(start..end));
        let bytes = bytes.ok_or(DAMAGED)?;
        if matches!(header[156], b'0' | 0) {
            files.insert(name.trim_start_matches("./").to_owned(), bytes.to_vec());
        }
        at = start + size.div_ceil(512) * 512;
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::clip;
    use household_sim::Catalogue;
    use household_sim::family::{OUTFITS, child_look, grown_look};

    #[test]
    fn the_kit_has_a_model_for_all_there_is_and_every_movement() {
        let kit = read(Encoding::Rgba8).unwrap();
        for kind in Catalogue::own().kinds.values() {
            let model = kind.shape.model.as_str();
            assert!(kit.pieces.contains_key(model), "{model}");
            for (offer, body) in (kind.offers.iter()).flat_map(|offer| {
                ["person.woman", "person.man", "person.child"].map(|body| (offer, body))
            }) {
                let name = clip(offer.movement, None);
                let found = kit.clips[body].iter().any(|clip| clip.name() == name);
                assert!(found, "{body} cannot {name}");
            }
        }
    }

    #[test]
    fn everything_a_child_wears_is_there_and_so_is_what_they_grow_into() {
        let kit = read(Encoding::Rgba8).unwrap();
        let has = |look: &household_sim::person::Look| {
            let body = look.body.as_str().replace("body.", "person.");
            for piece in ["skin", "face"]
                .into_iter()
                .chain(look.wears.iter().map(|(key, _)| key.as_str()))
            {
                let name = format!("{body}.{piece}");
                assert!(kit.pieces.contains_key(&name), "{name}");
            }
        };
        for hair in ["hair.short", "hair.bun", "hair.curls"] {
            for outfit in OUTFITS {
                let mut look = child_look(
                    [200, 160, 130],
                    (hair, [60, 40, 30]),
                    [90, 140, 170],
                    outfit,
                );
                has(&look);
                for body in ["body.woman", "body.man"] {
                    look = grown_look(&look, body);
                    has(&look);
                }
            }
        }
    }

    #[test]
    fn an_archive_gives_its_files_back_and_a_cut_one_an_error() {
        let mut tar = vec![0; 512];
        tar[..12].copy_from_slice(b"resources/a\0");
        tar[124..136].copy_from_slice(b"00000001130\0");
        tar[156] = b'0';
        let long = vec![7; 600];
        tar.extend(&long);
        assert_eq!(untar(&tar).unwrap()["resources/a"], long);
        assert!(untar(&tar[..900]).is_err());
    }
}
