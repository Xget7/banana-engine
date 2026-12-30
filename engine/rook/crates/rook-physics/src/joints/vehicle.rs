use crate::joints::constraints::{Drive, apply_drive};
use crate::joints::{held_frame, part_joints};
use crate::*;

const TORQUE_PER_TORQUE: f32 = 1000.0;
const BRAKE_PER_TORQUE: f32 = 100.0;
const UNDER_MAX_SPEED: f32 = 0.5;
const TOP_SPIN: f32 = 240.0;
const REVERSE_SPIN: f32 = 4.5;
const HOLDING_TORQUE: f32 = 1.0 * TORQUE_PER_TORQUE;
const ROLLING_TORQUE: f32 = 1.5 * TORQUE_PER_TORQUE;
const ROLLING_LOSS: f32 = 0.05;
const VEER: f32 = 5.0;
const BESIDE: f32 = 0.1;

#[derive(Debug)]
pub(crate) struct Vehicle {
    body: Option<RigidBodyHandle>,
    hinges: Vec<(InstanceId, Option<ImpulseJointHandle>)>,
    pub(crate) wheels: Vec<Wheel>,
    controls: Controls,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Wheel {
    joint: ImpulseJointHandle,
    side: f32,
    onward: f32,
}

#[derive(Debug, Clone, Copy, Default)]
struct Controls {
    throttle: f32,
    steer: f32,
    turn_speed: f32,
    max_speed: f32,
    torque: f32,
}

impl Controls {
    fn read(dom: &Dom, seat: InstanceId) -> Self {
        let number = |name| dom.float_property(seat, name).unwrap_or(0.0);
        let whole = |name| {
            dom.number_property(seat, name)
                .map_or(0.0, |v| (v as f32).clamp(-1.0, 1.0))
        };
        Self {
            throttle: whole("Throttle"),
            steer: whole("Steer"),
            turn_speed: number("TurnSpeed"),
            max_speed: number("MaxSpeed"),
            torque: number("Torque").max(0.0) * TORQUE_PER_TORQUE,
        }
    }

    fn idle(&self) -> bool {
        self.throttle == 0.0 && self.steer == 0.0
    }

    fn direction(&self, side: f32, yaw: f32) -> f32 {
        if self.steer == 0.0 || side == 0.0 {
            return self.throttle;
        }
        if yaw.abs() >= self.turn_speed {
            let apart = self.throttle < 0.0 && self.steer > 0.0 && side > 0.0;
            return if apart { 1.0 } else { self.throttle };
        }
        let turn = -side * self.steer;
        if self.throttle == 0.0 {
            turn
        } else if turn > 0.0 {
            self.throttle
        } else {
            0.0
        }
    }

    fn steering_share(&self, yaw: f32) -> f32 {
        if self.turn_speed == 0.0 {
            1.0
        } else {
            (2.0 - yaw.abs() / self.turn_speed).abs().sqrt()
        }
    }

    fn veering_share(&self, side: f32, yaw: f32) -> f32 {
        if side * self.throttle * yaw < 0.0 {
            (VEER * yaw.abs()).min(1.0)
        } else {
            0.0
        }
    }

