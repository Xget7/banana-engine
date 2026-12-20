//! InputObject's methods.

use mlua::Lua;
use rook_dom::InstanceId;

use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, with_world};

/// The `KeyCode`s each `Enum.ModifierKey` item stands for. Meta also
/// accepts the Super keys, which are the Windows and Command keys
/// (creator-docs KeyCode: LeftSuper/RightSuper).
const MODIFIER_KEYS: [&[&str]; 4] = [
    &["LeftShift", "RightShift"],
    &["LeftControl", "RightControl"],
    &["LeftAlt", "RightAlt"],
    &["LeftMeta", "RightMeta", "LeftSuper", "RightSuper"],
];

fn key_value(name: &str) -> Option<u32> {
    rook_reflection::database()
        .enum_by_name("KeyCode")?
        .item_value(name)
}

/// Whether a modifier key such as Shift is held during this input.
pub(super) fn modifier_key_down(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let modifier = a.enum_value(lua, 0, "ModifierKey")?;
    let keys: Vec<u32> = MODIFIER_KEYS
        .get(modifier as usize)
        .into_iter()
        .flat_map(|names| names.iter())
        .filter_map(|name| key_value(name))
        .collect();
    let down = with_world(lua, |w| keys.iter().any(|k| w.input.keys.contains(k)));
    Outcome::ret(lua, down)
}
