//! Between homes. Whoever likes company goes next door, whoever lives there lets them in or does
//! not, and both keep something of it: company, a dinner, something learned, and who has had whom
//! in how often. A guest may use and talk, not take, sleep or build ([`World::can`]).
//!
//! A household answers for its own people only: whoever is asked over decides for themselves, and
//! nothing here cares whether a player looks after them.

use crate::catalogue::{Need, Offer, Service};
use crate::evening::THANKS;
use crate::home::{HouseholdId, LotId, ThingId, ThingKind};
use crate::person::{
    DAY, Deed, Felt, HELPS, HOUR, LOW, MINUTE, Moment, Person, PersonId, Shun, Trait, Whereabouts,
};
use crate::task::{Activity, Task, Why};
use crate::wish::{CLOSE, GOOD, Wish};
use crate::world::{Event, Refusal, World};
use serde::{Deserialize, Serialize};

/// Whom a household lets in unasked.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum Welcome {
    #[default]
    Anybody,
    /// Only whom somebody at home likes.
    Friends,
    Nobody,
}

impl Welcome {
    pub const ALL: [Self; 3] = [Self::Anybody, Self::Friends, Self::Nobody];
}

/// Somebody is at another household's home.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Visit {
    pub host: HouseholdId,
    pub since: u64,
    /// When they mean to go.
    pub until: u64,
    /// Who asked them, or opened the door.
    pub with: PersonId,
    pub asked: bool,
    /// The best they were given to eat; nothing if they were not.
    pub fed: i16,
    /// Good talks less bad ones.
    pub talks: i8,
    /// Pleasant rooms less untidy ones.
    pub seen: i8,
}

/// An evening somebody has said they will come to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    pub host: HouseholdId,
    pub by: PersonId,
    pub at: u64,
}

/// Why nobody let somebody in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Closed {
    NobodyIn,
    /// It is too early or too late.
    Hour,
    /// This household lets nobody like them in unasked.
    Door,
    /// They have come often and never asked anybody back.
    TooOften,
    Disliked,
    Full,
}

/// When whoever is asked over comes, in minutes of the day.
pub const EVENING: u64 = 18 * 60 + 30;
/// Until when one can still ask for the same evening.
const LATEST: u64 = 17 * 60;
/// How many guests a home takes at a time.
pub const GUESTS: usize = 4;
/// What a household can owe another before it is ashamed to come again, or is not let in.
pub const ENOUGH: i32 = 8;
/// How much each day without a relative speaks for going to see them.
const LONGING: i32 = 200;
/// The most a household remembers of what another did for it.
const MOST: i16 = 24;
/// What a guest's helping costs more than one's own, times over: there is something to drink too.
pub const GUEST_SHARE: i32 = 2;

impl World {
    /// What goes on between homes at every full hour.
    pub(crate) fn hour_of_street(&mut self) {
        match self.state.step / HOUR % 24 {
            9 => self.forget_favours(),
            10 => self.ask_by_themselves(),
            11 => self.furnish_by_themselves(),
            12 => self.join_by_themselves(),
            _ => {}
        }
        self.hour_of_things();
    }

    // ---- who and where ----

    /// Whether a player who is here looks after a household. If not, it sees to itself.
    #[must_use]
    pub fn is_played(&self, household: HouseholdId) -> bool {
        let mut seats = self.state.players.values();
        seats.any(|seat| seat.here && seat.household == household)
    }

    /// What one household owes another for dinners and gifts; below nothing, it is owed.
    #[must_use]
    pub fn owes(&self, one: HouseholdId, other: HouseholdId) -> i32 {
        let had = |one, other| {
            let home = self.state.households.get(&one);
            home.and_then(|home| home.favours.get(&other))
                .map_or(0, |&had| i32::from(had))
        };
        had(one, other) - had(other, one)
    }

    /// Another household did something for this one.
    pub(crate) fn favour(&mut self, to: HouseholdId, from: HouseholdId, by: i32) {
        if let Some(home) = self.state.households.get_mut(&to) {
            let had = home.favours.entry(from).or_default();
            *had = (*had + by as i16).clamp(0, MOST);
        }
    }

