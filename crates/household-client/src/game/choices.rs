//! What somebody can be told to do with what was clicked.

use crate::words;
use household_sim::catalogue::{Kind, Service};
use household_sim::grid::Spot;
use household_sim::home::{LotId, ObjectId, Switch, ThingId, ThingKind};
use household_sim::person::PersonId;
use household_sim::task::{Activity, Manner};
use household_sim::world::World;

/// What is under the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Person(PersonId),
    Object(ObjectId),
    Thing(ThingId),
    Floor(Spot),
}

/// What a choice does.
#[derive(Clone, Debug, PartialEq)]
pub enum Deed {
    Tell(Activity),
    Lamp(ObjectId, Switch),
    Select(PersonId),
}

/// A choice: what it is called, a remark, and what it does.
pub type Offered = (String, String, Deed);

pub fn title(sim: &World, lot: LotId, hit: Hit) -> String {
    match hit {
        Hit::Person(id) => sim.person(id).map_or(String::new(), |p| p.name.clone()),
        Hit::Object(id) => {
            let found = sim.lot(lot).and_then(|l| l.object(sim.catalogue(), id));
            found.map_or(String::new(), |(_, kind)| kind.name.clone())
        }
        Hit::Thing(id) => {
            let thing = sim.lot(lot).and_then(|l| l.things.get(&id));
            thing.map_or(String::new(), |thing| words::thing(&thing.kind))
        }
        Hit::Floor(_) => "Here".into(),
    }
}

/// What a kind's own offers give, in a few words.
fn remark(kind: &Kind, offer: usize) -> String {
    let offer = &kind.offers[offer];
    let (most, _) = offer
        .gives
        .iter()
        .copied()
        .filter(|&(_, by)| by > 0)
        .max_by_key(|&(_, by)| by)
        .unzip();
    let mut words = most.map_or(String::new(), |need| {
        format!("for {}", words::need(need).to_lowercase())
    });
    if offer.earns.is_some() {
        words = "can be sold when it is done".into();
    }
    if offer.private {
        words.push_str(", alone");
    }
    words
}

/// Everything `person` can do there.
pub fn choices(sim: &World, lot: LotId, person: Option<PersonId>, hit: Hit) -> Vec<Offered> {
    let mut all: Vec<Offered> = Vec::new();
    let mut tell = |words: &str, note: String, what: Activity| {
        all.push((words.to_owned(), note, Deed::Tell(what)));
    };
    let home = sim.lot(lot);
    match hit {
        Hit::Object(id) => {
            let Some((object, kind)) = home.and_then(|l| l.object(sim.catalogue(), id)) else {
                return all;
            };
            for (i, offer) in kind.offers.iter().enumerate() {
                if let Some(verb) = &offer.verb {
                    tell(
                        verb,
                        remark(kind, i),
                        Activity::Use {
                            object: id,
                            offer: i as u8,
                        },
                    );
                }
            }
            if kind.serves(Service::Hob) {
                tell(
                    "Cook for everybody",
                    "takes groceries, a worktop and a while".into(),
                    Activity::Cook { hob: Some(id) },
                );
            }
            if kind.serves(Service::ColdStore) {
                tell(
                    "Have a bite",
                    "quick and cold".into(),
                    Activity::Snack { store: Some(id) },
                );
            }
            // What stands on it can be meant as well.
            let things = home.into_iter().flat_map(|l| &l.things);
            for (&thing, it) in things {
                if matches!(it.at, household_sim::home::At::Slot { object, .. } if object == id) {
                    let words = words::thing(&it.kind);
                    match it.kind {
                        ThingKind::Meal { .. } => {
                            tell("Eat from the pot", words, Activity::Eat { meal: thing })
                        }
                        ThingKind::Dirty { .. } => {
                            tell("Wash up", words, Activity::Clear { thing })
                        }
                        ThingKind::Helping { .. } => {}
                    }
                }
            }
            if kind.shape.lamp.is_some() {
                let switches = [
                    (Switch::On, "Leave it on", "day and night"),
                    (Switch::Off, "Leave it off", ""),
                    (
                        Switch::ByItself,
                        "Let it see to itself",
                        "on when it is dark and somebody is up",
                    ),
                ];
                for (switch, words, note) in switches {
                    if object.switch != switch {
                        all.push((words.into(), note.into(), Deed::Lamp(id, switch)));
                    }
                }
            }
        }
        Hit::Thing(id) => match home.and_then(|l| l.things.get(&id)).map(|thing| thing.kind) {
            Some(ThingKind::Meal { .. }) => tell(
                "Eat from it",
                "a warm helping".into(),
                Activity::Eat { meal: id },
            ),
            Some(ThingKind::Dirty { .. }) => tell(
                "Wash up",
                "at the kitchen sink".into(),
                Activity::Clear { thing: id },
            ),
            _ => {}
        },
        Hit::Person(with) => {
            for manner in Manner::ALL {
                let note = match manner {
                    Manner::Chat => "about this and that",
                    Manner::Joke => "best when they are in a good mood",
                    Manner::Listen => "slow, but it mends things",
                    Manner::Quarrel => "about what is wrong between them",
                };
                tell(
                    words::manner(manner),
                    note.into(),
                    Activity::Talk { with, manner },
                );
            }
        }
        Hit::Floor(to) => tell("Go here", String::new(), Activity::Go { to }),
    }
    all.retain(|(_, _, deed)| match deed {
        Deed::Tell(what) => person.is_some_and(|person| sim.can(person, what).is_ok()),
        _ => true,
    });
    if let Hit::Person(id) = hit {
        all.push(("See how they are".into(), String::new(), Deed::Select(id)));
    }
    all
}
