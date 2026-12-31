//! What somebody wants for themselves: a place among others, and to be recognized there. Work and
//! skill are ways to it and never the wish itself. It takes weeks, asks for time, money, room or
//! the others, and what one of them wants stands in the way of what another does.

use crate::catalogue::Skill;
use crate::circle::Circle;
use crate::family::Kin;
use crate::home::{HouseholdId, ObjectId};
use crate::music::PLEASES;
use crate::person::{DAY, HOUR, Moment, Person, PersonId, Trait};
use crate::world::{Event, World};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Wish {
    /// To be one of them.
    Belong(Circle),
    /// To be well thought of outside their own home.
    Regard,
    /// A room of their own to sleep in, and a pleasant one.
    Room,
    /// To have good things around them that they made themselves: pictures, stools, shelves.
    Show,
    /// Good dinners with everybody at the table.
    Table,
    /// To be close to somebody, here or in another home.
    Friend(PersonId),
    /// Good dinners at home with somebody from another.
    Guests,
    /// To have good things of theirs in other homes.
    Hung,
    /// To found a family: somebody to share their life with, and a child.
    Family,
    /// To play well for somebody who sits down to listen.
    Audience,
}

/// A wish and how far it has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wished {
    pub what: Wish,
    pub since: u64,
    /// Dinners so far, and the day of the last.
    pub count: u8,
    pub last: u32,
    /// The farthest it has come, in percent, and the step it last came farther.
    pub best: i16,
    pub moved: u64,
}

/// A wish that came true, and the day.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Met {
    pub what: Wish,
    pub day: u32,
}

pub const DINNERS: u8 = 8;
pub const PICTURES: i32 = 5;
/// Dinners with guests, things in other homes, and days on which they were listened to.
pub const EVENINGS: u8 = 4;
pub const ABROAD: i32 = 3;
pub const CONCERTS: u8 = 6;
/// The standing of somebody who is one of a circle, and with how many neighbours, and how, one is
/// well thought of.
pub const ONE_OF_THEM: i32 = 35;
pub const NEIGHBOURS: i32 = 4;
pub const WELL: i32 = 35;
/// How good a dinner or something made has to be.
pub const GOOD: i16 = 60;
/// How charming a room of one's own is to be.
pub const CHARM: i32 = 12;
/// How close friends are.
pub const CLOSE: i32 = 70;
/// Days without getting anywhere until it hurts, and until it is given up.
const STUCK: u64 = 6;
const GIVES_UP: u64 = 24;
/// Wishes that are remembered.
pub const REMEMBERED: usize = 24;

impl Wished {
    #[must_use]
    pub fn new(what: Wish, now: u64) -> Self {
        Self {
            what,
            since: now,
            count: 0,
            last: u32::MAX,
            best: 0,
            moved: now,
        }
    }
}

impl World {
    /// How far somebody's wish has come and how far it has to: in standing, pictures, dinners and
    /// the like.
    #[must_use]
    pub fn progress(&self, id: PersonId, person: &Person, wished: &Wished) -> (i32, i32) {
        match wished.what {
            Wish::Belong(circle) => {
                let member = person.circles.contains(&circle);
                let standing = self.standing(id, circle).filter(|_| member);
                (
                    standing.unwrap_or(0).clamp(0, ONE_OF_THEM) + i32::from(member),
                    ONE_OF_THEM + 1,
                )
            }
            Wish::Regard => {
                let all = self.state.people.values();
                let well = all.filter(|other| {
                    other.household != person.household && other.liking(id) >= WELL
                });
                ((well.count() as i32).min(NEIGHBOURS), NEIGHBOURS)
            }
            Wish::Room => {
                let own = self.own_room(id, person);
                own.map_or((0, 10), |charm| (5 + charm.min(CHARM) * 5 / CHARM, 10))
            }
            Wish::Show => (self.shown(id, person).min(PICTURES), PICTURES),
            Wish::Family => {
                let has = match person.partner() {
                    _ if person.has_child() => 3,
                    Some((_, Kin::Spouse)) => 2,
                    Some(_) => 1,
                    None => 0,
                };
                (has, 3)
            }
            Wish::Table => (i32::from(wished.count), i32::from(DINNERS)),
            Wish::Guests => (i32::from(wished.count), i32::from(EVENINGS)),
            Wish::Audience => {
                // Until they play well enough that is what counts.
                let skill = person.skill(Skill::Music).min(PLEASES) / 4;
                let heard = 10 * i32::from(wished.count);
                (skill + heard, PLEASES / 4 + 10 * i32::from(CONCERTS))
            }
            Wish::Hung => (
                self.hung_elsewhere(id, person.household).min(ABROAD),
                ABROAD,
            ),
            Wish::Friend(other) => {
                let back = self.person(other).map_or(0, |other| other.liking(id));
                (person.liking(other).min(back).clamp(0, CLOSE), CLOSE)
            }
        }
    }

