//! What follows from how a home is built: where one can walk, which rooms there are, and the way
//! from one place to another. Worked out anew whenever something is built or moved, and never saved.
//!
//! No physics engine is behind this. A home is a grid of half-metre cells, everything in it stands
//! on that grid, and what a player builds has to be judged at once and alike on every machine.

use crate::catalogue::{Catalogue, Key, Stands};
use crate::grid::{Cell, Edge, Spot, Tile, Turn, length};
use crate::home::{Lot, ObjectId};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// A room, or everything out of doors.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Room {
    pub tiles: Vec<Tile>,
    pub outdoors: bool,
    pub doors: u16,
    pub windows: u16,
    pub lamps: Vec<ObjectId>,
    /// How much one likes to be in it for what stands there.
    pub charm: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Between {
    Nothing,
    Door,
    Wall,
}

/// See the module.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// Cells to the east and to the south.
    size: (i16, i16),
    /// Whether something stands on a cell.
    taken: Vec<bool>,
    /// What is between a cell and the next on each side.
    open: Vec<[Between; 4]>,
    room_of: Vec<u16>,
    pub rooms: Vec<Room>,
}

/// Costs of a step to the next cell, straight and across.
const STRAIGHT: u32 = 10;
const ACROSS: u32 = 14;
/// What a cell costs more when somebody stands there.
pub const CROWDED: u32 = 30;

impl Plan {
    #[must_use]
    pub fn new(lot: &Lot, catalogue: &Catalogue) -> Self {
        let size = (lot.size.0 * 2, lot.size.1 * 2);
        let cells = size.0 as usize * size.1 as usize;
        let mut plan = Self {
            size,
            taken: vec![false; cells],
            open: vec![[Between::Nothing; 4]; cells],
            room_of: Vec::new(),
            rooms: Vec::new(),
        };
        for (_, object, kind) in lot.furniture(catalogue) {
            if kind.shape.stands == Stands::Floor {
                for cell in object.cells(kind) {
                    if let Some(i) = plan.index(cell) {
                        plan.taken[i] = true;
                    }
                }
            }
        }
        let is_door = |key: &Key| {
            let kind = catalogue.kind_of(key);
            kind.is_some_and(|kind| kind.shape.stands == Stands::Door)
        };
        for i in 0..cells {
            let cell = plan.cell(i);
            for side in Turn::ALL {
                let (x, y) = side.ahead();
                let wall = cell.crossing(side).and_then(|edge| lot.walls.get(&edge));
                let there = plan.index(cell.offset(x as i16, y as i16));
                plan.open[i][usize::from(side.quarters())] = match (there, wall) {
                    (None, _) => Between::Wall,
                    (_, None) => Between::Nothing,
                    (_, Some(wall)) if wall.opening.as_ref().is_some_and(is_door) => Between::Door,
                    _ => Between::Wall,
                };
            }
        }
        plan.find_rooms(lot);
        for (edge, wall) in &lot.walls {
            let Some(opening) = &wall.opening else {
                continue;
            };
            for tile in edge.tiles() {
                if let Some(room) = plan.room_at(tile) {
                    let room = &mut plan.rooms[room];
                    if is_door(opening) {
                        room.doors += 1;
                    } else {
                        room.windows += 1;
                    }
                }
            }
        }
        for (id, object, kind) in lot.furniture(catalogue) {
            if let Some(room) = plan.room_at(object.cell.tile()) {
                plan.rooms[room].charm += object.charm(kind);
                if kind.shape.lamp.is_some() {
                    plan.rooms[room].lamps.push(id);
                }
            }
        }
        plan
    }

    fn index(&self, cell: Cell) -> Option<usize> {
        let inside = cell.level == 0
            && (0..self.size.0).contains(&cell.x)
            && (0..self.size.1).contains(&cell.y);
        inside.then(|| cell.y as usize * self.size.0 as usize + cell.x as usize)
    }

    fn cell(&self, index: usize) -> Cell {
        let wide = self.size.0 as usize;
        Cell::new((index % wide) as i16, (index / wide) as i16)
    }

