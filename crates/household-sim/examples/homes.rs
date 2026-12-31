//! Builds the neighbours' homes a new game comes with and writes them down as any player's home is
//! written, into `crates/household-sim/homes/`.
//!
//! `cargo run -p household-sim --example homes`

use household_sim::catalogue::Skill;
use household_sim::circle::{Circle, Rule};
use household_sim::family::Kin;
use household_sim::grid::Along::{X, Y};
use household_sim::grid::{Along, Cell, Turn};
use household_sim::home::{HouseholdId, Lot};
use household_sim::person::{Person, PersonId, Trait};
use household_sim::picture::Album;
use household_sim::starter::{Builder, look};
use household_sim::street::Welcome;
use household_sim::work::{Job, Line};
use household_sim::{Catalogue, World};

const SOUTH: Turn = Turn::SOUTH;
const EAST: Turn = Turn::EAST;
const NORTH: Turn = Turn::NORTH;
const WEST: Turn = Turn::WEST;

type Corner = (i16, i16);
type Floor = (&'static str, Corner, Corner);
type Put = (&'static str, i16, i16, Turn);

struct Plan {
    file: &'static str,
    name: &'static str,
    size: (i16, i16),
    gate: Cell,
    house: [(i16, i16); 2],
    walls: &'static [(Corner, Corner)],
    floors: &'static [Floor],
    paints: &'static [(&'static str, i16, i16)],
    openings: &'static [(&'static str, i16, i16, Along)],
    furniture: &'static [Put],
    money: i32,
    welcome: Welcome,
}

