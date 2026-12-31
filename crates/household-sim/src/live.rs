//! What a person does in a step: needs run down, work calls, and the task at hand goes on. How a
//! task is carried out in errands is in [`crate::errand`], what somebody chooses in
//! [`crate::choose`].

use crate::catalogue::{Kind, Movement, Need, Offer};
use crate::circle::Rule;
use crate::errand::Next;
use crate::family::TIES;
use crate::grid::{Cell, Spot, length, unit};
use crate::home::{At, LotId, ObjectId, Thing, ThingId, ThingKind};
use crate::person::{
    DAY, DIRE, Deed, FORGETS, HOUR, LOW, MINUTE, Moment, PER_STEP, PLEASANT, Person, PersonId,
    Shun, Trait, Whereabouts,
};
use crate::plan::CROWDED;
use crate::task::{Activity, Errand, Setback, Spotted, Step, Task, Why};
use crate::work::{Hours, Job};
use crate::world::{Event, World};

/// Millimetres somebody walks in a step.
const STRIDE: i32 = 150;
/// Percent of a need that runs down in an hour.
const WEARS: [(Need, i32); 7] = [
    (Need::Food, 6),
    (Need::Sleep, 4),
    (Need::Wash, 5),
    (Need::Toilet, 11),
    (Need::Fun, 7),
    (Need::Company, 5),
    (Need::Ease, 7),
];
/// How long somebody told to do something waits for it, in steps; and one who had the idea.
const PATIENCE: (u32, u32) = (40 * MINUTE as u32, 6 * MINUTE as u32);

/// What becomes of the task at hand.
enum Then {
    /// Nothing more in this step.
    Stay,
    /// The next errand can be looked for at once.
    Go,
}

impl World {
    #[must_use]
    pub fn is_asleep(&self, person: &Person) -> bool {
        let errand = person.queue.first().and_then(Task::acting);
        errand.is_some_and(|errand| {
            errand.movement == Movement::SleepOnFloor
                || person.lot().is_some_and(|lot| {
                    self.offer(lot, errand.offer)
                        .is_some_and(|(_, offer)| offer.asleep)
                })
        })
    }

    /// The offer an errand is about, with its kind.
    #[must_use]
    pub fn offer(&self, lot: LotId, offer: Option<(ObjectId, u8)>) -> Option<(&Kind, &Offer)> {
        let (object, offer) = offer?;
        let (_, kind) = self.lot(lot)?.object(self.catalogue(), object)?;
        Some((kind, kind.offers.get(usize::from(offer))?))
    }

    /// The others on a lot, while one person acts.
    pub(crate) fn others(&self, lot: LotId) -> impl Iterator<Item = (PersonId, &Person)> {
        let all = self.state.people.iter();
        all.filter(move |(_, p)| p.lot() == Some(lot))
            .map(|(&id, p)| (id, p))
    }

    /// Stops what somebody is in the middle of: what they carry is put down where they stand.
    pub(crate) fn settle(&mut self, id: PersonId) {
        if let Some(mut person) = self.state.people.remove(&id) {
            self.stop(id, &mut person);
            self.state.people.insert(id, person);
        }
    }

    pub(crate) fn stop(&mut self, id: PersonId, person: &mut Person) {
        person.hands = None;
        for task in &mut person.queue {
            task.step = Step::Next;
            if matches!(task.what, Activity::Eat { .. }) {
                (task.stage, task.thing) = (0, None);
            }
        }
        for other in self.state.people.values_mut() {
            if other.heeds == Some(id) {
                other.heeds = None;
            }
        }
        let Some(home) = person.lot() else { return };
        let carried = self.carried(home, id);
        for thing in carried {
            self.put_down(home, person.spot, thing);
        }
    }

    pub(crate) fn carried(&self, lot: LotId, by: PersonId) -> Vec<ThingId> {
        let things = self.lot(lot).into_iter().flat_map(|lot| &lot.things);
        things
            .filter(|(_, thing)| thing.at == At::Hands(by))
            .map(|(&id, _)| id)
            .collect()
    }

    /// Puts a thing on a free slot in reach, or else on the floor. A started plate is a dirty one.
    pub(crate) fn put_down(&mut self, lot: LotId, spot: Spot, thing: ThingId) {
        let at = self
            .free_slot(lot, |at, _| at.distance(spot) < 1100)
            .map_or(At::Floor(spot), |(object, slot, _)| At::Slot {
                object,
                slot,
            });
        if let Some(lot) = self.state.lots.get_mut(&lot)
            && let Some(thing) = lot.things.get_mut(&thing)
        {
            let holder = match thing.at {
                At::Hands(id) => Some(id),
                _ => None,
            };
            thing.at = at;
            if matches!(thing.kind, ThingKind::Helping { .. }) {
                let by = holder;
                thing.kind = ThingKind::Dirty { pieces: 1, by };
            }
        }
    }

