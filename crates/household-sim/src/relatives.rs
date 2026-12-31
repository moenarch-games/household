//! Relatives who live apart. They want some time for each other once a week, wherever that is: a
//! good talk, a dinner at one table, a game or a lesson. To be in the same house is not enough.
//! Whoever has had none for longer is missed, and thought less of for it; to have some again after
//! a while does both good. There is no score of its own for it: it is in what they think of each
//! other, and with that in how far they belong.

use crate::person::{Deed, Moment, Person, PersonId};
use crate::world::{Event, World};

/// Days after which it is good to have time for each other again, and they look for a way.
pub const A_WHILE: u32 = 4;
/// Days for which it does no harm to have had none.
pub const A_WEEK: u32 = 7;

impl World {
    /// Days since somebody has last had time for a relative who lives elsewhere; nothing for
    /// anybody else.
    #[must_use]
    pub fn apart(&self, person: &Person, other: PersonId) -> Option<u32> {
        let last = person.in_touch.get(&other)?;
        Some((self.day() as u32).saturating_sub(*last))
    }

    /// Whether somebody would like to have time for a relative again: they have not for a while.
    #[must_use]
    pub fn longs_for(&self, person: &Person, other: PersonId) -> bool {
        person.holds_dear(other) && self.apart(person, other) >= Some(A_WHILE)
    }

    /// Whom somebody is related to and does not live with, looked at once an hour. Whoever has
    /// only just moved out was in touch today.
    pub(crate) fn count_relatives(&self, person: &mut Person) {
        let today = self.day() as u32;
        let lives_apart = |other: &PersonId| {
            let other = self.state.people.get(other);
            other.is_some_and(|other| other.household != person.household)
        };
        let apart: Vec<PersonId> = person.kin.keys().copied().filter(lives_apart).collect();
        person.in_touch.retain(|other, _| apart.contains(other));
        for other in apart {
            person.in_touch.entry(other).or_insert(today);
        }
    }

    /// A night goes by without those relatives who live elsewhere.
    pub(crate) fn miss_relatives(&mut self, id: PersonId, person: &mut Person) {
        let apart: Vec<(u32, PersonId)> = (person.in_touch.keys())
            .filter(|&&other| person.holds_dear(other))
            .filter_map(|&other| Some((self.apart(person, other)?, other)))
            .collect();
        for &(days, other) in &apart {
            if days == A_WEEK {
                // They hear of it while there is a day left.
                self.tell(Event::OutOfTouch { by: id, other });
            } else if days > A_WEEK {
                person.mind(other, -1, Deed::NoTime);
            }
        }
        if let Some(&(days, other)) = apart.iter().max()
            && days > A_WEEK
        {
            person.feel(Moment::Missing, Some(other), self.state.step);
        }
    }
}

impl Person {
    /// They have had time for somebody. Among relatives who live apart that counts.
    pub(crate) fn had_time_for(&mut self, other: PersonId, day: u64, now: u64) {
        let today = day as u32;
        let Some(last) = self.in_touch.get_mut(&other) else {
            return;
        };
        let days = today.saturating_sub(*last);
        *last = today;
        if days >= A_WHILE {
            let missed = |what, with| what == Moment::Missing && with == Some(other);
            self.felt.retain(|felt| !missed(felt.what, felt.with));
            self.feel(Moment::SeenAgain, Some(other), now);
            self.remember(other, 3, Deed::KeptInTouch);
        }
    }
}
