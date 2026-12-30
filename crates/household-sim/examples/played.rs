//! Plays the first home for some weeks by one plan each and says how far the plans drift apart.
//!
//! `cargo run --release -p household-sim --example played -- [weeks] [seeds] [--each]`

use household_sim::catalogue::Skill;
use household_sim::person::{DAY, HOUR, MINUTE, Person, PersonId};
use household_sim::purse::Fare;
use household_sim::task::{Activity, Manner};
use household_sim::wish::Wish;
use household_sim::work::{Hours, Line};
use household_sim::{Catalogue, Command, Event, ObjectId, PlayerId, World, starter};

const ME: PlayerId = PlayerId(1);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Plan {
    /// Nobody plays.
    Alone,
    /// Every free hour before the television.
    Idle,
    /// All work, long days, and what is painted is sold.
    Earn,
    /// Every free hour at the books, the easel or the stove.
    Practice,
    /// Every free hour with each other, and nobody works long.
    Together,
    /// What each of them wants, as far as it goes.
    Wishes,
}

const PLANS: [Plan; 6] = [
    Plan::Alone,
    Plan::Idle,
    Plan::Earn,
    Plan::Practice,
    Plan::Together,
    Plan::Wishes,
];

fn find(world: &World, kind: &str) -> Option<ObjectId> {
    let lot = world.state.lots.values().next()?;
    let mut all = lot.objects.iter();
    all.find(|(_, o)| o.kind.as_str() == kind)
        .map(|(&id, _)| id)
}

fn tell(world: &mut World, person: PersonId, what: Activity) -> bool {
    world.apply(ME, &Command::Order { person, what }).is_ok()
}

fn at(world: &mut World, person: PersonId, kind: &str, offer: u8) {
    if let Some(object) = find(world, kind) {
        tell(world, person, Activity::Use { object, offer });
    }
}

/// Has somebody practise a skill, with a lesson where one is to be had.
fn practise(world: &mut World, id: PersonId, skill: Skill, keeps: bool) {
    let others: Vec<PersonId> = world.state.people.keys().copied().collect();
    for with in others.into_iter().filter(|&other| other != id) {
        let person = &world.state.people[&id];
        let same = world.lesson(&world.state.people[&with], person) == Some(skill);
        let tired = person.shuns(household_sim::person::Shun::Person(with), world.state.step);
        let manner = Manner::Learn;
        if same && !tired && tell(world, id, Activity::Talk { with, manner }) {
            return;
        }
    }
    match skill {
        Skill::Cooking => {
            tell(world, id, Activity::Cook { hob: None });
        }
        Skill::Painting => at(world, id, "easel", u8::from(keeps)),
        Skill::Learning => at(world, id, "bookshelf", 0),
        Skill::Music => at(world, id, "guitar", 0),
        Skill::Woodwork => at(world, id, "workbench", u8::from(keeps)),
        // Whatever there is to do for it: the rest is refused.
        Skill::Gardening => (0..3).for_each(|offer| at(world, id, "vegetable-bed", offer)),
    }
}

fn begin(world: &mut World, plan: Plan, ids: &[PersonId]) {
    let mut say = |command| {
        let _ = world.apply(ME, &command);
    };
    match plan {
        Plan::Earn => {
            say(Command::TakeJob {
                person: ids[2],
                line: Line::Signs,
            });
            for &person in ids {
                let hours = Hours::Long;
                say(Command::Hours { person, hours });
            }
            say(Command::Fare(Fare::Plain));
        }
        Plan::Together => {
            for &person in ids {
                let hours = Hours::Short;
                say(Command::Hours { person, hours });
            }
            say(Command::Fare(Fare::Fine));
        }
        _ => {}
    }
}

fn hour(world: &mut World, plan: Plan, ids: &[PersonId]) {
    let hour = world.minute() / 60;
    // A meal that is ready is eaten together.
    if matches!(plan, Plan::Together | Plan::Wishes) && (18..21).contains(&hour) {
        let lot = world.state.lots.values().next().expect("a home");
        let meal = lot.things.iter().find(|(_, thing)| {
            matches!(thing.kind, household_sim::home::ThingKind::Meal { portions, .. } if portions >= 2)
        });
        if let Some(meal) = meal.map(|(&id, _)| id) {
            for &id in ids {
                let person = &world.state.people[&id];
                let eats = person
                    .queue
                    .iter()
                    .any(|t| matches!(t.what, Activity::Eat { .. }));
                if person.lot().is_some() && !eats {
                    tell(world, id, Activity::Eat { meal });
                }
            }
            return;
        }
    }
    for (i, &id) in ids.iter().enumerate() {
        let person = &world.state.people[&id];
        if person.lot().is_none()
            || person.queue.iter().any(|t| t.by.is_some())
            || person.needs.worst().1 < 38
            || world.is_asleep(person)
            || !(9..22).contains(&hour)
        {
            continue;
        }
        match plan {
            Plan::Alone => {}
            Plan::Idle => at(world, id, "television", 0),
            Plan::Earn => at(world, id, "easel", 0),
            Plan::Practice => {
                let skill = [Skill::Learning, Skill::Cooking, Skill::Painting][i];
                practise(world, id, skill, false);
            }
            Plan::Together if hour == 17 => {
                tell(world, id, Activity::Cook { hob: None });
            }
            Plan::Together => {
                let with = ids[(i + 1 + hour as usize % 2) % ids.len()];
                let manner = Manner::Listen;
                tell(world, id, Activity::Talk { with, manner });
            }
            Plan::Wishes => follow(world, id, ids),
        }
    }
}

