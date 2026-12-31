//! What somebody works for: whose wages go into something good, and what that does to them.

use household_sim::build::Build;
use household_sim::catalogue::{Key, Need, Skill};
use household_sim::family::CHILDHOOD;
use household_sim::grid::{Along, Cell, Edge, Turn};
use household_sim::home::{At, HouseholdId, LotId, Object, Thing, ThingId, ThingKind};
use household_sim::person::{DAY, Deed, HOUR, Moment, Person, PersonId, Whereabouts};
use household_sim::task::Activity;
use household_sim::wish::{Wish, Wished};
use household_sim::work::Mark;
use household_sim::{Catalogue, Command, Event, PlayerId, World, starter};

const ME: PlayerId = PlayerId(1);

struct Home {
    world: World,
    lot: LotId,
    home: HouseholdId,
}

fn home() -> Home {
    let mut world = starter::street(4, ME, Catalogue::own());
    let lot = *world.state.lots.keys().next().unwrap();
    let home = world.state.lots[&lot].owner.unwrap();
    for person in world.state.people.values_mut() {
        person.wish = None;
        person.felt.clear();
    }
    Home { world, lot, home }
}

impl Home {
    fn named(&self, name: &str) -> PersonId {
        let mut all = self.world.state.people.iter();
        *all.find(|(_, p)| p.name == name).unwrap().0
    }

    fn person(&mut self, id: PersonId) -> &mut Person {
        self.world.state.people.get_mut(&id).unwrap()
    }

    /// Money in the purse, and whose wages it is.
    fn purse(&mut self, money: i32, brought: &[(PersonId, i32)]) {
        let home = self.world.state.households.get_mut(&self.home).unwrap();
        home.money = money;
        home.brought = brought.iter().copied().collect();
    }

    fn brought(&self, id: PersonId) -> i32 {
        let home = &self.world.state.households[&self.home];
        home.brought.get(&id).copied().unwrap_or(0)
    }

    /// Buys a piece and puts it anywhere it fits.
    fn buy(&mut self, kind: &str) -> Vec<Event> {
        let key = Key::from(kind);
        let rooms = self.world.plan(self.lot).rooms.clone();
        let tiles = rooms.iter().filter(|room| !room.outdoors);
        let mut ways = tiles.flat_map(|room| &room.tiles).flat_map(|tile| {
            Turn::ALL.map(|turn| Build::Buy {
                kind: key.clone(),
                cell: Cell::new(tile.x * 2, tile.y * 2),
                turn,
                picture: None,
            })
        });
        let fits = |what: &Build| self.world.preview(self.home, self.lot, what).is_ok();
        let what = ways.find(fits).expect("room for it");
        self.world.take_events();
        let lot = self.lot;
        self.world
            .apply(ME, &Command::Build { lot, what })
            .expect("it is bought");
        self.world.take_events()
    }

    fn feels(&self, id: PersonId, what: Moment) -> Option<Option<PersonId>> {
        let felt = &self.world.state.people[&id].felt;
        felt.iter().find(|f| f.what == what).map(|f| f.with)
    }
}

/// Some sit down to a meal that is on the kitchen table, for an hour.
fn dinner(it: &mut Home, quality: i16, who: &[PersonId]) {
    let table = (it.world.state.lots[&it.lot].objects.iter())
        .find(|(_, object)| object.kind.as_str() == "table")
        .map(|(&id, _)| id)
        .unwrap();
    let meal = ThingId(it.world.state.next + 1000);
    let since = it.world.state.step;
    let kind = ThingKind::Meal {
        portions: 4,
        quality,
        since,
        by: None,
        cake: false,
    };
    let at = At::Slot {
        object: table,
        slot: 0,
    };
    let here = Cell::new(18, 14).middle();
    let lot = it.world.state.lots.get_mut(&it.lot).unwrap();
    lot.things.clear();
    lot.things.insert(meal, Thing { kind, at });
    let home = it.lot;
    for &id in who {
        let person = it.person(id);
        person.needs = Default::default();
        person.needs.set(Need::Food, 40);
        (person.at, person.spot) = (Whereabouts::Lot(home), here);
        person.queue.clear();
        person.job = None;
        let what = Activity::Eat { meal };
        let order = Command::Order { person: id, what };
        it.world.apply(ME, &order).unwrap();
    }
    for _ in 0..HOUR {
        it.world.step();
    }
}

