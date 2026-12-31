//! A lot and the home on it: walls with doors and windows, floors, furniture and the small things
//! people leave about. It is only data; [`crate::plan`] works out rooms and ways from it.

use crate::catalogue::{Catalogue, Key, Kind, Place, Posture};
use crate::grid::{Cell, Edge, Spot, TILE, Tile, Turn};
use crate::grow::Crop;
use crate::pass::Loan;
use crate::person::PersonId;
use crate::picture::PictureId;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;

macro_rules! ids {
    ($($(#[$doc:meta])* $name:ident),+ $(,)?) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub u32);
    )+};
}
pub(crate) use ids;

ids!(LotId, HouseholdId, ObjectId, ThingId);

/// Maps whose keys are not text, as lists of pairs.
pub mod pairs {
    use super::*;

    /// # Errors
    ///
    /// The serializer's.
    pub fn serialize<S: Serializer, K: Serialize, V: Serialize>(
        map: &BTreeMap<K, V>,
        to: S,
    ) -> Result<S::Ok, S::Error> {
        to.collect_seq(map)
    }

    /// # Errors
    ///
    /// The deserializer's.
    pub fn deserialize<
        'de,
        D: Deserializer<'de>,
        K: Deserialize<'de> + Ord,
        V: Deserialize<'de>,
    >(
        from: D,
    ) -> Result<BTreeMap<K, V>, D::Error> {
        Ok(Vec::<(K, V)>::deserialize(from)?.into_iter().collect())
    }
}

/// A metre of wall. Its two sides are painted apart, see [`Edge`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wall {
    /// Without paint a side is limewashed indoors and rendered outside.
    pub paint: [Option<Key>; 2],
    /// The door or window in it.
    pub opening: Option<Key>,
}

/// Whether a lamp follows the evening or the player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Switch {
    /// On when it is dark and somebody in the room is up.
    #[default]
    ByItself,
    On,
    Off,
}

/// A piece of furniture in a home.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Object {
    pub kind: Key,
    /// The north-western cell of what it covers.
    pub cell: Cell,
    pub turn: Turn,
    /// What was paid for it.
    pub paid: i32,
    pub switch: Switch,
    pub picture: Option<PictureId>,
    /// Who made it, if it was not bought.
    pub made: Option<Made>,
    /// Whose it is, if it is only lent.
    pub loan: Option<Loan>,
    /// What grows on it.
    pub crop: Option<Crop>,
}

/// Something people made themselves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Made {
    pub by: PersonId,
    /// Their name, for when they are no longer here.
    pub name: String,
    /// From 0 to 100.
    pub quality: i16,
}

impl Object {
    /// What it adds to a room: something made well much, something made badly nothing.
    #[must_use]
    pub fn charm(&self, kind: &Kind) -> i32 {
        let made = self
            .made
            .as_ref()
            .map_or(0, |made| i32::from(made.quality) / 16);
        kind.charm + made
    }

    /// The cells it covers.
    pub fn cells(&self, kind: &Kind) -> impl Iterator<Item = Cell> + use<> {
        let (w, d) = kind.covers(self.turn);
        let cell = self.cell;
        (0..d).flat_map(move |y| (0..w).map(move |x| cell.offset(x, y)))
    }

    #[must_use]
    pub fn middle(&self, kind: &Kind) -> Spot {
        let (w, d) = kind.covers(self.turn);
        let corner = self.cell;
        Spot {
            level: corner.level,
            x: (2 * i32::from(corner.x) + i32::from(w)) * 250,
            y: (2 * i32::from(corner.y) + i32::from(d)) * 250,
        }
    }

    /// A point of the kind's own frame on the lot.
    #[must_use]
    pub fn point(&self, kind: &Kind, at: (i32, i32)) -> Spot {
        self.middle(kind).plus(self.turn.apply(at))
    }

    #[must_use]
    pub fn looks(&self, place: &Place) -> Turn {
        self.turn.plus(place.looks)
    }

    /// Where one can stand to get to a place.
    pub fn from<'a>(&'a self, kind: &'a Kind, place: &'a Place) -> impl Iterator<Item = Cell> + 'a {
        place.from.iter().map(|&at| self.point(kind, at).cell())
    }
}

