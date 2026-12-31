//! What people made passes from one home to another: given, lent or sold, by whoever is together
//! there. It keeps its maker's name wherever it hangs.

use crate::catalogue::Stands;
use crate::generate::has_wall_behind;
use crate::grid::{Cell, Spot, Turn};
use crate::home::{HouseholdId, LotId, Object, ObjectId};
use crate::person::{DAY, Deed, HELPS, Moment, PersonId};
use crate::plan::Plan;
use crate::street::ENOUGH;
use crate::survey::troubles;
use crate::wish::{GOOD, Wish};
use crate::world::{Event, Refusal, World};
use serde::{Deserialize, Serialize};

/// On what terms something changes hands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Terms {
    Give,
    /// It comes back after [`LENT`] days, or when it is asked for.
    Lend,
    Sell,
}

impl Terms {
    pub const ALL: [Self; 3] = [Self::Give, Self::Lend, Self::Sell];
}

/// Something that hangs here and belongs elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Loan {
    pub from: HouseholdId,
    pub until: u64,
}

/// Something another household would let this one have. Its player answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offered {
    pub object: ObjectId,
    pub from: HouseholdId,
    pub terms: Terms,
    /// For a sale.
    pub price: i32,
    pub until: u64,
}

/// Days until something lent comes back.
pub const LENT: u64 = 14;
/// Offers that wait for an answer at a time.
pub const OFFERS: usize = 4;
/// From this taste on somebody hangs a thing up, and from that on they pay for it.
const TAKES: i32 = 35;
const BUYS: i32 = 55;

impl World {
    /// The lot something stands on.
    #[must_use]
    pub fn lot_of(&self, object: ObjectId) -> Option<LotId> {
        let mut lots = self.state.lots.iter();
        lots.find(|(_, lot)| lot.objects.contains_key(&object))
            .map(|(&id, _)| id)
    }

    /// Two of two households who are together at the home of one of them.
    #[must_use]
    pub fn together(&self, one: HouseholdId, other: HouseholdId) -> Option<(PersonId, PersonId)> {
        let at = |guests: HouseholdId, hosts: HouseholdId| {
            self.members(guests)
                .find_map(|(id, p)| Some((id, p.visit.filter(|visit| visit.host == hosts)?.with)))
        };
        at(one, other).or_else(|| at(other, one).map(|(a, b)| (b, a)))
    }

    /// How much a household would like to have something made elsewhere: the better the more, and
    /// the less, the more of it hangs there already, above all from the same hand.
    #[must_use]
    pub fn taste(&self, household: HouseholdId, object: &Object) -> Option<i32> {
        let made = object.made.as_ref()?;
        let lot = self.lot(self.home_of(household)?)?;
        let there = lot.objects.values().filter_map(|o| o.made.as_ref());
        let less: i32 = there.map(|m| if m.by == made.by { 14 } else { 6 }).sum();
        Some(i32::from(made.quality) - less)
    }

    /// What a household would pay for it. One that likes it pays more than the street, and so does
    /// one that owes the maker's household something.
    pub fn price_for(&self, household: HouseholdId, object: &Object) -> Result<i32, Refusal> {
        let taste = self.taste(household, object).ok_or(Refusal::NotPossible)?;
        // Whoever has eaten at somebody's table does not say no to them as easily.
        let maker = object.made.as_ref().and_then(|made| self.person(made.by));
        let owes = maker.map_or(0, |maker| self.owes(household, maker.household).max(0));
        let taste = taste + 2 * owes.min(ENOUGH);
        if taste < BUYS {
            return Err(Refusal::NotWanted);
        }
        Ok(object.paid * (105 + taste - BUYS) / 100)
    }

    /// Whether something is on loan from one household at another's. It is one thing at a time, so
    /// that it is a choice which.
    fn has_lent(&self, from: HouseholdId, to: HouseholdId) -> bool {
        let there = self.home_of(to).and_then(|lot| self.lot(lot));
        there.is_some_and(|lot| {
            let mut all = lot.objects.values().filter_map(|object| object.loan);
            all.any(|loan| loan.from == from)
        })
    }

