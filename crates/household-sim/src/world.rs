//! A neighbourhood: lots with homes, the households in them, and the players who look after them.
//! It changes only through [`World::apply`], one command of one player at a time, and
//! [`World::tick`]. Everything that decides what happens is in [`State`].

use crate::build::Build;
use crate::catalogue::{Catalogue, Key, Skill};
use crate::chance::{Chance, hash};
use crate::circle::{Circle, Rule};
use crate::evening::Held;
use crate::family::Coming;
use crate::feast::Feast;
use crate::grid::Tile;
use crate::home::{HouseholdId, Lot, LotId, ObjectId, Switch, pairs};
use crate::pass::{Offered, Terms};
use crate::person::{DAY, HOUR, MINUTE, Person, PersonId};
use crate::picture::{PictureId, PictureMeta};
use crate::plan::Plan;
use crate::purse::{Fare, Week};
use crate::street::{Closed, Welcome};
use crate::task::{Activity, Manner, Setback, Step, Task, Why};
use crate::wish::Wish;
use crate::work::{Hours, Line};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

/// Ticks in a second of real time. At normal speed each is one step of the game's time.
pub const TICKS_PER_SECOND: u32 = 10;

/// Whoever plays, as the host knows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PlayerId(pub u64);

/// How fast time passes.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum Speed {
    Paused,
    #[default]
    Normal,
    Fast,
    Faster,
}

impl Speed {
    pub const ALL: [Self; 4] = [Self::Paused, Self::Normal, Self::Fast, Self::Faster];

    /// Steps of the game's time in a tick.
    #[must_use]
    pub const fn steps(self) -> u32 {
        match self {
            Self::Paused => 0,
            Self::Normal => 1,
            Self::Fast => 3,
            Self::Faster => 10,
        }
    }
}

/// A player's place in the world.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seat {
    /// The household they look after.
    pub household: HouseholdId,
    /// The speed they ask for.
    pub wish: Speed,
    /// Whether they are here now.
    pub here: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Household {
    pub name: String,
    pub money: i32,
    /// Bills that could not be paid.
    pub owed: i32,
    /// The day they began to owe.
    pub since: Option<u32>,
    pub fare: Fare,
    /// What is expected of everybody who lives here.
    pub rules: BTreeSet<Rule>,
    /// Helpings of what they have grown themselves.
    pub larder: i32,
    /// How much the street would pay for one more thing made here, in percent.
    pub eager: i16,
    /// The book of this week and the last.
    pub weeks: [Week; 2],
    /// The pictures they have brought along.
    #[serde(with = "pairs")]
    pub pictures: BTreeMap<PictureId, PictureMeta>,
    /// Whom they let in unasked.
    pub welcome: Welcome,
    /// What other households have done for this one: dinners, gifts. It fades by the day.
    #[serde(with = "pairs")]
    pub favours: BTreeMap<HouseholdId, i16>,
    /// The motifs of what hangs here from other homes. They are not theirs to use.
    #[serde(with = "pairs")]
    pub shown: BTreeMap<PictureId, PictureMeta>,
    /// A child they wait for.
    pub coming: Option<Coming>,
    /// What others would let them have, for their player to answer.
    pub offers: Vec<Offered>,
    /// The last evening they had somebody over.
    pub held: Option<Held>,
    /// What each of them has brought home that has not been spent yet.
    #[serde(with = "pairs")]
    pub brought: BTreeMap<PersonId, i32>,
    /// Whose wages have gone into building that has not given anybody a room yet.
    #[serde(with = "pairs")]
    pub built: BTreeMap<PersonId, i32>,
    /// Whose wages are in what was cooked last, until they have been glad of it.
    pub table: BTreeSet<PersonId>,
}

/// Everything there is, in one piece: what is saved, hashed and sent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    /// Ticks since the beginning, whatever the speed.
    pub tick: u64,
    /// Steps of the game's time since midnight before the first day, a Monday.
    pub step: u64,
    pub chance: Chance,
    #[serde(with = "pairs")]
    pub lots: BTreeMap<LotId, Lot>,
    #[serde(with = "pairs")]
    pub households: BTreeMap<HouseholdId, Household>,
    #[serde(with = "pairs")]
    pub people: BTreeMap<PersonId, Person>,
    #[serde(with = "pairs")]
    pub players: BTreeMap<PlayerId, Seat>,
    /// The next number for anything that needs one.
    pub next: u32,
}

