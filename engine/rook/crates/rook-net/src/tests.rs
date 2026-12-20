#![expect(
    clippy::disallowed_methods,
    reason = "replication tests compare the raw values each side holds"
)]

use super::*;

fn part(dom: &mut Dom, name: &str, parent: InstanceId) -> InstanceId {
    let p = dom.create_by_name("Part").unwrap();
    dom.set_name(p, name.into()).unwrap();
    dom.set_parent(p, Some(parent)).unwrap();
    p
}

fn setup() -> (Dom, Dom, Replicator) {
    let mut server = Dom::new();
    for s in ["Workspace", "ServerStorage", "ReplicatedStorage", "Players"] {
        server.get_service(s).unwrap();
    }
    (server, Dom::new(), Replicator::new())
}

#[test]
fn initial_copy_skips_server_only_containers() {
    let (mut server, mut client, mut r) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let ss = server.find_service("ServerStorage").unwrap();
    let a = part(&mut server, "A", ws);
    part(&mut server, "Secret", ss);
    let v = server.create_by_name("ObjectValue").unwrap();
    server.set_parent(v, Some(ws)).unwrap();
    server
        .set_property_by_name(v, "Value", Value::Ref(Some(a.to_ref())))
        .unwrap();

    r.initial(&server, &mut client);
    let cws = client.find_service("Workspace").unwrap();
    let ca = client.find_first_child(cws, "A", false).unwrap();
    assert!(client.find_service("ServerStorage").is_none());
    let cv = client.find_first_child(cws, "ObjectValue", false).unwrap();
    assert_eq!(
        client.property_by_name(cv, "Value"),
        Some(Value::Ref(Some(ca.to_ref())))
    );
}

/// A reference in the first copy points at its target wherever that sits
/// in the tree: after its holder, in a later service, or in an earlier one.
/// One to something the client can't see is nil.
#[test]
fn the_initial_copy_points_references_at_instances_built_later() {
    let (mut server, mut client, mut r) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let rs = server.find_service("ReplicatedStorage").unwrap();
    let ss = server.find_service("ServerStorage").unwrap();
    let holder = |server: &mut Dom, name: &str, parent| {
        let v = server.create_by_name("ObjectValue").unwrap();
        server.set_name(v, name.into()).unwrap();
        server.set_parent(v, Some(parent)).unwrap();
        v
    };
    let point = |server: &mut Dom, v, at: InstanceId| {
        server
            .set_property_by_name(v, "Value", Value::Ref(Some(at.to_ref())))
            .unwrap();
    };
    let folder = server.create_by_name("Folder").unwrap();
    server.set_parent(folder, Some(ws)).unwrap();
    let to_sibling = holder(&mut server, "ToSibling", folder);
    let to_parent = holder(&mut server, "ToParent", folder);
    let to_later_service = holder(&mut server, "ToLaterService", ws);
    let to_hidden = holder(&mut server, "ToHidden", ws);
    let sibling = part(&mut server, "Sibling", folder);
    let stored = part(&mut server, "Stored", rs);
    let to_earlier_service = holder(&mut server, "ToEarlierService", rs);
    let secret = part(&mut server, "Secret", ss);
    point(&mut server, to_sibling, sibling);
    point(&mut server, to_parent, folder);
    point(&mut server, to_later_service, stored);
    point(&mut server, to_hidden, secret);
    point(&mut server, to_earlier_service, sibling);

    r.initial(&server, &mut client);
    let held = |v| client.property_by_name(r.client_id(v).unwrap(), "Value");
    let copy = |id: InstanceId| Some(Value::Ref(Some(r.client_id(id).unwrap().to_ref())));
    assert_eq!(held(to_sibling), copy(sibling));
    assert_eq!(held(to_parent), copy(folder));
    assert_eq!(held(to_later_service), copy(stored));
    assert_eq!(held(to_earlier_service), copy(sibling));
    assert_eq!(held(to_hidden), Some(Value::Ref(None)));
    assert_eq!(client.name(r.client_id(sibling).unwrap()), "Sibling");
}

#[test]
fn changes_follow_the_server() {
    let (mut server, mut client, mut r) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let ss = server.find_service("ServerStorage").unwrap();
    let rs = server.find_service("ReplicatedStorage").unwrap();
    r.initial(&server, &mut client);
    let cws = client.find_service("Workspace").unwrap();

    // A model built in ServerStorage arrives whole when moved to Workspace.
    let model = server.create_by_name("Model").unwrap();
    server.set_parent(model, Some(ss)).unwrap();
    part(&mut server, "Inner", model);
    r.sync(&server, &mut client);
    assert!(client.find_first_child(cws, "Model", false).is_none());
    server.set_parent(model, Some(ws)).unwrap();
    r.sync(&server, &mut client);
    let cm = client.find_first_child(cws, "Model", false).unwrap();
    assert!(client.find_first_child(cm, "Inner", false).is_some());

    let inner = server.find_first_child(model, "Inner", false).unwrap();
    server
        .set_property_by_name(inner, "Anchored", Value::Bool(true))
        .unwrap();
    server.set_name(model, "Renamed".into()).unwrap();
    r.sync(&server, &mut client);
    let ci = client.find_first_child(cm, "Inner", false).unwrap();
    assert_eq!(
        client.property_by_name(ci, "Anchored"),
        Some(Value::Bool(true))
    );
    assert_eq!(client.name(cm), "Renamed");

    // Moving between replicated containers keeps the same client object.
    server.set_parent(model, Some(rs)).unwrap();
    r.sync(&server, &mut client);
    let crs = client.find_service("ReplicatedStorage").unwrap();
    assert_eq!(client.parent(cm), Some(crs));

    // Leaving the replicated tree removes it on the client.
    server.set_parent(model, Some(ss)).unwrap();
    r.sync(&server, &mut client);
    assert!(client.is_destroyed(cm));
    assert_eq!(r.client_id(model), None);
}

