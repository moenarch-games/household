//! Homes next to each other: who comes and goes, what a guest may do, and what passes between them.

use household_sim::build::Build;
use household_sim::catalogue::{Need, Service};
use household_sim::home::{HouseholdId, LotId, ObjectId};
use household_sim::pass::{LENT, Terms};
use household_sim::person::{DAY, Deed, HOUR, MINUTE, Needs, PersonId};
use household_sim::save::Home;
use household_sim::street::{ENOUGH, Welcome};
use household_sim::task::{Activity, Manner};
use household_sim::{Catalogue, Command, Event, PlayerId, Refusal, World, starter};

const ME: PlayerId = PlayerId(1);
const NEXT: PlayerId = PlayerId(2);

struct Street {
    world: World,
    home: HouseholdId,
    lot: LotId,
    marlo: PersonId,
    juna: PersonId,
    workshop: HouseholdId,
}

fn street() -> Street {
    street_of(2)
}

fn street_of(seed: u64) -> Street {
    let world = starter::street(seed, ME, Catalogue::own());
    let named = |name: &str| {
        let mut all = world.state.people.iter();
        *all.find(|(_, p)| p.name == name).unwrap().0
    };
    let (marlo, juna) = (named("Marlo"), named("Juna"));
    let home = world.state.people[&marlo].household;
    let workshop = world.state.people[&juna].household;
    let lot = world.home_of(home).unwrap();
    let mut it = Street {
        world,
        home,
        lot,
        marlo,
        juna,
        workshop,
    };
    // The first morning everybody is at home, up and free.
    it.doors(Welcome::Nobody);
    it.at_leisure();
    let ten = 10 * 60;
    it.run((ten + 24 * 60 - it.world.minute()) % (24 * 60) * MINUTE);
    it.doors(Welcome::Anybody);
    // And nobody has said yet where they will be in the evening.
    for person in it.world.state.people.values_mut() {
        person.asked = None;
    }
    it
}

impl Street {
    fn ask(&mut self, command: &Command) -> Result<(), Refusal> {
        self.world.apply(ME, command)
    }

    fn run(&mut self, steps: u64) -> Vec<Event> {
        let mut all = Vec::new();
        for _ in 0..steps {
            self.world.step();
            all.extend(self.world.take_events());
        }
        all
    }

    fn until(&mut self, hours: u64, what: impl Fn(&Event) -> bool) -> bool {
        (0..hours * HOUR).any(|_| {
            self.world.step();
            self.world.take_events().iter().any(&what)
        })
    }

    fn person(&mut self, id: PersonId) -> &mut household_sim::person::Person {
        self.world.state.people.get_mut(&id).unwrap()
    }

    fn doors(&mut self, welcome: Welcome) {
        for home in self.world.state.households.values_mut() {
            home.welcome = welcome;
        }
    }

    /// Stops everybody's own ideas from getting in the way: they are well and have the day off.
    fn at_leisure(&mut self) {
        for person in self.world.state.people.values_mut() {
            person.job = None;
            person.needs = Needs::default();
        }
    }

    /// Marlo goes over to the workshop.
    fn over(&mut self) {
        self.at_leisure();
        let workshop = self.world.state.households.get_mut(&self.workshop);
        workshop.unwrap().welcome = Welcome::Anybody;
        let order = Command::Order {
            person: self.marlo,
            what: Activity::Visit { to: self.workshop },
        };
        self.ask(&order).unwrap();
        let (guest, at) = (self.marlo, self.workshop);
        let came = |event: &Event| matches!(event, Event::CameOver { guest: g, host, .. } if *g == guest && *host == at);
        assert!(self.until(3, came), "is let in");
    }

    /// Marlo paints something good, and it hangs at the first home.
    fn painting(&mut self) -> ObjectId {
        self.doors(Welcome::Nobody);
        self.at_leisure();
        let all = &self.world.lot(self.lot).unwrap().objects;
        let easel = all.iter().find(|(_, o)| o.kind.as_str() == "easel");
        let paint = Command::Order {
            person: self.marlo,
            what: Activity::Use {
                object: *easel.unwrap().0,
                offer: 1,
            },
        };
        self.ask(&paint).unwrap();
        let marlo = self.marlo;
        let kept = |event: &Event| matches!(event, Event::Kept { person, .. } if *person == marlo);
        assert!(self.until(12, kept));
        let lot = self.world.state.lots.get_mut(&self.lot).unwrap();
        let mut all = lot.objects.iter_mut();
        let (&id, object) = all.find(|(_, o)| o.made.is_some()).unwrap();
        object.paid = 80;
        object.made.as_mut().unwrap().quality = 90;
        id
    }
}

