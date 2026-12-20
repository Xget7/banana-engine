//! When assemblies sleep. Expected values were observed in Studio 0.745
//! (docs/behavior/physics/sleeping.md).

use glam::Vec3;
use rook_dom::{Dom, InstanceId};
use rook_types::{CustomPhysicalProperties, PhysicalProperties, Value};

use super::{block, child, floor, part, part_of, position, run, set, v3};
use crate::Physics;

fn frictionless(dom: &mut Dom, id: InstanceId) {
    let c = CustomPhysicalProperties::new(0.7, 0.0, 0.0, 100.0, 1.0, 1.0);
    let value = Value::PhysicalProperties(PhysicalProperties::Custom(c));
    set(dom, id, "CustomPhysicalProperties", value);
}

/// How fast a frictionless block set sliding at `speed` studs/s on a
/// frictionless floor slides a second and a half later.
fn slid(speed: f32) -> f32 {
    let mut dom = Dom::new();
    let ground = floor(&mut dom);
    let b = block(&mut dom, Vec3::new(0.0, 1.5, 0.0), false);
    frictionless(&mut dom, ground);
    frictionless(&mut dom, b);
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 1.0);
    let v = Value::Vector3(rook_types::Vector3(Vec3::new(speed, 0.0, 0.0)));
    set(&mut dom, b, "AssemblyLinearVelocity", v);
    run(&mut physics, &mut dom, 1.5);
    dom.vector3_property(b, "AssemblyLinearVelocity")
        .expect("a velocity")
        .x
}

/// A block sliding at 0.32 studs/s or less stops dead after half a
/// second; at 0.34 or more it slides on.
#[test]
fn slow_sliders_sleep_as_in_studio() {
    assert_eq!(slid(0.3), 0.0, "asleep");
    let on = slid(0.4);
    assert!((on - 0.4).abs() < 0.02, "slides on at {on}");
}

/// Whether a block drifting at 0.3 studs/s with gravity off, pushed
/// against its motion at `accel` studs/s², is ever at rest within 1.5 s.
fn pushed_sleeps(accel: f32) -> bool {
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    set(&mut dom, ws, "Gravity", Value::Float32(0.0));
    let b = block(&mut dom, Vec3::new(0.0, 1000.0, 0.0), false);
    let a = child(&mut dom, "Attachment", b, &[]);
    // A 2-stud block of plastic weighs 5.6; RelativeTo World.
    let force = [
        ("Attachment0", Value::Ref(Some(a.to_ref()))),
        ("Force", v3(-5.6 * accel, 0.0, 0.0)),
        ("ApplyAtCenterOfMass", Value::Bool(true)),
        ("RelativeTo", Value::Enum(2)),
    ];
    child(&mut dom, "VectorForce", b, &force);
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.1);
    set(&mut dom, b, "AssemblyLinearVelocity", v3(0.3, 0.0, 0.0));
    (0..15).any(|_| {
        run(&mut physics, &mut dom, 0.1);
        dom.vector3_property(b, "AssemblyLinearVelocity") == Some(Vec3::ZERO)
    })
}

/// However slow, an assembly speeding up or slowing down at 0.25 studs/s²
/// or more stays awake; at 0.24 or less it sleeps.
#[test]
fn accelerating_assemblies_stay_awake_as_in_studio() {
    assert!(pushed_sleeps(0.2), "asleep");
    assert!(!pushed_sleeps(0.3), "awake");
}

