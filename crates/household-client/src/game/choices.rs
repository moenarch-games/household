//! What somebody can be told to do with what was clicked.

use crate::words;
use household_sim::catalogue::{Kind, Service, Skill, Tends};
use household_sim::circle::Circle;
use household_sim::family::{Kin, WAITS};
use household_sim::feast::CAKE;
use household_sim::grid::Spot;
use household_sim::home::{HouseholdId, LotId, ObjectId, Switch, ThingId, ThingKind};
use household_sim::pass::Terms;
use household_sim::person::PersonId;
use household_sim::task::{Activity, Manner};
use household_sim::work::{Hours, Line};
use household_sim::world::{Command, Refusal, World};

/// What is under the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Person(PersonId),
    Object(ObjectId),
    Thing(ThingId),
    Floor(Spot),
}

/// What a choice does.
#[derive(Clone, Debug, PartialEq)]
pub enum Deed {
    Tell(Activity),
    Lamp(ObjectId, Switch),
    Select(PersonId),
    Ask(Command),
    /// Everybody at home comes to this meal.
    Call(ThingId),
    LookIn(HouseholdId),
}

/// A choice: what it is called, a remark, and what it does.
pub type Offered = (String, String, Deed);

pub fn title(sim: &World, lot: LotId, hit: Hit) -> String {
    match hit {
        Hit::Person(id) => sim.person(id).map_or(String::new(), |p| p.name.clone()),
        Hit::Object(id) => {
            let found = sim.lot(lot).and_then(|l| l.object(sim.catalogue(), id));
            found.map_or(String::new(), |(object, kind)| match &object.made {
                Some(made) => {
                    let good = words::quality(i32::from(made.quality));
                    let lent = if object.loan.is_some() { ", lent" } else { "" };
                    format!("{} by {}, {good}{lent}", kind.name, made.name)
                }
                None => match object.ground(kind) {
                    Some(ground) => format!("{}, {}", kind.name, words::ground(ground)),
                    None => kind.name.clone(),
                },
            })
        }
        Hit::Thing(id) => {
            let thing = sim.lot(lot).and_then(|l| l.things.get(&id));
            thing.map_or(String::new(), |thing| words::thing(&thing.kind))
        }
        Hit::Floor(_) => "Here".into(),
    }
}

/// Whether something grows on what is under the pointer.
pub fn grows(sim: &World, lot: LotId, hit: Hit) -> bool {
    let Hit::Object(id) = hit else { return false };
    let found = sim.lot(lot).and_then(|l| l.object(sim.catalogue(), id));
    found.is_some_and(|(_, kind)| kind.grows.is_some())
}

/// What a kind's own offers give, in a few words.
fn remark(kind: &Kind, offer: usize) -> String {
    let offer = &kind.offers[offer];
    let (most, _) = offer
        .gives
        .iter()
        .copied()
        .filter(|&(_, by)| by > 0)
        .max_by_key(|&(_, by)| by)
        .unzip();
    let mut words = most.map_or(String::new(), |need| {
        format!("for {}", words::need(need).to_lowercase())
    });
    if let Some(skill) = offer.skill {
        words = format!("{words}, {}", words::skill(skill).to_lowercase());
    }
    if offer.earns.is_some() {
        words = if offer.makes.is_some() {
            "goes to the nearest free place".into()
        } else {
            "each more fetches less for a while".into()
        };
    }
    if let Some(work) = offer.tends {
        let days = kind.grows.map_or(0, |grows| grows.days);
        words = match work {
            Tends::Sow => format!("ripe in {days} days or so, if it is watered"),
            Tends::Water => "lasts a day; dry it does not grow".into(),
            Tends::Harvest => "for the larder: dinners cost less, and are better".into(),
        };
    }
    if offer.heard {
        words.push_str(", heard in the whole room");
    } else if !offer.together.is_empty() {
        words.push_str(", more so with somebody");
    }
    if offer.private {
        words.push_str(", alone");
    }
    words
}

/// What one of two would show the other.
fn lesson(sim: &World, teacher: Option<PersonId>, learner: Option<PersonId>) -> &'static str {
    let of = |id: Option<PersonId>| sim.person(id?);
    let both = of(teacher).zip(of(learner));
    let skill = both.and_then(|(teacher, learner)| sim.lesson(teacher, learner));
    match skill {
        Some(Skill::Cooking) => "cooking; quicker than alone",
        Some(Skill::Painting) => "painting; quicker than alone",
        Some(Skill::Learning) => "what is in the books",
        Some(Skill::Music) => "music; quicker than alone",
        Some(Skill::Woodwork) => "woodwork; quicker than alone",
        Some(Skill::Gardening) => "what a garden needs",
        None => "",
    }
}

