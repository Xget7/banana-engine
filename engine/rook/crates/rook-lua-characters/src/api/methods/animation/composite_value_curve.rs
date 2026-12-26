use crate::characters_area::AT;
use mlua::{IntoLua, Lua, Value as LuaValue};
use rook_dom::{Dom, InstanceId};
use rook_reflection::database;
use rook_types::{Color3, UDim, UDim2, Vector2, Vector3};
use rustc_hash::FxHashMap;

use super::{RawMethod, float_curve};
use crate::api::methods::ret_instances;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, convert::vector3_to_lua, with_world};
use crate::runtime::world::World;
use crate::types::{LColor3, LNumberRange, LRect, LUDim, LUDim2, LVector2};

const CURVE_TYPE_ENUM: &str = "CompositeValueCurveType";
const DEFAULT_CURVE_TYPE: &str = "NumberRange";

#[derive(Debug, Default)]
pub(crate) struct CompositeValueCurves {
    bound: FxHashMap<InstanceId, Vec<InstanceId>>,
}

impl CompositeValueCurves {
    pub(crate) fn loaded(dom: &Dom) -> Self {
        let mut bound = FxHashMap::default();
        for curve in dom.ids() {
            if dom.is_destroyed(curve) || !dom.is_a(curve, "CompositeValueCurve") {
                continue;
            }
            let names = component_names(curve_type_of(dom, curve));
            let children = (dom.children(curve).iter().copied())
                .filter(|&child| dom.is_a(child, "FloatCurve") && names.contains(&dom.name(child)))
                .collect::<Vec<_>>();
            if !children.is_empty() {
                bound.insert(curve, children);
            }
        }
        Self { bound }
    }

    fn components(&self, w: &World, curve: InstanceId, kind: u32) -> Vec<Option<InstanceId>> {
        let bound: &[InstanceId] = self.bound.get(&curve).map_or(&[], Vec::as_slice);
        component_names(kind)
            .iter()
            .map(|&name| {
                bound.iter().copied().find(|&child| {
                    w.dom.parent(child) == Some(curve)
                        && w.dom.is_a(child, "FloatCurve")
                        && w.dom.name(child) == name
                })
            })
            .collect()
    }

    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.bound.remove(&id);
        for children in self.bound.values_mut() {
            children.retain(|&child| child != id);
        }
        self.bound.retain(|_, children| !children.is_empty());
    }
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("CompositeValueCurve", "GetComponentCurves") => get_component_curves,
        ("CompositeValueCurve", "GetValueAtTime") => get_value_at_time,
        _ => return None,
    })
}

fn default_curve_type() -> u32 {
    database()
        .enum_by_name(CURVE_TYPE_ENUM)
        .and_then(|e| e.item_value(DEFAULT_CURVE_TYPE))
        .unwrap_or(0)
}

fn item_name(value: u32) -> &'static str {
    database()
        .enum_by_name(CURVE_TYPE_ENUM)
        .and_then(|e| e.item_name(value))
        .unwrap_or(DEFAULT_CURVE_TYPE)
}

fn component_names(kind: u32) -> &'static [&'static str] {
    match item_name(kind) {
        "ColorHSV" => &["H", "S", "V"],
        "NumberRange" => &["Min", "Max"],
        "Rect" => &["MinX", "MaxX", "MinY", "MaxY"],
        "UDim" => &["Scale", "Offset"],
        "UDim2" => &["ScaleX", "OffsetX", "ScaleY", "OffsetY"],
        "Vector2" => &["X", "Y"],
        "Vector3" => &["X", "Y", "Z"],
        _ => &["R", "G", "B"],
    }
}

fn components(w: &World, curve: InstanceId, kind: u32) -> Vec<Option<InstanceId>> {
    w.area[AT].composite_value_curves.components(w, curve, kind)
}

fn curve_type_of(dom: &Dom, this: InstanceId) -> u32 {
    dom.enum_property(this, "CurveType")
        .unwrap_or_else(default_curve_type)
}

fn curve_type(lua: &Lua, this: InstanceId) -> u32 {
    with_world(lua, |w| curve_type_of(&w.dom, this))
}

fn get_component_curves(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let kind = curve_type(lua, this);
    let ids = with_world(lua, |w| {
        components(w, this, kind)
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
    });
    ret_instances(lua, &ids)
}

fn get_value_at_time(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let time = a.number(0)?;
    if time.is_nan() {
        return Outcome::ret(lua, LuaValue::Nil);
    }
    let (kind, parts) = with_world(lua, |w| {
        let kind = curve_type_of(&w.dom, this);
        let mut found = false;
        let parts = components(w, this, kind)
            .into_iter()
            .map(|component| match component {
                Some(curve) => {
                    found = true;
                    float_curve::sample(w.area[AT].float_curves.get(curve), time).unwrap_or(0.0)
                }
                None => 0.0,
            })
            .collect::<Vec<_>>();
        (kind, found.then_some(parts))
    });
    let Some(parts) = parts else {
        return Outcome::ret(lua, LuaValue::Nil);
    };
    Outcome::ret(lua, compose(lua, kind, &parts)?)
}

fn compose(lua: &Lua, kind: u32, parts: &[f64]) -> mlua::Result<LuaValue> {
    let p = |i: usize| parts.get(i).copied().unwrap_or(0.0);
    Ok(match item_name(kind) {
        "ColorHSV" => {
            LColor3(Color3::from_hsv(p(0) as f32, p(1) as f32, p(2) as f32)).into_lua(lua)?
        }
        "NumberRange" => {
            LNumberRange(rbx_types::NumberRange::new(p(0) as f32, p(1) as f32)).into_lua(lua)?
        }
        "Rect" => LRect(rbx_types::Rect::new(
            rbx_types::Vector2::new(p(0) as f32, p(2) as f32),
            rbx_types::Vector2::new(p(1) as f32, p(3) as f32),
        ))
        .into_lua(lua)?,
        "UDim" => LUDim(UDim::new(p(0) as f32, rook_types::int32(p(1)))).into_lua(lua)?,
        "UDim2" => LUDim2(UDim2::new(
            p(0) as f32,
            rook_types::int32(p(1)),
            p(2) as f32,
            rook_types::int32(p(3)),
        ))
        .into_lua(lua)?,
        "Vector2" => LVector2(Vector2::new(p(0) as f32, p(1) as f32)).into_lua(lua)?,
        "Vector3" => vector3_to_lua(Vector3::new(p(0) as f32, p(1) as f32, p(2) as f32)),
        _ => LColor3(Color3::new(p(0) as f32, p(1) as f32, p(2) as f32)).into_lua(lua)?,
    })
}
