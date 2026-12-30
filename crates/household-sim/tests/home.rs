//! What a player does to a home, and what is written down of it.

use household_sim::build::Build;
use household_sim::catalogue::{OWN_SHAPES, OWN_USES};
use household_sim::grid::{Along, Cell, Edge, Tile, Turn};
use household_sim::home::{LotId, ObjectId, Switch};
use household_sim::person::{HOUR, MINUTE, PersonId};
use household_sim::picture::{Album, PictureId, PictureMeta};
use household_sim::save::{Home, VERSION};
use household_sim::task::{Activity, Why};
use household_sim::{Catalogue, Command, Event, PlayerId, Refusal, Speed, Trouble, World, starter};

const ME: PlayerId = PlayerId(1);

fn home() -> (World, LotId) {
    let world = starter::start(3, ME, Catalogue::own());
    let lot = *world.state.lots.keys().next().unwrap();
    (world, lot)
}

fn build(world: &mut World, lot: LotId, what: Build) -> Result<(), Refusal> {
    world.apply(ME, &Command::Build { lot, what })
}

fn find(world: &World, lot: LotId, kind: &str) -> ObjectId {
    let all = &world.lot(lot).unwrap().objects;
    *all.iter().find(|(_, o)| o.kind.as_str() == kind).unwrap().0
}

fn person(world: &World, name: &str) -> PersonId {
    *world
        .state
        .people
        .iter()
        .find(|(_, p)| p.name == name)
        .unwrap()
        .0
}

fn money(world: &World) -> i32 {
    world.state.households.values().next().unwrap().money
}

#[test]
fn nothing_is_wrong_with_the_first_home() {
    let (world, lot) = home();
    assert_eq!(world.troubles(lot), []);
    let indoors = world.plan(lot).rooms.iter().filter(|room| !room.outdoors);
    assert_eq!(indoors.count(), 4);
}

#[test]
fn somebody_does_what_they_are_told() {
    let (mut world, lot) = home();
    let id = person(&world, "Marlo");
    let shelf = find(&world, lot, "bookshelf");
    let what = Activity::Use {
        object: shelf,
        offer: 0,
    };
    world
        .apply(ME, &Command::Order { person: id, what })
        .unwrap();
    let mut seen = Vec::new();
    for _ in 0..HOUR {
        world.step();
        let marlo = world.person(id).unwrap();
        if let Some(errand) = marlo
            .queue
            .first()
            .filter(|t| t.why == Why::Told)
            .and_then(|t| t.acting())
            && seen.last() != Some(&errand.movement)
        {
            seen.push(errand.movement);
        }
    }
    use household_sim::catalogue::Movement::{Reach, SitRead};
    assert_eq!(seen, [Reach, SitRead]);
}

#[test]
fn the_queue_is_reordered_and_cancelled() {
    let (mut world, lot) = home();
    let id = person(&world, "Teo");
    let use_of = |world: &World, kind: &str| Activity::Use {
        object: find(world, lot, kind),
        offer: 0,
    };
    for kind in ["plant", "armchair", "basin"] {
        let what = use_of(&world, kind);
        world
            .apply(ME, &Command::Order { person: id, what })
            .unwrap();
    }
    let ids = |world: &World| {
        world
            .person(id)
            .unwrap()
            .queue
            .iter()
            .map(|t| t.id)
            .collect::<Vec<_>>()
    };
    let [a, b, c] = ids(&world)[..] else { panic!() };
    world
        .apply(
            ME,
            &Command::Shift {
                person: id,
                task: c,
                to: 0,
            },
        )
        .unwrap();
    assert_eq!(ids(&world), [c, a, b]);
    world
        .apply(
            ME,
            &Command::Cancel {
                person: id,
                task: a,
            },
        )
        .unwrap();
    assert_eq!(ids(&world), [c, b]);
    assert_eq!(
        world.apply(
            ME,
            &Command::Cancel {
                person: id,
                task: a
            }
        ),
        Err(Refusal::Unknown)
    );
}

