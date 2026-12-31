//! The interface: slips of paper round the picture of the house. It is laid out anew every frame
//! and remembers nothing; what a press means is a [`Press`].

use crate::controls;
use crate::guide::{Guide, Lesson, Start};
use crate::settings::{Setting, Settings};
use crate::stage::{Walls, linear};
use crate::ui::{self, CAP_HEIGHT, Item};
use crate::words;
use household_sim::catalogue::{Key, Need, Skill};
use household_sim::circle::Rule;
use household_sim::family::CHILDHOOD;
use household_sim::home::{HouseholdId, LotId, ObjectId};
use household_sim::pass::Terms;
use household_sim::person::{LOW, Person, PersonId};
use household_sim::picture::PictureId;
use household_sim::purse::{Fare, GRACE, days_to_bills};
use household_sim::street::{ENOUGH, Welcome};
use household_sim::world::{Speed, World};
use render_engine::glam::{Vec2, Vec4};

/// What a player means by pressing somewhere.
#[derive(Clone, Debug, PartialEq)]
pub enum Press {
    Person(PersonId),
    Cancel(PersonId, u32),
    /// To another place in the queue.
    Shift(PersonId, u32, u8),
    Speed(Speed),
    Build,
    Walls,
    Choose(usize),
    CloseMenu,
    Tool(Tool),
    Shelf(Shelf),
    Page(i32),
    WholeRoom,
    Turn,
    Sell,
    BringPicture,
    Picture(PictureId),
    Files,
    /// The household's book.
    Purse,
    /// The other homes of the street.
    Street,
    /// Shows a home, the player's own or another.
    LookIn(HouseholdId),
    /// Who of a household could be asked over.
    AskOver(HouseholdId),
    /// The selected one goes there, or comes home from there.
    GoOver(HouseholdId),
    Door(Welcome),
    /// Takes what a neighbour offers, or does not.
    Answer(ObjectId, bool),
    CallBack(ObjectId),
    /// Somebody does not go where they said they would.
    Decline(PersonId),
    Fare(Fare),
    /// How somebody's life goes, or their day.
    Life(bool),
    /// What can be changed about somebody's work.
    Work(PersonId),
    /// What they could join or leave.
    Circles(PersonId),
    /// Whether something is expected of everybody at home.
    Rule(Rule, bool),
    KeepHome,
    OpenHome,
    StartAnew,
    /// To another household's home.
    Visit(HouseholdId),
    Help,
    /// The tutorial from the start, or everything at once.
    Teach(bool),
    /// Puts away what the tutorial shows.
    Learnt,
    Step(Setting, i64),
}

/// What is in the player's hand while they build.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Tool {
    /// Takes furniture up to put it elsewhere.
    #[default]
    Hand,
    Wall,
    /// Takes walls away.
    Breach,
    Opening(Key),
    /// Closes a door or window again.
    Brick,
    Paint(Key),
    Floor(Key),
    /// Takes a floor up.
    Bare,
    Piece(Key),
}

/// What of the catalogue is laid out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shelf {
    #[default]
    Walls,
    Paint,
    Floors,
    /// A group of furniture, by its number in [`groups`].
    Group(usize),
}

/// A choice at the pointer.
#[derive(Clone, Debug)]
pub struct Choice {
    pub words: String,
    pub note: String,
}

/// A slip with choices.
pub struct Menu {
    pub at: Vec2,
    pub title: String,
    pub choices: Vec<Choice>,
}

/// What a player is told for a moment.
pub struct Note {
    pub words: String,
    pub bad: bool,
    /// Seconds it stays.
    pub left: f32,
}

/// Everything the interface shows.
pub struct Shown<'a> {
    pub sim: &'a World,
    pub lot: LotId,
    pub home: HouseholdId,
    pub people: Vec<PersonId>,
    pub selected: Option<PersonId>,
    pub menu: Option<&'a Menu>,
    pub notes: &'a [Note],
    pub build: Option<Building<'a>>,
    pub walls: Walls,
    pub settings: &'a Settings,
    pub files: bool,
    pub purse: bool,
    pub street: bool,
    pub life: bool,
    /// The other homes there are to go to.
    pub others: Vec<(HouseholdId, String)>,
    pub help: bool,
    pub guide: &'a Guide,
    pub pointer: Option<Vec2>,
    pub troubles: Vec<String>,
    /// What stands under the pointer.
    pub hover: Option<String>,
}

pub struct Building<'a> {
    pub tool: &'a Tool,
    pub shelf: Shelf,
    pub page: usize,
    pub whole_room: bool,
    /// What the change under the pointer costs, or why it cannot be.
    pub says: Option<(String, bool)>,
    pub holds: bool,
    pub pictures: Vec<(PictureId, String)>,
    pub picture: Option<PictureId>,
}

/// Somewhere to press.
#[derive(Clone, Debug)]
pub struct Zone {
    pub at: Vec2,
    pub size: Vec2,
    pub press: Press,
}

impl Zone {
    pub fn holds(&self, point: Vec2) -> bool {
        let by = point - self.at;
        by.cmpge(Vec2::ZERO).all() && by.cmplt(self.size).all()
    }
}

/// The interface of a frame.
#[derive(Default)]
pub struct Hud {
    pub items: Vec<Item>,
    pub zones: Vec<Zone>,
    /// What lies over the house without being a button.
    pub sheets: Vec<(Vec2, Vec2)>,
    unit: f32,
    pointer: Option<Vec2>,
}

fn ink(alpha: f32) -> Vec4 {
    linear([58, 42, 36]).extend(alpha)
}
fn paper(alpha: f32) -> Vec4 {
    linear([250, 243, 230]).extend(alpha)
}
fn clay() -> Vec4 {
    linear([190, 88, 56]).extend(1.0)
}
fn moss() -> Vec4 {
    linear([92, 128, 84]).extend(1.0)
}
fn straw() -> Vec4 {
    linear([216, 162, 74]).extend(1.0)
}

/// The colour of how well something stands (percent).
fn standing(percent: i32) -> Vec4 {
    let share = (percent as f32 / 100.0).clamp(0.0, 1.0);
    if share < 0.5 {
        clay().lerp(straw(), share * 2.0)
    } else {
        straw().lerp(moss(), share * 2.0 - 1.0)
    }
}

/// The others somebody's life is about: those of the household, and relatives elsewhere.
fn around<'a>(
    shown: &'a Shown,
    id: PersonId,
    person: &'a Person,
) -> impl Iterator<Item = PersonId> + 'a {
    let here = shown.people.iter().filter(move |other| **other != id);
    let there = person.kin.keys().filter(|kin| !shown.people.contains(kin));
    here.chain(there).copied()
}

/// The skills somebody has any of.
fn known(person: &Person) -> impl Iterator<Item = Skill> + '_ {
    let all = Skill::ALL.into_iter();
    all.filter(|skill| person.skill(*skill) > 0)
}

/// The groups of furniture, in the catalogue's order.
pub fn groups(sim: &World) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for name in [
        "Kitchen",
        "Living",
        "Bedroom",
        "Bathroom",
        "Lamps",
        "Decoration",
        "Your own",
    ] {
        let known = sim
            .catalogue()
            .kinds
            .values()
            .any(|kind| kind.group == name);
        if known {
            all.push(name.into());
        }
    }
    let others = sim.catalogue().kinds.values().map(|kind| &kind.group);
    for group in others {
        if group != "Openings" && !all.contains(group) {
            all.push(group.clone());
        }
    }
    all
}

/// How far down an unfolded slip what is on its tabs begins.
const TABS: f32 = 36.0;
/// The line that says when their next day is.
const FEAST: f32 = 21.0;

/// Pieces on a page of the catalogue.
const PAGE: usize = 8;

impl Hud {
    /// Lays everything out for a frame of `frame` pixels; `unit` is the size of a layout pixel.
    pub fn lay(shown: &Shown, frame: Vec2, unit: f32) -> Self {
        let mut hud = Self {
            unit,
            pointer: shown.pointer,
            ..Self::default()
        };
        let size = frame / unit;
        hud.day(shown, size);
        if let Some(build) = &shown.build {
            hud.build(shown, build, size);
        } else {
            hud.people(shown, size);
        }
        hud.elsewhere(shown, size);
        hud.corner(shown, size);
        hud.troubles(shown, size);
        hud.notes(shown, size);
        if let (Some(words), Some(at), None) = (&shown.hover, shown.pointer, shown.menu) {
            let at = at / unit + Vec2::new(16.0, 18.0);
            let wide = ui::advance(words, 14.0) + 16.0;
            hud.slip(
                Vec2::new(at.x.min(size.x - wide - 6.0), at.y),
                Vec2::new(wide, 24.0),
                0.92,
                6.0,
            );
            hud.text(
                words,
                Vec2::new(at.x.min(size.x - wide - 6.0) + 8.0, at.y + 17.0),
                14.0,
                ink(1.0),
            );
        }
        if shown.purse && shown.build.is_none() {
            hud.purse(shown, size);
        }
        if shown.street && shown.build.is_none() {
            hud.street(shown, size);
        }
        if shown.files {
            hud.files(shown, size);
        } else if shown.build.is_none() {
            hud.guide(shown, size);
        }
        // A panel may have opened it, and must not hide it.
        if let Some(menu) = shown.menu {
            hud.menu(menu, size);
        }
        if shown.help {
            hud.help(shown.guide, size);
        }
        hud
    }

