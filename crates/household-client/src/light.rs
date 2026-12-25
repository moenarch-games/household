//! The light of the hour: the sun moves round the house and shines through its windows, the
//! evening is blue, and the lamps that are lit carry the night.

use crate::camera::{Camera, FOV_Y};
use crate::stage::metres;
use household_sim::home::LotId;
use household_sim::world::World as Sim;
use render_engine::glam::{Vec2, Vec3};
use render_engine::grading::ColorGrading;
use render_engine::scene::{
    Ambient, Camera as Lens, DayCycle, LightShadows, Moon, PointLight, Scene, ShadowFilter,
    ShadowMapSizes, Sun, SunShadows, Tonemapping,
};

/// Lamps that cast shadows, the nearest to what is looked at first.
const CASTING: usize = 6;
const CASTING_IN_A_BROWSER: usize = 3;

/// How much brighter lamps are shown than they are: eyes get used to the dark, a picture does not.
const EYES: f32 = 15.0;

/// What the hour looks like, by how high the sun stands.
struct Hour {
    /// The sine of the sun's height from which on it looks so.
    high: f32,
    ev100: f32,
    sun: f32,
    sun_colour: Vec3,
    ambient: f32,
    ambient_colour: Vec3,
    air: Vec3,
}

const HOURS: [Hour; 5] = [
    Hour {
        high: -0.30,
        ev100: 6.1,
        sun: 0.0,
        sun_colour: Vec3::new(1.0, 0.4, 0.2),
        ambient: 12.0,
        ambient_colour: Vec3::new(0.42, 0.55, 1.0),
        air: Vec3::new(0.012, 0.018, 0.045),
    },
    Hour {
        high: -0.08,
        ev100: 7.0,
        sun: 0.0,
        sun_colour: Vec3::new(1.0, 0.45, 0.24),
        ambient: 44.0,
        ambient_colour: Vec3::new(0.55, 0.62, 1.0),
        air: Vec3::new(0.07, 0.08, 0.17),
    },
    Hour {
        high: 0.04,
        ev100: 9.0,
        sun: 260.0,
        sun_colour: Vec3::new(1.0, 0.50, 0.26),
        ambient: 430.0,
        ambient_colour: Vec3::new(0.86, 0.74, 0.86),
        air: Vec3::new(0.42, 0.29, 0.27),
    },
    Hour {
        high: 0.25,
        ev100: 11.9,
        sun: 10_000.0,
        sun_colour: Vec3::new(1.0, 0.76, 0.50),
        ambient: 3_300.0,
        ambient_colour: Vec3::new(0.95, 0.90, 0.88),
        air: Vec3::new(0.46, 0.52, 0.56),
    },
    Hour {
        high: 0.80,
        ev100: 12.85,
        sun: 24_000.0,
        sun_colour: Vec3::new(1.0, 0.92, 0.78),
        ambient: 10_000.0,
        ambient_colour: Vec3::new(0.93, 0.95, 1.0),
        air: Vec3::new(0.44, 0.58, 0.66),
    },
];

/// Between two values as the eye goes: by their ratio.
fn ratio(a: f32, b: f32, share: f32) -> f32 {
    ((a + 0.01).ln() * (1.0 - share) + (b + 0.01).ln() * share).exp() - 0.01
}

fn at(high: f32) -> Hour {
    let next = HOURS
        .iter()
        .position(|hour| hour.high >= high)
        .unwrap_or(HOURS.len() - 1)
        .max(1);
    let (a, b) = (&HOURS[next - 1], &HOURS[next]);
    let share = ((high - a.high) / (b.high - a.high)).clamp(0.0, 1.0);
    Hour {
        high,
        ev100: a.ev100 + (b.ev100 - a.ev100) * share,
        sun: ratio(a.sun, b.sun, share).max(0.0),
        sun_colour: a.sun_colour.lerp(b.sun_colour, share),
        ambient: ratio(a.ambient, b.ambient, share),
        ambient_colour: a.ambient_colour.lerp(b.ambient_colour, share),
        air: a.air.lerp(b.air, share),
    }
}

/// A little warmer and fuller than the plain picture.
pub fn grading() -> ColorGrading {
    let mut grading = ColorGrading::default();
    grading.global.temperature = 0.02;
    for part in [
        &mut grading.shadows,
        &mut grading.midtones,
        &mut grading.highlights,
    ] {
        part.saturation = 1.08;
    }
    grading
}