/// Small things that come and go.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThingKind {
    /// A cooked meal in its pot.
    Meal {
        portions: u8,
        quality: i16,
        /// The step it was ready.
        since: u64,
        /// Whose cooking it is.
        by: Option<PersonId>,
        /// Whether it is somebody's day, and there is a cake.
        cake: bool,
    },
    /// Somebody's helping, on a plate.
    Helping { quality: i16, by: Option<PersonId> },
    /// Used plates, or a pot nobody should eat from any more.
    Dirty {
        pieces: u8,
        /// Who left it.
        by: Option<PersonId>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum At {
    Slot { object: ObjectId, slot: u8 },
    Floor(Spot),
    Hands(PersonId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Thing {
    pub kind: ThingKind,
    pub at: At,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lot {
    pub name: String,
    /// Where its north-western corner lies in the neighbourhood, in millimetres.
    pub at: (i32, i32),
    /// Tiles to the east and to the south.
    pub size: (i16, i16),
    /// Where one comes in from the street.
    pub gate: Cell,
    /// Whose home it is.
    pub owner: Option<HouseholdId>,
    #[serde(with = "pairs")]
    pub walls: BTreeMap<Edge, Wall>,
    #[serde(with = "pairs")]
    pub floors: BTreeMap<Tile, Key>,
    #[serde(with = "pairs")]
    pub objects: BTreeMap<ObjectId, Object>,
    #[serde(with = "pairs")]
    pub things: BTreeMap<ThingId, Thing>,
}

impl Lot {
    #[must_use]
    pub fn empty(name: &str, size: (i16, i16)) -> Self {
        Self {
            name: name.to_owned(),
            at: (0, 0),
            size,
            gate: Cell::new(size.0, size.1 * 2 - 1),
            owner: None,
            walls: BTreeMap::new(),
            floors: BTreeMap::new(),
            objects: BTreeMap::new(),
            things: BTreeMap::new(),
        }
    }

    #[must_use]
    pub fn has_tile(&self, tile: Tile) -> bool {
        tile.level == 0 && (0..self.size.0).contains(&tile.x) && (0..self.size.1).contains(&tile.y)
    }

    #[must_use]
    pub fn has_cell(&self, cell: Cell) -> bool {
        self.has_tile(cell.tile())
    }

    /// Whether a wall may stand there: on the lot's lines but not on its border.
    #[must_use]
    pub fn has_edge(&self, edge: Edge) -> bool {
        edge.tiles().into_iter().all(|tile| self.has_tile(tile))
    }

    pub fn tiles(&self) -> impl Iterator<Item = Tile> + use<> {
        let (w, d) = self.size;
        (0..d).flat_map(move |y| (0..w).map(move |x| Tile::new(x, y)))
    }

    /// An object with its kind.
    #[must_use]
    pub fn object<'a>(
        &'a self,
        catalogue: &'a Catalogue,
        id: ObjectId,
    ) -> Option<(&'a Object, &'a Kind)> {
        let object = self.objects.get(&id)?;
        Some((object, catalogue.kind_of(&object.kind)?))
    }

    /// Every object with its kind.
    pub fn furniture<'a>(
        &'a self,
        catalogue: &'a Catalogue,
    ) -> impl Iterator<Item = (ObjectId, &'a Object, &'a Kind)> {
        self.objects
            .iter()
            .filter_map(move |(&id, object)| Some((id, object, catalogue.kind_of(&object.kind)?)))
    }

    /// The lamp-lit or sat-on point of a place on the lot.
    #[must_use]
    pub fn place(
        &self,
        catalogue: &Catalogue,
        object: ObjectId,
        place: u8,
    ) -> Option<(Spot, Turn, Posture, i32)> {
        let (object, kind) = self.object(catalogue, object)?;
        let place = kind.shape.places.get(usize::from(place))?;
        Some((
            object.point(kind, place.at),
            object.looks(place),
            place.posture,
            place.height,
        ))
    }

    /// The thing in a slot.
    #[must_use]
    pub fn in_slot(&self, object: ObjectId, slot: u8) -> Option<ThingId> {
        let here = At::Slot { object, slot };
        let mut things = self.things.iter();
        things
            .find(|(_, thing)| thing.at == here)
            .map(|(&id, _)| id)
    }

    /// Where a thing is on the lot; nowhere while it is carried.
    #[must_use]
    pub fn thing_spot(&self, catalogue: &Catalogue, thing: &Thing) -> Option<Spot> {
        match thing.at {
            At::Floor(spot) => Some(spot),
            At::Hands(_) => None,
            At::Slot { object, slot } => {
                let (object, kind) = self.object(catalogue, object)?;
                let &(x, _, y) = kind.shape.slots.get(usize::from(slot))?;
                Some(object.point(kind, (x, y)))
            }
        }
    }

    /// What stands on an object goes onto the floor, before it is taken away.
    pub(crate) fn drop_onto_floor(&mut self, object: ObjectId, catalogue: &Catalogue) {
        let falls: Vec<(ThingId, Spot)> = (self.things.iter())
            .filter(|(_, t)| matches!(t.at, At::Slot { object: on, .. } if on == object))
            .filter_map(|(&thing, t)| Some((thing, self.thing_spot(catalogue, t)?)))
            .collect();
        for (thing, spot) in falls {
            if let Some(thing) = self.things.get_mut(&thing) {
                thing.at = At::Floor(spot);
            }
        }
    }

    /// The hour's worth of what stands here, for the bills and for whoever sells it all.
    #[must_use]
    pub fn worth(&self) -> i32 {
        self.objects.values().map(|object| object.paid).sum()
    }

    /// The outline of the house in millimetres, if it has walls.
    #[must_use]
    pub fn house(&self) -> Option<(Spot, Spot)> {
        let mut middles = self.walls.keys().map(|edge| edge.middle());
        let first = middles.next()?;
        Some(middles.fold((first, first), |(low, high), at| {
            (
                Spot::new(low.x.min(at.x), low.y.min(at.y)),
                Spot::new(high.x.max(at.x), high.y.max(at.y)),
            )
        }))
    }

    /// The street's side of the gate, where one is out of sight.
    #[must_use]
    pub fn street(&self) -> Spot {
        self.gate.middle().plus((0, TILE))
    }
}
