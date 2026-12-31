//! How things get done: which errand of a task comes next, where it can be done, and what it leaves
//! behind. An errand is chosen only when the one before it is over, from how the home is then.

use crate::catalogue::{
    Key, Kind, Movement, Need, Offer, Posture, Prop, Service, Skill, Stands, Whence,
};
use crate::circle::Rule;
use crate::evening::{BEFORE, LUCK};
use crate::feast::{CAKE, TROUBLE};
use crate::grid::{Cell, Spot, Turn};
use crate::home::{At, HouseholdId, LotId, Made, Object, ObjectId, Switch, ThingId, ThingKind};
use crate::person::{
    DAY, Deed, HOUR, MINUTE, Moment, Person, PersonId, SHUNNED, Shun, Trait, Whereabouts,
};
use crate::plan::Reach;
use crate::purse::Fare;
use crate::street::GUEST_SHARE;
use crate::task::{Activity, Errand, Manner, Setback, Spotted, Step, Task, Why};
use crate::world::{Event, World};

/// What something small costs.
pub const SNACK: i32 = 3;
/// Below this a household buys only plain food.
const SHORT: i32 = 60;
/// How long a cooked meal can be eaten.
pub const KEEPS: u64 = 10 * HOUR;
/// Minutes of a round of a talk, and its steps.
const ROUND_MINUTES: i32 = 5;
const ROUND: u32 = ROUND_MINUTES as u32 * MINUTE as u32;

/// What comes next in a task.
pub(crate) enum Next {
    Do(Errand),
    Done,
    Fail(Setback),
    /// Try again in a while.
    Hold(Setback),
}

const fn minutes(least: i32, most: i32) -> (u32, u32) {
    (least as u32 * MINUTE as u32, most as u32 * MINUTE as u32)
}

/// Which seats will do.
#[derive(Clone, Copy)]
pub(crate) enum Seats {
    Any,
    /// Where a plate can stand before one.
    AtTable,
    /// Whence where one sees an object.
    Facing(ObjectId),
    /// In the same room as a spot and not far from it.
    Within(Spot),
}

impl World {
    /// The cells from which something at a place can be done.
    pub(crate) fn reaching(&self, home: LotId, at: &Spotted) -> Vec<Cell> {
        let (Some(lot), plan) = (self.lot(home), self.plan(home)) else {
            return Vec::new();
        };
        match *at {
            Spotted::Place { object, place } => {
                let Some((object, kind)) = lot.object(self.catalogue(), object) else {
                    return Vec::new();
                };
                let Some(place) = kind.shape.places.get(usize::from(place)) else {
                    return Vec::new();
                };
                // One does not reach through a wall.
                let room = plan.room_at(object.cell.tile());
                let from = object.from(kind, place);
                from.filter(|&cell| plan.is_free(cell) && plan.room_at(cell.tile()) == room)
                    .collect()
            }
            Spotted::Floor(spot) => vec![spot.cell()],
            Spotted::By(other) => {
                let Some(other) = self.state.people.get(&other) else {
                    return Vec::new();
                };
                let (cell, room) = (other.spot.cell(), plan.room(other.spot));
                let near = (-2..=2).flat_map(|y| (-2..=2).map(move |x| cell.offset(x, y)));
                let good = |cell: &Cell| {
                    let far = cell.middle().distance(other.spot);
                    (600..1250).contains(&far)
                        && plan.is_free(*cell)
                        && plan.room_at(cell.tile()) == room
                };
                near.filter(good)
                    .filter(|cell| self.others(home).all(|(_, p)| p.spot.cell() != *cell))
                    .collect()
            }
        }
    }

    /// Whether nobody else is at a place or on the way there. Who lies on a sofa takes all of it.
    pub(crate) fn is_place_free(&self, home: LotId, object: ObjectId, place: u8) -> bool {
        let Some((_, kind)) = self
            .lot(home)
            .and_then(|lot| lot.object(self.catalogue(), object))
        else {
            return false;
        };
        let posture = |place: u8| kind.shape.places.get(usize::from(place)).map(|p| p.posture);
        let mixed = kind.shape.places.iter().any(|p| p.posture == Posture::Sit);
        let whole = |place: u8| mixed && posture(place) == Some(Posture::Lie);
        self.others(home).all(|(_, other)| {
            let errand = other.queue.first().and_then(Task::errand);
            errand.is_none_or(|errand| match errand.at {
                Spotted::Place {
                    object: o,
                    place: p,
                } if o == object => p != place && !whole(p) && !whole(place),
                _ => true,
            })
        })
    }

    /// The nearest free place among some of an object's; `Err` says what is wrong with them all.
    fn free_place(
        &self,
        home: LotId,
        object: ObjectId,
        places: &[u8],
        reach: &Reach,
    ) -> Result<(u8, i32), Setback> {
        let mut why = Setback::NoWay;
        let mut best: Option<(i32, u8)> = None;
        for &place in places {
            let cells = self.reaching(home, &Spotted::Place { object, place });
            let Some(far) = cells.into_iter().filter_map(|cell| reach.to(cell)).min() else {
                continue;
            };
            if self.is_place_free(home, object, place) {
                best = Some(best.map_or((far, place), |best| best.min((far, place))));
            } else {
                why = Setback::Taken;
            }
        }
        best.map(|(far, place)| (place, far)).ok_or(why)
    }

    /// The best free seat: a good one is worth a walk.
    pub(crate) fn best_seat(
        &self,
        home: LotId,
        seats: Seats,
        reach: &Reach,
        near: Option<Spot>,
    ) -> Option<(ObjectId, u8, i32)> {
        let lot = self.lot(home)?;
        let mut best: Option<(i32, ObjectId, u8, i32)> = None;
        for (id, object, kind) in lot.furniture(self.catalogue()) {
            let Some((_, offer)) = kind.offer_of(Service::Seat) else {
                continue;
            };
            for &place in &offer.places {
                let fits = match seats {
                    Seats::Any => true,
                    Seats::AtTable => self.slot_before(home, id, place).is_some(),
                    Seats::Facing(shown) => self.is_facing(home, id, place, shown),
                    Seats::Within(spot) => {
                        let plan = self.plan(home);
                        object.middle(kind).distance(spot) < 6500
                            && plan.room_at(object.cell.tile()) == plan.room(spot)
                    }
                };
                if !fits {
                    continue;
                }
                let Ok((_, far)) = self.free_place(home, id, &[place], reach) else {
                    continue;
                };
                let away = near.map_or(0, |near| object.middle(kind).distance(near));
                let good = far + away - offer.quality * 60;
                if best.is_none_or(|(b, ..)| good < b) {
                    best = Some((good, id, place, far));
                }
            }
        }
        best.map(|(_, id, place, far)| (id, place, far))
    }

