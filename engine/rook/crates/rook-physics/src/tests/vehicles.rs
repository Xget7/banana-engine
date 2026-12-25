use std::sync::{Arc, Mutex};

use glam::Mat3;
use rook_types::{CustomPhysicalProperties, PhysicalProperties, Vector2};
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Metadata, Subscriber};

use super::aligners::{attachment, constrain, rotation, weightless};
use super::humanoids::{frames, standing};
use super::movers::{spin, velocity};
use super::*;
use crate::humanoid::{Drive, State};
use crate::joints::movers::inertia_of_free_axes;

const SPEED: f32 = 20.0;
const STRONG: f32 = 1e8;

struct Car {
    seat: InstanceId,
    chassis: InstanceId,
    engine: InstanceId,
    steering: InstanceId,
    driver: Drive,
}

fn weld(dom: &mut Dom, base: InstanceId, held: InstanceId, at: CFrame) {
    child(
        dom,
        "Weld",
        base,
        &[
            ("Part0", Value::Ref(Some(base.to_ref()))),
            ("Part1", Value::Ref(Some(held.to_ref()))),
            ("C0", Value::CFrame(at)),
        ],
    );
}

fn car(dom: &mut Dom, physics: &mut Physics, steering: &str) -> Car {
    let driver = standing(dom, physics);
    part(
        dom,
        Vec3::new(0.0, 0.0, -100.0),
        Vec3::new(400.0, 1.0, 600.0),
        true,
    );
    let at = Vec3::new(20.0, 1.0, 0.0);
    let chassis = part(dom, at, Vec3::new(6.0, 1.0, 10.0), false);
    let slick = CustomPhysicalProperties::new(0.7, 0.0, 0.0, 100.0, 1.0, 1.0);
    let slick = Value::PhysicalProperties(PhysicalProperties::Custom(slick));
    set(dom, chassis, "CustomPhysicalProperties", slick);
    let up = CFrame::from_position(Vec3::Y);
    let size = Vec3::new(4.0, 1.0, 4.0);
    let seat = part_of(dom, "VehicleSeat", at + Vec3::Y, size, false);
    weld(dom, chassis, seat, up);
    let middle = attachment(dom, chassis, CFrame::IDENTITY);
    let level = CFrame::angles(-std::f32::consts::FRAC_PI_2, 0.0, 0.0);
    let level = attachment(dom, chassis, level);
    let engine = constrain(
        dom,
        "LinearVelocity",
        level,
        None,
        &[
            ("VelocityConstraintMode", Value::Enum(1)),
            ("RelativeTo", Value::Enum(0)),
            ("MaxForce", Value::Float32(STRONG)),
        ],
    );
    let mut asks = vec![("MaxTorque", Value::Float32(STRONG))];
    if steering == "AlignOrientation" {
        asks.push(("Mode", Value::Enum(0)));
        asks.push(("Responsiveness", Value::Float32(20.0)));
    }
    let steering = constrain(dom, steering, middle, None, &asks);
    Car {
        seat,
        chassis,
        engine,
        steering,
        driver,
    }
}

impl Car {
    fn sit(&mut self, dom: &mut Dom) {
        let above = CFrame::from_position(Vec3::new(0.0, 2.0, 0.0));
        let seat = dom.cframe_property(self.seat, "CFrame").unwrap();
        let root = self.driver.root;
        set(dom, root, "CanCollide", Value::Bool(false));
        set(dom, root, "CFrame", Value::CFrame(seat * above));
        weld(dom, self.seat, root, above);
        let humanoid = Value::Ref(Some(self.driver.humanoid.to_ref()));
        set(dom, self.seat, "Occupant", humanoid);
        self.driver.sit = true;
    }

    fn throttle(&self, dom: &mut Dom, share: f32) {
        let speed = Value::Vector2(Vector2(glam::Vec2::new(0.0, SPEED * share)));
        set(dom, self.engine, "PlaneVelocity", speed);
    }

    fn assert_free(&self, physics: &Physics) {
        let body = physics.body_of(self.chassis).unwrap();
        assert_eq!(physics.body_of(self.driver.root), Some(body));
        let rb = &physics.world.bodies[body];
        assert!(rb.is_enabled(), "the car's body was quarantined");
        assert!(rb.position().is_finite() && rb.linvel().is_finite() && rb.angvel().is_finite());
    }
}