/// What somebody could join or leave, with when it meets and what is expected there.
pub fn circles(sim: &World, id: PersonId) -> Vec<Offered> {
    let Some(person) = sim.person(id) else {
        return Vec::new();
    };
    let each = Circle::ALL.into_iter().map(|circle| {
        let member = person.circles.contains(&circle);
        let (day, from, _) = circle.meets();
        let strict = if sim.is_strict(circle) {
            "whoever stays away is not forgiven soon"
        } else {
            "they take it easy"
        };
        let when = format!("{}s {}", words::DAYS[day as usize], words::clock(from));
        let note = match sim.may_join(id, circle) {
            Err(because) if !member => format!("{when}; {because}"),
            _ => format!("{when}; {strict}"),
        };
        let name = words::circle(circle).to_lowercase();
        let (words, ask) = if member {
            (
                format!("Leave the {name}"),
                Command::Leave { person: id, circle },
            )
        } else {
            (
                format!("Join the {name}"),
                Command::Join { person: id, circle },
            )
        };
        (words, note, Deed::Ask(ask))
    });
    each.collect()
}

/// What can be changed about somebody's work.
pub fn work(sim: &World, id: PersonId) -> Vec<Offered> {
    let mut all: Vec<Offered> = Vec::new();
    let Some(person) = sim.person(id) else {
        return all;
    };
    // School is not chosen.
    if person.is_child() {
        return all;
    }
    if let Some(job) = &person.job {
        for hours in Hours::ALL.into_iter().filter(|&hours| hours != job.hours) {
            let mut then = job.clone();
            then.hours = hours;
            let counts = match hours {
                Hours::Long => " and supper, counts for them",
                Hours::Short => ", counts against them",
                Hours::Full => "",
            };
            let until = words::clock(u64::from(then.leaves()));
            let note = format!("until {until}, ${} a week{counts}", then.weekly());
            let ask = Command::Hours { person: id, hours };
            all.push((words::hours(hours).into(), note, Deed::Ask(ask)));
        }
    }
    let here = person.job.as_ref().map(|job| job.line);
    for line in Line::ALL.into_iter().filter(|&line| Some(line) != here) {
        let job = household_sim::work::Job::new(line, 0);
        let asks = match (line.skill(), sim.may_take(person, line)) {
            (Some(skill), Err(_)) => format!(
                "asks for {} {}",
                words::skill(skill).to_lowercase(),
                household_sim::work::ENTRY
            ),
            _ => format!(
                "as {}, ${} a week",
                job.title().to_lowercase(),
                job.weekly()
            ),
        };
        let hours = format!("{}–{}", job.from / 60, job.leaves() / 60);
        let ask = Command::TakeJob { person: id, line };
        // Neighbours who are there already will get to know them.
        let there = sim.state.people.values().find(|other| {
            other.household != person.household
                && other.job.as_ref().is_some_and(|job| job.line == line)
        });
        let with = there.map_or(String::new(), |other| {
            format!(", {} works there", other.name)
        });
        let note = format!("{asks}, {hours}{with}");
        all.push((words::line(line).into(), note, Deed::Ask(ask)));
    }
    if person.job.is_some() {
        let note = "to have the days free".to_owned();
        all.push((
            "Give up work".into(),
            note,
            Deed::Ask(Command::GiveUpJob(id)),
        ));
    }
    all
}

/// Asking somebody over, with when they would come or why not.
fn ask_over(sim: &World, by: PersonId, guest: PersonId) -> Offered {
    let name = sim.person(guest).map_or("somebody", |p| &p.name);
    let note = match sim.would_come(guest, by) {
        Ok(()) => {
            let ours = sim.person(by).map(|p| p.household);
            let likely = ours.and_then(|ours| sim.likely(ours, guest));
            likely.map_or("would come".into(), |likely| {
                let brings = words::thanks(sim, likely.thanks, false);
                format!("${} more; {brings}", likely.costs)
            })
        }
        Err(because) => because.to_string(),
    };
    let ask = Command::Ask { by, guest };
    (format!("Ask {name} over"), note, Deed::Ask(ask))
}

/// Who would move if two married.
fn wedding(sim: &World, by: Option<PersonId>, with: PersonId) -> String {
    let of = |id: PersonId| Some((id, sim.person(id)?));
    let both = by.and_then(of).zip(of(with));
    let moves = both.and_then(|(one, other)| sim.may_marry(one, other).ok()?);
    let mover = moves.and_then(|id| Some((id, &sim.person(id)?.name)));
    match mover {
        Some((id, name)) if Some(id) == by => format!("{name} moves out, to their home"),
        Some((_, name)) => format!("{name} moves in with you"),
        None => "for good, if it goes well".into(),
    }
}

