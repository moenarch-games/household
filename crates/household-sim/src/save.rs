//! Writing worlds and homes down and reading them back. A *world* is kept as it is; a *home* is
//! one household with its lot, its people and its pictures, to be settled in any world.
//!
//! Nothing in a file is trusted: numbers are looked at, texts are bounded, and a home's furniture
//! goes through the same rules as furniture that is bought.

use crate::build::fits;
use crate::catalogue::{Catalogue, Need, plain};
use crate::family::{MOST_AT_HOME, WAITS};
use crate::feast::{YEAR, born};
use crate::grid::{Spot, TILE};
use crate::grow::{Crop, LARDER, RIPE, WATERED, WITHERS};
use crate::home::{At, HouseholdId, Lot, LotId, ObjectId, ThingId, ThingKind, pairs};
use crate::person::{DAY, Person, PersonId, Whereabouts};
use crate::picture::{Album, PictureId, PictureMeta};
use crate::purse::{Fare, Week};
use crate::street::Welcome;
use crate::wish::{REMEMBERED, Wish, Wished};
use crate::work::{GRADES, Job};
use crate::world::{Household, QUEUE, State, World};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub const HOME_FORMAT: &str = "household-home";
pub const WORLD_FORMAT: &str = "household-world";
/// The version this game writes, and the only one it reads: raise it when the state changes.
pub const VERSION: u32 = 13;
/// The longest file that is looked at.
pub const LONGEST: usize = 8 << 20;

/// Millimetres between two lots.
const BETWEEN: i32 = 6000;

mod limits {
    pub const LOT: std::ops::RangeInclusive<i16> = 6..=48;
    pub const OBJECTS: usize = 600;
    pub const THINGS: usize = 400;
    pub const PEOPLE: usize = super::MOST_AT_HOME;
    pub const LOTS: usize = 64;
    pub const MONEY: i32 = 100_000_000;
    pub const NAME: usize = 40;
    pub const SHOWN: usize = 600;
}

#[derive(Serialize, Deserialize)]
struct Head {
    format: String,
    version: u32,
}

#[derive(Serialize, Deserialize)]
struct Picture {
    meta: PictureMeta,
    /// The JPEG's bytes in base64.
    data: String,
}

#[derive(Serialize, Deserialize)]
struct WorldFile {
    format: String,
    version: u32,
    state: State,
    pictures: Vec<Picture>,
}

#[derive(Serialize, Deserialize)]
struct HomeFile {
    format: String,
    version: u32,
    household: Household,
    lot: Lot,
    #[serde(with = "pairs")]
    people: BTreeMap<PersonId, Person>,
    pictures: Vec<Picture>,
}

/// A home that was read and found sound, ready to be settled.
#[derive(Clone, Debug)]
pub struct Home {
    pub household: Household,
    pub lot: Lot,
    pub people: BTreeMap<PersonId, Person>,
    pub album: Album,
    /// Furniture this game does not have or that did not fit; its price was given back.
    pub returned: Vec<String>,
}

/// Reads a file of a format, if this version of the game wrote it.
fn open<T: DeserializeOwned>(text: &str, format: &str) -> Result<T, String> {
    if text.len() > LONGEST {
        return Err("the file is too long".into());
    }
    let head: Head = serde_json::from_str(text).map_err(|_| "this is no file of this game")?;
    if head.format != format {
        return Err(format!(
            "this is a {:?} file, not a {format:?} one",
            head.format
        ));
    }
    if head.version != VERSION {
        return Err("another version of the game wrote it".into());
    }
    serde_json::from_str(text).map_err(|e| format!("the file is damaged: {e}"))
}

fn wrap<'a>(metas: impl Iterator<Item = &'a PictureMeta>, album: &Album) -> Vec<Picture> {
    let with = |meta: &PictureMeta| {
        let data = STANDARD.encode(album.get(&meta.id)?);
        Some(Picture {
            meta: meta.clone(),
            data,
        })
    };
    metas.filter_map(with).collect()
}

fn unwrap(pictures: Vec<Picture>) -> Result<Album, String> {
    let mut album = Album::new();
    for picture in pictures {
        let bytes = STANDARD
            .decode(picture.data)
            .map_err(|_| "a picture cannot be read")?;
        picture.meta.check_bytes(&bytes)?;
        album.insert(picture.meta.id, bytes);
    }
    Ok(album)
}

fn ensure(holds: bool, what: &str) -> Result<(), String> {
    if holds {
        Ok(())
    } else {
        Err(format!("the file is damaged: {what}"))
    }
}

