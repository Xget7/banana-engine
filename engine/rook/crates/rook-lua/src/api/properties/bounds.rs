use glam::Vec3;
use mlua::Value as LuaValue;
use rook_dom::{Dom, InstanceId};
use rook_types::{CFrame, Color3, Value, Vector3};

use crate::runtime::ctx::convert::loose_number;
use crate::runtime::world::World;

#[derive(Clone, Copy)]
enum Rule {
    AtLeast(f64),
    AtMost(f64),
    Within(f64, f64),
    Capped(f64, f64),
    Setting { low: f64, high: f64, endless: bool },
    Whole { low: f64, high: f64, nan: f64 },
    Positive,
    MustBePositive,
    Direction,
    UnitAtMost,
    Renormalized,
    Placed,
    Seated,
    Named,
    Dropped,
    Rounded,
    EachWithin(f64, f64),
    PartSize,
    Finite,
    Bytes,
}

use Rule::*;

const INF: f64 = f64::INFINITY;
const fn floor(low: f64) -> Rule {
    AtLeast(low)
}
const fn setting(low: f64, high: f64) -> Rule {
    Setting {
        low,
        high,
        endless: false,
    }
}
const UNIT: Rule = Within(0.0, 1.0);
const DEGREES: Rule = Within(-180.0, 180.0);
const HALF_TURN: Rule = Within(0.0, 180.0);
const RESPONSIVENESS: Rule = Within(5.0, 200.0);
const ACCELERATION: Rule = Within(0.0, 500_000.0);
const ENDLESS: Rule = Setting {
    low: 0.0,
    high: INF,
    endless: true,
};
const FRICTION: Rule = setting(0.0, 2.0);
const DIRECTION: Rule = Direction;