    /// One step of somebody's life.
    pub(crate) fn live(&mut self, id: PersonId, person: &mut Person) {
        let now = self.state.step;
        person.felt.retain(|felt| felt.until > now);
        person.shuns.retain(|&(_, until)| until > now);
        self.wear(person);
        let Some(home) = person.lot() else {
            match person.at {
                Whereabouts::Street { to, until } if now >= until => self.arrive(id, person, to),
                Whereabouts::Work { .. } => self.work(id, person),
                Whereabouts::Circle { home, until, .. } if now >= until => {
                    self.come_back(id, person, home);
                }
                _ => {}
            }
            return;
        };
        self.hear(person, home);
        self.suffer(id, person, home);
        self.duty(id, person, home);
        self.appointment(id, person, home);
        if now.is_multiple_of(MINUTE) {
            self.time_to_meet(id, person);
        }
        if now.is_multiple_of(3 * MINUTE) {
            self.time_to_go(id, person, home);
        }
        if person.queue.is_empty() {
            if now >= person.thought + MINUTE / 2 {
                person.thought = now;
                let (what, why) = self.choose(id, person, home);
                let task = person.task(what, why, None, now);
                person.queue.push(task);
            } else {
                return;
            }
        } else if now >= person.thought + 5 * MINUTE {
            person.thought = now;
            self.reconsider(id, person, home);
        }
        if self.is_heeding(id, person) {
            return;
        }
        self.carry_on(id, person, home);
    }

    /// Whether somebody stands and lets another talk instead of going about their own idea.
    fn is_heeding(&mut self, id: PersonId, person: &mut Person) -> bool {
        let Some(other) = person.heeds else {
            return false;
        };
        let talks = self.state.people.get(&other).filter(|other| {
            other.lot() == person.lot()
                && other.queue.first().is_some_and(
                    |task| matches!(task.what, Activity::Talk { with, .. } if with == id),
                )
        });
        let Some(talker) = talks else {
            person.heeds = None;
            return false;
        };
        let task = person.queue.first();
        let busy = task.is_some_and(|task| {
            task.by.is_some()
                || matches!(
                    task.why,
                    Why::Duty | Why::Asked | Why::Late | Why::Called | Why::Expected
                )
                || task.acting().is_some_and(settled)
        });
        if !busy && let Some(way) = unit(person.spot.to(talker.spot)) {
            person.facing = way;
        }
        !busy
    }

    fn wear(&self, person: &mut Person) {
        let asleep = self.is_asleep(person);
        let out = person.is_away();
        let errand = person.queue.first().and_then(Task::acting).copied();
        let sits = errand.is_some_and(|errand| settled(&errand));
        let with = !out && !asleep && self.has_company(person);
        let able = out && (person.has_purpose() || person.job.as_ref().is_some_and(Job::is_able));
        for (need, percent) in WEARS {
            let traits = person.traits.iter().map(|t| t.wears(need));
            let mut wears = traits.fold(percent * 100, |all, by| all * by / 100);
            wears = match need {
                Need::Sleep if asleep => 0,
                Need::Food | Need::Toilet if asleep => wears * 35 / 100,
                _ if asleep => wears * 25 / 100,
                Need::Ease if sits => 0,
                // Colleagues are company; others in the room keep one from being lonely, no more.
                Need::Company if out => -400,
                Need::Company if with => 0,
                // Whoever is good at what they do there, or knows what for, is not bored by it.
                Need::Fun if able => 0,
                // There is a canteen and a washroom at work.
                Need::Food | Need::Toilet | Need::Fun if out => wears / 2,
                _ => wears,
            };
            person.needs.add(need, -wears * PER_STEP / 100);
        }
        let step = self.state.step;
        if step.is_multiple_of(5 * HOUR) && !out && person.needs.of(Need::Company) < 15 {
            person.feel(Moment::Alone, None, step);
        }
        if step.is_multiple_of(30 * MINUTE) && !out && !asleep {
            self.look_round(person);
        }
    }

    /// Whether somebody awake is near them in the same room.
    fn has_company(&self, person: &Person) -> bool {
        let Some(lot) = person.lot() else {
            return false;
        };
        let plan = self.plan(lot);
        let room = plan.room(person.spot);
        self.others(lot).any(|(_, other)| {
            plan.room(other.spot) == room
                && other.spot.distance(person.spot) < 4500
                && !self.is_asleep(other)
        })
    }

