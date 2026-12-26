//! Derived properties: values computed from other properties rather than
//! stored. `get` and `set` return `None` for properties stored normally.

use rook_dom::{Dom, DomError, InstanceId};
use rook_physics::assembly::Assembly;
use rook_physics::joints;
use rook_reflection::PropertyId;
use rook_types::{CFrame, Color3, Region3int16, Value, Vector3, Vector3int16};

use crate::api::methods::animation::node_definition::set_node_type;
use crate::api::methods::characters::{ik, spawning, worn};
use crate::api::methods::physics::models::pivot_of;
use crate::types::color::closest_brick_color;

mod animation;
pub(crate) mod attachment;
mod axes;
pub(crate) mod bounds;
mod clock;
mod float_curve;
mod grip;
mod marker_curve;
mod mouse;
mod part;
mod rotation_curve;
pub(crate) mod selection;
mod sound;
mod text;
mod value_curve;
mod views;

use crate::runtime::world::World;
pub(crate) use clock::set_clock;
pub(crate) use mouse::copy_icon;
pub(crate) use part::{cframe, part_cframe, part_ids, set_cframe};
use part::{orientation, radians, rotation, saved_fidelity, set_placement, to_three_decimals};
use sound::set_sound;
pub(crate) use text::{text_bounds_font, text_bounds_size};
pub(crate) use views::referent_class;
use views::{BRICK_COLOR_OF, SAME_AS, is_text_object, view};
pub(crate) use views::{
    changed_name, content_target, content_value, content_view, stored_property, view_name,
};

const TERRAIN_LIMIT: i16 = 32000;

pub(super) fn set_named(
    w: &mut World,
    id: InstanceId,
    name: &str,
    value: Value,
) -> Result<(), DomError> {
    w.dom.set_property_by_name(id, name, value)
}

pub(crate) const WRAP_PARENT: &str = "BaseWrap must be parented to a MeshPart.";

pub(crate) fn refuses_wrap(dom: &Dom, parent: InstanceId) -> bool {
    dom.is_a(parent, "BasePart") && !dom.is_a(parent, "MeshPart")
}

/// Studio's error for a value the property refuses, which leaves it as it
/// was.
pub(crate) fn rejected(
    w: &World,
    id: InstanceId,
    name: &str,
    written: &str,
    value: &Value,
) -> Option<String> {
    if let Some(e) = crate::api::methods::custom_logs::parent_rejection(w, id, name, value) {
        return Some(e);
    }
    if name == "Parent"
        && w.dom.is_a(id, "BaseWrap")
        && let Value::Ref(Some(parent)) = value
        && refuses_wrap(&w.dom, InstanceId::from_ref(*parent))
    {
        return Some(WRAP_PARENT.into());
    }
    if name == "Parent"
        && w.dom.is_a(id, "AdPortal")
        && let Value::Ref(Some(parent)) = value
        && !w.dom.is_a(InstanceId::from_ref(*parent), "BasePart")
    {
        return Some("AdPortal must be parented to a Part.".into());
    }
    if name == "Size" && w.dom.is_a(id, "EditableImage") {
        return Some("Unable to assign property Size. Property is read only".into());
    }
    if w.dom.is_a(id, "Lighting")
        && let Some(e) = clock::rejected(name, value)
    {
        return Some(e);
    }
    views::wrong_ref_class(w, id, name, written, value)
}

pub(crate) fn is_constrained(dom: &Dom, id: InstanceId) -> bool {
    dom.is_a(id, "IntConstrainedValue") || dom.is_a(id, "DoubleConstrainedValue")
}