/// What a player can ask for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    /// Tells somebody to do something, after what they were told before.
    Order {
        person: PersonId,
        what: Activity,
    },
    /// Takes a task back.
    Cancel {
        person: PersonId,
        task: u32,
    },
    /// Moves a task to another place in somebody's queue.
    Shift {
        person: PersonId,
        task: u32,
        to: u8,
    },
    /// Asks for another speed. The world decides, see [`World::speed`].
    Speed(Speed),
    Build {
        lot: LotId,
        what: Build,
    },
    Lamp {
        lot: LotId,
        object: ObjectId,
        switch: Switch,
    },
    /// Brings a picture along, to hang or lay in the home. The bytes stay outside the world.
    Bring(PictureMeta),
    /// Somebody begins in a line of work, at its foot.
    TakeJob {
        person: PersonId,
        line: Line,
    },
    GiveUpJob(PersonId),
    /// How long somebody works, from the next day on.
    Hours {
        person: PersonId,
        hours: Hours,
    },
    /// What the household eats.
    Fare(Fare),
    /// Asks somebody of another household over for the evening.
    Ask {
        by: PersonId,
        guest: PersonId,
    },
    /// Somebody does not go where they said they would.
    Decline(PersonId),
    /// Sends a guest home.
    SendHome(PersonId),
    /// Whom the household lets in unasked.
    Door(Welcome),
    /// Lets another household have something made at home. Somebody of both has to be together.
    Hand {
        object: ObjectId,
        to: HouseholdId,
        terms: Terms,
    },
    /// Takes something lent back.
    CallBack(ObjectId),
    /// Whether something is expected of everybody in the household.
    Rule {
        rule: Rule,
        holds: bool,
    },
    /// Somebody becomes part of a circle, or is so no longer.
    Join {
        person: PersonId,
        circle: Circle,
    },
    Leave {
        person: PersonId,
        circle: Circle,
    },
    /// Somebody and whom they are married to have a child, who comes in a few days.
    HaveChild(PersonId),
    /// Takes what another household offers, or does not.
    Answer {
        object: ObjectId,
        takes: bool,
    },
}

/// Why a command was not carried out. Nothing has changed then.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Refusal {
    /// The player does not play here.
    Stranger,
    /// It belongs to another household.
    NotYours,
    /// There is no such person, thing or kind.
    Unknown,
    /// They cannot do that there.
    NotPossible,
    /// They do not like the other well enough for that.
    Unwilling,
    /// They know too little of it yet.
    NotSkilled,
    QueueFull,
    OffTheLot,
    /// Something stands there.
    InTheWay,
    /// It needs a wall behind it.
    NeedsWall,
    /// There is no wall to change.
    NoWall,
    /// Something hangs on that wall.
    WallInUse,
    TooDear,
    /// It needs a picture of the player's.
    NeedsPicture,
    TooManyPictures,
    TooMuch,
    /// They are at work or have something else on that evening.
    NoTime,
    /// They have been had in so often that they would be ashamed to come again.
    TooOften,
    /// There are guests enough, or things to answer.
    TooMany,
    /// Nobody of the two households is with the other.
    NobodyThere,
    /// They do not like it well enough.
    NotWanted,
    /// There is no wall or floor left for it.
    NoRoom,
    /// A guest does not do that.
    OnlyHosts,
    /// They are a child.
    TooYoung,
    /// Neither of two can leave their home, as nobody grown up would be left there.
    NeededAtHome,
    /// The others of a circle do not want them.
    NotWelcome,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Stranger => "you do not play here",
            Self::NotYours => "that is another household's",
            Self::Unknown => "there is no such thing",
            Self::NotPossible => "that cannot be done",
            Self::Unwilling => "they do not get on well enough for that",
            Self::NotSkilled => "they are not good enough at it yet",
            Self::QueueFull => "they have enough to do",
            Self::OffTheLot => "that is not on the lot",
            Self::InTheWay => "something is in the way",
            Self::NeedsWall => "it needs a wall behind it",
            Self::NoWall => "there is no wall",
            Self::WallInUse => "something hangs on that wall",
            Self::TooDear => "there is not enough money",
            Self::NeedsPicture => "choose a picture first",
            Self::TooManyPictures => "there are enough pictures",
            Self::TooMuch => "that is too much at once",
            Self::NoTime => "they have no time that evening",
            Self::TooOften => "they feel they should ask you first, after so many evenings",
            Self::TooMany => "that would be too many",
            Self::NobodyThere => "somebody of one home has to be at the other's",
            Self::NotWanted => "they do not like it well enough",
            Self::NoRoom => "there is no room left for it",
            Self::OnlyHosts => "a guest does not do that",
            Self::NotWelcome => "the others there do not want them",
            Self::TooYoung => "they are too young for that",
            Self::NeededAtHome => "neither can leave their home to nobody",
        })
    }
}

