//! What a home can be furnished with, as data. A kind of furniture is two pieces of text:
//!
//! - its **shape**, from the descriptor of the kit its model is in: how much floor it takes, how
//!   high it is, at which places a person uses it, where small things can stand, where its lamp is;
//! - its **use**, from a catalogue: its name and price, and what it offers to whom, how well, and
//!   with which movements.
//!
//! [`Catalogue::read`] joins the two and checks everything about them. The game's own furniture has
//! no other way in, and nothing else in the game names a particular piece: this is the door a
//! player's own object will come through.

use crate::grid::Turn;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

/// A name in the catalogue, such as `bed.double`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Key(Arc<str>);

impl Key {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for Key {
    fn from(name: &str) -> Self {
        Self(name.into())
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

/// What people need.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Need {
    Food,
    Sleep,
    Wash,
    Toilet,
    Fun,
    Company,
    Ease,
}

impl Need {
    pub const ALL: [Self; 7] = [
        Self::Food,
        Self::Sleep,
        Self::Wash,
        Self::Toilet,
        Self::Fun,
        Self::Company,
        Self::Ease,
    ];
}

/// What a body does; the client has a movement of a figure for each.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum Movement {
    #[default]
    Stand,
    Walk,
    /// Taking something from a cupboard, or putting it down.
    Reach,
    Chop,
    Stir,
    /// With both hands in a basin.
    Rinse,
    /// Behind a curtain.
    Shower,
    Sit,
    SitEat,
    SitRead,
    /// Sitting and looking at something.
    SitWatch,
    StandEat,
    StandWatch,
    StandRead,
    Sleep,
    SleepOnFloor,
    Paint,
    Water,
    Talk,
    Listen,
    Laugh,
    Quarrel,
    /// Sitting, with both hands on the keys of an instrument.
    PlayKeys,
    /// Sitting, with an instrument in one's lap.
    Strum,
    /// Sitting at a board, thinking and moving a piece.
    SitGame,
    /// Sitting at a desk.
    Write,
    Saw,
    /// With a hoe in the earth.
    Dig,
    Dance,
    Stretch,
    /// Lying under foam up to the chin.
    Bathe,
}

/// How a person is at a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Posture {
    Stand,
    Sit,
    Lie,
}

/// Where a kind can be set down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Stands {
    Floor,
    /// Lies on the floor and is walked on.
    Rug,
    /// Hangs on a wall behind it, over what stands there.
    Wall,
    /// Stands on a surface's free slot is not offered yet; doors and windows are set in walls.
    Door,
    Window,
}

/// A place at which one person uses a thing. Millimetres from the middle of its footprint, `x` to
/// its right and `y` to its front, before it is turned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub id: Key,
    pub at: (i32, i32),
    /// Which way one looks there, from the thing's own front.
    pub looks: Turn,
    pub posture: Posture,
    /// The height one sits or lies at.
    pub height: i32,
    /// From where one gets there, any of them.
    pub from: Vec<(i32, i32)>,
}

/// A lamp in a thing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lamp {
    pub at: (i32, i32, i32),
    /// Lumens.
    pub bright: i32,
    /// Its colour in thousandths.
    pub tint: (i32, i32, i32),
}

/// A kind's body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shape {
    /// The model's name in its kit.
    pub model: Key,
    /// Cells it covers, to its right and to its front.
    pub footprint: (i16, i16),
    pub height: i32,
    pub stands: Stands,
    pub places: Vec<Place>,
    /// Where small things can stand on it.
    pub slots: Vec<(i32, i32, i32)>,
    pub lamp: Option<Lamp>,
}

/// Where one is while making use of an offer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Whence {
    /// At one of the thing's own places.
    #[default]
    Here,
    /// On a seat that looks at it, or standing before it.
    Facing,
    /// On any seat, with something taken from it.
    Seat,
}

/// What a kind does for people.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    /// What a person is told to do, if one can ask for it: "Sleep".
    pub verb: Option<String>,
    /// What they are said to be doing: "sleeping".
    pub doing: String,
    /// What it counts as for meals and other errands of several steps.
    pub service: Option<Service>,
    pub from: Whence,
    /// Indices into the shape's places; every one if the text names none.
    pub places: Vec<u8>,
    pub movement: Movement,
    /// Percent of a need in an hour.
    pub gives: Vec<(Need, i32)>,
    /// The least and the most it takes, in minutes.
    pub minutes: (i32, i32),
    /// It is over when this need is met.
    pub until: Option<Need>,
    /// How well it serves, in percent.
    pub quality: i32,
    /// Not with others in the room.
    pub private: bool,
    /// Heard by who sleeps in the room.
    pub noise: bool,
    pub asleep: bool,
    pub skill: Option<Skill>,
    pub prop: Option<Prop>,
    /// What a finished piece of work is sold for, at the least and at the most.
    pub earns: Option<(i32, i32)>,
    /// What is made is this kind, and stays at home instead of being sold.
    pub makes: Option<Key>,
    /// Whoever is in the room hears it, and likes it as far as it is done well.
    pub heard: bool,
    /// What it gives besides while somebody does it with them: at the same thing, or, if it is
    /// heard, in the same room. Percent of a need in an hour.
    pub together: Vec<(Need, i32)>,
    /// What it does for what grows there.
    pub tends: Option<Tends>,
}

