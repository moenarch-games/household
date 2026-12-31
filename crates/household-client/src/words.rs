//! What is said about people and things: what somebody is doing, what comes next, why, and what
//! troubles them. Always on the screen, so short.

use household_sim::build::Build;
use household_sim::catalogue::{Kind, Need, Service, Skill};
use household_sim::circle::{CUT_OFF, Circle, Rule};
use household_sim::evening::{Held, Thanks};
use household_sim::family::Kin;
use household_sim::feast::Feast;
use household_sim::grow::Ground;
use household_sim::home::{HouseholdId, LotId, ThingKind};
use household_sim::music::PLEASES;
use household_sim::pass::Terms;
use household_sim::person::{DAY, Deed, LOW, MINUTE, Moment, Person, PersonId, Trait, Whereabouts};
use household_sim::purse::Fare;
use household_sim::street::{Closed, Welcome};
use household_sim::survey::Trouble;
use household_sim::task::{Activity, Manner, Setback, Step, Task, Why};
use household_sim::wish::{
    ABROAD, CHARM, CLOSE, CONCERTS, DINNERS, EVENINGS, GOOD, PICTURES, Wish,
};
use household_sim::work::{Hours, Line, Mark};
use household_sim::world::{Household, World};

pub fn need(need: Need) -> &'static str {
    match need {
        Need::Food => "Food",
        Need::Sleep => "Sleep",
        Need::Wash => "Clean",
        Need::Toilet => "Toilet",
        Need::Fun => "Joy",
        Need::Company => "Company",
        Need::Ease => "Ease",
    }
}

fn lacking(need: Need) -> &'static str {
    match need {
        Need::Food => "hungry",
        Need::Sleep => "tired",
        Need::Wash => "feels grubby",
        Need::Toilet => "needs the toilet",
        Need::Fun => "bored",
        Need::Company => "wants company",
        Need::Ease => "wants to sit down",
    }
}

pub fn trait_name(one: Trait) -> &'static str {
    match one {
        Trait::Sociable => "sociable",
        Trait::Reserved => "reserved",
        Trait::Tidy => "tidy",
        Trait::Careless => "careless",
        Trait::Bookish => "bookish",
        Trait::Gourmand => "loves food",
        Trait::EarlyRiser => "early riser",
        Trait::NightOwl => "night owl",
        Trait::Creative => "creative",
        Trait::Restless => "restless",
    }
}

fn moment(what: Moment) -> &'static str {
    match what {
        Moment::GoodTalk => "had a good talk",
        Moment::BadTalk => "a talk went badly",
        Moment::GoodMeal => "ate well",
        Moment::PlainMeal => "the food was poor",
        Moment::AteStanding => "had to eat standing",
        Moment::SleptWell => "slept well",
        Moment::SleptBadly => "slept badly",
        Moment::SleptOnFloor => "slept on the floor",
        Moment::Woken => "was woken up",
        Moment::Watched => "had no privacy",
        Moment::Accident => "did not get to the toilet",
        Moment::NiceRoom => "likes this room",
        Moment::Mess => "the room is a mess",
        Moment::Paid => "was paid",
        Moment::MissedWork => "missed a day",
        Moment::Sold => "sold something they made",
        Moment::Alone => "feels alone",
        Moment::Fulfilled => "has got what they wished for",
        Moment::Farther => "is getting somewhere",
        Moment::Stuck => "gets nowhere with their wish",
        Moment::GladFor => "is glad for somebody",
        Moment::SteppedUp => "got on at work",
        Moment::SteppedDown => "was set back at work",
        Moment::AteTogether => "ate with everybody",
        Moment::Debts => "worries about the debts",
        Moment::AmongFriends => "lives with a friend",
        Moment::BadBlood => "lives with somebody they cannot stand",
        Moment::TurnedAway => "stood before a closed door",
        Moment::GoodVisit => "had a good time next door",
        Moment::PoorVisit => "was a poorly kept guest",
        Moment::HadGuests => "liked having somebody in",
        Moment::Overrun => "would rather have had their peace",
        Moment::Valued => "has something of theirs next door",
        Moment::FriendNearby => "has a friend close by",
        Moment::GoodEvening => "had a good evening with guests",
        Moment::GoodDay => "had a good day at work",
        Moment::NoEveningOff => "would like an evening without guests",
        Moment::Better => "has become better at something",
        Moment::Helped => "was done a good turn by a guest",
        Moment::Heard => "was listened to",
        Moment::Harvested => "brought in a harvest",
        Moment::CastOut => "was cast out",
        Moment::Family => "is glad for the family",
        Moment::WellSpent => "knows what they work for",
        Moment::KeptHome => "keeps a home for those they love",
        Moment::FedWell => "put a good dinner on the table",
        Moment::Parted => "is alone again",
        Moment::Missing => "misses somebody of the family",
        Moment::SeenAgain => "had time for family again",
        Moment::Celebrated => "was thought of on their day",
        Moment::Feasted => "sat round a cake with the others",
        Moment::Forgotten => "nobody thought of their day",
    }
}

