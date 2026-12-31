//! The household's money: what a week costs, what comes in, and what happens when it is not
//! enough.

use crate::catalogue::Service;
use crate::home::{HouseholdId, LotId, Object, ObjectId};
use crate::person::{DAY, HOUR, Moment, PersonId};
use crate::work::Job;
use crate::world::{Event, World};
use serde::{Deserialize, Serialize};

/// What is put on the table.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum Fare {
    Plain,
    #[default]
    Good,
    Fine,
}

impl Fare {
    pub const ALL: [Self; 3] = [Self::Plain, Self::Good, Self::Fine];

    /// For each who eats of a cooked meal.
    #[must_use]
    pub const fn portion(self) -> i32 {
        match self {
            Self::Plain => 3,
            Self::Good => 6,
            Self::Fine => 11,
        }
    }

    /// What it makes of a meal, whoever cooks.
    #[must_use]
    pub const fn better(self) -> i32 {
        match self {
            Self::Plain => -14,
            Self::Good => 0,
            Self::Fine => 12,
        }
    }
}

/// A week in the household's book.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Week {
    pub wages: i32,
    /// For what they made themselves.
    pub sales: i32,
    pub food: i32,
    pub bills: i32,
}

impl Week {
    #[must_use]
    pub const fn left(&self) -> i32 {
        self.wages + self.sales - self.food - self.bills
    }
}

/// The bills come on Sundays at ten.
pub const BILLS: (u64, u64) = (6, 10);
/// Days a bill can wait before something is taken for it.
pub const GRACE: u32 = 4;
/// What the wish for pictures falls by with each sold, and grows by in a day; never below a
/// quarter. In percent.
const SATED: i16 = 14;
const EAGER: i16 = 12;
const LEAST: i16 = 25;

/// What stays in the purse for food when debts are paid.
const KEPT: i32 = 100;

impl World {
    /// What a week in a home costs, food aside: the more stands in it and the more live there,
    /// the more.
    #[must_use]
    pub fn weekly_bills(&self, household: HouseholdId) -> i32 {
        let lot = self.home_of(household).and_then(|lot| self.lot(lot));
        // What they made themselves costs nothing to keep.
        let bought = lot.into_iter().flat_map(|lot| lot.objects.values());
        let worth: i32 = bought
            .filter(|object| object.made.is_none())
            .map(|object| object.paid)
            .sum();
        160 + 45 * self.members(household).count() as i32 + worth / 24
    }

    /// What everybody's work brings in a week.
    #[must_use]
    pub fn weekly_wages(&self, household: HouseholdId) -> i32 {
        self.members(household)
            .filter_map(|(_, person)| person.job.as_ref())
            .map(Job::weekly)
            .sum()
    }

    /// Money comes in, by whose work.
    pub(crate) fn earn(
        &mut self,
        household: HouseholdId,
        by: Option<PersonId>,
        amount: i32,
        sold: bool,
    ) {
        let Some(home) = self.state.households.get_mut(&household) else {
            return;
        };
        home.money += amount;
        if let Some(by) = by {
            *home.brought.entry(by).or_default() += amount;
        }
        if sold {
            home.weeks[0].sales += amount;
        } else {
            home.weeks[0].wages += amount;
        }
    }

    /// What something made at home sells for now. The street buys only so many of a kind.
    #[must_use]
    pub fn fetches(&self, household: HouseholdId, price: i32) -> i32 {
        let home = self.state.households.get(&household);
        price * home.map_or(100, |home| i32::from(home.eager)) / 100
    }

    /// Something made at home was sold, so that the next will fetch less for a while.
    pub(crate) fn sell_made(&mut self, household: HouseholdId) {
        if let Some(home) = self.state.households.get_mut(&household) {
            home.eager = (home.eager - SATED).max(LEAST);
        }
    }

    /// The purse at every full hour.
    pub(crate) fn hour_of_money(&mut self) {
        let hour = self.state.step / HOUR % 24;
        let day = self.day();
        if (day % 7, hour) == BILLS {
            self.bills();
        }
        if (day % 7, hour) == (0, 0) {
            for home in self.state.households.values_mut() {
                home.weeks = [Week::default(), home.weeks[0]];
            }
        }
        if hour == 9 {
            for home in self.state.households.values_mut() {
                home.eager = (home.eager + EAGER).min(100);
            }
            self.pay_back();
            self.collect();
            self.seek_work();
        }
    }

