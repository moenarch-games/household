//! What somebody does when nobody tells them: everything they could do now is weighed by how much
//! it helps with what they lack, how long it takes to get there and to do, what they are like and
//! the time of day.

use crate::catalogue::{Need, Offer, Service, Skill, Whence};
use crate::errand::{KEEPS, Seats};
use crate::home::{LotId, ThingId, ThingKind};
use crate::person::{HOUR, LOW, MINUTE, Moment, Person, PersonId, SHUNNED, Shun, Trait};
use crate::plan::Reach;
use crate::task::{Activity, Manner, Why};
use crate::wish::Wish;
use crate::world::World;

/// Something one could do, and how much speaks for it.
#[derive(Clone, Copy, Debug)]
struct Idea {
    what: Activity,
    why: Why,
    worth: i32,
}

/// How badly somebody needs something, from 0 to about 220.
fn urgency(person: &Person, need: Need) -> i32 {
    let has = person.needs.of(need);
    // Nobody minds being nearly content, but would rather do something pleasant than nothing.
    let lacks = 100 - has;
    if lacks < 15 {
        return match need {
            Need::Fun | Need::Ease => 5,
            _ => 0,
        };
    }
    lacks * lacks / 100 + (LOW - has).max(0) * 4
}

/// How much a gain is worth for the time it takes, walking included.
fn worth(value: i32, minutes: i32, far: i32) -> i32 {
    value * 100 / (minutes.min(80) + far / 1000 + 18)
}

impl World {
    /// The hours in which somebody sleeps by habit.
    #[must_use]
    pub fn is_bedtime(&self, person: &Person) -> bool {
        let early = person.job.as_ref().is_some_and(|job| job.from < 8 * 60);
        let (from, to) = if person.is(Trait::NightOwl) && !early {
            (24 * 60 + 15, 8 * 60 + 15)
        } else if person.is(Trait::EarlyRiser) || early {
            (21 * 60 + 15, 5 * 60 + 15)
        } else {
            (22 * 60 + 30, 6 * 60 + 30)
        };
        let now = self.minute() as i32;
        now >= from || now < to && now + 24 * 60 >= from
    }

    /// See the module.
    pub(crate) fn choose(&mut self, id: PersonId, person: &Person, home: LotId) -> (Activity, Why) {
        let reach = self.plan(home).reach(person.spot.cell());
        let mut ideas = vec![Idea {
            what: Activity::Linger,
            why: Why::Habit,
            worth: 18,
        }];
        self.think_of_objects(person, home, &reach, &mut ideas);
        self.think_of_food(person, home, &reach, &mut ideas);
        self.think_of_people(id, person, home, &reach, &mut ideas);
        self.think_of_chores(person, home, &reach, &mut ideas);
        let next_door = self.think_of_neighbours(id, person, home).into_iter();
        ideas.extend(next_door.map(|(what, worth)| Idea {
            what,
            why: Why::Needs(Need::Company),
            worth,
        }));
        // Nobody weighs that finely.
        for idea in &mut ideas {
            idea.worth = idea.worth * self.state.chance.between(82, 118) / 100;
        }
        let best = ideas.iter().max_by_key(|idea| idea.worth);
        best.map_or((Activity::Linger, Why::Habit), |idea| (idea.what, idea.why))
    }

