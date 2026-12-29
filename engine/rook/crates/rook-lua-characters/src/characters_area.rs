use std::any::Any;

use mlua::Lua;
use rook_dom::{Dom, DomError, InstanceId};
use rook_types::{Value, Vector3};
use rustc_hash::FxHashMap;

use crate::api::methods::animation::composite_value_curve::CompositeValueCurves;
use crate::api::methods::animation::float_curve::FloatCurves;
use crate::api::methods::animation::marker_curve::MarkerCurves;
use crate::api::methods::animation::node_definition;
use crate::api::methods::animation::rotation_curve::RotationCurves;
use crate::api::methods::animation::value_curve::ValueCurves;
use crate::api::methods::characters::{self, ik, movement, spawning, worn};
use crate::api::methods::worn_slots;
use crate::api::methods::{RawMethod, camera, player_scripts, prompts, teleport, tools};
use crate::api::properties::{
    animation, float_curve, grip, marker_curve, rotation_curve, set_named, value_curve,
};
use crate::runtime::area::{Area, AreaData, Key, Moving};
use crate::runtime::ctx::with_world;
use crate::runtime::threads::dispatch;
use crate::runtime::world::World;

pub(crate) const AT: Key<Characters> = Key::new();

#[derive(Debug)]
pub(crate) struct Characters {
    pub(crate) cage_solves: FxHashMap<InstanceId, characters::wrap::Solved>,
    pub(crate) tool_moves: Vec<tools::ToolMove>,
    pub(crate) tool_activations: Vec<tools::Activation>,
    pub(crate) prompts: prompts::Prompts,
    pub(crate) float_curves: FloatCurves,
    pub(crate) marker_curves: MarkerCurves,
    pub(crate) rotation_curves: RotationCurves,
    pub(crate) value_curves: ValueCurves,
    pub(crate) composite_value_curves: CompositeValueCurves,
    pub(crate) rigs: Option<characters::RigSource>,
    pub(crate) default_scripts: Option<characters::DefaultScripts>,
    pub(crate) avatars: FxHashMap<InstanceId, characters::Avatar>,
    pub(crate) looks: characters::Looks,
    pub(crate) movement: movement::Movement,
    pub(crate) seats: characters::seats::Seats,
    pub(crate) interpolations: FxHashMap<InstanceId, camera::moves::Interpolation>,
    pub(crate) animation: crate::animation::Animations,
    pub(crate) digits: characters::rig_descriptions::DigitsState,
    pub(crate) player_focus: characters::Focuses,
    pub(crate) stream_requests: characters::StreamRequests,
}

impl AreaData for Characters {
    fn held(&self, dom: &Dom) -> Vec<InstanceId> {
        self.animation
            .tracks
            .iter()
            .filter_map(|(&id, t)| (t.poses() && !dom.is_destroyed(t.animator)).then_some(id))
            .chain(
                (self.tool_moves.iter())
                    .flat_map(|m| [Some(m.tool), Some(m.parent), m.grip].into_iter().flatten()),
            )
            .chain(self.tool_activations.iter().map(|a| a.tool))
            .chain(self.prompts.held())
            .chain(self.movement.held())
            .collect()
    }

    fn forget(&mut self, id: InstanceId) {
        self.prompts.forget(id);
        self.cage_solves.remove(&id);
        self.avatars.remove(&id);
        self.looks.forget(id);
        self.interpolations.remove(&id);
        self.movement.forget(id);
        self.seats.forget(id);
        self.float_curves.forget(id);
        self.marker_curves.forget(id);
        self.rotation_curves.forget(id);
        self.value_curves.forget(id);
        self.composite_value_curves.forget(id);
        self.animation.forget(id);
        self.digits.forget(id);
        self.player_focus.forget(id);
        self.stream_requests.forget(id);
    }
}

