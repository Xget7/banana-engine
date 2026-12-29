use glam::{Mat3, Vec3};
use rapier3d::prelude::*;
use rustc_hash::FxHashMap;

use crate::joints::constraints::Piece;
use crate::joints::movers::{State, extents, steps_per_step};
use crate::*;

const PASSES: usize = 12;
const SETTLED: f32 = 1e-3;
const SLOWEST_TURN: f32 = 0.3;
const SHORTEST_ARM: f32 = 0.01;

struct Pivot {
    ends: [usize; 2],
    swings: [Vec3; 2],
    arms: [Vec3; 2],
    give: Mat3,
    pull: Vec3,
    force: Vec3,
}

#[derive(Default)]
struct Swinging {
    handles: Vec<RigidBodyHandle>,
    states: Vec<State>,
    places: FxHashMap<RigidBodyHandle, usize>,
}

impl Swinging {
    fn place(&mut self, handle: RigidBodyHandle, rb: &RigidBody) -> usize {
        *self.places.entry(handle).or_insert_with(|| {
            self.handles.push(handle);
            let mut state = State::of(rb);
            if !state.dynamic {
                state.w = Vec3::ZERO;
            }
            self.states.push(state);
            self.states.len() - 1
        })
    }
}

impl Pivot {
    fn new(ends: [usize; 2], arms: [Vec3; 2], states: &[State]) -> Self {
        let [s0, s1] = ends.map(|i| &states[i]);
        let swings = [s0.w.cross(arms[0]), s1.w.cross(arms[1])];
        Self {
            ends,
            swings,
            arms,
            give: (s0.give(Some(s0.com + arms[0])) + s1.give(Some(s1.com + arms[1]))).inverse(),
            pull: s0.w.cross(swings[0]) - s1.w.cross(swings[1]),
            force: Vec3::ZERO,
        }
    }

    fn balance(&mut self, moved: &mut [(Vec3, Vec3)], states: &[State]) -> f32 {
        let [a, b] = [0, 1].map(|side| {
            let (v, w) = moved[self.ends[side]];
            v + w.cross(self.arms[side])
        });
        let more = self.give * -(self.pull + a - b);
        self.force += more;
        for (side, force) in [more, -more].into_iter().enumerate() {
            let s = &states[self.ends[side]];
            if s.dynamic {
                let (v, w) = &mut moved[self.ends[side]];
                *v += force / s.mass;
                *w += s.turned_by(self.arms[side].cross(force));
            }
        }
        more.length_squared()
    }
}

impl Physics {
    pub(crate) fn drag_pivots(&mut self, h: f32) {
        profiling::scope!("Physics::drag_pivots");
        let mut bodies = Swinging::default();
        let mut pivots = Vec::new();
        for id in &self.pivots {
            let Some(c) = self.constraints.get(id) else {
                continue;
            };
            let [Some(b0), Some(b1)] = c.bodies.map(|b| self.world.bodies.get(b)) else {
                continue;
            };
            let arms = [(b0, c.ends[0]), (b1, c.ends[1])]
                .map(|(b, end)| (*b.position() * end).translation - b.center_of_mass());
            let swings = |b: &RigidBody, arm: Vec3| {
                b.is_dynamic()
                    && !b.is_sleeping()
                    && b.angvel().length_squared() > SLOWEST_TURN.powi(2)
                    && arm.length_squared() > SHORTEST_ARM.powi(2)
            };
            if !swings(b0, arms[0]) && !swings(b1, arms[1]) {
                continue;
            }
            let ends = [bodies.place(c.bodies[0], b0), bodies.place(c.bodies[1], b1)];
            pivots.push(Pivot::new(ends, arms, &bodies.states));
        }
        if pivots.is_empty() {
            return;
        }
        let mut moved = vec![(Vec3::ZERO, Vec3::ZERO); bodies.states.len()];
        for _ in 0..PASSES {
            let (mut change, mut whole) = (0.0, 0.0);
            for pivot in &mut pivots {
                change += pivot.balance(&mut moved, &bodies.states);
                whole += pivot.force.length_squared();
            }
            if change <= whole * SETTLED * SETTLED {
                break;
            }
        }
        let own = h / self.world.integration_parameters.num_solver_iterations as f32;
        let spans: Vec<f32> = (bodies.handles.iter().zip(&bodies.states))
            .map(|(&b, s)| {
                let steps = if self.fixed_stepping || !s.dynamic {
                    1
                } else {
                    let along = s.pose.rotation.transpose() * s.v.normalize_or_zero();
                    let extent = extents(&self.world.bodies[b], &self.world.colliders);
                    steps_per_step(s.v.length(), along.abs().dot(extent))
                };
                steps as f32 * h - own
            })
            .collect();
        for pivot in pivots {
            let span = [0, 1]
                .into_iter()
                .filter(|&side| bodies.states[pivot.ends[side]].dynamic)
                .map(|side| spans[pivot.ends[side]])
                .fold(f32::INFINITY, f32::min);
            for (side, force) in [pivot.force, -pivot.force].into_iter().enumerate() {
                let i = pivot.ends[side];
                let s = &bodies.states[i];
                if !s.dynamic {
                    continue;
                }
                let lag = span / 2.0;
                let torque = pivot.swings[side].cross(force) * lag;
                let calmed = 1.0 + s.w.length_squared() * lag * h;
                if let Some(rb) = self.world.bodies.get_mut(bodies.handles[i]) {
                    rb.apply_torque_impulse(torque * h / calmed, false);
                }
            }
        }
    }
}

impl Piece {
    pub(crate) fn pivots(&self) -> bool {
        matches!(self, Self::Hinge { .. } | Self::BallSocket { .. })
    }
}