    /// The room does something to whoever is in it.
    fn look_round(&self, person: &mut Person) {
        let Some(lot) = person.lot() else { return };
        let (Some(home), plan) = (self.lot(lot), self.plan(lot)) else {
            return;
        };
        let Some(room) = plan.room(person.spot) else {
            return;
        };
        let spots = home.things.values().filter_map(|thing| match thing.kind {
            ThingKind::Dirty { pieces, .. } => {
                let spot = home.thing_spot(self.catalogue(), thing)?;
                (plan.room(spot) == Some(room)).then_some(i32::from(pieces))
            }
            _ => None,
        });
        let dirt: i32 = spots.sum();
        let step = self.state.step;
        if dirt >= if person.is(Trait::Careless) { 7 } else { 3 } {
            person.feel(Moment::Mess, None, step);
            person.sees(-1);
        } else if !plan.rooms[room].outdoors && plan.rooms[room].charm >= PLEASANT {
            person.feel(Moment::NiceRoom, None, step);
            person.sees(1);
        }
    }

    /// What happens when a need is not met at all.
    fn suffer(&mut self, id: PersonId, person: &mut Person, _home: LotId) {
        let now = self.state.step;
        let serves = |world: &Self, need: Need, person: &Person| {
            let errand = person.queue.first().and_then(Task::acting);
            let lot = person.lot();
            errand.is_some_and(|errand| {
                errand.movement == Movement::SleepOnFloor && need == Need::Sleep
                    || lot
                        .and_then(|lot| world.offer(lot, errand.offer))
                        .is_some_and(|(_, offer)| {
                            offer.gives.iter().any(|&(n, by)| n == need && by > 0)
                        })
            })
        };
        if person.needs.of(Need::Toilet) == 0 && !serves(self, Need::Toilet, person) {
            person.needs.set(Need::Toilet, 100);
            let wash = person.needs.of(Need::Wash);
            person.needs.set(Need::Wash, (wash - 45).max(0));
            person.feel(Moment::Accident, None, now);
            self.tell(Event::Accident(id));
        }
        if person.needs.of(Need::Sleep) == 0 && !serves(self, Need::Sleep, person) {
            self.stop(id, person);
            person.queue.retain(|task| task.by.is_some());
            let task = person.task(Activity::Drop, Why::Needs(Need::Sleep), None, now);
            person.queue.insert(0, task);
            self.tell(Event::FellAsleep(id));
        }
    }

    /// What changes slowly: once an hour the wish is looked at, once a night feelings settle and
    /// what is not practised is forgotten.
    pub(crate) fn hour_of_life(&mut self, id: PersonId, person: &mut Person) {
        person.belongs = self.belonging(id, person);
        self.count_relatives(person);
        self.look_at_wish(id, person);
        if self.state.step / HOUR % 24 != 4 {
            return;
        }
        let today = self.day() as u32;
        for practice in person.skills.values_mut() {
            if today > practice.last + FORGETS {
                let level = i32::from(practice.level);
                // The more one knows, the more there is to forget.
                practice.level = (level - 15 - level / 160).max(0) as i16;
            }
        }
        let with: Vec<PersonId> = person.feelings.keys().copied().collect();
        for other in with {
            let Some(their) = self.state.people.get(&other) else {
                continue;
            };
            // What one remembers of somebody bears on what one thinks of them.
            let past = person.feelings.get_mut(&other).map_or(0, |feeling| {
                feeling.fade();
                feeling.history()
            });
            let ties = if person.kin.contains_key(&other) {
                TIES
            } else {
                0
            };
            let rests = 8 * person.alike(their) + past + ties;
            let liking = person.liking(other);
            let by = match liking - rests {
                50.. => -2,
                1..50 => -1,
                0 => 0,
                _ => 1,
            };
            person.like(other, by, 0);
        }
        self.night_of_family(id, person);
        self.miss_relatives(id, person);
        self.night_of_feasts(id, person);
        // Whom one lives with colours every day.
        let now = self.state.step;
        let home = person.household;
        let with = |world: &Self, wanted: &dyn Fn(i32) -> bool| {
            let mut all = world.members(home).map(|(id, _)| id);
            all.find(|other| *other != id && wanted(person.liking(*other)))
        };
        let friend = with(self, &|liking| liking >= crate::wish::CLOSE);
        let enemy = with(self, &|liking| liking <= crate::person::SHUNNED);
        if friend.is_some() {
            person.feel(Moment::AmongFriends, friend, now);
        }
        if enemy.is_some() {
            person.feel(Moment::BadBlood, enemy, now);
        }
        let near = self.state.people.iter().find(|&(&other, them)| {
            let close = crate::wish::CLOSE;
            them.household != home && person.liking(other) >= close && them.liking(id) >= close
        });
        if let Some((&near, _)) = near {
            person.feel(Moment::FriendNearby, Some(near), now);
        }
    }

