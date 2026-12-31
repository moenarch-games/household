//! Plays a [`World`] for the player at this screen: what they press becomes commands, and what
//! is there is drawn. Only commands change the world, in this one place ([`Game::command`]), as
//! they will when they travel to a server first.

mod aim;
mod choices;
mod hand;

use crate::audio::{Sounds, heard};
use crate::camera::Camera;
use crate::controls::{self, Controls};
use crate::files::Ask;
use crate::gpu::Gpu;
use crate::guide::{Guide, Lesson, Start};
use crate::hud::{self, Building, Choice, Hud, Menu, Note, Press, Shelf, Shown, Tool};
use crate::release::Release;
use crate::settings::{Setting, Settings};
use crate::stage::{Mark, Stage, View, Walls, metres};
use crate::store::{self, Kept};
use crate::{TICK, light, words};
use choices::{Deed, Hit};
use hand::Hand;
use household_sim::feast::Feast;
use household_sim::grid::Spot;
use household_sim::home::{HouseholdId, LotId};
use household_sim::pass::Terms;
use household_sim::person::{Person, PersonId};
use household_sim::picture::Album;
use household_sim::save::Home;
use household_sim::survey::Trouble;
use household_sim::task::{Activity, Setback, Spotted};
use household_sim::world::{Command, Event, PlayerId, Refusal, Speed, World};
use household_sim::{Build, Catalogue, starter};
use render_engine::glam::{Mat4, Vec2, Vec3};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

/// The player at this screen.
pub const ME: PlayerId = PlayerId(1);

/// How a drag moves the camera.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drag {
    Pan,
    Orbit,
}

/// Seconds between two times the world is kept.
const KEEP: f32 = 45.0;

type Said = Result<(i32, Vec<Trouble>), Refusal>;

pub struct Game {
    sim: World,
    album: Album,
    lot: LotId,
    stage: Stage,
    camera: Camera,
    controls: Controls,
    settings: Settings,
    sounds: Option<Sounds>,
    before: BTreeMap<PersonId, Spot>,
    due: f32,
    time: f32,
    selected: Option<PersonId>,
    follows: bool,
    /// The slip with choices, what it is about and what each does.
    menu: Option<(Menu, Vec<Deed>)>,
    notes: Vec<Note>,
    /// Building: the hand, and the speed to go back to.
    building: Option<(Hand, Speed)>,
    shelf: Shelf,
    page: usize,
    said: Option<(Build, Said)>,
    /// Who would be glad to have earned what the hand would build, and for whom.
    glad: Vec<(PersonId, PersonId)>,
    walls: Walls,
    files: bool,
    /// The household's book is open.
    purse: bool,
    /// The slip with the other homes is open.
    street: bool,
    /// The unfolded slip shows how somebody's life goes instead of their day.
    life: bool,
    help: bool,
    guide: Guide,
    pointer: Option<Vec2>,
    hud: Hud,
    frame: Vec2,
    density: f32,
    asks: Vec<Ask>,
    /// Whether the home is kept; pictures are taken without touching the player's.
    keeps: bool,
    until_kept: f32,
    rings: BTreeMap<PersonId, f32>,
    /// Trouble with the home, worked out again when it changes.
    troubles: (Option<household_sim::Lot>, Vec<Trouble>),
    graded: bool,
    /// Without the interface, for pictures.
    bare: bool,
}

impl Game {
    /// Goes on where the player left off, or begins anew.
    pub fn new(gpu: &mut Gpu, sounds: Option<Sounds>, keeps: bool) -> Self {
        let mut notes = Vec::new();
        let kept = keeps.then(|| store::read(Kept::World)).flatten();
        let kept = kept.and_then(|text| {
            World::load(&text, Catalogue::own())
                .inspect_err(|why| {
                    notes.push(note(format!("The home could not be read: {why}"), true))
                })
                .ok()
        });
        let guide = if keeps {
            Guide::open(kept.is_some())
        } else {
            Guide::default()
        };
        let seed = if keeps { crate::new_seed() } else { 1 };
        let (sim, album) =
            kept.unwrap_or_else(|| (starter::street(seed, ME, Catalogue::own()), Album::new()));
        let mut game = Self {
            lot: LotId(0),
            stage: Stage::new(&mut gpu.world),
            camera: Camera::new(Vec2::ONE),
            controls: Controls::new(),
            settings: Settings::open(keeps),
            sounds,
            before: BTreeMap::new(),
            due: 0.0,
            time: 0.0,
            selected: None,
            follows: false,
            menu: None,
            notes,
            building: None,
            shelf: Shelf::default(),
            page: 0,
            said: None,
            glad: Vec::new(),
            walls: Walls::Cut,
            files: false,
            purse: false,
            street: false,
            life: false,
            help: false,
            guide,
            pointer: None,
            hud: Hud::default(),
            frame: Vec2::new(1280.0, 720.0),
            density: 1.0,
            asks: Vec::new(),
            keeps,
            until_kept: KEEP,
            rings: BTreeMap::new(),
            troubles: (None, Vec::new()),
            graded: false,
            bare: false,
            sim,
            album,
        };
        game.arrive();
        game
    }

    /// Looks at the player's own home and its people.
    fn arrive(&mut self) {
        let household = self.household();
        let _ = self.sim.join(ME, household);
        self.lot = self.sim.home_of(household).unwrap_or(LotId(0));
        self.selected = self.sim.members(household).next().map(|(id, _)| id);
        (self.menu, self.building, self.said) = (None, None, None);
        self.follows = false;
        self.camera = Camera::new(self.size());
        self.remember();
    }

    fn size(&self) -> Vec2 {
        let size = self.sim.lot(self.lot).map_or((16, 13), |lot| lot.size);
        Vec2::new(f32::from(size.0), f32::from(size.1))
    }

    fn household(&self) -> HouseholdId {
        let seat = self.sim.state.players.get(&ME).map(|seat| seat.household);
        let first = || self.sim.state.households.keys().next().copied();
        seat.or_else(first).unwrap_or(HouseholdId(0))
    }

