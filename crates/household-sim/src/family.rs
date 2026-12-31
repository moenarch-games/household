//! Families: who is related to whom, how two become a couple and marry, and children, who grow up.
//! The grown-up do not age, and nobody dies.
//!
//! A couple is two grown-up people who both want it. Whoever has been a child in this game finds
//! somebody only among those who were children when they were ([`World::could_pair`]).

use crate::catalogue::Skill;
use crate::feast::day_of_year;
use crate::home::HouseholdId;
use crate::person::{HOUR, Look, Moment, Person, PersonId, Trait, Whereabouts};
use crate::starter::look;
use crate::task::{Activity, Manner};
use crate::wish::{CLOSE, Wish};
use crate::work::{Job, Line};
use crate::world::{Event, Refusal, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// What somebody is to another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kin {
    /// They are a couple.
    Partner,
    /// They are married.
    Spouse,
    Parent,
    Child,
    Sibling,
}

impl Kin {
    /// What the other is to them in turn.
    #[must_use]
    pub const fn back(self) -> Self {
        match self {
            Self::Parent => Self::Child,
            Self::Child => Self::Parent,
            same => same,
        }
    }

    /// Whether they chose each other.
    #[must_use]
    pub const fn is_couple(self) -> bool {
        matches!(self, Self::Partner | Self::Spouse)
    }
}

/// A child a household waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Coming {
    pub parents: [PersonId; 2],
    pub days: u8,
}

/// Days from when a child comes, old enough for school, until they are grown up.
pub const CHILDHOOD: u16 = 28;
/// Days a household waits for a child.
pub const WAITS: u8 = 3;
/// How many can live in one home.
pub const MOST_AT_HOME: usize = 8;
/// How well two have to like each other to become a couple, and to have a child together; to marry
/// they have to be close.
pub const FOND: i32 = 55;
/// From this liking down a couple parts.
const PARTS: i32 = -20;
/// How much more one thinks of one's own in the long run.
pub(crate) const TIES: i32 = 25;
/// What a parent thinks of their child at the least.
pub(crate) const DEAR: i32 = 20;
/// What school teaches in a day.
pub(crate) const SCHOOL: (Skill, i32) = (Skill::Learning, 60);
/// When children go to bed and get up, in minutes of the day.
pub(crate) const NIGHT: (i32, i32) = (20 * 60 + 30, 6 * 60 + 30);
/// Days between two who still grew up together.
const PEERS: u16 = 7;

const NAMES: [&str; 16] = [
    "Alex", "Bente", "Charlie", "Eli", "Finn", "Jona", "Kim", "Luca", "Mika", "Noa", "Pim",
    "Quinn", "Robin", "Sascha", "Toni", "Yuri",
];

impl Person {
    #[must_use]
    pub fn is_child(&self) -> bool {
        self.age.is_some_and(|age| age < CHILDHOOD)
    }

    /// Whom they are a couple with or married to.
    #[must_use]
    pub fn partner(&self) -> Option<(PersonId, Kin)> {
        let mut all = self.kin.iter();
        all.find(|(_, kin)| kin.is_couple())
            .map(|(&id, &kin)| (id, kin))
    }

    #[must_use]
    pub fn has_child(&self) -> bool {
        self.kin.values().any(|&kin| kin == Kin::Child)
    }
}

/// What children wear, above and below.
pub const OUTFITS: [(&str, &str); 4] = [
    ("top.tee", "legs.jeans"),
    ("top.raglan", "legs.shorts"),
    ("top.jumper", "legs.jeans"),
    ("top.tee", "legs.shorts"),
];

/// How a child looks: with a body, clothes and hair of their own, which tell nothing about them yet.
#[must_use]
pub fn child_look(
    skin: [u8; 3],
    (hair, colour): (&str, [u8; 3]),
    top: [u8; 3],
    (above, below): (&str, &str),
) -> Look {
    let hair = if hair == "hair.bun" { "hair.bob" } else { hair };
    let wears = [
        (hair, colour),
        (above, top),
        (below, [74, 92, 122]),
        ("feet.shoes", [214, 96, 72]),
    ];
    look("body.child", skin, &wears)
}

/// How somebody looks once they are grown up: what only children wear is changed for what is most
/// like it.
#[must_use]
pub fn grown_look(child: &Look, body: &str) -> Look {
    let mut look = child.clone();
    look.body = body.into();
    for (piece, _) in &mut look.wears {
        let grown = match piece.as_str() {
            "hair.bob" => "hair.bun",
            "top.raglan" => "top.tee",
            "legs.shorts" => "legs.jeans",
            _ => continue,
        };
        *piece = grown.into();
    }
    look
}