    /// The free slot of a table right before a seat.
    pub(crate) fn slot_before(
        &self,
        home: LotId,
        seat: ObjectId,
        place: u8,
    ) -> Option<(ObjectId, u8, Spot)> {
        let (spot, looks, ..) = self.lot(home)?.place(self.catalogue(), seat, place)?;
        let (x, y) = looks.ahead();
        let before = spot.plus((x * 480, y * 480));
        let room = self.plan(home).room(spot);
        self.free_slot(home, |at, kind| {
            kind.serves(Service::Table)
                && at.distance(before) < 300
                && self.plan(home).room(at) == room
        })
    }

    /// Whether one sees an object from a seat: in the same room, before it and not too far.
    fn is_facing(&self, home: LotId, seat: ObjectId, place: u8, shown: ObjectId) -> bool {
        let sees = || {
            let lot = self.lot(home)?;
            let (spot, looks, ..) = lot.place(self.catalogue(), seat, place)?;
            let (object, kind) = lot.object(self.catalogue(), shown)?;
            let at = object.middle(kind);
            let far = spot.distance(at);
            let dot = |turn: Turn, (x, y): (i32, i32)| {
                let (u, v) = turn.ahead();
                u * x + v * y
            };
            let plan = self.plan(home);
            Some(
                (1000..6000).contains(&far)
                    && dot(looks, spot.to(at)) * 10 > far * 6
                    && dot(object.turn, at.to(spot)) * 10 > far * 5
                    && plan.room(spot) == plan.room_at(object.cell.tile()),
            )
        };
        sees().unwrap_or(false)
    }

    /// The first slot that is free and fits.
    pub(crate) fn free_slot(
        &self,
        home: LotId,
        fits: impl Fn(Spot, &Kind) -> bool,
    ) -> Option<(ObjectId, u8, Spot)> {
        let lot = self.lot(home)?;
        // A plate is promised to whoever is on the way to eat it there.
        let promised = |object: ObjectId, spot: Spot| {
            self.others(home).any(|(_, other)| {
                other.queue.first().is_some_and(|task| {
                    matches!(task.what, Activity::Eat { .. })
                        && matches!(task.errand().map(|e| e.at), Some(Spotted::Place { object: seat, place })
                            if lot.place(self.catalogue(), seat, place).is_some_and(|(at, looks, ..)| {
                                let (x, y) = looks.ahead();
                                at.plus((x * 480, y * 480)).distance(spot) < 300
                            }))
                }) && lot.objects.contains_key(&object)
            })
        };
        for (id, object, kind) in lot.furniture(self.catalogue()) {
            for (slot, &(x, _, y)) in kind.shape.slots.iter().enumerate() {
                let spot = object.point(kind, (x, y));
                if fits(spot, kind) && lot.in_slot(id, slot as u8).is_none() && !promised(id, spot)
                {
                    return Some((id, slot as u8, spot));
                }
            }
        }
        None
    }

    /// The nearest object that does a service, with a free place at it.
    pub(crate) fn serving(
        &self,
        home: LotId,
        service: Service,
        only: Option<ObjectId>,
        reach: &Reach,
    ) -> Result<(ObjectId, u8, u8, i32), Setback> {
        let mut why = Setback::Gone;
        let mut best: Option<(i32, ObjectId, u8, u8)> = None;
        for (id, _, kind) in
            (self.lot(home).into_iter()).flat_map(|lot| lot.furniture(self.catalogue()))
        {
            let Some((index, offer)) = kind.offer_of(service) else {
                continue;
            };
            if only.is_some_and(|only| only != id) {
                continue;
            }
            match self.free_place(home, id, &offer.places, reach) {
                Ok((place, far)) => {
                    let found = (far, id, index, place);
                    best = Some(best.map_or(found, |best| best.min(found)));
                }
                Err(because) if why != Setback::Taken => why = because,
                Err(_) => {}
            }
        }
        best.map(|(far, id, index, place)| (id, index, place, far))
            .ok_or(why)
    }

    /// The free cell nearest on foot from which one can reach a spot.
    fn beside(&self, home: LotId, spot: Spot, reach: &Reach) -> Option<(Spot, i32)> {
        let plan = self.plan(home);
        let cell = spot.cell();
        let room = plan.room(spot);
        let near = (-3..=3).flat_map(|y| (-3..=3).map(move |x| cell.offset(x, y)));
        near.filter(|c| c.middle().distance(spot) < 1150 && plan.room_at(c.tile()) == room)
            .filter_map(|c| {
                let far = reach.to(c)?;
                // Rather a longer walk than a longer arm.
                Some((far + c.middle().distance(spot) * 3, c, far))
            })
            .min()
            .map(|(_, cell, far)| (cell.middle(), far))
    }

