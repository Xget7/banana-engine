//! StyleRule property transitions: TweenInfo timing for styled property
//! changes (creator-docs StyleRule:SetPropertyTransition,
//! SetDefaultPropertyTransition; snapshot 2026-12-18).
//!
//! A rule's transition table lives in Lua (so GetPropertyTransitions
//! returns the exact TweenInfo or token strings); the cascade merges the
//! transitions of matching rules with property precedence, picks the
//! property's explicit transition or the default `"*"`, and keeps running
//! interpolations in Styles until they finish. RepeatCount and Reverses
//! are ignored as creator-docs say.

use crate::interface_area::INTERFACE;
use std::f64::consts::PI;

use mlua::{Lua, Value as LuaValue};
use rbx_types::{NumberRange, Rect};
use rook_dom::InstanceId;
use rook_reflection::database;
use rook_types::{Color3, UDim, Value};
use rustc_hash::FxHashMap;

use crate::runtime::ctx::with_world;
use crate::types::tween_info::LTweenInfo;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TransitionSpec {
    pub time: f64,
    pub(crate) delay: f64,
    pub style: u32,
    pub direction: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Running {
    pub from: Value,
    pub to: Value,
    pub start: f64,
    pub(crate) spec: TransitionSpec,
}

/// A transition value is a TweenInfo or a `$Token` string; token strings
/// here have no runtime TweenInfo attribute source in Rook yet, so they
/// are kept for GetPropertyTransitions and resolve to no animation.
fn spec_of(value: &LuaValue) -> Option<TransitionSpec> {
    let LuaValue::UserData(ud) = value else {
        return None;
    };
    let info = ud.borrow::<LTweenInfo>().ok()?;
    Some(TransitionSpec {
        time: info.time,
        delay: info.delay_time,
        style: info.easing_style,
        direction: info.easing_direction,
    })
}

/// Read one rule's transition table, keyed by property name (`"*"` is the
/// default). `None` for an unresolved token keeps the key present so a
/// higher-precedence rule can override a lower one.
pub(crate) fn rule_transitions(
    lua: &Lua,
    rule: InstanceId,
) -> mlua::Result<Vec<(String, Option<TransitionSpec>)>> {
    let table: Option<mlua::Table> = with_world(lua, |w| {
        w.area[INTERFACE]
            .styles
            .transitions
            .get(&rule)
            .map(|key| lua.registry_value::<mlua::Table>(key))
    })
    .transpose()?;
    let Some(table) = table else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for pair in table.pairs::<String, LuaValue>() {
        let (name, value) = pair?;
        out.push((name, spec_of(&value)));
    }
    Ok(out)
}

fn enum_item_name(enum_name: &str, value: u32) -> Option<&'static str> {
    database().enum_by_name(enum_name)?.item_name(value)
}

fn ease_in(style: Option<&str>, t: f64) -> f64 {
    match style.unwrap_or("Linear") {
        "Sine" => 1.0 - (t * PI / 2.0).cos(),
        "Back" => {
            let s = 1.70158;
            t * t * ((s + 1.0) * t - s)
        }
        "Quad" => t * t,
        "Quart" => t.powi(4),
        "Quint" => t.powi(5),
        "Bounce" => {
            let mut u = 1.0 - t;
            let v = if u < 1.0 / 2.75 {
                7.5625 * u * u
            } else if u < 2.0 / 2.75 {
                u -= 1.5 / 2.75;
                7.5625 * u * u + 0.75
            } else if u < 2.5 / 2.75 {
                u -= 2.25 / 2.75;
                7.5625 * u * u + 0.9375
            } else {
                u -= 2.625 / 2.75;
                7.5625 * u * u + 0.984375
            };
            1.0 - v
        }
        "Elastic" => {
            if t == 0.0 || t == 1.0 {
                t
            } else {
                -(2f64.powf(10.0 * (t - 1.0))) * ((t - 1.075) * 2.0 * PI / 0.3).sin()
            }
        }
        "Exponential" => {
            if t == 0.0 {
                0.0
            } else {
                2f64.powf(10.0 * (t - 1.0))
            }
        }
        "Circular" => 1.0 - (1.0 - t * t).sqrt(),
        "Cubic" => t * t * t,
        _ => t,
    }
}

pub(crate) fn ease(style: u32, direction: u32, alpha: f64) -> f64 {
    let t = alpha.clamp(0.0, 1.0);
    let style_name = enum_item_name("EasingStyle", style);
    let f = |t: f64| ease_in(style_name, t);
    match enum_item_name("EasingDirection", direction) {
        Some("Out") => 1.0 - f(1.0 - t),
        Some("InOut") if t < 0.5 => f(2.0 * t) / 2.0,
        Some("InOut") => 1.0 - f(2.0 - 2.0 * t) / 2.0,
        _ => f(t),
    }
}

fn lerp_f32(a: f32, b: f32, alpha: f32) -> f32 {
    a + (b - a) * alpha
}

