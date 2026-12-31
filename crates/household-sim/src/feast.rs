//! Days to celebrate: birthdays, and the wedding days of those who are married. They come round
//! every four weeks. Whoever is dear to somebody is hoped for on that day: a word is enough, and so
//! is something they made or a place at the table when there is a cake. The more think of them, the
//! longer they are glad. Family who let the day go by are thought less of.

use crate::catalogue::Need;
use crate::family::Kin;
use crate::grid::Spot;
use crate::home::{HouseholdId, LotId};
use crate::person::{DAY, Deed, HOUR, LOW, Moment, Person, PersonId, Trait};
use crate::task::Activity;
use crate::wish::GOOD;
use crate::world::{Event, Refusal, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Days after which a day comes round again. A child who comes on one is grown up on the next.
pub const YEAR: u64 = 28;
/// What a cake costs besides the dinner, and what the trouble taken does for it.
pub const CAKE: i32 = 12;
pub(crate) const TROUBLE: i32 = 6;
/// The hour from which on a cake is baked, and until when they wait with it for whoever is out.
pub const BAKES: u64 = 17;
const WAITS: u64 = 18;
/// From when until when nobody eats before the cake is there.
const FASTS: std::ops::Range<u64> = 15..19;
/// The hour from which on nobody goes out for company any more on such a day.
const STAYS: u64 = 14;
/// How long one is glad of everybody who thought of the day.
const EACH: u64 = 12 * HOUR;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Feast {
    Birthday,
    Wedding,
}

/// It is somebody's day: from the end of one night to the end of the next.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Feted {
    pub what: Feast,
    /// Who has thought of it.
    pub by: BTreeSet<PersonId>,
    /// Whether somebody has baked for it.
    pub cake: bool,
}

/// Which day of the year a day is.
#[must_use]
pub const fn day_of_year(day: u64) -> u8 {
    (day % YEAR) as u8
}

/// The birthday of somebody who came as a child some days before.
#[must_use]
pub const fn born(day: u64, age: u16) -> u8 {
    day_of_year(day + YEAR - age as u64 % YEAR)
}

/// The birthday of somebody of whom nothing else is said.
pub(crate) fn born_as(name: &str) -> u8 {
    let sum = name
        .bytes()
        .fold(7_u32, |sum, b| (sum * 31 + u32::from(b)) % 9973);
    day_of_year(u64::from(sum))
}

impl Person {
    /// What there is to celebrate about them on a day.
    #[must_use]
    pub fn feast_on(&self, day: u64) -> Option<Feast> {
        let day = day_of_year(day);
        let is_married = || self.partner().is_some_and(|(_, kin)| kin == Kin::Spouse);
        if self.born == day {
            Some(Feast::Birthday)
        } else {
            (self.wed == Some(day) && is_married()).then_some(Feast::Wedding)
        }
    }

    /// Somebody thinks of their day; again on the same day it is nothing new.
    pub(crate) fn hail(&mut self, by: PersonId, now: u64) {
        let is_new = self.feted.as_mut().is_some_and(|day| day.by.insert(by));
        if is_new && self.liking(by) >= 0 {
            self.go_on_feeling(Moment::Celebrated, Some(by), now, EACH);
            self.remember(by, 3, Deed::ThoughtOfDay);
        }
    }
}

impl World {
    /// The next day there is something to celebrate about somebody, and in how many days it is.
    #[must_use]
    pub fn next_feast(&self, person: &Person) -> (Feast, u64) {
        let today = self.day();
        (0..YEAR)
            .find_map(|days| Some((person.feast_on(today + days)?, days)))
            .unwrap_or((Feast::Birthday, YEAR))
    }

    /// Whether somebody can wish another well on their day: once is enough.
    pub fn may_congratulate(&self, id: PersonId, other: &Person) -> Result<(), Refusal> {
        let day = other.feted.as_ref().filter(|day| !day.by.contains(&id));
        day.map(|_| ()).ok_or(Refusal::NotPossible)
    }

    /// Whether somebody thinks of another's day by themselves. The careless forget.
    pub(crate) fn thinks_of_day(&self, id: PersonId, person: &Person, other: PersonId) -> bool {
        !person.is(Trait::Careless)
            && person.liking(other) >= 0
            && (self.person(other)).is_some_and(|other| self.may_congratulate(id, other).is_ok())
    }