pub(crate) static AREA: Area = Area {
    init: || rook_content::set_animation_reader(crate::animation::read_animation),
    state: Some(state),
    member,
    only_checks_arguments: characters::only_checks_arguments,
    property_get,
    property_derived,
    property_set,
    property_set_late,
    body_colors_written: characters::paint_body_colors,
    read_refusal: tools::inactive_mouse_error,
    keeps_read: tools::is_tool_mouse,
    before_scale_write: |lua, id, name, value| {
        characters::before_scale_write(lua, id, name, value)
            .map(|rescale| Box::new(rescale) as Box<dyn Any>)
    },
    jump_request: movement::jump_request,
    write_character: characters::write_character,
    after_scale_write: |lua, rescale| match rescale.downcast_ref() {
        Some(rescale) => characters::after_scale_write(lua, rescale),
        None => Ok(()),
    },
    grip_written: tools::follow_grip,
    moving,
    moved_dom,
    moved,
    destroying,
    hears_hold: tools::hears_hold,
    holds_pins: node_definition::holds_pins,
    resets_pins: node_definition::resets_pins,
    retire_mice: tools::retire_mice,
    equipped_mouse: tools::equipped_mouse,
    destroyed: |w, id| w.area[AT].player_focus.forget(id),
    freed: teleport::forget,
    stream_timeout: |w, player, request| w.area[AT].stream_requests.finish(player, request),
    loaded: |w, roots| w.area[AT].float_curves.load_dom(&w.dom, roots),
    created,
    cloned,
    look_arrived: Some(characters::look_arrived),
    animation_loaded: |w, asset, clip| {
        crate::animation::loaded(&mut w.area[AT].animation, asset, clip)
    },
    tool_holder: tools::holder,
    heard: |lua, _| movement::written(lua),
    animation_memory: crate::animation::memory::clip_reports,
    ..Area::NONE
};

fn state(dom: &mut Dom) -> Box<dyn AreaData> {
    let composite_value_curves = CompositeValueCurves::loaded(dom);
    let float_curves = FloatCurves::loaded(dom);
    Box::new(Characters {
        cage_solves: Default::default(),
        tool_moves: Default::default(),
        tool_activations: Default::default(),
        prompts: Default::default(),
        float_curves,
        marker_curves: Default::default(),
        rotation_curves: Default::default(),
        value_curves: Default::default(),
        composite_value_curves,
        rigs: None,
        default_scripts: None,
        avatars: Default::default(),
        looks: Default::default(),
        movement: Default::default(),
        seats: Default::default(),
        interpolations: Default::default(),
        animation: Default::default(),
        digits: Default::default(),
        player_focus: Default::default(),
        stream_requests: Default::default(),
    })
}

fn member(owner: &str, name: &str) -> Option<RawMethod> {
    characters::native(owner, name)
        .or_else(|| tools::native(owner, name))
        .or_else(|| camera::native(owner, name))
        .or_else(|| prompts::native(owner, name))
        .or_else(|| teleport::native(owner, name))
        .or_else(|| player_scripts::native(owner, name))
        .or_else(|| crate::api::methods::animation::native(owner, name))
}

fn property_get(w: &World, id: InstanceId, name: &str) -> Option<Value> {
    let dom = &w.dom;
    if dom.class_name(id) == "AnimationTrack"
        && let Some(v) = animation::get(w, id, name)
    {
        return Some(v);
    }
    if dom.is_a(id, "FloatCurve")
        && let Some(v) = float_curve::get(w, id, name)
    {
        return Some(v);
    }
    if dom.is_a(id, "MarkerCurve")
        && let Some(v) = marker_curve::get(w, id, name)
    {
        return Some(v);
    }
    if dom.is_a(id, "RotationCurve")
        && let Some(v) = rotation_curve::get(w, id, name)
    {
        return Some(v);
    }
    if dom.is_a(id, "ValueCurve")
        && let Some(v) = value_curve::get(w, id, name)
    {
        return Some(v);
    }
    if dom.is_a(id, "Tool")
        && let Some(v) = grip::get(w, id, name)
    {
        return Some(v);
    }
    None
}

