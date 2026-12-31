//! Building and furnishing. A change is worked out on a copy of the lot, with its price, before
//! anything is changed: what a player is shown beforehand and what happens then are the same.

use crate::catalogue::{Catalogue, Key, Kind, Stands};
use crate::grid::{Cell, Edge, Tile, Turn};
use crate::home::{HouseholdId, Lot, LotId, Object, ObjectId, Switch, Wall};
use crate::picture::PictureId;
use crate::plan::Plan;
use crate::survey::{Trouble, troubles};
use crate::world::{Refusal, World};
use serde::{Deserialize, Serialize};

/// One change to a home.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Build {
    /// Draws a wall between two corners of the grid, along what is there already.
    Walls {
        level: i8,
        from: (i16, i16),
        to: (i16, i16),
    },
    /// Takes the walls between two corners away.
    Clear {
        level: i8,
        from: (i16, i16),
        to: (i16, i16),
    },
    /// Sets a door or window in a wall, or closes it again.
    Opening {
        edge: Edge,
        kind: Option<Key>,
    },
    /// Paints one side of a wall.
    Paint {
        edge: Edge,
        side: u8,
        paint: Option<Key>,
    },
    /// Paints every wall around a room.
    PaintRoom {
        tile: Tile,
        paint: Option<Key>,
    },
    /// Lays a floor in a rectangle of tiles, or takes it up.
    Floor {
        from: Tile,
        to: Tile,
        floor: Option<Key>,
    },
    Buy {
        kind: Key,
        cell: Cell,
        turn: Turn,
        picture: Option<PictureId>,
    },
    Move {
        object: ObjectId,
        cell: Cell,
        turn: Turn,
    },
    Sell {
        object: ObjectId,
    },
}

/// What is paid back of a price.
const fn back(paid: i32) -> i32 {
    paid * 8 / 10
}

/// Walls or floor tiles that can be changed at once.
const MOST: usize = 256;

impl World {
    /// Carries a change out and takes its price.
    pub(crate) fn build(
        &mut self,
        household: HouseholdId,
        id: LotId,
        what: &Build,
    ) -> Result<(), Refusal> {
        let (lot, price) = self.changed(household, id, what)?;
        let made = match what {
            Build::Sell { object } => self
                .lot(id)
                .and_then(|lot| lot.objects.get(object))
                .is_some_and(|object| object.made.is_some()),
            _ => false,
        };
        let purse = self.state.households.get(&household);
        if price > 0 && price > purse.ok_or(Refusal::Unknown)?.money {
            return Err(Refusal::TooDear);
        }
        // Whom it does good shows in the home as it was without it.
        let bought = match what {
            Build::Buy { kind, cell, .. } => self.catalogue().kind_of(kind).map(|it| {
                let good = self.good_for(household, it, Some(cell.tile()));
                (kind.clone(), good)
            }),
            _ => None,
        };
        let rooms = self.rooms_of(household, id);
        let parts = self.spend(household, price);
        self.state.lots.insert(id, lot);
        self.survey_again(id);
        match (what, bought) {
            (_, Some((kind, good))) => self.provided(&parts, &good, &kind),
            (Build::Buy { .. } | Build::Sell { .. }, None) => {}
            _ => {
                self.built(household, &parts, price);
                if price >= 0 {
                    self.housed(household, id, &rooms);
                }
            }
        }
        self.forget_pictures(id);
        let about = match what {
            Build::Move { object, .. } | Build::Sell { object } => Some(*object),
            _ => None,
        };
        if made {
            self.sell_made(household);
        }
        if matches!(what, Build::Buy { .. }) {
            self.number();
        }
        self.disturb(id, about);
        Ok(())
    }

    /// What a change would cost and which new troubles it would bring, without making it.
    ///
    /// # Errors
    ///
    /// Why it cannot be made.
    pub fn preview(
        &self,
        household: HouseholdId,
        id: LotId,
        what: &Build,
    ) -> Result<(i32, Vec<Trouble>), Refusal> {
        let (lot, price) = self.changed(household, id, what)?;
        let purse = self
            .state
            .households
            .get(&household)
            .ok_or(Refusal::Unknown)?;
        if price > purse.money.max(0) {
            return Err(Refusal::TooDear);
        }
        let plan = Plan::new(&lot, self.catalogue());
        let before = self.troubles(id);
        let mut after = troubles(self, id, &lot, &plan);
        after.retain(|trouble| !before.contains(trouble));
        Ok((price, after))
    }

