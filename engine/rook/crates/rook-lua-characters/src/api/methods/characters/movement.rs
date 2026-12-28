//! Humanoid movement: `Move`, `MoveTo` and the state methods; the drives
//! the physics controller takes each frame (`rook_physics::humanoid`); and
//! what its reports change and fire. Measurements:
//! docs/behavior/characters/movement.md.

use crate::characters_area::AT;
use mlua::{Lua, Value as LuaValue};
use rook_dom::{Dom, DomError, InstanceId};
use rook_physics::humanoid::{Bystander, Drive, Report, State, UNDYING, Unseated};
use rook_physics::joints::{active_joint, endpoints, part_joints};
use rook_reflection::database;
use rook_types::{Value, Vector3};

use crate::MessageType;
use crate::api::methods::mutate;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::convert::vector3_to_lua;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::fire;
use crate::runtime::world::World;
use crate::types::enums::{enum_item, item_name};

use super::root_part;

/// MoveTo gives up after this long (measured: MoveToFinished(false) 8 s
/// after a walk into a wall).
const WALK_TIMEOUT: f64 = 8.0;

/// MoveTo arrives once the root is this close across the ground
/// (measured: it stopped 0.93 studs short, then slid to 0.8).
const ARRIVED: f32 = 1.0;

const SPEED_CHANGE: f32 = 0.05;
const REST_SPEED: f32 = 0.5;

/// `Enum.Material.Air`, the FloorMaterial with no floor.
const AIR: u32 = 1792;
const JUMP_POWER_SCALE: f32 = 1.06;
const FALLEN_ON_ARRIVAL: f64 = 3.5 / 60.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Walk {
    point: glam::Vec3,
    part: Option<InstanceId>,
    started: f64,
    active: bool,
    reached: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OwnState {
    pub humanoid: InstanceId,
    pub state: State,
    pub clear_jump: bool,
}

/// Script state the controller's drives carry.
#[derive(Debug, Default)]
pub(crate) struct Movement {
    pub(crate) died: rustc_hash::FxHashSet<InstanceId>,
    greeted: rustc_hash::FxHashSet<InstanceId>,
    returning: Vec<InstanceId>,
    met: rustc_hash::FxHashSet<InstanceId>,
    headed: rustc_hash::FxHashSet<InstanceId>,
    necked: rustc_hash::FxHashMap<InstanceId, Option<InstanceId>>,
    own_states: Vec<OwnState>,
    broken_here: rustc_hash::FxHashSet<InstanceId>,
    reported: rustc_hash::FxHashMap<InstanceId, State>,
    arriving: Vec<OwnState>,
    unjumped: rustc_hash::FxHashSet<InstanceId>,
    arrived: rustc_hash::FxHashMap<InstanceId, InstanceId>,
    rising: Vec<(InstanceId, f64)>,
    walks: rustc_hash::FxHashMap<InstanceId, Walk>,
    /// States SetStateEnabled turned off, as `State::bit`s.
    disabled: rustc_hash::FxHashMap<InstanceId, u32>,
    stillborn: rustc_hash::FxHashMap<InstanceId, bool>,
    /// The speed each Humanoid's speed event last reported.
    speeds: rustc_hash::FxHashMap<InstanceId, f32>,
}

impl Movement {
    /// The parts walks head for.
    pub(crate) fn held(&self) -> impl Iterator<Item = InstanceId> + '_ {
        self.walks.values().filter_map(|w| w.part)
    }

    pub(super) fn has_lived(&self, humanoid: InstanceId) -> bool {
        self.stillborn.get(&humanoid) == Some(&false)
    }

    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.died.remove(&id);
        self.broken_here.remove(&id);
        self.greeted.remove(&id);
        self.returning.retain(|&h| h != id);
        self.met.remove(&id);
        self.headed.remove(&id);
        self.necked.remove(&id);
        self.reported.remove(&id);
        self.unjumped.remove(&id);
        self.arrived.remove(&id);
        self.rising.retain(|&(h, _)| h != id);
        for joint in self.necked.values_mut() {
            joint.take_if(|joint| *joint == id);
        }
        self.walks.remove(&id);
        self.disabled.remove(&id);
        self.stillborn.remove(&id);
        self.speeds.remove(&id);
    }
}

pub(super) fn native(name: &str) -> Option<super::RawMethod> {
    Some(match name {
        "Move" => move_humanoid,
        "MoveTo" => move_to,
        "GetMoveVelocity" => get_move_velocity,
        "GetRelativeVelocityAtFloor" => get_relative_velocity_at_floor,
        "GetState" => get_state,
        "ChangeState" => change_state,
        "SetStateEnabled" => set_state_enabled,
        "GetStateEnabled" => get_state_enabled,
        _ => return None,
    })
}

fn set(dom: &mut Dom, id: InstanceId, name: &str, value: Value) -> Result<(), DomError> {
    dom.set_property_by_name(id, name, value)
}

/// `Humanoid:Move(direction, relativeToCamera)`: MoveDirection, flat and
/// at most 1 long, turned by the camera's heading when asked. A direction
/// cancels a MoveTo (measured).
fn move_humanoid(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let direction = a.vector3(0)?.0;
    let relative = a.truthy(1);
    mutate(lua, |w| walk_toward(w, this, direction, relative))?;
    Outcome::ret(lua, ())
}

/// `Player:Move(direction, relativeToCamera)`: its character's Humanoid
/// moves (creator-docs Player.Move); without one, nothing happens. The
/// PlayerModule's controls call this every frame.
pub(super) fn move_player(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let direction = a.vector3(0)?.0;
    let relative = a.truthy(1);
    mutate(lua, |w| {
        let humanoid = w
            .dom
            .ref_property(this, "Character")
            .and_then(|c| w.dom.find_first_child_of_class(c, "Humanoid"));
        match humanoid {
            Some(h) => walk_toward(w, h, direction, relative),
            None => Ok(()),
        }
    })?;
    Outcome::ret(lua, ())
}

fn walk_toward(
    w: &mut World,
    humanoid: InstanceId,
    direction: glam::Vec3,
    relative: bool,
) -> Result<(), DomError> {
    let mut d = direction;
    if relative && let Some(camera) = current_camera(&w.dom) {
        let flat = |v: glam::Vec3| glam::Vec3::new(v.x, 0.0, v.z).normalize_or_zero();
        let right = flat(camera.rotation * glam::Vec3::X);
        let back = flat(camera.rotation * glam::Vec3::Z);
        d = right * d.x + back * d.z;
    }
    d.y = 0.0;
    let d = d.clamp_length_max(1.0);
    if d != glam::Vec3::ZERO
        && let Some(walk) = w.area[AT].movement.walks.get_mut(&humanoid)
    {
        walk.active = false;
    }
    set(
        &mut w.dom,
        humanoid,
        "MoveDirection",
        Value::Vector3(Vector3(d)),
    )
}

fn current_camera(dom: &Dom) -> Option<rook_types::CFrame> {
    let ws = dom.find_service("Workspace")?;
    let camera = dom.ref_property(ws, "CurrentCamera")?;
    dom.cframe_property(camera, "CFrame")
}

