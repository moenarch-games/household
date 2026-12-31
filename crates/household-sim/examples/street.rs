//! Plays each home of a street by one way of living each, for some weeks, and says what becomes of
//! the household; how the ways rank for each home, and what an evening with guests costs and brings.
//!
//! `cargo run --release -p household-sim --example street -- [weeks] [seeds] [--from SEED]
//! [--home 0-3] [--strangers] [--only PLAN,PLAN] [--each] [--counts]`
//!
//! `--strangers` puts three homes made from the seed next to the first one, instead of those the
//! game brings along. Judge a change on seeds, and on strangers, that it was not tried on.

use household_sim::build::Build;
use household_sim::catalogue::{Key, Need, Skill};
use household_sim::grid::{Cell, Turn};
use household_sim::home::{HouseholdId, LotId, ObjectId, ThingKind};
use household_sim::pass::Terms;
use household_sim::person::{DAY, HOUR, MINUTE, Person, PersonId, Shun};
use household_sim::picture::Album;
use household_sim::purse::Fare;
use household_sim::save::Home;
use household_sim::street::Welcome;
use household_sim::task::{Activity, Manner};
use household_sim::wish::Wish;
use household_sim::work::{Hours, Line};
use household_sim::{Catalogue, Command, Event, PlayerId, World, generate, starter, watch};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

const ME: PlayerId = PlayerId(1);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Plan {
    /// Nobody plays: every home sees to itself.
    Nobody,
    /// The door stays shut, and nobody goes out.
    Keeps,
    /// Somebody is asked over most evenings, and there is something good to eat.
    Hosts,
    /// Whoever is free goes to see somebody.
    Visits,
    /// What is painted goes to the neighbours, for money where they pay.
    Trades,
    /// Everybody has work, long days, and practises for it.
    Works,
    /// Whoever is free practises what they are best at, or wish to be.
    Learns,
    /// Some of everything: work while money is short, guests two or three evenings a week, a call
    /// on whoever owes them something, a picture sold where it is wanted, and else their wishes.
    Mixes,
}

const PLANS: [Plan; 8] = [
    Plan::Nobody,
    Plan::Keeps,
    Plan::Hosts,
    Plan::Visits,
    Plan::Trades,
    Plan::Works,
    Plan::Learns,
    Plan::Mixes,
];
/// The ways that are compared with each other: each a single habit.
const HABITS: [Plan; 5] = [
    Plan::Hosts,
    Plan::Visits,
    Plan::Trades,
    Plan::Works,
    Plan::Learns,
];

struct Play {
    world: World,
    plan: Plan,
    home: HouseholdId,
    lot: LotId,
    ids: Vec<PersonId>,
    /// Why those who were not coming said no.
    refused: BTreeMap<String, u32>,
}

impl Play {
    fn say(&mut self, command: &Command) -> bool {
        self.world.apply(ME, command).is_ok()
    }

    fn tell(&mut self, person: PersonId, what: Activity) -> bool {
        self.say(&Command::Order { person, what })
    }

    fn find(&self, kind: &str) -> Option<ObjectId> {
        let mut all = self.world.lot(self.lot)?.objects.iter();
        all.find(|(_, o)| o.kind.as_str() == kind)
            .map(|(&id, _)| id)
    }

    fn at(&mut self, person: PersonId, kind: &str, offer: u8) {
        if let Some(object) = self.find(kind) {
            self.tell(person, Activity::Use { object, offer });
        }
    }

    fn others(&self) -> Vec<HouseholdId> {
        let all = self.world.state.households.keys().copied();
        all.filter(|&id| id != self.home).collect()
    }

    /// Has somebody practise a skill, with a lesson from whoever is there and can give one.
    fn practise(&mut self, id: PersonId, skill: Skill, keeps: bool) {
        let person = &self.world.state.people[&id];
        let here: Vec<PersonId> = (self.world.state.people.iter())
            .filter(|(other, p)| **other != id && p.lot() == person.lot())
            .filter(|(other, p)| {
                self.world.lesson(p, person) == Some(skill)
                    && !person.shuns(Shun::Person(**other), self.world.state.step)
            })
            .map(|(&other, _)| other)
            .collect();
        for with in here {
            let manner = Manner::Learn;
            if self.tell(id, Activity::Talk { with, manner }) {
                return;
            }
        }
        match skill {
            Skill::Cooking => {
                if !self.has_evening() || self.is_cook(id) {
                    self.tell(id, Activity::Cook { hob: None });
                }
            }
            Skill::Painting => self.at(id, "easel", u8::from(keeps)),
            Skill::Learning => self.at(id, "bookshelf", 0),
            Skill::Music => self.at(id, "guitar", 0),
            Skill::Woodwork => self.at(id, "workbench", u8::from(keeps)),
            // Whatever there is to do for it: the rest is refused.
            Skill::Gardening => (0..3).for_each(|offer| self.at(id, "vegetable-bed", offer)),
        }
    }

