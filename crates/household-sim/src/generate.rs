//! Homes and households from a seed, for the unattended runs: good ones, bare ones and ones that
//! lack something. They are built by the player's own rules, so whatever stands in them could have
//! been put there by a player.

use crate::build::Build;
use crate::catalogue::{Catalogue, Key, Skill, Stands};
use crate::chance::Chance;
use crate::circle::Circle;
use crate::grid::{Along, Cell, Edge, Tile, Turn};
use crate::home::{HouseholdId, Lot, LotId};
use crate::person::{Person, Trait};
use crate::plan::Plan;
use crate::starter::{Builder, look, set_money};
use crate::survey::Trouble;
use crate::work::{Hours, Job, Line};
use crate::world::World;
use std::sync::Arc;

/// How well a home is furnished.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Home {
    Good,
    /// The least one can live with.
    Bare,
    /// A good one, but for beds.
    NoBed,
    /// One chair for everybody, and no other seat.
    OneChair,
    /// The only bathroom is reached through a bedroom.
    BathBehindBedroom,
    NoStove,
}

/// A home with one to four people.
#[must_use]
pub fn home(seed: u64, how: Home, catalogue: Arc<Catalogue>) -> World {
    let mut chance = Chance::new(seed ^ 0x6865_696d);
    let mut world = World::new(seed, catalogue);
    let people = match how {
        Home::OneChair | Home::BathBehindBedroom => 3,
        _ => chance.between(1, 4),
    };
    let household = world.add_household(&format!("House {seed}"), 1500);
    let (bed, bath, other) = (
        chance.between(4, 5) as i16,
        chance.between(2, 3) as i16,
        chance.between(3, 5) as i16,
    );
    let (x, y) = (chance.between(1, 3) as i16, chance.between(1, 2) as i16);
    let (back, front) = (chance.between(3, 4) as i16, chance.between(4, 5) as i16);
    let (u, m, v) = (x + bed + bath + other, y + back, y + back + front);
    let mut lot = Lot::empty(
        &format!("Lot {seed}"),
        (
            u + chance.between(2, 4) as i16,
            v + chance.between(2, 4) as i16,
        ),
    );
    lot.owner = Some(household);
    let lot = world.add_lot(lot);
    let mut b = Builder {
        world: &mut world,
        household,
        lot,
    };
    let (one, two) = (x + bed, x + bed + bath);
    // Without a window a room is only dark; without its door the test on troubles fails.
    let walls = b
        .house((x, y), (u, v))
        .and_then(|()| b.wall((x, m), (u, m)));
    let walls = walls
        .and_then(|()| b.wall((one, y), (one, m)))
        .and_then(|()| b.wall((two, y), (two, m)));
    walls.expect("a generated house stands on its lot");
    let mut open = |kind: &str, edge: Edge| {
        let _ = b.build(&Build::Opening {
            edge,
            kind: Some(kind.into()),
        });
    };
    let at = |chance: &mut Chance, low: i16, high: i16| {
        chance.between(i32::from(low), i32::from(high) - 1) as i16
    };
    let front_door = at(&mut chance, x + 1, u - 1);
    open("door.front", Edge::new(front_door, v, Along::X));
    open("door", Edge::new(at(&mut chance, x, one), m, Along::X));
    open("door", Edge::new(at(&mut chance, two, u), m, Along::X));
    if how == Home::BathBehindBedroom {
        open("door", Edge::new(one, at(&mut chance, y, m), Along::Y));
    } else {
        open("door", Edge::new(at(&mut chance, one, two), m, Along::X));
    }
    for place in x..u {
        if chance.percent(45) {
            open("window", Edge::new(place, y, Along::X));
        }
        if place != front_door && chance.percent(45) {
            open("window", Edge::new(place, v, Along::X));
        }
    }
    // The kitchen may be a room of its own.
    let kitchen = if chance.percent(40) && u - x >= 10 {
        let wall = u - 4;
        if b.wall((wall, m), (wall, v)).is_ok() {
            let door = Edge::new(wall, at(&mut chance, m, v), Along::Y);
            let _ = b.build(&Build::Opening {
                edge: door,
                kind: Some("door".into()),
            });
        }
        Tile::new(u - 1, m)
    } else {
        Tile::new(x, m)
    };
    let living = Tile::new(x, m);
    let (first, bathroom, second) = (Tile::new(x, y), Tile::new(one, y), Tile::new(two, y));
    let comfort = how != Home::Bare;
    let mut wants: Vec<(&str, Tile)> = vec![("toilet", bathroom), ("shower", bathroom)];
    if how != Home::NoBed {
        let left = people - 2;
        wants.push((if comfort { "bed.double" } else { "bed.single" }, first));
        if !comfort && people > 1 {
            wants.push(("bed.single", first));
        }
        wants.extend((0..left.max(0)).map(|_| ("bed.single", second)));
    }
    wants.extend([("fridge", kitchen), ("sink", kitchen)]);
    if how != Home::NoStove {
        wants.push(("stove", kitchen));
    }
    if comfort {
        wants.push(("counter", kitchen));
        wants.push(("basin", bathroom));
    }
    let table = if comfort && chance.percent(60) {
        "table"
    } else {
        "table.small"
    };
    if comfort || chance.percent(50) {
        wants.push((table, kitchen));
    }
    if comfort && how != Home::OneChair {
        wants.extend([
            ("television", living),
            ("sofa", living),
            ("bookshelf", living),
            ("armchair", living),
        ]);
        if chance.percent(60) {
            wants.push(("easel", second));
        }
        let pastimes = [
            "piano",
            "guitar",
            "game-table",
            "record-player",
            "mat",
            "workbench",
            "desk",
            "stove.tiled",
        ];
        for room in [living, second] {
            if let Some(kind) = chance.pick(&pastimes) {
                wants.push((kind, room));
            }
        }
        if chance.percent(60) {
            // North of every house there is some garden.
            let garden = Tile::new(0, 0);
            wants.push(("vegetable-bed", garden));
        }
    }
    if comfort {
        wants.extend([
            ("plant", living),
            ("lamp.floor", living),
            ("lamp.floor", first),
            ("rug", living),
        ]);
    }
    let chairs = if how == Home::OneChair {
        1
    } else {
        people.max(2)
    };
    for (kind, room) in wants {
        place(&mut b, &mut chance, kind, room);
    }
    for _ in 0..chairs {
        chair(&mut b, &mut chance);
    }
    set_money(&mut world, household, if comfort { 1500 } else { 300 });
    for i in 0..people {
        let person = somebody(&mut chance, household, i);
        world.add_person(person, lot);
    }
    let ids: Vec<_> = world.state.people.keys().copied().collect();
    for &a in &ids {
        for &b in ids.iter().filter(|&&b| b != a) {
            let liking = chance.between(-15, 40);
            if let Some(person) = world.state.people.get_mut(&a) {
                person.like(b, liking, 40);
            }
        }
    }
    world
}

