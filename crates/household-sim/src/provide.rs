//! What somebody works for. The purse is everybody's, but whoever brought money home is glad when
//! it goes into something that does good to somebody they hold dear, or to themselves, and they go
//! to work the better for it. Money that only lies there does nothing.

use crate::catalogue::{Key, Kind, Need, Service};
use crate::grid::Tile;
use crate::home::{HouseholdId, Lot, LotId};
use crate::person::{DAY, Deed, Moment, PLEASANT, Person, PersonId};
use crate::survey::NEEDED;
use crate::wish::{GOOD, Wish};
use crate::world::{Event, World};
use std::collections::BTreeMap;

/// How much of somebody's own wages has to be in it for them to feel it.
pub const FELT: i32 = 25;
/// The same for what is on the table: food is cheap, and good all the same.
const FED: i32 = 4;
/// How much of it they feel for a day; for more, longer.
const A_DAY: u64 = 40;
/// From which liking on somebody who is no relative is dear.
const DEAR: i32 = 40;
/// The least quality of a bed one sleeps well in.
const GOOD_BED: i32 = 80;

/// How much of an amount each has in it who has something in a sum.
pub(crate) fn parts_of(sum: &BTreeMap<PersonId, i32>, amount: i32) -> Vec<(PersonId, i32)> {
    let all: i64 = sum.values().map(|&by| i64::from(by)).sum();
    let amount = i64::from(amount.max(0)).min(all);
    let part = |by: i32| (amount * i64::from(by) / all.max(1)) as i32;
    let parts = sum.iter().map(|(&id, &by)| (id, part(by)));
    parts.filter(|&(_, part)| part > 0).collect()
}

impl Person {
    /// Whether they hold somebody dear: family they are not at odds with, or a friend.
    #[must_use]
    pub fn holds_dear(&self, other: PersonId) -> bool {
        let least = if self.kin.contains_key(&other) {
            0
        } else {
            DEAR
        };
        self.liking(other) >= least
    }

    /// Whether they know what they work for: something good has come of their money lately.
    #[must_use]
    pub fn has_purpose(&self) -> bool {
        let good = |what| matches!(what, Moment::WellSpent | Moment::KeptHome | Moment::FedWell);
        self.felt.iter().any(|felt| good(felt.what))
    }
}

impl World {
    /// Whose wages a price would come out of, and how much of each: what was brought home goes
    /// before savings.
    pub(crate) fn parts(&self, household: HouseholdId, price: i32) -> Vec<(PersonId, i32)> {
        let home = self.state.households.get(&household);
        home.map_or(Vec::new(), |home| parts_of(&home.brought, price))
    }

    /// Takes money out of a purse, and says whose wages it was.
    pub(crate) fn spend(&mut self, household: HouseholdId, amount: i32) -> Vec<(PersonId, i32)> {
        let parts = self.parts(household, amount);
        if let Some(home) = self.state.households.get_mut(&household) {
            home.money -= amount;
            for (id, part) in &parts {
                if let Some(left) = home.brought.get_mut(id) {
                    *left -= part;
                }
            }
            home.brought.retain(|_, left| *left > 0);
        }
        parts
    }

    /// Whom of a household a piece would do good that is bought now: whoever lacks it, needs it
    /// for what they strive for, or is a child and it is something new to play with. Where it is
    /// known to go, a pretty thing counts as well if it makes a room more pleasant.
    #[must_use]
    pub fn good_for(&self, household: HouseholdId, kind: &Kind, at: Option<Tile>) -> Vec<PersonId> {
        let Some(lot) = self.home_of(household) else {
            return Vec::new();
        };
        let all = self.members(household);
        all.filter(|(_, person)| self.does_good(household, person, lot, kind, at))
            .map(|(id, _)| id)
            .collect()
    }

