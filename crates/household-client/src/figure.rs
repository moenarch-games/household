//! Somebody's body: where it is between two steps of the simulation, which movement it is in, and
//! how one movement passes into the next. It only shows what the simulation says.

use crate::models::Models;
use crate::stage::{Drawn, instance, linear};
use household_sim::catalogue::{Movement, Posture};
use household_sim::person::Look;
use render_engine::glam::{Mat4, Quat, Vec3};
use render_engine::world::{SkinId, World};
use render_engine_animation::{Clip, Transform, blend_poses};

/// How long a movement takes to pass into the next, in seconds.
const BLEND: f32 = 0.35;
/// The seat height the clips are made for.
const SEAT: f32 = 0.45;

/// Where a body is to be, and doing what.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub at: Vec3,
    /// Turned about the vertical; 0 looks south.
    pub yaw: f32,
    pub movement: Movement,
    pub posture: Posture,
    /// The height of the seat or the bed.
    pub height: f32,
    pub prop: Option<&'static str>,
    /// How large they are, a grown-up being 1.
    pub size: f32,
}

/// See the module.
pub struct Figure {
    look: Look,
    skin: Option<SkinId>,
    parts: Vec<Drawn>,
    /// The kit's name of the body, for its skeleton and its movements.
    body: String,
    held: Option<(&'static str, Vec<Drawn>)>,
    shown: Pose,
    /// Seconds into the movement.
    time: f32,
    pose: Vec<Transform>,
    /// The pose the last movement was left in, and how much of it is still seen.
    from: Vec<Transform>,
    fade: f32,
    palette: Vec<Mat4>,
}

/// The clip of a movement with something, or nothing, in the hands.
pub fn clip(movement: Movement, prop: Option<&str>) -> &'static str {
    let snack = prop == Some("prop.snack");
    match movement {
        Movement::Stand if prop.is_some() => "carry",
        Movement::Stand => "stand",
        Movement::Walk if prop.is_some() => "walk-carry",
        Movement::Walk => "walk",
        Movement::Reach => "reach",
        Movement::Chop => "chop",
        Movement::Stir => "stir",
        Movement::Rinse => "rinse",
        Movement::Shower => "shower",
        Movement::Sit | Movement::SitWatch => "sit",
        Movement::SitEat if snack => "sit-snack",
        Movement::SitEat => "sit-eat",
        Movement::SitRead => "sit-read",
        Movement::StandEat if snack => "stand-snack",
        Movement::StandEat => "stand-eat",
        Movement::StandWatch | Movement::Listen => "listen",
        Movement::StandRead => "stand-read",
        Movement::Sleep | Movement::SleepOnFloor => "sleep",
        Movement::Paint => "paint",
        Movement::Water => "water",
        Movement::Talk => "talk",
        Movement::Laugh => "laugh",
        Movement::Quarrel => "quarrel",
        Movement::PlayKeys | Movement::Write => "sit-keys",
        Movement::Strum => "strum",
        Movement::SitGame => "sit-game",
        Movement::Saw => "saw",
        Movement::Dig => "dig",
        Movement::Dance => "dance",
        Movement::Stretch => "stretch",
        Movement::Bathe => "bathe",
    }
}

/// What a body does in a kit that does not have the movement yet.
const fn at_rest(posture: Posture) -> &'static str {
    match posture {
        Posture::Stand => "stand",
        Posture::Sit => "sit",
        Posture::Lie => "sleep",
    }
}

fn find<'a>(clips: &'a [Clip], name: &str) -> Option<&'a Clip> {
    clips.iter().find(|clip| clip.name() == name)
}

/// The shorter way from one angle to another.
fn towards(from: f32, to: f32) -> f32 {
    let turn = std::f32::consts::TAU;
    (to - from + turn / 2.0).rem_euclid(turn) - turn / 2.0
}

impl Figure {
    pub fn new(world: &mut World, models: &mut Models, look: &Look, pose: Pose) -> Self {
        let body = look.body.as_str().replace("body.", "person.");
        let mut parts = Vec::new();
        let skin = models.skeleton(&format!("{body}.skin")).cloned();
        let skin = skin.map(|skeleton| world.add_skin(&skeleton.rest_palette()));
        let mut add = |name: &str, tint: Option<[u8; 3]>| {
            for layer in models.look(world, name) {
                let mut shown = instance(layer, Mat4::IDENTITY);
                shown.skin = skin;
                shown.appearance.tint = tint.map_or(Vec3::ONE, linear);
                parts.push(Drawn::new(world, shown));
            }
        };
        if skin.is_some() {
            add(&format!("{body}.skin"), Some(look.skin));
            add(&format!("{body}.face"), None);
            for (piece, colour) in &look.wears {
                add(&format!("{body}.{piece}"), Some(*colour));
                // The skin a garment leaves bare.
                add(&format!("{body}.{piece}.skin"), Some(look.skin));
            }
        }
        Self {
            look: look.clone(),
            skin,
            parts,
            body,
            held: None,
            shown: pose,
            time: 0.0,
            pose: Vec::new(),
            from: Vec::new(),
            fade: 0.0,
            palette: Vec::new(),
        }
    }

    pub fn at(&self) -> Vec3 {
        self.shown.at
    }

