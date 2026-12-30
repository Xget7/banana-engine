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
fn a_seat_drives_its_wheels_by_how_fast_the_car_goes() {
    let still = Vec3::ZERO;
    let back = |speed: f32| Vec3::Z * speed;
    for (going, yaw, throttle, steer, turn_speed, spun, left, right) in [
        (still, 0.0, 1, 0, 1.0, 0.0, 13.4, 13.4),
        (still, 0.0, -1, 0, 1.0, 0.0, -13.4, -13.4),
        (back(7.0), 0.0, 1, 0, 1.0, 0.0, 6.7, 6.7),
        (Vec3::X * 7.0, 0.0, 1, 0, 1.0, 0.0, 6.7, 6.7),
        (back(7.7), 0.0, 1, 0, 1.0, 10.0, 10.0, 10.0),
        (back(8.1), 0.0, 1, 0, 1.0, 10.0, 0.0, 0.0),
        (Vec3::new(6.0, 0.0, 6.0), 0.0, 1, 0, 1.0, 10.0, 0.0, 0.0),
        (still, 0.0, 1, 1, 1.0, 0.0, 18.9, 0.0),
        (still, 0.0, 1, -1, 4.0, 0.0, 0.0, 18.9),
        (still, 0.0, -1, 1, 1.0, 0.0, -18.9, 0.0),
        (still, 0.0, 0, 1, 1.0, 0.0, 18.9, -18.9),
        (back(7.7), 0.0, 1, 1, 1.0, 0.0, 18.9, 0.0),
        (back(8.1), 0.0, 1, 1, 1.0, 10.0, 0.0, 0.0),
        (still, 0.0, 1, 1, 0.0, 0.0, 13.4, 13.4),
        (still, 0.0, -1, 1, 0.0, 0.0, -13.4, 13.4),
        (still, 0.0, 1, 0, 1.0, 50.0, 63.4, 63.4),
        (still, 0.0, 0, 0, 1.0, 50.0, 36.6, 36.6),
        (still, 0.0, 0, 0, 1.0, 5.0, 1.3, 1.3),
        (still, 0.1, 1, 0, 1.0, 0.0, 20.1, 13.4),
        (still, -2.0, 1, 0, 1.0, 0.0, 13.4, 26.8),
        (still, 0.1, -1, 0, 1.0, 0.0, -13.4, -20.1),
        (still, 0.5, 1, 1, 1.0, 0.0, 16.4, 0.0),
        (still, 1.5, 1, 1, 1.0, 0.0, 9.5, 9.5),
        (still, 1.5, 0, 1, 1.0, 0.0, 0.0, 0.0),
    ] {
        let mut dom = Dom::new();
        let mut physics = Physics::new();
        let wheels = cars(&mut dom, 1, 3.5, 6.0);
        weightless(&mut dom);
        let home = dom.parent(wheels[0]).unwrap();
        for part in dom.children(home).to_vec() {
            set(&mut dom, part, "CanCollide", Value::Bool(false));
            let light = dom.bool_property(part, "Anchored") != Some(true);
            if light && !wheels.contains(&part) {
                set(&mut dom, part, "Size", v3(6.0, 6.0, 40.0));
            }
        }
        run(&mut physics, &mut dom, 1.0 / 60.0);
        let seat = *physics.vehicles.keys().next().unwrap();
        let middle = physics.world.bodies[physics.body_of(seat).unwrap()].center_of_mass();
        for (part, turning) in wheels.iter().map(|&w| (w, spun)).chain([(seat, 0.0)]) {
            let body = physics.body_of(part).unwrap();
            let body = &mut physics.world.bodies[body];
            let round = (Vec3::Y * yaw).cross(body.center_of_mass() - middle);
            body.set_linvel(going + round, true);
            body.set_angvel(Vec3::X * turning + Vec3::Y * yaw, true);
        }
        set(&mut dom, seat, "MaxSpeed", Value::Float32(8.0));
        set(&mut dom, seat, "Torque", Value::Float32(1.0));
        set(&mut dom, seat, "TurnSpeed", Value::Float32(turn_speed));
        set(&mut dom, seat, "Throttle", Value::Int32(throttle));
        set(&mut dom, seat, "Steer", Value::Int32(steer));
        run(&mut physics, &mut dom, 0.4);
        let right_side = physics.world.bodies[physics.body_of(seat).unwrap()].rotation() * Vec3::X;
        let spin = |part| {
            let body = physics.body_of(part).unwrap();
            physics.world.bodies[body].angvel().dot(right_side)
        };
        let found = [spin(wheels[0]) - spin(seat), spin(wheels[1]) - spin(seat)];
        for (found, wanted) in found.into_iter().zip([left, right]) {
            assert!(
                (found - wanted).abs() < 1.5,
                "{going} yaw {yaw} throttle {throttle} steer {steer}/{turn_speed}: {found} for {wanted}"
            );
        }
    }
}

