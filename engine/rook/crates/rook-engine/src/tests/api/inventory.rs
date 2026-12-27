//! Snapshot the compiled game-script lookup tables. A registered handler
//! alone says nothing about whether its effects match a Studio playtest.

use mlua::Value as LuaValue;
use rook_lua::api::instance::{
    Identity, Member, allowed, member_table, method_capability, native_name, property_security,
};
use rook_lua::api::methods;
use rook_reflection::{Scriptability, database, members};
use std::collections::BTreeMap;

use crate::tests::api::*;

fn route(kind: &str, member: Option<&Member>) -> &'static str {
    match member {
        None => "unavailable",
        Some(Member::Denied { .. } | Member::Locked(_)) => "restricted",
        Some(Member::Untyped {
            security,
            read_only,
            ..
        }) if kind == "Property" => match security.map(|s| allowed(s, Identity::Game)) {
            [true, true] if !read_only => "read-write",
            [true, _] => "read-only",
            [false, true] => "write-only",
            [false, false] => "restricted",
        },
        Some(Member::Method {
            owner,
            name,
            preferred,
        }) if kind == "Method" => {
            if method_capability(owner, name).is_some() {
                return "restricted";
            }
            if methods::luau_source(owner, name).is_some() {
                return "luau";
            }
            let resolved = native_name(owner, name, *preferred);
            if methods::is_inert(owner, &resolved) {
                "inert"
            } else if methods::native(owner, &resolved).is_some()
                && !rook_lua::runtime::area::only_checks_arguments(owner, &resolved)
            {
                "native"
            } else {
                "unimplemented"
            }
        }
        Some(Member::Property(p)) if kind == "Property" => {
            if p.required_capability.is_some() {
                return "restricted";
            }
            let read = !p.flags.write_only && allowed(p.security[0], Identity::Game);
            let write = p.security.into_iter().all(|s| allowed(s, Identity::Game))
                && !p.flags.read_only
                && p.scriptability != Scriptability::Read;
            match (read, write) {
                (true, true) => "read-write",
                (true, false) => "read-only",
                (false, true) => "write-only",
                _ => "restricted",
            }
        }
        Some(Member::Event { capability, .. }) if kind == "Event" => {
            if capability.is_some() {
                "restricted"
            } else {
                "registered"
            }
        }
        Some(Member::Callback(_)) if kind == "Callback" => "registered",
        _ => "shadowed",
    }
}

fn inventory_classes() -> BTreeMap<&'static str, BTreeMap<String, &'static str>> {
    register();
    let db = database();
    let mut classes = BTreeMap::new();
    for class in db.classes() {
        let table = member_table(class.id, true, Identity::Game);
        let mut entries = BTreeMap::new();
        {
            let mut add = |kind: &str, name: &str| {
                entries.insert(format!("{kind} {name}"), route(kind, table.get(name)));
            };
            for &id in &class.own_properties {
                add("Property", db.property(id).name);
            }
            if let Some(info) = members().classes.get(class.name) {
                for f in &info.functions {
                    add("Method", &f.name);
                }
                for e in &info.events {
                    add("Event", &e.name);
                }
                for cb in &info.callbacks {
                    add("Callback", &cb.name);
                }
            }
        }
        for (&name, member) in &table {
            if let Member::Method { owner, .. } = member
                && *owner == class.name
            {
                entries
                    .entry(format!("Method {name}"))
                    .or_insert_with(|| route("Method", Some(member)));
            }
        }
        classes.insert(class.name, entries);
    }
    classes
}

#[test]
fn game_api_inventory() {
    let classes = inventory_classes();
    assert_eq!(classes["WorldRoot"]["Method Raycast"], "native");
    assert_eq!(classes["BasePart"]["Property CanCollide"], "read-write");
    assert_eq!(
        classes["Instance"]["Method findFirstChild"],
        classes["Instance"]["Method FindFirstChild"]
    );
    assert_eq!(classes["RemoteEvent"]["Event OnServerEvent"], "registered");
    let result = serde_json::json!({
        "format": "banana-api-v1", "identity":"game", "reflection":members().version, "classes":classes
    });
    assert_eq!(result["format"], "banana-api-v1");
    assert_eq!(result["identity"], "game");
    assert_eq!(result["reflection"], members().version);
    println!("BANANA_API={result}");
}