    fn think_of_objects(&self, person: &Person, home: LotId, reach: &Reach, ideas: &mut Vec<Idea>) {
        let Some(lot) = self.lot(home) else { return };
        let now = self.state.step;
        let plan = self.plan(home);
        for (object, it, kind) in lot.furniture(self.catalogue()) {
            if person.shuns(Shun::Object(object), now) {
                continue;
            }
            for (index, offer) in kind.offers.iter().enumerate() {
                if offer.verb.is_none() || person.visit.is_some() && !Self::is_for_guests(offer) {
                    continue;
                }
                let Some((value, minutes, need)) = self.gain(person, offer) else {
                    continue;
                };
                let room = plan.room_at(it.cell.tile());
                if offer.private && room.is_some_and(|room| self.is_private(home, room)) {
                    continue;
                }
                let index = index as u8;
                let Some(far) = self.distance(home, object, offer, reach) else {
                    continue;
                };
                let mut idea = worth(value, minutes, far);
                if offer.asleep {
                    let tired = person.needs.of(Need::Sleep);
                    idea = match (self.is_bedtime(person), tired) {
                        (true, 86..) => 0,
                        // A night's sleep is worth more than its first hour.
                        (true, _) => idea * 4 + 500,
                        (false, ..12) => idea * 2,
                        (false, 12..24) => idea * 2 / 3,
                        (false, _) => 0,
                    };
                    // Whoever has a bed does not sleep on the sofa.
                    idea = idea * offer.quality / 100;
                    // One's own bed rather than another's.
                    let used = |(_, other): (PersonId, &Person)| other.bed == Some(object);
                    if person.bed == Some(object) {
                        idea = idea * 5 / 4;
                    } else if self.members(person.household).any(used) {
                        idea = idea * 3 / 4;
                    }
                }
                idea = idea * self.liking(person, offer) / 100;
                ideas.push(Idea {
                    what: Activity::Use {
                        object,
                        offer: index,
                    },
                    why: Why::Needs(need),
                    worth: idea,
                });
            }
        }
    }

    /// What an offer is worth to somebody now, how long they would take it up, and for which need
    /// above all.
    fn gain(&self, person: &Person, offer: &Offer) -> Option<(i32, i32, Need)> {
        let (least, most) = offer.minutes;
        let gives = |need: Need| {
            let by = offer.gives.iter().find(|(n, _)| *n == need);
            by.map_or(
                0,
                |&(_, by)| if by > 0 { by * offer.quality / 100 } else { by },
            )
        };
        let minutes = match offer.until {
            Some(need) if gives(need) > 0 => {
                let lacks = 100 - person.needs.of(need);
                (lacks * 60 / gives(need)).clamp(least, most)
            }
            _ => (least + most) / 2,
        };
        let mut value = 0;
        let mut best: Option<(i32, Need)> = None;
        for &(need, _) in &offer.gives {
            let gain = (gives(need) * minutes / 60).min(100 - person.needs.of(need));
            let by = urgency(person, need) * gain;
            value += by;
            if best.is_none_or(|(b, _)| by > b) {
                best = Some((by, need));
            }
        }
        let (by, need) = best?;
        (by > 0 && value > 0).then_some((value, minutes, need))
    }

    fn distance(
        &self,
        home: LotId,
        object: crate::home::ObjectId,
        offer: &Offer,
        reach: &Reach,
    ) -> Option<i32> {
        let (_, kind) = self.lot(home)?.object(self.catalogue(), object)?;
        let nearest = |places: &[u8]| {
            let free = places
                .iter()
                .filter(|&&place| self.is_place_free(home, object, place));
            free.flat_map(|&place| {
                self.reaching(home, &crate::task::Spotted::Place { object, place })
            })
            .filter_map(|cell| reach.to(cell))
            .min()
        };
        let all: Vec<u8> = (0..kind.shape.places.len() as u8).collect();
        match offer.from {
            Whence::Here => nearest(&offer.places),
            Whence::Facing => self
                .best_seat(home, Seats::Facing(object), reach, None)
                .map(|(.., far)| far)
                // On one's feet it is only half the fun.
                .or_else(|| nearest(&all).map(|far| far * 2 + 20_000)),
            Whence::Seat => nearest(&all),
        }
    }

    /// How much somebody of this kind likes to do that, in percent.
    fn liking(&self, person: &Person, offer: &Offer) -> i32 {
        let mut percent = 100;
        let bookish = offer.service == Some(Service::Books);
        let creative = offer.skill == Some(Skill::Painting);
        for one in &person.traits {
            percent = percent
                * match one {
                    Trait::Bookish if bookish => 180,
                    Trait::Creative if creative => 200,
                    Trait::Restless if offer.service == Some(Service::Seat) => 60,
                    Trait::Restless if creative => 120,
                    Trait::Tidy if offer.service == Some(Service::Wash) => 125,
                    Trait::Bookish if offer.service == Some(Service::Show) => 60,
                    _ => 100,
                }
                / 100;
        }
        // One paints for the home when one wants to have one's pictures there.
        let shows = person.wish.is_some_and(|wished| match wished.what {
            Wish::Show => true,
            // Something to give away has to be there first.
            Wish::Hung => self.shown_by_name(person) < 2,
            _ => false,
        });
        let good = person.skill(Skill::Painting) >= 45;
        if offer.keeps != (shows && good) && offer.earns.is_some() {
            return 0;
        }
        if let Some(skill) = offer.skill
            && self.strives_for(person, skill)
        {
            let today = self.day() as u32;
            let practice = person.skills.get(&skill);
            // Whoever has done enough of it today does something else.
            percent = if practice.is_some_and(|practice| practice.is_tired(today)) {
                percent * 3 / 4
            } else {
                percent * 3 / 2
            };
        }
        if creative && !person.is(Trait::Creative) {
            percent = percent * (55 + person.skill(Skill::Painting) / 2) / 100;
        }
        percent
    }

