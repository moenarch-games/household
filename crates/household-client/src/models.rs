//! What things look like, by their names in the kit ([`crate::release`]). Until the kit is there,
//! plain blocks of the same size take its place, so that a page plays before its models have
//! come; the blocks are cut from the same shapes the simulation reads.

use crate::release::Release;
use crate::shape::Shaper;
use household_sim::Catalogue;
use household_sim::catalogue::{Key, Kind, Stands};
use render_engine::glam::{Mat4, Vec3};
use render_engine::material::StandardMaterial;
use render_engine::mesh::MeshData;
use render_engine::world::{MaterialId, MeshId, World};
use render_engine_animation::{Clip, Skeleton};
use std::collections::HashMap;

/// Half a wall's thickness and its height, whole and cut down.
pub const HALF: f32 = 0.06;
pub const TALL: f32 = 2.6;
pub const LOW: f32 = 0.3;

/// A mesh and its material.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    pub mesh: MeshId,
    pub material: MaterialId,
}

/// The materials that are not the kit's.
pub struct Palette {
    pub plain: MaterialId,
    /// Shows its own colour whatever the light: the player's marks on the floor.
    pub mark: MaterialId,
    pub lawn: MaterialId,
}

pub fn plain(color: [f32; 3], roughness: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: Vec3::from(color).extend(1.0),
        perceptual_roughness: roughness,
        reflectance: 0.25,
        ..StandardMaterial::default()
    }
}

/// How a wall's side ends at a corner: how far it reaches beyond the grid's line there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum End {
    /// Another wall's side begins before it.
    Inner,
    Straight,
    /// It goes round the corner.
    Outer,
}

impl End {
    fn beyond(self) -> f32 {
        match self {
            Self::Inner => -HALF,
            Self::Straight => 0.0,
            Self::Outer => HALF,
        }
    }
}

struct Figure {
    parts: Vec<(MeshData, usize)>,
    skeleton: Option<Skeleton>,
}

/// See the module.
pub struct Models {
    pub palette: Palette,
    made: HashMap<String, Vec<Layer>>,
    sides: HashMap<(String, End, End), Vec<Layer>>,
    pieces: HashMap<String, Figure>,
    materials: Vec<MaterialId>,
    picture: Option<MaterialId>,
    /// Materials of what is off, each with the one of what is on.
    lit: Vec<(MaterialId, MaterialId)>,
    /// Each body's movements, by the body's name.
    pub clips: HashMap<String, Vec<Clip>>,
}

impl Models {
    pub fn new(world: &mut World) -> Self {
        let mut add = |material: &StandardMaterial| world.add_material(material);
        let unlit = |color: [f32; 3]| StandardMaterial {
            unlit: true,
            ..plain(color, 1.0)
        };
        Self {
            palette: Palette {
                plain: add(&plain([0.86, 0.84, 0.80], 0.8)),
                mark: add(&unlit([1.0, 1.0, 1.0])),
                lawn: add(&plain([0.23, 0.33, 0.12], 0.95)),
            },
            made: HashMap::new(),
            sides: HashMap::new(),
            pieces: HashMap::new(),
            materials: Vec::new(),
            picture: None,
            lit: Vec::new(),
            clips: HashMap::new(),
        }
    }

    /// Takes the kit's models from now on. Nothing may still show what was there before.
    pub fn stock(&mut self, world: &mut World, release: Release) {
        let sides = self.sides.drain().map(|(_, layers)| layers);
        let made = self.made.drain().map(|(_, layers)| layers);
        for layer in sides.chain(made).flatten() {
            world.remove_mesh(layer.mesh);
        }
        (self.materials, self.lit) = release.materials(world);
        let picture = release.material_named("picture");
        self.picture = picture.map(|i| self.materials[i]);
        self.clips = release.clips;
        self.pieces = (release.pieces.into_iter())
            .map(|(name, piece)| {
                let (parts, skeleton) = (piece.parts, piece.skeleton);
                (name, Figure { parts, skeleton })
            })
            .collect();
    }

    pub fn is_stocked(&self) -> bool {
        !self.pieces.is_empty()
    }

    /// Whether a material stands for the player's picture.
    pub fn is_picture(&self, material: MaterialId) -> bool {
        self.picture == Some(material) || !self.is_stocked()
    }

    /// How a material looks when the thing is on, if it then shines.
    pub fn lit(&self, material: MaterialId) -> Option<MaterialId> {
        let pair = self.lit.iter().find(|(dark, _)| *dark == material);
        pair.map(|(_, shining)| *shining)
    }

    pub fn has(&self, name: &str) -> bool {
        self.pieces.contains_key(name)
    }

    pub fn skeleton(&self, name: &str) -> Option<&Skeleton> {
        self.pieces.get(name)?.skeleton.as_ref()
    }

    fn add(&self, world: &mut World, parts: &[(MeshData, usize)]) -> Vec<Layer> {
        let layer = |(mesh, material): &(MeshData, usize)| Layer {
            mesh: world.add_mesh(mesh),
            material: self.materials[*material],
        };
        parts.iter().map(layer).collect()
    }

