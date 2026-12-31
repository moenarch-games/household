//! The home a new game starts in, built by the same rules as everything a player builds.

use crate::build::Build;
use crate::catalogue::{Catalogue, Key, Service, Skill};
use crate::circle::Circle;
use crate::family::{Kin, child_look};
use crate::feast::born;
use crate::grid::{Along, Cell, Edge, Tile, Turn};
use crate::home::{HouseholdId, Lot, LotId, ObjectId};
use crate::person::{Look, Person, PersonId, Trait};
use crate::save::Home;
use crate::wish::{Wish, Wished};
use crate::work::{Job, Line};
use crate::world::{PlayerId, Refusal, Speed, World};
use std::sync::Arc;

/// What a household starts out with once its home is furnished.
pub const MONEY: i32 = 900;

/// Builds on a lot of a household's, whose purse does not matter meanwhile.
pub struct Builder<'a> {
    pub world: &'a mut World,
    pub household: HouseholdId,
    pub lot: LotId,
}

impl Builder<'_> {
    /// # Errors
    ///
    /// Why it cannot be built.
    pub fn build(&mut self, what: &Build) -> Result<(), Refusal> {
        if let Some(household) = self.world.state.households.get_mut(&self.household) {
            household.money = 1_000_000;
        }
        self.world.build(self.household, self.lot, what)
    }

    /// Walls along a rectangle's border, corners in tiles.
    pub fn house(&mut self, (x, y): (i16, i16), (u, v): (i16, i16)) -> Result<(), Refusal> {
        for (from, to) in [
            ((x, y), (u, y)),
            ((x, v), (u, v)),
            ((x, y), (x, v)),
            ((u, y), (u, v)),
        ] {
            self.wall(from, to)?;
        }
        Ok(())
    }

    pub fn wall(&mut self, from: (i16, i16), to: (i16, i16)) -> Result<(), Refusal> {
        self.build(&Build::Walls { level: 0, from, to })
    }

    pub fn opening(&mut self, kind: &str, x: i16, y: i16, along: Along) -> Result<(), Refusal> {
        self.build(&Build::Opening {
            edge: Edge::new(x, y, along),
            kind: Some(kind.into()),
        })
    }

    /// A floor from one tile to another, both included.
    pub fn floor(&mut self, floor: &str, from: (i16, i16), to: (i16, i16)) -> Result<(), Refusal> {
        let (from, to) = (Tile::new(from.0, from.1), Tile::new(to.0, to.1));
        self.build(&Build::Floor {
            from,
            to,
            floor: Some(floor.into()),
        })
    }

    pub fn paint(&mut self, paint: &str, x: i16, y: i16) -> Result<(), Refusal> {
        self.build(&Build::PaintRoom {
            tile: Tile::new(x, y),
            paint: Some(paint.into()),
        })
    }

    pub fn put(&mut self, kind: &str, x: i16, y: i16, turn: Turn) -> Result<(), Refusal> {
        let (kind, cell) = (Key::from(kind), Cell::new(x, y));
        self.build(&Build::Buy {
            kind,
            cell,
            turn,
            picture: None,
        })
    }
}

/// How somebody is dressed: names in the kit and colours.
#[must_use]
pub fn look(body: &str, skin: [u8; 3], wears: &[(&str, [u8; 3])]) -> Look {
    Look {
        body: body.into(),
        skin,
        wears: wears
            .iter()
            .map(|&(name, colour)| (name.into(), colour))
            .collect(),
    }
}