/// `Humanoid:MoveTo(location, part)`: walk there, or to that spot on the
/// part as it moves (WalkToPoint is then in the part's space, as
/// creator-docs describe).
fn move_to(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let location = a.vector3(0)?.0;
    let part = a.opt_instance(1)?;
    mutate(lua, |w| {
        let part = part.filter(|&p| w.dom.is_a(p, "BasePart"));
        let point = match part.and_then(|p| w.dom.cframe_property(p, "CFrame")) {
            Some(cf) => cf.point_to_object_space(Vector3(location)).0,
            None => location,
        };
        let reached = (w.dom.parent(this))
            .and_then(|model| root_part(&w.dom, model))
            .and_then(|root| w.dom.cframe_property(root, "CFrame"))
            .is_some_and(|root| arrived(location - root.position));
        let walk = Walk {
            point,
            part,
            started: w.scheduler.now(),
            active: true,
            reached,
        };
        w.area[AT].movement.walks.insert(this, walk);
        set(
            &mut w.dom,
            this,
            "WalkToPoint",
            Value::Vector3(Vector3(point)),
        )?;
        let part_ref = part.map(InstanceId::to_ref);
        set(&mut w.dom, this, "WalkToPart", Value::Ref(part_ref))
    })?;
    Outcome::ret(lua, ())
}

fn state_item(lua: &Lua, state: State) -> mlua::Result<LuaValue> {
    let value = database()
        .enum_by_name("HumanoidStateType")
        .and_then(|e| e.item_value(state.name()))
        .unwrap_or(0);
    enum_item(lua, "HumanoidStateType", value)
}

fn state_arg(lua: &Lua, a: &Args, i: usize) -> ApiResult<State> {
    item_name(lua, a.get(i), "HumanoidStateType")
        .and_then(State::from_name)
        .ok_or_else(|| a.wrong(i, "HumanoidStateType"))
}

/// `Humanoid:GetState()`: the controller's state; a Humanoid this
/// DataModel doesn't simulate reads Running, or Dead once it died.
fn get_state(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let state = with_world(lua, |w| {
        let dead = w.area[AT].movement.died.contains(&this)
            && w.dom
                .number_property(this, "Health_XML")
                .is_some_and(|h| h <= 0.0);
        if dead && w.is_client && w.dom.parent(this) != own_character(&w.dom) {
            return State::Dead;
        }
        w.physics.humanoid_state(this).unwrap_or_else(|| {
            if dead {
                State::Dead
            } else if !in_workspace(&w.dom, this) {
                State::None
            } else {
                (w.area[AT].movement.reported.get(&this).copied()).unwrap_or(State::Running)
            }
        })
    });
    Outcome::ret(lua, state_item(lua, state)?)
}

/// `Humanoid:ChangeState(state)`: the controller goes there at its next
/// step, if the state is enabled.
fn change_state(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if a.is_empty() {
        return Outcome::ret(lua, ());
    }
    let state = state_arg(lua, a, 0)?;
    with_world(lua, |w| {
        if state == State::Dead {
            w.area[AT].movement.stillborn.insert(this, false);
        }
        if w.physics.humanoid_state(this).is_some() || in_workspace(&w.dom, this) {
            w.physics.change_humanoid_state(this, state);
        }
    });
    Outcome::ret(lua, ())
}

fn set_state_enabled(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let state = state_arg(lua, a, 0)?;
    let enabled = a.truthy(1);
    let changed = with_world(lua, |w| {
        let bits = w.area[AT].movement.disabled.entry(this).or_default();
        let before = *bits;
        if enabled {
            *bits &= !state.bit();
        } else {
            *bits |= state.bit();
        }
        before != *bits
    });
    if changed {
        let args = [state_item(lua, state)?, LuaValue::Boolean(enabled)];
        fire(lua, &SignalKey::event(this, "StateEnabledChanged"), &args);
    }
    Outcome::ret(lua, ())
}

fn get_state_enabled(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let state = state_arg(lua, a, 0)?;
    let disabled = with_world(lua, |w| {
        w.area[AT]
            .movement
            .disabled
            .get(&this)
            .copied()
            .unwrap_or(0)
    });
    Outcome::ret(lua, disabled & state.bit() == 0)
}

/// How high a root part's center stands above the floor: HipHeight from
/// the root's bottom on R15 bodies; R6 bodies add their legs, with
/// HipHeight usually 0 (creator-docs HipHeight; measured 3.0075 for
/// Studio's default R15 body).
pub(super) fn standing_height(
    dom: &Dom,
    humanoid: InstanceId,
    model: InstanceId,
    root_size: glam::Vec3,
) -> f32 {
    let hip = dom.float_property(humanoid, "HipHeight").unwrap_or(0.0);
    let r15 = dom.enum_item_property(humanoid, "RigType") == Some("R15");
    let legs = if r15 {
        0.0
    } else {
        dom.find_first_child(model, "Left Leg", false)
            .and_then(|l| dom.vector3_property(l, "Size"))
            .map_or(0.0, |s| s.y)
    };
    hip + root_size.y * 0.5 + legs
}

fn walk_speed(dom: &Dom, humanoid: InstanceId) -> f32 {
    dom.float_property(humanoid, "WalkSpeed")
        .unwrap_or(16.0)
        .max(0.0)
}

/// MoveDirection already includes the analog fraction. MoveTo instead
/// steers at full speed toward its target, even when that target moves.
fn intended_direction(
    dom: &Dom,
    h: InstanceId,
    origin: Option<glam::Vec3>,
    walk: Option<&Walk>,
) -> glam::Vec3 {
    if let (Some(at), Some(walk)) = (origin, walk.filter(|w| w.active)) {
        let d = walk_target(dom, walk) - at;
        if walk.reached || arrived(d) {
            return glam::Vec3::ZERO;
        }
        glam::Vec3::new(d.x, 0.0, d.z).normalize_or_zero()
    } else {
        dom.vector3_property(h, "MoveDirection").unwrap_or_default()
    }
}

fn get_move_velocity(lua: &Lua, h: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let velocity = with_world(lua, |w| {
        intended_direction(&w.dom, h, None, None) * walk_speed(&w.dom, h)
    });
    Outcome::ret(lua, vector3_to_lua(Vector3(velocity)))
}

fn get_relative_velocity_at_floor(lua: &Lua, h: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let velocity = with_world(lua, |w| {
        let Some(root) = super::humanoid_root(&w.dom, h) else {
            return glam::Vec3::ZERO;
        };
        rook_physics::assembly::part_velocity(&w.dom, &w.physics, root)
            - w.physics.humanoid_floor_velocity(h, root)
    });
    Outcome::ret(lua, vector3_to_lua(Vector3(velocity)))
}

/// The drives for every Humanoid whose root this DataModel simulates.
pub fn disabled_states(w: &World, humanoid: InstanceId) -> u32 {
    let stillborn = w.area[AT].movement.stillborn.get(&humanoid) == Some(&true);
    w.area[AT]
        .movement
        .disabled
        .get(&humanoid)
        .copied()
        .unwrap_or(0)
        | if stillborn { UNDYING } else { 0 }
}