    pub fn press_at(&self, at: Vec2) -> Option<Press> {
        let zone = self.zones.iter().rev().find(|zone| zone.holds(at));
        zone.map(|zone| zone.press.clone())
    }

    /// Whether the pointer is over the interface and not over the house.
    pub fn covers(&self, at: Vec2) -> bool {
        let over = |&(from, size): &(Vec2, Vec2)| {
            let by = at - from;
            by.cmpge(Vec2::ZERO).all() && by.cmplt(size).all()
        };
        self.sheets.iter().any(over) || self.zones.iter().any(|zone| zone.holds(at))
    }

    // ---- parts ----

    fn rect(&mut self, at: Vec2, size: Vec2, radius: f32, color: Vec4) {
        let u = self.unit;
        self.items.push(Item::Rect {
            position: (at * u).round(),
            size: (size * u).round().max(Vec2::ONE),
            radius: radius * u,
            color,
        });
    }

    fn slip(&mut self, at: Vec2, size: Vec2, alpha: f32, radius: f32) {
        self.rect(at + Vec2::new(0.0, 2.0), size, radius, ink(0.16));
        self.rect(at, size, radius, paper(alpha));
        self.sheets.push((at * self.unit, size * self.unit));
    }

    fn text(&mut self, words: &str, pen: Vec2, size: f32, color: Vec4) {
        let u = self.unit;
        self.items
            .extend(ui::glyphs(words, pen * u, (size * u).round(), color));
    }

    /// Words cut to a width, with dots for what is left out.
    fn fitted(&mut self, words: &str, pen: Vec2, size: f32, wide: f32, color: Vec4) {
        if ui::advance(words, size) <= wide {
            self.text(words, pen, size, color);
            return;
        }
        let mut short = words.to_owned();
        while !short.is_empty() && ui::advance(&short, size) + ui::advance("…", size) > wide {
            short.pop();
        }
        self.text(&format!("{}…", short.trim_end()), pen, size, color);
    }

    fn centred(&mut self, words: &str, at: Vec2, size: Vec2, height: f32, color: Vec4) {
        let wide = ui::advance(words, height);
        let pen = at + Vec2::new((size.x - wide) / 2.0, (size.y + height * CAP_HEIGHT) / 2.0);
        self.text(words, pen, height, color);
    }

    fn zone(&mut self, at: Vec2, size: Vec2, press: Press) -> bool {
        let zone = Zone {
            at: at * self.unit,
            size: size * self.unit,
            press,
        };
        let over = self.pointer.is_some_and(|point| zone.holds(point));
        self.zones.push(zone);
        over
    }

    fn button(&mut self, words: &str, at: Vec2, size: Vec2, on: bool, press: Press) {
        let over = self.zone(at, size, press);
        let (ground, colour) = match (on, over) {
            (true, _) => (clay(), paper(1.0)),
            (false, true) => (ink(0.16), ink(1.0)),
            (false, false) => (ink(0.07), ink(1.0)),
        };
        self.rect(at, size, 6.0, ground);
        self.centred(words, at, size, 14.0, colour);
    }

    fn bar(&mut self, at: Vec2, size: Vec2, percent: i32) {
        self.rect(at, size, size.y / 2.0, ink(0.13));
        let wide = (size.x * percent as f32 / 100.0).max(size.y);
        self.rect(at, Vec2::new(wide, size.y), size.y / 2.0, standing(percent));
    }

    // ---- the day ----

    /// The day as a ribbon with the sun on it, the money and how fast time passes.
    fn day(&mut self, shown: &Shown, size: Vec2) {
        let sim = shown.sim;
        let wide = 520.0_f32.min(size.x - 20.0);
        let at = Vec2::new((size.x - wide) / 2.0, 10.0);
        self.slip(at, Vec2::new(wide, 56.0), 0.94, 10.0);
        let minute = sim.minute();
        let day = words::DAYS[(sim.day() % 7) as usize];
        self.text(
            &words::clock(minute),
            at + Vec2::new(14.0, 24.0),
            20.0,
            ink(1.0),
        );
        self.text(day, at + Vec2::new(72.0, 24.0), 15.0, ink(0.75));
        let home = sim.state.households.get(&shown.home);
        if let Some(home) = home {
            let words = if home.owed > 0 {
                format!("${}  owes ${}", home.money, home.owed)
            } else {
                format!("${}", home.money)
            };
            let colour = if home.owed > 0 { clay() } else { moss() };
            let from = at + Vec2::new(158.0, 6.0);
            if shown.guide.knows(Lesson::Purse) {
                let over = self.zone(from, Vec2::new(162.0, 28.0), Press::Purse);
                self.rect(
                    from,
                    Vec2::new(162.0, 28.0),
                    6.0,
                    ink(if over { 0.14 } else { 0.05 }),
                );
            }
            self.text(&words, at + Vec2::new(166.0, 25.0), 17.0, colour);
            let long = ui::advance(&words, 17.0);
            if home.owed == 0 && long < 80.0 {
                let bills = sim.weekly_bills(shown.home);
                let short = home.money < bills;
                let words = match days_to_bills(sim.state.step) {
                    0 => format!("-{bills} today"),
                    days => format!("-{bills} in {days} d"),
                };
                self.fitted(
                    &words,
                    at + Vec2::new(174.0 + long, 24.0),
                    13.0,
                    142.0 - long,
                    if short { clay() } else { ink(0.6) },
                );
            }
        }
        let asked = sim.speed();
        let names = [
            (Speed::Paused, "Pause"),
            (Speed::Normal, "x1"),
            (Speed::Fast, "x3"),
            (Speed::Faster, "x10"),
        ];
        let mut x = at.x + wide - 10.0 - 58.0 - 3.0 * 40.0;
        for (speed, name) in names {
            let size = Vec2::new(if speed == Speed::Paused { 54.0 } else { 36.0 }, 24.0);
            self.button(
                name,
                Vec2::new(x, at.y + 8.0),
                size,
                asked == speed,
                Press::Speed(speed),
            );
            x += size.x + 4.0;
        }
        // Night, day, night.
        let (from, long) = (at + Vec2::new(14.0, 40.0), wide - 28.0);
        self.rect(
            from,
            Vec2::new(long, 6.0),
            3.0,
            linear([70, 78, 122]).extend(1.0),
        );
        let (rise, set) = (6.0 / 24.0 * long, 19.5 / 24.0 * long);
        self.rect(
            from + Vec2::new(rise, 0.0),
            Vec2::new(set - rise, 6.0),
            3.0,
            straw(),
        );
        if let Some(job) = shown.selected.and_then(|id| sim.person(id)?.job.clone())
            && job.days[(sim.day() % 7) as usize]
        {
            let share = |minute: u16| f32::from(minute) / 1440.0 * long;
            let wide = share(job.leaves()) - share(job.from);
            self.rect(
                from + Vec2::new(share(job.from), 8.0),
                Vec2::new(wide, 3.0),
                1.5,
                clay(),
            );
        }
        let now = minute as f32 / 1440.0 * long;
        self.rect(
            from + Vec2::new(now - 6.0, -3.0),
            Vec2::splat(12.0),
            6.0,
            paper(1.0),
        );
        self.rect(
            from + Vec2::new(now - 4.0, -1.0),
            Vec2::splat(8.0),
            4.0,
            clay(),
        );
    }

    // ---- people ----

    /// A slip for everybody, down the left side: always what they do, why, what next and what
    /// troubles them. The selected one's is unfolded.
    fn people(&mut self, shown: &Shown, size: Vec2) {
        let mut y = 10.0;
        for &id in &shown.people {
            let Some(person) = shown.sim.person(id) else {
                continue;
            };
            let open = shown.selected == Some(id);
            y += self.card(shown, id, person, Vec2::new(10.0, y), open, size) + 8.0;
        }
    }

