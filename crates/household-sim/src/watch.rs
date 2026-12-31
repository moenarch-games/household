//! Looking on for days without touching anything: how the needs ran, what the time went on, what
//! was given up and why, and whether anybody was stuck.

use crate::catalogue::{Need, Service, Skill};
use crate::pass::Terms;
use crate::person::{DAY, HOUR, LOW, Person, PersonId};
use crate::task::{Activity, Setback, Step};
use crate::world::{Event, World};
use serde::Serialize;
use std::collections::BTreeMap;

/// How one need ran.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Ran {
    /// Percent.
    pub average: i32,
    pub least: i32,
    /// Percent of the time below [`LOW`].
    pub low: i32,
}

/// What a person's days were like.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Days {
    pub name: String,
    pub needs: BTreeMap<Need, Ran>,
    pub mood: i32,
    /// Minutes a day.
    pub time: BTreeMap<&'static str, i32>,
    pub done: u32,
    pub given_up: u32,
    pub accidents: u32,
    pub collapses: u32,
    pub worked: u32,
    pub missed_work: u32,
    /// Times they were a guest, how it was on the whole, and doors that stayed shut.
    pub visits: u32,
    pub went: i32,
    pub turned_away: u32,
    /// Meals eaten from a pot.
    pub meals: u32,
    /// What came of the days: skills, the step at work, wishes that came true, and the one now.
    pub skills: BTreeMap<Skill, i32>,
    pub work: String,
    pub met: Vec<String>,
    pub wish: String,
    /// The longest they stood or waited in one place without doing anything, in minutes.
    pub longest_idle: i32,
}

/// What came of looking on.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Report {
    pub days: u64,
    pub people: Vec<Days>,
    /// How often something was given up, by what it was and why.
    pub setbacks: BTreeMap<String, u32>,
    /// What went from one home to another.
    pub handed: BTreeMap<Terms, u32>,
    pub talks_well: u32,
    pub talks_badly: u32,
    pub money: (i32, i32),
    pub hash: String,
}

#[derive(Default)]
struct Sums {
    needs: [(i64, i32, i64); 7],
    mood: i64,
    time: BTreeMap<&'static str, i64>,
    idle: i64,
    looks: i64,
    place: Option<crate::grid::Spot>,
    days: Days,
}

/// What somebody spends their time on now.
#[must_use]
pub fn pastime(world: &World, person: &Person) -> &'static str {
    if person.is_at_work() {
        return "at work";
    }
    if person.is_away() {
        return "with a circle";
    }
    if person.lot().is_none() {
        return "walking";
    }
    if world.is_asleep(person) {
        return "asleep";
    }
    if person.heeds.is_some() && person.queue.first().and_then(|t| t.acting()).is_none() {
        return "talking";
    }
    let Some(task) = person.queue.first() else {
        return "idle";
    };
    match task.step {
        Step::Walk { .. } => return "walking",
        Step::Wait { .. } => return "waiting",
        _ => {}
    }
    match task.what {
        Activity::Cook { .. } => "cooking",
        Activity::Eat { .. } | Activity::Snack { .. } => "eating",
        Activity::Clear { .. } => "cleaning up",
        Activity::Talk { .. } => "talking",
        Activity::Listen { .. } => "listening",
        Activity::Linger if person.heeds.is_some() => "talking",
        Activity::Linger | Activity::Go { .. } | Activity::Drop => "idle",
        Activity::Work | Activity::Visit { .. } | Activity::Meet { .. } | Activity::GoHome => {
            "walking"
        }
        Activity::Use { object, offer } => {
            let lot = person.lot();
            let offer = lot.and_then(|lot| world.offer(lot, Some((object, offer))));
            match offer.map(|(_, offer)| (offer.service, offer)) {
                Some((Some(Service::Wash | Service::Toilet), _)) => "washing",
                Some((Some(Service::Seat), _)) => "resting",
                Some((_, offer)) if offer.tends.is_some() => "gardening",
                Some((_, offer)) if offer.heard => "playing music",
                Some((_, offer)) if offer.earns.is_some() => "making things",
                Some((_, offer)) if !offer.together.is_empty() => "games and dancing",
                _ => "pastimes",
            }
        }
    }
}

/// A word for what somebody meant to do.
#[must_use]
pub fn word(world: &World, what: &Activity) -> String {
    match *what {
        Activity::Use { object, .. } => {
            let mut lots = world.state.lots.values();
            let it = lots.find_map(|lot| lot.objects.get(&object));
            it.map_or("something gone".into(), |object| object.kind.to_string())
        }
        Activity::Cook { .. } => "cook".into(),
        Activity::Snack { .. } => "snack".into(),
        Activity::Eat { .. } => "eat".into(),
        Activity::Clear { .. } => "clear".into(),
        Activity::Talk { .. } => "talk".into(),
        Activity::Listen { .. } => "listen".into(),
        Activity::Work => "go to work".into(),
        Activity::Visit { .. } => "go next door".into(),
        Activity::GoHome => "go home".into(),
        Activity::Meet { circle } => format!("meet {circle:?}"),
        Activity::Go { .. } => "go".into(),
        Activity::Drop => "sleep on the floor".into(),
        Activity::Linger => "linger".into(),
    }
}

