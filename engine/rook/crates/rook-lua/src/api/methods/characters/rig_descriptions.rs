//! HumanoidRigDescription and DigitsRigDescription: the joint name lists
//! and named joint lookup (docs/behavior/characters/rigs.md#rig-descriptions).

use mlua::{Lua, Table};
use rook_dom::{Dom, DomError, InstanceId};
use rook_reflection::database;
use rook_types::{CFrame, Value, Vector3};
use rustc_hash::FxHashMap;

use crate::api::methods::script_context::require_capability;
use crate::api::methods::{mutate, ret_instance};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::convert::vector3_to_lua;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::types::LCFrame;
use crate::types::enums::named_item;

/// The 22 standard joint names, in hierarchy order (creator-docs
/// HumanoidRigDescription:GetJointNames).
const JOINT_NAMES: [&str; 22] = [
    "Root",
    "Waist",
    "Spine",
    "Chest",
    "Neck",
    "HeadBase",
    "LeftClavicle",
    "LeftShoulder",
    "LeftElbow",
    "LeftWrist",
    "RightClavicle",
    "RightShoulder",
    "RightElbow",
    "RightWrist",
    "LeftHip",
    "LeftKnee",
    "LeftAnkle",
    "LeftToeBase",
    "RightHip",
    "RightKnee",
    "RightAnkle",
    "RightToeBase",
];

/// The 15 joints of an R15 rig (creator-docs GetR15JointNames).
const R15_JOINT_NAMES: [&str; 15] = [
    "Root",
    "Waist",
    "Neck",
    "LeftShoulder",
    "LeftElbow",
    "LeftWrist",
    "RightShoulder",
    "RightElbow",
    "RightWrist",
    "LeftHip",
    "LeftKnee",
    "LeftAnkle",
    "RightHip",
    "RightKnee",
    "RightAnkle",
];

/// The 6 joints of an R6 rig (creator-docs GetR6JointNames).
const R6_JOINT_NAMES: [&str; 6] = [
    "Root",
    "Neck",
    "LeftShoulder",
    "RightShoulder",
    "LeftHip",
    "RightHip",
];

/// R15 body part names, each paired with the joint that moves it
/// (creator-docs GetJointFromName accepts both).
const R15_PART_ALIASES: [(&str, &str); 15] = [
    ("LowerTorso", "Root"),
    ("UpperTorso", "Waist"),
    ("Head", "Neck"),
    ("LeftUpperArm", "LeftShoulder"),
    ("LeftLowerArm", "LeftElbow"),
    ("LeftHand", "LeftWrist"),
    ("RightUpperArm", "RightShoulder"),
    ("RightLowerArm", "RightElbow"),
    ("RightHand", "RightWrist"),
    ("LeftUpperLeg", "LeftHip"),
    ("LeftLowerLeg", "LeftKnee"),
    ("LeftFoot", "LeftAnkle"),
    ("RightUpperLeg", "RightHip"),
    ("RightLowerLeg", "RightKnee"),
    ("RightFoot", "RightAnkle"),
];

fn joint_property(name: &str) -> Option<&'static str> {
    if let Some(&joint) = JOINT_NAMES
        .iter()
        .find(|joint| joint.eq_ignore_ascii_case(name))
    {
        return Some(joint);
    }
    R15_PART_ALIASES
        .iter()
        .find(|(part, _)| part.eq_ignore_ascii_case(name))
        .map(|&(_, joint)| joint)
}

fn string_array(lua: &Lua, names: &[&str]) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    for (i, name) in names.iter().enumerate() {
        t.raw_set(i + 1, *name)?;
    }
    Ok(t)
}

fn joint_names(lua: &Lua, _: InstanceId, _: &Args, names: &[&str]) -> ApiResult<Outcome> {
    Outcome::ret(lua, string_array(lua, names)?)
}

pub(super) fn humanoid_joint_names(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    joint_names(lua, this, a, &JOINT_NAMES)
}

pub(super) fn humanoid_r15_joint_names(
    lua: &Lua,
    this: InstanceId,
    a: &Args,
) -> ApiResult<Outcome> {
    joint_names(lua, this, a, &R15_JOINT_NAMES)
}

pub(super) fn humanoid_r6_joint_names(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    joint_names(lua, this, a, &R6_JOINT_NAMES)
}