/// What a player who wants somebody's wish to come true tells them.
fn follow(world: &mut World, id: PersonId, ids: &[PersonId]) {
    let person: &Person = &world.state.people[&id];
    let Some(wish) = person.wish.map(|wished| wished.what) else {
        return;
    };
    let work = person.job.as_ref().map(|job| job.line);
    match wish {
        Wish::Skill(skill, _) => practise(world, id, skill, false),
        Wish::Post(line, _) => {
            if work != Some(line) {
                let _ = world.apply(ME, &Command::TakeJob { person: id, line });
            }
            if let Some(skill) = line.skill() {
                practise(world, id, skill, false);
            }
        }
        Wish::Show => {
            let craft = world.craft(&world.state.people[&id]);
            let good = world.state.people[&id].skill(craft) >= 45;
            practise(world, id, craft, good);
        }
        Wish::Audience => practise(world, id, Skill::Music, false),
        Wish::Table => {
            if world.minute() / 60 == 17 {
                tell(world, id, Activity::Cook { hob: None });
            }
        }
        Wish::Friend(with) => {
            let manner = Manner::Listen;
            tell(world, id, Activity::Talk { with, manner });
        }
        // A room is built, not told; here only when there is money to spare. And this home stands
        // alone: `--example street` has the neighbours.
        Wish::Room | Wish::Guests | Wish::Hung => {
            let _ = ids;
        }
    }
}

#[derive(Default)]
struct Came {
    line: String,
    money: i32,
    worth: i32,
    mood: i32,
    met: usize,
}

fn play(plan: Plan, seed: u64, weeks: u64) -> Came {
    let mut came = Came::default();
    let mut world = starter::start(seed, ME, Catalogue::own());
    let ids: Vec<PersonId> = world.state.people.keys().copied().collect();
    begin(&mut world, plan, &ids);
    let mut taken = 0;
    for week in 1..=weeks {
        let mut mood = 0;
        for step in 0..7 * DAY {
            if step % (30 * MINUTE) == 0 {
                hour(&mut world, plan, &ids);
            }
            world.step();
            if step % HOUR == 0 {
                mood += world.state.people.values().map(|p| p.mood()).sum::<i32>();
            }
        }
        let events = world.take_events();
        taken += events
            .iter()
            .filter(|e| matches!(e, Event::Taken { .. }))
            .count();
        if week != 1 && week != weeks {
            continue;
        }
        let home = world.state.households.values().next().expect("a household");
        let lot = world.state.lots.values().next().expect("a home");
        let people: Vec<String> = (ids.iter())
            .map(|id| {
                let p = &world.state.people[id];
                let others = ids.iter().filter(|other| *other != id);
                let likes: Vec<String> = others.map(|&o| p.liking(o).to_string()).collect();
                let skills = Skill::ALL.map(|skill| p.skill(skill).to_string());
                let work = p.job.as_ref().map_or("-".into(), |job| {
                    format!("{} {}", job.title(), job.standing)
                });
                let wish = p.wish.map_or("-".into(), |wished| {
                    let (has, of) = world.progress(*id, p, &wished);
                    format!("{:?} {has}/{of}", wished.what)
                });
                format!(
                    "\n    {} c/p/l/m/w/g {}, likes {}, {work}, met {}, wants {wish}",
                    p.name,
                    skills.join("/"),
                    likes.join("/"),
                    p.met.len()
                )
            })
            .collect();
        (came.money, came.worth) = (home.money - home.owed, lot.worth());
        came.mood = mood / (7 * 24 * 3);
        came.met = world.state.people.values().map(|p| p.met.len()).sum();
        came.line += &format!(
            "{plan:?} seed {seed} week {week}: money {}, mood {}, bills {}, wages {}, taken {taken}{}\n",
            came.money,
            came.mood,
            world.weekly_bills(*world.state.households.keys().next().expect("one")),
            world.weekly_wages(*world.state.households.keys().next().expect("one")),
            people.concat()
        );
    }
    came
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
    // Four at a time: others work on this computer as well.
    let mut all: Vec<(Plan, Came)> = Vec::new();
    for some in runs.chunks(4) {
        std::thread::scope(|scope| {
            let runs = some.iter().map(|&(plan, seed)| {
                let run = scope.spawn(move || play(plan, seed, weeks));
                (plan, run)
            });
            let runs: Vec<_> = runs.collect();
            for (plan, run) in runs {
                all.push((plan, run.join().expect("the weeks pass")));
            }
        });
    }
    if each {
        all.iter().for_each(|(_, came)| print!("{}", came.line));
    }
    println!(
        "after {weeks} weeks, {seeds} times each: money, home, mood in the last week, wishes met"
    );
    for plan in PLANS {
        let of = |what: &dyn Fn(&Came) -> i32| {
            let some: Vec<i32> = (all.iter().filter(|(p, _)| *p == plan))
                .map(|(_, came)| what(came))
                .collect();
            some.iter().sum::<i32>() * 10 / some.len().max(1) as i32
        };
        let met = of(&|came| came.met as i32);
        println!(
            "{:9} {:6} {:6} {:4} {:3}.{}",
            format!("{plan:?}"),
            of(&|came| came.money) / 10,
            of(&|came| came.worth) / 10,
            of(&|came| came.mood) / 10,
            met / 10,
            met % 10
        );
    }
}