pub fn drives(w: &mut World) -> Vec<Drive> {
    let ids = w.physics.humanoids(&w.dom);
    let now = w.scheduler.now();
    let gravity = (w.dom.find_service("Workspace"))
        .and_then(|ws| w.dom.float_property(ws, "Gravity"))
        .unwrap_or(196.2);
    let facing = camera_facing(w);
    let mut drives = Vec::new();
    let mut bystanders = Vec::new();
    for humanoid in ids {
        let empty = (w.dom.number_property(humanoid, "Health_XML")).is_some_and(|h| h <= 0.0);
        *w.area[AT]
            .movement
            .stillborn
            .entry(humanoid)
            .or_insert(empty) &= empty;
        let dom = &w.dom;
        let Some(model) = dom.parent(humanoid).filter(|&m| dom.is_a(m, "Model")) else {
            continue;
        };
        let Some(root) = root_part(dom, model) else {
            continue;
        };
        // A Humanoid held in an anchored seat has no body to simulate, and
        // still sits and gets up.
        let anchored = dom.bool_property(root, "Anchored") == Some(true);
        let seated = w.area[AT].seats.seat_of(humanoid).is_some();
        let held = (anchored || seated) && w.physics.answers_for(dom, root)
            || seated && super::is_own_character(w, model);
        let bystander = !w.physics.simulates(root) && !held;
        if !bystander {
            w.area[AT].movement.reported.remove(&humanoid);
        } else if let Some(state) = w.physics.humanoid_state(humanoid) {
            (w.area[AT].movement.reported.entry(humanoid)).or_insert(state);
        }
        if bystander && anchored {
            continue;
        }
        let (Some(root_cf), Some(root_size)) = (
            dom.cframe_property(root, "CFrame"),
            dom.vector3_property(root, "Size"),
        ) else {
            continue;
        };
        let f = |name, default| dom.float_property(humanoid, name).unwrap_or(default);
        let b = |name, default| dom.bool_property(humanoid, name).unwrap_or(default);
        if bystander {
            if let Some(root_size) = dom.vector3_property(root, "Size") {
                bystanders.push(Bystander {
                    humanoid,
                    root,
                    root_size,
                    standing_height: standing_height(dom, humanoid, model, root_size),
                    state: (w.area[AT].movement.reported.get(&humanoid).copied())
                        .unwrap_or(State::Running),
                });
            }
            continue;
        }
        let walk_speed = walk_speed(dom, humanoid);
        // A changed WalkToPoint or WalkToPart starts a walk, as MoveTo does
        // (Inference: both are writable, and replicate from a server).
        let point = dom
            .vector3_property(humanoid, "WalkToPoint")
            .unwrap_or_default();
        let part = dom.ref_property(humanoid, "WalkToPart");
        let walk = w.area[AT].movement.walks.entry(humanoid).or_insert(Walk {
            point,
            part,
            started: now,
            active: false,
            reached: false,
        });
        if walk.point != point || walk.part != part {
            *walk = Walk {
                point,
                part,
                started: now,
                active: true,
                reached: false,
            };
        }
        let dir = intended_direction(dom, humanoid, Some(root_cf.position), Some(walk));
        let jump_speed = if b("UseJumpPower", true) {
            f("JumpPower", 50.0) * JUMP_POWER_SCALE
        } else {
            (2.0 * gravity * f("JumpHeight", 7.2)).max(0.0).sqrt()
        };
        drives.push(Drive {
            humanoid,
            root,
            root_size,
            standing_height: standing_height(dom, humanoid, model, root_size),
            r6: dom.enum_item_property(humanoid, "RigType") != Some("R15"),
            torso: ["Torso", "UpperTorso"]
                .iter()
                .any(|&name| dom.find_first_child(model, name, false).is_some()),
            walk: dir * walk_speed,
            walk_speed,
            jump: b("Jump", false),
            jump_speed,
            client: w.is_client,
            played: super::is_own_character(w, model),
            anchored,
            max_slope: f("MaxSlopeAngle", 89.0).to_radians(),
            auto_rotate: b("AutoRotate", true),
            face: facing.filter(|&(c, _)| c == model).map(|(_, way)| way),
            platform_stand: b("PlatformStand", false),
            sit: b("Sit", false),
            seated,
            dead: dom
                .number_property(humanoid, "Health_XML")
                .is_some_and(|h| h <= 0.0)
                && w.area[AT].movement.stillborn.get(&humanoid) != Some(&true)
                && !(w.is_client && anchored),
            disabled: disabled_states(w, humanoid),
            evaluate: b("EvaluateStateMachine", true) && !w.physics.is_managed(root),
        });
    }
    w.physics.watch_bystanders(bystanders);
    drives
}

/// Turn the local character to face the camera's heading now, once the
/// frame's camera is final and before it's drawn, while `RotationType` is
/// CameraRelative: what's drawn faces the camera drawn with it.
pub fn face_camera(w: &mut World) {
    let Some((character, way)) = camera_facing(w) else {
        return;
    };
    let Some(humanoid) = w.dom.find_first_child_of_class(character, "Humanoid") else {
        return;
    };
    w.physics.face_now(&mut w.dom, humanoid, way);
}

/// On a client whose `UserGameSettings.RotationType` is CameraRelative, its
/// character and the camera's heading, which the character faces
/// (Observed: the engine turns it, not the PlayerModule).
fn camera_facing(w: &World) -> Option<(InstanceId, glam::Vec3)> {
    if !w.is_client {
        return None;
    }
    let dom = &w.dom;
    let settings = w
        .user_settings
        .and_then(|r| crate::user_settings::game_settings(dom, r))?;
    if dom.enum_item_property(settings, "RotationType") != Some("CameraRelative") {
        return None;
    }
    let character = dom.ref_property(dom.local_player()?, "Character")?;
    let look = current_camera(dom)?.rotation * glam::Vec3::NEG_Z;
    let way = glam::Vec3::new(look.x, 0.0, look.z).try_normalize()?;
    Some((character, way))
}

pub(crate) fn jump_request(
    lua: &Lua,
    id: InstanceId,
    name: &str,
    value: &Value,
) -> Option<InstanceId> {
    if name != "Jump" || *value != Value::Bool(true) {
        return None;
    }
    with_world(lua, |w| {
        let dom = &w.dom;
        if !w.is_client || dom.bool_property(id, "Jump") == Some(true) {
            return None;
        }
        let character = dom.ref_property(dom.local_player()?, "Character")?;
        if dom.find_first_child_of_class(character, "Humanoid") != Some(id) {
            return None;
        }
        dom.find_service("UserInputService")
    })
}

fn arrived(to_target: glam::Vec3) -> bool {
    glam::Vec2::new(to_target.x, to_target.z).length() < ARRIVED
}

/// Where a walk goes: WalkToPoint, in WalkToPart's space when it has one.
fn walk_target(dom: &Dom, walk: &Walk) -> glam::Vec3 {
    match walk.part.and_then(|p| dom.cframe_property(p, "CFrame")) {
        Some(cf) => cf.point_to_world_space(Vector3(walk.point)).0,
        None => walk.point,
    }
}