impl World {
    /// Makes two people of the world kin: `kin` is what the second is to the first.
    pub fn relate(&mut self, one: PersonId, other: PersonId, kin: Kin) {
        for (a, b, kin) in [(one, other, kin), (other, one, kin.back())] {
            if let Some(person) = self.state.people.get_mut(&a) {
                person.kin.insert(b, kin);
            }
        }
    }

    /// Whom somebody comes from, themselves and all their brothers and sisters among them.
    fn roots(&self, id: PersonId, person: &Person) -> BTreeSet<PersonId> {
        let mut all = BTreeSet::from([id]);
        let mut next: Vec<(PersonId, Kin)> = person.kin.iter().map(|(&id, &k)| (id, k)).collect();
        while let Some((one, kin)) = next.pop() {
            let comes_from = kin == Kin::Parent;
            if !(comes_from || kin == Kin::Sibling) || !all.insert(one) || !comes_from {
                continue;
            }
            let theirs = self.person(one).into_iter().flat_map(|p| &p.kin);
            next.extend(theirs.map(|(&id, &kin)| (id, kin)));
        }
        all
    }

    /// Whether two could ever become a couple. Children cannot, nor can relatives, nor somebody
    /// with whoever was grown up when they were a child, or grew up in the same home.
    #[must_use]
    pub fn could_pair(
        &self,
        (id, person): (PersonId, &Person),
        (with, other): (PersonId, &Person),
    ) -> bool {
        let peers = match (person.age, other.age) {
            (None, None) => true,
            (Some(a), Some(b)) => a.abs_diff(b) <= PEERS && person.household != other.household,
            _ => false,
        };
        id != with
            && peers
            && !person.is_child()
            && !other.is_child()
            && person.partner().is_none()
            && other.partner().is_none()
            && (self.roots(id, person)).is_disjoint(&self.roots(with, other))
    }

    /// Whether two would become a couple now.
    pub fn may_court(
        &self,
        (id, person): (PersonId, &Person),
        (with, other): (PersonId, &Person),
    ) -> Result<(), Refusal> {
        if !self.could_pair((id, person), (with, other)) {
            return Err(Refusal::NotPossible);
        }
        let both = person.liking(with).min(other.liking(id));
        (both >= FOND).then_some(()).ok_or(Refusal::Unwilling)
    }

    /// Whether a couple would marry now, and who moves for it: the one who is asked, if they can
    /// leave their home, or else the one who asks.
    pub fn may_marry(
        &self,
        (id, person): (PersonId, &Person),
        (with, other): (PersonId, &Person),
    ) -> Result<Option<PersonId>, Refusal> {
        if person.kin.get(&with) != Some(&Kin::Partner) || person.is_child() || other.is_child() {
            return Err(Refusal::NotPossible);
        }
        if person.liking(with).min(other.liking(id)) < CLOSE {
            return Err(Refusal::Unwilling);
        }
        let (ours, theirs) = (person.household, other.household);
        if ours == theirs {
            return Ok(None);
        }
        // Nobody is moved in or out of a home that another player looks after.
        if self.is_played(theirs) {
            return Err(Refusal::NotYours);
        }
        // Somebody grown up has to stay.
        let leaves = |who: PersonId, from: HouseholdId| {
            let mut stay = self.members(from);
            stay.any(|(id, p)| id != who && !p.is_child())
        };
        // One of the two may be out of the world while they act, so both are counted apart.
        let fits = |who: PersonId, from: HouseholdId, host: PersonId, to: HouseholdId| {
            let there = self.members(to).filter(|(id, _)| *id != host).count() + 1;
            there + self.waits_for(to) + 1 + self.brings(who, from).len() <= MOST_AT_HOME
        };
        let (they, we) = (leaves(with, theirs), leaves(id, ours));
        if they && fits(with, theirs, id, ours) {
            Ok(Some(with))
        } else if we && fits(id, ours, with, theirs) {
            Ok(Some(id))
        } else if they || we {
            Err(Refusal::TooMany)
        } else {
            Err(Refusal::NeededAtHome)
        }
    }

    /// The children who go where somebody goes, as their other parent does not live with them.
    fn brings(&self, id: PersonId, household: HouseholdId) -> Vec<PersonId> {
        let is_theirs = |child: &Person| child.kin.get(&id) == Some(&Kin::Parent);
        let has_other = |child: &Person| {
            let mut all = self.members(household);
            all.any(|(other, _)| other != id && child.kin.get(&other) == Some(&Kin::Parent))
        };
        self.members(household)
            .filter(|(_, p)| p.is_child() && is_theirs(p) && !has_other(p))
            .map(|(id, _)| id)
            .collect()
    }

