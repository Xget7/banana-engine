//! The Humanoid controller in a world of its own (Rook's controller; the
//! numbers fitted to Studio are checked in rook-engine's movement tests).

use super::*;
use crate::humanoid::{Bystander, Drive, Report, State};

/// Where a Humanoid's root walking up a staircase is every 0.05 s for
/// 1 s, stepped in frames `hz` times a second.
fn climb_stairs(hz: u32) -> Vec<Vec3> {
    let mut dom = Dom::new();
    floor(&mut dom);
    for (i, top) in [0.9, 1.3, 1.7].into_iter().enumerate() {
        let z = -4.0 - 2.0 * i as f32;
        part(
            &mut dom,
            Vec3::new(0.0, top - 0.5, z - 5.0),
            Vec3::new(8.0, 1.0, 10.0),
            true,
        );
    }
    let ws = dom.get_service("Workspace").unwrap();
    let model = child(&mut dom, "Model", ws, &[]);
    let humanoid = child(&mut dom, "Humanoid", model, &[]);
    let root = part(
        &mut dom,
        Vec3::new(0.0, 3.5, 2.0),
        Vec3::new(2.0, 2.0, 1.0),
        false,
    );
    dom.set_parent(root, Some(model)).unwrap();
    let drive = Drive {
        humanoid,
        root,
        root_size: Vec3::new(2.0, 2.0, 1.0),
        standing_height: 3.0,
        r6: false,
        torso: true,
        walk: Vec3::new(0.0, 0.0, -16.0),
        walk_speed: 16.0,
        jump: false,
        jump_speed: 50.0,
        client: false,
        played: false,
        max_slope: 89f32.to_radians(),
        auto_rotate: true,
        face: None,
        platform_stand: false,
        seated: false,
        sit: false,
        dead: false,
        anchored: false,
        disabled: 0,
        evaluate: true,
    };
    let mut physics = Physics::new();
    let mut path = Vec::new();
    let per_sample = hz / 20;
    for frame in 1..=hz {
        physics.sync(&mut dom);
        physics.drive_humanoids(vec![drive.clone()]);
        physics.step(1.0 / f64::from(hz));
        physics.write_back(&mut dom);
        if frame % per_sample == 0 {
            path.push(position(&dom, root));
        }
    }
    path
}

/// The controller feels the floor every 240 Hz step, so a walk up stairs
/// takes the same path at any frame rate. Felt once a frame, the steps of
/// a 20 Hz frame steered by a floor up to 50 ms old.
#[test]
fn a_walk_is_the_same_at_any_frame_rate() {
    let fast = climb_stairs(60);
    let slow = climb_stairs(20);
    assert!(fast.last().unwrap().y > 4.5, "climbed: {:?}", fast.last());
    let worst = fast
        .iter()
        .zip(&slow)
        .map(|(a, b)| (*a - *b).length())
        .fold(0.0, f32::max);
    assert!(worst < 1e-3, "paths differ by up to {worst} studs");
}

/// A Humanoid standing still on the floor, stepped a little to settle it.
pub(super) fn standing(dom: &mut Dom, physics: &mut Physics) -> Drive {
    floor(dom);
    let ws = dom.get_service("Workspace").unwrap();
    let model = child(dom, "Model", ws, &[]);
    let humanoid = child(dom, "Humanoid", model, &[]);
    let size = Vec3::new(2.0, 2.0, 1.0);
    let root = part(dom, Vec3::new(0.0, 3.5, 0.0), size, false);
    dom.set_parent(root, Some(model)).unwrap();
    let drive = Drive {
        humanoid,
        root,
        root_size: size,
        standing_height: 3.0,
        r6: false,
        torso: true,
        walk: Vec3::ZERO,
        walk_speed: 16.0,
        jump: false,
        jump_speed: 50.0,
        client: false,
        played: false,
        max_slope: 89f32.to_radians(),
        auto_rotate: true,
        face: None,
        platform_stand: false,
        seated: false,
        sit: false,
        dead: false,
        anchored: false,
        disabled: 0,
        evaluate: true,
    };
    frames(dom, physics, &drive, 6);
    drive
}

/// Run `count` 60 Hz frames, as a DataModel does.
pub(super) fn frames(
    dom: &mut Dom,
    physics: &mut Physics,
    drive: &Drive,
    count: u32,
) -> Vec<Report> {
    let mut reports = Vec::new();
    for _ in 0..count {
        physics.sync(dom);
        physics.drive_humanoids(vec![drive.clone()]);
        physics.step(1.0 / 60.0);
        physics.write_back(dom);
        for (name, value) in [
            ("Jump", drive.jump),
            ("Sit", drive.sit),
            ("PlatformStand", drive.platform_stand),
        ] {
            set(dom, drive.humanoid, name, Value::Bool(value));
        }
        reports = physics.advance_humanoids(dom, |_| drive.disabled);
    }
    reports
}

