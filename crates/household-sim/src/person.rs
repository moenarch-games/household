//! Somebody: what they need, what they are like, how they feel and whom they like.

use crate::catalogue::{Key, Need, Prop, Service, Skill};
use crate::circle::Circle;
use crate::family::{DEAR, Kin};
use crate::feast::{Feted, born_as};
use crate::grid::{Spot, Turn};
use crate::home::{HouseholdId, LotId, ObjectId, ids, pairs};
use crate::street::{Asked, Visit};
use crate::task::Task;
use crate::wish::{Met, Wished};
use crate::work::Job;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

ids!(PersonId);

/// Game seconds that pass in a step.
pub const SECONDS: u64 = 6;
pub const MINUTE: u64 = 60 / SECONDS;
pub const HOUR: u64 = 60 * MINUTE;
pub const DAY: u64 = 24 * HOUR;

/// One percent of a need: a percent an hour is ten of these a step.
pub const PERCENT: i32 = 6000;
/// A need that is fully met.
pub const FULL: i32 = 100 * PERCENT;
/// What a percent an hour makes in a step.
pub const PER_STEP: i32 = PERCENT / HOUR as i32;

/// Below this (percent) a need troubles somebody, and below that they drop what they are doing.
pub const LOW: i32 = 30;
/// The charm from which on people like to be in a room.
pub const PLEASANT: i32 = 7;
pub const DIRE: i32 = 12;

/// From this liking on, one does somebody a favour; below that one does not cook for them.
pub const HELPS: i32 = 25;
pub const SHUNNED: i32 = -40;

/// How the needs stand, each from 0 to [`FULL`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Needs([i32; 7]);

impl Default for Needs {
    fn default() -> Self {
        Self([FULL * 7 / 10; 7])
    }
}

impl Needs {
    /// In percent.
    #[must_use]
    pub fn of(&self, need: Need) -> i32 {
        self.0[need as usize] / PERCENT
    }

    pub(crate) fn raw(&self, need: Need) -> i32 {
        self.0[need as usize]
    }

    /// Changes one by thousandths of a percent and the like: see [`PER_STEP`].
    pub fn add(&mut self, need: Need, by: i32) {
        let need = &mut self.0[need as usize];
        *need = (*need + by).clamp(0, FULL);
    }

    pub fn set(&mut self, need: Need, percent: i32) {
        self.0[need as usize] = (percent * PERCENT).clamp(0, FULL);
    }

    /// The one that is worst, and how it stands.
    #[must_use]
    pub fn worst(&self) -> (Need, i32) {
        let all = Need::ALL.map(|need| (need, self.of(need)));
        all.into_iter()
            .min_by_key(|&(_, percent)| percent)
            .unwrap_or((Need::Food, 100))
    }
}

/// What somebody is like. It changes what they need and what they choose, never what they can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Trait {
    Sociable,
    Reserved,
    Tidy,
    Careless,
    Bookish,
    Gourmand,
    EarlyRiser,
    NightOwl,
    Creative,
    Restless,
}

impl Trait {
    pub const ALL: [Self; 10] = [
        Self::Sociable,
        Self::Reserved,
        Self::Tidy,
        Self::Careless,
        Self::Bookish,
        Self::Gourmand,
        Self::EarlyRiser,
        Self::NightOwl,
        Self::Creative,
        Self::Restless,
    ];

    #[must_use]
    pub const fn opposite(self) -> Option<Self> {
        Some(match self {
            Self::Sociable => Self::Reserved,
            Self::Reserved => Self::Sociable,
            Self::Tidy => Self::Careless,
            Self::Careless => Self::Tidy,
            Self::EarlyRiser => Self::NightOwl,
            Self::NightOwl => Self::EarlyRiser,
            _ => return None,
        })
    }

    /// How fast a need runs down for them, in percent of the usual.
    #[must_use]
    pub const fn wears(self, need: Need) -> i32 {
        match (self, need) {
            (Self::Sociable, Need::Company) => 140,
            (Self::Reserved, Need::Company) => 55,
            (Self::Gourmand, Need::Food) => 115,
            (Self::Tidy, Need::Wash) => 120,
            (Self::Careless, Need::Wash) => 85,
            (Self::Restless, Need::Fun) => 135,
            _ => 100,
        }
    }
}