const RULES: &[(&str, &[(&str, Rule)])] = &[
    (
        "AirController",
        &[
            ("BalanceMaxTorque", ENDLESS),
            ("BalanceSpeed", setting(0.0, INF)),
            ("MoveMaxForce", ENDLESS),
            ("TurnMaxTorque", ENDLESS),
            ("TurnSpeedFactor", setting(0.0, INF)),
        ],
    ),
    (
        "AlignOrientation",
        &[
            ("MaxAngularVelocity", floor(0.0)),
            ("MaxTorque", floor(0.0)),
            ("Responsiveness", RESPONSIVENESS),
        ],
    ),
    (
        "AlignPosition",
        &[
            ("MaxAxesForce", EachWithin(0.0, INF)),
            ("MaxForce", floor(0.0)),
            ("MaxVelocity", floor(0.0)),
            ("Responsiveness", RESPONSIVENESS),
        ],
    ),
    ("AngularVelocity", &[("MaxTorque", floor(0.0))]),
    (
        "AvatarClothingRules",
        &[
            ("ClassicPantsAccessoryOverride", Rounded),
            ("ClassicShirtsAccessoryOverride", Rounded),
            ("ClassicTShirtsAccessoryOverride", Rounded),
            ("LeftShoesAccessoryOverride", Rounded),
            ("RightShoesAccessoryOverride", Rounded),
        ],
    ),
    (
        "BallSocketConstraint",
        &[
            ("MaxFrictionTorque", floor(0.0)),
            ("Radius", floor(0.0)),
            ("Restitution", UNIT),
            ("TwistLowerAngle", DEGREES),
            ("TwistUpperAngle", DEGREES),
            ("UpperAngle", HALF_TURN),
        ],
    ),
    (
        "BasePart",
        &[
            ("AssemblyAngularVelocity", Finite),
            ("AssemblyLinearVelocity", Finite),
            ("CollisionGroup", Named),
            ("Color", Bytes),
            (
                "RootPriority",
                Whole {
                    low: -127.0,
                    high: 127.0,
                    nan: 0.0,
                },
            ),
            (
                "CollisionGroupId",
                Whole {
                    low: -1.0,
                    high: 31.0,
                    nan: 0.0,
                },
            ),
            ("RotVelocity", Finite),
            ("Size", PartSize),
            ("Velocity", Finite),
        ],
    ),
    (
        "ClimbController",
        &[
            ("AccelerationTime", setting(0.0, INF)),
            ("BalanceMaxTorque", ENDLESS),
            ("BalanceSpeed", setting(0.0, INF)),
            ("MoveMaxForce", ENDLESS),
        ],
    ),
    ("ControllerBase", &[("MoveSpeedFactor", setting(0.0, INF))]),
    (
        "ControllerManager",
        &[
            ("BaseMoveSpeed", setting(0.0, INF)),
            ("BaseTurnSpeed", setting(0.0, INF)),
            ("FacingDirection", DIRECTION),
            ("MovingDirection", UnitAtMost),
            ("UpDirection", DIRECTION),
        ],
    ),
    (
        "ControllerPartSensor",
        &[
            ("HitFrame", Placed),
            ("HitNormal", DIRECTION),
            ("LadderSearchHeight", floor(0.0)),
            ("LadderSearchOffset", floor(0.0)),
            ("SearchDistance", AtMost(15_000.0)),
        ],
    ),
    (
        "CylindricalConstraint",
        &[
            ("AngularResponsiveness", RESPONSIVENESS),
            ("AngularRestitution", UNIT),
            ("AngularSpeed", floor(0.0)),
            ("InclinationAngle", DEGREES),
            ("LowerAngle", DEGREES),
            ("MotorMaxAngularAcceleration", ACCELERATION),
            ("MotorMaxTorque", floor(0.0)),
            ("ServoMaxTorque", floor(0.0)),
            ("UpperAngle", DEGREES),
        ],
    ),
    (
        "Explosion",
        &[
            ("BlastRadius", Within(0.0, 100.0)),
            ("DestroyJointRadiusPercent", UNIT),
            ("LocalTransparencyModifier", UNIT),
        ],
    ),
    (
        "GroundController",
        &[
            ("AccelerationTime", setting(0.0, INF)),
            ("BalanceMaxTorque", ENDLESS),
            ("BalanceSpeed", setting(0.0, INF)),
            ("DecelerationTime", setting(0.0, INF)),
            ("Friction", FRICTION),
            ("FrictionWeight", setting(0.0, 100.0)),
            ("GroundOffset", setting(0.0, INF)),
            ("TurnSpeedFactor", setting(0.0, INF)),
        ],
    ),
    (
        "HingeConstraint",
        &[
            ("AngularResponsiveness", RESPONSIVENESS),
            ("AngularSpeed", floor(0.0)),
            ("LowerAngle", DEGREES),
            ("MotorMaxAcceleration", ACCELERATION),
            ("MotorMaxTorque", floor(0.0)),
            ("Radius", floor(0.0)),
            ("Restitution", UNIT),
            ("ServoMaxTorque", floor(0.0)),
            ("UpperAngle", DEGREES),
        ],
    ),
    ("JointInstance", &[("C0", Seated), ("C1", Seated)]),
    ("Light", &[("Range", Within(0.0, 120.0))]),
    ("LineForce", &[("MaxForce", floor(0.0))]),
    ("LinearVelocity", &[("LineDirection", Renormalized)]),
    (
        "Part",
        &[
            ("Elasticity", UNIT),
            ("FormFactor", Dropped),
            ("Friction", Within(0.0, 2.0)),
        ],
    ),
    (
        "RodConstraint",
        &[
            ("Length", floor(0.2)),
            ("LimitAngle0", HALF_TURN),
            ("LimitAngle1", HALF_TURN),
            ("Thickness", floor(0.0)),
        ],
    ),
    (
        "RopeConstraint",
        &[
            ("Length", floor(0.0)),
            ("Restitution", UNIT),
            ("Thickness", floor(0.0)),
            ("WinchForce", floor(0.0)),
            ("WinchResponsiveness", RESPONSIVENESS),
            ("WinchSpeed", floor(0.0)),
            ("WinchTarget", floor(0.0)),
        ],
    ),
    (
        "SlidingBallConstraint",
        &[
            ("MotorMaxAcceleration", floor(0.0)),
            ("MotorMaxForce", floor(0.0)),
            ("Restitution", UNIT),
            ("ServoMaxForce", floor(0.0)),
            ("Size", floor(0.0)),
            ("Speed", floor(0.0)),
        ],
    ),
    (
        "SpringConstraint",
        &[
            ("Coils", Within(0.0, 8.0)),
            ("Damping", floor(0.0)),
            ("FreeLength", floor(0.1)),
            ("MaxForce", floor(0.0)),
            ("MaxLength", floor(0.1)),
            ("MinLength", floor(0.0)),
            ("Radius", floor(0.0)),
            ("Stiffness", floor(0.0)),
            ("Thickness", floor(0.0)),
        ],
    ),
    (
        "SwimController",
        &[
            ("AccelerationTime", setting(0.0, INF)),
            ("PitchMaxTorque", ENDLESS),
            ("PitchSpeedFactor", setting(0.0, INF)),
            ("RollMaxTorque", ENDLESS),
            ("RollSpeedFactor", setting(0.0, INF)),
        ],
    ),
    (
        "Terrain",
        &[
            ("WaterReflectance", UNIT),
            ("WaterTransparency", UNIT),
            ("WaterWaveSize", UNIT),
            ("WaterWaveSpeed", Within(0.0, 100.0)),
        ],
    ),
    (
        "TerrainDetail",
        &[
            ("EmissiveStrength", Within(0.0, INF)),
            ("EmissiveTint", EachWithin(0.0, 1.0)),
            ("StudsPerTile", Positive),
        ],
    ),
    (
        "TextGenerator",
        &[
            (
                "Seed",
                Whole {
                    low: i32::MIN as f64,
                    high: i32::MAX as f64,
                    nan: 0.0,
                },
            ),
            ("Temperature", Capped(0.4, 1.0)),
            ("TopP", Capped(0.5, 1.0)),
        ],
    ),
    (
        "TorsionSpringConstraint",
        &[
            ("Coils", Within(0.0, 8.0)),
            ("Damping", floor(0.0)),
            ("MaxAngle", Within(0.1, 180.0)),
            ("MaxTorque", floor(0.0)),
            ("Radius", floor(0.0)),
            ("Restitution", UNIT),
            ("Stiffness", floor(0.0)),
        ],
    ),
    (
        "UIAspectRatioConstraint",
        &[("AspectRatio", MustBePositive)],
    ),
    (
        "UITextSizeConstraint",
        &[
            (
                "MaxTextSize",
                Whole {
                    low: 1.0,
                    high: 100.0,
                    nan: 1.0,
                },
            ),
            (
                "MinTextSize",
                Whole {
                    low: 1.0,
                    high: 100.0,
                    nan: 1.0,
                },
            ),
        ],
    ),
    (
        "UniversalConstraint",
        &[
            ("MaxAngle", DEGREES),
            ("Radius", floor(0.0)),
            ("Restitution", UNIT),
        ],
    ),
    (
        "Workspace",
        &[
            ("AirDensity", Within(0.0, 10.0)),
            ("AirTurbulenceIntensity", UNIT),
            ("Gravity", Within(0.0, 1000.0)),
        ],
    ),
];

