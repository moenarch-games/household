//! What the pointer points at.

use super::choices::Hit;
use crate::camera::on_plane;
use crate::models::{HALF, LOW, TALL};
use crate::stage::{Stage, Walls, is_cut, metres};
use household_sim::catalogue::{Posture, Stands};
use household_sim::grid::{Along, Edge, Spot};
use household_sim::home::LotId;
use household_sim::world::World;
use render_engine::glam::{Vec2, Vec3};

/// A side of a wall that is pointed at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Struck {
    pub edge: Edge,
    /// 0 for the side towards the edge's first tile.
    pub side: usize,
    pub at: Vec3,
}

/// How far a ray goes until it meets a box.
fn meets((from, way): (Vec3, Vec3), low: Vec3, high: Vec3) -> Option<f32> {
    let (a, b) = ((low - from) / way, (high - from) / way);
    let near = a.min(b).max_element();
    let far = a.max(b).min_element();
    (near <= far && far > 0.0).then_some(near.max(0.0))
}

/// The nearest wall a ray meets, as tall as it is shown.
pub fn wall(sim: &World, lot: LotId, ray: (Vec3, Vec3), walls: Walls, yaw: f32) -> Option<Struck> {
    let plan = sim.plan(lot);
    let meet = |&edge: &Edge| {
        let tall = if is_cut(plan, edge, walls, yaw) {
            LOW
        } else {
            TALL
        };
        let middle = metres(edge.middle());
        let half = match edge.along {
            Along::X => Vec3::new(0.5, 0.0, HALF),
            Along::Y => Vec3::new(HALF, 0.0, 0.5),
        };
        let far = meets(ray, middle - half, middle + half + Vec3::Y * tall)?;
        Some((far, edge, middle))
    };
    let nearest = sim
        .lot(lot)?
        .walls
        .keys()
        .filter_map(meet)
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let (far, edge, middle) = nearest?;
    let by = ray.0 - middle;
    let before = if edge.along == Along::X { by.z } else { by.x };
    Some(Struck {
        edge,
        side: usize::from(before > 0.0),
        at: ray.0 + ray.1 * far,
    })
}

/// Whatever is pointed at: people first, being small and on the move.
pub fn at(sim: &World, lot: LotId, stage: &Stage, ray: (Vec3, Vec3)) -> Option<Hit> {
    let home = sim.lot(lot)?;
    let catalogue = sim.catalogue();
    let mut best: Option<(f32, Hit)> = None;
    let mut offer = |far: Option<f32>, hit: Hit| {
        if let Some(far) = far
            && best.is_none_or(|(known, _)| far < known)
        {
            best = Some((far, hit));
        }
    };
    for (&id, person) in &sim.state.people {
        let at = stage.whereabouts(id).filter(|_| person.lot() == Some(lot));
        let Some(at) = at else {
            continue;
        };
        let errand = person.queue.first().and_then(|task| task.acting());
        let placed = errand.and_then(|errand| match errand.at {
            household_sim::task::Spotted::Place { object, place } => {
                home.place(catalogue, object, place)
            }
            _ => None,
        });
        let (half, tall) = match placed.map(|(_, _, posture, _)| posture) {
            Some(Posture::Lie) => (0.8, 0.9),
            Some(Posture::Sit) => (0.32, 1.35),
            _ => (0.3, 1.8),
        };
        let half = Vec3::new(half, 0.0, half);
        let far = meets(ray, at - half, at + half + Vec3::Y * tall);
        // A little nearer than the furniture they use.
        offer(far.map(|far| far - 0.6), Hit::Person(id));
    }
    for (id, object, kind) in home.furniture(catalogue) {
        let (w, d) = kind.covers(object.turn);
        let middle = metres(object.middle(kind));
        let half = Vec3::new(f32::from(w) / 4.0, 0.0, f32::from(d) / 4.0);
        let tall = kind.shape.height as f32 / 1000.0;
        let (low, high) = match kind.shape.stands {
            Stands::Rug => continue,
            Stands::Wall => (1.0, 2.1),
            _ => (0.0, tall),
        };
        let far = meets(
            ray,
            middle - half + Vec3::Y * low,
            middle + half + Vec3::Y * high,
        );
        offer(far, Hit::Object(id));
    }
    for (&id, thing) in &home.things {
        let Some(spot) = home.thing_spot(catalogue, thing) else {
            continue;
        };
        let height = match thing.at {
            household_sim::home::At::Slot { object, slot } => {
                let kind = home.object(catalogue, object).map(|(_, kind)| kind);
                kind.and_then(|k| k.shape.slots.get(usize::from(slot)))
                    .map_or(0, |slot| slot.1)
            }
            _ => 0,
        };
        let at = metres(spot) + Vec3::Y * height as f32 / 1000.0;
        let far = meets(
            ray,
            at - Vec3::new(0.16, 0.0, 0.16),
            at + Vec3::new(0.16, 0.25, 0.16),
        );
        offer(far.map(|far| far - 0.2), Hit::Thing(id));
    }
    best.map(|(_, hit)| hit).or_else(|| {
        let floor = on_plane(ray, 0.0)?;
        let spot = Spot::new((floor.x * 1000.0) as i32, (floor.y * 1000.0) as i32);
        (floor.min_element() >= 0.0 && home.has_cell(spot.cell())).then_some(Hit::Floor(spot))
    })
}

/// The point of the floor under the pointer.
pub fn floor(ray: (Vec3, Vec3)) -> Option<Vec2> {
    on_plane(ray, 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ray_meets_a_box() {
        let ray = (Vec3::new(0.0, 5.0, 0.0), Vec3::new(0.0, -1.0, 1e-6));
        assert_eq!(
            meets(ray, Vec3::splat(-1.0), Vec3::ONE).map(f32::round),
            Some(4.0)
        );
        assert_eq!(meets(ray, Vec3::splat(2.0), Vec3::splat(3.0)), None);
    }
}