pub fn manner(manner: Manner) -> &'static str {
    match manner {
        Manner::Chat => "Chat",
        Manner::Joke => "Joke",
        Manner::Listen => "Ask how they are",
        Manner::Quarrel => "Have it out",
        Manner::Teach => "Show them how",
        Manner::Learn => "Have it shown",
        Manner::Court => "Say what they mean to you",
        Manner::Propose => "Ask them to marry",
        Manner::Congratulate => "Congratulate",
    }
}

pub fn skill(skill: Skill) -> &'static str {
    match skill {
        Skill::Cooking => "Cooking",
        Skill::Painting => "Painting",
        Skill::Learning => "Learning",
        Skill::Music => "Music",
        Skill::Woodwork => "Woodwork",
        Skill::Gardening => "Gardening",
    }
}

pub fn circle(circle: Circle) -> &'static str {
    match circle {
        Circle::Street => "Neighbours' round",
        Circle::Choir => "Choir",
        Circle::Garden => "Garden club",
        Circle::Football => "Football team",
    }
}

/// What somebody is to another.
pub fn kin(kin: Kin) -> &'static str {
    match kin {
        Kin::Partner => "their partner",
        Kin::Spouse => "married to them",
        Kin::Parent => "their parent",
        Kin::Child => "their child",
        Kin::Sibling => "their sibling",
    }
}

/// How somebody stands with others, as they would say it.
pub fn standing(standing: i32) -> &'static str {
    match standing {
        ..-10 => "hardly wanted",
        -10..0 => "talked about",
        0..15 => "put up with",
        15..35 => "well liked",
        _ => "one of them",
    }
}

pub fn rule(rule: Rule) -> &'static str {
    match rule {
        Rule::Quiet => "Quiet at ten",
        Rule::Dinner => "All to dinner",
        Rule::Dishes => "Clear up",
    }
}

/// What somebody did who did not keep to a rule.
pub fn broke(rule: Rule) -> &'static str {
    match rule {
        Rule::Quiet => "is loud after ten",
        Rule::Dinner => "does not come to dinner",
        Rule::Dishes => "leaves the plate standing",
    }
}

/// What somebody wishes for: "good dinners with everybody".
pub fn wish(world: &World, what: Wish) -> String {
    match what {
        Wish::Belong(of) => format!("to be one of the {}", circle(of).to_lowercase()),
        Wish::Regard => "to be well thought of on the street".into(),
        Wish::Room => "a fine room of their own".into(),
        Wish::Family => "to found a family".into(),
        Wish::Show => "good things of their own making here".into(),
        Wish::Table => "good dinners with everybody".into(),
        Wish::Friend(other) => {
            let name = world.person(other).map_or("somebody", |p| &p.name);
            format!("to be close to {name}")
        }
        Wish::Guests => "good dinners with guests".into(),
        Wish::Hung => "to have their work in other homes".into(),
        Wish::Audience => "to be listened to when they play".into(),
    }
}

