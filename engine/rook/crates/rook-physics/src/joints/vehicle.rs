use crate::joints::constraints::{Drive, apply_drive};
use crate::joints::{held_frame, part_joints};
use crate::*;

const TORQUE_PER_TORQUE: f32 = 1000.0;
const BRAKE_PER_TORQUE: f32 = 110.0;
const UNDER_MAX_SPEED: f32 = 0.5;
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
    turn_per_stud: f32,
}

#[derive(Debug, Clone, Copy, Default)]
struct Controls {
    throttle: f32,
    steer: f32,
    turn_speed: f32,
    top: f32,
    torque: f32,
}

impl Controls {
    fn read(dom: &Dom, seat: InstanceId) -> Self {
        let number = |name| dom.float_property(seat, name).unwrap_or(0.0);
        let whole = |name| {
            dom.number_property(seat, name)
                .map_or(0.0, |v| (v as f32).clamp(-1.0, 1.0))
        };
        let (throttle, steer) = (whole("Throttle"), whole("Steer"));
        let turn_speed = number("TurnSpeed");
        let under = if turn_speed <= 0.0 && throttle > 0.0 && steer != 0.0 {
            0.0
        } else {
            UNDER_MAX_SPEED
        };
        Self {
            throttle,
            steer,
            turn_speed,
            top: (number("MaxSpeed") - under).max(0.0),
            torque: number("Torque").max(0.0) * TORQUE_PER_TORQUE,
        }
    }

    fn idle(&self) -> bool {
        self.throttle == 0.0 && self.steer == 0.0
    }

    fn share(&self, side: f32) -> f32 {
        let turn = if self.turn_speed > 0.0 {
            self.turn_speed.max(1.0)
        } else {
            0.0
        };
        let share = self.throttle - side * self.steer * turn;
        if share * self.throttle < 0.0 {
            0.0
        } else {
            share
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
                let (Some(cf), Some(size)) = (
                    dom.cframe_property(wheel, "CFrame"),
                    dom.vector3_property(wheel, "Size"),
                ) else {
                    continue;
                };
                let along = held.rotation.z_axis.abs();
                let across = if along.x >= along.y && along.x >= along.z {
                    size.y.max(size.z)
                } else if along.y >= along.z {
                    size.x.max(size.z)
                } else {
                    size.x.max(size.y)
                };
                let facing = (cf.rotation * held.rotation.z_axis).dot(right).round();
                if facing == 0.0 || across <= 0.0 {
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
                    turn_per_stud: facing * part0_turns / (across * 0.5),
                });
                found.push((j.id, wheel));
            }
        }
        found
    }

    pub(crate) fn drive_wheels(&mut self) {
        for idle in [true, false] {
            for vehicle in self.vehicles.values() {
                let controls = vehicle.controls;
                if controls.idle() != idle {
                    continue;
                }
                for wheel in &vehicle.wheels {
                    let Some(j) = self.world.impulse_joints.get(wheel.joint) else {
                        continue;
                    };
                    let max_torque = if idle {
                        let (Some(b1), Some(b2)) = (
                            self.world.bodies.get(j.body1()),
                            self.world.bodies.get(j.body2()),
                        ) else {
                            continue;
                        };
                        let axis =
                            b1.position().rotation * j.data.local_frame1.rotation * Vector::X;
                        let turns = (b2.angvel() - b1.angvel()).dot(axis).abs();
                        controls.torque * (BRAKE_PER_TORQUE / TORQUE_PER_TORQUE) * turns
                    } else {
                        controls.torque
                    };
                    let drive = Drive::Speed {
                        speed: controls.share(wheel.side) * controls.top * wheel.turn_per_stud,
                        max_torque,
                        acceleration: f32::INFINITY,
                    };
                    if let Some(new) = apply_drive(&j.data, JointAxis::AngX, drive, 0.0)
                        && let Some(j) = self.world.impulse_joints.get_mut(wheel.joint, !idle)
                    {
                        j.data = new;
                    }
                }
            }
        }
    }
}