/// What a person has been through that they still feel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Moment {
    GoodTalk,
    BadTalk,
    GoodMeal,
    PlainMeal,
    AteStanding,
    SleptWell,
    SleptBadly,
    SleptOnFloor,
    Woken,
    Watched,
    Accident,
    NiceRoom,
    Mess,
    Paid,
    MissedWork,
    Sold,
    Alone,
    /// What they wished for has come true.
    Fulfilled,
    /// It has come closer.
    Farther,
    /// It has not for days.
    Stuck,
    /// Somebody they are fond of got what they wished for.
    GladFor,
    SteppedUp,
    SteppedDown,
    AteTogether,
    Debts,
    /// They live with somebody they are close to.
    AmongFriends,
    /// They live with somebody they cannot stand.
    BadBlood,
    /// They stood before a closed door.
    TurnedAway,
    GoodVisit,
    PoorVisit,
    /// Somebody came to see them.
    HadGuests,
    /// Somebody came whom nobody had asked, and they would rather have had their peace.
    Overrun,
    /// Something they made hangs in another home.
    Valued,
    /// They are close to somebody in another home.
    FriendNearby,
    /// They asked somebody over, and it was a good evening.
    GoodEvening,
    /// Everything spoke for them on a day at work.
    GoodDay,
    /// Guests again, the evening after others, for somebody who would like a quiet one.
    NoEveningOff,
    /// They have become a good deal better at something.
    Better,
    /// Somebody put in a word for them or showed them something, in return for an evening.
    Helped,
    /// Somebody sat down to hear them play.
    Heard,
    /// They brought in what they had grown.
    Harvested,
    /// A circle wants them no more.
    CastOut,
    /// Their wages went into something that does good to somebody dear, or to themselves.
    WellSpent,
    /// Their wages paid the bills of a home they share with somebody dear.
    KeptHome,
    /// Their wages put a good dinner on the table, and somebody dear sat down to it.
    FedWell,
    /// Something good came to the family: a couple, a wedding, a child, a child grown up.
    Family,
    /// They are no couple any more.
    Parted,
    /// They have had no time for a relative who lives elsewhere for more than a week.
    Missing,
    /// They have had time for one again after a while.
    SeenAgain,
    /// Somebody thought of their birthday or their wedding day.
    Celebrated,
    /// They sat at a table with a cake on it, and it was a good dinner.
    Feasted,
    /// Nobody thought of their day.
    Forgotten,
}

impl Moment {
    /// What it does to the mood, and for how many hours.
    #[must_use]
    pub const fn weight(self) -> (i32, u64) {
        match self {
            Self::GoodTalk => (6, 8),
            Self::BadTalk => (-8, 10),
            Self::GoodMeal => (7, 8),
            Self::PlainMeal => (-2, 5),
            Self::AteStanding => (-4, 5),
            Self::SleptWell => (6, 12),
            Self::SleptBadly => (-6, 12),
            Self::SleptOnFloor => (-14, 14),
            Self::Woken => (-7, 8),
            Self::Watched => (-8, 6),
            Self::Accident => (-18, 12),
            Self::NiceRoom => (5, 2),
            Self::Mess => (-6, 2),
            Self::Paid => (5, 6),
            Self::MissedWork => (-6, 12),
            Self::Sold => (7, 8),
            Self::Alone => (-5, 6),
            Self::Fulfilled => (14, 72),
            Self::Farther => (5, 12),
            Self::Stuck => (-7, 26),
            Self::GladFor => (6, 36),
            Self::SteppedUp => (10, 48),
            Self::SteppedDown => (-12, 48),
            Self::AteTogether => (5, 10),
            Self::Debts => (-9, 25),
            Self::AmongFriends => (6, 25),
            Self::BadBlood => (-8, 25),
            Self::TurnedAway => (-5, 8),
            Self::GoodVisit => (7, 20),
            Self::PoorVisit => (-5, 10),
            Self::HadGuests => (5, 16),
            Self::Overrun => (-4, 8),
            Self::NoEveningOff => (-6, 20),
            Self::Valued => (6, 24),
            Self::FriendNearby => (4, 25),
            Self::GoodEvening => (4, 26),
            Self::Helped => (2, 12),
            Self::Better => (7, 40),
            Self::GoodDay => (10, 20),
            Self::Heard => (7, 12),
            Self::Harvested => (6, 14),
            Self::CastOut => (-14, 96),
            // As long as it was much: see `provide`.
            Self::WellSpent => (9, 24),
            // From Sunday into the first day of work, which is a Tuesday for some.
            Self::KeptHome => (4, 54),
            // Into the next day of work.
            Self::FedWell => (4, 22),
            Self::Family => (12, 72),
            Self::Parted => (-14, 96),
            Self::Missing => (-5, 25),
            Self::SeenAgain => (6, 26),
            // As long as there were many: see `feast`.
            Self::Celebrated => (8, 12),
            Self::Feasted => (4, 20),
            Self::Forgotten => (-9, 48),
        }
    }
}

