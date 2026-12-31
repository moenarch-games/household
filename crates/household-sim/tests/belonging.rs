//! Whom somebody belongs to: circles that meet, rules of a home, and what it is to have nobody.

use household_sim::catalogue::{Need, Skill};
use household_sim::circle::{CUT_OFF, Circle, Rule};
use household_sim::home::{HouseholdId, LotId};
use household_sim::person::{DAY, Deed, HOUR, MINUTE, Moment, Needs, Person, PersonId, Trait};
use household_sim::street::Welcome;
use household_sim::task::Activity;
use household_sim::wish::{ONE_OF_THEM, Wish, Wished};
use household_sim::{Catalogue, Command, Event, PlayerId, Refusal, World, starter};

const ME: PlayerId = PlayerId(1);

struct It {
    world: World,
    lot: LotId,
    home: HouseholdId,
    ines: PersonId,
    teo: PersonId,
    marlo: PersonId,
}

fn named(world: &World, name: &str) -> PersonId {
    let mut all = world.state.people.iter();
    *all.find(|(_, p)| p.name == name).unwrap().0
}

fn street() -> It {
    street_of(4)
}

fn street_of(seed: u64) -> It {
    let mut world = starter::street(seed, ME, Catalogue::own());
    let of = |name: &str| named(&world, name);
    let (ines, teo, marlo) = (of("Ines"), of("Teo"), of("Marlo"));
    let home = world.state.people[&ines].household;
    let lot = world.home_of(home).unwrap();
    for person in world.state.people.values_mut() {
        person.job = None;
    }
    for home in world.state.households.values_mut() {
        (home.welcome, home.money) = (Welcome::Nobody, 5000);
    }
    It {
        world,
        lot,
        home,
        ines,
        teo,
        marlo,
    }
}

impl It {
    fn ask(&mut self, command: &Command) -> Result<(), Refusal> {
        self.world.apply(ME, command)
    }

    fn person(&mut self, id: PersonId) -> &mut Person {
        self.world.state.people.get_mut(&id).unwrap()
    }

    fn deeds(&self, of: PersonId, by: PersonId) -> Vec<Deed> {
        let past = self.world.state.people[&of].feelings.get(&by);
        past.map_or(Vec::new(), |f| f.past.iter().map(|p| p.deed).collect())
    }

    /// Runs up to a time of a day of the first week.
    fn run_to(&mut self, day: u64, minute: u64) {
        while self.world.state.step < day * DAY + minute * MINUTE {
            self.world.step();
        }
    }

    fn rest(&mut self) {
        for person in self.world.state.people.values_mut() {
            (person.needs, person.asked) = (Needs::default(), None);
        }
    }
}

/// The choir's first evening once it has begun: Teo and Nora are inclined to go, Marlo is kept
/// from it.
fn choir(seed: u64) -> It {
    let mut it = street_of(seed);
    let (day, from, _) = Circle::Choir.meets();
    let (teo, nora, marlo) = (it.teo, named(&it.world, "Nora"), it.marlo);
    let join = |person| Command::Join {
        person,
        circle: Circle::Choir,
    };
    assert_eq!(it.ask(&join(nora)), Err(Refusal::NotYours));
    assert_eq!(it.ask(&join(teo)), Err(Refusal::NotPossible), "he sings");
    it.ask(&join(marlo)).unwrap();
    for id in [teo, nora] {
        it.person(id).traits = vec![Trait::Tidy, Trait::EarlyRiser];
    }
    it.run_to(day, from - 16);
    it.rest();
    for _ in 0..40 * MINUTE {
        it.world.step();
        let queue = &it.world.person(marlo).unwrap().queue;
        let goes = queue
            .iter()
            .find(|t| matches!(t.what, Activity::Meet { .. }));
        if let Some(task) = goes.map(|task| task.id) {
            let cancel = Command::Cancel {
                person: marlo,
                task,
            };
            it.ask(&cancel).unwrap();
        }
    }
    it
}

#[test]
fn who_comes_to_a_meeting_is_thought_well_of_and_who_does_not_is_not() {
    let went = |it: &It, id: PersonId| it.world.person(id).unwrap().is_away();
    let both = |it: &It| went(it, it.teo) && went(it, named(&it.world, "Nora"));
    // Nine in ten go: not everybody, each time.
    let mut it = (4..8).map(choir).find(both).expect("most go");
    let (teo, nora, marlo) = (it.teo, named(&it.world, "Nora"), it.marlo);
    let (day, _, to) = Circle::Choir.meets();
    assert!(!went(&it, marlo));
    let sang = it.person(teo).skill(Skill::Music);
    it.run_to(day, to + 5);
    assert!(!went(&it, teo), "is back");
    assert!(it.deeds(nora, teo).contains(&Deed::MetInCircle));
    assert!(it.deeds(nora, marlo).contains(&Deed::StayedAway));
    assert!(it.world.standing(teo, Circle::Choir) > it.world.standing(marlo, Circle::Choir));
    assert!(it.person(teo).skill(Skill::Music) >= sang);
}