/// Something worth telling. Events are not part of the state: whoever shows or counts them takes
/// them after each tick.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// Somebody had to give something up.
    Setback {
        person: PersonId,
        what: Activity,
        because: Setback,
        told: bool,
    },
    /// Somebody finished something.
    Done {
        person: PersonId,
        what: Activity,
    },
    /// A round of a talk went well or badly.
    Said {
        person: PersonId,
        with: PersonId,
        well: bool,
    },
    Paid {
        person: PersonId,
        amount: i32,
    },
    /// Somebody made something and sold it.
    Sold {
        person: PersonId,
        amount: i32,
        /// What it took to make it.
        skill: Option<Skill>,
    },
    Bills {
        household: HouseholdId,
        amount: i32,
        owed: i32,
    },
    MissedWork(PersonId),
    LeftForWork(PersonId),
    CameHome(PersonId),
    FellAsleep(PersonId),
    Accident(PersonId),
    Woken(PersonId),
    TookJob(PersonId),
    SteppedUp(PersonId),
    SteppedDown(PersonId),
    /// Their work has no more use for them.
    Dismissed(PersonId),
    /// Somebody has become noticeably better at something: how good they are now.
    Better {
        person: PersonId,
        skill: Skill,
        level: i32,
    },
    Fulfilled {
        person: PersonId,
        wish: Wish,
    },
    GaveUpWish {
        person: PersonId,
        wish: Wish,
    },
    /// Something was finished and stays at home.
    Kept {
        person: PersonId,
        kind: Key,
    },
    /// Somebody picked what had grown.
    Harvested {
        person: PersonId,
        kind: Key,
        portions: i32,
    },
    /// What grew has died of thirst, or was left hanging for too long.
    Withered {
        household: HouseholdId,
        kind: Key,
    },
    /// Somebody did not keep to a rule of their home, and others there minded.
    BrokeRule {
        person: PersonId,
        rule: Rule,
    },
    /// A circle wants somebody no more.
    CastOut {
        person: PersonId,
        circle: Circle,
    },
    /// Two are a couple now.
    Paired {
        one: PersonId,
        other: PersonId,
    },
    /// Two have married, and one of them moves in with the other, if they did not live together.
    Married {
        one: PersonId,
        other: PersonId,
        moves: Option<PersonId>,
    },
    /// Two are no couple any more.
    Parted {
        one: PersonId,
        other: PersonId,
    },
    /// The child a household waited for is there.
    ChildCame {
        household: HouseholdId,
        child: PersonId,
    },
    /// A child is grown up.
    GrewUp(PersonId),
    /// Somebody has had no time for a relative who lives elsewhere for a week, and will miss them now.
    OutOfTouch {
        by: PersonId,
        other: PersonId,
    },
    /// Somebody has their birthday, or a couple its wedding day, today or tomorrow.
    DayComing {
        whose: PersonId,
        what: Feast,
        tomorrow: bool,
    },
    /// It is over: how many thought of it, and who of the family did not.
    DayOver {
        whose: PersonId,
        what: Feast,
        by: u8,
        missed: Vec<PersonId>,
    },
    /// A piece was taken for what the household owes.
    Taken {
        household: HouseholdId,
        kind: Key,
        worth: i32,
    },
    /// Somebody was let in at another home.
    CameOver {
        guest: PersonId,
        host: HouseholdId,
        asked: bool,
    },
    TurnedAway {
        guest: PersonId,
        host: HouseholdId,
        because: Closed,
    },
    /// A guest took their leave, and how it was.
    WentHome {
        guest: PersonId,
        host: HouseholdId,
        went: i8,
    },
    /// Somebody said they would come.
    Asked {
        by: PersonId,
        guest: PersonId,
        at: u64,
    },
    DidNotCome {
        guest: PersonId,
        host: HouseholdId,
    },
    /// The last of those who were asked for the evening has gone: see [`Household::held`].
    EveningOver {
        host: HouseholdId,
    },
    /// Something made in one home is in another now.
    Handed {
        from: HouseholdId,
        to: HouseholdId,
        maker: String,
        terms: Terms,
        price: i32,
    },
    /// A household would let another have something, and waits for an answer.
    Offered {
        to: HouseholdId,
        from: HouseholdId,
        terms: Terms,
    },
    /// Something lent has come back.
    BroughtBack {
        to: HouseholdId,
    },
    /// Somebody's wages went into something that does good to somebody dear, or to themselves.
    Provided {
        by: PersonId,
        whom: PersonId,
        kind: Key,
    },
    /// Somebody's wages built a room for somebody dear, or for themselves.
    Housed {
        by: PersonId,
        whom: PersonId,
    },
    /// A household nobody plays bought something.
    Furnished {
        household: HouseholdId,
        kind: Key,
    },
}