    /// Whether a household would take something of another's on these terms, and for how much.
    pub fn would_take(
        &self,
        household: HouseholdId,
        from: HouseholdId,
        object: &Object,
        terms: Terms,
    ) -> Result<i32, Refusal> {
        let home = self
            .state
            .households
            .get(&household)
            .ok_or(Refusal::Unknown)?;
        match terms {
            Terms::Lend if self.has_lent(from, household) => Err(Refusal::TooMany),
            Terms::Give | Terms::Lend => {
                let taste = self.taste(household, object).ok_or(Refusal::NotPossible)?;
                (taste >= TAKES).then_some(0).ok_or(Refusal::NotWanted)
            }
            Terms::Sell => {
                let price = self.price_for(household, object)?;
                let spare = home.money - home.owed - self.weekly_bills(household) / 2;
                (price <= spare).then_some(price).ok_or(Refusal::TooDear)
            }
        }
    }

    /// Lets another household have something made at home, while somebody of both is together.
    pub(crate) fn hand(
        &mut self,
        from: HouseholdId,
        object: ObjectId,
        to: HouseholdId,
        terms: Terms,
    ) -> Result<(), Refusal> {
        let lot = self.lot_of(object).ok_or(Refusal::Unknown)?;
        if self.home_of(from) != Some(lot) {
            return Err(Refusal::NotYours);
        }
        let it = self.lot(lot).and_then(|lot| lot.objects.get(&object));
        let it = it.ok_or(Refusal::Unknown)?;
        if to == from || it.made.is_none() || it.loan.is_some() {
            return Err(Refusal::NotPossible);
        }
        self.together(from, to).ok_or(Refusal::NobodyThere)?;
        if terms == Terms::Lend && self.has_lent(from, to) {
            return Err(Refusal::TooMany);
        }
        if self.is_played(to) {
            // What hangs in a home is for those to say who look after it.
            let price = match terms {
                Terms::Sell => self.price_for(to, it).unwrap_or(it.paid),
                _ => 0,
            };
            let until = self.state.step + DAY;
            let home = self.state.households.get_mut(&to).ok_or(Refusal::Unknown)?;
            home.offers.retain(|offer| offer.object != object);
            if home.offers.len() >= OFFERS {
                return Err(Refusal::TooMany);
            }
            home.offers.push(Offered {
                object,
                from,
                terms,
                price,
                until,
            });
            self.tell(Event::Offered { to, from, terms });
            return Ok(());
        }
        let price = self.would_take(to, from, it, terms)?;
        self.carry_over(object, from, to, terms, price)
    }

    /// A player's answer to what was offered to their household.
    pub(crate) fn answer(
        &mut self,
        to: HouseholdId,
        object: ObjectId,
        takes: bool,
    ) -> Result<(), Refusal> {
        let home = self.state.households.get(&to).ok_or(Refusal::Unknown)?;
        let offer = home.offers.iter().find(|offer| offer.object == object);
        let offer = *offer.ok_or(Refusal::Unknown)?;
        if takes {
            // It may have been sold to somebody else meanwhile.
            if self.home_of(offer.from) != self.lot_of(object) {
                return Err(Refusal::Unknown);
            }
            if home.money < offer.price {
                return Err(Refusal::TooDear);
            }
            self.carry_over(object, offer.from, to, offer.terms, offer.price)?;
        } else if offer.terms != Terms::Sell {
            let ours: Vec<PersonId> = self.members(to).map(|(id, _)| id).collect();
            let maker = (self.lot_of(object).and_then(|lot| self.lot(lot)))
                .and_then(|lot| lot.objects.get(&object)?.made.as_ref().map(|made| made.by));
            let maker = maker.and_then(|maker| self.state.people.get_mut(&maker));
            if let (Some(maker), Some(&who)) = (maker, ours.first()) {
                maker.remember(who, -2, Deed::TurnedAway);
            }
        }
        if let Some(home) = self.state.households.get_mut(&to) {
            home.offers.retain(|offer| offer.object != object);
        }
        Ok(())
    }