    /// What a player who wants somebody's wish to come true tells them.
    fn follow(&mut self, id: PersonId) {
        let person: &Person = &self.world.state.people[&id];
        let Some(wish) = person.wish.map(|wished| wished.what) else {
            return;
        };
        let member = matches!(wish, Wish::Belong(circle) if person.circles.contains(&circle));
        let craft = self.world.craft(person);
        let good = person.skill(craft) >= 45;
        match wish {
            Wish::Belong(circle) if !member => {
                self.say(&Command::Join { person: id, circle });
            }
            Wish::Show | Wish::Hung => self.practise(id, craft, good),
            Wish::Audience => self.practise(id, Skill::Music, false),
            Wish::Table | Wish::Guests => {
                if self.world.minute() / 60 == 17 && (!self.has_evening() || self.is_cook(id)) {
                    self.tell(id, Activity::Cook { hob: None });
                }
            }
            Wish::Friend(with) => {
                let manner = Manner::Listen;
                self.tell(id, Activity::Talk { with, manner });
            }
            Wish::Room | Wish::Family | Wish::Belong(_) | Wish::Regard => {}
        }
    }

    /// A meal that is ready is eaten together.
    fn call(&mut self) {
        let Some(lot) = self.world.lot(self.lot) else {
            return;
        };
        let meal = lot.things.iter().find(
            |(_, thing)| matches!(thing.kind, ThingKind::Meal { portions, .. } if portions >= 2),
        );
        let Some(meal) = meal.map(|(&id, _)| id) else {
            return;
        };
        for id in self.ids.clone() {
            let person = &self.world.state.people[&id];
            let mut queue = person.queue.iter();
            let eats = queue.any(|t| matches!(t.what, Activity::Eat { .. }));
            if person.lot() == Some(self.lot) && !eats {
                self.tell(id, Activity::Eat { meal });
            }
        }
    }

    /// Whoever is with a neighbour lets them have a painting.
    fn trade(&mut self) {
        for to in self.others() {
            if self.world.together(self.home, to).is_none() {
                continue;
            }
            let lot = self.world.lot(self.lot).expect("a home");
            let made = lot.objects.iter().filter(|(_, o)| o.made.is_some());
            let mut made: Vec<(i32, ObjectId)> = made.map(|(&id, o)| (-o.paid, id)).collect();
            made.sort();
            for (_, object) in made.into_iter().take(1) {
                for terms in [Terms::Sell, Terms::Lend] {
                    if self.say(&Command::Hand { object, to, terms }) {
                        break;
                    }
                }
            }
        }
    }

    fn free(&self, id: PersonId) -> bool {
        let person = &self.world.state.people[&id];
        person.lot().is_some()
            && !person.queue.iter().any(|t| t.by.is_some())
            && person.needs.worst().1 >= 38
            && !self.world.is_asleep(person)
    }

    /// Sends somebody to the neighbours, where they have not been for longest.
    fn go_out(&mut self, id: PersonId, day: u64) {
        let person = &self.world.state.people[&id];
        let work = self.world.due_at_work(person);
        if person.visit.is_some() || work.is_some_and(|left| (0..240).contains(&left)) {
            return;
        }
        let all = self.others();
        for i in 0..all.len() {
            let to = all[(day as usize + i) % all.len()];
            let person = &self.world.state.people[&id];
            // Whoever trades goes where they get something for it.
            let sells = self.plan != Plan::Trades
                || self.world.lot(self.lot).is_some_and(|lot| {
                    let mut all = lot.objects.values();
                    all.any(|o| self.world.would_take(to, self.home, o, Terms::Sell).is_ok())
                });
            if sells
                && !person.shuns(Shun::Home(to), self.world.state.step)
                && self.world.door(to, id, person).is_ok()
                && self.tell(id, Activity::Visit { to })
            {
                return;
            }
        }
    }

    /// Whether somebody is the one to cook for guests: the best at it of those at home, and one pot
    /// is enough. (Until 2026-12-30 everybody who was free cooked a dinner for the same guests.)
    fn is_cook(&self, id: PersonId) -> bool {
        let here = |other: &&PersonId| {
            let person = &self.world.state.people[*other];
            person.lot() == Some(self.lot) && !self.world.is_asleep(person)
        };
        let skill = |other: &&PersonId| {
            let person = &self.world.state.people[*other];
            (person.skill(Skill::Cooking), std::cmp::Reverse(**other))
        };
        let cooks = |other: &PersonId| {
            let mut queue = self.world.state.people[other].queue.iter();
            queue.any(|t| matches!(t.what, Activity::Cook { .. }))
        };
        let lot = self.world.lot(self.lot).expect("a home").clone();
        let stands = lot.things.values().any(|thing| {
            matches!(thing.kind, ThingKind::Meal { portions: 3.., since, .. }
                if self.world.state.step < since + 3 * HOUR)
        });
        self.ids.iter().filter(here).max_by_key(skill) == Some(&id)
            && !self.ids.iter().any(cooks)
            && !stands
    }