    /// Those on a lot who do not live there.
    pub fn guests(&self, lot: LotId) -> impl Iterator<Item = (PersonId, &Person)> {
        self.others(lot)
            .filter(|(_, person)| person.visit.is_some())
    }

    /// Those who said they would come to a household within some hours, or should be there now.
    pub fn expected(
        &self,
        host: HouseholdId,
        hours: u64,
    ) -> impl Iterator<Item = (PersonId, Asked)> {
        let now = self.state.step;
        self.state.people.iter().filter_map(move |(&id, person)| {
            let asked = person.asked.filter(|asked| asked.host == host)?;
            (asked.at <= now + hours * HOUR).then_some((id, asked))
        })
    }

    /// Whoever lives in a home, is there and awake.
    fn in_and_up(&self, household: HouseholdId) -> impl Iterator<Item = (PersonId, &Person)> {
        let lot = self.home_of(household);
        self.members(household)
            .filter(move |(_, p)| p.lot().is_some() && p.lot() == lot && !self.is_asleep(p))
    }

    /// Minutes from one home to another.
    #[must_use]
    pub fn minutes_to(&self, one: LotId, other: LotId) -> u64 {
        let at = |lot| self.lot(lot).map_or((0, 0), |lot| lot.at);
        let (a, b) = (at(one), at(other));
        let far = (a.0 - b.0).abs().max((a.1 - b.1).abs());
        3 + (far / 12_000).min(27) as u64
    }

    /// What a guest may take up.
    #[must_use]
    pub fn is_for_guests(offer: &Offer) -> bool {
        let own = matches!(
            offer.service,
            Some(Service::Bed | Service::ColdStore | Service::Hob | Service::Worktop)
        );
        !own && !offer.asleep
            && offer.earns.is_none()
            && offer.tends.is_none()
            && !(offer.private && offer.service == Some(Service::Wash))
    }

    // ---- at the door ----

    /// Who would let somebody in, or why nobody would.
    pub fn door(
        &self,
        host: HouseholdId,
        id: PersonId,
        guest: &Person,
    ) -> Result<PersonId, Closed> {
        let asked = guest
            .asked
            .filter(|asked| asked.host == host && asked.at <= self.state.step + HOUR);
        let home = self.home_of(host).ok_or(Closed::NobodyIn)?;
        // The one who asked, or else whoever likes them best.
        let by = |p: PersonId| asked.is_some_and(|asked| asked.by == p);
        let opens = self
            .in_and_up(host)
            .max_by_key(|&(p, who)| (by(p), who.liking(id)));
        let (with, who) = opens.ok_or(Closed::NobodyIn)?;
        if asked.is_some() {
            return Ok(with);
        }
        if !(8 * 60..21 * 60).contains(&self.minute()) {
            return Err(Closed::Hour);
        }
        let liking = who.liking(id);
        let policy = self.state.households.get(&host).map(|home| home.welcome);
        match policy.unwrap_or_default() {
            Welcome::Nobody => return Err(Closed::Door),
            Welcome::Friends if liking < HELPS => return Err(Closed::Door),
            _ => {}
        }
        if liking < -20 {
            return Err(Closed::Disliked);
        }
        // Whoever comes to the door, somebody at home may have waited for them.
        let waited = |world: &Self| {
            let mut all = world.in_and_up(host);
            all.any(|(_, who)| world.longs_for(who, id)) || world.is_day_there(id, guest, host)
        };
        if self.owes(guest.household, host) >= ENOUGH && liking < CLOSE && !waited(self) {
            return Err(Closed::TooOften);
        }
        if self.guests(home).count() >= GUESTS {
            return Err(Closed::Full);
        }
        Ok(with)
    }

    /// Somebody leaves a lot for another home, or their own.
    pub(crate) fn set_out(&mut self, id: PersonId, person: &mut Person, to: Option<HouseholdId>) {
        self.part(id, person);
        let from = person.lot();
        let to = to.or(Some(person.household));
        let Some(to) = to.and_then(|to| self.home_of(to)) else {
            return;
        };
        let way = from.map_or(3, |from| self.minutes_to(from, to));
        self.on_the_way(person, to, way);
        // What was planned was planned for the home one leaves.
        person.queue.truncate(1);
    }

