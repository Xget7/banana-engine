//! Class, property and enum database for Rook.
//!
//! Built from Rook's copy of the reflection database (`data/database.msgpack`,
//! rbx-dom's format), which tracks the live Roblox version: `rook
//! gen-api` updates it from each new API dump ([`update`]). It's compiled
//! in, so behavior doesn't depend on the machine Rook runs on.
//!
//! At first use the database is compiled into dense numeric IDs
//! ([`ClassId`], [`PropertyId`], [`EnumId`]). Each class gets a full property
//! list including inherited properties, and per-class defaults resolved
//! through the superclass chain.

mod database;
pub mod members;
mod overlay;
mod started;
mod supplement;
pub mod update;

pub use database::{
    ClassId, Database, EnumId, Property, PropertyFlags, PropertyId, PropertyKind, PropertyType,
    Scriptability, Serialization,
};
pub use members::Members;
pub use overlay::{Overlay, OverlayError};
pub use started::started_service;
pub use supplement::{UNTYPED_PROPERTIES, Untyped};

use std::collections::BTreeMap;
use std::sync::LazyLock;

/// An API data file, compressed by `build.rs`. The data parsed from it
/// lives as long as the process and may borrow from it, as it did from the
/// exe when embedded raw.
fn unpack(packed: &[u8]) -> &'static [u8] {
    zstd::decode_all(packed)
        .expect("build.rs compressed it")
        .leak()
}

static UPSTREAM: LazyLock<rbx_reflection::ReflectionDatabase<'static>> = LazyLock::new(|| {
    let bytes = unpack(include_bytes!(concat!(
        env!("OUT_DIR"),
        "/database.msgpack.zst"
    )));
    rmp_serde::from_slice(bytes)
        .expect("data/database.msgpack is valid; regenerate with `cargo xtask gen-api`")
});

static DATABASE: LazyLock<Database> = LazyLock::new(|| Database::build(&UPSTREAM));

pub fn database() -> &'static Database {
    &DATABASE
}

/// The database in rbx-dom's format, for crates (like `rbx_binary` and
/// `rbx_xml`) that take one directly.
pub fn rbx_database() -> &'static rbx_reflection::ReflectionDatabase<'static> {
    &UPSTREAM
}

static MEMBERS: LazyLock<Members> = LazyLock::new(|| {
    let bytes = unpack(include_bytes!(concat!(
        env!("OUT_DIR"),
        "/members.json.zst"
    )));
    let mut members: Members = serde_json::from_slice(bytes)
        .expect("data/members.json is valid; regenerate with `cargo xtask gen-api`");
    for (class, opened) in supplement::OPEN_TO_SCRIPTS {
        if let Some(class) = members.classes.get_mut(class) {
            for &property in opened {
                class.property_security.remove(property);
            }
            for function in &mut class.functions {
                if opened.contains(&function.name.as_str()) {
                    function.security = members::Security::None;
                }
            }
        }
    }
    for (class, properties) in supplement::PLUGIN_PROPERTIES {
        if let Some(class) = members.classes.get_mut(class) {
            for &property in properties {
                class.property_capabilities.insert(
                    property.to_owned(),
                    [Some(members::Capability::PluginOrOpenCloud); 2],
                );
            }
        }
    }
    let added: BTreeMap<String, members::ClassMembers> =
        serde_json::from_str(supplement::MEMBERS).expect("the added members are valid");
    for (class, added) in added {
        let class = members.classes.entry(class).or_default();
        add_missing(&mut class.functions, added.functions, |f| &f.name);
        add_missing(&mut class.events, added.events, |e| &e.name);
        add_missing(&mut class.callbacks, added.callbacks, |c| &c.name);
    }
    members
});

fn add_missing<T>(known: &mut Vec<T>, added: Vec<T>, name: fn(&T) -> &str) {
    for member in added {
        if !known.iter().any(|k| name(k) == name(&member)) {
            known.push(member);
        }
    }
}

pub fn is_member(class: &str, name: &str) -> bool {
    !supplement::NOT_MEMBERS.contains(&(class, name))
}

pub fn write_capability(class: &str, name: &str) -> Option<&'static str> {
    supplement::WRITE_CAPABILITIES
        .iter()
        .find(|(owner, names, _)| *owner == class && names.contains(&name))
        .map(|(.., capability)| *capability)
}

static NAMES: LazyLock<rustc_hash::FxHashSet<&'static str>> = LazyLock::new(|| {
    let database = database();
    let classes = database.classes().iter().flat_map(|class| {
        let properties = class.own_properties.iter();
        std::iter::once(class.name).chain(properties.map(|&id| database.property(id).name))
    });
    let enums = database.enums().iter().flat_map(|info| {
        std::iter::once(info.name).chain(info.items.iter().map(|&(item, _)| item))
    });
    let members = MEMBERS.classes.values().flat_map(|class| {
        let calls = class
            .functions
            .iter()
            .chain(&class.callbacks)
            .flat_map(|call| {
                let returns = call.returns.iter().map(|ty| ty.name.as_str());
                std::iter::once(call.name.as_str())
                    .chain(returns)
                    .chain(parameter_names(&call.params))
            });
        let events = class.events.iter().flat_map(|event| {
            std::iter::once(event.name.as_str()).chain(parameter_names(&event.params))
        });
        calls.chain(events)
    });
    classes
        .chain(enums)
        .chain(members)
        .filter(|name| !supplement::NOT_CLASSES.contains(name))
        .collect()
});

fn parameter_names(params: &[members::Param]) -> impl Iterator<Item = &str> {
    params
        .iter()
        .flat_map(|param| [param.name.as_str(), param.ty.name.as_str()])
}

pub fn is_engine_name(name: &str) -> bool {
    NAMES.contains(name)
}

pub fn members() -> &'static Members {
    &MEMBERS
}

/// The value of an enum's item by name, accepting the legacy names Roblox
/// still resolves (`Enum.KeyCode.Unknown` is `Enum.KeyCode.None`).
pub fn enum_item_value(id: EnumId, name: &str) -> Option<u32> {
    let info = database().enum_info(id);
    let lookup = |n: &str| info.items.iter().find(|(i, _)| *i == n).map(|(_, v)| *v);
    lookup(name).or_else(|| {
        let current = members().enum_legacy_names.get(info.name)?.get(name)?;
        lookup(current)
    })
}

/// The Roblox version Rook's API data was built from, as
/// `major.minor.patch.build`.
pub fn roblox_version() -> String {
    let [a, b, c, d] = rbx_database().version;
    format!("{a}.{b}.{c}.{d}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use members::{Security, Tag};

    #[test]
    fn member_list_matches_database_version() {
        assert_eq!(members().version, roblox_version());
    }

    #[test]
    fn member_list_covers_the_class_database() {
        let missing: Vec<_> = database()
            .classes()
            .iter()
            .filter(|c| !members().classes.contains_key(c.name))
            .map(|c| c.name)
            .collect();
        assert!(missing.is_empty(), "classes without members: {missing:?}");
    }

    #[test]
    fn instance_members() {
        let inst = &members().classes["Instance"];
        let wfc = inst
            .functions
            .iter()
            .find(|f| f.name == "WaitForChild")
            .unwrap();
        assert!(wfc.tags.contains(&Tag::CustomLuaState));
        assert_eq!(wfc.security, Security::None);
        assert!(inst.events.iter().any(|e| e.name == "ChildAdded"));
        let remove = inst.functions.iter().find(|f| f.name == "remove").unwrap();
        assert_eq!(remove.preferred.as_deref(), Some("Remove"));
    }
}