    fn card(
        &mut self,
        shown: &Shown,
        id: PersonId,
        person: &Person,
        at: Vec2,
        open: bool,
        size: Vec2,
    ) -> f32 {
        let sim = shown.sim;
        let wide = 286.0_f32.min(size.x * 0.46);
        // In a large household the others fold up to make room for the one who is looked at.
        let folded = !open && shown.selected.is_some() && shown.people.len() > 3;
        let trouble = words::trouble(sim, person);
        let base = match trouble {
            _ if folded => 50.0,
            Some(_) => 101.0,
            None => 83.0,
        };
        let rest = if open {
            self.unfolded(shown, id, person)
        } else {
            0.0
        };
        let tall = base + rest;
        self.slip(at, Vec2::new(wide, tall), 0.94, 10.0);
        let mood = person.mood();
        // The mood is the slip's edge.
        self.rect(
            at + Vec2::new(5.0, 8.0),
            Vec2::new(4.0, tall - 16.0),
            2.0,
            standing(mood),
        );
        self.zone(at, Vec2::new(wide, base), Press::Person(id));
        let pen = at + Vec2::new(18.0, 0.0);
        let room = wide - 30.0;
        self.text(
            &person.name,
            pen + Vec2::new(0.0, 22.0),
            18.0,
            if open { clay() } else { ink(1.0) },
        );
        let feels = words::mood(mood);
        let long = ui::advance(feels, 13.0);
        self.text(feels, pen + Vec2::new(room - long, 21.0), 13.0, ink(0.6));
        let doing = words::doing(sim, person);
        self.fitted(&doing, pen + Vec2::new(0.0, 40.0), 15.0, room, ink(1.0));
        if folded {
            if trouble.is_some() {
                let at = at + Vec2::new(18.0 + ui::advance(&person.name, 18.0) + 8.0, 13.0);
                self.rect(at, Vec2::splat(6.0), 3.0, clay());
            }
            return tall;
        }
        let reason = person.queue.first().map_or("", words::why);
        let next = person.queue.get(1).zip(person.lot());
        let next = next.map(|(task, lot)| format!("then {}", words::plan(sim, lot, &task.what)));
        let asked = person.asked.map(|asked| {
            let when = words::moment_of(sim, asked.at);
            format!("{when} at {}", words::household(sim, asked.host))
        });
        let line = match (reason, next.or(asked)) {
            ("", None) => String::new(),
            (why, None) => format!("{why}; then whatever comes"),
            (why, Some(next)) => format!("{why}; {next}"),
        };
        self.fitted(&line, pen + Vec2::new(0.0, 57.0), 13.0, room, ink(0.66));
        let wish = person.wish.filter(|_| shown.guide.knows(Lesson::Life));
        if let Some(wished) = wish {
            let words = format!("Wants {}", words::wish(sim, wished.what));
            self.fitted(
                &words,
                pen + Vec2::new(0.0, 74.0),
                13.0,
                room - 58.0,
                ink(0.8),
            );
            let (has, of) = sim.progress(id, person, &wished);
            self.bar(
                pen + Vec2::new(room - 50.0, 66.0),
                Vec2::new(50.0, 7.0),
                (has * 100 / of.max(1)).clamp(0, 100),
            );
        }
        if let Some(trouble) = trouble {
            self.rect(at + Vec2::new(16.0, 82.0), Vec2::new(6.0, 6.0), 3.0, clay());
            self.fitted(
                &trouble,
                pen + Vec2::new(10.0, 92.0),
                13.0,
                room - 10.0,
                clay(),
            );
        }
        if open {
            self.unfold(shown, id, person, at + Vec2::new(18.0, base), room);
        }
        tall
    }

    /// How much more an unfolded slip takes.
    fn unfolded(&self, shown: &Shown, id: PersonId, person: &Person) -> f32 {
        let others = around(shown, id, person).count() as f32;
        if shown.life {
            let works = person.job.as_ref().is_some_and(|job| !job.is_school());
            let work = if works { 63.0 } else { 0.0 };
            let knows = shown.guide.knows(Lesson::Feasts);
            let feast = if knows { FEAST } else { 0.0 };
            return TABS
                + 21.0
                + 24.0
                + work
                + 6.0
                + feast
                + known(person).count() as f32 * 17.0
                + 24.0
                + person.circles.len() as f32 * 17.0
                + others * 31.0
                + person.met.len().min(3) as f32 * 17.0
                + 12.0;
        }
        let feels = f32::from(u8::from(!person.felt.is_empty()));
        TABS + 8.0 * 17.0 + 26.0 + feels * 17.0 + 22.0 + person.queue.len() as f32 * 24.0 + 10.0
    }

    fn unfold(&mut self, shown: &Shown, id: PersonId, person: &Person, at: Vec2, room: f32) {
        let sim = shown.sim;
        let mut y = at.y + 4.0;
        self.rect(Vec2::new(at.x, y), Vec2::new(room, 1.0), 0.0, ink(0.15));
        y += 6.0;
        let half = Vec2::new(room / 2.0 - 3.0, 20.0);
        for (i, (name, life)) in [("The day", false), ("Their life", true)]
            .into_iter()
            .enumerate()
        {
            if life && !shown.guide.knows(Lesson::Life) {
                break;
            }
            let at = Vec2::new(at.x + i as f32 * (half.x + 6.0), y);
            self.button(name, at, half, shown.life == life, Press::Life(life));
        }
        y = at.y + TABS - 2.0;
        if shown.life {
            self.life(shown, id, person, Vec2::new(at.x, y), room);
            return;
        }
        let needs = Need::ALL.map(|need| (words::need(need), person.needs.of(need)));
        // It is no need of the hour, but as grave as hunger in the long run.
        let belongs = ("Belonging", i32::from(person.belongs));
        for (name, has) in needs.into_iter().chain([belongs]) {
            let colour = if has < LOW { clay() } else { ink(0.8) };
            self.text(name, Vec2::new(at.x, y + 10.0), 13.0, colour);
            self.bar(
                Vec2::new(at.x + 72.0, y + 2.0),
                Vec2::new(room - 72.0, 8.0),
                has,
            );
            y += 17.0;
        }
        let traits: Vec<&str> = person
            .traits
            .iter()
            .map(|one| words::trait_name(*one))
            .collect();
        let mut line = words::upper(&traits.join(", "));
        if let Some(job) = &person.job {
            let hours = format!("{}–{}", job.from / 60, job.leaves() / 60);
            line = format!("{line}. {}, {hours}", job.title());
        }
        self.fitted(&line, Vec2::new(at.x, y + 14.0), 13.0, room, ink(0.8));
        y += 24.0;
        let feels = words::feels(person);
        if !feels.is_empty() {
            let line: Vec<&str> = feels.iter().take(3).map(|(words, _)| *words).collect();
            let colour = if feels[0].1 { moss() } else { clay() };
            self.fitted(
                &words::upper(&line.join(", ")),
                Vec2::new(at.x, y + 8.0),
                13.0,
                room,
                colour,
            );
            y += 17.0;
        }
        self.text("What comes", Vec2::new(at.x, y + 14.0), 13.0, ink(0.55));
        y += 22.0;
        let last = person.queue.len().saturating_sub(1);
        for (i, task) in person.queue.iter().enumerate() {
            let line = Vec2::new(at.x, y);
            self.rect(
                line,
                Vec2::new(room, 21.0),
                5.0,
                if i == 0 {
                    straw().with_w(0.35)
                } else {
                    ink(0.06)
                },
            );
            let words = person
                .lot()
                .map_or("work".into(), |lot| words::plan(sim, lot, &task.what));
            let colour = if task.by.is_some() {
                ink(1.0)
            } else {
                ink(0.62)
            };
            self.fitted(
                &words::upper(&words),
                line + Vec2::new(7.0, 15.0),
                13.0,
                room - 84.0,
                colour,
            );
            let button = Vec2::new(22.0, 17.0);
            let mut x = at.x + room - 24.0;
            self.button(
                "×",
                Vec2::new(x, y + 2.0),
                button,
                false,
                Press::Cancel(id, task.id),
            );
            if i < last {
                x -= 25.0;
                let later = Press::Shift(id, task.id, i as u8 + 1);
                self.button("v", Vec2::new(x, y + 2.0), button, false, later);
            }
            if i > 0 {
                let x = at.x + room - 74.0;
                let sooner = Press::Shift(id, task.id, i as u8 - 1);
                self.button("^", Vec2::new(x, y + 2.0), button, false, sooner);
            }
            y += 24.0;
        }
    }