#[test]
fn a_good_dinner_among_family_gladdens_whoever_earned_it() {
    let mut it = home();
    let [ines, teo, mika] = ["Ines", "Teo", "Mika"].map(|name| it.named(name));
    let paid_by = |it: &mut Home, who: PersonId| {
        let home = it.world.state.households.get_mut(&it.home).unwrap();
        home.table = [who].into();
    };
    // Poor food does nothing, and neither does a child who eats alone.
    for (quality, who) in [(40, &[ines, mika][..]), (90, &[mika])] {
        paid_by(&mut it, teo);
        dinner(&mut it, quality, who);
        assert_eq!(it.feels(teo, Moment::FedWell), None);
    }
    // A good one does, though he does not sit there himself.
    dinner(&mut it, 80, &[ines, mika]);
    let whom = it.feels(teo, Moment::FedWell).expect("he is glad");
    assert!([ines, mika].map(Some).contains(&whom));
    assert!(it.world.state.people[&teo].has_purpose());
    // Whoever paid nothing is not, and one pot gladdens once.
    assert_eq!(it.feels(ines, Moment::FedWell), None);
    assert!(it.world.state.households[&it.home].table.is_empty());
}

#[test]
fn whoever_cooks_uses_what_was_earned() {
    let mut it = home();
    let (ines, teo) = (it.named("Ines"), it.named("Teo"));
    it.purse(500, &[(teo, 300)]);
    let person = it.person(ines);
    person.queue.clear();
    person.job = None;
    let what = Activity::Cook { hob: None };
    let order = Command::Order { person: ines, what };
    it.world.apply(ME, &order).unwrap();
    for _ in 0..3 * HOUR {
        it.world.step();
        if !it.world.state.households[&it.home].table.is_empty() {
            break;
        }
    }
    assert_eq!(it.world.state.households[&it.home].table, [teo].into());
    assert!(it.brought(teo) < 300);
}

#[test]
fn who_earned_it_is_glad_of_what_does_their_child_good() {
    let mut it = home();
    let (ines, teo, marlo) = (it.named("Ines"), it.named("Teo"), it.named("Marlo"));
    let mika = it.named("Mika");
    it.purse(3000, &[(teo, 400)]);
    let kind = it.world.catalogue().kind_of(&"game-table".into()).unwrap();
    let price = kind.price;
    // The game says so beforehand.
    assert_eq!(it.world.good_for(it.home, kind, None), [mika]);
    assert_eq!(it.world.would_gladden(it.home, kind, None), [(teo, mika)]);
    let events = it.buy("game-table");
    let glad =
        |e: &Event| matches!(e, Event::Provided { by, whom, .. } if (*by, *whom) == (teo, mika));
    assert!(events.iter().any(glad), "{events:?}");
    assert_eq!(it.feels(teo, Moment::WellSpent), Some(Some(mika)));
    assert!(it.world.state.people[&teo].has_purpose());
    let past = &it.world.state.people[&mika].feelings[&teo].past;
    assert!(past.iter().any(|past| past.deed == Deed::ProvidedFor));
    // Wages go before savings, and whoever earned nothing of it feels nothing.
    assert_eq!(it.brought(teo), 400 - price);
    for id in [ines, marlo] {
        assert_eq!(it.feels(id, Moment::WellSpent), None);
    }
    // A tool is no toy.
    let bench = it.world.catalogue().kind_of(&"workbench".into()).unwrap();
    assert!(!it.world.good_for(it.home, bench, None).contains(&mika));
    // A second one is no news to anybody, and money that is not earned gladdens nobody.
    let kind = it.world.catalogue().kind_of(&"game-table".into()).unwrap();
    assert!(it.world.good_for(it.home, kind, None).is_empty());
    it.purse(3000, &[]);
    let kind = it.world.catalogue().kind_of(&"record-player".into());
    assert!(
        it.world
            .would_gladden(it.home, kind.unwrap(), None)
            .is_empty()
    );
}

#[test]
fn what_nobody_needs_gladdens_nobody() {
    let mut it = home();
    let teo = it.named("Teo");
    it.purse(3000, &[(teo, 2000)]);
    let events = it.buy("table.small");
    assert!(!events.iter().any(|e| matches!(e, Event::Provided { .. })));
    assert_eq!(it.feels(teo, Moment::WellSpent), None);
    assert!(it.brought(teo) < 2000, "it is spent all the same");
}