fn entered(dom: &mut Dom, physics: &mut Physics, drive: &Drive, count: u32) -> Vec<State> {
    let mut states = Vec::new();
    for _ in 0..count {
        for report in frames(dom, physics, drive, 1) {
            states.extend(report.changes.iter().map(|&(_, new)| new));
        }
    }
    states
}

#[test]
fn a_walk_gains_speed_in_proportion_to_the_mass_it_moves() {
    for (torso, after_five) in [(0, 13.7), (1, 16.0), (2, 16.0)] {
        let mut dom = Dom::new();
        let mut physics = Physics::new();
        let mut drive = standing(&mut dom, &mut physics);
        for _ in 0..torso {
            let at = position(&dom, drive.root);
            let body = part(&mut dom, at, drive.root_size, false);
            let model = dom.parent(drive.root).unwrap();
            dom.set_parent(body, Some(model)).unwrap();
            let ends = [
                ("Part0", Value::Ref(Some(drive.root.to_ref()))),
                ("Part1", Value::Ref(Some(body.to_ref()))),
            ];
            child(&mut dom, "WeldConstraint", drive.root, &ends);
        }
        frames(&mut dom, &mut physics, &drive, 30);
        drive.walk = Vec3::X * 16.0;
        let mut at = [0.0; 2];
        for x in &mut at {
            frames(&mut dom, &mut physics, &drive, 2);
            *x = position(&dom, drive.root).x;
        }
        frames(&mut dom, &mut physics, &drive, 1);
        let speed = (position(&dom, drive.root).x - at[1]) * 60.0;
        assert!(near(speed, after_five, 1.5), "{torso}: {speed}");
    }
}

#[test]
fn a_new_humanoid_in_the_air_falls_on_its_seventh_frame() {
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    let model = child(&mut dom, "Model", ws, &[]);
    let humanoid = child(&mut dom, "Humanoid", model, &[]);
    let size = Vec3::new(2.0, 2.0, 1.0);
    let root = part(&mut dom, Vec3::new(0.0, 500.0, 0.0), size, false);
    dom.set_parent(root, Some(model)).unwrap();
    let drive = Drive {
        humanoid,
        root,
        root_size: size,
        standing_height: 3.0,
        r6: false,
        torso: true,
        walk: Vec3::ZERO,
        walk_speed: 16.0,
        jump: false,
        jump_speed: 50.0,
        client: false,
        played: false,
        max_slope: 89f32.to_radians(),
        auto_rotate: true,
        face: None,
        platform_stand: false,
        seated: false,
        sit: false,
        dead: false,
        anchored: false,
        disabled: 0,
        evaluate: true,
    };
    let mut physics = Physics::new();
    let states: Vec<State> = (0..7)
        .map(|_| {
            frames(&mut dom, &mut physics, &drive, 1);
            physics.humanoid_state(drive.humanoid).unwrap()
        })
        .collect();
    assert_eq!(states[..6], [State::Running; 6]);
    assert_eq!(states[6], State::Freefall);
}

fn cube_rig(dom: &mut Dom, physics: &mut Physics, hip: f32, above: f32) -> Drive {
    let mut drive = standing(dom, physics);
    let ws = dom.get_service("Workspace").unwrap();
    let model = child(dom, "Model", ws, &[]);
    drive.humanoid = child(dom, "Humanoid", model, &[]);
    drive.root_size = Vec3::ONE;
    drive.standing_height = 0.5 + hip;
    drive.root = part(dom, Vec3::new(5.0, 0.5 + above, 0.0), Vec3::ONE, false);
    dom.set_parent(drive.root, Some(model)).unwrap();
    drive
}

#[test]
fn a_root_resting_on_the_floor_rises_to_its_hip_height() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let drive = cube_rig(&mut dom, &mut physics, 0.2, 0.5);
    frames(&mut dom, &mut physics, &drive, 60);
    assert_eq!(physics.humanoid_state(drive.humanoid), Some(State::Running));
    assert!(near(position(&dom, drive.root).y, 1.2, 0.05));
}

#[test]
fn a_humanoid_without_legs_never_lands() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let drive = cube_rig(&mut dom, &mut physics, 0.0, 3.5);
    for _ in 0..60 {
        frames(&mut dom, &mut physics, &drive, 1);
        assert_ne!(physics.humanoid_state(drive.humanoid), Some(State::Landed));
    }
}