/// Work on something that grows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tends {
    Sow,
    Water,
    Harvest,
}

/// What a kind bears when it is looked after.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grows {
    /// From sowing, or from the last harvest, to the next.
    pub days: i32,
    /// Helpings in a harvest, picked by somebody who knows a bit about it.
    pub portions: i32,
    /// It bears again and again and is not sown.
    #[serde(default)]
    pub lasts: bool,
}

/// The part a thing plays in an errand of several steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Service {
    ColdStore,
    Worktop,
    Hob,
    WashUp,
    Table,
    Seat,
    Bed,
    Toilet,
    Wash,
    Books,
    Show,
}

/// What people get better at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Skill {
    Cooking,
    Painting,
    /// What is in books.
    Learning,
    Music,
    Woodwork,
    Gardening,
}

impl Skill {
    pub const ALL: [Self; 6] = [
        Self::Cooking,
        Self::Painting,
        Self::Learning,
        Self::Music,
        Self::Woodwork,
        Self::Gardening,
    ];
}

/// What somebody has in their hands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Prop {
    Groceries,
    Pot,
    Cake,
    Plate,
    Dirty,
    Book,
    Brush,
    Can,
    Snack,
    Guitar,
    Saw,
    Hoe,
}

/// A kind of furniture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kind {
    pub key: Key,
    pub name: String,
    pub blurb: String,
    pub group: String,
    pub price: i32,
    /// What it adds to a room one likes to be in.
    pub charm: i32,
    pub shape: Shape,
    pub offers: Vec<Offer>,
    /// It shows a picture of the player's.
    pub picture: bool,
    /// People make it themselves; it cannot be bought.
    pub made: bool,
    pub grows: Option<Grows>,
}

impl Kind {
    pub fn offer_of(&self, service: Service) -> Option<(u8, &Offer)> {
        let found = self.offers.iter().position(|o| o.service == Some(service));
        found.map(|i| (i as u8, &self.offers[i]))
    }

    #[must_use]
    pub fn serves(&self, service: Service) -> bool {
        self.offer_of(service).is_some()
    }

    /// Whether it hangs on or lies under other things instead of taking floor.
    #[must_use]
    pub fn is_flat(&self) -> bool {
        matches!(self.shape.stands, Stands::Rug | Stands::Wall)
    }

    /// Whether it is set in a wall.
    #[must_use]
    pub fn is_opening(&self) -> bool {
        matches!(self.shape.stands, Stands::Door | Stands::Window)
    }

    /// Cells it covers when turned.
    #[must_use]
    pub fn covers(&self, turn: Turn) -> (i16, i16) {
        let (w, d) = self.shape.footprint;
        if turn.quarters().is_multiple_of(2) {
            (w, d)
        } else {
            (d, w)
        }
    }
}

/// A wall paint or a floor covering.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Finish {
    pub key: Key,
    pub name: String,
    /// For a wall's side or a floor's square metre.
    pub price: i32,
    /// Its colour (sRGB).
    pub colour: [u8; 3],
    /// The model that is laid, for floors.
    #[serde(default)]
    pub model: Option<Key>,
}

/// Everything there is to choose from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Catalogue {
    pub kinds: BTreeMap<Key, Kind>,
    pub paints: Vec<Finish>,
    pub floors: Vec<Finish>,
    /// A square metre's wall.
    pub wall_price: i32,
}

/// Bounds for whatever comes in. The game's own furniture keeps to them as well.
pub mod limits {
    pub const TEXT: usize = 1 << 20;
    pub const KINDS: usize = 512;
    pub const PLACES: usize = 8;
    pub const SLOTS: usize = 12;
    pub const OFFERS: usize = 8;
    pub const FOOTPRINT: i16 = 8;
    /// Millimetres.
    pub const HEIGHT: i32 = 2600;
    pub const NAME: usize = 40;
    pub const BLURB: usize = 160;
    pub const PRICE: i32 = 20_000;
    /// Percent of a need in an hour: a need is not met in less than a few minutes.
    pub const GIVES: i32 = 900;
    pub const MINUTES: i32 = 720;
    pub const BRIGHT: i32 = 3000;
    /// Days until something can be picked, and helpings of it.
    pub const DAYS: i32 = 60;
    pub const PORTIONS: i32 = 40;
}