    /// Children a household waits for.
    pub(crate) fn waits_for(&self, household: HouseholdId) -> usize {
        let home = self.state.households.get(&household);
        usize::from(home.is_some_and(|home| home.coming.is_some()))
    }

    /// Whether two come to an understanding, as one of them speaks of it.
    pub(crate) fn would_agree(
        &self,
        one: (PersonId, &Person),
        other: (PersonId, &Person),
        manner: Manner,
    ) -> Result<(), Refusal> {
        match manner {
            Manner::Court => self.may_court(one, other),
            Manner::Propose => self.may_marry(one, other).map(|_| ()),
            Manner::Congratulate => self.may_congratulate(one.0, other.1),
            _ => Ok(()),
        }
    }

    /// Two have come to an understanding. The one who spoke is out of the world meanwhile.
    pub(crate) fn agree(
        &mut self,
        (id, person): (PersonId, &mut Person),
        with: PersonId,
        manner: Manner,
    ) {
        let Some(other) = self.state.people.get(&with) else {
            return;
        };
        let moves = match manner {
            Manner::Court => self.may_court((id, person), (with, other)).map(|()| None),
            Manner::Propose => self.may_marry((id, person), (with, other)),
            _ => return,
        };
        let Ok(moves) = moves else { return };
        let marries = manner == Manner::Propose;
        let kin = if marries { Kin::Spouse } else { Kin::Partner };
        let now = self.state.step;
        let today = day_of_year(self.day());
        let theirs = other.household;
        let Some(other) = self.state.people.get_mut(&with) else {
            return;
        };
        for (p, q) in [(&mut *person, with), (&mut *other, id)] {
            p.kin.insert(q, kin);
            p.wed = marries.then_some(today);
            p.like(q, 8, 10);
            p.feel(Moment::Family, Some(q), now);
        }
        if marries {
            self.tell(Event::Married {
                one: id,
                other: with,
                moves,
            });
        } else {
            self.tell(Event::Paired {
                one: id,
                other: with,
            });
        }
        if moves == Some(id) {
            let children = self.brings(id, person.household);
            self.bring_share(id, person.household, theirs, true);
            self.move_in(person, theirs);
            self.move_children(children, theirs);
        } else if let Some(who) = moves {
            let ours = person.household;
            let children = self.brings(who, theirs);
            self.bring_share(who, theirs, ours, false);
            if let Some(mut other) = self.state.people.remove(&who) {
                self.stop(who, &mut other);
                other.queue.clear();
                self.move_in(&mut other, ours);
                self.state.people.insert(who, other);
            }
            self.move_children(children, ours);
        }
    }

    fn move_children(&mut self, children: Vec<PersonId>, to: HouseholdId) {
        for id in children {
            if let Some(mut child) = self.state.people.remove(&id) {
                self.stop(id, &mut child);
                child.queue.clear();
                self.move_in(&mut child, to);
                self.state.people.insert(id, child);
            }
        }
    }

    /// Whoever moves out takes their share of the purse along.
    fn bring_share(&mut self, who: PersonId, from: HouseholdId, to: HouseholdId, is_out: bool) {
        let heads = self.members(from).count() as i32 + i32::from(is_out);
        let homes = &mut self.state.households;
        let Some(old) = homes.get_mut(&from) else {
            return;
        };
        let share = old.money.max(0) / heads.max(1);
        old.money -= share;
        old.built.remove(&who);
        let brought = old.brought.remove(&who).unwrap_or(0).min(share);
        if let Some(new) = homes.get_mut(&to) {
            new.money += share;
            if brought > 0 {
                new.brought.insert(who, brought);
            }
        }
    }

    /// Somebody belongs to another household from now on, and goes there from where they are.
    fn move_in(&mut self, person: &mut Person, to: HouseholdId) {
        let Some(new) = self.home_of(to) else { return };
        person.household = to;
        (person.visit, person.asked, person.bed) = (None, None, None);
        person.given = None;
        match &mut person.at {
            Whereabouts::Lot(lot) if *lot == new => {}
            Whereabouts::Lot(lot) => {
                let way = self.minutes_to(*lot, new);
                self.on_the_way(person, new, way);
                person.queue.truncate(1);
            }
            Whereabouts::Work { home, .. }
            | Whereabouts::Circle { home, .. }
            | Whereabouts::Street { to: home, .. } => {
                *home = new;
                if let Some(lot) = self.lot(new) {
                    person.spot = lot.gate.middle();
                }
            }
        }
    }

