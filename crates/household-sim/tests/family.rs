//! Families: couples, weddings and children.

use household_sim::catalogue::Skill;
use household_sim::circle::Rule;
use household_sim::family::{CHILDHOOD, Kin, WAITS};
use household_sim::person::{DAY, HOUR, Moment, Person, PersonId, Shun, Trait};
use household_sim::picture::Album;
use household_sim::save::Home;
use household_sim::task::{Activity, Manner};
use household_sim::wish::{Wish, Wished};
use household_sim::work::Line;
use household_sim::{Catalogue, Command, Event, PlayerId, Refusal, World, starter};

const ME: PlayerId = PlayerId(1);

fn street() -> World {
    let mut world = starter::street(4, ME, Catalogue::own());
    for person in world.state.people.values_mut() {
        if !person.is_child() {
            person.job = None;
        }
    }
    for home in world.state.households.values_mut() {
        home.money = 5000;
    }
    world
}

fn named(world: &World, name: &str) -> PersonId {
    let mut all = world.state.people.iter();
    *all.find(|(_, p)| p.name == name).unwrap().0
}

fn person(world: &mut World, id: PersonId) -> &mut Person {
    world.state.people.get_mut(&id).unwrap()
}

/// Both think of each other as well as this.
fn like(world: &mut World, one: PersonId, other: PersonId, liking: i32) {
    for (a, b) in [(one, other), (other, one)] {
        let now = world.state.people[&a].liking(b);
        person(world, a).like(b, liking - now, 60);
    }
}

fn talk(with: PersonId, manner: Manner) -> Activity {
    Activity::Talk { with, manner }
}

/// Puts two beside each other in the first one's home and has one speak to the other.
fn says(world: &mut World, by: PersonId, with: PersonId, manner: Manner) -> Vec<Event> {
    let (at, spot) = {
        let by = &world.state.people[&by];
        (by.at, by.spot)
    };
    let guest = person(world, with);
    (guest.at, guest.spot) = (at, spot);
    guest.queue.clear();
    person(world, by).queue.clear();
    // Nobody else has anything to say to them meanwhile.
    let later = world.state.step + DAY;
    for (&id, other) in &mut world.state.people {
        if id != by {
            other.shun(Shun::Person(with), later);
        }
    }
    world.take_events();
    let order = Command::Order {
        person: by,
        what: talk(with, manner),
    };
    world.apply(ME, &order).unwrap();
    let mut events = Vec::new();
    for _ in 0..HOUR / 2 {
        world.step();
        events.extend(world.take_events());
    }
    events
}

#[test]
fn a_child_goes_to_school_and_leaves_the_rest_to_the_grown_up() {
    let mut world = street();
    let mika = named(&world, "Mika");
    let ines = named(&world, "Ines");
    assert!(world.state.people[&mika].is_child());
    assert_eq!(world.state.people[&mika].kin[&ines], Kin::Parent);
    assert_eq!(world.state.people[&ines].kin[&mika], Kin::Child);
    let cook = Activity::Cook { hob: None };
    assert_eq!(world.can(mika, &cook), Err(Refusal::TooYoung));
    let job = Command::TakeJob {
        person: mika,
        line: Line::Buses,
    };
    assert_eq!(world.apply(ME, &job), Err(Refusal::TooYoung));
    let home = world.state.people[&mika].household;
    let knew = world.state.people[&mika].skill(Skill::Learning);
    let mut paid = false;
    let mut out = false;
    while world.day() < 3 {
        world.step();
        out |= world.state.people[&mika].is_at_work();
        let events = world.take_events();
        paid |= events
            .iter()
            .any(|event| matches!(event, Event::Paid { person, .. } if *person == mika));
    }
    assert!(out && !paid);
    assert!(world.state.people[&mika].skill(Skill::Learning) > knew);
    assert_eq!(world.members(home).count(), 4);
}