/// The world, what is worked out from it, and the catalogue it is furnished from.
#[derive(Clone, Debug)]
pub struct World {
    pub state: State,
    catalogue: Arc<Catalogue>,
    pub(crate) plans: BTreeMap<LotId, Plan>,
    events: Vec<Event>,
}

/// When the evening's lamps come on and the morning's go out, in minutes of the day.
pub const DUSK: u64 = 19 * 60;
pub const DAWN: u64 = 6 * 60 + 40;

/// Tasks a person can have ahead of them.
pub const QUEUE: usize = 8;

impl World {
    /// An empty neighbourhood on a Monday morning at seven.
    #[must_use]
    pub fn new(seed: u64, catalogue: Arc<Catalogue>) -> Self {
        Self::of(
            State {
                tick: 0,
                step: 7 * HOUR,
                chance: Chance::new(seed),
                lots: BTreeMap::new(),
                households: BTreeMap::new(),
                people: BTreeMap::new(),
                players: BTreeMap::new(),
                next: 1,
            },
            catalogue,
        )
    }

    /// A world that goes on from a state.
    #[must_use]
    pub fn of(state: State, catalogue: Arc<Catalogue>) -> Self {
        let mut world = Self {
            state,
            catalogue,
            plans: BTreeMap::new(),
            events: Vec::new(),
        };
        let lots: Vec<LotId> = world.state.lots.keys().copied().collect();
        for lot in lots {
            world.survey_again(lot);
        }
        world
    }

    #[must_use]
    pub fn catalogue(&self) -> &Arc<Catalogue> {
        &self.catalogue
    }

    /// The state's bytes, always in the same order.
    ///
    /// # Panics
    ///
    /// Never: the state has nothing that cannot be written.
    #[must_use]
    pub fn bytes(&self) -> Vec<u8> {
        postcard::to_stdvec(&self.state).expect("the state can be written")
    }

    /// A number that differs when anything in the state does.
    #[must_use]
    pub fn hash(&self) -> u64 {
        hash(&self.bytes())
    }

    /// What happened since the last call.
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub(crate) fn tell(&mut self, event: Event) {
        self.events.push(event);
    }

    pub(crate) fn number(&mut self) -> u32 {
        let number = self.state.next;
        self.state.next += 1;
        number
    }

    // ---- who and where ----

    #[must_use]
    pub fn person(&self, id: PersonId) -> Option<&Person> {
        self.state.people.get(&id)
    }

    #[must_use]
    pub fn lot(&self, id: LotId) -> Option<&Lot> {
        self.state.lots.get(&id)
    }

    /// The rooms and ways of a lot.
    ///
    /// # Panics
    ///
    /// If there is no such lot.
    #[must_use]
    pub fn plan(&self, lot: LotId) -> &Plan {
        &self.plans[&lot]
    }

    /// Works out a lot's rooms and ways again after it was changed.
    pub(crate) fn survey_again(&mut self, id: LotId) {
        if let Some(lot) = self.state.lots.get(&id) {
            self.plans.insert(id, Plan::new(lot, &self.catalogue));
        }
    }

