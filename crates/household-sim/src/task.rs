//! What people are up to: a task is one thing somebody means to do, by their own will or because
//! they were told, and it is carried out in steps.

use crate::catalogue::{Movement, Need, Prop};
use crate::circle::Circle;
use crate::grid::Spot;
use crate::home::{HouseholdId, ObjectId, ThingId};
use crate::person::PersonId;
use crate::world::PlayerId;
use serde::{Deserialize, Serialize};

/// How to go about a talk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Manner {
    Chat,
    /// Goes down well with somebody in a good mood, and badly otherwise.
    Joke,
    /// Asks after them: slow, but it mends things.
    Listen,
    /// Has it out.
    Quarrel,
    /// Shows them what one is better at.
    Teach,
    /// Has it shown by them.
    Learn,
    /// Tells them what they mean to them: from then on they are a couple.
    Court,
    /// Asks them to marry.
    Propose,
    /// Wishes them well on their birthday or their wedding day.
    Congratulate,
}

impl Manner {
    pub const ALL: [Self; 9] = [
        Self::Congratulate,
        Self::Chat,
        Self::Joke,
        Self::Listen,
        Self::Teach,
        Self::Learn,
        Self::Court,
        Self::Propose,
        Self::Quarrel,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Activity {
    /// Takes up what an object offers.
    Use {
        object: ObjectId,
        offer: u8,
    },
    /// Cooks for everybody at home, on this stove or any.
    Cook {
        hob: Option<ObjectId>,
    },
    /// Something small from the fridge.
    Snack {
        store: Option<ObjectId>,
    },
    /// Eats from a meal that is ready.
    Eat {
        meal: ThingId,
    },
    /// Takes something dirty to the sink.
    Clear {
        thing: ThingId,
    },
    Talk {
        with: PersonId,
        manner: Manner,
    },
    /// Sits down where somebody plays, for as long as they do.
    Listen {
        to: PersonId,
    },
    Work,
    /// Goes to see another household.
    Visit {
        to: HouseholdId,
    },
    /// Goes to where a circle of theirs meets.
    Meet {
        circle: Circle,
    },
    /// Takes leave where they are a guest.
    GoHome,
    /// Goes somewhere and stands there.
    Go {
        to: Spot,
    },
    /// Too tired to get to a bed, or there is none.
    Drop,
    /// Nothing better to do.
    Linger,
}

/// Why somebody chose what they do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Why {
    /// Told to.
    Told,
    Needs(Need),
    /// For what they are like or used to.
    Habit,
    /// It is time to go.
    Duty,
    /// It has to be done.
    Chore,
    /// They said they would come.
    Asked,
    /// They have been a guest for long enough, or have to be elsewhere.
    Late,
    /// Somebody calls them to the table.
    Called,
    /// A circle of theirs meets and counts on them.
    Expected,
}

/// Where one has to be for a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Spotted {
    /// At a place of an object.
    Place { object: ObjectId, place: u8 },
    /// On foot at a spot.
    Floor(Spot),
    /// Beside somebody.
    By(PersonId),
}

/// Something done in one place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Errand {
    pub at: Spotted,
    /// The offer that is taken up; its object need not be where one is.
    pub offer: Option<(ObjectId, u8)>,
    pub movement: Movement,
    pub prop: Option<Prop>,
    /// At the least and at the most, in steps.
    pub steps: (u32, u32),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Step {
    /// About to find out what comes next.
    Next,
    Walk {
        errand: Errand,
        way: Vec<Spot>,
    },
    Act {
        errand: Errand,
        done: u32,
    },
    /// Cannot go on for now.
    Wait {
        left: u32,
        because: Setback,
    },
}

/// What came in the way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Setback {
    /// There is no way there.
    NoWay,
    /// Others are using it.
    Taken,
    /// Somebody wants to be alone in there.
    Occupied,
    /// It is not there any more.
    Gone,
    NothingToEat,
    NoStove,
    NoFridge,
    NoSink,
    /// It is not sown, not dry or not ripe.
    NoUse,
    /// It is all but over.
    TooLate,
    /// The other one is out, asleep or busy.
    NotNow,
    /// Something more pressing came up.
    Pressing,
    /// The player took it back.
    Cancelled,
    /// The house was changed around them.
    Moved,
}

/// See the module.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub id: u32,
    pub what: Activity,
    /// Who told them, if it was not their own idea.
    pub by: Option<PlayerId>,
    pub why: Why,
    /// How many of its errands are done.
    pub stage: u8,
    pub step: Step,
    pub since: u64,
    /// How long it has been held up, in steps.
    pub held: u32,
    /// What it is about once that is settled: the pot carried, the plate eaten from.
    pub thing: Option<ThingId>,
    /// How a talk is going: the sum of what went well and badly, and the last of it.
    pub tally: (i8, i8),
}

impl Task {
    #[must_use]
    pub fn errand(&self) -> Option<&Errand> {
        match &self.step {
            Step::Walk { errand, .. } | Step::Act { errand, .. } => Some(errand),
            Step::Next | Step::Wait { .. } => None,
        }
    }

    /// The errand being carried out, once there.
    #[must_use]
    pub fn acting(&self) -> Option<&Errand> {
        match &self.step {
            Step::Act { errand, .. } => Some(errand),
            _ => None,
        }
    }
}