#[test]
fn only_the_grown_up_who_are_free_and_not_related_become_a_couple() {
    let mut world = street();
    let of = |name: &str| named(&world, name);
    let (ines, teo, marlo, mika) = (of("Ines"), of("Teo"), of("Marlo"), of("Mika"));
    let (juna, ruben) = (of("Juna"), of("Ruben"));
    let all = [ines, teo, marlo, mika, juna, ruben];
    for (i, &one) in all.iter().enumerate() {
        for &other in &all[i + 1..] {
            like(&mut world, one, other, 100);
        }
    }
    let may = |world: &World, a: PersonId, b: PersonId| {
        let of = |id| (id, &world.state.people[&id]);
        assert_eq!(
            world.could_pair(of(a), of(b)),
            world.could_pair(of(b), of(a))
        );
        world.may_court(of(a), of(b)).is_ok()
    };
    assert!(may(&world, marlo, juna) && may(&world, marlo, ruben));
    // Married, brother and sister.
    assert!(!may(&world, ines, juna) && !may(&world, juna, teo));
    // Nobody courts a child, nor whom they have seen grow up.
    for id in [ines, teo, marlo, juna, ruben] {
        assert!(!may(&world, id, mika));
    }
    let child = person(&mut world, mika);
    (child.age, child.job) = (Some(CHILDHOOD), None);
    for id in [ines, teo, marlo, juna, ruben] {
        assert!(!may(&world, id, mika));
    }
    // Those who were children together do, unless they are cousins or grew up in one home.
    person(&mut world, ruben).age = Some(CHILDHOOD + 3);
    person(&mut world, juna).age = Some(CHILDHOOD + 3);
    assert!(may(&world, mika, ruben));
    assert!(!may(&world, mika, juna), "their aunt");
    person(&mut world, ruben).age = Some(CHILDHOOD + 20);
    assert!(!may(&world, mika, ruben), "far older");
}

#[test]
fn two_who_are_fond_of_each_other_marry_and_move_together() {
    let mut world = street();
    let (marlo, juna) = (named(&world, "Marlo"), named(&world, "Juna"));
    let (ours, theirs) = {
        let of = |id: PersonId| world.state.people[&id].household;
        (of(marlo), of(juna))
    };
    let may = |world: &World, manner| {
        let of = |id| (id, &world.state.people[&id]);
        match manner {
            Manner::Court => world.may_court(of(marlo), of(juna)),
            _ => world.may_marry(of(marlo), of(juna)).map(|_| ()),
        }
    };
    like(&mut world, marlo, juna, 20);
    assert_eq!(may(&world, Manner::Court), Err(Refusal::Unwilling));
    like(&mut world, marlo, juna, 90);
    assert_eq!(may(&world, Manner::Propose), Err(Refusal::NotPossible));
    person(&mut world, marlo).wish = Some(Wished::new(Wish::Family, 0));
    let events = says(&mut world, marlo, juna, Manner::Court);
    assert!(
        events.iter().any(|e| matches!(e, Event::Paired { .. })),
        "{events:?}"
    );
    assert_eq!(
        world.state.people[&juna].partner(),
        Some((marlo, Kin::Partner))
    );
    assert_eq!(world.state.people[&juna].household, theirs);
    like(&mut world, marlo, juna, 90);
    let events = says(&mut world, marlo, juna, Manner::Propose);
    let moved = events
        .iter()
        .any(|e| matches!(e, Event::Married { moves: Some(who), .. } if *who == juna));
    assert!(moved);
    let juna = &world.state.people[&juna];
    assert_eq!(
        (juna.household, juna.partner()),
        (ours, Some((marlo, Kin::Spouse)))
    );
    let marlo = &world.state.people[&marlo];
    let wished = Wished::new(Wish::Family, 0);
    let id = named(&world, "Marlo");
    assert_eq!(world.progress(id, marlo, &wished), (2, 3));
}

