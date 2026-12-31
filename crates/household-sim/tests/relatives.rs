//! Relatives who live apart: how long they may have no time for each other, and what it does then.

use household_sim::person::{DAY, Deed, HOUR, Moment, Person, PersonId, Whereabouts};
use household_sim::relatives::{A_WEEK, A_WHILE};
use household_sim::street::{ENOUGH, Welcome};
use household_sim::task::{Activity, Manner};
use household_sim::{Catalogue, Command, Event, PlayerId, Refusal, World, starter};

const ME: PlayerId = PlayerId(1);

/// The street of a new game, where Teo has a sister in the workshop.
fn street(seed: u64) -> (World, PersonId, PersonId) {
    let world = starter::street(seed, ME, Catalogue::own());
    let named = |name: &str| {
        let mut all = world.state.people.iter();
        *all.find(|(_, p)| p.name == name).unwrap().0
    };
    let (teo, juna) = (named("Teo"), named("Juna"));
    (world, teo, juna)
}

/// Every door stays shut, nobody is asked over, and no circle meets.
fn keep_apart(world: &mut World) {
    for home in world.state.households.values_mut() {
        home.welcome = Welcome::Nobody;
        home.owed = home.owed.max(1);
    }
    for person in world.state.people.values_mut() {
        person.circles.clear();
        person.asked = None;
    }
}

fn person(world: &mut World, id: PersonId) -> &mut Person {
    world.state.people.get_mut(&id).unwrap()
}

fn feels(world: &World, id: PersonId, what: Moment, with: PersonId) -> bool {
    let felt = &world.state.people[&id].felt;
    felt.iter().any(|f| f.what == what && f.with == Some(with))
}

fn remembers(world: &World, id: PersonId, other: PersonId, deed: Deed) -> bool {
    let past = &world.state.people[&id].feelings[&other].past;
    past.iter().any(|past| past.deed == deed)
}

#[test]
fn whom_they_have_no_time_for_in_more_than_a_week_they_miss() {
    let (mut world, teo, juna) = street(4);
    let both = [(teo, juna), (juna, teo)];
    let mut told = Vec::new();
    while world.state.step < u64::from(A_WEEK + 1) * DAY {
        keep_apart(&mut world);
        world.step();
        for event in world.take_events() {
            if let Event::OutOfTouch { by, other } = event {
                told.push((world.day() as u32, by, other));
            }
        }
        let missed = |&(id, other)| feels(&world, id, Moment::Missing, other);
        assert!(!both.iter().any(missed), "a week does no harm");
    }
    // The game says so while there is a day left.
    told.sort_unstable();
    let mut expected = both.map(|(by, other)| (A_WEEK, by, other));
    expected.sort_unstable();
    assert_eq!(told, expected);
    let before = both.map(|(id, other)| world.state.people[&id].liking(other));
    for _ in 0..3 * DAY {
        keep_apart(&mut world);
        world.step();
    }
    for ((id, other), before) in both.into_iter().zip(before) {
        assert!(feels(&world, id, Moment::Missing, other));
        assert!(remembers(&world, id, other, Deed::NoTime));
        assert!(world.state.people[&id].liking(other) < before);
    }
    // At noon she stands at his gate. That alone is not enough; a talk is, if it goes well.
    while world.state.step % DAY != 12 * HOUR {
        keep_apart(&mut world);
        world.step();
    }
    let home = world.home_of(world.state.people[&teo].household).unwrap();
    let here = world.state.lots[&home].gate.middle();
    let apart = |world: &World| world.apart(&world.state.people[&teo], juna);
    assert!(apart(&world) > Some(A_WEEK));
    for _ in 0..8 {
        for id in [teo, juna] {
            let person = person(&mut world, id);
            person.at = Whereabouts::Lot(home);
            person.spot = here;
            person.queue.clear();
            person.shuns.clear();
            person.job = None;
        }
        let what = Activity::Talk {
            with: juna,
            manner: Manner::Chat,
        };
        let order = Command::Order { person: teo, what };
        world.apply(ME, &order).unwrap();
        for _ in 0..HOUR / 2 {
            world.step();
        }
        if apart(&world) == Some(0) {
            break;
        }
    }
    for (id, other) in both {
        assert!(feels(&world, id, Moment::SeenAgain, other));
        assert!(!feels(&world, id, Moment::Missing, other));
        assert!(remembers(&world, id, other, Deed::KeptInTouch));
        assert_eq!(world.apart(&world.state.people[&id], other), Some(0));
    }
}

#[test]
fn relatives_see_to_it_themselves_that_they_have_time() {
    for seed in 4..8 {
        let (mut world, teo, juna) = street(seed);
        let (mut longest, mut again) = (0, 0);
        for _ in 0..28 * 24 {
            let was = world.apart(&world.state.people[&teo], juna).unwrap_or(0);
            for _ in 0..HOUR {
                world.step();
            }
            let is = world.apart(&world.state.people[&teo], juna).unwrap_or(0);
            longest = longest.max(is);
            again += u32::from(is < was && was >= A_WHILE);
        }
        println!("{seed}: apart for {longest} days at most, in touch again {again} times");
        assert!(longest <= 2 * A_WEEK, "{longest}");
    }
}

#[test]
fn relatives_do_not_count_who_owes_whom() {
    let (mut world, teo, juna) = street(4);
    for _ in 0..=HOUR {
        world.step();
    }
    let ours = world.state.people[&teo].household;
    let theirs = world.state.people[&juna].household;
    let guest = person(&mut world, juna);
    (guest.job, guest.asked) = (None, None);
    let home = world.state.households.get_mut(&theirs).unwrap();
    home.favours.insert(ours, 2 * ENOUGH as i16);
    assert_eq!(world.would_come(juna, teo), Err(Refusal::TooOften));
    // It has been a while: now she comes all the same.
    world.state.step += u64::from(A_WHILE) * DAY;
    assert!(world.longs_for(&world.state.people[&juna], teo));
    assert_eq!(world.would_come(juna, teo), Ok(()));
}