    fn remember(&mut self) {
        self.before = self
            .sim
            .state
            .people
            .iter()
            .map(|(&id, p)| (id, p.spot))
            .collect();
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn sim(&mut self) -> &mut World {
        &mut self.sim
    }

    pub fn stock(&mut self, gpu: &mut Gpu, release: Release) {
        self.stage.stock(&mut gpu.world, release);
    }

    pub fn set_frame(&mut self, frame: Vec2, density: f32) {
        (self.frame, self.density) = (frame, density);
    }

    /// The size of a layout pixel: smaller on small screens.
    fn unit(&self) -> f32 {
        let fit = (self.frame / Vec2::new(1180.0, 660.0)).min_element();
        fit.clamp(0.55 * self.density.max(1.0), 2.2) * self.settings.share(Setting::HudSize)
    }

    pub fn take_asks(&mut self) -> Vec<Ask> {
        std::mem::take(&mut self.asks)
    }

    pub fn controls(&mut self) -> &mut Controls {
        &mut self.controls
    }

    pub fn unlock_sound(&mut self) {
        if let Some(sounds) = &mut self.sounds {
            sounds.unlock();
        }
    }

    fn cue(&mut self, kind: &str, at: Option<Vec3>) {
        let now = f64::from(self.time) * 1000.0;
        if let Some(sounds) = &mut self.sounds {
            sounds.cue(kind, at, now);
        }
    }

    pub fn note(&mut self, words: impl Into<String>, bad: bool) {
        self.notes.push(note(words.into(), bad));
        if self.notes.len() > 6 {
            self.notes.remove(0);
        }
    }

    // ---- the world ----

    /// The one way anything of the player's gets into the world.
    pub fn command(&mut self, command: Command) -> bool {
        match self.sim.apply(ME, &command) {
            Ok(()) => {
                self.said = None;
                true
            }
            Err(refusal) => {
                self.note(words::upper(&refusal.to_string()), true);
                self.cue("ui.refused", None);
                false
            }
        }
    }

    /// Moves on by some seconds: keys, camera and as many ticks as have come due.
    pub fn play(&mut self, seconds: f32) {
        self.time += seconds;
        self.keys(seconds);
        self.camera.update(seconds);
        self.due += seconds / TICK;
        let mut ticks = 0;
        while self.due >= 1.0 {
            self.due -= 1.0;
            ticks += 1;
            // After a long pause of the machine the world does not hurry after it.
            if ticks <= 5 {
                self.remember();
                self.sim.tick();
            }
        }
        let events = self.sim.take_events();
        for event in events {
            self.tell(&event);
        }
        self.listen(seconds);
        for note in &mut self.notes {
            note.left -= seconds;
        }
        self.notes.retain(|note| note.left > 0.0);
        self.learn(seconds);
        self.until_kept -= seconds;
        if self.until_kept < 0.0 {
            self.keep();
        }
    }

    fn tell(&mut self, event: &Event) {
        let ours = self.household();
        let name = |id: PersonId| {
            let person = self.sim.person(id).filter(|p| p.household == ours);
            person.map(|p| p.name.clone())
        };
        let (words, bad, sound) = match *event {
            Event::Setback {
                person,
                because,
                told: true,
                ref what,
            } if because != Setback::Cancelled => {
                let Some(name) = name(person) else { return };
                let what = words::plan(&self.sim, self.lot, what);
                (
                    format!("{name} could not {what}: {}", words::setback(because)),
                    true,
                    "ui.refused",
                )
            }
            Event::Paid { person, amount } => {
                let Some(name) = name(person) else { return };
                (
                    format!("{name} brought ${amount} home from work"),
                    false,
                    "money",
                )
            }
            Event::Sold {
                person,
                amount,
                skill,
            } => {
                let Some(name) = name(person) else { return };
                let what = words::sold(skill);
                (format!("{name} sold {what} for ${amount}"), false, "money")
            }
            Event::Provided { by, whom, ref kind } => {
                let Some(earner) = name(by) else { return };
                let kind = self.sim.catalogue().kind_of(kind);
                let what = kind.map_or("something".into(), |kind| kind.name.to_lowercase());
                let whom = match name(whom).filter(|_| whom != by) {
                    Some(whom) => format!("for {whom}"),
                    None => "they wanted".into(),
                };
                (
                    format!("{earner} is glad: their work paid for the {what} {whom}"),
                    false,
                    "money",
                )
            }
            Event::Housed { by, whom } => {
                let Some(earner) = name(by) else { return };
                let whom = match name(whom).filter(|_| whom != by) {
                    Some(whom) => format!("{whom}'s room"),
                    None => "a room of their own".into(),
                };
                (
                    format!("{earner} is glad: their work paid for {whom}"),
                    false,
                    "money",
                )
            }
            Event::Bills {
                household,
                amount,
                owed,
            } if household == ours => {
                if owed > 0 {
                    (
                        format!("${owed} of the bills could not be paid"),
                        true,
                        "ui.refused",
                    )
                } else {
                    (format!("The week's bills: ${amount}"), false, "")
                }
            }
            Event::TookJob(person) => {
                let Some(person) = self.sim.person(person).filter(|p| p.household == ours) else {
                    return;
                };
                let title = person.job.as_ref().map_or("", |job| job.title());
                let words = format!("{} is {title} from their next day on", person.name);
                (words, false, "")
            }
            Event::SteppedUp(id) | Event::SteppedDown(id) => {
                let Some(person) = self.sim.person(id).filter(|p| p.household == ours) else {
                    return;
                };
                let up = matches!(event, Event::SteppedUp(_));
                let title = person.job.as_ref().map_or("", |job| job.title());
                let pay = person.job.as_ref().map_or(0, |job| job.pay());
                let way = if up { "has got on" } else { "was set back" };
                let words = format!("{} {way}: {title}, ${pay} an hour", person.name);
                (words, !up, if up { "money" } else { "ui.refused" })
            }
            Event::Dismissed(person) => {
                let Some(name) = name(person) else { return };
                (format!("{name} has lost their work"), true, "ui.refused")
            }
            Event::Better {
                person,
                skill,
                level,
            } if level % 20 < 10 => {
                let Some(name) = name(person) else { return };
                let skill = words::skill(skill).to_lowercase();
                (
                    format!("{name} is getting better at {skill}: {level}"),
                    false,
                    "",
                )
            }
            Event::Fulfilled { person, wish } => {
                let Some(name) = name(person) else { return };
                let wish = words::wish(&self.sim, wish);
                (
                    format!("{name} wished for {wish}, and has it now"),
                    false,
                    "money",
                )
            }
            Event::GaveUpWish { person, wish } => {
                let Some(name) = name(person) else { return };
                let wish = words::wish(&self.sim, wish);
                (format!("{name} no longer hopes for {wish}"), true, "")
            }
            Event::Kept { person, ref kind } => {
                let Some(name) = name(person) else { return };
                let kind = self.sim.catalogue().kind_of(kind);
                let kind = kind.map_or("thing".into(), |kind| kind.name.to_lowercase());
                (
                    format!("{name} made a {kind}, and it stays here"),
                    false,
                    "built",
                )
            }
            Event::Harvested {
                person, portions, ..
            } => {
                let Some(name) = name(person) else { return };
                (
                    format!("{name} brought in {portions} helpings for the larder"),
                    false,
                    "ui.order",
                )
            }
            Event::Withered {
                household,
                ref kind,
            } if household == ours => {
                let kind = self.sim.catalogue().kind_of(kind);
                let kind = kind.map_or("garden".into(), |kind| kind.name.to_lowercase());
                (
                    format!("What grew in the {kind} is lost: nobody saw to it"),
                    true,
                    "ui.refused",
                )
            }
            Event::Taken {
                household,
                ref kind,
                worth,
            } if household == ours => {
                let kind = self.sim.catalogue().kind_of(kind);
                let kind = kind.map_or(String::new(), |kind| kind.name.to_lowercase());
                (
                    format!("The {kind} was taken for the debts: ${worth}"),
                    true,
                    "ui.refused",
                )
            }
            Event::BrokeRule { person, rule } => {
                let Some(name) = name(person) else { return };
                let words = words::broke(rule);
                (format!("{name} {words}, and the others mind"), true, "")
            }
            Event::CastOut { person, circle } => {
                let Some(name) = name(person) else { return };
                let circle = words::circle(circle).to_lowercase();
                (
                    format!("They do not want {name} at the {circle} any more"),
                    true,
                    "ui.refused",
                )
            }
            Event::MissedWork(person) => {
                let Some(name) = name(person) else { return };
                let child = self.sim.person(person).is_some_and(Person::is_child);
                let what = if child { "school" } else { "work" };
                (format!("{name} missed {what}"), true, "ui.refused")
            }
            Event::Paired { one, other } => {
                let words = format!("{} and {} are a couple", self.call(one), self.call(other));
                return self.tell_of_family([one, other], words, false);
            }
            Event::Married { one, other, moves } => {
                let mut words = format!("{} and {} have married", self.call(one), self.call(other));
                if let Some(who) = moves {
                    let home = self
                        .sim
                        .person(who)
                        .map(|p| words::household(&self.sim, p.household));
                    let home = home.unwrap_or_default();
                    words = format!("{words}; {} moves to {home}", self.call(who));
                }
                return self.tell_of_family([one, other], words, false);
            }
            Event::Parted { one, other } => {
                let words = format!("{} and {} have parted", self.call(one), self.call(other));
                return self.tell_of_family([one, other], words, true);
            }
            Event::ChildCame { child, .. } => {
                let words = format!("{} is here, a child of the family", self.call(child));
                return self.tell_of_family([child, child], words, false);
            }
            Event::GrewUp(id) => {
                let words = format!("{} is grown up", self.call(id));
                return self.tell_of_family([id, id], words, false);
            }
            Event::OutOfTouch { by, other } => {
                let words = format!(
                    "{} has had no time for {} for a week",
                    self.call(by),
                    self.call(other)
                );
                let ours = |id| {
                    self.sim
                        .person(id)
                        .is_some_and(|p| p.household == self.household())
                };
                if ours(by) {
                    self.note(words, true);
                }
                return;
            }
            Event::DayComing {
                whose,
                what,
                tomorrow,
            } => {
                let when = if tomorrow { "Tomorrow" } else { "Today" };
                let what = words::feast(what);
                let partner = self.sim.person(whose).and_then(Person::partner);
                let whom = match partner.filter(|_| what == words::feast(Feast::Wedding)) {
                    Some((with, _)) => format!("{} and {}", self.call(whose), self.call(with)),
                    None => self.call(whose).to_owned(),
                };
                let words = format!("{when} is {whom}'s {what}");
                return self.tell_of_family([whose, whose], words, false);
            }
            Event::DayOver {
                whose,
                what,
                by,
                ref missed,
            } => {
                let (what, whom) = (words::feast(what), self.call(whose));
                let ours =
                    |id: PersonId| (self.sim.person(id)).is_some_and(|p| p.household == ours);
                // A household hears of what it let go by, and of how its own people's days were.
                let late: Vec<PersonId> = (missed.iter().copied())
                    .filter(|&id| ours(whose) || ours(id))
                    .collect();
                let (words, bad) = if by == 0 && (ours(whose) || !late.is_empty()) {
                    (format!("Nobody thought of {whom}'s {what}"), true)
                } else if !late.is_empty() {
                    let late = words::names(&self.sim, &late);
                    (format!("{late} did not think of {whom}'s {what}"), true)
                } else if ours(whose) {
                    let many = if by == 1 {
                        "one".into()
                    } else {
                        by.to_string()
                    };
                    (
                        format!("{whom}'s {what} was a good one: {many} thought of it"),
                        false,
                    )
                } else {
                    return;
                };
                self.note(words, bad);
                return;
            }
            Event::Accident(person) => {
                let Some(name) = name(person) else { return };
                (
                    format!("{name} did not get to a toilet in time"),
                    true,
                    "ui.refused",
                )
            }
            Event::Woken(person) => {
                let Some(name) = name(person) else { return };
                (format!("{name} was woken by a noise"), true, "")
            }
            Event::Said { well, person, .. } if self.selected == Some(person) => {
                self.cue(if well { "talk.well" } else { "talk.badly" }, None);
                return;
            }
            _ => match self.tell_of_neighbours(event) {
                Some(told) => told,
                None => return,
            },
        };
        self.note(words, bad);
        if !sound.is_empty() {
            self.cue(sound, None);
        }
    }

    fn call(&self, id: PersonId) -> &str {
        self.sim.person(id).map_or("Somebody", |p| p.name.as_str())
    }

    /// What happened in families: in the player's own, and with those their people are kin to.
    fn tell_of_family(&mut self, who: [PersonId; 2], words: String, bad: bool) {
        let ours = self.household();
        let near = who
            .iter()
            .filter_map(|&id| self.sim.person(id))
            .any(|person| {
                let kin = person.kin.keys().filter_map(|&id| self.sim.person(id));
                person.household == ours || kin.into_iter().any(|p| p.household == ours)
            });
        if near {
            self.note(words, bad);
            if !bad {
                self.cue("money", None);
            }
        }
    }

    /// What went on between the player's household and another.
    fn tell_of_neighbours(&self, event: &Event) -> Option<(String, bool, &'static str)> {
        let (sim, ours) = (&self.sim, self.household());
        let person = |id: PersonId| sim.person(id);
        let name = |id: PersonId| person(id).map_or("Somebody", |p| p.name.as_str());
        let is_ours = |id: PersonId| person(id).is_some_and(|p| p.household == ours);
        let home = |id: HouseholdId| words::household(sim, id);
        Some(match *event {
            Event::CameOver { guest, host, asked } if host == ours => {
                let how = if asked {
                    "is here, as asked"
                } else {
                    "has dropped in"
                };
                (format!("{} {how}", name(guest)), false, "ui.order")
            }
            Event::CameOver { guest, host, .. } if is_ours(guest) => {
                let words = format!("{} was let in at {}", name(guest), home(host));
                (words, false, "")
            }
            Event::TurnedAway {
                guest,
                host,
                because,
            } if is_ours(guest) || host == ours => {
                let because = words::closed(because);
                let door = if host == ours {
                    "your".into()
                } else {
                    home(host) + "'s"
                };
                let words = format!("{} turned back at {door} door: {because}", name(guest));
                (words, is_ours(guest), "")
            }
            Event::WentHome { guest, host, went } if is_ours(guest) || host == ours => {
                let how = words::went(went);
                let from = if host == ours {
                    "you".into()
                } else {
                    home(host)
                };
                (format!("{} left {from} {how}", name(guest)), went < -1, "")
            }
            Event::Asked { by, guest, at } if is_ours(by) => {
                let when = words::moment_of(sim, at);
                (
                    format!("{} will come {when}", name(guest)),
                    false,
                    "ui.order",
                )
            }
            Event::Asked { by, guest, at } if is_ours(guest) => {
                let when = words::moment_of(sim, at);
                let words = format!("{} has asked {} over: {when}", name(by), name(guest));
                (words, false, "ui.order")
            }
            Event::EveningOver { host } if host == ours => {
                let held = sim.state.households.get(&host)?.held.as_ref()?;
                let words = format!("The evening: {}", words::evening(sim, held).join("; "));
                (words, false, "")
            }
            Event::DidNotCome { guest, host } if is_ours(guest) || host == ours => {
                (format!("{} did not come after all", name(guest)), true, "")
            }
            Event::Handed {
                from,
                to,
                ref maker,
                terms,
                price,
            } if from == ours || to == ours => {
                let other = home(if from == ours { to } else { from });
                let words = match (terms, from == ours) {
                    (Terms::Give, true) => format!("What {maker} made is at {other} now"),
                    (Terms::Give, false) => format!("{other} gave you something {maker} made"),
                    (Terms::Lend, true) => format!("{other} has what {maker} made on loan"),
                    (Terms::Lend, false) => format!("{other} lent you something {maker} made"),
                    (Terms::Sell, true) => format!("{other} paid ${price} for what {maker} made"),
                    (Terms::Sell, false) => {
                        format!("You paid {other} ${price} for something {maker} made")
                    }
                };
                (words, false, if price > 0 { "money" } else { "built" })
            }
            Event::Offered { to, from, .. } if to == ours => {
                let from = home(from);
                let words = format!("{from} would let you have something they made: see Street");
                (words, false, "ui.order")
            }
            Event::BroughtBack { to } if to == ours => {
                ("What was lent is here again".into(), false, "built")
            }
            _ => return None,
        })
    }

    /// What people are heard doing.
    fn listen(&mut self, seconds: f32) {
        if self.sounds.is_none() || self.sim.speed() == Speed::Paused {
            return;
        }
        let quick = (self.sim.speed().steps() as f32).sqrt();
        let mut due = Vec::new();
        for (&id, person) in &self.sim.state.people {
            let errand = person.queue.first().and_then(|task| task.acting());
            let Some((cue, every)) = errand.and_then(|errand| heard(errand.movement)) else {
                self.rings.remove(&id);
                continue;
            };
            let left = self.rings.entry(id).or_insert(0.0);
            *left -= seconds * quick;
            if *left <= 0.0 {
                *left = every;
                due.push((cue, self.stage.whereabouts(id)));
            }
        }
        for (cue, at) in due {
            self.cue(cue, at);
        }
    }

    /// The tutorial goes on while time does, or while they build.
    fn learn(&mut self, seconds: f32) {
        if self.sim.speed() == Speed::Paused || self.building.is_some() {
            return;
        }
        let home = self.household();
        if self.guide.watch(seconds, &self.sim, home).is_some() {
            self.cue("ui.order", None);
            self.keep_guide();
        }
    }

    fn did(&mut self, what: Start) {
        self.guide.did(what);
    }

    fn keep_guide(&self) {
        if self.keeps {
            self.guide.keep();
        }
    }

    /// What the tutorial would come to next, now, for pictures.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn next_lesson(&mut self) {
        self.guide.play(f32::MAX, |_| false);
    }

