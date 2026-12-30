//! What grows on a lot: it is sown, wants water, takes days and light, and what is picked goes into
//! the household's larder and from there into what is cooked.

use crate::catalogue::{Kind, Need, Skill, Tends};
use crate::home::{HouseholdId, LotId, Object, ObjectId};
use crate::person::{HOUR, Moment, Person, PersonId, Shun, Trait};
use crate::plan::Reach;
use crate::purse::Fare;
use crate::task::Activity;
use crate::world::{Event, World};
use serde::{Deserialize, Serialize};

/// How far something has come that grows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Crop {
    /// In thousandths; at [`RIPE`] it can be picked.
    pub grown: i16,
    /// Hours until it is dry; below nothing, for how long it has been.
    pub water: i16,
}

pub const RIPE: i16 = 1000;
/// Hours a watering lasts, and from when on another does some good.
pub const WATERED: i16 = 30;
const WANTS: i16 = 22;
/// Hours without water after which it is lost.
pub const WITHERS: i16 = -72;
/// The hours of light in which it grows.
const LIGHT: std::ops::Range<u64> = 6..20;
/// Helpings a larder holds.
pub const LARDER: i32 = 40;

/// What there is to say about something that grows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    /// Nothing is sown.
    Bare,
    /// It grows, in percent of the way.
    Growing(i32),
    /// It would, if it had water.
    Dry(i32),
    Ripe,
}

impl Object {
    /// What grows on it. What bears again and again is always there.
    fn crop(&self, kind: &Kind) -> Option<Crop> {
        let lasts = kind.grows?.lasts;
        self.crop.or_else(|| lasts.then(Crop::default))
    }

    /// How what grows on it stands, if anything can.
    #[must_use]
    pub fn ground(&self, kind: &Kind) -> Option<Ground> {
        kind.grows?;
        Some(match self.crop(kind) {
            None => Ground::Bare,
            Some(crop) if crop.grown >= RIPE => Ground::Ripe,
            Some(crop) if crop.water <= 0 => Ground::Dry(i32::from(crop.grown) / 10),
            Some(crop) => Ground::Growing(i32::from(crop.grown) / 10),
        })
    }

    /// Whether some work on it is of any use now.
    #[must_use]
    pub fn wants(&self, kind: &Kind, work: Tends) -> bool {
        match (self.ground(kind), work) {
            (Some(Ground::Bare), Tends::Sow) | (Some(Ground::Ripe), Tends::Harvest) => true,
            (Some(Ground::Growing(_) | Ground::Dry(_)), Tends::Water) => {
                self.crop(kind).is_some_and(|crop| crop.water < WANTS)
            }
            _ => false,
        }
    }
}

impl World {
    /// Everything that grows does so for an hour, where the sun gets to it.
    pub(crate) fn hour_of_growth(&mut self) {
        let light = LIGHT.contains(&(self.state.step / HOUR % 24));
        let catalogue = self.catalogue().clone();
        let mut lost = Vec::new();
        for (&id, lot) in &mut self.state.lots {
            let plan = &self.plans[&id];
            for object in lot.objects.values_mut() {
                let Some(kind) = catalogue.kind_of(&object.kind) else {
                    continue;
                };
                let (Some(grows), Some(mut crop)) = (kind.grows, object.crop(kind)) else {
                    continue;
                };
                let outside = !plan.is_indoors(object.cell.tile());
                if light && outside && crop.water > 0 {
                    let hours = grows.days * (LIGHT.end - LIGHT.start) as i32;
                    let by = (i32::from(RIPE) + hours - 1) / hours;
                    crop.grown = (i32::from(crop.grown) + by).min(i32::from(RIPE)) as i16;
                }
                crop.water -= 1;
                object.crop = Some(crop);
                if crop.water <= WITHERS {
                    if crop.grown > 0 {
                        lost.extend(lot.owner.map(|household| (household, kind.key.clone())));
                    }
                    object.crop = grows.lasts.then(Crop::default);
                }
            }
        }
        for (household, kind) in lost {
            self.tell(Event::Withered { household, kind });
        }
    }