/// Those who live in the first home: a couple, their child, and the brother of one of them.
fn people(household: HouseholdId) -> Vec<Person> {
    let mut ines = Person::new(
        "Ines",
        household,
        look(
            "body.woman",
            [226, 178, 146],
            &[
                ("hair.bun", [84, 48, 34]),
                ("top.jumper", [196, 112, 72]),
                ("legs.jeans", [62, 82, 112]),
                ("feet.shoes", [236, 228, 214]),
            ],
        ),
        vec![Trait::Tidy, Trait::Bookish, Trait::EarlyRiser],
    );
    ines.train(Skill::Learning, 38, 0);
    ines.train(Skill::Cooking, 15, 0);
    ines.job = Some(Job::new(Line::Archive, 1));
    ines.circles.insert(Circle::Garden);
    ines.wish = Some(Wished::new(Wish::Belong(Circle::Garden), 0));
    let mut teo = Person::new(
        "Teo",
        household,
        look(
            "body.man",
            [150, 104, 76],
            &[
                ("hair.short", [32, 26, 24]),
                ("top.shirt", [88, 128, 116]),
                ("legs.chinos", [176, 150, 112]),
                ("feet.shoes", [92, 62, 44]),
            ],
        ),
        vec![Trait::Gourmand, Trait::Sociable],
    );
    teo.train(Skill::Cooking, 30, 0);
    teo.train(Skill::Music, 34, 0);
    teo.job = Some(Job::new(Line::Buses, 1));
    teo.circles.extend([Circle::Street, Circle::Choir]);
    teo.wish = Some(Wished::new(Wish::Regard, 0));
    let mut marlo = Person::new(
        "Marlo",
        household,
        look(
            "body.man",
            [236, 196, 170],
            &[
                ("hair.curls", [168, 92, 48]),
                ("top.tee", [226, 190, 92]),
                ("legs.jeans", [70, 70, 78]),
                ("feet.shoes", [72, 96, 120]),
            ],
        ),
        vec![Trait::Creative, Trait::NightOwl, Trait::Careless],
    );
    marlo.train(Skill::Painting, 30, 0);
    marlo.wish = Some(Wished::new(Wish::Show, 0));
    let mut mika = Person::new(
        "Mika",
        household,
        child_look(
            [188, 140, 110],
            ("hair.curls", [62, 40, 32]),
            [92, 148, 172],
            ("top.raglan", "legs.shorts"),
        ),
        vec![Trait::Restless],
    );
    mika.age = Some(6);
    mika.train(Skill::Learning, 8, 0);
    mika.job = Some(Job::new(Line::School, 0));
    mika.wish = Some(Wished::new(Wish::Table, 0));
    // The first day to celebrate is not the first day of the game, and they lie apart.
    for (person, day) in [(&mut ines, 4), (&mut teo, 17), (&mut marlo, 12)] {
        person.born = day;
    }
    mika.born = born(0, 6);
    (ines.wed, teo.wed) = (Some(25), Some(25));
    vec![ines, teo, marlo, mika]
}

/// Walls, floors and furniture of the first home.
fn furnish(b: &mut Builder<'_>) -> Result<(), Refusal> {
    use Along::{X, Y};
    let (south, east, north, west) = (Turn::SOUTH, Turn::EAST, Turn::NORTH, Turn::WEST);
    b.house((2, 2), (13, 9))?;
    b.wall((2, 5), (13, 5))?;
    b.wall((6, 2), (6, 5))?;
    b.wall((8, 2), (8, 5))?;
    b.wall((9, 5), (9, 6))?;
    b.wall((9, 8), (9, 9))?;
    b.floor("oak", (2, 5), (8, 8))?;
    b.floor("tile-cream", (9, 5), (12, 8))?;
    b.floor("carpet", (2, 2), (5, 4))?;
    b.floor("tile-teal", (6, 2), (7, 4))?;
    b.floor("walnut", (8, 2), (12, 4))?;
    b.floor("paving", (8, 9), (8, 12))?;
    b.floor("paving", (9, 9), (12, 10))?;
    b.paint("lime", 3, 6)?;
    b.paint("clay", 3, 3)?;
    b.paint("tile-white", 6, 3)?;
    b.paint("sage", 9, 3)?;
    for (kind, x, y, along) in [
        ("door.front", 8, 9, X),
        ("door", 4, 5, X),
        ("door", 6, 5, X),
        ("door", 8, 5, X),
        ("window", 3, 2, X),
        ("window", 2, 3, Y),
        ("window", 7, 2, X),
        ("window", 9, 2, X),
        ("window", 11, 2, X),
        ("window", 13, 3, Y),
        ("window", 2, 5, Y),
        ("window", 2, 8, Y),
        ("window.tall", 4, 9, X),
        ("window.tall", 6, 9, X),
        ("window", 10, 9, X),
        ("window", 11, 9, X),
        ("window", 13, 7, Y),
    ] {
        b.opening(kind, x, y, along)?;
    }
    for (kind, x, y, turn) in [
        // The larger bedroom.
        ("bed.double", 6, 4, south),
        ("lamp.floor", 4, 4, south),
        ("plant", 11, 4, south),
        ("rug", 6, 6, south),
        // The bathroom.
        ("shower", 12, 4, south),
        ("toilet", 15, 4, south),
        ("basin", 15, 8, west),
        ("lamp.wall", 12, 8, east),
        // The smaller bedroom, where the easel is.
        ("bed.single", 24, 4, south),
        ("easel", 17, 4, south),
        ("bookshelf", 20, 4, south),
        ("lamp.floor", 23, 4, south),
        ("bed.single", 18, 8, east),
        // The kitchen.
        ("fridge", 19, 10, south),
        ("counter", 20, 10, south),
        ("stove", 22, 10, south),
        ("sink", 23, 10, south),
        ("lamp.wall", 25, 12, west),
        ("table", 21, 14, south),
        ("chair", 21, 13, south),
        ("chair", 23, 13, south),
        ("chair", 21, 16, north),
        ("chair", 23, 16, north),
        // The living room.
        ("television", 4, 13, east),
        ("sofa", 9, 12, west),
        ("coffee-table", 7, 13, east),
        ("armchair", 6, 16, north),
        ("bookshelf", 5, 10, south),
        ("lamp.floor", 11, 16, south),
        ("lamp.floor", 4, 11, south),
        ("plant", 4, 17, south),
        ("plant", 15, 10, south),
        ("rug", 6, 12, east),
        ("guitar", 14, 17, north),
        // Outside.
        ("vegetable-bed", 2, 20, south),
        ("bench.garden", 13, 20, south),
        ("chair", 20, 19, south),
        ("chair", 23, 19, south),
        ("plant", 18, 18, south),
    ] {
        b.put(kind, x, y, turn)
            .inspect_err(|_| debug_assert!(false, "{kind} at {x}, {y}"))?;
    }
    Ok(())
}