    fn bills(&mut self) {
        let day = self.day() as u32;
        let all: Vec<HouseholdId> = self.state.households.keys().copied().collect();
        for id in all {
            if self.home_of(id).is_none() {
                continue;
            }
            let bill = self.weekly_bills(id);
            let Some(home) = self.state.households.get_mut(&id) else {
                continue;
            };
            let due = bill + home.owed;
            let paid = due.min(home.money.max(0));
            home.owed = due - paid;
            home.weeks[0].bills += bill;
            home.since = (home.owed > 0).then(|| home.since.unwrap_or(day));
            let owed = home.owed;
            self.tell(Event::Bills {
                household: id,
                amount: paid,
                owed,
            });
            let parts = self.spend(id, paid);
            if owed == 0 {
                self.kept_home(id, &parts);
            }
        }
    }

    /// Whatever the purse can spare goes to what is owed, every morning.
    fn pay_back(&mut self) {
        let all: Vec<HouseholdId> = self.state.households.keys().copied().collect();
        for id in all {
            let home = &self.state.households[&id];
            let paid = home.owed.min((home.money - KEPT).max(0));
            self.spend(id, paid);
            if let Some(home) = self.state.households.get_mut(&id) {
                home.owed -= paid;
                if home.owed == 0 {
                    home.since = None;
                }
            }
        }
    }

    /// Debts weigh on everybody, and when they last too long, something nobody needs to live is
    /// taken for them, one piece a day.
    fn collect(&mut self) {
        let (now, day) = (self.state.step, self.day() as u32);
        let owing: Vec<(HouseholdId, u32)> = (self.state.households.iter())
            .filter_map(|(&id, home)| Some((id, home.since?)))
            .collect();
        for (id, since) in owing {
            for person in self.state.people.values_mut() {
                if person.household == id {
                    person.feel(Moment::Debts, None, now);
                }
            }
            if day < since + GRACE {
                continue;
            }
            let Some(lot) = self.home_of(id) else {
                continue;
            };
            let Some((object, kind, worth)) = self.spare(lot) else {
                continue;
            };
            let catalogue = self.catalogue().clone();
            if let Some(home) = self.state.lots.get_mut(&lot) {
                home.drop_onto_floor(object, &catalogue);
                home.objects.remove(&object);
            }
            self.survey_again(lot);
            self.disturb(lot, Some(object));
            if let Some(home) = self.state.households.get_mut(&id) {
                let paid = home.owed.min(worth);
                home.owed -= paid;
                home.money += worth - paid;
                if home.owed == 0 {
                    home.since = None;
                }
            }
            self.tell(Event::Taken {
                household: id,
                kind,
                worth,
            });
        }
    }

    /// The dearest piece one can live without. What somebody made or brought along stays.
    fn spare(&self, lot: LotId) -> Option<(ObjectId, crate::catalogue::Key, i32)> {
        let lot = self.lot(lot)?;
        let needed = |service: Option<Service>| {
            service.is_some_and(|service| crate::survey::NEEDED.contains(&service))
        };
        lot.furniture(self.catalogue())
            .filter(|(_, object, kind)| {
                object.made.is_none()
                    && object.picture.is_none()
                    && object.paid > 0
                    && !kind.serves(Service::Table)
                    && !kind.offers.iter().any(|offer| needed(offer.service))
            })
            .max_by_key(|(id, object, _)| (object.paid, std::cmp::Reverse(*id)))
            .map(|(id, object, _)| (id, object.kind.clone(), worth_now(object)))
    }
}

/// What is paid back for something bought.
#[must_use]
pub const fn worth_now(object: &Object) -> i32 {
    object.paid * 8 / 10
}

/// Whether a day is one on which the bills come.
#[must_use]
pub const fn days_to_bills(step: u64) -> u64 {
    let (day, hour) = (step / DAY % 7, step / HOUR % 24);
    let left = (BILLS.0 + 7 - day) % 7;
    if left == 0 && hour >= BILLS.1 {
        7
    } else {
        left
    }
}