    pub(crate) fn on_the_way(&self, person: &mut Person, to: LotId, minutes: u64) {
        let Some(gate) = self.lot(to).map(|lot| lot.gate.middle()) else {
            return;
        };
        person.at = Whereabouts::Street {
            to,
            until: self.state.step + minutes * MINUTE,
        };
        person.spot = gate;
        (person.hands, person.heeds) = (None, None);
    }

    /// Somebody comes up to a home from the street.
    pub(crate) fn arrive(&mut self, id: PersonId, person: &mut Person, lot: LotId) {
        let now = self.state.step;
        person.at = Whereabouts::Lot(lot);
        person.facing = (0, -1000);
        let Some(host) = self.lot(lot).and_then(|lot| lot.owner) else {
            return;
        };
        if host == person.household {
            return;
        }
        let asked = person.asked.filter(|asked| asked.host == host);
        match self.door(host, id, person) {
            Ok(with) => {
                let asked = asked.filter(|asked| asked.at <= now + HOUR);
                // Whoever comes for somebody's day stays for the cake.
                let long = asked.is_some() || self.is_day_there(id, person, host);
                let stay = if long { 180 } else { 105 };
                if asked.is_some() {
                    person.asked = None;
                }
                person.visit = Some(Visit {
                    host,
                    since: now,
                    until: now + stay * MINUTE,
                    with,
                    asked: asked.is_some(),
                    fed: 0,
                    talks: 0,
                    seen: 0,
                });
                person.like(with, 0, 3);
                self.tell(Event::CameOver {
                    guest: id,
                    host,
                    asked: asked.is_some(),
                });
                if asked.is_some() {
                    self.dinner_is_ready(id, person, lot);
                }
            }
            Err(because) => {
                person.shun(Shun::Home(host), now + 20 * HOUR);
                person.feel(Moment::TurnedAway, None, now);
                if let Some(asked) = asked.filter(|asked| asked.at <= now + HOUR) {
                    person.asked = None;
                    person.remember(asked.by, -8, Deed::StoodUp);
                } else if because != Closed::NobodyIn {
                    // They know who it was that did not want them.
                    let who = self.in_and_up(host).map(|(id, _)| id).next();
                    if let Some(who) = who {
                        person.remember(who, -2, Deed::TurnedAway);
                    }
                }
                self.tell(Event::TurnedAway {
                    guest: id,
                    host,
                    because,
                });
                if let Some(own) = self.home_of(person.household) {
                    let way = self.minutes_to(lot, own);
                    self.on_the_way(person, own, way);
                }
            }
        }
    }

    // ---- while they are there ----

    /// Whether a guest gets up and goes, looked at every few minutes.
    pub(crate) fn time_to_go(&mut self, id: PersonId, person: &mut Person, lot: LotId) {
        let now = self.state.step;
        let Some(visit) = person.visit else { return };
        let home = |task: &Task| matches!(task.what, Activity::GoHome | Activity::Work);
        if person.queue.iter().any(home) {
            return;
        }
        let first = person.queue.first();
        let eats = first.is_some_and(|task| matches!(task.what, Activity::Eat { .. }));
        let told = person.queue.iter().any(|task| task.by.is_some());
        let work = self
            .due_at_work(person)
            .is_some_and(|left| (0..75).contains(&left));
        let served = person.needs.of(Need::Food) >= 22
            || visit.asked
            || self.lot(lot).is_some_and(|lot| lot.has_meal(now));
        let late = now >= visit.until + 2 * HOUR || self.is_bedtime(person);
        let go = work
            || late && !eats
            || !told
                && !eats
                && (now >= visit.until
                    || !served
                    || person.needs.of(Need::Sleep) < 22
                    || person.needs.of(Need::Wash) < 14
                    || self.in_and_up(visit.host).next().is_none());
        if go {
            self.leave_soon(id, person);
        }
    }

    /// The next thing somebody does is to go home.
    fn leave_soon(&mut self, id: PersonId, person: &mut Person) {
        self.stop(id, person);
        person.queue.retain(|task| task.why == Why::Duty);
        let task = person.task(Activity::GoHome, Why::Late, None, self.state.step);
        person.queue.insert(0, task);
    }