fn humanoid_bound(
    w: &World,
    id: InstanceId,
    name: &str,
    number: f64,
) -> Option<(&'static str, f64)> {
    Some(match name {
        "WalkSpeed" => ("WalkSpeed", number.max(0.0)),
        "JumpHeight" => ("JumpHeight", number.max(0.0)),
        "JumpPower" => (
            "JumpPower",
            if number.is_nan() {
                0.0
            } else {
                number.clamp(0.0, 1000.0)
            },
        ),
        "MaxSlopeAngle" => (
            "MaxSlopeAngle",
            if number.is_nan() {
                0.0
            } else {
                number.clamp(0.0, 89.9)
            },
        ),
        "MaxHealth" => ("MaxHealth", number.max(0.0)),
        "Health" => {
            let max = w.dom.float_property(id, "MaxHealth").unwrap_or(100.0);
            let max = if max > 0.0 { max as f64 } else { 0.0 };
            ("Health_XML", number.max(0.0).min(max))
        }
        _ => return None,
    })
}

#[expect(
    clippy::disallowed_methods,
    reason = "a property view returns another property's Value as it is"
)]
pub(crate) fn get(w: &World, id: InstanceId, name: &str) -> Option<Value> {
    let dom = &w.dom;
    if let Some(origin) = name.strip_suffix("World")
        && matches!(origin, "CageOrigin" | "ImportOrigin" | "ReferenceOrigin")
        && dom.is_a(id, "BaseWrap")
        && let Some(parent) = dom.parent(id).filter(|p| dom.is_a(*p, "BasePart"))
    {
        let local = dom
            .cframe_property(id, origin)
            .unwrap_or(rook_types::CFrame::IDENTITY);
        return Some(Value::CFrame(part::cframe(w, parent) * local));
    }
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
    if dom.is_a(id, "Attachment")
        && let Some(v) = attachment::get(w, id, name)
    {
        return Some(v);
    }
    if dom.is_a(id, "DragDetector")
        && let Some(v) = super::methods::world_drag::derived_property(w, id, name)
    {
        return Some(v);
    }
    if dom.is_a(id, "Accoutrement")
        && let Some(v) = attachment::point_axis(w, id, name)
    {
        return Some(v);
    }
    if name == "OrthographicSize" && dom.class_name(id) == "Camera" {
        return Some(Value::Float32(35.0));
    }
    if name == "FixedSize" && dom.is_a(id, "EditableMesh") {
        return Some(Value::Bool(
            dom.editable_mesh(id)
                .is_some_and(rook_dom::EditableMesh::fixed_size),
        ));
    }
    if name == "Size"
        && dom.is_a(id, "EditableImage")
        && let Some(image) = dom.editable_image(id)
    {
        return Some(Value::Vector2(rook_types::Vector2::new(
            image.width() as f32,
            image.height() as f32,
        )));
    }
    if dom.is_a(id, "Tool")
        && let Some(v) = grip::get(w, id, name)
    {
        return Some(v);
    }
    if dom.is_a(id, "BasePart")
        && let Some(v) = part::derived(w, id, name)
    {
        return Some(v);
    }
    if matches!(name, "NumPlayers" | "numPlayers") && dom.class_name(id) == "Players" {
        let players = dom.children(id).iter().filter(|&&c| dom.is_a(c, "Player"));
        return Some(Value::Int32(players.count() as i32));
    }
    if let Some(target) = view(w, id, name, SAME_AS) {
        return dom.property_by_name(id, target);
    }
    if name == "DistributedGameTime" && dom.is_a(id, "Workspace") {
        let now = w.scheduler.now();
        return Some(Value::Float64(match w.written_game_time {
            Some((at, written)) if at == now => written,
            _ => now,
        }));
    }
    if name == "SecondaryAxis"
        && let Some(v) = axes::seen_secondary(dom, id)
    {
        return Some(v);
    }
    if name == "MaxExtents" && dom.is_a(id, "Terrain") {
        let corner = Vector3int16::new(TERRAIN_LIMIT, TERRAIN_LIMIT, TERRAIN_LIMIT);
        let opposite = Vector3int16::new(-TERRAIN_LIMIT, -TERRAIN_LIMIT, -TERRAIN_LIMIT);
        return Some(Value::Region3int16(Region3int16::new(opposite, corner)));
    }
    if dom.is_a(id, "Lighting")
        && let Some(v) = clock::get(w, id, name)
    {
        return Some(v);
    }
    if name == "TextBounds" && is_text_object(w, id) && !under_screen(w, id) {
        return Some(Value::Vector2(Default::default()));
    }
    if (is_text_object(w, id) || dom.is_a(id, "GetTextBoundsParams"))
        && let Some(v) = text::get(w, id, name)
    {
        return Some(v);
    }
    if let Some(target) = view(w, id, name, BRICK_COLOR_OF) {
        return match dom.property_by_name(id, target) {
            Some(Value::Color3(c)) => Some(Value::BrickColor(closest_brick_color(c))),
            _ => None,
        };
    }
    match name {
        // The top bar's free space, between Roblox's buttons (creator-docs
        // GuiService.TopbarInset). Approximation: all of it; a server has
        // none.
        // TODO: measure where the CoreScripts' buttons end.
        "ViewportDisplaySize" | "PreferredTextSize" | "ReducedMotionEnabled"
            if dom.class_name(id) == "GuiService" =>
        {
            crate::styles::conditions::gui_property(w, name)
        }
        "TopbarInset" if dom.class_name(id) == "GuiService" => {
            let height = if w.is_client {
                rook_gui::GUI_INSET
            } else {
                0.0
            };
            let width = dom
                .find_service("Workspace")
                .and_then(|ws| dom.ref_property(ws, "CurrentCamera"))
                .and_then(|c| dom.vector2_property(c, "ViewportSize"))
                .map_or(0.0, |v| v.0.x);
            Some(Value::Rect(rbx_types::Rect::new(
                rbx_types::Vector2::new(0.0, 0.0),
                rbx_types::Vector2::new(width, height),
            )))
        }
        // Measured: a view of ScreenInsets, true for all but
        // CoreUISafeInsets (files migrate it to ScreenInsets, and only
        // that replicates).
        "IgnoreGuiInset" if dom.class_name(id) == "ScreenGui" => Some(Value::Bool(
            dom.enum_item_property(id, "ScreenInsets") != Some("CoreUISafeInsets"),
        )),
        "Workspace" if id == dom.root() => Some(Value::Ref(
            dom.find_service("Workspace").map(InstanceId::to_ref),
        )),
        // The deprecated `game.lighting` has no capitalized twin.
        "lighting" if id == dom.root() => Some(Value::Ref(
            dom.find_service("Lighting").map(InstanceId::to_ref),
        )),
        // Observed: a copy's size, and smooth whatever was copied.
        "SizeInCells" if dom.is_a(id, "TerrainRegion") => {
            let (_, size) = super::methods::terrain::region_voxels_of(dom, id);
            Some(Value::Vector3(rook_types::Vector3::new(
                size.x.max(1) as f32,
                size.y.max(1) as f32,
                size.z.max(1) as f32,
            )))
        }
        "IsSmooth" if dom.is_a(id, "TerrainRegion") => Some(Value::Bool(true)),
        "Terrain" if dom.is_a(id, "Workspace") => Some(Value::Ref(
            dom.find_first_child_of_class(id, "Terrain")
                .map(InstanceId::to_ref),
        )),
        // Observed: a part outside Workspace has no root, and an anchored
        // assembly's mass is infinite.
        // Read-only, and not where rays start. The default camera's
        // occlusion reads it.
        "NearPlaneZ" if dom.class_name(id) == "Camera" => Some(Value::Float32(
            -super::methods::camera::rays::near_plane(w, id),
        )),
        // Creator Hub: clamped between 1 and 120 degrees. The rays clamp
        // too, for a value loaded from outside a script.
        "FieldOfView" if dom.class_name(id) == "Camera" => Some(Value::Float32(
            dom.float_property(id, "FieldOfView")
                .unwrap_or(70.0)
                .clamp(1.0, 120.0),
        )),
        "DiagonalFieldOfView" | "MaxAxisFieldOfView" if dom.class_name(id) == "Camera" => {
            let viewport = super::methods::camera::rays::viewport(dom, id);
            (viewport.x == viewport.y).then(|| {
                let fov = dom
                    .float_property(id, "FieldOfView")
                    .unwrap_or(70.0)
                    .clamp(1.0, 120.0);
                Value::Float32(if name == "DiagonalFieldOfView" {
                    super::methods::camera::rays::diagonal_fov(fov)
                } else {
                    fov
                })
            })
        }
        // Creator Hub: only the current camera has a real viewport; every
        // other camera reads 1 by 1 until it becomes the current one.
        "ViewportSize" if dom.class_name(id) == "Camera" => {
            let size = dom.vector2_property(id, "ViewportSize").unwrap_or_default();
            Some(Value::Vector2(if size.x() > 0.0 && size.y() > 0.0 {
                size
            } else {
                rook_types::Vector2::ONE
            }))
        }
        "RootPart" | "Torso" if dom.class_name(id) == "Humanoid" => Some(Value::Ref(
            dom.parent(id)
                .and_then(|model| super::methods::dom_queries::root_part(dom, model))
                .map(InstanceId::to_ref),
        )),
        "Part0" | "Part1" if dom.class_name(id) == "AnimationConstraint" => {
            let end = usize::from(name == "Part1");
            Some(Value::Ref(
                rook_physics::joints::endpoints(dom, id)[end].map(InstanceId::to_ref),
            ))
        }
        "C0" | "C1" if dom.class_name(id) == "AnimationConstraint" => {
            let end = if name == "C0" {
                "Attachment0"
            } else {
                "Attachment1"
            };
            Some(Value::CFrame(
                dom.ref_property(id, end)
                    .and_then(|at| dom.cframe_property(at, "CFrame"))
                    .unwrap_or(CFrame::IDENTITY),
            ))
        }
        "AssemblyRootPart" if dom.is_a(id, "BasePart") => Some(Value::Ref(
            Assembly::read(dom, id).map(|a| a.root().to_ref()),
        )),
        "AssemblyMass" if dom.is_a(id, "BasePart") => Some(Value::Float32(
            Assembly::read(dom, id)
                .map_or_else(|| w.physics.part_mass(dom, id), |a| a.mass(dom, &w.physics)),
        )),
        "AssemblyCenterOfMass" if dom.is_a(id, "BasePart") => Some(Value::Vector3(Vector3(
            Assembly::read(dom, id).map_or_else(
                || cframe(w, id).position,
                |a| a.center_of_mass(dom, &w.physics),
            ),
        ))),
        "CollisionFidelity" if dom.is_a(id, "TriangleMeshPart") => {
            Some(Value::Enum(saved_fidelity(dom, id)))
        }
        "Velocity" if dom.is_a(id, "BasePart") => Some(Value::Vector3(Vector3(
            rook_physics::assembly::part_velocity(dom, &w.physics, id),
        ))),
        "RotVelocity" if dom.is_a(id, "BasePart") => {
            dom.property_by_name(id, "AssemblyAngularVelocity")
        }
        "Position" | "Orientation" | "Rotation" if dom.is_a(id, "BasePart") => {
            let c = cframe(w, id);
            Some(Value::Vector3(match name {
                "Position" => Vector3(c.position),
                "Orientation" => to_three_decimals(orientation(&c)),
                _ => to_three_decimals(rotation(&c)),
            }))
        }
        // Measured: a view of the four corners' radii (files migrate it to
        // them), reading the top left's.
        "CornerRadius" if dom.class_name(id) == "UICorner" => {
            dom.property_by_name(id, "TopLeftRadius")
        }
        // Observed: IsPlaying reads Playing, IsPaused the opposite.
        "IsPlaying" | "IsPaused" if dom.is_a(id, "Sound") => {
            let playing = dom.bool_property(id, "Playing") == Some(true);
            Some(Value::Bool(playing == (name == "IsPlaying")))
        }
        // Observed: whether the wire carries sound now (crate::audio_api).
        "Connected" if dom.is_a(id, "Wire") => {
            let all = crate::audio_api::all_wires(w);
            let connected = crate::audio_api::connections(dom, &all);
            Some(Value::Bool(connected.iter().any(|c| c.wire == id)))
        }
        "RequestQueueSize" if dom.is_a(id, "ContentProvider") => {
            Some(Value::Int32(w.content.queue_size() as i32))
        }
        "Enabled" if dom.is_a(id, "BaseScript") => {
            let disabled = dom.bool_property(id, "Disabled") == Some(true);
            Some(Value::Bool(!disabled))
        }
        "WorldPivot" if dom.is_a(id, "Model") => {
            if let Some(c) = dom.optional_cframe_property(id, "WorldPivotData") {
                return Some(Value::CFrame(c));
            }
            // Without stored pivot data, the pivot is the PrimaryPart's CFrame
            // (Confirmed: creator-docs PVInstance pivots). The bounding-box
            // fallback needs part geometry and arrives with physics.
            match dom.ref_property(id, "PrimaryPart") {
                Some(part) => Some(Value::CFrame(cframe(w, part))),
                None => Some(Value::CFrame(pivot_of(w, id))),
            }
        }
        _ => None,
    }
}

