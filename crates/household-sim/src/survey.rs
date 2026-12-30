//! What is wrong with a home, said before anybody comes to grief over it.

use crate::catalogue::Service;
use crate::grid::Spot;
use crate::home::{Lot, LotId, ObjectId};
use crate::person::{Person, PersonId};
use crate::plan::Plan;
use crate::world::World;
use serde::Serialize;

/// Something that will not work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Trouble {
    /// Somebody cannot get out to the street.
    ShutIn(PersonId),
    /// Nobody can get to a thing from the street.
    NoWayTo(ObjectId),
    /// It is for being alone and has no closed room around it.
    NotPrivate(ObjectId),
    /// It is to grow and stands indoors.
    NoSun(ObjectId),
    /// Nothing in the home does this.
    Missing(Service),
    /// There are fewer beds than people.
    Beds(i32),
}

/// What everybody needs somewhere at home.
pub(crate) const NEEDED: [Service; 7] = [
    Service::Bed,
    Service::Toilet,
    Service::Wash,
    Service::ColdStore,
    Service::Hob,
    Service::WashUp,
    Service::Seat,
];

impl World {
    /// What is wrong with a home now.
    #[must_use]
    pub fn troubles(&self, id: LotId) -> Vec<Trouble> {
        self.lot(id)
            .map_or(Vec::new(), |lot| troubles(self, id, lot, self.plan(id)))
    }
}

pub(crate) fn troubles(world: &World, id: LotId, lot: &Lot, plan: &Plan) -> Vec<Trouble> {
    let mut all = Vec::new();
    let street = plan.reach(lot.gate);
    // Guests need no bed here, and whoever is out for the evening does.
    let lives_here = |p: &Person| lot.owner == Some(p.household);
    for (&person, it) in &world.state.people {
        if it.lot() == Some(id) {
            let stuck = |spot: Spot| {
                let cell = spot.cell();
                let free = if plan.is_free(cell) {
                    Some(cell)
                } else {
                    plan.nearest_free(spot)
                };
                free.is_none_or(|cell| street.to(cell).is_none())
            };
            if stuck(it.spot) {
                all.push(Trouble::ShutIn(person));
            }
        }
    }
    let mut beds = 0;
    let mut serves = Vec::new();
    for (object, it, kind) in lot.furniture(world.catalogue()) {
        let room = plan.room_at(it.cell.tile());
        let places = &kind.shape.places;
        let reached = |place: &crate::catalogue::Place| {
            it.from(kind, place).any(|cell| {
                plan.is_free(cell) && plan.room_at(cell.tile()) == room && street.to(cell).is_some()
            })
        };
        let open = places.iter().filter(|place| reached(place)).count();
        if !places.is_empty() && open == 0 {
            all.push(Trouble::NoWayTo(object));
            continue;
        }
        serves.extend(kind.offers.iter().filter_map(|offer| offer.service));
        if let Some((_, offer)) = kind.offer_of(Service::Bed)
            && offer.quality >= 80
        {
            beds += offer.places.len() as i32;
        }
        let private = kind.offers.iter().any(|offer| offer.private);
        if private && room.is_none_or(|room| plan.rooms[room].outdoors) {
            all.push(Trouble::NotPrivate(object));
        }
        if kind.grows.is_some() && room.is_some_and(|room| !plan.rooms[room].outdoors) {
            all.push(Trouble::NoSun(object));
        }
    }
    let people = world
        .state
        .people
        .values()
        .filter(|p| lives_here(p))
        .count() as i32;
    if people > 0 {
        let missing = NEEDED
            .into_iter()
            .filter(|service| !serves.contains(service));
        all.extend(missing.map(Trouble::Missing));
        if beds > 0 && beds < people {
            all.push(Trouble::Beds(people - beds));
        }
    }
    all.sort();
    all
}
