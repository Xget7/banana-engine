//! Feeling the floor: rays down from the root part's bottom, at its center
//! and its footprint's corners. The floor's height is the average of the
//! rays that hit (Inference from Studio: the floor holds until the
//! footprint has left a ledge, a step lifts the root as the footprint
//! moves onto it, steps up to the root's bottom are walked up on R15 and
//! R6 alike and taller ones aren't, and on a slope the root follows the
//! height under its center).

use super::*;

/// How far below standing height the floor is still felt (Inference:
/// FloorMaterial kept the floor's until about 2.5 studs into a jump).
pub(super) const REACH: f32 = 2.5;

const RESTING_SINK: f32 = 0.05;

impl Physics {
    pub(super) fn sense_floor(
        &self,
        c: &Controller,
        body: RigidBodyHandle,
        root: &CFrame,
    ) -> Option<Floor> {
        let drive = &c.drive;
        let half = drive.root_size * 0.5;
        // Getting up or leaving a sit, the root stands up where it lay, its
        // bottom at or under the floor, and has to feel that floor to rise
        // off it.
        let start = if c.state == State::GettingUp || c.rising {
            0.0
        } else if drive.standing_height >= half.y {
            half.y - RESTING_SINK
        } else {
            half.y
        };
        let foot = Footprint {
            frame: *root,
            half,
            start,
            length: drive.standing_height - start + REACH,
        };
        self.floor_under(Feeler::Body(body), &foot)
    }
}