    /// Whether somebody would like to see another who lives elsewhere: they have not for a while,
    /// or it is their day.
    pub(crate) fn is_drawn_to(&self, id: PersonId, person: &Person, other: PersonId) -> bool {
        self.longs_for(person, other)
            || person.holds_dear(other) && self.thinks_of_day(id, person, other)
    }

    /// Whether somebody of a household is dear to them and has their day, and is there or will be:
    /// from five on one waits for them, and for the cake.
    pub(crate) fn is_day_there(&self, id: PersonId, person: &Person, host: HouseholdId) -> bool {
        let home = self.home_of(host);
        let late = self.minute() / 60 >= BAKES;
        self.members(host).any(|(other, them)| {
            (late || them.lot() == home && home.is_some())
                && person.holds_dear(other)
                && self.thinks_of_day(id, person, other)
        })
    }

    /// Whether somebody keeps a day free, as one of their family elsewhere has their birthday. The
    /// careless have not thought of it.
    pub(crate) fn keeps_free(&self, person: &Person, day: u64, for_whom: HouseholdId) -> bool {
        !person.is(Trait::Careless)
            && person.kin.keys().any(|&other| {
                person.holds_dear(other)
                    && self.person(other).is_some_and(|them| {
                        them.household != person.household
                            && them.household != for_whom
                            && them.feast_on(day) == Some(Feast::Birthday)
                    })
            })
    }

    /// Says what day is coming: the morning before, and early on the day itself.
    pub(crate) fn hour_of_feasts(&mut self) {
        let ahead = match self.state.step / HOUR % 24 {
            7 => 0,
            9 => 1,
            _ => return,
        };
        let day = self.day() + ahead;
        let all: Vec<(PersonId, Feast)> = (self.state.people.iter())
            .filter_map(|(&id, person)| {
                let what = person.feast_on(day)?;
                // A couple's day is one day.
                let second = person.partner().is_some_and(|(with, _)| with < id);
                (what == Feast::Birthday || !second).then_some((id, what))
            })
            .collect();
        for (whose, what) in all {
            let tomorrow = ahead == 1;
            self.tell(Event::DayComing {
                whose,
                what,
                tomorrow,
            });
        }
    }

    /// A night goes by: yesterday's feast is over, and today's begins.
    pub(crate) fn night_of_feasts(&mut self, id: PersonId, person: &mut Person) {
        if let Some(was) = person.feted.take() {
            let expects = |other: &PersonId, kin: &Kin| {
                let grown = self.person(*other).is_some_and(|p| !p.is_child());
                (was.what == Feast::Birthday || *kin == Kin::Spouse)
                    && grown
                    && !was.by.contains(other)
                    && person.holds_dear(*other)
            };
            let kin = person.kin.iter().filter(|(other, kin)| expects(other, kin));
            let missed: Vec<PersonId> = kin.map(|(&other, _)| other).collect();
            for &other in &missed {
                person.remember(other, -4, Deed::ForgotDay);
            }
            if was.by.is_empty() {
                person.feel(Moment::Forgotten, None, self.state.step);
            }
            self.tell(Event::DayOver {
                whose: id,
                what: was.what,
                by: was.by.len() as u8,
                missed,
            });
        }
        person.feted = person.feast_on(self.day()).map(|what| Feted {
            what,
            by: BTreeSet::new(),
            cake: false,
        });
    }

    /// Whether a household celebrates one of its own on a day, but with somebody's relatives.
    pub(crate) fn celebrates(&self, household: HouseholdId, day: u64, with: PersonId) -> bool {
        self.members(household)
            .any(|(_, person)| person.feast_on(day).is_some() && !person.kin.contains_key(&with))
    }

    /// Whether somebody stays in: it is a day to celebrate at home, and the evening is near. The one
    /// whose day it is may be themselves, out of the world while they think.
    pub(crate) fn stays_in(&self, person: &Person) -> bool {
        let mut all = self.members(person.household).map(|(_, other)| other);
        let evening = (STAYS..21).contains(&(self.minute() / 60));
        evening && (person.feted.is_some() || all.any(|other| other.feted.is_some()))
    }

    /// Whether somebody eats nothing yet, as there will be a cake tonight.
    pub(crate) fn waits_for_cake(&self, person: &Person) -> bool {
        let due = |person: &Person| person.feted.as_ref().is_some_and(|day| !day.cake);
        FASTS.contains(&(self.minute() / 60))
            && person.visit.is_none()
            && person.needs.of(Need::Food) >= LOW
            && (due(person) || self.members(person.household).any(|(_, other)| due(other)))
    }