#[test]
fn a_car_steered_by_align_orientation_drives_after_its_driver_sits() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let mut car = car(&mut dom, &mut physics, "AlignOrientation");
    car.throttle(&mut dom, 1.0);
    let heading = CFrame::angles(0.0, 0.5, 0.0);
    set(&mut dom, car.steering, "CFrame", Value::CFrame(heading));
    car.sit(&mut dom);
    frames(&mut dom, &mut physics, &car.driver, 1);
    car.assert_free(&physics);
    let state = physics.humanoid_state(car.driver.humanoid);
    assert_eq!(state, Some(State::Seated));

    frames(&mut dom, &mut physics, &car.driver, 60);
    car.assert_free(&physics);
    let turned = rotation(&dom, car.chassis);
    let ahead = heading.rotation * Vec3::NEG_Z;
    let off = (turned * Vec3::NEG_Z).angle_between(ahead);
    assert!(off < 0.02, "{off} radians off its heading");
    let v = velocity(&dom, car.chassis);
    assert!((v - ahead * SPEED).length() < 1.0, "{v}");
    let z = position(&dom, car.chassis).z;
    assert!(z < -10.0, "drove to {z}");
}

#[test]
fn a_car_steered_by_angular_velocity_drives_after_its_driver_sits() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let mut car = car(&mut dom, &mut physics, "AngularVelocity");
    car.throttle(&mut dom, 1.0);
    let rate = v3(0.0, 1.0, 0.0);
    set(&mut dom, car.steering, "AngularVelocity", rate);
    car.sit(&mut dom);
    frames(&mut dom, &mut physics, &car.driver, 1);
    car.assert_free(&physics);

    frames(&mut dom, &mut physics, &car.driver, 60);
    car.assert_free(&physics);
    let w = spin(&dom, car.chassis);
    assert!((w - Vec3::Y).length() < 0.05, "{w}");
    let ahead = rotation(&dom, car.chassis) * Vec3::NEG_Z;
    let turned = ahead.angle_between(Vec3::NEG_Z);
    assert!((turned - 1.0).abs() < 0.1, "turned {turned} radians");
    let v = velocity(&dom, car.chassis);
    assert!((v - ahead * SPEED).length() < 1.0, "{v}");

    car.throttle(&mut dom, 0.0);
    set(&mut dom, car.steering, "AngularVelocity", v3(0.0, 0.0, 0.0));
    frames(&mut dom, &mut physics, &car.driver, 30);
    let (v, w) = (velocity(&dom, car.chassis), spin(&dom, car.chassis));
    assert!(v.length() < 0.5 && w.length() < 0.05, "{v} {w}");
}

#[test]
fn a_standing_humanoid_turns_by_a_mover_on_its_root() {
    for class in ["AlignOrientation", "AngularVelocity"] {
        let mut dom = Dom::new();
        let mut physics = Physics::new();
        let mut driver = standing(&mut dom, &mut physics);
        driver.auto_rotate = false;
        let middle = attachment(&mut dom, driver.root, CFrame::IDENTITY);
        let ask = if class == "AlignOrientation" {
            ("CFrame", Value::CFrame(CFrame::angles(0.0, 1.0, 0.0)))
        } else {
            ("AngularVelocity", v3(0.0, 1.0, 0.0))
        };
        let mover = constrain(&mut dom, class, middle, None, &[ask]);
        set(&mut dom, mover, "MaxTorque", Value::Float32(STRONG));
        if class == "AlignOrientation" {
            set(&mut dom, mover, "Mode", Value::Enum(0));
        }
        frames(&mut dom, &mut physics, &driver, 30);
        let body = physics.body_of(driver.root).unwrap();
        assert!(physics.world.bodies[body].is_enabled(), "{class}");
        let turned = rotation(&dom, driver.root);
        let yaw = (turned * Vec3::NEG_Z).angle_between(Vec3::NEG_Z);
        assert!(yaw > 0.01, "{class}: turned {yaw} radians");
        let lean = (turned * Vec3::Y).angle_between(Vec3::Y);
        assert!(lean < 1e-3, "{class}: leans {lean} radians");
    }
}

#[test]
fn an_align_position_with_boundless_axes_keeps_its_part_moving() {
    let mut dom = Dom::new();
    let brick = block(&mut dom, Vec3::new(0.0, 1000.0, 0.0), false);
    let middle = attachment(&mut dom, brick, CFrame::IDENTITY);
    let boundless = f32::INFINITY;
    let align = constrain(
        &mut dom,
        "AlignPosition",
        middle,
        None,
        &[
            ("Mode", Value::Enum(0)),
            ("Position", v3(10.0, 1000.0, 0.0)),
            ("ForceLimitMode", Value::Enum(1)),
            ("MaxAxesForce", v3(boundless, boundless, boundless)),
        ],
    );
    let mode = dom.enum_item_property(align, "ForceLimitMode");
    assert_eq!(mode, Some("PerAxis"));
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 3.0);
    let at = position(&dom, brick);
    assert!((at - Vec3::new(10.0, 1000.0, 0.0)).length() < 0.1, "{at}");
}