/// A new game: one furnished home, the family who live in it, and a player who looks after them.
///
/// # Panics
///
/// Never: a test builds it.
#[must_use]
pub fn start(seed: u64, player: PlayerId, catalogue: Arc<Catalogue>) -> World {
    let mut world = World::new(seed, catalogue);
    let household = world.add_household("The corner house", MONEY);
    let mut lot = Lot::empty("Corner house", (16, 13));
    lot.owner = Some(household);
    lot.gate = Cell::new(16, 25);
    let lot = world.add_lot(lot);
    let mut builder = Builder {
        world: &mut world,
        household,
        lot,
    };
    furnish(&mut builder).expect("the first home can be built");
    set_money(&mut world, household, MONEY);
    let at = [(8, 12), (18, 14), (14, 13), (12, 15)];
    let mut ids: Vec<PersonId> = Vec::new();
    for (person, (x, y)) in people(household).into_iter().zip(at) {
        let id = world.add_person(person, lot);
        if let Some(person) = world.state.people.get_mut(&id) {
            person.spot = Cell::new(x, y).middle();
        }
        ids.push(id);
    }
    for (a, b, kin) in [
        (0, 1, Kin::Spouse),
        (0, 2, Kin::Sibling),
        (0, 3, Kin::Child),
        (1, 3, Kin::Child),
    ] {
        world.relate(ids[a], ids[b], kin);
    }
    // Everybody has a bed of their own but the couple, who share one.
    let beds: Vec<ObjectId> = world.lot(lot).map_or(Vec::new(), |lot| {
        let all = lot.furniture(world.catalogue());
        let beds =
            all.filter(|(_, _, kind)| kind.serves(Service::Bed) && !kind.serves(Service::Seat));
        beds.map(|(id, ..)| id).collect()
    });
    for (id, bed) in ids.iter().zip([0, 0, 1, 2]) {
        if let Some(person) = world.state.people.get_mut(id) {
            person.bed = beds.get(bed).copied();
        }
    }
    for (a, b, liking) in [
        (0, 1, 62),
        (0, 2, 24),
        (1, 2, 30),
        (0, 3, 65),
        (1, 3, 65),
        (2, 3, 40),
    ] {
        for (a, b) in [(ids[a], ids[b]), (ids[b], ids[a])] {
            if let Some(person) = world.state.people.get_mut(&a) {
                person.like(b, liking, 60);
            }
        }
    }
    world
        .join(player, household)
        .expect("the household is there");
    if let Some(seat) = world.state.players.get_mut(&player) {
        seat.wish = Speed::Normal;
    }
    world
}

/// The other homes of a new game's street. They are files like those players write of theirs, and
/// anybody's home can stand there instead; `--example homes` builds these.
pub const NEIGHBOURS: [&str; 3] = [
    include_str!("../homes/narrow.json"),
    include_str!("../homes/workshop.json"),
    include_str!("../homes/bare.json"),
];

/// A new game: the first home, and three others down the street that see to themselves.
///
/// # Panics
///
/// Never: a test reads the homes.
#[must_use]
pub fn street(seed: u64, player: PlayerId, catalogue: Arc<Catalogue>) -> World {
    let mut world = start(seed, player, catalogue);
    for text in NEIGHBOURS {
        let home = Home::read(text, world.catalogue()).expect("the game's own homes are sound");
        let at = world.next_plot(home.lot.size);
        world.settle_home(home, at);
    }
    // Teo has a sister in the workshop.
    let named = |name: &str| {
        let mut all = world.state.people.iter();
        all.find(|(_, p)| p.name == name).map(|(&id, _)| id)
    };
    if let (Some(teo), Some(juna)) = (named("Teo"), named("Juna")) {
        world.relate(teo, juna, Kin::Sibling);
        for (a, b) in [(teo, juna), (juna, teo)] {
            if let Some(person) = world.state.people.get_mut(&a) {
                person.like(b, 30, 60);
            }
        }
        if let Some(juna) = world.state.people.get_mut(&juna) {
            juna.born = 9;
        }
    }
    world
}

pub(crate) fn set_money(world: &mut World, household: HouseholdId, money: i32) {
    if let Some(household) = world.state.households.get_mut(&household) {
        household.money = money;
    }
}