    /// A guest goes: what they and their hosts keep of it.
    pub(crate) fn part(&mut self, id: PersonId, person: &mut Person) {
        let (now, lot) = (self.state.step, person.lot());
        let Some(visit) = person.visit.take() else {
            return;
        };
        if now < visit.since + 30 * MINUTE {
            return;
        }
        let fed = visit.good();
        let went = visit.went();
        let deed = if went > 0 {
            Deed::HadThemIn
        } else {
            Deed::PoorWelcome
        };
        if went != 0 {
            person.remember(visit.with, went.clamp(-5, 5), deed);
        }
        match went {
            4.. => person.feel(Moment::GoodVisit, Some(visit.with), now),
            ..=-2 => person.feel(Moment::PoorVisit, Some(visit.with), now),
            _ => {}
        }
        let there: Vec<PersonId> = (self.members(visit.host))
            .filter(|(_, host)| host.lot() == lot)
            .map(|(id, _)| id)
            .collect();
        if visit.asked {
            self.end_evening(id, person, visit.host, &there, went);
        }
        let dinner = i32::from(fed >= 2) + i32::from(fed >= 3);
        self.favour(person.household, visit.host, 1 + dinner);
        for (other, host) in self.state.people.iter_mut() {
            if host.household != visit.host || host.lot() != lot {
                continue;
            }
            if !visit.asked && host.is(Trait::Reserved) {
                host.feel(Moment::Overrun, Some(id), now);
            } else if visit.asked && went >= THANKS {
                // Guests again the evening after are nothing new, and too much for some.
                let since = |f: &Felt| f.until - Moment::GoodEvening.weight().1 * HOUR;
                let last = host.felt.iter().find(|f| f.what == Moment::GoodEvening);
                match last.map(since) {
                    Some(last) if last + 12 * HOUR < now => {
                        if !host.is(Trait::Sociable) {
                            host.feel(Moment::NoEveningOff, Some(id), now);
                        }
                    }
                    Some(_) => {}
                    None => host.feel(Moment::GoodEvening, Some(id), now),
                }
            } else if went >= 0 {
                host.feel(Moment::HadGuests, Some(id), now);
            }
            if *other == visit.with && went >= 0 {
                host.remember(id, 1 + i32::from(went >= 4), Deed::CameOver);
            }
        }
        self.tell(Event::WentHome {
            guest: id,
            host: visit.host,
            went: went as i8,
        });
    }

    /// Whether somebody lets dinner stand until those have come who were asked.
    pub(crate) fn waits_for_guests(&self, person: &Person, lot: LotId) -> bool {
        self.home_of(person.household) == Some(lot)
            && person.needs.of(Need::Food) >= 25
            && self.expected(person.household, 1).next().is_some()
    }

    /// Whoever was asked sits down to what was cooked for them, and the others with them.
    fn dinner_is_ready(&mut self, id: PersonId, person: &mut Person, lot: LotId) {
        let now = self.state.step;
        let things = self.lot(lot).into_iter().flat_map(|lot| &lot.things);
        let meals = things.filter_map(|(&id, thing)| match thing.kind {
            ThingKind::Meal {
                portions,
                quality,
                since,
                ..
            } if portions > 0 && now <= since + crate::errand::KEEPS => Some((quality, id)),
            _ => None,
        });
        let Some((_, meal)) = meals.max() else { return };
        if person.needs.of(Need::Food) < 88 {
            let task = person.task(Activity::Eat { meal }, Why::Called, None, now);
            let after = person.queue.len().min(1);
            person.queue.insert(after, task);
        }
        self.call_to_table(id, lot, meal);
    }

    /// Everybody in a home with guests is called to a meal that has just been put down.
    pub(crate) fn call_to_table(&mut self, cook: PersonId, lot: LotId, meal: ThingId) {
        let comes = |world: &Self, person: &Person| {
            let first = person.queue.first();
            person.needs.of(Need::Food) < 88
                && !world.is_asleep(person)
                && first.is_none_or(|task| {
                    let private = world.offer(lot, task.errand().and_then(|e| e.offer));
                    task.by.is_none()
                        && !matches!(task.why, Why::Duty | Why::Late | Why::Expected)
                        && !matches!(task.what, Activity::Eat { .. })
                        && !private.is_some_and(|(_, offer)| offer.private)
                })
        };
        let all: Vec<PersonId> = (self.others(lot))
            .filter(|&(id, person)| id != cook && comes(self, person))
            .map(|(id, _)| id)
            .collect();
        for id in all {
            if let Some(mut person) = self.state.people.remove(&id) {
                self.stop(id, &mut person);
                let now = self.state.step;
                let task = person.task(Activity::Eat { meal }, Why::Called, None, now);
                person.queue.insert(0, task);
                self.state.people.insert(id, person);
            }
        }
    }

