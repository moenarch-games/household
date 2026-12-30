//! Lives that go somewhere: skills, work, wishes, what people remember of each other, and money.

use household_sim::build::Build;
use household_sim::catalogue::{Need, Skill};
use household_sim::grid::{Cell, Turn};
use household_sim::home::{HouseholdId, LotId, Made, ObjectId};
use household_sim::person::{DAY, Deed, HOUR, MINUTE, Moment, PersonId};
use household_sim::picture::Album;
use household_sim::purse::{BILLS, Fare};
use household_sim::save::Home;
use household_sim::task::{Activity, Manner};
use household_sim::wish::{Wish, Wished};
use household_sim::work::{BEGINS, Hours, Line};
use household_sim::{Catalogue, Command, Event, PlayerId, Refusal, World, starter};

const ME: PlayerId = PlayerId(1);

struct Lives {
    world: World,
    lot: LotId,
    home: HouseholdId,
    ines: PersonId,
    teo: PersonId,
    marlo: PersonId,
}

fn lives() -> Lives {
    let world = starter::start(3, ME, Catalogue::own());
    let named = |name: &str| {
        *world
            .state
            .people
            .iter()
            .find(|(_, p)| p.name == name)
            .unwrap()
            .0
    };
    let (ines, teo, marlo) = (named("Ines"), named("Teo"), named("Marlo"));
    let lot = *world.state.lots.keys().next().unwrap();
    let home = *world.state.households.keys().next().unwrap();
    Lives {
        world,
        lot,
        home,
        ines,
        teo,
        marlo,
    }
}

impl Lives {
    fn ask(&mut self, command: &Command) -> Result<(), Refusal> {
        self.world.apply(ME, command)
    }

    fn tell(&mut self, person: PersonId, what: Activity) -> Result<(), Refusal> {
        self.ask(&Command::Order { person, what })
    }

    fn person(&mut self, id: PersonId) -> &mut household_sim::person::Person {
        self.world.state.people.get_mut(&id).unwrap()
    }

    fn purse(&mut self) -> &mut household_sim::world::Household {
        self.world.state.households.get_mut(&self.home).unwrap()
    }

    fn find(&self, kind: &str) -> ObjectId {
        let all = &self.world.lot(self.lot).unwrap().objects;
        *all.iter().find(|(_, o)| o.kind.as_str() == kind).unwrap().0
    }

    /// Runs until something is told, for some days at most.
    fn until(&mut self, days: u64, mut what: impl FnMut(&Event) -> bool) -> Option<Event> {
        for _ in 0..days * DAY {
            self.world.step();
            let found = self.world.take_events().into_iter().find(&mut what);
            if found.is_some() {
                return found;
            }
        }
        None
    }

    fn run(&mut self, steps: u64) -> Vec<Event> {
        (0..steps)
            .flat_map(|_| {
                self.world.step();
                self.world.take_events()
            })
            .collect()
    }
}

#[test]
fn work_is_taken_changed_and_given_up() {
    let mut it = lives();
    let (marlo, take) = (it.marlo, |person, line| Command::TakeJob { person, line });
    assert_eq!(
        it.ask(&take(marlo, Line::Archive)),
        Err(Refusal::NotSkilled),
        "an archive wants somebody who has read something"
    );
    let stranger = it.world.apply(PlayerId(9), &take(marlo, Line::Signs));
    assert!(stranger.is_err());
    it.ask(&take(marlo, Line::Signs)).unwrap();
    let full = it.person(marlo).job.clone().unwrap();
    assert_eq!((full.grade, full.standing), (0, BEGINS));
    let hours = |hours| Command::Hours {
        person: marlo,
        hours,
    };
    it.ask(&hours(Hours::Long)).unwrap();
    let long = it.person(marlo).job.clone().unwrap();
    assert_eq!(long.leaves(), full.leaves() + 120);
    assert!(long.weekly() > full.weekly());
    it.ask(&Command::GiveUpJob(marlo)).unwrap();
    assert!(it.person(marlo).job.is_none());
    assert_eq!(it.ask(&hours(Hours::Short)), Err(Refusal::NotPossible));
}