#[test]
fn game_api_inventory_exposes_runtime_only_methods_once() {
    let db = database();
    let classes = inventory_classes();
    for (class_name, method_name) in [
        ("SerializationService", "SerializeValue"),
        ("SerializationService", "DeserializeValue"),
        ("Humanoid", "GetCanCollideOnDeath"),
        ("RunService", "BindToAnimationParallel"),
        ("RunService", "BindToSimulationParallel"),
        ("HapticEffect", "GetWaveformKeys"),
    ] {
        let class = db.class_by_name(class_name).unwrap();
        let table = member_table(class.id, true, Identity::Game);
        assert!(matches!(
            table.get(method_name),
            Some(Member::Method { owner, name, .. })
                if *owner == class_name && *name == method_name
        ));
        assert_eq!(
            classes[class_name]
                .get(&format!("Method {method_name}"))
                .copied(),
            Some("native")
        );
        let owners: Vec<_> = classes
            .iter()
            .filter(|(_, entries)| entries.contains_key(&format!("Method {method_name}")))
            .map(|(&name, _)| name)
            .collect();
        assert_eq!(owners, [class_name]);
    }
    let workspace = db.class_by_name("Workspace").unwrap();
    let workspace_table = member_table(workspace.id, true, Identity::Game);
    assert!(matches!(
        workspace_table.get("Raycast"),
        Some(Member::Method { owner, .. }) if *owner == "WorldRoot"
    ));
    assert_eq!(
        classes["WorldRoot"].get("Method Raycast").copied(),
        Some("native")
    );
    assert!(!classes["Workspace"].contains_key("Method Raycast"));
    assert!(!classes["Instance"].contains_key("Method SerializeValue"));
    assert!(!classes["Folder"].contains_key("Method GetCanCollideOnDeath"));
    assert_eq!(
        classes["AccountService"].get("Method MagicLogin").copied(),
        Some("restricted")
    );
}