// The two texts as they are written: metres and names.

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShapeText {
    footprint: (i16, i16),
    height: f64,
    stands: Stands,
    #[serde(default)]
    places: Vec<PlaceText>,
    #[serde(default)]
    slots: Vec<[f64; 3]>,
    lamp: Option<LampText>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlaceText {
    id: Key,
    at: [f64; 2],
    #[serde(default)]
    looks: Turn,
    posture: Posture,
    #[serde(default)]
    height: f64,
    from: Vec<[f64; 2]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LampText {
    at: [f64; 3],
    lumens: f64,
    tint: [f64; 3],
}

#[derive(Deserialize)]
struct ShapesText {
    schema: String,
    objects: BTreeMap<Key, ShapeText>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OfferText {
    verb: Option<String>,
    doing: String,
    service: Option<Service>,
    #[serde(default)]
    from: Whence,
    #[serde(default)]
    places: Vec<Key>,
    movement: Movement,
    #[serde(default)]
    gives: BTreeMap<Need, i32>,
    minutes: (i32, i32),
    until: Option<Need>,
    #[serde(default = "hundred")]
    quality: i32,
    #[serde(default)]
    private: bool,
    #[serde(default)]
    noise: bool,
    #[serde(default)]
    asleep: bool,
    skill: Option<Skill>,
    prop: Option<Prop>,
    earns: Option<(i32, i32)>,
    makes: Option<Key>,
    #[serde(default)]
    heard: bool,
    #[serde(default)]
    together: BTreeMap<Need, i32>,
    tends: Option<Tends>,
}

const fn hundred() -> i32 {
    100
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KindText {
    key: Key,
    /// The model in the kit, when it is not named like the kind.
    model: Option<Key>,
    name: String,
    blurb: String,
    group: String,
    price: i32,
    #[serde(default)]
    charm: i32,
    #[serde(default)]
    offers: Vec<OfferText>,
    #[serde(default)]
    picture: bool,
    #[serde(default)]
    made: bool,
    grows: Option<Grows>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CatalogueText {
    schema: String,
    wall_price: i32,
    paints: Vec<Finish>,
    floors: Vec<Finish>,
    kinds: Vec<KindText>,
}

/// The descriptor of the kit's shapes, as this game reads it.
pub const SHAPES: &str = "household-shapes-v1";
/// The catalogue of what they are for.
pub const USES: &str = "household-catalogue-v1";

#[allow(clippy::float_arithmetic)]
fn millimetres(metres: f64) -> Result<i32, String> {
    if metres.is_finite() && metres.abs() < 100.0 {
        Ok((metres * 1000.0).round() as i32)
    } else {
        Err(format!("a length of {metres} m"))
    }
}

#[allow(clippy::float_arithmetic)]
fn thousandths(share: f64) -> i32 {
    (share.clamp(0.0, 2.0) * 1000.0).round() as i32
}

fn check(holds: bool, what: impl FnOnce() -> String) -> Result<(), String> {
    if holds { Ok(()) } else { Err(what()) }
}

/// How far beside a thing one may be to use it, in millimetres.
const REACH: i32 = 800;

fn shape(key: &Key, text: &ShapeText) -> Result<Shape, String> {
    let (w, d) = text.footprint;
    let most = limits::FOOTPRINT;
    check((1..=most).contains(&w) && (1..=most).contains(&d), || {
        format!("a footprint of {w} × {d} cells")
    })?;
    let height = millimetres(text.height)?;
    check((1..=limits::HEIGHT).contains(&height), || {
        format!("a height of {height} mm")
    })?;
    check(text.places.len() <= limits::PLACES, || {
        "too many places".into()
    })?;
    check(text.slots.len() <= limits::SLOTS, || {
        "too many slots".into()
    })?;
    let half = (i32::from(w) * 250, i32::from(d) * 250);
    // One reaches a thing from right beside it, and is not somewhere else while using it.
    let near =
        |(x, y): (i32, i32), slack: i32| x.abs() <= half.0 + slack && y.abs() <= half.1 + slack;
    let flat = |p: &[f64; 2]| Ok::<_, String>((millimetres(p[0])?, millimetres(p[1])?));
    let mut places = Vec::new();
    for place in &text.places {
        let at = flat(&place.at)?;
        check(near(at, REACH), || {
            format!("the place {} is elsewhere", place.id)
        })?;
        let from = place.from.iter().map(flat).collect::<Result<Vec<_>, _>>()?;
        check(
            !from.is_empty() && from.iter().all(|&p| near(p, REACH)),
            || format!("the place {} cannot be reached", place.id),
        )?;
        let height = millimetres(place.height)?;
        check((0..=1200).contains(&height), || {
            format!("the place {} is {height} mm high", place.id)
        })?;
        places.push(Place {
            id: place.id.clone(),
            at,
            looks: place.looks,
            posture: place.posture,
            height,
            from,
        });
    }
    let mut slots = Vec::new();
    for slot in &text.slots {
        let [x, up, y] = slot.map(millimetres);
        let (x, up, y) = (x?, up?, y?);
        check(near((x, y), 0) && (0..=1500).contains(&up), || {
            "a slot is not on it".into()
        })?;
        slots.push((x, up, y));
    }
    let lamp = match &text.lamp {
        None => None,
        Some(lamp) => {
            let [x, up, y] = lamp.at.map(millimetres);
            let bright = lamp.lumens as i32;
            check((1..=limits::BRIGHT).contains(&bright), || {
                format!("a lamp of {bright} lumens")
            })?;
            let [r, g, b] = lamp.tint.map(thousandths);
            Some(Lamp {
                at: (x?, up?, y?),
                bright,
                tint: (r, g, b),
            })
        }
    };
    Ok(Shape {
        model: key.clone(),
        footprint: text.footprint,
        height,
        stands: text.stands,
        places,
        slots,
        lamp,
    })
}

fn offer(text: OfferText, shape: &Shape) -> Result<Offer, String> {
    let named = |id: &Key| {
        let found = shape.places.iter().position(|place| place.id == *id);
        found
            .map(|i| i as u8)
            .ok_or_else(|| format!("no place {id}"))
    };
    let places: Vec<u8> = if text.places.is_empty() {
        (0..shape.places.len() as u8).collect()
    } else {
        text.places.iter().map(named).collect::<Result<_, _>>()?
    };
    check(text.from != Whence::Here || !places.is_empty(), || {
        format!("nobody can be there for {:?}", text.doing)
    })?;
    let (least, most) = text.minutes;
    check(
        1 <= least && least <= most && most <= limits::MINUTES,
        || format!("{least} to {most} minutes"),
    )?;
    check(
        (text.gives.values().chain(text.together.values())).all(|by| by.abs() <= limits::GIVES),
        || format!("{:?} gives too much", text.doing),
    )?;
    check((1..=100).contains(&text.quality), || {
        format!("a quality of {}", text.quality)
    })?;
    if let Some((low, high)) = text.earns {
        check(0 <= low && low <= high && high <= 500, || {
            "it earns too much".into()
        })?;
    }
    check(text.makes.is_none() || text.earns.is_some(), || {
        format!("nobody can say what {:?} is worth", text.doing)
    })?;
    for words in text.verb.iter().chain([&text.doing]) {
        check(plain(words, limits::NAME), || {
            format!("the words {words:?}")
        })?;
    }
    Ok(Offer {
        verb: text.verb,
        doing: text.doing,
        service: text.service,
        from: text.from,
        places,
        movement: text.movement,
        gives: text.gives.into_iter().collect(),
        minutes: text.minutes,
        until: text.until,
        quality: text.quality,
        private: text.private,
        noise: text.noise,
        asleep: text.asleep,
        skill: text.skill,
        prop: text.prop,
        earns: text.earns,
        makes: text.makes,
        heard: text.heard,
        together: text.together.into_iter().collect(),
        tends: text.tends,
    })
}

/// Whether it is a short line without control characters.
#[must_use]
pub fn plain(text: &str, most: usize) -> bool {
    !text.trim().is_empty()
        && text.chars().count() <= most
        && !text
            .chars()
            .any(|c| c.is_control() || ('\u{202a}'..='\u{202e}').contains(&c))
}

impl Catalogue {
    /// Joins a kit's shapes with a catalogue of what they are for.
    ///
    /// # Errors
    ///
    /// The first thing in either text that is not allowed, and where.
    pub fn read(shapes: &str, uses: &str) -> Result<Self, String> {
        for text in [shapes, uses] {
            check(text.len() <= limits::TEXT, || "the text is too long".into())?;
        }
        let shapes: ShapesText =
            serde_json::from_str(shapes).map_err(|e| format!("the kit's shapes: {e}"))?;
        check(shapes.schema == SHAPES, || {
            format!("the kit's shapes are {:?}, not {SHAPES}", shapes.schema)
        })?;
        let uses: CatalogueText =
            serde_json::from_str(uses).map_err(|e| format!("the catalogue: {e}"))?;
        check(uses.schema == USES, || {
            format!("the catalogue is {:?}, not {USES}", uses.schema)
        })?;
        check(uses.kinds.len() <= limits::KINDS, || {
            "too many kinds".into()
        })?;
        let mut kinds = BTreeMap::new();
        for text in uses.kinds {
            let key = text.key.clone();
            let kind = Self::kind(text, &shapes.objects).map_err(|why| format!("{key}: {why}"))?;
            check(kinds.insert(key.clone(), kind).is_none(), || {
                format!("{key} is there twice")
            })?;
        }
        for kind in kinds.values() {
            for made in kind.offers.iter().filter_map(|offer| offer.makes.as_ref()) {
                check(kinds.get(made).is_some_and(|kind: &Kind| kind.made), || {
                    format!("{}: nobody can make {made}", kind.key)
                })?;
            }
        }
        for finish in uses.paints.iter().chain(&uses.floors) {
            check(
                (0..=limits::PRICE).contains(&finish.price) && plain(&finish.name, limits::NAME),
                || format!("the finish {}", finish.key),
            )?;
        }
        check(!uses.paints.is_empty() && !uses.floors.is_empty(), || {
            "there is no paint or no floor".into()
        })?;
        Ok(Self {
            kinds,
            paints: uses.paints,
            floors: uses.floors,
            wall_price: uses.wall_price,
        })
    }

    fn kind(text: KindText, shapes: &BTreeMap<Key, ShapeText>) -> Result<Kind, String> {
        let model = text.model.as_ref().unwrap_or(&text.key);
        let body = shapes
            .get(model)
            .ok_or_else(|| format!("the kit has no {model}"))?;
        let shape = shape(model, body)?;
        check(plain(&text.name, limits::NAME), || "its name".into())?;
        check(plain(&text.blurb, limits::BLURB), || {
            "its description".into()
        })?;
        check(plain(&text.group, limits::NAME), || "its group".into())?;
        check((0..=limits::PRICE).contains(&text.price), || {
            format!("a price of {}", text.price)
        })?;
        check((0..=20).contains(&text.charm), || {
            format!("a charm of {}", text.charm)
        })?;
        check(text.offers.len() <= limits::OFFERS, || {
            "too many offers".into()
        })?;
        if let Some(grows) = &text.grows {
            check(
                (1..=limits::DAYS).contains(&grows.days)
                    && (1..=limits::PORTIONS).contains(&grows.portions),
                || "what it bears".into(),
            )?;
        }
        check(
            text.grows.is_some() || text.offers.iter().all(|offer| offer.tends.is_none()),
            || "nothing grows on it".into(),
        )?;
        let offers = text.offers.into_iter().map(|text| offer(text, &shape));
        Ok(Kind {
            key: text.key,
            name: text.name,
            blurb: text.blurb,
            group: text.group,
            price: text.price,
            charm: text.charm,
            offers: offers.collect::<Result<_, _>>()?,
            shape,
            picture: text.picture,
            made: text.made,
            grows: text.grows,
        })
    }

    /// The game's own: the shapes of its kit (`assets/household-kit.shapes.json`) and what
    /// they are for (`crates/household-sim/catalogue.json`).
    ///
    /// # Panics
    ///
    /// Never: a test reads them.
    #[must_use]
    pub fn own() -> Arc<Self> {
        static OWN: std::sync::OnceLock<Arc<Catalogue>> = std::sync::OnceLock::new();
        OWN.get_or_init(|| {
            Arc::new(Self::read(OWN_SHAPES, OWN_USES).expect("the game's own catalogue"))
        })
        .clone()
    }

    #[must_use]
    pub fn kind_of(&self, key: &Key) -> Option<&Kind> {
        self.kinds.get(key)
    }

    #[must_use]
    pub fn paint(&self, key: &Key) -> Option<&Finish> {
        self.paints.iter().find(|finish| finish.key == *key)
    }

    #[must_use]
    pub fn floor(&self, key: &Key) -> Option<&Finish> {
        self.floors.iter().find(|finish| finish.key == *key)
    }
}

/// The shapes of the game's own kit, as its descriptor has them.
pub const OWN_SHAPES: &str = include_str!("../../../assets/household-kit.shapes.json");
/// What they are for.
pub const OWN_USES: &str = include_str!("../catalogue.json");