#[test]
fn a_new_humanoid_falling_toward_a_floor_is_not_held_up_by_it_early() {
    let mut dom = Dom::new();
    floor(&mut dom);
    let ws = dom.get_service("Workspace").unwrap();
    let model = child(&mut dom, "Model", ws, &[]);
    let humanoid = child(&mut dom, "Humanoid", model, &[]);
    let size = Vec3::new(1.0, 1.0, 1.0);
    let root = part(&mut dom, Vec3::new(0.0, 5.0, 0.0), size, false);
    dom.set_parent(root, Some(model)).unwrap();
    let drive = Drive {
        humanoid,
        root,
        root_size: size,
        standing_height: 0.5,
        r6: false,
        torso: true,
        walk: Vec3::ZERO,
        walk_speed: 16.0,
        jump: false,
        jump_speed: 50.0,
        client: false,
        played: false,
        max_slope: 89f32.to_radians(),
        auto_rotate: true,
        face: None,
        platform_stand: false,
        seated: false,
        sit: false,
        dead: false,
        anchored: false,
        disabled: 0,
        evaluate: true,
    };
    let mut physics = Physics::new();
    let states: Vec<State> = (0..7)
        .map(|_| {
            frames(&mut dom, &mut physics, &drive, 1);
            physics.humanoid_state(drive.humanoid).unwrap()
        })
        .collect();
    assert_eq!(states[..6], [State::Running; 6]);
    assert_eq!(states[6], State::Freefall);
}

/// Lean `root` over by `degrees`, as a script setting its CFrame does.
fn lean_over(dom: &mut Dom, root: InstanceId, degrees: f32) {
    let at = position(dom, root);
    let mut cf = CFrame::angles(degrees.to_radians(), 0.0, 0.0);
    cf.position = at;
    set(dom, root, "CFrame", Value::CFrame(cf));
}

/// How far `root` leans off vertical, in degrees.
fn lean(dom: &Dom, root: InstanceId) -> f32 {
    let cf = dom.cframe_property(root, "CFrame").unwrap();
    cf.up_vector().0.angle_between(Vec3::Y).to_degrees()
}

/// A Humanoid turning on the spot carrying something heavy off to one
/// side, as a tool or a hat is: Rapier's gyroscopic pass turns a spin about
/// Y into spin about X and Z whatever the body's locks say, so each turn
/// used to leave a little lean that the lock then kept for good.
#[test]
fn turning_with_a_weight_off_to_one_side_leaves_no_lean() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let mut drive = standing(&mut dom, &mut physics);
    let root = drive.root;
    let beside = Vec3::new(2.5, 1.5, 1.0);
    let at = position(&dom, root) + beside;
    let held = part(&mut dom, at, Vec3::ONE, false);
    child(
        &mut dom,
        "Weld",
        root,
        &[
            ("Part0", Value::Ref(Some(root.to_ref()))),
            ("Part1", Value::Ref(Some(held.to_ref()))),
            ("C0", Value::CFrame(CFrame::from_position(beside))),
        ],
    );
    for frame in 0..600 {
        let (x, z) = (frame as f32 * 0.2).sin_cos();
        drive.walk = Vec3::new(x, 0.0, z) * 16.0;
        frames(&mut dom, &mut physics, &drive, 1);
    }
    let lean = lean(&dom, root);
    assert!(lean < 0.01, "leaning {lean} degrees");
}

#[test]
fn a_leaning_humanoid_rights_itself() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let drive = standing(&mut dom, &mut physics);
    let at = position(&dom, drive.root);
    lean_over(&mut dom, drive.root, 40.0);
    frames(&mut dom, &mut physics, &drive, 6);
    let lean = lean(&dom, drive.root);
    assert!(lean < 1.0, "still leaning {lean} degrees");
    let moved = (position(&dom, drive.root) - at).length();
    assert!(moved < 0.1, "moved {moved} studs");
    assert_eq!(physics.humanoid_state(drive.humanoid), Some(State::Running));
}

#[test]
fn a_humanoid_leans_under_a_torque_as_far_as_studios_does() {
    for (density, torque, leans) in [
        (0.7, Vec3::X * 1500.0, 13.415),
        (0.7, Vec3::Z * 1500.0, 8.338),
        (7.9375, Vec3::X * 2645.8, 2.068),
        (8.0, Vec3::X * 2666.7, 1.637),
    ] {
        let mut dom = Dom::new();
        let mut physics = Physics::new();
        let drive = standing(&mut dom, &mut physics);
        let made = rook_types::CustomPhysicalProperties::new(density, 0.3, 0.5, 1.0, 1.0, 1.0);
        let made = rook_types::PhysicalProperties::Custom(made);
        let made = Value::PhysicalProperties(made);
        set(&mut dom, drive.root, "CustomPhysicalProperties", made);
        let at = child(&mut dom, "Attachment", drive.root, &[]);
        child(
            &mut dom,
            "Torque",
            drive.root,
            &[
                ("Attachment0", Value::Ref(Some(at.to_ref()))),
                ("RelativeTo", Value::Enum(2)),
                ("Torque", v3(torque.x, torque.y, torque.z)),
            ],
        );
        frames(&mut dom, &mut physics, &drive, 60);
        let lean = lean(&dom, drive.root);
        assert!(
            (lean - leans).abs() < 0.2,
            "{density} {torque}: leaning {lean} degrees"
        );
    }
}