    fn drive(&self, wheel: Wheel, speed: f32, yaw: f32, turns: f32) -> Drive {
        let direction = self.direction(wheel.side, yaw);
        let (whole, extra) = if self.steer == 0.0 {
            (1.0, self.veering_share(wheel.side, yaw))
        } else {
            (self.steering_share(yaw), 0.0)
        };
        if speed >= self.max_speed || direction == 0.0 {
            let steering =
                speed < self.max_speed && self.steer != 0.0 && self.throttle != 0.0 && turns != 0.0;
            let brake = if steering {
                let rolling = (self.torque - HOLDING_TORQUE) / (ROLLING_TORQUE - HOLDING_TORQUE);
                1.0 - ROLLING_LOSS * rolling.clamp(0.0, 1.0)
            } else {
                1.0
            };
            return Drive::Speed {
                speed: if turns == 0.0 {
                    0.0
                } else if steering {
                    -REVERSE_SPIN.copysign(turns)
                } else {
                    -TOP_SPIN.copysign(turns)
                },
                max_torque: self.torque * (whole + extra) * brake,
                acceleration: f32::INFINITY,
            };
        }
        let share = if self.steer == 0.0 {
            (self.max_speed - UNDER_MAX_SPEED - speed).clamp(0.0, 1.0)
        } else {
            whole
        };
        Drive::Speed {
            speed: direction * TOP_SPIN * wheel.onward,
            max_torque: self.torque * (share + extra),
            acceleration: f32::INFINITY,
        }
    }
}

impl Physics {
    pub(crate) fn refresh_vehicle_seats(&mut self, dom: &mut Dom) {
        let seats: Vec<InstanceId> = rook_reflection::database()
            .class_by_name("VehicleSeat")
            .and_then(|class| dom.instances_of(class.id))
            .map(|seats| {
                seats
                    .into_iter()
                    .filter(|&s| !dom.is_destroyed(s))
                    .collect()
            })
            .unwrap_or_default();
        let mut old = std::mem::take(&mut self.vehicles);
        for seat in seats {
            let body = match self.parts.get(&seat) {
                Some(&Home::Body(h)) if self.bodies.get(&h).is_some_and(|b| !b.asm.anchored) => {
                    Some(h)
                }
                _ => None,
            };
            let mut vehicle = match old.remove(&seat) {
                Some(kept) if kept.body == body && self.unmoved(&kept.hinges) => kept,
                stale => {
                    if let Some(stale) = stale {
                        self.release(&stale);
                    }
                    let found = body.map_or_else(Vec::new, |b| self.wheels_of(dom, seat, b));
                    let detected = Value::Int32(found.len() as i32);
                    rook_dom::ignore_stale(dom.set_property_by_name(
                        seat,
                        "AreHingesDetected",
                        detected,
                    ));
                    Vehicle {
                        body,
                        hinges: found
                            .iter()
                            .map(|&(id, wheel)| (id, wheel.map(|w| w.joint)))
                            .collect(),
                        wheels: found.into_iter().filter_map(|(_, w)| w).collect(),
                        controls: Controls::default(),
                    }
                }
            };
            if !vehicle.wheels.is_empty() {
                vehicle.controls = Controls::read(dom, seat);
            }
            self.vehicles.insert(seat, vehicle);
        }
        for (seat, gone) in &old {
            self.release(gone);
            let detected = Value::Int32(0);
            rook_dom::ignore_stale(dom.set_property_by_name(*seat, "AreHingesDetected", detected));
        }
    }

    fn unmoved(&self, hinges: &[(InstanceId, Option<ImpulseJointHandle>)]) -> bool {
        hinges
            .iter()
            .all(|(id, joint)| self.hinges.get(id) == joint.as_ref())
    }

    fn release(&mut self, vehicle: &Vehicle) {
        for wheel in &vehicle.wheels {
            if let Some(j) = self.world.impulse_joints.get_mut(wheel.joint, true)
                && let Some(freed) = apply_drive(&j.data, JointAxis::AngX, Drive::Free, 0.0)
            {
                j.data = freed;
            }
        }
    }