const PLANS: [Plan; 3] = [
    Plan {
        file: "narrow",
        name: "The narrow house",
        size: (12, 15),
        gate: Cell {
            level: 0,
            x: 14,
            y: 29,
        },
        house: [(2, 2), (9, 12)],
        walls: &[((2, 5), (9, 5)), ((5, 2), (5, 5)), ((7, 2), (7, 5))],
        floors: &[
            ("walnut", (2, 5), (8, 11)),
            ("carpet", (2, 2), (4, 4)),
            ("tile-cream", (5, 2), (6, 4)),
            ("oak", (7, 2), (8, 4)),
            ("paving", (7, 12), (7, 14)),
        ],
        paints: &[
            ("sage", 3, 8),
            ("lime", 3, 3),
            ("tile-white", 5, 3),
            ("clay", 7, 3),
        ],
        openings: &[
            ("door.front", 7, 12, X),
            ("door", 4, 5, X),
            ("door", 6, 5, X),
            ("door", 7, 5, X),
            ("window", 3, 2, X),
            ("window", 5, 2, X),
            ("window", 8, 2, X),
            ("window", 2, 6, Y),
            ("window.tall", 3, 12, X),
            ("window.tall", 5, 12, X),
            ("window", 9, 9, Y),
        ],
        furniture: &[
            ("bed.single", 5, 4, SOUTH),
            ("bookshelf", 7, 4, SOUTH),
            ("lamp.floor", 4, 4, SOUTH),
            ("rug", 6, 8, SOUTH),
            ("shower", 10, 4, SOUTH),
            ("toilet", 13, 4, SOUTH),
            ("basin", 13, 7, WEST),
            ("bed.single", 16, 4, SOUTH),
            ("lamp.floor", 14, 4, SOUTH),
            ("fridge", 17, 11, WEST),
            ("counter", 17, 12, WEST),
            ("stove", 17, 14, WEST),
            ("sink", 17, 15, WEST),
            ("table", 11, 14, SOUTH),
            ("chair", 11, 13, SOUTH),
            ("chair", 13, 13, SOUTH),
            ("chair", 11, 16, NORTH),
            ("chair", 13, 16, NORTH),
            ("bookshelf", 4, 11, EAST),
            ("television", 4, 18, EAST),
            ("sofa", 9, 17, WEST),
            ("armchair", 6, 21, NORTH),
            ("plant", 4, 23, SOUTH),
            ("plant", 17, 23, SOUTH),
            ("rug", 6, 17, EAST),
            ("lamp.floor", 11, 23, SOUTH),
            ("piano", 16, 19, WEST),
            ("vegetable-bed", 5, 26, SOUTH),
        ],
        money: 700,
        welcome: Welcome::Friends,
    },
    Plan {
        file: "workshop",
        name: "The workshop",
        size: (15, 13),
        gate: Cell {
            level: 0,
            x: 15,
            y: 25,
        },
        house: [(2, 2), (12, 9)],
        walls: &[
            ((2, 5), (12, 5)),
            ((5, 2), (5, 5)),
            ((7, 2), (7, 5)),
            ((9, 5), (9, 9)),
        ],
        floors: &[
            ("oak", (2, 5), (8, 8)),
            ("walnut", (9, 5), (11, 8)),
            ("carpet", (2, 2), (4, 4)),
            ("tile-teal", (5, 2), (6, 4)),
            ("oak", (7, 2), (11, 4)),
            ("paving", (7, 9), (7, 12)),
        ],
        paints: &[
            ("clay", 3, 7),
            ("sage", 3, 3),
            ("tile-white", 5, 3),
            ("lime", 10, 7),
        ],
        openings: &[
            ("door.front", 7, 9, X),
            ("door", 4, 5, X),
            ("door", 6, 5, X),
            ("door", 8, 5, X),
            ("door", 9, 7, Y),
            ("window", 3, 2, X),
            ("window", 6, 2, X),
            ("window", 8, 2, X),
            ("window", 10, 2, X),
            ("window", 2, 7, Y),
            ("window.tall", 10, 9, X),
            ("window.tall", 12, 6, Y),
            ("window", 5, 9, X),
        ],
        furniture: &[
            ("bed.single", 6, 4, SOUTH),
            ("lamp.floor", 5, 4, SOUTH),
            ("shower", 10, 4, SOUTH),
            ("toilet", 13, 4, SOUTH),
            ("basin", 13, 7, WEST),
            ("bed.single", 18, 4, SOUTH),
            ("lamp.floor", 20, 4, SOUTH),
            ("bookshelf", 14, 4, SOUTH),
            ("easel", 22, 11, SOUTH),
            ("easel", 19, 10, SOUTH),
            ("plant", 23, 17, SOUTH),
            ("fridge", 4, 10, EAST),
            ("counter", 4, 11, EAST),
            ("stove", 4, 13, EAST),
            ("sink", 4, 14, EAST),
            ("table", 8, 13, SOUTH),
            ("chair", 8, 12, SOUTH),
            ("chair", 10, 12, SOUTH),
            ("chair", 8, 15, NORTH),
            ("chair", 10, 15, NORTH),
            ("sofa", 13, 13, WEST),
            ("plant", 4, 17, SOUTH),
            ("workbench", 19, 17, NORTH),
            ("game-table", 10, 20, SOUTH),
            ("apple-tree", 23, 20, SOUTH),
        ],
        money: 500,
        welcome: Welcome::Anybody,
    },
    Plan {
        file: "bare",
        name: "Number nine",
        size: (11, 12),
        gate: Cell {
            level: 0,
            x: 12,
            y: 23,
        },
        house: [(2, 2), (9, 8)],
        walls: &[((2, 5), (9, 5)), ((6, 2), (6, 5))],
        floors: &[("oak", (2, 2), (8, 7)), ("tile-cream", (6, 2), (8, 4))],
        paints: &[],
        openings: &[
            ("door.front", 6, 8, X),
            ("door", 4, 5, X),
            ("door", 7, 5, X),
            ("window", 3, 2, X),
            ("window", 8, 2, X),
            ("window", 4, 8, X),
        ],
        furniture: &[
            ("bed.single", 5, 4, SOUTH),
            ("shower", 12, 4, SOUTH),
            ("toilet", 15, 4, SOUTH),
            ("fridge", 17, 10, WEST),
            ("stove", 17, 12, WEST),
            ("sink", 17, 13, WEST),
            ("table.small", 9, 12, SOUTH),
            ("chair", 9, 11, SOUTH),
        ],
        money: 260,
        welcome: Welcome::Anybody,
    },
];

