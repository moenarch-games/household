//! A room built for somebody. What goes into walls, doors, paint and floors does nobody good by
//! itself: the household remembers whose wages it was, and when somebody comes to have a room of
//! their own by it, or a better one, whoever paid for it is glad as of anything else they work for.

use crate::build::Build;
use crate::grid::Turn;
use crate::home::{HouseholdId, Lot, LotId, ObjectId};
use crate::person::{Person, PersonId};
use crate::plan::Plan;
use crate::provide::{FELT, parts_of};
use crate::world::{Event, World};
use std::collections::BTreeMap;

/// Who has a room of their own, and how much of it is done up.
pub(crate) type Rooms = BTreeMap<PersonId, u16>;

/// What in a room is done up: the floor that is laid, the walls that are painted, the windows.
fn done_up(lot: &Lot, plan: &Plan, room: usize) -> u16 {
    let room = &plan.rooms[room];
    let floor = room
        .tiles
        .iter()
        .filter(|tile| lot.floors.contains_key(tile));
    let sides = room
        .tiles
        .iter()
        .flat_map(|&tile| Turn::ALL.map(|turn| (tile, turn)));
    let painted = sides.filter(|&(tile, turn)| {
        let edge = tile.side(turn);
        let side = usize::from(edge.tiles()[1] == tile);
        let wall = lot.walls.get(&edge);
        wall.is_some_and(|wall| wall.paint[side].is_some())
    });
    (floor.count() + painted.count()) as u16 + room.windows
}

impl World {
    /// Who of a household sleeps in a closed room with a door that nobody else sleeps in but
    /// whom they are together with.
    fn rooms_in(
        &self,
        household: HouseholdId,
        lot: &Lot,
        plan: &Plan,
        bed_of: impl Fn(PersonId, &Person) -> Option<ObjectId>,
    ) -> Rooms {
        let rooms = self.members(household).filter_map(|(id, person)| {
            let bed = lot.objects.get(&bed_of(id, person)?)?;
            let room = plan.room_at(bed.cell.tile())?;
            let closed = !plan.rooms[room].outdoors && plan.rooms[room].doors > 0;
            closed.then_some((id, person, room))
        });
        let rooms: Vec<(PersonId, &Person, usize)> = rooms.collect();
        let own = rooms.iter().filter(|(id, person, room)| {
            let with = person.partner().map(|(with, _)| with);
            let mut others = rooms.iter().filter(|(other, ..)| other != id);
            others.all(|(other, _, theirs)| theirs != room || Some(*other) == with)
        });
        own.map(|&(id, _, room)| (id, done_up(lot, plan, room)))
            .collect()
    }

    pub(crate) fn rooms_of(&self, household: HouseholdId, id: LotId) -> Rooms {
        let lot = self.lot(id);
        lot.map_or(Rooms::new(), |lot| {
            self.rooms_in(household, lot, self.plan(id), |_, person| person.bed)
        })
    }

    /// Who has a room of their own now that had none, or a better one than before and than any
    /// they were given already: what is torn down and built up again is no news.
    fn better_off(&self, before: &Rooms, after: &Rooms) -> Vec<PersonId> {
        let better = after.iter().filter(|(id, now)| {
            let given = self.person(**id).and_then(|person| person.given);
            before.get(id).copied().max(given) < Some(**now)
        });
        better.map(|(&id, _)| id).collect()
    }

    /// Whom of those with wages in some building work it would gladden, and for whom.
    fn glad_of_rooms(
        &self,
        built: &BTreeMap<PersonId, i32>,
        good: &[PersonId],
    ) -> Vec<(PersonId, PersonId)> {
        let enough = built.iter().filter(|(_, part)| **part >= FELT);
        enough
            .filter_map(|(&by, _)| Some((by, self.dearest(by, good)?)))
            .collect()
    }

    /// Who would be glad to have earned a change to their home, and for whom, if it were made now.
    #[must_use]
    pub fn would_be_glad(
        &self,
        household: HouseholdId,
        id: LotId,
        what: &Build,
    ) -> Vec<(PersonId, PersonId)> {
        if let Build::Buy { kind, cell, .. } = what {
            let kind = self.catalogue().kind_of(kind);
            return kind.map_or(Vec::new(), |kind| {
                self.would_gladden(household, kind, Some(cell.tile()))
            });
        }
        let home = self.state.households.get(&household);
        let (Some(home), Ok((lot, price))) = (home, self.changed(household, id, what)) else {
            return Vec::new();
        };
        if price < 0 {
            return Vec::new();
        }
        let mut built = home.built.clone();
        for (by, part) in self.parts(household, price) {
            *built.entry(by).or_default() += part;
        }
        if built.values().all(|&part| part < FELT) {
            return Vec::new();
        }
        let plan = Plan::new(&lot, self.catalogue());
        let after = self.rooms_in(household, &lot, &plan, |_, person| person.bed);
        let good = self.better_off(&self.rooms_of(household, id), &after);
        self.glad_of_rooms(&built, &good)
    }

    /// Wages have gone into building, or come back out of it.
    pub(crate) fn built(&mut self, household: HouseholdId, parts: &[(PersonId, i32)], price: i32) {
        let Some(home) = self.state.households.get_mut(&household) else {
            return;
        };
        for &(by, part) in parts {
            *home.built.entry(by).or_default() += part;
        }
        for (by, part) in parts_of(&home.built, -price) {
            home.built.entry(by).and_modify(|left| *left -= part);
        }
        home.built.retain(|_, left| *left > 0);
    }

    /// Somebody may have come to have a room of their own, or a better one: whoever built it is
    /// glad now, and once.
    pub(crate) fn housed(&mut self, household: HouseholdId, id: LotId, before: &Rooms) {
        let after = self.rooms_of(household, id);
        let good = self.better_off(before, &after);
        let Some(home) = self.state.households.get(&household) else {
            return;
        };
        for (by, whom) in self.glad_of_rooms(&home.built, &good) {
            let home = self.state.households.get_mut(&household);
            let part = home.and_then(|home| home.built.remove(&by));
            self.gladden(by, whom, part.unwrap_or(0));
            if let Some(person) = self.state.people.get_mut(&whom) {
                person.given = after.get(&whom).copied();
            }
            self.tell(Event::Housed { by, whom });
        }
    }

    /// Somebody has slept in another bed than before, and it is theirs from now on.
    pub(crate) fn changed_beds(&mut self, id: PersonId, was: Option<ObjectId>) {
        let household = self.person(id).map(|person| person.household);
        let Some((household, home)) = household.and_then(|it| Some((it, self.home_of(it)?))) else {
            return;
        };
        let Some(lot) = self.lot(home) else { return };
        let before = self.rooms_in(household, lot, self.plan(home), |other, person| {
            if other == id { was } else { person.bed }
        });
        self.housed(household, home, &before);
    }
}