#[test]
fn the_homes_a_street_comes_with_are_sound() {
    let catalogue = Catalogue::own();
    for text in starter::NEIGHBOURS {
        let home = Home::read(text, &catalogue).unwrap();
        assert!(home.returned.is_empty(), "{:?}", home.returned);
    }
    let street = street();
    assert_eq!(street.world.state.households.len(), 4);
    for (&id, lot) in &street.world.state.lots {
        assert!(street.world.troubles(id).is_empty(), "{}", lot.name);
    }
}

#[test]
fn a_guest_uses_and_talks_and_leaves_the_rest_alone() {
    let mut it = street();
    it.over();
    let (marlo, juna) = (it.marlo, it.juna);
    let there = it.world.state.people[&marlo].lot().unwrap();
    let catalogue = Catalogue::own();
    let lot = it.world.lot(there).unwrap().clone();
    let offered = |service: Service| {
        lot.objects.iter().find_map(|(&object, o)| {
            let kind = catalogue.kind_of(&o.kind)?;
            let offer = (kind.offers.iter()).position(|offer| offer.service == Some(service))?;
            Some(Activity::Use {
                object,
                offer: offer as u8,
            })
        })
    };
    let can = |what: Activity| it.world.can(marlo, &what);
    assert_eq!(can(offered(Service::Toilet).unwrap()), Ok(()));
    assert_eq!(can(offered(Service::Seat).unwrap()), Ok(()));
    let bed = lot
        .objects
        .iter()
        .find(|(_, o)| o.kind.as_str().starts_with("bed"));
    let sleep = Activity::Use {
        object: *bed.unwrap().0,
        offer: 0,
    };
    assert_eq!(can(sleep), Err(Refusal::OnlyHosts));
    assert_eq!(can(Activity::Cook { hob: None }), Err(Refusal::OnlyHosts));
    assert_eq!(
        can(Activity::Snack { store: None }),
        Err(Refusal::OnlyHosts)
    );
    let talk = Activity::Talk {
        with: juna,
        manner: Manner::Chat,
    };
    if it.world.state.people[&juna].lot() == Some(there) {
        assert_eq!(it.world.can(marlo, &talk), Ok(()));
    }
    // Nor does a player build or sell where they do not live, or direct those who do.
    let sells = Build::Sell {
        object: *lot.objects.keys().next().unwrap(),
    };
    let build = Command::Build {
        lot: there,
        what: sells,
    };
    assert_eq!(it.ask(&build), Err(Refusal::NotYours));
    let order = Command::Order {
        person: juna,
        what: Activity::GoHome,
    };
    assert_eq!(it.ask(&order), Err(Refusal::NotYours));
    // They go home by themselves some time, and both sides keep something of it.
    let went = |event: &Event| matches!(event, Event::WentHome { guest, .. } if *guest == marlo);
    assert!(it.until(8, went));
    assert!(it.world.owes(it.home, it.workshop) > 0);
}

#[test]
fn a_door_can_stay_shut() {
    let mut it = street();
    it.at_leisure();
    assert_eq!(it.ask(&Command::Door(Welcome::Nobody)), Ok(()));
    let juna = it.juna;
    let marlo = it.marlo;
    it.person(marlo).like(juna, 90, 60);
    let shut = |it: &Street| {
        it.world
            .door(it.home, juna, &it.world.state.people[&juna])
            .is_err()
    };
    assert!(shut(&it), "nobody means nobody");
    it.ask(&Command::Door(Welcome::Friends)).unwrap();
    assert!(!shut(&it), "but a friend");
    it.person(marlo).like(juna, -90, 60);
    assert!(shut(&it), "and no stranger");
    it.ask(&Command::Door(Welcome::Anybody)).unwrap();
    assert!(!shut(&it));
    // Whoever comes often and never asks anybody back is not let in for ever.
    let (theirs, ours) = (it.workshop, it.home);
    let favours = &mut it.world.state.households.get_mut(&theirs).unwrap().favours;
    favours.insert(ours, ENOUGH as i16 + 10);
    assert!(shut(&it));
}