fn sound_household(it: &Household) -> Result<(), String> {
    ensure(plain(&it.name, limits::NAME), "a household's name")?;
    let purse = |money: i32| money.abs() <= limits::MONEY;
    ensure(purse(it.money) && purse(it.owed) && it.owed >= 0, "money")?;
    let week = |week: &Week| {
        [week.wages, week.sales, week.food, week.bills]
            .into_iter()
            .all(purse)
    };
    ensure(it.weeks.iter().all(week), "the household's book")?;
    ensure((0..=100).contains(&it.eager), "what pictures fetch")?;
    ensure((0..=LARDER).contains(&it.larder), "the larder")?;
    let days = it
        .coming
        .is_none_or(|coming| (1..=WAITS).contains(&coming.days));
    ensure(days, "a child to come")?;
    ensure(
        it.pictures.len() <= crate::picture::MOST,
        "too many pictures",
    )?;
    ensure(
        it.shown.len() <= limits::SHOWN && it.offers.len() <= crate::pass::OFFERS,
        "what came from other homes",
    )?;
    ensure(
        it.favours.values().all(|had| (0..=100).contains(had)),
        "favours",
    )?;
    ensure(
        it.offers
            .iter()
            .all(|offer| offer.price >= 0 && purse(offer.price)),
        "an offer",
    )?;
    let held = it.held.as_ref().is_none_or(|held| {
        held.sat.len() <= crate::evening::SAT
            && purse(held.food)
            && (0..=100).contains(&held.quality)
    });
    ensure(held, "the last evening")?;
    ensure(
        it.brought
            .values()
            .chain(it.built.values())
            .all(|by| purse(*by) && *by >= 0),
        "wages",
    )?;
    for (id, meta) in it.pictures.iter().chain(&it.shown) {
        ensure(*id == meta.id && meta.check().is_ok(), "a picture")?;
    }
    Ok(())
}

fn sound_lot(lot: &Lot) -> Result<(), String> {
    ensure(plain(&lot.name, limits::NAME), "a lot's name")?;
    let (w, d) = lot.size;
    ensure(
        limits::LOT.contains(&w) && limits::LOT.contains(&d),
        "the lot's size",
    )?;
    ensure(
        lot.at.0.abs().max(lot.at.1.abs()) < 10_000_000,
        "where the lot is",
    )?;
    ensure(lot.has_cell(lot.gate), "the gate")?;
    ensure(lot.objects.len() <= limits::OBJECTS, "too much furniture")?;
    ensure(lot.things.len() <= limits::THINGS, "too many things")?;
    ensure(lot.walls.keys().all(|&edge| lot.has_edge(edge)), "a wall")?;
    ensure(lot.floors.keys().all(|&tile| lot.has_tile(tile)), "a floor")?;
    ensure(
        lot.objects.values().all(|o| {
            let on = |v: i16| (-8..200).contains(&v);
            on(o.cell.x) && on(o.cell.y) && (0..=crate::catalogue::limits::PRICE).contains(&o.paid)
        }),
        "a piece of furniture",
    )?;
    let made = |made: &crate::home::Made| {
        plain(&made.name, limits::NAME) && (0..=100).contains(&made.quality)
    };
    ensure(
        lot.objects
            .values()
            .filter_map(|o| o.made.as_ref())
            .all(made),
        "something made at home",
    )?;
    let grows =
        |crop: Crop| (0..=RIPE).contains(&crop.grown) && (WITHERS..=WATERED).contains(&crop.water);
    ensure(
        lot.objects.values().filter_map(|o| o.crop).all(grows),
        "something that grows",
    )?;
    let on_floor = |at: &At| matches!(at, At::Floor(spot) if !lot.has_cell(spot.cell()));
    ensure(!lot.things.values().any(|t| on_floor(&t.at)), "a thing")
}