/// Apply the controller's reports: FloorMaterial, Jump and Sit, finished
/// walks, and the state events.
pub(crate) fn stepped(lua: &Lua, reports: &[Report]) -> ApiResult<()> {
    for r in reports {
        let id = r.humanoid;
        let finished = mutate(lua, |w| {
            if r.state == State::Dead
                && let Some(previous) = w.area[AT].looks.colliders.remove(&id)
            {
                previous.died(&mut w.dom, id)?;
            }
            let material = r.floor_material.unwrap_or(AIR);
            if w.dom.enum_property(id, "FloorMaterial") != Some(material) {
                set(&mut w.dom, id, "FloorMaterial", Value::Enum(material))?;
            }
            if r.clear_jump {
                set(&mut w.dom, id, "Jump", Value::Bool(false))?;
            }
            if r.clear_sit {
                set(&mut w.dom, id, "Sit", Value::Bool(false))?;
            }
            for &(_, new) in &r.changes {
                if new == State::Dead
                    && w.dom
                        .number_property(id, "Health_XML")
                        .is_some_and(|health| health > 0.0)
                {
                    set(&mut w.dom, id, "Health_XML", Value::Float32(0.0))?;
                }
            }
            Ok(walk_finished(w, id))
        })?;
        with_world(lua, |w| {
            (r.changes.iter()).try_for_each(|&(_, new)| collide_for_state(w, id, new))
        })
        .map_err(ScriptError::from)?;
        if let Some(reached) = finished {
            fire(
                lua,
                &SignalKey::event(id, "MoveToFinished"),
                &[LuaValue::Boolean(reached)],
            );
        }
    }
    mutate(lua, show_bystander_floors)
}

fn show_bystander_floors(w: &mut World) -> Result<(), DomError> {
    for (humanoid, material) in w.physics.bystander_floors(&w.dom) {
        let lies = !w.is_client
            && matches!(
                w.area[AT].movement.reported.get(&humanoid),
                Some(State::FallingDown | State::Dead)
            );
        let material = material.filter(|_| !lies).unwrap_or(AIR);
        if w.dom.get(humanoid).is_some()
            && w.dom.enum_property(humanoid, "FloorMaterial") != Some(material)
        {
            set(&mut w.dom, humanoid, "FloorMaterial", Value::Enum(material))?;
        }
    }
    Ok(())
}

pub(crate) fn swimmers_yet_to_jump(lua: &Lua) -> Vec<InstanceId> {
    with_world(lua, |w| {
        (w.physics.server_swimmers())
            .filter(|&id| w.dom.bool_property(id, "Jump") != Some(true))
            .collect()
    })
}

pub(crate) fn lose_jumps(lua: &Lua, swimmers: &[InstanceId]) -> ApiResult<()> {
    for &id in swimmers {
        mutate(lua, |w| {
            if w.dom.bool_property(id, "Jump") == Some(true) {
                set(&mut w.dom, id, "Jump", Value::Bool(false))?;
            }
            Ok(())
        })?;
    }
    Ok(())
}

pub(crate) fn unseated(lua: &Lua, left: &[Unseated]) -> ApiResult<()> {
    for u in left {
        mutate(lua, |w| {
            if u.clear_jump {
                set(&mut w.dom, u.humanoid, "Jump", Value::Bool(false))?;
            }
            if u.clear_sit {
                set(&mut w.dom, u.humanoid, "Sit", Value::Bool(false))?;
            }
            Ok(())
        })?;
        super::seats::stood_up(lua, u.humanoid);
    }
    Ok(())
}

pub(crate) fn announce(lua: &Lua, reports: &[Report]) -> ApiResult<()> {
    for r in reports {
        fire_state_events(lua, r)?;
    }
    Ok(())
}

fn in_workspace(dom: &Dom, id: InstanceId) -> bool {
    dom.find_service("Workspace")
        .is_some_and(|ws| dom.is_ancestor_of(ws, id))
}

pub(crate) fn entering_workspace(dom: &Dom, id: InstanceId) -> Option<InstanceId> {
    let humanoid = if dom.is_a(id, "Humanoid") {
        id
    } else if dom.is_a(id, "Model") {
        dom.find_first_child_of_class(id, "Humanoid")?
    } else {
        return None;
    };
    (!in_workspace(dom, humanoid)).then_some(humanoid)
}

pub(crate) fn entered_workspace(lua: &Lua, h: InstanceId) -> Result<(), DomError> {
    with_world(lua, |w| {
        if in_workspace(&w.dom, h) {
            collide_for_state(w, h, State::Running)?;
            w.physics.reenter_humanoid(h);
        }
        Ok(())
    })
}

fn collide_for_state(w: &mut World, h: InstanceId, state: State) -> Result<(), DomError> {
    let (torso, limbs) = match state {
        State::Jumping => (false, false),
        State::Running
        | State::GettingUp
        | State::Freefall
        | State::Landed
        | State::Seated
        | State::PlatformStanding
        | State::Climbing => (true, false),
        State::FallingDown
        | State::Ragdoll
        | State::Physics
        | State::Swimming
        | State::Flying
        | State::Dead => (true, true),
        State::RunningNoPhysics | State::StrafingNoPhysics | State::None => return Ok(()),
    };
    let dom = &mut w.dom;
    let covered = w.area[AT]
        .looks
        .colliders
        .get(&h)
        .is_some_and(super::avatar_rules::Applied::single);
    if covered {
        return Ok(());
    }
    let Some(model) = dom.parent(h) else {
        return Ok(());
    };
    let r15 = dom.enum_item_property(h, "RigType") == Some("R15");
    for part in dom.children(model).to_vec() {
        let name = dom.name(part);
        if r15 == (name == "Torso" || name.contains(' ')) {
            continue;
        }
        let collides = match super::body::limb_name(dom, part) {
            "Unknown" | "Head" => continue,
            "Torso" => torso,
            _ => limbs,
        };
        if dom.bool_property(part, "CanCollide") != Some(collides) {
            dom.set_property_by_name(part, "CanCollide", Value::Bool(collides))?;
        }
    }
    if !r15 || w.is_client {
        return Ok(());
    }
    for handle in super::body::accessory_handles(dom, model) {
        if dom.bool_property(handle, "CanCollide") != Some(false) {
            dom.set_property_by_name(handle, "CanCollide", Value::Bool(false))?;
        }
    }
    Ok(())
}

/// Whether the Humanoid's walk ended this frame, arriving or not.
fn walk_finished(w: &mut World, humanoid: InstanceId) -> Option<bool> {
    let now = w.scheduler.now();
    let dom = &w.dom;
    let walk = w.area[AT]
        .movement
        .walks
        .get_mut(&humanoid)
        .filter(|w| w.active)?;
    let model = dom.parent(humanoid)?;
    let root = dom
        .cframe_property(root_part(dom, model)?, "CFrame")?
        .position;
    let d = walk_target(dom, walk) - root;
    let reached = walk.reached || arrived(d);
    if reached || now - walk.started >= WALK_TIMEOUT {
        walk.active = false;
        return Some(reached);
    }
    None
}

