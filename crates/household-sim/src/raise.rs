//! Homes that an older game wrote down, brought up to what this one reads. Only the text's form is
//! changed here; whether what it says is sound is looked at afterwards, as for any other file.

use crate::person::{Deed, HOUR, Past};
use crate::purse::{Fare, Week};
use crate::street::Welcome;
use crate::work::{Job, Line};
use serde_json::{Value, json};

/// From version 1 to 2: where skills were plain numbers, work had only a title, and nobody wished for
/// anything.
pub(crate) fn from_1(file: &mut Value) {
    let step = file.pointer("/state/step").and_then(Value::as_u64);
    let day = step.unwrap_or(0) / (24 * HOUR);
    if let Some(state) = file.get_mut("state") {
        each(state.get_mut("lots"), lot);
        each(state.get_mut("households"), |it| household(it, day));
        each(state.get_mut("people"), |it| person(it, day));
    } else {
        file.get_mut("lot").into_iter().for_each(lot);
        let home = file.get_mut("household");
        home.into_iter().for_each(|it| household(it, day));
        each(file.get_mut("people"), |it| person(it, day));
    }
}

/// From version 2, where a home stood alone, and of somebody else only the last thing they did was
/// remembered.
pub(crate) fn from_2(file: &mut Value) {
    if let Some(state) = file.get_mut("state") {
        each(state.get_mut("lots"), owned);
        each(state.get_mut("households"), alone);
        each(state.get_mut("people"), at_home);
    } else {
        file.get_mut("lot").into_iter().for_each(owned);
        file.get_mut("household").into_iter().for_each(alone);
        each(file.get_mut("people"), at_home);
    }
}

/// From version 3, where nothing grew.
pub(crate) fn from_3(file: &mut Value) {
    let barren = |lot: &mut Value| {
        each(lot.get_mut("objects"), |object| {
            add(object, json!({"crop": null}));
        });
    };
    let empty = |home: &mut Value| add(home, json!({"larder": 0}));
    if let Some(state) = file.get_mut("state") {
        each(state.get_mut("lots"), barren);
        each(state.get_mut("households"), empty);
    } else {
        file.get_mut("lot").into_iter().for_each(barren);
        file.get_mut("household").into_iter().for_each(empty);
    }
}

/// From version 4, where nobody kept count of what an evening with guests had cost and brought.
pub(crate) fn from_4(file: &mut Value) {
    let held = |home: &mut Value| add(home, json!({"held": null}));
    if let Some(state) = file.get_mut("state") {
        each(state.get_mut("households"), held);
    } else {
        file.get_mut("household").into_iter().for_each(held);
    }
}

fn owned(lot: &mut Value) {
    each(lot.get_mut("objects"), |object| {
        add(object, json!({"loan": null}));
    });
}

fn alone(home: &mut Value) {
    let welcome = Welcome::default();
    add(
        home,
        json!({"welcome": welcome, "favours": [], "shown": [], "offers": []}),
    );
}

fn at_home(person: &mut Value) {
    each(person.get_mut("feelings"), |feeling| {
        let over = feeling.as_object_mut().and_then(|all| all.remove("over"));
        let deed = over.and_then(|over| serde_json::from_value::<Deed>(over).ok());
        let past: Vec<Past> = (deed.into_iter())
            .map(|deed| Past {
                deed,
                weight: if deed.is_good() { 2 } else { -2 },
                fresh: 3,
            })
            .collect();
        add(feeling, json!({"past": past}));
    });
    add(person, json!({"visit": null, "asked": null}));
}

/// Every value in a list of pairs.
fn each(pairs: Option<&mut Value>, mut with: impl FnMut(&mut Value)) {
    let pairs = pairs.and_then(Value::as_array_mut);
    for pair in pairs.into_iter().flatten() {
        pair.get_mut(1).into_iter().for_each(&mut with);
    }
}

fn add(to: &mut Value, all: Value) {
    if let (Some(to), Value::Object(all)) = (to.as_object_mut(), all) {
        to.extend(all);
    }
}

fn lot(lot: &mut Value) {
    each(lot.get_mut("objects"), |object| {
        add(object, json!({"made": null}));
    });
    each(lot.get_mut("things"), |thing| {
        let kinds = thing.get_mut("kind").and_then(Value::as_object_mut);
        for kind in kinds.into_iter().flat_map(|kinds| kinds.values_mut()) {
            add(kind, json!({"by": null}));
        }
    });
}

fn household(home: &mut Value, day: u64) {
    let owes = home.get("owed").and_then(Value::as_i64).unwrap_or(0) > 0;
    let since = owes.then_some(day);
    let (fare, weeks) = (Fare::default(), [Week::default(); 2]);
    add(
        home,
        json!({"since": since, "fare": fare, "eager": 100, "weeks": weeks}),
    );
}

fn person(person: &mut Value, day: u64) {
    each(person.get_mut("feelings"), |feeling| {
        add(feeling, json!({"over": null}));
    });
    each(person.get_mut("skills"), |skill| {
        let level = skill.as_i64().unwrap_or(0).clamp(0, 100) * 100;
        *skill = json!({"level": level, "last": day});
    });
    if let Some(old) = person.get_mut("job").filter(|job| job.is_object()) {
        // The first home's archivist was one; whoever did anything else drives a bus now, which
        // asks for nothing they may not have learned.
        let title = old.get("title").and_then(Value::as_str);
        let line = if title == Some("Archivist") {
            Line::Archive
        } else {
            Line::Buses
        };
        let mut job = json!(Job::new(line, 1));
        for same in ["days", "from", "to"] {
            job[same] = old.get(same).cloned().unwrap_or(Value::Null);
        }
        *old = job;
    }
    add(person, json!({"wish": null, "met": [], "bed": null}));
}
