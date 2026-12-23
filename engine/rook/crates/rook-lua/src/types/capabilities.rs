use mlua::{
    Lua, MetaMethod, MultiValue, UserData, UserDataFields, UserDataMethods, UserDataRef,
    Value as LuaValue,
};
use rbx_types::SecurityCapabilities;
use rook_reflection::database;

use crate::api::methods::script_context::may_use_capability;
use crate::runtime::ctx::args::{Args, borrow_clone};
use crate::types::err;
use crate::types::members::{Wording, add_unknown};

const ITEMS: &str = "SecurityCapability";

const NOT_HELD_BY_SCRIPTS: [&str; 9] = [
    "Plugin",
    "LocalUser",
    "WritePlayer",
    "RobloxScript",
    "RobloxEngine",
    "InternalTest",
    "PluginOrOpenCloud",
    "Assistant",
    "RemoteCommand",
];

const BITS: [(&str, u32); 53] = [
    ("RunClientScript", 8),
    ("RunServerScript", 9),
    ("AccessOutsideWrite", 11),
    ("AssetRequire", 16),
    ("LoadString", 17),
    ("ScriptGlobals", 18),
    ("CreateInstances", 19),
    ("Basic", 20),
    ("Audio", 21),
    ("DataStore", 22),
    ("Network", 23),
    ("Physics", 24),
    ("UI", 25),
    ("CSG", 26),
    ("Chat", 27),
    ("Animation", 28),
    ("Avatar", 29),
    ("Input", 30),
    ("Environment", 31),
    ("RemoteEvent", 32),
    ("LegacySound", 33),
    ("Players", 34),
    ("CapabilityControl", 35),
    ("Plugin", 0),
    ("LocalUser", 1),
    ("WritePlayer", 2),
    ("RobloxScript", 3),
    ("RobloxEngine", 4),
    ("Unassigned", 15),
    ("InternalTest", 60),
    ("PluginOrOpenCloud", 61),
    ("Assistant", 62),
    ("RemoteCommand", 59),
    ("AssetRead", 36),
    ("AssetManagement", 37),
    ("DynamicGeneration", 38),
    ("PlatformAvatarEditing", 39),
    ("AssetCreateUpdate", 40),
    ("Capture", 41),
    ("SensitiveInput", 42),
    ("Monetization", 43),
    ("LoadOwnedAsset", 44),
    ("Social", 45),
    ("ServerCommunication", 46),
    ("Logging", 47),
    ("PromptExternalPurchase", 48),
    ("Groups", 49),
    ("Teleport", 50),
    ("Consequences", 51),
    ("Material", 52),
    ("AvatarBehavior", 53),
    ("AvatarAppearance", 29),
    ("LoadUnownedAsset", 16),
];

const UNPRINTED: u64 = 0xf800_0000_0000_80ff;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LCapabilities(pub SecurityCapabilities);

pub(crate) fn bit_of(name: &str) -> u64 {
    BITS.iter()
        .find(|(item, _)| *item == name)
        .map_or(0, |(_, position)| 1 << position)
}

fn printed_name(position: u32) -> &'static str {
    BITS.iter()
        .rfind(|(_, held)| *held == position)
        .map_or("Unknown", |(name, _)| name)
}

fn items() -> impl Iterator<Item = (&'static str, u64)> {
    BITS.iter().map(|&(name, position)| (name, 1 << position))
}

fn from_items(lua: &Lua, a: &Args) -> mlua::Result<u64> {
    let mut bits = 0;
    for i in 0..a.len() {
        let item = a.enum_value(lua, i, ITEMS).map_err(|e| err(e.0))?;
        bits |= database()
            .enum_by_name(ITEMS)
            .and_then(|e| e.item_name(item))
            .map_or(0, bit_of);
    }
    Ok(bits)
}

fn set_or_items(lua: &Lua, args: MultiValue, name: &'static str) -> mlua::Result<u64> {
    let a = Args::new(args, name);
    if let LuaValue::UserData(first) = a.get(0)
        && let Some(set) = borrow_clone::<LCapabilities>(first)
    {
        return Ok(set.0.bits());
    }
    from_items(lua, &a)
}

fn capabilities(bits: u64) -> LCapabilities {
    LCapabilities(SecurityCapabilities::from_bits(bits))
}

impl UserData for LCapabilities {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_meta_field("__type", "SecurityCapabilities");
    }

    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_method("Add", |lua, t, args: MultiValue| {
            Ok(capabilities(t.0.bits() | set_or_items(lua, args, "Add")?))
        });
        m.add_method("Remove", |lua, t, args: MultiValue| {
            Ok(capabilities(
                t.0.bits() & !set_or_items(lua, args, "Remove")?,
            ))
        });
        m.add_method("Contains", |lua, t, args: MultiValue| {
            let wanted = set_or_items(lua, args, "Contains")?;
            Ok(t.0.bits() & wanted == wanted)
        });
        m.add_meta_method(MetaMethod::Eq, |_, t, o: UserDataRef<Self>| Ok(*t == *o));
        m.add_meta_method(MetaMethod::ToString, |_, t, ()| {
            let printed = t.0.bits() & !UNPRINTED;
            Ok((0..u64::BITS)
                .filter(|&position| printed & (1 << position) != 0)
                .map(printed_name)
                .collect::<Vec<_>>()
                .join(" | "))
        });
        add_unknown(m, "SecurityCapabilities", Wording::Quoted);
    }
}

pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    let table = lua.create_table()?;
    table.set(
        "new",
        lua.create_function(|lua, args: MultiValue| {
            Ok(capabilities(from_items(lua, &Args::new(args, "new"))?))
        })?,
    )?;
    table.set(
        "fromCurrent",
        lua.create_function(|lua, ()| {
            let all = may_use_capability(lua);
            Ok(capabilities(
                items()
                    .filter(|(name, _)| all || !NOT_HELD_BY_SCRIPTS.contains(name))
                    .fold(0, |bits, (_, bit)| bits | bit),
            ))
        })?,
    )?;
    lua.globals().set("SecurityCapabilities", table)
}