    /// Everything at once, or everything from the start.
    pub fn teach(&mut self, teaches: bool) {
        self.leave_build();
        self.guide = if teaches {
            Guide::fresh()
        } else {
            Guide::default()
        };
        (self.help, self.life) = (false, false);
        (self.purse, self.street) = (false, false);
        self.keep_guide();
    }

    /// Keeps the world for the next time.
    pub fn keep(&mut self) {
        self.until_kept = KEEP;
        if !self.keeps {
            return;
        }
        self.guide.keep();
        if let Err(why) = store::write(Kept::World, &self.sim.save(&self.album)) {
            self.note(format!("The home is not kept: {why}"), true);
        }
    }

    /// A file the player chose or dropped on the window.
    pub fn receive(&mut self, name: &str, bytes: &[u8]) {
        if bytes.first() == Some(&b'{') {
            let text = String::from_utf8_lossy(bytes);
            match Home::read(&text, self.sim.catalogue()) {
                Ok(home) => self.move_in(home),
                Err(why) => self.note(format!("That home cannot be used: {why}"), true),
            }
            return;
        }
        match crate::picture::bring(name, bytes) {
            Ok((meta, bytes)) => {
                let (id, name) = (meta.id, meta.name.clone());
                if !self.command(Command::Bring(meta)) {
                    return;
                }
                self.album.insert(id, bytes);
                self.note(format!("“{name}” can be hung or laid down now"), false);
                if self.building.is_none() {
                    self.toggle_build();
                }
                let own = hud::groups(&self.sim)
                    .iter()
                    .position(|group| group == "Your own");
                (self.shelf, self.page) = (own.map_or(Shelf::Walls, Shelf::Group), 0);
                if let Some((hand, _)) = &mut self.building {
                    hand.picture = Some(id);
                    hand.drop();
                    if !matches!(hand.tool, Tool::Piece(_)) {
                        hand.tool = Tool::Piece("picture".into());
                    }
                }
            }
            Err(why) => self.note(words::upper(&why), true),
        }
    }