    /// The lot after a change, and its price: less than nothing when money comes back.
    pub(crate) fn changed(
        &self,
        household: HouseholdId,
        id: LotId,
        what: &Build,
    ) -> Result<(Lot, i32), Refusal> {
        let mut lot = self.lot(id).ok_or(Refusal::Unknown)?.clone();
        let catalogue = self.catalogue();
        let price_of = |key: &Key| catalogue.kind_of(key).map_or(0, |kind| kind.price);
        let mut price = 0;
        match what {
            Build::Walls { level, from, to } => {
                let edges = Edge::run(*level, *from, *to);
                if edges.is_empty() {
                    return Err(Refusal::NotPossible);
                }
                if edges.len() > MOST {
                    return Err(Refusal::TooMuch);
                }
                for edge in edges {
                    if !lot.has_edge(edge) {
                        return Err(Refusal::OffTheLot);
                    }
                    if lot.walls.contains_key(&edge) {
                        continue;
                    }
                    if self.stands_across(&lot, edge) {
                        return Err(Refusal::InTheWay);
                    }
                    let wall = Wall {
                        paint: [None, None],
                        opening: None,
                    };
                    lot.walls.insert(edge, wall);
                    price += catalogue.wall_price;
                }
            }
            Build::Clear { level, from, to } => {
                let edges = Edge::run(*level, *from, *to);
                let there: Vec<Edge> = edges
                    .into_iter()
                    .filter(|e| lot.walls.contains_key(e))
                    .collect();
                if there.is_empty() {
                    return Err(Refusal::NoWall);
                }
                for edge in there {
                    if self.hangs_on(&lot, edge) {
                        return Err(Refusal::WallInUse);
                    }
                    if let Some(wall) = lot.walls.remove(&edge) {
                        price -= back(catalogue.wall_price);
                        price -= wall.opening.as_ref().map_or(0, |key| back(price_of(key)));
                    }
                }
            }
            Build::Opening { edge, kind } => {
                if self.hangs_on(&lot, *edge) {
                    return Err(Refusal::WallInUse);
                }
                if let Some(key) = kind {
                    let kind = catalogue.kind_of(key).ok_or(Refusal::Unknown)?;
                    if !kind.is_opening() {
                        return Err(Refusal::NotPossible);
                    }
                    price += kind.price;
                }
                let wall = lot.walls.get_mut(edge).ok_or(Refusal::NoWall)?;
                if wall.opening == *kind {
                    return Err(Refusal::NotPossible);
                }
                price -= wall.opening.as_ref().map_or(0, |key| back(price_of(key)));
                wall.opening.clone_from(kind);
            }
            Build::Paint { edge, side, paint } => {
                price += self.paint(&mut lot, *edge, usize::from(*side), paint.as_ref())?;
            }
            Build::PaintRoom { tile, paint } => {
                let plan = self.plan(id);
                let room = plan.room_at(*tile).ok_or(Refusal::OffTheLot)?;
                if plan.rooms[room].outdoors {
                    return Err(Refusal::NotPossible);
                }
                for &tile in &plan.rooms[room].tiles {
                    for turn in Turn::ALL {
                        let edge = tile.side(turn);
                        if lot.walls.contains_key(&edge) {
                            let side = usize::from(edge.tiles()[1] == tile);
                            price += self.paint(&mut lot, edge, side, paint.as_ref())?;
                        }
                    }
                }
            }
            Build::Floor { from, to, floor } => {
                let laid = floor
                    .as_ref()
                    .map(|key| catalogue.floor(key).ok_or(Refusal::Unknown));
                let laid = laid.transpose()?;
                let (x, y) = (
                    (from.x.min(to.x), from.x.max(to.x)),
                    (from.y.min(to.y), from.y.max(to.y)),
                );
                if (i32::from(x.1 - x.0) + 1) * (i32::from(y.1 - y.0) + 1) > MOST as i32 {
                    return Err(Refusal::TooMuch);
                }
                for tile in
                    (y.0..=y.1).flat_map(|y| (x.0..=x.1).map(move |x| Tile { x, y, ..*from }))
                {
                    if !lot.has_tile(tile) {
                        return Err(Refusal::OffTheLot);
                    }
                    if lot.floors.get(&tile) == floor.as_ref() {
                        continue;
                    }
                    match laid {
                        Some(finish) => {
                            price += finish.price;
                            lot.floors.insert(tile, finish.key.clone());
                        }
                        None => {
                            lot.floors.remove(&tile);
                        }
                    }
                }
            }
            Build::Buy {
                kind: key,
                cell,
                turn,
                picture,
            } => {
                let kind = catalogue.kind_of(key).ok_or(Refusal::Unknown)?;
                if kind.is_opening() || kind.made {
                    return Err(Refusal::NotPossible);
                }
                if kind.picture {
                    let picture = picture.ok_or(Refusal::NeedsPicture)?;
                    let theirs = self.state.households.get(&household);
                    if !theirs.is_some_and(|h| h.pictures.contains_key(&picture)) {
                        return Err(Refusal::NeedsPicture);
                    }
                }
                let object = Object {
                    kind: key.clone(),
                    cell: *cell,
                    turn: *turn,
                    paid: kind.price,
                    switch: Switch::default(),
                    picture: picture.filter(|_| kind.picture),
                    made: None,
                    loan: None,
                    crop: None,
                };
                fits(&lot, catalogue, &object, kind)?;
                lot.objects.insert(ObjectId(self.state.next), object);
                price += kind.price;
            }
            Build::Move {
                object: id,
                cell,
                turn,
            } => {
                let mut object = lot.objects.remove(id).ok_or(Refusal::Unknown)?;
                let kind = catalogue.kind_of(&object.kind).ok_or(Refusal::Unknown)?;
                (object.cell, object.turn) = (*cell, *turn);
                fits(&lot, catalogue, &object, kind)?;
                lot.objects.insert(*id, object);
            }
            Build::Sell { object: id } => {
                lot.drop_onto_floor(*id, catalogue);
                let object = lot.objects.remove(id).ok_or(Refusal::Unknown)?;
                if object.loan.is_some() {
                    return Err(Refusal::NotYours);
                }
                price -= if object.made.is_some() {
                    self.fetches(household, object.paid)
                } else {
                    back(object.paid)
                };
            }
        }
        Ok((lot, price))
    }

