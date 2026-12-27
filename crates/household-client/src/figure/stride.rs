//! Measure one cycle on the actual skin. Poses are in metres with +Z forward.
use render_engine::glam::Vec3;
use render_engine_animation::{Clip, Skeleton};

pub(super) fn measure(skeleton: &Skeleton, clip: &Clip) -> Option<f32> {
    let joints = [skeleton.joint("ball_l")?, skeleton.joint("ball_r")?];
    let bind = joints.map(|i| skeleton.joints()[i].inverse_bind.inverse());
    let mut pose = skeleton.rest_pose();
    let mut palette = Vec::new();
    let mut speeds = Vec::new();
    let mut previous: Option<[Vec3; 2]> = None;
    const SAMPLES: usize = 60;
    for i in 0..=SAMPLES {
        clip.sample(clip.duration() * i as f32 / SAMPLES as f32, &mut pose)
            .ok()?;
        skeleton.palette_into(&pose, &mut palette);
        let points = [0, 1].map(|j| (palette[joints[j]] * bind[j]).w_axis.truncate());
        if let Some(last) = previous {
            // Whichever forefoot is lower supplies the ground speed in metres per cycle.
            let side = usize::from(points[0].y > points[1].y);
            let distance = (last[side].z - points[side].z) * SAMPLES as f32;
            if distance > 0.0 && distance.is_finite() {
                speeds.push(distance);
            }
        }
        previous = Some(points);
    }
    if speeds.len() < SAMPLES / 3 {
        return None;
    }
    speeds.sort_by(f32::total_cmp);
    Some(speeds[speeds.len() / 2])
}

