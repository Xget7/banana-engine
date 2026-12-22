use std::f32::consts::FRAC_PI_2;

use glam::Vec3;
use rook_dom::{Dom, InstanceId};
use rook_types::{CFrame, Value};

use super::aligners::{apart, attachment, constrain, rotation, weightless};
use super::holding::{AT, post, shove};
use super::{block, position, run, v3};
use crate::{Authority, Physics};

type Props = Vec<(&'static str, Value)>;

struct Scene {
    class: &'static str,
    away: Vec3,
    floats: bool,
    linear: Vec3,
    angular: Vec3,
    props: Props,
}

fn scene(class: &'static str, away: Vec3, props: Props) -> Scene {
    Scene {
        class,
        away,
        floats: true,
        linear: Vec3::ZERO,
        angular: Vec3::ZERO,
        props,
    }
}

fn num(name: &'static str, value: f32) -> (&'static str, Value) {
    (name, Value::Float32(value))
}

fn on(name: &'static str) -> (&'static str, Value) {
    (name, Value::Bool(true))
}

fn scenes() -> Vec<Scene> {
    let motor = ("ActuatorType", Value::Enum(1));
    let servo = ("ActuatorType", Value::Enum(2));
    let bouncy = num("Restitution", 0.7);
    vec![
        scene(
            "AngularVelocity",
            Vec3::X * 5.0,
            vec![
                ("AngularVelocity", v3(0.0, 3.0, 0.0)),
                ("RelativeTo", Value::Enum(2)),
                num("MaxTorque", 9.0),
            ],
        ),
        scene("LineForce", Vec3::X * 9.0, vec![num("Magnitude", 30.0)]),
        Scene {
            angular: Vec3::new(0.5, 0.0, 2.0),
            ..scene(
                "TorsionSpringConstraint",
                Vec3::X * 5.0,
                vec![
                    num("Stiffness", 20.0),
                    num("Damping", 1.0),
                    on("LimitsEnabled"),
                    num("MaxAngle", 15.0),
                    bouncy.clone(),
                ],
            )
        },
        Scene {
            angular: Vec3::new(0.0, 1.5, 1.0),
            ..scene(
                "UniversalConstraint",
                Vec3::ZERO,
                vec![on("LimitsEnabled"), num("MaxAngle", 25.0), bouncy.clone()],
            )
        },
        Scene {
            linear: Vec3::new(1.0, 2.0, 0.5),
            ..scene("PlaneConstraint", Vec3::new(0.0, 3.0, 0.0), vec![])
        },
        Scene {
            floats: false,
            ..scene(
                "RopeConstraint",
                Vec3::new(3.0, -5.0, 0.0),
                vec![
                    num("Length", 7.0),
                    on("WinchEnabled"),
                    num("WinchTarget", 4.0),
                    num("WinchSpeed", 3.0),
                    num("WinchForce", 1e5),
                    num("WinchResponsiveness", 20.0),
                ],
            )
        },
        Scene {
            linear: Vec3::new(5.0, 1.0, 0.0),
            ..scene(
                "RopeConstraint",
                Vec3::X * 4.0,
                vec![num("Length", 6.0), bouncy.clone()],
            )
        },
        Scene {
            floats: false,
            linear: Vec3::Z * 2.0,
            ..scene(
                "RodConstraint",
                Vec3::X * 5.0,
                vec![
                    num("Length", 5.0),
                    on("LimitsEnabled"),
                    num("LimitAngle0", 60.0),
                    num("LimitAngle1", 180.0),
                ],
            )
        },
        Scene {
            linear: Vec3::X * -3.0,
            ..scene(
                "SpringConstraint",
                Vec3::X * 5.0,
                vec![
                    num("Stiffness", 40.0),
                    num("FreeLength", 1.0),
                    on("LimitsEnabled"),
                    num("MinLength", 3.0),
                    num("MaxLength", 6.0),
                ],
            )
        },
        Scene {
            angular: Vec3::new(2.0, 0.0, 1.0),
            ..scene(
                "BallSocketConstraint",
                Vec3::ZERO,
                vec![
                    on("LimitsEnabled"),
                    num("UpperAngle", 20.0),
                    on("TwistLimitsEnabled"),
                    bouncy.clone(),
                ],
            )
        },
        scene(
            "HingeConstraint",
            Vec3::ZERO,
            vec![
                motor.clone(),
                num("AngularVelocity", 20.0),
                num("MotorMaxTorque", 1e5),
                num("MotorMaxAcceleration", 3.0),
                on("LimitsEnabled"),
                num("UpperAngle", 30.0),
                bouncy.clone(),
            ],
        ),
        scene(
            "PrismaticConstraint",
            Vec3::ZERO,
            vec![
                servo,
                num("TargetPosition", 4.0),
                num("Speed", 8.0),
                num("ServoMaxForce", 1e5),
                num("LinearResponsiveness", 10.0),
            ],
        ),
        scene(
            "CylindricalConstraint",
            Vec3::ZERO,
            vec![
                motor,
                num("Velocity", 30.0),
                num("MotorMaxForce", 1e5),
                num("MotorMaxAcceleration", 5.0),
                on("LimitsEnabled"),
                num("UpperLimit", 2.0),
                bouncy,
            ],
        ),
        Scene {
            floats: false,
            ..scene(
                "AlignPosition",
                Vec3::X * 15.0,
                vec![num("MaxForce", 5000.0), num("Responsiveness", 100.0)],
            )
        },
    ]
}

struct Built {
    dom: Dom,
    load: InstanceId,
    held: InstanceId,
}

fn build(scene: &Scene) -> Built {
    let mut dom = Dom::new();
    if scene.floats {
        weightless(&mut dom);
    }
    let base = post(&mut dom, AT);
    let load = block(&mut dom, AT + scene.away, false);
    let a = attachment(&mut dom, load, CFrame::IDENTITY);
    let b = attachment(&mut dom, base, CFrame::angles(FRAC_PI_2, 0.0, 0.0));
    let pushes = ["AlignPosition", "AngularVelocity", "LineForce"].contains(&scene.class);
    let ends = if pushes { [a, b] } else { [b, a] };
    let held = constrain(&mut dom, scene.class, ends[0], Some(ends[1]), &scene.props);
    shove(&mut dom, load, scene.linear, scene.angular);
    Built { dom, load, held }
}

const FRAMES: usize = 60;

fn path(built: &mut Built, mut step: impl FnMut(usize, &mut Dom, InstanceId)) -> Vec<CFrame> {
    let start = built.dom.cframe_property(built.load, "CFrame").unwrap();
    let mut path = vec![start];
    for i in 0..FRAMES {
        step(i, &mut built.dom, built.load);
        path.push(built.dom.cframe_property(built.load, "CFrame").unwrap());
    }
    path
}

fn frame(physics: &mut Physics, dom: &mut Dom) {
    run(physics, dom, 1.0 / 60.0);
}

fn alone(scene: &Scene, physics: impl Fn(InstanceId) -> Physics) -> (Vec<CFrame>, Built) {
    let mut built = build(scene);
    let mut physics = physics(built.load);
    let path = path(&mut built, |_, dom, _| frame(&mut physics, dom));
    (path, built)
}

fn handed_over(scene: &Scene) -> Vec<CFrame> {
    let mut built = build(scene);
    let mut server = Physics::new();
    let mut client = Physics::with_authority(Authority::Only(Vec::new()));
    path(&mut built, |i, dom, load| {
        if i == FRAMES / 3 {
            server.set_authority(dom, Authority::Except(vec![load]));
            client.set_authority(dom, Authority::Only(vec![load]));
        }
        if i == 2 * FRAMES / 3 {
            server.set_authority(dom, Authority::Except(Vec::new()));
            client.set_authority(dom, Authority::Only(Vec::new()));
        }
        let away = (FRAMES / 3..2 * FRAMES / 3).contains(&i);
        frame(if away { &mut client } else { &mut server }, dom);
    })
}

fn furthest(a: &[CFrame], b: &[CFrame]) -> (f32, f32) {
    a.iter().zip(b).fold((0.0, 0.0), |(moved, turned), (a, b)| {
        (
            f32::max(moved, a.position.distance(b.position)),
            f32::max(turned, apart(a.rotation, b.rotation)),
        )
    })
}

#[test]
fn a_server_and_an_owner_move_a_constrained_part_the_same_way() {
    for scene in scenes() {
        let class = scene.class;
        let (server, built) = alone(&scene, |_| Physics::new());
        let (owner, _) = alone(&scene, |load| {
            Physics::with_authority(Authority::Only(vec![load]))
        });
        assert_eq!(server, owner, "{class}");
        let moved = position(&built.dom, built.load).distance(AT + scene.away);
        let turned = apart(glam::Mat3::IDENTITY, rotation(&built.dom, built.load));
        assert!(moved + turned > 0.05, "{class} never moved");
    }
}

#[test]
fn two_runs_of_a_constrained_part_are_the_same_to_the_bit() {
    for scene in scenes() {
        let run = || alone(&scene, |_| Physics::new());
        let ((a, one), (b, two)) = (run(), run());
        assert_eq!(a, b, "{}", scene.class);
        for name in ["CurrentAngle", "CurrentPosition", "CurrentDistance"] {
            let read = |b: &Built| b.dom.float_property(b.held, name).map(f32::to_bits);
            assert_eq!(read(&one), read(&two), "{}", scene.class);
        }
    }
}

#[test]
fn a_constrained_part_goes_on_the_same_when_its_owner_changes() {
    for scene in scenes() {
        let class = scene.class;
        let (server, _) = alone(&scene, |_| Physics::new());
        let (moved, turned) = furthest(&server, &handed_over(&scene));
        assert!(moved < 0.05 && turned < 0.05, "{class}: {moved} {turned}");
    }
}