    /// Takes something from one home and puts it up in another.
    fn carry_over(
        &mut self,
        object: ObjectId,
        from: HouseholdId,
        to: HouseholdId,
        terms: Terms,
        price: i32,
    ) -> Result<(), Refusal> {
        let there = self.home_of(to).ok_or(Refusal::Unknown)?;
        let meet = self.together(from, to);
        let until = self.state.step + LENT * DAY;
        let loan = (terms == Terms::Lend).then_some(Loan { from, until });
        let it = self.move_over(object, there, loan)?;
        let Some(made) = it.made else { return Ok(()) };
        let quality = i32::from(made.quality);
        let now = self.state.step;
        let (by, deed) = match terms {
            Terms::Give => (2 + quality / 20, Deed::GaveSomething),
            Terms::Lend => (1, Deed::LentSomething),
            // It is paid for, but not what one does among friends.
            Terms::Sell => (-3, Deed::WantedMoney),
        };
        // A gift is the maker's, or else that of whoever hands it over.
        let giver = if self.person(made.by).is_some_and(|p| p.household == from) {
            Some(made.by)
        } else {
            meet.map(|(giver, _)| giver)
        };
        if let Some(giver) = giver {
            for person in self.state.people.values_mut() {
                if person.household == to {
                    person.remember(giver, by, deed);
                    if terms == Terms::Give {
                        person.hail(giver, now);
                    }
                }
            }
            match terms {
                Terms::Give => self.favour(to, from, 2 + quality / 25),
                Terms::Lend => self.favour(to, from, 1),
                Terms::Sell => {}
            }
        }
        if let Some(maker) = self.state.people.get_mut(&made.by) {
            maker.feel(Moment::Valued, None, now);
        }
        if terms == Terms::Sell {
            self.spend(to, price);
            let ours = self.person(made.by).is_some_and(|p| p.household == from);
            self.earn(from, ours.then_some(made.by), price, true);
        }
        self.tell(Event::Handed {
            from,
            to,
            maker: made.name,
            terms,
            price,
        });
        Ok(())
    }

    /// Puts something from one lot up on another, with the picture it shows. If there is no room
    /// it stays where it is.
    fn move_over(
        &mut self,
        id: ObjectId,
        to: LotId,
        loan: Option<Loan>,
    ) -> Result<Object, Refusal> {
        let from = self.lot_of(id).ok_or(Refusal::Unknown)?;
        let mut object = (self.lot(from))
            .and_then(|lot| lot.objects.get(&id))
            .cloned()
            .ok_or(Refusal::Unknown)?;
        let near = self.lot(to).map(|lot| {
            let house = lot.house();
            house.map_or(lot.gate.middle(), |(a, b)| {
                Spot::new((a.x + b.x) / 2, (a.y + b.y) / 2)
            })
        });
        let (cell, turn) = self
            .place_for(to, near.unwrap_or_default(), &object)
            .ok_or(Refusal::NoRoom)?;
        (object.cell, object.turn, object.loan) = (cell, turn, loan);
        let picture = object.picture.and_then(|picture| {
            let owner = self.lot(from)?.owner?;
            let home = self.state.households.get(&owner)?;
            let own = home.pictures.get(&picture);
            own.or_else(|| home.shown.get(&picture)).cloned()
        });
        if let Some(lot) = self.state.lots.get_mut(&from) {
            lot.objects.remove(&id);
        }
        if let Some(lot) = self.state.lots.get_mut(&to) {
            lot.objects.insert(id, object.clone());
            if let (Some(owner), Some(picture)) = (lot.owner, picture)
                && let Some(home) = self.state.households.get_mut(&owner)
                && !home.pictures.contains_key(&picture.id)
            {
                home.shown.insert(picture.id, picture);
            }
        }
        for lot in [from, to] {
            self.survey_again(lot);
            self.forget_pictures(lot);
            self.disturb(lot, Some(id));
        }
        Ok(object)
    }

    /// A picture from elsewhere is kept only as long as something here shows it.
    pub(crate) fn forget_pictures(&mut self, lot: LotId) {
        let Some(lot) = self.state.lots.get(&lot) else {
            return;
        };
        if let Some(home) = lot.owner.and_then(|id| self.state.households.get_mut(&id)) {
            let shows = |id| {
                lot.objects
                    .values()
                    .any(|object| object.picture == Some(id))
            };
            home.shown.retain(|&id, _| shows(id));
        }
    }

