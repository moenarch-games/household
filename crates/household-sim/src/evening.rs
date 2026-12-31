//! An evening with guests who were asked: what it is likely to cost and to bring before anybody is
//! asked, and what it did bring once they have gone.
//!
//! Whoever was well looked after gives something back in what they are good at: a word where they
//! work, something somebody there wants to learn from them, or else a part of what was on the
//! table. So it depends on who lives next door, and on who is at home that evening, whom it is
//! worth asking.

use crate::catalogue::{Service, Skill};
use crate::home::{HouseholdId, LotId};
use crate::person::{Deed, Moment, Person, PersonId};
use crate::purse::Fare;
use crate::street::GUEST_SHARE;
use crate::work::{GRADES, Line};
use crate::world::{Event, World};
use serde::{Deserialize, Serialize};

/// How a guest gives back what they had.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Thanks {
    /// They speak well of somebody where both work: so much for their standing.
    Word { of: PersonId, line: Line, by: i16 },
    /// They show somebody something over the table.
    Lesson { to: PersonId, skill: Skill },
    /// They bring along a part of what they will eat and drink.
    Share { worth: i32 },
}

/// A guest of an evening, once they have gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sat {
    pub who: PersonId,
    /// How it was for them, as [`crate::street::Visit::went`] has it.
    pub went: i8,
    pub thanks: Option<Thanks>,
}

/// The last evening a household had somebody over.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    pub day: u32,
    /// What was cooked for the guests cost, and how good it was.
    pub food: i32,
    pub quality: i16,
    pub sat: Vec<Sat>,
}

/// What an evening with one more guest is likely to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Likely {
    /// For their helping.
    pub costs: i32,
    /// How good the dinner will be, at the worst and at the best.
    pub quality: (i32, i32),
    /// What they would give back after a good one.
    pub thanks: Thanks,
}

/// How an evening has to go for a guest to give something back.
pub const THANKS: i32 = 3;
/// What a word at work does for somebody's standing, and more for each step of whoever says it.
const WORD: (i16, i16) = (5, 2);
/// Minutes of practice an evening's talk about something is worth.
const LESSON: i32 = 45;
/// Hours before they come from which on a dinner is cooked for guests.
pub(crate) const BEFORE: u64 = 2;
/// Chance in what comes out of a pot.
pub(crate) const LUCK: i32 = 12;
/// Guests that are remembered of an evening.
pub const SAT: usize = 12;

impl World {
    /// How a dinner turns out by who cooks it, on what, and for how much; luck aside.
    #[must_use]
    pub(crate) const fn dinner(skill: i32, hob: i32, fare: Fare) -> i32 {
        26 + skill * 6 / 10 + hob / 10 + fare.better()
    }

    /// What asking somebody for the evening is likely to cost and to bring a household, if its
    /// best cook sees to the dinner and everybody is at home. Nothing if there is no such person
    /// or nobody at home.
    #[must_use]
    pub fn likely(&self, host: HouseholdId, guest: PersonId) -> Option<Likely> {
        let person = self.person(guest)?;
        let fare = self.fare(host);
        let lot = self.lot(self.home_of(host)?)?;
        let hobs = lot.furniture(self.catalogue());
        let hob = hobs
            .filter_map(|(_, _, kind)| Some(kind.offer_of(Service::Hob)?.1.quality))
            .max();
        let cooks = self.members(host).filter(|(_, p)| !p.is_child());
        let best = cooks.map(|(_, p)| p.skill(Skill::Cooking)).max();
        let good = Self::dinner(best?, hob?, fare);
        let ours: Vec<PersonId> = self.members(host).map(|(id, _)| id).collect();
        Some(Likely {
            costs: GUEST_SHARE * fare.portion(),
            quality: ((good - LUCK).max(5), (good + LUCK).min(100)),
            thanks: self.thanks(guest, person, &ours, host),
        })
    }