#[test]
fn one_may_work_for_what_one_wants_oneself() {
    let mut it = home();
    let marlo = it.named("Marlo");
    // No child here who would be glad of it too, and come first.
    let mika = it.named("Mika");
    it.person(mika).age = Some(CHILDHOOD);
    it.person(marlo).wish = Some(Wished::new(Wish::Show, 0));
    // Whatever they make best with their hands, there is nothing here to do it with.
    let craft = it.world.craft(&it.world.state.people[&marlo]);
    let kind = if craft == Skill::Painting {
        "easel"
    } else {
        "workbench"
    };
    let lot = it.world.state.lots.get_mut(&it.lot).unwrap();
    lot.objects.retain(|_, object| object.kind.as_str() != kind);
    it.purse(3000, &[(marlo, 500)]);
    let of = it.world.catalogue().kind_of(&kind.into()).unwrap();
    assert!(it.world.good_for(it.home, of, None).contains(&marlo));
    it.buy(kind);
    assert_eq!(it.feels(marlo, Moment::WellSpent), Some(None));
}

#[test]
fn paid_bills_keep_a_home_and_a_purpose_makes_better_days() {
    let mut it = home();
    let (ines, teo) = (it.named("Ines"), it.named("Teo"));
    it.world.state.step = 6 * DAY + 9 * HOUR + HOUR / 2;
    it.purse(5000, &[(teo, 1000)]);
    for _ in 0..HOUR {
        it.world.step();
    }
    assert_eq!(it.feels(teo, Moment::KeptHome), Some(None));
    assert_eq!(it.feels(ines, Moment::KeptHome), None);
    // On their first day of work after it they know what they go for.
    while it.world.day() < 9 {
        it.world.step();
    }
    let marks = |id: PersonId| {
        let job = it.world.state.people[&id].job.as_ref().unwrap();
        job.marks.iter().any(|(mark, _)| *mark == Mark::Purpose)
    };
    assert!(marks(teo));
}

#[test]
fn the_more_of_it_is_theirs_the_longer_it_is_felt() {
    let mut it = home();
    let (ines, teo) = (it.named("Ines"), it.named("Teo"));
    it.purse(5000, &[(ines, 300), (teo, 900)]);
    it.buy("game-table");
    let now = it.world.state.step;
    let until = |it: &Home, id: PersonId| {
        let felt = &it.world.state.people[&id].felt;
        let felt = felt.iter().find(|felt| felt.what == Moment::WellSpent);
        felt.unwrap().until - now
    };
    let first = until(&it, teo);
    assert!(first > 2 * until(&it, ines));
    // The next piece comes on top, but nobody lives on it for longer than a week.
    it.buy("record-player");
    assert!(until(&it, teo) > first && until(&it, teo) <= 7 * DAY);
}

#[test]
fn a_pretty_thing_counts_where_it_makes_a_dull_room_pleasant() {
    let mut it = home();
    let teo = it.named("Teo");
    it.purse(5000, &[(teo, 900)]);
    let rug = it.world.catalogue().kind_of(&"rug".into()).unwrap();
    assert!(it.world.good_for(it.home, rug, None).is_empty());
    let plan = it.world.plan(it.lot);
    let mut seen = [false; 2];
    for room in &plan.rooms {
        let glad = !(it.world.would_gladden(it.home, rug, Some(room.tiles[0]))).is_empty();
        assert!(!glad || (!room.outdoors && room.charm < 7));
        seen[usize::from(glad)] = true;
    }
    assert!(it.world.has_dull_room(it.home));
    assert_eq!(seen, [true; 2]);
}

impl Home {
    fn change(&mut self, what: Build) -> Vec<Event> {
        self.world.take_events();
        let lot = self.lot;
        let done = self.world.apply(ME, &Command::Build { lot, what });
        done.expect("it is built");
        self.world.take_events()
    }

    /// Takes away what stands where the smaller bedroom is to be parted.
    fn make_way(&mut self) {
        let lot = self.world.state.lots.get_mut(&self.lot).unwrap();
        let in_way = |object: &Object| object.kind.as_str() == "bookshelf";
        lot.objects.retain(|_, object| !in_way(object));
    }
}