    fn wheels_of(
        &self,
        dom: &Dom,
        seat: InstanceId,
        body: RigidBodyHandle,
    ) -> Vec<(InstanceId, Option<Wheel>)> {
        let Some(assembly) = self.bodies.get(&body) else {
            return Vec::new();
        };
        let Some(seat_frame) = self
            .frame_of(seat)
            .zip(self.world.bodies.get(body))
            .map(|((_, offset), b)| cframe_of(b.position()) * offset)
        else {
            return Vec::new();
        };
        let right = seat_frame.rotation.x_axis;
        let mut seen = FxHashSet::default();
        let mut found = Vec::new();
        for member in &assembly.asm.members {
            for j in part_joints(dom, member.part) {
                if dom.class_name(j.id) != "Rotate" || !seen.insert(j.id) {
                    continue;
                }
                #[cfg(test)]
                self.wheel_visits.set(self.wheel_visits.get() + 1);
                let [a, b] = [j.part0, j.part1].map(|p| self.frame_of(p).map(|f| f.0));
                let first = a == Some(body);
                if a.is_none() || b.is_none() || a == b || !first && b != Some(body) {
                    continue;
                }
                let (wheel, frame_name) = if first {
                    (j.part1, "C1")
                } else {
                    (j.part0, "C0")
                };
                let held = held_frame(dom, j.id, frame_name);
                let Some(cf) = dom.cframe_property(wheel, "CFrame") else {
                    continue;
                };
                let facing = (cf.rotation * held.rotation.z_axis).dot(right).round();
                if facing == 0.0 {
                    continue;
                }
                let beside = (cf
                    .point_to_world_space(rook_types::Vector3(held.position))
                    .0
                    - seat_frame.position)
                    .dot(right);
                let part0_turns = if first { 1.0 } else { -1.0 };
                let wheel = self.hinges.get(&j.id).map(|&joint| Wheel {
                    joint,
                    side: if beside.abs() < BESIDE {
                        0.0
                    } else {
                        beside.signum()
                    },
                    onward: facing * part0_turns,
                });
                found.push((j.id, wheel));
            }
        }
        found
    }

    fn touches(&self, body: RigidBodyHandle) -> bool {
        self.world.bodies.get(body).is_some_and(|b| {
            b.colliders().iter().any(|&own| {
                (self.world.narrow_phase.contact_pairs_with(own))
                    .any(ContactPair::has_any_active_contact)
            })
        })
    }

    pub(crate) fn drive_wheels(&mut self, step: u32) -> bool {
        let mut repeat = false;
        for idle in [true, false] {
            for vehicle in self.vehicles.values() {
                let controls = vehicle.controls;
                if controls.idle() != idle {
                    continue;
                }
                let pivot = controls.throttle == 0.0 && !idle && controls.turn_speed > 0.0;
                if step > 0 && !pivot {
                    continue;
                }
                let (going, yaw) = (vehicle.body)
                    .and_then(|b| self.world.bodies.get(b))
                    .map_or((0.0, 0.0), |b| (b.linvel().length(), b.angvel().y));
                for wheel in &vehicle.wheels {
                    let Some(j) = self.world.impulse_joints.get(wheel.joint) else {
                        continue;
                    };
                    let (Some(b1), Some(b2)) = (
                        self.world.bodies.get(j.body1()),
                        self.world.bodies.get(j.body2()),
                    ) else {
                        continue;
                    };
                    let axis = b1.position().rotation * j.data.local_frame1.rotation * Vector::X;
                    let turns = (b2.angvel() - b1.angvel()).dot(axis);
                    let drive = if idle {
                        let share = (turns.abs() * BRAKE_PER_TORQUE / TORQUE_PER_TORQUE).min(1.0);
                        Drive::Speed {
                            speed: 0.0,
                            max_torque: controls.torque * share,
                            acceleration: f32::INFINITY,
                        }
                    } else {
                        let rolls = (vehicle.body)
                            .map(|body| {
                                if body == j.body1() {
                                    j.body2()
                                } else {
                                    j.body1()
                                }
                            })
                            .is_some_and(|wheel| self.touches(wheel));
                        if step > 0 && !rolls {
                            continue;
                        }
                        repeat |= pivot && rolls;
                        controls.drive(*wheel, going, yaw, if rolls { turns } else { 0.0 })
                    };
                    if let Some(new) = apply_drive(&j.data, JointAxis::AngX, drive, 0.0)
                        && let Some(j) = self.world.impulse_joints.get_mut(wheel.joint, !idle)
                    {
                        j.data = new;
                    }
                }
            }
        }
        repeat
    }
}