    /// How somebody would thank a household for an evening with those of it who were there. As
    /// long as one of them has fresh in mind what the guest did for them last, there is nothing
    /// new to say or show: having the same people in every night brings little.
    fn thanks(
        &self,
        by: PersonId,
        guest: &Person,
        there: &[PersonId],
        host: HouseholdId,
    ) -> Thanks {
        let has = |person: &Person, deed: Deed| {
            let feeling = person.feelings.get(&by);
            feeling.is_some_and(|f| f.past.iter().any(|p| p.deed == deed && p.fresh > 0))
        };
        let all = |deed: Deed| {
            let ours = || (there.iter()).filter_map(|&id| Some((id, self.person(id)?)));
            let told = ours().any(|(_, p)| has(p, deed));
            ours().filter(move |_| !told)
        };
        // Somebody who has got on in the same work knows whom to speak to; a pupil does not.
        if let Some(theirs) = guest.job.as_ref().filter(|job| !job.is_school()) {
            let helped = all(Deed::PutInAWord).filter_map(|(id, p)| {
                let job = p.job.as_ref()?;
                let same = job.line == theirs.line && job.grade <= theirs.grade;
                (same && usize::from(job.grade) + 1 < GRADES).then_some((job.standing, id))
            });
            if let Some((_, of)) = helped.min() {
                let by = WORD.0 + WORD.1 * i16::from(theirs.grade);
                let line = theirs.line;
                return Thanks::Word { of, line, by };
            }
        }
        let taught = all(Deed::Taught).filter_map(|(id, p)| {
            let skill = (self.lesson(guest, p)).filter(|&skill| self.strives_for(p, skill))?;
            let ahead = guest.skill(skill) - p.skill(skill);
            Some(((ahead, std::cmp::Reverse(id)), id, skill))
        });
        let taught = taught.max_by_key(|&(how, ..)| how);
        if let Some((_, to, skill)) = taught {
            return Thanks::Lesson { to, skill };
        }
        Thanks::Share {
            worth: GUEST_SHARE * self.fare(host).portion() / 2,
        }
    }

    /// Whether somebody who was asked for the evening is there, or will be soon.
    pub(crate) fn has_evening(&self, host: HouseholdId, lot: LotId) -> bool {
        let asked = |p: &Person| p.visit.is_some_and(|visit| visit.asked);
        self.guests(lot).any(|(_, p)| asked(p)) || self.expected(host, BEFORE).next().is_some()
    }

    /// Something was cooked for guests who were asked: what their helpings cost.
    pub(crate) fn cooked_for(&mut self, host: HouseholdId, food: i32, quality: i32) {
        let held = self.held_today(host);
        if let Some(held) = held {
            held.food += food;
            held.quality = held.quality.max(quality as i16);
        }
    }

    fn held_today(&mut self, host: HouseholdId) -> Option<&mut Held> {
        let day = self.day() as u32;
        let home = self.state.households.get_mut(&host)?;
        if home.held.as_ref().is_none_or(|held| held.day != day) {
            home.held = Some(Held {
                day,
                food: 0,
                quality: 0,
                sat: Vec::new(),
            });
        }
        home.held.as_mut()
    }

    /// Somebody who was asked for the evening goes home, and gives something back if it was good.
    pub(crate) fn end_evening(
        &mut self,
        id: PersonId,
        guest: &mut Person,
        host: HouseholdId,
        there: &[PersonId],
        went: i32,
    ) {
        let thanks = (went >= THANKS && !there.is_empty()).then(|| {
            let thanks = self.thanks(id, guest, there, host);
            self.thank(id, guest, host, thanks);
            thanks
        });
        if let Some(held) = self.held_today(host)
            && held.sat.len() < SAT
        {
            let (who, went) = (id, went as i8);
            held.sat.push(Sat { who, went, thanks });
        }
        // The last to go closes the evening.
        let more = (self.home_of(host)).is_some_and(|lot| self.has_evening(host, lot));
        if !more {
            self.tell(Event::EveningOver { host });
        }
    }

    fn thank(&mut self, id: PersonId, guest: &mut Person, host: HouseholdId, thanks: Thanks) {
        let now = self.state.step;
        match thanks {
            Thanks::Word { of, by, .. } => {
                if let Some(person) = self.state.people.get_mut(&of) {
                    if let Some(job) = &mut person.job {
                        job.standing = (job.standing + by).min(100);
                    }
                    person.remember(id, 2, Deed::PutInAWord);
                    person.feel(Moment::Helped, Some(id), now);
                }
            }
            Thanks::Lesson { to, skill } => {
                if let Some(mut person) = self.state.people.remove(&to) {
                    // It comes on top of what they did that day.
                    self.learn(to, &mut person, skill, LESSON);
                    person.remember(id, 2, Deed::Taught);
                    person.feel(Moment::Helped, Some(id), now);
                    self.state.people.insert(to, person);
                }
            }
            Thanks::Share { worth } => {
                self.buy_food(guest.household, worth);
                if let Some(home) = self.state.households.get_mut(&host) {
                    home.money += worth;
                    home.weeks[0].food = (home.weeks[0].food - worth).max(0);
                }
            }
        }
    }
}
