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