    /// Whether guests come tonight: then nobody uses the stove but whoever cooks for them.
    fn has_evening(&self) -> bool {
        self.world.minute() >= 15 * 60 && self.world.expected(self.home, 5).next().is_some()
    }

    /// Money that is not needed goes into the home and onto the table, whatever the way of living:
    /// a purse is worth nothing by itself.
    fn spend(&mut self) {
        let home = &self.world.state.households[&self.home];
        let spare = home.money - home.owed - self.world.weekly_bills(self.home);
        let fare = if spare > 600 { Fare::Fine } else { Fare::Good };
        self.say(&Command::Fare(fare));
        let catalogue = self.world.catalogue().clone();
        // What does one of them good, once the money for it has been earned.
        let gladdens = catalogue.kinds.values().filter(|kind| {
            let bought = !kind.is_opening() && !kind.made && !kind.picture;
            let glad = || {
                let pretty = kind.charm > 0 && self.world.has_dull_room(self.home);
                pretty || !self.world.would_gladden(self.home, kind, None).is_empty()
            };
            bought && spare >= kind.price + 200 && glad()
        });
        let mut dear: Vec<_> = gladdens.map(|kind| (kind.price, &kind.key)).collect();
        dear.sort();
        if dear.iter().any(|(_, kind)| self.buys(kind)) || spare < 800 {
            return;
        }
        let lot = self.world.lot(self.lot).expect("a home").clone();
        let has = |kind: &str| {
            let all = lot.objects.values();
            all.filter(|o| o.kind.as_str() == kind).count()
        };
        let next = [
            "plant",
            "rug",
            "armchair",
            "television",
            "bookshelf",
            "lamp.floor",
        ];
        for kind in next {
            let most = if kind == "plant" || kind == "rug" {
                6
            } else {
                2
            };
            if has(kind) < most && self.buys(&kind.into()) {
                return;
            }
        }
    }

    /// Buys a piece and puts it where it does no harm, in the plainest room first; a thing to grow
    /// something in goes outside.
    fn buys(&mut self, key: &Key) -> bool {
        let catalogue = self.world.catalogue().clone();
        let Some(kind) = catalogue.kind_of(key) else {
            return false;
        };
        let plan = self.world.plan(self.lot);
        let outside = kind.grows.is_some();
        let rooms = plan.rooms.iter().filter(|room| room.outdoors == outside);
        let mut rooms: Vec<_> = rooms.collect();
        rooms.sort_by_key(|room| (room.charm, std::cmp::Reverse(room.tiles.len())));
        let before = self.world.troubles(self.lot).len();
        for room in &rooms {
            for tile in &room.tiles {
                for turn in Turn::ALL {
                    let what = Build::Buy {
                        kind: key.clone(),
                        cell: Cell::new(tile.x * 2, tile.y * 2),
                        turn,
                        picture: None,
                    };
                    let fine = self.world.preview(self.home, self.lot, &what);
                    if fine.is_ok_and(|(_, troubles)| troubles.len() <= before) {
                        let lot = self.lot;
                        return self.say(&Command::Build { lot, what });
                    }
                }
            }
        }
        false
    }

    fn is_tired(&self, id: PersonId, skill: Skill) -> bool {
        let practice = self.world.state.people[&id].skills.get(&skill);
        practice.is_some_and(|practice| practice.is_tired(self.world.day() as u32))
    }

    /// Whoever has no work takes what they are best at, and the days are long; whoever mixes does
    /// so only while money is short.
    fn see_to_work(&mut self) {
        let home = &self.world.state.households[&self.home];
        let spare = home.money - home.owed - self.world.weekly_bills(self.home);
        for id in self.ids.clone() {
            let person = &self.world.state.people[&id];
            let Some(job) = &person.job else {
                if self.plan == Plan::Works || spare < 100 {
                    let mut lines = Line::ALL.to_vec();
                    let skill = |line: &Line| line.skill().map_or(1, |s| person.skill(s));
                    lines.sort_by_key(|line| std::cmp::Reverse(skill(line)));
                    let open = |line: &Line| self.world.may_take(person, *line).is_ok();
                    if let Some(line) = lines.into_iter().find(open) {
                        self.say(&Command::TakeJob { person: id, line });
                    }
                }
                continue;
            };
            let hours = match self.plan {
                Plan::Works => Hours::Long,
                _ if spare < 300 => Hours::Long,
                _ => Hours::Full,
            };
            if job.hours != hours {
                self.say(&Command::Hours { person: id, hours });
            }
        }
    }