/// A moment, whom it was with, and until which step it is felt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Felt {
    pub what: Moment,
    pub with: Option<PersonId>,
    pub until: u64,
}

/// What somebody makes of somebody else.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Feeling {
    /// From -100 to 100.
    pub liking: i16,
    /// How well they know them, from 0 to 100.
    pub known: i16,
    /// What they remember of them, at the most [`KEEPS`] things: what weighed most.
    pub past: Vec<Past>,
}

/// Something somebody did, for as long as it is remembered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Past {
    pub deed: Deed,
    /// What it did to the liking, all the times together. It bears on where the liking comes to
    /// rest.
    pub weight: i16,
    /// Nights until it begins to fade.
    pub fresh: u8,
}

/// Things remembered of a person.
pub const KEEPS: usize = 4;
/// The most one of them can weigh, and all of them together.
const WEIGHS: (i16, i32) = (12, 40);
/// Nights for which something stays as it was.
const FRESH: u8 = 6;

impl Feeling {
    /// How much what is remembered speaks for somebody.
    #[must_use]
    pub fn history(&self) -> i32 {
        let sum: i32 = self.past.iter().map(|past| i32::from(past.weight)).sum();
        sum.clamp(-WEIGHS.1, WEIGHS.1)
    }

    fn note(&mut self, deed: Deed, by: i32) {
        let by = match by {
            0 if deed.is_good() => 1,
            0 => -1,
            by => by as i16,
        };
        let same = self.past.iter_mut().find(|past| past.deed == deed);
        if let Some(past) = same {
            past.weight = (past.weight + by).clamp(-WEIGHS.0, WEIGHS.0);
            past.fresh = FRESH;
        } else {
            self.past.push(Past {
                deed,
                weight: by.clamp(-WEIGHS.0, WEIGHS.0),
                fresh: FRESH,
            });
        }
        // What weighs least is what one forgets, and of that the oldest.
        while self.past.len() > KEEPS {
            let least = (self.past.iter().enumerate())
                .filter(|(_, past)| past.deed != deed)
                .min_by_key(|(_, past)| (past.weight.abs(), past.fresh));
            let least = least.map_or(0, |(at, _)| at);
            self.past.remove(least);
        }
    }

    /// A night goes by.
    pub(crate) fn fade(&mut self) {
        for past in &mut self.past {
            if past.fresh > 0 {
                past.fresh -= 1;
            } else {
                past.weight -= past.weight.signum();
            }
        }
        self.past.retain(|past| past.weight != 0);
    }
}