    fn does_good(
        &self,
        household: HouseholdId,
        person: &Person,
        lot: LotId,
        kind: &Kind,
        at: Option<Tile>,
    ) -> bool {
        let Some(home) = self.lot(lot) else {
            return false;
        };
        let there = || home.furniture(self.catalogue()).map(|(_, _, kind)| kind);
        let offers = || there().flat_map(|kind| &kind.offers);
        let wish = person.wish.map(|wished| wished.what);
        let better = |service: Service, quality: i32| {
            let mut all = offers().filter(|offer| offer.service == Some(service));
            all.all(|offer| offer.quality < quality)
        };
        let beds = |quality: i32| {
            let as_good = there().filter_map(|kind| kind.offer_of(Service::Bed));
            let as_good = as_good.filter(|(_, bed)| bed.quality >= quality);
            as_good
                .map(|(_, bed)| bed.places.len().max(1))
                .sum::<usize>()
        };
        let own_bed = || {
            let bed = person.bed.and_then(|bed| home.objects.get(&bed));
            let kind = bed.and_then(|bed| self.catalogue().kind_of(&bed.kind));
            let offer = kind.and_then(|kind| kind.offer_of(Service::Bed));
            offer.map_or(0, |(_, bed)| bed.quality)
        };
        let at_table = matches!(wish, Some(Wish::Table | Wish::Guests));
        let serves = kind.offers.iter().any(|offer| {
            let service = offer.service.is_some_and(|service| match service {
                Service::Bed => {
                    offer.quality >= GOOD_BED
                        && own_bed() < offer.quality
                        && beds(offer.quality) < self.members(household).count()
                }
                Service::Seat => better(service, offer.quality),
                Service::Table | Service::Hob if at_table => better(service, offer.quality),
                _ => NEEDED.contains(&service) && better(service, 1),
            });
            let practice = offer.verb.is_some()
                && offer.skill.is_some_and(|skill| {
                    let mut all = offers().filter(|o| o.verb.is_some() && o.skill == Some(skill));
                    self.strives_for(person, skill) && all.all(|o| o.quality < offer.quality)
                });
            let fun = offer.gives.iter().any(|&(n, by)| n == Need::Fun && by > 0);
            let toy = offer.skill.is_none() && fun;
            let play = person.is_child() && toy && there().all(|other| other.key != kind.key);
            service || practice || play
        });
        serves || (kind.charm > 0 && at.is_some_and(|at| self.wants_pretty(person, home, lot, at)))
    }

    /// Whether something pretty would do somebody good: in a room people sit or sleep in that is
    /// not pleasant yet, or in their own if they wish for a fine one.
    fn wants_pretty(&self, person: &Person, home: &Lot, lot: LotId, at: Tile) -> bool {
        let plan = self.plan(lot);
        let bed = person.bed.and_then(|bed| home.objects.get(&bed));
        let own = bed.and_then(|bed| plan.room_at(bed.cell.tile()));
        let wishes = person.wish.is_some_and(|wished| wished.what == Wish::Room);
        let dull = |room: usize| {
            let mut all = home.furniture(self.catalogue());
            !plan.rooms[room].outdoors
                && plan.rooms[room].charm < PLEASANT
                && all.any(|(_, object, kind)| {
                    let lived_in = kind.serves(Service::Seat) || kind.serves(Service::Bed);
                    lived_in && plan.room_at(object.cell.tile()) == Some(room)
                })
        };
        let good = |room: usize| (wishes && own == Some(room)) || dull(room);
        plan.room_at(at).is_some_and(good)
    }

    /// Whether there is a room at home for which something pretty would do somebody good.
    #[must_use]
    pub fn has_dull_room(&self, household: HouseholdId) -> bool {
        let home = self.home_of(household);
        home.and_then(|id| Some((id, self.lot(id)?)))
            .is_some_and(|(id, home)| {
                let rooms = self.plan(id).rooms.iter();
                let mut tiles = rooms.filter_map(|room| room.tiles.first());
                tiles.any(|&at| {
                    let mut all = self.members(household);
                    all.any(|(_, person)| self.wants_pretty(person, home, id, at))
                })
            })
    }

    /// Whom of these somebody would rather have earned something for than any other: family,
    /// then friends, then themselves.
    pub(crate) fn dearest(&self, by: PersonId, good: &[PersonId]) -> Option<PersonId> {
        let person = self.person(by)?;
        let dear = good.iter().copied();
        let dear = dear.filter(|&id| id != by && person.holds_dear(id));
        let how = |&id: &PersonId| {
            let kin = person.kin.contains_key(&id);
            (kin, person.liking(id), std::cmp::Reverse(id))
        };
        dear.max_by_key(how)
            .or_else(|| good.contains(&by).then_some(by))
    }

