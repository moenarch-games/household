//! Prints the state's hash of several homes after every half day: native and wasm have to print
//! the same, see `scripts/cross-build-hashes.sh`.

use household_sim::generate::{self, Home};
use household_sim::person::DAY;
use household_sim::{Catalogue, PlayerId, starter};

fn main() {
    let catalogue = Catalogue::own();
    let mut worlds = vec![
        ("first", starter::start(1, PlayerId(1), catalogue.clone())),
        ("street", starter::street(5, PlayerId(1), catalogue.clone())),
    ];
    for (name, seed, how) in [
        ("good", 2, Home::Good),
        ("bare", 3, Home::Bare),
        ("no-bed", 4, Home::NoBed),
    ] {
        worlds.push((name, generate::home(seed, how, catalogue.clone())));
    }
    for (name, mut world) in worlds {
        println!("{name} 0 {:016x}", world.hash());
        for half in 1..=14 {
            for _ in 0..DAY / 2 {
                world.step();
            }
            world.take_events();
            println!("{name} {half} {:016x}", world.hash());
        }
    }
}