/// Tries to put something in a room.
fn place(b: &mut Builder<'_>, chance: &mut Chance, kind: &str, room: Tile) {
    let key = Key::from(kind);
    if let Some(what) = find_place(b.world, b.household, b.lot, chance, &key, room) {
        let _ = b.build(&what);
    }
}

/// Where something could be put in a room: against a wall if it can be, where it bars nothing.
pub(crate) fn find_place(
    world: &World,
    household: HouseholdId,
    lot: LotId,
    chance: &mut Chance,
    key: &Key,
    room: Tile,
) -> Option<Build> {
    let tiles = room_tiles(world, lot, room)?;
    let stands = world.catalogue().kind_of(key).map(|kind| kind.shape.stands);
    let mut spots = Vec::new();
    for tile in tiles {
        for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let cell = Cell::new(tile.x * 2 + x, tile.y * 2 + y);
            spots.extend(Turn::ALL.map(|turn| (cell, turn)));
        }
    }
    chance.shuffle(&mut spots);
    for strict in [true, false] {
        for &(cell, turn) in &spots {
            let what = Build::Buy {
                kind: key.clone(),
                cell,
                turn,
                picture: None,
            };
            if strict
                && stands == Some(Stands::Floor)
                && !has_wall_behind(world, lot, key, cell, turn)
            {
                continue;
            }
            if keeps_well(world, household, lot, &what) {
                return Some(what);
            }
        }
    }
    None
}

fn room_tiles(world: &World, lot: LotId, room: Tile) -> Option<Vec<Tile>> {
    let plan = world.plan(lot);
    Some(plan.rooms[plan.room_at(room)?].tiles.clone())
}