    pub fn members(&self, household: HouseholdId) -> impl Iterator<Item = (PersonId, &Person)> {
        let all = self.state.people.iter();
        all.filter(move |(_, p)| p.household == household)
            .map(|(&id, p)| (id, p))
    }

    /// The lot a household lives on.
    #[must_use]
    pub fn home_of(&self, household: HouseholdId) -> Option<LotId> {
        let mut lots = self.state.lots.iter();
        lots.find(|(_, lot)| lot.owner == Some(household))
            .map(|(&id, _)| id)
    }

    // ---- time ----

    /// Days since the beginning; the first is 0, a Monday.
    #[must_use]
    pub fn day(&self) -> u64 {
        self.state.step / DAY
    }

    /// Minutes since midnight.
    #[must_use]
    pub fn minute(&self) -> u64 {
        self.state.step % DAY / MINUTE
    }

    /// Whether lamps are wanted.
    #[must_use]
    pub fn is_dark(&self) -> bool {
        !(DAWN..DUSK).contains(&self.minute())
    }

    /// How fast time passes: as slowly as any player here asks for. Whether that is right for
    /// several players is an open question (Atlas); it is answered here and nowhere else.
    #[must_use]
    pub fn speed(&self) -> Speed {
        let here = self.state.players.values().filter(|seat| seat.here);
        here.map(|seat| seat.wish).min().unwrap_or_default()
    }

    // ---- players ----

    /// A player takes a household, or comes back to it.
    pub fn join(&mut self, player: PlayerId, household: HouseholdId) -> Result<(), Refusal> {
        if !self.state.households.contains_key(&household) {
            return Err(Refusal::Unknown);
        }
        let seat = self.state.players.entry(player).or_insert(Seat {
            household,
            wish: Speed::Normal,
            here: true,
        });
        (seat.household, seat.here) = (household, true);
        Ok(())
    }

    /// A player goes; their household lives on.
    pub fn leave(&mut self, player: PlayerId) {
        if let Some(seat) = self.state.players.get_mut(&player) {
            seat.here = false;
        }
    }

    fn seat(&self, player: PlayerId) -> Result<&Seat, Refusal> {
        let seat = self.state.players.get(&player);
        seat.filter(|seat| seat.here).ok_or(Refusal::Stranger)
    }

    /// Whether a player may tell somebody what to do.
    pub fn may_direct(&self, player: PlayerId, person: PersonId) -> Result<(), Refusal> {
        let household = self.seat(player)?.household;
        let person = self.person(person).ok_or(Refusal::Unknown)?;
        (person.household == household)
            .then_some(())
            .ok_or(Refusal::NotYours)
    }

    /// Whether a player may change a lot.
    pub fn may_build(&self, player: PlayerId, lot: LotId) -> Result<HouseholdId, Refusal> {
        let household = self.seat(player)?.household;
        let lot = self.lot(lot).ok_or(Refusal::Unknown)?;
        (lot.owner == Some(household))
            .then_some(household)
            .ok_or(Refusal::NotYours)
    }

