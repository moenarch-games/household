//! People left to themselves.

use household_sim::catalogue::Need;
use household_sim::generate::{self, Home};
use household_sim::watch::{Report, watch};
use household_sim::{Catalogue, PlayerId, World, starter};

/// With a player who looks on, so that the home stays as it is.
fn runs(how: Home, seeds: std::ops::Range<u64>, days: u64) -> Vec<Report> {
    let each = seeds.map(|seed| {
        std::thread::spawn(move || {
            let mut world = generate::home(seed, how, Catalogue::own());
            let household = *world.state.households.keys().next().unwrap();
            world.join(PlayerId(1), household).unwrap();
            watch(&mut world, days)
        })
    });
    let each: Vec<_> = each.collect();
    each.into_iter()
        .map(|run| run.join().expect("the days pass"))
        .collect()
}

fn mean(reports: &[Report], of: impl Fn(&household_sim::watch::Days) -> i32) -> i32 {
    let all: Vec<i32> = reports.iter().flat_map(|r| &r.people).map(of).collect();
    all.iter().sum::<i32>() / all.len() as i32
}

/// Everybody eats, sleeps, washes and goes to work, and nobody stands about for hours.
fn is_a_life(name: &str, report: &Report) {
    for one in &report.people {
        let who = format!("{name}, {}: {one:#?}", one.name);
        assert!(one.meals as u64 >= report.days, "eats from the pot: {who}");
        assert!(one.collapses == 0, "has slept in a bed: {who}");
        assert!(
            u64::from(one.accidents) <= report.days / 4,
            "gets to the toilet: {who}"
        );
        assert!(one.missed_work == 0, "goes to work: {who}");
        assert!(one.longest_idle < 90, "is not stuck: {who}");
        assert!(
            (330..640).contains(&one.time["asleep"]),
            "sleeps at night: {who}"
        );
        for need in Need::ALL {
            // Who lives alone is lonely, whatever they do.
            if need == Need::Company && report.people.len() == 1 {
                continue;
            }
            // Those whose working hours never meet are lonely now and then.
            let least = if need == Need::Company { 15 } else { 35 };
            assert!(one.needs[&need].average >= least, "{need:?} is met: {who}");
        }
        assert!(one.time.len() >= 8, "does many things: {who}");
    }
}

#[test]
fn a_week_in_the_first_home() {
    let mut world = starter::start(1, PlayerId(1), Catalogue::own());
    let report = watch(&mut world, 7);
    is_a_life("the first home", &report);
    assert!(
        report.money.1 > report.money.0 / 2,
        "they get by: {:?}",
        report.money
    );
}

#[test]
fn a_week_in_two_dozen_good_homes() {
    let reports = runs(Home::Good, 0..24, 7);
    for (seed, report) in reports.iter().enumerate() {
        is_a_life(&format!("home {seed}"), report);
    }
    let company = mean(&reports, |d| d.needs[&Need::Company].average);
    assert!(company >= 60, "together they are not lonely: {company}");
}

#[test]
fn a_bare_home_is_passable_and_worse() {
    let (good, bare) = (runs(Home::Good, 0..12, 7), runs(Home::Bare, 0..12, 7));
    for report in &bare {
        for one in &report.people {
            // With nothing to do they stand about, but not for ever.
            assert!(one.collapses == 0 && one.longest_idle < 240, "{one:#?}");
        }
    }
    let mood = |reports| mean(reports, |d| d.mood);
    assert!(
        mood(&good) > mood(&bare) + 8,
        "{} and {}",
        mood(&good),
        mood(&bare)
    );
    let fun = |reports| mean(reports, |d| d.needs[&Need::Fun].average);
    assert!(
        fun(&good) > fun(&bare) + 10,
        "{} and {}",
        fun(&good),
        fun(&bare)
    );
}

#[test]
fn a_bare_home_nobody_plays_does_not_stay_bare() {
    let mood = |day_by_day: &dyn Fn(&mut World)| -> i32 {
        let moods = (0..6).map(|seed| {
            let mut world = generate::home(seed, Home::Bare, Catalogue::own());
            day_by_day(&mut world);
            watch(&mut world, 14);
            let last = watch(&mut world, 7);
            mean(&[last], |d| d.mood)
        });
        moods.sum::<i32>() / 6
    };
    let left = mood(&|_| {});
    let looked_on = mood(&|world| {
        let household = *world.state.households.keys().next().unwrap();
        world.join(PlayerId(1), household).unwrap();
    });
    assert!(left > looked_on + 8, "{left} and {looked_on}");
}

#[test]
fn what_is_missing_shows() {
    let good = runs(Home::Good, 0..6, 4);
    let mood = |reports: &[Report]| mean(reports, |d| d.mood);
    // Without beds they make do with the sofa and the floor, and feel it.
    let no_bed = runs(Home::NoBed, 0..6, 4);
    assert!(
        mood(&no_bed) + 5 < mood(&good),
        "{} and {}",
        mood(&no_bed),
        mood(&good)
    );
    assert!(
        no_bed
            .iter()
            .flat_map(|r| &r.people)
            .any(|d| d.collapses > 0)
    );
    // With one chair for three somebody eats standing, but everybody eats.
    for report in runs(Home::OneChair, 0..4, 4) {
        assert!(
            report
                .people
                .iter()
                .all(|d| d.meals >= 3 && d.longest_idle < 90),
            "{report:#?}"
        );
    }
    // Without a stove there is only what the fridge has.
    for report in runs(Home::NoStove, 0..4, 4) {
        assert!(
            report
                .people
                .iter()
                .all(|d| d.meals == 0 && d.needs[&Need::Food].average > 15),
            "{report:#?}"
        );
    }
    // Whoever sleeps before the bathroom is woken, but nobody fails to get there.
    for report in runs(Home::BathBehindBedroom, 0..4, 4) {
        assert!(
            report.people.iter().all(|d| d.accidents <= 1),
            "{report:#?}"
        );
    }
}