#[test]
fn a_humanoid_walking_into_a_wall_leans_until_its_root_touches_too() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let mut drive = standing(&mut dom, &mut physics);
    let heavy = rook_types::CustomPhysicalProperties::new(3.29, 0.3, 0.5, 1.0, 1.0, 1.0);
    let heavy = rook_types::PhysicalProperties::Custom(heavy);
    set(
        &mut dom,
        drive.root,
        "CustomPhysicalProperties",
        Value::PhysicalProperties(heavy),
    );
    let above = Vec3::Y * 1.674;
    let at = position(&dom, drive.root) + above;
    let head = part(&mut dom, at, Vec3::splat(1.159), false);
    child(
        &mut dom,
        "Weld",
        drive.root,
        &[
            ("Part0", Value::Ref(Some(drive.root.to_ref()))),
            ("Part1", Value::Ref(Some(head.to_ref()))),
            ("C0", Value::CFrame(CFrame::from_position(above))),
        ],
    );
    part(
        &mut dom,
        Vec3::new(4.0, 4.0, 0.0),
        Vec3::new(4.0, 8.0, 20.0),
        true,
    );
    drive.walk = Vec3::X * 16.0;
    frames(&mut dom, &mut physics, &drive, 90);
    let x = position(&dom, drive.root).x;
    let face = 2.0;
    assert!(
        (face - x - 0.537).abs() < 0.01,
        "root {} from the wall",
        face - x
    );
    let lean = lean(&dom, drive.root);
    assert!((lean - 2.2).abs() < 0.4, "leaning {lean} degrees");
}

#[test]
fn a_fallen_humanoid_turns_before_lifting_and_brakes_as_it_stands() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let drive = standing(&mut dom, &mut physics);
    let height = position(&dom, drive.root).y;
    lean_over(&mut dom, drive.root, 90.0);
    physics.change_humanoid_state(drive.humanoid, State::GettingUp);
    physics.advance_humanoids(&dom, |_| 0);
    frames(&mut dom, &mut physics, &drive, 1);
    let angle = lean(&dom, drive.root);
    assert!((angle - 72.0).abs() < 1.0, "{angle}");
    assert!(position(&dom, drive.root).y < height);
    let body = physics.body_of(drive.root).unwrap();
    for _ in 0..10 {
        frames(&mut dom, &mut physics, &drive, 1);
        let rebound = physics.world.bodies[body].angvel().x;
        assert!(rebound < 2.0, "{rebound}");
    }
    assert!(lean(&dom, drive.root) < 0.5);
}

/// Measured: 46 degrees is too far. It lies down for 3 s, then stands.
#[test]
fn leaning_past_45_degrees_falls_down_and_gets_up() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let drive = standing(&mut dom, &mut physics);
    lean_over(&mut dom, drive.root, 46.0);
    frames(&mut dom, &mut physics, &drive, 2);
    assert_eq!(
        physics.humanoid_state(drive.humanoid),
        Some(State::FallingDown)
    );
    frames(&mut dom, &mut physics, &drive, 170);
    assert_eq!(
        physics.humanoid_state(drive.humanoid),
        Some(State::FallingDown)
    );
    frames(&mut dom, &mut physics, &drive, 40);
    assert_eq!(physics.humanoid_state(drive.humanoid), Some(State::Running));
    let lean = lean(&dom, drive.root);
    assert!(lean < 0.1, "still leaning {lean} degrees");
}

/// An unanchored 4 × 1 × 4 Seat at height `at`, tilted `degrees` about X,
/// with a sitter welded on as a SeatWeld holds one.
fn loose_seat(dom: &mut Dom, physics: &mut Physics, at: f32, degrees: f32) -> (InstanceId, Drive) {
    let mut drive = standing(dom, physics);
    let at = Vec3::new(0.0, at, 0.0);
    let seat = part_of(dom, "Seat", at, Vec3::new(4.0, 1.0, 4.0), false);
    let tilted = glam::Mat3::from_rotation_x(degrees.to_radians());
    let mut cf = CFrame::from_position(at);
    cf.rotation = tilted;
    set(dom, seat, "CFrame", Value::CFrame(cf));
    let above = CFrame::from_position(Vec3::new(0.0, 2.0, 0.0));
    set(dom, drive.root, "CanCollide", Value::Bool(false));
    set(dom, drive.root, "CFrame", Value::CFrame(cf * above));
    child(
        dom,
        "Weld",
        seat,
        &[
            ("Part0", Value::Ref(Some(seat.to_ref()))),
            ("Part1", Value::Ref(Some(drive.root.to_ref()))),
            ("C0", Value::CFrame(above)),
        ],
    );
    drive.sit = true;
    (seat, drive)
}