/// What the wish needs next.
pub fn wish_needs(world: &World, id: PersonId, person: &Person) -> String {
    let Some(wished) = person.wish else {
        return "nothing in particular".into();
    };
    let (has, of) = world.progress(id, person, &wished);
    match wished.what {
        Wish::Belong(circle) if !person.circles.contains(&circle) => {
            "to join them first: see Circles".into()
        }
        Wish::Belong(_) => format!("to be there, and be liked there: {has} of {of}"),
        Wish::Regard => format!("{has} of {of} neighbours to think well of them"),
        Wish::Room => format!("sleep alone in a room with charm {CHARM}"),
        Wish::Family => match person.partner() {
            None => "somebody to share their life with: be fond of each other, and say so".into(),
            Some((_, Kin::Spouse)) => "a child".into(),
            Some(_) => "to marry: be close, and ask".into(),
        },
        Wish::Show => format!("{has} of {PICTURES} are here, quality {GOOD} or more"),
        Wish::Audience => {
            let plays = person.skill(Skill::Music);
            if plays < PLEASES {
                format!("music {plays} of {PLEASES}, and somebody who listens")
            } else {
                let days = wished.count;
                format!("{days} of {CONCERTS} days with somebody listening")
            }
        }
        Wish::Table => format!("{has} of {DINNERS}: all in one room, quality {GOOD}"),
        Wish::Guests => format!(
            "{has} of {EVENINGS}: a guest at the table, quality {GOOD}, not two evenings running"
        ),
        Wish::Hung => format!("{has} of {ABROAD} are next door, quality {GOOD} or more"),
        Wish::Friend(_) => format!("both think well of each other: {has} of {CLOSE}"),
    }
}

/// What somebody remembers another for.
pub fn deed(deed: Deed) -> &'static str {
    match deed {
        Deed::TalkedWell => "good talks",
        Deed::TalkedBadly => "a bad talk",
        Deed::CookedWell => "cooks well for them",
        Deed::CookedBadly => "cooks badly",
        Deed::LeftDishes => "left the dishes",
        Deed::Woke => "woke them up",
        Deed::Taught => "showed them something",
        Deed::HadThemIn => "good evenings there",
        Deed::AteTogether => "dinners together",
        Deed::PoorWelcome => "a poor welcome",
        Deed::CameOver => "came to see them",
        Deed::TurnedAway => "sent them away",
        Deed::StoodUp => "asked them and was out",
        Deed::DidNotCome => "did not come",
        Deed::GaveSomething => "gave them something",
        Deed::LentSomething => "lent them something",
        Deed::WantedMoney => "wanted money for it",
        Deed::PutInAWord => "spoke for them at work",
        Deed::WorkedTogether => "days at the same work or school",
        Deed::ProvidedFor => "worked for something of theirs",
        Deed::PlayedWell => "plays well for them",
        Deed::PlayedBadly => "practises in their ears",
        Deed::PlayedTogether => "played together",
        Deed::MetInCircle => "is always there",
        Deed::StayedAway => "stays away",
        Deed::BrokeRule => "does not keep to the rules",
        Deed::KeptInTouch => "keeps in touch",
        Deed::NoTime => "never has time for them",
        Deed::ThoughtOfDay => "thought of their day",
        Deed::ForgotDay => "forgot their day",
    }
}

pub fn feast(what: Feast) -> &'static str {
    match what {
        Feast::Birthday => "birthday",
        Feast::Wedding => "wedding day",
    }
}

/// The next day there is to celebrate about somebody: "birthday tomorrow".
pub fn next_feast(world: &World, person: &Person) -> String {
    let (what, days) = world.next_feast(person);
    let what = feast(what);
    match days {
        0 => format!("{what} today"),
        1 => format!("{what} tomorrow"),
        days => format!("{what} in {days} days"),
    }
}

/// What a relative is to somebody, when their day is if it is near, and for how long they have had
/// no time for each other.
pub fn tie(world: &World, person: &Person, other: PersonId) -> Option<String> {
    let mut kin = kin(*person.kin.get(&other)?).to_owned();
    if let Some(other) = (world.person(other)).filter(|other| world.next_feast(other).1 <= 3) {
        kin = format!("{kin}, {}", next_feast(world, other));
    }
    Some(match world.apart(person, other) {
        Some(1) => format!("{kin}, in touch yesterday"),
        Some(days @ 2..) => format!("{kin}, {days} days without a word"),
        _ => kin,
    })
}