    /// Moves on by some seconds of real time, in which the simulation went `speed` times as fast
    /// as usual.
    pub fn show(
        &mut self,
        world: &mut World,
        models: &mut Models,
        to: Pose,
        seconds: f32,
        speed: f32,
    ) {
        if clip(to.movement, to.prop) != clip(self.shown.movement, self.shown.prop) {
            self.from.clone_from(&self.pose);
            self.fade = 1.0;
            self.time = 0.0;
        }
        let quick = speed.max(1.0);
        // A body goes where it is wanted at a walk, and never jumps but across the lot.
        let gap = to.at - self.shown.at;
        let step = 2.2 * quick * seconds;
        let far = gap.length();
        let at = if far > 3.0 || far <= step {
            to.at
        } else {
            self.shown.at + gap * (step / far)
        };
        let turn = towards(self.shown.yaw, to.yaw);
        let most = 7.0 * quick * seconds;
        self.shown = Pose {
            at,
            yaw: self.shown.yaw + turn.clamp(-most, most),
            ..to
        };
        let pace = if to.movement == Movement::Walk {
            quick
        } else {
            quick.sqrt()
        };
        self.time += seconds * pace;
        self.fade = (self.fade - seconds / BLEND * quick.sqrt()).max(0.0);
        let place = Mat4::from_scale_rotation_translation(
            Vec3::splat(self.shown.size),
            Quat::from_rotation_y(self.shown.yaw),
            at,
        );
        if self.skin.is_some() {
            self.pose_skin(world, models);
            for part in &mut self.parts {
                part.place(world, place);
            }
        } else {
            self.show_plain(world, models, place);
        }
        self.hold(world, models, to.prop, place);
    }

    fn pose_skin(&mut self, world: &mut World, models: &Models) {
        let (Some(skin), Some(skeleton)) =
            (self.skin, models.skeleton(&format!("{}.skin", self.body)))
        else {
            return;
        };
        self.pose = skeleton.rest_pose();
        let name = clip(self.shown.movement, self.shown.prop);
        let clips = models.clips.get(&self.body).map_or(&[][..], Vec::as_slice);
        let rest = at_rest(self.shown.posture);
        if let Some(clip) = find(clips, name).or_else(|| find(clips, rest)) {
            let long = clip.duration();
            let time = if long > 0.0 { self.time % long } else { 0.0 };
            let _ = clip.sample(time, &mut self.pose);
        }
        // Seats and beds differ in height; the clips are for one.
        let lift = match self.shown.posture {
            Posture::Stand => 0.0,
            Posture::Sit => self.shown.height - SEAT * self.shown.size,
            Posture::Lie => self.shown.height,
        };
        let lift = if self.shown.movement == Movement::SleepOnFloor {
            0.03 / self.shown.size
        } else {
            lift / self.shown.size
        };
        // A child is a smaller body with a larger head.
        if let Some(head) = skeleton.joint("Head").filter(|_| self.shown.size < 1.0) {
            self.pose[head].scale *= 1.0 + (1.0 - self.shown.size) * 0.75;
        }
        if let Some(root) = self.pose.first_mut() {
            root.translation.y += lift;
        }
        if self.fade > 0.0 && self.from.len() == self.pose.len() {
            let new = self.pose.clone();
            let eased = self.fade * self.fade * (3.0 - 2.0 * self.fade);
            let _ = blend_poses(&new, &self.from, eased, &mut self.pose);
        }
        skeleton.palette_into(&self.pose, &mut self.palette);
        world.set_skin(skin, &self.palette);
    }

    /// Blocks for a body, until the kit is there.
    fn show_plain(&mut self, world: &mut World, models: &mut Models, place: Mat4) {
        for part in self.parts.drain(..) {
            part.remove(world);
        }
        let lying = self.shown.movement == Movement::SleepOnFloor;
        let (name, lift) = match self.shown.posture {
            _ if lying => ("person.body.lie", 0.05),
            Posture::Stand => ("person.body", 0.0),
            Posture::Sit => ("person.body.sit", self.shown.height),
            Posture::Lie => ("person.body.lie", self.shown.height),
        };
        let place = Mat4::from_translation(Vec3::Y * lift) * place;
        let colour = self
            .look
            .wears
            .get(1)
            .map_or([200, 160, 120], |(_, colour)| *colour);
        for layer in models.look(world, name) {
            let mut shown = instance(layer, place);
            shown.appearance.tint = linear(colour);
            self.parts.push(Drawn::new(world, shown));
        }
    }

    /// Puts something in the right hand, or takes it out.
    fn hold(
        &mut self,
        world: &mut World,
        models: &mut Models,
        prop: Option<&'static str>,
        place: Mat4,
    ) {
        if self.held.as_ref().map(|(name, _)| *name) != prop {
            for part in self.held.take().into_iter().flat_map(|(_, parts)| parts) {
                part.remove(world);
            }
            self.held = prop.map(|name| {
                let layers = models.look(world, name).into_iter();
                let parts = layers.map(|layer| Drawn::new(world, instance(layer, place)));
                (name, parts.collect())
            });
        }
        let Some((_, parts)) = &mut self.held else {
            return;
        };
        let joint = models
            .skeleton(&format!("{}.skin", self.body))
            .and_then(|skeleton| {
                let hand = skeleton.joint("hold")?;
                let bind = skeleton.joints()[hand].inverse_bind.inverse();
                Some(*self.palette.get(hand)? * bind)
            });
        let hand = joint.unwrap_or(Mat4::from_translation(Vec3::new(-0.2, 0.95, 0.3)));
        for part in parts {
            part.place(world, place * hand);
        }
    }

    pub fn remove(self, world: &mut World) {
        let held = self.held.into_iter().flat_map(|(_, parts)| parts);
        for part in self.parts.into_iter().chain(held) {
            part.remove(world);
        }
        if let Some(skin) = self.skin {
            world.remove_skin(skin);
        }
    }

    pub fn is_dressed_as(&self, look: &Look) -> bool {
        self.look == *look
    }
}