    // ---- work ----

    /// Minutes until somebody has to be at work today, if they still have to go.
    #[must_use]
    pub fn due_at_work(&self, person: &Person) -> Option<i64> {
        let job = person.job.as_ref()?;
        let day = self.day();
        let goes = job.days[(day % 7) as usize] && person.worked != Some(day);
        goes.then(|| i64::from(job.from) - self.minute() as i64)
    }

    fn duty(&mut self, id: PersonId, person: &mut Person, _home: LotId) {
        let now = self.state.step;
        let Some(left) = self.due_at_work(person) else {
            return;
        };
        let going = person.queue.iter().any(|task| task.what == Activity::Work);
        if left < -120 {
            person.queue.retain(|task| task.what != Activity::Work);
            self.miss_day(id, person);
        } else if left <= 25 && !going {
            self.stop(id, person);
            person.queue.retain(|task| task.by.is_some());
            let task = person.task(Activity::Work, Why::Duty, None, now);
            person.queue.insert(0, task);
        }
    }

    /// Somebody is at their own gate again, not starved and not in need of a toilet.
    fn come_back(&mut self, id: PersonId, person: &mut Person, home: LotId) {
        let Some(gate) = self.lot(home).map(|lot| lot.gate.middle()) else {
            return;
        };
        person.at = Whereabouts::Lot(home);
        person.spot = gate;
        person.facing = (0, -1000);
        for (need, least) in [(Need::Food, 40), (Need::Toilet, 45)] {
            if person.needs.of(need) < least {
                person.needs.set(need, least);
            }
        }
        self.tell(Event::CameHome(id));
    }

    /// Somebody is out at work.
    fn work(&mut self, id: PersonId, person: &mut Person) {
        let Whereabouts::Work { home, until } = person.at else {
            return;
        };
        if self.state.step < until {
            return;
        }
        let Some(gate) = self.lot(home).map(|lot| lot.gate.middle()) else {
            return;
        };
        person.at = Whereabouts::Lot(home);
        person.spot = gate;
        person.facing = (0, -1000);
        // Whoever stays into the evening has had supper there as well.
        let long = (person.job.as_ref()).is_some_and(|job| job.hours == Hours::Long);
        let least = if long { (72, 65) } else { (40, 45) };
        for (need, least) in [(Need::Food, least.0), (Need::Toilet, least.1)] {
            if person.needs.of(need) < least {
                person.needs.set(need, least);
            }
        }
        if let Some(amount) = person.job.as_ref().map(Job::wage) {
            // School pays nothing.
            if amount > 0 {
                self.earn(person.household, Some(id), amount, false);
                person.feel(Moment::Paid, None, self.state.step);
                self.tell(Event::Paid { person: id, amount });
            }
            self.learn_at_work(id, person);
            self.know_from_work(person);
            self.count_day(id, person);
        }
        self.tell(Event::CameHome(id));
    }

    pub(crate) fn leave_for_work(&mut self, id: PersonId, person: &mut Person, home: LotId) {
        // Whoever goes to work from a neighbour's comes back to their own home.
        self.part(id, person);
        let home = self.home_of(person.household).unwrap_or(home);
        let day = self.day();
        let to = person.job.as_ref().map_or(0, Job::leaves);
        let late = -self.due_at_work(person).unwrap_or(0);
        let marks = Self::mark_day(person, late);
        if let Some(job) = &mut person.job {
            job.marks = marks;
        }
        person.at = Whereabouts::Work {
            home,
            until: (day * DAY + u64::from(to) * MINUTE).max(self.state.step + HOUR),
        };
        person.worked = Some(day);
        person.hands = None;
        person.heeds = None;
        self.tell(Event::LeftForWork(id));
    }

    // ---- the task at hand ----