    /// Somebody has eaten: if guests sit at the same table, everybody there will remember the
    /// evening, and a host who wished for that counts it.
    pub(crate) fn dine_with_guests(
        &mut self,
        (id, eater): (PersonId, &mut Person),
        lot: LotId,
        quality: i16,
    ) {
        let (now, day) = (self.state.step, self.day() as u32);
        let table = self.at_table(eater.spot, lot);
        let mixed = |id: &PersonId| self.state.people[id].household != eater.household;
        if !table.iter().any(mixed) {
            return;
        }
        let note = |person: &mut Person| {
            person.feel(Moment::AteTogether, None, now);
            if let Some(wished) = &mut person.wish
                && wished.what == Wish::Guests
                && person.visit.is_none()
                && (wished.count == 0 || wished.last.saturating_add(1) < day)
                && quality >= GOOD
            {
                (wished.count, wished.last) = (wished.count + 1, day);
            }
        };
        note(eater);
        // A visit is between two people. A dinner brings everybody at the table closer.
        // The better what is on it, the more: this is what a host's money and evening are for.
        let by = 1 + 2 * i32::from(quality >= GOOD) + 3 * i32::from(quality >= 78);
        for other in table {
            if let Some(person) = self.state.people.get_mut(&other) {
                note(person);
                if person.household != eater.household {
                    person.remember(id, by, Deed::AteTogether);
                    eater.remember(other, by, Deed::AteTogether);
                    person.had_time_for(id, u64::from(day), now);
                    eater.had_time_for(other, u64::from(day), now);
                }
            }
        }
    }

    // ---- setting out ----

    /// Whoever has said they would come sets out in time, and whoever cannot is missed.
    pub(crate) fn appointment(&mut self, id: PersonId, person: &mut Person, lot: LotId) {
        let Some(asked) = person.asked else { return };
        let now = self.state.step;
        let Some(to) = self.home_of(asked.host) else {
            person.asked = None;
            return;
        };
        if now > asked.at + 75 * MINUTE {
            person.asked = None;
            if let Some(by) = self.state.people.get_mut(&asked.by) {
                by.remember(id, -4, Deed::DidNotCome);
            }
            self.tell(Event::DidNotCome {
                guest: id,
                host: asked.host,
            });
            return;
        }
        let goes = |task: &Task| {
            matches!(task.what, Activity::Visit { to } if to == asked.host)
                || task.what == Activity::GoHome
        };
        if now + self.minutes_to(lot, to) * MINUTE < asked.at
            || self.is_asleep(person)
            || person.queue.iter().any(goes)
        {
            return;
        }
        self.stop(id, person);
        // Elsewhere as a guest, one takes one's leave there first.
        let what = Activity::Visit { to: asked.host };
        let task = person.task(what, Why::Asked, None, now);
        person.queue.insert(0, task);
    }

