//! What somebody works for. The purse is everybody's, but whoever brought money home is glad when
//! it goes into something that does good to somebody they hold dear, or to themselves, and they go
//! to work the better for it. Money that only lies there does nothing.

use crate::catalogue::{Key, Kind, Need, Service};
use crate::grid::Tile;
use crate::home::{HouseholdId, LotId};
use crate::person::{Deed, Moment, Person, PersonId};
use crate::survey::NEEDED;
use crate::wish::Wish;
use crate::world::{Event, World};

/// How much of somebody's own wages has to be in it for them to feel it.
pub const FELT: i32 = 50;
/// From which liking on somebody who is no relative is dear.
const DEAR: i32 = 40;
/// The least quality of a bed one sleeps well in.
const GOOD_BED: i32 = 80;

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
        let good = |what| matches!(what, Moment::WellSpent | Moment::KeptHome);
        self.felt.iter().any(|felt| good(felt.what))
    }
}

impl World {
    /// Whose wages a price would come out of, and how much of each: what was brought home goes
    /// before savings.
    fn parts(&self, household: HouseholdId, price: i32) -> Vec<(PersonId, i32)> {
        let Some(home) = self.state.households.get(&household) else {
            return Vec::new();
        };
        let all: i64 = home.brought.values().map(|&by| i64::from(by)).sum();
        let price = i64::from(price.max(0)).min(all);
        let part = |by: i32| (price * i64::from(by) / all.max(1)) as i32;
        let parts = home.brought.iter().map(|(&id, &by)| (id, part(by)));
        parts.filter(|&(_, part)| part > 0).collect()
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
    /// for what they strive for, or is a child and it is something new to play with. If it is
    /// known where it goes, a pretty thing counts only in the room of who wants a pleasant one.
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
        let beds = || {
            let good = there().filter_map(|kind| kind.offer_of(Service::Bed));
            let good = good.filter(|(_, bed)| bed.quality >= GOOD_BED);
            good.map(|(_, bed)| bed.places.len().max(1)).sum::<usize>()
        };
        let sleeps_well = || {
            let bed = person.bed.and_then(|bed| home.objects.get(&bed));
            let kind = bed.and_then(|bed| self.catalogue().kind_of(&bed.kind));
            let offer = kind.and_then(|kind| kind.offer_of(Service::Bed));
            offer.is_some_and(|(_, bed)| bed.quality >= GOOD_BED)
        };
        let serves = kind.offers.iter().any(|offer| {
            let service = offer.service.is_some_and(|service| match service {
                Service::Bed => {
                    offer.quality >= GOOD_BED
                        && !sleeps_well()
                        && beds() < self.members(household).count()
                }
                Service::Table | Service::Hob | Service::Seat
                    if matches!(wish, Some(Wish::Table | Wish::Guests)) =>
                {
                    better(service, offer.quality)
                }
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
        serves
            || (kind.charm > 0
                && wish == Some(Wish::Room)
                && at.is_none_or(|tile| {
                    let plan = self.plan(lot);
                    let bed = person.bed.and_then(|bed| home.objects.get(&bed));
                    let room = bed.and_then(|bed| plan.room_at(bed.cell.tile()));
                    room.is_some() && room == plan.room_at(tile)
                }))
    }

    /// Whom of these somebody would rather have earned something for than any other: family,
    /// then friends, then themselves.
    fn dearest(&self, by: PersonId, good: &[PersonId]) -> Option<PersonId> {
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
    pub fn would_gladden(&self, household: HouseholdId, kind: &Kind) -> Vec<(PersonId, PersonId)> {
        let good = self.good_for(household, kind, None);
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
        let now = self.state.step;
        for &(by, _) in parts.iter().filter(|(_, part)| *part >= FELT) {
            let Some(whom) = self.dearest(by, good) else {
                continue;
            };
            let other = (whom != by).then_some(whom);
            if let Some(person) = self.state.people.get_mut(&by) {
                person.feel(Moment::WellSpent, other, now);
            }
            if let Some(person) = other.and_then(|id| self.state.people.get_mut(&id)) {
                person.remember(by, 3, Deed::ProvidedFor);
            }
            self.tell(Event::Provided {
                by,
                whom,
                kind: kind.clone(),
            });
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