/// What somebody remembers another for, what weighs most first, after what the other is to them.
pub fn past(person: &Person, other: PersonId, tie: Option<String>) -> String {
    let feeling = person.feelings.get(&other);
    let mut all = feeling.map_or(Vec::new(), |feeling| feeling.past.clone());
    all.sort_by_key(|past| -past.weight.abs());
    let all = all.iter().take(3).map(|past| deed(past.deed).to_owned());
    let all: Vec<String> = tie.into_iter().chain(all).collect();
    if all.is_empty() {
        "nothing between them yet".into()
    } else {
        all.join(", ")
    }
}

pub fn household(world: &World, id: HouseholdId) -> String {
    let home = world.state.households.get(&id);
    home.map_or("somebody".into(), |home| home.name.clone())
}

pub fn terms(terms: Terms) -> &'static str {
    match terms {
        Terms::Give => "Give",
        Terms::Lend => "Lend",
        Terms::Sell => "Sell",
    }
}

pub fn welcome(welcome: Welcome) -> &'static str {
    match welcome {
        Welcome::Anybody => "Anybody",
        Welcome::Friends => "Whom we like",
        Welcome::Nobody => "Nobody",
    }
}

/// Why nobody would let somebody in.
pub fn closed(because: Closed) -> &'static str {
    match because {
        Closed::NobodyIn => "nobody is in",
        Closed::Hour => "it is not the hour for it",
        Closed::Door => "they do not let everybody in",
        Closed::TooOften => "it is their turn to be asked",
        Closed::Disliked => "they are not liked there",
        Closed::Full => "there are guests enough",
    }
}

/// "Ines", "Ines and Teo", "Ines, Teo and Marlo".
pub fn names(world: &World, all: &[PersonId]) -> String {
    let name = |id: &PersonId| world.person(*id).map_or("somebody", |p| p.name.as_str());
    match all {
        [] => "nobody".into(),
        [one] => name(one).into(),
        [first @ .., last] => {
            let first: Vec<&str> = first.iter().map(name).collect();
            format!("{} and {}", first.join(", "), name(last))
        }
    }
}

/// Whom of a household a piece would do good, and who would be glad to have earned it.
pub fn good_for(world: &World, household: HouseholdId, kind: &Kind) -> Option<String> {
    let good = world.good_for(household, kind, None);
    if good.is_empty() {
        let pretty = kind.charm > 0 && world.has_dull_room(household);
        return pretty.then(|| "Good in a room that is still dull".into());
    }
    let good = if good.len() > 2 && good.len() == world.members(household).count() {
        "For everybody".to_owned()
    } else {
        format!("For {}", names(world, &good))
    };
    Some(match glad(world, household, kind) {
        Some(glad) => format!("{good}. {glad}"),
        None => good,
    })
}

/// Who would be glad to have earned a piece, wherever it stands.
fn glad(world: &World, household: HouseholdId, kind: &Kind) -> Option<String> {
    glad_ones(world, &world.would_gladden(household, kind, None))
}

fn glad_ones(world: &World, glad: &[(PersonId, PersonId)]) -> Option<String> {
    let glad: Vec<PersonId> = glad.iter().map(|&(by, _)| by).collect();
    (!glad.is_empty()).then(|| format!("Glad: {}", names(world, &glad)))
}

/// Who would be glad to have earned a change to the home; of a room also whose it would be.
pub fn would_be_glad(world: &World, what: &Build, glad: &[(PersonId, PersonId)]) -> Option<String> {
    let ones = glad_ones(world, glad)?;
    if matches!(what, Build::Buy { .. }) {
        return Some(ones);
    }
    let mut whose: Vec<PersonId> = glad.iter().map(|&(_, whom)| whom).collect();
    whose.sort_unstable();
    whose.dedup();
    Some(format!("A room for {}. {ones}", names(world, &whose)))
}

/// What they have brought home that still lies in the purse.
pub fn brought(world: &World, home: &Household) -> String {
    let each = home.brought.iter().filter(|(_, by)| **by > 0);
    let each: Vec<String> = each
        .map(|(id, by)| format!("{} ${by}", names(world, &[*id])))
        .collect();
    if each.is_empty() {
        "Nothing they have earned lies in the purse".into()
    } else {
        format!("Earned and not yet spent: {}", each.join(", "))
    }
}

