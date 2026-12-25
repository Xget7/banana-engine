use std::f32::consts::{PI, TAU};

use glam::{Mat3, Quat, Vec3};

use super::*;
use crate::assembly::bodies::SLEEP_ACCELERATION;

const LIFT_SPEED: f32 = 10.0;
const HELD_SHARE: f32 = 0.01;
const HELD_SLACK: f32 = 1e-3;
const BALANCE_RATE: f32 = 24.4;
const TURN_RATE: f32 = 85.0;
const SWIM_RATE: f32 = 10.4;
const LEAST_FACING: f32 = 0.01;
const LEAST_ANGLE: f32 = 1e-6;

struct Moved {
    body: RigidBodyHandle,
    at: Vec3,
    rotation: Mat3,
    is: State,
    gravity: Vec3,
    h: f32,
}

struct Stand {
    force: Vec3,
    held: Option<Held>,
}

struct Held {
    velocity: Vec3,
    step: Vec3,
}

fn across(v: Vec3, axis: Vec3) -> Vec3 {
    v - axis * v.dot(axis)
}

fn looking(way: Vec3, up: Vec3) -> Option<Mat3> {
    let back = -way;
    let right = up.cross(back).try_normalize()?;
    Some(Mat3::from_cols(right, back.cross(right), back))
}

impl Moved {
    fn spin(&self, err: Vec3, most: f32, torque: f32) -> Vec3 {
        let angle = err.length();
        if angle < LEAST_ANGLE {
            return Vec3::ZERO;
        }
        let axis = err / angle;
        let closing = angle * (1.0 - (-TURN_RATE * self.h).exp()) / self.h;
        let slowing = torque / axis.dot(self.is.torque_for(axis));
        axis * closing.min(most).min(stoppable(slowing, angle, self.h))
    }

    fn swinging(&self, err: Vec3, most: f32, torque: f32) -> Vec3 {
        let angle = err.length();
        if angle < LEAST_ANGLE {
            return Vec3::ZERO;
        }
        let axis = err / angle;
        let along = self.is.w.dot(axis);
        let gap = along - SWIM_RATE * angle;
        let next = (along - SWIM_RATE * gap * self.h) * (-SWIM_RATE * self.h).exp();
        let slowing = torque / axis.dot(self.is.torque_for(axis));
        axis * next
            .min(most)
            .min(stoppable(slowing, angle, self.h))
            .max(-most)
    }

    fn turning(&self, err: Vec3, spin: Vec3, balance: &Balance) -> Vec3 {
        if balance.rigid {
            return self.is.torque_for(err / self.h - spin) / self.h;
        }
        let wanted = self.spin(err, balance.speed, balance.torque);
        (self.is.torque_for(wanted - spin) / self.h).clamp_length_max(balance.torque)
    }

    fn tilt(&self, up: Vec3) -> Vec3 {
        let own = self.rotation.y_axis;
        let err = swing(own, up, 0.0);
        if err == Vec3::ZERO && own.dot(up) < 0.0 {
            return self.rotation.x_axis * PI;
        }
        err
    }

    fn upright(&self, up: Vec3, balance: &Balance) -> Vec3 {
        self.turning(self.tilt(up), across(self.is.w, up), balance)
    }

    fn sprung(&self, up: Vec3, balance: &Balance) -> Vec3 {
        if balance.rigid {
            return self.upright(up, balance);
        }
        let closes = (1.0 - (-BALANCE_RATE * self.h).exp()) / self.h;
        let wanted = (self.tilt(up) * closes).clamp_length_max(balance.speed);
        let spin = across(self.is.w, up);
        (self.is.torque_for(wanted - spin) / self.h).clamp_length_max(balance.torque)
    }

    fn face(&self, m: &Manager, speed: f32, torque: f32) -> Vec3 {
        let flat = |v: Vec3| {
            let v = across(v, m.up);
            (v.length() > LEAST_FACING).then(|| v.normalize())
        };
        let err = match (flat(-self.rotation.z_axis), flat(m.facing)) {
            (Some(look), Some(way)) => m.up * look.cross(way).dot(m.up).atan2(look.dot(way)),
            _ => Vec3::ZERO,
        };
        let wanted = self.spin(err, speed, torque);
        let spin = m.up * self.is.w.dot(m.up);
        (self.is.torque_for(wanted - spin) / self.h).clamp_length_max(torque)
    }
}