    fn half_hour(&mut self) {
        let (hour, day) = (self.world.minute() / 60, self.world.day());
        let plan = self.plan;
        if plan == Plan::Nobody || !(9..22).contains(&hour) {
            return;
        }
        if hour == 12 && self.world.minute() % 60 < 30 {
            self.spend();
        }
        if plan == Plan::Keeps {
            for id in self.ids.clone() {
                self.say(&Command::Decline(id));
                let person = &self.world.state.people[&id];
                let out = person
                    .queue
                    .iter()
                    .find(|t| matches!(t.what, Activity::Visit { .. }));
                if let Some(task) = out.map(|t| t.id) {
                    self.say(&Command::Cancel { person: id, task });
                }
            }
        }
        if plan == Plan::Trades || plan == Plan::Mixes {
            self.trade();
        }
        if matches!(plan, Plan::Works | Plan::Mixes) && hour == 10 {
            self.see_to_work();
        }
        // Whoever mixes has guests every other evening and pays for it only while there is money.
        let home = &self.world.state.households[&self.home];
        let spare = home.money - home.owed - self.world.weekly_bills(self.home);
        let asks = match plan {
            Plan::Hosts => day % 7 != 0,
            Plan::Mixes => day % 2 == 1 && spare > 0,
            _ => false,
        };
        // In good time: neighbours nobody plays ask at ten, and then they have something on.
        if asks && hour == 9 && self.world.minute() % 60 < 30 {
            let by = self.ids.iter().copied();
            let by = by.filter(|&id| self.world.state.people[&id].lot().is_some());
            let by: Vec<PersonId> = by.collect();
            let mut guests: Vec<PersonId> = self.world.state.people.keys().copied().collect();
            guests.retain(|id| !self.ids.contains(id));
            let turn = day as usize % guests.len();
            guests.rotate_left(turn);
            if plan == Plan::Mixes {
                // Those they wish to know better first, and then those who like them.
                let keen = |id: &PersonId| {
                    let of = by.iter().map(|b| {
                        let me = &self.world.state.people[b];
                        let wished = me.wish.is_some_and(|w| w.what == Wish::Friend(*id));
                        me.liking(*id) + 100 * i32::from(wished)
                    });
                    std::cmp::Reverse(of.max().unwrap_or(0))
                };
                guests.sort_by_key(keen);
            }
            let mut said = 0;
            for guest in guests {
                if said < 3 && by.iter().any(|&by| self.say(&Command::Ask { by, guest })) {
                    said += 1;
                } else if said < 3 {
                    let why = by.first().map(|&by| self.world.would_come(guest, by));
                    *self.refused.entry(format!("{why:?}")).or_default() += 1;
                }
            }
        }
        if matches!(plan, Plan::Hosts | Plan::Mixes)
            && self.world.expected(self.home, 3).next().is_some()
        {
            // Something better on the evenings with guests.
            self.say(&Command::Fare(Fare::Fine));
        }
        if (18..21).contains(&hour) && self.world.expected(self.home, 2).next().is_none() {
            self.call();
        }
        for id in self.ids.clone() {
            if !self.free(id) {
                continue;
            }
            let guests: Vec<PersonId> = self.world.guests(self.lot).map(|(id, _)| id).collect();
            let person = &self.world.state.people[&id];
            let away = person.visit.map(|visit| visit.with);
            let asked = self.world.expected(self.home, 2).next().is_some();
            let with = away.or_else(|| guests.get(id.0 as usize % guests.len().max(1)).copied());
            if let Some(with) = with {
                let manner = Manner::Listen;
                self.tell(id, Activity::Talk { with, manner });
                continue;
            }
            match plan {
                Plan::Hosts | Plan::Mixes if asked && hour == 17 && self.is_cook(id) => {
                    self.tell(id, Activity::Cook { hob: None });
                }
                Plan::Visits if (10..20).contains(&hour) && day % 2 == u64::from(id.0 % 2) => {
                    self.go_out(id, day);
                }
                Plan::Trades if (15..19).contains(&hour) && day % 3 == u64::from(id.0 % 3) => {
                    self.go_out(id, day);
                }
                Plan::Trades if person.skill(self.world.craft(person)) >= 25 => {
                    let craft = self.world.craft(person);
                    self.practise(id, craft, true);
                }
                Plan::Works => {
                    let skill = person.job.as_ref().and_then(|job| job.line.skill());
                    match skill.filter(|&skill| !self.is_tired(id, skill)) {
                        Some(skill) => self.practise(id, skill, false),
                        None => self.follow(id),
                    }
                }
                Plan::Learns => {
                    let mut all = Skill::ALL;
                    all.sort_by_key(|&skill| {
                        let strives = self.world.strives_for(person, skill);
                        std::cmp::Reverse((strives, person.skill(skill)))
                    });
                    match all.into_iter().find(|&skill| !self.is_tired(id, skill)) {
                        Some(skill) => self.practise(id, skill, false),
                        None => self.follow(id),
                    }
                }
                Plan::Mixes if (14..19).contains(&hour) && day % 4 == u64::from(id.0 % 4) => {
                    self.go_out(id, day);
                }
                _ => self.follow(id),
            }
        }
    }
}

/// What came of the weeks for one household.
#[derive(Clone, Default)]
struct Came {
    name: String,
    money: i32,
    worth: i32,
    mood: i32,
    /// All their skills together.
    skills: i32,
    met: i32,
    /// Pairs of somebody here and somebody of another home on good terms, both ways.
    friends: i32,
    /// How well all those pairs get on, the cooler side counting, from -100 to 100.
    warmth: i32,
    /// Theirs that hang elsewhere.
    abroad: i32,
    /// What others have done for them, less what they did.
    owes: i32,
}