fn sound_person(it: &Person, lot: &Lot) -> Result<(), String> {
    ensure(plain(&it.name, limits::NAME), "somebody's name")?;
    ensure(it.needs.is_sound(), "somebody's needs")?;
    ensure(
        it.traits.len() <= 5 && it.look.wears.len() <= 12,
        "somebody",
    )?;
    ensure(it.queue.len() <= QUEUE + 3, "somebody's plans")?;
    ensure(
        it.felt.len() <= 64 && it.shuns.len() <= 1024,
        "somebody's memory",
    )?;
    ensure(
        it.skills.values().all(|s| (0..=10_000).contains(&s.level)),
        "somebody's skills",
    )?;
    let known = |f: &crate::person::Feeling| {
        f.liking.abs() <= 100
            && (0..=100).contains(&f.known)
            && f.past.len() <= crate::person::KEEPS
            && f.past.iter().all(|past| past.weight.abs() <= 100)
    };
    ensure(
        it.feelings.len() <= 512 && it.feelings.values().all(known),
        "somebody's feelings",
    )?;
    ensure(lot.has_cell(it.spot.cell()), "where somebody is")?;
    ensure(
        it.facing.0.abs() <= 1000 && it.facing.1.abs() <= 1000,
        "which way somebody looks",
    )?;
    let ways = it.queue.iter().filter_map(|task| match &task.step {
        crate::task::Step::Walk { way, .. } => Some(way),
        _ => None,
    });
    let good = |way: &Vec<Spot>| way.len() <= 4096 && way.iter().all(|s| lot.has_cell(s.cell()));
    ensure(ways.into_iter().all(good), "somebody's way")?;
    let visit = it.visit.is_none_or(|visit| {
        (0..=100).contains(&visit.fed) && visit.talks.abs() <= 3 && visit.seen.abs() <= 3
    });
    ensure(visit, "somebody's visit")?;
    let job = it.job.as_ref().is_none_or(|job| {
        usize::from(job.grade) < GRADES
            && (0..=100).contains(&job.standing)
            && job.from < job.to
            && job.from <= 21 * 60
            && job.to <= 24 * 60
            && job.marks.len() <= 8
    });
    ensure(job, "somebody's work")?;
    ensure((0..=100).contains(&it.belongs), "where somebody belongs")?;
    let pupil = it.job.as_ref().is_some_and(Job::is_school);
    let grown = it.job.is_some() && !pupil;
    ensure(if it.is_child() { !grown } else { !pupil }, "a child")?;
    let days = [Some(it.born), it.wed].into_iter().flatten();
    let day = it.feted.as_ref().is_none_or(|day| day.by.len() <= 512);
    ensure(
        day && days.into_iter().all(|day| u64::from(day) < YEAR),
        "somebody's days",
    )?;
    let wished = it.wish.is_none_or(|w: Wished| {
        (0..=100).contains(&w.best) && w.moved < 1 << 40 && w.since < 1 << 40
    });
    let met = it.met.len() <= REMEMBERED;
    ensure(wished && met, "what somebody wishes for")
}

/// Whether relatives agree on what they are to each other, and only the grown-up are a couple.
fn sound_kin(people: &BTreeMap<PersonId, Person>) -> Result<(), String> {
    let sound = people.iter().all(|(id, person)| {
        let couples = person.kin.values().filter(|kin| kin.is_couple()).count();
        let kin = person.kin.iter().all(|(other, kin)| {
            let back = people.get(other).and_then(|other| other.kin.get(id));
            other != id && back == Some(&kin.back())
        });
        kin && couples <= usize::from(!person.is_child())
    });
    ensure(sound, "who is related to whom")
}

/// Takes out what the catalogue does not have and what cannot be where it is. Returns what that
/// was worth and its names.
fn mend(lot: &mut Lot, catalogue: &Catalogue) -> (i32, Vec<String>) {
    let (mut worth, mut returned) = (0, Vec::new());
    let opens =
        |key: &crate::catalogue::Key| catalogue.kind_of(key).is_some_and(|k| k.is_opening());
    for wall in lot.walls.values_mut() {
        if wall.opening.as_ref().is_some_and(|key| !opens(key)) {
            returned.extend(wall.opening.take().map(|key| key.to_string()));
        }
        for paint in &mut wall.paint {
            if paint
                .as_ref()
                .is_some_and(|key| catalogue.paint(key).is_none())
            {
                *paint = None;
            }
        }
    }
    lot.floors.retain(|_, key| catalogue.floor(key).is_some());
    let all = std::mem::take(&mut lot.objects);
    for (id, object) in all {
        let kind = catalogue
            .kind_of(&object.kind)
            .filter(|kind| !kind.is_opening());
        if kind.is_some_and(|kind| fits(lot, catalogue, &object, kind).is_ok()) {
            lot.objects.insert(id, object);
        } else {
            worth += object.paid;
            returned.push(object.kind.to_string());
        }
    }
    let objects = &lot.objects;
    lot.things.retain(|_, thing| match thing.at {
        At::Slot { object, slot } => (objects.get(&object))
            .and_then(|o| catalogue.kind_of(&o.kind))
            .is_some_and(|kind| usize::from(slot) < kind.shape.slots.len()),
        _ => true,
    });
    (worth, returned)
}