    /// How somebody's life goes: what their wish needs, their work, what they can do, how they
    /// get on with whom and why, and what they have got.
    fn life(&mut self, shown: &Shown, id: PersonId, person: &Person, at: Vec2, room: f32) {
        let sim = shown.sim;
        let mut y = at.y;
        let line = |hud: &mut Self, words: &str, y: f32, wide: f32, colour: Vec4| {
            hud.fitted(words, Vec2::new(at.x, y + 12.0), 13.0, wide, colour);
        };
        let needs = format!("Needs {}", words::wish_needs(sim, id, person));
        line(self, &needs, y, room, ink(0.8));
        y += 21.0;
        let left = CHILDHOOD.saturating_sub(person.age.unwrap_or(CHILDHOOD));
        let title = match &person.job {
            Some(job) if job.is_school() => format!("{}, grown up in {left} days", job.title()),
            job => job.as_ref().map_or("No work", |job| job.title()).into(),
        };
        let wide = if person.is_child() { room } else { room - 66.0 };
        line(self, &title, y + 2.0, wide, ink(1.0));
        let size = Vec2::new(60.0, 20.0);
        let place = Vec2::new(at.x + room - 60.0, y);
        if !person.is_child() && shown.guide.knows(Lesson::Work) {
            self.button("Work…", place, size, false, Press::Work(id));
        }
        y += 24.0;
        if let Some(job) = person.job.as_ref().filter(|job| !job.is_school()) {
            line(self, "Standing", y, 70.0, ink(0.8));
            self.bar(
                Vec2::new(at.x + 72.0, y + 4.0),
                Vec2::new(room - 72.0, 8.0),
                i32::from(job.standing),
            );
            let sum: i32 = job.marks.iter().map(|&(_, by)| i32::from(by)).sum();
            let colour = if sum < 0 { clay() } else { moss() };
            line(self, &words::marks(&job.marks), y + 17.0, room, colour);
            let next = match job.next() {
                None => "There is no step above this one".to_owned(),
                Some((skill, asks)) => {
                    let title = job.line.titles()[usize::from(job.grade) + 1].to_lowercase();
                    let short = skill.filter(|&skill| person.skill(skill) < asks);
                    match short {
                        Some(skill) => {
                            let skill = words::skill(skill).to_lowercase();
                            format!("For {title}: {skill} {asks}")
                        }
                        None => format!("Good days lead to {title}"),
                    }
                }
            };
            line(self, &next, y + 34.0, room, ink(0.66));
            // The usual gap between lines, and a wider one after the last.
            y += 63.0;
        }
        self.rect(
            Vec2::new(at.x, y - 3.0),
            Vec2::new(room, 1.0),
            0.0,
            ink(0.15),
        );
        y += 6.0;
        if shown.guide.knows(Lesson::Feasts) {
            let day = words::upper(&words::next_feast(sim, person));
            line(self, &day, y, room, ink(0.8));
            y += FEAST;
        }
        let home = sim.standing_with_family(id, person);
        let words = home.map_or("Lives alone".into(), |standing| {
            format!("Family: {}", words::standing(standing))
        });
        line(self, &words, y + 2.0, room - 72.0, ink(1.0));
        let place = Vec2::new(at.x + room - 66.0, y);
        let size = Vec2::new(66.0, 20.0);
        if shown.guide.knows(Lesson::Circles) {
            self.button("Circles…", place, size, false, Press::Circles(id));
        }
        y += 24.0;
        for &circle in &person.circles {
            let standing = sim.standing(id, circle);
            let words = format!(
                "{}: {}",
                words::circle(circle),
                standing.map_or("new there", words::standing)
            );
            let colour = if standing.is_some_and(|it| it < 0) {
                clay()
            } else {
                ink(0.8)
            };
            line(self, &words, y, room, colour);
            y += 17.0;
        }
        for skill in known(person) {
            let level = person.skill(skill);
            line(self, words::skill(skill), y, 70.0, ink(0.8));
            self.bar(
                Vec2::new(at.x + 72.0, y + 4.0),
                Vec2::new(room - 100.0, 8.0),
                level,
            );
            let long = ui::advance(&level.to_string(), 13.0);
            self.text(
                &level.to_string(),
                Vec2::new(at.x + room - long, y + 12.0),
                13.0,
                ink(0.7),
            );
            y += 17.0;
        }
        for other in around(shown, id, person) {
            let name = sim.person(other).map_or("", |p| &p.name);
            let words = format!(
                "{} {name}",
                words::upper(words::relation(sim, person, other))
            );
            line(self, &words, y, room - 74.0, ink(0.8));
            // From cross on the left to close on the right.
            let from = Vec2::new(at.x + room - 66.0, y + 6.0);
            self.rect(from, Vec2::new(66.0, 5.0), 2.5, ink(0.13));
            let share = (person.liking(other) + 100) as f32 / 200.0;
            self.rect(
                from + Vec2::new(share * 58.0, -1.5),
                Vec2::splat(8.0),
                4.0,
                standing((share * 100.0) as i32),
            );
            let over = words::past(person, other, words::tie(sim, person, other));
            self.fitted(
                &format!("{name}: {over}"),
                Vec2::new(at.x + 8.0, y + 26.0),
                12.0,
                room - 8.0,
                ink(0.6),
            );
            y += 31.0;
        }
        for met in person.met.iter().rev().take(3) {
            let words = format!("Got: {}", words::wish(sim, met.what));
            line(self, &words, y, room, moss());
            y += 17.0;
        }
    }

    /// The household's book: what a week brings and costs, what is eaten, and what everybody
    /// wants.
    fn purse(&mut self, shown: &Shown, size: Vec2) {
        let sim = shown.sim;
        let Some(home) = sim.state.households.get(&shown.home) else {
            return;
        };
        let wide = 400.0_f32.min(size.x - 20.0);
        let tall = 307.0 + shown.people.len() as f32 * 19.0;
        let at = Vec2::new((size.x - wide) / 2.0, 74.0);
        self.slip(at, Vec2::new(wide, tall), 0.97, 10.0);
        let pen = at + Vec2::new(14.0, 0.0);
        let room = wide - 28.0;
        self.text(&home.name, pen + Vec2::new(0.0, 24.0), 17.0, clay());
        self.button(
            "×",
            at + Vec2::new(wide - 30.0, 8.0),
            Vec2::new(20.0, 18.0),
            false,
            Press::Purse,
        );
        let (wages, bills) = (sim.weekly_wages(shown.home), sim.weekly_bills(shown.home));
        let line =
            format!("A week's wages ${wages}, its bills ${bills} on Sunday, and what is eaten");
        self.fitted(&line, pen + Vec2::new(0.0, 45.0), 13.0, room, ink(0.8));
        let line = match home.since {
            Some(since) => {
                let left = (since + GRACE).saturating_sub(sim.day() as u32);
                if left == 0 {
                    format!("${} owed: a piece is taken every day", home.owed)
                } else {
                    format!(
                        "${} owed: in {left} days pieces are taken for it",
                        home.owed
                    )
                }
            }
            None if sim.fare(shown.home) != home.fare => {
                "With so little in the purse there is only plain food".into()
            }
            None if home.coming.is_some() => {
                let days = home.coming.map_or(0, |coming| coming.days);
                format!("A child comes in {days} days, and will need a bed")
            }
            None => "The more stands in the house, the higher the bills".into(),
        };
        let colour = if home.since.is_some() {
            clay()
        } else {
            ink(0.6)
        };
        self.fitted(&line, pen + Vec2::new(0.0, 62.0), 13.0, room, colour);
        let column = |i: usize| pen.x + 88.0 + i as f32 * (room - 88.0) / 5.0;
        for (i, name) in ["Wages", "Sales", "Food", "Bills", "Left"]
            .into_iter()
            .enumerate()
        {
            self.text(name, Vec2::new(column(i), at.y + 86.0), 12.0, ink(0.55));
        }
        for (row, (name, week)) in [("This week", home.weeks[0]), ("Last week", home.weeks[1])]
            .into_iter()
            .enumerate()
        {
            let y = at.y + 104.0 + row as f32 * 18.0;
            self.text(name, Vec2::new(pen.x, y), 13.0, ink(0.8));
            let left = week.left();
            let all = [week.wages, week.sales, -week.food, -week.bills, left];
            for (i, amount) in all.into_iter().enumerate() {
                let colour = match (i, left) {
                    (4, ..0) => clay(),
                    (4, _) => moss(),
                    _ => ink(0.85),
                };
                self.text(&amount.to_string(), Vec2::new(column(i), y), 13.0, colour);
            }
        }
        self.text(
            "On the table",
            Vec2::new(pen.x, at.y + 153.0),
            13.0,
            ink(0.8),
        );
        for (i, fare) in Fare::ALL.into_iter().enumerate() {
            let each = (room - 88.0) / 3.0;
            let place = Vec2::new(pen.x + 88.0 + i as f32 * each, at.y + 138.0);
            let words = format!("{} ${}", words::fare(fare), fare.portion());
            let size = Vec2::new(each - 5.0, 22.0);
            self.button(&words, place, size, home.fare == fare, Press::Fare(fare));
        }
        let line = match home.larder {
            0 => "For a helping. A good dinner together gladdens whoever earned it".into(),
            1 => "One helping of their own in the larder: cheaper, and fresher".into(),
            own => format!("{own} helpings of their own in the larder: cheaper, and fresher"),
        };
        self.fitted(&line, pen + Vec2::new(0.0, 176.0), 12.0, room, ink(0.6));
        let line = format!(
            "What is made here to be sold fetches {}% of its price today",
            home.eager
        );
        self.fitted(&line, pen + Vec2::new(0.0, 243.0), 13.0, room, ink(0.8));
        let line = words::brought(sim, home);
        self.fitted(&line, pen + Vec2::new(0.0, 262.0), 13.0, room, ink(0.8));
        let label = Vec2::new(pen.x, at.y + 205.0);
        self.text("House rules", label, 13.0, ink(0.8));
        for (i, rule) in Rule::ALL.into_iter().enumerate() {
            let each = (room - 88.0) / 3.0;
            let place = Vec2::new(pen.x + 88.0 + i as f32 * each, at.y + 190.0);
            let (size, on) = (Vec2::new(each - 5.0, 22.0), home.rules.contains(&rule));
            self.button(words::rule(rule), place, size, on, Press::Rule(rule, !on));
        }
        let line = "Who does not keep to them loses the others' good opinion";
        self.fitted(line, pen + Vec2::new(0.0, 226.0), 12.0, room, ink(0.6));
        self.text(
            "What they want",
            pen + Vec2::new(0.0, 287.0),
            13.0,
            ink(0.55),
        );
        let mut y = at.y + 293.0;
        for &id in &shown.people {
            let Some((person, wished)) = sim.person(id).and_then(|p| Some((p, p.wish?))) else {
                continue;
            };
            let words = format!("{}: {}", person.name, words::wish(sim, wished.what));
            self.fitted(
                &words,
                Vec2::new(pen.x, y + 13.0),
                13.0,
                room - 90.0,
                ink(0.85),
            );
            let (has, of) = sim.progress(id, person, &wished);
            self.bar(
                Vec2::new(pen.x + room - 80.0, y + 5.0),
                Vec2::new(80.0, 8.0),
                (has * 100 / of.max(1)).clamp(0, 100),
            );
            y += 19.0;
        }
    }