/// What a guest will give back for a good evening, or has given.
pub fn thanks(world: &World, thanks: Thanks, given: bool) -> String {
    let name = |id: PersonId| world.person(id).map_or("somebody", |p| p.name.as_str());
    match (thanks, given) {
        (Thanks::Word { of, by, .. }, false) => {
            format!("may speak for {} at work: +{by}", name(of))
        }
        (Thanks::Word { of, by, .. }, true) => format!("spoke for {} at work: +{by}", name(of)),
        (Thanks::Lesson { to, skill: what }, given) => format!(
            "{} {} something about {}",
            if given { "showed" } else { "can show" },
            name(to),
            skill(what).to_lowercase()
        ),
        (Thanks::Share { worth }, false) => format!("brings ${worth} worth along"),
        (Thanks::Share { worth }, true) => format!("brought ${worth} worth along"),
    }
}

/// What a dinner for guests will be like: "plain to very good".
pub fn dinner((least, most): (i32, i32)) -> String {
    let (least, most) = (quality(least), quality(most));
    if least == most {
        least.into()
    } else {
        format!("{least} to {most}")
    }
}

/// How an evening was for a guest.
pub fn went(went: i8) -> &'static str {
    match went {
        4.. => "after a very good time",
        1..4 => "content",
        -1..1 => "neither glad nor sorry",
        _ => "disappointed",
    }
}

/// What the last evening with guests cost and brought, in a few parts of a sentence.
pub fn evening(world: &World, held: &Held) -> Vec<String> {
    let food = match held.quality {
        0 => "nothing cooked for them".to_owned(),
        good => format!("${} for a {} dinner", held.food, quality(i32::from(good))),
    };
    let guests = match held.sat.len() {
        1 => "one guest".to_owned(),
        many => format!("{many} guests"),
    };
    let mut all = vec![format!("{guests}, {food}")];
    for sat in &held.sat {
        let name = world
            .person(sat.who)
            .map_or("somebody", |p| p.name.as_str());
        all.push(match sat.thanks {
            Some(given) => format!("{name} {}", thanks(world, given, true)),
            None => format!("{name} left {}", went(sat.went)),
        });
    }
    all
}

/// A step as a day and a time: "Tuesday 18:30".
pub fn moment_of(world: &World, step: u64) -> String {
    let (day, minute) = (step / DAY, step % DAY / MINUTE);
    let name = match day.checked_sub(world.day()) {
        Some(0) => "today",
        Some(1) => "tomorrow",
        _ => DAYS[(day % 7) as usize],
    };
    format!("{name} {}", clock(minute))
}

fn mark(mark: Mark) -> &'static str {
    match mark {
        Mark::OnTime => "on time",
        Mark::Late => "late",
        Mark::Rested => "rested",
        Mark::Tired => "tired",
        Mark::Cheerful => "cheerful",
        Mark::Low => "in low spirits",
        Mark::Able => "able",
        Mark::Purpose => "knows what for",
        Mark::Unable => "knows too little",
        Mark::LongDay => "a long day",
        Mark::ShortDay => "a short day",
        Mark::Missed => "did not come",
    }
}

/// How the last day at work counted, what went badly first.
pub fn marks(marks: &[(Mark, i8)]) -> String {
    if marks.is_empty() {
        return "No day there yet".into();
    }
    let mut all = marks.to_vec();
    all.sort_by_key(|&(_, by)| by);
    let sum: i32 = all.iter().map(|&(_, by)| i32::from(by)).sum();
    let each: Vec<&str> = all.iter().map(|&(one, _)| mark(one)).collect();
    format!("{sum:+}: {}", each.join(", "))
}

pub fn hours(hours: Hours) -> &'static str {
    match hours {
        Hours::Short => "Work short days",
        Hours::Full => "Work full days",
        Hours::Long => "Work long days",
    }
}

pub fn line(line: Line) -> &'static str {
    match line {
        Line::Archive => "Go to the archive",
        Line::Kitchen => "Go to a canteen kitchen",
        Line::Signs => "Go to a sign workshop",
        Line::Buses => "Go to the buses",
        Line::Joinery => "Go to a joiner's",
        Line::Concerts => "Go to the concert hall",
        Line::Nursery => "Go to a plant nursery",
        Line::School => "Go to school",
    }
}