#[test]
fn sitting_into_a_moving_car_keeps_its_speed() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let mut car = car(&mut dom, &mut physics, "AngularVelocity");
    set(&mut dom, car.steering, "Enabled", Value::Bool(false));
    car.throttle(&mut dom, 1.0);
    frames(&mut dom, &mut physics, &car.driver, 30);
    set(&mut dom, car.engine, "Enabled", Value::Bool(false));
    frames(&mut dom, &mut physics, &car.driver, 1);
    car.sit(&mut dom);
    let along = v3(0.0, 0.0, -SPEED);
    set(&mut dom, car.driver.root, "AssemblyLinearVelocity", along);
    frames(&mut dom, &mut physics, &car.driver, 1);
    car.assert_free(&physics);
    let v = velocity(&dom, car.chassis);
    assert!((v.z + SPEED).abs() < 0.5, "{v}");
}

#[test]
fn only_the_free_axes_have_inertia() {
    let turn = Mat3::from_euler(glam::EulerRot::XYZ, 0.4, -0.7, 1.1);
    let whole = turn * Mat3::from_diagonal(Vec3::new(0.5, 0.02, 0.1)) * turn.transpose();
    for size in [1e-16, 1.0, 1e6] {
        for free in 0..8 {
            let axis = |i: usize| f32::from(u8::from(free & (1 << i) != 0));
            let kept = Mat3::from_diagonal(Vec3::new(axis(0), axis(1), axis(2)));
            let give = kept * (whole * size) * kept;
            let inertia = inertia_of_free_axes(give);
            assert!(inertia.is_finite(), "{free:03b} at {size}: {inertia}");
            let undone = inertia * give;
            assert!(
                undone.abs_diff_eq(kept, 1e-3),
                "{free:03b} at {size}: {undone}"
            );
            assert_eq!(kept * inertia * kept, inertia, "{free:03b} at {size}");
        }
    }
}

#[derive(Clone, Default)]
struct Heard(Arc<Mutex<Vec<String>>>);

impl Visit for Heard {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            self.0.lock().unwrap().push(format!("{value:?}"));
        }
    }
}

impl Subscriber for Heard {
    fn enabled(&self, about: &Metadata<'_>) -> bool {
        about.target() == "physics"
    }

    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }

    fn record(&self, _: &Id, _: &Record<'_>) {}

    fn record_follows_from(&self, _: &Id, _: &Id) {}

    fn event(&self, event: &Event<'_>) {
        event.record(&mut self.clone());
    }

    fn enter(&self, _: &Id) {}

    fn exit(&self, _: &Id) {}
}

#[test]
fn a_quarantined_assembly_is_named_once_in_the_log() {
    let mut dom = Dom::new();
    let brick = block(&mut dom, Vec3::new(0.0, 1000.0, 0.0), false);
    dom.set_name(brick, "Kart".to_owned()).unwrap();
    let mut physics = Physics::new();
    let heard = Heard::default();
    tracing::subscriber::with_default(heard.clone(), || {
        run(&mut physics, &mut dom, 0.1);
        assert!(heard.0.lock().unwrap().is_empty());
        let body = physics.body_of(brick).unwrap();
        physics.world.bodies[body].set_linvel(Vec3::NAN, true);
        run(&mut physics, &mut dom, 0.5);
    });
    let heard = heard.0.lock().unwrap();
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert!(heard[0].starts_with("Workspace.Kart: "), "{heard:?}");
}