pub(crate) fn set(
    w: &mut World,
    id: InstanceId,
    name: &str,
    value: &Value,
) -> Option<Result<(), DomError>> {
    if name == "StartDistance"
        && w.dom.is_a(id, "Atmosphere")
        && let Some(number) = value.as_number()
    {
        return Some(set_named(
            w,
            id,
            name,
            Value::Float32((number as f32).max(0.0)),
        ));
    }
    if w.dom.is_a(id, "Path2D")
        && name == "Thickness"
        && let Some(number) = value.as_number()
    {
        return Some(set_named(
            w,
            id,
            name,
            Value::Float32((number as f32).clamp(0.0, 100.0)),
        ));
    }
    if w.dom.is_a(id, "HumanoidDescription")
        && let Value::String(list) = value
        && super::methods::worn_slots::ACCESSORY_SLOTS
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
        return Some(set_named(w, id, name, kept));
    }
    if name == "EmptyCutoff" && w.dom.is_a(id, "PathfindingService") {
        return Some(Ok(()));
    }
    if w.dom.is_a(id, "Sound") {
        return set_sound(w, id, name, value);
    }
    if w.dom.class_name(id) == "AnimationTrack"
        && let Some(done) = animation::set(w, id, name, value)
    {
        return Some(done);
    }
    if w.dom.is_a(id, "Attachment")
        && let Some(done) = attachment::set(w, id, name, value)
    {
        return Some(done);
    }
    if w.dom.is_a(id, "Accoutrement")
        && let Some(done) = attachment::set_point_axis(w, id, name, value)
    {
        return Some(done);
    }
    if w.dom.is_a(id, "DragDetector")
        && let Some(done) = super::methods::world_drag::handle_property_set(w, id, name, value)
    {
        return Some(done);
    }
    if w.dom.is_a(id, "Tool")
        && let Some(done) = grip::set(w, id, name, value)
    {
        return Some(done);
    }
    if let Some(done) = crate::audio_api::clamp(w, id, name, value) {
        return Some(done);
    }
    if matches!(name, "Value" | "ConstrainedValue")
        && is_constrained(&w.dom, id)
        && let Some(number) = value.as_number()
    {
        let bound = |name| {
            let property = w.dom.property_id(id, name)?;
            w.dom.property(id, property)?.as_number()
        };
        let number = bound("MaxValue").map_or(number, |max| number.min(max));
        let number = bound("MinValue").map_or(number, |min| number.max(min));
        let clamped = match value {
            Value::Int32(_) => Value::Int32(number as i32),
            Value::Int64(_) => Value::Int64(number as i64),
            Value::Float32(_) => Value::Float32(number as f32),
            _ => Value::Float64(number),
        };
        return Some(set_named(w, id, "ConstrainedValue", clamped));
    }
    if w.dom.is_a(id, "Humanoid")
        && let Some(number) = value.as_number()
        && let Some((target, clamped)) = humanoid_bound(w, id, name, number)
    {
        return Some(set_named(w, id, target, Value::Float32(clamped as f32)));
    }
    if is_text_object(w, id)
        && let Some(done) = text::set(w, id, name, value)
    {
        return Some(done);
    }
    if name == "DistributedGameTime"
        && w.dom.is_a(id, "Workspace")
        && let Some(time) = value.as_number()
    {
        w.written_game_time = Some((w.scheduler.now(), time));
        return Some(set_named(w, id, name, Value::Float64(time)));
    }
    if w.dom.is_a(id, "Lighting")
        && let Some(done) = clock::set(w, id, name, value)
    {
        return Some(done);
    }
    if w.dom.class_name(id) == "BodyColors" && (name.ends_with("Color") || name.ends_with("Color3"))
    {
        let (target, value) = match (view(w, id, name, BRICK_COLOR_OF), value) {
            (Some(target), Value::BrickColor(b)) => (target, Value::Color3(Color3::from(*b))),
            _ => (name, value.clone()),
        };
        return Some(
            set_named(w, id, target, value)
                .and_then(|()| super::methods::characters::paint_body_colors(&mut w.dom, id)),
        );
    }
    if let Some(target) = view(w, id, name, SAME_AS) {
        return Some(set_named(w, id, target, value.clone()));
    }
    if let (Some(target), Value::BrickColor(b)) = (view(w, id, name, BRICK_COLOR_OF), value) {
        return Some(set_named(w, id, target, Value::Color3(Color3::from(*b))));
    }
    match (name, value) {
        ("Part0" | "Part1" | "Enabled", v) if w.dom.class_name(id) == "WeldConstraint" => Some(
            set_named(w, id, name, v.clone()).and_then(|()| joints::capture_weld(&mut w.dom, id)),
        ),
        ("ChainRoot" | "EndEffector", v) if w.dom.class_name(id) == "IKControl" => {
            let done = set_named(w, id, name, v.clone());
            ik::resolve_chain(w, id);
            Some(done)
        }
        ("NodeType", Value::Enum(node_type))
            if w.dom.class_name(id) == "AnimationNodeDefinition" =>
        {
            Some(set_node_type(&mut w.dom, id, *node_type))
        }
        // Measured: sets all four corners.
        ("CornerRadius", v) if w.dom.class_name(id) == "UICorner" => Some(
            [
                "TopLeftRadius",
                "TopRightRadius",
                "BottomRightRadius",
                "BottomLeftRadius",
            ]
            .into_iter()
            .try_for_each(|corner| set_named(w, id, corner, v.clone())),
        ),
        // Observed in Studio 0.742: kept within 0 to 10, as Sound.Volume.
        ("Volume", v) if w.dom.is_a(id, "SoundGroup") => {
            let v = v.as_number()?;
            Some(set_named(
                w,
                id,
                "Volume",
                Value::Float32(v.clamp(0.0, 10.0) as f32),
            ))
        }
        // Measured: true sets ScreenInsets to DeviceSafeInsets, false to
        // CoreUISafeInsets.
        ("IgnoreGuiInset", Value::Bool(ignore)) if w.dom.class_name(id) == "ScreenGui" => {
            let item = if *ignore {
                "DeviceSafeInsets"
            } else {
                "CoreUISafeInsets"
            };
            let e = rook_reflection::database().enum_by_name("ScreenInsets")?;
            let value = rook_reflection::enum_item_value(e.id, item)?;
            Some(set_named(w, id, "ScreenInsets", Value::Enum(value)))
        }
        // Creator Hub: kept between 1 and 120 degrees.
        ("FieldOfView", v) if w.dom.class_name(id) == "Camera" => {
            let v = v.as_number()?;
            Some(set_named(
                w,
                id,
                "FieldOfView",
                Value::Float32(v.clamp(1.0, 120.0) as f32),
            ))
        }
        ("DiagonalFieldOfView" | "MaxAxisFieldOfView", v) if w.dom.class_name(id) == "Camera" => {
            let viewport = crate::api::methods::camera::rays::viewport(&w.dom, id);
            if viewport.x != viewport.y {
                return None;
            }
            let v = v.as_number()? as f32;
            let fov = if name == "DiagonalFieldOfView" {
                crate::api::methods::camera::rays::vertical_fov(v)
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
        // A camera's roll lasts until its CameraType changes (observed).
        ("CameraType", v) if w.dom.class_name(id) == "Camera" => {
            let before = w.dom.enum_item_property(id, "CameraType");
            let done = set_named(w, id, "CameraType", v.clone());
            if w.dom.enum_item_property(id, "CameraType") != before {
                w.camera_rolls.remove(&id);
            }
            Some(done)
        }
        ("CameraSubject", Value::Ref(None)) if w.dom.class_name(id) == "Camera" => Some(Ok(())),
        ("CFrame", Value::CFrame(c)) if w.dom.is_a(id, "BasePart") => Some(set_cframe(w, id, *c)),
        ("Throttle" | "ThrottleFloat" | "Steer" | "SteerFloat", v)
            if w.dom.class_name(id) == "VehicleSeat" =>
        {
            let v = v.as_number()? as f32;
            Some(crate::api::methods::characters::seats::set_control(
                w, id, name, v,
            ))
        }
        // Observed in Studio 0.747: a zero direction isn't taken, the old
        // one stays.
        ("LightDirection", Value::Vector3(v))
            if w.dom.class_name(id) == "ViewportFrame" && v.0 == glam::Vec3::ZERO =>
        {
            Some(Ok(()))
        }
        // Measured: kept within the canvas as laid out now.
        ("CanvasPosition", Value::Vector2(v)) if w.dom.class_name(id) == "ScrollingFrame" => {
            Some(w.gui.set_canvas_position(&mut w.dom, id, v.0))
        }
        // A truss keeps at most one axis other than 2 (observed; conformance
        // case `content/truss`).
        ("Size", Value::Vector3(v)) if w.dom.class_name(id) == "TrussPart" => {
            let pid = w.dom.property_id(id, "Size")?;
            let size = rook_types::truss_size(v.0);
            Some(w.dom.set_property(id, pid, Value::Vector3(Vector3(size))))
        }
        // Assembly velocities belong to the whole assembly; the deprecated
        // Velocity and RotVelocity set them too (observed). Files save
        // those two; loading moves them (rook_formats::into_dom).
        (
            "AssemblyLinearVelocity" | "AssemblyAngularVelocity" | "Velocity" | "RotVelocity",
            Value::Vector3(v),
        ) if w.dom.is_a(id, "BasePart") => {
            let target = match name {
                "Velocity" | "AssemblyLinearVelocity" => "AssemblyLinearVelocity",
                _ => "AssemblyAngularVelocity",
            };
            Some(rook_physics::assembly::set_velocity(
                &mut w.dom, id, target, v.0,
            ))
        }
        ("Position", Value::Vector3(p)) if w.dom.is_a(id, "BasePart") => {
            let mut c = cframe(w, id);
            c.position = p.0;
            Some(set_placement(w, id, c))
        }
        ("Orientation", Value::Vector3(v)) if w.dom.is_a(id, "BasePart") => {
            let mut c = cframe(w, id);
            let r = radians;
            c.rotation = CFrame::from_orientation(r(v.x()), r(v.y()), r(v.z())).rotation;
            Some(set_placement(w, id, c))
        }
        ("Rotation", Value::Vector3(v)) if w.dom.is_a(id, "BasePart") => {
            let mut c = cframe(w, id);
            let r = radians;
            c.rotation = CFrame::angles(r(v.x()), r(v.y()), r(v.z())).rotation;
            Some(set_placement(w, id, c))
        }
        (
            "PrimaryAxis" | "SecondaryAxis" | "PrimaryTangentAxis" | "SecondaryTangentAxis",
            Value::Vector3(v),
        ) if axes::pairs(&w.dom, id, name) => Some(axes::set(w, id, name, v.0)),
        ("Enabled", Value::Bool(b)) if w.dom.is_a(id, "BaseScript") => {
            let pid = w.dom.property_id(id, "Disabled")?;
            Some(w.dom.set_property(id, pid, Value::Bool(!b)))
        }
        // A player's team, team color and neutrality follow each other
        // (creator-docs Player.Team, Player.TeamColor; measured: set to the
        // second team of a color, it joins the first).
        ("Team", Value::Ref(team)) if w.dom.is_a(id, "Player") => {
            let team = team.map(InstanceId::from_ref);
            let color = team.and_then(|t| w.dom.brick_color_property(t, "TeamColor"));
            let first = color.and_then(|c| spawning::team_of_color(&w.dom, c));
            Some(spawning::join_team(&mut w.dom, id, first.or(team)))
        }
        ("TeamColor", Value::BrickColor(b)) if w.dom.is_a(id, "Player") => {
            Some(spawning::take_color(&mut w.dom, id, *b))
        }
        ("Neutral", Value::Bool(b)) if w.dom.is_a(id, "Player") => {
            Some(spawning::set_neutral(&mut w.dom, id, *b))
        }
        ("C0" | "C1", Value::CFrame(c)) if w.dom.is_a(id, "JointInstance") => {
            Some(set_named(w, id, name, Value::CFrame(c.joint_rigid())))
        }
        ("Transform", Value::CFrame(c)) if w.dom.is_a(id, "Motor6D") => Some(set_named(
            w,
            id,
            name,
            Value::CFrame(c.through_quaternion()),
        )),
        ("Transform", Value::CFrame(c)) if w.dom.is_a(id, "AnimationConstraint") => Some(
            set_named(w, id, name, Value::CFrame(c.through_rotation_vector())),
        ),
        ("WorldPivot", Value::CFrame(c)) if w.dom.is_a(id, "Model") => {
            let pid = w.dom.property_id(id, "WorldPivotData")?;
            Some(w.dom.set_property(id, pid, Value::OptionalCFrame(Some(*c))))
        }
        _ => None,
    }
}

/// The view that reports a change of `property` of `id` too: `ClockTime`
/// with Lighting's `TimeOfDay` (setting either, or
/// `SetMinutesAfterMidnight`, fires both, Confirmed), and `Enabled` with a
/// script's `Disabled` (engine test `scripts_start_among_the_signals`).
pub(crate) fn changes_with(dom: &Dom, id: InstanceId, property: PropertyId) -> Option<PropertyId> {
    let (class, view) = match dom.database().property(property).name {
        "TimeOfDay" => ("Lighting", "ClockTime"),
        "Disabled" => ("BaseScript", "Enabled"),
        "MeshContent" => ("MeshPart", "MeshId"),
        "TextureContent" => ("MeshPart", "TextureID"),
        _ => return None,
    };
    (dom.is_a(id, class))
        .then(|| dom.property_id(id, view))
        .flatten()
}

fn under_screen(w: &World, id: InstanceId) -> bool {
    std::iter::successors(w.dom.parent(id), |&parent| w.dom.parent(parent))
        .any(|parent| w.dom.is_a(parent, "LayerCollector"))
}