fn property_derived(w: &World, id: InstanceId, name: &str) -> Option<Value> {
    let field_of_view = match name {
        "NearPlaneZ" => return Some(Value::Float32(-camera::rays::near_plane(w, id))),
        "DiagonalFieldOfView" => camera::rays::diagonal_fov,
        "MaxAxisFieldOfView" => |fov| fov,
        _ => return None,
    };
    let viewport = camera::rays::viewport(&w.dom, id);
    (viewport.x == viewport.y).then(|| {
        let fov = (w.dom.float_property(id, "FieldOfView"))
            .unwrap_or(70.0)
            .clamp(1.0, 120.0);
        Value::Float32(field_of_view(fov))
    })
}

fn property_set(
    w: &mut World,
    id: InstanceId,
    name: &str,
    value: &Value,
) -> Option<Option<Result<(), DomError>>> {
    if w.dom.is_a(id, "HumanoidDescription")
        && let Value::String(list) = value
        && worn_slots::ACCESSORY_SLOTS
            .iter()
            .any(|&(slot, ..)| slot == name)
    {
        let ids: Vec<String> = list
            .split(',')
            .filter_map(|token| token.trim().parse::<f64>().ok())
            .map(|id| id as i64)
            .filter(|&id| id > 0)
            .map(|id| id.to_string())
            .collect();
        let kept = Value::String(worn::without_repeats(&ids.join(",")));
        return Some(Some(set_named(w, id, name, kept)));
    }
    if w.dom.class_name(id) == "AnimationTrack"
        && let Some(done) = animation::set(w, id, name, value)
    {
        return Some(Some(done));
    }
    if w.dom.is_a(id, "Tool")
        && let Some(done) = grip::set(w, id, name, value)
    {
        return Some(Some(done));
    }
    None
}

fn property_set_late(
    w: &mut World,
    id: InstanceId,
    name: &str,
    value: &Value,
) -> Option<Option<Result<(), DomError>>> {
    match (name, value) {
        ("ChainRoot" | "EndEffector", v) if w.dom.class_name(id) == "IKControl" => {
            let done = set_named(w, id, name, v.clone());
            ik::resolve_chain(w, id);
            Some(Some(done))
        }
        ("NodeType", Value::Enum(node_type))
            if w.dom.class_name(id) == "AnimationNodeDefinition" =>
        {
            Some(Some(node_definition::set_node_type(
                &mut w.dom, id, *node_type,
            )))
        }
        ("DiagonalFieldOfView" | "MaxAxisFieldOfView", v) if w.dom.class_name(id) == "Camera" => {
            Some(set_diagonal(w, id, name, v))
        }
        ("Throttle" | "ThrottleFloat" | "Steer" | "SteerFloat", v)
            if w.dom.class_name(id) == "VehicleSeat" =>
        {
            Some(
                v.as_number()
                    .map(|v| characters::seats::set_control(w, id, name, v as f32)),
            )
        }
        ("Team", Value::Ref(team)) if w.dom.is_a(id, "Player") => {
            let team = team.map(InstanceId::from_ref);
            let color = team.and_then(|t| w.dom.brick_color_property(t, "TeamColor"));
            let first = color.and_then(|c| spawning::team_of_color(&w.dom, c));
            Some(Some(spawning::join_team(&mut w.dom, id, first.or(team))))
        }
        ("TeamColor", Value::BrickColor(b)) if w.dom.is_a(id, "Player") => {
            Some(Some(spawning::take_color(&mut w.dom, id, *b)))
        }
        ("Neutral", Value::Bool(b)) if w.dom.is_a(id, "Player") => {
            Some(Some(spawning::set_neutral(&mut w.dom, id, *b)))
        }
        _ => None,
    }
}

fn set_diagonal(
    w: &mut World,
    id: InstanceId,
    name: &str,
    value: &Value,
) -> Option<Result<(), DomError>> {
    let viewport = camera::rays::viewport(&w.dom, id);
    if viewport.x != viewport.y {
        return None;
    }
    let v = value.as_number()? as f32;
    let fov = if name == "DiagonalFieldOfView" {
        camera::rays::vertical_fov(v)
    } else {
        v
    };
    Some(set_named(
        w,
        id,
        "FieldOfView",
        Value::Float32(fov.clamp(1.0, 120.0)),
    ))
}

