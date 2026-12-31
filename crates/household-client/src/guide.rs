//! The tutorial. A new player starts with four things: to look round, to choose somebody, to tell
//! them something and to let time pass. Everything else the game has comes one by one, when it is
//! first of use, and never two within five minutes of playing. Until then its buttons are not there.
//!
//! It is about the player and not about their home: it is kept beside the options, and a new game
//! does not begin it again.

use crate::store::{self, Kept};
use household_sim::catalogue::Need;
use household_sim::home::{HouseholdId, LotId};
use household_sim::person::{LOW, Moment, Person};
use household_sim::world::{Household, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Seconds of playing between two lessons, at the least.
pub const PAUSE: f32 = 300.0;
/// Seconds after which the next one comes though nothing calls for it.
const LONG: f32 = 720.0;

/// What a player starts with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Start {
    Look,
    Choose,
    Tell,
    Time,
}

impl Start {
    pub const ALL: [Self; 4] = [Self::Look, Self::Choose, Self::Tell, Self::Time];

    pub const fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Look => ("Look round", "drag with the right button, turn the wheel"),
            Self::Choose => ("Choose somebody", "press their slip on the left"),
            Self::Tell => ("Tell them something", "press a thing in the house"),
            Self::Time => ("Let time pass", "Pause, x1, x3 and x10 at the top"),
        }
    }
}

/// What comes later, in the order in which it comes if nothing calls for any of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Lesson {
    /// Wishes and skills.
    Life,
    Build,
    /// Wages, bills and food.
    Purse,
    Street,
    Work,
    Circles,
    /// Couples and children. It has no button of its own.
    Family,
    /// Birthdays and wedding days, which have none either.
    Feasts,
}

impl Lesson {
    pub const ALL: [Self; 8] = [
        Self::Life,
        Self::Build,
        Self::Purse,
        Self::Street,
        Self::Work,
        Self::Circles,
        Self::Family,
        Self::Feasts,
    ];

    /// What it is called, and what the player is told.
    pub const fn words(self) -> (&'static str, [&'static str; 3]) {
        match self {
            Self::Life => (
                "What they want",
                [
                    "Everybody wants something of their own.",
                    "\"Their life\" on somebody's slip says what",
                    "it is, and what brings them closer to it.",
                ],
            ),
            Self::Build => (
                "A better home",
                [
                    "Something here is missing or could be better.",
                    "\"Build\" stops the time: draw walls, choose",
                    "furniture, and press where it is to stand.",
                ],
            ),
            Self::Purse => (
                "The money",
                [
                    "Wages come in, and on Sunday bills are due.",
                    "Press the money at the top to see both, and",
                    "to say how well they eat.",
                ],
            ),
            Self::Street => (
                "The neighbours",
                [
                    "They have neighbours who are glad of company.",
                    "\"Street\" shows who is in: send somebody over,",
                    "or ask somebody for the evening.",
                ],
            ),
            Self::Work => (
                "Getting on at work",
                [
                    "Who comes rested, cheerful and on time gets on.",
                    "\"Work…\" under \"Their life\" changes what",
                    "somebody does, and for how long.",
                ],
            ),
            Self::Circles => (
                "Where they belong",
                [
                    "Some meet once a week: a choir, a garden club.",
                    "\"Circles…\" under \"Their life\" joins one.",
                    "Who never comes is thought less of.",
                ],
            ),
            Self::Family => (
                "Families",
                [
                    "Two who are fond of each other can become a",
                    "couple, marry and have a child. Choose one,",
                    "press the other, and see what they could say.",
                ],
            ),
            Self::Feasts => (
                "A day to celebrate",
                [
                    "Birthdays come round every four weeks. Press",
                    "whose day it is to congratulate. Who cooks",
                    "after five bakes a cake: ask the family over.",
                ],
            ),
        }
    }

    /// What has to be known before.
    const fn after(self) -> Option<Self> {
        match self {
            Self::Work | Self::Circles => Some(Self::Life),
            Self::Feasts => Some(Self::Street),
            _ => None,
        }
    }

    /// Whether something in the home calls for it now.
    fn is_needed(self, sim: &World, home: HouseholdId, lot: LotId) -> bool {
        let any = |test: &dyn Fn(&Person) -> bool| sim.members(home).any(|(_, p)| test(p));
        let felt = |all: &'static [Moment]| {
            any(&|person| person.felt.iter().any(|felt| all.contains(&felt.what)))
        };
        let purse = sim.state.households.get(&home);
        match self {
            Self::Life => felt(&[Moment::Farther, Moment::Stuck, Moment::Fulfilled]),
            Self::Build => {
                !sim.troubles(lot).is_empty()
                    || felt(&[
                        Moment::SleptBadly,
                        Moment::SleptOnFloor,
                        Moment::AteStanding,
                    ])
            }
            Self::Purse => {
                let bills = sim.weekly_bills(home);
                let short = |home: &Household| home.owed > 0 || home.money < bills;
                purse.is_some_and(short) || felt(&[Moment::Paid, Moment::Debts])
            }
            Self::Street => {
                any(&|person| person.needs.of(Need::Company) < LOW)
                    || felt(&[Moment::Alone, Moment::HadGuests, Moment::Overrun])
                    || purse.is_some_and(|home| !home.offers.is_empty())
                    || sim.guests(lot).next().is_some()
            }
            Self::Work => felt(&[Moment::SteppedUp, Moment::SteppedDown, Moment::MissedWork]),
            Self::Circles => {
                any(&|person| person.belongs < 45)
                    || felt(&[Moment::CastOut])
                    || any(&|person| person.is_away() && !person.is_at_work())
            }
            Self::Family => {
                let mut all = sim.members(home);
                all.any(|(id, _)| sim.may_have_child(id).is_ok()) || felt(&[Moment::Family])
            }
            Self::Feasts => sim.has_feast_soon(home),
        }
    }
}