/// Measured: a sitter leaves its loose seat to physics: it falls from 12
/// at gravity and the ground, not the Humanoid, decides how it lies, still
/// Seated. Held upright it kept its 20 degrees and stood on its legs.
#[test]
fn a_loose_seat_falls_and_pitches_with_its_sitter() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let (seat, drive) = loose_seat(&mut dom, &mut physics, 12.0, 20.0);
    frames(&mut dom, &mut physics, &drive, 12);
    let tilted = lean(&dom, seat);
    assert!((tilted - 20.0).abs() < 0.5, "tilted {tilted} degrees");
    let fallen = 12.0 - position(&dom, seat).y;
    let gravity = 196.2 * 0.2f32.powi(2) / 2.0;
    assert!((fallen - gravity).abs() < 0.5, "fell {fallen} studs");
    frames(&mut dom, &mut physics, &drive, 120);
    let tilt = lean(&dom, seat);
    assert!((tilt - 20.0).abs() > 5.0, "still tilted {tilt} degrees");
    assert!(position(&dom, seat).y < 5.0, "never landed");
    assert_eq!(physics.humanoid_state(drive.humanoid), Some(State::Seated));
}

/// Measured: FloorMaterial reads Air on a seat, with a floor within the
/// legs' reach under it.
#[test]
fn a_sitter_feels_no_floor() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let (_, drive) = loose_seat(&mut dom, &mut physics, 1.0, 0.0);
    frames(&mut dom, &mut physics, &drive, 30);
    assert_eq!(physics.humanoid_state(drive.humanoid), Some(State::Seated));
    let report = physics.humanoid_reports(&dom).remove(0);
    assert_eq!(report.floor_material, None);
}

/// Measured with no seat at all: the legs let go, it drops onto its root
/// and stays up only because that box sits flat, feeling no floor.
#[test]
fn sitting_on_the_floor_drops_onto_the_root() {
    for (stood, platform) in [(0, false), (180, false), (180, true)] {
        let mut dom = Dom::new();
        let mut physics = Physics::new();
        let mut drive = standing(&mut dom, &mut physics);
        frames(&mut dom, &mut physics, &drive, stood);
        (drive.sit, drive.platform_stand) = (!platform, platform);
        frames(&mut dom, &mut physics, &drive, 60);
        let case = format!("stood {stood} frames, platform {platform}");
        let height = position(&dom, drive.root).y;
        assert!((height - 1.5).abs() < 0.05, "root at {height}, {case}");
        let lean = lean(&dom, drive.root);
        assert!(lean < 0.1, "leaning {lean} degrees, {case}");
        if !platform {
            assert_eq!(physics.humanoid_state(drive.humanoid), Some(State::Seated));
            let report = physics.humanoid_reports(&dom).remove(0);
            assert_eq!(report.floor_material, None);
        }
    }
}

/// Measured: leaned past where its box tips, a sitter lies where it falls,
/// still Seated.
#[test]
fn a_sitter_leaned_too_far_lies_down() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let mut drive = standing(&mut dom, &mut physics);
    drive.sit = true;
    frames(&mut dom, &mut physics, &drive, 60);
    lean_over(&mut dom, drive.root, 60.0);
    frames(&mut dom, &mut physics, &drive, 90);
    let lean = lean(&dom, drive.root);
    assert!((lean - 90.0).abs() < 1.0, "leaning {lean} degrees");
    assert_eq!(physics.humanoid_state(drive.humanoid), Some(State::Seated));
}

/// Measured: leaving a sit, the root rises from the floor to standing
/// height in about 0.1 s. Its bottom lies on the floor, where a ray from
/// there feels nothing.
#[test]
fn leaving_a_sit_stands_back_up() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let mut drive = standing(&mut dom, &mut physics);
    drive.sit = true;
    frames(&mut dom, &mut physics, &drive, 60);
    drive.sit = false;
    frames(&mut dom, &mut physics, &drive, 12);
    assert_eq!(physics.humanoid_state(drive.humanoid), Some(State::Running));
    let height = position(&dom, drive.root).y;
    assert!((height - 3.5).abs() < 0.05, "root at {height}");
}

/// Where the root of a Humanoid stood up `above` standing height is, over
/// standing height, after each of `count` 60 Hz frames, under `gravity`.
fn dropped(above: f32, gravity: f32, count: u32) -> Vec<f32> {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let drive = standing(&mut dom, &mut physics);
    let ws = dom.find_service("Workspace").unwrap();
    set(&mut dom, ws, "Gravity", Value::Float32(gravity));
    let at = position(&dom, drive.root) + Vec3::Y * above;
    set(
        &mut dom,
        drive.root,
        "CFrame",
        Value::CFrame(CFrame::from_position(at)),
    );
    (0..count)
        .map(|_| {
            frames(&mut dom, &mut physics, &drive, 1);
            position(&dom, drive.root).y - 3.5
        })
        .collect()
}

/// Measured stepping 1.5 studs down: it falls at gravity's pace, unbraked,
/// to standing height in six frames, dips 0.14 below it and comes back up
/// over about 0.15 s without overshooting.
#[test]
fn stepping_down_falls_and_dips() {
    let ys = dropped(1.5, 196.2, 12);
    let dip = ys.iter().copied().fold(0.0, f32::min);
    assert!(ys[4] > 0.0 && ys[5] < 0.0, "{ys:?}");
    assert!(near(dip, -0.143, 0.03), "{ys:?}");
    assert!(near(ys[10], -0.018, 0.01), "{ys:?}");
    assert!(ys.iter().all(|&y| y < 1.5 && y > -0.2), "{ys:?}");
}

