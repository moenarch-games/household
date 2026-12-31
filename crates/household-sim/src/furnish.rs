//! What a household nobody plays buys for itself: one useful piece in a day, when there is money
//! to spare after the next bills. A home with next to nothing in it gets somewhere to sit and
//! something to do that way, and does not stay as bare as it was found.

use crate::catalogue::{Key, Kind, Need, Service};
use crate::generate::find_place;
use crate::grid::Tile;
use crate::home::{HouseholdId, LotId};
use crate::person::{DAY, PLEASANT};
use crate::survey::Trouble;
use crate::world::{Event, World};

/// What a household keeps in the purse besides what the bills will take.
const KEEPS_BACK: i32 = 60;
/// It saves for something that costs so much more than it has.
const SAVES_FOR: i32 = 400;
/// How much it wants what does one of its people good.
const DEAR: i32 = 45;

impl World {
    pub(crate) fn furnish_by_themselves(&mut self) {
        let all: Vec<HouseholdId> = self.state.households.keys().copied().collect();
        for household in all {
            if !self.is_played(household) {
                self.furnish(household);
            }
        }
    }

    fn furnish(&mut self, household: HouseholdId) -> Option<()> {
        let lot = self.home_of(household)?;
        let home = self.state.households.get(&household)?;
        // What the bills will take is put by as the week goes on.
        let days = (self.state.step / DAY % 7) as i32 + 1;
        // But nobody is left on the floor for the bills.
        let is_short = |trouble: &Trouble| matches!(trouble, Trouble::Beds(_));
        let put_by = if self.troubles(lot).iter().any(is_short) {
            0
        } else {
            self.weekly_bills(household) * days / 7
        };
        let spare = home.money - put_by - KEEPS_BACK;
        if home.owed > 0 || spare <= 0 {
            return None;
        }
        let catalogue = self.catalogue().clone();
        let kinds = catalogue.kinds.values().filter(|kind| {
            !kind.is_opening()
                && !kind.made
                && !kind.picture
                && (1..=spare + SAVES_FOR).contains(&kind.price)
        });
        let mut wants: Vec<(i32, i32, Key)> = kinds
            .filter_map(|kind| {
                let use_of = self.use_of(household, lot, kind);
                // What does one of them good comes before what is only pretty.
                let place = self.room_for(lot, kind);
                let good = place.map(|at| self.good_for(household, kind, Some(at)));
                let dear = good.is_some_and(|good| !good.is_empty());
                let use_of = use_of.max(if dear { DEAR } else { 0 });
                (use_of > 0).then(|| (use_of, -kind.price, kind.key.clone()))
            })
            .collect();
        wants.sort();
        // What does not fit today will not fit tomorrow: the next best then.
        while let Some((_, _, key)) = wants.pop() {
            let kind = catalogue.kind_of(&key)?;
            let Some(room) = self.room_for(lot, kind) else {
                continue;
            };
            if kind.price > spare {
                // Rather saved for than spent on something there is less need of.
                return None;
            }
            let mut chance = self.state.chance.clone();
            let what = find_place(self, household, lot, &mut chance, &key, room);
            self.state.chance = chance;
            if let Some(what) = what
                && self.build(household, lot, &what).is_ok()
            {
                self.tell(Event::Furnished {
                    household,
                    kind: key,
                });
                return Some(());
            }
        }
        None
    }

    /// How much a home lacks what a kind would bring.
    fn use_of(&self, household: HouseholdId, lot: LotId, kind: &Kind) -> i32 {
        let Some(home) = self.lot(lot) else { return 0 };
        let furniture = || home.furniture(self.catalogue()).map(|(_, _, kind)| kind);
        // A child who is on the way will need a bed too.
        let people = self.members(household).count() + self.waits_for(household);
        let amused = furniture().any(|k| k.serves(Service::Books) || k.serves(Service::Show));
        let mut most = 0;
        for offer in &kind.offers {
            let Some(service) = offer.service else {
                continue;
            };
            let has = furniture()
                .filter_map(|kind| kind.offer_of(service))
                .map(|(_, other)| (other.places.len().max(1), other.quality));
            let (places, best) = has.fold((0, 0), |(places, best), (n, quality)| {
                (places + n, best.max(quality))
            });
            let missing = places == 0;
            let by = match service {
                Service::Bed if offer.quality >= 80 && places < people => 100,
                Service::Bed => 0,
                Service::Seat if missing => 95,
                Service::Seat if offer.quality >= 80 && best < 80 => 60,
                // Nothing to do weighs heavier than a hard chair.
                Service::Books | Service::Show if !amused => 97,
                Service::Books | Service::Show if missing => 40,
                Service::Worktop if missing => 30,
                Service::Table if missing => 20,
                _ if missing && crate::survey::NEEDED.contains(&service) => 90,
                _ => 0,
            };
            most = most.max(by);
        }
        // Something to do for whoever wants to do it.
        let skill = kind.offers.iter().find_map(|offer| {
            let skill = offer.skill.filter(|_| offer.verb.is_some())?;
            let there = furniture().any(|k| {
                k.offers
                    .iter()
                    .any(|o| o.skill == Some(skill) && o.verb.is_some())
            });
            let wanted = self
                .members(household)
                .any(|(_, p)| self.strives_for(p, skill));
            (!there && wanted).then_some(50)
        });
        let plan = self.plan(lot);
        let rooms = plan.rooms.iter().filter(|room| !room.outdoors);
        let dull = rooms.map(|room| room.charm).max().unwrap_or(0) < PLEASANT;
        let joy = kind.offers.is_empty()
            || (kind.offers.iter()).any(|o| {
                o.gives
                    .iter()
                    .any(|&(need, by)| need == Need::Fun && by > 0)
            });
        let same = furniture().filter(|other| other.key == kind.key).count();
        let charm = if dull && joy && same < 2 {
            kind.charm * 8
        } else {
            0
        };
        most.max(skill.unwrap_or(0)).max(charm)
    }

    /// A tile of the room a kind belongs in: with its like, or else in the largest.
    fn room_for(&self, lot: LotId, kind: &Kind) -> Option<Tile> {
        let (home, plan) = (self.lot(lot)?, self.plan(lot));
        let with = |service: Service| {
            let mut all = home.furniture(self.catalogue());
            let found = all.find(|(_, _, kind)| kind.serves(service));
            found.map(|(_, object, _)| object.cell.tile())
        };
        let is = |service: Service| kind.serves(service);
        if kind.grows.is_some() {
            let mut open = plan.rooms.iter().filter(|room| room.outdoors);
            return open.next().and_then(|room| room.tiles.first().copied());
        }
        let near = if is(Service::Toilet) || is(Service::Wash) {
            with(Service::Toilet).or_else(|| with(Service::Wash))
        } else if [
            Service::Hob,
            Service::ColdStore,
            Service::WashUp,
            Service::Worktop,
            Service::Table,
        ]
        .into_iter()
        .any(is)
        {
            with(Service::Hob).or_else(|| with(Service::ColdStore))
        } else if is(Service::Bed) && !is(Service::Seat) {
            with(Service::Bed)
        } else {
            None
        };
        let closet = with(Service::Toilet).and_then(|tile| plan.room_at(tile));
        near.or_else(|| {
            let rooms = plan.rooms.iter().enumerate();
            rooms
                .filter(|(i, room)| !room.outdoors && Some(*i) != closet)
                .max_by_key(|(i, room)| (room.tiles.len(), std::cmp::Reverse(*i)))
                .and_then(|(_, room)| room.tiles.first().copied())
        })
    }
}