/// StateChanged and each state's own event: the `active` events fire true
/// on entering and false on leaving, and the speed events on entering and
/// as the speed changes (Inference from creator-docs' event list).
fn fire_state_events(lua: &Lua, r: &Report) -> mlua::Result<()> {
    let id = r.humanoid;
    with_world(lua, |w| {
        if w.is_client
            && (w.dom.parent(id) == own_character(&w.dom) || w.physics.humanoid_state(id).is_some())
        {
            let mut clear_jump = r.clear_jump;
            w.area[AT].movement.own_states.extend(
                (r.changes.iter())
                    .filter(|(old, new)| *old != State::RunningNoPhysics && *new != State::Dead)
                    .map(|&(_, state)| OwnState {
                        humanoid: id,
                        state,
                        clear_jump: std::mem::take(&mut clear_jump),
                    }),
            );
        }
    });
    let speed = if r.speed.abs() < REST_SPEED {
        0.0
    } else {
        r.speed
    };
    for &(old, new) in &r.changes {
        let args = [state_item(lua, old)?, state_item(lua, new)?];
        let edges = [(old, false), (new, true)];
        if speed_event(old) == Some(RUNNING) && speed_event(new) != Some(RUNNING) {
            fire_speed(lua, id, RUNNING, 0.0);
        }
        for (state, active) in edges {
            if let Some(event) = active_event(state) {
                fire(
                    lua,
                    &SignalKey::event(id, event),
                    &active_args(lua, id, state, active)?,
                );
            }
        }
        if new == State::Dead {
            die(lua, id);
        }
        if let Some(event) = speed_event(new) {
            let speed = if new == r.state { speed } else { 0.0 };
            fire_speed(lua, id, event, speed);
        }
        fire(lua, &SignalKey::event(id, "StateChanged"), &args);
    }
    let Some(event) = speed_event(r.state) else {
        return Ok(());
    };
    let changed = with_world(lua, |w| {
        let last = w.area[AT].movement.speeds.get(&id).copied();
        last.is_none_or(|s| (s - speed).abs() > SPEED_CHANGE * s.abs())
    });
    if changed {
        fire_speed(lua, id, event, speed);
    }
    Ok(())
}

fn fire_speed(lua: &Lua, id: InstanceId, event: &'static str, speed: f32) {
    with_world(lua, |w| w.area[AT].movement.speeds.insert(id, speed));
    fire(
        lua,
        &SignalKey::event(id, event),
        &[LuaValue::Number(f64::from(speed))],
    );
}

const FALLING: &str = "FreeFalling";
const JUMPING: &str = "Jumping";
const RUNNING: &str = "Running";

fn active_event(state: State) -> Option<&'static str> {
    Some(match state {
        State::Jumping => JUMPING,
        State::Freefall | State::Landed => FALLING,
        State::FallingDown => "FallingDown",
        State::GettingUp => "GettingUp",
        State::Ragdoll | State::Physics => "Ragdoll",
        State::PlatformStanding => "PlatformStanding",
        State::Seated => "Seated",
        _ => return None,
    })
}

/// An `active` event's arguments: Seated passes the seat sat in, and nil
/// on getting up or sitting on the ground (creator-docs Humanoid.Seated).
fn active_args(
    lua: &Lua,
    humanoid: InstanceId,
    state: State,
    active: bool,
) -> mlua::Result<Vec<LuaValue>> {
    let mut args = vec![LuaValue::Boolean(active)];
    if state == State::Seated {
        let seat =
            (active.then(|| with_world(lua, |w| w.area[AT].seats.seat_of(humanoid)))).flatten();
        args.push(match seat {
            Some(seat) => LuaValue::UserData(crate::api::instance::push_instance(lua, seat)?),
            None => LuaValue::Nil,
        });
    }
    Ok(args)
}

fn speed_event(state: State) -> Option<&'static str> {
    Some(match state {
        State::Running | State::RunningNoPhysics => RUNNING,
        State::Climbing => "Climbing",
        State::Swimming => "Swimming",
        _ => return None,
    })
}

/// A spawned character takes StarterPlayer's character settings
/// (creator-docs StarterPlayer: CharacterWalkSpeed and the rest apply to
/// each new character's Humanoid).
pub(super) fn apply_starter_settings(dom: &mut Dom, character: InstanceId) -> Result<(), DomError> {
    let (Some(sp), Some(humanoid)) = (
        dom.find_service("StarterPlayer"),
        dom.find_first_child_of_class(character, "Humanoid"),
    ) else {
        return Ok(());
    };
    for (from, to) in [
        ("CharacterWalkSpeed", "WalkSpeed"),
        ("CharacterJumpPower", "JumpPower"),
        ("CharacterJumpHeight", "JumpHeight"),
        ("CharacterUseJumpPower", "UseJumpPower"),
        ("CharacterMaxSlopeAngle", "MaxSlopeAngle"),
        ("AutoJumpEnabled", "AutoJumpEnabled"),
        ("CharacterBreakJointsOnDeath", "BreakJointsOnDeath"),
    ] {
        let Some(id) = dom.property_id(sp, from) else {
            continue;
        };
        if let Some(value) = dom.property(sp, id) {
            set(dom, humanoid, to, value)?;
        }
    }
    Ok(())
}

impl Movement {
    pub(crate) fn take_own_states(&mut self) -> Vec<OwnState> {
        std::mem::take(&mut self.own_states)
    }
}

pub(super) fn seated(lua: &Lua, h: InstanceId) -> ApiResult<()> {
    if with_world(lua, |w| simulated_by_its_client(w, h)) {
        report_state(lua, h, State::Seated, false)?;
    }
    Ok(())
}

pub(crate) fn state_on_client(
    lua: &Lua,
    player: InstanceId,
    mut reported: OwnState,
) -> ApiResult<()> {
    let h = reported.humanoid;
    let own = with_world(lua, |w| {
        let character = w.dom.ref_property(player, "Character");
        character.is_some() && w.dom.parent(h) == character
    });
    let taken = with_world(lua, |w| {
        w.physics.humanoid_state(h).is_none()
            && (own || reported.state != State::Dead && npc_owner(w, h) == Some(player))
    });
    if !taken {
        return Ok(());
    }
    if own && std::mem::take(&mut reported.clear_jump) {
        clear_jump(lua, h)?;
    }
    with_world(lua, |w| {
        let jumps_off_a_seat =
            own && reported.state == State::Jumping && w.dom.ref_property(h, "SeatPart").is_some();
        if !jumps_off_a_seat {
            w.area[AT].movement.arriving.push(reported);
        }
    });
    Ok(())
}

fn clear_jump(lua: &Lua, h: InstanceId) -> ApiResult<()> {
    mutate(lua, |w| {
        if w.dom.bool_property(h, "Jump") == Some(true) {
            set(&mut w.dom, h, "Jump", Value::Bool(false))?;
        }
        Ok(())
    })
}