#[test]
fn time_stands_still_when_paused_and_strangers_are_refused() {
    let (mut world, lot) = home();
    world.apply(ME, &Command::Speed(Speed::Paused)).unwrap();
    let step = world.state.step;
    world.tick();
    assert_eq!(world.state.step, step);
    world.apply(ME, &Command::Speed(Speed::Faster)).unwrap();
    world.tick();
    assert_eq!(world.state.step, step + 10);
    let before = world.hash();
    let stranger = PlayerId(2);
    assert_eq!(
        world.apply(stranger, &Command::Speed(Speed::Paused)),
        Err(Refusal::Stranger)
    );
    // A neighbour may neither build here nor tell anybody here what to do.
    let mut next_door = world.clone();
    let theirs = next_door.add_household("Next door", 100);
    next_door.join(stranger, theirs).unwrap();
    let what = Build::Sell {
        object: find(&world, lot, "sofa"),
    };
    assert_eq!(
        next_door.apply(stranger, &Command::Build { lot, what }),
        Err(Refusal::NotYours)
    );
    let order = Command::Order {
        person: person(&world, "Ines"),
        what: Activity::Cook { hob: None },
    };
    assert_eq!(next_door.apply(stranger, &order), Err(Refusal::NotYours));
    assert_eq!(world.hash(), before);
}

#[test]
fn walls_make_rooms_and_nobody_is_walled_in_unsaid() {
    let (mut world, lot) = home();
    let had = money(&world);
    let what = Build::Walls {
        level: 0,
        from: (3, 10),
        to: (6, 10),
    };
    build(&mut world, lot, what).unwrap();
    assert_eq!(money(&world), had - 60);
    build(
        &mut world,
        lot,
        Build::Walls {
            level: 0,
            from: (3, 12),
            to: (6, 12),
        },
    )
    .unwrap();
    build(
        &mut world,
        lot,
        Build::Walls {
            level: 0,
            from: (3, 10),
            to: (3, 12),
        },
    )
    .unwrap();
    let id = person(&world, "Teo");
    world.state.people.get_mut(&id).unwrap().spot = Cell::new(9, 21).middle();
    let last = Build::Walls {
        level: 0,
        from: (6, 10),
        to: (6, 12),
    };
    let household = *world.state.households.keys().next().unwrap();
    let (price, warns) = world.preview(household, lot, &last).unwrap();
    assert_eq!((price, warns), (40, vec![Trouble::ShutIn(id)]));
    build(&mut world, lot, last).unwrap();
    assert_eq!(world.troubles(lot), [Trouble::ShutIn(id)]);
    assert!(world.plan(lot).is_indoors(Tile::new(4, 11)));
    let door = Build::Opening {
        edge: Edge::new(4, 12, Along::X),
        kind: Some("door".into()),
    };
    build(&mut world, lot, door).unwrap();
    assert_eq!(world.troubles(lot), []);
}

#[test]
fn furniture_has_to_fit() {
    let (mut world, lot) = home();
    let buy = |x, y, turn| Build::Buy {
        kind: "armchair".into(),
        cell: Cell::new(x, y),
        turn,
        picture: None,
    };
    assert_eq!(
        build(&mut world, lot, buy(6, 4, Turn::SOUTH)),
        Err(Refusal::InTheWay)
    );
    assert_eq!(
        build(&mut world, lot, buy(31, 25, Turn::SOUTH)),
        Err(Refusal::OffTheLot)
    );
    // Half in the house and half out of it.
    assert_eq!(
        build(&mut world, lot, buy(25, 11, Turn::SOUTH)),
        Err(Refusal::InTheWay)
    );
    build(&mut world, lot, buy(28, 6, Turn::SOUTH)).unwrap();
    let lamp = |x, y, turn| Build::Buy {
        kind: "lamp.wall".into(),
        cell: Cell::new(x, y),
        turn,
        picture: None,
    };
    assert_eq!(
        build(&mut world, lot, lamp(14, 14, Turn::SOUTH)),
        Err(Refusal::NeedsWall)
    );
    // One who pays has to have it.
    let id = *world.state.households.keys().next().unwrap();
    world.state.households.get_mut(&id).unwrap().money = 10;
    assert_eq!(
        build(&mut world, lot, buy(28, 9, Turn::SOUTH)),
        Err(Refusal::TooDear)
    );
    let sofa = find(&world, lot, "sofa");
    build(&mut world, lot, Build::Sell { object: sofa }).unwrap();
    assert_eq!(money(&world), 10 + 416);
}