    fn think_of_food(&self, person: &Person, home: LotId, reach: &Reach, ideas: &mut Vec<Idea>) {
        let Some(lot) = self.lot(home) else { return };
        let now = self.state.step;
        let hunger = urgency(person, Need::Food);
        let lacks = 100 - person.needs.of(Need::Food);
        let mut taste = if person.is(Trait::Gourmand) { 135 } else { 100 };
        if matches!(self.minute() / 60, 7..=8 | 12..=13 | 18..=20) {
            taste = taste * 13 / 10;
        }
        let why = Why::Needs(Need::Food);
        let waits = self.waits_for_guests(person, home);
        let mut meals = 0;
        for (&id, thing) in &lot.things {
            let ThingKind::Meal {
                portions,
                quality,
                since,
                ..
            } = thing.kind
            else {
                continue;
            };
            if portions == 0 || now > since + KEEPS {
                continue;
            }
            meals += i32::from(portions);
            let Some(spot) = lot.thing_spot(self.catalogue(), thing) else {
                continue;
            };
            if lacks < 24 || waits || person.shuns(Shun::Thing(id), now) {
                continue;
            }
            let near = (-2..=2).flat_map(|y| (-2..=2).map(move |x| spot.cell().offset(x, y)));
            let Some(far) = near.filter_map(|cell| reach.to(cell)).min() else {
                continue;
            };
            let value = hunger * lacks.min(80) * (60 + i32::from(quality) / 2) / 100;
            ideas.push(Idea {
                what: Activity::Eat { meal: id },
                why,
                worth: worth(value, 24, far) * taste / 100,
            });
        }
        let cooking = self.others(home).any(|(_, other)| {
            let mut queue = other.queue.iter();
            queue.any(|task| matches!(task.what, Activity::Cook { .. }))
        });
        // The host's kitchen is the host's.
        if person.visit.is_some() {
            return;
        }
        let store = self.serving(home, Service::ColdStore, None, reach);
        let company = self.to_feed(person.household, home);
        if (meals == 0 || meals < company)
            && !cooking
            && (lacks > 25 || company > 0)
            && !person.shuns(Shun::Service(Service::Hob), now)
            && let (Ok((.., far)), Ok(_)) = (&store, self.serving(home, Service::Hob, None, reach))
        {
            // It feeds the others too.
            let others = self
                .others(home)
                .filter(|(id, p)| p.household == person.household && person.liking(*id) > SHUNNED);
            let others: i32 = others.map(|(_, p)| urgency(p, Need::Food) * 25).sum();
            let mut value = hunger * lacks.min(80) + others + 2600 * company.min(2);
            if self.strives_for(person, Skill::Cooking) {
                value = value * 13 / 10;
            }
            ideas.push(Idea {
                what: Activity::Cook { hob: None },
                why,
                worth: worth(value, 62, *far) * taste / 100,
            });
        }
        if lacks > 45
            && !person.shuns(Shun::Service(Service::ColdStore), now)
            && let Ok((.., far)) = store
        {
            // Whoever can have a meal soon does not spoil it.
            let soon = if meals > 0 || cooking { 25 } else { 50 };
            ideas.push(Idea {
                what: Activity::Snack { store: None },
                why,
                worth: worth(hunger * 28, 12, far) * soon / 100,
            });
        }
    }