#[test]
fn a_light_knuckle_steers_the_heavy_wheel_it_carries() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let base = part(
        &mut dom,
        Vec3::new(0.0, 20.0, 0.0),
        Vec3::new(6.0, 1.0, 12.0),
        true,
    );
    let at = Vec3::new(4.5, 20.0, 0.0);
    let knuckle = part(&mut dom, at, Vec3::ONE, false);
    let wheel = part(&mut dom, at, Vec3::new(1.0, 4.0, 4.0), false);
    for p in [knuckle, wheel] {
        set(&mut dom, p, "CanCollide", Value::Bool(false));
    }
    let upright = CFrame::angles(0.0, 0.0, std::f32::consts::FRAC_PI_2);
    let beside = CFrame::from_position(Vec3::X * 4.5) * upright;
    let ends = [
        attachment(&mut dom, base, beside),
        attachment(&mut dom, knuckle, upright),
        attachment(&mut dom, knuckle, CFrame::IDENTITY),
        attachment(&mut dom, wheel, CFrame::IDENTITY),
    ];
    constrain(
        &mut dom,
        "HingeConstraint",
        ends[0],
        Some(ends[1]),
        &[
            ("ActuatorType", Value::Enum(2)),
            ("AngularSpeed", Value::Float32(4.0)),
            ("ServoMaxTorque", Value::Float32(1e6)),
            ("TargetAngle", Value::Float32(25.0)),
        ],
    );
    constrain(
        &mut dom,
        "HingeConstraint",
        ends[2],
        Some(ends[3]),
        &[
            ("ActuatorType", Value::Enum(1)),
            ("AngularVelocity", Value::Float32(12.0)),
            ("MotorMaxTorque", Value::Float32(40000.0)),
        ],
    );
    physics.sync(&mut dom);
    run(&mut physics, &mut dom, 1.0);
    let axle = rotation(&dom, wheel).x_axis;
    let angle = axle.angle_between(Vec3::X).to_degrees();
    assert!((angle - 25.0).abs() < 2.0, "{angle}");
    assert!((position(&dom, wheel) - at).length() < 0.1);
    let rb = &physics.world.bodies[physics.body_of(knuckle).unwrap()];
    let inertia = rb.mass_properties().local_mprops.principal_inertia();
    let inertia = inertia.max_element();
    assert!(rb.mass() < 2.0, "{}", rb.mass());
    assert!((5.0..20.0).contains(&inertia), "{inertia}");
}

fn parked(dom: &mut Dom, count: usize) -> Vec<InstanceId> {
    cars(dom, count, 2.5, 4.0)
}

fn cars(dom: &mut Dom, count: usize, beside: f32, ahead: f32) -> Vec<InstanceId> {
    part(
        dom,
        Vec3::new(0.0, -0.5, 0.0),
        Vec3::new(2000.0, 1.0, 100.0),
        true,
    );
    let turned = CFrame {
        position: Vec3::ZERO,
        rotation: Mat3::from_rotation_y(std::f32::consts::FRAC_PI_2),
    };
    let mut wheels = Vec::new();
    for car in 0..count {
        let at = Vec3::new(car as f32 * 20.0 - 500.0, 2.0, 0.0);
        let seat = part_of(dom, "VehicleSeat", at, Vec3::new(4.0, 1.0, 10.0), false);
        for (x, z) in [(-1.0, -ahead), (1.0, -ahead), (-1.0, ahead), (1.0, ahead)] {
            let size = Vec3::new(1.0, 4.0, 4.0);
            let wheel = part(dom, at + Vec3::new(beside * x, 0.0, z), size, false);
            let held = |cf: CFrame, x: f32| CFrame {
                position: Vec3::new(x, 0.0, z),
                ..cf
            };
            child(
                dom,
                "Rotate",
                seat,
                &[
                    ("Part0", Value::Ref(Some(seat.to_ref()))),
                    ("Part1", Value::Ref(Some(wheel.to_ref()))),
                    ("C0", Value::CFrame(held(turned, (beside - 0.5) * x))),
                    (
                        "C1",
                        Value::CFrame(CFrame {
                            position: Vec3::new(-0.5 * x, 0.0, 0.0),
                            ..turned
                        }),
                    ),
                ],
            );
            wheels.push(wheel);
        }
    }
    wheels
}

#[test]
fn parked_cars_visit_no_joints_until_one_changes() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let wheels = parked(&mut dom, 50);
    run(&mut physics, &mut dom, 0.5);
    let held = physics
        .vehicles
        .values()
        .map(|v| v.wheels.len())
        .sum::<usize>();
    assert_eq!(held, 200);
    physics.wheel_visits.set(0);
    run(&mut physics, &mut dom, 0.5);
    assert_eq!(physics.wheel_visits.get(), 0);
    set(&mut dom, wheels[0], "Size", v3(1.0, 6.0, 6.0));
    run(&mut physics, &mut dom, 0.1);
    assert_eq!(physics.wheel_visits.get(), 4);
}

