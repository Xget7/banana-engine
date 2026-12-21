//! Snapshot the compiled game-script lookup tables. A registered handler
//! alone says nothing about whether its effects match a Studio playtest.

use super::*;
use std::collections::BTreeMap;

fn route(kind: &str, member: Option<&Member>) -> &'static str {
    match member {
        None => "unavailable",
        Some(Member::Denied { .. }) => "restricted",
        Some(Member::Method {
            owner,
            name,
            preferred,
        }) if kind == "Method" => {
            if methods::luau_source(owner, name).is_some() {
                return "luau";
            }
            let resolved = native_name(owner, name, *preferred);
            if methods::is_inert(owner, &resolved) {
                "inert"
            } else if methods::native(owner, &resolved).is_some() {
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
        Some(Member::Event(_)) if kind == "Event" => "registered",
        Some(Member::Callback(_)) if kind == "Callback" => "registered",
        _ => "shadowed",
    }
}

#[test]
fn game_api_inventory() {
    let db = database();
    let mut classes = BTreeMap::new();
    for class in db.classes() {
        let table = member_table(class.id, true, Identity::Game);
        let mut entries = BTreeMap::new();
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
        classes.insert(class.name, entries);
    }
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
    println!("BANANA_API={result}");
}