/// The scene without what stands in it: camera, sun, moon and lamps at a time of the day
/// (minutes).
pub fn scene(
    sim: &Sim,
    lot: LotId,
    camera: &Camera,
    minute: f32,
    browser: bool,
    time: f32,
) -> Scene {
    let day = DayCycle {
        noon_elevation: 0.95,
        moon_lag_hours: 12.0,
    };
    // Up at six, down at half past seven.
    let hour = minute / 60.0;
    let hour = if (6.0..19.5).contains(&hour) {
        6.0 + (hour - 6.0) * 12.0 / 13.5
    } else {
        18.0 + (hour - 19.5).rem_euclid(24.0) * 12.0 / 10.5
    };
    let to_sun = day.to_sun(hour);
    let light = at(to_sun.y);
    let far = camera.distance();
    let mut lamps = lamps(sim, lot);
    let focus = camera.target();
    lamps.sort_by(|a, b| {
        a.position
            .distance(focus)
            .total_cmp(&b.position.distance(focus))
    });
    let casting = if browser {
        CASTING_IN_A_BROWSER
    } else {
        CASTING
    };
    for lamp in lamps.iter_mut().take(casting) {
        lamp.shadows = Some(LightShadows::POINT.soft());
    }
    let to_moon = Vec3::new(-0.35, 0.8, 0.45).normalize();
    Scene {
        camera: Lens {
            eye: camera.eye(),
            target: camera.target(),
            fov_y: FOV_Y,
            near: 0.3,
            ev100: light.ev100,
            shadow_filter: ShadowFilter::Gaussian,
            tonemapping: Tonemapping::TonyMcMapface,
        },
        clear_color: light.air,
        sun: (light.sun > 1.0).then(|| Sun {
            direction: -to_sun.with_y(to_sun.y.max(0.09)).normalize(),
            color: light.sun_colour,
            illuminance: light.sun,
            shadows: Some(SunShadows {
                num_cascades: 2,
                first_cascade_far_bound: far * 1.12,
                max_distance: far * 1.9,
                ..SunShadows::default()
            }),
        }),
        moon: (light.high < 0.0).then(|| Moon {
            direction: -to_moon,
            color: Vec3::new(0.55, 0.68, 1.0),
            illuminance: 9.0 * (-light.high / 0.3).min(1.0),
        }),
        sky: None,
        point_lights: lamps,
        spot_lights: Vec::new(),
        shadow_maps: ShadowMapSizes {
            directional: 2048,
            point: if browser { 512 } else { 1024 },
        },
        ambient: Ambient {
            color: light.ambient_colour,
            brightness: light.ambient,
        },
        environment: None,
        fog: None,
        overlay: Vec::new(),
        time,
    }
}

/// The lamps that burn, none of them casting yet.
fn lamps(sim: &Sim, lot: LotId) -> Vec<PointLight> {
    let Some(home) = sim.lot(lot) else {
        return Vec::new();
    };
    let furniture = home.furniture(sim.catalogue());
    let lit = furniture
        .filter(|(id, ..)| sim.is_lit(lot, *id))
        .filter_map(|(_, object, kind)| {
            let lamp = kind.shape.lamp.as_ref()?;
            let (x, up, y) = lamp.at;
            let at = metres(object.point(kind, (x, y))) + Vec3::Y * up as f32 / 1000.0;
            let (r, g, b) = lamp.tint;
            Some(PointLight {
                position: at,
                color: Vec3::new(r as f32, g as f32, b as f32) / 1000.0,
                intensity: lamp.bright as f32 * EYES,
                range: 11.0,
                radius: 0.09,
                shadows: None,
            })
        });
    let mut all: Vec<PointLight> = lit.collect();
    if sim.is_dark() {
        // The street's own.
        let (w, d) = (f32::from(home.size.0), f32::from(home.size.1));
        all.extend([-6.0, w + 2.0].map(|x| {
            let at = Vec2::new(x, d + 0.5);
            PointLight {
                position: Vec3::new(at.x, 3.3, at.y),
                color: Vec3::new(1.0, 0.72, 0.42),
                intensity: 1400.0 * EYES,
                range: 14.0,
                radius: 0.1,
                shadows: None,
            }
        }));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_light_follows_the_sun() {
        assert!(at(0.9).sun > 20_000.0 && at(-0.5).sun < 1.0);
        let mut last = 0.0;
        for i in -10..20_i8 {
            let light = at(f32::from(i) / 20.0);
            assert!(light.ambient >= last && light.ev100.is_finite());
            last = light.ambient;
        }
    }
}