#[test]
fn what_cannot_be_reached_is_said() {
    let (mut world, lot) = home();
    let door = Build::Opening {
        edge: Edge::new(6, 5, Along::X),
        kind: None,
    };
    build(&mut world, lot, door).unwrap();
    let troubles = world.troubles(lot);
    assert!(
        troubles.contains(&Trouble::NoWayTo(find(&world, lot, "toilet"))),
        "{troubles:?}"
    );
    assert!(troubles.contains(&Trouble::Missing(household_sim::catalogue::Service::Toilet)));
}

#[test]
fn building_around_people_leaves_nobody_in_the_furniture() {
    let (mut world, lot) = home();
    for _ in 0..3 * HOUR {
        world.step();
    }
    for round in 0..60 {
        let objects: Vec<_> = world
            .lot(lot)
            .unwrap()
            .objects
            .iter()
            .map(|(&id, o)| (id, o.clone()))
            .collect();
        let (id, object) = &objects[round * 7 % objects.len()];
        let (x, y) = (2 + (round as i16 * 5) % 26, 3 + (round as i16 * 11) % 20);
        let _ = build(
            &mut world,
            lot,
            Build::Move {
                object: *id,
                cell: Cell::new(x, y),
                turn: object.turn.next(),
            },
        );
        for person in world.state.people.values() {
            assert!(person.lot().is_none() || world.plan(lot).is_free(person.spot.cell()));
        }
        for _ in 0..20 * MINUTE {
            world.step();
        }
    }
}

fn picture() -> (PictureMeta, Album) {
    let bytes = vec![0xff, 0xd8, 0xff, 0xe0, 1, 2, 3];
    let id = PictureId::of(&bytes);
    let meta = PictureMeta {
        id,
        name: "Our holiday".into(),
        width: 320,
        height: 200,
    };
    (meta, Album::from([(id, bytes)]))
}

#[test]
fn a_saved_world_goes_on_as_if_nothing_had_happened() {
    let (mut world, lot) = home();
    let (meta, album) = picture();
    world.apply(ME, &Command::Bring(meta.clone())).unwrap();
    // Wherever there is a wall with room for it.
    let hung = (0..30 * 30).any(|i| {
        let hang = Build::Buy {
            kind: "picture".into(),
            cell: Cell::new(i % 30, i / 30),
            turn: Turn::SOUTH,
            picture: Some(meta.id),
        };
        build(&mut world, lot, hang).is_ok()
    });
    assert!(hung);
    for _ in 0..5 * HOUR {
        world.step();
    }
    let text = world.save(&album);
    let (mut back, pictures) = World::load(&text, Catalogue::own()).unwrap();
    assert_eq!((back.hash(), &pictures), (world.hash(), &album));
    for _ in 0..DAY {
        world.step();
        back.step();
    }
    assert_eq!(back.hash(), world.hash());
}
const DAY: u64 = 24 * HOUR;

#[test]
fn a_home_moves_into_another_world() {
    let (mut world, lot) = home();
    let (meta, album) = picture();
    world.apply(ME, &Command::Bring(meta.clone())).unwrap();
    let rug = Build::Buy {
        kind: "rug.picture".into(),
        cell: Cell::new(18, 20),
        turn: Turn::SOUTH,
        picture: Some(meta.id),
    };
    build(&mut world, lot, rug).unwrap();
    for _ in 0..7 * HOUR {
        world.step();
    }
    let household = world.lot(lot).unwrap().owner.unwrap();
    let text = world.write_home(household, &album).unwrap();
    println!(
        "a home's file has {} bytes, a world's state {}",
        text.len(),
        world.bytes().len()
    );
    let read = Home::read(&text, world.catalogue()).unwrap();
    assert_eq!((&read.album, read.returned.len()), (&album, 0));
    // Next door to the one it came from.
    let (second, theirs) = world.settle_home(read, (20_000, 0));
    assert_eq!(world.members(second).count(), 3);
    let known = world.members(second).flat_map(|(_, p)| p.feelings.keys());
    assert!(
        known
            .into_iter()
            .all(|id| world.person(*id).is_some_and(|p| p.household == second))
    );
    assert_eq!(
        world.lot(theirs).unwrap().objects.len(),
        world.lot(lot).unwrap().objects.len()
    );
    assert_eq!(world.troubles(theirs), []);
    world.take_events();
    let mut missed = Vec::new();
    for _ in 0..DAY {
        world.step();
        missed.extend(world.take_events().into_iter().filter(|event| {
            matches!(event, Event::MissedWork(id) if world.person(*id).is_some_and(|p| p.household == second))
        }));
    }
    assert_eq!(missed, [], "they moved in after work had begun");
}