/// Having a child with whom somebody is married to.
fn child(sim: &World, by: PersonId, with: PersonId) -> Option<Offered> {
    let note = match sim.may_have_child(by) {
        Ok(other) if other == with => {
            format!("born or adopted; comes in {WAITS} days, old enough for school")
        }
        Err(because @ (Refusal::Unwilling | Refusal::TooMany)) => because.to_string(),
        _ => return None,
    };
    let spouse = sim.person(by)?.kin.get(&with) == Some(&Kin::Spouse);
    let ask = Deed::Ask(Command::HaveChild(by));
    spouse.then(|| ("Have a child together".into(), note, ask))
}

/// Who of a household could be asked over, and by whom: the selected one, or else whoever of the
/// player's is at home and best liked by them.
pub fn over(
    sim: &World,
    selected: Option<PersonId>,
    ours: HouseholdId,
    theirs: HouseholdId,
) -> Vec<Offered> {
    let is_free = |id: &PersonId| sim.person(*id).is_some_and(|p| p.lot().is_some());
    let all = sim.members(theirs).filter_map(|(guest, person)| {
        let best = sim.members(ours).map(|(id, _)| id).filter(is_free);
        let best = best.max_by_key(|&id| person.liking(id));
        let by = selected.filter(is_free).or(best)?;
        Some(ask_over(sim, by, guest))
    });
    let mut all: Vec<Offered> = all.collect();
    if all.is_empty() {
        let note = "nobody is at home to ask them".to_owned();
        all.push(("Look in there".into(), note, Deed::LookIn(theirs)));
    }
    all
}

/// What can be done with something made: it can go to a neighbour, or come back.
fn hand_over(sim: &World, ours: HouseholdId, id: ObjectId) -> Vec<Offered> {
    let mut all = Vec::new();
    let lot = sim.lot_of(id).and_then(|lot| sim.lot(lot));
    let Some((lot, object)) = lot.and_then(|lot| Some((lot, lot.objects.get(&id)?))) else {
        return all;
    };
    if object.loan.is_some_and(|loan| loan.from == ours) {
        let note = "it is at home again at once".to_owned();
        let back = Deed::Ask(Command::CallBack(id));
        all.push(("Take it back".into(), note, back));
    }
    if lot.owner != Some(ours) || object.made.is_none() || object.loan.is_some() {
        return all;
    }
    let others = || sim.state.households.keys().filter(|&&to| to != ours);
    let near = || others().filter(|&&to| sim.together(ours, to).is_some());
    for &to in near() {
        for terms in Terms::ALL {
            let note = match (terms, sim.would_take(to, ours, object, terms)) {
                (_, Err(because)) => because.to_string(),
                (Terms::Sell, Ok(price)) => {
                    format!("they would pay ${price}, and like it less from a friend")
                }
                (Terms::Lend, Ok(_)) => "for two weeks, one at a time; it stays yours".into(),
                (Terms::Give, Ok(_)) => "they will not forget it soon".into(),
            };
            let words = format!(
                "{} it to {}",
                words::terms(terms),
                words::household(sim, to)
            );
            let object = id;
            all.push((words, note, Deed::Ask(Command::Hand { object, to, terms })));
        }
    }
    if let (None, Some(&to)) = (near().next(), others().next()) {
        let note = "while a neighbour is here, or one of you there".to_owned();
        let (object, terms) = (id, Terms::Give);
        let hand = Deed::Ask(Command::Hand { object, to, terms });
        all.push(("Give, lend or sell it".into(), note, hand));
    }
    all
}