impl World {
    /// The whole world as text.
    ///
    /// # Panics
    ///
    /// Never: the state has nothing that cannot be written.
    #[must_use]
    pub fn save(&self, album: &Album) -> String {
        // A picture that hangs in several homes is written once.
        let homes = self.state.households.values();
        let metas: BTreeMap<_, _> = homes
            .flat_map(|h| h.pictures.iter().chain(&h.shown))
            .collect();
        let file = WorldFile {
            format: WORLD_FORMAT.into(),
            version: VERSION,
            state: self.state.clone(),
            pictures: wrap(metas.into_values(), album),
        };
        serde_json::to_string(&file).expect("a world can be written")
    }

    /// Reads a world.
    ///
    /// # Errors
    ///
    /// What is wrong with the file.
    pub fn load(text: &str, catalogue: Arc<Catalogue>) -> Result<(Self, Album), String> {
        let file: WorldFile = open(text, WORLD_FORMAT)?;
        let album = unwrap(file.pictures)?;
        let mut state = file.state;
        ensure(state.lots.len() <= limits::LOTS, "too many lots")?;
        ensure(state.step < 1 << 40 && state.next < 1 << 31, "its numbers")?;
        for household in state.households.values() {
            sound_household(household)?;
        }
        for person in state.people.values() {
            let (Whereabouts::Lot(home)
            | Whereabouts::Work { home, .. }
            | Whereabouts::Circle { home, .. }
            | Whereabouts::Street { to: home, .. }) = person.at;
            let lot = state
                .lots
                .get(&home)
                .ok_or("the file is damaged: a home is missing")?;
            sound_person(person, lot)?;
            ensure(
                state.households.contains_key(&person.household),
                "a household is missing",
            )?;
        }
        sound_kin(&state.people)?;
        for lot in state.lots.values_mut() {
            sound_lot(lot)?;
            let (worth, _) = mend(lot, &catalogue);
            if let Some(owner) = lot.owner.and_then(|id| state.households.get_mut(&id)) {
                owner.money += worth;
            }
        }
        Ok((Self::of(state, catalogue), album))
    }

    /// A household with its home and its people as one file.
    ///
    /// # Panics
    ///
    /// Never: a home has nothing that cannot be written.
    #[must_use]
    pub fn write_home(&self, id: HouseholdId, album: &Album) -> Option<String> {
        let mut household = self.state.households.get(&id)?.clone();
        let home = self.home_of(id)?;
        let mut lot = self.lot(home)?.clone();
        // What others lent stays with them, and so do debts between neighbours.
        lot.objects.retain(|_, object| object.loan.is_none());
        lot.things.retain(|_, thing| match thing.at {
            At::Slot { object, .. } => lot.objects.contains_key(&object),
            At::Hands(by) => self.person(by).is_some_and(|p| p.household == id),
            At::Floor(_) => true,
        });
        (household.favours, household.offers) = (BTreeMap::new(), Vec::new());
        let people = self.members(id).map(|(id, p)| {
            let mut person = p.clone();
            if person.lot() != Some(home) {
                (person.spot, person.queue) = (lot.gate.middle(), Vec::new());
            }
            (person.visit, person.asked) = (None, None);
            (id, person)
        });
        let people = people.collect();
        let metas: BTreeMap<_, _> = household.pictures.iter().chain(&household.shown).collect();
        let pictures = wrap(metas.into_values(), album);
        let (format, version) = (HOME_FORMAT.into(), VERSION);
        let file = HomeFile {
            format,
            version,
            household,
            lot,
            people,
            pictures,
        };
        Some(serde_json::to_string(&file).expect("a home can be written"))
    }