/// What somebody did that another remembers them for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Deed {
    TalkedWell,
    TalkedBadly,
    CookedWell,
    CookedBadly,
    LeftDishes,
    Woke,
    Taught,
    /// Had them in as a guest, and it was a good evening.
    HadThemIn,
    /// Sat at the same table with guests there.
    AteTogether,
    PoorWelcome,
    /// Came to see them.
    CameOver,
    /// Did not let them in, or sent them away.
    TurnedAway,
    /// Had asked them over and was not there.
    StoodUp,
    /// Had said they would come and did not.
    DidNotCome,
    GaveSomething,
    LentSomething,
    /// Asked money of them for something they made.
    WantedMoney,
    /// Spoke well of them where both work.
    PutInAWord,
    /// Was at the same work that day.
    WorkedTogether,
    /// Worked for something that did them good.
    ProvidedFor,
    /// Made music it was good to listen to.
    PlayedWell,
    /// Practised where they had to hear it.
    PlayedBadly,
    /// Danced, played music or a game with them.
    PlayedTogether,
    /// Was there when a circle of theirs met, or was not.
    MetInCircle,
    StayedAway,
    /// Did not keep to a rule of the home.
    BrokeRule,
    /// Is a relative who lives elsewhere, and had time for them again after a while, or had none.
    KeptInTouch,
    NoTime,
    /// Thought of their birthday or wedding day, or let it go by.
    ThoughtOfDay,
    ForgotDay,
}

impl Deed {
    #[must_use]
    pub const fn is_good(self) -> bool {
        matches!(
            self,
            Self::TalkedWell
                | Self::CookedWell
                | Self::Taught
                | Self::HadThemIn
                | Self::AteTogether
                | Self::CameOver
                | Self::GaveSomething
                | Self::LentSomething
                | Self::PutInAWord
                | Self::WorkedTogether
                | Self::ProvidedFor
                | Self::PlayedWell
                | Self::PlayedTogether
                | Self::MetInCircle
                | Self::KeptInTouch
                | Self::ThoughtOfDay
        )
    }
}

/// How practised somebody is at something.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Practice {
    /// In hundredths, up to 10,000.
    pub level: i16,
    /// The last day they did it.
    pub last: u32,
    /// How long they did on that day.
    pub minutes: u16,
}

/// Minutes in a day after which more of the same teaches little.
pub const ENOUGH: u16 = 120;

impl Practice {
    /// Whether they have done so much of it on a day that more teaches little.
    #[must_use]
    pub const fn is_tired(&self, day: u32) -> bool {
        self.last == day && self.minutes >= ENOUGH
    }
}

/// Days without practice until one begins to forget.
pub const FORGETS: u32 = 5;

/// How somebody looks. The simulation only keeps it: names of pieces in the kit and colours.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Look {
    /// The body's name in the kit.
    pub body: Key,
    /// What they wear, their hair included, each with its colour (sRGB).
    pub wears: Vec<(Key, [u8; 3])>,
    pub skin: [u8; 3],
}

/// Where somebody is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Whereabouts {
    /// On a lot, on foot at this spot; also while sitting on something beside it.
    Lot(LotId),
    /// At work until this step, then back at the lot.
    Work { home: LotId, until: u64 },
    /// Between two homes, until this step.
    Street { to: LotId, until: u64 },
    /// Where a circle of theirs meets, until this step, then back at the lot.
    Circle {
        home: LotId,
        circle: Circle,
        until: u64,
    },
}