    /// A couple who cannot stand each other any more parts. They go on sharing the home.
    fn part_couple(&mut self, id: PersonId, person: &mut Person) {
        let Some((with, _)) = person.partner() else {
            return;
        };
        let now = self.state.step;
        let Some(other) = self.state.people.get_mut(&with) else {
            return;
        };
        if person.liking(with).min(other.liking(id)) > PARTS {
            return;
        }
        for (p, q) in [(person, with), (other, id)] {
            p.kin.remove(&q);
            p.wed = None;
            p.feel(Moment::Parted, Some(q), now);
        }
        self.tell(Event::Parted {
            one: id,
            other: with,
        });
    }

    // ---- children ----

    /// Whether somebody and whom they are married to can have a child now, and who that is.
    pub fn may_have_child(&self, id: PersonId) -> Result<PersonId, Refusal> {
        let person = self.person(id).ok_or(Refusal::Unknown)?;
        let married = person.partner().filter(|(_, kin)| *kin == Kin::Spouse);
        let (with, _) = married.ok_or(Refusal::NotPossible)?;
        let other = self.person(with).ok_or(Refusal::Unknown)?;
        let household = person.household;
        if other.household != household || self.waits_for(household) > 0 {
            return Err(Refusal::NotPossible);
        }
        if self.members(household).count() >= MOST_AT_HOME {
            return Err(Refusal::TooMany);
        }
        let both = person.liking(with).min(other.liking(id));
        (both >= FOND).then_some(with).ok_or(Refusal::Unwilling)
    }

    pub(crate) fn have_child(&mut self, id: PersonId) -> Result<(), Refusal> {
        let with = self.may_have_child(id)?;
        let household = self.person(id).ok_or(Refusal::Unknown)?.household;
        let home = self.state.households.get_mut(&household);
        home.ok_or(Refusal::Unknown)?.coming = Some(Coming {
            parents: [id, with],
            days: WAITS,
        });
        Ok(())
    }

    /// What goes on in families at every full hour.
    pub(crate) fn hour_of_families(&mut self) {
        match self.state.step / HOUR % 24 {
            10 => self.await_children(),
            12 => self.have_children_by_themselves(),
            _ => {}
        }
    }

    fn await_children(&mut self) {
        let mut due = Vec::new();
        for (&id, home) in &mut self.state.households {
            if let Some(coming) = &mut home.coming {
                coming.days = coming.days.saturating_sub(1);
                if coming.days == 0 {
                    due.push((id, coming.parents));
                    home.coming = None;
                }
            }
        }
        for (household, parents) in due {
            self.child_comes(household, parents);
        }
    }

    /// Couples nobody plays have a child now and then, more so when they wish for one.
    fn have_children_by_themselves(&mut self) {
        let couples: Vec<(PersonId, bool)> = (self.state.people.iter())
            .filter(|(id, p)| {
                let first = p.partner().is_some_and(|(with, _)| **id < with);
                first && !self.is_played(p.household) && self.may_have_child(**id).is_ok()
            })
            .filter(|(_, p)| {
                let home = &self.state.households[&p.household];
                let children = p.kin.values().filter(|kin| **kin == Kin::Child);
                // Enough for a bed after the next bills.
                let spare = home.money - self.weekly_bills(p.household);
                home.owed == 0 && spare >= 400 && children.count() < 2
            })
            .map(|(&id, p)| {
                let wishes = |p: &Person| p.wish.is_some_and(|wished| wished.what == Wish::Family);
                let other = p.partner().and_then(|(with, _)| self.person(with));
                (id, wishes(p) || other.is_some_and(wishes))
            })
            .collect();
        for (id, wishes) in couples {
            if self.state.chance.percent(if wishes { 15 } else { 2 }) {
                let _ = self.have_child(id);
            }
        }
    }

