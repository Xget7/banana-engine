use super::*;
use crate::assembly::bodies::Home;

const LEAN: f32 = 1.0 / 60.0;
const HOPPING: f32 = 25.0;
const DEEPEST_LEAN: f32 = 0.0225;
const ROCKING_DEPTH: f32 = 0.03;
const SETTLE: f32 = 2.0 / crate::STEP_HZ as f32;
const REBOUND: f32 = 1.25;

#[derive(Clone, Copy)]
pub(crate) struct Lean {
    pub(crate) worst: f32,
    pub(crate) extra: f32,
    mean: f32,
}

struct Turning {
    part: InstanceId,
    carrier: RigidBodyHandle,
    slip: f32,
    turn: Vector,
    mean: f32,
}

impl crate::Physics {
    pub(crate) fn lean_vehicles(&mut self) {
        if self.wheels.len() < 2 {
            self.leans.clear();
            return;
        }
        let rolling: Vec<Turning> = (self.wheels.iter())
            .filter_map(|(&part, &hinge)| self.rolling(part, hinge))
            .collect();
        self.leans.clear();
        let mut slips: FxHashMap<RigidBodyHandle, [f32; 4]> = FxHashMap::default();
        for wheel in &rolling {
            let [least, worst, slowest, fastest] =
                slips
                    .entry(wheel.carrier)
                    .or_insert([wheel.slip, wheel.slip, f32::INFINITY, 0.0]);
            let speed = wheel.turn.length();
            *slowest = slowest.min(speed);
            *fastest = fastest.max(speed);
            *least = least.min(wheel.slip);
            *worst = worst.max(wheel.slip);
        }
        let steered: Vec<RigidBodyHandle> = (slips.keys().copied())
            .filter(|&carrier| {
                (self.world.impulse_joints.attached_joints(carrier))
                    .any(|(a, b, ..)| slips.contains_key(if a == carrier { &b } else { &a }))
            })
            .collect();
        let opposed: Vec<RigidBodyHandle> = (rolling.iter().enumerate())
            .filter(|(i, one)| {
                (rolling[..*i].iter())
                    .any(|other| other.carrier == one.carrier && other.turn.dot(one.turn) < 0.0)
            })
            .map(|(_, one)| one.carrier)
            .collect();
        for wheel in &rolling {
            if steered.contains(&wheel.carrier) || opposed.contains(&wheel.carrier) {
                continue;
            }
            let [least, worst, slowest, fastest] = slips[&wheel.carrier];
            if fastest > HOPPING {
                continue;
            }
            let depth = LEAN * (wheel.slip - least);
            let (extra, mean) = if mixing::rolling_sink(worst) == 0.0 {
                (0.0, 0.0)
            } else if fastest - slowest < mixing::TURNING {
                let depth = depth.min(ROCKING_DEPTH);
                let mean = wheel.mean + SETTLE * (depth - wheel.mean);
                (depth - REBOUND * mean, mean)
            } else {
                (depth.min(DEEPEST_LEAN), 0.0)
            };
            self.leans.insert(wheel.part, Lean { worst, extra, mean });
        }
    }

    fn rolling(&self, part: InstanceId, hinge: InstanceId) -> Option<Turning> {
        let &Home::Body(handle) = self.parts.get(&part)? else {
            return None;
        };
        let carrier = (self.constraints.get(&hinge)?.bodies.into_iter()).find(|&b| b != handle)?;
        let body = self.world.bodies.get(handle).filter(|b| !b.is_sleeping())?;
        let radius = (body.colliders().iter())
            .filter(|c| self.colliders.get(*c) == Some(&part))
            .find_map(|&c| Some(self.world.colliders.get(c)?.shape().as_cylinder()?.radius))?;
        let up = -self.world.gravity.normalize_or_zero();
        let along = |v: Vector| v - up * v.dot(up);
        let travel = along(body.linvel());
        let turn = along(body.angvel().cross(-up * radius));
        (turn.length() > mixing::TURNING).then(|| Turning {
            part,
            carrier,
            slip: (travel + turn).length(),
            turn,
            mean: self.leans.get(&part).map_or(0.0, |l| l.mean),
        })
    }
}