    /// The homes somebody could go to by themselves now, and how much speaks for it.
    pub(crate) fn think_of_neighbours(
        &self,
        id: PersonId,
        person: &Person,
        lot: LotId,
    ) -> Vec<(Activity, i32)> {
        let now = self.state.step;
        let own = person.household;
        let free = self
            .due_at_work(person)
            .is_none_or(|left| !(0..210).contains(&left));
        if person.visit.is_some()
            || person.asked.is_some_and(|asked| asked.at < now + 4 * HOUR)
            || !(9 * 60..20 * 60).contains(&self.minute())
            || !free
            || [Need::Sleep, Need::Toilet, Need::Wash, Need::Food]
                .iter()
                .any(|&need| person.needs.of(need) < LOW + 5)
            || self.guests(lot).next().is_some()
            || self.expected(own, 5).next().is_some()
        {
            return Vec::new();
        }
        let lacks = |need: Need| 100 - person.needs.of(need);
        let mut wants = lacks(Need::Company) * lacks(Need::Company) / 100;
        wants = if person.is(Trait::Sociable) {
            wants * 3 / 2 + 8
        } else if person.is(Trait::Reserved) {
            wants * 2 / 3
        } else {
            wants
        };
        // Where there is nothing to do at home one looks for it elsewhere.
        let bored = lacks(Need::Fun) * lacks(Need::Fun) / 100;
        let joy = |lot: LotId| {
            let lot = self.lot(lot).into_iter();
            let all = lot.flat_map(|lot| lot.furniture(self.catalogue()));
            let gives = all
                .flat_map(|(_, _, kind)| &kind.offers)
                .filter(|offer| offer.verb.is_some() && Self::is_for_guests(offer));
            gives
                .flat_map(|offer| offer.gives.iter().map(move |&(need, by)| (need, by, offer)))
                .filter(|&(need, ..)| need == Need::Fun)
                .map(|(_, by, offer)| by * offer.quality / 100)
                .max()
                .unwrap_or(0)
        };
        let here = joy(lot);
        let stays = self.stays_in(person);
        let mut all = Vec::new();
        for &host in self.state.households.keys().filter(|&&host| host != own) {
            // Among relatives nobody counts who did more for whom.
            let longs = |other| self.is_drawn_to(id, person, other);
            // On a day to celebrate at home one only goes where there is one as well.
            let feast = self.is_day_there(id, person, host);
            if stays && !feast {
                continue;
            }
            let owes = self.owes(own, host) >= ENOUGH;
            if person.shuns(Shun::Home(host), now)
                || owes && !feast && !self.in_and_up(host).any(|(other, _)| longs(other))
            {
                continue;
            }
            let Some(there) = self.home_of(host) else {
                continue;
            };
            let Some((with, who)) = (self.in_and_up(host))
                .max_by_key(|&(with, who)| (person.liking(with), who.liking(id)))
            else {
                continue;
            };
            let door = self.state.households[&host].welcome;
            let liking = person.liking(with);
            if door == Welcome::Nobody
                || door == Welcome::Friends && who.liking(id) < HELPS
                || liking < -15
            {
                continue;
            }
            let mut value = wants * 26 * (120 + liking) / 120;
            value += bored * (joy(there) - here).clamp(0, 40);
            let strange = person.feelings.get(&with).is_none_or(|f| f.known < 15);
            if strange && !person.is(Trait::Reserved) {
                value += 350;
            }
            for (other, them) in self.in_and_up(host) {
                if person
                    .wish
                    .is_some_and(|wished| wished.what == Wish::Friend(other))
                {
                    value = value * 3 / 2 + 900;
                }
                if longs(other) {
                    value +=
                        LONGING * self.apart(person, other).map_or(0, |days| days.min(8)) as i32;
                }
                let shows = (self.lesson(them, person))
                    .is_some_and(|skill| self.strives_for(person, skill));
                if shows && them.would_help(id) {
                    value += 900;
                }
            }
            // A day like this does not wait.
            value += i32::from(feast) * 20 * LONGING;
            let minutes = 60 + 2 * self.minutes_to(lot, there) as i32;
            all.push((Activity::Visit { to: host }, value * 100 / (minutes + 18)));
        }
        all
    }

    // ---- asking somebody in ----

    /// The next evening one can ask somebody for.
    #[must_use]
    pub fn next_evening(&self) -> u64 {
        let day = self.day() + u64::from(self.minute() >= LATEST);
        day * DAY + EVENING * MINUTE
    }