    fn find_rooms(&mut self, lot: &Lot) {
        let (w, d) = lot.size;
        const NONE: u16 = u16::MAX;
        self.room_of = vec![NONE; w as usize * d as usize];
        let at = |tile: Tile| tile.y as usize * w as usize + tile.x as usize;
        for first in lot.tiles() {
            if self.room_of[at(first)] != NONE {
                continue;
            }
            let number = self.rooms.len() as u16;
            let mut room = Room::default();
            let mut next = vec![first];
            self.room_of[at(first)] = number;
            while let Some(tile) = next.pop() {
                room.tiles.push(tile);
                for side in Turn::ALL {
                    let there = tile.beside(side);
                    if !lot.has_tile(there) {
                        // The lot's border has no walls: whatever reaches it is out of doors.
                        room.outdoors = true;
                    } else if self.room_of[at(there)] == NONE
                        && !lot.walls.contains_key(&tile.side(side))
                    {
                        self.room_of[at(there)] = number;
                        next.push(there);
                    }
                }
            }
            room.tiles.sort();
            self.rooms.push(room);
        }
    }

    /// The number of a tile's room.
    #[must_use]
    pub fn room_at(&self, tile: Tile) -> Option<usize> {
        let (w, d) = (self.size.0 / 2, self.size.1 / 2);
        let inside = tile.level == 0 && (0..w).contains(&tile.x) && (0..d).contains(&tile.y);
        let i = inside.then(|| tile.y as usize * w as usize + tile.x as usize)?;
        self.room_of.get(i).map(|&room| usize::from(room))
    }

    #[must_use]
    pub fn room(&self, spot: Spot) -> Option<usize> {
        self.room_at(spot.cell().tile())
    }

    /// Whether one is within walls there.
    #[must_use]
    pub fn is_indoors(&self, tile: Tile) -> bool {
        self.room_at(tile)
            .is_some_and(|room| !self.rooms[room].outdoors)
    }

    /// Whether one can stand on a cell.
    #[must_use]
    pub fn is_free(&self, cell: Cell) -> bool {
        self.index(cell).is_some_and(|i| !self.taken[i])
    }

    /// The next cell on a side and what is before it, if one can stand there.
    fn beyond(&self, cell: Cell, side: Turn) -> Option<(Cell, Between)> {
        let (x, y) = side.ahead();
        let there = cell.offset(x as i16, y as i16);
        let between = self.open[self.index(cell)?][usize::from(side.quarters())];
        (between != Between::Wall && self.is_free(there)).then_some((there, between))
    }

    /// The next cell on a side with nothing before it.
    fn onto(&self, cell: Cell, side: Turn) -> Option<Cell> {
        let (there, between) = self.beyond(cell, side)?;
        (between == Between::Nothing).then_some(there)
    }