pub(crate) fn has_wall_behind(
    world: &World,
    lot: LotId,
    kind: &Key,
    cell: Cell,
    turn: Turn,
) -> bool {
    let (Some(kind), Some(lot)) = (world.catalogue().kind_of(kind), world.lot(lot)) else {
        return false;
    };
    let (w, d) = kind.covers(turn);
    let back = turn.next().next();
    let corner = match back.quarters() {
        0 => cell.offset(0, d - 1),
        1 => cell.offset(w - 1, 0),
        _ => cell,
    };
    corner
        .crossing(back)
        .is_some_and(|edge| lot.walls.contains_key(&edge))
}

/// Whether a change brings no trouble, except what is still missing.
fn keeps_well(world: &World, household: HouseholdId, lot: LotId, what: &Build) -> bool {
    let fine = |trouble: &Trouble| matches!(trouble, Trouble::Missing(_) | Trouble::Beds(_));
    world
        .preview(household, lot, what)
        .is_ok_and(|(_, troubles)| troubles.iter().all(fine))
}

/// Pulls a chair up to a table, or puts it anywhere.
fn chair(b: &mut Builder<'_>, chance: &mut Chance) {
    let Some(lot) = b.world.lot(b.lot) else {
        return;
    };
    let catalogue = b.world.catalogue().clone();
    let mut spots = Vec::new();
    for (_, object, kind) in lot.furniture(&catalogue) {
        if kind.serves(crate::catalogue::Service::Table) {
            for &(x, _, y) in &kind.shape.slots {
                let slot = object.point(kind, (x, y));
                for turn in Turn::ALL {
                    let (x, y) = turn.ahead();
                    spots.push((slot.plus((-x * 480, -y * 480)).cell(), turn));
                }
            }
        }
    }
    for (cell, turn) in spots {
        let what = Build::Buy {
            kind: "chair".into(),
            cell,
            turn,
            picture: None,
        };
        if keeps_well(b.world, b.household, b.lot, &what) && b.build(&what).is_ok() {
            return;
        }
    }
    let Some(lot) = b.world.lot(b.lot) else {
        return;
    };
    let plan = Plan::new(lot, &catalogue);
    let indoors: Vec<Tile> = lot.tiles().filter(|&tile| plan.is_indoors(tile)).collect();
    if let Some(&tile) = chance.pick(&indoors) {
        place(b, chance, "chair", tile);
    }
}

const NAMES: [&str; 12] = [
    "Ada", "Bruno", "Cleo", "Dario", "Edda", "Falk", "Greta", "Hugo", "Isa", "Jonas", "Kaya", "Lio",
];

fn somebody(chance: &mut Chance, household: crate::home::HouseholdId, number: i32) -> Person {
    let mut traits: Vec<Trait> = Vec::new();
    while traits.len() < 2 + (number % 2) as usize {
        let one = chance.pick(&Trait::ALL).copied().unwrap_or(Trait::Tidy);
        if !traits.contains(&one) && one.opposite().is_none_or(|other| !traits.contains(&other)) {
            traits.push(one);
        }
    }
    let name = NAMES[(chance.below(3) * 4 + number) as usize % NAMES.len()];
    let body = if chance.percent(50) {
        "body.woman"
    } else {
        "body.man"
    };
    let wears = [
        ("hair.short", [60, 44, 36]),
        ("top.tee", [150, 120, 100]),
        ("legs.jeans", [64, 80, 108]),
    ];
    let mut person = Person::new(name, household, look(body, [214, 170, 140], &wears), traits);
    person.train(Skill::Cooking, chance.between(5, 60), 0);
    if chance.percent(60) {
        person.circles.extend(chance.pick(&Circle::ALL).copied());
    }
    // Somebody in every home earns something.
    if number == 0 || chance.percent(50) {
        let from = chance.between(6, 11) as u16 * 60;
        let line = chance.pick(&Line::ALL).copied().unwrap_or(Line::Buses);
        if let Some(skill) = line.skill() {
            person.train(skill, chance.between(25, 50), 0);
        }
        person.job = Some(Job {
            grade: 1,
            hours: Hours::Full,
            days: std::array::from_fn(|day| (day as i32 + number) % 7 < 5),
            from,
            to: from + chance.between(5, 8) as u16 * 60,
            ..Job::new(line, 1)
        });
    }
    person
}