    /// Whether somebody would come if another asked them for the next evening.
    pub fn would_come(&self, id: PersonId, by: PersonId) -> Result<(), Refusal> {
        let guest = self.person(id).ok_or(Refusal::Unknown)?;
        let host = self.person(by).ok_or(Refusal::Unknown)?;
        let (theirs, ours) = (guest.household, host.household);
        if theirs == ours {
            return Err(Refusal::NotPossible);
        }
        let at = self.next_evening();
        let evening = |one: u64| one / DAY == at / DAY;
        let works = guest.job.as_ref().is_some_and(|job| {
            job.days[(at / DAY % 7) as usize]
                && u64::from(job.leaves()) > EVENING - 10
                && u64::from(job.from) < EVENING + 90
        });
        let away = |one: HouseholdId| {
            let mut all = self.members(one);
            all.any(|(_, p)| {
                p.asked
                    .is_some_and(|asked| evening(asked.at) && asked.host != ours)
            })
        };
        // Whoever has guests themselves stays with them, and nobody goes to two places.
        let busy = |one: HouseholdId| self.expected(one, 48).any(|(_, asked)| evening(asked.at));
        // Nor away from a day of their own, but to the family.
        let day = at / DAY;
        let feast = self.celebrates(theirs, day, by) || self.keeps_free(guest, day, ours);
        if works || feast || guest.asked.is_some() || away(ours) || busy(theirs) {
            return Err(Refusal::NoTime);
        }
        if self
            .expected(ours, 48)
            .filter(|(_, a)| evening(a.at))
            .count()
            >= GUESTS
        {
            return Err(Refusal::TooMany);
        }
        let liking = guest.liking(by);
        let owes = self.owes(theirs, ours);
        let longs = self.is_drawn_to(id, guest, by);
        if owes >= ENOUGH && liking < CLOSE && !longs {
            return Err(Refusal::TooOften);
        }
        let is = |one: Trait, by: i32| if guest.is(one) { by } else { 0 };
        let owes = if longs { 0 } else { owes };
        let score = liking - 2 * owes + is(Trait::Sociable, 10) - is(Trait::Reserved, 12);
        (score >= -5).then_some(()).ok_or(Refusal::Unwilling)
    }

    /// Asks somebody over for the evening. They answer at once, and for themselves.
    pub(crate) fn ask_in(&mut self, by: PersonId, guest: PersonId) -> Result<(), Refusal> {
        let host = self.person(by).ok_or(Refusal::Unknown)?;
        if host.lot().is_none() || self.home_of(host.household).is_none() {
            return Err(Refusal::NotPossible);
        }
        self.would_come(guest, by)?;
        let (host, at) = (host.household, self.next_evening());
        if let Some(guest) = self.state.people.get_mut(&guest) {
            guest.asked = Some(Asked { host, by, at });
        }
        self.tell(Event::Asked { by, guest, at });
        Ok(())
    }

    /// Somebody who said they would come does not after all, and says so.
    pub(crate) fn decline(&mut self, id: PersonId) -> Result<(), Refusal> {
        let guest = self.state.people.get_mut(&id).ok_or(Refusal::Unknown)?;
        let asked = guest.asked.take().ok_or(Refusal::NotPossible)?;
        let goes =
            |task: &Task| task.why == Why::Asked && matches!(task.what, Activity::Visit { .. });
        let first = guest.queue.first().is_some_and(goes);
        guest.queue.retain(|task| !goes(task));
        if first {
            self.settle(id);
        }
        if let Some(by) = self.state.people.get_mut(&asked.by) {
            by.remember(id, -1, Deed::DidNotCome);
        }
        Ok(())
    }

    /// A host sends a guest home.
    pub(crate) fn send_home(&mut self, id: PersonId) -> Result<(), Refusal> {
        let mut guest = self.state.people.remove(&id).ok_or(Refusal::Unknown)?;
        let done = if let Some(visit) = guest.visit {
            guest.remember(visit.with, -2, Deed::TurnedAway);
            self.leave_soon(id, &mut guest);
            Ok(())
        } else {
            Err(Refusal::NotPossible)
        };
        self.state.people.insert(id, guest);
        done
    }