#[test]
fn good_days_and_skill_lead_a_step_up_and_bad_ones_down() {
    let mut it = lives();
    let ines = it.ines;
    // Everything but the skill is there.
    it.person(ines).train(Skill::Learning, 40, 0);
    it.person(ines).job.as_mut().unwrap().standing = 99;
    let up = |event: &Event| matches!(event, Event::SteppedUp(_));
    let before = it.until(1, |event| up(event) && *event == Event::SteppedUp(ines));
    assert_eq!(before, None, "the next step asks for more");
    it.person(ines).train(Skill::Learning, 60, 1);
    it.person(ines).job.as_mut().unwrap().standing = 99;
    let after = it.until(1, |event| *event == Event::SteppedUp(ines));
    assert!(after.is_some(), "{:?}", it.person(ines).job);
    let job = it.person(ines).job.clone().unwrap();
    assert_eq!((job.grade, job.standing), (2, BEGINS));

    let teo = it.teo;
    let (grade, job) = (
        it.person(teo).job.as_ref().unwrap().grade,
        it.person(teo).job.as_mut().unwrap(),
    );
    job.standing = 5;
    let at_work = |it: &mut Lives| {
        let queue = &it.person(teo).queue;
        queue
            .iter()
            .find(|t| t.what == Activity::Work)
            .map(|t| t.id)
    };
    // He is told to stay at home.
    let task = (0..2 * DAY).find_map(|_| {
        it.world.step();
        at_work(&mut it)
    });
    let person = teo;
    it.world.take_events();
    it.ask(&Command::Cancel {
        person,
        task: task.expect("he goes to work"),
    })
    .unwrap();
    let told = it.world.take_events();
    assert!(told.contains(&Event::MissedWork(teo)), "{told:?}");
    let job = it.person(teo).job.clone();
    if grade > 0 {
        assert_eq!(job.unwrap().grade, grade - 1);
    } else {
        assert_eq!(job, None);
    }
}

#[test]
fn a_wish_comes_true_and_another_follows() {
    let mut it = lives();
    let marlo = it.marlo;
    let level = it.person(marlo).skill(Skill::Painting);
    let wish = Wish::Skill(Skill::Painting, level as u8 + 1);
    let now = it.world.state.step;
    it.person(marlo).wish = Some(Wished::new(wish, now));
    it.person(marlo).train(Skill::Painting, level + 1, 0);
    let events = it.run(HOUR + 1);
    assert!(events.iter().any(|event| {
        matches!(event, Event::Fulfilled { person, wish: got } if *person == marlo && *got == wish)
    }));
    assert_eq!(it.person(marlo).met.last().unwrap().what, wish);
    assert!(
        it.person(marlo)
            .felt
            .iter()
            .any(|felt| felt.what == Moment::Fulfilled)
    );
    it.run(2 * HOUR);
    let next = it.person(marlo).wish.expect("something else is wanted");
    assert_ne!(next.what, wish);
}

#[test]
fn the_third_hour_of_the_same_teaches_little() {
    let mut it = lives();
    let (marlo, easel) = (it.marlo, it.find("easel"));
    let paint = Activity::Use {
        object: easel,
        offer: 0,
    };
    let mut gained = Vec::new();
    for _ in 0..3 {
        let before = it.person(marlo).skills[&Skill::Painting].level;
        it.person(marlo).queue.clear();
        it.tell(marlo, paint).unwrap();
        let sold = it.until(1, |event| matches!(event, Event::Sold { .. }));
        assert!(sold.is_some());
        gained.push(it.person(marlo).skills[&Skill::Painting].level - before);
    }
    assert!(gained[0] > 100 && gained[2] * 2 < gained[0], "{gained:?}");
}

