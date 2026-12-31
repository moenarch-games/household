//! Birthdays and wedding days: who thinks of them, the cake, and what it is to be forgotten.

use household_sim::catalogue::Need;
use household_sim::family::Kin;
use household_sim::feast::{BAKES, Feast, YEAR, born};
use household_sim::home::ThingKind;
use household_sim::person::{DAY, Deed, HOUR, Moment, Person, PersonId, Trait, Whereabouts};
use household_sim::street::Welcome;
use household_sim::task::{Activity, Manner};
use household_sim::{Catalogue, Command, Event, PlayerId, Refusal, World, starter};

const ME: PlayerId = PlayerId(1);

fn named(world: &World, name: &str) -> PersonId {
    let mut all = world.state.people.iter();
    *all.find(|(_, p)| p.name == name).unwrap().0
}

fn person(world: &mut World, id: PersonId) -> &mut Person {
    world.state.people.get_mut(&id).unwrap()
}

fn feels(world: &World, id: PersonId, what: Moment) -> bool {
    world.state.people[&id].felt.iter().any(|f| f.what == what)
}

fn remembers(world: &World, id: PersonId, other: PersonId, deed: Deed) -> bool {
    let feeling = world.state.people[&id].feelings.get(&other);
    feeling.is_some_and(|f| f.past.iter().any(|past| past.deed == deed))
}

fn until(world: &mut World, step: u64) -> Vec<Event> {
    let mut all = Vec::new();
    while world.state.step < step {
        world.step();
        all.extend(world.take_events());
    }
    all
}

/// The first home on Ines's birthday, in the morning.
fn birthday(seed: u64) -> (World, PersonId) {
    let mut world = starter::start(seed, ME, Catalogue::own());
    let ines = named(&world, "Ines");
    let day = u64::from(world.state.people[&ines].born);
    until(&mut world, day * DAY + 5 * HOUR);
    assert_eq!(
        world.state.people[&ines].feted.as_ref().unwrap().what,
        Feast::Birthday
    );
    (world, ines)
}

#[test]
fn a_day_comes_round_every_four_weeks_and_is_said_before() {
    let mut world = starter::start(3, ME, Catalogue::own());
    let (ines, mika) = (named(&world, "Ines"), named(&world, "Mika"));
    let mut said = Vec::new();
    while world.state.step < (YEAR + 5) * DAY {
        world.step();
        for event in world.take_events() {
            if let Event::DayComing {
                whose,
                what: Feast::Birthday,
                tomorrow,
            } = event
                && whose == ines
            {
                said.push((world.day(), tomorrow));
            }
        }
    }
    assert_eq!(
        said,
        [(3, true), (4, false), (31, true), (32, false)],
        "the day before, and on the day"
    );
    // A child is grown up on their birthday.
    let mika = &world.state.people[&mika];
    assert!(!mika.is_child());
    assert_eq!(mika.born, born(0, 6));
    assert_eq!(u64::from(mika.born), 22);
}

#[test]
fn the_family_thinks_of_it_and_the_careless_have_to_be_told() {
    let (mut world, ines) = birthday(3);
    let (teo, marlo) = (named(&world, "Teo"), named(&world, "Marlo"));
    assert!(world.state.people[&marlo].is(Trait::Careless));
    // Nobody bakes: what counts is a word.
    world.state.households.values_mut().for_each(|home| {
        home.welcome = Welcome::Nobody;
    });
    let day = world.day();
    while world.state.step < (day + 1) * DAY {
        for person in world.state.people.values_mut() {
            person.needs.set(Need::Food, 100);
        }
        world.step();
    }
    let by = &world.state.people[&ines].feted.as_ref().unwrap().by;
    println!("{by:?}");
    assert!(by.contains(&teo));
    assert!(!by.contains(&marlo), "he forgot");
    assert!(feels(&world, ines, Moment::Celebrated));
    assert!(remembers(&world, ines, teo, Deed::ThoughtOfDay));
    let liked = world.state.people[&ines].liking(marlo);
    let events = until(&mut world, (day + 1) * DAY + 5 * HOUR);
    assert!(remembers(&world, ines, marlo, Deed::ForgotDay));
    assert!(world.state.people[&ines].liking(marlo) < liked);
    assert!(events.iter().any(|event| matches!(event,
        Event::DayOver { whose, missed, .. } if *whose == ines && missed == &[marlo])));
}

#[test]
fn whoever_is_told_to_congratulates_once() {
    let (mut world, ines) = birthday(5);
    let day = world.day();
    until(&mut world, day * DAY + 10 * HOUR);
    let marlo = named(&world, "Marlo");
    let what = Activity::Talk {
        with: ines,
        manner: Manner::Congratulate,
    };
    let home = world.home_of(world.state.people[&ines].household).unwrap();
    let here = world.state.lots[&home].gate.middle();
    for id in [ines, marlo] {
        let person = person(&mut world, id);
        (person.at, person.spot) = (Whereabouts::Lot(home), here);
        person.needs = Default::default();
        person.queue.clear();
        person.shuns.clear();
        person.job = None;
    }
    let order = Command::Order {
        person: marlo,
        what,
    };
    world.apply(ME, &order).unwrap();
    let step = world.state.step;
    until(&mut world, step + 2 * HOUR);
    let day = world.state.people[&ines].feted.as_ref().unwrap();
    assert!(day.by.contains(&marlo));
    assert_eq!(world.can(marlo, &what), Err(Refusal::NotPossible));
    // On any other day there is nothing to say.
    let teo = named(&world, "Teo");
    let to_teo = Activity::Talk {
        with: teo,
        manner: Manner::Congratulate,
    };
    assert!(world.can(marlo, &to_teo).is_err());
}

