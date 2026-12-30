//! Plays the first home of a street by one way of living with neighbours each, for some weeks, and
//! says what becomes of the household and of the street; and once lets nobody play.
//!
//! `cargo run --release -p household-sim --example street -- [weeks] [seeds] [--each]`

use household_sim::catalogue::{Need, Skill};
use household_sim::home::{HouseholdId, LotId, ObjectId, ThingKind};
use household_sim::pass::Terms;
use household_sim::person::{DAY, HOUR, MINUTE, Person, PersonId, Shun};
use household_sim::purse::Fare;
use household_sim::street::Welcome;
use household_sim::task::{Activity, Manner};
use household_sim::wish::Wish;
use household_sim::{Catalogue, Command, Event, PlayerId, World, starter};
use std::collections::BTreeMap;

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
}

const PLANS: [Plan; 5] = [
    Plan::Nobody,
    Plan::Keeps,
    Plan::Hosts,
    Plan::Visits,
    Plan::Trades,
];

struct Play {
    world: World,
    plan: Plan,
    home: HouseholdId,
    lot: LotId,
    ids: Vec<PersonId>,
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
                self.tell(id, Activity::Cook { hob: None });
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
        let work = person.job.as_ref().map(|job| job.line);
        let craft = self.world.craft(person);
        let good = person.skill(craft) >= 45;
        match wish {
            Wish::Skill(skill, _) => self.practise(id, skill, false),
            Wish::Post(line, _) => {
                if work != Some(line) {
                    self.say(&Command::TakeJob { person: id, line });
                }
                if let Some(skill) = line.skill() {
                    self.practise(id, skill, false);
                }
            }
            Wish::Show | Wish::Hung => self.practise(id, craft, good),
            Wish::Audience => self.practise(id, Skill::Music, false),
            Wish::Table | Wish::Guests => {
                if self.world.minute() / 60 == 17 {
                    self.tell(id, Activity::Cook { hob: None });
                }
            }
            Wish::Friend(with) => {
                let manner = Manner::Listen;
                self.tell(id, Activity::Talk { with, manner });
            }
            Wish::Room => {}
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

    fn half_hour(&mut self) {
        let (hour, day) = (self.world.minute() / 60, self.world.day());
        let plan = self.plan;
        if plan == Plan::Nobody || !(9..22).contains(&hour) {
            return;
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
        if plan == Plan::Trades {
            self.trade();
        }
        if plan == Plan::Hosts && hour == 11 && day % 7 != 0 {
            let by = self.ids.iter().copied();
            let by = by.filter(|&id| self.world.state.people[&id].lot().is_some());
            let by: Vec<PersonId> = by.collect();
            let mut guests: Vec<PersonId> = self.world.state.people.keys().copied().collect();
            guests.retain(|id| !self.ids.contains(id));
            let turn = day as usize % guests.len();
            guests.rotate_left(turn);
            let mut said = 0;
            for guest in guests {
                if said < 3 && by.iter().any(|&by| self.say(&Command::Ask { by, guest })) {
                    said += 1;
                }
            }
        }
        if plan == Plan::Hosts {
            // Something better on the evenings with guests only.
            let guests = self.world.expected(self.home, 3).next().is_some();
            let fare = if guests { Fare::Fine } else { Fare::Good };
            self.say(&Command::Fare(fare));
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
                Plan::Hosts if asked && hour == 17 => {
                    self.tell(id, Activity::Cook { hob: None });
                }
                Plan::Visits if (10..20).contains(&hour) && day % 2 == u64::from(id.0 % 2) => {
                    self.go_out(id, day);
                }
                Plan::Trades if (15..19).contains(&hour) && day % 3 == u64::from(id.0 % 3) => {
                    self.go_out(id, day);
                }
                Plan::Trades if person.skill(Skill::Painting) >= 25 => self.at(id, "easel", 1),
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

struct Result {
    homes: Vec<Came>,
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

fn play(plan: Plan, seed: u64, weeks: u64) -> Result {
    let mut world = starter::street(seed, ME, Catalogue::own());
    let home = world.state.players[&ME].household;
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
    };
    if plan == Plan::Keeps {
        it.say(&Command::Door(Welcome::Nobody));
    }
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
            if step % HOUR == 0 {
                for (&id, person) in &it.world.state.people {
                    *moods.entry(id).or_default() += i64::from(person.mood());
                    let sums = needs.entry(id).or_default();
                    for (sum, need) in sums.iter_mut().zip(Need::ALL) {
                        *sum += person.needs.of(need);
                    }
                }
            }
            for event in it.world.take_events() {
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
    let world = &it.world;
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
    Result {
        homes,
        counts,
        text,
    }
}

fn main() {
    let numbers: Vec<u64> = std::env::args().filter_map(|a| a.parse().ok()).collect();
    let weeks = numbers.first().copied().unwrap_or(4);
    let seeds = numbers.get(1).copied().unwrap_or(3);
    let each = std::env::args().any(|a| a == "--each");
    let mut runs: Vec<(Plan, u64)> = Vec::new();
    for plan in PLANS {
        runs.extend((1..=seeds).map(|seed| (plan, seed)));
    }
    let mut all: Vec<(Plan, u64, Result)> = Vec::new();
    // Four at a time: others work on this computer as well.
    for some in runs.chunks(4) {
        std::thread::scope(|scope| {
            let runs = some.iter().map(|&(plan, seed)| {
                let run = scope.spawn(move || play(plan, seed, weeks));
                (plan, seed, run)
            });
            let runs: Vec<_> = runs.collect();
            for (plan, seed, run) in runs {
                all.push((plan, seed, run.join().expect("the weeks pass")));
            }
        });
    }
    if each {
        for (plan, seed, came) in &all {
            println!("{plan:?} seed {seed}\n{}", came.text);
        }
    }
    println!("after {weeks} weeks, {seeds} times each");
    println!(
        "{:28} money   home  mood skills   met friends warmth abroad  owes",
        ""
    );
    for plan in PLANS {
        let some: Vec<&Result> = (all.iter().filter(|(p, ..)| *p == plan))
            .map(|(.., came)| came)
            .collect();
        for i in 0..some[0].homes.len() {
            let mean = |what: &dyn Fn(&Came) -> i32| {
                let sum: i32 = some.iter().map(|came| what(&came.homes[i])).sum();
                f64::from(sum) / some.len() as f64
            };
            println!(
                "{:8} {:19} {:5.0} {:6.0} {:5.0} {:6.0} {:5.1} {:7.1} {:6.0} {:6.1} {:5.1}",
                if i == 0 {
                    format!("{plan:?}")
                } else {
                    String::new()
                },
                some[0].homes[i].name,
                mean(&|c| c.money),
                mean(&|c| c.worth),
                mean(&|c| c.mood),
                mean(&|c| c.skills),
                mean(&|c| c.met),
                mean(&|c| c.friends),
                mean(&|c| c.warmth),
                mean(&|c| c.abroad),
                mean(&|c| c.owes),
            );
        }
        let mut sums: BTreeMap<&str, u32> = BTreeMap::new();
        for (what, n) in some.iter().flat_map(|came| &came.counts) {
            *sums.entry(what).or_default() += n;
        }
        let a_week = weeks as f64 * some.len() as f64;
        let words: Vec<String> = (sums.iter())
            .map(|(what, &n)| format!("{} {:.1}", what.trim(), f64::from(n) / a_week))
            .collect();
        println!("         a week: {}\n", words.join(", "));
    }
}
