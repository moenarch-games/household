//! Whom somebody belongs to: their family and those they live with first, then the circles they go to. There is no
//! score for it. How somebody stands is what the others think of them, and whoever keeps to what is
//! expected is thought well of. To belong nowhere is like a slow hunger.

use crate::catalogue::{Need, Skill};
use crate::home::{HouseholdId, LotId, ThingId, ThingKind};
use crate::person::{DAY, Deed, LOW, MINUTE, Moment, Person, PersonId, Trait, Whereabouts};
use crate::task::{Activity, Why};
use crate::wish::CLOSE;
use crate::world::{Event, Refusal, World};
use serde::{Deserialize, Serialize};

/// Something one can be part of besides the household. Each meets once a week.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Circle {
    /// The neighbours, who sit together for an evening.
    Street,
    Choir,
    Garden,
    Football,
}

impl Circle {
    pub const ALL: [Self; 4] = [Self::Street, Self::Choir, Self::Garden, Self::Football];

    /// The day of the week, Monday being 0, and from when to when, in minutes of the day.
    #[must_use]
    pub const fn meets(self) -> (u64, u64, u64) {
        match self {
            Self::Street => (2, 19 * 60, 20 * 60 + 30),
            Self::Choir => (3, 19 * 60 + 30, 21 * 60),
            Self::Garden => (6, 10 * 60, 11 * 60 + 30),
            Self::Football => (6, 15 * 60, 16 * 60 + 30),
        }
    }

    pub(crate) const fn teaches(self) -> Option<Skill> {
        match self {
            Self::Choir => Some(Skill::Music),
            Self::Garden => Some(Skill::Gardening),
            Self::Street | Self::Football => None,
        }
    }

    /// Whom it suits.
    pub(crate) fn suits(self, person: &Person) -> bool {
        match self {
            Self::Street => person.is(Trait::Sociable) || person.is(Trait::Tidy),
            Self::Choir => person.is(Trait::Creative) || person.is(Trait::Bookish),
            Self::Garden => person.is(Trait::EarlyRiser) || person.is(Trait::Gourmand),
            Self::Football => person.is(Trait::Restless) || person.is(Trait::Sociable),
        }
    }
}

/// What a household expects of those who live there. Its player says which count.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Rule {
    /// Nothing loud after ten.
    Quiet,
    /// Whoever is at home comes when dinner is ready.
    Dinner,
    /// Everybody clears their own plate.
    Dishes,
}

impl Rule {
    pub const ALL: [Self; 3] = [Self::Quiet, Self::Dinner, Self::Dishes];
}

/// The hours in which nothing loud is to be heard.
const NIGHT: (u64, u64) = (22 * 60, 6 * 60);
/// Minutes before a meeting at which one sets out.
const WAY: u64 = 15;
/// From this standing down a circle wants somebody no more.
const OUT: i32 = -15;
/// Below this somebody belongs nowhere, and nothing does them much good.
pub const CUT_OFF: i32 = 25;
/// What somebody has who has nobody.
const NOBODY: i32 = 12;

impl Person {
    /// How far they do what is expected of them, in percent: by what they are like, and more so
    /// when they feel their place among the others slipping.
    #[must_use]
    pub fn conforms(&self) -> i32 {
        let by = self.traits.iter().map(|one| match one {
            Trait::Tidy => 15,
            Trait::Reserved | Trait::EarlyRiser => 5,
            Trait::Careless => -35,
            Trait::Restless | Trait::NightOwl => -15,
            Trait::Creative => -10,
            _ => 0,
        });
        let fears = (50 - i32::from(self.belongs)).clamp(0, 30);
        (70 + by.sum::<i32>() + fears).clamp(15, 95)
    }

    /// How much of what does them good reaches them, in percent: little, when they belong nowhere.
    #[must_use]
    pub fn thrives(&self) -> i32 {
        60 + 40 * i32::from(self.belongs).min(CUT_OFF) / CUT_OFF
    }
}

impl World {
    pub fn circle(&self, circle: Circle) -> impl Iterator<Item = (PersonId, &Person)> {
        let all = self.state.people.iter();
        all.filter(move |(_, p)| p.circles.contains(&circle))
            .map(|(&id, p)| (id, p))
    }