#[test]
fn files_that_are_not_right_are_refused() {
    let (world, _) = home();
    let catalogue = Catalogue::own();
    let text = world.save(&Album::new());
    let load = |text: &str| {
        World::load(text, catalogue.clone())
            .map(|_| ())
            .unwrap_err()
    };
    let of = |version: u32| {
        let now = format!("\"version\":{VERSION}");
        assert!(text.contains(&now));
        text.replacen(&now, &format!("\"version\":{version}"), 1)
    };
    assert!(load(&of(0)).contains("never written"));
    assert!(load(&of(VERSION + 1)).contains("newer"));
    assert!(load(&text[..text.len() / 2]).contains("no file"));
    assert!(load("{}").contains("no file"));
    assert!(load(&text.replace("\"size\":[16,13]", "\"size\":[16000,13]")).contains("damaged"));
    let household = *world.state.households.keys().next().unwrap();
    let home = world.write_home(household, &Album::new()).unwrap();
    // A piece this game does not have is paid back.
    let odd = home.replacen("\"kind\":\"easel\"", "\"kind\":\"harpsichord\"", 1);
    let read = Home::read(&odd, &catalogue).unwrap();
    assert_eq!(read.returned, ["harpsichord"]);
    assert_eq!(read.household.money, starter::MONEY + 210);
}

#[test]
fn lamps_and_pictures_keep_their_rules() {
    let (mut world, lot) = home();
    let lamp = find(&world, lot, "lamp.floor");
    let switch = |object, switch| Command::Lamp {
        lot,
        object,
        switch,
    };
    assert!(!world.is_lit(lot, lamp));
    world.apply(ME, &switch(lamp, Switch::On)).unwrap();
    assert!(world.is_lit(lot, lamp));
    let sofa = find(&world, lot, "sofa");
    assert_eq!(
        world.apply(ME, &switch(sofa, Switch::On)),
        Err(Refusal::NotPossible)
    );
    let (mut meta, _) = picture();
    meta.width = 5000;
    assert_eq!(
        world.apply(ME, &Command::Bring(meta)),
        Err(Refusal::NotPossible)
    );
}

#[test]
fn the_catalogue_is_checked_like_anybodys() {
    let own = Catalogue::read(OWN_SHAPES, OWN_USES).unwrap();
    assert!(own.kinds.len() > 25);
    let wrong = |from: &str, to: &str| {
        assert!(OWN_USES.contains(from), "{from}");
        Catalogue::read(OWN_SHAPES, &OWN_USES.replacen(from, to, 1)).unwrap_err()
    };
    assert!(wrong("\"price\": 420", "\"price\": -1").contains("fridge"));
    assert!(wrong("\"wash\": 340", "\"wash\": 100000").contains("too much"));
    assert!(wrong("\"key\": \"stove\"", "\"key\": \"forge\"").contains("the kit has no"));
    assert!(wrong("\"places\": [\"along\"]", "\"places\": [\"under\"]").contains("no place"));
    assert!(wrong("household-catalogue-v1", "household-catalogue-v9").contains("v9"));
    assert!(Catalogue::read(&OWN_SHAPES.replacen("floor", "ceiling", 1), OWN_USES).is_err());
}

/// What game-server sends of a world at once (docs/server.md).
#[test]
fn a_home_in_use_fits_a_snapshot() {
    let street = starter::street(1, PlayerId(1), Catalogue::own());
    for (mut world, most) in [(home().0, 20_000), (street, 60_000)] {
        for _ in 0..3 * DAY {
            world.step();
        }
        let bytes = world.bytes().len();
        println!("{bytes} bytes");
        assert!(bytes < most, "{bytes} bytes");
    }
}