struct After {
    tool: Option<tools::Leaving>,
    humanoid: Option<InstanceId>,
}

fn moving(lua: &Lua, id: InstanceId, parent: Option<InstanceId>) -> Moving {
    tools::lose_handle(lua, id, parent);
    let tool = tools::before(lua, id, parent);
    let humanoid = with_world(lua, |w| movement::entering_workspace(&w.dom, id));
    let weld = with_world(lua, |w| {
        (!w.is_client)
            .then(|| characters::head_weld(&w.dom, id))
            .flatten()
    });
    Moving {
        weld,
        after: Box::new(After { tool, humanoid }),
    }
}

fn moved_dom(dom: &mut Dom, id: InstanceId) -> Result<(), DomError> {
    if dom.class_name(id) == "BodyColors" {
        characters::paint_body_colors(dom, id)?;
    }
    characters::weld_loose_accessories(dom, id)
}

fn moved(lua: &Lua, id: InstanceId, after: Box<dyn Any>) -> Result<(), DomError> {
    let after = after.downcast::<After>().ok();
    if let Some(humanoid) = after.as_ref().and_then(|a| a.humanoid) {
        let start = with_world(lua, |w| w.dom.journal().end());
        movement::entered_workspace(lua, humanoid)?;
        dispatch(lua, start);
    }
    if let Some(leaving) = after.and_then(|a| a.tool) {
        tools::after(lua, id, leaving);
    }
    prompts::leaving(lua, id, false);
    Ok(())
}

fn destroying(lua: &Lua, id: InstanceId) -> Option<InstanceId> {
    prompts::leaving(lua, id, true);
    tools::lose_handle(lua, id, None);
    with_world(lua, |w| {
        (!w.is_client)
            .then(|| characters::head_weld(&w.dom, id))
            .flatten()
    })
}

fn created(w: &mut World, id: InstanceId) {
    if w.is_client && w.dom.class_name(id) == "Humanoid" {
        w.area[AT].looks.client_humanoids.insert(id);
    }
}

fn cloned(w: &mut World, root: InstanceId) {
    if w.is_client {
        let cloned = std::iter::once(root).chain(w.dom.descendants(root));
        w.area[AT]
            .looks
            .client_humanoids
            .extend(cloned.filter(|&id| w.dom.is_a(id, "Humanoid")));
    }
}

pub trait CharactersWorld {
    fn set_rigs(&mut self, rigs: characters::RigSource);
    fn set_default_scripts(&mut self, scripts: characters::DefaultScripts);
    fn camera_roll(&self, camera: InstanceId) -> f32;
    fn note_seats(&mut self);
    fn note_walks(&mut self);
    fn replication_foci(&self, player: InstanceId) -> Vec<InstanceId>;
    fn pending_stream_requests(&self, player: InstanceId) -> Vec<(Vector3, f64)>;
}

impl CharactersWorld for World {
    fn set_rigs(&mut self, rigs: characters::RigSource) {
        self.area[AT].rigs = Some(rigs);
    }

    fn set_default_scripts(&mut self, scripts: characters::DefaultScripts) {
        self.area[AT].default_scripts = Some(scripts);
    }

    fn camera_roll(&self, camera: InstanceId) -> f32 {
        self.camera_rolls.get(&camera).copied().unwrap_or(0.0)
    }

    fn note_seats(&mut self) {
        self.area[AT].seats.note_changes(&self.dom);
    }

    fn note_walks(&mut self) {
        if !self.is_client {
            self.area[AT].movement.note_writes(&self.dom);
        }
    }

    fn replication_foci(&self, player: InstanceId) -> Vec<InstanceId> {
        self.area[AT].player_focus.of(player)
    }

    fn pending_stream_requests(&self, player: InstanceId) -> Vec<(Vector3, f64)> {
        self.area[AT].stream_requests.of(player)
    }
}

pub mod prelude {
    pub use super::CharactersWorld;
    pub use crate::calls::animation::AnimationRuntime;
    pub use crate::calls::characters::CharactersRuntime;
    pub use crate::calls::prompts::PromptsRuntime;
    pub use crate::calls::tools::ToolsRuntime;
}