    /// What some think of somebody on average; nothing if there is nobody.
    fn regard<'a>(id: PersonId, by: impl Iterator<Item = (PersonId, &'a Person)>) -> Option<i32> {
        let all: Vec<i32> = by
            .filter(|(other, _)| *other != id)
            .map(|(_, other)| other.liking(id))
            .collect();
        (!all.is_empty()).then(|| all.iter().sum::<i32>() / all.len() as i32)
    }

    /// How somebody stands in a circle, from -100 to 100; nothing if they know nobody there yet.
    #[must_use]
    pub fn standing(&self, id: PersonId, circle: Circle) -> Option<i32> {
        Self::regard(id, self.circle(circle))
    }

    /// How somebody stands with their family: their relatives, wherever they live, and those they
    /// live with, who count half unless they are related.
    #[must_use]
    pub fn standing_with_family(&self, id: PersonId, person: &Person) -> Option<i32> {
        let (mut sum, mut heads) = (0, 0);
        for (other, them) in &self.state.people {
            let weight = match person.kin.contains_key(other) {
                _ if *other == id => 0,
                true => 2,
                false => i32::from(them.household == person.household),
            };
            sum += weight * them.liking(id);
            heads += weight;
        }
        (heads > 0).then(|| sum / heads)
    }

    /// Whether a circle takes it seriously when somebody does not come: that is up to who is in it.
    #[must_use]
    pub fn is_strict(&self, circle: Circle) -> bool {
        let of = |one: &Trait| match one {
            Trait::Tidy | Trait::EarlyRiser | Trait::Reserved => 1,
            Trait::Careless | Trait::NightOwl | Trait::Restless => -1,
            _ => 0,
        };
        let all = self
            .circle(circle)
            .flat_map(|(_, person)| &person.traits)
            .map(of);
        all.sum::<i32>() > 0
    }

    /// How far somebody belongs, from 0 to 100: in their family above all, then in their circles and with a
    /// close friend elsewhere.
    pub(crate) fn belonging(&self, id: PersonId, person: &Person) -> i16 {
        let value = |standing: i32| (45 + standing).clamp(0, 100);
        let mut all: Vec<(i32, i32)> = Vec::new();
        let family = self.standing_with_family(id, person);
        let weight = if person.kin.is_empty() { 3 } else { 4 };
        all.extend(family.map(|standing| (weight, value(standing))));
        for &circle in &person.circles {
            // There are always some others there whom nobody here knows.
            all.push((2, self.standing(id, circle).map_or(50, value)));
        }
        let close = self.state.people.iter().any(|(&other, them)| {
            them.household != person.household
                && them.liking(id) >= CLOSE
                && person.liking(other) >= CLOSE
        });
        if close {
            all.push((1, 95));
        }
        let weight: i32 = all.iter().map(|(weight, _)| weight).sum();
        let sum: i32 = all.iter().map(|(weight, value)| weight * value).sum();
        (if weight == 0 { NOBODY } else { sum / weight }) as i16
    }

    // ---- joining and leaving ----

    /// Whether a circle would have somebody: not while its people think badly of them.
    pub fn may_join(&self, id: PersonId, circle: Circle) -> Result<(), Refusal> {
        let person = self.person(id).ok_or(Refusal::Unknown)?;
        if person.circles.contains(&circle) {
            return Err(Refusal::NotPossible);
        }
        let standing = self.standing(id, circle).unwrap_or(0);
        (standing >= 0).then_some(()).ok_or(Refusal::NotWelcome)
    }

    pub(crate) fn join_circle(&mut self, id: PersonId, circle: Circle) -> Result<(), Refusal> {
        self.may_join(id, circle)?;
        let person = self.state.people.get_mut(&id).ok_or(Refusal::Unknown)?;
        person.circles.insert(circle);
        Ok(())
    }

    pub(crate) fn leave_circle(&mut self, id: PersonId, circle: Circle) -> Result<(), Refusal> {
        let person = self.state.people.get_mut(&id).ok_or(Refusal::Unknown)?;
        let was = person.circles.remove(&circle);
        was.then_some(()).ok_or(Refusal::NotPossible)
    }

    /// People nobody plays look for company of their kind by themselves, at noon.
    pub(crate) fn join_by_themselves(&mut self) {
        let mut joins: Vec<(PersonId, Circle)> = Vec::new();
        for (&id, person) in &self.state.people {
            if self.is_played(person.household) || !person.circles.is_empty() {
                continue;
            }
            let good = |circle: &Circle| circle.suits(person) && self.may_join(id, *circle).is_ok();
            let circles: Vec<Circle> = Circle::ALL.into_iter().filter(good).collect();
            if self.state.chance.percent(25)
                && let Some(&circle) = self.state.chance.pick(&circles)
            {
                joins.push((id, circle));
            }
        }
        for (id, circle) in joins {
            let _ = self.join_circle(id, circle);
        }
    }

    // ---- meeting ----

    /// Whether a circle meets on this day, and is not over yet by this much.
    pub(crate) fn meets_still(&self, circle: Circle, minutes: u64) -> bool {
        let (day, _, to) = circle.meets();
        self.day() % 7 == day && self.minute() + minutes <= to
    }

    /// When a circle is about to meet, somebody who belongs to it makes up their mind.
    pub(crate) fn time_to_meet(&mut self, id: PersonId, person: &mut Person) {
        let (now, day) = (self.minute(), self.day() % 7);
        let due = person.circles.iter().find(|circle| {
            let (on, from, _) = circle.meets();
            on == day && now + WAY == from
        });
        let Some(&circle) = due else { return };
        let ill = [Need::Food, Need::Sleep, Need::Toilet]
            .iter()
            .any(|&need| person.needs.of(need) < LOW / 2);
        let evening = |at: u64| at / DAY == self.day();
        let bound = person.asked.is_some_and(|asked| evening(asked.at))
            || self.expected(person.household, 8).next().is_some()
            || person.queue.iter().any(|task| task.why == Why::Duty);
        if ill || bound || self.is_asleep(person) {
            return;
        }
        // Whoever stands badly there needs more of a push, but most go.
        if !self.state.chance.percent(person.conforms() / 2 + 45) {
            return;
        }
        let task = person.task(
            Activity::Meet { circle },
            Why::Expected,
            None,
            self.state.step,
        );
        if person.queue.first().is_some_and(|task| task.by.is_some()) {
            person.queue.push(task);
        } else {
            self.stop(id, person);
            person.queue.insert(0, task);
        }
    }

    /// Somebody goes off to a meeting from the gate, whosever it is.
    pub(crate) fn leave_for_circle(
        &mut self,
        id: PersonId,
        person: &mut Person,
        home: LotId,
        circle: Circle,
    ) {
        self.part(id, person);
        let home = self.home_of(person.household).unwrap_or(home);
        let (_, _, to) = circle.meets();
        person.at = Whereabouts::Circle {
            home,
            circle,
            until: self.day() * DAY + to * MINUTE,
        };
        (person.hands, person.heeds) = (None, None);
        person.queue.truncate(1);
    }

    /// At the end of a meeting: who was there thinks better of each other, and less of who was not.
    pub(crate) fn close_meetings(&mut self) {
        let (day, now) = (self.day() % 7, self.minute());
        for circle in Circle::ALL {
            let (on, _, to) = circle.meets();
            if (on, to) != (day, now) {
                continue;
            }
            let is_there = |person: &Person| matches!(person.at, Whereabouts::Circle { circle: at, .. } if at == circle);
            let members: Vec<(PersonId, bool, bool)> = (self.circle(circle))
                .map(|(id, person)| (id, is_there(person), person.is_at_work()))
                .collect();
            let there: Vec<PersonId> = (members.iter())
                .filter(|(_, there, _)| *there)
                .map(|(id, ..)| *id)
                .collect();
            let minds = if self.is_strict(circle) { -3 } else { -1 };
            for &id in &there {
                let Some(mut person) = self.state.people.remove(&id) else {
                    continue;
                };
                for &(other, came, works) in members.iter().filter(|(other, ..)| *other != id) {
                    if came {
                        person.like(other, 0, 5);
                        person.remember(other, 2, Deed::MetInCircle);
                    } else if !works {
                        person.remember(other, minds, Deed::StayedAway);
                    }
                }
                if let Some(skill) = circle.teaches() {
                    self.practise(id, &mut person, skill, 60);
                }
                person.needs.set(Need::Fun, person.needs.of(Need::Fun) + 25);
                self.state.people.insert(id, person);
            }
            self.cast_out(circle);
        }
    }

    /// Whom the others of a circle cannot stand has no place there any more.
    fn cast_out(&mut self, circle: Circle) {
        let out: Vec<PersonId> = (self.circle(circle))
            .map(|(id, _)| id)
            .filter(|&id| self.standing(id, circle).is_some_and(|it| it <= OUT))
            .collect();
        for id in out {
            let _ = self.leave_circle(id, circle);
            if let Some(person) = self.state.people.get_mut(&id) {
                person.feel(Moment::CastOut, None, self.state.step);
            }
            self.tell(Event::CastOut { person: id, circle });
        }
    }

    // ---- the rules of a home ----

    #[must_use]
    pub fn has_rule(&self, household: HouseholdId, rule: Rule) -> bool {
        let home = self.state.households.get(&household);
        home.is_some_and(|home| home.rules.contains(&rule))
    }

    #[must_use]
    pub fn is_quiet_hour(&self) -> bool {
        !(NIGHT.1..NIGHT.0).contains(&self.minute())
    }

    /// Whether something loud would go against the rule where somebody lives.
    pub(crate) fn would_disturb(&self, person: &Person, home: LotId) -> bool {
        self.is_quiet_hour()
            && self.home_of(person.household) == Some(home)
            && self.has_rule(person.household, Rule::Quiet)
    }

    /// Somebody has not kept to a rule of their home, and those who are there think less of them.
    pub(crate) fn break_rule(&mut self, id: PersonId, person: &Person, home: LotId, rule: Rule) {
        let household = person.household;
        if self.home_of(household) != Some(home) || !self.has_rule(household, rule) {
            return;
        }
        let mut minded = false;
        for other in self.state.people.values_mut() {
            if other.household == household && other.lot() == Some(home) {
                other.mind(id, -2, Deed::BrokeRule);
                minded = true;
            }
        }
        if minded {
            self.tell(Event::BrokeRule { person: id, rule });
        }
    }

    /// Dinner is ready, and in this home everybody comes. Who has something else in mind, their own
    /// or the player's, and lets the cook wait, has not kept to the rule.
    pub(crate) fn call_family(
        &mut self,
        (cook, person): (PersonId, &mut Person),
        home: LotId,
        meal: ThingId,
    ) {
        // Without the rule everybody comes of their own accord: it is somebody's day.
        let ruled = self.has_rule(person.household, Rule::Dinner);
        let hungry = if ruled { 85 } else { 95 };
        let lot = self.lot(home);
        let pot = lot.and_then(|lot| lot.things.get(&meal));
        let cake = pot.is_some_and(|pot| matches!(pot.kind, ThingKind::Meal { cake: true, .. }));
        let all: Vec<PersonId> = (self.others(home))
            .filter(|(_, other)| {
                other.household == person.household
                    && other.needs.of(Need::Food) < hungry
                    && !self.is_asleep(other)
            })
            .map(|(id, _)| id)
            .collect();
        for id in all {
            let Some(mut other) = self.state.people.remove(&id) else {
                continue;
            };
            let task = other.queue.first();
            let eats = task.is_some_and(|task| matches!(task.what, Activity::Eat { .. }));
            let excused = task.is_some_and(|task| {
                let offer = self.offer(home, task.errand().and_then(|errand| errand.offer));
                matches!(task.why, Why::Duty | Why::Late | Why::Asked | Why::Expected)
                    || offer.is_some_and(|(_, offer)| offer.private)
            });
            let told = task.is_some_and(|task| task.by.is_some());
            let away = task.is_some_and(|task| {
                matches!(task.why, Why::Duty | Why::Late | Why::Asked | Why::Expected)
            });
            // For a cake one finishes what one is at, and comes then.
            if cake && !eats && !away && (excused || told) {
                let now = self.state.step;
                let task = other.task(Activity::Eat { meal }, Why::Called, None, now);
                other.queue.insert(1, task);
            } else if !eats && !excused {
                let comes = |world: &mut Self| {
                    !ruled || world.state.chance.percent(other.conforms() / 2 + 50)
                };
                if !told && comes(self) {
                    self.stop(id, &mut other);
                    let now = self.state.step;
                    let task = other.task(Activity::Eat { meal }, Why::Called, None, now);
                    other.queue.insert(0, task);
                } else if ruled {
                    self.break_rule(id, &other, home, Rule::Dinner);
                    person.mind(id, -2, Deed::BrokeRule);
                }
            }
            self.state.people.insert(id, other);
        }
        debug_assert!(!self.state.people.contains_key(&cook), "the cook acts");
    }
}