impl Physics {
    pub(super) fn steer_manager(&mut self, m: &Manager, h: f32) {
        let Some(root) = self.rooted(m.root) else {
            return;
        };
        let felt = self.felt(&m.source);
        if !matches!(m.source, Source::Unneeded) && felt.is_none() {
            return;
        }
        let pose = self.root_pose(&root);
        let moved = Moved {
            body: root.body,
            at: pose.position,
            rotation: pose.rotation,
            is: State::of(&self.world.bodies[root.body]),
            gravity: self.world.gravity,
            h,
        };
        let mut held = None;
        let (force, torque) = match (&m.kind, &felt) {
            (
                Kind::Ground {
                    balance,
                    turn_speed,
                    ..
                },
                Some(floor),
            ) => {
                let stand = self.stand(m, &moved, floor);
                held = stand.held;
                (
                    stand.force,
                    moved.sprung(m.up, balance) + moved.face(m, *turn_speed, f32::INFINITY),
                )
            }
            (
                &Kind::Air {
                    ref balance,
                    turn_speed,
                    turn_torque,
                    force,
                    keeps_moving,
                    keeps_turning,
                },
                _,
            ) => {
                let wanted = across(m.velocity, m.up);
                let push = if wanted == Vec3::ZERO && keeps_moving {
                    Vec3::ZERO
                } else {
                    (moved.is.mass * (wanted - across(moved.is.v, m.up)) / h)
                        .clamp_length_max(force)
                };
                let yaw = if keeps_turning {
                    Vec3::ZERO
                } else {
                    moved.face(m, turn_speed, turn_torque)
                };
                let turn = moved.upright(m.up, balance) + yaw;
                (push, turn)
            }
            (
                &Kind::Swim {
                    speeds,
                    torques,
                    rigid,
                },
                _,
            ) => {
                let speeding = (m.velocity - moved.is.v) / h;
                (
                    moved.is.mass * (speeding - self.besides(&moved)),
                    moved.swim(m, speeds, torques, rigid),
                )
            }
            (Kind::Climb { balance, force }, Some(wall)) => {
                let walk = across(m.velocity, m.up).normalize_or_zero() * m.velocity.length();
                let rising = across(m.up, wall.normal).normalize_or_zero();
                let wanted =
                    across(walk, wall.normal) - rising * walk.dot(wall.normal) + wall.velocity;
                let push = moved.is.mass * ((wanted - moved.is.v) / h - self.besides(&moved));
                let look = across(-wall.normal, m.up).try_normalize();
                let turning = match look.and_then(|look| looking(look, m.up)) {
                    Some(to) => moved.turning(turn(moved.rotation, to), moved.is.w, balance),
                    None => moved.upright(m.up, balance),
                };
                (push.clamp_length_max(*force), turning)
            }
            _ => return,
        };
        self.push_managed(&moved, force, torque, felt.as_ref());
        if let (Some(held), Some(body)) = (held, self.world.bodies.get_mut(moved.body)) {
            body.set_linvel(held.velocity, true);
            body.set_translation(body.translation() + held.step, true);
        }
    }

    fn besides(&self, moved: &Moved) -> Vec3 {
        let carried = (self.world.bodies.get(moved.body)).map_or(Vec3::ZERO, RigidBody::user_force);
        moved.gravity + carried / moved.is.mass
    }