/// What a way of living is judged by, each good by itself. Nothing is added up over them but the
/// rank a way takes in each.
const GOODS: [&str; 5] = ["wealth", "mood", "wishes", "friends", "skills"];

/// The household that was played.
#[derive(Clone, Default)]
struct Mine {
    /// Money and home at the end less those at the start, mood over all the weeks, wishes met,
    /// warmth with the neighbours, and skills gained.
    goods: [i32; 5],
    /// Hours a person and day by what they went to.
    time: BTreeMap<&'static str, f64>,
    /// A week's wages, sales, food and bills.
    book: [i32; 4],
}

struct Result {
    mine: Mine,
    counts: BTreeMap<&'static str, u32>,
    text: String,
}

fn look(world: &World, moods: &BTreeMap<PersonId, i64>, hours: i64) -> Vec<Came> {
    let homes = world.state.households.iter();
    let homes = homes.map(|(&id, home)| {
        let ids: Vec<PersonId> = world.members(id).map(|(id, _)| id).collect();
        let people = || ids.iter().map(|id| &world.state.people[id]);
        let mood: i64 = ids.iter().map(|id| moods[id]).sum();
        let near = world
            .state
            .people
            .iter()
            .filter(|(_, them)| them.household != id);
        let pairs = near.clone().flat_map(|(other, them)| {
            let each = ids.iter().zip(people());
            each.map(move |(mine, me)| me.liking(*other).min(them.liking(*mine)))
        });
        let pairs: Vec<i32> = pairs.collect();
        let friends = near.map(|(other, them)| {
            let both = |(mine, me): &(&PersonId, &Person)| {
                me.liking(*other) >= 40 && them.liking(**mine) >= 40
            };
            ids.iter().zip(people()).filter(both).count()
        });
        let others = world.state.households.keys().filter(|&&other| other != id);
        Came {
            name: home.name.clone(),
            money: home.money - home.owed,
            worth: (world.home_of(id).and_then(|lot| world.lot(lot))).map_or(0, |lot| lot.worth()),
            mood: (mood / hours / ids.len().max(1) as i64) as i32,
            skills: people()
                .map(|p| Skill::ALL.map(|s| p.skill(s)).iter().sum::<i32>())
                .sum(),
            met: people().map(|p| p.met.len() as i32).sum(),
            friends: friends.sum::<usize>() as i32,
            warmth: pairs.iter().sum::<i32>() / pairs.len().max(1) as i32,
            abroad: ids.iter().map(|&p| world.hung_elsewhere(p, id)).sum(),
            owes: others.map(|&other| world.owes(id, other)).sum(),
        }
    });
    homes.collect()
}

/// A street with the first home and three made from the seed.
fn strangers(seed: u64) -> World {
    let mut world = starter::start(seed, ME, Catalogue::own());
    for i in 0..3 {
        let how = if (seed + i).is_multiple_of(4) {
            generate::Home::Bare
        } else {
            generate::Home::Good
        };
        let other = generate::home(seed * 31 + i, how, Catalogue::own());
        let id = *other.state.households.keys().next().expect("a household");
        let text = other.write_home(id, &Album::new()).expect("a home");
        let home = Home::read(&text, world.catalogue()).expect("a sound home");
        let at = world.next_plot(home.lot.size);
        world.settle_home(home, at);
    }
    world
}

/// An evening with guests who were asked, as the household's book and what happens tell it.
#[derive(Default)]
struct Evening {
    asked: usize,
    came: u32,
    food: i32,
    cooked: u32,
    /// How the visits were that ended.
    went: Vec<i8>,
    said: Vec<String>,
}

impl Evening {
    fn begins(world: &World, home: HouseholdId) -> Self {
        Self {
            asked: world.expected(home, 3).count(),
            food: world.state.households[&home].weeks[0].food,
            ..Self::default()
        }
    }

    fn note(&mut self, world: &World, home: HouseholdId, event: &Event) {
        let ours = |id: &PersonId| world.person(*id).is_some_and(|p| p.household == home);
        match event {
            Event::CameOver { host, asked, .. } if *host == home && *asked => self.came += 1,
            Event::WentHome { host, went, .. } if *host == home => self.went.push(*went),
            Event::Done { person, what } if ours(person) => {
                self.cooked += u32::from(matches!(what, Activity::Cook { .. }));
            }
            _ => {}
        }
    }

    fn ends(&self, world: &World, home: HouseholdId) -> String {
        let food = world.state.households[&home].weeks[0].food - self.food;
        let moods: Vec<String> = (world.members(home))
            .map(|(_, p)| format!("{} {}", p.name, p.mood()))
            .collect();
        format!(
            "    evening of day {}: {} asked, {} came, cooked {} times for ${food}, visits {:?}, {}; {}\n",
            world.day(),
            self.asked,
            self.came,
            self.cooked,
            self.went,
            moods.join(", "),
            self.said.join(", ")
        )
    }
}