pub(crate) fn apply_client_states(lua: &Lua) -> ApiResult<()> {
    let due = with_world(lua, |w| std::mem::take(&mut w.area[AT].movement.arriving));
    for reported in due {
        let (h, state) = (reported.humanoid, reported.state);
        let gone = with_world(lua, |w| {
            w.dom.is_destroyed(h) || w.area[AT].movement.died.contains(&h)
        });
        if gone {
            continue;
        }
        if state != State::Dead {
            report_state(lua, h, state, reported.clear_jump)?;
            continue;
        }
        mutate(lua, |w| {
            if w.dom
                .number_property(h, "Health_XML")
                .is_some_and(|health| health > 0.0)
            {
                set(&mut w.dom, h, "Health_XML", Value::Float32(0.0))?;
            }
            Ok(())
        })?;
        if with_world(lua, deaths).contains(&h) {
            die(lua, h);
        }
    }
    Ok(())
}

pub(crate) fn state_from_server(lua: &Lua, h: InstanceId, state: State) -> ApiResult<()> {
    let watched = with_world(lua, |w| {
        !w.dom.is_destroyed(h)
            && w.physics.humanoid_state(h).is_none()
            && w.dom.parent(h) != own_character(&w.dom)
            && !w.area[AT].movement.died.contains(&h)
    });
    if !watched {
        return Ok(());
    }
    report_state(lua, h, state, false)
}

fn report_state(lua: &Lua, h: InstanceId, state: State, clears_jump: bool) -> ApiResult<()> {
    let (old, clears_jump) = with_world(lua, |w| {
        let refused =
            !w.is_client && state != State::Dead && disabled_states(w, h) & state.bit() != 0;
        let movement = &mut w.area[AT].movement;
        if refused {
            if clears_jump {
                movement.unjumped.insert(h);
            }
            return (state, false);
        }
        let old = movement.reported.insert(h, state);
        let clears_jump = movement.unjumped.remove(&h) || clears_jump;
        (old.unwrap_or(State::Running), clears_jump)
    });
    if clears_jump {
        clear_jump(lua, h)?;
    }
    if old == state {
        return Ok(());
    }
    with_world(lua, |w| collide_for_state(w, h, state)).map_err(ScriptError::from)?;
    Ok(fire_state_events(
        lua,
        &Report {
            humanoid: h,
            changes: vec![(old, state)],
            state,
            floor_material: None,
            speed: 0.0,
            clear_jump: false,
            clear_sit: false,
        },
    )?)
}

pub(crate) fn replace_characters(lua: &Lua) -> ApiResult<()> {
    let (falling, risen) = with_world(lua, |w| {
        if w.is_client {
            return Default::default();
        }
        let players = w.dom.find_service("Players");
        let characters: Vec<(InstanceId, InstanceId)> = (players.iter())
            .flat_map(|&players| w.dom.children(players))
            .filter_map(|&player| {
                let model = w.dom.ref_property(player, "Character")?;
                let humanoid = w.dom.find_first_child_of_class(model, "Humanoid")?;
                in_workspace(&w.dom, humanoid).then_some((player, humanoid))
            })
            .collect();
        let now = w.scheduler.now();
        let mut falling = Vec::new();
        for (player, humanoid) in characters {
            let before = w.area[AT].movement.arrived.insert(player, humanoid);
            if before.is_some_and(|before| before != humanoid)
                && w.physics.humanoid_state(humanoid).is_none()
            {
                w.area[AT]
                    .movement
                    .rising
                    .push((humanoid, now + FALLEN_ON_ARRIVAL));
                falling.push(humanoid);
            }
        }
        let due = |&mut (_, at): &mut (InstanceId, f64)| at <= now;
        let risen: Vec<InstanceId> = (w.area[AT].movement.rising.extract_if(.., due))
            .map(|(h, _)| h)
            .collect();
        (falling, risen)
    });
    for h in falling {
        report_state(lua, h, State::FallingDown, false)?;
    }
    for h in risen {
        let still = with_world(lua, |w| {
            w.area[AT].movement.reported.get(&h) == Some(&State::FallingDown)
        });
        if still {
            report_state(lua, h, State::Running, false)?;
        }
    }
    Ok(())
}

fn simulated_by_its_client(w: &World, h: InstanceId) -> bool {
    !w.is_client
        && w.physics.humanoid_state(h).is_none()
        && w.dom.parent(h).is_some_and(|model| {
            w.dom.find_service("Players").is_some_and(|players| {
                (w.dom.children(players).iter())
                    .any(|&p| w.dom.ref_property(p, "Character") == Some(model))
            })
        })
}

pub(crate) fn lose_heads(lua: &Lua) -> ApiResult<()> {
    let lost = with_world(lua, |w| {
        let own = w.is_client.then(|| own_character(&w.dom));
        let mut lost = Vec::new();
        for h in w.physics.humanoids(&w.dom) {
            let Some(model) = w.dom.parent(h).filter(|&m| w.dom.is_a(m, "Model")) else {
                continue;
            };
            if own.is_some_and(|own| own != Some(model)) || !in_workspace(&w.dom, model) {
                continue;
            }
            let head = w.dom.find_first_child(model, "Head", false);
            let held = w.area[AT].movement.necked.get(&h).copied().flatten();
            let joint = head.and_then(|head| neck(&w.dom, h, model, head, held));
            let beheaded = match head {
                Some(_) => {
                    w.area[AT].movement.headed.insert(h);
                    false
                }
                None => w.area[AT].movement.headed.remove(&h),
            };
            let broken = match joint {
                Some(joint) => {
                    w.area[AT].movement.necked.insert(h, Some(joint));
                    false
                }
                None => w.area[AT].movement.necked.remove(&h).is_some(),
            };
            if (beheaded || broken) && w.dom.bool_property(h, "RequiresNeck") != Some(false) {
                lost.push(h);
            }
        }
        lost
    });
    for h in lost {
        mutate(lua, |w| {
            w.area[AT].movement.stillborn.insert(h, false);
            set(&mut w.dom, h, "Health_XML", Value::Float32(0.0))
        })?;
    }
    Ok(())
}

fn own_character(dom: &Dom) -> Option<InstanceId> {
    dom.ref_property(dom.local_player()?, "Character")
}

fn neck(
    dom: &Dom,
    humanoid: InstanceId,
    model: InstanceId,
    head: InstanceId,
    held: Option<InstanceId>,
) -> Option<InstanceId> {
    let r15 = dom.enum_item_property(humanoid, "RigType") == Some("R15");
    let torso_name = if r15 { "UpperTorso" } else { "Torso" };
    let torso = dom.find_first_child(model, torso_name, false)?;
    let joins = |joint: InstanceId| {
        if dom.is_destroyed(joint) {
            return false;
        }
        if !r15 {
            return active_joint(dom, joint)
                .is_some_and(|j| (j.part0 == head || j.part1 == head) && j.other(head) == torso);
        }
        matches!(dom.class_name(joint), "Motor6D" | "AnimationConstraint") && {
            let ends = endpoints(dom, joint);
            ends.contains(&Some(head)) && ends.contains(&Some(torso))
        }
    };
    if let Some(held) = held.filter(|&joint| joins(joint)) {
        return Some(held);
    }
    if !r15 {
        return (part_joints(dom, head).iter())
            .find(|joint| joint.other(head) == torso)
            .map(|joint| joint.id);
    }
    (dom.referrers(head).iter().map(|&(holder, _)| holder))
        .chain(
            [head, torso]
                .iter()
                .flat_map(|&p| dom.children(p).iter().copied()),
        )
        .find(|&joint| joins(joint))
}

