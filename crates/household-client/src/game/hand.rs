//! What a press would build: from the tool, the pointer and the picture of the house to one
//! [`Build`]. The simulation says whether it can be done and what it costs.

use super::aim::Struck;
use crate::hud::Tool;
use crate::models::{LOW, TALL};
use crate::stage::{Mark, metres, turned};
use household_sim::Build;
use household_sim::catalogue::{Kind, Stands};
use household_sim::grid::{Along, Cell, Edge, Tile, Turn};
use household_sim::home::{Lot, ObjectId};
use household_sim::picture::PictureId;
use household_sim::world::World;
use render_engine::glam::{Mat4, Vec2, Vec3};
use std::f32::consts::FRAC_PI_2;

/// The state of building.
#[derive(Default)]
pub struct Hand {
    pub tool: Tool,
    pub turn: Turn,
    /// The piece taken up to be put elsewhere.
    pub lifted: Option<ObjectId>,
    /// Where a line or an area was begun.
    pub from: Option<Vec2>,
    pub whole_room: bool,
    pub picture: Option<PictureId>,
}

fn corner(at: Vec2) -> (i16, i16) {
    (at.x.round() as i16, at.y.round() as i16)
}

pub fn tile(at: Vec2) -> Tile {
    Tile::new(at.x.floor() as i16, at.y.floor() as i16)
}

/// The grid's line nearest to a point.
fn nearest(at: Vec2) -> Edge {
    let by = at - at.round();
    if by.x.abs() < by.y.abs() {
        Edge::new(at.x.round() as i16, at.y.floor() as i16, Along::Y)
    } else {
        Edge::new(at.x.floor() as i16, at.y.round() as i16, Along::X)
    }
}

/// The corner at the end of a straight line towards a point.
fn straight(from: (i16, i16), to: Vec2) -> (i16, i16) {
    let to = corner(to);
    if (to.0 - from.0).abs() >= (to.1 - from.1).abs() {
        (to.0, from.1)
    } else {
        (from.0, to.1)
    }
}

fn ends(edge: Edge) -> ((i16, i16), (i16, i16)) {
    let from = (edge.x, edge.y);
    (
        from,
        if edge.along == Along::X {
            (edge.x + 1, edge.y)
        } else {
            (edge.x, edge.y + 1)
        },
    )
}

/// Where a piece goes that is held at the pointer: its corner cell and how it is turned.
fn place(kind: &Kind, turn: Turn, floor: Vec2, wall: Option<Struck>) -> (Cell, Turn) {
    let hung = wall.filter(|_| kind.shape.stands == Stands::Wall);
    let turn = hung.map_or(turn, |wall| wall.edge.looks()[wall.side]);
    let (w, d) = kind.covers(turn);
    let start = |at: f32, wide: i16| (at * 2.0 - f32::from(wide) / 2.0).round() as i16;
    let Some(wall) = hung else {
        return (Cell::new(start(floor.x, w), start(floor.y, d)), turn);
    };
    // Against the wall that was pointed at, on that side of it.
    let (x, y) = (wall.edge.x * 2, wall.edge.y * 2);
    let cell = match (wall.edge.along, wall.side) {
        (Along::X, 0) => Cell::new(start(wall.at.x, w), y - d),
        (Along::X, _) => Cell::new(start(wall.at.x, w), y),
        (Along::Y, 0) => Cell::new(x - w, start(wall.at.z, d)),
        (Along::Y, _) => Cell::new(x, start(wall.at.z, d)),
    };
    (cell, turn)
}

impl Hand {
    /// Whether a press begins something that ends elsewhere.
    pub fn draws(&self) -> bool {
        matches!(
            self.tool,
            Tool::Wall | Tool::Breach | Tool::Floor(_) | Tool::Bare
        )
    }

    pub fn drop(&mut self) {
        (self.from, self.lifted) = (None, None);
    }

    /// The change a press (or letting go) at the pointer would make.
    pub fn build(
        &self,
        sim: &World,
        lot: &Lot,
        floor: Vec2,
        wall: Option<Struck>,
    ) -> Option<Build> {
        let catalogue = sim.catalogue();
        let level = 0;
        let edge = wall.map_or_else(|| nearest(floor), |wall| wall.edge);
        Some(match &self.tool {
            Tool::Hand => {
                let id = self.lifted?;
                let (object, kind) = lot.object(catalogue, id)?;
                let _ = object;
                let (cell, turn) = place(kind, self.turn, floor, wall);
                Build::Move {
                    object: id,
                    cell,
                    turn,
                }
            }
            Tool::Piece(key) => {
                let kind = catalogue.kind_of(key)?;
                let (cell, turn) = place(kind, self.turn, floor, wall);
                Build::Buy {
                    kind: key.clone(),
                    cell,
                    turn,
                    picture: self.picture,
                }
            }
            Tool::Wall => {
                let from = corner(self.from?);
                Build::Walls {
                    level,
                    from,
                    to: straight(from, floor),
                }
            }
            Tool::Breach => {
                let line = self
                    .from
                    .map(|from| (corner(from), straight(corner(from), floor)));
                let (from, to) = line.filter(|(a, b)| a != b).unwrap_or_else(|| ends(edge));
                Build::Clear { level, from, to }
            }
            Tool::Opening(key) => Build::Opening {
                edge,
                kind: Some(key.clone()),
            },
            Tool::Brick => Build::Opening { edge, kind: None },
            Tool::Paint(paint) if self.whole_room => {
                let tile = wall.map_or_else(|| tile(floor), |wall| wall.edge.tiles()[wall.side]);
                Build::PaintRoom {
                    tile,
                    paint: Some(paint.clone()),
                }
            }
            Tool::Paint(paint) => {
                let wall = wall?;
                Build::Paint {
                    edge,
                    side: wall.side as u8,
                    paint: Some(paint.clone()),
                }
            }
            Tool::Floor(key) => Build::Floor {
                from: tile(self.from.unwrap_or(floor)),
                to: tile(floor),
                floor: Some(key.clone()),
            },
            Tool::Bare => Build::Floor {
                from: tile(self.from.unwrap_or(floor)),
                to: tile(floor),
                floor: None,
            },
        })
    }
}