    /// A household from a file becomes the neighbour of those that are here, and the player goes
    /// to it. Theirs lives on and can be gone back to.
    fn move_in(&mut self, home: Home) {
        if self.sim.state.lots.len() >= 8 {
            self.note("There is no room for more homes; start anew first", true);
            return;
        }
        let returned = home.returned.len();
        self.album.extend(home.album.clone());
        let at = self.sim.next_plot(home.lot.size);
        let (household, _) = self.sim.settle_home(home, at);
        self.visit(household);
        let name = self
            .sim
            .state
            .households
            .get(&household)
            .map_or(String::new(), |h| h.name.clone());
        self.note(format!("{name} has moved in next door"), false);
        if returned > 0 {
            self.note(
                format!("{returned} pieces did not fit; their price was given back"),
                true,
            );
        }
    }

    fn visit(&mut self, household: HouseholdId) {
        self.leave_build();
        let _ = self.sim.join(ME, household);
        self.files = false;
        self.arrive();
    }

    // ---- building ----

    fn toggle_build(&mut self) {
        if !self.guide.knows(Lesson::Build) {
            self.note("Building comes in a while. Help has it at once", false);
            return;
        }
        self.guide.found(Lesson::Build);
        (self.menu, self.follows) = (None, false);
        if self.building.is_some() {
            self.leave_build();
        } else {
            // One builds at home.
            if let Some(home) = self.sim.home_of(self.household()) {
                self.turn_to(home);
            }
            let wish = self
                .sim
                .state
                .players
                .get(&ME)
                .map_or(Speed::Normal, |seat| seat.wish);
            if self.sim.may_build(ME, self.lot).is_ok()
                && self.command(Command::Speed(Speed::Paused))
            {
                self.building = Some((Hand::default(), wish));
            }
        }
    }

    fn leave_build(&mut self) {
        if let Some((_, wish)) = self.building.take() {
            self.command(Command::Speed(wish));
            self.said = None;
            self.keep();
        }
    }

    fn hand(&mut self) -> Option<&mut Hand> {
        self.building.as_mut().map(|(hand, _)| hand)
    }

    fn turn(&mut self) {
        if let Some(hand) = self.hand() {
            hand.turn = hand.turn.next();
        }
    }

    fn sell(&mut self) {
        let Some(object) = self.hand().and_then(|hand| hand.lifted.take()) else {
            return;
        };
        if self.command(Command::Build {
            lot: self.lot,
            what: Build::Sell { object },
        }) {
            self.cue("money", None);
        }
    }

    fn ray(&self) -> Option<(Vec3, Vec3)> {
        self.pointer.map(|at| self.camera.ray(at, self.frame))
    }

    fn is_on_paper(&self) -> bool {
        self.pointer.is_some_and(|at| self.hud.covers(at))
    }

    /// The change the hand would make at the pointer.
    fn meant(&self) -> Option<Build> {
        let (hand, _) = self.building.as_ref()?;
        let ray = self.ray().filter(|_| !self.is_on_paper())?;
        let wall = aim::wall(&self.sim, self.lot, ray, self.walls, self.camera.yaw());
        hand.build(&self.sim, self.sim.lot(self.lot)?, aim::floor(ray)?, wall)
    }

    /// What the simulation says to it, asked once for each change.
    fn ask(&mut self) {
        let Some(what) = self.meant() else {
            self.said = None;
            return;
        };
        if self.said.as_ref().is_some_and(|(known, _)| *known == what) {
            return;
        }
        let said = self.sim.preview(self.household(), self.lot, &what);
        self.glad = self.sim.would_be_glad(self.household(), self.lot, &what);
        self.said = Some((what, said));
    }