    /// The layers of a piece by its name; nothing if the kit has none of that name.
    pub fn look(&mut self, world: &mut World, name: &str) -> Vec<Layer> {
        if let Some(layers) = self.made.get(name) {
            return layers.clone();
        }
        let layers = match self.pieces.get(name) {
            Some(piece) => self.add(world, &piece.parts),
            None => {
                let p = &self.palette;
                let block = match name {
                    "garden.lawn" => {
                        Some((boxes(&[(v(-2.0, -0.1, -2.0), v(2.0, 0.0, 2.0))]), p.lawn))
                    }
                    "garden.tuft" | "garden.flower" => None,
                    _ if name.starts_with("mark.") => mark(name).map(|mesh| (mesh, p.mark)),
                    _ => standin(name).map(|mesh| (mesh, p.plain)),
                };
                block.map_or(Vec::new(), |(mesh, material)| {
                    let mesh = world.add_mesh(&mesh);
                    vec![Layer { mesh, material }]
                })
            }
        };
        self.made.insert(name.to_owned(), layers.clone());
        layers
    }

    /// One side of a metre of wall, reaching to where the next one takes over.
    pub fn side(&mut self, world: &mut World, name: &str, left: End, right: End) -> Vec<Layer> {
        let key = (name.to_owned(), left, right);
        if let Some(layers) = self.sides.get(&key) {
            return layers.clone();
        }
        let plain_side = [(side_block(name), usize::MAX)];
        let parts = self.pieces.get(name).map_or(&plain_side[..], |p| &p.parts);
        let layers = (parts.iter())
            .map(|(mesh, material)| {
                let mut mesh = mesh.clone();
                for point in &mut mesh.positions {
                    if point.x < -0.499 {
                        point.x -= left.beyond();
                    } else if point.x > 0.499 {
                        point.x += right.beyond();
                    }
                }
                Layer {
                    mesh: world.add_mesh(&mesh),
                    material: self
                        .materials
                        .get(*material)
                        .copied()
                        .unwrap_or(self.palette.plain),
                }
            })
            .collect::<Vec<_>>();
        self.sides.insert(key, layers.clone());
        layers
    }
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn boxes(all: &[(Vec3, Vec3)]) -> MeshData {
    let mut shaper = Shaper::new(1.0);
    for (i, &(from, to)) in all.iter().enumerate() {
        let place = Mat4::from_translation((from + to) / 2.0);
        shaper.block(place, (to - from) / 2.0, 0.008, 0.0, i as u32);
    }
    shaper.finish()
}

/// The front of a wall that has not come from the kit, with its hole.
fn side_block(name: &str) -> MeshData {
    let height = if name.ends_with(".low") { LOW } else { TALL };
    let hole = match name.trim_start_matches("wall.").trim_end_matches(".low") {
        "side" => None,
        "window" => Some((0.95, 2.05)),
        "window.tall" => Some((0.25, 2.15)),
        _ => Some((0.0, 2.1)),
    };
    let mut shaper = Shaper::new(1.0);
    let mut sheet = |x: (f32, f32), y: (f32, f32)| {
        if x.1 > x.0 && y.1 > y.0 {
            let (right, up) = (Vec3::X * (x.1 - x.0), Vec3::Y * (y.1 - y.0));
            shaper.sheet(v(x.0, y.0, HALF), right, up, false);
        }
    };
    if let Some((low, high)) = hole {
        sheet((-0.5, -0.42), (0.0, height));
        sheet((0.42, 0.5), (0.0, height));
        sheet((-0.42, 0.42), (0.0, f32::min(low, height)));
        sheet((-0.42, 0.42), (high, height));
    } else {
        sheet((-0.5, 0.5), (0.0, height));
    }
    shaper.finish()
}

/// The player's marks: they are drawn on the floor, not things in the house.
fn mark(name: &str) -> Option<MeshData> {
    let mut shaper = Shaper::new(1.0);
    match name {
        "mark.ring" => {
            let around = |i: u8| {
                let turn = f32::from(i) / 40.0 * std::f32::consts::TAU;
                v(turn.cos(), 0.0, turn.sin())
            };
            for i in 0..40 {
                // Dashes, so that it reads as drawn on the floor.
                if i % 5 != 4 {
                    let (a, b) = (
                        around(i) * 0.36 + Vec3::Y * 0.02,
                        around(i + 1) * 0.36 + Vec3::Y * 0.02,
                    );
                    let out = around(i) * 0.035;
                    shaper.sheet(a, b - a, out, false);
                    shaper.sheet(a, out, b - a, false);
                }
            }
        }
        "mark.tile" => shaper.sheet(v(-0.48, 0.022, 0.48), Vec3::X * 0.96, Vec3::Z * -0.96, true),
        "mark.dot" => shaper.sheet(v(-0.09, 0.03, 0.09), Vec3::X * 0.18, Vec3::Z * -0.18, true),
        "mark.wall" => shaper.block(
            Mat4::from_translation(Vec3::Y * TALL / 2.0),
            v(0.5, TALL / 2.0, HALF),
            0.0,
            0.0,
            1,
        ),
        _ => return None,
    }
    Some(shaper.finish())
}

/// Plain blocks for what the kit does not have yet.
fn standin(name: &str) -> Option<MeshData> {
    let catalogue = Catalogue::own();
    if let Some(kind) = catalogue.kind_of(&Key::from(name)) {
        return Some(boxes(&furniture(kind)));
    }
    let (h, low) = (HALF, name.ends_with(".low"));
    let top = if low { LOW } else { TALL };
    let all = match name {
        "wall.post" | "wall.post.low" => vec![(v(-h, 0.0, -h) * 0.98, v(h * 0.98, top, h * 0.98))],
        "wall.cap" | "wall.cap.low" => {
            vec![(v(h - 0.5, top - 0.01, -h), v(0.5 - h, top, h))]
        }
        "person.body" => vec![
            (v(-0.11, 0.0, -0.09), v(0.11, 0.85, 0.09)),
            (v(-0.22, 0.85, -0.12), v(0.22, 1.42, 0.12)),
            (v(-0.1, 1.48, -0.11), v(0.1, 1.74, 0.11)),
        ],
        "person.body.sit" => vec![
            (v(-0.18, -0.05, 0.05), v(0.18, 0.12, 0.5)),
            (v(-0.16, -0.45, 0.38), v(0.16, 0.0, 0.5)),
            (v(-0.22, 0.0, -0.14), v(0.22, 0.58, 0.1)),
            (v(-0.1, 0.63, -0.12), v(0.1, 0.89, 0.1)),
        ],
        "person.body.lie" => vec![
            (v(-0.22, 0.0, -0.45), v(0.22, 0.2, 0.85)),
            (v(-0.1, 0.02, -0.78), v(0.1, 0.24, -0.5)),
        ],
        "prop.pot" | "prop.cake" => vec![(v(-0.13, 0.0, -0.13), v(0.13, 0.14, 0.13))],
        "prop.plate" | "prop.dirty" => vec![(v(-0.11, 0.0, -0.11), v(0.11, 0.025, 0.11))],
        "prop.book" => vec![(v(-0.12, 0.0, -0.09), v(0.12, 0.03, 0.09))],
        "prop.snack" | "prop.brush" | "prop.can" | "prop.groceries" => {
            vec![(v(-0.05, 0.0, -0.05), v(0.05, 0.12, 0.05))]
        }
        "prop.guitar" => vec![
            (v(-0.2, -0.17, -0.05), v(0.2, 0.17, 0.05)),
            (v(0.2, -0.03, 0.0), v(0.7, 0.03, 0.05)),
        ],
        "prop.saw" => vec![(v(-0.01, -0.05, 0.0), v(0.01, 0.05, 0.44))],
        "prop.hoe" => vec![(v(-0.015, -0.9, 0.3), v(0.015, 0.3, 0.33))],
        _ if name.starts_with("floor.") => vec![(v(-0.5, -0.03, -0.5), v(0.5, 0.012, 0.5))],
        _ => return None,
    };
    Some(boxes(&all))
}

/// What a kind of furniture takes up, with its seats and lying places at their heights.
fn furniture(kind: &Kind) -> Vec<(Vec3, Vec3)> {
    let shape = &kind.shape;
    let (w, d) = (
        f32::from(shape.footprint.0) / 4.0,
        f32::from(shape.footprint.1) / 4.0,
    );
    let high = shape.height as f32 / 1000.0;
    let seat = shape
        .places
        .iter()
        .map(|p| p.height)
        .filter(|&h| h > 200)
        .min();
    match (shape.stands, seat) {
        (Stands::Door | Stands::Window, _) => vec![
            (v(-0.42, 0.0, -0.03), v(-0.38, high.min(2.1), 0.03)),
            (v(0.38, 0.0, -0.03), v(0.42, high.min(2.1), 0.03)),
        ],
        (Stands::Rug, _) => vec![(v(-w, 0.0, -d), v(w, 0.02, d))],
        (Stands::Wall, _) => vec![(v(-w, high - 0.5, -d), v(w, high, -d + 0.05))],
        (Stands::Floor, Some(seat)) => {
            let seat = seat as f32 / 1000.0;
            let (w, d) = (w - 0.03, d - 0.03);
            vec![
                (v(-w, 0.0, -d), v(w, seat, d)),
                (v(-w, seat, -d), v(w, high, -d + 0.1)),
            ]
        }
        (Stands::Floor, None) if !shape.slots.is_empty() || shape.lamp.is_some() => {
            let (w, d, foot) = (w - 0.03, d - 0.03, 0.04);
            vec![
                (v(-w, high - 0.05, -d), v(w, high, d)),
                (v(-foot, 0.0, -foot), v(foot, high - 0.05, foot)),
            ]
        }
        (Stands::Floor, None) => vec![(v(0.03 - w, 0.0, 0.03 - d), v(w - 0.03, high, d - 0.03))],
    }
}