fn tint(good: bool) -> Vec3 {
    if good {
        Vec3::new(0.25, 0.75, 0.32)
    } else {
        Vec3::new(0.95, 0.16, 0.08)
    }
}

fn on_edge(edge: Edge) -> Mat4 {
    let turn = if edge.along == Along::X {
        0.0
    } else {
        FRAC_PI_2
    };
    Mat4::from_translation(metres(edge.middle())) * Mat4::from_rotation_y(turn)
}

/// Shows on the ground what a change would be.
pub fn marks(sim: &World, lot: &Lot, what: &Build, good: bool, walls_low: bool) -> Vec<Mark> {
    let tint = tint(good);
    let mark = |name: &str, place, fade| Mark {
        name: name.into(),
        place,
        tint,
        fade,
    };
    let wall = |edge: Edge| {
        let tall = if walls_low { LOW * 2.0 } else { TALL };
        let place = on_edge(edge) * Mat4::from_scale(Vec3::new(1.0, tall / TALL, 1.0));
        mark("mark.wall", place, 0.45)
    };
    let ground = |x: f32, y: f32, wide: f32| {
        let place = Mat4::from_translation(Vec3::new(x, 0.0, y))
            * Mat4::from_scale(Vec3::new(wide, 1.0, wide));
        mark("mark.tile", place, 0.55)
    };
    match what {
        Build::Walls { level, from, to } | Build::Clear { level, from, to } => {
            Edge::run(*level, *from, *to)
                .into_iter()
                .map(wall)
                .collect()
        }
        Build::Opening { edge, .. } | Build::Paint { edge, .. } => vec![wall(*edge)],
        Build::PaintRoom { tile, .. } => {
            let plan = sim.plan(
                sim.state
                    .lots
                    .iter()
                    .find(|(_, l)| std::ptr::eq(*l, lot))
                    .map_or(household_sim::LotId(0), |(id, _)| *id),
            );
            let room = plan
                .room_at(*tile)
                .filter(|&room| !plan.rooms[room].outdoors);
            let tiles = room.map_or(vec![*tile], |room| plan.rooms[room].tiles.clone());
            tiles
                .iter()
                .map(|t| ground(f32::from(t.x) + 0.5, f32::from(t.y) + 0.5, 1.0))
                .collect()
        }
        Build::Floor { from, to, .. } => {
            let (x, y) = (
                (from.x.min(to.x), from.x.max(to.x)),
                (from.y.min(to.y), from.y.max(to.y)),
            );
            let all = (y.0..=y.1).flat_map(|y| (x.0..=x.1).map(move |x| (x, y)));
            all.take(300)
                .map(|(x, y)| ground(f32::from(x) + 0.5, f32::from(y) + 0.5, 1.0))
                .collect()
        }
        Build::Buy { cell, turn, .. } | Build::Move { cell, turn, .. } => {
            let kind = match what {
                Build::Buy { kind, .. } => sim.catalogue().kind_of(kind),
                Build::Move { object, .. } => {
                    lot.object(sim.catalogue(), *object).map(|(_, kind)| kind)
                }
                _ => None,
            };
            let Some(kind) = kind else {
                return Vec::new();
            };
            let (w, d) = kind.covers(*turn);
            let half = |v: i16| f32::from(v) / 2.0;
            let middle = Vec3::new(
                half(cell.x) + half(w) / 2.0,
                0.0,
                half(cell.y) + half(d) / 2.0,
            );
            let mut all: Vec<Mark> = (0..d)
                .flat_map(|y| (0..w).map(move |x| (cell.x + x, cell.y + y)))
                .map(|(x, y)| ground(half(x) + 0.25, half(y) + 0.25, 0.5))
                .collect();
            let shown = Mark {
                name: kind.shape.model.as_str().into(),
                place: Mat4::from_translation(middle) * turned(*turn),
                tint: if good {
                    Vec3::ONE
                } else {
                    Vec3::new(1.0, 0.45, 0.4)
                },
                fade: if good { 0.85 } else { 0.55 },
            };
            all.push(shown);
            all
        }
        Build::Sell { .. } => Vec::new(),
    }
}