/// How far a player has come.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Guide {
    /// What of the beginning they have not done yet.
    begins: BTreeSet<Start>,
    /// What they have not been shown yet.
    waits: BTreeSet<Lesson>,
    /// Seconds played since the last lesson, or since the beginning.
    since: f32,
    /// What is on the screen now.
    #[serde(skip)]
    shows: Option<Lesson>,
}

impl Guide {
    /// For somebody who has never played.
    pub fn fresh() -> Self {
        Self {
            begins: Start::ALL.into(),
            waits: Lesson::ALL.into(),
            since: 0.0,
            shows: None,
        }
    }

    /// As it was left. Whoever has a home from before knows the game.
    pub fn open(plays: bool) -> Self {
        let kept = store::read(Kept::Guide).and_then(|text| serde_json::from_str(&text).ok());
        kept.unwrap_or_else(|| {
            if plays {
                Self::default()
            } else {
                Self::fresh()
            }
        })
    }

    pub fn keep(&self) {
        let text = serde_json::to_string(self).unwrap_or_default();
        if let Err(why) = store::write(Kept::Guide, &text) {
            crate::log(&format!("tutorial: {why}"));
        }
    }

    pub fn knows(&self, lesson: Lesson) -> bool {
        !self.waits.contains(&lesson)
    }

    /// Whether everything is known.
    pub fn is_over(&self) -> bool {
        self.begins.is_empty() && self.waits.is_empty() && self.shows.is_none()
    }

    /// What of the beginning is still to do; nothing once it is done.
    pub fn begins(&self) -> Option<&BTreeSet<Start>> {
        (!self.begins.is_empty()).then_some(&self.begins)
    }

    pub const fn shows(&self) -> Option<Lesson> {
        self.shows
    }

    pub fn did(&mut self, what: Start) {
        self.begins.remove(&what);
    }

    /// The slip is put away.
    pub fn close(&mut self) {
        if self.shows.take().is_none() {
            self.begins.clear();
        }
    }

    /// The button of a lesson was pressed: they have found it.
    pub fn found(&mut self, lesson: Lesson) {
        if self.shows == Some(lesson) {
            self.shows = None;
        }
    }

    /// Some seconds were played. Returns what the player is shown now, if it is time for something.
    pub fn play(&mut self, seconds: f32, needed: impl Fn(Lesson) -> bool) -> Option<Lesson> {
        if self.waits.is_empty() {
            return None;
        }
        self.since += seconds;
        if self.since < PAUSE {
            return None;
        }
        let ready = |lesson: &&Lesson| lesson.after().is_none_or(|first| self.knows(first));
        let mut all = self.waits.iter().filter(ready);
        let next = if self.since < LONG {
            all.find(|lesson| needed(**lesson))
        } else {
            all.next()
        };
        let next = *next?;
        self.waits.remove(&next);
        self.begins.clear();
        (self.since, self.shows) = (0.0, Some(next));
        Some(next)
    }

    /// The same, asking what goes on in a home.
    pub fn watch(&mut self, seconds: f32, sim: &World, home: HouseholdId) -> Option<Lesson> {
        let lot = sim.home_of(home)?;
        self.play(seconds, |lesson| lesson.is_needed(sim, home, lot))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays on in steps of a second and says after how many something was shown.
    fn wait(guide: &mut Guide, needed: impl Fn(Lesson) -> bool) -> (u32, Lesson) {
        (1..10_000)
            .find_map(|second| Some((second, guide.play(1.0, &needed)?)))
            .expect("something comes")
    }

    #[test]
    fn one_thing_comes_at_a_time_and_never_within_five_minutes() {
        let mut guide = Guide::fresh();
        assert_eq!(guide.begins().map(BTreeSet::len), Some(4));
        assert!(Lesson::ALL.iter().all(|&lesson| !guide.knows(lesson)));
        // Everything is needed at once.
        for shown in 1..=Lesson::ALL.len() {
            let (after, lesson) = wait(&mut guide, |_| true);
            assert_eq!((after as f32, guide.shows()), (PAUSE, Some(lesson)));
            let known = Lesson::ALL.iter().filter(|&&l| guide.knows(l)).count();
            assert_eq!(known, shown);
        }
        guide.close();
        assert!(guide.is_over());
        assert_eq!(guide.play(PAUSE, |_| true), None);
    }

    #[test]
    fn what_is_needed_comes_first_and_the_rest_later() {
        let mut guide = Guide::fresh();
        let street = |lesson| lesson == Lesson::Street;
        assert_eq!(wait(&mut guide, street), (PAUSE as u32, Lesson::Street));
        // Nothing else is called for: it still comes, but later, and in order.
        assert_eq!(wait(&mut guide, street), (LONG as u32, Lesson::Life));
        // Work is on the slip that shows a life, and has to wait for that.
        let mut guide = Guide::fresh();
        let work = |lesson| lesson == Lesson::Work;
        assert_eq!(wait(&mut guide, work), (LONG as u32, Lesson::Life));
        assert_eq!(wait(&mut guide, work), (PAUSE as u32, Lesson::Work));
    }

    #[test]
    fn it_goes_on_where_it_was_left() {
        let mut guide = Guide::fresh();
        guide.did(Start::Look);
        wait(&mut guide, |lesson| lesson == Lesson::Purse);
        guide.close();
        guide.play(100.0, |_| true);
        let text = serde_json::to_string(&guide).unwrap();
        let mut again: Guide = serde_json::from_str(&text).unwrap();
        assert_eq!(again, guide);
        assert_eq!(wait(&mut again, |_| true).0, 200);
    }
}