    /// Drops an idea of one's own when something presses more.
    fn reconsider(&mut self, id: PersonId, person: &mut Person, home: LotId) {
        let Some(task) = person.queue.first() else {
            return;
        };
        let asleep = self.is_asleep(person);
        let served = match task.what {
            Activity::Use { object, offer } => {
                let offer = self.offer(home, Some((object, offer)));
                offer.map_or(Vec::new(), |(_, offer)| offer.gives.clone())
            }
            Activity::Cook { .. } | Activity::Snack { .. } | Activity::Eat { .. } => {
                vec![(Need::Food, 1)]
            }
            Activity::Talk { .. } => vec![(Need::Company, 1)],
            Activity::Listen { .. } => vec![(Need::Fun, 1), (Need::Company, 1)],
            Activity::Drop => vec![(Need::Sleep, 1)],
            _ => Vec::new(),
        };
        let presses = |need: Need| {
            let dire = match need {
                Need::Fun | Need::Company | Need::Ease => 0,
                Need::Wash if asleep => 0,
                Need::Food if asleep => DIRE / 2,
                Need::Toilet => DIRE + 6,
                _ => DIRE,
            };
            person.needs.of(need) < dire && !served.iter().any(|&(n, by)| n == need && by > 0)
        };
        let bound = matches!(task.why, Why::Duty | Why::Asked | Why::Late | Why::Expected);
        let own = task.by.is_none() && !bound && task.what != Activity::Drop;
        let linger = task.what == Activity::Linger && person.needs.worst().1 < LOW;
        if own && (linger || Need::ALL.into_iter().any(presses)) {
            // Only for something that helps: nobody wakes up to find there is no toilet.
            let (what, why) = self.choose(id, person, home);
            let helps = matches!(why, Why::Needs(need) if presses(need));
            if helps && person.queue.first().is_some_and(|task| task.what != what) {
                self.fail(id, person, Setback::Pressing);
                let task = person.task(what, why, None, self.state.step);
                person.queue.insert(0, task);
            }
        }
    }

    /// Gives the task at hand up.
    pub(crate) fn fail(&mut self, id: PersonId, person: &mut Person, because: Setback) {
        self.stop(id, person);
        if person.queue.is_empty() {
            return;
        }
        let task = person.queue.remove(0);
        let until = self.state.step
            + match because {
                Setback::Pressing | Setback::Cancelled | Setback::Moved => 0,
                Setback::Taken | Setback::Occupied | Setback::NotNow => 12 * MINUTE,
                _ => HOUR,
            };
        let shun = match task.what {
            Activity::Use { object, .. } => Some(Shun::Object(object)),
            Activity::Talk { with, .. } | Activity::Listen { to: with } => Some(Shun::Person(with)),
            Activity::Eat { meal: thing } | Activity::Clear { thing } => Some(Shun::Thing(thing)),
            Activity::Cook { .. } => Some(Shun::Service(crate::catalogue::Service::Hob)),
            Activity::Snack { .. } => Some(Shun::Service(crate::catalogue::Service::ColdStore)),
            Activity::Visit { to } => Some(Shun::Home(to)),
            _ => None,
        };
        if let Some(shun) = shun {
            person.shun(shun, until);
        }
        self.tell(Event::Setback {
            person: id,
            what: task.what,
            because,
            told: task.by.is_some(),
        });
    }

    /// Goes on with the first task: finds the next errand, walks there, does it.
    fn carry_on(&mut self, id: PersonId, person: &mut Person, home: LotId) {
        // Finding the next errand takes no time, but nobody finishes everything in one step.
        for _ in 0..3 {
            let Some(task) = person.queue.first_mut() else {
                return;
            };
            let then = match std::mem::replace(&mut task.step, Step::Next) {
                Step::Wait { left, because } => {
                    task.held += 1;
                    let patience = if task.by.is_some() {
                        PATIENCE.0
                    } else {
                        PATIENCE.1
                    };
                    if task.held > patience {
                        self.fail(id, person, because);
                        return;
                    }
                    if left > 0 {
                        let left = left - 1;
                        task.step = Step::Wait { left, because };
                        return;
                    }
                    Then::Go
                }
                Step::Next => self.look_ahead(id, person, home),
                Step::Walk { errand, way } => self.walk(person, home, errand, way),
                Step::Act { errand, done } => self.act(id, person, home, errand, done),
            };
            if matches!(then, Then::Stay) {
                return;
            }
        }
    }

    fn set(person: &mut Person, step: Step) {
        if let Some(task) = person.queue.first_mut() {
            task.step = step;
        }
    }

    fn look_ahead(&mut self, id: PersonId, person: &mut Person, home: LotId) -> Then {
        match self.next_errand(id, person, home) {
            Next::Done => {
                if !person.queue.is_empty() {
                    let task = person.queue.remove(0);
                    self.tell(Event::Done {
                        person: id,
                        what: task.what,
                    });
                }
                for other in self.state.people.values_mut() {
                    if other.heeds == Some(id) {
                        other.heeds = None;
                    }
                }
                person.hands = None;
                Then::Stay
            }
            Next::Fail(because) => {
                self.fail(id, person, because);
                Then::Stay
            }
            Next::Hold(because) => {
                let left = 2 * MINUTE as u32;
                Self::set(person, Step::Wait { left, because });
                Then::Stay
            }
            Next::Do(errand) => match self.way_to(person, home, &errand) {
                None => {
                    self.fail(id, person, Setback::NoWay);
                    Then::Stay
                }
                Some(way) => {
                    Self::set(person, Step::Walk { errand, way });
                    Then::Go
                }
            },
        }
    }