    /// Households nobody plays ask somebody in now and then, as long as they can afford it.
    pub(crate) fn ask_by_themselves(&mut self) {
        let all: Vec<HouseholdId> = self.state.households.keys().copied().collect();
        for host in all {
            let home = &self.state.households[&host];
            if self.is_played(host) || home.owed > 0 || home.money < 80 {
                continue;
            }
            // Somebody here will be at a birthday tonight.
            let day = self.day();
            if (self.members(host)).any(|(_, person)| self.keeps_free(person, day, host)) {
                continue;
            }
            let others: Vec<PersonId> = (self.state.people.iter())
                .filter(|(_, p)| p.household != host)
                .map(|(&id, _)| id)
                .collect();
            let mut odds = 10;
            let mut asks: Option<(i32, PersonId)> = None;
            for (id, person) in self.members(host) {
                let wishes = person.wish.is_some_and(|wished| match wished.what {
                    Wish::Guests => true,
                    Wish::Friend(other) => others.contains(&other),
                    _ => false,
                });
                let longs = others
                    .iter()
                    .any(|&other| self.is_drawn_to(id, person, other));
                let feted = person.feted.is_some();
                odds += 35 * i32::from(wishes)
                    + 60 * i32::from(feted)
                    + 25 * i32::from(longs)
                    + 10 * i32::from(person.is(Trait::Sociable))
                    - 5 * i32::from(person.is(Trait::Reserved));
                let lonely = 100 - person.needs.of(Need::Company);
                let keen = lonely + 100 * i32::from(wishes) + 80 * i32::from(longs);
                let keen = keen + 150 * i32::from(feted);
                if person.lot().is_some() && asks.is_none_or(|(best, _)| keen > best) {
                    asks = Some((keen, id));
                }
            }
            // One does not like to stand in anybody's debt.
            let owes =
                |world: &Self, p: PersonId| world.owes(host, world.state.people[&p].household);
            let most = others.iter().map(|&p| owes(self, p)).max().unwrap_or(0);
            odds += (most * 6).max(0);
            let goes = self.state.chance.percent(odds.clamp(3, 80));
            let Some((_, by)) = asks.filter(|_| goes) else {
                continue;
            };
            let mut keen: Vec<(i32, PersonId)> = Vec::new();
            for &other in &others {
                let person = &self.state.people[&by];
                let wished = person.wish.is_some_and(|w| w.what == Wish::Friend(other));
                let longs = self.is_drawn_to(by, person, other);
                // On one's own day one wants the family there.
                let kin = person.feted.is_some() && person.kin.contains_key(&other);
                let liking = person.liking(other) + 40 * (i32::from(longs) + i32::from(kin));
                let luck = self.state.chance.between(0, 25);
                let score = liking + 6 * owes(self, other) + 60 * i32::from(wished) + luck;
                if score > -10 {
                    keen.push((score, other));
                }
            }
            keen.sort_by_key(|&(score, id)| (std::cmp::Reverse(score), id));
            // Whoever is asked first may bring one of those they live with.
            let mut first: Option<HouseholdId> = None;
            let mut said = 0;
            for (_, guest) in keen {
                let theirs = self.state.people[&guest].household;
                if said < 2
                    && first.is_none_or(|first| first == theirs)
                    && self.ask_in(by, guest).is_ok()
                {
                    first = Some(theirs);
                    said += 1;
                }
            }
        }
    }

    /// What one did for another is forgotten little by little.
    pub(crate) fn forget_favours(&mut self) {
        for home in self.state.households.values_mut() {
            home.favours.values_mut().for_each(|had| *had -= 1);
            home.favours.retain(|_, had| *had > 0);
        }
    }
}

impl Person {
    /// A guest takes a look at the home they are in.
    pub(crate) fn sees(&mut self, by: i8) {
        if let Some(visit) = &mut self.visit {
            visit.seen = (visit.seen + by).clamp(-3, 3);
        }
    }
}

impl Visit {
    /// What the food did for it.
    const fn good(&self) -> i32 {
        match self.fed {
            72.. => 3,
            45.. => 2,
            1.. => 0,
            // Whoever is asked for the evening does not expect to go hungry.
            _ if self.asked => -3,
            _ => 0,
        }
    }

    /// How it has gone so far: food, talk and what the home is like.
    #[must_use]
    pub fn went(&self) -> i32 {
        self.good() + i32::from(self.talks).clamp(-2, 3) + i32::from(self.seen).clamp(-2, 2)
    }
}

impl crate::home::Lot {
    /// Whether there is anything cooked to be had.
    pub(crate) fn has_meal(&self, now: u64) -> bool {
        self.things.values().any(|thing| {
            matches!(thing.kind, ThingKind::Meal { portions: 1.., since, .. }
                if now <= since + crate::errand::KEEPS)
        })
    }
}