#[derive(Clone, Copy)]
struct Run {
    plan: Plan,
    seed: u64,
    /// Which home of the street is played.
    home: usize,
    strangers: bool,
    weeks: u64,
}

fn play(run: Run) -> Result {
    let Run {
        plan, seed, weeks, ..
    } = run;
    let mut world = if run.strangers {
        strangers(seed)
    } else {
        starter::street(seed, ME, Catalogue::own())
    };
    let all: Vec<HouseholdId> = world.state.households.keys().copied().collect();
    let home = all[run.home];
    world.join(ME, home).expect("the home is there");
    if plan == Plan::Nobody {
        world.leave(ME);
    }
    let lot = world.home_of(home).expect("a home");
    let ids = world.members(home).map(|(id, _)| id).collect();
    let mut it = Play {
        world,
        plan,
        home,
        lot,
        ids,
        refused: BTreeMap::new(),
    };
    if plan == Plan::Keeps {
        it.say(&Command::Door(Welcome::Nobody));
    }
    let wealth = |world: &World| {
        let home = &world.state.households[&home];
        home.money - home.owed + world.lot(lot).map_or(0, |lot| lot.worth())
    };
    let skills = |world: &World| -> i32 {
        let all = world.members(home);
        all.map(|(_, p)| Skill::ALL.map(|s| p.skill(s)).iter().sum::<i32>())
            .sum()
    };
    let began = (wealth(&it.world), skills(&it.world));
    let mut mine = Mine::default();
    let mut mood = 0;
    let mut evening = Evening::default();
    let mut counts: BTreeMap<&'static str, u32> = BTreeMap::new();
    let mut text = String::new();
    let mut homes = Vec::new();
    for week in 1..=weeks {
        let mut moods: BTreeMap<PersonId, i64> = BTreeMap::new();
        let mut needs: BTreeMap<PersonId, [i32; 7]> = BTreeMap::new();
        for step in 0..7 * DAY {
            if step % (30 * MINUTE) == 0 {
                it.half_hour();
            }
            it.world.step();
            if step % (10 * MINUTE) == 0 {
                let people = it.ids.len() as f64;
                for (_, person) in it.world.members(home) {
                    let what = if person.visit.is_some() {
                        "next door"
                    } else {
                        watch::pastime(&it.world, person)
                    };
                    *mine.time.entry(what).or_default() += 1.0 / 6.0 / people / (7 * weeks) as f64;
                }
            }
            if step % HOUR == 0 {
                for (_, person) in it.world.members(home) {
                    mood += i64::from(person.mood());
                }
                for (&id, person) in &it.world.state.people {
                    *moods.entry(id).or_default() += i64::from(person.mood());
                    let sums = needs.entry(id).or_default();
                    for (sum, need) in sums.iter_mut().zip(Need::ALL) {
                        *sum += person.needs.of(need);
                    }
                }
            }
            let minute = it.world.minute();
            if step % MINUTE == 0 && minute == 17 * 60 {
                evening = Evening::begins(&it.world, home);
            }
            if step % MINUTE == 0 && minute == 23 * 60 + 30 && evening.came > 0 {
                text += &evening.ends(&it.world, home);
            }
            for event in it.world.take_events() {
                evening.note(&it.world, home, &event);
                let what = match event {
                    Event::CameOver { asked: true, .. } => "came as asked",
                    Event::CameOver { .. } => "dropped in",
                    Event::TurnedAway { because, .. } => {
                        *counts.entry("turned away").or_default() += 1;
                        match because {
                            household_sim::street::Closed::NobodyIn => "  nobody in",
                            household_sim::street::Closed::TooOften => "  too often",
                            household_sim::street::Closed::Hour => "  at that hour",
                            _ => "  not welcome",
                        }
                    }
                    Event::WentHome { went: 4.., .. } => "good visits",
                    Event::WentHome { went: ..=-2, .. } => "poor visits",
                    Event::WentHome { .. } => "other visits",
                    Event::DidNotCome { .. } => "did not come",
                    Event::Handed { terms, .. } => match terms {
                        Terms::Give => "given",
                        Terms::Lend => "lent",
                        Terms::Sell => "sold next door",
                    },
                    Event::Offered { .. } => "offered to the player",
                    Event::BroughtBack { .. } => "brought back",
                    Event::Provided { by, .. } | Event::Housed { by, .. }
                        if it.ids.contains(&by) =>
                    {
                        "glad of what they earned"
                    }
                    Event::Furnished { household, kind } => {
                        let home = &it.world.state.households[&household].name;
                        text += &format!("    {home} bought {kind:?} on day {}\n", it.world.day());
                        "bought by themselves"
                    }
                    Event::Fulfilled { person, wish } => {
                        let who = &it.world.state.people[&person].name;
                        text += &format!("    {who}: {wish:?} on day {}\n", it.world.day());
                        match wish {
                            Wish::Guests | Wish::Hung => "wishes from next door",
                            _ => "other wishes",
                        }
                    }
                    Event::Taken { .. } => "taken for debts",
                    _ => continue,
                };
                *counts.entry(what).or_default() += 1;
            }
        }
        homes = look(&it.world, &moods, 7 * 24);
        let last = it.world.state.households[&home].weeks[1];
        for (sum, by) in (mine.book.iter_mut()).zip([last.wages, last.sales, last.food, last.bills])
        {
            *sum += by / weeks as i32;
        }
        for (id, sums) in &needs {
            let name = &it.world.state.people[id].name;
            let sums = Need::ALL.iter().zip(sums);
            let sums: Vec<String> = sums
                .map(|(need, sum)| format!("{need:?} {}", sum / (7 * 24)))
                .collect();
            text += &format!("    {name}: {}\n", sums.join(", "));
        }
        for home in it.world.state.households.values() {
            text += &format!("    {}: last week {:?}\n", home.name, home.weeks[1]);
        }
        for came in &homes {
            text += &format!(
                "  week {week} {:17} money {:5} home {:5} mood {:3} skills {:3} met {:2} friends {} abroad {} owes {:3}\n",
                came.name,
                came.money,
                came.worth,
                came.mood,
                came.skills,
                came.met,
                came.friends,
                came.abroad,
                came.owes
            );
        }
    }
    text += &format!("    refused: {:?}\n", it.refused);
    let world = &it.world;
    let ours = &homes[run.home];
    mine.goods = [
        wealth(world) - began.0,
        (mood / (weeks * 7 * 24) as i64 / it.ids.len() as i64) as i32,
        ours.met,
        ours.warmth,
        skills(world) - began.1,
    ];
    for (id, person) in &world.state.people {
        let name = |id: PersonId| world.person(id).map_or("?", |p| p.name.as_str());
        let known = person.feelings.iter().map(|(&other, f)| {
            let past = f.past.iter().map(|p| format!("{:?} {}", p.deed, p.weight));
            let past: Vec<String> = past.collect();
            format!("{} {} ({})", name(other), f.liking, past.join(", "))
        });
        let wish = person.wish.map(|wished| {
            let (has, of) = world.progress(*id, person, &wished);
            format!("{:?} {has}/{of}", wished.what)
        });
        let known: Vec<String> = known.collect();
        text += &format!("  {} wants {wish:?}; {}\n", person.name, known.join("; "));
    }
    Result { mine, counts, text }
}