pub(super) fn advance(phase: f32, from: Vec3, to: Vec3, stride: f32) -> f32 {
    let delta = to - from;
    if delta.length() > 3.0 {
        return 0.0;
    }
    (phase + delta.x.hypot(delta.z) / stride).rem_euclid(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_ground_travel_advances_the_walk() {
        let start = Vec3::new(1.0, 0.0, 2.0);
        let phase = advance(0.0, start, start + Vec3::X * 0.4, 1.6);
        assert!((phase - 0.25).abs() < f32::EPSILON);
        assert_eq!(advance(phase, start, start, 1.6), phase);
        assert_eq!(advance(phase, start, start + Vec3::Y, 1.6), phase);
        assert!((advance(phase, start, start - Vec3::Z * 0.4, 1.6) - 0.5).abs() < f32::EPSILON);
        assert_eq!(advance(phase, start, start + Vec3::Z * 9.0, 1.6), 0.0);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    #[ignore = "requires scripts/fetch-kit.sh"]
    fn both_fitted_walks_and_their_carry_variants() {
        let kit = crate::release::read(render_engine_kits::texture::Encoding::Rgba8).unwrap();
        assert!(kit.clips.len() >= 2);
        for (name, clips) in &kit.clips {
            let skin = kit.pieces[&format!("{name}.skin")]
                .skeleton
                .as_ref()
                .unwrap();
            for label in ["walk", "walk-carry"] {
                let clip = super::super::find(clips, label).unwrap();
                let stride = measure(skin, clip).unwrap();
                eprintln!("{name} {label} {stride} m");
                assert!((0.3..3.0).contains(&stride));
                let mut pose = skin.rest_pose();
                for hz in [30, 60, 120, 144] {
                    let mut phase = 0.0;
                    let mut last = Vec3::ZERO;
                    for i in 1..=hz {
                        let at = Vec3::Z * stride * 0.75 * (i as f32 / hz as f32);
                        phase = advance(phase, last, at, stride);
                        last = at;
                    }
                    assert!((phase - 0.75).abs() < 0.00001);
                    clip.sample(phase * clip.duration(), &mut pose).unwrap();
                    assert!(skin.palette(&pose).iter().all(|m| m.is_finite()));
                }
            }
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod comparison {
    use super::super::{Figure, Movement, Pose, Posture, find};
    use super::*;
    use household_sim::{catalogue::Catalogue, starter};

    #[test]
    #[ignore = "requires scripts/fetch-kit.sh"]
    fn stop_turn_and_resume_on_the_street_skins() {
        let sim = starter::street(1, crate::game::ME, Catalogue::own());
        let kit = crate::release::read(render_engine_kits::texture::Encoding::Rgba8).unwrap();
        let mut results = Vec::new();
        for (body, clips) in &kit.clips {
            let skin = kit.pieces[&format!("{body}.skin")]
                .skeleton
                .as_ref()
                .unwrap();
            let look = sim
                .state
                .people
                .values()
                .map(|p| &p.look)
                .find(|l| l.body.as_str().replace("body.", "person.") == *body)
                .unwrap();
            let stride = measure(skin, find(clips, "walk").unwrap()).unwrap();
            let balls = ["ball_l", "ball_r"].map(|name| skin.joint(name).unwrap());
            let bind = balls.map(|i| skin.joints()[i].inverse_bind.inverse());
            let initial = Pose {
                at: Vec3::ZERO,
                yaw: 0.0,
                movement: Movement::Stand,
                posture: Posture::Stand,
                height: 0.0,
                prop: None,
            };
            let mut figure = Figure {
                look: look.clone(),
                skin: None,
                parts: Vec::new(),
                body: body.clone(),
                held: None,
                shown: initial,
                time: 0.0,
                stride: Some(stride),
                phase: 0.0,
                pose: Vec::new(),
                from: Vec::new(),
                fade: 0.0,
                palette: Vec::new(),
            };
            let mut rows = Vec::new();
            let mut distance = 0.0;
            let mut sides = [0; 2];
            // One metre per second, then a right turn, a full stop, an
            // about-face and a blocked request followed by a clear path.
            for tick in 0..=420 {
                let t = tick as f32 / 60.0;
                let x = (t - 3.0).clamp(0.0, 1.0) - (t - 5.0).clamp(0.0, 1.0);
                let z = (t - 1.0).clamp(0.0, 2.0);
                let yaw = match tick {
                    0..=179 => 0.0,
                    180..=269 => std::f32::consts::FRAC_PI_2,
                    _ => -std::f32::consts::FRAC_PI_2,
                };
                let walking = matches!(tick,60..=239|300..=359);
                let target = Pose {
                    at: Vec3::new(x, 0.0, z),
                    yaw,
                    movement: if walking {
                        Movement::Walk
                    } else {
                        Movement::Stand
                    },
                    ..initial
                };
                let before = figure.shown;
                let control = before.approach(target, 1. / 60., 1., None, &mut 0.);
                figure.advance(target, 1. / 60., 1.);
                figure.sample(skin, clips);
                assert_eq!(figure.shown, control);
                assert!(figure.at().distance(target.at) < 0.00001);
                distance += figure.at().distance(before.at);
                assert!((figure.phase - (distance / stride).fract()).abs() < 0.00001);
                let points = [0, 1].map(|i| (figure.palette[balls[i]] * bind[i]).w_axis.truncate());
                let lower = usize::from(points[0].y > points[1].y);
                let support = if walking && figure.fade == 0.0 {
                    sides[lower] += 1;
                    Some(["l", "r"][lower])
                } else {
                    None
                };
                rows.push(serde_json::json!([
                    tick,
                    x,
                    z,
                    distance,
                    figure.shown.yaw,
                    figure.phase,
                    support
                ]));
            }
            assert!(sides.iter().all(|n| *n > 30));
            assert!((distance - 4.0).abs() < 0.0001);
            assert_eq!(rows[360][5], rows[420][5]);
            results.push(serde_json::json!({"body":body,"stride":stride,"frames":rows}));
        }
        assert!(results.len() >= 2);
        if let Some(path) = std::env::var_os("HOUSEHOLD_MOTION_REPORT") {
            std::fs::write(path, serde_json::to_vec(&results).unwrap()).unwrap();
        }
    }
}