pub fn fare(fare: Fare) -> &'static str {
    match fare {
        Fare::Plain => "Plain",
        Fare::Good => "Good",
        Fare::Fine => "Fine",
    }
}

/// How good something made is.
pub fn quality(quality: i32) -> &'static str {
    match quality {
        ..38 => "poor",
        38..58 => "plain",
        58..78 => "good",
        _ => "very good",
    }
}

pub fn setback(because: Setback) -> &'static str {
    match because {
        Setback::NoWay => "there is no way there",
        Setback::Taken => "somebody is using it",
        Setback::Occupied => "somebody wants to be alone there",
        Setback::Gone => "it is not there any more",
        Setback::NothingToEat => "there is nothing to eat",
        Setback::NoStove => "there is no stove",
        Setback::NoFridge => "there is no fridge",
        Setback::NoSink => "there is no sink",
        Setback::NoUse => "there is nothing to do there now",
        Setback::TooLate => "it was too late for that",
        Setback::NotNow => "it is a bad moment",
        Setback::Pressing => "something was more pressing",
        Setback::Cancelled => "it was called off",
        Setback::Moved => "the house was changed",
    }
}

/// A task as something one means to do: "cook for everybody".
pub fn plan(world: &World, lot: LotId, what: &Activity) -> String {
    match *what {
        Activity::Use { object, offer } => {
            let offer = world.offer(lot, Some((object, offer)));
            let Some((kind, offer)) = offer else {
                return "something that is gone".into();
            };
            let verb = offer.verb.as_deref().unwrap_or(&offer.doing);
            // Away from the thing, "it" would say nothing.
            match verb.strip_suffix(" it") {
                Some(verb) => format!("{} the {}", lower(verb), kind.name.to_lowercase()),
                None => lower(verb),
            }
        }
        Activity::Cook { .. } => "cook for everybody".into(),
        Activity::Snack { .. } => "have a bite from the fridge".into(),
        Activity::Eat { .. } => "eat".into(),
        Activity::Clear { .. } => "wash up".into(),
        Activity::Talk { with, manner } => {
            let name = world.person(with).map_or("somebody", |p| &p.name);
            match manner {
                Manner::Chat => format!("chat with {name}"),
                Manner::Joke => format!("joke with {name}"),
                Manner::Listen => format!("ask how {name} is"),
                Manner::Quarrel => format!("have it out with {name}"),
                Manner::Teach => format!("show {name} something"),
                Manner::Learn => format!("learn from {name}"),
                Manner::Court => format!("tell {name} what they mean to them"),
                Manner::Propose => format!("ask {name} to marry"),
                Manner::Congratulate => format!("congratulate {name}"),
            }
        }
        Activity::Listen { to } => {
            let name = world.person(to).map_or("somebody", |p| &p.name);
            format!("listen to {name}")
        }
        Activity::Work => "set off for the day".into(),
        Activity::Visit { to } => format!("go to {}", household(world, to)),
        Activity::GoHome => "go home".into(),
        Activity::Meet { circle: of } => format!("go to the {}", circle(of).to_lowercase()),
        Activity::Go { .. } => "go there".into(),
        Activity::Drop => "drop asleep".into(),
        Activity::Linger => "look about".into(),
    }
}

fn lower(text: &str) -> String {
    let mut letters = text.chars();
    letters
        .next()
        .map_or(String::new(), |c| c.to_lowercase().chain(letters).collect())
}

pub fn upper(text: &str) -> String {
    let mut letters = text.chars();
    letters
        .next()
        .map_or(String::new(), |c| c.to_uppercase().chain(letters).collect())
}