#[test]
fn whoever_is_asked_comes_and_eats_with_them() {
    // They always come. Whether all sit down at the same time is up to them, about every other
    // evening.
    let together = (1..=6).any(an_evening);
    assert!(
        together,
        "not once in six evenings have they eaten together"
    );
}

/// Juna is asked over: whether there was a dinner with everybody at one table.
fn an_evening(seed: u64) -> bool {
    let mut it = street_of(seed);
    it.doors(Welcome::Nobody);
    let (marlo, juna) = (it.marlo, it.juna);
    it.person(juna).like(marlo, 40, 60);
    let ask = Command::Ask {
        by: marlo,
        guest: juna,
    };
    assert_eq!(it.ask(&ask), Ok(()));
    assert_eq!(it.ask(&ask), Err(Refusal::NoTime), "once is enough");
    assert_eq!(
        it.world.apply(NEXT, &Command::Decline(juna)),
        Err(Refusal::Stranger)
    );
    assert_eq!(it.ask(&Command::Decline(juna)), Err(Refusal::NotYours));
    assert_eq!(it.world.expected(it.home, 24).count(), 1);
    let evening = it.world.state.people[&juna].asked.unwrap().at;
    it.run(evening - 90 * MINUTE - it.world.state.step);
    it.at_leisure();
    for person in it.world.state.people.values_mut() {
        person.needs.set(Need::Food, 45);
    }
    let mut all = it.world.state.people.iter();
    let teo = *all.find(|(_, p)| p.name == "Teo").unwrap().0;
    let cook = Command::Order {
        person: teo,
        what: Activity::Cook { hob: None },
    };
    it.ask(&cook).unwrap();
    let came = |event: &Event| matches!(event, Event::CameOver { guest, asked: true, .. } if *guest == juna);
    assert!(it.until(4, came));
    let went = |event: &Event| matches!(event, Event::WentHome { guest, .. } if *guest == juna);
    assert!(it.until(8, went));
    let past = &it.world.state.people[&juna].feelings;
    let ate = (past.values()).any(|f| f.past.iter().any(|past| past.deed == Deed::AteTogether));
    // A dinner is owed for, whatever the guest gives back.
    let held = it.world.state.households[&it.home].held.as_ref().unwrap();
    assert!(
        held.food > 0 && held.quality > 0 && held.sat.len() == 1,
        "{held:?}"
    );
    assert!(!ate || it.world.owes(it.workshop, it.home) >= 2);
    ate
}

#[test]
fn a_painting_hangs_next_door_with_its_makers_name() {
    let mut it = street();
    let object = it.painting();
    let hand = |it: &Street, terms| Command::Hand {
        object,
        to: it.workshop,
        terms,
    };
    let lend = hand(&it, Terms::Lend);
    assert_eq!(it.ask(&lend), Err(Refusal::NobodyThere));
    it.over();
    assert_eq!(it.ask(&lend), Ok(()));
    let there = it.world.home_of(it.workshop).unwrap();
    assert_eq!(it.world.lot_of(object), Some(there));
    assert_eq!(it.world.hung_elsewhere(it.marlo, it.home), 1);
    let hung = it.world.lot(there).unwrap().objects[&object].clone();
    assert_eq!(hung.made.unwrap().name, "Marlo");
    // It is still the lender's, who may have it back at any time.
    let sell = Command::Build {
        lot: there,
        what: Build::Sell { object },
    };
    it.world.join(NEXT, it.workshop).unwrap();
    let sold = it.world.apply(NEXT, &sell);
    assert!(sold.is_err(), "nobody sells what was lent to them");
    let back = it.world.apply(NEXT, &Command::CallBack(object));
    assert_eq!(back, Err(Refusal::NotYours));
    it.world.leave(NEXT);
    assert_eq!(it.ask(&Command::CallBack(object)), Ok(()));
    assert_eq!(it.world.lot_of(object), Some(it.lot));
    // Sold, it is paid for, and nobody owes anybody anything for it.
    let theirs = it.world.state.households.get_mut(&it.workshop).unwrap();
    theirs.money = 3_000;
    let (before, owes) = (
        it.world.state.households[&it.home].money,
        it.world.owes(it.workshop, it.home),
    );
    let sell = hand(&it, Terms::Sell);
    assert_eq!(it.ask(&sell), Ok(()));
    assert!(it.world.state.households[&it.home].money > before + 80);
    assert_eq!(it.world.owes(it.workshop, it.home), owes);
    assert!(it.ask(&Command::CallBack(object)).is_err(), "it is theirs");
}