/// Measured with gravity off: the legs pull the root down at a steady
/// 2.727 times standing height a second (8.2 for R15's 3.0075).
#[test]
fn without_gravity_the_legs_pull_down_steadily() {
    let ys = dropped(1.5, 0.0, 8);
    let speed = (ys[3] - ys[5]) * 30.0;
    assert!(near(speed, 2.727 * 3.0, 0.05), "{ys:?}");
}

fn near(got: f32, want: f32, within: f32) -> bool {
    (got - want).abs() <= within
}

#[test]
fn floor_velocity_tracks_a_conveyor_and_survives_losing_support() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let drive = standing(&mut dom, &mut physics);
    let workspace = dom.get_service("Workspace").unwrap();
    let floor = dom.find_first_child_of_class(workspace, "Part").unwrap();
    let measured = |p: &Physics| p.humanoid_floor_velocity(drive.humanoid, drive.root);
    assert_eq!(measured(&physics), Vec3::ZERO);
    set(
        &mut dom,
        floor,
        "AssemblyLinearVelocity",
        v3(4.0, 0.0, -3.0),
    );
    frames(&mut dom, &mut physics, &drive, 5);
    let belt = Vec3::new(4.0, 0.0, -3.0);
    assert_eq!(measured(&physics), belt);
    dom.destroy(floor).unwrap();
    frames(&mut dom, &mut physics, &drive, 12);
    assert_eq!(
        physics.humanoid_state(drive.humanoid),
        Some(State::Freefall)
    );
    assert_eq!(measured(&physics), belt);
    physics.drive_humanoids(Vec::new());
    assert_eq!(measured(&physics), Vec3::ZERO);
}

#[test]
fn a_wall_a_humanoid_slides_along_is_among_its_touching_parts() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let mut drive = standing(&mut dom, &mut physics);
    let (at, size) = (Vec3::new(4.0, 4.0, 0.0), Vec3::new(4.0, 8.0, 80.0));
    let wall = part(&mut dom, at, size, true);
    drive.walk = Vec3::new(13.9, 0.0, 8.0);
    frames(&mut dom, &mut physics, &drive, 40);
    let mut listed = 0;
    for _ in 0..20 {
        frames(&mut dom, &mut physics, &drive, 1);
        let touching = physics.touching_parts(&mut dom, drive.root, false);
        listed += usize::from(touching.contains(&wall));
    }
    assert!(listed >= 18, "listed in {listed} of 20 frames");
}

#[test]
fn a_character_moved_into_a_wall_is_parted_like_a_part() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let drive = standing(&mut dom, &mut physics);
    let face = 4.0;
    part(
        &mut dom,
        Vec3::new(face + 1.0, 3.5, 0.0),
        Vec3::splat(6.0).with_x(2.0),
        true,
    );
    let height = position(&dom, drive.root).y;
    let sunk = Vec3::new(face - 0.5, height, 0.0);
    set(
        &mut dom,
        drive.root,
        "CFrame",
        Value::CFrame(CFrame::from_position(sunk)),
    );
    frames(&mut dom, &mut physics, &drive, 2);
    let depth = position(&dom, drive.root).x + 1.0 - face;
    assert!((depth - 0.05).abs() < 0.02, "{depth}");
}

#[test]
fn a_swimming_humanoid_is_floated_by_its_parts() {
    for (head, torso, speed, height, state) in [
        (false, true, 10.3, 11.6, State::Swimming),
        (false, false, 10.3, 11.6, State::Freefall),
        (true, true, 8.6, 11.25, State::Swimming),
    ] {
        let mut dom = super::buoyancy::pool();
        let mut physics = Physics::new();
        let ws = dom.get_service("Workspace").unwrap();
        let model = child(&mut dom, "Model", ws, &[]);
        let humanoid = child(&mut dom, "Humanoid", model, &[]);
        let size = Vec3::new(2.0, 2.0, 1.0);
        let at = Vec3::new(0.0, -6.0, 0.0);
        let root = part(&mut dom, at, size, false);
        dom.set_parent(root, Some(model)).unwrap();
        if head {
            let limbs = [
                (Vec3::ZERO, size),
                (Vec3::Y * 1.5, Vec3::new(2.0, 1.0, 1.0)),
            ];
            for (offset, size) in limbs {
                let limb = part(&mut dom, at + offset, size, false);
                dom.set_parent(limb, Some(model)).unwrap();
                let ends = [
                    ("Part0", Value::Ref(Some(root.to_ref()))),
                    ("Part1", Value::Ref(Some(limb.to_ref()))),
                ];
                child(&mut dom, "WeldConstraint", root, &ends);
            }
        }
        let mut drive = standing(&mut Dom::new(), &mut Physics::new());
        (drive.humanoid, drive.root, drive.torso) = (humanoid, root, torso);
        frames(&mut dom, &mut physics, &drive, 60);
        assert_eq!(physics.humanoid_state(humanoid), Some(State::Swimming));
        let rising = dom
            .vector3_property(root, "AssemblyLinearVelocity")
            .unwrap();
        assert!(near(rising.y, speed, 0.5), "{head}: {rising}");
        frames(&mut dom, &mut physics, &drive, 540);
        assert_eq!(physics.humanoid_state(humanoid), Some(state));
        let y = position(&dom, root).y;
        assert!(near(y, height, 0.25), "{head}: {y}");
    }
}