fn lerp_vec2(a: rbx_types::Vector2, b: rbx_types::Vector2, alpha: f32) -> rbx_types::Vector2 {
    rbx_types::Vector2::new(lerp_f32(a.x, b.x, alpha), lerp_f32(a.y, b.y, alpha))
}

/// Whether two values can interpolate over a transition; other types snap.
pub(crate) fn animatable(from: &Value, to: &Value) -> bool {
    matches!(
        (from, to),
        (Value::Float32(_), Value::Float32(_))
            | (Value::Float64(_), Value::Float64(_))
            | (Value::Int32(_), Value::Int32(_))
            | (Value::Int64(_), Value::Int64(_))
            | (Value::Bool(_), Value::Bool(_))
            | (Value::Color3(_), Value::Color3(_))
            | (Value::Color3uint8(_), Value::Color3uint8(_))
            | (Value::Vector2(_), Value::Vector2(_))
            | (Value::Vector3(_), Value::Vector3(_))
            | (Value::UDim(_), Value::UDim(_))
            | (Value::UDim2(_), Value::UDim2(_))
            | (Value::CFrame(_), Value::CFrame(_))
            | (Value::Rect(_), Value::Rect(_))
            | (Value::NumberRange(_), Value::NumberRange(_))
    )
}

pub(crate) fn lerp(from: &Value, to: &Value, alpha: f32) -> Option<Value> {
    Some(match (from, to) {
        (Value::Float32(a), Value::Float32(b)) => Value::Float32(lerp_f32(*a, *b, alpha)),
        (Value::Float64(a), Value::Float64(b)) => Value::Float64(*a + (*b - *a) * f64::from(alpha)),
        (Value::Int32(a), Value::Int32(b)) => Value::Int32(rook_types::int32(
            f64::from(*a) + (f64::from(*b) - f64::from(*a)) * f64::from(alpha),
        )),
        (Value::Int64(a), Value::Int64(b)) => Value::Int64(rook_types::int64(
            *a as f64 + (*b as f64 - *a as f64) * f64::from(alpha),
        )),
        (Value::Bool(a), Value::Bool(b)) => Value::Bool(if alpha >= 1.0 { *b } else { *a }),
        (Value::Color3(a), Value::Color3(b)) => Value::Color3(a.lerp(*b, alpha)),
        (Value::Color3uint8(a), Value::Color3uint8(b)) => {
            Value::Color3uint8(Color3::from(*a).lerp(Color3::from(*b), alpha).into())
        }
        (Value::Vector2(a), Value::Vector2(b)) => Value::Vector2(a.lerp(*b, alpha)),
        (Value::Vector3(a), Value::Vector3(b)) => Value::Vector3(a.lerp(*b, alpha)),
        (Value::UDim(a), Value::UDim(b)) => Value::UDim(UDim::new(
            lerp_f32(a.scale, b.scale, alpha),
            (a.offset as f32 + (b.offset - a.offset) as f32 * alpha).round() as i32,
        )),
        (Value::UDim2(a), Value::UDim2(b)) => Value::UDim2(a.lerp(*b, alpha)),
        (Value::CFrame(a), Value::CFrame(b)) => Value::CFrame(a.lerp(*b, alpha)),
        (Value::Rect(a), Value::Rect(b)) => Value::Rect(Rect::new(
            lerp_vec2(a.min, b.min, alpha),
            lerp_vec2(a.max, b.max, alpha),
        )),
        (Value::NumberRange(a), Value::NumberRange(b)) => Value::NumberRange(NumberRange::new(
            lerp_f32(a.min, b.min, alpha),
            lerp_f32(a.max, b.max, alpha),
        )),
        _ => return None,
    })
}

impl Running {
    /// The interpolated value at `now` and whether the one pass finished.
    pub(crate) fn sample(&self, now: f64) -> (Value, bool) {
        let elapsed = (now - self.start).max(0.0);
        if elapsed < self.spec.delay.max(0.0) {
            return (self.from.clone(), false);
        }
        let raw = if self.spec.time > 0.0 {
            ((elapsed - self.spec.delay.max(0.0)) / self.spec.time).clamp(0.0, 1.0)
        } else {
            1.0
        };
        if raw >= 1.0 {
            return (self.to.clone(), true);
        }
        let eased = ease(self.spec.style, self.spec.direction, raw) as f32;
        let value = lerp(&self.from, &self.to, eased).unwrap_or_else(|| self.from.clone());
        (value, false)
    }
}

/// A merge of matched rules' transitions: key -> parsed transition, with
/// `None` for a token this checkout cannot resolve.
pub(crate) type Transitions = FxHashMap<String, Option<TransitionSpec>>;

/// The transition for styled `property`: its explicit entry if present,
/// else the `"*"` default.
pub(crate) fn pick(transitions: &Transitions, property: &str) -> Option<TransitionSpec> {
    if let Some(entry) = transitions.get(property) {
        return *entry;
    }
    transitions.get("*").and_then(|entry| *entry)
}