    /// Settles a home that was read: it gets a lot, a household and people of its own in this
    /// world, whatever numbers they had where they come from.
    pub fn settle_home(&mut self, home: Home, at: (i32, i32)) -> (HouseholdId, LotId) {
        let base = self.state.next;
        let mut lot = home.lot;
        let mut top = base;
        let mut new = |old: u32| {
            let number = base + old;
            top = top.max(number + 1);
            number
        };
        let (now, day) = (self.state.step, (self.state.step / DAY) as u32);
        lot.at = at;
        lot.objects = (lot.objects.into_iter())
            .map(|(id, mut o)| {
                if let Some(made) = &mut o.made {
                    made.by = PersonId(new(made.by.0));
                }
                (ObjectId(new(id.0)), o)
            })
            .collect();
        lot.things = (lot.things.into_iter())
            .map(|(id, mut thing)| {
                if let At::Slot { object, .. } = &mut thing.at {
                    *object = ObjectId(new(object.0));
                }
                let (ThingKind::Meal { by, .. }
                | ThingKind::Helping { by, .. }
                | ThingKind::Dirty { by, .. }) = &mut thing.kind;
                *by = by.map(|by| PersonId(new(by.0)));
                (ThingId(new(id.0)), thing)
            })
            .collect();
        let people: Vec<(PersonId, Person)> = (home.people.into_iter())
            .map(|(id, mut person)| {
                let known = std::mem::take(&mut person.feelings);
                person.feelings = known
                    .into_iter()
                    .map(|(id, f)| (PersonId(new(id.0)), f))
                    .collect();
                let kin = std::mem::take(&mut person.kin).into_iter();
                person.kin = kin.map(|(id, kin)| (PersonId(new(id.0)), kin)).collect();
                person.bed = person.bed.map(|bed| ObjectId(new(bed.0)));
                for met in &mut person.met {
                    if let Wish::Friend(other) = &mut met.what {
                        *other = PersonId(new(other.0));
                    }
                }
                // Time is counted anew here: nothing has been left lying since elsewhere.
                if let Some(wished) = &mut person.wish {
                    if let Wish::Friend(other) = &mut wished.what {
                        *other = PersonId(new(other.0));
                    }
                    (wished.since, wished.moved, wished.last) = (now, now, u32::MAX);
                }
                for practice in person.skills.values_mut() {
                    practice.last = day;
                }
                (PersonId(new(id.0)), person)
            })
            .collect();
        let mut theirs = home.household;
        if let Some(coming) = &mut theirs.coming {
            coming.parents = coming.parents.map(|id| PersonId(new(id.0)));
        }
        self.state.next = top;
        let household = HouseholdId(self.number());
        theirs.since = (theirs.owed > 0).then_some(day);
        // Those who sat there live elsewhere.
        theirs.held = None;
        // They begin anew here, with savings.
        theirs.brought.clear();
        theirs.built.clear();
        theirs.table.clear();
        self.state.households.insert(household, theirs);
        lot.owner = Some(household);
        let lot = self.add_lot(lot);
        for (id, mut person) in people {
            person.household = household;
            person.at = Whereabouts::Lot(lot);
            let plan = self.plan(lot);
            if !plan.is_free(person.spot.cell())
                && let Some(cell) = plan.nearest_free(person.spot)
            {
                person.spot = cell.middle();
            }
            // Whoever came as a child has their birthday when they are grown up.
            if let Some(age) = person.age {
                person.born = born(self.day(), age);
            }
            // The day is another one here, and nobody has missed what began before they came.
            person.worked = None;
            if self.due_at_work(&person).is_some_and(|left| left < 0) {
                person.worked = Some(self.day());
            }
            self.state.people.insert(id, person);
        }
        (household, lot)
    }

    /// Where the next home down the street stands: beside the last one, its front in line with the
    /// first's.
    #[must_use]
    pub fn next_plot(&self, size: (i16, i16)) -> (i32, i32) {
        let lots = self.state.lots.values();
        let east = lots
            .map(|lot| lot.at.0 + i32::from(lot.size.0) * TILE)
            .max();
        let front = self.state.lots.values().next();
        let front = front.map_or(0, |lot| lot.at.1 + i32::from(lot.size.1) * TILE);
        (
            east.map_or(0, |east| east + BETWEEN),
            front - i32::from(size.1) * TILE,
        )
    }

    /// A lot of its own.
    pub fn add_lot(&mut self, lot: Lot) -> LotId {
        let id = LotId(self.number());
        self.state.lots.insert(id, lot);
        self.survey_again(id);
        id
    }

    pub fn add_household(&mut self, name: &str, money: i32) -> HouseholdId {
        let id = HouseholdId(self.number());
        let household = Household {
            name: name.to_owned(),
            money,
            owed: 0,
            since: None,
            fare: Fare::default(),
            rules: BTreeSet::new(),
            larder: 0,
            eager: 100,
            weeks: [Week::default(); 2],
            pictures: BTreeMap::new(),
            welcome: Welcome::default(),
            favours: BTreeMap::new(),
            shown: BTreeMap::new(),
            coming: None,
            offers: Vec::new(),
            held: None,
            brought: BTreeMap::new(),
            built: BTreeMap::new(),
            table: BTreeSet::new(),
        };
        self.state.households.insert(id, household);
        id
    }