#[test]
fn a_swimmer_leaves_the_water_state_above_the_surface_not_at_it() {
    let up = [State::GettingUp, State::Running, State::Freefall];
    for (torso, height, count, states) in [
        (true, 13.1, 4, &up[..0]),
        (true, 13.5, 4, &up[..]),
        (false, 7.8, 2, &up[..0]),
        (false, 8.3, 2, &up[2..]),
    ] {
        let mut dom = super::buoyancy::pool();
        let mut physics = Physics::new();
        let ws = dom.get_service("Workspace").unwrap();
        let model = child(&mut dom, "Model", ws, &[]);
        let humanoid = child(&mut dom, "Humanoid", model, &[]);
        let root = part(
            &mut dom,
            Vec3::new(0.0, 6.0, 0.0),
            Vec3::new(2.0, 2.0, 1.0),
            false,
        );
        dom.set_parent(root, Some(model)).unwrap();
        let mut drive = standing(&mut Dom::new(), &mut Physics::new());
        (drive.humanoid, drive.root, drive.torso) = (humanoid, root, torso);
        frames(&mut dom, &mut physics, &drive, 5);
        assert_eq!(physics.humanoid_state(humanoid), Some(State::Swimming));
        let above = CFrame::from_position(Vec3::new(0.0, height, 0.0));
        set(&mut dom, root, "CFrame", Value::CFrame(above));
        let entered = entered(&mut dom, &mut physics, &drive, count);
        assert_eq!(entered, states, "{torso} {height}");
    }
}

#[test]
fn a_new_humanoid_reports_running_from_no_physics_unless_it_is_already_something_else() {
    let swimming = vec![(State::Running, State::Swimming)];
    let running = vec![(State::RunningNoPhysics, State::Running)];
    for (mut dom, height, changes) in [
        (Dom::new(), 3.0, running),
        (super::buoyancy::pool(), 6.0, swimming),
    ] {
        let mut physics = Physics::new();
        let mut drive = standing(&mut dom, &mut Physics::new());
        let start = CFrame::from_position(Vec3::new(0.0, height, 0.0));
        set(&mut dom, drive.root, "CFrame", Value::CFrame(start));
        (drive.walk, drive.jump) = (Vec3::ZERO, false);
        let first = frames(&mut dom, &mut physics, &drive, 1);
        assert_eq!(first[0].changes, changes);
        let second = frames(&mut dom, &mut physics, &drive, 1);
        assert_eq!(second[0].changes, []);
    }
}

#[test]
fn a_humanoid_with_no_jump_power_keeps_the_jump_it_is_asked_for() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let mut drive = standing(&mut dom, &mut physics);
    drive.jump_speed = 0.0;
    drive.jump = true;
    let reports = frames(&mut dom, &mut physics, &drive, 3);
    assert!(
        reports
            .iter()
            .all(|r| !r.clear_jump && r.state == State::Running)
    );
}

fn beside_a_truss() -> (Dom, Physics, Drive) {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let mut drive = standing(&mut dom, &mut physics);
    let at = Vec3::new(-2.5, 4.5, 0.0);
    super::part_of(&mut dom, "TrussPart", at, Vec3::new(2.0, 8.0, 2.0), true);
    drive.walk = Vec3::new(-16.0, 0.0, 0.0);
    (dom, physics, drive)
}

#[test]
fn a_climber_leaves_the_top_of_a_truss_through_running() {
    let (mut dom, mut physics, drive) = beside_a_truss();
    let entered = entered(&mut dom, &mut physics, &drive, 90);
    assert_eq!(
        entered[..3],
        [State::Climbing, State::Running, State::Freefall]
    );
}

#[test]
fn a_walk_from_a_standstill_takes_a_truss_after_a_moment() {
    let (mut dom, mut physics, drive) = beside_a_truss();
    for (count, state) in [(5, State::Running), (5, State::Climbing)] {
        frames(&mut dom, &mut physics, &drive, count);
        assert_eq!(physics.humanoid_state(drive.humanoid), Some(state));
    }
}