    /// Who would be glad to have earned a piece, and for whom, if it were bought now.
    #[must_use]
    pub fn would_gladden(
        &self,
        household: HouseholdId,
        kind: &Kind,
        at: Option<Tile>,
    ) -> Vec<(PersonId, PersonId)> {
        let good = self.good_for(household, kind, at);
        if good.is_empty() {
            return Vec::new();
        }
        let parts = self.parts(household, kind.price).into_iter();
        parts
            .filter(|&(_, part)| part >= FELT)
            .filter_map(|(by, _)| Some((by, self.dearest(by, &good)?)))
            .collect()
    }

    /// A piece was bought that does some of the household good: those whose wages went into it
    /// are glad, and whoever it is for remembers it of them.
    pub(crate) fn provided(&mut self, parts: &[(PersonId, i32)], good: &[PersonId], kind: &Key) {
        for &(by, part) in parts.iter().filter(|(_, part)| *part >= FELT) {
            let Some(whom) = self.dearest(by, good) else {
                continue;
            };
            self.gladden(by, whom, part);
            self.tell(Event::Provided {
                by,
                whom,
                kind: kind.clone(),
            });
        }
    }

    /// So much of what somebody earned went into something good for somebody.
    pub(crate) fn gladden(&mut self, by: PersonId, whom: PersonId, part: i32) {
        let now = self.state.step;
        let other = (whom != by).then_some(whom);
        if let Some(person) = self.state.people.get_mut(&by) {
            let long = u64::from(part.unsigned_abs()) * DAY / A_DAY;
            person.go_on_feeling(Moment::WellSpent, other, now, long);
        }
        if let Some(person) = other.and_then(|id| self.state.people.get_mut(&id)) {
            person.remember(by, 3, Deed::ProvidedFor);
        }
    }

    /// Something was cooked at home: whose wages are in it.
    pub(crate) fn set_table(&mut self, household: HouseholdId, parts: Vec<(PersonId, i32)>) {
        if let Some(home) = self.state.households.get_mut(&household) {
            home.table = (parts.into_iter())
                .filter(|(_, part)| *part >= FED)
                .map(|(id, _)| id)
                .collect();
        }
    }

    /// Somebody has eaten at home. If it was good, and somebody dear to whoever paid for it sat there
    /// in company, that is what they earn it for. One dinner gladdens once.
    pub(crate) fn fed_well(
        &mut self,
        (id, eater): (PersonId, &mut Person),
        lot: LotId,
        quality: i16,
    ) {
        let Some(home) = self.lot(lot).and_then(|lot| lot.owner) else {
            return;
        };
        let paid = |world: &Self| Some(world.state.households.get(&home)?.table.clone());
        let paid = paid(self).unwrap_or_default();
        if quality < GOOD || paid.is_empty() {
            return;
        }
        let mut table = self.at_table(eater.spot, lot);
        if table.is_empty() {
            return;
        }
        table.push(id);
        let now = self.state.step;
        for by in paid {
            let earner = if by == id {
                Some(&*eater)
            } else {
                self.person(by)
            };
            let Some(whom) = earner.and_then(|earner| {
                let dear = table.iter().copied();
                let dear = dear.filter(|&one| one != by && earner.holds_dear(one));
                dear.max_by_key(|one| (earner.kin.contains_key(one), earner.liking(*one)))
            }) else {
                continue;
            };
            let earner = if by == id {
                Some(&mut *eater)
            } else {
                self.state.people.get_mut(&by)
            };
            if let Some(earner) = earner {
                earner.feel(Moment::FedWell, Some(whom), now);
            }
            if let Some(home) = self.state.households.get_mut(&home) {
                home.table.remove(&by);
            }
        }
    }

    /// The bills are paid: whoever paid them for a home they share with somebody dear knows what
    /// the week was for.
    pub(crate) fn kept_home(&mut self, household: HouseholdId, parts: &[(PersonId, i32)]) {
        let now = self.state.step;
        let home: Vec<PersonId> = self.members(household).map(|(id, _)| id).collect();
        for &(by, _) in parts.iter().filter(|(_, part)| *part >= FELT) {
            if let Some(person) = self.state.people.get_mut(&by)
                && home.iter().any(|&id| id != by && person.holds_dear(id))
            {
                person.feel(Moment::KeptHome, None, now);
            }
        }
    }
}