#[test]
fn a_cake_brings_everybody_to_the_table() {
    let (mut world, ines) = birthday(7);
    let ours = world.state.people[&ines].household;
    let home = world.home_of(ours).unwrap();
    let teo = named(&world, "Teo");
    let day = world.day();
    until(&mut world, day * DAY + BAKES * HOUR);
    // Everybody is at home and up for a dinner; nothing has been cooked yet.
    let here = world.state.lots[&home].gate.middle();
    for person in world.state.people.values_mut() {
        person.at = Whereabouts::Lot(home);
        person.spot = here;
        person.queue.clear();
        person.shuns.clear();
        person.circles.clear();
        person.job = None;
        person.needs = Default::default();
        person.needs.set(Need::Food, 45);
        let day = person.feted.as_mut();
        day.map(|day| (day.by.clear(), day.cake = false));
    }
    world.state.lots.get_mut(&home).unwrap().things.clear();
    let cook = &world.state.people[&teo];
    assert_eq!(world.cake_for(teo, cook, home), [ines]);
    let order = Command::Order {
        person: teo,
        what: Activity::Cook { hob: None },
    };
    world.apply(ME, &order).unwrap();
    let mut cake = false;
    while world.state.step < day * DAY + 20 * HOUR {
        world.step();
        cake |= (world.state.lots[&home].things.values())
            .any(|thing| matches!(thing.kind, ThingKind::Meal { cake: true, .. }));
    }
    assert!(cake, "there is a cake");
    let it = world.state.people[&ines].feted.as_ref().unwrap();
    println!("{it:?}");
    assert!(it.cake && it.by.len() >= 2, "they sat down together");
    assert!(feels(&world, ines, Moment::Celebrated));
    // One cake a day is enough.
    assert!(
        world
            .cake_for(teo, &world.state.people[&teo], home)
            .is_empty()
    );
}

#[test]
fn nobody_likes_to_be_forgotten() {
    let (mut world, ines) = birthday(9);
    let day = world.day();
    while world.state.step < (day + 1) * DAY + 5 * HOUR {
        // Nobody says a word all day.
        for id in world.state.people.keys().copied().collect::<Vec<_>>() {
            if id != ines {
                person(&mut world, id).traits = vec![Trait::Careless];
            }
        }
        if world.state.step < (day + 1) * DAY + 4 * HOUR - 2 {
            let day = person(&mut world, ines).feted.as_mut();
            day.map(|day| (day.by.clear(), day.cake = true));
        }
        world.step();
    }
    assert!(feels(&world, ines, Moment::Forgotten));
}

#[test]
fn a_wedding_day_is_between_two() {
    let mut world = starter::start(3, ME, Catalogue::own());
    let (ines, teo) = (named(&world, "Ines"), named(&world, "Teo"));
    let both = [ines, teo].map(|id| world.state.people[&id].wed);
    assert_eq!(both[0], both[1]);
    let day = u64::from(both[0].unwrap());
    assert_eq!(
        world.state.people[&ines].feast_on(day),
        Some(Feast::Wedding)
    );
    let events = until(&mut world, (day + 1) * DAY + 5 * HOUR);
    let said = events.iter().filter(|event| {
        matches!(
            event,
            Event::DayComing {
                what: Feast::Wedding,
                tomorrow: true,
                ..
            }
        )
    });
    assert_eq!(said.count(), 1, "a couple's day is one day");
    let missed = events.iter().filter_map(|event| match event {
        Event::DayOver {
            what: Feast::Wedding,
            missed,
            ..
        } => Some(missed),
        _ => None,
    });
    for missed in missed {
        println!("{missed:?}");
        assert!(missed.iter().all(|id| [ines, teo].contains(id)));
    }
    // Whoever parts has none any more.
    person(&mut world, ines).kin.insert(teo, Kin::Partner);
    assert_eq!(world.state.people[&ines].feast_on(day), None);
}

#[test]
fn the_family_stays_in_and_sits_down_together() {
    let (mut cakes, mut sat) = (0, 0);
    for seed in 1..=6 {
        let mut world = starter::street(seed, ME, Catalogue::own());
        let ines = named(&world, "Ines");
        let day = u64::from(world.state.people[&ines].born);
        until(&mut world, (day + 1) * DAY);
        let it = world.state.people[&ines].feted.as_ref().unwrap();
        let feasted = feels(&world, ines, Moment::Feasted);
        println!(
            "{seed}: {} thought of it, cake {}, a good dinner {feasted}",
            it.by.len(),
            it.cake
        );
        cakes += u32::from(it.cake);
        sat += u32::from(it.by.len() >= 3);
    }
    assert!(
        cakes >= 4 && sat >= 4,
        "{cakes} cakes, all three at home in {sat}"
    );
}

#[test]
fn a_sister_is_drawn_there_on_the_day() {
    let mut came = 0;
    for seed in 1..=6 {
        let mut world = starter::street(seed, ME, Catalogue::own());
        let (teo, juna) = (named(&world, "Teo"), named(&world, "Juna"));
        let day = u64::from(world.state.people[&teo].born);
        until(&mut world, (day + 1) * DAY);
        let it = world.state.people[&teo].feted.as_ref().unwrap();
        println!("{seed}: {} thought of it, cake {}", it.by.len(), it.cake);
        came += u32::from(it.by.contains(&juna));
    }
    assert!(came >= 2, "she came in {came} of 6 streets");
}