    /// What somebody does next in the task at hand.
    pub(crate) fn next_errand(&mut self, id: PersonId, person: &mut Person, home: LotId) -> Next {
        let Some(task) = person.queue.first().cloned() else {
            return Next::Done;
        };
        let told = task.by.is_some();
        let wait = |because: Setback| match because {
            Setback::Taken | Setback::Occupied | Setback::NotNow if told => Next::Hold(because),
            _ => Next::Fail(because),
        };
        let reach = self.plan(home).reach(person.spot.cell());
        match task.what {
            Activity::Use { object, offer } => {
                self.next_use(person, home, &task, object, offer, &reach, &wait)
            }
            Activity::Cook { hob } => self.next_cook(id, person, home, &task, hob, &reach, &wait),
            Activity::Snack { store } => {
                if task.stage == 0 {
                    return match self.serving(home, Service::ColdStore, store, &reach) {
                        Ok((object, offer, place, _)) => Next::Do(Errand {
                            at: Spotted::Place { object, place },
                            offer: Some((object, offer)),
                            movement: Movement::Reach,
                            prop: None,
                            steps: minutes(2, 3),
                        }),
                        Err(Setback::Gone) => Next::Fail(Setback::NoFridge),
                        Err(because) => wait(because),
                    };
                }
                if task.stage > 1 {
                    return Next::Done;
                }
                Next::Do(self.sit_with(person, home, Prop::Snack, minutes(8, 9), &reach))
            }
            Activity::Eat { meal } => self.next_eat(person, home, &task, meal, &reach),
            Activity::Clear { thing } => self.next_clear(id, home, &task, thing, &reach, &wait),
            Activity::Talk { with, manner } => {
                if task.stage > 0 {
                    return Next::Done;
                }
                let Some(other) = self
                    .state
                    .people
                    .get(&with)
                    .filter(|o| o.lot() == Some(home))
                else {
                    return Next::Fail(Setback::NotNow);
                };
                if !self.is_open_to_talk(home, other) || other.heeds.is_some_and(|by| by != id) {
                    return wait(Setback::NotNow);
                }
                if let Some(other) = self.state.people.get_mut(&with) {
                    other.heeds = Some(id);
                }
                let movement = if manner == Manner::Quarrel {
                    Movement::Quarrel
                } else {
                    Movement::Talk
                };
                Next::Do(Errand {
                    at: Spotted::By(with),
                    offer: None,
                    movement,
                    prop: None,
                    steps: (4 * ROUND, 7 * ROUND),
                })
            }
            Activity::Listen { to } => {
                if task.stage > 0 {
                    return Next::Done;
                }
                self.next_listen(person, home, to)
            }
            Activity::Work => {
                if task.stage > 0 {
                    return Next::Done;
                }
                let gate = self.lot(home).map_or(person.spot, |lot| lot.gate.middle());
                Next::Do(Errand {
                    at: Spotted::Floor(gate),
                    offer: None,
                    movement: Movement::Stand,
                    prop: None,
                    steps: (1, 1),
                })
            }
            Activity::Visit { .. } | Activity::GoHome | Activity::Meet { .. } => {
                if task.stage > 0 {
                    return Next::Done;
                }
                if let Activity::Meet { circle } = task.what
                    && !self.meets_still(circle, 25)
                {
                    return Next::Fail(Setback::TooLate);
                }
                let gate = self.lot(home).map_or(person.spot, |lot| lot.gate.middle());
                Next::Do(Errand {
                    at: Spotted::Floor(gate),
                    offer: None,
                    movement: Movement::Stand,
                    prop: None,
                    steps: (1, 1),
                })
            }
            Activity::Go { to } => {
                if task.stage > 0 {
                    return Next::Done;
                }
                Next::Do(Errand {
                    at: Spotted::Floor(to.cell().middle()),
                    offer: None,
                    movement: Movement::Stand,
                    prop: None,
                    steps: minutes(4, 4),
                })
            }
            Activity::Drop => {
                if task.stage > 0 {
                    return Next::Done;
                }
                person.feel(Moment::SleptOnFloor, None, self.state.step);
                Next::Do(Errand {
                    at: Spotted::Floor(person.spot),
                    offer: None,
                    movement: Movement::SleepOnFloor,
                    prop: None,
                    steps: minutes(180, 240),
                })
            }
            Activity::Linger => {
                if task.stage > 0 {
                    return Next::Done;
                }
                let plan = self.plan(home);
                let here = person.spot.cell();
                let room = plan.room(person.spot);
                // A few steps, but not back out into the garden at night.
                let near: Vec<Cell> = (-3..=3)
                    .flat_map(|y| (-3..=3).map(move |x| here.offset(x, y)))
                    .filter(|&c| plan.is_free(c) && plan.room_at(c.tile()) == room)
                    .filter(|&c| self.others(home).all(|(_, p)| p.spot.cell() != c))
                    .collect();
                let at = self.state.chance.pick(&near).copied().unwrap_or(here);
                Next::Do(Errand {
                    at: Spotted::Floor(at.middle()),
                    offer: None,
                    movement: Movement::Stand,
                    prop: None,
                    steps: minutes(2, 5),
                })
            }
        }
    }

    /// What is put on the table: with an empty purse only plain things.
    #[must_use]
    pub fn fare(&self, household: HouseholdId) -> Fare {
        let home = self.state.households.get(&household);
        home.map_or(Fare::Plain, |home| {
            if home.money < SHORT {
                Fare::Plain
            } else {
                home.fare
            }
        })
    }

    /// Those a cook counts in: everybody at home but whom they cannot stand.
    /// When guests are coming, also those who will be back by then: nobody cooks twice
    /// for the same table.
    fn eaters(&self, cook: &Person, home: LotId) -> i32 {
        let evening = self.has_evening(cook.household, home);
        let soon = self.state.step + 2 * HOUR;
        let there = |person: &Person| match person.at {
            Whereabouts::Lot(lot) => lot == home,
            Whereabouts::Work { until, .. } | Whereabouts::Circle { until, .. } => {
                evening && until <= soon
            }
            Whereabouts::Street { to, until } => evening && to == home && until <= soon,
        };
        self.members(cook.household)
            .filter(|(id, p)| there(p) && cook.liking(*id) > SHUNNED)
            .count() as i32
            + 1
    }

    /// Guests who have had nothing yet, and those who will be there soon.
    pub(crate) fn to_feed(&self, host: HouseholdId, home: LotId) -> i32 {
        let hungry = |person: &Person| {
            person.needs.of(Need::Food) < 88 && person.visit.is_some_and(|visit| visit.fed == 0)
        };
        let here = self.guests(home).filter(|(_, person)| hungry(person));
        (here.count() + self.expected(host, BEFORE).count()) as i32
    }

    /// Whether everybody of the household sits in this room over a meal, one of them being taken
    /// out of the world meanwhile.
    fn is_everybody_eating(&self, person: &Person, home: LotId) -> bool {
        let plan = self.plan(home);
        let room = plan.room(person.spot);
        let mut others = self.members(person.household).peekable();
        others.peek().is_some()
            && others.all(|(_, other)| {
                other.lot() == Some(home)
                    && plan.room(other.spot) == room
                    && other.queue.first().is_some_and(|task| {
                        matches!(task.what, Activity::Eat { .. })
                            && task.stage == 1
                            && task.acting().is_some()
                    })
            })
    }

    /// Whether somebody can be spoken to: not asleep, not on the way out, not behind a door.
    pub(crate) fn is_open_to_talk(&self, home: LotId, other: &Person) -> bool {
        let task = other.queue.first();
        !self.is_asleep(other)
            && task.is_none_or(|task| {
                task.why != Why::Duty
                    && !matches!(task.what, Activity::Drop)
                    && !(task.by.is_some() && matches!(task.step, Step::Walk { .. }))
                    && task.errand().is_none_or(|errand| {
                        !self
                            .offer(home, errand.offer)
                            .is_some_and(|(_, offer)| offer.private || offer.asleep)
                    })
            })
    }