/// See the module.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    pub name: String,
    pub household: HouseholdId,
    pub look: Look,
    pub traits: Vec<Trait>,
    pub needs: Needs,
    #[serde(with = "pairs")]
    pub feelings: BTreeMap<PersonId, Feeling>,
    pub felt: Vec<Felt>,
    #[serde(with = "pairs")]
    pub skills: BTreeMap<Skill, Practice>,
    pub job: Option<Job>,
    pub at: Whereabouts,
    pub spot: Spot,
    /// Which way they look, in thousandths.
    pub facing: (i32, i32),
    /// What they do now, first, and what they will do after it.
    pub queue: Vec<Task>,
    pub next_task: u32,
    pub hands: Option<Prop>,
    /// Who is talking to them.
    pub heeds: Option<PersonId>,
    /// What they gave up lately and will not try again before a step.
    pub shuns: Vec<(Shun, u64)>,
    /// The step they last looked for something to do.
    pub thought: u64,
    /// The last day (by number) they went to work or missed it.
    pub worked: Option<u64>,
    pub wish: Option<Wished>,
    /// The wishes that came true.
    pub met: Vec<Met>,
    /// The bed they think of as theirs: the one they last slept in.
    pub bed: Option<ObjectId>,
    /// How much was done up in the room of their own that somebody's wages gave them.
    pub given: Option<u16>,
    /// The home where they are a guest now.
    pub visit: Option<Visit>,
    /// The evening they have said they will come to.
    pub asked: Option<Asked>,
    /// What they are part of besides their home.
    pub circles: BTreeSet<Circle>,
    /// Their partner and their relatives, here and elsewhere: what each is to them.
    #[serde(with = "pairs")]
    pub kin: BTreeMap<PersonId, Kin>,
    /// The last day (by number) they had time for each of their relatives who live elsewhere.
    #[serde(with = "pairs")]
    pub in_touch: BTreeMap<PersonId, u32>,
    /// Days since they came as a child; nothing for whoever was grown up when the game began.
    pub age: Option<u16>,
    /// Their birthday and their wedding day, as days of a year: see `feast`.
    pub born: u8,
    pub wed: Option<u8>,
    /// It is their day today.
    pub feted: Option<Feted>,
    /// How far they belong somewhere, from 0 to 100, as it was at the last full hour.
    pub belongs: i16,
}

/// Something to leave alone for a while.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shun {
    Object(ObjectId),
    Person(PersonId),
    Thing(crate::home::ThingId),
    Service(Service),
    /// Another household's home.
    Home(HouseholdId),
}

impl Person {
    #[must_use]
    pub fn new(name: &str, household: HouseholdId, look: Look, traits: Vec<Trait>) -> Self {
        Self {
            name: name.to_owned(),
            household,
            look,
            traits,
            needs: Needs::default(),
            feelings: BTreeMap::new(),
            felt: Vec::new(),
            skills: BTreeMap::new(),
            job: None,
            at: Whereabouts::Lot(LotId(0)),
            spot: Spot::default(),
            facing: (0, 1000),
            queue: Vec::new(),
            next_task: 1,
            hands: None,
            heeds: None,
            shuns: Vec::new(),
            thought: 0,
            worked: None,
            wish: None,
            met: Vec::new(),
            bed: None,
            given: None,
            visit: None,
            asked: None,
            circles: BTreeSet::new(),
            kin: BTreeMap::new(),
            in_touch: BTreeMap::new(),
            age: None,
            born: born_as(name),
            wed: None,
            feted: None,
            belongs: 50,
        }
    }

    #[must_use]
    pub fn is(&self, one: Trait) -> bool {
        self.traits.contains(&one)
    }

    /// The lot they are on, unless they are out.
    #[must_use]
    pub fn lot(&self) -> Option<LotId> {
        match self.at {
            Whereabouts::Lot(lot) => Some(lot),
            Whereabouts::Work { .. } | Whereabouts::Street { .. } | Whereabouts::Circle { .. } => {
                None
            }
        }
    }

    #[must_use]
    pub const fn is_at_work(&self) -> bool {
        matches!(self.at, Whereabouts::Work { .. })
    }

    /// Whether they are among others out of sight, at work or with a circle.
    #[must_use]
    pub const fn is_away(&self) -> bool {
        matches!(
            self.at,
            Whereabouts::Work { .. } | Whereabouts::Circle { .. }
        )
    }

    #[must_use]
    pub fn skill(&self, skill: Skill) -> i32 {
        self.skills
            .get(&skill)
            .map_or(0, |s| i32::from(s.level) / 100)
    }

    /// Sets how practised they are, from 0 to 100.
    pub fn train(&mut self, skill: Skill, level: i32, day: u32) {
        let level = (level.clamp(0, 100) * 100) as i16;
        let practice = Practice {
            level,
            last: day,
            minutes: 0,
        };
        self.skills.insert(skill, practice);
    }

    #[must_use]
    pub fn liking(&self, other: PersonId) -> i32 {
        self.feelings.get(&other).map_or(0, |f| i32::from(f.liking))
    }