    /// Where something made at home could be: hung on a wall, or stood where it bars nothing.
    pub(crate) fn place_for(
        &self,
        home: LotId,
        near: Spot,
        object: &Object,
    ) -> Option<(Cell, Turn)> {
        match self.catalogue().kind_of(&object.kind)?.shape.stands {
            Stands::Wall => self.wall_for(home, near, object),
            Stands::Floor => self.floor_for(home, near, object),
            _ => None,
        }
    }

    /// The free floor indoors nearest to a spot, in the same room if it can be and rather at a
    /// wall, from where everything can still be reached.
    fn floor_for(&self, home: LotId, near: Spot, object: &Object) -> Option<(Cell, Turn)> {
        /// Places that are looked at closely: each means working out all ways anew.
        const LOOKS: usize = 40;
        let kind = self.catalogue().kind_of(&object.kind)?;
        let (lot, plan) = (self.lot(home)?, self.plan(home));
        let room = plan.room(near);
        let indoors = lot.tiles().filter(|&tile| plan.is_indoors(tile));
        let cells = indoors.flat_map(|tile| {
            let corner = Cell::new(tile.x * 2, tile.y * 2);
            [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(x, y)| corner.offset(x, y))
        });
        let mut there = object.clone();
        let mut spots: Vec<(bool, bool, i32, Cell, u8, Turn)> = Vec::new();
        for (cell, turn) in cells.flat_map(|cell| Turn::ALL.map(|turn| (cell, turn))) {
            (there.cell, there.turn) = (cell, turn);
            if there.cells(kind).any(|cell| cell == near.cell())
                || crate::build::fits(lot, self.catalogue(), &there, kind).is_err()
            {
                continue;
            }
            let away = room != plan.room_at(cell.tile());
            let free = !has_wall_behind(self, home, &object.kind, cell, turn);
            let far = cell.middle().distance(near);
            spots.push((away, free, far, cell, turn.quarters(), turn));
        }
        spots
            .sort_by_key(|&(away, free, far, cell, quarters, _)| (away, free, far, cell, quarters));
        let before = self.troubles(home);
        spots
            .into_iter()
            .take(LOOKS)
            .find_map(|(.., cell, _, turn)| {
                (there.cell, there.turn) = (cell, turn);
                let mut lot = lot.clone();
                lot.objects.insert(ObjectId(self.state.next), there.clone());
                let after = troubles(self, home, &lot, &Plan::new(&lot, self.catalogue()));
                let good = after.iter().all(|trouble| before.contains(trouble));
                good.then_some((cell, turn))
            })
    }

    /// The free stretch of wall nearest to a spot where something fits, in the same room if it
    /// can be, and rather where one sees it, looking into the house from its open corner.
    fn wall_for(&self, home: LotId, near: Spot, object: &Object) -> Option<(Cell, Turn)> {
        let kind = self.catalogue().kind_of(&object.kind)?;
        let lot = self.lot(home)?;
        let plan = self.plan(home);
        let room = plan.room(near);
        let indoors = lot.tiles().filter(|&tile| plan.is_indoors(tile));
        let cells = indoors.flat_map(|tile| {
            let corner = Cell::new(tile.x * 2, tile.y * 2);
            [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(x, y)| corner.offset(x, y))
        });
        let mut spots: Vec<(bool, bool, i32, Cell, Turn)> = cells
            .flat_map(|cell| Turn::ALL.map(|turn| (cell, turn)))
            .map(|(cell, turn)| {
                let away = room != plan.room_at(cell.tile());
                let hidden = turn == Turn::EAST || turn == Turn::NORTH;
                (away, hidden, cell.middle().distance(near), cell, turn)
            })
            .collect();
        spots.sort_by_key(|&(away, hidden, far, cell, turn)| {
            (away, hidden, far, cell, turn.quarters())
        });
        let mut there = object.clone();
        spots.into_iter().find_map(|(.., cell, turn)| {
            (there.cell, there.turn) = (cell, turn);
            let good = crate::build::fits(lot, self.catalogue(), &there, kind).is_ok();
            good.then_some((cell, turn))
        })
    }

