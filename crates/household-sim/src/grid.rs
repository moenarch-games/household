//! Where things are on a lot. Lengths are whole millimetres, so that every machine computes the
//! same: x to the east, y to the south. A *tile* is a square metre with walls along its sides, a
//! *cell* the quarter of one that furniture and people stand on. Every place names its level
//! (storey); only level 0 can be built on so far.

use serde::{Deserialize, Serialize};

/// A cell's side in millimetres.
pub const CELL: i32 = 500;
/// A tile's side in millimetres.
pub const TILE: i32 = 1000;

/// The four quarter turns: a thing's front looks south, east, north or west.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(try_from = "u8", into = "u8")]
pub struct Turn(u8);

impl TryFrom<u8> for Turn {
    type Error = String;
    fn try_from(quarters: u8) -> Result<Self, String> {
        (quarters < 4)
            .then_some(Self(quarters))
            .ok_or_else(|| format!("no quarter turn: {quarters}"))
    }
}

impl From<Turn> for u8 {
    fn from(turn: Turn) -> Self {
        turn.0
    }
}

impl Turn {
    pub const SOUTH: Self = Self(0);
    pub const EAST: Self = Self(1);
    pub const NORTH: Self = Self(2);
    pub const WEST: Self = Self(3);
    pub const ALL: [Self; 4] = [Self::SOUTH, Self::EAST, Self::NORTH, Self::WEST];

    #[must_use]
    pub const fn quarters(self) -> u8 {
        self.0
    }

    #[must_use]
    pub const fn next(self) -> Self {
        Self((self.0 + 1) % 4)
    }

    #[must_use]
    pub const fn plus(self, other: Self) -> Self {
        Self((self.0 + other.0) % 4)
    }

    /// `(x, y)` turned about the origin.
    #[must_use]
    pub const fn apply(self, (x, y): (i32, i32)) -> (i32, i32) {
        match self.0 {
            0 => (x, y),
            1 => (y, -x),
            2 => (-x, -y),
            _ => (-y, x),
        }
    }