/// What somebody is doing this moment.
pub fn doing(world: &World, person: &Person) -> String {
    let lot = match person.at {
        Whereabouts::Work { until, .. } => {
            let there = if person.is_child() { "school" } else { "work" };
            return format!("At {there} until {}", clock(until / MINUTE % (24 * 60)));
        }
        Whereabouts::Circle {
            circle: of, until, ..
        } => {
            let until = clock(until / MINUTE % (24 * 60));
            return format!("{} until {until}", circle(of));
        }
        Whereabouts::Street { to, .. } => {
            let owner = world.lot(to).and_then(|lot| lot.owner);
            return match owner {
                Some(owner) if owner != person.household => {
                    format!("On the way to {}", household(world, owner))
                }
                _ => "On the way home".into(),
            };
        }
        Whereabouts::Lot(lot) => lot,
    };
    if let Some(visit) = person.visit {
        let there = household(world, visit.host);
        return format!("At {there}: {}", lower(&busy(world, person, lot)));
    }
    busy(world, person, lot)
}

/// What they do where they are.
fn busy(world: &World, person: &Person, lot: LotId) -> String {
    let heard = person.heeds.and_then(|by| world.person(by));
    let Some(task) = person.queue.first() else {
        return "Looking about".into();
    };
    if let (Some(by), true) = (heard, task.acting().is_none()) {
        return format!("Listening to {}", by.name);
    }
    match &task.step {
        Step::Wait { because, .. } => return format!("Waiting: {}", setback(*because)),
        Step::Walk { way, .. } if !way.is_empty() => {
            return format!("On the way to {}", plan(world, lot, &task.what));
        }
        _ => {}
    }
    let stage = task.stage;
    match task.what {
        Activity::Use { object, offer } => {
            let offer = world.offer(lot, Some((object, offer)));
            offer.map_or("Busy".into(), |(_, offer)| upper(&offer.doing))
        }
        Activity::Cook { .. } => match stage {
            0 => "Taking out groceries".into(),
            1 => "Chopping vegetables".into(),
            2 => "Cooking for everybody".into(),
            _ => "Serving up".into(),
        },
        Activity::Snack { .. } => "Having a bite".into(),
        Activity::Eat { .. } => {
            if stage == 0 {
                "Taking a plate".into()
            } else {
                "Eating".into()
            }
        }
        Activity::Clear { .. } => {
            if stage == 0 {
                "Clearing the table".into()
            } else {
                "Washing up".into()
            }
        }
        Activity::Talk { with, manner } => {
            let name = world.person(with).map_or("somebody", |p| &p.name);
            match manner {
                Manner::Quarrel => format!("Quarrelling with {name}"),
                Manner::Joke => format!("Joking with {name}"),
                Manner::Listen => format!("Asking how {name} is"),
                Manner::Chat => format!("Chatting with {name}"),
                Manner::Teach => format!("Showing {name} something"),
                Manner::Learn => format!("Learning from {name}"),
                Manner::Court | Manner::Propose => format!("Asking {name} something"),
                Manner::Congratulate => format!("Congratulating {name}"),
            }
        }
        Activity::Listen { to } => {
            let name = world.person(to).map_or("somebody", |p| &p.name);
            format!("Listening to {name} play")
        }
        Activity::Work if person.is_child() => "Leaving for school".into(),
        Activity::Work => "Leaving for work".into(),
        Activity::Visit { .. } => "Setting out".into(),
        Activity::GoHome => "Taking leave".into(),
        Activity::Meet { circle: of } => format!("Off to the {}", circle(of).to_lowercase()),
        Activity::Go { .. } => "Standing there as told".into(),
        Activity::Drop => "Asleep on the floor".into(),
        Activity::Linger => "Looking about".into(),
    }
}

/// Why somebody does it.
pub fn why(task: &Task) -> &'static str {
    match task.why {
        Why::Told => "you asked",
        Why::Needs(need) => lacking(need),
        Why::Habit => "nothing presses",
        Why::Duty => "they are due soon",
        Why::Chore => "it has to be done",
        Why::Asked => "they are expected",
        Why::Late => "it is time to go",
        Why::Called => "called to the table",
        Why::Expected => "the others count on them",
    }
}