pub(crate) fn forget_departed_deaths(w: &mut World) {
    let departed: Vec<InstanceId> = (w.area[AT].movement.died.iter().copied())
        .filter(|&h| !w.dom.is_destroyed(h) && !in_workspace(&w.dom, h))
        .collect();
    for h in departed {
        w.area[AT].movement.died.remove(&h);
        w.area[AT].movement.broken_here.remove(&h);
        w.area[AT].movement.reported.remove(&h);
    }
    if w.is_client {
        let dom = &w.dom;
        w.area[AT]
            .movement
            .stillborn
            .retain(|&h, _| in_workspace(dom, h));
    }
}

fn worn_by_player(dom: &Dom, model: InstanceId) -> bool {
    dom.find_service("Players").is_some_and(|players| {
        (dom.children(players).iter())
            .any(|&player| dom.ref_property(player, "Character") == Some(model))
    })
}

fn npc_owned_here(w: &World, model: InstanceId) -> bool {
    w.is_client
        && !worn_by_player(&w.dom, model)
        && root_part(&w.dom, model).is_some_and(|root| w.owned_here.parts.contains(&root))
}

pub(crate) fn hold_dead_sockets(lua: &Lua) -> ApiResult<()> {
    let broken: Vec<InstanceId> = with_world(lua, |w| {
        w.area[AT].movement.broken_here.iter().copied().collect()
    });
    for h in broken {
        let held = with_world(lua, |w| {
            let model = w.dom.parent(h).filter(|_| !w.dom.is_destroyed(h))?;
            let owner = if w.is_client {
                npc_owned_here(w, model)
            } else {
                !worn_by_player(&w.dom, model) && !owned_npc(w, h)
            };
            owner.then_some(model)
        });
        if let Some(model) = held {
            mutate(lua, |w| disable_sockets(&mut w.dom, model, h))?;
        }
    }
    Ok(())
}

fn leave_dead_npc(w: &mut World, h: InstanceId) -> Result<(), DomError> {
    let Some(model) = w.dom.parent(h) else {
        return Ok(());
    };
    if w.dom.enum_item_property(h, "RigType") != Some("R15") {
        return Ok(());
    }
    let Some(root) = root_part(&w.dom, model) else {
        return Ok(());
    };
    if w.dom.bool_property(h, "BreakJointsOnDeath") != Some(false) {
        w.physics.weigh_dead_root(&w.dom, root);
        return Ok(());
    }
    if worn_by_player(&w.dom, model) {
        return Ok(());
    }
    for part in w.dom.children(model).to_vec() {
        let Some(joint) = super::rig_descriptions::rig_joint(w.dom.name(part)) else {
            continue;
        };
        for child in w.dom.children(part).to_vec() {
            if w.dom.class_name(child) == "AnimationConstraint" && w.dom.name(child) == joint {
                set(&mut w.dom, child, "Enabled", Value::Bool(false))?;
            }
        }
    }
    Ok(())
}

fn disable_sockets(dom: &mut Dom, model: InstanceId, h: InstanceId) -> Result<(), DomError> {
    if dom.enum_item_property(h, "RigType") != Some("R15") {
        return Ok(());
    }
    for part in dom.children(model).to_vec() {
        let Some(joint) =
            super::rig_descriptions::rig_joint(dom.name(part)).filter(|&joint| joint != "Root")
        else {
            continue;
        };
        let name = format!("{joint}BallSocket");
        let first = dom.children(part).iter().copied().find(|&socket| {
            dom.class_name(socket) == "BallSocketConstraint" && dom.name(socket) == name
        });
        if let Some(socket) = first.filter(|&s| dom.bool_property(s, "Enabled") != Some(false)) {
            set(dom, socket, "Enabled", Value::Bool(false))?;
        }
    }
    Ok(())
}

pub(crate) fn deaths(w: &mut World) -> Vec<InstanceId> {
    w.physics
        .humanoids(&w.dom)
        .into_iter()
        .filter(|&h| {
            !w.area[AT].movement.died.contains(&h)
                && w.area[AT].movement.stillborn.get(&h) == Some(&false)
                && w.dom
                    .number_property(h, "Health_XML")
                    .is_some_and(|v| v <= 0.0)
                && w.area[AT].movement.disabled.get(&h).copied().unwrap_or(0) & State::Dead.bit()
                    == 0
                && w.dom.parent(h).is_some_and(|m| {
                    w.dom.is_a(m, "Model")
                        && !(w.is_client
                            && root_part(&w.dom, m).is_some_and(|root| {
                                w.dom.bool_property(root, "Anchored") == Some(true)
                            }))
                })
        })
        .collect()
}

pub(crate) fn zero_dead_health(lua: &Lua) -> ApiResult<()> {
    let healed: Vec<InstanceId> = with_world(lua, |w| {
        if w.is_client {
            return Vec::new();
        }
        (w.area[AT].movement.died.iter().copied())
            .filter(|&h| {
                !w.dom.is_destroyed(h)
                    && w.dom
                        .number_property(h, "Health_XML")
                        .is_some_and(|health| health > 0.0)
            })
            .collect::<Vec<_>>()
    });
    for h in healed {
        mutate(lua, |w| {
            set(&mut w.dom, h, "Health_XML", Value::Float32(0.0))
        })?;
    }
    Ok(())
}

pub(crate) fn keep_dead(lua: &Lua) -> ApiResult<()> {
    zero_dead_health(lua)?;
    for model in with_world(lua, |w| dead_players_bodies(w)) {
        mutate(lua, |w| {
            for part in w.dom.descendants(model) {
                if w.dom.is_a(part, "BasePart") {
                    release_joints(&mut w.dom, model, part)?;
                }
            }
            Ok(())
        })?;
    }
    Ok(())
}

fn dead_players_bodies(w: &World) -> Vec<InstanceId> {
    let dom = &w.dom;
    let Some(players) = dom.find_service("Players").filter(|_| !w.is_client) else {
        return Vec::new();
    };
    dom.children(players)
        .iter()
        .filter_map(|&player| dom.ref_property(player, "Character"))
        .filter(|&model| {
            !dom.is_destroyed(model)
                && dom
                    .find_first_child_of_class(model, "Humanoid")
                    .is_some_and(|h| {
                        w.area[AT].movement.died.contains(&h) && breaks_joints(dom, model, h)
                    })
        })
        .collect()
}

fn breaks_joints(dom: &Dom, model: InstanceId, h: InstanceId) -> bool {
    dom.bool_property(h, "BreakJointsOnDeath") != Some(false)
        && !root_part(dom, model)
            .is_some_and(|root| dom.bool_property(root, "Anchored") == Some(true))
}