/// Assemblies a spring joins sleep once both rest, the spring holding one
/// up all the while: being awake isn't moving, so neither keeps the other
/// up (a parked car's body on its sprung wheels). One moving faster than
/// the neighbor threshold wakes the other (0.48 studs/s, creator-docs
/// physics/sleep-system.md).
#[test]
fn sprung_assemblies_sleep_at_rest_and_wake_each_other() {
    let mut dom = Dom::new();
    let at = |y: f32| Value::CFrame(rook_types::CFrame::from_position(Vec3::new(0.0, y, 0.0)));
    let joined =
        |dom: &mut Dom, class: &str, on: [(InstanceId, f32); 2], props: &[(&str, Value)]| {
            let [a0, a1] = on.map(|(part, y)| child(dom, "Attachment", part, &[("CFrame", at(y))]));
            let mut all = vec![
                ("Attachment0", Value::Ref(Some(a0.to_ref()))),
                ("Attachment1", Value::Ref(Some(a1.to_ref()))),
            ];
            all.extend(props.iter().cloned());
            child(dom, class, on[0].0, &all);
        };
    // A rod from an anchored base holds one block, and a spring from that
    // one holds another: its weight (5.6 × 196.2) stretches the spring by 1.
    let base = block(&mut dom, Vec3::new(0.0, 1000.0, 0.0), true);
    let held = block(&mut dom, Vec3::new(0.0, 995.0, 0.0), false);
    let sprung = block(&mut dom, Vec3::new(0.0, 990.0, 0.0), false);
    let rod = [("Length", Value::Float32(3.0))];
    joined(&mut dom, "RodConstraint", [(base, -1.0), (held, 1.0)], &rod);
    let spring = [
        ("Stiffness", Value::Float32(1098.72)),
        ("Damping", Value::Float32(50.0)),
        ("FreeLength", Value::Float32(2.0)),
    ];
    joined(
        &mut dom,
        "SpringConstraint",
        [(held, -1.0), (sprung, 1.0)],
        &spring,
    );
    let mut physics = Physics::new();
    let asleep =
        |physics: &Physics, p| physics.world.bodies[physics.body_of(p).unwrap()].is_sleeping();
    run(&mut physics, &mut dom, 4.0);
    assert!(asleep(&physics, held), "the held block at rest");
    assert!(asleep(&physics, sprung), "the sprung block at rest");
    set(
        &mut dom,
        sprung,
        "AssemblyLinearVelocity",
        v3(0.0, -2.0, 0.0),
    );
    run(&mut physics, &mut dom, 0.1);
    assert!(!asleep(&physics, held), "pulled by its moving neighbor");
}

/// A body on four sprung arms, each hinged to it and standing on the floor
/// by a foot: a parked car's suspension. Returns the body and the arms.
fn sprung_car(dom: &mut Dom) -> (InstanceId, Vec<InstanceId>) {
    let cf = |p: Vec3| Value::CFrame(rook_types::CFrame::from_position(p));
    // An attachment's X axis is its hinge's: along the car, the world's Z.
    let along = |p: Vec3| {
        let turn = rook_types::CFrame::angles(0.0, -std::f32::consts::FRAC_PI_2, 0.0);
        Value::CFrame(rook_types::CFrame::from_position(p) * turn)
    };
    let pair = |a: InstanceId, b: InstanceId| {
        [
            ("Attachment0", Value::Ref(Some(a.to_ref()))),
            ("Attachment1", Value::Ref(Some(b.to_ref()))),
        ]
    };
    floor(dom);
    let body = part(
        dom,
        Vec3::new(0.0, 2.0, 0.0),
        Vec3::new(4.0, 1.0, 8.0),
        false,
    );
    let mut arms = Vec::new();
    for (sx, sz) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let z = sz * 3.0;
        let arm = part(
            dom,
            Vec3::new(sx * 3.75, 2.0, z),
            Vec3::new(3.0, 1.0, 2.0),
            false,
        );
        let foot = part(
            dom,
            Vec3::new(sx * 4.75, 1.0, z),
            Vec3::new(1.0, 1.0, 2.0),
            false,
        );
        let weld = [
            ("Part0", Value::Ref(Some(arm.to_ref()))),
            ("Part1", Value::Ref(Some(foot.to_ref()))),
            ("C0", cf(Vec3::new(sx, -1.0, 0.0))),
        ];
        child(dom, "Weld", arm, &weld);
        let h0 = child(
            dom,
            "Attachment",
            body,
            &[("CFrame", along(Vec3::new(sx * 2.0, 0.0, z)))],
        );
        let h1 = child(
            dom,
            "Attachment",
            arm,
            &[("CFrame", along(Vec3::new(sx * -1.75, 0.0, 0.0)))],
        );
        child(dom, "HingeConstraint", body, &pair(h0, h1));
        let s0 = child(
            dom,
            "Attachment",
            body,
            &[("CFrame", cf(Vec3::new(sx * 4.0, 2.0, z)))],
        );
        let s1 = child(
            dom,
            "Attachment",
            arm,
            &[("CFrame", cf(Vec3::new(sx * 0.25, 0.5, 0.0)))],
        );
        let mut spring = pair(s0, s1).to_vec();
        spring.extend([
            ("Stiffness", Value::Float32(2750.0)),
            ("Damping", Value::Float32(200.0)),
            ("FreeLength", Value::Float32(2.0)),
        ]);
        child(dom, "SpringConstraint", body, &spring);
        arms.push(arm);
    }
    (body, arms)
}