/// What troubles somebody most now.
pub fn trouble(world: &World, person: &Person) -> Option<String> {
    let mut lacks: Vec<(i32, Need)> = Need::ALL.map(|need| (person.needs.of(need), need)).to_vec();
    lacks.retain(|&(has, _)| has < LOW);
    lacks.sort();
    let mut words: Vec<&str> = lacks
        .iter()
        .take(2)
        .map(|&(_, need)| lacking(need))
        .collect();
    if person.lot().is_some() && world.is_asleep(person) {
        words.retain(|&word| word != lacking(Need::Sleep));
    }
    if i32::from(person.belongs) < CUT_OFF {
        words.push("belongs nowhere");
    }
    let felt = person.felt.iter().filter(|f| f.what.weight().0 <= -5);
    if let Some(worst) = felt.min_by_key(|f| f.what.weight().0) {
        words.push(moment(worst.what));
    }
    (!words.is_empty()).then(|| upper(&words.join(", ")))
}

/// What somebody still feels, the strongest first.
pub fn feels(person: &Person) -> Vec<(&'static str, bool)> {
    let mut felt: Vec<_> = person.felt.iter().map(|f| f.what).collect();
    felt.sort_by_key(|what| -what.weight().0.abs());
    felt.into_iter()
        .map(|what| (moment(what), what.weight().0 > 0))
        .collect()
}

pub fn mood(mood: i32) -> &'static str {
    match mood {
        ..20 => "miserable",
        20..40 => "low",
        40..58 => "so-so",
        58..75 => "well",
        _ => "very well",
    }
}

pub fn relation(world: &World, person: &Person, other: PersonId) -> &'static str {
    let feeling = person.feelings.get(&other);
    let feeling = feeling.map_or((0, 0), |f| (f.liking, f.known));
    let family = world.person(other).is_some();
    match feeling {
        _ if !family => "somebody from before",
        (_, ..15) => "hardly knows",
        (..-40, _) => "cannot stand",
        (-40..-10, _) => "is cross with",
        (-10..25, _) => "gets on with",
        (25..60, _) => "likes",
        _ => "is close to",
    }
}

pub fn clock(minutes: u64) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

pub const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

fn service(service: Service) -> &'static str {
    match service {
        Service::ColdStore => "fridge",
        Service::Worktop => "worktop",
        Service::Hob => "stove",
        Service::WashUp => "kitchen sink",
        Service::Table => "table",
        Service::Seat => "seat",
        Service::Bed => "bed",
        Service::Toilet => "toilet",
        Service::Wash => "place to wash",
        Service::Books => "books",
        Service::Show => "television",
    }
}

pub fn home_trouble(world: &World, lot: LotId, trouble: &Trouble) -> String {
    let name = |object| {
        let found = world
            .lot(lot)
            .and_then(|l| l.object(world.catalogue(), object));
        found.map_or("something".into(), |(_, kind)| kind.name.to_lowercase())
    };
    match *trouble {
        Trouble::ShutIn(id) => {
            let name = world.person(id).map_or("Somebody", |p| &p.name);
            format!("{name} is shut in: a door is needed")
        }
        Trouble::NoWayTo(object) => format!("Nobody can get to the {}", name(object)),
        Trouble::NotPrivate(object) => format!("The {} wants a room with a door", name(object)),
        Trouble::NoSun(object) => format!("The {} gets no sun in the house", name(object)),
        Trouble::Missing(what) => format!("There is no {} anybody can use", service(what)),
        Trouble::Beds(1) => "One bed too few".into(),
        Trouble::Beds(few) => format!("{few} beds too few"),
    }
}

/// How what grows on something stands.
pub fn ground(ground: Ground) -> String {
    match ground {
        Ground::Bare => "nothing sown".into(),
        Ground::Growing(share) => format!("{share}% grown"),
        Ground::Dry(share) => format!("{share}% grown, and dry"),
        Ground::Ripe => "ripe".into(),
    }
}

/// What somebody sold that took a skill to make.
pub fn sold(skill: Option<Skill>) -> &'static str {
    match skill {
        Some(Skill::Painting) => "a picture",
        Some(Skill::Woodwork) => "a piece of furniture",
        Some(Skill::Learning) => "a piece to the paper",
        _ => "something",
    }
}

pub fn thing(kind: &ThingKind) -> String {
    match kind {
        ThingKind::Meal {
            portions,
            quality: good,
            ..
        } => {
            let good = upper(quality(i32::from(*good)));
            format!("{good} cooking, {portions} left")
        }
        ThingKind::Helping { .. } => "Somebody's plate".into(),
        ThingKind::Dirty { .. } => "Dirty dishes".into(),
    }
}
