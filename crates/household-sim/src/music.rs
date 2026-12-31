//! What people do with each other without talking: a game for two, two instruments in one room, and
//! music that whoever is there hears, likes or puts up with.

use crate::catalogue::{Need, Offer};
use crate::errand::{Next, Seats};
use crate::home::{LotId, ObjectId};
use crate::person::{Deed, MINUTE, Moment, PER_STEP, Person, PersonId, SHUNNED};
use crate::task::{Activity, Errand, Setback, Spotted, Task, Why};
use crate::wish::Wish;
use crate::world::World;

/// From this skill on one is listened to, and from that on it is a pleasure.
pub const HEARABLE: i32 = 20;
pub const PLEASES: i32 = 40;
/// Below this it is hard on whoever else is in the room.
const GRATES: i32 = 12;

/// What an hour of it does for the joy of whoever listens, in percent.
fn joy(skill: i32) -> i32 {
    ((skill - HEARABLE + 4) * 5 / 4).clamp(-16, 60)
}

impl World {
    /// How well somebody plays, if that is what they do now.
    #[must_use]
    pub fn plays(&self, lot: LotId, person: &Person) -> Option<i32> {
        let errand = person.queue.first().and_then(Task::acting)?;
        let (_, offer) = self.offer(lot, errand.offer)?;
        let skill = offer.skill.map_or(50, |skill| person.skill(skill));
        offer.heard.then_some(skill)
    }

    /// Whether somebody is in another's room and awake.
    fn is_with(&self, home: LotId, person: &Person, other: &Person) -> bool {
        let plan = self.plan(home);
        plan.room(other.spot) == plan.room(person.spot) && !self.is_asleep(other)
    }

    /// Who does something with somebody who is at an object: at the same one, or playing in the
    /// same room.
    pub(crate) fn joins(&self, home: LotId, object: ObjectId, offer: &Offer) -> Option<PersonId> {
        if offer.together.is_empty() {
            return None;
        }
        let plan = self.plan(home);
        let room = plan.room_at(self.lot(home)?.objects.get(&object)?.cell.tile());
        let mut others = self.others(home);
        let found = others.find(|(_, other)| {
            let errand = other.queue.first().and_then(Task::acting);
            let Some((at, by)) = errand.and_then(|errand| errand.offer) else {
                return false;
            };
            let same = at == object
                && (self.offer(home, Some((at, by)))).is_some_and(|(_, by)| by == offer);
            let heard = offer.heard && plan.room(other.spot) == room;
            same || heard && self.plays(home, other).is_some()
        });
        found.map(|(id, _)| id)
    }

    /// A step of hearing somebody play, for whoever is in the room. Who sits down to listen has
    /// more of it.
    pub(crate) fn hear(&self, person: &mut Person, home: LotId) {
        if self.is_asleep(person) {
            return;
        }
        let playing = self.others(home).filter_map(|(id, other)| {
            let skill = self.plays(home, other)?;
            self.is_with(home, person, other).then_some((skill, id))
        });
        let Some((skill, by)) = playing.max() else {
            return;
        };
        let listens = person.queue.first().is_some_and(|task| {
            task.what == Activity::Listen { to: by } && task.acting().is_some()
        });
        let share = if listens { 2 } else { 1 };
        person
            .needs
            .add(Need::Fun, joy(skill) * share * PER_STEP / 2);
        if skill >= HEARABLE {
            person.needs.add(Need::Company, 10 * share * PER_STEP);
        }
    }

    /// Going to where somebody plays, and staying for as long as they do.
    pub(crate) fn next_listen(&self, person: &Person, home: LotId, to: PersonId) -> Next {
        let player = self.person(to).filter(|other| other.lot() == Some(home));
        let Some(player) = player.filter(|other| self.plays(home, other).is_some()) else {
            return Next::Fail(Setback::NotNow);
        };
        let reach = self.plan(home).reach(person.spot.cell());
        let seat = self.best_seat(home, Seats::Within(player.spot), &reach, Some(player.spot));
        let (at, movement) = seat.map_or(
            (Spotted::By(to), crate::catalogue::Movement::StandWatch),
            |(object, place, _)| {
                let at = Spotted::Place { object, place };
                (at, crate::catalogue::Movement::SitWatch)
            },
        );
        Next::Do(Errand {
            at,
            offer: None,
            movement,
            prop: None,
            steps: (5 * MINUTE as u32, 90 * MINUTE as u32),
        })
    }

    /// Whether whoever listens has heard enough.
    pub(crate) fn has_heard(&self, person: &Person, home: LotId, to: PersonId, done: u32) -> bool {
        let player = self.person(to).filter(|other| other.lot() == Some(home));
        let plays = player.is_some_and(|other| {
            self.plays(home, other).is_some() && self.is_with(home, person, other)
        });
        !plays || person.needs.of(Need::Fun) >= 99 && u64::from(done) >= 20 * MINUTE
    }