    // ---- the street ----

    /// Whose home is seen while it is not the player's.
    fn elsewhere(&mut self, shown: &Shown, size: Vec2) {
        let owner = shown.sim.lot(shown.lot).and_then(|lot| lot.owner);
        let Some(owner) = owner.filter(|&owner| owner != shown.home) else {
            return;
        };
        let words = format!("Looking in at {}", words::household(shown.sim, owner));
        let long = ui::advance(&words, 14.0);
        let wide = long + 118.0;
        let at = Vec2::new((size.x - wide) / 2.0, 72.0);
        self.slip(at, Vec2::new(wide, 30.0), 0.94, 8.0);
        self.text(&words, at + Vec2::new(12.0, 20.0), 14.0, ink(1.0));
        let button = at + Vec2::new(long + 22.0, 4.0);
        let back = Press::LookIn(shown.home);
        self.button("Back home", button, Vec2::new(88.0, 22.0), false, back);
    }

    /// Every other home: who is there, how the selected one gets on with them, who owes whom; and
    /// what waits for an answer.
    fn street(&mut self, shown: &Shown, size: Vec2) {
        let sim = shown.sim;
        let Some(home) = sim.state.households.get(&shown.home) else {
            return;
        };
        let me = shown.selected.and_then(|id| Some((id, sim.person(id)?)));
        let coming: Vec<_> = sim.expected(shown.home, 48).collect();
        let going: Vec<_> = (shown.people.iter())
            .filter_map(|&id| Some((id, sim.person(id)?.asked?)))
            .collect();
        let lent: Vec<_> = (sim.state.lots.values())
            .flat_map(|lot| {
                lot.objects
                    .iter()
                    .map(move |(&id, object)| (lot, id, object))
            })
            .filter(|(_, _, object)| object.loan.is_some_and(|loan| loan.from == shown.home))
            .take(4)
            .collect();
        let evening = home.held.as_ref();
        let evening = evening.map_or(Vec::new(), |held| words::evening(sim, held));
        // What tonight will cost, and what the last evening came to.
        let more = usize::from(!coming.is_empty()) + evening.len().div_ceil(2);
        let lines = home.offers.len() + coming.len() + going.len() + lent.len() + more;
        let others: Vec<_> = shown.others.iter().take(5).collect();
        const EACH: f32 = 84.0;
        let wide = 520.0_f32.min(size.x - 20.0);
        let tall = 80.0 + others.len() as f32 * EACH + lines as f32 * 25.0;
        let at = Vec2::new((size.x - wide) / 2.0, 74.0);
        self.slip(at, Vec2::new(wide, tall), 0.97, 10.0);
        let (x, room) = (at.x + 14.0, wide - 28.0);
        self.text("The street", Vec2::new(x, at.y + 24.0), 17.0, clay());
        let close = at + Vec2::new(wide - 30.0, 8.0);
        self.button("×", close, Vec2::new(20.0, 18.0), false, Press::Street);
        let mut y = at.y + 34.0;
        self.text("Comes in unasked", Vec2::new(x, y + 16.0), 13.0, ink(0.8));
        for (i, welcome) in Welcome::ALL.into_iter().enumerate() {
            let each = (room - 120.0) / 3.0;
            let place = Vec2::new(x + 120.0 + i as f32 * each, y);
            let on = home.welcome == welcome;
            let words = words::welcome(welcome);
            let size = Vec2::new(each - 5.0, 22.0);
            self.button(words, place, size, on, Press::Door(welcome));
        }
        y += 32.0;
        let small = |hud: &mut Self, words: &str, y: f32, less: f32, colour: Vec4| {
            hud.fitted(words, Vec2::new(x, y + 15.0), 13.0, room - less, colour);
        };
        let button = Vec2::new(66.0, 20.0);
        for offer in &home.offers {
            let from = words::household(sim, offer.from);
            let made = sim.lot_of(offer.object).and_then(|lot| {
                let (object, kind) = sim.lot(lot)?.object(sim.catalogue(), offer.object)?;
                let made = object.made.as_ref()?;
                let good = words::quality(i32::from(made.quality));
                let what = kind.name.to_lowercase();
                Some(format!("a {good} {what} by {}", made.name))
            });
            let made = made.unwrap_or("something that is gone".into());
            let words = match offer.terms {
                Terms::Give => format!("{from} would give you {made}"),
                Terms::Lend => format!("{from} would lend you {made}"),
                Terms::Sell => format!("{from} would sell you {made} for ${}", offer.price),
            };
            small(self, &words, y, 146.0, ink(1.0));
            let (take, leave) = (x + room - 138.0, x + room - 66.0);
            let answer = |takes| Press::Answer(offer.object, takes);
            self.button("Take it", Vec2::new(take, y), button, false, answer(true));
            self.button("No", Vec2::new(leave, y), button, false, answer(false));
            y += 25.0;
        }
        for (id, asked) in &coming {
            let name = sim.person(*id).map_or("", |p| &p.name);
            let mut words = format!("{name} comes {}", words::moment_of(sim, asked.at));
            if let Some(likely) = sim.likely(shown.home, *id) {
                let brings = words::thanks(sim, likely.thanks, false);
                words = format!("{words}, and {brings}");
            }
            small(self, &words, y, 0.0, moss());
            y += 25.0;
        }
        if let Some(likely) = coming
            .first()
            .and_then(|(id, _)| sim.likely(shown.home, *id))
        {
            let words = format!(
                "Dinner for them will be {}, for ${} more with {} food",
                words::dinner(likely.quality),
                likely.costs * coming.len() as i32,
                words::fare(sim.fare(shown.home)).to_lowercase()
            );
            small(self, &words, y, 0.0, ink(0.8));
            y += 25.0;
        }
        if let Some(held) = &home.held {
            let ago = sim.day().saturating_sub(u64::from(held.day));
            let when = match ago {
                0 => "Tonight".to_owned(),
                1 => "Last night".into(),
                days => format!("{days} days ago"),
            };
            for (i, some) in evening.chunks(2).enumerate() {
                let some = some.join("; ");
                let words = if i == 0 {
                    format!("{when}: {some}")
                } else {
                    some
                };
                small(self, &words, y, 0.0, ink(0.8));
                y += 25.0;
            }
        }
        for (id, asked) in &going {
            let name = sim.person(*id).map_or("", |p| &p.name);
            let there = words::household(sim, asked.host);
            let words = format!(
                "{name} is expected at {there} {}",
                words::moment_of(sim, asked.at)
            );
            small(self, &words, y, 80.0, moss());
            let place = Vec2::new(x + room - 66.0, y);
            self.button("Decline", place, button, false, Press::Decline(*id));
            y += 25.0;
        }
        for (lot, id, object) in &lent {
            let there = lot
                .owner
                .map_or(String::new(), |owner| words::household(sim, owner));
            let maker = object.made.as_ref().map_or("", |made| &made.name);
            let until = object.loan.map_or(0, |loan| loan.until);
            let left = until
                .saturating_sub(sim.state.step)
                .div_ceil(household_sim::person::DAY);
            let kind = sim.catalogue().kind_of(&object.kind);
            let what = kind.map_or("work".into(), |kind| kind.name.to_lowercase());
            let words = format!("{maker}'s {what} is lent to {there}, {left} days more");
            small(self, &words, y, 80.0, ink(0.8));
            let place = Vec2::new(x + room - 66.0, y);
            self.button("Fetch it", place, button, false, Press::CallBack(*id));
            y += 25.0;
        }
        for (id, name) in others {
            self.rect(Vec2::new(x, y), Vec2::new(room, 1.0), 0.0, ink(0.15));
            self.text(name, Vec2::new(x, y + 20.0), 15.0, ink(1.0));
            let there = me.is_some_and(|(_, p)| p.visit.is_some_and(|visit| visit.host == *id));
            let mut right = x + room;
            for (words, press) in [
                (
                    if there { "Come home" } else { "Go over" },
                    Press::GoOver(*id),
                ),
                ("Ask over", Press::AskOver(*id)),
                ("Look in", Press::LookIn(*id)),
            ] {
                let wide = ui::advance(words, 14.0) + 18.0;
                right -= wide;
                let place = Vec2::new(right, y + 6.0);
                self.button(words, place, Vec2::new(wide, 21.0), false, press);
                right -= 5.0;
            }
            let who: Vec<String> = (sim.members(*id))
                .map(|(other, person)| {
                    let where_to = if person.is_at_work() {
                        " (at work)"
                    } else if person.lot().is_none() || person.lot() != sim.home_of(*id) {
                        " (out)"
                    } else if sim.is_asleep(person) {
                        " (asleep)"
                    } else {
                        ""
                    };
                    let thinks = me.map(|(_, me)| words::relation(sim, me, other));
                    let thinks = thinks.unwrap_or_default();
                    let kin = me.and_then(|(_, me)| words::tie(sim, me, other));
                    let kin = kin.map_or(String::new(), |kin| format!(", {kin},"));
                    format!("{thinks} {}{kin}{where_to}", person.name)
                })
                .collect();
            let who = who.join(", ");
            let who = me.map_or(who.clone(), |(_, me)| format!("{} {who}", me.name));
            small(self, &who, y + 24.0, 0.0, ink(0.85));
            // What the selected one remembers of whom they know best there.
            let known = me.and_then(|(_, me)| {
                let all = sim.members(*id).map(|(other, _)| other);
                let known = |other: &PersonId| me.feelings.get(other).map_or(0, |f| f.known);
                let other = all.max_by_key(known).filter(|other| known(other) > 0)?;
                let name = sim.person(other).map_or("", |p| &p.name);
                Some(format!("{name}: {}", words::past(me, other, None)))
            });
            let owes = sim.owes(shown.home, *id);
            let owed = match owes {
                ENOUGH.. => "they have done much for you: ask them over".to_owned(),
                1.. => "you owe them something".into(),
                0 => "nobody owes anybody".into(),
                -7..0 => "they owe you something".into(),
                _ => "they owe you much and hardly dare come".into(),
            };
            let door = me.and_then(|(me, person)| sim.door(*id, me, person).err());
            let door = door.map(|because| format!("; door shut: {}", words::closed(because)));
            let line = known.unwrap_or("Nobody here has been there yet".into());
            small(self, &line, y + 41.0, 0.0, ink(0.6));
            let line = format!("{}{}", words::upper(&owed), door.unwrap_or_default());
            let colour = if owes >= ENOUGH { clay() } else { ink(0.6) };
            small(self, &line, y + 58.0, 0.0, colour);
            y += EACH;
        }
    }

