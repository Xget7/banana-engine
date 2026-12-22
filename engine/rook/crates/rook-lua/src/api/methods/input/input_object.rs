//! InputObject's methods.

use mlua::Lua;
use rook_dom::InstanceId;

use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, with_world};
use crate::runtime::world::InputState;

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

impl InputState {
    fn held_modifiers(&self) -> u8 {
        MODIFIER_KEYS
            .iter()
            .enumerate()
            .filter(|(_, names)| {
                names
                    .iter()
                    .filter_map(|name| key_value(name))
                    .any(|key| self.keys.contains(&key))
            })
            .fold(0, |held, (item, _)| held | 1 << item)
    }

    pub fn note_modifiers(&mut self, input: InstanceId) {
        let held = self.held_modifiers();
        self.modifiers.insert(input, held);
    }
}

/// Whether a modifier key such as Shift is held during this input.
pub(super) fn modifier_key_down(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let modifier = a.enum_value(lua, 0, "ModifierKey")?;
    let held = with_world(lua, |w| {
        (w.input.modifiers.get(&this).copied()).unwrap_or_else(|| w.input.held_modifiers())
    });
    Outcome::ret(lua, held & (1 << modifier) != 0)
}