/// Everything `person` can do there.
pub fn choices(
    sim: &World,
    lot: LotId,
    ours: HouseholdId,
    person: Option<PersonId>,
    hit: Hit,
) -> Vec<Offered> {
    let mut all: Vec<Offered> = Vec::new();
    let mut tell = |words: &str, note: String, what: Activity| {
        all.push((words.to_owned(), note, Deed::Tell(what)));
    };
    let home = sim.lot(lot);
    match hit {
        Hit::Object(id) => {
            let Some((object, kind)) = home.and_then(|l| l.object(sim.catalogue(), id)) else {
                return all;
            };
            for (i, offer) in kind.offers.iter().enumerate() {
                if let Some(verb) = &offer.verb {
                    tell(
                        verb,
                        remark(kind, i),
                        Activity::Use {
                            object: id,
                            offer: i as u8,
                        },
                    );
                }
            }
            if kind.serves(Service::Hob) {
                let cook = person.and_then(|id| Some((id, sim.person(id)?)));
                let feted = cook.map_or(Vec::new(), |(id, cook)| sim.cake_for(id, cook, lot));
                let note = if feted.is_empty() {
                    "takes groceries, a worktop and a while".into()
                } else {
                    let whom = words::names(sim, &feted);
                    format!("with a cake for {whom}: ${CAKE} more")
                };
                tell("Cook for everybody", note, Activity::Cook { hob: Some(id) });
            }
            if kind.serves(Service::ColdStore) {
                tell(
                    "Have a bite",
                    "quick and cold".into(),
                    Activity::Snack { store: Some(id) },
                );
            }
            // What stands on it can be meant as well.
            let things = home.into_iter().flat_map(|l| &l.things);
            for (&thing, it) in things {
                if matches!(it.at, household_sim::home::At::Slot { object, .. } if object == id) {
                    let words = words::thing(&it.kind);
                    match it.kind {
                        ThingKind::Meal { .. } => {
                            tell("Eat from the pot", words, Activity::Eat { meal: thing })
                        }
                        ThingKind::Dirty { .. } => {
                            tell("Wash up", words, Activity::Clear { thing })
                        }
                        ThingKind::Helping { .. } => {}
                    }
                }
            }
            if kind.shape.lamp.is_some() {
                let switches = [
                    (Switch::On, "Leave it on", "day and night"),
                    (Switch::Off, "Leave it off", ""),
                    (
                        Switch::ByItself,
                        "Let it see to itself",
                        "on when it is dark and somebody is up",
                    ),
                ];
                for (switch, words, note) in switches {
                    if object.switch != switch {
                        all.push((words.into(), note.into(), Deed::Lamp(id, switch)));
                    }
                }
            }
        }
        Hit::Thing(id) => match home.and_then(|l| l.things.get(&id)).map(|thing| thing.kind) {
            Some(ThingKind::Meal { .. }) => tell(
                "Eat from it",
                "a warm helping".into(),
                Activity::Eat { meal: id },
            ),
            Some(ThingKind::Dirty { .. }) => tell(
                "Wash up",
                "at the kitchen sink".into(),
                Activity::Clear { thing: id },
            ),
            _ => {}
        },
        Hit::Person(with) => {
            let listen = Activity::Listen { to: with };
            tell(
                "Listen to them play",
                "for as long as they do".into(),
                listen,
            );
            for manner in Manner::ALL {
                let note = match manner {
                    Manner::Chat => "about this and that",
                    Manner::Joke => "best when they are in a good mood",
                    Manner::Listen => "slow, but it mends things",
                    Manner::Quarrel => "about what is wrong between them",
                    Manner::Teach => lesson(sim, person, Some(with)),
                    Manner::Learn => lesson(sim, Some(with), person),
                    Manner::Court => "then they are a couple",
                    Manner::Propose => &wedding(sim, person, with),
                    Manner::Congratulate => "it is their day",
                };
                tell(
                    words::manner(manner),
                    note.into(),
                    Activity::Talk { with, manner },
                );
            }
        }
        Hit::Floor(to) => {
            tell("Go here", String::new(), Activity::Go { to });
            tell("Go home", "and thank them".into(), Activity::GoHome);
        }
    }
    // Whoever is told has to be where the pointer is.
    let there = person.filter(|&id| sim.person(id).is_some_and(|p| p.lot() == Some(lot)));
    all.retain(|(_, _, deed)| match deed {
        // What only the other's liking stands in the way of is shown, and refused with the reason.
        Deed::Tell(what) => there.is_some_and(|person| {
            matches!(
                sim.can(person, what),
                Ok(()) | Err(Refusal::Unwilling | Refusal::TooMany | Refusal::NeededAtHome)
            )
        }),
        _ => true,
    });
    let pot = |id: &ThingId| {
        let kind = home.and_then(|l| l.things.get(id)).map(|thing| &thing.kind);
        matches!(kind, Some(ThingKind::Meal { portions, .. }) if *portions > 1)
    };
    let call = all.iter().find_map(|(_, _, deed)| match deed {
        Deed::Tell(Activity::Eat { meal }) if pot(meal) => Some(*meal),
        _ => None,
    });
    if let Some(meal) = call {
        let note = "a dinner together does them all good".to_owned();
        all.insert(0, ("Call everybody to eat".into(), note, Deed::Call(meal)));
    }
    if let Hit::Object(id) = hit {
        all.extend(hand_over(sim, ours, id));
    }
    if let Hit::Person(id) = hit {
        let theirs = sim.person(id).map(|p| p.household);
        if theirs == Some(ours) {
            all.extend(person.and_then(|by| child(sim, by, id)));
            all.push(("See how they are".into(), String::new(), Deed::Select(id)));
        } else {
            let by = person.filter(|&by| sim.person(by).is_some_and(|p| p.lot().is_some()));
            all.extend(by.map(|by| ask_over(sim, by, id)));
            let visit = sim.person(id).and_then(|p| p.visit);
            if visit.is_some_and(|visit| visit.host == ours) {
                let note = "they will remember it".to_owned();
                all.push((
                    "Send them home".into(),
                    note,
                    Deed::Ask(Command::SendHome(id)),
                ));
            }
        }
    }
    all
}