    /// The way to where an errand is done.
    fn way_to(&self, person: &Person, home: LotId, errand: &Errand) -> Option<Vec<Spot>> {
        let plan = self.plan(home);
        let cells = self.reaching(home, &errand.at);
        let here = person.spot.cell();
        if cells.contains(&here) {
            return Some(Vec::new());
        }
        let reach = plan.reach(here);
        let to = cells
            .into_iter()
            .filter_map(|cell| Some((reach.to(cell)?, cell)))
            .min()?
            .1;
        let standing: Vec<Cell> = (self.others(home))
            .filter(|(_, p)| !matches!(p.queue.first().map(|t| &t.step), Some(Step::Walk { .. })))
            .map(|(_, p)| p.spot.cell())
            .collect();
        let quiet: Vec<usize> = (0..plan.rooms.len())
            .filter(|&room| Some(room) != plan.room(to.middle()) && self.is_restful(home, room))
            .collect();
        plan.way(person.spot, to, |cell| {
            let crowd = if standing.contains(&cell) { CROWDED } else { 0 };
            let room = plan.room_at(cell.tile());
            crowd
                + if room.is_some_and(|room| quiet.contains(&room)) {
                    25
                } else {
                    0
                }
        })
    }

    /// Whether somebody sleeps in a room or wants to be alone there.
    fn is_restful(&self, home: LotId, room: usize) -> bool {
        self.is_private(home, room)
            || (self.others(home))
                .any(|(_, p)| self.plan(home).room(p.spot) == Some(room) && self.is_asleep(p))
    }

    /// Whether another person wants to be alone in a room now: whoever is in there for something
    /// private, from the moment they come in.
    pub(crate) fn is_private(&self, home: LotId, room: usize) -> bool {
        let plan = self.plan(home);
        !plan.rooms[room].outdoors
            && self.others(home).any(|(_, other)| {
                let Some(Activity::Use { object, offer }) = other.queue.first().map(|t| &t.what)
                else {
                    return false;
                };
                let there = |object| {
                    let object = self.lot(home)?.objects.get(object)?;
                    plan.room_at(object.cell.tile())
                };
                plan.room(other.spot) == Some(room)
                    && (self.offer(home, Some((*object, *offer))))
                        .is_some_and(|(_, offer)| offer.private)
                    && there(object) == Some(room)
            })
    }

    fn walk(
        &mut self,
        person: &mut Person,
        home: LotId,
        errand: Errand,
        mut way: Vec<Spot>,
    ) -> Then {
        // Who one wants to talk to may have gone on.
        if let Spotted::By(other) = errand.at
            && let Some(other) = self.state.people.get(&other)
            && way
                .last()
                .is_some_and(|end| end.distance(other.spot) > 1600)
        {
            return Then::Go;
        }
        let pressed = person.needs.worst().1 < DIRE
            || person.queue.first().is_some_and(|t| t.why == Why::Duty);
        let mut left = match person.mood() {
            _ if pressed => STRIDE * 5 / 4,
            ..25 => STRIDE * 4 / 5,
            _ => STRIDE,
        };
        // Two who meet make way for each other, which takes a moment.
        let ahead = |other: &Person| {
            let (x, y) = person.spot.to(other.spot);
            length((x, y)) < 650 && x * person.facing.0 + y * person.facing.1 > 0
        };
        if self.others(home).any(|(_, other)| ahead(other)) {
            left = left * 3 / 5;
        }
        while let Some(&next) = way.first() {
            let (x, y) = person.spot.to(next);
            let far = length((x, y));
            if let Some(facing) = unit((x, y)) {
                person.facing = facing;
            }
            let plan = self.plan(home);
            let stride = left.min(far);
            let to = if stride == far {
                next
            } else {
                person.spot.plus((x * stride / far, y * stride / far))
            };
            let room = plan.room(to);
            if room != plan.room(person.spot)
                && room.is_some_and(|room| self.is_private(home, room))
            {
                let because = Setback::Occupied;
                Self::set(
                    person,
                    Step::Wait {
                        left: MINUTE as u32,
                        because,
                    },
                );
                return Then::Stay;
            }
            person.spot = to;
            left -= stride;
            if left == 0 && to != next {
                Self::set(person, Step::Walk { errand, way });
                return Then::Stay;
            }
            way.remove(0);
            if left == 0 {
                break;
            }
        }
        if way.is_empty() {
            self.begin(person, home, errand)
        } else {
            Self::set(person, Step::Walk { errand, way });
            Then::Stay
        }
    }