    /// Carries out a player's command, or says why not and changes nothing.
    ///
    /// # Errors
    ///
    /// See [`Refusal`].
    pub fn apply(&mut self, player: PlayerId, command: &Command) -> Result<(), Refusal> {
        let household = self.seat(player)?.household;
        match command {
            Command::Order { person, what } => {
                self.may_direct(player, *person)?;
                self.order(player, *person, *what)
            }
            Command::Cancel { person, task } => {
                self.may_direct(player, *person)?;
                self.cancel(*person, *task)
            }
            Command::Shift { person, task, to } => {
                self.may_direct(player, *person)?;
                self.shift(*person, *task, usize::from(*to))
            }
            Command::Speed(speed) => {
                let seat = self.state.players.get_mut(&player);
                seat.ok_or(Refusal::Stranger)?.wish = *speed;
                Ok(())
            }
            Command::Build { lot, what } => {
                let household = self.may_build(player, *lot)?;
                self.build(household, *lot, what)
            }
            Command::Lamp {
                lot,
                object,
                switch,
            } => {
                self.may_build(player, *lot)?;
                let home = self.state.lots.get_mut(lot).ok_or(Refusal::Unknown)?;
                let object = home.objects.get_mut(object).ok_or(Refusal::Unknown)?;
                let kind = self.catalogue.kind_of(&object.kind);
                if kind.is_none_or(|kind| kind.shape.lamp.is_none()) {
                    return Err(Refusal::NotPossible);
                }
                object.switch = *switch;
                Ok(())
            }
            Command::Bring(picture) => {
                picture.check().map_err(|_| Refusal::NotPossible)?;
                let home = self.state.households.get_mut(&household);
                let pictures = &mut home.ok_or(Refusal::Unknown)?.pictures;
                if !pictures.contains_key(&picture.id) && pictures.len() >= crate::picture::MOST {
                    return Err(Refusal::TooManyPictures);
                }
                pictures.insert(picture.id, picture.clone());
                Ok(())
            }
            Command::TakeJob { person, line } => {
                self.may_direct(player, *person)?;
                self.take_job(*person, *line)
            }
            Command::GiveUpJob(person) => {
                self.may_direct(player, *person)?;
                self.give_up_job(*person)
            }
            Command::Hours { person, hours } => {
                self.may_direct(player, *person)?;
                let person = self.state.people.get_mut(person).ok_or(Refusal::Unknown)?;
                if person.is_child() {
                    return Err(Refusal::TooYoung);
                }
                person.job.as_mut().ok_or(Refusal::NotPossible)?.hours = *hours;
                Ok(())
            }
            Command::Fare(fare) => {
                let home = self.state.households.get_mut(&household);
                home.ok_or(Refusal::Unknown)?.fare = *fare;
                Ok(())
            }
            Command::Rule { rule, holds } => {
                let home = self.state.households.get_mut(&household);
                let rules = &mut home.ok_or(Refusal::Unknown)?.rules;
                if *holds {
                    rules.insert(*rule);
                } else {
                    rules.remove(rule);
                }
                Ok(())
            }
            Command::Join { person, circle } => {
                self.may_direct(player, *person)?;
                self.join_circle(*person, *circle)
            }
            Command::Leave { person, circle } => {
                self.may_direct(player, *person)?;
                self.leave_circle(*person, *circle)
            }
            Command::HaveChild(person) => {
                self.may_direct(player, *person)?;
                self.have_child(*person)
            }
            Command::Ask { by, guest } => {
                self.may_direct(player, *by)?;
                self.ask_in(*by, *guest)
            }
            Command::Decline(person) => {
                self.may_direct(player, *person)?;
                self.decline(*person)
            }
            Command::SendHome(guest) => {
                let visit = self.person(*guest).ok_or(Refusal::Unknown)?.visit;
                if visit.is_none_or(|visit| visit.host != household) {
                    return Err(Refusal::NotYours);
                }
                self.send_home(*guest)
            }
            Command::Door(welcome) => {
                let home = self.state.households.get_mut(&household);
                home.ok_or(Refusal::Unknown)?.welcome = *welcome;
                Ok(())
            }
            Command::Hand { object, to, terms } => self.hand(household, *object, *to, *terms),
            Command::CallBack(object) => self.call_back(household, *object),
            Command::Answer { object, takes } => self.answer(household, *object, *takes),
        }
    }

    // ---- telling people what to do ----

    fn order(&mut self, player: PlayerId, id: PersonId, what: Activity) -> Result<(), Refusal> {
        self.can(id, &what)?;
        let step = self.state.step;
        let person = self.state.people.get_mut(&id).ok_or(Refusal::Unknown)?;
        if person.queue.len() >= QUEUE {
            return Err(Refusal::QueueFull);
        }
        let task = person.task(what, Why::Told, Some(player), step);
        // Their own ideas give way, unless they are off to work.
        let own = |task: &Task| {
            task.by.is_none()
                && !matches!(task.why, Why::Duty | Why::Asked | Why::Late | Why::Expected)
        };
        let before = person.queue.len();
        let first = person.queue.first().is_some_and(own);
        person.queue.retain(|task| !own(task));
        person.queue.push(task);
        if first && person.queue.len() <= before {
            self.settle(id);
        }
        Ok(())
    }