#[test]
fn properties_serialized_under_other_names_replicate() {
    let (mut server, mut client, mut r) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let p = part(&mut server, "P", ws);
    let size = server.property_id(p, "Size").unwrap();
    let color = server.property_id(p, "Color").unwrap();
    server
        .set_property(
            p,
            size,
            Value::Vector3(rook_types::Vector3::new(9.0, 8.0, 7.0)),
        )
        .unwrap();
    server
        .set_property(
            p,
            color,
            Value::Color3(rook_types::Color3::new(1.0, 0.0, 0.0)),
        )
        .unwrap();
    r.initial(&server, &mut client);
    let cws = client.find_service("Workspace").unwrap();
    let cp = client.find_first_child(cws, "P", false).unwrap();
    assert_eq!(client.property(cp, size), server.property(p, size));
    assert_eq!(client.property(cp, color), server.property(p, color));
}

#[test]
fn server_script_source_is_withheld() {
    let (mut server, mut client, mut r) = setup();
    let ws = server.find_service("Workspace").unwrap();
    for class in ["Script", "LocalScript"] {
        let s = server.create_by_name(class).unwrap();
        server
            .set_property_by_name(s, "Source", Value::String("print(1)".into()))
            .unwrap();
        server.set_parent(s, Some(ws)).unwrap();
    }
    r.initial(&server, &mut client);
    let cws = client.find_service("Workspace").unwrap();
    let script = client.find_first_child(cws, "Script", false).unwrap();
    let local = client.find_first_child(cws, "LocalScript", false).unwrap();
    assert_eq!(
        client.property_by_name(script, "Source"),
        Some(Value::String(String::new()))
    );
    assert_eq!(
        client.property_by_name(local, "Source"),
        Some(Value::String("print(1)".into()))
    );
}

/// A reference set before its target becomes visible (as
/// `Player.Character` is set before the character enters Workspace)
/// points at the target once it arrives, in a later sync or the same one.
#[test]
fn references_wait_for_their_target() {
    let (mut server, mut client, mut r) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let ss = server.find_service("ServerStorage").unwrap();
    r.initial(&server, &mut client);
    let v = server.create_by_name("ObjectValue").unwrap();
    server.set_parent(v, Some(ws)).unwrap();
    let target = part(&mut server, "Target", ss);
    server
        .set_property_by_name(v, "Value", Value::Ref(Some(target.to_ref())))
        .unwrap();
    r.sync(&server, &mut client);
    let cv = r.client_id(v).unwrap();
    assert_eq!(client.property_by_name(cv, "Value"), Some(Value::Ref(None)));
    server.set_parent(target, Some(ws)).unwrap();
    r.sync(&server, &mut client);
    let ct = r.client_id(target).unwrap();
    assert_eq!(
        client.property_by_name(cv, "Value"),
        Some(Value::Ref(Some(ct.to_ref())))
    );
}

/// A reference to an instance that leaves what the client sees becomes
/// nil, as it does when the referenced object is out of scope or hasn't
/// streamed in yet (creator-docs ObjectValue.Value), and points at the new
/// client copy when the target comes back.
#[test]
fn references_clear_while_the_target_is_out_of_scope_and_rebind_when_it_returns() {
    let (mut server, mut client, mut r) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let ss = server.find_service("ServerStorage").unwrap();
    r.initial(&server, &mut client);
    let v = server.create_by_name("ObjectValue").unwrap();
    server.set_parent(v, Some(ws)).unwrap();
    let target = part(&mut server, "Target", ws);
    server
        .set_property_by_name(v, "Value", Value::Ref(Some(target.to_ref())))
        .unwrap();
    r.sync(&server, &mut client);
    let cv = r.client_id(v).unwrap();
    let first = r.client_id(target).unwrap();
    assert_eq!(
        client.property_by_name(cv, "Value"),
        Some(Value::Ref(Some(first.to_ref())))
    );

    server.set_parent(target, Some(ss)).unwrap();
    r.sync(&server, &mut client);
    assert_eq!(client.property_by_name(cv, "Value"), Some(Value::Ref(None)));
    assert!(client.is_destroyed(first));

    server.set_parent(target, Some(ws)).unwrap();
    r.sync(&server, &mut client);
    let second = r.client_id(target).unwrap();
    assert_ne!(second, first);
    assert_eq!(
        client.property_by_name(cv, "Value"),
        Some(Value::Ref(Some(second.to_ref())))
    );

    // Destroying the target also clears the reference for good.
    server.destroy(target).unwrap();
    r.sync(&server, &mut client);
    assert_eq!(client.property_by_name(cv, "Value"), Some(Value::Ref(None)));
}

#[test]
fn chat_service_children_reach_clients() {
    let (mut server, mut client, mut r) = setup();
    let chat = server.get_service("Chat").unwrap();
    let modules = server.create_by_name("Folder").unwrap();
    server
        .set_name(modules, "ClientChatModules".into())
        .unwrap();
    server.set_parent(modules, Some(chat)).unwrap();
    r.initial(&server, &mut client);
    let chat = client
        .find_service("Chat")
        .expect("clients have the service");
    assert!(
        client
            .find_first_child(chat, "ClientChatModules", false)
            .is_some()
    );
}