/// The rank of each run in each good, from 1 for the best; those alike share theirs.
fn ranks(some: &[&Mine]) -> Vec<[f64; 5]> {
    let rank = |i: usize, good: usize| {
        let mine = some[i].goods[good];
        let better = some.iter().filter(|other| other.goods[good] > mine).count();
        let alike = some
            .iter()
            .filter(|other| other.goods[good] == mine)
            .count();
        better as f64 + (alike as f64 + 1.0) / 2.0
    };
    (0..some.len())
        .map(|i| std::array::from_fn(|good| rank(i, good)))
        .collect()
}

/// For each way: its mean rank in each good and over all, and in how many streets it came out
/// first and last.
fn compare(all: &[(Run, Result)], plans: &[Plan], home: Option<usize>) {
    let mut sums = vec![[0.0; 5]; plans.len()];
    let mut ends = vec![(0, 0); plans.len()];
    let mut streets: Vec<(usize, u64)> = all.iter().map(|(run, _)| (run.home, run.seed)).collect();
    streets.sort_unstable();
    streets.dedup();
    streets.retain(|(at, _)| home.is_none_or(|home| home == *at));
    for &(at, seed) in &streets {
        let of = |plan: &Plan| {
            let mut all = all.iter();
            all.find(|(run, _)| (run.plan, run.home, run.seed) == (*plan, at, seed))
                .map(|(_, came)| &came.mine)
        };
        let some: Vec<&Mine> = plans.iter().filter_map(of).collect();
        let ranks = ranks(&some);
        let over: Vec<f64> = ranks.iter().map(|rank| rank.iter().sum()).collect();
        let first = over.iter().copied().fold(f64::MAX, f64::min);
        let last = over.iter().copied().fold(0.0, f64::max);
        for (i, rank) in ranks.iter().enumerate() {
            sums[i]
                .iter_mut()
                .zip(rank)
                .for_each(|(sum, by)| *sum += by);
            ends[i].0 += i32::from(over[i] == first);
            ends[i].1 += i32::from(over[i] == last);
        }
    }
    let n = streets.len() as f64;
    print!("{:10}", "rank in");
    GOODS.iter().for_each(|good| print!(" {good:>8}"));
    println!(" {:>8} {:>7} {:>7}   of {n}", "all", "first", "last");
    for (i, plan) in plans.iter().enumerate() {
        print!("{:10}", format!("{plan:?}"));
        sums[i].iter().for_each(|sum| print!(" {:8.1}", sum / n));
        let over = sums[i].iter().sum::<f64>() / 5.0 / n;
        println!(" {over:8.2} {:7} {:7}", ends[i].0, ends[i].1);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let after = |name: &str| {
        let at = args.iter().position(|a| a == name)?;
        args.get(at + 1).cloned()
    };
    let is = |name: &str| args.iter().any(|a| a == name);
    let numbers: Vec<u64> = args.iter().map_while(|a| a.parse().ok()).collect();
    let weeks = numbers.first().copied().unwrap_or(4);
    let seeds = numbers.get(1).copied().unwrap_or(3);
    let from: u64 = after("--from").and_then(|a| a.parse().ok()).unwrap_or(1);
    let one: Option<usize> = after("--home").and_then(|a| a.parse().ok());
    let only = after("--only");
    let plans: Vec<Plan> = (PLANS.into_iter())
        .filter(|plan| {
            let name = format!("{plan:?}");
            (only.as_ref()).is_none_or(|only| only.split(',').any(|one| one == name))
        })
        .collect();
    let mut runs: Vec<Run> = Vec::new();
    for home in (0..4).filter(|home| one.is_none_or(|one| one == *home)) {
        for &plan in &plans {
            runs.extend((from..from + seeds).map(|seed| Run {
                plan,
                seed,
                home,
                strangers: is("--strangers"),
                weeks,
            }));
        }
    }
    // Four at a time: others work on this computer as well.
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<(usize, Result)>> = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                while let Some(&run) = runs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let at = runs.iter().position(|other| {
                        (other.plan, other.seed, other.home) == (run.plan, run.seed, run.home)
                    });
                    let came = play(run);
                    let mut done = done.lock().expect("nobody gave up");
                    done.push((at.expect("it is one of them"), came));
                }
            });
        }
    });
    let mut done = done.into_inner().expect("nobody gave up");
    done.sort_by_key(|(at, _)| *at);
    let all: Vec<(Run, Result)> = (done.into_iter())
        .map(|(at, came)| (runs[at], came))
        .collect();
    if is("--each") {
        for (run, came) in &all {
            println!(
                "{:?} seed {} home {}\n{}",
                run.plan, run.seed, run.home, came.text
            );
        }
    }
    let habits: Vec<Plan> = HABITS.into_iter().filter(|p| plans.contains(p)).collect();
    let more: Vec<Plan> = (habits.iter().copied())
        .chain(plans.contains(&Plan::Mixes).then_some(Plan::Mixes))
        .collect();
    println!(
        "after {weeks} weeks, seeds {from} to {}{}",
        from + seeds - 1,
        if is("--strangers") {
            ", next to strangers"
        } else {
            ""
        }
    );
    for home in (0..4).filter(|home| one.is_none_or(|one| one == *home)) {
        println!("\nhome {home}");
        println!(
            "{:9} wealth mood wishes friends skills | wages sales  food bills | time a day",
            ""
        );
        for &plan in &plans {
            let some: Vec<&Result> = (all.iter())
                .filter(|(run, _)| run.plan == plan && run.home == home)
                .map(|(_, came)| came)
                .collect();
            let n = some.len() as f64;
            let mean = |what: &dyn Fn(&Mine) -> f64| {
                some.iter().map(|came| what(&came.mine)).sum::<f64>() / n
            };
            let good = |i: usize| mean(&|mine| f64::from(mine.goods[i]));
            let book = |i: usize| mean(&|mine| f64::from(mine.book[i]));
            let mut times: Vec<&str> = Vec::new();
            some.iter()
                .for_each(|came| times.extend(came.mine.time.keys()));
            times.sort_unstable();
            times.dedup();
            let times: Vec<String> = (times.iter())
                .map(|what| {
                    let hours = mean(&|mine| mine.time.get(what).copied().unwrap_or(0.0));
                    format!("{what} {hours:.1}")
                })
                .collect();
            println!(
                "{:9} {:6.0} {:4.0} {:6.1} {:7.0} {:6.0} | {:5.0} {:5.0} {:5.0} {:5.0} | {}",
                format!("{plan:?}"),
                good(0),
                good(1),
                good(2),
                good(3),
                good(4),
                book(0),
                book(1),
                book(2),
                book(3),
                times.join(", ")
            );
            if is("--counts") {
                let mut sums: BTreeMap<&str, u32> = BTreeMap::new();
                for (what, n) in some.iter().flat_map(|came| &came.counts) {
                    *sums.entry(what).or_default() += n;
                }
                let words: Vec<String> = (sums.iter())
                    .map(|(what, &k)| {
                        format!("{} {:.1}", what.trim(), f64::from(k) / n / weeks as f64)
                    })
                    .collect();
                println!("          a week: {}", words.join(", "));
            }
        }
        if habits.len() > 1 {
            compare(&all, &habits, Some(home));
        }
    }
    if habits.len() > 1 && one.is_none() {
        println!("\nthe habits among each other, all homes");
        compare(&all, &habits, None);
        println!("\nand with whoever mixes them");
        compare(&all, &more, None);
    }
}