    fn carry_out(&mut self) {
        let Some(what) = self.meant() else {
            return;
        };
        let (before, lot) = (self.sim.troubles(self.lot), self.lot);
        let moved = matches!(what, Build::Move { .. });
        if self.command(Command::Build { lot, what }) {
            self.cue("built", None);
            if moved {
                self.hand().into_iter().for_each(Hand::drop);
            }
            let after = self.sim.troubles(lot);
            for trouble in after
                .iter()
                .filter(|trouble| !before.contains(trouble))
                .take(3)
            {
                self.note(words::home_trouble(&self.sim, lot, trouble), true);
            }
        }
    }

    // ---- the pointer ----

    pub fn point(&mut self, at: Option<Vec2>) {
        self.pointer = at;
    }

    /// Whether a press here is the interface's or draws something, and not the camera's.
    pub fn grabs(&self, at: Vec2) -> bool {
        self.hud.covers(at) || self.building.as_ref().is_some_and(|(hand, _)| hand.draws())
    }

    pub fn press(&mut self, at: Vec2) {
        self.pointer = Some(at);
        if let Some(press) = self.hud.press_at(at) {
            self.cue("ui.click", None);
            self.pressed(press);
            return;
        }
        if self.hud.covers(at) {
            return;
        }
        if self.menu.take().is_some() {
            return;
        }
        let Some(ray) = self.ray() else {
            return;
        };
        let hit = aim::at(&self.sim, self.lot, &self.stage, ray);
        if let Some((hand, _)) = &mut self.building {
            if hand.draws() {
                hand.from = aim::floor(ray);
            } else if hand.tool == Tool::Hand && hand.lifted.is_none() {
                // Everything that stands can be taken up, but what hangs or lies is found by its place.
                let object = match hit {
                    Some(Hit::Object(id)) => Some(id),
                    _ => self.sim.lot(self.lot).and_then(|lot| {
                        let floor = aim::floor(ray)?;
                        let cell =
                            Spot::new((floor.x * 1000.0) as i32, (floor.y * 1000.0) as i32).cell();
                        let mut all = lot.furniture(self.sim.catalogue());
                        all.find(|(_, o, kind)| o.cells(kind).any(|c| c == cell))
                            .map(|(id, _, _)| id)
                    }),
                };
                if let Some(id) = object {
                    let turn = self
                        .sim
                        .lot(self.lot)
                        .and_then(|lot| Some(lot.objects.get(&id)?.turn));
                    (hand.lifted, hand.turn) = (Some(id), turn.unwrap_or_default());
                    self.said = None;
                }
            } else {
                self.carry_out();
            }
            return;
        }
        let Some(hit) = hit else {
            return;
        };
        match hit {
            Hit::Person(id) if self.selected.is_none_or(|one| one == id) => self.select(id),
            _ => self.offer(at, hit),
        }
    }

    /// Opens the slip with what can be done there.
    fn offer(&mut self, at: Vec2, hit: Hit) {
        let all = choices::choices(&self.sim, self.lot, self.household(), self.selected, hit);
        if all.is_empty() {
            if let Hit::Object(_) = hit {
                let name = choices::title(&self.sim, self.lot, hit);
                let words = if choices::grows(&self.sim, self.lot, hit) {
                    format!("{name}: nothing to do there just now")
                } else {
                    format!("Nothing to do with the {} by itself", name.to_lowercase())
                };
                self.note(words, false);
            }
            return;
        }
        let who = self
            .selected
            .and_then(|id| self.sim.person(id))
            .map(|p| p.name.clone());
        let title = choices::title(&self.sim, self.lot, hit);
        let title = who.map_or(title.clone(), |who| {
            format!("{who}: {}", title.to_lowercase())
        });
        self.open(at, title, all);
    }

    fn open(&mut self, at: Vec2, title: String, all: Vec<choices::Offered>) {
        let (choices, deeds) = all
            .into_iter()
            .map(|(words, note, deed)| (Choice { words, note }, deed))
            .unzip();
        self.menu = Some((Menu { at, title, choices }, deeds));
    }

    /// Lets go of what was begun with a press.
    pub fn release(&mut self, at: Vec2) {
        self.pointer = Some(at);
        if self
            .hand()
            .is_some_and(|hand| hand.draws() && hand.from.is_some())
        {
            if !self.is_on_paper() {
                self.carry_out();
            }
            self.hand().into_iter().for_each(|hand| hand.from = None);
        }
    }

    pub fn drag(&mut self, how: Drag, by: Vec2) {
        self.did(Start::Look);
        self.follows = false;
        self.menu = None;
        let share = self.settings.share(Setting::CameraSpeed);
        match how {
            Drag::Pan => {
                let metres = self.camera.distance() / self.frame.y * share;
                self.camera.pan(-by.x * metres * 0.55, by.y * metres * 0.75);
            }
            Drag::Orbit => {
                let turn = by / self.frame.y * 3.0 * share;
                self.camera.orbit(turn.x, turn.y);
            }
        }
    }

    pub fn wheel(&mut self, notches: f32) {
        self.did(Start::Look);
        self.camera.zoom(notches * 0.16);
    }

    fn select(&mut self, id: PersonId) {
        if self
            .sim
            .person(id)
            .is_some_and(|p| p.household == self.household())
        {
            self.selected = Some(id);
            self.did(Start::Choose);
        } else {
            self.note("They belong to another household", false);
        }
    }