    /// Somebody has got to where they can do what they came for.
    fn begin(&mut self, person: &mut Person, home: LotId, mut errand: Errand) -> Then {
        let private = self
            .offer(home, errand.offer)
            .is_some_and(|(_, offer)| offer.private);
        if private {
            let plan = self.plan(home);
            let room = plan.room(person.spot);
            let seen = room.is_none_or(|room| plan.rooms[room].outdoors)
                || self
                    .others(home)
                    .any(|(_, other)| plan.room(other.spot) == room);
            let held = person.queue.first().map_or(0, |task| task.held);
            if seen && held < 5 * MINUTE as u32 && person.needs.of(Need::Toilet) > DIRE {
                let because = Setback::Occupied;
                Self::set(
                    person,
                    Step::Wait {
                        left: MINUTE as u32,
                        because,
                    },
                );
                return Then::Stay;
            }
            if seen {
                person.feel(Moment::Watched, None, self.state.step);
            }
        }
        match errand.at {
            Spotted::Place { object, place } => {
                if let Some((_, looks, ..)) =
                    (self.lot(home)).and_then(|lot| lot.place(self.catalogue(), object, place))
                {
                    person.face(looks);
                }
            }
            Spotted::By(other) => {
                if let Some(way) = (self.state.people.get(&other))
                    .and_then(|other| unit(person.spot.to(other.spot)))
                {
                    person.facing = way;
                }
            }
            Spotted::Floor(_) => {
                // One looks at what one reaches for or watches.
                let thing = person.queue.first().and_then(|task| match task.what {
                    Activity::Eat { meal } if task.stage == 0 => Some(meal),
                    Activity::Clear { thing } if task.stage == 0 => Some(thing),
                    _ => None,
                });
                let lot = self.lot(home);
                let spot = thing.and_then(|thing| {
                    let lot = lot?;
                    lot.thing_spot(self.catalogue(), lot.things.get(&thing)?)
                });
                let object = errand.offer.and_then(|(object, _)| {
                    let (object, kind) = lot?.object(self.catalogue(), object)?;
                    Some(object.middle(kind))
                });
                if let Some(way) = spot.or(object).and_then(|to| unit(person.spot.to(to))) {
                    person.facing = way;
                }
            }
        }
        person.hands = errand.prop;
        let until = self
            .offer(home, errand.offer)
            .is_some_and(|(_, offer)| offer.until.is_some());
        if !until && errand.steps.0 < errand.steps.1 {
            let most = self
                .state
                .chance
                .between(errand.steps.0 as i32, errand.steps.1 as i32);
            errand.steps = (most as u32, most as u32);
        }
        Self::set(person, Step::Act { errand, done: 0 });
        Then::Stay
    }

    /// Does an errand for a step.
    fn act(
        &mut self,
        id: PersonId,
        person: &mut Person,
        home: LotId,
        errand: Errand,
        done: u32,
    ) -> Then {
        let done = done + 1;
        let offer = self.offer(home, errand.offer);
        if errand.offer.is_some() && offer.is_none() {
            self.fail(id, person, Setback::Gone);
            return Then::Stay;
        }
        // Somebody new in the bathroom, the bed gone from under them: all that is looked at anew
        // when something is built, see `disturb`.
        let (mut until, mut asleep) = (None, errand.movement == Movement::SleepOnFloor);
        if let Some((_, offer)) = offer {
            // On a poor seat a good book is only half as good.
            let seat = match errand.at {
                Spotted::Place { object, place }
                    if errand.offer.is_none_or(|(o, _)| o != object) =>
                {
                    self.comfort(home, object, place)
                }
                Spotted::Floor(_) if offer.from != crate::catalogue::Whence::Here => 45,
                _ => 100,
            };
            for &(need, percent) in &offer.gives {
                let by = if percent > 0 {
                    percent * offer.quality * (100 + seat) / 200
                } else {
                    percent * 100
                };
                // Whoever belongs nowhere sleeps and rests badly, and enjoys little.
                let slow = matches!(need, Need::Sleep | Need::Fun | Need::Ease) && percent > 0;
                let by = if slow {
                    by * person.thrives() / 100
                } else {
                    by
                };
                person.needs.add(need, by * PER_STEP / 100);
            }
            let with = errand
                .offer
                .and_then(|(object, _)| self.joins(home, object, offer));
            if with.is_some() {
                for &(need, percent) in &offer.together {
                    person.needs.add(need, percent * PER_STEP);
                }
            }
            until = offer.until;
            asleep = offer.asleep;
        }
        if asleep && offer.is_none() {
            person.needs.add(Need::Sleep, 6 * PER_STEP);
        }
        let full = until.is_some_and(|need| person.needs.of(need) >= 98);
        let early = errand.steps.0;
        let mut over = done >= errand.steps.1 || done >= early && full;
        if asleep {
            over |= self.wakes(id, person, home, done);
        }
        over |= self.along(id, person, home, &errand, done);
        if over {
            if let Some(task) = person.queue.first_mut() {
                task.stage += 1;
            }
            self.finish_errand(id, person, home, &errand);
            Then::Go
        } else {
            Self::set(person, Step::Act { errand, done });
            // After a few bars the others prick up their ears.
            if u64::from(done) == 2 * MINUTE {
                self.draw_listeners(id, person, home);
                let loud = self
                    .offer(home, errand.offer)
                    .is_some_and(|(_, offer)| offer.noise);
                if loud && self.is_quiet_hour() {
                    self.break_rule(id, person, home, Rule::Quiet);
                }
            }
            Then::Stay
        }
    }