    // ---- building ----

    fn build(&mut self, shown: &Shown, build: &Building, size: Vec2) {
        let sim = shown.sim;
        let groups = groups(sim);
        let wide = 250.0_f32.min(size.x * 0.46);
        let at = Vec2::new(10.0, 10.0);
        let mut tabs: Vec<(String, Shelf)> = vec![
            ("Walls".into(), Shelf::Walls),
            ("Paint".into(), Shelf::Paint),
            ("Floors".into(), Shelf::Floors),
        ];
        tabs.extend(
            groups
                .iter()
                .cloned()
                .enumerate()
                .map(|(i, name)| (name, Shelf::Group(i))),
        );
        let rows = tabs.len().div_ceil(3) as f32;
        let top = 34.0 + rows * 28.0;
        let entries = self.shelf(sim, shown.home, build, &groups);
        let pages = entries.len().div_ceil(PAGE).max(1);
        let page = build.page.min(pages - 1);
        let here: Vec<_> = entries.into_iter().skip(page * PAGE).take(PAGE).collect();
        let is_own = here.iter().any(|(_, _, tool, _)| match tool {
            Tool::Piece(key) => sim
                .catalogue()
                .kind_of(key)
                .is_some_and(|kind| kind.picture),
            _ => false,
        });
        let own = if is_own {
            32.0 + build.pictures.len() as f32 * 24.0
        } else {
            0.0
        };
        let more = if pages > 1 { 30.0 } else { 0.0 };
        let tall = top + here.len() as f32 * 38.0 + own + more + 40.0;
        self.slip(at, Vec2::new(wide, tall), 0.95, 10.0);
        self.text(
            "Build and furnish",
            at + Vec2::new(12.0, 23.0),
            17.0,
            clay(),
        );
        for (i, (name, shelf)) in tabs.into_iter().enumerate() {
            let cell = Vec2::new((wide - 20.0) / 3.0, 28.0);
            let place =
                at + Vec2::new(10.0, 34.0) + cell * Vec2::new((i % 3) as f32, (i / 3) as f32);
            self.button(
                &name,
                place,
                cell - Vec2::splat(4.0),
                build.shelf == shelf,
                Press::Shelf(shelf),
            );
        }
        let mut y = at.y + top + 2.0;
        for (name, note, tool, colour) in here {
            let place = Vec2::new(at.x + 10.0, y);
            let on = *build.tool == tool;
            let over = self.zone(place, Vec2::new(wide - 20.0, 35.0), Press::Tool(tool));
            let ground = if on {
                straw().with_w(0.5)
            } else {
                ink(if over { 0.13 } else { 0.05 })
            };
            self.rect(place, Vec2::new(wide - 20.0, 35.0), 6.0, ground);
            let mut x = place.x + 9.0;
            if let Some(colour) = colour {
                self.rect(
                    Vec2::new(x, y + 7.0),
                    Vec2::splat(21.0),
                    5.0,
                    linear(colour).extend(1.0),
                );
                x += 30.0;
            }
            let (name, price) = name;
            let long = ui::advance(&price, 14.0);
            self.text(
                &price,
                Vec2::new(at.x + wide - 19.0 - long, y + 15.0),
                14.0,
                moss(),
            );
            let room = at.x + wide - 24.0 - x;
            self.fitted(
                &name,
                Vec2::new(x, y + 15.0),
                15.0,
                room - long - 4.0,
                ink(1.0),
            );
            self.fitted(&note, Vec2::new(x, y + 29.0), 11.5, room, ink(0.62));
            y += 38.0;
        }
        if is_own {
            let size = Vec2::new(wide - 20.0, 26.0);
            self.button(
                "Bring a picture of your own",
                Vec2::new(at.x + 10.0, y),
                size,
                false,
                Press::BringPicture,
            );
            y += 32.0;
            for (id, name) in &build.pictures {
                let size = Vec2::new(wide - 20.0, 21.0);
                let on = build.picture == Some(*id);
                self.button(
                    name,
                    Vec2::new(at.x + 10.0, y),
                    size,
                    on,
                    Press::Picture(*id),
                );
                y += 24.0;
            }
        }
        if pages > 1 {
            self.button(
                "<",
                Vec2::new(at.x + 10.0, y),
                Vec2::new(40.0, 24.0),
                false,
                Press::Page(-1),
            );
            let words = format!("{} of {pages}", page + 1);
            self.centred(
                &words,
                Vec2::new(at.x, y),
                Vec2::new(wide, 24.0),
                13.0,
                ink(0.7),
            );
            self.button(
                ">",
                Vec2::new(at.x + wide - 50.0, y),
                Vec2::new(40.0, 24.0),
                false,
                Press::Page(1),
            );
            y += 30.0;
        }
        let half = Vec2::new((wide - 26.0) / 2.0, 26.0);
        let second = Vec2::new(at.x + 16.0 + half.x, y + 4.0);
        match build.tool {
            Tool::Paint(_) => {
                let words = if build.whole_room {
                    "The whole room"
                } else {
                    "One metre"
                };
                self.button(
                    words,
                    Vec2::new(at.x + 10.0, y + 4.0),
                    half,
                    false,
                    Press::WholeRoom,
                );
            }
            Tool::Piece(_) => {
                self.button(
                    "Turn (R)",
                    Vec2::new(at.x + 10.0, y + 4.0),
                    half,
                    false,
                    Press::Turn,
                );
                self.button("Put away", second, half, false, Press::Tool(Tool::Hand));
            }
            Tool::Hand if build.holds => {
                self.button(
                    "Turn (R)",
                    Vec2::new(at.x + 10.0, y + 4.0),
                    half,
                    false,
                    Press::Turn,
                );
                self.button("Sell (X)", second, half, false, Press::Sell);
            }
            Tool::Hand => {
                let words = "Click a piece in the house to move it";
                self.fitted(
                    words,
                    Vec2::new(at.x + 12.0, y + 22.0),
                    13.0,
                    wide - 24.0,
                    ink(0.7),
                );
            }
            _ => self.button(
                "Put away",
                Vec2::new(at.x + 10.0, y + 4.0),
                half,
                false,
                Press::Tool(Tool::Hand),
            ),
        }
        if let (Some((words, good)), Some(at)) = (&build.says, shown.pointer) {
            let at = at / self.unit + Vec2::new(18.0, -30.0);
            let wide = ui::advance(words, 15.0) + 18.0;
            let x = at.x.min(size.x - wide - 8.0);
            self.slip(Vec2::new(x, at.y), Vec2::new(wide, 26.0), 0.95, 6.0);
            self.text(
                words,
                Vec2::new(x + 9.0, at.y + 18.0),
                15.0,
                if *good { moss() } else { clay() },
            );
        }
    }