    /// The charm of the closed room somebody sleeps in, if nobody else does.
    fn own_room(&self, id: PersonId, person: &Person) -> Option<i32> {
        let home = self.home_of(person.household)?;
        let (lot, plan) = (self.lot(home)?, self.plan(home));
        let room_of = |bed: ObjectId| plan.room_at(lot.objects.get(&bed)?.cell.tile());
        let room = room_of(person.bed?)?;
        let theirs = self
            .members(person.household)
            .filter(|(other, _)| *other != id)
            .all(|(_, other)| other.bed.and_then(room_of) != Some(room));
        (theirs && !plan.rooms[room].outdoors).then_some(plan.rooms[room].charm)
    }

    /// What somebody makes best with their hands.
    #[must_use]
    pub fn craft(&self, person: &Person) -> Skill {
        if person.skill(Skill::Woodwork) > person.skill(Skill::Painting) {
            Skill::Woodwork
        } else {
            Skill::Painting
        }
    }

    /// Whether somebody's home has anything to practise something with.
    fn has_means(&self, person: &Person, skill: Skill) -> bool {
        let lot = self.home_of(person.household).and_then(|lot| self.lot(lot));
        lot.is_some_and(|lot| {
            let mut all = lot.furniture(self.catalogue());
            all.any(|(_, _, kind)| kind.offers.iter().any(|offer| offer.skill == Some(skill)))
        })
    }

    /// Good things of somebody's own making in their home.
    fn shown(&self, id: PersonId, person: &Person) -> i32 {
        let lot = self.home_of(person.household).and_then(|lot| self.lot(lot));
        let objects = lot.into_iter().flat_map(|lot| lot.objects.values());
        let theirs = objects.filter_map(|object| object.made.as_ref());
        theirs
            .filter(|made| made.by == id && made.quality >= GOOD)
            .count() as i32
    }

    /// Good things at home that carry their name, for whoever does not know their number.
    pub(crate) fn shown_by_name(&self, person: &Person) -> i32 {
        let lot = self.home_of(person.household).and_then(|lot| self.lot(lot));
        let objects = lot.into_iter().flat_map(|lot| lot.objects.values());
        let theirs = objects.filter_map(|object| object.made.as_ref());
        theirs
            .filter(|made| made.name == person.name && made.quality >= GOOD)
            .count() as i32
    }

    /// The skill somebody wants or needs to have more of.
    #[must_use]
    pub fn strives_for(&self, person: &Person, skill: Skill) -> bool {
        let wish = person.wish.is_some_and(|wished| match wished.what {
            Wish::Show | Wish::Hung => skill == self.craft(person),
            Wish::Audience => skill == Skill::Music,
            Wish::Table | Wish::Guests => skill == Skill::Cooking && person.skill(skill) < 60,
            // A choir thinks better of who can sing.
            Wish::Belong(circle) => circle.teaches() == Some(skill),
            Wish::Room | Wish::Friend(_) | Wish::Regard | Wish::Family => false,
        });
        let work = person.job.as_ref().is_some_and(|job| {
            job.line.skill() == Some(skill) && person.skill(skill) < job.line.asks(job.grade) + 5
        });
        wish || work
    }

    /// Once an hour: has somebody come farther with what they want?
    pub(crate) fn look_at_wish(&mut self, id: PersonId, person: &mut Person) {
        let now = self.state.step;
        let Some(mut wished) = person.wish else {
            person.wish = self
                .next_wish(id, person)
                .map(|what| Wished::new(what, now));
            return;
        };
        let (has, of) = self.progress(id, person, &wished);
        let percent = (has * 100 / of.max(1)).clamp(0, 100) as i16;
        if has >= of {
            person.wish = None;
            if person.met.len() >= REMEMBERED {
                person.met.remove(0);
            }
            person.met.push(Met {
                what: wished.what,
                day: (now / DAY) as u32,
            });
            person.felt.retain(|felt| felt.what != Moment::Stuck);
            person.feel(Moment::Fulfilled, None, now);
            // Whoever is fond of them is glad with them.
            for other in self.state.people.values_mut() {
                if other.liking(id) >= 40 {
                    other.feel(Moment::GladFor, Some(id), now);
                }
            }
            self.tell(Event::Fulfilled {
                person: id,
                wish: wished.what,
            });
            return;
        }
        if percent >= wished.best + 3 {
            // The first look only finds out where they stand.
            if wished.since != wished.moved || wished.best > 0 {
                person.felt.retain(|felt| felt.what != Moment::Stuck);
                person.feel(Moment::Farther, None, now);
            }
            (wished.best, wished.moved) = (percent, now);
        } else if now >= wished.moved + GIVES_UP * DAY {
            person.wish = None;
            self.tell(Event::GaveUpWish {
                person: id,
                wish: wished.what,
            });
            return;
        } else if now >= wished.moved + STUCK * DAY && (now / HOUR).is_multiple_of(24) {
            person.feel(Moment::Stuck, None, now);
        }
        person.wish = Some(wished);
    }