/// The wall that parts the bedroom of the child from that of their uncle, and the door in it.
const PARTED: Build = Build::Walls {
    level: 0,
    from: (11, 2),
    to: (11, 5),
};

fn door() -> Build {
    Build::Opening {
        edge: Edge::new(11, 3, Along::Y),
        kind: Some("door".into()),
    }
}

fn housed(events: &[Event]) -> Vec<(PersonId, PersonId)> {
    let all = events.iter().filter_map(|event| match event {
        Event::Housed { by, whom } => Some((*by, *whom)),
        _ => None,
    });
    all.collect()
}

#[test]
fn who_paid_for_it_is_glad_of_a_room_built_for_their_child() {
    let mut it = home();
    let (ines, teo) = (it.named("Ines"), it.named("Teo"));
    let (marlo, mika) = (it.named("Marlo"), it.named("Mika"));
    it.make_way();
    it.purse(3000, &[(teo, 1000)]);
    // The game says so beforehand.
    let would = it.world.would_be_glad(it.home, it.lot, &PARTED);
    assert_eq!(would, [(teo, mika)]);
    let events = it.change(PARTED);
    assert_eq!(housed(&events), would);
    assert_eq!(it.feels(teo, Moment::WellSpent), Some(Some(mika)));
    assert_eq!(it.feels(ines, Moment::WellSpent), None);
    let past = &it.world.state.people[&mika].feelings[&teo].past;
    assert!(past.iter().any(|past| past.deed == Deed::ProvidedFor));
    assert!(it.world.state.households[&it.home].built.is_empty());
    // Without a door the other half is no room to live in.
    it.person(teo).feelings.get_mut(&marlo).unwrap().liking = 60;
    let events = it.change(door());
    assert_eq!(housed(&events), [(teo, marlo)]);
    // Torn down and built up again it is no news.
    let (level, from, to) = (0, (11, 2), (11, 5));
    it.change(Build::Clear { level, from, to });
    assert_eq!(housed(&it.change(PARTED)), []);
    assert_eq!(housed(&it.change(door())), []);
}

#[test]
fn wages_wait_in_the_walls_until_somebody_sleeps_there() {
    let mut it = home();
    let (teo, mika) = (it.named("Teo"), it.named("Mika"));
    it.purse(3000, &[(teo, 1000)]);
    let built = |it: &Home| it.world.state.households[&it.home].built.get(&teo).copied();
    // Paint where nobody has a room of their own gladdens nobody yet.
    let tile = {
        let bed = it.world.state.people[&mika].bed.unwrap();
        it.world.state.lots[&it.lot].objects[&bed].cell.tile()
    };
    let paint = Some("dusk".into());
    let events = it.change(Build::PaintRoom { tile, paint });
    assert_eq!(housed(&events), []);
    let paid = 1000 - it.brought(teo);
    assert!(paid >= 25, "{paid}");
    assert_eq!(built(&it), Some(paid));
    // The uncle's bed goes elsewhere: now the room is the child's.
    let bed = it.world.state.people[&it.named("Marlo")].bed.unwrap();
    let ways = (4..26).flat_map(|x| (10..18).map(move |y| Cell::new(x, y)));
    let mut ways = ways.flat_map(|cell| {
        Turn::ALL.map(|turn| Build::Move {
            object: bed,
            cell,
            turn,
        })
    });
    let fits = |what: &Build| it.world.preview(it.home, it.lot, what).is_ok();
    let what = ways.find(fits).expect("room for it");
    assert_eq!(
        it.world.would_be_glad(it.home, it.lot, &what),
        [(teo, mika)]
    );
    assert_eq!(housed(&it.change(what)), [(teo, mika)]);
    assert_eq!(built(&it), None);
}

#[test]
fn the_first_night_makes_a_room_somebodys_own() {
    let mut it = home();
    let (teo, mika) = (it.named("Teo"), it.named("Mika"));
    it.make_way();
    it.person(mika).bed = None;
    it.purse(3000, &[(teo, 1000)]);
    let mut events = it.change(PARTED);
    events.extend(it.change(door()));
    assert!(!housed(&events).contains(&(teo, mika)));
    for _ in 0..2 * DAY {
        it.world.step();
        if housed(&it.world.take_events()).contains(&(teo, mika)) {
            assert!(it.world.state.people[&mika].bed.is_some());
            return;
        }
    }
    panic!("nobody is glad of the room");
}