    pub fn pressed(&mut self, press: Press) {
        match press {
            Press::Person(id) => {
                if self.selected == Some(id) {
                    self.look(id);
                }
                self.select(id);
            }
            Press::Cancel(person, task) => {
                self.command(Command::Cancel { person, task });
            }
            Press::Shift(person, task, to) => {
                self.command(Command::Shift { person, task, to });
            }
            Press::Speed(speed) => {
                if self.building.is_some() {
                    self.note("Time stands still while you build", false);
                } else {
                    self.command(Command::Speed(speed));
                    self.did(Start::Time);
                }
            }
            Press::Teach(teaches) => self.teach(teaches),
            Press::Learnt => {
                self.guide.close();
                self.keep_guide();
            }
            Press::Build => self.toggle_build(),
            Press::Walls => self.walls = self.walls.next(),
            Press::Choose(i) => self.choose(i),
            Press::CloseMenu => self.menu = None,
            Press::Tool(tool) => {
                self.said = None;
                let first = self.first_picture();
                let picks = matches!(&tool, Tool::Piece(key) if self.sim.catalogue().kind_of(key).is_some_and(|k| k.picture));
                if let Some(hand) = self.hand() {
                    hand.drop();
                    // Pressed again, it is put away.
                    hand.tool = if hand.tool == tool { Tool::Hand } else { tool };
                    hand.picture = hand.picture.or(first);
                    if picks && hand.picture.is_none() {
                        self.pressed(Press::BringPicture);
                    }
                }
            }
            Press::Shelf(shelf) => (self.shelf, self.page) = (shelf, 0),
            Press::Page(by) => self.page = self.page.saturating_add_signed(by as isize),
            Press::WholeRoom => {
                self.hand()
                    .into_iter()
                    .for_each(|hand| hand.whole_room = !hand.whole_room);
            }
            Press::Turn => self.turn(),
            Press::Sell => self.sell(),
            Press::BringPicture => self.asks.push(Ask::Pick { pictures: true }),
            Press::Picture(id) => {
                self.hand()
                    .into_iter()
                    .for_each(|hand| hand.picture = Some(id));
                self.said = None;
            }
            Press::Files => self.files = !self.files,
            Press::Purse => {
                self.guide.found(Lesson::Purse);
                (self.purse, self.street) = (!self.purse, false);
            }
            Press::Street => {
                self.guide.found(Lesson::Street);
                (self.street, self.purse) = (!self.street, false);
            }
            Press::LookIn(household) => {
                if let Some(lot) = self.sim.home_of(household) {
                    self.turn_to(lot);
                    self.street = false;
                }
            }
            Press::AskOver(household) => {
                let all = choices::over(&self.sim, self.selected, self.household(), household);
                let mut title = format!("Ask over from {}", words::household(&self.sim, household));
                let ours = self.household();
                let guest = self.sim.members(household).map(|(id, _)| id).next();
                if let Some(likely) = guest.and_then(|guest| self.sim.likely(ours, guest)) {
                    let when = words::moment_of(&self.sim, self.sim.next_evening());
                    title = format!("{when}, dinner {}", words::dinner(likely.quality));
                }
                let at = self.pointer.unwrap_or(self.frame / 2.0);
                self.open(at, title, all);
            }
            Press::GoOver(to) => {
                let Some(person) = self.selected else {
                    self.note("Choose who is to go first", true);
                    return;
                };
                let visit = self.sim.person(person).and_then(|p| p.visit);
                let there = visit.is_some_and(|visit| visit.host == to);
                let what = if there {
                    Activity::GoHome
                } else {
                    Activity::Visit { to }
                };
                if self.command(Command::Order { person, what }) {
                    self.cue("ui.order", None);
                }
            }
            Press::Door(welcome) => {
                self.command(Command::Door(welcome));
            }
            Press::Answer(object, takes) => {
                self.command(Command::Answer { object, takes });
            }
            Press::CallBack(object) => {
                self.command(Command::CallBack(object));
            }
            Press::Decline(person) => {
                self.command(Command::Decline(person));
            }
            Press::Life(life) => {
                self.guide.found(Lesson::Life);
                self.life = life;
            }
            Press::Fare(fare) => {
                self.command(Command::Fare(fare));
            }
            Press::Rule(rule, holds) => {
                self.command(Command::Rule { rule, holds });
            }
            Press::Circles(id) => {
                self.guide.found(Lesson::Circles);
                let all = choices::circles(&self.sim, id);
                let name = self.sim.person(id).map_or("", |person| &person.name);
                let title = format!("{name}'s circles");
                let at = self.pointer.unwrap_or(self.frame / 2.0);
                self.open(at, title, all);
            }
            Press::Work(id) => {
                self.guide.found(Lesson::Work);
                let all = choices::work(&self.sim, id);
                let name = self.sim.person(id).map_or("", |person| &person.name);
                let title = format!("{name}'s work");
                let at = self.pointer.unwrap_or(self.frame / 2.0);
                self.open(at, title, all);
            }
            Press::KeepHome => {
                let household = self.household();
                if let Some(text) = self.sim.write_home(household, &self.album) {
                    let name = self
                        .sim
                        .state
                        .households
                        .get(&household)
                        .map_or("home", |h| &h.name);
                    let clean = |c: char| {
                        if c.is_ascii_alphanumeric() {
                            c.to_ascii_lowercase()
                        } else {
                            '-'
                        }
                    };
                    let name: String = name.chars().map(clean).collect();
                    self.asks.push(Ask::Write {
                        name: format!("{name}.household.json"),
                        text,
                    });
                }
            }
            Press::OpenHome => self.asks.push(Ask::Pick { pictures: false }),
            Press::StartAnew => {
                self.leave_build();
                self.sim = starter::street(crate::new_seed(), ME, Catalogue::own());
                self.album.clear();
                self.files = false;
                if self.keeps {
                    store::clear(Kept::World);
                }
                self.arrive();
                self.note("A new Monday morning", false);
            }
            Press::Visit(household) => self.visit(household),
            Press::Help => self.help = !self.help,
            Press::Step(setting, steps) => {
                self.settings.step(setting, steps);
                if let Some(sounds) = &mut self.sounds {
                    sounds.set_volume(self.settings.share(Setting::Volume));
                }
            }
        }
    }

    fn first_picture(&self) -> Option<household_sim::picture::PictureId> {
        let home = self.sim.state.households.get(&self.household())?;
        home.pictures.keys().next().copied()
    }

    fn choose(&mut self, i: usize) {
        let Some((_, deeds)) = self.menu.take() else {
            return;
        };
        match deeds.get(i) {
            Some(Deed::Tell(what)) => {
                if let Some(person) = self.selected
                    && self.command(Command::Order {
                        person,
                        what: *what,
                    })
                {
                    self.cue("ui.order", None);
                    self.did(Start::Tell);
                }
            }
            Some(&Deed::Lamp(object, switch)) => {
                self.command(Command::Lamp {
                    lot: self.lot,
                    object,
                    switch,
                });
            }
            Some(&Deed::Select(id)) => self.select(id),
            Some(&Deed::LookIn(household)) => self.pressed(Press::LookIn(household)),
            Some(&Deed::Call(meal)) => {
                let home = self.sim.lot(self.lot).and_then(|lot| lot.owner);
                let all: Vec<PersonId> = home
                    .into_iter()
                    .flat_map(|home| self.sim.members(home))
                    .filter(|(_, person)| person.lot() == Some(self.lot))
                    .map(|(id, _)| id)
                    .collect();
                for person in all {
                    let what = Activity::Eat { meal };
                    self.command(Command::Order { person, what });
                }
            }
            Some(Deed::Ask(command)) => {
                let child = matches!(command, Command::HaveChild(_));
                if self.command(command.clone()) && child {
                    self.note("A child will come in a few days", false);
                }
            }
            None => {}
        }
    }

    /// Shows another lot, whoever plays there.
    fn turn_to(&mut self, lot: LotId) {
        if self.lot == lot {
            return;
        }
        self.leave_build();
        (self.lot, self.menu, self.follows) = (lot, None, false);
        self.camera = Camera::new(self.size());
    }

    fn look(&mut self, id: PersonId) {
        // Whoever is out is looked for where they are.
        if let Some(lot) = self.sim.person(id).and_then(|person| person.lot()) {
            self.turn_to(lot);
        }
        if let Some(at) = self.stage.whereabouts(id) {
            self.camera.look_at(Vec2::new(at.x, at.z));
            self.follows = true;
        }
    }

    fn keys(&mut self, seconds: f32) {
        for action in self.controls.take_pressed() {
            match action.as_str() {
                controls::PAUSE => {
                    let paused = self.sim.speed() == Speed::Paused;
                    self.pressed(Press::Speed(if paused {
                        Speed::Normal
                    } else {
                        Speed::Paused
                    }));
                }
                controls::SLOW => self.pressed(Press::Speed(Speed::Normal)),
                controls::FAST => self.pressed(Press::Speed(Speed::Fast)),
                controls::FASTER => self.pressed(Press::Speed(Speed::Faster)),
                controls::BUILD => self.toggle_build(),
                controls::TURN_PIECE => self.turn(),
                controls::SELL => self.sell(),
                controls::WALLS => self.walls = self.walls.next(),
                controls::HELP => self.help = !self.help,
                controls::NEXT_PERSON => {
                    let all: Vec<PersonId> = self
                        .sim
                        .members(self.household())
                        .map(|(id, _)| id)
                        .collect();
                    let at = all.iter().position(|&id| Some(id) == self.selected);
                    if let Some(&next) = all.get(at.map_or(0, |at| (at + 1) % all.len())) {
                        self.selected = Some(next);
                        self.look(next);
                    }
                }
                controls::FOLLOW => {
                    if let Some(id) = self.selected {
                        self.look(id);
                    }
                }
                controls::CANCEL => self.back(),
                _ => {}
            }
        }
        let speed = self.settings.share(Setting::CameraSpeed) * seconds;
        let pan = Vec2::new(
            self.controls.axis(controls::PAN_LEFT, controls::PAN_RIGHT),
            self.controls.axis(controls::PAN_BACK, controls::PAN_AHEAD),
        );
        if pan != Vec2::ZERO {
            self.did(Start::Look);
            self.follows = false;
            let by = pan * speed * self.camera.distance() * 0.7;
            self.camera.pan(by.x, by.y);
        }
        let turn = self
            .controls
            .axis(controls::TURN_LEFT, controls::TURN_RIGHT);
        self.camera.orbit(turn * speed * 1.8, 0.0);
        let zoom = self.controls.axis(controls::ZOOM_OUT, controls::ZOOM_IN);
        self.camera.zoom(zoom * speed * 1.4);
        if let Some(at) = self
            .selected
            .filter(|_| self.follows)
            .and_then(|id| self.stage.whereabouts(id))
        {
            self.camera.look_at(Vec2::new(at.x, at.z));
        }
    }

