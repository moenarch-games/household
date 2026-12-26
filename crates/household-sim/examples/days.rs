//! Lets homes live by themselves and says how it went.
//!
//! `cargo run --release -p household-sim --example days -- [days] [homes] [--json]`

use household_sim::generate::{self, Home};
use household_sim::watch::{Report, watch};
use household_sim::{Catalogue, PlayerId, World, starter};
use std::thread;

fn show(name: &str, report: &Report) {
    let (from, to) = report.money;
    println!(
        "\n{name}: {} days, money {from} → {to}, talks {} well, {} badly, hash {}",
        report.days, report.talks_well, report.talks_badly, report.hash
    );
    for one in &report.people {
        let needs: Vec<String> = (one.needs.iter())
            .map(|(need, ran)| format!("{need:?} {}/{}/{}%", ran.average, ran.least, ran.low))
            .collect();
        let time: Vec<String> = (one.time.iter())
            .map(|(what, minutes)| format!("{what} {}:{:02}", minutes / 60, minutes % 60))
            .collect();
        println!(
            "  {}: mood {}, meals {}, worked {} (missed {}), accidents {}, collapses {}, done {}, given up {}, longest idle {} min",
            one.name,
            one.mood,
            one.meals,
            one.worked,
            one.missed_work,
            one.accidents,
            one.collapses,
            one.done,
            one.given_up,
            one.longest_idle
        );
        println!("    needs (average/least/time low): {}", needs.join(", "));
        println!("    a day: {}", time.join(", "));
        println!(
            "    {}; {:?}; wants {}; got {}",
            one.work,
            one.skills,
            one.wish,
            one.met.join(", ")
        );
    }
    let mut setbacks: Vec<_> = report.setbacks.iter().collect();
    setbacks.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
    let setbacks: Vec<String> = setbacks
        .iter()
        .take(9)
        .map(|(w, n)| format!("{w} {n}"))
        .collect();
    println!("  given up: {}", setbacks.join(", "));
}

fn average(reports: &[(String, Report)], of: impl Fn(&household_sim::watch::Days) -> i32) -> i32 {
    let all: Vec<i32> = reports
        .iter()
        .flat_map(|(_, r)| &r.people)
        .map(of)
        .collect();
    all.iter().sum::<i32>() / all.len().max(1) as i32
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize, or: u64| {
        let mut numbers = args.iter().filter_map(|a| a.parse().ok());
        numbers.nth(i).unwrap_or(or)
    };
    let (days, homes) = (number(0, 7), number(1, 12));
    let catalogue = Catalogue::own();
    let mut worlds: Vec<(String, World)> = vec![(
        "The first home".into(),
        starter::start(1, PlayerId(1), catalogue.clone()),
    )];
    for how in [
        Home::Bare,
        Home::NoBed,
        Home::OneChair,
        Home::BathBehindBedroom,
        Home::NoStove,
    ] {
        worlds.push((
            format!("{how:?}"),
            generate::home(1, how, catalogue.clone()),
        ));
    }
    for seed in 0..homes {
        let how = if seed % 4 == 3 {
            Home::Bare
        } else {
            Home::Good
        };
        worlds.push((
            format!("Seed {seed} {how:?}"),
            generate::home(seed, how, catalogue.clone()),
        ));
    }
    let lanes = thread::available_parallelism().map_or(2, |n| n.get().div_ceil(2));
    let next = std::sync::Mutex::new(worlds.into_iter().enumerate());
    let done = std::sync::Mutex::new(Vec::new());
    thread::scope(|scope| {
        for _ in 0..lanes {
            scope.spawn(|| {
                loop {
                    let Some((i, (name, mut world))) = next.lock().expect("no lane failed").next()
                    else {
                        return;
                    };
                    let report = watch(&mut world, days);
                    done.lock()
                        .expect("no lane failed")
                        .push((i, (name, report)));
                }
            });
        }
    });
    let mut done = done.into_inner().expect("no lane failed");
    done.sort_by_key(|(i, _)| *i);
    let reports: Vec<(String, Report)> = done.into_iter().map(|(_, r)| r).collect();
    if args.iter().any(|a| a == "--json") {
        println!(
            "{}",
            serde_json::to_string(&reports).expect("a report can be written")
        );
        return;
    }
    for (name, report) in &reports {
        show(name, report);
    }
    let (bare, good): (Vec<_>, Vec<_>) =
        (reports.into_iter().skip(6)).partition(|(n, _)| n.ends_with("Bare"));
    for (name, reports) in [("good", good), ("bare", bare)] {
        println!(
            "\n{} {name} homes: mood {}, meals {}, accidents {}, collapses {}, longest idle {} min",
            reports.len(),
            average(&reports, |d| d.mood),
            average(&reports, |d| d.meals as i32),
            average(&reports, |d| d.accidents as i32 * 100),
            average(&reports, |d| d.collapses as i32),
            reports
                .iter()
                .flat_map(|(_, r)| &r.people)
                .map(|d| d.longest_idle)
                .max()
                .unwrap_or(0),
        );
    }
}