#[test]
fn what_is_painted_for_the_home_hangs_there_and_can_be_sold() {
    let mut it = lives();
    let (marlo, easel) = (it.marlo, it.find("easel"));
    let paint = Activity::Use {
        object: easel,
        offer: 1,
    };
    it.tell(marlo, paint).unwrap();
    let hung = it.until(1, |event| matches!(event, Event::Kept { .. }));
    let kept = Event::Kept {
        person: marlo,
        kind: "painting".into(),
    };
    assert_eq!(hung, Some(kept));
    let painting = it.find("painting");
    let object = it.world.lot(it.lot).unwrap().objects[&painting].clone();
    let made = object.made.clone().expect("somebody made it");
    assert_eq!((made.by, made.name.as_str()), (marlo, "Marlo"));
    // It cannot be bought, but it can be hung somewhere else, saved and sold.
    let buy = Build::Buy {
        kind: "painting".into(),
        cell: Cell::new(5, 5),
        turn: Turn::SOUTH,
        picture: None,
    };
    let lot = it.lot;
    assert!(it.ask(&Command::Build { lot, what: buy }).is_err());
    let text = it.world.save(&Album::new());
    let (back, _) = World::load(&text, Catalogue::own()).unwrap();
    assert_eq!(back.hash(), it.world.hash());
    // The street wants fewer with each it has bought.
    let another = it.world.state.next;
    it.world.state.next += 1;
    let object_two = household_sim::home::Object {
        made: Some(Made {
            quality: made.quality,
            ..made
        }),
        ..object
    };
    let second = ObjectId(another);
    it.world
        .state
        .lots
        .get_mut(&lot)
        .unwrap()
        .objects
        .insert(second, object_two);
    let mut sell = |id| {
        let before = it.purse().money;
        it.ask(&Command::Build {
            lot,
            what: Build::Sell { object: id },
        })
        .unwrap();
        it.purse().money - before
    };
    let (first, then) = (sell(painting), sell(second));
    assert!(first > then && then > 0, "{first} and {then}");
}

#[test]
fn nobody_teaches_whom_they_do_not_like() {
    let mut it = lives();
    let (ines, marlo) = (it.ines, it.marlo);
    it.person(marlo).train(Skill::Painting, 60, 0);
    it.person(marlo).feelings.entry(ines).or_default().liking = 0;
    let learn = Activity::Talk {
        with: marlo,
        manner: Manner::Learn,
    };
    assert_eq!(it.tell(ines, learn), Err(Refusal::Unwilling));
    it.person(marlo).feelings.entry(ines).or_default().liking = 60;
    let before = it.person(ines).skill(Skill::Painting);
    it.tell(ines, learn).unwrap();
    for _ in 0..4 * HOUR {
        it.world.step();
        if it.person(ines).skill(Skill::Painting) > before {
            break;
        }
    }
    assert!(it.person(ines).skill(Skill::Painting) > before);
    it.run(HOUR);
    let past = &it.person(ines).feelings[&marlo].past;
    assert!(!past.is_empty(), "she remembers him for something");
    // The other way round there is nothing to show.
    let nothing = Activity::Talk {
        with: ines,
        manner: Manner::Learn,
    };
    assert_eq!(it.tell(marlo, nothing).is_ok(), {
        let world = &it.world;
        let (ines, marlo) = (world.person(ines).unwrap(), world.person(marlo).unwrap());
        world.lesson(ines, marlo).is_some() && ines.would_help(it.marlo)
    });
}

#[test]
fn debts_are_paid_with_what_nobody_needs() {
    let mut it = lives();
    // Nobody earns anything, and the purse is empty.
    for id in [it.ines, it.teo, it.marlo] {
        it.person(id).job = None;
    }
    it.purse().money = 0;
    let until = (BILLS.0 * 24 + BILLS.1) * HOUR - it.world.state.step;
    let events = it.run(until + HOUR);
    // Whoever is free has looked for work meanwhile, so that something comes in.
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::TookJob(_)))
    );
    for id in [it.ines, it.teo, it.marlo] {
        assert!(
            it.person(id).needs.of(Need::Food) > 0,
            "the shop gives credit"
        );
    }
    let day = it.world.day() as u32;
    (it.purse().owed, it.purse().since) = (2_000, Some(day));
    let taken = it.until(6, |event| matches!(event, Event::Taken { .. }));
    let Some(Event::Taken { kind, worth, .. }) = taken else {
        panic!("something is taken");
    };
    println!("{kind:?} for {worth}");
    it.run(10 * DAY);
    // They still eat, wash and sleep in their beds.
    for kind in ["fridge", "stove", "toilet"] {
        it.find(kind);
    }
    for id in [it.ines, it.teo, it.marlo] {
        let person = it.person(id);
        assert!(person.bed.is_some(), "{} has a bed", person.name);
        assert!(person.needs.of(Need::Food) > 0);
    }
}