    fn think_of_people(
        &self,
        id: PersonId,
        person: &Person,
        home: LotId,
        reach: &Reach,
        ideas: &mut Vec<Idea>,
    ) {
        let now = self.state.step;
        let mut wants = urgency(person, Need::Company);
        if person.is(Trait::Sociable) {
            // They look for others before they miss them, but not all day.
            let soon = person.needs.of(Need::Company) < 92;
            wants = wants * 3 / 2 + if soon { 6 } else { 0 };
        }
        for (with, other) in self.others(home) {
            if person.shuns(Shun::Person(with), now)
                || !self.is_open_to_talk(home, other)
                || other.heeds.is_some_and(|by| by != id)
                // Whoever drops with tiredness or hunger is left alone.
                || other.needs.worst().1 < LOW / 2
            {
                continue;
            }
            let Some(far) = reach.to(other.spot.cell()) else {
                continue;
            };
            let liking = person.liking(with);
            let cross = person
                .felt
                .iter()
                .any(|f| f.what == Moment::BadTalk && f.with == Some(with));
            let manner = if liking < -25 && person.mood() < 55 || cross && person.mood() < 35 {
                Manner::Quarrel
            } else if other.mood() < 42 || cross {
                Manner::Listen
            } else if person.mood() > 62
                && !person.is(Trait::Reserved)
                && self.state.step.is_multiple_of(2)
            {
                Manner::Joke
            } else {
                Manner::Chat
            };
            let mut value = wants * 26 * (120 + liking) / 120;
            if person
                .wish
                .is_some_and(|wished| wished.what == Wish::Friend(with))
            {
                value = value * 3 / 2 + 300;
            }
            // One has those one lives with every day.
            if other.household != person.household {
                value = value * 3 / 2;
            }
            // Whoever knows more shows them, if they get on.
            let wanted = self
                .lesson(other, person)
                .is_some_and(|skill| self.strives_for(person, skill));
            let manner = if wanted && other.would_help(id) && self.state.step.is_multiple_of(3) {
                Manner::Learn
            } else {
                manner
            };
            ideas.push(Idea {
                what: Activity::Talk { with, manner },
                why: Why::Needs(Need::Company),
                worth: worth(value, 25, far),
            });
        }
    }

    fn think_of_chores(&self, person: &Person, home: LotId, reach: &Reach, ideas: &mut Vec<Idea>) {
        let Some(lot) = self.lot(home) else { return };
        let now = self.state.step;
        let mut dirt = 0;
        let mut first: Option<(i32, ThingId)> = None;
        for (&id, thing) in &lot.things {
            let ThingKind::Dirty { pieces, .. } = thing.kind else {
                continue;
            };
            let Some(spot) = lot.thing_spot(self.catalogue(), thing) else {
                continue;
            };
            dirt += i32::from(pieces);
            let near = (-2..=2).flat_map(|y| (-2..=2).map(move |x| spot.cell().offset(x, y)));
            let far = near.filter_map(|cell| reach.to(cell)).min();
            if let Some(far) = far
                && !person.shuns(Shun::Thing(id), now)
                && first.is_none_or(|first| (far, id) < first)
            {
                first = Some((far, id));
            }
        }
        let Some((_, thing)) = first else { return };
        // A guest leaves the dishes, unless they cannot.
        if person.visit.is_some() && !person.is(Trait::Tidy) {
            return;
        }
        let somebody = self.others(home).any(|(_, other)| {
            matches!(
                other.queue.first().map(|t| t.what),
                Some(Activity::Clear { .. })
            )
        });
        if somebody || self.serving(home, Service::WashUp, None, reach).is_err() {
            return;
        }
        let tidy = if person.is(Trait::Tidy) {
            240
        } else if person.is(Trait::Careless) {
            35
        } else {
            100
        };
        ideas.push(Idea {
            what: Activity::Clear { thing },
            why: Why::Chore,
            worth: (90 + 70 * dirt.min(8)) * tidy / 100,
        });
    }
}

/// Steps until an hour of the day, for tests and tools.
#[must_use]
pub const fn until_hour(step: u64, hour: u64) -> u64 {
    let day = 24 * HOUR;
    let to = hour * 60 * MINUTE;
    (to + day - step % day) % day
}