    /// What lies on a shelf: name and price, a note, the tool and a colour.
    #[allow(clippy::type_complexity)]
    fn shelf(
        &self,
        sim: &World,
        home: HouseholdId,
        build: &Building,
        groups: &[String],
    ) -> Vec<((String, String), String, Tool, Option<[u8; 3]>)> {
        let catalogue = sim.catalogue();
        let price = |price: i32| format!("${price}");
        let mut all = Vec::new();
        match build.shelf {
            Shelf::Walls => {
                let each = format!("${} a metre", catalogue.wall_price);
                all.push((
                    ("Draw walls".into(), each),
                    "Press at one corner, let go at the other".into(),
                    Tool::Wall,
                    None,
                ));
                all.push((
                    ("Take walls down".into(), String::new()),
                    "Along a line, for part of their price".into(),
                    Tool::Breach,
                    None,
                ));
                let openings = catalogue.kinds.values().filter(|kind| kind.is_opening());
                for kind in openings {
                    let tool = Tool::Opening(kind.key.clone());
                    all.push((
                        (kind.name.clone(), price(kind.price)),
                        kind.blurb.clone(),
                        tool,
                        None,
                    ));
                }
                all.push((
                    ("Close an opening".into(), String::new()),
                    "Makes a door or window plain wall".into(),
                    Tool::Brick,
                    None,
                ));
            }
            Shelf::Paint => {
                for paint in &catalogue.paints {
                    let name = (paint.name.clone(), price(paint.price));
                    all.push((
                        name,
                        "For a metre of one side".into(),
                        Tool::Paint(paint.key.clone()),
                        Some(paint.colour),
                    ));
                }
            }
            Shelf::Floors => {
                for floor in &catalogue.floors {
                    let name = (floor.name.clone(), price(floor.price));
                    all.push((
                        name,
                        "A square metre; drag for more".into(),
                        Tool::Floor(floor.key.clone()),
                        Some(floor.colour),
                    ));
                }
                all.push((
                    ("Take a floor up".into(), String::new()),
                    "Back to the lawn".into(),
                    Tool::Bare,
                    None,
                ));
            }
            Shelf::Group(group) => {
                let name = groups.get(group);
                let kinds = catalogue
                    .kinds
                    .values()
                    .filter(|kind| Some(&kind.group) == name && !kind.is_opening() && !kind.made);
                let mut kinds: Vec<_> = kinds.collect();
                kinds.sort_by_key(|kind| kind.price);
                for kind in kinds {
                    let tool = Tool::Piece(kind.key.clone());
                    all.push((
                        (kind.name.clone(), price(kind.price)),
                        words::good_for(sim, home, kind).unwrap_or_else(|| kind.blurb.clone()),
                        tool,
                        None,
                    ));
                }
            }
        }
        all
    }

    // ---- the rest ----

    fn corner(&mut self, shown: &Shown, size: Vec2) {
        let building = shown.build.is_some();
        let words = if building { "Done" } else { "Build" };
        let at = Vec2::new(size.x - 116.0, size.y - 46.0);
        if !shown.guide.knows(Lesson::Build) {
            self.sights(shown, at + Vec2::new(112.0, 0.0));
            return;
        }
        self.sights(shown, at);
        let over = self.zone(at, Vec2::new(106.0, 36.0), Press::Build);
        self.rect(
            at + Vec2::new(0.0, 2.0),
            Vec2::new(106.0, 36.0),
            10.0,
            ink(0.2),
        );
        let ground = if building { moss() } else { clay() };
        self.rect(
            at,
            Vec2::new(106.0, 36.0),
            10.0,
            if over {
                ground * Vec4::new(1.2, 1.2, 1.2, 1.0)
            } else {
                ground
            },
        );
        self.centred(words, at, Vec2::new(106.0, 36.0), 18.0, paper(1.0));
    }

    /// The smaller buttons beside it.
    fn sights(&mut self, shown: &Shown, at: Vec2) {
        let mut others = vec![
            (shown.walls.words(), 92.0, Press::Walls),
            ("Street", 62.0, Press::Street),
            ("Home file", 84.0, Press::Files),
            ("Help", 54.0, Press::Help),
        ];
        if !shown.guide.knows(Lesson::Street) {
            others.remove(1);
        }
        let wide: f32 = others.iter().map(|(_, wide, _)| wide + 4.0).sum::<f32>() + 8.0;
        let from = Vec2::new(at.x - wide - 6.0, at.y + 2.0);
        self.slip(from, Vec2::new(wide, 32.0), 0.94, 8.0);
        let mut x = from.x + 6.0;
        for (words, wide, press) in others {
            self.button(
                words,
                Vec2::new(x, from.y + 4.0),
                Vec2::new(wide, 24.0),
                false,
                press,
            );
            x += wide + 4.0;
        }
    }

    /// What is wrong with the home, said as long as it is so.
    fn troubles(&mut self, shown: &Shown, size: Vec2) {
        let all = &shown.troubles;
        if all.is_empty() {
            return;
        }
        let wide = all
            .iter()
            .take(5)
            .map(|t| ui::advance(t, 14.0))
            .fold(120.0, f32::max)
            + 40.0;
        let tall = 14.0 + all.len().min(5) as f32 * 20.0;
        let at = Vec2::new(
            size.x - wide - 10.0,
            10.0 + if size.x < 1000.0 { 64.0 } else { 0.0 },
        );
        self.slip(at, Vec2::new(wide, tall), 0.95, 10.0);
        for (i, words) in all.iter().take(5).enumerate() {
            let y = at.y + 7.0 + i as f32 * 20.0;
            self.rect(
                Vec2::new(at.x + 12.0, y + 6.0),
                Vec2::splat(8.0),
                4.0,
                clay(),
            );
            self.text(words, Vec2::new(at.x + 27.0, y + 15.0), 14.0, ink(1.0));
        }
    }

    fn notes(&mut self, shown: &Shown, size: Vec2) {
        let mut y = size.y - 62.0;
        for note in shown.notes.iter().rev().take(4) {
            let fade = note.left.min(1.0);
            let wide = ui::advance(&note.words, 15.0) + 24.0;
            let at = Vec2::new((size.x - wide) / 2.0, y);
            self.rect(at, Vec2::new(wide, 27.0), 8.0, ink(0.86 * fade));
            let colour = if note.bad {
                linear([255, 190, 160])
            } else {
                linear([252, 240, 214])
            };
            self.text(
                &note.words,
                at + Vec2::new(12.0, 18.5),
                15.0,
                colour.extend(fade),
            );
            y -= 32.0;
        }
    }

    fn menu(&mut self, menu: &Menu, size: Vec2) {
        let wide = (menu.choices.iter())
            .map(|c| ui::advance(&c.words, 15.0).max(ui::advance(&c.note, 12.0)) + 28.0)
            .fold(ui::advance(&menu.title, 14.0) + 48.0, f32::max)
            .min(300.0);
        let tall = 32.0 + menu.choices.len() as f32 * 38.0 + 4.0;
        let at = (menu.at / self.unit + Vec2::new(12.0, -14.0))
            .min(size - Vec2::new(wide + 8.0, tall + 8.0))
            .max(Vec2::splat(8.0));
        self.slip(at, Vec2::new(wide, tall), 0.97, 10.0);
        self.fitted(
            &menu.title,
            at + Vec2::new(12.0, 20.0),
            14.0,
            wide - 44.0,
            ink(0.62),
        );
        self.button(
            "×",
            at + Vec2::new(wide - 28.0, 6.0),
            Vec2::new(20.0, 18.0),
            false,
            Press::CloseMenu,
        );
        for (i, choice) in menu.choices.iter().enumerate() {
            let place = at + Vec2::new(6.0, 30.0 + i as f32 * 38.0);
            let over = self.zone(place, Vec2::new(wide - 12.0, 35.0), Press::Choose(i));
            self.rect(
                place,
                Vec2::new(wide - 12.0, 35.0),
                6.0,
                if over {
                    straw().with_w(0.45)
                } else {
                    ink(0.05)
                },
            );
            let pen = if choice.note.is_empty() { 22.5 } else { 16.0 };
            self.fitted(
                &choice.words,
                place + Vec2::new(8.0, pen),
                15.0,
                wide - 28.0,
                ink(1.0),
            );
            self.fitted(
                &choice.note,
                place + Vec2::new(8.0, 29.5),
                12.0,
                wide - 28.0,
                ink(0.6),
            );
        }
    }