    /// Whether somebody could be told to do something.
    pub fn can(&self, id: PersonId, what: &Activity) -> Result<(), Refusal> {
        let person = self.person(id).ok_or(Refusal::Unknown)?;
        let home = person.lot().ok_or(Refusal::NotPossible)?;
        let lot = self.lot(home).ok_or(Refusal::Unknown)?;
        // Who may do what in a home that is not theirs is an open question (Atlas); it is answered
        // here, in [`World::is_for_guests`] and nowhere else.
        let guest = lot.owner != Some(person.household);
        let has = |object: ObjectId| lot.object(&self.catalogue, object).ok_or(Refusal::Unknown);
        match *what {
            Activity::Use { object, offer } => {
                let (it, kind) = has(object)?;
                let offer = kind.offers.get(usize::from(offer));
                let offer = offer.ok_or(Refusal::Unknown)?;
                offer.verb.as_ref().ok_or(Refusal::NotPossible)?;
                if guest && !Self::is_for_guests(offer) {
                    return Err(Refusal::OnlyHosts);
                }
                if offer.earns.is_some() && person.is_child() {
                    return Err(Refusal::TooYoung);
                }
                if offer.tends.is_some_and(|work| !it.wants(kind, work)) {
                    return Err(Refusal::NotPossible);
                }
            }
            Activity::Cook { .. } if person.is_child() => return Err(Refusal::TooYoung),
            Activity::Cook { hob: object } | Activity::Snack { store: object } => {
                if guest {
                    return Err(Refusal::OnlyHosts);
                }
                object.map(has).transpose()?;
            }
            Activity::Eat { meal: thing } | Activity::Clear { thing } => {
                lot.things.get(&thing).ok_or(Refusal::Unknown)?;
            }
            Activity::Talk { with, manner } => {
                let other = self.person(with).ok_or(Refusal::Unknown)?;
                if with == id || other.lot() != Some(home) {
                    return Err(Refusal::NotPossible);
                }
                match manner {
                    Manner::Teach => self.may_teach(id, person, with, other)?,
                    Manner::Learn => self.may_teach(with, other, id, person)?,
                    Manner::Court | Manner::Propose | Manner::Congratulate => {
                        self.would_agree((id, person), (with, other), manner)?;
                    }
                    _ => {}
                }
            }
            Activity::Listen { to } => {
                let other = self.person(to).ok_or(Refusal::Unknown)?;
                if to == id || other.lot() != Some(home) || self.plays(home, other).is_none() {
                    return Err(Refusal::NotPossible);
                }
            }
            Activity::Go { to } => {
                if !lot.has_cell(to.cell()) || !self.plan(home).is_free(to.cell()) {
                    return Err(Refusal::InTheWay);
                }
            }
            Activity::Visit { to } => {
                self.home_of(to).ok_or(Refusal::Unknown)?;
                let there = person.visit.is_some_and(|visit| visit.host == to);
                if to == person.household || there {
                    return Err(Refusal::NotPossible);
                }
            }
            Activity::GoHome => {
                person.visit.ok_or(Refusal::NotPossible)?;
            }
            // They go by themselves when it is time.
            Activity::Work | Activity::Meet { .. } | Activity::Drop | Activity::Linger => {
                return Err(Refusal::NotPossible);
            }
        }
        Ok(())
    }

    fn cancel(&mut self, id: PersonId, task: u32) -> Result<(), Refusal> {
        let person = self.state.people.get_mut(&id).ok_or(Refusal::Unknown)?;
        let at = person.queue.iter().position(|t| t.id == task);
        let at = at.ok_or(Refusal::Unknown)?;
        let gone = person.queue.remove(at);
        if gone.what == Activity::Work
            && let Some(mut person) = self.state.people.remove(&id)
        {
            self.miss_day(id, &mut person);
            self.state.people.insert(id, person);
        }
        if at == 0 {
            self.settle(id);
        }
        // Whoever is kept from going out does not go, and whoever is kept from leaving stays on.
        let later = self.state.step + 45 * MINUTE;
        if gone.why == Why::Asked {
            let _ = self.decline(id);
        } else if gone.why == Why::Late
            && let Some(visit) = self
                .state
                .people
                .get_mut(&id)
                .and_then(|p| p.visit.as_mut())
        {
            visit.until = visit.until.max(later);
        }
        Ok(())
    }

    /// Whether somebody teaches another something, and will.
    fn may_teach(
        &self,
        id: PersonId,
        teacher: &Person,
        with: PersonId,
        learner: &Person,
    ) -> Result<(), Refusal> {
        self.lesson(teacher, learner).ok_or(Refusal::NotPossible)?;
        debug_assert!(id != with, "nobody teaches themselves");
        let willing = teacher.would_help(with);
        willing.then_some(()).ok_or(Refusal::Unwilling)
    }

