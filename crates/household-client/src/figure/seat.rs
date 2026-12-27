//! Preserve the reference soles while the pelvis follows a different seat height.
use render_engine::glam::{Mat4, Quat, Vec3};
use render_engine_animation::{Skeleton, Transform};

// Work in the figure frame. Match both the ankle position and foot orientation
// of the unshifted clip, so toe roll and each body's heel clearance survive.
pub(super) fn fit(skin: &Skeleton, pose: &mut [Transform], palette: &mut Vec<Mat4>, lift: f32) {
    if lift.abs() < 1e-5 || lift.abs() > 0.1 {
        return;
    }
    skin.palette_into(pose, palette);
    for chain in [
        ["thigh_l", "calf_l", "foot_l"],
        ["thigh_r", "calf_r", "foot_r"],
    ] {
        let [Some(a), Some(b), Some(c)] = chain.map(|name| skin.joint(name)) else {
            continue;
        };
        if skin.joints()[b].parent != Some(a) || skin.joints()[c].parent != Some(b) {
            continue;
        }
        let world = [a, b, c].map(|i| palette[i] * skin.joints()[i].inverse_bind.inverse());
        let Some([upper, lower, foot]) = rotations(world, lift) else {
            continue;
        };
        for (index, rotation) in [(a, upper), (b, lower), (c, foot)] {
            pose[index].rotation = (pose[index].rotation * rotation).normalize();
        }
    }
}

fn rotations(world: [Mat4; 3], lift: f32) -> Option<[Quat; 3]> {
    let [hip, knee, ankle] = world.map(|m| m.w_axis.truncate());
    let target = ankle - Vec3::Y * lift;
    let (a, b, reach) = (
        hip.distance(knee),
        knee.distance(ankle),
        hip.distance(target),
    );
    if reach >= (a + b) - 1e-5 || reach <= (a - b).abs() + 1e-5 {
        return None;
    }
    let axis = (target - hip).try_normalize()?;
    let pole = (knee - hip - axis * (knee - hip).dot(axis)).try_normalize()?;
    let along = (a * a - b * b + reach * reach) / (2. * reach);
    let bend = hip + axis * along + pole * (a * a - along * along).max(0.).sqrt();
    let up = Quat::from_rotation_arc((knee - hip) / a, (bend - hip).try_normalize()?);
    let low = Quat::from_rotation_arc((ankle - knee) / b, (target - bend).try_normalize()?);
    let mut result = [Quat::IDENTITY; 3];
    for (i, delta) in [up, up.inverse() * low, low.inverse()]
        .into_iter()
        .enumerate()
    {
        let (scale, frame, _) = world[i].to_scale_rotation_translation();
        if scale.min_element() <= 0.0 || scale.max_element() - scale.min_element() > 1e-4 {
            return None;
        }
        result[i] = frame.inverse() * delta * frame;
    }
    Some(result)
}

#[test]
fn unsupported_targets_leave_the_authored_pose_intact() {
    let straight = [Vec3::Y, Vec3::Y * 0.5, Vec3::ZERO].map(Mat4::from_translation);
    assert!(rotations(straight, 0.05).is_none());
    assert!(rotations(straight, -0.05).is_none());
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::super::{Figure, Movement, Pose, Posture, SEAT, find};
    use household_sim::{catalogue::Catalogue, starter};
    use render_engine::glam::Vec3;

    #[test]
    #[ignore = "requires scripts/fetch-kit.sh"]
    fn seated_feet_stay_on_the_authored_support() {
        let sim = starter::street(1, crate::game::ME, Catalogue::own());
        let kit = crate::release::read(render_engine_kits::texture::Encoding::Rgba8).unwrap();
        assert!(kit.clips.len() >= 2);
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
            let initial = Pose {
                at: Vec3::ZERO,
                yaw: 0.0,
                movement: Movement::Stand,
                posture: Posture::Stand,
                height: 0.,
                prop: None,
            };
            let mut figure = Figure {
                look: look.clone(),
                skin: None,
                parts: Vec::new(),
                body: body.clone(),
                held: None,
                shown: initial,
                time: 0.,
                stride: None,
                phase: 0.,
                pose: Vec::new(),
                from: Vec::new(),
                fade: 0.,
                palette: Vec::new(),
            };
            let joints = ["pelvis", "foot_l", "ball_l", "foot_r", "ball_r", "hold"]
                .map(|j| skin.joint(j).unwrap());
            let points = |f: &Figure| {
                joints.map(|i| {
                    (f.palette[i] * skin.joints()[i].inverse_bind.inverse())
                        .w_axis
                        .truncate()
                })
            };
            for movement in [Movement::Sit, Movement::SitEat, Movement::SitRead] {
                let sit = Pose {
                    posture: Posture::Sit,
                    movement,
                    height: SEAT,
                    ..initial
                };
                let length = find(clips, super::super::clip(&sit)).unwrap().duration();
                let mut worst = 0f32;
                for frame in 0..60 {
                    figure.time = length * frame as f32 / 60.;
                    figure.shown = sit;
                    figure.sample(skin, clips);
                    let reference = points(&figure);
                    for height in [0.4, 0.5] {
                        figure.shown.height = height;
                        figure.sample(skin, clips);
                        for (i, p) in points(&figure).into_iter().enumerate() {
                            let shift = if i == 0 || i == 5 {
                                Vec3::Y * (height - SEAT)
                            } else {
                                Vec3::ZERO
                            };
                            worst = worst.max(p.distance(reference[i] + shift));
                        }
                    }
                }
                eprintln!("{body} {movement:?} worst {worst:.7} m");
                assert!(worst < 0.0001);
            }
            // Cancel during the first blend, then resume walking and clear the pose.
            figure.shown = initial;
            figure.sample(skin, clips);
            for tick in 0..100 {
                let target = match tick {
                    0..=24 | 32..=50 => Pose {
                        movement: Movement::Walk,
                        at: Vec3::Z * 0.4,
                        ..initial
                    },
                    25..=31 => Pose {
                        movement: Movement::Sit,
                        posture: Posture::Sit,
                        height: 0.4,
                        at: Vec3::Z * 0.4,
                        ..initial
                    },
                    _ => initial,
                };
                let last = points(&figure)[0] + figure.at();
                figure.advance(target, 1. / 60., 1.);
                figure.sample(skin, clips);
                assert!(last.distance(points(&figure)[0] + figure.at()) < 0.1);
                assert_eq!(figure.shown.posture, target.posture);
            }
            assert_eq!(figure.fade, 0.);
            assert_eq!(figure.shown, initial);
        }
    }
}