    fn files(&mut self, shown: &Shown, size: Vec2) {
        let wide = 330.0;
        let others: Vec<_> = shown.others.iter().take(5).collect();
        let more = others.len() as f32 * 32.0;
        let tall = 162.0 + more + Setting::ALL.len() as f32 * 30.0;
        let at = size - Vec2::new(wide + 10.0, tall + 58.0);
        self.slip(at, Vec2::new(wide, tall), 0.97, 10.0);
        self.text("The home", at + Vec2::new(14.0, 24.0), 17.0, clay());
        self.text(
            "It is kept by itself while you play.",
            at + Vec2::new(14.0, 42.0),
            13.0,
            ink(0.65),
        );
        let each = Vec2::new(wide - 28.0, 27.0);
        for (i, (words, press)) in [
            ("Write this home into a file", Press::KeepHome),
            ("Move into a home from a file", Press::OpenHome),
            ("Start anew in the first home", Press::StartAnew),
        ]
        .into_iter()
        .enumerate()
        {
            self.button(
                words,
                at + Vec2::new(14.0, 52.0 + i as f32 * 32.0),
                each,
                false,
                press,
            );
        }
        for (i, (id, name)) in others.into_iter().enumerate() {
            let place = at + Vec2::new(14.0, 148.0 + i as f32 * 32.0);
            self.button(
                &format!("Live at {name} instead"),
                place,
                each,
                false,
                Press::Visit(*id),
            );
        }
        let mut y = at.y + 154.0 + more;
        for setting in Setting::ALL {
            self.text(
                setting.title(),
                Vec2::new(at.x + 14.0, y + 17.0),
                14.0,
                ink(1.0),
            );
            let x = at.x + wide - 128.0;
            self.button(
                "-",
                Vec2::new(x, y),
                Vec2::new(28.0, 24.0),
                false,
                Press::Step(setting, -1),
            );
            let words = format!("{}%", shown.settings.percent(setting));
            self.centred(
                &words,
                Vec2::new(x + 28.0, y),
                Vec2::new(58.0, 24.0),
                14.0,
                ink(0.8),
            );
            self.button(
                "+",
                Vec2::new(x + 86.0, y),
                Vec2::new(28.0, 24.0),
                false,
                Press::Step(setting, 1),
            );
            y += 30.0;
        }
    }

    /// What the tutorial has to say, above the buttons.
    fn guide(&mut self, shown: &Shown, size: Vec2) {
        let guide = shown.guide;
        let wide = 344.0;
        let begins = guide.begins();
        let (title, tall) = match (guide.shows(), begins) {
            (Some(lesson), _) => (lesson.words().0, 122.0),
            (None, Some(_)) => ("To begin with", 186.0),
            (None, None) => return,
        };
        let at = size - Vec2::new(wide + 10.0, tall + 58.0);
        self.slip(at, Vec2::new(wide, tall), 0.97, 10.0);
        self.rect(at, Vec2::new(5.0, tall), 2.5, clay());
        self.text(title, at + Vec2::new(18.0, 25.0), 17.0, clay());
        let mut y = at.y + 46.0;
        if let Some(lesson) = guide.shows() {
            for line in lesson.words().1 {
                self.fitted(
                    line,
                    Vec2::new(at.x + 18.0, y),
                    14.0,
                    wide - 30.0,
                    ink(0.85),
                );
                y += 18.0;
            }
            self.point_out(lesson);
        } else {
            for start in Start::ALL {
                let (what, how) = start.words();
                let open = begins.is_some_and(|all| all.contains(&start));
                let colour = if open { clay() } else { moss() };
                self.rect(
                    Vec2::new(at.x + 18.0, y - 9.0),
                    Vec2::splat(9.0),
                    4.5,
                    colour,
                );
                let words = if open {
                    what.to_owned()
                } else {
                    format!("{what}: done")
                };
                self.text(
                    &words,
                    Vec2::new(at.x + 36.0, y),
                    14.0,
                    ink(if open { 1.0 } else { 0.5 }),
                );
                let shade = ink(if open { 0.66 } else { 0.35 });
                self.fitted(
                    how,
                    Vec2::new(at.x + 36.0, y + 14.0),
                    12.5,
                    wide - 48.0,
                    shade,
                );
                y += 30.0;
            }
        }
        let place = Vec2::new(at.x + wide - 82.0, at.y + tall - 30.0);
        self.button("Got it", place, Vec2::new(70.0, 22.0), false, Press::Learnt);
        let skip = "Skip the tutorial";
        let place = Vec2::new(at.x + 14.0, at.y + tall - 30.0);
        self.button(
            skip,
            place,
            Vec2::new(ui::advance(skip, 14.0) + 18.0, 22.0),
            false,
            Press::Teach(false),
        );
    }

    /// Frames the button a lesson is about.
    fn point_out(&mut self, lesson: Lesson) {
        let is_it = |press: &Press| match lesson {
            Lesson::Life => matches!(press, Press::Life(true)),
            Lesson::Build => matches!(press, Press::Build),
            Lesson::Purse => matches!(press, Press::Purse),
            Lesson::Street => matches!(press, Press::Street),
            Lesson::Work => matches!(press, Press::Work(_)),
            Lesson::Circles => matches!(press, Press::Circles(_)),
            Lesson::Family | Lesson::Feasts => false,
        };
        let mut found = self.zones.iter().find(|zone| is_it(&zone.press));
        if found.is_none() && matches!(lesson, Lesson::Work | Lesson::Circles) {
            // It is on the other side of the slip.
            let life = |zone: &&Zone| zone.press == Press::Life(true);
            found = self.zones.iter().find(life);
        }
        let found = found.map(|zone| (zone.at / self.unit, zone.size / self.unit));
        let Some((at, size)) = found else { return };
        let (at, size) = (at - 3.0, size + 6.0);
        for (from, long) in [
            (at, Vec2::new(size.x, 2.0)),
            (at + Vec2::new(0.0, size.y - 2.0), Vec2::new(size.x, 2.0)),
            (at, Vec2::new(2.0, size.y)),
            (at + Vec2::new(size.x - 2.0, 0.0), Vec2::new(2.0, size.y)),
        ] {
            self.rect(from, long, 1.0, clay());
        }
    }

    fn help(&mut self, guide: &Guide, size: Vec2) {
        let lines = [
            (
                "Click somebody",
                "to see how they are and to tell them what to do",
                None,
            ),
            (
                "Click a thing, a person or the floor",
                "to choose what the selected one does there",
                None,
            ),
            (
                "Everybody",
                "looks after themselves, and wants something of their own",
                None,
            ),
            (
                "Their life",
                "on a slip: wish, work, how they stand at home and in their circles",
                Some(Lesson::Life),
            ),
            (
                "The money",
                "opens the household's book: wages, bills, what is eaten, the house rules",
                Some(Lesson::Purse),
            ),
            (
                "Street",
                "the neighbours: who is in, who owes whom, asking over, what is offered",
                Some(Lesson::Street),
            ),
            (
                "What they make",
                "can be given, lent or sold while a neighbour is with you, or you with them",
                Some(Lesson::Street),
            ),
            (
                "Birthdays",
                "congratulate; whoever cooks after five bakes a cake",
                Some(Lesson::Feasts),
            ),
            (
                "The garden",
                "is sown, watered and picked, and goes into what is cooked",
                None,
            ),
            (
                "Build",
                "stops the time; draw walls, choose pieces, click to put them down",
                Some(Lesson::Build),
            ),
            (
                "Drag with the right button",
                "to move the picture; with the middle one to turn it",
                None,
            ),
            (
                "Wheel",
                "to come closer; with fingers: drag, pinch and twist",
                None,
            ),
        ];
        let keys = [
            (controls::PAUSE, "stops and starts the time"),
            (controls::SLOW, "to 3: how fast it passes"),
            (controls::NEXT_PERSON, "goes to the next person"),
            (controls::BUILD, "builds"),
            (controls::TURN_PIECE, "turns a piece"),
            (controls::WALLS, "shows the walls cut, up or down"),
        ];
        let (wide, tall) = (560.0_f32.min(size.x - 20.0), 420.0);
        let at = (size - Vec2::new(wide, tall)) / 2.0;
        self.slip(at, Vec2::new(wide, tall), 0.97, 12.0);
        self.text("How to play", at + Vec2::new(16.0, 28.0), 19.0, clay());
        self.button(
            "×",
            at + Vec2::new(wide - 34.0, 10.0),
            Vec2::new(24.0, 22.0),
            false,
            Press::Help,
        );
        let mut y = at.y + 52.0;
        // What the tutorial has not come to yet is not named either.
        let known = |lesson: &Option<Lesson>| lesson.is_none_or(|lesson| guide.knows(lesson));
        for (what, does, _) in lines.into_iter().filter(|(.., lesson)| known(lesson)) {
            self.text(what, Vec2::new(at.x + 16.0, y), 14.0, ink(1.0));
            let x = at.x + 24.0 + ui::advance(what, 14.0);
            self.fitted(
                does,
                Vec2::new(x, y),
                14.0,
                at.x + wide - x - 12.0,
                ink(0.68),
            );
            y += 22.0;
        }
        y += 8.0;
        for (i, (action, does)) in keys.into_iter().enumerate() {
            let x = at.x + 16.0 + (i % 2) as f32 * wide / 2.0;
            let line = y + (i / 2) as f32 * 26.0;
            let key = controls::keys_of(action);
            let long = ui::advance(&key, 13.0) + 14.0;
            self.rect(
                Vec2::new(x, line - 14.0),
                Vec2::new(long, 20.0),
                5.0,
                ink(0.1),
            );
            self.text(&key, Vec2::new(x + 7.0, line + 1.0), 13.0, ink(1.0));
            self.text(does, Vec2::new(x + long + 8.0, line + 1.0), 14.0, ink(0.7));
        }
        let words = if guide.is_over() {
            "Begin the tutorial again"
        } else {
            "Skip the tutorial and have everything now"
        };
        self.button(
            words,
            at + Vec2::new(16.0, tall - 36.0),
            Vec2::new(ui::advance(words, 14.0) + 24.0, 24.0),
            false,
            Press::Teach(guide.is_over()),
        );
    }
}