#[test]
fn whom_a_circle_cannot_stand_is_cast_out_and_can_come_back() {
    let mut it = street();
    let (day, from, to) = Circle::Street.meets();
    let teo = it.teo;
    let others: Vec<PersonId> = (it.world.circle(Circle::Street))
        .map(|(id, _)| id)
        .filter(|id| *id != teo)
        .collect();
    assert!(others.len() >= 3);
    it.run_to(day, from);
    for &id in &others {
        let now = it.world.state.people[&id].liking(teo);
        it.person(id).like(teo, -40 - now, 60);
    }
    let mut out = false;
    while it.world.minute() <= to {
        it.world.step();
        out |= it.world.take_events().iter().any(
            |event| matches!(event, Event::CastOut { person, circle: Circle::Street } if *person == teo),
        );
    }
    assert!(out);
    assert!(
        it.person(teo)
            .felt
            .iter()
            .any(|f| f.what == Moment::CastOut)
    );
    let back = Command::Join {
        person: teo,
        circle: Circle::Street,
    };
    assert_eq!(it.ask(&back), Err(Refusal::NotWelcome));
    // Once they think better of him he is one of them again.
    for &id in &others {
        it.person(id).like(teo, 60, 0);
    }
    assert_eq!(it.ask(&back), Ok(()));
}

#[test]
fn a_rule_is_minded_only_where_it_holds() {
    let mut minded = Vec::new();
    for holds in [false, true] {
        let mut it = street();
        let (ines, teo, lot) = (it.ines, it.teo, it.lot);
        let rule = Command::Rule {
            rule: Rule::Quiet,
            holds,
        };
        it.ask(&rule).unwrap();
        let home = &it.world.state.households[&it.home];
        assert_eq!(home.rules.contains(&Rule::Quiet), holds);
        it.run_to(0, 22 * 60 + 30);
        let all = &it.world.lot(lot).unwrap().objects;
        let guitar = all.iter().find(|(_, o)| o.kind.as_str() == "guitar");
        let what = Activity::Use {
            object: *guitar.unwrap().0,
            offer: 0,
        };
        it.rest();
        it.person(teo).queue.clear();
        it.ask(&Command::Order { person: teo, what }).unwrap();
        for _ in 0..HOUR {
            it.world.step();
        }
        minded.push(it.deeds(ines, teo).contains(&Deed::BrokeRule));
    }
    assert_eq!(minded, [false, true]);
}

#[test]
fn where_dinner_is_a_rule_the_family_comes() {
    let mut it = street();
    let (teo, home) = (it.teo, it.home);
    for id in [it.ines, it.marlo] {
        it.person(id).traits = vec![Trait::Tidy, Trait::Reserved];
    }
    it.ask(&Command::Rule {
        rule: Rule::Dinner,
        holds: true,
    })
    .unwrap();
    it.run_to(0, 18 * 60);
    it.rest();
    for person in it.world.state.people.values_mut() {
        person.needs.set(Need::Food, 60);
        person.queue.clear();
    }
    let cook = Activity::Cook { hob: None };
    it.ask(&Command::Order {
        person: teo,
        what: cook,
    })
    .unwrap();
    let mut together = false;
    for _ in 0..3 * HOUR {
        it.world.step();
        let eat = |(_, p): (PersonId, &Person)| {
            let task = p.queue.first();
            task.is_some_and(|t| matches!(t.what, Activity::Eat { .. }))
        };
        together |= it.world.members(home).filter(|one| eat(*one)).count() >= 2;
    }
    assert!(together);
}

#[test]
fn who_has_nobody_thrives_on_nothing() {
    let mut it = street();
    let (ines, teo, marlo) = (it.ines, it.teo, it.marlo);
    let mika = named(&it.world, "Mika");
    it.person(marlo).circles.clear();
    it.world.step();
    let mut well = Vec::new();
    for liking in [50, -90] {
        for id in [ines, teo, mika] {
            let now = it.world.state.people[&id].liking(marlo);
            it.person(id).like(marlo, liking - now, 0);
        }
        for _ in 0..HOUR {
            it.world.step();
        }
        let marlo = it.person(marlo);
        well.push((i32::from(marlo.belongs), marlo.thrives()));
    }
    assert!(well[0].0 > 60 && well[0].1 == 100, "{well:?}");
    assert!(well[1].0 < CUT_OFF && well[1].1 < 75, "{well:?}");
}

#[test]
fn to_be_one_of_them_is_something_to_wish_for() {
    let mut it = street();
    let ruben = named(&it.world, "Ruben");
    let wish = Wish::Belong(Circle::Street);
    it.person(ruben).wish = Some(Wished::new(wish, 0));
    let others: Vec<PersonId> = it
        .world
        .circle(Circle::Street)
        .map(|(id, _)| id)
        .filter(|id| *id != ruben)
        .collect();
    for id in others {
        it.person(id).like(ruben, ONE_OF_THEM + 5, 50);
    }
    let came = (0..2 * HOUR).any(|_| {
        it.world.step();
        let events = it.world.take_events();
        events.iter().any(
            |event| matches!(event, Event::Fulfilled { person, wish: it } if *person == ruben && *it == wish),
        )
    });
    assert!(came);
}