#[test]
fn what_was_lent_comes_back_by_itself() {
    let mut it = street();
    let object = it.painting();
    it.over();
    let lend = Command::Hand {
        object,
        to: it.workshop,
        terms: Terms::Lend,
    };
    it.ask(&lend).unwrap();
    it.run((LENT + 1) * DAY);
    assert_eq!(it.world.lot_of(object), Some(it.lot));
}

/// The household next door may be another player's: then it is theirs to say.
#[test]
fn another_player_answers_for_their_own_home() {
    let mut it = street();
    it.world.join(NEXT, it.workshop).unwrap();
    let object = it.painting();
    it.over();
    let give = Command::Hand {
        object,
        to: it.workshop,
        terms: Terms::Give,
    };
    assert_eq!(it.ask(&give), Ok(()));
    assert_eq!(
        it.world.lot_of(object),
        Some(it.lot),
        "not before they say so"
    );
    let answer = Command::Answer {
        object,
        takes: true,
    };
    assert_eq!(
        it.ask(&answer),
        Err(Refusal::Unknown),
        "it was not offered to us"
    );
    assert_eq!(it.world.apply(NEXT, &answer), Ok(()));
    assert_eq!(it.world.lot_of(object), it.world.home_of(it.workshop));
    let liked = &it.world.state.people[&it.juna].feelings[&it.marlo];
    assert!(
        liked
            .past
            .iter()
            .any(|past| past.deed == Deed::GaveSomething)
    );
    // They send home whoever they like, and only from their own.
    let home = Command::SendHome(it.marlo);
    assert_eq!(it.ask(&home), Err(Refusal::NotYours));
    assert_eq!(it.world.apply(NEXT, &home), Ok(()));
}

/// Nobody plays, and there is a street all the same: visits, dinners, and homes that go on.
#[test]
fn a_street_goes_on_by_itself() {
    let mut world = starter::street(4, ME, Catalogue::own());
    world.leave(ME);
    let (mut visits, mut asked, mut good) = (0, 0, 0);
    for _ in 0..14 * DAY {
        world.step();
        for event in world.take_events() {
            match event {
                Event::CameOver { asked: true, .. } => asked += 1,
                Event::CameOver { .. } => visits += 1,
                Event::WentHome { went: 3.., .. } => good += 1,
                _ => {}
            }
        }
    }
    println!("{visits} dropped in, {asked} came as asked, {good} were good");
    assert!(visits > 20 && asked > 6 && good > 15);
    for home in world.state.households.values() {
        assert!(home.owed == 0 || home.money >= 0, "{} gets by", home.name);
    }
    let known = world.state.people.iter().filter(|(_, p)| {
        let mut others = p.feelings.iter();
        others.any(|(other, f)| {
            f.liking >= 30 && world.person(*other).unwrap().household != p.household
        })
    });
    assert!(known.count() >= 4, "some have friends next door");
}

#[test]
fn a_street_is_saved_and_goes_on_alike() {
    let mut one = street();
    one.run(3 * DAY);
    let text = one.world.save(&household_sim::picture::Album::new());
    let (mut other, _) = World::load(&text, Catalogue::own()).unwrap();
    assert_eq!(one.world.hash(), other.hash());
    for _ in 0..2 * DAY {
        one.world.step();
        other.step();
    }
    assert_eq!(one.world.hash(), other.hash());
}

/// Brings somebody of a home over as if they had been asked, has them well looked after, and
/// sends them home again: what comes of the evening.
fn evening(it: &mut Street, guest: PersonId, by: PersonId) -> household_sim::evening::Held {
    it.doors(Welcome::Nobody);
    it.at_leisure();
    let now = it.world.state.step;
    let host = it.home;
    let at = it.world.home_of(host).unwrap();
    let gate = it.world.lot(at).unwrap().gate.middle();
    let person = it.person(guest);
    person.at = household_sim::person::Whereabouts::Lot(at);
    person.spot = gate;
    person.queue.clear();
    person.visit = Some(household_sim::street::Visit {
        host,
        since: now - 2 * HOUR,
        until: now + HOUR,
        with: by,
        asked: true,
        fed: 80,
        talks: 2,
        seen: 0,
    });
    it.ask(&Command::SendHome(guest)).unwrap();
    let over = |event: &Event| *event == Event::EveningOver { host };
    assert!(it.until(3, over));
    it.world.state.households[&host].held.clone().unwrap()
}

