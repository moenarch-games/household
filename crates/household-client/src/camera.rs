//! The camera over the house: it looks down at a point on the floor, turns around it and comes
//! closer.

use render_engine::glam::{Vec2, Vec3};

/// Vertical field of view (radians): narrow, so that the house reads almost like a plan.
pub const FOV_Y: f32 = 0.5;
const PITCH: (f32, f32) = (0.38, 1.5);
const DISTANCE: (f32, f32) = (5.0, 60.0);
/// How quickly it catches up with where it is sent (per second).
const EASE: f32 = 9.0;

/// Yaw 0 looks north (−Z), more turns right.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Aim {
    focus: Vec2,
    yaw: f32,
    pitch: f32,
    distance: f32,
}

/// See the module.
pub struct Camera {
    aim: Aim,
    shown: Aim,
    /// The lot's size: it stays over it.
    size: Vec2,
}

impl Camera {
    pub fn new(size: Vec2) -> Self {
        let aim = Aim {
            focus: size / 2.0 + Vec2::new(0.0, -0.6),
            yaw: 0.42,
            pitch: 0.86,
            distance: 26.0,
        };
        Self {
            aim,
            shown: aim,
            size,
        }
    }

    pub fn yaw(&self) -> f32 {
        self.shown.yaw
    }

    pub fn distance(&self) -> f32 {
        self.shown.distance
    }

    pub fn look_at(&mut self, focus: Vec2) {
        self.aim.focus = focus.clamp(Vec2::splat(-2.0), self.size + 2.0);
    }

    /// Somewhere at once, for pictures.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn set(&mut self, focus: Vec2, distance: f32, yaw: f32, pitch: f32) {
        self.look_at(focus);
        self.aim = Aim {
            distance,
            yaw,
            pitch,
            ..self.aim
        };
        self.shown = self.aim;
    }

    pub fn orbit(&mut self, yaw: f32, pitch: f32) {
        self.aim.yaw += yaw;
        self.aim.pitch = (self.aim.pitch + pitch).clamp(PITCH.0, PITCH.1);
    }

    /// Positive comes closer.
    pub fn zoom(&mut self, by: f32) {
        self.aim.distance = (self.aim.distance * (-by).exp2()).clamp(DISTANCE.0, DISTANCE.1);
    }

    /// Moves over the floor: to the right and ahead in the picture (metres).
    pub fn pan(&mut self, right: f32, ahead: f32) {
        let (sin, cos) = self.aim.yaw.sin_cos();
        let by = Vec2::new(cos, sin) * right + Vec2::new(sin, -cos) * ahead;
        self.look_at(self.aim.focus + by);
    }

    pub fn update(&mut self, seconds: f32) {
        let share = 1.0 - (-EASE * seconds).exp();
        let (to, at) = (self.aim, &mut self.shown);
        at.focus += (to.focus - at.focus) * share;
        at.yaw += (to.yaw - at.yaw) * share;
        at.pitch += (to.pitch - at.pitch) * share;
        at.distance += (to.distance - at.distance) * share;
    }

    fn forward(&self) -> Vec3 {
        let (sin, cos) = self.shown.pitch.sin_cos();
        Vec3::new(
            self.shown.yaw.sin() * cos,
            -sin,
            -self.shown.yaw.cos() * cos,
        )
    }

    pub fn target(&self) -> Vec3 {
        Vec3::new(self.shown.focus.x, 0.8, self.shown.focus.y)
    }

    pub fn eye(&self) -> Vec3 {
        self.target() - self.forward() * self.shown.distance
    }

    pub fn right(&self) -> Vec3 {
        Vec3::new(self.shown.yaw.cos(), 0.0, self.shown.yaw.sin())
    }

    /// Where a pixel of a frame looks: a point and a direction.
    pub fn ray(&self, at: Vec2, frame: Vec2) -> (Vec3, Vec3) {
        let forward = self.forward();
        let right = self.right();
        let up = right.cross(forward);
        let tan = (FOV_Y / 2.0).tan();
        let x = (at.x / frame.x * 2.0 - 1.0) * tan * frame.x / frame.y;
        let y = (1.0 - at.y / frame.y * 2.0) * tan;
        (self.eye(), (forward + right * x + up * y).normalize())
    }

    /// The pixel of a frame a point is seen at, if it is before the camera.
    pub fn project(&self, point: Vec3, frame: Vec2) -> Option<Vec2> {
        let (forward, right, to) = (self.forward(), self.right(), point - self.eye());
        let up = right.cross(forward);
        let seen = Vec3::new(to.dot(right), to.dot(up), -to.dot(forward));
        (seen.z < -0.1).then(|| {
            let tan = (FOV_Y / 2.0).tan();
            let x = seen.x / -seen.z / (tan * frame.x / frame.y);
            let y = seen.y / -seen.z / tan;
            Vec2::new((x + 1.0) / 2.0 * frame.x, (1.0 - y) / 2.0 * frame.y)
        })
    }
}

/// Where a ray meets the floor or a plane above it.
pub fn on_plane((from, way): (Vec3, Vec3), height: f32) -> Option<Vec2> {
    let far = (height - from.y) / way.y;
    (far > 0.0 && far.is_finite()).then(|| {
        let at = from + way * far;
        Vec2::new(at.x, at.z)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_seen_at_a_pixel_is_drawn_there() {
        let mut camera = Camera::new(Vec2::new(16.0, 13.0));
        camera.orbit(0.7, 0.1);
        for _ in 0..200 {
            camera.update(0.05);
        }
        let frame = Vec2::new(1280.0, 720.0);
        for at in [
            Vec2::new(640.0, 360.0),
            Vec2::new(200.0, 500.0),
            Vec2::new(1000.0, 250.0),
        ] {
            let floor = on_plane(camera.ray(at, frame), 0.0).unwrap();
            let back = camera
                .project(Vec3::new(floor.x, 0.0, floor.y), frame)
                .unwrap();
            assert!(back.distance(at) < 0.5, "{at} and {back}");
        }
    }
}