    /// Gives up whatever is open, one thing at a time.
    pub fn back(&mut self) {
        if self.menu.take().is_some() {
            return;
        }
        if let Some((hand, _)) = &mut self.building {
            if hand.lifted.is_some() || hand.from.is_some() {
                hand.drop();
            } else if hand.tool != Tool::Hand {
                hand.tool = Tool::Hand;
            } else {
                self.leave_build();
            }
            self.said = None;
            return;
        }
        (self.files, self.help) = (false, false);
        (self.purse, self.street) = (false, false);
    }

    // ---- the picture ----

    /// Brings the stage to what is there now.
    pub fn show(&mut self, gpu: &mut Gpu, seconds: f32) {
        if self.building.is_some() {
            self.ask();
        }
        let steps = self.sim.speed().steps() as f32;
        let marks = self.marks();
        let lifted = self.building.as_ref().and_then(|(hand, _)| hand.lifted);
        let view = View {
            sim: &self.sim,
            lot: self.lot,
            album: &self.album,
            before: &self.before,
            share: if steps > 0.0 {
                self.due.clamp(0.0, 1.0)
            } else {
                1.0
            },
            seconds: if steps > 0.0 { seconds } else { 0.0 },
            speed: steps,
            walls: self.walls,
            yaw: self.camera.yaw(),
            marks,
            lifted,
        };
        self.stage.show(&mut gpu.world, &view);
    }

    fn marks(&self) -> Vec<Mark> {
        let mut all = Vec::new();
        let Some(lot) = self.sim.lot(self.lot) else {
            return all;
        };
        if self.building.is_some() {
            if let Some((what, said)) = &self.said {
                let good = said.as_ref().is_ok_and(|(_, troubles)| troubles.is_empty());
                all = hand::marks(&self.sim, lot, what, good, self.walls != Walls::Up);
            }
            return all;
        }
        let Some((id, person)) = self
            .selected
            .and_then(|id| Some((id, self.sim.person(id)?)))
        else {
            return all;
        };
        if let Some(at) = self.stage.whereabouts(id) {
            let place = Mat4::from_translation(Vec3::new(at.x, 0.0, at.z))
                * Mat4::from_rotation_y(self.time * 0.4);
            all.push(Mark {
                name: "mark.ring".into(),
                place,
                tint: Vec3::new(0.85, 0.24, 0.1),
                fade: 0.9,
            });
        }
        // Where they were told to go.
        let told = person.queue.iter().filter(|task| task.by.is_some());
        for task in told {
            let at = match task.what {
                Activity::Go { to } => Some(to),
                _ => task.errand().and_then(|errand| match errand.at {
                    Spotted::Floor(spot) => Some(spot),
                    _ => None,
                }),
            };
            if let Some(at) = at {
                let place =
                    Mat4::from_translation(metres(at)) * Mat4::from_scale(Vec3::new(2.0, 1.0, 2.0));
                all.push(Mark {
                    name: "mark.dot".into(),
                    place,
                    tint: Vec3::new(0.85, 0.24, 0.1),
                    fade: 0.8,
                });
            }
        }
        all
    }

    fn lay(&mut self) {
        let unit = self.unit();
        let home = self.household();
        let lot = self.sim.lot(self.lot);
        // People come and go while nothing is built: whoever is shut in is looked for as well.
        let changed = self.troubles.0.as_ref().map(|l| (&l.walls, &l.objects))
            != lot.map(|l| (&l.walls, &l.objects));
        if changed {
            self.troubles = (lot.cloned(), self.sim.troubles(self.lot));
        }
        let troubles: Vec<String> = self
            .troubles
            .1
            .iter()
            .map(|t| words::home_trouble(&self.sim, self.lot, t))
            .collect();
        let hover = self
            .ray()
            .filter(|_| !self.is_on_paper() && self.building.is_none());
        let hover = hover.and_then(|ray| aim::at(&self.sim, self.lot, &self.stage, ray));
        let hover = hover.filter(|hit| !matches!(hit, Hit::Floor(_)));
        let hover = hover.map(|hit| choices::title(&self.sim, self.lot, hit));
        let build = self.building.as_ref().map(|(hand, _)| {
            let household = self.sim.state.households.get(&home);
            let pictures = household.into_iter().flat_map(|h| h.pictures.values());
            let glad = |what: &Build| {
                let glad = words::would_be_glad(&self.sim, what, &self.glad);
                glad.map_or(String::new(), |glad| format!(". {glad}"))
            };
            let says = self.said.as_ref().map(|(what, said)| match said {
                Ok((price, troubles)) => match (troubles.first(), *price) {
                    (Some(trouble), _) => {
                        let trouble = words::home_trouble(&self.sim, self.lot, trouble);
                        (format!("{trouble}{}", glad(what)), false)
                    }
                    (None, 0) => (format!("Costs nothing{}", glad(what)), true),
                    (None, price) if price < 0 => (format!("${} back", -price), true),
                    (None, price) => (format!("${price}{}", glad(what)), true),
                },
                Err(refusal) => (words::upper(&refusal.to_string()), false),
            });
            Building {
                tool: &hand.tool,
                shelf: self.shelf,
                page: self.page,
                whole_room: hand.whole_room,
                says,
                holds: hand.lifted.is_some(),
                pictures: pictures.map(|p| (p.id, p.name.clone())).collect(),
                picture: hand.picture,
            }
        });
        let others = self
            .sim
            .state
            .households
            .iter()
            .filter(|(id, _)| **id != home);
        let shown = Shown {
            sim: &self.sim,
            lot: self.lot,
            home,
            people: self.sim.members(home).map(|(id, _)| id).collect(),
            selected: self.selected,
            menu: self.menu.as_ref().map(|(menu, _)| menu),
            notes: &self.notes,
            build,
            walls: self.walls,
            settings: &self.settings,
            files: self.files,
            purse: self.purse,
            street: self.street,
            life: self.life,
            others: others.map(|(&id, h)| (id, h.name.clone())).collect(),
            help: self.help,
            guide: &self.guide,
            pointer: self.pointer,
            troubles,
            hover,
        };
        self.hud = Hud::lay(&shown, self.frame, unit);
    }

