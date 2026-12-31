//! Household's simulation: homes, the people who live in them, and what they do all day. It draws
//! nothing, reads no input and no clock, and computes in whole numbers only, so that every machine
//! comes to the same result.

// The one place that may compute with fractions is the reader of a kit's metres, in `catalogue`.
#![deny(clippy::float_arithmetic)]

pub mod build;
pub mod catalogue;
pub mod chance;
mod choose;
pub mod circle;
mod errand;
pub mod evening;
pub mod family;
pub mod feast;
mod furnish;
pub mod generate;
pub mod grid;
pub mod grow;
pub mod home;
mod live;
pub mod music;
pub mod pass;
pub mod person;
pub mod picture;
pub mod plan;
pub mod provide;
pub mod purse;
pub mod relatives;
pub mod room;
pub mod save;
pub mod starter;
pub mod street;
pub mod survey;
pub mod task;
pub mod watch;
pub mod wish;
pub mod work;
pub mod world;

pub use build::Build;
pub use catalogue::Catalogue;
pub use choose::until_hour;
pub use home::{Lot, LotId, ObjectId};
pub use person::{Person, PersonId};
pub use survey::Trouble;
pub use world::{Command, Event, PlayerId, Refusal, Speed, State, World};
