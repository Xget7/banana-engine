use glam::Vec3;
use rook_dom::{Dom, InstanceId};
use rook_types::{CFrame, Value};

use super::aligners::{apart, attachment, constrain, rotation, weightless};
use super::holding::{AT, post, shove};
use super::movers::{cube, spin, velocity};
use super::{block, position, run, set};
use crate::Physics;

const MOTOR: Value = Value::Enum(1);
const SERVO: Value = Value::Enum(2);
const G: f32 = 196.2;
const MASS: f32 = 5.6;

type Props<'a> = &'a [(&'a str, Value)];
type Case = (&'static str, Vec<(&'static str, Value)>, Vec3);

fn num(name: &str, value: f32) -> (&str, Value) {
    (name, Value::Float32(value))
}

fn on(name: &str) -> (&str, Value) {
    (name, Value::Bool(true))
}

struct Rig {
    dom: Dom,
    physics: Physics,
    base: InstanceId,
    load: InstanceId,
    held: InstanceId,
}

impl Rig {
    fn new(class: &str, away: Vec3, turned: CFrame, floats: bool, props: Props) -> Self {
        let mut dom = Dom::new();
        if floats {
            weightless(&mut dom);
        }
        let base = post(&mut dom, AT);
        let load = block(&mut dom, AT + away, false);
        let a0 = attachment(&mut dom, base, turned);
        let a1 = attachment(&mut dom, load, turned);
        let held = constrain(&mut dom, class, a0, Some(a1), props);
        Self {
            dom,
            physics: Physics::new(),
            base,
            load,
            held,
        }
    }

    fn run(&mut self, seconds: f64) {
        run(&mut self.physics, &mut self.dom, seconds);
    }

    fn shove(&mut self, linear: Vec3, angular: Vec3) {
        self.run(0.05);
        shove(&mut self.dom, self.load, linear, angular);
    }

    fn away(&self) -> Vec3 {
        position(&self.dom, self.load) - position(&self.dom, self.base)
    }

    fn velocity(&self) -> Vec3 {
        velocity(&self.dom, self.load)
    }

    fn spin(&self) -> Vec3 {
        spin(&self.dom, self.load)
    }

    fn turned(&self) -> f32 {
        let [a, b] = [self.base, self.load].map(|p| rotation(&self.dom, p));
        apart(a, b).to_degrees()
    }
}

fn hung(class: &str, down: f32, props: Props) -> Rig {
    Rig::new(class, Vec3::Y * -down, CFrame::IDENTITY, false, props)
}

fn floating(class: &str, away: Vec3, props: Props) -> Rig {
    Rig::new(class, away, CFrame::IDENTITY, true, props)
}

fn winch(length: f32, target: f32, speed: f32, force: f32) -> [(&'static str, Value); 5] {
    [
        num("Length", length),
        on("WinchEnabled"),
        num("WinchTarget", target),
        num("WinchSpeed", speed),
        num("WinchForce", force),
    ]
}

#[test]
fn a_winch_reels_its_rope_to_the_target() {
    let cases = [
        (10.0, 4.0, 10.0, 1e6, 4.0),
        (6.0, 12.0, 10.0, 1e6, 12.0),
        (10.0, 4.0, 0.0, 1e6, 10.0),
        (10.0, 4.0, -5.0, 1e6, 10.0),
    ];
    for (length, target, speed, force, ends) in cases {
        let mut rig = hung("RopeConstraint", 6.0, &winch(length, target, speed, force));
        rig.run(3.0);
        let down = -rig.away().y;
        assert!(
            (down - ends).abs() < 0.1,
            "{length} {target} {speed} {force}: {down}"
        );
    }
}

#[test]
fn a_winch_holds_no_more_than_its_force() {
    let mut rig = hung(
        "RopeConstraint",
        6.0,
        &winch(10.0, 4.0, 2.0, MASS * G * 0.5),
    );
    rig.run(1.0);
    assert!(-rig.away().y > 20.0, "{}", rig.away());
}

#[test]
fn a_winch_overrun_by_its_load_takes_it_back_at_its_speed() {
    let mut rig = hung(
        "RopeConstraint",
        6.0,
        &winch(10.0, 4.0, 2.0, MASS * G * 2.0),
    );
    rig.run(1.0);
    let (first, rising) = (-rig.away().y, rig.velocity().y);
    rig.run(1.0);
    let second = -rig.away().y;
    assert!((rising - 2.0).abs() < 0.05, "{rising}");
    assert!((first - second - 2.0).abs() < 0.1, "{first} {second}");
    assert!(first - 8.0 > 2.0, "{first}");
    rig.run(6.0);
    assert!((rig.away().y + 4.0).abs() < 0.1, "{}", rig.away());
}

#[test]
fn a_winch_reels_at_its_speed() {
    for (length, target, away, speed) in [(10.0, 4.0, 10.0, 2.0), (4.0, 12.0, 4.0, -2.0)] {
        let mut rig = hung("RopeConstraint", away, &winch(length, target, 2.0, 1e6));
        rig.run(1.0);
        let v = rig.velocity().y;
        assert!((v - speed).abs() < 0.05, "{length} to {target}: {v}");
    }
}

#[test]
fn a_winch_only_pulls() {
    let mut rig = floating(
        "RopeConstraint",
        Vec3::X * 6.0,
        &winch(10.0, 8.0, 10.0, 1e6),
    );
    rig.run(1.0);
    assert!((rig.away().x - 6.0).abs() < 0.01, "{}", rig.away());
    rig.shove(Vec3::X * -3.0, Vec3::ZERO);
    rig.run(0.5);
    assert!((rig.velocity().x + 3.0).abs() < 0.01, "{}", rig.velocity());
}

#[test]
fn a_winch_switched_on_wakes_its_load_and_off_keeps_its_length() {
    let mut rig = hung("RopeConstraint", 6.0, &[num("Length", 6.0)]);
    rig.run(3.0);
    for (name, value) in winch(6.0, 3.0, 10.0, 1e6) {
        set(&mut rig.dom, rig.held, name, value);
    }
    rig.run(2.0);
    assert!((rig.away().y + 3.0).abs() < 0.1, "{}", rig.away());
    set(&mut rig.dom, rig.held, "WinchEnabled", Value::Bool(false));
    rig.run(2.0);
    assert!((rig.away().y + 3.0).abs() < 0.1, "{}", rig.away());
}

#[test]
fn a_winch_is_as_sharp_as_its_responsiveness() {
    let after = |sharp: f32| {
        let mut props = winch(10.0, 4.0, 10.0, 1e6).to_vec();
        props.push(num("WinchResponsiveness", sharp));
        let mut rig = hung("RopeConstraint", 10.0, &props);
        rig.run(1.0);
        -rig.away().y
    };
    let (slow, usual) = (after(5.0), after(45.0));
    assert!(slow > usual + 0.5, "{slow} {usual}");
}

#[test]
fn a_rope_bounces_by_its_restitution() {
    for (bounce, back) in [(0.0, 0.0), (0.5, -2.5), (1.0, -5.0), (3.0, -5.0)] {
        let props = [num("Length", 6.0), num("Restitution", bounce)];
        let mut rig = floating("RopeConstraint", Vec3::X * 4.0, &props);
        rig.shove(Vec3::X * 5.0, Vec3::ZERO);
        rig.run(0.6);
        let v = rig.velocity().x;
        assert!((v - back).abs() < 0.1, "{bounce}: {v}");
        assert!(rig.away().x < 6.05, "{}", rig.away());
    }
}

#[test]
fn a_bouncing_rope_comes_to_rest() {
    let mut rig = hung(
        "RopeConstraint",
        2.0,
        &[num("Length", 6.0), num("Restitution", 0.5)],
    );
    rig.run(6.0);
    assert!((rig.away().y + 6.0).abs() < 0.1, "{}", rig.away());
    assert!(rig.velocity().length() < 0.05, "{}", rig.velocity());
}

#[test]
fn a_rod_pushes_as_well_as_it_pulls() {
    for toward in [-1.0, 1.0] {
        let mut rig = floating("RodConstraint", Vec3::X * 5.0, &[num("Length", 5.0)]);
        rig.shove(Vec3::X * 5.0 * toward, Vec3::ZERO);
        rig.run(0.5);
        assert!((rig.away().length() - 5.0).abs() < 0.05, "{}", rig.away());
        assert!(rig.velocity().length() < 0.2, "{}", rig.velocity());
    }
}

#[test]
fn a_swinging_rod_gains_no_energy() {
    let mut rig = Rig::new(
        "RodConstraint",
        Vec3::X * 6.0,
        CFrame::IDENTITY,
        false,
        &[num("Length", 6.0)],
    );
    rig.run(0.05);
    for _ in 0..240 {
        rig.run(1.0 / 60.0);
        let at = rig.away();
        assert!(at.y < 0.1, "{at}");
        assert!((at.length() - 6.0).abs() < 0.15, "{at}");
        let energy = rig.velocity().length_squared() / 2.0 + G * at.y;
        assert!(energy < 0.02 * G * 6.0, "{energy}");
    }
}

fn swung(props: Props, turned: [CFrame; 2]) -> f32 {
    let mut rig = floating("RodConstraint", Vec3::X * 6.0, props);
    for (name, turned) in ["Attachment0", "Attachment1"].into_iter().zip(turned) {
        let a = rig.dom.ref_property(rig.held, name).unwrap();
        set(&mut rig.dom, a, "CFrame", Value::CFrame(turned));
    }
    set(&mut rig.dom, rig.load, "CanCollide", Value::Bool(false));
    rig.shove(Vec3::Y * 4.0, Vec3::ZERO);
    let mut most = 0.0f32;
    for _ in 0..90 {
        rig.run(1.0 / 60.0);
        most = most.max(rig.away().angle_between(Vec3::X).to_degrees());
    }
    assert!((rig.away().length() - 6.0).abs() < 0.1, "{}", rig.away());
    most
}

#[test]
fn a_rod_swings_no_further_than_its_limits() {
    let facing = [
        CFrame::IDENTITY,
        CFrame::angles(0.0, std::f32::consts::PI, 0.0),
    ];
    let limited = |a: f32, b: f32| {
        [
            num("Length", 6.0),
            on("LimitsEnabled"),
            num("LimitAngle0", a),
            num("LimitAngle1", b),
        ]
    };
    let free = swung(&[num("Length", 6.0), num("LimitAngle0", 20.0)], facing);
    assert!(free > 40.0, "{free}");
    let open = swung(&limited(180.0, 180.0), facing);
    assert!(open > 40.0, "{open}");
    let near = swung(&limited(20.0, 180.0), facing);
    assert!((near - 20.0).abs() < 1.0, "{near}");
}

#[test]
fn a_rod_turns_its_far_part_with_it_at_that_ends_limit() {
    let mut rig = Rig::new(
        "RodConstraint",
        Vec3::X * 6.0,
        CFrame::IDENTITY,
        true,
        &[
            num("Length", 6.0),
            on("LimitsEnabled"),
            num("LimitAngle0", 180.0),
            num("LimitAngle1", 20.0),
        ],
    );
    let a = rig.dom.ref_property(rig.held, "Attachment1").unwrap();
    let back = CFrame::angles(0.0, std::f32::consts::PI, 0.0);
    set(&mut rig.dom, a, "CFrame", Value::CFrame(back));
    rig.shove(Vec3::ZERO, Vec3::Z * 1.0);
    let mut most = 0.0f32;
    for _ in 0..60 {
        rig.run(1.0 / 60.0);
        let x = -rotation(&rig.dom, rig.load).x_axis;
        most = most.max(x.angle_between(-rig.away()).to_degrees());
    }
    assert!((most - 20.0).abs() < 1.0, "{most}");
}

#[test]
fn a_ball_socket_tilts_no_further_than_its_upper_angle() {
    for (enabled, turning, limited) in [
        (true, Vec3::Z, true),
        (true, Vec3::Y, true),
        (true, Vec3::X, false),
        (false, Vec3::Z, false),
    ] {
        let props = [
            ("LimitsEnabled", Value::Bool(enabled)),
            num("UpperAngle", 20.0),
        ];
        let mut rig = floating("BallSocketConstraint", Vec3::ZERO, &props);
        rig.shove(Vec3::ZERO, turning * 1.5);
        rig.run(1.0);
        let turned = rig.turned();
        let within = (turned - 20.0).abs() < 0.5;
        assert_eq!(within, limited, "{enabled} {turning}: {turned}");
    }
}

#[test]
fn a_ball_socket_twists_no_further_than_its_twist_limits() {
    for (limits, turning, ends) in [
        (true, 1.5, Some(30.0)),
        (true, -1.5, Some(10.0)),
        (false, 1.5, None),
    ] {
        let props = [
            ("LimitsEnabled", Value::Bool(limits)),
            on("TwistLimitsEnabled"),
            num("TwistLowerAngle", -10.0),
            num("TwistUpperAngle", 30.0),
        ];
        let mut rig = floating("BallSocketConstraint", Vec3::ZERO, &props);
        rig.shove(Vec3::ZERO, Vec3::X * turning);
        rig.run(1.0);
        let turned = rig.turned();
        match ends {
            Some(ends) => assert!((turned - ends).abs() < 0.5, "{turning}: {turned}"),
            None => assert!(turned > 60.0, "{turned}"),
        }
    }
}

#[test]
fn turning_joints_bounce_off_their_limits() {
    let upper = |name| {
        [
            on("LimitsEnabled"),
            num(name, 20.0),
            num("LowerAngle", -170.0),
        ]
    };
    let cases: [Case; 5] = [
        ("HingeConstraint", upper("UpperAngle").to_vec(), Vec3::X),
        (
            "CylindricalConstraint",
            vec![
                on("AngularLimitsEnabled"),
                num("UpperAngle", 20.0),
                num("LowerAngle", -170.0),
            ],
            Vec3::X,
        ),
        (
            "BallSocketConstraint",
            upper("UpperAngle")[..2].to_vec(),
            Vec3::Z,
        ),
        (
            "BallSocketConstraint",
            vec![
                on("LimitsEnabled"),
                on("TwistLimitsEnabled"),
                num("TwistUpperAngle", 20.0),
            ],
            Vec3::X,
        ),
        (
            "TorsionSpringConstraint",
            vec![
                on("LimitsEnabled"),
                num("MaxAngle", 20.0),
                num("Stiffness", 0.0),
                num("Damping", 0.0),
            ],
            Vec3::Z,
        ),
    ];
    for (class, mut props, about) in cases {
        for bounce in [0.0, 0.5, 1.0] {
            let name = if class == "CylindricalConstraint" {
                "AngularRestitution"
            } else {
                "Restitution"
            };
            props.push(num(name, bounce));
            let mut rig = floating(class, Vec3::ZERO, &props);
            rig.shove(Vec3::ZERO, about * 2.0);
            rig.run(0.3);
            let w = rig.spin().dot(about);
            assert!((w + 2.0 * bounce).abs() < 0.12, "{class} {props:?}: {w}");
        }
    }
}

#[test]
fn sliding_joints_bounce_off_their_limits() {
    for class in ["PrismaticConstraint", "CylindricalConstraint"] {
        for (toward, bounce) in [(1.0, 0.0), (1.0, 0.5), (-1.0, 1.0)] {
            let props = [
                on("LimitsEnabled"),
                num("LowerLimit", -2.0),
                num("UpperLimit", 2.0),
                num("Restitution", bounce),
            ];
            let mut rig = floating(class, Vec3::ZERO, &props);
            rig.shove(Vec3::X * 5.0 * toward, Vec3::ZERO);
            rig.run(0.6);
            let v = rig.velocity().x * toward;
            assert!((v + 5.0 * bounce).abs() < 0.15, "{class} {bounce}: {v}");
        }
    }
}

fn loose_spring(low: f32, high: f32, enabled: bool) -> [(&'static str, Value); 5] {
    [
        ("LimitsEnabled", Value::Bool(enabled)),
        num("MinLength", low),
        num("MaxLength", high),
        num("Stiffness", 0.0),
        num("Damping", 0.0),
    ]
}

#[test]
fn a_spring_keeps_between_its_lengths() {
    for (toward, enabled, ends) in [
        (1.0, true, Some(6.0)),
        (-1.0, true, Some(3.0)),
        (1.0, false, None),
    ] {
        let props = loose_spring(3.0, 6.0, enabled);
        let mut rig = floating("SpringConstraint", Vec3::X * 5.0, &props);
        rig.shove(Vec3::X * 4.0 * toward, Vec3::ZERO);
        rig.run(1.0);
        let at = rig.away().x;
        match ends {
            Some(ends) => {
                assert!((at - ends).abs() < 0.05, "{toward}: {at}");
                assert!(rig.velocity().length() < 0.1, "{}", rig.velocity());
            }
            None => assert!(at > 8.5, "{at}"),
        }
    }
}

#[test]
fn a_limited_spring_still_springs() {
    let props = [
        on("LimitsEnabled"),
        num("MinLength", 1.0),
        num("MaxLength", 8.0),
        num("FreeLength", 4.0),
        num("Stiffness", 200.0),
        num("Damping", 60.0),
    ];
    let mut rig = floating("SpringConstraint", Vec3::X * 6.0, &props);
    rig.run(3.0);
    assert!((rig.away().x - 4.0).abs() < 0.1, "{}", rig.away());
    set(&mut rig.dom, rig.held, "LimitsEnabled", Value::Bool(false));
    set(&mut rig.dom, rig.held, "FreeLength", Value::Float32(10.0));
    rig.run(3.0);
    assert!((rig.away().x - 10.0).abs() < 0.1, "{}", rig.away());
}

#[test]
fn a_torsion_spring_tilts_no_further_than_its_max_angle() {
    for enabled in [true, false] {
        let props = [
            ("LimitsEnabled", Value::Bool(enabled)),
            num("MaxAngle", 20.0),
            num("Stiffness", 0.0),
            num("Damping", 0.0),
        ];
        let mut rig = floating("TorsionSpringConstraint", Vec3::X * 4.0, &props);
        rig.shove(Vec3::ZERO, Vec3::Z * 1.5);
        rig.run(1.0);
        let turned = rig.turned();
        assert_eq!((turned - 20.0).abs() < 0.5, enabled, "{turned}");
    }
}

fn motor(turns: bool, speed: f32, gains: Option<f32>, class: &str) -> Vec<(&'static str, Value)> {
    let cylinder = class == "CylindricalConstraint";
    let mut out = if turns {
        vec![
            (
                if cylinder {
                    "AngularActuatorType"
                } else {
                    "ActuatorType"
                },
                MOTOR,
            ),
            num("AngularVelocity", speed),
            num("MotorMaxTorque", 1e6),
        ]
    } else {
        vec![
            ("ActuatorType", MOTOR),
            num("Velocity", speed),
            num("MotorMaxForce", 1e6),
        ]
    };
    if let Some(gains) = gains {
        let name = if turns && cylinder {
            "MotorMaxAngularAcceleration"
        } else {
            "MotorMaxAcceleration"
        };
        out.push(num(name, gains));
    }
    out
}

const MOVES: [(&str, bool); 4] = [
    ("HingeConstraint", true),
    ("CylindricalConstraint", true),
    ("CylindricalConstraint", false),
    ("PrismaticConstraint", false),
];

#[test]
fn motors_gain_speed_at_their_acceleration() {
    for (class, turns) in MOVES {
        let mut rig = floating(class, Vec3::ZERO, &motor(turns, 50.0, Some(4.0), class));
        let read = |rig: &Rig| {
            if turns {
                rig.spin().x
            } else {
                rig.velocity().x
            }
        };
        rig.run(1.0);
        assert!((read(&rig) - 4.0).abs() < 0.12, "{class}: {}", read(&rig));
        let stop = if turns { "AngularVelocity" } else { "Velocity" };
        set(&mut rig.dom, rig.held, stop, Value::Float32(0.0));
        rig.run(0.5);
        assert!((read(&rig) - 2.0).abs() < 0.25, "{class}: {}", read(&rig));
        rig.run(1.0);
        assert!(read(&rig).abs() < 0.05, "{class}: {}", read(&rig));
    }
}

#[test]
fn a_motor_started_slowly_from_rest_still_starts() {
    let mut rig = floating("HingeConstraint", Vec3::ZERO, &[]);
    rig.run(2.0);
    for (name, value) in motor(true, 1.0, Some(0.05), "HingeConstraint") {
        set(&mut rig.dom, rig.held, name, value);
    }
    rig.run(4.0);
    assert!((rig.spin().x - 0.2).abs() < 0.02, "{}", rig.spin());
}

#[test]
fn servos_are_as_sharp_as_their_responsiveness() {
    for (class, turns) in MOVES {
        let left = |sharp: f32| {
            let cylinder = class == "CylindricalConstraint";
            let mut props = if turns {
                vec![
                    (
                        if cylinder {
                            "AngularActuatorType"
                        } else {
                            "ActuatorType"
                        },
                        SERVO,
                    ),
                    num("AngularSpeed", 100.0),
                    num("ServoMaxTorque", 1e7),
                    num("TargetAngle", 90.0),
                    num("AngularResponsiveness", sharp),
                ]
            } else {
                vec![
                    ("ActuatorType", SERVO),
                    num("Speed", 100.0),
                    num("ServoMaxForce", 1e7),
                    num("TargetPosition", 2.0),
                    num("LinearResponsiveness", sharp),
                ]
            };
            props.push(("LimitsEnabled", Value::Bool(false)));
            let mut rig = floating(class, Vec3::ZERO, &props);
            rig.run(0.1);
            let left = if turns {
                1.0 - rig.turned() / 90.0
            } else {
                1.0 - rig.away().x / 2.0
            };
            rig.run(4.0);
            let settled = if turns {
                (rig.turned() - 90.0) / 90.0
            } else {
                rig.away().x / 2.0 - 1.0
            };
            assert!(settled.abs() < 0.02, "{class} {sharp}: {settled}");
            left
        };
        let [slow, usual, sharp] = [5.0, 45.0, 200.0].map(left);
        assert!(
            slow > 0.7 && usual < 0.3 && sharp < 0.05,
            "{class} {turns}: {slow} {usual} {sharp}"
        );
    }
}

#[test]
fn a_motor_running_into_a_bouncing_limit_settles_on_it() {
    let mut props = motor(true, 3.0, None, "HingeConstraint");
    props.extend([
        on("LimitsEnabled"),
        num("UpperAngle", 40.0),
        num("LowerAngle", -40.0),
        num("Restitution", 0.4),
    ]);
    let mut rig = floating("HingeConstraint", Vec3::ZERO, &props);
    rig.run(3.0);
    assert!((rig.turned() - 40.0).abs() < 4.0, "{}", rig.turned());
}

#[test]
fn limits_hold_between_two_free_parts() {
    let mut dom = Dom::new();
    weightless(&mut dom);
    let one = cube(&mut dom, 0.0);
    let two = cube(&mut dom, 4.0);
    let [a0, a1] = [one, two].map(|p| attachment(&mut dom, p, CFrame::IDENTITY));
    constrain(
        &mut dom,
        "RopeConstraint",
        a0,
        Some(a1),
        &[num("Length", 6.0), num("Restitution", 1.0)],
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.05);
    shove(&mut dom, two, Vec3::X * 4.0, Vec3::ZERO);
    run(&mut physics, &mut dom, 0.8);
    let (v0, v1) = (velocity(&dom, one).x, velocity(&dom, two).x);
    assert!((v0 - 4.0).abs() < 0.1 && v1.abs() < 0.1, "{v0} {v1}");
}

#[test]
fn a_winch_closes_on_its_target_by_its_responsiveness_up_to_its_speed() {
    for (length, target, speed, sharp, seconds, at) in [
        (20.0, 4.0, 2.0, 45.0, 1.0, 18.0),
        (8.0, 7.0, 8.0, 45.0, 0.5, 7.41),
        (10.0, 4.0, 2.0, 5.0, 1.0, 9.85),
        (8.0, 7.0, 8.0, 1e4, 0.5, 7.0),
    ] {
        let mut props = winch(length, target, speed, 1e6).to_vec();
        props.push(num("WinchResponsiveness", sharp));
        let mut rig = hung("RopeConstraint", 6.0, &props);
        rig.run(seconds);
        let now = rig.dom.float_property(rig.held, "Length").unwrap();
        assert!((now - at).abs() < 0.05, "{sharp}: {now}");
    }
}

#[test]
fn a_joint_holds_a_load_out_on_its_arm_up_to_its_torque_limit() {
    let ball = |torque| vec![num("MaxFrictionTorqueXml", torque)];
    let hinge = |torque| vec![("ActuatorType", MOTOR), num("MotorMaxTorque", torque)];
    let flat = CFrame {
        position: Vec3::ZERO,
        rotation: glam::Mat3::from_cols(Vec3::Z, Vec3::Y, Vec3::NEG_X),
    };
    for (class, props, axes, holds) in [
        ("BallSocketConstraint", ball(1e6), CFrame::IDENTITY, true),
        ("BallSocketConstraint", ball(1.0), CFrame::IDENTITY, false),
        ("HingeConstraint", hinge(1e6), flat, true),
        ("HingeConstraint", hinge(1.0), flat, false),
    ] {
        let mut dom = Dom::new();
        let base = post(&mut dom, AT);
        let load = block(&mut dom, AT + Vec3::X * 3.0, false);
        let a0 = attachment(&mut dom, base, axes);
        let arm = CFrame {
            position: Vec3::X * -3.0,
            ..axes
        };
        let a1 = attachment(&mut dom, load, arm);
        let id = constrain(&mut dom, class, a0, Some(a1), &props);
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 4.0);
        let sank = AT.y - position(&dom, load).y;
        assert_eq!(sank < 0.05, holds, "{class} {holds}: {sank}");
        let carried = physics.constraint_debug(id, 1).0.y.abs();
        assert!(!holds || (carried - MASS * G).abs() < 10.0, "{carried}");
    }
}