    /// What somebody comes to want, by what they are like and what they lack.
    fn next_wish(&mut self, id: PersonId, person: &Person) -> Option<Wish> {
        let mut all: Vec<(Wish, i32)> = Vec::new();
        let is = |one: Trait, weight: i32| if person.is(one) { weight } else { 0 };
        for circle in Circle::ALL {
            // Of where they are already, or of where they would fit in.
            let member = person.circles.contains(&circle);
            let standing = self.standing(id, circle).unwrap_or(0);
            if standing < ONE_OF_THEM && (member || circle.suits(person)) {
                let weight = if member { 3 } else { 1 };
                all.push((Wish::Belong(circle), weight + is(Trait::Sociable, 2)));
            }
        }
        let others: Vec<PersonId> = (self.members(person.household))
            .filter(|(other, _)| *other != id)
            .map(|(other, _)| other)
            .collect();
        if !others.is_empty() {
            let own = self.own_room(id, person).is_some_and(|c| c >= CHARM);
            if !own {
                all.push((Wish::Room, 2 + is(Trait::Reserved, 4)));
            }
            let weight = 1 + is(Trait::Gourmand, 3) + is(Trait::Sociable, 3);
            all.push((Wish::Table, weight));
            for other in others {
                if (-60..CLOSE - 25).contains(&person.liking(other)) {
                    all.push((Wish::Friend(other), 1 + is(Trait::Sociable, 3)));
                }
            }
        }
        let craft = self.craft(person);
        let makes = self.has_means(person, craft);
        if makes && self.shown(id, person) < PICTURES {
            let weight = is(Trait::Creative, 5) + person.skill(craft) / 25;
            all.push((Wish::Show, weight));
        }
        if self.has_means(person, Skill::Music) && self.state.people.len() > 1 {
            let weight = is(Trait::Sociable, 2) + person.skill(Skill::Music) / 12;
            all.push((Wish::Audience, weight));
        }
        // Some wishes need somebody next door.
        let near: Vec<(PersonId, i32)> = (self.state.people.iter())
            .filter(|(_, other)| other.household != person.household)
            .map(|(&other, _)| (other, person.liking(other)))
            .collect();
        if near.len() >= NEIGHBOURS as usize {
            all.push((
                Wish::Regard,
                3 + is(Trait::Tidy, 2) + is(Trait::Creative, 1),
            ));
        }
        if !near.is_empty() {
            let weight = 2 + is(Trait::Gourmand, 2) + is(Trait::Sociable, 3);
            all.push((Wish::Guests, (weight - is(Trait::Reserved, 2)).max(0)));
            let known = |id| person.feelings.get(&id).is_some_and(|f| f.known >= 6);
            let best = near
                .iter()
                .filter(|&&(id, liking)| known(id) && (0..CLOSE - 20).contains(&liking));
            if let Some(&(other, _)) = best.max_by_key(|&&(id, liking)| (liking, id)) {
                all.push((Wish::Friend(other), 2 + is(Trait::Sociable, 3)));
            }
            if makes && self.hung_elsewhere(id, person.household) < ABROAD {
                let weight = is(Trait::Creative, 3) + person.skill(craft) / 20;
                all.push((Wish::Hung, weight));
            }
        }
        if !person.is_child() && !person.has_child() {
            let one = (id, person);
            let mut all_others = self.state.people.iter();
            let has_hope = person.partner().is_some()
                || all_others.any(|(&with, other)| self.could_pair(one, (with, other)));
            if has_hope {
                all.push((Wish::Family, 4 + is(Trait::Sociable, 1)));
            }
        }
        // A child does not wish for what they could not get.
        if person.is_child() {
            let theirs = |wish: &Wish| {
                matches!(
                    wish,
                    Wish::Belong(_) | Wish::Friend(_) | Wish::Table | Wish::Room
                )
            };
            all.retain(|(wish, _)| theirs(wish));
        }
        // Nobody wants the same twice running.
        let before = person
            .met
            .last()
            .map(|met| std::mem::discriminant(&met.what));
        all.retain(|(wish, _)| before != Some(std::mem::discriminant(wish)));
        let sum: i32 = all.iter().map(|&(_, weight)| weight).sum();
        let mut drawn = self.state.chance.below(sum);
        all.into_iter().find_map(|(wish, weight)| {
            drawn -= weight;
            (drawn < 0).then_some(wish)
        })
    }

    /// Everybody of a household has sat down to the same meal: those who wished for that count it.
    pub(crate) fn dine(&mut self, household: HouseholdId, eater: &mut Person, quality: i16) {
        let (now, day) = (self.state.step, self.day() as u32);
        let note = |person: &mut Person| {
            person.feel(Moment::AteTogether, None, now);
            if let Some(wished) = &mut person.wish
                && wished.what == Wish::Table
                && wished.last != day
                && quality >= GOOD
            {
                (wished.count, wished.last) = (wished.count + 1, day);
            }
        };
        note(eater);
        for person in self.state.people.values_mut() {
            if person.household == household {
                note(person);
            }
        }
    }
}