#[test]
fn a_child_comes_grows_up_and_is_shaped_by_the_home() {
    let mut world = street();
    let (ines, teo) = (named(&world, "Ines"), named(&world, "Teo"));
    let marlo = named(&world, "Marlo");
    let have = Command::HaveChild;
    assert_eq!(world.apply(ME, &have(marlo)), Err(Refusal::NotPossible));
    like(&mut world, ines, teo, 80);
    let home = world.state.people[&ines].household;
    for rule in [Rule::Quiet, Rule::Dishes] {
        world
            .apply(ME, &Command::Rule { rule, holds: true })
            .unwrap();
    }
    world.apply(ME, &have(ines)).unwrap();
    assert_eq!(world.apply(ME, &have(teo)), Err(Refusal::NotPossible));
    let mut came = None;
    while came.is_none() && world.day() <= u64::from(WAITS) + 1 {
        world.step();
        came = world.take_events().iter().find_map(|event| match event {
            Event::ChildCame { child, household } if *household == home => Some(*child),
            _ => None,
        });
    }
    let child = came.expect("the child is there");
    let mika = named(&world, "Mika");
    let kin = &world.state.people[&child].kin;
    assert_eq!((kin[&ines], kin[&teo]), (Kin::Parent, Kin::Parent));
    assert_eq!(kin[&mika], Kin::Sibling);
    // However it goes, a parent does not turn from their child.
    person(&mut world, ines).like(child, -200, 0);
    assert!(world.state.people[&ines].liking(child) > 0);
    // The night before they are grown up.
    person(&mut world, child).age = Some(CHILDHOOD - 1);
    let had = world.state.people[&child].traits.len();
    let mut grown = false;
    for _ in 0..DAY {
        world.step();
        let events = world.take_events();
        grown |= events.contains(&Event::GrewUp(child));
    }
    let person = &world.state.people[&child];
    assert!(grown && !person.is_child());
    assert_eq!(person.traits.len(), had + 1);
    let shaped = [Trait::Tidy, Trait::EarlyRiser, Trait::Reserved];
    assert!(shaped.contains(person.traits.last().unwrap()));
    assert!(person.job.as_ref().is_none_or(|job| !job.is_school()));
}

#[test]
fn a_couple_who_cannot_stand_each_other_part() {
    let mut world = street();
    let (ines, teo, mika) = (
        named(&world, "Ines"),
        named(&world, "Teo"),
        named(&world, "Mika"),
    );
    like(&mut world, ines, teo, -60);
    for _ in 0..DAY {
        world.step();
    }
    assert_eq!(world.state.people[&ines].partner(), None);
    assert_eq!(world.state.people[&teo].partner(), None);
    assert_eq!(world.state.people[&teo].kin[&mika], Kin::Child);
    let felt = &world.state.people[&teo].felt;
    assert!(felt.iter().any(|felt| felt.what == Moment::Parted));
}

#[test]
fn a_family_stays_one_in_another_world() {
    let mut world = street();
    let ines = named(&world, "Ines");
    let teo = named(&world, "Teo");
    like(&mut world, ines, teo, 80);
    world.apply(ME, &Command::HaveChild(ines)).unwrap();
    let home = world.state.people[&ines].household;
    let text = world.write_home(home, &Album::new()).unwrap();
    let read = Home::read(&text, world.catalogue()).unwrap();
    let mut other = starter::street(9, ME, Catalogue::own());
    let (home, _) = other.settle_home(read, (90_000, 0));
    let of = |name: &str| {
        let mut all = other.members(home);
        all.find(|(_, p)| p.name == name).unwrap()
    };
    let ((ines, _), (teo, it), (_, mika)) = (of("Ines"), of("Teo"), of("Mika"));
    assert_eq!(it.partner(), Some((ines, Kin::Spouse)));
    assert_eq!(it.kin.len(), 2, "his sister stayed behind");
    assert_eq!(mika.kin[&teo], Kin::Parent);
    let coming = other.state.households[&home].coming.unwrap();
    assert_eq!(coming.parents, [ines, teo]);
    // Two who are said to be a couple have to agree on it, and to be grown up.
    let forged = text.replace("\"spouse\"", "\"child\"");
    assert!(Home::read(&forged, other.catalogue()).is_err());
}