    fn stand(&self, m: &Manager, moved: &Moved, floor: &Surface) -> Stand {
        let free = Stand {
            force: Vec3::ZERO,
            held: None,
        };
        let Kind::Ground {
            speeds_up_in,
            slows_down_in,
            offset,
            friction,
            friction_weight,
            ..
        } = m.kind
        else {
            return free;
        };
        let normal = floor.normal;
        let facing_up = normal.dot(m.up);
        if facing_up < LEAST_FACING {
            return free;
        }
        let over = moved.is.v - floor.velocity;
        let above = (moved.at - floor.level).dot(normal) / facing_up - m.half_height - offset;
        if above > HELD_SLACK || over.dot(normal) / facing_up > LIFT_SPEED {
            return free;
        }
        let climb = (-HELD_SHARE * offset.max(0.0) - above).clamp(0.0, LIFT_SPEED * moved.h);
        let held = Held {
            velocity: moved.is.v - normal * over.dot(normal),
            step: m.up * climb,
        };
        let pressed = (-self.besides(moved).dot(normal)).max(0.0);

        let walk = across(m.velocity, m.up);
        let wanted = across(walk, normal).normalize_or_zero() * walk.length();
        let time = if walk == Vec3::ZERO {
            slows_down_in
        } else {
            speeds_up_in
        };
        let mut change = (wanted - across(over, normal)) / moved.h;
        if time > 0.0 && m.full_speed != 0.0 {
            change = change.clamp_length_max(m.full_speed.abs() / time);
        }
        let [floor_friction, floor_weight] = self.friction_of(floor);
        let grip = materials::mix(friction, friction_weight, floor_friction, floor_weight);
        let along =
            (change - across(moved.gravity, normal)).clamp_length_max(grip * grip * pressed);
        Stand {
            force: moved.is.mass * (normal * pressed + along),
            held: Some(held),
        }
    }

    fn friction_of(&self, floor: &Surface) -> [f32; 2] {
        (floor.collider)
            .and_then(|c| self.world.colliders.get(c))
            .map_or(
                [
                    materials::PLASTIC.friction,
                    materials::PLASTIC.friction_weight,
                ],
                |c| contacts::friction(c.user_data),
            )
    }

    fn push_managed(
        &mut self,
        moved: &Moved,
        force: Vec3,
        torque: Vec3,
        against: Option<&Surface>,
    ) {
        let Some(body) = self.world.bodies.get_mut(moved.body) else {
            return;
        };
        body.wake_up(true);
        body.add_force(force, true);
        body.add_torque(torque, true);
        self.forced.push(moved.body);
        let Some(against) = against.filter(|_| force != Vec3::ZERO) else {
            return;
        };
        let Some(other) = self.body_of(against.part).filter(|&b| b != moved.body) else {
            return;
        };
        if let Some(rb) = self.world.bodies.get_mut(other).filter(|b| b.is_dynamic()) {
            let wakes = force.length() >= SLEEP_ACCELERATION * rb.mass();
            rb.add_force_at_point(-force, against.hit, wakes);
            self.forced.push(other);
        }
    }
}

impl Moved {
    fn swim(&self, m: &Manager, speeds: Vec3, torques: Vec3, rigid: bool) -> Vec3 {
        let r = self.rotation;
        let upward = Mat3::from_quat(Quat::from_rotation_arc(Vec3::Y, m.up));
        let own = upward.transpose() * r;
        let way = upward.transpose() * m.facing.try_normalize().unwrap_or(m.up);
        let (right, back) = (across(own.x_axis, Vec3::Y), across(own.z_axis, Vec3::Y));
        let yaw = if right.length_squared() >= back.length_squared() {
            (-right.z).atan2(right.x)
        } else {
            back.x.atan2(back.z)
        };
        let heading = Mat3::from_rotation_y(yaw);
        let tipped = heading.transpose() * own;
        let aim = heading.transpose() * way;
        let pitch = aim.z.atan2(aim.y) - (-tipped.z_axis.y).atan2(tipped.z_axis.z);
        let roll = (-aim.x).clamp(-1.0, 1.0).asin() - (-tipped.y_axis.x).atan2(tipped.x_axis.x);
        let pitch = (pitch + PI).rem_euclid(TAU) - PI;
        let mut wanted = Vec3::ZERO;
        let mut most = torques;
        for (i, axis, angle) in [(0, r.x_axis, pitch), (2, r.z_axis, roll)] {
            if rigid {
                wanted += axis * (angle / self.h);
                most[i] = f32::INFINITY;
            } else {
                wanted += self.swinging(axis * angle, speeds[i], torques[i]);
            }
        }
        let torque = r.transpose() * (self.is.torque_for(wanted - self.is.w) / self.h);
        r * torque.clamp(-most, most)
    }
}