#[test]
fn whoever_finds_the_money_keeps_the_furniture() {
    let mut it = lives();
    let day = it.world.day() as u32;
    (it.purse().owed, it.purse().since) = (400, Some(day));
    it.purse().money = 700;
    let events = it.run(5 * DAY);
    let taken = |event: &Event| matches!(event, Event::Taken { .. });
    assert!(!events.iter().any(taken));
    assert_eq!((it.purse().owed, it.purse().since), (0, None));
}

#[test]
fn what_is_eaten_is_remembered() {
    let mut fine = lives();
    let mut plain = lives();
    fine.ask(&Command::Fare(Fare::Fine)).unwrap();
    plain.ask(&Command::Fare(Fare::Plain)).unwrap();
    for it in [&mut fine, &mut plain] {
        it.purse().money = 5_000;
        it.run(5 * DAY);
    }
    let food = |it: &mut Lives| it.purse().weeks[0].food;
    assert!(food(&mut fine) > food(&mut plain) * 2);
    let deeds = |it: &Lives| -> Vec<Deed> {
        let all = it.world.state.people.values();
        let past = all.flat_map(|p| p.feelings.values().flat_map(|f| &f.past));
        past.map(|past| past.deed).collect()
    };
    assert!(!deeds(&fine).is_empty());
}

#[test]
fn a_home_from_before_all_this_is_still_read() {
    let catalogue = Catalogue::own();
    let (mut world, _) = World::load(include_str!("kept/world-1.json"), catalogue.clone()).unwrap();
    assert_eq!(world.state.people.len(), 3);
    let jobs = world.state.people.values().filter_map(|p| p.job.as_ref());
    let jobs: Vec<Line> = jobs.map(|job| job.line).collect();
    assert_eq!(jobs, [Line::Archive, Line::Buses]);
    for _ in 0..2 * DAY {
        world.step();
    }
    assert!(
        world
            .state
            .people
            .values()
            .all(|person| person.wish.is_some())
    );

    let home = Home::read(include_str!("kept/home-1.json"), &catalogue).unwrap();
    let mut other = starter::start(8, ME, catalogue);
    let (household, lot) = other.settle_home(home, (20_000, 0));
    assert_eq!(other.members(household).count(), 3);
    assert_eq!(other.troubles(lot), []);
    for _ in 0..10 * MINUTE {
        other.step();
    }
}

#[test]
fn dinners_with_everybody_are_worth_calling_for() {
    let mut it = lives();
    let teo = it.teo;
    it.person(teo).train(Skill::Cooking, 60, 0);
    it.person(teo).wish = Some(Wished::new(Wish::Table, 0));
    let mut evenings = 0;
    for _ in 0..14 {
        while it.world.minute() / 60 != 18 {
            it.world.step();
        }
        while it.world.minute() / 60 < 19 && it.world.person(teo).unwrap().lot().is_none() {
            it.world.step();
        }
        let _ = it.tell(teo, Activity::Cook { hob: None });
        let mut called = false;
        while it.world.minute() / 60 < 22 {
            it.world.step();
            let things = &it.world.lot(it.lot).unwrap().things;
            let pot = things.iter().find(|(_, thing)| {
                matches!(
                    thing.kind,
                    household_sim::home::ThingKind::Meal { portions: 3.., .. }
                ) && !matches!(thing.at, household_sim::home::At::Hands(_))
            });
            if let Some(meal) = pot.map(|(&id, _)| id).filter(|_| !called) {
                called = true;
                for id in [it.ines, it.teo, it.marlo] {
                    let _ = it.tell(id, Activity::Eat { meal });
                }
            }
        }
        evenings += i32::from(called);
        let person = it.world.person(teo).unwrap();
        println!("{evenings} called, {:?}, met {:?}", person.wish, person.met);
    }
    let met = &it.world.person(teo).unwrap().met;
    assert!(met.iter().any(|met| met.what == Wish::Table), "{met:?}");
}