    #[allow(clippy::too_many_arguments)]
    fn next_use(
        &self,
        person: &Person,
        home: LotId,
        task: &Task,
        object: ObjectId,
        index: u8,
        reach: &Reach,
        wait: &dyn Fn(Setback) -> Next,
    ) -> Next {
        let Some((kind, offer)) = self.offer(home, Some((object, index))) else {
            return Next::Fail(Setback::Gone);
        };
        if offer.asleep && task.stage == 0 && !self.may_lie(person, home, object) {
            return wait(Setback::Taken);
        }
        if let (Some(work), 0) = (offer.tends, task.stage) {
            let it = self.lot(home).and_then(|lot| lot.objects.get(&object));
            if !it.is_some_and(|it| it.wants(kind, work)) {
                return Next::Fail(Setback::NoUse);
            }
        }
        let errand = |at, movement, offer: &Offer| Errand {
            at,
            offer: Some((object, index)),
            movement,
            prop: offer.prop,
            steps: minutes(offer.minutes.0, offer.minutes.1),
        };
        match (offer.from, task.stage) {
            (Whence::Here, 0) => match self.free_place(home, object, &offer.places, reach) {
                Ok((place, _)) => {
                    let at = Spotted::Place { object, place };
                    let room = self.lot(home).and_then(|lot| {
                        self.plan(home)
                            .room_at(lot.objects.get(&object)?.cell.tile())
                    });
                    if offer.private && room.is_some_and(|room| self.is_private(home, room)) {
                        return wait(Setback::Occupied);
                    }
                    Next::Do(errand(at, offer.movement, offer))
                }
                Err(because) => wait(because),
            },
            (Whence::Facing, 0) => {
                if let Some((seat, place, _)) =
                    self.best_seat(home, Seats::Facing(object), reach, None)
                {
                    let at = Spotted::Place {
                        object: seat,
                        place,
                    };
                    return Next::Do(errand(at, offer.movement, offer));
                }
                let all: Vec<u8> = (0..kind.shape.places.len() as u8).collect();
                match self.free_place(home, object, &all, reach) {
                    Ok((place, _)) => {
                        // It is no seat: one stands there for as long as one likes to.
                        let at = Spotted::Place { object, place };
                        let mut errand = errand(at, Movement::StandWatch, offer);
                        errand.steps.1 = errand.steps.1.min(errand.steps.0 * 3 / 2);
                        Next::Do(errand)
                    }
                    Err(because) => wait(because),
                }
            }
            (Whence::Seat, 0) => {
                let all: Vec<u8> = (0..kind.shape.places.len() as u8).collect();
                match self.free_place(home, object, &all, reach) {
                    Ok((place, _)) => Next::Do(Errand {
                        at: Spotted::Place { object, place },
                        offer: None,
                        movement: Movement::Reach,
                        prop: None,
                        steps: minutes(1, 2),
                    }),
                    Err(because) => wait(because),
                }
            }
            (Whence::Seat, 1) => {
                if let Some((seat, place, _)) =
                    self.best_seat(home, Seats::Any, reach, Some(person.spot))
                {
                    let at = Spotted::Place {
                        object: seat,
                        place,
                    };
                    return Next::Do(errand(at, offer.movement, offer));
                }
                let mut errand = errand(Spotted::Floor(person.spot), Movement::StandRead, offer);
                errand.steps.1 = errand.steps.0;
                Next::Do(errand)
            }
            _ => Next::Done,
        }
    }