#[test]
fn a_change_to_a_wheels_own_assembly_leaves_it_driven() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let wheels = parked(&mut dom, 1);
    let caps = wheels
        .iter()
        .map(|&wheel| {
            let at = dom.cframe_property(wheel, "CFrame").unwrap().position;
            let cap = part(&mut dom, at, Vec3::splat(0.4), false);
            child(
                &mut dom,
                "WeldConstraint",
                cap,
                &[
                    ("Part0", Value::Ref(Some(wheel.to_ref()))),
                    ("Part1", Value::Ref(Some(cap.to_ref()))),
                ],
            );
            cap
        })
        .collect::<Vec<_>>();
    run(&mut physics, &mut dom, 0.5);
    for cap in caps {
        set(&mut dom, cap, "Size", v3(0.5, 0.5, 0.5));
    }
    run(&mut physics, &mut dom, 0.1);
    let seat = dom.instances_of(
        rook_reflection::database()
            .class_by_name("VehicleSeat")
            .unwrap()
            .id,
    );
    let seat = seat.unwrap().into_iter().next().unwrap();
    let start = dom.cframe_property(seat, "CFrame").unwrap().position;
    set(&mut dom, seat, "Throttle", Value::Int32(1));
    run(&mut physics, &mut dom, 1.0);
    let gone = dom.cframe_property(seat, "CFrame").unwrap().position - start;
    assert!(gone.length() > 3.0, "{gone:?}");
}

#[test]
fn a_destroyed_seat_reports_no_hinges() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    parked(&mut dom, 1);
    run(&mut physics, &mut dom, 0.5);
    let seat = *physics.vehicles.keys().next().unwrap();
    let detected = |dom: &Dom| dom.number_property(seat, "AreHingesDetected");
    assert_eq!(detected(&dom), Some(4.0));
    dom.destroy(seat).unwrap();
    run(&mut physics, &mut dom, 0.1);
    assert_eq!(detected(&dom), Some(0.0));
}

#[test]
fn a_steering_seat_with_any_turn_speed_holds_its_inner_wheels() {
    for (turn_speed, held) in [(0.0, 0), (0.25, 2), (1.0, 2)] {
        let mut dom = Dom::new();
        let mut physics = Physics::new();
        let wheels = cars(&mut dom, 1, 3.5, 6.0);
        weightless(&mut dom);
        let home = dom.parent(wheels[0]).unwrap();
        for part in dom.children(home).to_vec() {
            if dom.bool_property(part, "Anchored") == Some(true) {
                set(&mut dom, part, "CanCollide", Value::Bool(false));
            }
        }
        run(&mut physics, &mut dom, 1.0 / 60.0);
        let seat = *physics.vehicles.keys().next().unwrap();
        set(&mut dom, seat, "TurnSpeed", Value::Float32(turn_speed));
        set(&mut dom, seat, "Throttle", Value::Int32(1));
        set(&mut dom, seat, "Steer", Value::Int32(1));
        run(&mut physics, &mut dom, 0.3);
        let spin = |part| {
            let body = physics.body_of(part).unwrap();
            physics.world.bodies[body].angvel()
        };
        let still = wheels
            .iter()
            .filter(|&&wheel| (spin(wheel) - spin(seat)).length() < 1.0)
            .count();
        assert_eq!(still, held, "TurnSpeed {turn_speed}");
    }
}

#[test]
fn a_seat_that_cannot_turn_drives_at_its_max_speed_while_steered() {
    for (steer, speed) in [(0, 7.5), (1, 8.0), (-1, 8.0)] {
        let mut dom = Dom::new();
        let mut physics = Physics::new();
        let wheels = cars(&mut dom, 1, 3.5, 6.0);
        weightless(&mut dom);
        let home = dom.parent(wheels[0]).unwrap();
        for part in dom.children(home).to_vec() {
            if dom.bool_property(part, "Anchored") == Some(true) {
                set(&mut dom, part, "CanCollide", Value::Bool(false));
            }
        }
        run(&mut physics, &mut dom, 1.0 / 60.0);
        let seat = *physics.vehicles.keys().next().unwrap();
        set(&mut dom, seat, "MaxSpeed", Value::Float32(8.0));
        set(&mut dom, seat, "Torque", Value::Float32(10.0));
        set(&mut dom, seat, "TurnSpeed", Value::Float32(0.0));
        set(&mut dom, seat, "Throttle", Value::Int32(1));
        set(&mut dom, seat, "Steer", Value::Int32(steer));
        run(&mut physics, &mut dom, 0.5);
        let spin = |part| {
            let body = physics.body_of(part).unwrap();
            physics.world.bodies[body].angvel()
        };
        for &wheel in &wheels {
            let rolls = (spin(wheel) - spin(seat)).length() * 2.0;
            assert!((rolls - speed).abs() < 0.05, "Steer {steer}: {rolls}");
        }
    }
}