    /// Whether a sleeper wakes: rested, for work, or because of others.
    fn wakes(&mut self, id: PersonId, person: &mut Person, home: LotId, done: u32) -> bool {
        let rested = person.needs.of(Need::Sleep);
        let due = self.due_at_work(person).is_some_and(|left| left < 95) && rested > 25;
        if due {
            return true;
        }
        if !u64::from(done).is_multiple_of(10 * MINUTE) {
            return false;
        }
        let plan = self.plan(home);
        let room = plan.room(person.spot);
        let loud = self.others(home).find(|(_, other)| {
            plan.room(other.spot) == room
                && match other.queue.first().map(|task| &task.step) {
                    Some(Step::Walk { .. }) => true,
                    Some(Step::Act { errand, .. }) => {
                        matches!(errand.movement, Movement::Talk)
                            || self.offer(home, errand.offer).is_some_and(|(_, o)| o.noise)
                    }
                    _ => false,
                }
        });
        let loud = loud.map(|(other, _)| other);
        if let Some(other) = loud
            && self.state.chance.percent(30)
        {
            person.remember(other, -3, Deed::Woke);
            person.feel(Moment::Woken, None, self.state.step);
            self.tell(Event::Woken(id));
            return rested > 40;
        }
        false
    }

    /// How well one sits at a place, in percent.
    pub(crate) fn comfort(&self, home: LotId, object: ObjectId, place: u8) -> i32 {
        let kind = self
            .lot(home)
            .and_then(|lot| lot.object(self.catalogue(), object));
        kind.and_then(|(object, kind)| {
            let serves = |offer: &&Offer| offer.places.contains(&place);
            let quality = kind.offers.iter().find(serves)?.quality;
            // One sits as well on it as it was made.
            let made = object.made.as_ref();
            Some(made.map_or(quality, |made| {
                quality * (60 + i32::from(made.quality) * 6 / 10) / 100
            }))
        })
        .unwrap_or(50)
    }

    /// The home was changed: everybody there looks at their way and their place again.
    pub(crate) fn disturb(&mut self, home: LotId, changed: Option<ObjectId>) {
        let people: Vec<PersonId> = self.others(home).map(|(id, _)| id).collect();
        for id in people {
            let Some(mut person) = self.state.people.remove(&id) else {
                continue;
            };
            let about = |errand: &Errand| {
                let object = match errand.at {
                    Spotted::Place { object, .. } => Some(object),
                    _ => None,
                };
                changed.is_some()
                    && (object == changed || errand.offer.map(|(object, _)| object) == changed)
            };
            let shaken = person.queue.first().is_some_and(|task| match &task.step {
                Step::Walk { .. } => true,
                Step::Act { errand, .. } => about(errand),
                _ => false,
            });
            if shaken {
                self.stop(id, &mut person);
            }
            let plan = self.plan(home);
            if !plan.is_free(person.spot.cell())
                && let Some(cell) = plan.nearest_free(person.spot)
            {
                person.spot = cell.middle();
                self.stop(id, &mut person);
            }
            self.state.people.insert(id, person);
        }
    }

    /// A new small thing.
    pub(crate) fn make(&mut self, home: LotId, kind: ThingKind, at: At) -> ThingId {
        let id = ThingId(self.number());
        if let Some(lot) = self.state.lots.get_mut(&home) {
            lot.things.insert(id, Thing { kind, at });
        }
        id
    }
}

/// Whether somebody stays where they are and can be talked to there.
fn settled(errand: &Errand) -> bool {
    matches!(
        errand.movement,
        Movement::Sit
            | Movement::SitEat
            | Movement::SitRead
            | Movement::SitWatch
            | Movement::Sleep
            | Movement::Stir
            | Movement::Chop
            | Movement::Paint
            | Movement::Rinse
            | Movement::Shower
            | Movement::StandEat
            | Movement::PlayKeys
            | Movement::Strum
            | Movement::SitGame
            | Movement::Write
            | Movement::Saw
            | Movement::Bathe
    )
}