    /// Something eaten from the hand: on a seat nearby or else on one's feet.
    fn sit_with(
        &self,
        person: &Person,
        home: LotId,
        prop: Prop,
        steps: (u32, u32),
        reach: &Reach,
    ) -> Errand {
        let table = self.best_seat(home, Seats::AtTable, reach, Some(person.spot));
        let seat = table.or_else(|| self.best_seat(home, Seats::Any, reach, Some(person.spot)));
        let (at, movement) = seat.map_or(
            (Spotted::Floor(person.spot), Movement::StandEat),
            |(object, place, _)| (Spotted::Place { object, place }, Movement::SitEat),
        );
        Errand {
            at,
            offer: None,
            movement,
            prop: Some(prop),
            steps,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn next_cook(
        &mut self,
        id: PersonId,
        person: &mut Person,
        home: LotId,
        task: &Task,
        hob: Option<ObjectId>,
        reach: &Reach,
        wait: &dyn Fn(Setback) -> Next,
    ) -> Next {
        let step = |found: Result<(ObjectId, u8, u8, i32), Setback>,
                    none: Setback,
                    movement,
                    prop| match found {
            Ok((object, offer, place, _)) => {
                let kind = self.offer(home, Some((object, offer)));
                let (least, most) = kind.map_or((1, 2), |(_, offer)| offer.minutes);
                // Practice makes quick.
                let most = most - (most - least) * person.skill(Skill::Cooking) / 200;
                Next::Do(Errand {
                    at: Spotted::Place { object, place },
                    offer: Some((object, offer)),
                    movement,
                    prop,
                    steps: minutes(least, most),
                })
            }
            Err(Setback::Gone) => Next::Fail(none),
            Err(because) => wait(because),
        };
        match task.stage {
            0 => {
                // Before anything is taken out: is there a stove at all?
                if let Err(because @ (Setback::Gone | Setback::NoWay)) =
                    self.serving(home, Service::Hob, hob, reach)
                {
                    let because = if because == Setback::Gone {
                        Setback::NoStove
                    } else {
                        because
                    };
                    return Next::Fail(because);
                }
                let store = self.serving(home, Service::ColdStore, None, reach);
                step(store, Setback::NoFridge, Movement::Reach, None)
            }
            1 => {
                let worktop = self.serving(home, Service::Worktop, None, reach);
                if worktop.is_err() {
                    // In the pan it goes as it is.
                    if let Some(task) = person.queue.first_mut() {
                        task.stage = 2;
                        task.tally.0 = -20;
                    }
                    return self.next_errand(id, person, home);
                }
                step(worktop, Setback::Gone, Movement::Chop, None)
            }
            2 => {
                let hob = self.serving(home, Service::Hob, hob, reach);
                step(hob, Setback::NoStove, Movement::Stir, Some(Prop::Pot))
            }
            3 => {
                if !task
                    .thing
                    .is_some_and(|pot| self.carried(home, id).contains(&pot))
                {
                    return Next::Done;
                }
                let table = |_: Spot, kind: &Kind| kind.serves(Service::Table);
                let other = |_: Spot, kind: &Kind| kind.serves(Service::Worktop);
                let at = (self
                    .free_slot(home, table)
                    .or_else(|| self.free_slot(home, other)))
                .and_then(|(_, _, spot)| self.beside(home, spot, reach));
                Next::Do(Errand {
                    at: Spotted::Floor(at.map_or(person.spot, |(spot, _)| spot)),
                    offer: None,
                    movement: Movement::Reach,
                    prop: person.hands.or(Some(Prop::Pot)),
                    steps: minutes(1, 1),
                })
            }
            _ => Next::Done,
        }
    }

    fn next_eat(
        &mut self,
        person: &mut Person,
        home: LotId,
        task: &Task,
        meal: ThingId,
        reach: &Reach,
    ) -> Next {
        match task.stage {
            0 => {
                let lot = self.lot(home);
                let pot = lot.and_then(|lot| lot.things.get(&meal));
                let Some(pot) = pot.filter(|pot| matches!(pot.kind, ThingKind::Meal { .. })) else {
                    return Next::Fail(Setback::NothingToEat);
                };
                let spot = lot.and_then(|lot| lot.thing_spot(self.catalogue(), pot));
                let Some(spot) = spot else {
                    // Still in the cook's hands.
                    return Next::Hold(Setback::NothingToEat);
                };
                match self.beside(home, spot, reach) {
                    None => Next::Fail(Setback::NoWay),
                    Some((at, _)) => Next::Do(Errand {
                        at: Spotted::Floor(at),
                        offer: None,
                        movement: Movement::Reach,
                        prop: None,
                        steps: minutes(1, 1),
                    }),
                }
            }
            1 if task.thing.is_some() => {
                let errand = self.sit_with(person, home, Prop::Plate, minutes(16, 26), reach);
                Next::Do(errand)
            }
            _ => Next::Done,
        }
    }

    fn next_clear(
        &self,
        id: PersonId,
        home: LotId,
        task: &Task,
        thing: ThingId,
        reach: &Reach,
        wait: &dyn Fn(Setback) -> Next,
    ) -> Next {
        match task.stage {
            0 => {
                let sink = self.serving(home, Service::WashUp, None, reach);
                if let Err(because @ (Setback::Gone | Setback::NoWay)) = sink {
                    let because = if because == Setback::Gone {
                        Setback::NoSink
                    } else {
                        because
                    };
                    return Next::Fail(because);
                }
                let lot = self.lot(home);
                let spot =
                    lot.and_then(|lot| lot.thing_spot(self.catalogue(), lot.things.get(&thing)?));
                match spot.map(|spot| self.beside(home, spot, reach)) {
                    None => Next::Fail(Setback::Gone),
                    Some(None) => Next::Fail(Setback::NoWay),
                    Some(Some((at, _))) => Next::Do(Errand {
                        at: Spotted::Floor(at),
                        offer: None,
                        movement: Movement::Reach,
                        prop: None,
                        steps: minutes(1, 1),
                    }),
                }
            }
            1 if !self.carried(home, id).is_empty() => {
                match self.serving(home, Service::WashUp, None, reach) {
                    Ok((object, offer, place, _)) => Next::Do(Errand {
                        at: Spotted::Place { object, place },
                        offer: Some((object, offer)),
                        movement: Movement::Rinse,
                        prop: None,
                        steps: minutes(5, 9),
                    }),
                    Err(Setback::Gone) => Next::Fail(Setback::NoSink),
                    Err(Setback::Taken) => Next::Hold(Setback::Taken),
                    Err(because) => wait(because),
                }
            }
            _ => Next::Done,
        }
    }

    /// What goes on during an errand besides what an offer gives. True when it is over early.
    pub(crate) fn along(
        &mut self,
        id: PersonId,
        person: &mut Person,
        home: LotId,
        errand: &Errand,
        done: u32,
    ) -> bool {
        let Some(task) = person.queue.first() else {
            return true;
        };
        match task.what {
            Activity::Talk { with, manner } => {
                self.talk(id, person, home, with, manner, errand, done)
            }
            Activity::Eat { .. } if task.stage == 1 => {
                if done == 1 {
                    // The plate is set down before whoever sits at a table.
                    if let (Some(plate), Spotted::Place { object, place }) = (task.thing, errand.at)
                        && let Some((table, slot, _)) = self.slot_before(home, object, place)
                        && let Some(plate) = self
                            .state
                            .lots
                            .get_mut(&home)
                            .and_then(|lot| lot.things.get_mut(&plate))
                    {
                        plate.at = At::Slot {
                            object: table,
                            slot,
                        };
                        person.hands = None;
                    }
                }
                person.needs.add(Need::Food, 230 * crate::person::PER_STEP);
                person.needs.of(Need::Food) >= 99 && done >= errand.steps.0 / 2
            }
            Activity::Snack { .. } if task.stage == 1 => {
                person.needs.add(Need::Food, 210 * crate::person::PER_STEP);
                false
            }
            Activity::Listen { to } => self.has_heard(person, home, to, done),
            _ => false,
        }
    }

    /// A step of a talk: every few minutes a round goes well or badly, and both remember it.
    #[allow(clippy::too_many_arguments)]
    fn talk(
        &mut self,
        id: PersonId,
        person: &mut Person,
        home: LotId,
        with: PersonId,
        manner: Manner,
        errand: &Errand,
        done: u32,
    ) -> bool {
        let still = self.state.people.get(&with).is_some_and(|other| {
            other.lot() == Some(home)
                && other.spot.distance(person.spot) < 2200
                && self.is_open_to_talk(home, other)
        });
        let teaches = matches!(manner, Manner::Teach | Manner::Learn);
        let Some(other) = self.state.people.get_mut(&with).filter(|_| still) else {
            if !teaches {
                self.settle_talk((id, person), with, false);
            }
            return true;
        };
        for p in [&mut *person, &mut *other] {
            p.needs.add(Need::Company, 45 * crate::person::PER_STEP);
        }
        if !done.is_multiple_of(ROUND) {
            if done >= errand.steps.1 && !teaches {
                self.settle_talk((id, person), with, false);
            }
            return false;
        }
        if teaches {
            return self.teach(id, person, with, manner == Manner::Teach, done);
        }
        if matches!(
            manner,
            Manner::Court | Manner::Propose | Manner::Congratulate
        ) {
            return self.speak_out((id, person), with, manner);
        }
        let moods = (person.mood() + other.mood() - 110) / 4;
        let how = match manner {
            Manner::Joke => other.mood() / 2 - 30,
            Manner::Listen => 14,
            Manner::Quarrel => -45,
            _ => 0,
        };
        let odds = 62 + other.liking(id) / 4 + moods + 8 * person.alike(other) + how;
        let well = self.state.chance.percent(odds.clamp(4, 95));
        let (up, down) = match manner {
            Manner::Joke => (3, -3),
            Manner::Listen => (2, -1),
            // It can clear the air.
            Manner::Quarrel => (5, -6),
            _ => (2, -2),
        };
        for (p, q) in [(&mut *person, with), (&mut *other, id)] {
            // The better one likes somebody, the less another good talk adds.
            let by = if well {
                let more = self.state.chance.percent(100 - p.liking(q).max(0));
                if more { up } else { 0 }
            } else {
                down
            };
            p.like(q, by, 3);
            p.needs.add(
                Need::Fun,
                if well { 2 } else { -1 } * crate::person::PERCENT,
            );
        }
        let mut tally = (0, 0);
        if let Some(task) = person.queue.first_mut() {
            let last = if well { 1 } else { -1 };
            task.tally = (task.tally.0 + last, last);
            tally = task.tally;
        }
        let over = tally.0 <= -2
            || done >= errand.steps.1
            || done >= errand.steps.0 && person.needs.of(Need::Company) > 92;
        if over {
            self.settle_talk((id, person), with, true);
        }
        self.tell(Event::Said {
            person: id,
            with,
            well,
        });
        over
    }

    /// Somebody says what they have come to say, and the other answers for themselves.
    fn speak_out(
        &mut self,
        (id, person): (PersonId, &mut Person),
        with: PersonId,
        manner: Manner,
    ) -> bool {
        let other = self.person(with).map(|other| (with, other));
        let agrees =
            other.is_some_and(|other| self.would_agree((id, person), other, manner).is_ok());
        if let Some(task) = person.queue.first_mut() {
            let how = i8::from(agrees);
            task.tally = (how, how);
        }
        self.settle_talk((id, person), with, false);
        if agrees && manner == Manner::Congratulate {
            let now = self.state.step;
            if let Some(other) = self.state.people.get_mut(&with) {
                other.hail(id, now);
            }
        }
        self.tell(Event::Said {
            person: id,
            with,
            well: agrees,
        });
        true
    }

    /// What two keep of a talk that has come to its end, however it did. If they stopped because
    /// they had said enough, they leave each other alone for a while.
    fn settle_talk(&mut self, (id, person): (PersonId, &mut Person), with: PersonId, enough: bool) {
        let (step, day) = (self.state.step, self.day());
        let Some(tally) = person.queue.first().map(|task| task.tally.0) else {
            return;
        };
        let Some(other) = self.state.people.get_mut(&with) else {
            return;
        };
        if tally != 0 {
            let (what, deed, well) = if tally > 0 {
                (Moment::GoodTalk, Deed::TalkedWell, 1)
            } else {
                (Moment::BadTalk, Deed::TalkedBadly, -1)
            };
            for (p, q) in [(&mut *person, with), (&mut *other, id)] {
                p.feel(what, Some(q), step);
                p.remember(q, 0, deed);
                if tally > 0 {
                    p.had_time_for(q, day, step);
                }
            }
            if person.household != other.household {
                for visit in [&mut person.visit, &mut other.visit].into_iter().flatten() {
                    visit.talks = (visit.talks + well).clamp(-3, 3);
                }
            }
        }
        if enough {
            // For longer after a quarrel.
            let quiet = step + if tally < 0 { 4 * HOUR } else { 2 * HOUR };
            person.shun(Shun::Person(with), quiet);
            other.shun(Shun::Person(id), quiet);
        }
    }

    /// A round of showing somebody something. It costs both the time, brings the one who learns
    /// farther than practice alone, and is not forgotten.
    fn teach(
        &mut self,
        id: PersonId,
        person: &mut Person,
        with: PersonId,
        gives: bool,
        done: u32,
    ) -> bool {
        let Some(mut other) = self.state.people.remove(&with) else {
            return true;
        };
        let ids = (id, with);
        let ((teacher, a), (learner, b)) = if gives {
            ((&mut *person, ids.0), (&mut other, ids.1))
        } else {
            ((&mut other, ids.1), (&mut *person, ids.0))
        };
        let lesson = self.lesson(teacher, learner);
        let goes = teacher.would_help(b);
        if let Some(skill) = lesson.filter(|_| goes) {
            self.practise(b, learner, skill, 3 * ROUND_MINUTES);
            self.practise(a, teacher, skill, ROUND_MINUTES / 2);
        }
        let over = lesson.is_none() || !goes;
        // Ten minutes are a lesson, however it ends; then they leave each other alone for a while.
        if done == 2 * ROUND && !over {
            learner.remember(a, 3, Deed::Taught);
            teacher.like(b, 1, 3);
            let (day, now) = (self.day(), self.state.step);
            learner.had_time_for(a, day, now);
            teacher.had_time_for(b, day, now);
            let quiet = now + 3 * HOUR;
            teacher.shun(Shun::Person(b), quiet);
            learner.shun(Shun::Person(a), quiet);
        }
        self.state.people.insert(with, other);
        over
    }

    /// What an errand leaves behind once it is done; the task's stage is already the next.
    pub(crate) fn finish_errand(
        &mut self,
        id: PersonId,
        person: &mut Person,
        home: LotId,
        errand: &Errand,
    ) {
        let step = self.state.step;
        let Some(task) = person.queue.first().cloned() else {
            return;
        };
        let chance = |world: &mut Self, percent| world.state.chance.percent(percent);
        match (task.what, task.stage) {
            (Activity::Use { object, offer }, stage) => {
                let Some(offer) = self
                    .offer(home, Some((object, offer)))
                    .map(|(_, o)| o.clone())
                else {
                    return;
                };
                if offer.from == Whence::Seat && stage == 1 {
                    person.hands = offer.prop;
                    return;
                }
                if offer.asleep {
                    if offer.quality >= 80 {
                        person.bed = Some(object);
                    }
                    let slept = person.needs.of(Need::Sleep);
                    let woken = person.felt.iter().any(|f| f.what == Moment::Woken);
                    if slept > 80 && !woken && offer.quality >= 80 {
                        person.feel(Moment::SleptWell, None, step);
                    } else if slept < 45 || offer.quality < 70 && slept < 90 {
                        person.feel(Moment::SleptBadly, None, step);
                    }
                }
                let minutes = errand.steps.0 / MINUTE as u32;
                if let Some(skill) = offer.skill {
                    self.practise(id, person, skill, minutes as i32);
                }
                if let Some(earns) = offer.earns {
                    self.finish_piece(id, person, home, &offer, earns);
                }
                if let Some(work) = offer.tends {
                    self.tend(id, person, home, object, work);
                }
                if let Some(with) = self.joins(home, object, &offer) {
                    self.part_as_players(id, person, with);
                }
                if offer.heard {
                    let skill = offer.skill.map_or(50, |skill| person.skill(skill));
                    self.applaud(id, person, home, skill);
                }
                // Enough of that for now.
                if offer
                    .gives
                    .iter()
                    .any(|&(need, by)| need == Need::Fun && by > 0)
                {
                    person.shun(Shun::Object(object), step + 2 * HOUR);
                }
            }
            (Activity::Cook { .. }, 1) => person.hands = Some(Prop::Groceries),
            (Activity::Cook { .. }, 2) => {
                person.hands = Some(Prop::Groceries);
                self.practise(id, person, Skill::Cooking, 15);
            }
            (Activity::Cook { .. }, 3) => {
                let fare = self.fare(person.household);
                let (own, guests) = (
                    self.eaters(person, home).max(1),
                    self.to_feed(person.household, home),
                );
                let (price, fresh) =
                    self.take_larder(person.household, own + guests * GUEST_SHARE, fare);
                let extra = price * guests * GUEST_SHARE / (own + guests * GUEST_SHARE).max(1);
                let feted = self.cake_for(id, person, home);
                let cake = !feted.is_empty();
                self.bake_for(id, person, &feted);
                let paid = self.buy_food(person.household, price + CAKE * i32::from(cake));
                self.set_table(person.household, paid);
                let portions = own + guests;
                let skill = person.skill(Skill::Cooking);
                let hob = errand
                    .offer
                    .and_then(|offer| Some(self.offer(home, Some(offer))?.1.quality));
                let luck = self.state.chance.between(-LUCK, LUCK);
                let quality = Self::dinner(skill, hob.unwrap_or(100), fare)
                    + i32::from(task.tally.0)
                    + fresh
                    + TROUBLE * i32::from(cake)
                    + luck;
                if guests > 0 && self.has_evening(person.household, home) {
                    self.cooked_for(person.household, extra, quality.clamp(5, 100));
                }
                let kind = ThingKind::Meal {
                    portions: portions as u8,
                    quality: quality.clamp(5, 100) as i16,
                    since: step,
                    by: Some(id),
                    cake,
                };
                let pot = self.make(home, kind, At::Hands(id));
                if let Some(task) = person.queue.first_mut() {
                    task.thing = Some(pot);
                }
                person.hands = Some(if cake { Prop::Cake } else { Prop::Pot });
                self.practise(id, person, Skill::Cooking, 30);
            }
            (Activity::Cook { .. }, 4) => {
                let has_cake = person.hands.take() == Some(Prop::Cake);
                let Some(pot) = task.thing else { return };
                let table = |_: Spot, kind: &Kind| kind.serves(Service::Table);
                let slot = self.pot_slot(home, person.spot, table);
                if let Some(at) = slot {
                    if let Some(pot) = self
                        .state
                        .lots
                        .get_mut(&home)
                        .and_then(|lot| lot.things.get_mut(&pot))
                    {
                        pot.at = at;
                    }
                } else {
                    self.put_down(home, person.spot, pot);
                }
                if person.needs.of(Need::Food) < 88 && !self.waits_for_guests(person, home) {
                    let eat = person.task(
                        Activity::Eat { meal: pot },
                        Why::Needs(Need::Food),
                        None,
                        step,
                    );
                    person.queue.insert(1, eat);
                }
                if self.guests(home).next().is_some() {
                    self.call_to_table(id, home, pot);
                } else if has_cake
                    || self.has_rule(person.household, Rule::Dinner)
                        && matches!(self.minute() / 60, 17..=20)
                {
                    self.call_family((id, person), home, pot);
                }
            }
            (Activity::Snack { .. }, 1) => {
                self.buy_food(person.household, SNACK);
                person.hands = Some(Prop::Snack);
            }
            (Activity::Eat { meal }, 1) => {
                let mut served = None;
                if let Some(pot) = self
                    .state
                    .lots
                    .get_mut(&home)
                    .and_then(|lot| lot.things.get_mut(&meal))
                    && let ThingKind::Meal {
                        portions,
                        quality,
                        by,
                        ..
                    } = &mut pot.kind
                {
                    served = Some((*quality, *by));
                    *portions = portions.saturating_sub(1);
                    if *portions == 0 {
                        pot.kind = ThingKind::Dirty {
                            pieces: 1,
                            by: None,
                        };
                    }
                }
                if let Some((quality, by)) = served {
                    let plate = ThingKind::Helping { quality, by };
                    let plate = self.make(home, plate, At::Hands(id));
                    person.hands = Some(Prop::Plate);
                    if let Some(task) = person.queue.first_mut() {
                        task.thing = Some(plate);
                    }
                }
            }
            (Activity::Eat { .. }, 2) => {
                let Some(plate) = task.thing else { return };
                let (mut quality, mut cook) = (50, None);
                let mut held = false;
                if let Some(thing) = self
                    .state
                    .lots
                    .get_mut(&home)
                    .and_then(|lot| lot.things.get_mut(&plate))
                {
                    if let ThingKind::Helping { quality: q, by } = thing.kind {
                        (quality, cook) = (q, by);
                    }
                    thing.kind = ThingKind::Dirty {
                        pieces: 1,
                        by: Some(id),
                    };
                    held = matches!(thing.at, At::Hands(_));
                }
                if held {
                    self.put_down(home, person.spot, plate);
                }
                person.hands = None;
                if errand.movement == Movement::StandEat {
                    person.feel(Moment::AteStanding, None, step);
                } else if quality >= 72 {
                    person.feel(Moment::GoodMeal, None, step);
                } else if quality < 45 {
                    person.feel(Moment::PlainMeal, None, step);
                }
                if let Some(cook) = cook.filter(|&cook| cook != id) {
                    match quality {
                        78.. => person.remember(cook, 2, Deed::CookedWell),
                        58..78 => person.remember(cook, 1, Deed::CookedWell),
                        38..58 => {}
                        _ => person.remember(cook, -1, Deed::CookedBadly),
                    }
                }
                if let Some(visit) = &mut person.visit {
                    visit.fed = visit.fed.max(quality);
                }
                self.dine_with_guests((id, person), home, quality);
                self.feast((id, person), home, quality);
                self.fed_well((id, person), home, quality);
                if self.is_everybody_eating(person, home) {
                    self.dine(person.household, person, quality);
                }
                let tidy = if person.is(Trait::Tidy) {
                    95
                } else if person.is(Trait::Careless) {
                    10
                } else {
                    50
                };
                let ruled = self.has_rule(person.household, Rule::Dishes);
                let tidy = if ruled {
                    tidy.max(person.conforms())
                } else {
                    tidy
                };
                if chance(self, tidy) {
                    let clear =
                        person.task(Activity::Clear { thing: plate }, Why::Chore, None, step);
                    person.queue.insert(1, clear);
                } else {
                    self.break_rule(id, person, home, Rule::Dishes);
                }
            }
            (Activity::Clear { thing }, 1) => {
                // Whatever else is dirty in reach goes along.
                let Some(lot) = self.lot(home) else { return };
                let reach = |t: &ThingId| {
                    let t = lot.things.get(t);
                    t.is_some_and(|t| {
                        matches!(t.kind, ThingKind::Dirty { .. })
                            && lot
                                .thing_spot(self.catalogue(), t)
                                .is_some_and(|spot| spot.distance(person.spot) < 1700)
                    })
                };
                let all: Vec<ThingId> = lot
                    .things
                    .keys()
                    .filter(|t| **t == thing || reach(t))
                    .copied()
                    .collect();
                let mut left: Vec<PersonId> = Vec::new();
                if let Some(lot) = self.state.lots.get_mut(&home) {
                    for one in &all {
                        if let Some(t) = lot.things.get_mut(one) {
                            if let ThingKind::Dirty { by: Some(by), .. } = t.kind {
                                left.push(by);
                            }
                            t.at = At::Hands(id);
                        }
                    }
                }
                person.hands = Some(Prop::Dirty);
                left.sort();
                left.dedup();
                // Clearing up after others is remembered, unless one does not see the dirt.
                let minds = if person.is(Trait::Tidy) { 2 } else { 1 };
                for by in left.into_iter().filter(|&by| by != id) {
                    if !person.is(Trait::Careless) {
                        person.remember(by, -minds, Deed::LeftDishes);
                    }
                }
            }
            (Activity::Clear { .. }, 2) => {
                let done = self.carried(home, id);
                if let Some(lot) = self.state.lots.get_mut(&home) {
                    lot.things.retain(|thing, _| !done.contains(thing));
                }
                person.hands = None;
            }
            (Activity::Work, _) => {
                self.leave_for_work(id, person, home);
            }
            (Activity::Visit { to }, _) => self.set_out(id, person, Some(to)),
            (Activity::GoHome, _) => self.set_out(id, person, None),
            (Activity::Meet { circle }, _) => self.leave_for_circle(id, person, home, circle),
            (Activity::Talk { with, manner }, _) if task.tally.0 > 0 => {
                self.agree((id, person), with, manner);
            }
            _ => {}
        }
    }

    /// The table slot nearest to a spot within reach; the middle ones first, for a pot.
    fn pot_slot(&self, home: LotId, spot: Spot, fits: impl Fn(Spot, &Kind) -> bool) -> Option<At> {
        let lot = self.lot(home)?;
        let mut best: Option<(i32, At)> = None;
        for (id, object, kind) in lot.furniture(self.catalogue()) {
            for (slot, &(x, _, y)) in kind.shape.slots.iter().enumerate() {
                let at = object.point(kind, (x, y));
                let far = at.distance(spot);
                if !fits(at, kind) || far > 1700 || lot.in_slot(id, slot as u8).is_some() {
                    continue;
                }
                let far = far + 3 * crate::grid::length((x, y));
                if best.is_none_or(|(b, _)| far < b) {
                    best = Some((
                        far,
                        At::Slot {
                            object: id,
                            slot: slot as u8,
                        },
                    ));
                }
            }
        }
        best.map(|(_, at)| at)
    }

    /// Something finished stays at home, in the nearest place with room for it, or is sold.
    fn finish_piece(
        &mut self,
        id: PersonId,
        person: &mut Person,
        home: LotId,
        offer: &Offer,
        (low, high): (i32, i32),
    ) {
        let step = self.state.step;
        let skill = offer.skill.map_or(0, |skill| person.skill(skill));
        let luck = self.state.chance.between(-9, 9);
        let quality = (12 + skill * 7 / 10 + person.mood() / 5 + luck).clamp(5, 100);
        let price = low + (high - low) * quality / 100;
        if let Some(kind) = &offer.makes {
            let made = Made {
                by: id,
                name: person.name.clone(),
                quality: quality as i16,
            };
            if self.set_up(home, person.spot, kind, made, price) {
                let kind = kind.clone();
                self.tell(Event::Kept { person: id, kind });
                return;
            }
        }
        let amount = self.fetches(person.household, price).max(1);
        self.earn(person.household, Some(id), amount, true);
        self.sell_made(person.household);
        person.feel(Moment::Sold, None, step);
        self.tell(Event::Sold {
            person: id,
            amount,
            skill: offer.skill,
        });
    }

    /// Puts something made at home where there is room for it nearest to a spot, in the same room
    /// if it can be.
    fn set_up(&mut self, home: LotId, near: Spot, kind: &Key, made: Made, worth: i32) -> bool {
        let catalogue = self.catalogue().clone();
        let (Some(kind), Some(lot)) = (catalogue.kind_of(kind), self.lot(home)) else {
            return false;
        };
        // One of the player's own pictures may have been the model.
        let theirs = lot.owner.and_then(|id| self.state.households.get(&id));
        let theirs: Vec<_> = theirs.map_or(Vec::new(), |h| h.pictures.keys().copied().collect());
        let mut object = Object {
            kind: kind.key.clone(),
            cell: near.cell(),
            turn: Turn::SOUTH,
            paid: worth,
            switch: Switch::default(),
            picture: None,
            made: Some(made),
            loan: None,
            crop: None,
        };
        let Some((cell, turn)) = self.place_for(home, near, &object) else {
            return false;
        };
        (object.cell, object.turn) = (cell, turn);
        // Only what hangs on a wall can be a picture of something.
        if kind.shape.stands == Stands::Wall {
            object.picture = self.state.chance.pick(&theirs).copied();
        }
        let number = ObjectId(self.number());
        if let Some(lot) = self.state.lots.get_mut(&home) {
            lot.objects.insert(number, object);
        }
        self.survey_again(home);
        self.disturb(home, None);
        true
    }

    /// Food is paid for, or written down. Returns whose wages it was.
    pub(crate) fn buy_food(&mut self, household: HouseholdId, price: i32) -> Vec<(PersonId, i32)> {
        let day = self.day() as u32;
        let Some(home) = self.state.households.get_mut(&household) else {
            return Vec::new();
        };
        let paid = price.min(home.money.max(0));
        home.weeks[0].food += price;
        // Nobody goes hungry: the shop writes the rest down.
        if paid < price {
            home.owed += price - paid;
            home.since.get_or_insert(day);
        }
        self.spend(household, paid)
    }

    /// Minutes of doing something make somebody better at it: the first steps are the quick ones,
    /// and in low spirits one learns little.
    pub(crate) fn practise(
        &mut self,
        id: PersonId,
        person: &mut Person,
        skill: Skill,
        minutes: i32,
    ) {
        self.gain_skill(id, person, skill, minutes, true);
    }

    /// Somebody is told something over dinner: it is no work, and comes on top of what they did
    /// that day.
    pub(crate) fn learn(&mut self, id: PersonId, person: &mut Person, skill: Skill, minutes: i32) {
        self.gain_skill(id, person, skill, minutes, false);
    }

    fn gain_skill(
        &mut self,
        id: PersonId,
        person: &mut Person,
        skill: Skill,
        minutes: i32,
        counts: bool,
    ) {
        let gift = match skill {
            Skill::Painting => person.is(Trait::Creative),
            Skill::Cooking => person.is(Trait::Gourmand),
            Skill::Learning => person.is(Trait::Bookish),
            Skill::Music => person.is(Trait::Sociable),
            Skill::Woodwork => person.is(Trait::Restless),
            Skill::Gardening => person.is(Trait::EarlyRiser),
        };
        let spirits = (60 + person.mood() * 2 / 3).clamp(60, 120);
        let practice = person.skills.entry(skill).or_default();
        let before = i32::from(practice.level);
        // Hundredths of a point in an hour.
        let an_hour = 160 - before * 12 / 1000;
        let gain = an_hour * minutes * spirits * if gift { 13 } else { 10 } / 60_000;
        let today = (self.state.step / DAY) as u32;
        if practice.last != today {
            practice.minutes = 0;
        }
        // After that one goes on for the pleasure of it.
        let gain = if practice.is_tired(today) && counts {
            gain / 4
        } else {
            gain
        };
        if counts {
            practice.minutes = practice.minutes.saturating_add(minutes as u16);
        }
        practice.level = (before + gain).min(10_000) as i16;
        practice.last = today;
        let level = i32::from(practice.level) / 100;
        if level / 10 > before / 1000 {
            person.feel(Moment::Better, None, self.state.step);
            self.tell(Event::Better {
                person: id,
                skill,
                level,
            });
        }
    }

    /// Meals that have stood too long are no food any more.
    pub(crate) fn spoil(&mut self) {
        let step = self.state.step;
        for lot in self.state.lots.values_mut() {
            for thing in lot.things.values_mut() {
                if let ThingKind::Meal {
                    since,
                    portions,
                    by,
                    ..
                } = thing.kind
                    && step > since + KEEPS
                    && !matches!(thing.at, At::Hands(_))
                {
                    thing.kind = ThingKind::Dirty {
                        pieces: 1 + portions / 2,
                        by,
                    };
                }
            }
        }
    }
}
