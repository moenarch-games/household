//! A garden that feeds the table, music others listen to, games for two, and things built at home.

use household_sim::build::Build;
use household_sim::catalogue::{Movement, Need, OWN_SHAPES, OWN_USES, Skill};
use household_sim::grid::{Cell, Turn};
use household_sim::grow::Ground;
use household_sim::home::{HouseholdId, LotId, ObjectId};
use household_sim::pass::Terms;
use household_sim::person::{DAY, Deed, HOUR, MINUTE, Moment, Needs, Person, PersonId};
use household_sim::picture::Album;
use household_sim::purse::Fare;
use household_sim::save::Home;
use household_sim::street::Welcome;
use household_sim::task::{Activity, Task};
use household_sim::wish::{CONCERTS, Wish, Wished};
use household_sim::{Catalogue, Command, Event, PlayerId, Refusal, Trouble, World, starter};

const ME: PlayerId = PlayerId(1);

struct Home1 {
    world: World,
    lot: LotId,
    home: HouseholdId,
    ines: PersonId,
    teo: PersonId,
    marlo: PersonId,
}

/// The first home on a morning when nobody has to go anywhere.
fn first_home() -> Home1 {
    let mut world = starter::street(3, ME, Catalogue::own());
    let named = |name: &str| {
        let mut all = world.state.people.iter();
        *all.find(|(_, p)| p.name == name).unwrap().0
    };
    let (ines, teo, marlo) = (named("Ines"), named("Teo"), named("Marlo"));
    let home = world.state.people[&ines].household;
    let lot = world.home_of(home).unwrap();
    for person in world.state.people.values_mut() {
        person.job = None;
    }
    for home in world.state.households.values_mut() {
        home.welcome = Welcome::Nobody;
        home.money = 5000;
    }
    Home1 {
        world,
        lot,
        home,
        ines,
        teo,
        marlo,
    }
}

impl Home1 {
    fn ask(&mut self, command: &Command) -> Result<(), Refusal> {
        self.world.apply(ME, command)
    }

    fn tell(&mut self, person: PersonId, what: Activity) -> Result<(), Refusal> {
        self.ask(&Command::Order { person, what })
    }

    fn person(&mut self, id: PersonId) -> &mut Person {
        self.world.state.people.get_mut(&id).unwrap()
    }

    /// Everybody is well and has nothing in mind.
    fn at_leisure(&mut self) {
        for person in self.world.state.people.values_mut() {
            person.needs = Needs::default();
        }
    }

    fn find(&self, kind: &str) -> ObjectId {
        let all = &self.world.lot(self.lot).unwrap().objects;
        *all.iter().find(|(_, o)| o.kind.as_str() == kind).unwrap().0
    }

    fn put(&mut self, kind: &str, x: i16, y: i16, turn: Turn) -> ObjectId {
        let what = Build::Buy {
            kind: kind.into(),
            cell: Cell::new(x, y),
            turn,
            picture: None,
        };
        let lot = self.lot;
        self.ask(&Command::Build { lot, what }).unwrap();
        self.find(kind)
    }

    fn ground(&self, object: ObjectId) -> Ground {
        let lot = self.world.lot(self.lot).unwrap();
        let (object, kind) = lot.object(self.world.catalogue(), object).unwrap();
        object.ground(kind).unwrap()
    }

    fn until(&mut self, hours: u64, what: impl Fn(&World, &Event) -> bool) -> bool {
        (0..hours * HOUR).any(|_| {
            self.world.step();
            let events = self.world.take_events();
            events.iter().any(|event| what(&self.world, event))
        })
    }

    /// Tells somebody to do something and waits until it is done.
    fn does(&mut self, person: PersonId, what: Activity) {
        self.person(person).queue.clear();
        self.tell(person, what).unwrap();
        let done = Event::Done { person, what };
        assert!(self.until(6, |_, event| *event == done), "{what:?}");
    }

    /// Waits until somebody is in the middle of what they were told.
    fn is_at(&mut self, person: PersonId, movement: Movement) {
        for _ in 0..HOUR {
            let task = self.world.person(person).unwrap().queue.first();
            if task
                .and_then(Task::acting)
                .is_some_and(|errand| errand.movement == movement)
            {
                return;
            }
            self.world.step();
        }
        panic!("nobody came to {movement:?}");
    }
}

/// The offers of the vegetable bed, in the order of the catalogue.
const SOW: u8 = 0;
const WATER: u8 = 1;
const HARVEST: u8 = 2;