    /// A child comes to a household. The first years are passed over: they are old enough for
    /// school.
    fn child_comes(&mut self, household: HouseholdId, parents: [PersonId; 2]) {
        let of = |id: PersonId| self.person(id).cloned();
        let (Some(lot), Some(one), Some(other)) =
            (self.home_of(household), of(parents[0]), of(parents[1]))
        else {
            return;
        };
        let used = |name: &&&str| self.state.people.values().all(|p| p.name != **name);
        let free: Vec<&str> = NAMES.iter().filter(used).copied().collect();
        let names = if free.is_empty() { &NAMES[..] } else { &free };
        let siblings: Vec<PersonId> = (self.state.people.iter())
            .filter(|(_, p)| {
                let of = |parent| p.kin.get(parent) == Some(&Kin::Parent);
                parents.iter().any(of)
            })
            .map(|(&id, _)| id)
            .collect();
        let now = self.state.step;
        let today = self.day();
        let chance = &mut self.state.chance;
        let name = chance.pick(names).copied().unwrap_or(NAMES[0]);
        let skin = std::array::from_fn(|i| {
            ((u16::from(one.look.skin[i]) + u16::from(other.look.skin[i])) / 2) as u8
        });
        let like = if chance.percent(50) { &one } else { &other };
        let hair = like.look.wears.iter();
        let mut hair = hair.filter(|(key, _)| key.as_str().starts_with("hair."));
        let hair = hair.next();
        let hair = hair.map_or(("hair.short", [92, 66, 48]), |(key, c)| (key.as_str(), *c));
        let tops = [
            [206, 92, 80],
            [92, 148, 172],
            [226, 184, 84],
            [122, 158, 104],
        ];
        let top = chance.pick(&tops).copied().unwrap_or(tops[0]);
        let outfit = chance.pick(&OUTFITS).copied().unwrap_or(OUTFITS[0]);
        let traits = like.traits.clone();
        let traits = chance.pick(&traits).copied().into_iter().collect();
        let mut child = Person::new(name, household, child_look(skin, hair, top, outfit), traits);
        (child.age, child.worked) = (Some(0), Some(today));
        child.born = day_of_year(today);
        child.job = Some(Job::new(Line::School, 0));
        let id = self.add_person(child, lot);
        for parent in parents {
            self.relate(id, parent, Kin::Parent);
        }
        for sibling in siblings {
            self.relate(id, sibling, Kin::Sibling);
        }
        let there: Vec<PersonId> = self.members(household).map(|(id, _)| id).collect();
        for with in there.into_iter().filter(|&with| with != id) {
            let near = if parents.contains(&with) { 60 } else { 25 };
            for (a, b) in [(id, with), (with, id)] {
                if let Some(person) = self.state.people.get_mut(&a) {
                    person.like(b, near, 60);
                }
            }
            if let Some(person) = self.state.people.get_mut(&with) {
                person.feel(Moment::Family, Some(id), now);
            }
        }
        self.tell(Event::ChildCame {
            household,
            child: id,
        });
    }

    /// A night goes by in somebody's family: children grow, and couples who have come to dislike
    /// each other part.
    pub(crate) fn night_of_family(&mut self, id: PersonId, person: &mut Person) {
        self.part_couple(id, person);
        if let Some(age) = &mut person.age {
            *age = age.saturating_add(1);
            if *age == CHILDHOOD {
                self.grow_up(id, person);
            }
        }
    }

    /// A child is grown up: school is over, and the home they grew up in shows.
    fn grow_up(&mut self, id: PersonId, person: &mut Person) {
        let now = self.state.step;
        (person.job, person.wish) = (None, None);
        person.queue.retain(|task| task.what != Activity::Work);
        let body = if self.state.chance.percent(50) {
            "body.woman"
        } else {
            "body.man"
        };
        person.look = grown_look(&person.look, body);
        let home = self.state.households.get(&person.household);
        let rules = home.map_or(0, |home| home.rules.len());
        let shaped = match rules {
            0 => [Trait::NightOwl, Trait::Careless, Trait::Creative],
            1 => [Trait::Sociable, Trait::Restless, Trait::Creative],
            _ => [Trait::Tidy, Trait::EarlyRiser, Trait::Reserved],
        };
        let suits = |one: &Trait| {
            !person.is(*one) && one.opposite().is_none_or(|against| !person.is(against))
        };
        let shaped: Vec<Trait> = shaped.into_iter().filter(suits).collect();
        person
            .traits
            .extend(self.state.chance.pick(&shaped).copied());
        person.feel(Moment::Family, None, now);
        for other in self.state.people.values_mut() {
            if other.kin.get(&id) == Some(&Kin::Child) {
                other.feel(Moment::Family, Some(id), now);
            }
        }
        self.tell(Event::GrewUp(id));
    }

    /// Whether somebody may lie down there: no child shares a bed but with their own family.
    pub(crate) fn may_lie(
        &self,
        person: &Person,
        lot: crate::home::LotId,
        object: crate::home::ObjectId,
    ) -> bool {
        let mut beside = self.others(lot).filter(|(_, other)| {
            let task = other.queue.first();
            task.is_some_and(
                |task| matches!(task.what, Activity::Use { object: at, .. } if at == object),
            )
        });
        beside.all(|(id, other)| {
            let is_kin = person.kin.contains_key(&id);
            is_kin || !(person.is_child() || other.is_child())
        })
    }
}