    fn paint(
        &self,
        lot: &mut Lot,
        edge: Edge,
        side: usize,
        paint: Option<&Key>,
    ) -> Result<i32, Refusal> {
        let finish = paint.map(|key| self.catalogue().paint(key).ok_or(Refusal::Unknown));
        let finish = finish.transpose()?;
        let wall = lot.walls.get_mut(&edge).ok_or(Refusal::NoWall)?;
        let side = wall.paint.get_mut(side).ok_or(Refusal::NotPossible)?;
        if side.as_ref() == paint {
            return Ok(0);
        }
        *side = paint.cloned();
        Ok(finish.map_or(0, |finish| finish.price))
    }

    /// Whether furniture stands on both sides of a line.
    fn stands_across(&self, lot: &Lot, edge: Edge) -> bool {
        lot.furniture(self.catalogue()).any(|(_, object, kind)| {
            kind.shape.stands == Stands::Floor && crosses(object, kind, edge)
        })
    }

    /// Whether something hangs on a wall.
    fn hangs_on(&self, lot: &Lot, edge: Edge) -> bool {
        lot.furniture(self.catalogue()).any(|(_, object, kind)| {
            kind.shape.stands == Stands::Wall && behind(object, kind).any(|e| e == Some(edge))
        })
    }
}

/// Whether an object can be where it says.
pub(crate) fn fits(
    lot: &Lot,
    catalogue: &Catalogue,
    object: &Object,
    kind: &Kind,
) -> Result<(), Refusal> {
    let cells: Vec<Cell> = object.cells(kind).collect();
    if !cells.iter().all(|&cell| lot.has_cell(cell)) {
        return Err(Refusal::OffTheLot);
    }
    let stands = kind.shape.stands;
    if stands == Stands::Floor && cells.contains(&lot.gate) {
        return Err(Refusal::InTheWay);
    }
    if lot.walls.keys().any(|&edge| crosses(object, kind, edge)) {
        return Err(Refusal::InTheWay);
    }
    if stands == Stands::Wall {
        let solid = |edge: Option<Edge>| {
            let wall = edge.and_then(|edge| lot.walls.get(&edge));
            wall.is_some_and(|wall| wall.opening.is_none())
        };
        if !behind(object, kind).all(solid) {
            return Err(Refusal::NeedsWall);
        }
    }
    let clash = lot.furniture(catalogue).any(|(_, other, its)| {
        let both = (stands, its.shape.stands);
        let meet = match both {
            (a, b) if a == b => a != Stands::Wall || other.turn == object.turn,
            // A picture hangs over a table but not behind a wardrobe.
            (Stands::Wall, Stands::Floor) => its.shape.height > 1250,
            (Stands::Floor, Stands::Wall) => kind.shape.height > 1250,
            _ => false,
        };
        meet && other.cells(its).any(|cell| cells.contains(&cell))
    });
    if clash {
        Err(Refusal::InTheWay)
    } else {
        Ok(())
    }
}

/// Whether a wall there would go through an object.
fn crosses(object: &Object, kind: &Kind, edge: Edge) -> bool {
    let cells: Vec<Cell> = object.cells(kind).collect();
    cells.iter().any(|&cell| {
        Turn::ALL.into_iter().any(|side| {
            let (x, y) = side.ahead();
            cell.crossing(side) == Some(edge) && cells.contains(&cell.offset(x as i16, y as i16))
        })
    })
}

/// The walls behind an object's cells.
fn behind(object: &Object, kind: &Kind) -> impl Iterator<Item = Option<Edge>> {
    let back = object.turn.next().next();
    object.cells(kind).map(move |cell| cell.crossing(back))
}