fn rule(dom: &Dom, id: InstanceId, name: &str) -> Option<Rule> {
    RULES.iter().find_map(|(class, rules)| {
        let (_, rule) = rules.iter().find(|(property, _)| *property == name)?;
        dom.is_a(id, class).then_some(*rule)
    })
}

fn each(v: Vec3, f: impl Fn(f64) -> f64) -> Vec3 {
    let f = |x: f32| f(f64::from(x)) as f32;
    Vec3::new(f(v.x), f(v.y), f(v.z))
}

pub(crate) fn kept(
    w: &World,
    id: InstanceId,
    name: &str,
    given: &LuaValue,
    converted: Value,
) -> Result<Option<Value>, String> {
    let Some(rule) = rule(&w.dom, id, name) else {
        return Ok(Some(converted));
    };
    let number = |n: f64, value: &Value| match value {
        Value::Float32(_) => Value::Float32(n as f32),
        Value::Float64(_) => Value::Float64(n),
        other => other.clone(),
    };
    let scalar = match &converted {
        Value::Float32(n) => Some(f64::from(*n)),
        Value::Float64(n) => Some(*n),
        _ => None,
    };
    let kept = match (rule, &converted) {
        (Whole { low, high, nan }, Value::Int32(_)) => {
            let n = loose_number(given).unwrap_or(nan);
            let n = if n.is_nan() { nan } else { n.clamp(low, high) };
            Value::Int32(n as i32)
        }
        (EachWithin(low, high), Value::Vector3(v)) => {
            Value::Vector3(Vector3(each(v.0, |x| x.max(low).min(high))))
        }
        (EachWithin(low, high), Value::Color3(c)) => {
            let f = |x: f32| f64::from(x).max(low).min(high) as f32;
            Value::Color3(Color3::new(f(c.r), f(c.g), f(c.b)))
        }
        (UnitAtMost, Value::Vector3(v)) if v.0.length() <= 1.0 => converted,
        (Direction | UnitAtMost, Value::Vector3(v)) => match v.0 / v.0.length() {
            unit if unit.is_finite() => Value::Vector3(Vector3(unit)),
            _ => return Ok(None),
        },
        (Renormalized, Value::Vector3(v)) => {
            let once = v.0 / v.0.length();
            let twice = once / once.length();
            if !twice.is_finite() {
                return Ok(None);
            }
            Value::Vector3(Vector3(twice))
        }
        (Placed, Value::CFrame(c)) if c.position.is_nan() => return Ok(None),
        (Seated, Value::CFrame(c)) if !c.position.is_finite() || c.rotation.is_nan() => {
            Value::CFrame(CFrame::IDENTITY)
        }
        (Named, Value::String(s)) if s.is_empty() => return Ok(None),
        (Dropped, _) => return Ok(None),
        (Rounded, Value::Int64(_)) => match loose_number(given) {
            Some(n) => Value::Int64(n.round() as i64),
            None => converted,
        },
        (PartSize, Value::Vector3(v)) => {
            if !v.0.is_finite() {
                return Ok(None);
            }
            Value::Vector3(Vector3(each(v.0, |x| x.clamp(0.001, 2048.0))))
        }
        (Finite, Value::Vector3(v)) if !v.0.is_finite() => return Ok(None),
        (Bytes, Value::Color3(c)) => {
            let byte = |x: f32| (x * 255.0) as i32;
            let packed = byte(c.r) | byte(c.g) << 8 | byte(c.b) << 16;
            let [r, g, b, _] = packed.to_le_bytes().map(|x| f32::from(x) / 255.0);
            Value::Color3(Color3::new(r, g, b))
        }
        _ => {
            let Some(n) = scalar else {
                return Ok(Some(converted));
            };
            let n = match rule {
                AtLeast(low) => n.max(low),
                AtMost(high) => n.min(high),
                Within(low, high) => n.clamp(low, high),
                Capped(low, high) => n.min(high).max(low),
                Setting { low, high, endless } => {
                    if n.is_nan() || (n.is_infinite() && high.is_infinite() && !endless) {
                        return Ok(None);
                    }
                    n.clamp(low, high)
                }
                Positive if n <= 0.0 => return Ok(None),
                MustBePositive if n <= 0.0 => {
                    return Err(format!(
                        "{}.{name} set to a non-positive value. Value must be a positive.",
                        w.dom.class_name(id)
                    ));
                }
                _ => n,
            };
            number(n, &converted)
        }
    };
    Ok(Some(kept))
}