#[test]
fn a_guest_gives_back_what_they_are_good_at() {
    use household_sim::catalogue::Skill;
    use household_sim::evening::Thanks;
    use household_sim::work::{Job, Line};
    let mut it = street();
    let named = |it: &Street, name: &str| {
        let mut all = it.world.state.people.iter();
        *all.find(|(_, p)| p.name == name).unwrap().0
    };
    let (ines, nora) = (named(&it, "Ines"), named(&it, "Nora"));
    let (juna, marlo) = (it.juna, it.marlo);
    it.at_leisure();
    // Nora has got on in the archive, where Ines works too: that is what the game says beforehand
    // and what comes of it.
    let jobs = |it: &mut Street| {
        it.person(nora).job = Some(Job::new(Line::Archive, 2));
        it.person(ines).job = Some(Job::new(Line::Archive, 1));
    };
    jobs(&mut it);
    let likely = it.world.likely(it.home, nora).unwrap();
    assert!(matches!(likely.thanks, Thanks::Word { of, .. } if of == ines));
    assert!(likely.costs > 0 && likely.quality.0 < likely.quality.1);
    // Juna paints better than anybody here, and has no work.
    let thanks = it.world.likely(it.home, juna).unwrap().thanks;
    let skill = Skill::Painting;
    assert!(matches!(thanks, Thanks::Lesson { skill: s, .. } if s == skill));
    let knew: Vec<i16> = (it.world.members(it.home))
        .map(|(_, p)| p.skills.get(&skill).map_or(0, |s| s.level))
        .collect();
    let held = evening(&mut it, juna, marlo);
    assert_eq!(held.sat.len(), 1);
    assert_eq!(held.sat[0].thanks, Some(thanks));
    let knows =
        (it.world.members(it.home)).map(|(_, p)| p.skills.get(&skill).map_or(0, |s| s.level));
    assert!(knows.zip(knew).any(|(now, before)| now > before + 50));
    // The dinner is owed for all the same.
    assert!(it.world.owes(it.workshop, it.home) >= 2);
}

#[test]
fn streets_of_version_4_are_still_read() {
    let catalogue = Catalogue::own();
    let (mut world, _) = World::load(include_str!("kept/world-4.json"), catalogue.clone()).unwrap();
    assert_eq!(world.state.households.len(), 4);
    assert!(
        world
            .state
            .households
            .values()
            .all(|home| home.held.is_none())
    );
    let guests = world.state.people.values().filter(|p| p.visit.is_some());
    assert!(
        guests.count() > 0,
        "somebody was next door when it was kept"
    );
    // The evening that was going on then ends as one does now.
    let ends = (0..DAY).any(|_| {
        world.step();
        let mut events = world.take_events().into_iter();
        events.any(|event| matches!(event, Event::EveningOver { .. }))
    });
    assert!(ends);
    assert!(
        world
            .state
            .households
            .values()
            .any(|home| home.held.is_some())
    );
    Home::read(include_str!("kept/home-4.json"), &catalogue).unwrap();
}

#[test]
fn homes_of_version_2_are_still_read() {
    let catalogue = Catalogue::own();
    let (mut world, _) = World::load(include_str!("kept/world-2.json"), catalogue.clone()).unwrap();
    // What was remembered then is remembered now.
    let past = world.state.people.values();
    let past = past.flat_map(|p| p.feelings.values().map(|f| f.past.len()));
    assert!(past.sum::<usize>() > 0);
    let home = Home::read(include_str!("kept/home-2.json"), &catalogue).unwrap();
    let plot = world.next_plot(home.lot.size);
    world.settle_home(home, plot);
    assert_eq!(world.state.households.len(), 2);
    let mut visits = 0;
    for _ in 0..5 * DAY {
        world.step();
        let events = world.take_events();
        visits += (events.iter())
            .filter(|event| matches!(event, Event::CameOver { .. }))
            .count();
    }
    assert!(visits > 0, "and they get to know each other");
}