/// A sprung, hinged mechanism standing on the floor comes to rest and
/// sleeps, body and arms.
#[test]
fn a_parked_suspension_sleeps() {
    let mut dom = Dom::new();
    let (body, arms) = sprung_car(&mut dom);
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 6.0);
    let asleep = |p| physics.world.bodies[physics.body_of(p).unwrap()].is_sleeping();
    let y = position(&dom, body).y;
    assert!((1.0..3.0).contains(&y), "standing on its feet: {y}");
    assert!(asleep(body), "the body");
    assert!(arms.iter().all(|&a| asleep(a)), "the arms");
}

/// A seated VehicleSeat keeps its assembly awake (creator-docs sleep
/// system), while an empty VehicleSeat and an occupied plain Seat sleep
/// like any resting part.
#[test]
fn a_seated_vehicle_seat_keeps_its_assembly_awake() {
    let mut dom = Dom::new();
    floor(&mut dom);
    let ws = dom.find_service("Workspace").unwrap();
    let humanoid = child(&mut dom, "Humanoid", ws, &[]);
    let seat = |dom: &mut Dom, class: &str, x: f32| {
        part_of(dom, class, Vec3::new(x, 1.5, 0.0), Vec3::splat(2.0), false)
    };
    let occupied = seat(&mut dom, "VehicleSeat", 0.0);
    let empty = seat(&mut dom, "VehicleSeat", 4.0);
    let plain = seat(&mut dom, "Seat", 8.0);
    let occupy = |dom: &mut Dom, seat: InstanceId| {
        set(dom, seat, "Occupant", Value::Ref(Some(humanoid.to_ref())));
    };
    occupy(&mut dom, occupied);
    occupy(&mut dom, plain);
    let mut physics = Physics::new();
    let asleep =
        |physics: &Physics, p| physics.world.bodies[physics.body_of(p).unwrap()].is_sleeping();
    run(&mut physics, &mut dom, 1.5);
    assert!(!asleep(&physics, occupied), "seated VehicleSeat asleep");
    assert!(asleep(&physics, empty), "empty VehicleSeat awake");
    assert!(asleep(&physics, plain), "occupied plain Seat awake");
    run(&mut physics, &mut dom, 2.0);
    assert!(
        !asleep(&physics, occupied),
        "seated VehicleSeat slept later"
    );
    // Leaving clears Occupant, and the assembly sleeps again.
    set(&mut dom, occupied, "Occupant", Value::Ref(None));
    run(&mut physics, &mut dom, 1.5);
    assert!(
        asleep(&physics, occupied),
        "VehicleSeat awake after its driver left"
    );
}

/// What a solver leaves moving in a mechanism at rest isn't acceleration.
/// A parked car's parts read 0.003 studs/s and change by up to 0.017 from
/// one 240 Hz step to the next (seen in a place's sprung, hinged car, which
/// never slept); told over a single step that is up to 4 studs/s², and
/// over a tenth of a second it is none. The car's own solve isn't rebuilt
/// here: a block on the floor is nudged that much each frame instead.
#[test]
fn step_to_step_noise_is_not_acceleration() {
    let mut dom = Dom::new();
    floor(&mut dom);
    let b = block(&mut dom, Vec3::new(0.0, 1.5, 0.0), false);
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.2);
    let h = physics.body_of(b).unwrap();
    for frame in 0..120 {
        let nudge = if frame % 2 == 0 { 0.017 } else { -0.017 };
        // Left asleep once it sleeps, as the solver leaves a sleeping body.
        let rb = &mut physics.world.bodies[h];
        if !rb.is_sleeping() {
            rb.set_linvel(rapier3d::math::Vector::new(nudge, 0.0, 0.0), false);
        }
        run(&mut physics, &mut dom, 1.0 / 60.0);
    }
    assert!(physics.world.bodies[h].is_sleeping());
}