#[test]
fn a_car_glides_on_wheels_a_strong_brake_shakes() {
    for (torque, least, most) in [(1.0, 0.0, 1.0), (8.0, 4.0, 11.0)] {
        let mut dom = Dom::new();
        let mut physics = Physics::new();
        let wheels = cars(&mut dom, 1, 3.5, 6.0);
        for &wheel in &wheels {
            set(&mut dom, wheel, "Shape", Value::Enum(2));
        }
        run(&mut physics, &mut dom, 0.5);
        let seat = *physics.vehicles.keys().next().unwrap();
        for part in wheels.iter().copied().chain([seat]) {
            let body = physics.body_of(part).unwrap();
            physics.world.bodies[body].set_linvel(Vec3::Z * 30.0, true);
        }
        set(&mut dom, seat, "MaxSpeed", Value::Float32(0.0));
        set(&mut dom, seat, "Torque", Value::Float32(torque));
        set(&mut dom, seat, "TurnSpeed", Value::Float32(1.0));
        set(&mut dom, seat, "Steer", Value::Int32(1));
        set(&mut dom, seat, "Throttle", Value::Int32(1));
        run(&mut physics, &mut dom, 1.0);
        let body = physics.body_of(seat).unwrap();
        let speed = physics.world.bodies[body].linvel().length();
        assert!((least..=most).contains(&speed), "torque {torque}: {speed}");
    }
}

#[test]
fn a_car_whose_sides_turn_against_each_other_spins_where_it_stands() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let ground = Vec3::new(200.0, 1.0, 200.0);
    part(&mut dom, Vec3::new(0.0, -0.5, 0.0), ground, true);
    let middle = Vec3::new(0.0, 2.0, 0.0);
    let body = part(&mut dom, middle, Vec3::new(5.8, 1.0, 14.0), false);
    for (side, z) in [(-1.0, -6.0), (1.0, -6.0), (-1.0, 6.0), (1.0, 6.0)] {
        let hub = Vec3::new(3.5 * side, 0.0, z);
        let wheel = part(&mut dom, middle + hub, Vec3::new(1.0, 4.0, 4.0), false);
        set(&mut dom, wheel, "Shape", Value::Enum(2));
        let on_body = attachment(&mut dom, body, CFrame::from_position(hub));
        let on_wheel = attachment(&mut dom, wheel, CFrame::IDENTITY);
        constrain(
            &mut dom,
            "HingeConstraint",
            on_body,
            Some(on_wheel),
            &[
                ("ActuatorType", Value::Enum(1)),
                ("MotorMaxTorque", Value::Float32(STRONG)),
                ("AngularVelocity", Value::Float32(7.5 * side)),
            ],
        );
    }
    run(&mut physics, &mut dom, 6.0);
    let handle = physics.body_of(body).unwrap();
    let car = &physics.world.bodies[handle];
    let (speed, yaw) = (car.linvel().length(), car.angvel().y.abs());
    assert!(speed < 1.0 && yaw > 0.8, "{speed} studs/s, {yaw} rad/s");
}

#[test]
fn a_steered_car_recovers_from_a_sideways_slide() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let wheels = cars(&mut dom, 1, 3.5, 6.0);
    for &wheel in &wheels {
        set(&mut dom, wheel, "Shape", Value::Enum(2));
    }
    run(&mut physics, &mut dom, 0.5);
    let seat = *physics.vehicles.keys().next().unwrap();
    set(&mut dom, seat, "Size", v3(4.0, 1.0, 16.0));
    set(&mut dom, seat, "MaxSpeed", Value::Float32(25.0));
    set(&mut dom, seat, "Torque", Value::Float32(8.0));
    set(&mut dom, seat, "TurnSpeed", Value::Float32(1.0));
    set(&mut dom, seat, "Steer", Value::Int32(1));
    set(&mut dom, seat, "Throttle", Value::Int32(1));
    let middle = position(&dom, seat);
    let yaw = Vec3::Y * 2.7;
    for part in wheels.iter().copied().chain([seat]) {
        let going = Vec3::new(-22.0, 0.0, 10.0) + yaw.cross(position(&dom, part) - middle);
        let turning = if part == seat {
            yaw
        } else {
            yaw + Vec3::X * 5.0
        };
        crate::assembly::set_velocity(&mut dom, part, "AssemblyLinearVelocity", going).unwrap();
        crate::assembly::set_velocity(&mut dom, part, "AssemblyAngularVelocity", turning).unwrap();
    }
    run(&mut physics, &mut dom, 4.0 / 3.0);
    let yaw = spin(&dom, seat).y;
    let speed = velocity(&dom, seat).dot(rotation(&dom, seat) * Vec3::Z);
    assert!(yaw.abs() < 1.8 && speed > 16.0, "yaw {yaw}, speed {speed}");
}