#[test]
fn a_root_stands_on_the_floor_under_its_middle_before_its_corners() {
    let stand = |slabs: &[[f32; 5]]| {
        let mut dom = Dom::new();
        let mut physics = Physics::new();
        let drive = standing(&mut dom, &mut physics);
        set(
            &mut dom,
            drive.root,
            "CFrame",
            Value::CFrame(CFrame::from_position(Vec3::new(0.0, 103.5, 0.0))),
        );
        for &[x, z, width, depth, top] in slabs {
            let at = Vec3::new(x, 100.0 + top - 0.5, z);
            part(&mut dom, at, Vec3::new(width, 1.0, depth), true);
        }
        frames(&mut dom, &mut physics, &drive, 60);
        position(&dom, drive.root).y - 103.0
    };
    let ground = [0.0, 0.0, 20.0, 20.0, 0.0];
    for (name, slabs, height) in [
        ("step beside", vec![ground, [2.05, 0.0, 4.0, 8.0, 0.4]], 0.0),
        ("step under", vec![ground, [1.95, 0.0, 4.0, 8.0, 0.4]], 0.4),
        ("far ahead", vec![ground, [0.0, -2.7, 8.0, 4.0, 0.4]], 0.08),
        ("half ahead", vec![ground, [0.0, -2.3, 8.0, 4.0, 0.4]], 0.16),
        ("ledge", vec![[2.78, 0.0, 4.0, 8.0, 0.4]], 0.4),
        (
            "gap",
            vec![[-2.5, 0.0, 4.0, 8.0, 0.0], [2.5, 0.0, 4.0, 8.0, 0.4]],
            0.2,
        ),
        (
            "far behind and left corners",
            vec![[0.0, 1.6, 0.6, 2.0, 0.6], [-1.4, 0.0, 2.0, 4.0, 0.0]],
            0.2,
        ),
    ] {
        let got = stand(&slabs);
        assert!(near(got, height, 0.02), "{name}: {got}");
    }
    for (name, slabs) in [
        ("past the corners", vec![[2.84, 0.0, 4.0, 8.0, 0.4]]),
        ("far ahead alone", vec![[0.0, -2.45, 8.0, 4.0, 0.0]]),
    ] {
        let got = stand(&slabs);
        assert!(got < -1.0, "{name}: {got}");
    }
}

#[test]
fn a_humanoid_landing_on_its_root_stays_upright_and_comes_to_rest() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let mut drive = standing(&mut dom, &mut physics);
    drive.standing_height = 1.0;
    let at = position(&dom, drive.root);
    set(
        &mut dom,
        drive.root,
        "CFrame",
        Value::CFrame(CFrame::from_position(at + Vec3::Y * 10.0)),
    );
    let mut most = 0f32;
    for _ in 0..240 {
        frames(&mut dom, &mut physics, &drive, 1);
        most = most.max(lean(&dom, drive.root));
    }
    let body = physics.body_of(drive.root).unwrap();
    assert!(most < 0.5, "{most}");
    let spin = physics.world.bodies[body].angvel().length();
    assert!(spin < 1e-3, "{spin}");
}

#[test]
fn a_centered_load_does_not_push_a_standing_humanoid_sideways() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let drive = standing(&mut dom, &mut physics);
    frames(&mut dom, &mut physics, &drive, 54);
    let above = position(&dom, drive.root) + Vec3::Y * 1.51;
    let load = part(&mut dom, above, Vec3::new(3.0, 1.0, 3.0), false);
    frames(&mut dom, &mut physics, &drive, 3);
    for id in [drive.root, load] {
        let body = &physics.world.bodies[physics.body_of(id).unwrap()];
        assert!(body.angvel().length() < 1e-4, "{:?}", body.angvel());
        assert!(body.linvel().reject_from_normalized(Vec3::Y).length() < 1e-4);
    }
}

#[test]
fn a_humanoid_leans_under_a_crate_off_its_middle_as_studios_does() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let drive = standing(&mut dom, &mut physics);
    let above = position(&dom, drive.root) + Vec3::new(0.3, 1.5, 0.0);
    let crate_ = part(&mut dom, above, Vec3::new(3.0, 1.0, 3.0), false);
    let mut most = 0f32;
    for _ in 0..180 {
        frames(&mut dom, &mut physics, &drive, 1);
        most = most.max(lean(&dom, crate_));
    }
    assert!((most - 4.0).abs() < 0.5, "the crate leaned {most} degrees");
}

#[test]
fn a_humanoid_taken_over_goes_on_from_the_state_it_was_seen_in() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    let drive = standing(&mut dom, &mut physics);
    physics.drive_humanoids(Vec::new());
    let seen = Bystander {
        humanoid: drive.humanoid,
        root: drive.root,
        root_size: drive.root_size,
        standing_height: drive.standing_height,
        state: State::Freefall,
    };
    physics.watch_bystanders(vec![seen]);
    physics.watch_bystanders(Vec::new());
    physics.drive_humanoids(vec![drive.clone()]);
    assert_eq!(
        physics.humanoid_state(drive.humanoid),
        Some(State::Freefall)
    );
    frames(&mut dom, &mut physics, &drive, 1);
    assert_eq!(physics.humanoid_state(drive.humanoid), Some(State::Landed));
}