pub(super) fn humanoid_joint_from_name(
    lua: &Lua,
    this: InstanceId,
    a: &Args,
) -> ApiResult<Outcome> {
    let name = a.string(0)?;
    let found = joint_property(&name).and_then(|prop| {
        with_world(lua, |w| {
            w.dom
                .ref_property(this, prop)
                .filter(|&id| !w.dom.is_destroyed(id))
        })
    });
    ret_instance(lua, found)
}

/// The name of the `RigLabel` item argument `i` names, as an EnumItem, its
/// number or its name. An item with no property on the class (a finger label
/// on a HumanoidRigDescription, `Invalid`) maps to nothing.
fn rig_label(lua: &Lua, a: &Args, i: usize) -> ApiResult<&'static str> {
    let value = a.enum_value(lua, i, "RigLabel")?;
    Ok(database()
        .enum_by_name("RigLabel")
        .and_then(|e| e.item_name(value))
        .unwrap_or("Invalid"))
}

pub(super) fn humanoid_get_joint(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let label = rig_label(lua, a, 0)?;
    let found = with_world(lua, |w| w.dom.ref_property(this, label));
    ret_instance(lua, found)
}

/// Set the joint property a label names. A label with no property on this
/// class does nothing, and the property takes any Instance, as assigning it
/// from a script does; an explicit nil clears it. Measured: game scripts are
/// denied before their arguments are read.
pub(super) fn set_joint(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    require_capability(lua, "SetJoint")?;
    let label = rig_label(lua, a, 0)?;
    let joint = a.object(1)?;
    mutate(lua, |w| {
        w.dom
            .set_property_by_name(this, label, Value::Ref(joint.map(InstanceId::to_ref)))
    })?;
    Outcome::ret(lua, ())
}

pub(super) fn humanoid_r15_joint_labels(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let labels = lua.create_table()?;
    for (i, name) in R15_JOINT_NAMES.iter().enumerate() {
        labels.raw_set(i + 1, named_item(lua, "RigLabel", name)?)?;
    }
    Outcome::ret(lua, labels)
}

pub(super) fn humanoid_set_tpose_adjustment(
    lua: &Lua,
    this: InstanceId,
    a: &Args,
) -> ApiResult<Outcome> {
    let label = rig_label(lua, a, 0)?;
    let transform = a.userdata::<LCFrame>(1, "CFrame")?.0;
    let property = format!("{label}TposeAdjustment");
    mutate(lua, |w| {
        w.dom
            .set_property_by_name(this, &property, Value::CFrame(transform))
    })?;
    Outcome::ret(lua, ())
}

/// DigitsRigDescription's runtime finger controls, by instance. Measured:
/// every finger starts at zero.
const DEFAULT_FINGER_CONTROL: [f32; 3] = [0.0, 0.0, 0.0];

const FINGER_NAMES: [&str; 5] = ["Thumb", "Index", "Middle", "Ring", "Pinky"];

#[derive(Debug, Default)]
pub(crate) struct DigitsState {
    controls: FxHashMap<InstanceId, [[f32; 3]; 5]>,
}

impl DigitsState {
    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.controls.remove(&id);
    }

    pub(super) fn get(&self, id: InstanceId, finger: usize) -> [f32; 3] {
        self.controls
            .get(&id)
            .map_or(DEFAULT_FINGER_CONTROL, |c| c[finger])
    }

    fn set(&mut self, id: InstanceId, finger: usize, control: [f32; 3]) {
        let controls = self
            .controls
            .entry(id)
            .or_insert([DEFAULT_FINGER_CONTROL; 5]);
        controls[finger] = control;
    }
}

fn finger_index(a: &Args, i: usize) -> ApiResult<usize> {
    let n = a.number(i)?;
    if !n.is_finite() || n.fract() != 0.0 || !(1.0..=5.0).contains(&n) {
        return Err(ScriptError(
            "fingerIndex must be an integer from 1 to 5".into(),
        ));
    }
    Ok(n as usize - 1)
}

fn clamp_control(v: glam::Vec3) -> [f32; 3] {
    let one = |x: f32, lo: f32, hi: f32| if x.is_nan() { 0.0 } else { x.clamp(lo, hi) };
    [one(v.x, 0.0, 1.0), one(v.y, -1.0, 1.0), one(v.z, -1.0, 1.0)]
}