#[test]
fn what_is_sown_and_watered_feeds_the_table() {
    let mut it = first_home();
    let (ines, object) = (it.ines, it.find("vegetable-bed"));
    let work = |offer| Activity::Use { object, offer };
    assert_eq!(it.ground(object), Ground::Bare);
    assert_eq!(it.tell(ines, work(HARVEST)), Err(Refusal::NotPossible));
    it.does(ines, work(SOW));
    assert!(matches!(it.ground(object), Ground::Growing(_)));
    assert!(it.tell(ines, work(SOW)).is_err(), "it is sown already");
    assert!(it.tell(ines, work(WATER)).is_err(), "and wet");
    // The three see to it by themselves: it needs water twice or so until it can be picked, and
    // whoever comes by picks it.
    let mut portions = 0;
    let picked = (0..9 * DAY).any(|_| {
        it.world.step();
        let events = it.world.take_events();
        let found = events.iter().find_map(|event| match event {
            Event::Harvested { portions, kind, .. } => {
                assert_eq!(kind.as_str(), "vegetable-bed");
                Some(*portions)
            }
            _ => None,
        });
        portions = found.unwrap_or(0);
        found.is_some()
    });
    assert!(picked && portions >= 4, "{portions}");
    assert_eq!(it.ground(object), Ground::Bare);
    assert!(it.world.state.households[&it.home].larder >= portions);

    // The same dinner with a full larder is cheaper, and better.
    let mut cooked = Vec::new();
    for larder in [0, 20] {
        let mut it = first_home();
        let home = it.world.state.households.get_mut(&it.home).unwrap();
        (home.larder, home.fare) = (larder, Fare::Good);
        let food = home.weeks[0].food;
        it.at_leisure();
        let teo = it.teo;
        it.does(teo, Activity::Cook { hob: None });
        let home = &it.world.state.households[&it.home];
        let things = it.world.lot(it.lot).unwrap().things.values();
        let good = things.filter_map(|thing| match thing.kind {
            household_sim::home::ThingKind::Meal { quality, .. } => Some(quality),
            _ => None,
        });
        cooked.push((home.weeks[0].food - food, good.max().unwrap(), home.larder));
    }
    let [(dear, plain, _), (cheap, fresh, left)] = cooked[..] else {
        panic!()
    };
    assert!(cheap * 2 < dear, "{cheap} and {dear}");
    assert!(fresh > plain && left < 20, "{fresh}, {plain}, {left}");
}

#[test]
fn nothing_grows_dry_or_indoors() {
    let mut it = first_home();
    let (ines, object) = (it.ines, it.find("vegetable-bed"));
    it.does(ines, Activity::Use { object, offer: SOW });
    // Nobody is there to water it.
    it.world.state.people.clear();
    assert!(it.until(6 * 24, |_, event| {
        matches!(event, Event::Withered { kind, .. } if kind.as_str() == "vegetable-bed")
    }));
    assert_eq!(it.ground(object), Ground::Bare);

    let mut it = first_home();
    let tree = it.put("apple-tree", 26, 20, Turn::SOUTH);
    assert!(
        matches!(it.ground(tree), Ground::Dry(0)),
        "a tree is not sown"
    );
    assert_eq!(it.world.troubles(it.lot), []);
    let lot = it.lot;
    let object = it.find("vegetable-bed");
    // Somewhere in the living room there is room for it.
    let moved = (4..14).flat_map(|x| (10..17).map(move |y| (x, y)));
    let moved = moved.into_iter().any(|(x, y)| {
        let (cell, turn) = (Cell::new(x, y), Turn::EAST);
        let what = Build::Move { object, cell, turn };
        it.ask(&Command::Build { lot, what }).is_ok()
    });
    assert!(moved);
    assert!(it.world.troubles(lot).contains(&Trouble::NoSun(object)));
}

#[test]
fn who_plays_well_is_listened_to() {
    let mut it = first_home();
    let (teo, marlo, guitar) = (it.teo, it.marlo, it.find("guitar"));
    let play = Activity::Use {
        object: guitar,
        offer: 0,
    };
    it.at_leisure();
    it.person(teo).train(Skill::Music, 80, 0);
    it.person(teo).wish = Some(Wished::new(Wish::Audience, 0));
    assert_eq!(
        it.tell(marlo, Activity::Listen { to: teo }),
        Err(Refusal::NotPossible),
        "there is nothing to hear"
    );
    it.person(teo).queue.clear();
    it.person(teo).needs.set(Need::Fun, 40);
    it.tell(teo, play).unwrap();
    it.is_at(teo, Movement::Strum);
    it.person(marlo).queue.clear();
    it.person(marlo).needs.set(Need::Fun, 30);
    it.tell(marlo, Activity::Listen { to: teo }).unwrap();
    let before = it.person(marlo).needs.of(Need::Fun);
    assert!(it.until(
        3,
        |_, event| matches!(event, Event::Done { person, what } if *person == teo && *what == play)
    ));
    assert!(it.person(marlo).needs.of(Need::Fun) > before, "enjoys it");
    let past = &it.person(marlo).feelings[&teo].past;
    assert!(past.iter().any(|past| past.deed == Deed::PlayedWell));
    assert!(it.person(teo).felt.iter().any(|f| f.what == Moment::Heard));
    let wished = it.person(teo).wish.unwrap();
    assert_eq!((wished.what, wished.count), (Wish::Audience, 1));
    let (has, of) = it
        .world
        .progress(teo, it.world.person(teo).unwrap(), &wished);
    assert!(has < of && CONCERTS > 1);
}