/// Who lives in each, and how they get on.
fn people(file: &str, household: HouseholdId) -> (Vec<Person>, i32) {
    let shoes = ("feet.shoes", [92, 62, 44]);
    let somebody = |name: &str, body: &str, skin, wears: [(&str, [u8; 3]); 3], traits: &[Trait]| {
        let wears = [wears[0], wears[1], wears[2], shoes];
        Person::new(name, household, look(body, skin, &wears), traits.to_vec())
    };
    match file {
        "narrow" => {
            let mut nora = somebody(
                "Nora",
                "body.woman",
                [240, 204, 178],
                [
                    ("hair.short", [176, 168, 160]),
                    ("top.shirt", [120, 132, 164]),
                    ("legs.chinos", [92, 88, 84]),
                ],
                &[Trait::Bookish, Trait::Reserved],
            );
            nora.train(Skill::Learning, 58, 0);
            nora.train(Skill::Cooking, 18, 0);
            nora.train(Skill::Music, 46, 0);
            nora.circles.insert(Circle::Choir);
            nora.job = Some(Job::new(Line::Archive, 2));
            let mut emil = somebody(
                "Emil",
                "body.man",
                [222, 172, 138],
                [
                    ("hair.short", [120, 84, 52]),
                    ("top.jumper", [150, 60, 56]),
                    ("legs.jeans", [58, 70, 92]),
                ],
                &[Trait::Gourmand, Trait::Tidy],
            );
            emil.train(Skill::Cooking, 56, 0);
            emil.train(Skill::Learning, 20, 0);
            emil.train(Skill::Gardening, 32, 0);
            emil.circles.extend([Circle::Street, Circle::Garden]);
            (vec![nora, emil], 60)
        }
        "workshop" => {
            let mut juna = somebody(
                "Juna",
                "body.woman",
                [128, 86, 62],
                [
                    ("hair.curls", [28, 22, 20]),
                    ("top.tee", [214, 148, 60]),
                    ("legs.jeans", [84, 96, 90]),
                ],
                &[Trait::Creative, Trait::Sociable],
            );
            juna.train(Skill::Painting, 55, 0);
            juna.train(Skill::Cooking, 16, 0);
            let mut sami = somebody(
                "Sami",
                "body.man",
                [196, 146, 108],
                [
                    ("hair.bun", [44, 34, 30]),
                    ("top.tee", [84, 128, 140]),
                    ("legs.chinos", [120, 104, 80]),
                ],
                &[Trait::Restless, Trait::Careless],
            );
            sami.train(Skill::Cooking, 24, 0);
            sami.train(Skill::Woodwork, 38, 0);
            juna.circles.insert(Circle::Street);
            sami.circles.insert(Circle::Football);
            sami.job = Some(Job::new(Line::Buses, 2));
            (vec![juna, sami], 35)
        }
        _ => {
            let mut ruben = somebody(
                "Ruben",
                "body.man",
                [176, 124, 92],
                [
                    ("hair.curls", [60, 44, 36]),
                    ("top.shirt", [196, 186, 150]),
                    ("legs.jeans", [66, 84, 110]),
                ],
                &[Trait::Sociable, Trait::EarlyRiser],
            );
            ruben.train(Skill::Cooking, 22, 0);
            ruben.circles.extend([Circle::Street, Circle::Football]);
            ruben.job = Some(Job::new(Line::Buses, 1));
            (vec![ruben], 0)
        }
    }
}

fn build(plan: &Plan) -> String {
    let mut world = World::new(9, Catalogue::own());
    let household = world.add_household(plan.name, plan.money);
    let mut lot = Lot::empty(plan.name, plan.size);
    (lot.owner, lot.gate) = (Some(household), plan.gate);
    let lot = world.add_lot(lot);
    let mut b = Builder {
        world: &mut world,
        household,
        lot,
    };
    let say = |what: &str, it: Result<(), household_sim::Refusal>| {
        if let Err(because) = it {
            println!("{}: {what}: {because}", plan.file);
        }
    };
    say("the house", b.house(plan.house[0], plan.house[1]));
    for &(from, to) in plan.walls {
        say(&format!("wall {from:?}"), b.wall(from, to));
    }
    for &(floor, from, to) in plan.floors {
        say(floor, b.floor(floor, from, to));
    }
    for &(paint, x, y) in plan.paints {
        say(paint, b.paint(paint, x, y));
    }
    for &(kind, x, y, along) in plan.openings {
        say(&format!("{kind} {x} {y}"), b.opening(kind, x, y, along));
    }
    for &(kind, x, y, turn) in plan.furniture {
        say(&format!("{kind} {x} {y}"), b.put(kind, x, y, turn));
    }
    if let Some(home) = world.state.households.get_mut(&household) {
        (home.money, home.welcome) = (plan.money, plan.welcome);
        if plan.file == "narrow" {
            home.rules.extend([Rule::Quiet, Rule::Dishes]);
        }
    }
    let (all, liking) = people(plan.file, household);
    let ids: Vec<PersonId> = (all.into_iter())
        .map(|person| world.add_person(person, lot))
        .collect();
    for &a in &ids {
        for &b in ids.iter().filter(|&&b| b != a) {
            if let Some(person) = world.state.people.get_mut(&a) {
                person.like(b, liking, 60);
            }
        }
    }
    if plan.file == "narrow" {
        world.relate(ids[0], ids[1], Kin::Spouse);
        for id in &ids[..2] {
            if let Some(person) = world.state.people.get_mut(id) {
                person.wed = Some(21);
            }
        }
    }
    println!(
        "{}: {:?}, {} a week",
        plan.file,
        world.troubles(lot),
        world.weekly_bills(household)
    );
    let home = world.write_home(household, &Album::new());
    home.expect("there is such a household")
}

fn main() -> std::io::Result<()> {
    let to = concat!(env!("CARGO_MANIFEST_DIR"), "/homes");
    std::fs::create_dir_all(to)?;
    for plan in &PLANS {
        std::fs::write(format!("{to}/{}.json", plan.file), build(plan))?;
    }
    Ok(())
}