    /// Something lent is asked back.
    pub(crate) fn call_back(
        &mut self,
        household: HouseholdId,
        object: ObjectId,
    ) -> Result<(), Refusal> {
        let lot = self.lot_of(object).ok_or(Refusal::Unknown)?;
        let it = self.lot(lot).and_then(|lot| lot.objects.get(&object));
        let loan = it.and_then(|it| it.loan).ok_or(Refusal::NotPossible)?;
        if loan.from != household {
            return Err(Refusal::NotYours);
        }
        let home = self.home_of(household).ok_or(Refusal::Unknown)?;
        self.move_over(object, home, None)?;
        self.tell(Event::BroughtBack { to: household });
        Ok(())
    }

    /// What was lent goes back when its time is over, and offers nobody answered lapse.
    pub(crate) fn hour_of_things(&mut self) {
        let now = self.state.step;
        let lots = self.state.lots.values();
        let due: Vec<(ObjectId, HouseholdId)> = lots
            .flat_map(|lot| &lot.objects)
            .filter_map(|(&id, object)| {
                let loan = object.loan.filter(|loan| loan.until <= now)?;
                Some((id, loan.from))
            })
            .collect();
        for (object, from) in due {
            // Without a free wall at home it stays another day.
            let _ = self.call_back(from, object);
        }
        for home in self.state.households.values_mut() {
            home.offers.retain(|offer| offer.until > now);
        }
        self.offer_by_themselves();
    }

    /// Households nobody plays give, lend and sell what they made to whom they are with.
    fn offer_by_themselves(&mut self) {
        let mut pairs: Vec<(HouseholdId, HouseholdId, PersonId, PersonId)> = Vec::new();
        for (&id, person) in &self.state.people {
            let Some(visit) = person.visit else { continue };
            pairs.push((person.household, visit.host, id, visit.with));
            pairs.push((visit.host, person.household, visit.with, id));
        }
        pairs.dedup();
        for (from, to, giver, taker) in pairs {
            if self.is_played(from) || !self.state.chance.percent(30) {
                continue;
            }
            let Some((object, terms)) = self.would_part_with(from, to, giver, taker) else {
                continue;
            };
            let waits = self.state.households.get(&to);
            if waits.is_some_and(|home| home.offers.is_empty()) {
                let _ = self.hand(from, object, to, terms);
            }
        }
    }

    /// What a household would let another have by itself, and how.
    fn would_part_with(
        &self,
        from: HouseholdId,
        to: HouseholdId,
        giver: PersonId,
        taker: PersonId,
    ) -> Option<(ObjectId, Terms)> {
        let lot = self.lot(self.home_of(from)?)?;
        let wishes = |id: PersonId, what: Wish| {
            let wish = self.person(id).and_then(|p| p.wish);
            wish.is_some_and(|wished| wished.what == what)
        };
        let mut spare: Vec<(i16, ObjectId)> = (lot.objects.iter())
            .filter_map(|(&id, object)| {
                let made = object.made.as_ref().filter(|_| object.loan.is_none())?;
                // Whoever wants a wall of their own pictures keeps them.
                (!wishes(made.by, Wish::Show)).then_some((made.quality, id))
            })
            .collect();
        spare.sort_by_key(|&(quality, id)| (std::cmp::Reverse(quality), id));
        let (_, object) = *spare.first()?;
        let it = &lot.objects[&object];
        let made = it.made.as_ref()?;
        let liking = self.person(giver)?.liking(taker);
        let abroad = wishes(made.by, Wish::Hung) && made.quality >= GOOD;
        let sells = self.would_take(to, from, it, Terms::Sell).is_ok();
        let takes = self.would_take(to, from, it, Terms::Give).is_ok();
        let terms = if self.owes(from, to) >= 4 && takes {
            Terms::Give
        } else if sells {
            Terms::Sell
        } else if takes && (abroad || liking >= 2 * HELPS) {
            Terms::Give
        } else if takes && liking >= HELPS {
            Terms::Lend
        } else {
            return None;
        };
        Some((object, terms))
    }

    /// How many good pieces of somebody's hang in other homes.
    #[must_use]
    pub fn hung_elsewhere(&self, id: PersonId, household: HouseholdId) -> i32 {
        let lots = self.state.lots.values();
        let others = lots.filter(|lot| lot.owner != Some(household));
        others
            .flat_map(|lot| lot.objects.values())
            .filter_map(|object| object.made.as_ref())
            .filter(|made| made.by == id && made.quality >= GOOD)
            .count() as i32
    }
}