    /// Somebody moves in, coming from the street.
    pub fn add_person(&mut self, mut person: Person, lot: LotId) -> PersonId {
        let id = PersonId(self.number());
        person.at = Whereabouts::Lot(lot);
        if let Some(home) = self.lot(lot) {
            person.spot = home.gate.middle();
        }
        self.state.people.insert(id, person);
        id
    }
}

impl Home {
    /// Reads a home from a file.
    ///
    /// # Errors
    ///
    /// What is wrong with the file.
    pub fn read(text: &str, catalogue: &Catalogue) -> Result<Self, String> {
        let file: HomeFile = open(text, HOME_FORMAT)?;
        let album = unwrap(file.pictures)?;
        let (mut household, mut lot, mut people) = (file.household, file.lot, file.people);
        sound_household(&household)?;
        sound_lot(&lot)?;
        ensure(
            (1..=limits::PEOPLE).contains(&people.len()),
            "how many people there are",
        )?;
        ensure(people.values().any(|p| !p.is_child()), "nobody is grown up")?;
        let small = |id: u32| id < 1 << 28;
        let ids = (lot.objects.keys().map(|id| id.0))
            .chain(lot.things.keys().map(|id| id.0))
            .chain(people.keys().map(|id| id.0))
            .chain(
                people
                    .values()
                    .flat_map(|p| p.feelings.keys().map(|id| id.0)),
            )
            .chain(people.values().filter_map(|p| Some(p.bed?.0)))
            .chain(
                lot.objects
                    .values()
                    .filter_map(|o| Some(o.made.as_ref()?.by.0)),
            )
            .chain(lot.things.values().filter_map(|thing| match thing.kind {
                ThingKind::Meal { by, .. }
                | ThingKind::Helping { by, .. }
                | ThingKind::Dirty { by, .. } => Some(by?.0),
            }))
            .chain(people.values().flat_map(|p| {
                let wishes = (p.met.iter().map(|met| met.what)).chain(p.wish.map(|w| w.what));
                wishes.filter_map(|wish| match wish {
                    Wish::Friend(other) => Some(other.0),
                    _ => None,
                })
            }));
        ensure(ids.into_iter().all(small), "its numbers")?;
        let (worth, returned) = mend(&mut lot, catalogue);
        household.money += worth;
        household.pictures.retain(|id, _| album.contains_key(id));
        household.shown.retain(|id, _| album.contains_key(id));
        (household.favours, household.offers) = (BTreeMap::new(), Vec::new());
        lot.objects.retain(|_, object| object.loan.is_none());
        household.coming = household.coming.filter(|coming| {
            let is_here = |id: &PersonId| people.contains_key(id);
            coming.parents.iter().all(is_here)
        });
        let here: Vec<PersonId> = people.keys().copied().collect();
        for person in people.values_mut() {
            sound_person(person, &lot)?;
            // They arrive with nothing begun, and remember only who comes along.
            (person.queue, person.hands, person.heeds) = (Vec::new(), None, None);
            (person.visit, person.asked) = (None, None);
            (person.shuns, person.felt, person.thought) = (Vec::new(), Vec::new(), 0);
            person.feelings.retain(|id, _| here.contains(id));
            person.kin.retain(|id, _| here.contains(id));
            person.in_touch.clear();
            person.feted = None;
            person.wish = person
                .wish
                .filter(|w| !matches!(w.what, Wish::Friend(other) if !here.contains(&other)));
        }
        sound_kin(&people)?;
        lot.things
            .retain(|_, thing| !matches!(thing.at, At::Hands(_)));
        for thing in lot.things.values_mut() {
            if let ThingKind::Meal { since, .. } = &mut thing.kind {
                *since = 0;
            }
        }
        Ok(Self {
            household,
            lot,
            people,
            album,
            returned,
        })
    }

    /// The pictures' names, for whoever shows them.
    pub fn pictures(&self) -> impl Iterator<Item = PictureId> + '_ {
        self.album.keys().copied()
    }
}

impl crate::person::Needs {
    fn is_sound(&self) -> bool {
        Need::ALL
            .into_iter()
            .all(|need| (0..=crate::person::FULL).contains(&self.raw(need)))
    }
}