    /// Somebody has done some work on what grows on something.
    pub(crate) fn tend(
        &mut self,
        id: PersonId,
        person: &mut Person,
        home: LotId,
        object: ObjectId,
        work: Tends,
    ) {
        let catalogue = self.catalogue().clone();
        let step = self.state.step;
        let Some(lot) = self.state.lots.get_mut(&home) else {
            return;
        };
        let (owner, it) = (lot.owner, lot.objects.get_mut(&object));
        let Some((kind, it)) = it.and_then(|it| Some((catalogue.kind_of(&it.kind)?, it))) else {
            return;
        };
        // Somebody else may have been quicker.
        if !it.wants(kind, work) {
            return;
        }
        let Some(grows) = kind.grows else { return };
        let mut crop = it.crop(kind).unwrap_or_default();
        match work {
            Tends::Sow | Tends::Water => {
                crop.water = WATERED;
                it.crop = Some(crop);
            }
            Tends::Harvest => {
                it.crop = grows.lasts.then_some(Crop {
                    grown: 0,
                    water: crop.water,
                });
                // Whoever knows how brings in more of it.
                let skill = person.skill(Skill::Gardening);
                let portions = (grows.portions * (60 + skill * 7 / 10) / 100).max(1);
                if let Some(home) = owner.and_then(|id| self.state.households.get_mut(&id)) {
                    home.larder = (home.larder + portions).min(LARDER);
                }
                person.feel(Moment::Harvested, None, step);
                self.tell(Event::Harvested {
                    person: id,
                    kind: kind.key.clone(),
                    portions,
                });
            }
        }
    }

    /// Takes what the household has grown for a meal, as far as it goes. Returns what the meal then
    /// costs, and how much better it is.
    pub(crate) fn take_larder(
        &mut self,
        household: HouseholdId,
        portions: i32,
        fare: Fare,
    ) -> (i32, i32) {
        let Some(home) = self.state.households.get_mut(&household) else {
            return (portions * fare.portion(), 0);
        };
        let own = home.larder.min(portions);
        home.larder -= own;
        // Bread, oil and the like are bought all the same.
        let price = portions * fare.portion() - own * fare.portion() * 2 / 3;
        (price, 9 * own / portions.max(1))
    }

    /// What there is to do for what grows here, for somebody who looks for something to do.
    pub(crate) fn think_of_garden(
        &self,
        person: &Person,
        home: LotId,
        reach: &Reach,
    ) -> Vec<(Activity, i32)> {
        let now = self.state.step;
        let hour = now / HOUR % 24;
        let Some(lot) = self.lot(home) else {
            return Vec::new();
        };
        if person.visit.is_some() || !(LIGHT.start + 1..LIGHT.end).contains(&hour) {
            return Vec::new();
        }
        let mut likes = 100 + person.skill(Skill::Gardening);
        for one in &person.traits {
            likes = likes
                * match one {
                    Trait::EarlyRiser => 135,
                    Trait::Restless => 115,
                    Trait::Careless => 60,
                    _ => 100,
                }
                / 100;
        }
        if self.strives_for(person, Skill::Gardening) {
            likes *= 2;
        }
        let mut all = Vec::new();
        for (object, it, kind) in lot.furniture(self.catalogue()) {
            if kind.grows.is_none() || person.shuns(Shun::Object(object), now) {
                continue;
            }
            let somebody = self.others(home).any(|(_, other)| {
                matches!(other.queue.first().map(|task| task.what),
                    Some(Activity::Use { object: o, .. }) if o == object)
            });
            // In a house it would never come to anything.
            if somebody || self.plan(home).is_indoors(it.cell.tile()) {
                continue;
            }
            for (index, offer) in kind.offers.iter().enumerate() {
                let Some(work) = offer.tends.filter(|&work| it.wants(kind, work)) else {
                    continue;
                };
                let places = offer.places.iter().flat_map(|&place| {
                    self.reaching(home, &crate::task::Spotted::Place { object, place })
                });
                let Some(far) = places.filter_map(|cell| reach.to(cell)).min() else {
                    continue;
                };
                let dry = matches!(it.ground(kind), Some(Ground::Dry(_)));
                let worth = match work {
                    Tends::Sow => 170,
                    Tends::Water if dry => 190,
                    Tends::Water => 60,
                    Tends::Harvest => 240,
                };
                let bored = (100 - person.needs.of(Need::Fun)) * 2;
                let what = Activity::Use {
                    object,
                    offer: index as u8,
                };
                all.push((what, (worth + bored) * likes / 100 - far / 400));
            }
        }
        all
    }
}
