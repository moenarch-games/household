//! What somebody works for: whose wages go into something good, and what that does to them.

use household_sim::build::Build;
use household_sim::catalogue::{Key, Skill};
use household_sim::family::CHILDHOOD;
use household_sim::grid::{Cell, Turn};
use household_sim::home::{HouseholdId, LotId};
use household_sim::person::{DAY, Deed, HOUR, Moment, Person, PersonId};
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
