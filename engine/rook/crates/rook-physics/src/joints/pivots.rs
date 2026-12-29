use glam::{Mat3, Vec3};
use rapier3d::prelude::*;
use rustc_hash::FxHashMap;

use crate::joints::constraints::{Piece, Spec};
use crate::joints::movers::{State, extents, steps_per_step};
use crate::joints::readings::Reads;
use crate::*;

const PASSES: usize = 12;
const SETTLED: f32 = 1e-3;
const SLOWEST_TURN: f32 = 0.3;
const SHORTEST_ARM: f32 = 0.01;
const TAUT: f32 = 0.01;
const HALF_STEPS_OVER: f32 = 50.0;
const QUARTER_STEPS_OVER: f32 = 100.0;

struct Pivot {
    ends: [usize; 2],
    swings: [Vec3; 2],
    arms: [Vec3; 2],
    give: Mat3,
    pull: Vec3,
    force: Vec3,
    turning: Vec3,
    axis: Vec3,
    most_steps: u32,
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
        let give = s0.give(Some(s0.com + arms[0])) + s1.give(Some(s1.com + arms[1]));
        let most_steps = match [s0.dynamic, s1.dynamic] {
            [true, false] => steps_for_arm(s0, arms[0]),
            [false, true] => steps_for_arm(s1, arms[1]),
            _ => 4,
        };
        Self {
            ends,
            swings,
            arms,
            give: give.inverse(),
            pull: s0.w.cross(swings[0]) - s1.w.cross(swings[1]),
            force: Vec3::ZERO,
            turning: Vec3::ZERO,
            axis: Vec3::ZERO,
            most_steps,
        }
    }

    fn along(ends: [usize; 2], arms: [Vec3; 2], states: &[State]) -> Self {
        let [s0, s1] = ends.map(|i| &states[i]);
        let mut pivot = Self::new(ends, arms, states);
        let between = (s1.com + arms[1]) - (s0.com + arms[0]);
        let (along, length) = between.normalize_and_length();
        let across = (s1.v + pivot.swings[1] - s0.v - pivot.swings[0]).reject_from(along);
        let give = s0.give(Some(s0.com + arms[0])) + s1.give(Some(s1.com + arms[1]));
        let line = Mat3::from_cols(along * along.x, along * along.y, along * along.z);
        pivot.give = line * (1.0 / along.dot(give * along));
        pivot.pull -= along * (across.length_squared() / length);
        pivot.turning = across / length;
        pivot.axis = along;
        pivot.most_steps = 4;
        pivot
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

fn steps_for_arm(s: &State, arm: Vec3) -> u32 {
    let (out, length) = arm.normalize_and_length();
    if length < SHORTEST_ARM {
        return 4;
    }
    let (across, up) = out.any_orthonormal_pair();
    let [first, second] = [across, up].map(|axis| s.turned_by(axis));
    let [a, b, c] = [first.dot(across), first.dot(up), second.dot(up)];
    let easiest = f32::midpoint(a, c) + (((a - c) / 2.0).powi(2) + b * b).sqrt();
    let inertia = 1.0 / (easiest * s.mass);
    let reach = (inertia + length * length).powi(2) / inertia;
    if reach >= QUARTER_STEPS_OVER {
        1
    } else if reach >= HALF_STEPS_OVER {
        2
    } else {
        4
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
            let line = c.spec.line();
            if let Some(length) = line {
                let places = [(b0, arms[0]), (b1, arms[1])];
                let [p0, p1] = places.map(|(b, arm)| b.center_of_mass() + arm);
                let [v0, v1] = places.map(|(b, arm)| b.linvel() + b.angvel().cross(arm));
                let apart = p0.distance(p1);
                let moves = |b: &RigidBody| b.is_dynamic() && !b.is_sleeping();
                if apart < (length - TAUT).max(SHORTEST_ARM)
                    || !(moves(b0) || moves(b1))
                    || (v1 - v0).reject_from((p1 - p0) / apart).length() < SLOWEST_TURN * apart
                {
                    continue;
                }
            } else {
                let swings = |b: &RigidBody, arm: Vec3| {
                    b.is_dynamic()
                        && !b.is_sleeping()
                        && b.angvel().length_squared() > SLOWEST_TURN.powi(2)
                        && arm.length_squared() > SHORTEST_ARM.powi(2)
                };
                if !swings(b0, arms[0]) && !swings(b1, arms[1]) {
                    continue;
                }
            }
            let ends = [bodies.place(c.bodies[0], b0), bodies.place(c.bodies[1], b1)];
            let make = if line.is_some() {
                Pivot::along
            } else {
                Pivot::new
            };
            pivots.push(make(ends, arms, &bodies.states));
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
        let mut most_steps = vec![4; bodies.states.len()];
        for pivot in &pivots {
            for side in pivot.ends {
                most_steps[side] = pivot.most_steps.min(most_steps[side]);
            }
        }
        let own = h / self.world.integration_parameters.num_solver_iterations as f32;
        let spans: Vec<f32> = (bodies.handles.iter().zip(&bodies.states))
            .zip(most_steps)
            .map(|((&b, s), most)| {
                let steps = if self.fixed_stepping || !s.dynamic {
                    1
                } else {
                    let along = s.pose.rotation.transpose() * s.v.normalize_or_zero();
                    let extent = extents(&self.world.bodies[b], &self.world.colliders);
                    steps_per_step(s.v.length(), along.abs().dot(extent)).min(most)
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
                let late = pivot.turning * pivot.force.dot(pivot.axis).max(0.0) * lag;
                let late = if side == 0 { late } else { -late };
                let torque = pivot.swings[side].cross(force) * lag + pivot.arms[side].cross(late);
                let rate = s.w.length_squared().max(pivot.turning.length_squared());
                let calmed = 1.0 + rate * lag * h;
                if let Some(rb) = self.world.bodies.get_mut(bodies.handles[i]) {
                    rb.apply_impulse(late * h / calmed, false);
                    rb.apply_torque_impulse(torque * h / calmed, false);
                }
            }
        }
    }
}

impl Spec {
    pub(crate) fn drags(&self) -> bool {
        self.line().is_some() || self.pieces.iter().any(Piece::pivots)
    }

    fn line(&self) -> Option<f32> {
        matches!(self.reads, Some(Reads::Rod | Reads::Rope)).then_some(())?;
        self.pieces.iter().find_map(|piece| match piece {
            Piece::Distance(range) => Some(range.span[1]),
            _ => None,
        })
    }
}

impl Piece {
    fn pivots(&self) -> bool {
        matches!(self, Self::Hinge { .. } | Self::BallSocket { .. })
    }
}
