use mlua::Lua;
use rook_dom::InstanceId;

use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, with_world};
use crate::runtime::world::EffectCall;

const DEFAULT_SIZE: f64 = 12.0;

pub(super) fn add_text(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let point = a.vector3(0)?.0;
    let text = a.string(1)?;
    let size = a.number_or(2, DEFAULT_SIZE)? as f32;
    with_world(lua, |w| {
        w.effect_calls
            .push((this, EffectCall::Text { point, text, size }));
    });
    Outcome::ret(lua, ())
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    match (owner, name) {
        ("WireframeHandleAdornment", "AddText") => Some(add_text),
        _ => None,
    }
}