fn release_joints(dom: &mut Dom, model: InstanceId, part: InstanceId) -> Result<(), DomError> {
    for j in rook_physics::joints::breakable_joints(dom, part) {
        if !dom.is_ancestor_of(model, j.other(part)) {
            continue;
        }
        if j.kind == rook_physics::joints::JointKind::WeldConstraint {
            set(dom, j.id, "Enabled", Value::Bool(false))?;
        } else {
            dom.destroy(j.id)?;
        }
    }
    Ok(())
}

pub(crate) fn release_owned(lua: &Lua, h: InstanceId) -> ApiResult<()> {
    let owned = with_world(lua, |w| {
        w.is_client
            && w.dom.parent(h).is_some_and(|model| {
                own_character(&w.dom) != Some(model)
                    && root_part(&w.dom, model)
                        .is_some_and(|root| w.owned_here.parts.contains(&root))
            })
    });
    if owned {
        break_rig(lua, h)?;
    }
    Ok(())
}

pub(crate) fn npcs_arrived(lua: &Lua) -> ApiResult<()> {
    let arrived = with_world(lua, arriving_npcs);
    for h in arrived {
        let args = [
            state_item(lua, State::RunningNoPhysics)?,
            state_item(lua, State::Running)?,
        ];
        fire(lua, &SignalKey::event(h, "StateChanged"), &args);
    }
    Ok(())
}

fn arriving_npcs(w: &mut World) -> Vec<InstanceId> {
    let Some(class) = rook_reflection::database().class_by_name("Humanoid") else {
        return Vec::new();
    };
    w.dom.track_class(class.id);
    w.area[AT]
        .movement
        .greeted
        .retain(|&h| in_workspace(&w.dom, h));
    let new: Vec<InstanceId> = (w.dom.instances_of(class.id).into_iter().flatten())
        .filter(|&h| !w.area[AT].movement.greeted.contains(&h) && in_workspace(&w.dom, h))
        .collect();
    w.area[AT].movement.greeted.extend(new.iter().copied());
    let (back, mut due): (Vec<_>, Vec<_>) = new
        .into_iter()
        .partition(|h| !w.area[AT].movement.met.insert(*h));
    due.extend(std::mem::replace(&mut w.area[AT].movement.returning, back));
    let players = w.dom.find_service("Players");
    due.into_iter()
        .filter(|&h| {
            let dom = &w.dom;
            if !in_workspace(dom, h) {
                return false;
            }
            let Some(model) = dom.parent(h).filter(|&m| dom.is_a(m, "Model")) else {
                return false;
            };
            let worn = players.is_some_and(|players| {
                (dom.children(players).iter())
                    .any(|&p| dom.ref_property(p, "Character") == Some(model))
            });
            !worn
                && !w.area[AT].movement.died.contains(&h)
                && w.physics.humanoid_state(h).is_none()
                && root_part(dom, model)
                    .is_some_and(|root| dom.bool_property(root, "Anchored") != Some(true))
        })
        .collect()
}

pub(crate) fn death_replicated(lua: &Lua, h: InstanceId) -> ApiResult<()> {
    let first = with_world(lua, |w| {
        !w.dom.is_destroyed(h) && w.area[AT].movement.died.insert(h)
    });
    if !first {
        return Ok(());
    }
    release_owned(lua, h)?;
    with_world(lua, |w| leave_dead_npc(w, h))?;
    fire(lua, &SignalKey::event(h, "Died"), &[]);
    let old = with_world(lua, |w| {
        w.physics.humanoid_state(h).is_none().then(|| {
            (w.area[AT].movement.reported.insert(h, State::Dead)).unwrap_or(State::Running)
        })
    });
    if let Some(old) = old.filter(|&old| old != State::Dead) {
        let args = [state_item(lua, old)?, state_item(lua, State::Dead)?];
        fire(lua, &SignalKey::event(h, "StateChanged"), &args);
    }
    Ok(())
}

pub(crate) fn die(lua: &Lua, h: InstanceId) {
    let first = with_world(lua, |w| {
        !w.dom.is_destroyed(h) && w.area[AT].movement.died.insert(h)
    });
    if !first {
        return;
    }
    with_world(lua, |w| {
        if w.is_client && w.dom.parent(h) == own_character(&w.dom) {
            w.area[AT].movement.own_states.push(OwnState {
                humanoid: h,
                state: State::Dead,
                clear_jump: false,
            });
        }
    });
    if let Err(e) = with_world(lua, |w| leave_dead_npc(w, h)) {
        with_world(lua, |w| {
            w.push_log(MessageType::Error, format!("HumanoidState: {e}"));
        });
    }
    if let Err(e) = break_rig(lua, h) {
        with_world(lua, |w| {
            w.push_log(MessageType::Error, format!("BreakJointsOnDeath: {e}"));
        });
    }
    fire(lua, &SignalKey::event(h, "Died"), &[]);
    if with_world(lua, |w| simulated_by_its_client(w, h) || owned_npc(w, h))
        && let Err(e) = report_state(lua, h, State::Dead, false)
    {
        with_world(lua, |w| {
            w.push_log(MessageType::Error, format!("HumanoidState: {e}"));
        });
    }
}

fn owned_npc(w: &mut World, h: InstanceId) -> bool {
    npc_owner(w, h).is_some()
}

fn npc_owner(w: &mut World, h: InstanceId) -> Option<InstanceId> {
    if w.is_client {
        return None;
    }
    let model = w.dom.parent(h)?;
    let players = w.dom.find_service("Players");
    let worn = players.is_some_and(|players| {
        w.dom
            .children(players)
            .iter()
            .any(|&p| w.dom.ref_property(p, "Character") == Some(model))
    });
    if worn {
        return None;
    }
    let root = root_part(&w.dom, model)?;
    crate::api::methods::ownership::network_owner(w, root)
}

fn break_rig(lua: &Lua, h: InstanceId) -> ApiResult<()> {
    if with_world(lua, |w| owned_npc(w, h)) {
        return Ok(());
    }
    mutate(lua, |w| {
        let dom = &mut w.dom;
        let Some(model) = dom.parent(h) else {
            return Ok(());
        };
        if !breaks_joints(dom, model, h) {
            return Ok(());
        }
        if let Some(applied) = w.area[AT].looks.colliders.remove(&h) {
            applied.died(dom, h)?;
        }
        let npc = !worn_by_player(dom, model);
        if npc && dom.bool_property(h, "RequiresNeck") == Some(false) {
            return Ok(());
        }
        disable_sockets(dom, model, h)?;
        if npc {
            w.area[AT].movement.broken_here.insert(h);
        }
        for part in dom.children(model).to_vec() {
            if super::body::limb_name(dom, part) == "Unknown"
                && !(dom.name(part) == "HumanoidRootPart" && dom.is_a(part, "BasePart"))
            {
                continue;
            }
            if !w.area[AT].looks.death_rules.contains_key(&h) {
                set(dom, part, "CanCollide", Value::Bool(true))?;
            }
            release_joints(dom, model, part)?;
        }
        Ok(())
    })
}