    pub fn draw(&mut self, gpu: &mut Gpu, seconds: f32) -> Result<(), String> {
        self.show(gpu, seconds);
        self.lay();
        if !self.graded {
            self.graded = true;
            gpu.set_grading(light::grading());
        }
        let share = if self.sim.speed() == Speed::Paused {
            0.0
        } else {
            self.due
        };
        let minute = self.sim.minute() as f32 + share * self.sim.speed().steps() as f32 / 10.0;
        let browser = cfg!(target_arch = "wasm32");
        let mut scene = light::scene(
            &self.sim,
            self.lot,
            &self.camera,
            minute,
            browser,
            self.time,
        );
        if let Some(sounds) = &mut self.sounds {
            sounds.pump(self.camera.eye(), self.camera.right());
        }
        if self.bare {
            self.hud.items.clear();
        }
        gpu.render(&mut scene, &self.hud.items)
    }

    /// What the page's checks and the pictures' script look at.
    pub fn state(&self, renderer: &str) -> String {
        let seen = |at: Vec3| {
            let at = self
                .camera
                .project(at, self.frame)
                .unwrap_or(Vec2::splat(-1.0));
            json!([at.x.round(), at.y.round()])
        };
        let home = self.sim.state.households.get(&self.household());
        let people: Vec<_> = self
            .sim
            .members(self.household())
            .map(|(id, p)| {
                let queue: Vec<_> = (p.queue.iter())
                    .map(|task| json!({"what": words::plan(&self.sim, self.lot, &task.what), "told": task.by.is_some()}))
                    .collect();
                json!({
                    "wish": p.wish.map(|w| words::wish(&self.sim, w.what)), "work": p.job.as_ref().map(|job| job.title()),
                    "id": id.0, "name": p.name, "doing": words::doing(&self.sim, p), "queue": queue,
                    "mood": p.mood(), "at": self.stage.whereabouts(id).map(|at| seen(at + Vec3::Y)),
                })
            })
            .collect();
        let lot = self.sim.lot(self.lot);
        let objects: Vec<_> = (lot.into_iter())
            .flat_map(|lot| lot.furniture(self.sim.catalogue()))
            .map(|(id, o, kind)| {
                let up = kind.shape.height as f32 / 2000.0;
                json!({"id": id.0, "kind": kind.key.as_str(), "at": seen(metres(o.middle(kind)) + Vec3::Y * up)})
            })
            .collect();
        let zones: Vec<_> = (self.hud.zones.iter())
            .map(|z| {
                let middle = z.at + z.size / 2.0;
                json!({"press": format!("{:?}", z.press), "at": [middle.x.round(), middle.y.round()]})
            })
            .collect();
        let menu = self.menu.as_ref();
        json!({
            "renderer": renderer,
            "stocked": self.stage.models.is_stocked(),
            "day": self.sim.day(),
            "minute": self.sim.minute(),
            "step": self.sim.state.step,
            // Another one in every frame, whatever stands still in it.
            "seconds": self.time,
            "speed": format!("{:?}", self.sim.speed()),
            "money": home.map(|h| h.money),
            "pictures": home.map(|h| h.pictures.len()),
            "homes": self.sim.state.lots.len(),
            "building": self.building.is_some(),
            "help": self.help,
            "lesson": self.guide.shows().map(|lesson| lesson.words().0),
            "begins": self.guide.begins().map(BTreeSet::len),
            "purse": self.purse,
            "street": self.street,
            "at": lot.map(|lot| lot.name.clone()),
            "guests": self.sim.guests(self.lot).map(|(_, p)| p.name.clone()).collect::<Vec<_>>(),
            "neighbours": self.neighbours(),
            "evening": home.and_then(|h| h.held.as_ref()).map(|held| words::evening(&self.sim, held)),
            "says": self.said.as_ref().map(|(_, said)| format!("{said:?}")),
            "walls": lot.map(|l| l.walls.len()),
            "selected": self.selected.map(|id| id.0),
            "menu": menu.map(|(menu, _)| menu.choices.iter().map(|c| c.words.clone()).collect::<Vec<_>>()),
            "about": menu.map(|(menu, _)| std::iter::once(&menu.title).chain(menu.choices.iter().map(|c| &c.note)).collect::<Vec<_>>()),
            "notes": self.notes.iter().map(|n| n.words.clone()).collect::<Vec<_>>(),
            "troubles": self.troubles.1.iter().map(|t| words::home_trouble(&self.sim, self.lot, t)).collect::<Vec<_>>(),
            "people": people,
            "objects": objects,
            "zones": zones,
            "tiles": self.tiles(),
        })
        .to_string()
    }

    fn neighbours(&self) -> Vec<serde_json::Value> {
        let ours = self.household();
        let others = self.sim.state.households.iter();
        let others = others.filter(|(id, _)| **id != ours);
        let others = others.map(|(&id, home)| {
            let people = self.sim.members(id).map(|(_, p)| {
                let liked = self.selected.map(|me| p.liking(me));
                json!({"name": p.name, "doing": words::doing(&self.sim, p), "likes": liked})
            });
            let people: Vec<_> = people.collect();
            json!({"id": id.0, "name": home.name, "money": home.money, "people": people})
        });
        others.collect()
    }

    /// Where the corners of the lot's grid are seen, row by row.
    fn tiles(&self) -> serde_json::Value {
        let size = self.sim.lot(self.lot).map_or((0, 0), |lot| lot.size);
        let row = |y: i16| {
            let corner = |x: i16| {
                let at = self
                    .camera
                    .project(Vec3::new(f32::from(x), 0.0, f32::from(y)), self.frame);
                let at = at.unwrap_or(Vec2::splat(-1.0));
                json!([at.x.round(), at.y.round()])
            };
            (0..=size.0).map(corner).collect::<Vec<_>>()
        };
        json!((0..=size.1).map(row).collect::<Vec<_>>())
    }

    // ---- for pictures ----

    #[cfg(not(target_arch = "wasm32"))]
    pub fn pose(&mut self, focus: Vec2, distance: f32, yaw: f32, pitch: f32) {
        self.camera.set(focus, distance, yaw, pitch);
    }

    /// The pixel at which a point of the lot is seen.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn pixel(&self, at: Vec3) -> Option<Vec2> {
        self.camera.project(at, self.frame)
    }

    /// Selects somebody by name.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn select_named(&mut self, name: &str) {
        let found = self
            .sim
            .state
            .people
            .iter()
            .find(|(_, p)| p.name.eq_ignore_ascii_case(name));
        self.selected = found.map(|(&id, _)| id);
    }

    /// Tells the selected person to do what goes by these words, with whatever offers it first.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn tell_in_words(&mut self, words: &str) -> Result<(), String> {
        let objects: Vec<_> = (self.sim.lot(self.lot).into_iter())
            .flat_map(|lot| lot.objects.keys().copied())
            .collect();
        let what = objects.iter().find_map(|&id| {
            let all = choices::choices(
                &self.sim,
                self.lot,
                self.household(),
                self.selected,
                Hit::Object(id),
            );
            all.into_iter().find_map(|(name, _, deed)| match deed {
                choices::Deed::Tell(what) if name == words => Some(what),
                _ => None,
            })
        });
        let (Some(person), Some(what)) = (self.selected, what) else {
            return Err(format!("nobody can be told to {words:?}"));
        };
        self.command(Command::Order { person, what });
        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub const fn selected(&self) -> Option<PersonId> {
        self.selected
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_bare(&mut self, bare: bool) {
        self.bare = bare;
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_walls(&mut self, walls: Walls) {
        self.walls = walls;
    }
}

fn note(words: String, bad: bool) -> Note {
    Note {
        words,
        bad,
        left: 6.0,
    }
}