/// Lets a world go on by itself for some days and reports on it.
pub fn watch(world: &mut World, days: u64) -> Report {
    let mut sums: BTreeMap<PersonId, Sums> = BTreeMap::new();
    let mut report = Report {
        days,
        ..Report::default()
    };
    let money = |world: &World| {
        world
            .state
            .households
            .values()
            .map(|h| h.money - h.owed)
            .sum()
    };
    report.money.0 = money(world);
    world.take_events();
    for step in 0..days * DAY {
        world.step();
        for event in world.take_events() {
            note(world, &mut sums, &mut report, event);
        }
        if !step.is_multiple_of(10) {
            continue;
        }
        for (&id, person) in &world.state.people {
            let sum = sums.entry(id).or_default();
            if sum.looks == 0 {
                sum.needs = [(0, 100, 0); 7];
                sum.days.name.clone_from(&person.name);
            }
            sum.looks += 1;
            sum.mood += i64::from(person.mood());
            for (slot, need) in sum.needs.iter_mut().zip(Need::ALL) {
                let now = person.needs.of(need);
                *slot = (
                    slot.0 + i64::from(now),
                    slot.1.min(now),
                    slot.2 + i64::from(now < LOW),
                );
            }
            let does = pastime(world, person);
            *sum.time.entry(does).or_default() += 1;
            let stands =
                matches!(does, "idle" | "waiting" | "walking") && sum.place == Some(person.spot);
            sum.idle = if stands { sum.idle + 1 } else { 0 };
            sum.days.longest_idle = sum.days.longest_idle.max(sum.idle as i32);
            sum.place = Some(person.spot);
        }
    }
    report.money.1 = money(world);
    for (&id, person) in &world.state.people {
        let days = &mut sums.entry(id).or_default().days;
        days.skills = Skill::ALL.map(|s| (s, person.skill(s))).into();
        days.work = (person.job.as_ref()).map_or("no work".into(), |job| {
            format!("{} at {}", job.title(), job.standing)
        });
        days.met = (person.met.iter())
            .map(|met| format!("{:?} on day {}", met.what, met.day))
            .collect();
        days.wish = person.wish.map_or(String::new(), |wished| {
            let (has, of) = world.progress(id, person, &wished);
            format!("{:?} {has}/{of}", wished.what)
        });
    }
    report.hash = format!("{:016x}", world.hash());
    report.people = (sums.into_values())
        .map(|sum| {
            let looks = sum.looks.max(1);
            let mut days = sum.days;
            days.mood = (sum.mood / looks) as i32;
            days.needs = (Need::ALL.into_iter().zip(sum.needs))
                .map(|(need, (all, least, low))| {
                    let (average, low) = ((all / looks) as i32, (low * 100 / looks) as i32);
                    (
                        need,
                        Ran {
                            average,
                            least,
                            low,
                        },
                    )
                })
                .collect();
            let a_day = |minutes: i64| (minutes * 24 * 60 / looks) as i32;
            days.time = sum
                .time
                .into_iter()
                .map(|(what, n)| (what, a_day(n)))
                .collect();
            days
        })
        .collect();
    report
}

fn note(world: &World, sums: &mut BTreeMap<PersonId, Sums>, report: &mut Report, event: Event) {
    let mut days =
        |id: PersonId, with: &dyn Fn(&mut Days)| with(&mut sums.entry(id).or_default().days);
    match event {
        Event::Setback {
            person,
            what,
            because,
            ..
        } => {
            if because != Setback::Pressing {
                days(person, &|d| d.given_up += 1);
            }
            let words = format!("{} – {because:?}", word(world, &what));
            *report.setbacks.entry(words).or_default() += 1;
        }
        Event::Done { person, what } => {
            days(person, &|d| d.done += 1);
            if matches!(what, Activity::Eat { .. }) {
                days(person, &|d| d.meals += 1);
            }
        }
        Event::Said { well: true, .. } => report.talks_well += 1,
        Event::Said { .. } => report.talks_badly += 1,
        Event::Accident(id) => days(id, &|d| d.accidents += 1),
        Event::FellAsleep(id) => days(id, &|d| d.collapses += 1),
        Event::CameHome(id) => days(id, &|d| d.worked += 1),
        Event::MissedWork(id) => days(id, &|d| d.missed_work += 1),
        Event::CameOver { guest, .. } => days(guest, &|d| d.visits += 1),
        Event::WentHome { guest, went, .. } => days(guest, &|d| d.went += i32::from(went)),
        Event::TurnedAway { guest, .. } => days(guest, &|d| d.turned_away += 1),
        Event::Handed { terms, .. } => {
            *report.handed.entry(terms).or_default() += 1;
        }
        Event::Asked { .. }
        | Event::DidNotCome { .. }
        | Event::Offered { .. }
        | Event::BroughtBack { .. }
        | Event::Furnished { .. }
        | Event::Provided { .. }
        | Event::Housed { .. }
        | Event::Paid { .. }
        | Event::Sold { .. }
        | Event::Bills { .. }
        | Event::LeftForWork(_)
        | Event::Woken(_)
        | Event::TookJob(_)
        | Event::SteppedUp(_)
        | Event::SteppedDown(_)
        | Event::Dismissed(_)
        | Event::Better { .. }
        | Event::Fulfilled { .. }
        | Event::GaveUpWish { .. }
        | Event::EveningOver { .. }
        | Event::Kept { .. }
        | Event::Harvested { .. }
        | Event::Withered { .. }
        | Event::BrokeRule { .. }
        | Event::CastOut { .. }
        | Event::Paired { .. }
        | Event::Married { .. }
        | Event::Parted { .. }
        | Event::ChildCame { .. }
        | Event::GrewUp(_)
        | Event::OutOfTouch { .. }
        | Event::DayComing { .. }
        | Event::DayOver { .. }
        | Event::Taken { .. } => {}
    }
}

/// Steps in some hours, for whoever watches for less than a day.
#[must_use]
pub const fn hours(hours: u64) -> u64 {
    hours * HOUR
}