    /// The cells one can go to from a cell, and what a step there costs. Across a corner only
    /// where nothing is in the way of either way round it.
    fn steps(&self, cell: Cell) -> impl Iterator<Item = (Cell, u32)> + '_ {
        let straight = Turn::ALL
            .into_iter()
            .filter_map(move |side| Some((self.beyond(cell, side)?.0, STRAIGHT)));
        let across = Turn::ALL.into_iter().filter_map(move |side| {
            let other = side.next();
            self.onto(self.onto(cell, other)?, side)?;
            Some((self.onto(self.onto(cell, side)?, other)?, ACROSS))
        });
        straight.chain(across)
    }

    /// How far every cell is from one.
    #[must_use]
    pub fn reach(&self, from: Cell) -> Reach {
        let mut far = vec![u32::MAX; self.taken.len()];
        let mut next = BinaryHeap::new();
        if let Some(i) = self.index(from) {
            far[i] = 0;
            next.push(Reverse((0, i)));
        }
        while let Some(Reverse((cost, i))) = next.pop() {
            if far[i] < cost {
                continue;
            }
            for (there, step) in self.steps(self.cell(i)) {
                if let Some(j) = self.index(there)
                    && cost + step < far[j]
                {
                    far[j] = cost + step;
                    next.push(Reverse((cost + step, j)));
                }
            }
        }
        Reach {
            size: self.size,
            far,
        }
    }

    /// The way on foot, as points to walk to one after the other. `more` is what a cell costs
    /// beyond its length: where others stand, or sleep.
    #[must_use]
    pub fn way(&self, from: Spot, to: Cell, more: impl Fn(Cell) -> u32) -> Option<Vec<Spot>> {
        let start = from.cell();
        if !self.is_free(to) {
            return None;
        }
        let guess = |cell: &Cell| {
            let (x, y) = (
                i64::from((to.x - cell.x).abs()),
                i64::from((to.y - cell.y).abs()),
            );
            let (long, short) = (x.max(y) as u64, x.min(y) as u64);
            short * u64::from(ACROSS) + (long - short) * u64::from(STRAIGHT)
        };
        let path = graph_kernels::astar(
            start,
            |cell| *cell == to,
            |&cell| {
                let steps = self.steps(cell);
                steps
                    .map(|(there, cost)| (there, u64::from(cost + more(there))))
                    .collect::<Vec<_>>()
            },
            guess,
        )?;
        Some(self.straighten(from, &path.nodes))
    }

    /// Cuts the corners off a way where the floor is free, and leads it through the middle of
    /// doors.
    fn straighten(&self, from: Spot, cells: &[Cell]) -> Vec<Spot> {
        // The stretches within rooms, and the doors between them.
        let mut points: Vec<(Spot, bool)> = vec![(from, true)];
        for pair in cells.windows(2) {
            let side = Turn::ALL.into_iter().find(|side| {
                let (x, y) = side.ahead();
                pair[0].offset(x as i16, y as i16) == pair[1]
            });
            let door = side.and_then(|side| {
                let (_, between) = self.beyond(pair[0], side)?;
                let edge = pair[0].crossing(side)?;
                (between == Between::Door).then_some((side, edge))
            });
            if let Some((side, edge)) = door {
                let (x, y) = side.ahead();
                let middle = edge.middle();
                points.push((middle.plus((-x * 300, -y * 300)), true));
                points.push((middle.plus((x * 300, y * 300)), true));
            } else {
                points.push((pair[1].middle(), false));
            }
        }
        let mut way = Vec::new();
        let mut at = 0;
        while at + 1 < points.len() {
            let mut next = at + 1;
            for far in at + 1..points.len() {
                if self.is_clear(points[at].0, points[far].0) {
                    next = far;
                }
                if points[far].1 {
                    break;
                }
            }
            way.push(points[next].0);
            at = next;
        }
        way
    }

    /// Whether a body gets from one spot to another in a straight line without a door.
    fn is_clear(&self, from: Spot, to: Spot) -> bool {
        let (x, y) = from.to(to);
        let long = length((x, y));
        if long == 0 {
            return true;
        }
        let steps = long / 100 + 1;
        for side in [-190, 0, 190] {
            let aside = (-y * side / long, x * side / long);
            let mut last: Option<Cell> = None;
            for i in 0..=steps {
                let along = (x * i / steps, y * i / steps);
                // The shoulders only have to be clear once one is off.
                if side != 0 && (length(along) < 200 || long - length(along) < 200) {
                    continue;
                }
                let cell = from.plus(along).plus(aside).cell();
                if !self.is_free(cell) && !(side == 0 && i == 0) {
                    return false;
                }
                if last.is_some_and(|last| !self.is_beside(last, cell)) {
                    return false;
                }
                last = Some(cell);
            }
        }
        true
    }

    /// Whether one gets from a cell to its neighbour without passing anything.
    fn is_beside(&self, one: Cell, other: Cell) -> bool {
        one == other
            || self.steps(one).any(|(there, _)| there == other)
                && Turn::ALL.into_iter().all(|side| {
                    self.beyond(one, side).is_none_or(|(there, between)| {
                        there != other || between == Between::Nothing
                    })
                })
    }

    /// The free cell nearest to a spot, as the crow flies.
    #[must_use]
    pub fn nearest_free(&self, spot: Spot) -> Option<Cell> {
        let free = (0..self.taken.len()).filter(|&i| !self.taken[i]);
        free.map(|i| self.cell(i))
            .min_by_key(|cell| (cell.middle().distance(spot), *cell))
    }

    /// Whether a wall separates two rooms, or a room from the outside.
    #[must_use]
    pub fn sides(&self, edge: Edge) -> [Option<usize>; 2] {
        edge.tiles().map(|tile| self.room_at(tile))
    }
}

/// How far it is from one cell to every other.
#[derive(Clone, Debug)]
pub struct Reach {
    size: (i16, i16),
    far: Vec<u32>,
}

impl Reach {
    /// Millimetres on foot, if one can get there.
    #[must_use]
    pub fn to(&self, cell: Cell) -> Option<i32> {
        let inside = cell.level == 0
            && (0..self.size.0).contains(&cell.x)
            && (0..self.size.1).contains(&cell.y);
        let i = inside.then(|| cell.y as usize * self.size.0 as usize + cell.x as usize)?;
        let far = *self.far.get(i)?;
        (far < u32::MAX).then_some(far as i32 * 50)
    }
}