    /// What is worth listening to, for somebody who looks for something to do.
    pub(crate) fn think_of_music(&self, person: &Person, home: LotId) -> Vec<(PersonId, i32)> {
        let all = self.others(home).filter_map(|(id, other)| {
            let skill = self.plays(home, other).filter(|&skill| skill >= HEARABLE)?;
            let liking = person.liking(id);
            (liking > SHUNNED).then_some((id, joy(skill) * (120 + liking) / 120))
        });
        all.collect()
    }

    /// Somebody has begun to play: whoever only whiles their time away may leave it for that, the
    /// rather the better it sounds.
    pub(crate) fn draw_listeners(&mut self, id: PersonId, person: &Person, home: LotId) {
        let playing = person.queue.first().and_then(Task::acting);
        let offer = playing.and_then(|errand| self.offer(home, errand.offer));
        let Some((_, offer)) = offer.filter(|(_, offer)| offer.heard) else {
            return;
        };
        let skill = offer.skill.map_or(50, |skill| person.skill(skill));
        if skill < HEARABLE {
            return;
        }
        let is_idle = |other: &Person| {
            let task = other.queue.first();
            task.is_none_or(|task| {
                let own = task.by.is_none() && matches!(task.why, Why::Needs(_) | Why::Habit);
                own && match task.what {
                    Activity::Linger => true,
                    Activity::Use { object, offer } => {
                        // Whoever makes something, or plays themselves, goes on with it.
                        let offer = self.offer(home, Some((object, offer)));
                        offer.is_some_and(|(_, offer)| {
                            let fun = |&(need, by): &(Need, i32)| need == Need::Fun && by > 0;
                            offer.gives.iter().any(fun)
                                && offer.earns.is_none()
                                && offer.tends.is_none()
                                && !offer.heard
                                && !offer.private
                        })
                    }
                    _ => false,
                }
            })
        };
        let near: Vec<PersonId> = (self.others(home))
            .filter(|(_, other)| {
                !self.is_asleep(other)
                    && other.heeds.is_none()
                    && other.needs.of(Need::Fun) < 97
                    && other.liking(id) > -10
                    && is_idle(other)
            })
            .map(|(other, _)| other)
            .collect();
        for other in near {
            if !self.state.chance.percent((15 + skill * 3 / 4).min(80)) {
                continue;
            }
            if let Some(mut listener) = self.state.people.remove(&other) {
                self.stop(other, &mut listener);
                if !listener.queue.is_empty() {
                    listener.queue.remove(0);
                }
                let (what, why) = (Activity::Listen { to: id }, Why::Needs(Need::Fun));
                let task = listener.task(what, why, None, self.state.step);
                listener.queue.insert(0, task);
                self.state.people.insert(other, listener);
            }
        }
    }

    /// Somebody has played to the end: what the others make of it, and what they make of the others.
    pub(crate) fn applaud(&mut self, id: PersonId, person: &mut Person, home: LotId, skill: i32) {
        let (step, day) = (self.state.step, self.day() as u32);
        let with: Vec<PersonId> = (self.others(home))
            .filter(|(_, other)| self.is_with(home, person, other))
            .map(|(other, _)| other)
            .collect();
        let mut audience = 0;
        for other in with {
            let Some(other) = self.state.people.get_mut(&other) else {
                continue;
            };
            let listens = other
                .queue
                .first()
                .is_some_and(|task| task.what == Activity::Listen { to: id });
            if skill >= PLEASES {
                other.remember(id, if listens { 2 } else { 1 }, Deed::PlayedWell);
                other.sees(1);
            } else if skill < GRATES && !listens {
                other.remember(id, -1, Deed::PlayedBadly);
            }
            audience += i32::from(listens);
        }
        if audience == 0 {
            return;
        }
        person.feel(Moment::Heard, None, step);
        if let Some(wished) = &mut person.wish
            && wished.what == Wish::Audience
            && wished.last != day
            && skill >= PLEASES
        {
            (wished.count, wished.last) = (wished.count + 1, day);
        }
    }

    /// Two have done something together that is meant for more than one.
    pub(crate) fn part_as_players(&mut self, id: PersonId, person: &mut Person, with: PersonId) {
        let (day, now) = (self.day(), self.state.step);
        person.like(with, 0, 3);
        person.remember(with, 1, Deed::PlayedTogether);
        person.had_time_for(with, day, now);
        if let Some(other) = self.state.people.get_mut(&with) {
            other.like(id, 0, 3);
            other.remember(id, 1, Deed::PlayedTogether);
            other.had_time_for(id, day, now);
        }
    }
}