/// Drive the finger's three mapped joints from `control`: extension curls
/// all three phalanges about X, lateral Y and axial Z rotate the proximal
/// joint by up to 50 degrees each (creator-docs DigitsRigDescription
/// control ranges; exact joint-angle distribution is Inference).
fn drive_finger(
    dom: &mut Dom,
    desc: InstanceId,
    finger: usize,
    control: [f32; 3],
) -> Result<(), DomError> {
    let curl = (1.0 - control[0]) * 90.0_f32.to_radians();
    let lateral = control[1] * 50.0_f32.to_radians();
    let axial = control[2] * 50.0_f32.to_radians();
    for (joint_index, suffix) in ["1", "2", "3"].into_iter().enumerate() {
        let prop = format!("{}{suffix}", FINGER_NAMES[finger]);
        let Some(joint) = dom.ref_property(desc, &prop) else {
            continue;
        };
        if dom.is_destroyed(joint)
            || !(dom.is_a(joint, "Motor6D")
                || dom.is_a(joint, "AnimationConstraint")
                || dom.is_a(joint, "Bone"))
        {
            continue;
        }
        let transform = if joint_index == 0 {
            CFrame::angles(curl, lateral, axial)
        } else {
            CFrame::angles(curl, 0.0, 0.0)
        };
        dom.set_property_by_name(joint, "Transform", Value::CFrame(transform))?;
    }
    Ok(())
}

fn store_control(lua: &Lua, desc: InstanceId, finger: usize, control: [f32; 3]) -> ApiResult<()> {
    mutate(lua, |w| {
        w.digits.set(desc, finger, control);
        drive_finger(&mut w.dom, desc, finger, control)
    })
}

pub(super) fn digits_get_finger_control(
    lua: &Lua,
    this: InstanceId,
    a: &Args,
) -> ApiResult<Outcome> {
    let finger = finger_index(a, 0)?;
    let control = with_world(lua, |w| w.digits.get(this, finger));
    Outcome::ret(
        lua,
        vector3_to_lua(Vector3::new(control[0], control[1], control[2])),
    )
}

pub(super) fn digits_get_finger_tip(lua: &Lua, _this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let _ = finger_index(a, 0)?;
    Outcome::ret(lua, vector3_to_lua(Vector3::new(0.0, 0.0, 0.0)))
}

pub(super) fn digits_set_finger_control(
    lua: &Lua,
    this: InstanceId,
    a: &Args,
) -> ApiResult<Outcome> {
    let finger = finger_index(a, 0)?;
    let control = clamp_control(a.vector3(1)?.0);
    store_control(lua, this, finger, control)?;
    Outcome::ret(lua, ())
}

/// SetFingerTip's inverse kinematics is approximated from the vector from
/// the parent part's position to the world-space target and the finger's
/// Size property; Rook does not reproduce Roblox's Ptolemy solver.
pub(super) fn digits_set_finger_tip(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let finger = finger_index(a, 0)?;
    let point = a.vector3(1)?.0;
    let (base, size) = with_world(lua, |w| {
        let base = w
            .dom
            .parent(this)
            .and_then(|p| w.dom.cframe_property(p, "CFrame"))
            .map_or(glam::Vec3::ZERO, |c| c.position);
        let prop = format!("{}Size", FINGER_NAMES[finger]);
        let size = w.dom.float_property(this, &prop).unwrap_or(1.0);
        (
            base,
            if size.is_finite() && size > 0.0 {
                size
            } else {
                1.0
            },
        )
    });
    let delta = point - base;
    let distance = delta.length();
    let chain = 3.0 * size;
    let control = if delta.is_finite() && distance.is_finite() {
        let extension = if chain > 0.0 {
            (distance / chain).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let direction = if distance > 1e-6 {
            delta / distance
        } else {
            glam::Vec3::ZERO
        };
        [
            extension,
            direction.x.clamp(-1.0, 1.0),
            direction.y.clamp(-1.0, 1.0),
        ]
    } else {
        [1.0, 0.0, 0.0]
    };
    store_control(lua, this, finger, control)?;
    Outcome::ret(lua, ())
}