    /// Whether somebody bakes for another by themselves: once everybody is at home, or it is late.
    /// Nobody bakes for themselves if they need not, and the careless forget.
    pub(crate) fn bakes(&self, id: PersonId, person: &Person, home: LotId) -> bool {
        let mut others = self.members(person.household);
        !person.is(Trait::Careless)
            && (self.minute() / 60 >= WAITS || others.all(|(_, other)| other.lot() == Some(home)))
            && self
                .cake_for(id, person, home)
                .iter()
                .any(|&whose| whose != id)
    }

    /// For whom somebody who cooks at home now would bake a cake: whoever has their day, is there
    /// or has said they would come, and has had none yet.
    #[must_use]
    pub fn cake_for(&self, id: PersonId, cook: &Person, home: LotId) -> Vec<PersonId> {
        if self.minute() / 60 < BAKES {
            return Vec::new();
        }
        let waits = |person: &Person| person.feted.as_ref().is_some_and(|day| !day.cake);
        let host = cook.household;
        let coming = self
            .expected(host, crate::evening::BEFORE)
            .map(|(id, _)| id);
        let there = self.others(home).map(|(id, _)| id);
        let mut all: Vec<PersonId> = there
            .chain(coming)
            .filter(|&other| other != id && self.person(other).is_some_and(waits))
            .collect();
        all.extend(waits(cook).then_some(id));
        all.sort_unstable();
        all.dedup();
        all
    }

    /// A cake was baked for some. The cook is out of the world meanwhile.
    pub(crate) fn bake_for(&mut self, id: PersonId, cook: &mut Person, all: &[PersonId]) {
        for &one in all {
            let person = if one == id {
                Some(&mut *cook)
            } else {
                self.state.people.get_mut(&one)
            };
            if let Some(day) = person.and_then(|person| person.feted.as_mut()) {
                day.cake = true;
            }
        }
    }

    /// Who sits over a meal in the same room as somebody.
    pub(crate) fn at_table(&self, spot: Spot, lot: LotId) -> Vec<PersonId> {
        let plan = self.plan(lot);
        let room = plan.room(spot);
        let eating = |person: &Person| {
            plan.room(person.spot) == room
                && person.queue.first().is_some_and(|task| {
                    matches!(task.what, Activity::Eat { .. })
                        && task.stage == 1
                        && task.acting().is_some()
                })
        };
        (self.others(lot))
            .filter(|(_, person)| eating(person))
            .map(|(id, _)| id)
            .collect()
    }

    /// Somebody has eaten: whoever sits at a table with a cake on it thinks of whose day it is.
    pub(crate) fn feast(&mut self, (id, eater): (PersonId, &mut Person), lot: LotId, quality: i16) {
        let now = self.state.step;
        let table = self.at_table(eater.spot, lot);
        let has_cake = |person: &Person| person.feted.as_ref().is_some_and(|day| day.cake);
        let mut whose: Vec<PersonId> = table.clone();
        whose.retain(|other| self.person(*other).is_some_and(has_cake));
        whose.extend(has_cake(eater).then_some(id));
        let Some(&first) = whose.first().filter(|_| !table.is_empty()) else {
            return;
        };
        let everybody = || table.iter().copied().chain([id]);
        for one in whose {
            for by in everybody().filter(|&by| by != one) {
                if one == id {
                    eater.hail(by, now);
                } else if let Some(person) = self.state.people.get_mut(&one) {
                    person.hail(by, now);
                }
            }
        }
        if quality >= GOOD {
            for one in everybody() {
                let with = (one != first).then_some(first);
                if one == id {
                    eater.feel(Moment::Feasted, with, now);
                } else if let Some(person) = self.state.people.get_mut(&one) {
                    person.feel(Moment::Feasted, with, now);
                }
            }
        }
    }

    /// Whether anybody somebody of a household is related to, or one of them, has their day today
    /// or tomorrow.
    #[must_use]
    pub fn has_feast_soon(&self, household: HouseholdId) -> bool {
        let day = self.state.step / DAY;
        let soon = |person: &Person| (day..=day + 1).any(|day| person.feast_on(day).is_some());
        self.members(household).any(|(_, person)| {
            let mut kin = person.kin.keys().filter_map(|&id| self.person(id));
            soon(person) || kin.any(soon)
        })
    }
}