    /// How far two suit each other by what they are like: below nothing, they grate.
    #[must_use]
    pub fn alike(&self, other: &Self) -> i32 {
        let both = self.traits.iter().filter(|t| other.is(**t)).count() as i32;
        let against = self.traits.iter().filter_map(|t| t.opposite());
        both - against.filter(|t| other.is(*t)).count() as i32
    }

    /// Whether they get on with somebody well enough to do them a favour.
    #[must_use]
    pub fn would_help(&self, other: PersonId) -> bool {
        self.liking(other) >= HELPS
    }

    /// Holds something against somebody that goes on and on. What is fully held against them already
    /// does not get worse by the next time.
    pub(crate) fn mind(&mut self, other: PersonId, by: i32, deed: Deed) {
        let past = self.feelings.get(&other).map_or(&[][..], |f| &f.past);
        let held = past
            .iter()
            .find(|past| past.deed == deed)
            .map_or(0, |past| past.weight);
        if held > -WEIGHS.0 {
            self.remember(other, by, deed);
        }
    }

    /// Thinks better or worse of somebody for something they did.
    pub fn remember(&mut self, other: PersonId, by: i32, deed: Deed) {
        self.like(other, by, 0);
        if let Some(feeling) = self.feelings.get_mut(&other) {
            feeling.note(deed, by);
        }
    }

    pub fn like(&mut self, other: PersonId, by: i32, known: i32) {
        let feeling = self.feelings.entry(other).or_default();
        let least = if self.kin.get(&other) == Some(&Kin::Child) {
            DEAR
        } else {
            -100
        };
        feeling.liking = (i32::from(feeling.liking) + by).clamp(least, 100) as i16;
        feeling.known = (i32::from(feeling.known) + known).clamp(0, 100) as i16;
    }

    /// Something happened that they will feel for some hours; the same again only lasts longer.
    pub fn feel(&mut self, what: Moment, with: Option<PersonId>, now: u64) {
        self.felt.retain(|f| f.what != what);
        let (_, hours) = what.weight();
        self.felt.push(Felt {
            what,
            with,
            until: now + hours * HOUR,
        });
    }

    /// Something is felt for some steps more than it is already, a week at the most.
    pub fn go_on_feeling(&mut self, what: Moment, with: Option<PersonId>, now: u64, long: u64) {
        let had = self.felt.iter().find(|felt| felt.what == what);
        let from = had.map_or(now, |felt| felt.until.max(now));
        self.feel(what, with, now);
        if let Some(felt) = self.felt.last_mut() {
            felt.until = (from + long).min(now + 7 * DAY);
        }
    }

    /// How they are, from 0 to 100: how their needs stand, the worst counting most, whether they
    /// belong somewhere, and what they have been through. A full stomach alone makes nobody happy.
    #[must_use]
    pub fn mood(&self) -> i32 {
        let all = Need::ALL.map(|need| self.needs.of(need));
        let average = all.iter().sum::<i32>() / all.len() as i32;
        let (_, worst) = self.needs.worst();
        let felt: i32 = self.felt.iter().map(|f| f.what.weight().0).sum();
        let felt = felt.clamp(-32, 24);
        // Somebody whose needs are met decently is content, not blissful. What they have made of
        // their life stays with them.
        let lasting = 3 * (self.met.len() as i32).min(4);
        let belongs = ((i32::from(self.belongs) - 45) / 3).clamp(-12, 12);
        ((average * 3 + worst * 2) * 7 / 50 + belongs + felt + lasting).clamp(0, 100)
    }

    pub fn face(&mut self, turn: Turn) {
        let (x, y) = turn.ahead();
        self.facing = (x * 1000, y * 1000);
    }

    #[must_use]
    pub fn shuns(&self, what: Shun, now: u64) -> bool {
        self.shuns
            .iter()
            .any(|&(s, until)| s == what && until > now)
    }

    pub fn shun(&mut self, what: Shun, until: u64) {
        self.shuns.retain(|&(s, _)| s != what);
        self.shuns.push((what, until));
    }
}