    /// What one of two can show the other: what the other wants or needs to know first, and else
    /// where they are farthest apart.
    #[must_use]
    pub fn lesson(&self, teacher: &Person, learner: &Person) -> Option<Skill> {
        let ahead = |skill: &Skill| teacher.skill(*skill) - learner.skill(*skill);
        let all = Skill::ALL.into_iter().filter(|skill| ahead(skill) >= 15);
        all.max_by_key(|skill| (self.strives_for(learner, *skill), ahead(skill)))
    }

    /// Whoever was off to work stays: it is not theirs any more.
    pub(crate) fn drop_duty(&mut self, id: PersonId) {
        let Some(person) = self.state.people.get_mut(&id) else {
            return;
        };
        let first = person
            .queue
            .first()
            .is_some_and(|task| task.what == Activity::Work);
        person.queue.retain(|task| task.what != Activity::Work);
        if first {
            self.settle(id);
        }
    }

    fn shift(&mut self, id: PersonId, task: u32, to: usize) -> Result<(), Refusal> {
        let person = self.state.people.get_mut(&id).ok_or(Refusal::Unknown)?;
        let at = person.queue.iter().position(|t| t.id == task);
        let at = at.ok_or(Refusal::Unknown)?;
        let to = to.min(person.queue.len() - 1);
        let moved = person.queue.remove(at);
        person.queue.insert(to, moved);
        if (at == 0) != (to == 0) {
            // Whatever was being done is taken up again later, from where it can be.
            for task in &mut person.queue {
                task.step = Step::Next;
            }
            self.settle(id);
        }
        Ok(())
    }

    /// Whether a lamp burns now.
    #[must_use]
    pub fn is_lit(&self, lot: LotId, object: ObjectId) -> bool {
        let Some(it) = self.lot(lot).and_then(|home| home.objects.get(&object)) else {
            return false;
        };
        match it.switch {
            Switch::On => true,
            Switch::Off => false,
            Switch::ByItself => self.is_dark() && self.is_anybody_up(lot, it.cell.tile()),
        }
    }

    /// Whether somebody awake is in the room of a tile.
    fn is_anybody_up(&self, lot: LotId, tile: Tile) -> bool {
        let plan = self.plan(lot);
        let room = plan.room_at(tile);
        let mut people = self.state.people.values();
        people.any(|p| p.lot() == Some(lot) && plan.room(p.spot) == room && !self.is_asleep(p))
    }

    // ---- time passes ----

    /// One tick of real time: as many steps of the game's time as the speed says, maybe none.
    pub fn tick(&mut self) {
        self.state.tick += 1;
        for _ in 0..self.speed().steps() {
            self.step();
        }
    }

    /// One step of the game's time, whatever anybody asks for.
    pub fn step(&mut self) {
        self.state.step += 1;
        if self.state.step.is_multiple_of(HOUR) {
            self.hour_of_money();
            self.hour_of_families();
            self.hour_of_feasts();
            self.hour_of_street();
            self.hour_of_growth();
        }
        if self.state.step.is_multiple_of(30 * MINUTE) {
            self.spoil();
            self.close_meetings();
        }
        let people: Vec<PersonId> = self.state.people.keys().copied().collect();
        for id in people {
            // Whoever acts is taken out meanwhile: all others are in the world.
            if let Some(mut person) = self.state.people.remove(&id) {
                if self.state.step.is_multiple_of(HOUR) {
                    self.hour_of_life(id, &mut person);
                }
                let (bed, home) = (person.bed, person.household);
                self.live(id, &mut person);
                let moved = person.bed != bed && person.household == home;
                self.state.people.insert(id, person);
                if moved {
                    self.changed_beds(id, bed);
                }
            }
        }
    }
}

impl Person {
    pub(crate) fn task(
        &mut self,
        what: Activity,
        why: Why,
        by: Option<PlayerId>,
        since: u64,
    ) -> Task {
        let id = self.next_task;
        self.next_task += 1;
        Task {
            id,
            what,
            by,
            why,
            stage: 0,
            step: Step::Next,
            since,
            held: 0,
            thing: None,
            tally: (0, 0),
        }
    }
}
