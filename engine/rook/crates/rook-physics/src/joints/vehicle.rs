use crate::joints::constraints::{Drive, apply_drive};
use crate::joints::held_frame;
use crate::*;

const TORQUE_PER_TORQUE: f32 = 1000.0;
const BRAKE_PER_TORQUE: f32 = 110.0;
const UNDER_MAX_SPEED: f32 = 0.5;
const BESIDE: f32 = 0.1;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Wheel {
    joint: ImpulseJointHandle,
    speed: f32,
    torque: f32,
    idle: bool,
}

impl Physics {
    pub(crate) fn refresh_vehicle_seats(&mut self, dom: &mut Dom) {
        let mut wheels: FxHashMap<InstanceId, Wheel> = FxHashMap::default();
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
        for seat in seats {
            let found = self.wheels_of(dom, seat);
            let detected = Value::Int32(found.len() as i32);
            if dom.property_by_name(seat, "AreHingesDetected") != Some(detected.clone()) {
                rook_dom::ignore_stale(dom.set_property_by_name(
                    seat,
                    "AreHingesDetected",
                    detected,
                ));
            }
            for (id, wheel) in found.into_iter().filter_map(|(id, w)| Some((id, w?))) {
                let kept = wheels.entry(id).or_insert(wheel);
                if kept.idle {
                    *kept = wheel;
                }
            }
        }
        for (id, old) in std::mem::replace(&mut self.wheels, wheels) {
            if self.wheels.contains_key(&id) {
                continue;
            }
            if let Some(j) = self.world.impulse_joints.get_mut(old.joint, true)
                && let Some(freed) = apply_drive(&j.data, JointAxis::AngX, Drive::Free, 0.0)
            {
                j.data = freed;
            }
        }
    }

    fn wheels_of(&self, dom: &Dom, seat: InstanceId) -> Vec<(InstanceId, Option<Wheel>)> {
        let Some(&Home::Body(body)) = self.parts.get(&seat) else {
            return Vec::new();
        };
        if self.bodies.get(&body).is_none_or(|b| b.asm.anchored) {
            return Vec::new();
        }
        let Some((_, frame)) = self.frame_of(seat) else {
            return Vec::new();
        };
        let Some(pose) = self.world.bodies.get(body).map(|b| cframe_of(b.position())) else {
            return Vec::new();
        };
        let seat_frame = pose * frame;
        let right = seat_frame.rotation.x_axis;
        let number = |name| dom.float_property(seat, name).unwrap_or(0.0);
        let sign = |v: f32| if v == 0.0 { 0.0 } else { v.signum() };
        let throttle = sign(number("ThrottleFloat"));
        let steer = sign(number("SteerFloat"));
        let turning = steer * number("TurnSpeed");
        let top = (number("MaxSpeed") - UNDER_MAX_SPEED).max(0.0);
        let torque = number("Torque").max(0.0);
        let mut found = Vec::new();
        for (&id, &parts) in &self.joints {
            let Some(j) = active_joint(dom, id).filter(|_| dom.class_name(id) == "Rotate") else {
                continue;
            };
            let [a, b] = parts.map(|p| self.frame_of(p).map(|f| f.0));
            let first = a == Some(body);
            if a == b || !first && b != Some(body) {
                continue;
            }
            let (wheel, frame_name) = if first {
                (j.part1, "C1")
            } else {
                (j.part0, "C0")
            };
            let held = held_frame(dom, id, frame_name);
            let Some(cf) = dom.cframe_property(wheel, "CFrame") else {
                continue;
            };
            let axis = cf.rotation * held.rotation.z_axis;
            let Some(size) = dom.vector3_property(wheel, "Size") else {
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
            let beside = (cf
                .point_to_world_space(rook_types::Vector3(held.position))
                .0
                - seat_frame.position)
                .dot(right);
            let side = if beside.abs() < BESIDE {
                0.0
            } else {
                beside.signum()
            };
            let mut command = throttle - side * turning;
            if command * throttle < 0.0 {
                command = 0.0;
            }
            let facing = axis.dot(right).round();
            if facing == 0.0 || across <= 0.0 {
                continue;
            }
            let part0_turns = if first { 1.0 } else { -1.0 };
            let speed = command * top / (across * 0.5) * facing * part0_turns;
            let wheel = self.hinges.get(&id).map(|&joint| Wheel {
                joint,
                speed,
                torque: torque * TORQUE_PER_TORQUE,
                idle: throttle == 0.0 && steer == 0.0,
            });
            found.push((id, wheel));
        }
        found
    }

    pub(crate) fn drive_wheels(&mut self) {
        for wheel in self.wheels.values() {
            let Some(j) = self.world.impulse_joints.get(wheel.joint) else {
                continue;
            };
            let (Some(b1), Some(b2)) = (
                self.world.bodies.get(j.body1()),
                self.world.bodies.get(j.body2()),
            ) else {
                continue;
            };
            let max_torque = if wheel.idle {
                let axis = b1.position().rotation * j.data.local_frame1.rotation * Vector::X;
                let turns = (b2.angvel() - b1.angvel()).dot(axis).abs();
                wheel.torque * (BRAKE_PER_TORQUE / TORQUE_PER_TORQUE) * turns
            } else {
                wheel.torque
            };
            let drive = Drive::Speed {
                speed: wheel.speed,
                max_torque,
                acceleration: f32::INFINITY,
            };
            if let Some(new) = apply_drive(&j.data, JointAxis::AngX, drive, 0.0)
                && let Some(j) = self.world.impulse_joints.get_mut(wheel.joint, !wheel.idle)
            {
                j.data = new;
            }
        }
    }
}
