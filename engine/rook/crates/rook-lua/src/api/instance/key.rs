//! An instance's key: what tables of per-instance state are keyed by, since
//! the instance outlives any one userdata for it (a userdata no script
//! holds is collected and made again on next use).
//!
//! A key carries the whole ID, slot and version, so the instance a reused
//! slot goes to gets a key of its own. Where a pointer is as wide as an ID
//! the key is a light userdata. Where it is narrower (32-bit WebAssembly) a
//! light userdata would drop the version, so the key is a Luau vector,
//! which tables hash and compare by value, holding the ID in three whole
//! numbers small enough for an `f32` to keep exactly.

use mlua::{FromLua, IntoLua, Lua, Value as LuaValue};
use rook_dom::InstanceId;
use rook_types::InstanceRef;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Key(InstanceId);

impl Key {
    /// The key as a Luau value, for results that carry other types too.
    pub(crate) fn value(self) -> LuaValue {
        encode(self.0.to_ref().0)
    }
}

pub(crate) fn key_of(id: InstanceId) -> Key {
    Key(id)
}

pub(super) fn id_of(key: Key) -> InstanceId {
    key.0
}

impl IntoLua for Key {
    #[inline]
    fn into_lua(self, _: &Lua) -> mlua::Result<LuaValue> {
        Ok(self.value())
    }
}

impl FromLua for Key {
    #[inline]
    fn from_lua(value: LuaValue, _: &Lua) -> mlua::Result<Self> {
        match decode(&value) {
            Some(id) => Ok(Self(InstanceId::from_ref(InstanceRef(id)))),
            None => Err(mlua::Error::FromLuaConversionError {
                from: value.type_name(),
                to: "instance key".to_owned(),
                message: None,
            }),
        }
    }
}

#[cfg(target_pointer_width = "64")]
fn encode(id: u64) -> LuaValue {
    LuaValue::LightUserData(mlua::LightUserData(id as usize as *mut std::ffi::c_void))
}

#[cfg(target_pointer_width = "64")]
fn decode(key: &LuaValue) -> Option<u64> {
    match key {
        LuaValue::LightUserData(p) => Some(p.0 as usize as u64),
        _ => None,
    }
}

#[cfg(not(target_pointer_width = "64"))]
fn encode(id: u64) -> LuaValue {
    let [low, mid, high] = split(id);
    LuaValue::Vector(mlua::Vector::new(low, mid, high))
}

#[cfg(not(target_pointer_width = "64"))]
fn decode(key: &LuaValue) -> Option<u64> {
    match key {
        LuaValue::Vector(v) => Some(join([v.x(), v.y(), v.z()])),
        _ => None,
    }
}

/// `id` as its low 22 bits, the next 21 and the top 21: each below 2^24,
/// the last whole number before an `f32` starts skipping them.
#[cfg(any(test, not(target_pointer_width = "64")))]
fn split(id: u64) -> [f32; 3] {
    [
        (id & 0x3f_ffff) as f32,
        (id >> 22 & 0x1f_ffff) as f32,
        (id >> 43) as f32,
    ]
}

#[cfg(any(test, not(target_pointer_width = "64")))]
fn join([low, mid, high]: [f32; 3]) -> u64 {
    low as u64 | (mid as u64) << 22 | (high as u64) << 43
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ID in `slot` at `version` (odd, as a slot in use has).
    fn id(slot: u32, version: u32) -> InstanceId {
        InstanceId::from_ref(InstanceRef(u64::from(version) << 32 | u64::from(slot)))
    }

    #[test]
    fn a_key_keeps_the_whole_id() {
        let lua = Lua::new();
        for id in [id(0, 1), id(7, 1), id(7, 3), id(u32::MAX, u32::MAX)] {
            let key = Key::from_lua(key_of(id).into_lua(&lua).unwrap(), &lua).unwrap();
            assert_eq!(id_of(key), id);
        }
    }

    #[test]
    fn a_reused_slot_gets_a_new_key() {
        let lua = Lua::new();
        let t = lua.create_table().unwrap();
        t.raw_set(key_of(id(7, 1)), "first").unwrap();
        assert_eq!(
            t.raw_get::<Option<String>>(key_of(id(7, 1)))
                .unwrap()
                .as_deref(),
            Some("first")
        );
        assert_eq!(t.raw_get::<Option<String>>(key_of(id(7, 3))).unwrap(), None);
    }

    /// What the 32-bit key rests on, checked wherever the tests run.
    #[test]
    fn three_numbers_hold_any_id() {
        for id in [0, 1, 0x3f_ffff, 0x40_0000, 3 << 32 | 7, u64::MAX] {
            let parts = split(id);
            assert!(parts.iter().all(|&p| p < 16_777_216.0 && p.fract() == 0.0));
            assert_eq!(join(parts), id);
        }
    }

    #[test]
    fn luau_keys_tables_by_a_vectors_value() {
        let lua = Lua::new();
        let vector = |id| {
            let [low, mid, high] = split(id);
            mlua::Vector::new(low, mid, high)
        };
        let t = lua.create_table().unwrap();
        t.raw_set(vector(1 << 32 | 7), "first").unwrap();
        assert_eq!(
            t.raw_get::<Option<String>>(vector(1 << 32 | 7))
                .unwrap()
                .as_deref(),
            Some("first")
        );
        assert_eq!(
            t.raw_get::<Option<String>>(vector(3 << 32 | 7)).unwrap(),
            None
        );
    }
}