    /// The way it looks, a step long.
    #[must_use]
    pub const fn ahead(self) -> (i32, i32) {
        self.apply((0, 1))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Tile {
    pub level: i8,
    pub y: i16,
    pub x: i16,
}

impl Tile {
    #[must_use]
    pub const fn new(x: i16, y: i16) -> Self {
        Self { level: 0, y, x }
    }

    /// The wall towards a side.
    #[must_use]
    pub const fn side(self, to: Turn) -> Edge {
        let Self { level, y, x } = self;
        let (x, y, along) = match to.quarters() {
            0 => (x, y + 1, Along::X),
            1 => (x + 1, y, Along::Y),
            2 => (x, y, Along::X),
            _ => (x, y, Along::Y),
        };
        Edge { level, y, x, along }
    }

    /// The next tile on a side.
    #[must_use]
    pub fn beside(self, to: Turn) -> Self {
        let (x, y) = to.ahead();
        Self {
            x: self.x + x as i16,
            y: self.y + y as i16,
            ..self
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Cell {
    pub level: i8,
    pub y: i16,
    pub x: i16,
}

impl Cell {
    #[must_use]
    pub const fn new(x: i16, y: i16) -> Self {
        Self { level: 0, y, x }
    }

    #[must_use]
    pub const fn tile(self) -> Tile {
        Tile {
            level: self.level,
            y: self.y.div_euclid(2),
            x: self.x.div_euclid(2),
        }
    }

    #[must_use]
    pub const fn middle(self) -> Spot {
        Spot {
            level: self.level,
            x: self.x as i32 * CELL + CELL / 2,
            y: self.y as i32 * CELL + CELL / 2,
        }
    }

    #[must_use]
    pub const fn offset(self, x: i16, y: i16) -> Self {
        Self {
            level: self.level,
            y: self.y + y,
            x: self.x + x,
        }
    }

    /// The wall one crosses going to the next cell on a side, if the two are on different tiles.
    #[must_use]
    pub fn crossing(self, to: Turn) -> Option<Edge> {
        let (x, y) = to.ahead();
        let there = self.offset(x as i16, y as i16);
        (there.tile() != self.tile()).then(|| self.tile().side(to))
    }
}

/// Along which axis a wall runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Along {
    X,
    Y,
}

/// A metre of the grid's lines, from the corner `(x, y)` along its axis: where a wall can stand.
/// Its first side looks north (or west), its second south (or east).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Edge {
    pub level: i8,
    pub y: i16,
    pub x: i16,
    pub along: Along,
}

impl Edge {
    #[must_use]
    pub const fn new(x: i16, y: i16, along: Along) -> Self {
        Self {
            level: 0,
            y,
            x,
            along,
        }
    }

    /// The tiles on its two sides.
    #[must_use]
    pub const fn tiles(self) -> [Tile; 2] {
        let Self { level, y, x, along } = self;
        let first = match along {
            Along::X => Tile { level, y: y - 1, x },
            Along::Y => Tile { level, y, x: x - 1 },
        };
        [first, Tile { level, y, x }]
    }

    #[must_use]
    pub const fn middle(self) -> Spot {
        let (x, y) = (self.x as i32 * TILE, self.y as i32 * TILE);
        match self.along {
            Along::X => Spot {
                level: self.level,
                x: x + TILE / 2,
                y,
            },
            Along::Y => Spot {
                level: self.level,
                x,
                y: y + TILE / 2,
            },
        }
    }

    /// Which way each side looks.
    #[must_use]
    pub const fn looks(self) -> [Turn; 2] {
        match self.along {
            Along::X => [Turn::NORTH, Turn::SOUTH],
            Along::Y => [Turn::WEST, Turn::EAST],
        }
    }

    /// The straight run of edges between two corners; none if they are not on one line.
    #[must_use]
    pub fn run(level: i8, from: (i16, i16), to: (i16, i16)) -> Vec<Self> {
        let edge = |x, y, along| Self { level, y, x, along };
        if from.1 == to.1 {
            let (a, b) = (from.0.min(to.0), from.0.max(to.0));
            (a..b).map(|x| edge(x, from.1, Along::X)).collect()
        } else if from.0 == to.0 {
            let (a, b) = (from.1.min(to.1), from.1.max(to.1));
            (a..b).map(|y| edge(from.0, y, Along::Y)).collect()
        } else {
            Vec::new()
        }
    }
}

/// A point on a level in millimetres.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub struct Spot {
    pub level: i8,
    pub x: i32,
    pub y: i32,
}

impl Spot {
    #[must_use]
    pub const fn new(x: i32, y: i32) -> Self {
        Self { level: 0, x, y }
    }

    #[must_use]
    pub const fn cell(self) -> Cell {
        Cell {
            level: self.level,
            y: self.y.div_euclid(CELL) as i16,
            x: self.x.div_euclid(CELL) as i16,
        }
    }

    #[must_use]
    pub const fn plus(self, (x, y): (i32, i32)) -> Self {
        Self {
            level: self.level,
            x: self.x + x,
            y: self.y + y,
        }
    }

    #[must_use]
    pub const fn to(self, other: Self) -> (i32, i32) {
        (other.x - self.x, other.y - self.y)
    }

    /// The distance on the ground; far away on another level.
    #[must_use]
    pub fn distance(self, other: Self) -> i32 {
        if self.level != other.level {
            return i32::MAX / 4;
        }
        length(self.to(other))
    }
}

#[must_use]
pub fn length((x, y): (i32, i32)) -> i32 {
    let square = i64::from(x) * i64::from(x) + i64::from(y) * i64::from(y);
    square.isqrt() as i32
}

/// `(x, y)` at a length of 1000; nothing for the null vector.
#[must_use]
pub fn unit((x, y): (i32, i32)) -> Option<(i32, i32)> {
    let long = length((x, y));
    (long > 0).then(|| (x * 1000 / long, y * 1000 / long))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turning_four_times_comes_back() {
        let mut turn = Turn::SOUTH;
        for _ in 0..4 {
            turn = turn.next();
        }
        assert_eq!(turn, Turn::SOUTH);
        assert_eq!(Turn::EAST.ahead(), (1, 0));
        assert_eq!(Turn::NORTH.ahead(), (0, -1));
        assert_eq!(Turn::WEST.ahead(), (-1, 0));
    }

    #[test]
    fn a_tile_and_its_neighbour_share_a_wall() {
        let tile = Tile::new(3, 4);
        for side in Turn::ALL {
            let edge = tile.side(side);
            let mut both = edge.tiles();
            both.sort();
            let mut expected = [tile, tile.beside(side)];
            expected.sort();
            assert_eq!(both, expected);
        }
    }

    #[test]
    fn cells_cross_walls_only_between_tiles() {
        let cell = Cell::new(0, 0);
        assert_eq!(cell.crossing(Turn::EAST), None);
        assert_eq!(cell.crossing(Turn::WEST), Some(Edge::new(0, 0, Along::Y)));
        assert_eq!(cell.crossing(Turn::NORTH), Some(Edge::new(0, 0, Along::X)));
    }
}
