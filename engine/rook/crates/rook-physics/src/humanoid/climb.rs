//! Climbing: a TrussPart, or a ladder of parts with gaps between them,
//! just ahead of a walking Humanoid. Rays go forward at heights from its
//! feet to above its root (Approximation: Roblox's sensor isn't
//! documented; a truss was taken from about 1.9 studs, root center to
//! face, in Studio). A gap is a ray that hits nothing, or hits well behind
//! the nearest hit: rungs on a board.

use super::*;

/// How far ahead of the root's center a truss is taken.
const REACH: f32 = 2.0;

/// Rays go from half a stud above the feet to `TOP` above the root.
const TOP: f32 = 1.5;

impl Physics {
    pub(super) fn sense_climb(
        &self,
        c: &Controller,
        body: RigidBodyHandle,
        root: &CFrame,
    ) -> Option<Climb> {
        if !c.enabled(State::Climbing) {
            return None;
        }
        let way = match (c.state, c.climb) {
            (State::Climbing, Some(climb)) => -climb.normal,
            _ if c.drive.walk != glam::Vec3::ZERO => c.drive.walk.normalize_or_zero(),
            _ => horizontal(root.rotation * glam::Vec3::NEG_Z).normalize_or_zero(),
        };
        if way == glam::Vec3::ZERO {
            return None;
        }
        let bottom = root.position.y - c.drive.standing_height + 0.5;
        let ahead = Ahead {
            at: root.position,
            way,
            heights: [bottom, root.position.y + TOP],
            reach: REACH,
        };
        self.climb_ahead(Feeler::Body(body), &ahead)
    }
}