#[test]
fn a_game_is_better_for_two() {
    let mut joy = Vec::new();
    for two in [false, true] {
        let mut it = first_home();
        let table = it.put("game-table", 14, 13, Turn::SOUTH);
        assert_eq!(it.world.troubles(it.lot), []);
        let play = Activity::Use {
            object: table,
            offer: 0,
        };
        it.at_leisure();
        let (ines, teo) = (it.ines, it.teo);
        // The third would come by and join in.
        let marlo = it.marlo;
        it.world.state.people.remove(&marlo);
        for id in [ines, teo] {
            it.person(id).queue.clear();
            it.person(id).needs.set(Need::Fun, 20);
            it.person(id).needs.set(Need::Company, 50);
        }
        it.tell(ines, play).unwrap();
        if two {
            it.tell(teo, play).unwrap();
        } else {
            it.world.state.people.remove(&teo);
        }
        it.is_at(ines, Movement::SitGame);
        if two {
            it.is_at(teo, Movement::SitGame);
        }
        for _ in 0..20 * MINUTE {
            it.world.step();
        }
        joy.push(it.person(ines).needs.of(Need::Fun));
        if two {
            let done = |_: &World, event: &Event| matches!(event, Event::Done { what, .. } if *what == play);
            assert!(it.until(2, done));
            let past = &it.person(ines).feelings[&teo].past;
            assert!(past.iter().any(|past| past.deed == Deed::PlayedTogether));
        }
    }
    assert!(joy[1] > joy[0] + 6, "{joy:?}");
}

#[test]
fn what_is_built_stands_where_one_can_use_it_and_can_be_given_away() {
    let mut it = first_home();
    let bench = it.put("workbench", 14, 12, Turn::SOUTH);
    let marlo = it.marlo;
    it.person(marlo).train(Skill::Woodwork, 85, 0);
    for offer in [1, 2] {
        it.at_leisure();
        it.does(
            marlo,
            Activity::Use {
                object: bench,
                offer,
            },
        );
    }
    let (stool, shelf) = (it.find("stool.made"), it.find("shelf.made"));
    assert_eq!(it.world.troubles(it.lot), [], "it bars nothing");
    let quality = |it: &Home1, id| {
        let made = it.world.lot(it.lot).unwrap().objects[&id].made.clone();
        made.unwrap().quality
    };
    assert!(quality(&it, stool) >= 60 && quality(&it, shelf) >= 60);
    // Somebody sits on it.
    it.at_leisure();
    let ines = it.ines;
    it.person(ines).needs.set(Need::Ease, 20);
    it.does(
        ines,
        Activity::Use {
            object: stool,
            offer: 0,
        },
    );
    // And it goes next door like a painting does.
    let other = *it
        .world
        .state
        .households
        .keys()
        .find(|id| **id != it.home)
        .unwrap();
    it.world.state.households.get_mut(&other).unwrap().welcome = Welcome::Anybody;
    it.at_leisure();
    it.person(marlo).queue.clear();
    it.tell(marlo, Activity::Visit { to: other }).unwrap();
    assert!(it.until(
        3,
        |_, event| matches!(event, Event::CameOver { guest, .. } if *guest == marlo)
    ));
    let give = Command::Hand {
        object: stool,
        to: other,
        terms: Terms::Give,
    };
    it.ask(&give).unwrap();
    let there = it.world.home_of(other).unwrap();
    assert!(it.world.lot(there).unwrap().objects.contains_key(&stool));
    assert_eq!(it.world.troubles(there), []);
}

#[test]
fn a_home_from_before_anything_grew_is_still_read() {
    let catalogue = Catalogue::own();
    let (mut world, _) = World::load(include_str!("kept/world-3.json"), catalogue.clone()).unwrap();
    let home = Home::read(include_str!("kept/home-3.json"), &catalogue).unwrap();
    assert!(home.returned.is_empty());
    let plot = world.next_plot(home.lot.size);
    world.settle_home(home, plot);
    for _ in 0..DAY {
        world.step();
    }
    assert!(world.state.households.values().all(|home| home.larder == 0));
    let (back, _) = World::load(&world.save(&Album::new()), catalogue).unwrap();
    assert_eq!(back.hash(), world.hash());
}

#[test]
fn a_catalogue_that_makes_no_sense_is_refused() {
    let refused = |from: &str, to: &str| {
        assert!(OWN_USES.contains(from), "{from}");
        Catalogue::read(OWN_SHAPES, &OWN_USES.replacen(from, to, 1)).unwrap_err()
    };
    let nothing = refused(r#""makes": "stool.made""#, r#""makes": "fridge""#);
    assert!(nothing.contains("nobody can make fridge"), "{nothing}");
    let days = refused(
        r#""grows": {"days": 4, "portions": 7}, "#,
        r#""grows": {"days": 0, "portions": 7}, "#,
    );
    assert!(days.contains("what it bears"), "{days}");
    let barren = refused(r#""grows": {"days": 4, "portions": 7}, "#, "");
    assert!(barren.contains("nothing grows on it"), "{barren}");
    let strong = refused(
        r#""together": {"fun": 34, "company": 60}"#,
        r#""together": {"fun": 9000}"#,
    );
    assert!(strong.contains("gives too much"), "{strong}");
}