fn inventory_globals() -> BTreeMap<String, Vec<String>> {
    let rt = new(rook_dom::Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let mut globals = BTreeMap::new();
    for pair in rt.lua().globals().pairs::<String, LuaValue>() {
        let (name, value) = pair.unwrap();
        let mut entries = Vec::new();
        if let LuaValue::Table(table) = value
            && name != "_G"
        {
            for pair in table.pairs::<LuaValue, LuaValue>() {
                if let (LuaValue::String(key), _) = pair.unwrap() {
                    entries.push(key.to_string_lossy());
                }
            }
        }
        entries.sort();
        globals.insert(name, entries);
    }
    globals
}

#[test]
fn game_api_metadata() {
    use rook_reflection::{PropertyKind, PropertyType};
    let db = database();
    let mut classes = BTreeMap::new();
    for class in db.classes() {
        let mut properties = BTreeMap::new();
        for &id in &class.own_properties {
            let p = db.property(id);
            let ty = match p.ty {
                PropertyType::Enum(e) => format!("e:{}", db.enum_info(e).name),
                PropertyType::Value(v) => format!("v:{v:?}"),
            };
            let alias = match &p.kind {
                PropertyKind::Alias { canonical } => Some(*canonical),
                PropertyKind::Canonical(_) => None,
            };
            properties.insert(
                p.name,
                serde_json::json!({
                    "type": ty,
                    "alias": alias,
                    "deprecated": p.flags.deprecated,
                    "readOnly": p.flags.read_only,
                    "security": property_security(class.name, p.name),
                }),
            );
        }
        let table = member_table(class.id, true, Identity::Game);
        let runtime: Vec<_> = table
            .iter()
            .filter_map(|(&name, member)| match member {
                Member::Method { owner, .. } if *owner == class.name => Some(name),
                _ => None,
            })
            .filter(|&name| {
                !members()
                    .classes
                    .get(class.name)
                    .is_some_and(|m| m.functions.iter().any(|f| f.name == name))
            })
            .collect();
        classes.insert(
            class.name,
            serde_json::json!({
                "superclass": class.superclass.map(|id| db.class(id).name),
                "deprecated": class.flags.deprecated,
                "notCreatable": class.flags.not_creatable,
                "service": class.flags.service,
                "notReplicated": class.flags.not_replicated,
                "properties": properties,
                "members": members().classes.get(class.name),
                "runtimeMethods": runtime,
            }),
        );
    }
    let enums: BTreeMap<_, BTreeMap<_, _>> = db
        .enums()
        .iter()
        .map(|e| (e.name, e.items.iter().copied().collect()))
        .collect();
    assert_eq!(classes["Part"]["superclass"], "FormFactorPart");
    assert_eq!(enums["Material"]["Wood"], 512);
    let result = serde_json::json!({
        "format": "banana-metadata-v1",
        "reflection": members().version,
        "source": members().source,
        "classes": classes,
        "enums": enums,
        "enumLegacyNames": members().enum_legacy_names,
        "globals": inventory_globals(),
    });
    println!("BANANA_METADATA={result}");
}

fn declares(class: &str, name: &str) -> bool {
    let db = database();
    let info = db.class_by_name(class).unwrap();
    info.own_properties
        .iter()
        .any(|&id| db.property(id).name == name)
        || members().classes.get(class).is_some_and(|m| {
            m.functions.iter().any(|f| f.name == name)
                || m.events.iter().any(|e| e.name == name)
                || m.callbacks.iter().any(|c| c.name == name)
        })
}

fn same_member(child: &Member, parent: &Member) -> bool {
    match (child, parent) {
        (
            Member::Method { owner, name, .. },
            Member::Method {
                owner: parent_owner,
                name: parent_name,
                ..
            },
        ) => owner == parent_owner && name == parent_name,
        (Member::Property(child), Member::Property(parent)) => child.id == parent.id,
        (Member::Locked(child), Member::Locked(parent)) => child == parent,
        (
            Member::Untyped {
                security,
                value_type,
                read_only,
            },
            Member::Untyped {
                security: parent_security,
                value_type: parent_type,
                read_only: parent_read_only,
            },
        ) => {
            security == parent_security
                && value_type == parent_type
                && read_only == parent_read_only
        }
        (Member::Event { name: child, .. }, Member::Event { name: parent, .. })
        | (Member::Callback(child), Member::Callback(parent)) => child == parent,
        (
            Member::Denied { verb, security },
            Member::Denied {
                verb: parent_verb,
                security: parent_security,
            },
        ) => verb == parent_verb && security == parent_security,
        _ => false,
    }
}

#[test]
fn game_api_members_resolve_on_their_declaring_class() {
    let db = database();
    let mut inherited = 0;
    let mut failures = Vec::new();
    for class in db.classes() {
        let table = member_table(class.id, true, Identity::Game);
        assert!(!table.contains_key("NotARealMember"), "{}", class.name);
        for (&name, member) in &table {
            if let Member::Method { owner, .. } = member {
                let nearest = db
                    .superclasses(class.id)
                    .find(|c| declares(c.name, name))
                    .map(|c| c.name);
                if nearest.is_some_and(|nearest| nearest != *owner) {
                    failures.push(format!("{}.{name}: {owner}, not {nearest:?}", class.name));
                }
            }
        }
        let Some(parent) = class.superclass else {
            continue;
        };
        for (&name, member) in &member_table(parent, true, Identity::Game) {
            if declares(class.name, name) {
                continue;
            }
            inherited += 1;
            if !table
                .get(name)
                .is_some_and(|child| same_member(child, member))
            {
                failures.push(format!("{}.{name} differs from its parent", class.name));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
    assert!(inherited > db.classes().len());
}

#[test]
fn game_api_unknown_lookups_fail_on_every_creatable_class() {
    let rt = new(rook_dom::Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let lua = rt.lua();
    let mut checked = 0;
    for class in database().classes() {
        let made: Result<LuaValue, _> = lua
            .load(format!("return Instance.new('{}')", class.name))
            .eval();
        let Ok(made) = made else {
            continue;
        };
        checked += 1;
        let (read, write, item): (bool, bool, bool) = lua
            .load(
                "local i = ...
                return (pcall(function() return i.NotARealMember end)),
                    (pcall(function() i.NotARealMember = 1 end)),
                    (pcall(function() return Enum.Material.NotARealItem end))",
            )
            .call(made)
            .unwrap();
        assert_eq!((read, write, item), (false, false, false), "{}", class.name);
    }
    assert!(checked > 100, "only {checked} classes");
}

#[test]
fn a_method_belongs_to_one_area() {
    register();
    let mut twice = Vec::new();
    let mut found = 0;
    for class in database().classes() {
        for (&name, member) in &member_table(class.id, true, Identity::Game) {
            let Member::Method { owner, .. } = member else {
                continue;
            };
            let homes = usize::from(methods::shared(owner, name).is_some())
                + rook_lua::runtime::area::all()
                    .filter(|area| (area.member)(owner, name).is_some())
                    .count();
            found += homes;
            if homes > 1 {
                twice.push(format!("{owner}:{name}"));
            }
        }
    }
    assert!(found > 0);
    assert!(twice.is_empty(), "{twice:#?}");
}
