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
fn object_content_stays_on_the_server_even_when_its_target_replicates() {
    use rook_types::Content;
    let (mut server, mut client, _) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let target = part(&mut server, "Inside", ws);
    let decal = server.create_by_name("Decal").unwrap();
    server.set_parent(decal, Some(target)).unwrap();
    let key = server.property_id(decal, "TextureContent").unwrap();
    let object = Value::Content(Content::from_referent(rook_dom::object_ref(target)));
    server.set_property(decal, key, object.clone()).unwrap();

    let mut source = Source::new(None);
    let mut sink = Sink::new();
    sink.snapshot(&source.snapshot(&server), &mut client);
    let copy = sink.client_id(decal).unwrap();
    let none = Value::Content(Content::none());
    assert_eq!(
        client.property_by_name(copy, "TextureContent"),
        Some(none.clone())
    );

    let uri = Value::Content(Content::from_uri("rbxassetid://123"));
    for (value, expected) in [(uri.clone(), uri), (object, none)] {
        server.set_property(decal, key, value).unwrap();
        sink.apply(&source.updates(&server), &mut client);
        assert_eq!(
            client.property_by_name(copy, "TextureContent"),
            Some(expected)
        );
    }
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

    // Leaving the replicated tree removes it from the client's.
    server.set_parent(model, Some(ss)).unwrap();
    r.sync(&server, &mut client);
    assert_eq!(client.parent(cm), None);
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

#[test]
fn attribute_references_resolve_once_their_target_arrives() {
    let (mut server, mut client, mut r) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let ss = server.find_service("ServerStorage").unwrap();
    let holder = part(&mut server, "Holder", ws);
    let target = part(&mut server, "Target", ss);
    server
        .set_reference_attribute(holder, "Link", Value::Ref(Some(target.to_ref())))
        .unwrap();
    r.initial(&server, &mut client);
    let copy = r.client_id(holder).unwrap();
    let held = client.attribute(copy, "Link").unwrap().clone();
    assert_eq!(client.attribute_target(&held), None);

    let changes = client.journal().end();
    server.set_parent(target, Some(ws)).unwrap();
    r.sync(&server, &mut client);
    assert_eq!(client.attribute_target(&held), r.client_id(target));
    let changed = client.journal().since(changes);
    assert!(
        !changed
            .iter()
            .any(|c| matches!(c, Change::Attribute { .. }))
    );
}

#[test]
fn a_copy_kept_out_of_sight_holds_its_references_until_it_returns_or_is_destroyed() {
    let (mut server, mut client, mut r) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let ss = server.find_service("ServerStorage").unwrap();
    let target = part(&mut server, "Target", ws);
    let link = server.create_by_name("ObjectValue").unwrap();
    server.set_parent(link, Some(ws)).unwrap();
    server
        .set_property_by_name(link, "Value", Value::Ref(Some(target.to_ref())))
        .unwrap();
    r.initial(&server, &mut client);
    let copy = r.client_id(target).unwrap();
    let holder = r.client_id(link).unwrap();
    client
        .set_attribute(copy, "Mine", Some(Value::Bool(true)))
        .unwrap();
    client
        .set_property_by_name(copy, "Transparency", Value::Float32(0.5))
        .unwrap();
    let mine = client.create_by_name("Folder").unwrap();
    client.set_parent(mine, Some(copy)).unwrap();

    server.set_parent(target, Some(ss)).unwrap();
    r.sync(&server, &mut client);
    assert_eq!(r.client_id(target), None);
    assert_eq!(client.parent(copy), None);
    assert_eq!(client.ref_property(holder, "Value"), Some(copy));
    assert_eq!(client.parent(mine), Some(copy));

    server.set_parent(target, Some(ws)).unwrap();
    r.sync(&server, &mut client);
    assert_eq!(r.client_id(target), Some(copy));
    assert_eq!(client.ref_property(holder, "Value"), Some(copy));
    assert_eq!(client.parent(mine), Some(copy));
    assert_eq!(client.attribute(copy, "Mine"), None);
    assert_eq!(
        client.property_by_name(copy, "Transparency"),
        Some(Value::Float32(0.0))
    );

    server.set_parent(target, Some(ss)).unwrap();
    r.sync(&server, &mut client);
    server.destroy(target).unwrap();
    r.sync(&server, &mut client);
    assert!(!client.is_destroyed(copy));
    assert_eq!(client.parent(copy), None);
    assert_eq!(client.parent(mine), Some(copy));
    assert_eq!(client.ref_property(holder, "Value"), Some(copy));
}

/// A local override made while the target is hidden survives its return and
/// later hide/show cycles instead of binding to the returning copy.
#[test]
fn local_reference_edit_made_while_target_hidden_survives_repeated_cycles() {
    let (mut server, mut client, mut r) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let ss = server.find_service("ServerStorage").unwrap();
    r.initial(&server, &mut client);
    let holder = server.create_by_name("ObjectValue").unwrap();
    server.set_name(holder, "Holder".into()).unwrap();
    server.set_parent(holder, Some(ws)).unwrap();
    let target = part(&mut server, "Target", ss);
    let other = part(&mut server, "Other", ws);
    server
        .set_property_by_name(holder, "Value", Value::Ref(Some(target.to_ref())))
        .unwrap();
    r.sync(&server, &mut client);
    let ch = r.client_id(holder).unwrap();
    let co = r.client_id(other).unwrap();
    assert_eq!(client.property_by_name(ch, "Value"), Some(Value::Ref(None)));
    client
        .set_property_by_name(ch, "Value", Value::Ref(Some(co.to_ref())))
        .unwrap();
    for _ in 0..2 {
        server.set_parent(target, Some(ws)).unwrap();
        r.sync(&server, &mut client);
        assert_eq!(
            client.property_by_name(ch, "Value"),
            Some(Value::Ref(Some(co.to_ref())))
        );
        server.set_parent(target, Some(ss)).unwrap();
        r.sync(&server, &mut client);
        assert_eq!(
            client.property_by_name(ch, "Value"),
            Some(Value::Ref(Some(co.to_ref())))
        );
    }
}

/// A server write and a target arrival in the same sync resolve whether the
/// property change or the arrival is applied first.
#[test]
fn same_frame_reference_and_target_updates_resolve_in_either_order() {
    let (mut server, mut client, mut r) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let ss = server.find_service("ServerStorage").unwrap();
    r.initial(&server, &mut client);
    let holder_before = server.create_by_name("ObjectValue").unwrap();
    server.set_name(holder_before, "Before".into()).unwrap();
    server.set_parent(holder_before, Some(ws)).unwrap();
    let target_after = part(&mut server, "TargetAfter", ss);
    let target_before = part(&mut server, "TargetBefore", ss);
    let holder_after = server.create_by_name("ObjectValue").unwrap();
    server.set_name(holder_after, "After".into()).unwrap();
    server.set_parent(holder_after, Some(ws)).unwrap();

    server
        .set_property_by_name(
            holder_before,
            "Value",
            Value::Ref(Some(target_after.to_ref())),
        )
        .unwrap();
    server.set_parent(target_after, Some(ws)).unwrap();
    server.set_parent(target_before, Some(ws)).unwrap();
    server
        .set_property_by_name(
            holder_after,
            "Value",
            Value::Ref(Some(target_before.to_ref())),
        )
        .unwrap();
    r.sync(&server, &mut client);

    let chb = r.client_id(holder_before).unwrap();
    let cha = r.client_id(holder_after).unwrap();
    let cta = r.client_id(target_after).unwrap();
    let ctb = r.client_id(target_before).unwrap();
    assert_eq!(
        client.property_by_name(chb, "Value"),
        Some(Value::Ref(Some(cta.to_ref())))
    );
    assert_eq!(
        client.property_by_name(cha, "Value"),
        Some(Value::Ref(Some(ctb.to_ref())))
    );
}

/// A target that becomes visible and hidden again in one server frame was
/// never seen by the holder, so the server reference must still be
/// remembered and bind when the target later arrives.
#[test]
fn transient_same_frame_arrival_keeps_reference_for_a_later_return() {
    let (mut server, mut client, mut r) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let ss = server.find_service("ServerStorage").unwrap();
    r.initial(&server, &mut client);
    let holder = server.create_by_name("ObjectValue").unwrap();
    server.set_name(holder, "Holder".into()).unwrap();
    server.set_parent(holder, Some(ws)).unwrap();
    let target = part(&mut server, "Target", ss);
    server
        .set_property_by_name(holder, "Value", Value::Ref(Some(target.to_ref())))
        .unwrap();
    r.sync(&server, &mut client);
    let ch = r.client_id(holder).unwrap();
    assert_eq!(client.property_by_name(ch, "Value"), Some(Value::Ref(None)));

    server.set_parent(target, Some(ws)).unwrap();
    server.set_parent(target, Some(ss)).unwrap();
    r.sync(&server, &mut client);
    assert_eq!(client.property_by_name(ch, "Value"), Some(Value::Ref(None)));

    server.set_parent(target, Some(ws)).unwrap();
    r.sync(&server, &mut client);
    let ct = r.client_id(target).unwrap();
    assert_eq!(
        client.property_by_name(ch, "Value"),
        Some(Value::Ref(Some(ct.to_ref())))
    );
}

/// Destroying the server's replacement target leaves a following holder on
/// the destroyed copy and a local override alone.
#[test]
fn local_reference_edit_survives_destroying_the_server_replacement() {
    let (mut server, mut client, mut r) = setup();
    let ws = server.find_service("Workspace").unwrap();
    r.initial(&server, &mut client);
    let target = part(&mut server, "Target", ws);
    let replacement = part(&mut server, "Replacement", ws);
    let other = part(&mut server, "Other", ws);
    let local = server.create_by_name("ObjectValue").unwrap();
    server.set_name(local, "Local".into()).unwrap();
    server.set_parent(local, Some(ws)).unwrap();
    let follower = server.create_by_name("ObjectValue").unwrap();
    server.set_name(follower, "Follower".into()).unwrap();
    server.set_parent(follower, Some(ws)).unwrap();
    server
        .set_property_by_name(local, "Value", Value::Ref(Some(target.to_ref())))
        .unwrap();
    server
        .set_property_by_name(follower, "Value", Value::Ref(Some(target.to_ref())))
        .unwrap();
    r.sync(&server, &mut client);
    server
        .set_property_by_name(local, "Value", Value::Ref(Some(replacement.to_ref())))
        .unwrap();
    server
        .set_property_by_name(follower, "Value", Value::Ref(Some(replacement.to_ref())))
        .unwrap();
    r.sync(&server, &mut client);
    let cl = r.client_id(local).unwrap();
    let cf = r.client_id(follower).unwrap();
    let co = r.client_id(other).unwrap();
    let cr = r.client_id(replacement).unwrap();
    assert_eq!(
        client.property_by_name(cl, "Value"),
        Some(Value::Ref(Some(cr.to_ref())))
    );
    client
        .set_property_by_name(cl, "Value", Value::Ref(Some(co.to_ref())))
        .unwrap();

    server.destroy(replacement).unwrap();
    r.sync(&server, &mut client);
    assert!(client.is_destroyed(cr));
    assert_eq!(
        client.property_by_name(cl, "Value"),
        Some(Value::Ref(Some(co.to_ref())))
    );
    assert_eq!(client.ref_property(cf, "Value"), Some(cr));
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

#[test]
fn local_override_cleared_to_nil_while_target_hidden_stays_nil() {
    let (mut server, mut client, mut r) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let ss = server.find_service("ServerStorage").unwrap();
    r.initial(&server, &mut client);
    let target = part(&mut server, "Target", ws);
    let other = part(&mut server, "Other", ws);
    let holder = server.create_by_name("ObjectValue").unwrap();
    server.set_parent(holder, Some(ws)).unwrap();
    server
        .set_property_by_name(holder, "Value", Value::Ref(Some(target.to_ref())))
        .unwrap();
    r.sync(&server, &mut client);
    let ch = r.client_id(holder).unwrap();
    let co = r.client_id(other).unwrap();
    server.set_parent(target, Some(ss)).unwrap();
    r.sync(&server, &mut client);
    client
        .set_property_by_name(ch, "Value", Value::Ref(Some(co.to_ref())))
        .unwrap();
    client
        .set_property_by_name(ch, "Value", Value::Ref(None))
        .unwrap();
    server.set_parent(target, Some(ws)).unwrap();
    r.sync(&server, &mut client);
    assert_eq!(client.property_by_name(ch, "Value"), Some(Value::Ref(None)));
}

#[test]
fn server_reference_written_to_hidden_target_binds_late_join_and_original() {
    let (mut server, mut client, mut r) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let ss = server.find_service("ServerStorage").unwrap();
    let holder = server.create_by_name("ObjectValue").unwrap();
    server.set_parent(holder, Some(ws)).unwrap();
    let target = part(&mut server, "Target", ss);
    server
        .set_property_by_name(holder, "Value", Value::Ref(Some(target.to_ref())))
        .unwrap();
    r.initial(&server, &mut client);
    let mut late = Dom::new();
    let mut late_r = Replicator::new();
    late_r.initial(&server, &mut late);
    let ch = r.client_id(holder).unwrap();
    let lh = late_r.client_id(holder).unwrap();
    assert_eq!(client.property_by_name(ch, "Value"), Some(Value::Ref(None)));
    assert_eq!(late.property_by_name(lh, "Value"), Some(Value::Ref(None)));
    server.set_parent(target, Some(ws)).unwrap();
    r.sync(&server, &mut client);
    late_r.sync(&server, &mut late);
    let ct = r.client_id(target).unwrap();
    let lt = late_r.client_id(target).unwrap();
    assert_eq!(
        client.property_by_name(ch, "Value"),
        Some(Value::Ref(Some(ct.to_ref())))
    );
    assert_eq!(
        late.property_by_name(lh, "Value"),
        Some(Value::Ref(Some(lt.to_ref())))
    );
}

#[test]
fn camera_subject_and_object_value_retain_a_destroyed_target() {
    let (mut server, mut client, mut r) = setup();
    let ws = server.find_service("Workspace").unwrap();
    r.initial(&server, &mut client);
    let old = server.create_by_name("Humanoid").unwrap();
    server.set_name(old, "Old".into()).unwrap();
    server.set_parent(old, Some(ws)).unwrap();
    let new = server.create_by_name("Humanoid").unwrap();
    server.set_name(new, "New".into()).unwrap();
    server.set_parent(new, Some(ws)).unwrap();
    let link = server.create_by_name("ObjectValue").unwrap();
    server.set_parent(link, Some(ws)).unwrap();
    server
        .set_property_by_name(link, "Value", Value::Ref(Some(old.to_ref())))
        .unwrap();
    r.sync(&server, &mut client);
    let cws = client.find_service("Workspace").unwrap();
    let camera = client.create_by_name("Camera").unwrap();
    client.set_parent(camera, Some(cws)).unwrap();
    let cold = r.client_id(old).unwrap();
    let cnew = r.client_id(new).unwrap();
    let clink = r.client_id(link).unwrap();
    client
        .set_property_by_name(camera, "CameraSubject", Value::Ref(Some(cold.to_ref())))
        .unwrap();
    r.sync(&server, &mut client);
    server.destroy(old).unwrap();
    r.sync(&server, &mut client);
    assert!(client.is_destroyed(cold));
    assert!(client.is_a(cold, "Humanoid"));
    assert_eq!(
        client.property_by_name(camera, "CameraSubject"),
        Some(Value::Ref(Some(cold.to_ref())))
    );
    assert_eq!(client.ref_property(clink, "Value"), Some(cold));
    client
        .set_property_by_name(camera, "CameraSubject", Value::Ref(Some(cnew.to_ref())))
        .unwrap();
    r.sync(&server, &mut client);
    assert_eq!(
        client.property_by_name(camera, "CameraSubject"),
        Some(Value::Ref(Some(cnew.to_ref())))
    );
}

fn copies(client: &Dom, name: &str) -> Vec<InstanceId> {
    client
        .descendants(client.root())
        .into_iter()
        .filter(|&id| client.name(id) == name)
        .collect()
}

#[test]
fn regrouping_under_a_new_parent_moves_the_client_copy() {
    let (mut server, mut client, mut r) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let crate_ = part(&mut server, "Crate", ws);
    let lid = part(&mut server, "Lid", crate_);
    let still = part(&mut server, "Still", ws);
    r.initial(&server, &mut client);
    let before = r.client_id(crate_).unwrap();
    let lid_before = r.client_id(lid).unwrap();
    let still_before = r.client_id(still).unwrap();

    let model = server.create_by_name("Model").unwrap();
    server.set_name(model, "Cargo".into()).unwrap();
    server.set_parent(crate_, Some(model)).unwrap();
    let extra = part(&mut server, "Extra", crate_);
    server
        .set_property_by_name(model, "PrimaryPart", Value::Ref(Some(crate_.to_ref())))
        .unwrap();
    server.set_parent(model, Some(ws)).unwrap();
    r.sync(&server, &mut client);

    let cargo = r.client_id(model).unwrap();
    assert_eq!(copies(&client, "Crate"), [before]);
    assert_eq!(copies(&client, "Lid"), [lid_before]);
    assert_eq!(copies(&client, "Extra"), [r.client_id(extra).unwrap()]);
    assert_eq!(client.parent(before), Some(cargo));
    assert_eq!(client.ref_property(cargo, "PrimaryPart"), Some(before));
    assert_eq!(copies(&client, "Still"), [still_before]);

    server.destroy(crate_).unwrap();
    r.sync(&server, &mut client);
    assert!(copies(&client, "Crate").is_empty());
    assert!(client.is_destroyed(before));
    assert_eq!(copies(&client, "Still"), [still_before]);
}

#[test]
fn filling_a_new_parent_after_placing_it_moves_the_client_copy() {
    let (mut server, mut client, mut r) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let crate_ = part(&mut server, "Crate", ws);
    r.initial(&server, &mut client);
    let before = r.client_id(crate_).unwrap();
    let model = server.create_by_name("Model").unwrap();
    server.set_parent(model, Some(ws)).unwrap();
    server.set_parent(crate_, Some(model)).unwrap();
    r.sync(&server, &mut client);
    assert_eq!(copies(&client, "Crate"), [before]);
    assert_eq!(client.parent(before), r.client_id(model));
}

#[test]
fn a_child_arrives_after_the_new_parent_it_was_put_in_and_a_copy_that_moves_on_still_arrives() {
    let (mut server, mut client, mut r) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let ss = server.find_service("ServerStorage").unwrap();
    r.initial(&server, &mut client);
    let start = client.journal().end();
    let model = server.create_by_name("Model").unwrap();
    let ready = part(&mut server, "Ready", model);
    server.set_parent(model, Some(ws)).unwrap();
    let late = part(&mut server, "Late", model);
    let gone = part(&mut server, "Gone", ws);
    server.set_parent(gone, Some(ss)).unwrap();
    r.sync(&server, &mut client);
    let moves: Vec<(String, usize, bool)> = client
        .journal()
        .since(start)
        .iter()
        .filter_map(|change| match change {
            Change::Reparented {
                id,
                subtree,
                new_ancestors,
                ..
            } => Some((
                client.name(*id).to_owned(),
                subtree.len(),
                new_ancestors.last() == Some(&client.root()),
            )),
            _ => None,
        })
        .filter(|(name, ..)| name != "Ready")
        .collect();
    let moved = |name: &str, size, shown| (name.to_owned(), size, shown);
    assert_eq!(
        moves,
        [
            moved("Model", 2, true),
            moved("Late", 1, true),
            moved("Gone", 1, true),
            moved("Gone", 1, false),
        ]
    );
    for child in [ready, late] {
        assert_eq!(
            client.parent(r.client_id(child).unwrap()),
            r.client_id(model)
        );
    }
}

#[test]
fn regrouping_out_of_a_destroyed_parent_keeps_the_copy_and_its_references() {
    let (mut server, mut client, mut r) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let old = server.create_by_name("Folder").unwrap();
    server.set_parent(old, Some(ws)).unwrap();
    let kept = part(&mut server, "Kept", old);
    let lost = part(&mut server, "Lost", old);
    let mut link = |name: &str, target: InstanceId| {
        let v = server.create_by_name("ObjectValue").unwrap();
        server.set_name(v, name.into()).unwrap();
        server.set_parent(v, Some(ws)).unwrap();
        server
            .set_property_by_name(v, "Value", Value::Ref(Some(target.to_ref())))
            .unwrap();
        v
    };
    let to_kept = link("ToKept", kept);
    let to_lost = link("ToLost", lost);
    r.initial(&server, &mut client);
    let before = r.client_id(kept).unwrap();
    let lost_before = r.client_id(lost).unwrap();

    let new = server.create_by_name("Folder").unwrap();
    server.set_parent(kept, Some(new)).unwrap();
    server.destroy(old).unwrap();
    server.set_parent(new, Some(ws)).unwrap();
    r.sync(&server, &mut client);

    assert_eq!(copies(&client, "Kept"), [before]);
    assert_eq!(client.parent(before), r.client_id(new));
    assert!(copies(&client, "Lost").is_empty());
    let value = |v| client.ref_property(r.client_id(v).unwrap(), "Value");
    assert_eq!(value(to_kept), Some(before));
    assert_eq!(value(to_lost), Some(lost_before));
}

#[test]
fn regrouping_does_not_revive_a_copy_the_client_destroyed() {
    let (mut server, mut client, mut r) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let gone = part(&mut server, "Gone", ws);
    let kept = part(&mut server, "Kept", ws);
    r.initial(&server, &mut client);
    client.destroy(r.client_id(gone).unwrap()).unwrap();

    let model = server.create_by_name("Model").unwrap();
    server.set_parent(gone, Some(model)).unwrap();
    server.set_parent(kept, Some(model)).unwrap();
    server.set_parent(model, Some(ws)).unwrap();
    r.sync(&server, &mut client);
    assert!(copies(&client, "Gone").is_empty());
    assert_eq!(copies(&client, "Kept"), [r.client_id(kept).unwrap()]);
}

fn crossings(client: &Dom, since: u64, id: InstanceId) -> (usize, Vec<bool>) {
    let mut moved = 0;
    let mut tagged = Vec::new();
    for change in client.journal().since(since) {
        match change {
            Change::Reparented { subtree, .. } if subtree.contains(&id) => moved += 1,
            Change::TagPresence {
                id: on, present, ..
            } if *on == id => tagged.push(*present),
            _ => {}
        }
    }
    (moved, tagged)
}

struct Cargo {
    server: Dom,
    client: Dom,
    r: Replicator,
    ws: InstanceId,
    crate_: InstanceId,
    lid: InstanceId,
    start: u64,
}

fn cargo() -> Cargo {
    let (mut server, mut client, mut r) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let crate_ = part(&mut server, "Crate", ws);
    let lid = part(&mut server, "Lid", crate_);
    for id in [crate_, lid] {
        server.add_tag(id, "Cargo").unwrap();
        server
            .set_attribute(id, "Weight", Some(Value::Float64(2.0)))
            .unwrap();
        server
            .set_property_by_name(id, "Transparency", Value::Float32(0.25))
            .unwrap();
    }
    r.initial(&server, &mut client);
    for id in [crate_, lid] {
        let c = r.client_id(id).unwrap();
        for (name, value) in [("Kept", 1.0), ("Weight", 9.0)] {
            client
                .set_attribute(c, name, Some(Value::Float64(value)))
                .unwrap();
        }
        client
            .set_property_by_name(c, "Transparency", Value::Float32(0.5))
            .unwrap();
        client.remove_tag(c, "Cargo").unwrap();
        client.add_tag(c, "Mine").unwrap();
    }
    let mine = client.create_by_name("BodyPosition").unwrap();
    let copy = r.client_id(crate_).unwrap();
    client.set_parent(mine, Some(copy)).unwrap();
    let start = client.journal().end();
    Cargo {
        server,
        client,
        r,
        ws,
        crate_,
        lid,
        start,
    }
}

impl Cargo {
    fn sync(&mut self) {
        self.r.sync(&self.server, &mut self.client);
    }

    fn group(&mut self, parent: Option<InstanceId>) -> InstanceId {
        let model = self.server.create_by_name("Model").unwrap();
        self.server.set_parent(model, parent).unwrap();
        model
    }

    fn local_state(&self, id: InstanceId) -> (Option<Value>, Option<Value>, Option<Value>, bool) {
        let c = self.r.client_id(id).unwrap();
        (
            self.client.attribute(c, "Kept").cloned(),
            self.client.attribute(c, "Weight").cloned(),
            self.client.property_by_name(c, "Transparency"),
            self.client.has_tag(c, "Mine"),
        )
    }
}

const SERVER_STATE: (Option<Value>, Option<Value>, Option<Value>, bool) = (
    None,
    Some(Value::Float64(2.0)),
    Some(Value::Float32(0.25)),
    false,
);

const LOCAL_STATE: (Option<Value>, Option<Value>, Option<Value>, bool) = (
    Some(Value::Float64(1.0)),
    Some(Value::Float64(9.0)),
    Some(Value::Float32(0.5)),
    true,
);

#[test]
fn a_copy_that_leaves_and_returns_in_one_frame_is_sent_again() {
    let mut c = cargo();
    let copies = [c.crate_, c.lid].map(|id| c.r.client_id(id).unwrap());
    let model = c.group(None);
    c.server.set_parent(c.crate_, Some(model)).unwrap();
    c.server.set_parent(model, Some(c.ws)).unwrap();
    c.sync();
    assert_eq!(c.client.parent(copies[0]), c.r.client_id(model));
    for (id, copy) in [c.crate_, c.lid].into_iter().zip(copies) {
        assert_eq!(c.r.client_id(id), Some(copy));
        assert_eq!(c.local_state(id), SERVER_STATE);
        assert_eq!(crossings(&c.client, c.start, copy), (2, vec![false, true]));
    }
    let mine = |d: &InstanceId| c.client.class_name(*d) == "BodyPosition";
    assert_eq!(
        c.client
            .children(copies[0])
            .iter()
            .filter(|d| mine(d))
            .count(),
        1
    );
}

#[test]
fn a_copy_regrouped_in_sight_keeps_its_local_state() {
    let mut c = cargo();
    let copy = c.r.client_id(c.crate_).unwrap();
    let model = c.group(Some(c.ws));
    c.server.set_parent(c.crate_, Some(model)).unwrap();
    c.sync();
    assert_eq!(c.client.parent(copy), c.r.client_id(model));
    assert_eq!(c.local_state(c.crate_), LOCAL_STATE);
    assert_eq!(c.local_state(c.lid), LOCAL_STATE);
    assert_eq!(crossings(&c.client, c.start, copy), (1, vec![]));
}

#[test]
fn a_copy_crosses_once_for_each_time_the_server_moved_it_out_and_back() {
    let mut c = cargo();
    let copy = c.r.client_id(c.crate_).unwrap();
    let storage = c.server.find_service("ServerStorage").unwrap();
    for out in [None, Some(storage)] {
        c.server.set_parent(c.crate_, out).unwrap();
        c.server.set_parent(c.crate_, Some(c.ws)).unwrap();
    }
    let extra = part(&mut c.server, "Extra", c.crate_);
    c.sync();
    assert_eq!(c.r.client_id(c.crate_), Some(copy));
    assert_eq!(crossings(&c.client, c.start, copy).0, 4);
    assert_eq!(c.client.parent(c.r.client_id(extra).unwrap()), Some(copy));
    assert_eq!(c.local_state(c.lid), SERVER_STATE);
}

#[test]
fn what_changes_under_a_copy_while_it_is_out_returns_with_it() {
    let mut c = cargo();
    let [copy, lid] = [c.crate_, c.lid].map(|id| c.r.client_id(id).unwrap());
    let other = part(&mut c.server, "Other", c.ws);
    let gone = part(&mut c.server, "Gone", c.crate_);
    c.sync();
    let other_copy = c.r.client_id(other).unwrap();
    let gone_copy = c.r.client_id(gone).unwrap();
    c.server.set_parent(c.crate_, None).unwrap();
    let new = part(&mut c.server, "New", c.crate_);
    c.server.set_parent(other, Some(c.crate_)).unwrap();
    c.server.set_parent(c.lid, Some(new)).unwrap();
    c.server.destroy(gone).unwrap();
    c.server.set_parent(c.crate_, Some(c.ws)).unwrap();
    c.sync();
    assert_eq!(c.r.client_id(c.crate_), Some(copy));
    assert_eq!(c.r.client_id(other), Some(other_copy));
    assert_eq!(c.r.client_id(c.lid), Some(lid));
    let new = c.r.client_id(new).unwrap();
    assert_eq!(c.client.parent(new), Some(copy));
    assert_eq!(c.client.parent(other_copy), Some(copy));
    assert_eq!(c.client.parent(lid), Some(new));
    assert_eq!(c.local_state(c.lid), SERVER_STATE);
    assert!(c.client.is_destroyed(gone_copy));
}

#[test]
fn a_copy_taken_out_of_a_model_that_stays_hidden_is_kept() {
    let mut c = cargo();
    let model = c.group(Some(c.ws));
    c.server.set_parent(c.crate_, Some(model)).unwrap();
    c.sync();
    let [copy, lid, shell] = [c.crate_, c.lid, model].map(|id| c.r.client_id(id).unwrap());
    let start = c.client.journal().end();
    c.server.set_parent(model, None).unwrap();
    c.server.set_parent(c.crate_, Some(c.ws)).unwrap();
    c.sync();
    assert_eq!(c.client.parent(shell), None);
    assert_eq!(c.r.client_id(c.crate_), Some(copy));
    assert_eq!(c.client.parent(lid), Some(copy));
    assert_eq!(crossings(&c.client, start, copy).0, 2);
    assert_eq!(c.local_state(c.crate_), SERVER_STATE);
}

#[test]
fn a_destroyed_target_stays_referenced_only_where_it_was_seen() {
    let (mut server, mut client, mut r) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let target = part(&mut server, "Target", ws);
    let link = server.create_by_name("ObjectValue").unwrap();
    server.set_parent(link, Some(ws)).unwrap();
    server
        .set_property_by_name(link, "Value", Value::Ref(Some(target.to_ref())))
        .unwrap();
    r.initial(&server, &mut client);
    let copy = r.client_id(target).unwrap();
    let holder = r.client_id(link).unwrap();
    let start = client.journal().end();
    server.destroy(target).unwrap();
    r.sync(&server, &mut client);
    assert!(client.is_destroyed(copy));
    assert_eq!(client.ref_property(holder, "Value"), Some(copy));
    assert!(
        !(client.journal().since(start).iter())
            .any(|c| matches!(c, Change::Property { id, .. } if *id == holder))
    );

    let (mut late, mut late_r) = (Dom::new(), Replicator::new());
    late_r.initial(&server, &mut late);
    let late_holder = late_r.client_id(link).unwrap();
    assert_eq!(late.ref_property(late_holder, "Value"), None);

    server
        .set_property_by_name(link, "Value", Value::Ref(None))
        .unwrap();
    r.sync(&server, &mut client);
    assert_eq!(client.ref_property(holder, "Value"), None);
}

fn moves(updates: &[Update], id: InstanceId, property: PropertyId) -> usize {
    updates
        .iter()
        .filter(|u| matches!(u, Update::Property { id: i, property: p, .. } if *i == id && *p == property))
        .count()
}

#[test]
fn an_echo_ends_once_the_server_moves_away_from_it() {
    let (mut server, _, _) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let ss = server.find_service("ServerStorage").unwrap();
    let p = part(&mut server, "Crate", ws);
    let cframe = server.property_id(p, "CFrame").unwrap();
    let at = |x: f32| Value::CFrame(rook_types::CFrame::from_position([x, 0.0, 0.0].into()));
    let mut owner = Source::new(None);
    let mut other = Source::new(None);
    owner.snapshot(&server);
    other.snapshot(&server);

    server.set_property(p, cframe, at(5.0)).unwrap();
    owner.echo(p, cframe, at(5.0));
    assert_eq!(moves(&owner.updates(&server), p, cframe), 0);
    assert_eq!(moves(&other.updates(&server), p, cframe), 1);

    server.set_property(p, cframe, at(9.0)).unwrap();
    assert_eq!(moves(&owner.updates(&server), p, cframe), 1);
    server.set_property(p, cframe, at(5.0)).unwrap();
    assert_eq!(moves(&owner.updates(&server), p, cframe), 1);

    owner.echo(p, cframe, at(5.0));
    server.set_parent(p, Some(ss)).unwrap();
    server.set_property(p, cframe, at(9.0)).unwrap();
    owner.updates(&server);
    server.set_parent(p, Some(ws)).unwrap();
    owner.updates(&server);
    server.set_property(p, cframe, at(5.0)).unwrap();
    assert_eq!(moves(&owner.updates(&server), p, cframe), 1);
}

#[test]
fn only_an_offered_instance_that_still_exists_is_adopted() {
    let (mut server, _, _) = setup();
    let mut client = Dom::new();
    let ws = server.find_service("Workspace").unwrap();
    let theirs = part(&mut server, "Grip", ws);
    let local = client.get_service("Workspace").unwrap();
    let adopt = |sink: &mut Sink, client: &mut Dom, grip| {
        let update = Update::Adopt {
            server: theirs,
            client: grip,
        };
        sink.apply(&[update], client);
        sink.client_id(theirs)
    };

    let mut sink = Sink::default();
    let grip = part(&mut client, "Grip", local);
    assert_eq!(adopt(&mut sink, &mut client, grip), None);

    sink.offer(grip);
    sink.forget(grip);
    assert_eq!(adopt(&mut sink, &mut client, grip), None);

    sink.offer(grip);
    client.destroy(grip).unwrap();
    assert_eq!(adopt(&mut sink, &mut client, grip), None);

    let grip = part(&mut client, "Grip", local);
    sink.offer(grip);
    assert_eq!(adopt(&mut sink, &mut client, grip), Some(grip));
}

#[test]
fn a_copy_moved_through_a_detached_parent_after_its_model_arrived_stays_in_the_tree() {
    let mut c = cargo();
    let model = c.group(None);
    let old = part(&mut c.server, "Leg", model);
    let joint = part(&mut c.server, "Joint", old);
    let bolt = part(&mut c.server, "Bolt", joint);
    c.server.set_parent(model, Some(c.ws)).unwrap();
    let new = c.server.create_by_name("Part").unwrap();
    c.server.set_name(new, "Leg".into()).unwrap();
    c.server.set_parent(joint, Some(new)).unwrap();
    c.server.set_parent(new, Some(model)).unwrap();
    c.server
        .set_property_by_name(model, "PrimaryPart", Value::Ref(Some(joint.to_ref())))
        .unwrap();
    c.server.destroy(old).unwrap();
    c.sync();
    let [model, new, joint, bolt] = [model, new, joint, bolt].map(|id| c.r.client_id(id).unwrap());
    assert_eq!(copies(&c.client, "Leg"), [new]);
    assert_eq!(copies(&c.client, "Joint"), [joint]);
    assert_eq!(c.client.parent(new), Some(model));
    assert_eq!(c.client.parent(joint), Some(new));
    assert_eq!(c.client.parent(bolt), Some(joint));
    assert_eq!(c.client.ref_property(model, "PrimaryPart"), Some(joint));
}

#[test]
fn a_returning_copy_leaves_its_unmoved_ancestors_local_state_alone() {
    let mut c = cargo();
    let model = c.group(None);
    let bolt = part(&mut c.server, "Bolt", c.lid);
    let seen = part(&mut c.server, "Seen", c.ws);
    let gone = part(&mut c.server, "Gone", c.crate_);
    c.sync();
    let [copy, lid, bolt_copy, gone_copy] =
        [c.crate_, c.lid, bolt, gone].map(|id| c.r.client_id(id).unwrap());
    c.client.destroy(gone_copy).unwrap();
    let shelf = c.client.find_service("Workspace").unwrap();
    c.client.set_parent(lid, Some(shelf)).unwrap();
    c.server.set_parent(bolt, Some(model)).unwrap();
    c.server.set_parent(c.crate_, Some(seen)).unwrap();
    c.server.set_parent(bolt, Some(c.lid)).unwrap();
    c.sync();
    assert_eq!(c.client.parent(copy), c.r.client_id(seen));
    assert_eq!(c.client.parent(lid), Some(shelf));
    assert_eq!(c.client.parent(bolt_copy), Some(lid));
    assert_eq!(c.local_state(c.crate_), LOCAL_STATE);
    assert_eq!(c.local_state(c.lid), LOCAL_STATE);
    assert!(copies(&c.client, "Gone").is_empty());
}

#[test]
fn sandbox_marks_reach_clients_and_follow_scripts_that_leave() {
    let (mut server, mut client, mut r) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let rs = server.find_service("ReplicatedStorage").unwrap();
    let model = server.create_by_name("Model").unwrap();
    server.set_parent(model, Some(ws)).unwrap();
    server
        .set_property_by_name(model, "Sandboxed", Value::Bool(true))
        .unwrap();
    let script = server.create_by_name("LocalScript").unwrap();
    server.set_parent(script, Some(model)).unwrap();
    r.initial(&server, &mut client);
    let cws = client.find_service("Workspace").unwrap();
    let cmodel = client.find_first_child(cws, "Model", false).unwrap();
    let cscript = client
        .find_first_child(cmodel, "LocalScript", false)
        .unwrap();
    assert_eq!(client.sandbox_grant(cscript), Some(0));

    let copy = server.clone_instance(script).unwrap();
    server.set_parent(copy, Some(rs)).unwrap();
    server.set_parent(script, Some(rs)).unwrap();
    r.sync(&server, &mut client);
    let crs = client.find_service("ReplicatedStorage").unwrap();
    let scripts = client.children(crs).to_vec();
    assert_eq!(scripts.len(), 2);
    for id in scripts {
        assert_eq!(client.bool_property(id, "Sandboxed"), Some(true));
        assert_eq!(client.sandbox_grant(id), Some(0));
    }
}

#[test]
fn a_client_frees_many_copies_in_time_in_a_place_full_of_references() {
    let (mut server, mut client, _) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let target = part(&mut server, "Target", ws);
    let holders = Vec::from_iter((0..40_000).map(|_| {
        let holder = server.create_by_name("ObjectValue").unwrap();
        server
            .set_property_by_name(holder, "Value", Value::Ref(Some(target.to_ref())))
            .unwrap();
        server.set_parent(holder, Some(ws)).unwrap();
        holder
    }));
    let mut sink = Sink::new();
    sink.snapshot(&Source::new(None).snapshot(&server), &mut client);
    let freed = Vec::from_iter(holders[..5_000].iter().map(|&h| sink.client_id(h).unwrap()));

    let started = std::time::Instant::now();
    for id in freed {
        sink.forget(id);
    }
    let took = started.elapsed();
    println!("5,000 copies forgotten in {took:?}");
    assert!(took < std::time::Duration::from_millis(500), "{took:?}");
    assert_eq!(sink.client_id(holders[0]), None);
    assert!(sink.client_id(holders[5_000]).is_some());
}

#[test]
fn a_generated_mesh_is_sent_once_and_released_with_its_last_part() {
    let (mut server, _, _) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let id = server.store_generated_mesh(rook_dom::EditableMesh::new(false));
    let uri = format!("{}{id}", rook_dom::GENERATED_CONTENT_PREFIX);
    let content = Value::Content(rook_types::Content::from_uri(uri));
    let add = |server: &mut Dom| {
        let part = server.create_by_name("MeshPart").unwrap();
        server
            .set_property_by_name(part, "MeshContent", content.clone())
            .unwrap();
        server.set_parent(part, Some(ws)).unwrap();
        part
    };
    let first = add(&mut server);
    let second = add(&mut server);
    let mut source = Source::new(None);
    assert_eq!(source.snapshot(&server).generated.len(), 1);
    let count = |updates: &[Update]| {
        let sent = |u: &&Update| matches!(u, Update::Generated { .. });
        let released = |u: &&Update| matches!(u, Update::ReleaseGenerated(_));
        (
            updates.iter().filter(sent).count(),
            updates.iter().filter(released).count(),
        )
    };
    let third = add(&mut server);
    assert_eq!(count(&source.updates(&server)), (0, 0));
    server.destroy(first).unwrap();
    server.destroy(second).unwrap();
    assert_eq!(count(&source.updates(&server)), (0, 0));
    server.destroy(third).unwrap();
    assert_eq!(count(&source.updates(&server)), (0, 1));
    add(&mut server);
    assert_eq!(count(&source.updates(&server)), (1, 0));
}

#[test]
fn a_pose_is_sent_as_placed_unless_every_write_of_it_was_motion() {
    let (mut server, _, _) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let loose = part(&mut server, "Loose", ws);
    let fixed = part(&mut server, "Fixed", ws);
    server
        .set_property_by_name(fixed, "Anchored", Value::Bool(true))
        .unwrap();
    let mut source = Source::new(None);
    source.snapshot(&server);
    let mut y = 0.0;
    for (id, writes, expected) in [
        (loose, vec![false], true),
        (loose, vec![true], false),
        (loose, vec![true, false], true),
        (loose, vec![false, true], true),
        (fixed, vec![false], false),
    ] {
        for &motion in &writes {
            y += 1.0;
            let start = server.journal().end();
            let at = rook_types::CFrame::from_position([0.0, y, 0.0].into());
            server
                .set_property_by_name(id, "CFrame", Value::CFrame(at))
                .unwrap();
            if motion {
                server.journal_mut().mark_motion(start);
            }
        }
        let placed = source.updates(&server).contains(&Update::Placed(id));
        assert_eq!(placed, expected, "{writes:?}");
    }
}

#[test]
fn an_owner_hears_the_velocity_a_script_writes_to_its_part() {
    let (mut server, _, _) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let storage = server.find_service("ServerStorage").unwrap();
    let owned = part(&mut server, "Owned", ws);
    let other = part(&mut server, "Other", ws);
    let fixed = part(&mut server, "Fixed", ws);
    let hidden = part(&mut server, "Hidden", storage);
    server
        .set_property_by_name(fixed, "Anchored", Value::Bool(true))
        .unwrap();
    let mut source = Source::new(None);
    source.snapshot(&server);
    let mut set = [owned, fixed, hidden];
    set.sort_unstable();
    source.set_owned(&set, None);
    let mut x = 0.0;
    for (id, name, motion, expected) in [
        (owned, "AssemblyLinearVelocity", false, true),
        (owned, "AssemblyLinearVelocity", true, false),
        (owned, "AssemblyAngularVelocity", false, false),
        (other, "AssemblyLinearVelocity", false, false),
        (hidden, "AssemblyLinearVelocity", false, false),
    ] {
        x += 1.0;
        let start = server.journal().end();
        server
            .set_property_by_name(
                id,
                name,
                Value::Vector3(rook_types::Vector3::new(x, 0.0, 0.0)),
            )
            .unwrap();
        if motion {
            server.journal_mut().mark_motion(start);
        }
        let sent = !source.updates(&server).is_empty();
        assert_eq!(sent, expected, "{id:?} {name} motion {motion}");
    }
    server
        .set_property_by_name(
            fixed,
            "AssemblyLinearVelocity",
            Value::Vector3(rook_types::Vector3::new(9.0, 0.0, 0.0)),
        )
        .unwrap();
    assert_eq!(source.updates(&server).len(), 1);
}

#[test]
fn a_part_destroyed_out_of_sight_is_not_destroyed_when_its_parent_returns() {
    for later in [false, true] {
        let (mut server, mut client, mut r) = setup();
        let ws = server.find_service("Workspace").unwrap();
        let ss = server.find_service("ServerStorage").unwrap();
        let folder = |server: &mut Dom, name: &str, parent| {
            let made = server.create_by_name("Folder").unwrap();
            server.set_name(made, name.into()).unwrap();
            server.set_parent(made, Some(parent)).unwrap();
            made
        };
        let holder = folder(&mut server, "Holder", ws);
        let gone = folder(&mut server, "Gone", holder);
        let grand = folder(&mut server, "Grand", gone);
        let link = server.create_by_name("ObjectValue").unwrap();
        server.set_parent(link, Some(ws)).unwrap();
        server
            .set_property_by_name(link, "Value", Value::Ref(Some(gone.to_ref())))
            .unwrap();
        r.initial(&server, &mut client);
        let [cholder, cgone, cgrand, clink] =
            [holder, gone, grand, link].map(|id| r.client_id(id).unwrap());
        let mine = client.create_by_name("Folder").unwrap();
        client.set_parent(mine, Some(cgone)).unwrap();

        server.set_parent(holder, Some(ss)).unwrap();
        r.sync(&server, &mut client);
        server.set_parent(grand, Some(holder)).unwrap();
        server.destroy(gone).unwrap();
        if later {
            r.sync(&server, &mut client);
        }
        server.set_parent(holder, Some(ws)).unwrap();
        r.sync(&server, &mut client);

        assert!(!client.is_destroyed(cgone), "later={later}");
        assert_eq!(client.parent(cgone), None);
        assert_eq!(client.parent(mine), Some(cgone));
        assert_eq!(client.ref_property(clink, "Value"), Some(cgone));
        assert_eq!(r.client_id(grand), Some(cgrand), "later={later}");
        assert!(!client.is_destroyed(cgrand));
        assert_eq!(client.parent(cgrand), Some(cholder));
        let cws = client.find_service("Workspace").unwrap();
        client.set_parent(cgone, Some(cws)).unwrap();

        let shown = folder(&mut server, "Shown", holder);
        r.sync(&server, &mut client);
        let cshown = r.client_id(shown).unwrap();
        server.destroy(shown).unwrap();
        r.sync(&server, &mut client);
        assert!(client.is_destroyed(cshown), "a visible destroy");
    }
}

#[test]
fn a_returning_object_value_refers_to_the_copy_the_client_already_has() {
    let (mut server, mut client, mut r) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let ss = server.find_service("ServerStorage").unwrap();
    let make = |server: &mut Dom, class: &str, name: &str, parent| {
        let made = server.create_by_name(class).unwrap();
        server.set_name(made, name.into()).unwrap();
        server.set_parent(made, Some(parent)).unwrap();
        made
    };
    let refer = |dom: &mut Dom, holding, to: Option<InstanceId>| {
        dom.set_property_by_name(holding, "Value", Value::Ref(to.map(InstanceId::to_ref)))
            .unwrap();
    };
    let holder = make(&mut server, "Folder", "Holder", ws);
    let gone = make(&mut server, "Folder", "Gone", holder);
    let stays = make(&mut server, "Folder", "Stays", ws);
    let other = make(&mut server, "Folder", "Other", ws);
    let elsewhere = make(&mut server, "Folder", "Elsewhere", ws);
    let early = make(&mut server, "Folder", "Early", ws);
    let secret = make(&mut server, "Folder", "Secret", ss);
    let rows = [
        "Unchanged",
        "Cleared",
        "ToVisible",
        "ToNeverSeen",
        "ToOtherHidden",
        "StaysHidden",
        "DestroyedVisible",
        "ClientCleared",
        "ClientChanged",
    ];
    let values = rows.map(|name| {
        let holding = make(&mut server, "ObjectValue", name, holder);
        let first = match name {
            "StaysHidden" => stays,
            "DestroyedVisible" => early,
            _ => gone,
        };
        refer(&mut server, holding, Some(first));
        holding
    });
    r.initial(&server, &mut client);
    let copies = values.map(|id| r.client_id(id).unwrap());
    let [cgone, cstays, cother, celsewhere, cearly] =
        [gone, stays, other, elsewhere, early].map(|id| r.client_id(id).unwrap());

    server.destroy(early).unwrap();
    r.sync(&server, &mut client);
    for id in [holder, stays, elsewhere] {
        server.set_parent(id, Some(ss)).unwrap();
    }
    r.sync(&server, &mut client);
    refer(&mut client, copies[7], None);
    refer(&mut client, copies[8], Some(cother));
    server.destroy(gone).unwrap();
    refer(&mut server, values[1], None);
    refer(&mut server, values[2], Some(other));
    refer(&mut server, values[3], Some(secret));
    refer(&mut server, values[4], Some(elsewhere));
    r.sync(&server, &mut client);
    server.set_parent(holder, Some(ws)).unwrap();
    r.sync(&server, &mut client);

    let expected = [
        Some(cgone),
        None,
        Some(cother),
        Some(cgone),
        Some(celsewhere),
        Some(cstays),
        Some(cearly),
        Some(cgone),
        Some(cgone),
    ];
    for ((name, copy), wanted) in rows.into_iter().zip(copies).zip(expected) {
        assert_eq!(client.ref_property(copy, "Value"), wanted, "{name}");
    }

    let mut late = Replicator::new();
    let mut newcomer = Dom::new();
    late.initial(&server, &mut newcomer);
    for (name, value) in rows.into_iter().zip(values) {
        if ["Unchanged", "ToNeverSeen", "StaysHidden"].contains(&name) {
            let copy = late.client_id(value).unwrap();
            assert_eq!(newcomer.ref_property(copy, "Value"), None, "{name}");
        }
    }

    server.set_parent(secret, Some(ws)).unwrap();
    r.sync(&server, &mut client);
    assert_eq!(
        client.ref_property(copies[3], "Value"),
        r.client_id(secret),
        "a target that arrives"
    );
    assert!(r.client_id(secret).is_some());
}

#[test]
fn a_late_target_replaces_only_what_the_return_left() {
    type Write = fn(&mut Dom, InstanceId, InstanceId);
    let cases: [(&str, Write, Option<&str>); 4] = [
        ("untouched", |_, _, _| {}, Some("Secret")),
        (
            "another part",
            |client, link, part| {
                let value = Value::Ref(Some(part.to_ref()));
                client.set_property_by_name(link, "Value", value).unwrap();
            },
            Some("Other"),
        ),
        (
            "nil",
            |client, link, _| {
                let value = Value::Ref(None);
                client.set_property_by_name(link, "Value", value).unwrap();
            },
            None,
        ),
        (
            "a write the journal missed",
            |client, link, part| {
                let property = client.property_id(link, "Value").unwrap();
                client.load_property(link, property, Value::Ref(Some(part.to_ref())));
            },
            Some("Other"),
        ),
    ];
    for (case, write, expected) in cases {
        let (mut server, mut client, mut r) = setup();
        let ws = server.find_service("Workspace").unwrap();
        let ss = server.find_service("ServerStorage").unwrap();
        let [holder, gone, other, secret] = [
            ("Folder", "Holder", ws),
            ("Part", "Gone", ws),
            ("Part", "Other", ws),
            ("Part", "Secret", ss),
        ]
        .map(|(class, name, parent)| {
            let made = server.create_by_name(class).unwrap();
            server.set_name(made, name.into()).unwrap();
            server.set_parent(made, Some(parent)).unwrap();
            made
        });
        let link = server.create_by_name("ObjectValue").unwrap();
        server.set_parent(link, Some(holder)).unwrap();
        let refer = |server: &mut Dom, to: InstanceId| {
            let value = Value::Ref(Some(to.to_ref()));
            server.set_property_by_name(link, "Value", value).unwrap();
        };
        refer(&mut server, gone);
        r.initial(&server, &mut client);
        let [copy, part] = [link, other].map(|id| r.client_id(id).unwrap());

        server.set_parent(holder, Some(ss)).unwrap();
        r.sync(&server, &mut client);
        refer(&mut server, secret);
        server.set_parent(holder, Some(ws)).unwrap();
        r.sync(&server, &mut client);
        write(&mut client, copy, part);
        server.set_parent(secret, Some(ws)).unwrap();
        r.sync(&server, &mut client);

        let held = client.ref_property(copy, "Value");
        assert_eq!(held.map(|id| client.name(id)), expected, "{case}");
    }
}

#[test]
fn a_destroy_after_a_copy_returns_to_sight_destroys_it_and_keeps_local_children() {
    for later in [false, true] {
        let (mut server, mut client, mut r) = setup();
        let ws = server.find_service("Workspace").unwrap();
        let ss = server.find_service("ServerStorage").unwrap();
        let make = |server: &mut Dom, class: &str, name: &str, parent| {
            let made = server.create_by_name(class).unwrap();
            server.set_name(made, name.into()).unwrap();
            server.set_parent(made, Some(parent)).unwrap();
            made
        };
        let holder = make(&mut server, "Folder", "Holder", ws);
        let gone = make(&mut server, "Part", "Gone", holder);
        let grand = make(&mut server, "Folder", "Grand", gone);
        let link = make(&mut server, "ObjectValue", "Link", holder);
        let value = Value::Ref(Some(gone.to_ref()));
        server.set_property_by_name(link, "Value", value).unwrap();
        r.initial(&server, &mut client);
        let [cholder, cgone, cgrand, clink] =
            [holder, gone, grand, link].map(|id| r.client_id(id).unwrap());
        let mine = client.create_by_name("Folder").unwrap();
        client.set_parent(mine, Some(cgone)).unwrap();
        client
            .set_attribute(cgone, "Mine", Some(Value::Bool(true)))
            .unwrap();

        server.set_parent(holder, Some(ss)).unwrap();
        r.sync(&server, &mut client);
        server.set_parent(holder, Some(ws)).unwrap();
        if later {
            r.sync(&server, &mut client);
        }
        server.set_parent(grand, Some(holder)).unwrap();
        server.destroy(gone).unwrap();
        r.sync(&server, &mut client);

        assert!(client.is_destroyed(cgone), "later {later}");
        assert_eq!(client.parent(cgone), None, "later {later}");
        assert_eq!(client.parent(mine), Some(cgone), "later {later}");
        assert!(!client.is_destroyed(mine), "later {later}");
        assert_eq!(client.parent(cgrand), Some(cholder), "later {later}");
        assert_eq!(client.ref_property(clink, "Value"), Some(cgone));
        assert_eq!(client.attribute(cgone, "Mine"), None, "later {later}");
    }
}

#[test]
fn what_the_server_writes_after_a_destroy_never_reaches_the_client() {
    for cut_before_the_writes in [false, true] {
        let (mut server, mut client, _) = setup();
        let (mut source, mut sink) = (Source::default(), Sink::new());
        let ws = server.find_service("Workspace").unwrap();
        let ss = server.find_service("ServerStorage").unwrap();
        let holder = server.create_by_name("Folder").unwrap();
        server.set_parent(holder, Some(ws)).unwrap();
        let gone = server.create_by_name("Part").unwrap();
        server.set_name(gone, "Gone".into()).unwrap();
        server.set_parent(gone, Some(holder)).unwrap();
        sink.snapshot(&source.snapshot(&server), &mut client);
        let cgone = sink.client_id(gone).unwrap();
        server.set_parent(holder, Some(ss)).unwrap();
        sink.apply(&source.updates(&server), &mut client);

        server.set_parent(holder, Some(ws)).unwrap();
        server.destroy(gone).unwrap();
        let cut = server.journal().end();
        server.set_name(gone, "Secret".into()).unwrap();
        server
            .set_attribute(gone, "Secret", Some(Value::Bool(true)))
            .unwrap();
        server.add_tag(gone, "Secret").unwrap();
        let end = if cut_before_the_writes {
            cut
        } else {
            server.journal().end()
        };
        sink.apply(&source.updates_until(&server, end), &mut client);

        assert_eq!(client.name(cgone), "Gone");
        assert_eq!(client.attribute(cgone, "Secret"), None);
        assert!(!client.has_tag(cgone, "Secret"));
    }
}

fn collect(client: &mut Dom, held: &[InstanceId]) -> Vec<InstanceId> {
    client.announce_collectable(|id| held.contains(&id));
    client.free_collected(|id| held.contains(&id))
}

#[test]
fn local_children_of_a_destroyed_copy_are_kept_while_held_and_then_freed() {
    let (mut server, mut client, mut r) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let target = server.create_by_name("Folder").unwrap();
    server.set_parent(target, Some(ws)).unwrap();
    let child = server.create_by_name("Folder").unwrap();
    server.set_parent(child, Some(target)).unwrap();
    r.initial(&server, &mut client);
    client.journal_mut().set_enabled(true);
    let [ctarget, cchild] = [target, child].map(|id| r.client_id(id).unwrap());
    let [mine, deep, late] = [(); 3].map(|()| client.create_by_name("Folder").unwrap());
    client.set_parent(mine, Some(ctarget)).unwrap();
    client.set_parent(deep, Some(cchild)).unwrap();

    server.destroy(target).unwrap();
    r.sync(&server, &mut client);
    client.set_parent(late, Some(cchild)).unwrap();
    r.sync(&server, &mut client);
    assert_eq!(client.parent(mine), Some(ctarget));
    assert_eq!(client.parent(deep), Some(cchild));
    assert_eq!(client.parent(cchild), None);
    assert!(!client.is_destroyed(mine) && !client.is_destroyed(deep));

    let freed = collect(&mut client, &[deep]);
    assert!(freed.contains(&ctarget) && freed.contains(&mine));
    assert!(![cchild, deep, late].iter().any(|id| freed.contains(id)));
    let freed = collect(&mut client, &[]);
    assert!([cchild, deep, late].iter().all(|id| freed.contains(id)));
}

#[test]
fn a_copy_returning_to_sight_keeps_local_children_first_across_two_returns() {
    let (mut server, mut client, mut r) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let ss = server.find_service("ServerStorage").unwrap();
    let make = |dom: &mut Dom, name: &str, parent| {
        let made = dom.create_by_name("Folder").unwrap();
        dom.set_name(made, name.into()).unwrap();
        dom.set_parent(made, Some(parent)).unwrap();
        made
    };
    let holder = make(&mut server, "Holder", ws);
    let branch = make(&mut server, "Branch", holder);
    make(&mut server, "Leaf", branch);
    make(&mut server, "Moved", holder);
    r.initial(&server, &mut client);
    let [cholder, cbranch] = [holder, branch].map(|id| r.client_id(id).unwrap());
    make(&mut client, "Local", cbranch);
    make(&mut client, "First", cholder);
    let names = |client: &Dom, id| -> Vec<String> {
        (client.children(id).iter())
            .map(|&child| client.name(child).to_string())
            .collect()
    };

    for (late, expected) in [
        ("Second", &["First", "Second", "Branch", "Moved"][..]),
        ("Third", &["First", "Second", "Third", "Branch", "Moved"]),
    ] {
        server.set_parent(holder, Some(ss)).unwrap();
        r.sync(&server, &mut client);
        make(&mut client, late, cholder);
        let mut members = client.descendants(cholder);
        let mark = client.journal().end();
        server.set_parent(holder, Some(ws)).unwrap();
        r.sync(&server, &mut client);

        assert_eq!(names(&client, cholder), expected);
        assert_eq!(names(&client, cbranch), ["Local", "Leaf"]);
        let returned = client.descendants(cholder);
        let announced: Vec<Vec<InstanceId>> = (client.journal().since(mark).iter())
            .filter_map(|change| match change {
                Change::Reparented { subtree, .. } => Some(subtree.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(announced, [[&[cholder][..], &returned].concat()]);
        let mut returned = returned;
        members.sort_unstable();
        returned.sort_unstable();
        assert_eq!(returned, members);
    }
}

fn vertices(count: usize) -> rook_dom::EditableMesh {
    let mut mesh = rook_dom::EditableMesh::new(false);
    for _ in 0..count {
        mesh.add_vertex(Default::default()).unwrap();
    }
    mesh
}

fn size(dom: &Dom, mesh: u64) -> Option<usize> {
    Some(dom.generated_mesh(mesh)?.vertex_ids().count())
}

fn content(mesh: u64) -> Value {
    let uri = format!("{}{mesh}", rook_dom::GENERATED_CONTENT_PREFIX);
    Value::Content(rook_types::Content::from_uri(uri))
}

fn mesh_part(dom: &mut Dom, mesh: u64) -> InstanceId {
    let workspace = dom.get_service("Workspace").unwrap();
    let part = dom.create_by_name("MeshPart").unwrap();
    let key = dom.mesh_content_key().unwrap();
    dom.set_property(part, key, content(mesh)).unwrap();
    dom.set_parent(part, Some(workspace)).unwrap();
    part
}

fn drawn(dom: &Dom, part: InstanceId) -> u64 {
    let key = dom.mesh_content_key().unwrap();
    let Some(Value::Content(content)) = dom.property(part, key) else {
        panic!("no mesh");
    };
    rook_dom::generated_content_id(content.as_uri().unwrap()).unwrap()
}

fn renumber_value(value: &mut Value, numbers: &[(u64, u64)]) {
    if let Some(&(_, to)) = numbers.iter().find(|(from, _)| *value == content(*from)) {
        *value = content(to);
    }
}

fn renumber_node(node: &mut Node, numbers: &[(u64, u64)]) {
    for (_, value) in &mut node.properties {
        renumber_value(value, numbers);
    }
    for child in &mut node.children {
        renumber_node(child, numbers);
    }
}

fn numbered_snapshot(server: &Dom, source: &mut Source, numbers: &[(u64, u64)]) -> Snapshot {
    let mut snapshot = source.snapshot(server);
    for (_, service) in &mut snapshot.services {
        renumber_node(service, numbers);
    }
    for (id, _) in &mut snapshot.generated {
        if let Some(&(_, to)) = numbers.iter().find(|(from, _)| from == id) {
            *id = to;
        }
    }
    snapshot
}

fn renumber_updates(updates: &mut [Update], numbers: &[(u64, u64)]) {
    let number = |id: &mut u64| {
        if let Some(&(_, to)) = numbers.iter().find(|(from, _)| from == id) {
            *id = to;
        }
    };
    for update in updates {
        match update {
            Update::Generated { id, .. } | Update::ReleaseGenerated(id) => number(id),
            Update::Property { value, .. } => renumber_value(value, numbers),
            _ => {}
        }
    }
}

#[test]
fn a_server_mesh_numbered_like_a_client_mesh_leaves_both_in_place() {
    let (mut server, _, _) = setup();
    let first = server.store_generated_mesh(vertices(3));
    let part = mesh_part(&mut server, first);
    let mut client = Dom::new();
    let own = client.store_generated_mesh(vertices(4));
    let own_part = mesh_part(&mut client, own);

    let mut source = Source::new(None);
    let mut sink = Sink::new();
    let snapshot = numbered_snapshot(&server, &mut source, &[(first, own)]);
    sink.snapshot(&snapshot, &mut client);
    let copy = sink.client_id(part).unwrap();
    let kept = drawn(&client, copy);
    assert_eq!(drawn(&client, own_part), own);
    assert_eq!(
        [size(&client, own), size(&client, kept)],
        [Some(4), Some(3)]
    );

    let second = server.store_generated_mesh(vertices(5));
    let key = server.mesh_content_key().unwrap();
    server.set_property(part, key, content(second)).unwrap();
    let other = client.store_generated_mesh(vertices(6));
    let other_part = mesh_part(&mut client, other);
    let numbers = [(first, own), (second, other)];
    let mut updates = source.updates(&server);
    renumber_updates(&mut updates, &numbers);
    sink.apply(&updates, &mut client);
    let next = drawn(&client, copy);
    assert_eq!(drawn(&client, other_part), other);
    assert_eq!(
        [size(&client, other), size(&client, next)],
        [Some(6), Some(5)]
    );
    assert_eq!([size(&client, own), size(&client, kept)], [Some(4), None]);

    let mut rejoined = Dom::new();
    let theirs = rejoined.store_generated_mesh(vertices(7));
    let theirs_part = mesh_part(&mut rejoined, theirs);
    let mut again = Sink::new();
    let snapshot = numbered_snapshot(&server, &mut Source::new(None), &[(second, theirs)]);
    again.snapshot(&snapshot, &mut rejoined);
    let returned = drawn(&rejoined, again.client_id(part).unwrap());
    assert_eq!(drawn(&rejoined, theirs_part), theirs);
    assert_eq!(
        [size(&rejoined, theirs), size(&rejoined, returned)],
        [Some(7), Some(5)]
    );

    server
        .set_property(part, key, Value::Content(rook_types::Content::none()))
        .unwrap();
    let mut updates = source.updates(&server);
    renumber_updates(&mut updates, &numbers);
    sink.apply(&updates, &mut client);
    assert_eq!([size(&client, other), size(&client, next)], [Some(6), None]);
}

#[test]
fn a_client_mesh_made_later_does_not_take_a_server_meshs_number() {
    let (mut server, mut client, _) = setup();
    let made = server.store_generated_mesh(vertices(3));
    let part = mesh_part(&mut server, made);
    let ahead = made + 1000;
    let mut sink = Sink::new();
    let snapshot = numbered_snapshot(&server, &mut Source::new(None), &[(made, ahead)]);
    sink.snapshot(&snapshot, &mut client);
    let first = client.store_generated_mesh(vertices(4));
    assert!(first < ahead);
    while client.store_generated_mesh(vertices(4)) < ahead {}
    assert_eq!(drawn(&client, sink.client_id(part).unwrap()), ahead);
    assert_eq!(size(&client, ahead), Some(3));
}

#[test]
fn an_owner_is_not_sent_the_motion_of_what_it_simulates() {
    let (mut server, _, _) = setup();
    let ws = server.find_service("Workspace").unwrap();
    let character = server.create_by_name("Model").unwrap();
    server.set_parent(character, Some(ws)).unwrap();
    let limb = part(&mut server, "Limb", character);
    let owned = part(&mut server, "Owned", ws);
    let other = part(&mut server, "Other", ws);
    let mut source = Source::new(None);
    source.snapshot(&server);
    let mut y = 0.0;
    for (id, motion, given, expected) in [
        (limb, true, false, true),
        (limb, true, true, true),
        (limb, true, true, false),
        (owned, true, true, false),
        (other, true, true, true),
        (limb, false, true, true),
        (owned, false, true, true),
        (owned, true, false, true),
        (limb, true, false, true),
    ] {
        if given {
            source.set_owned(&[owned], Some(character));
        } else {
            source.set_owned(&[], None);
        }
        y += 1.0;
        let start = server.journal().end();
        let at = rook_types::CFrame::from_position([0.0, y, 0.0].into());
        server
            .set_property_by_name(id, "CFrame", Value::CFrame(at))
            .unwrap();
        if motion {
            server.journal_mut().mark_motion(start);
        }
        let heard = !source.updates(&server).is_empty();
        assert_eq!(heard, expected, "{} {motion} {given}", server.name(id));
    }
}

#[test]
fn a_streamed_client_holds_what_studio_keeps_around_its_focus() {
    use rook_types::Vector3;
    let (mut server, mut client, _) = setup();
    let ws = server.find_service("Workspace").unwrap();
    server
        .set_property_by_name(ws, "StreamingTargetRadius", Value::Int32(256))
        .unwrap();
    server
        .set_property_by_name(ws, "StreamingEnabled", Value::Bool(true))
        .unwrap();
    server
        .set_property_by_name(ws, "StreamOutBehavior", Value::Enum(2))
        .unwrap();
    let model = |server: &mut Dom, name: &str, mode: u32| {
        let m = server.create_by_name("Model").unwrap();
        server.set_name(m, name.into()).unwrap();
        server
            .set_property_by_name(m, "ModelStreamingMode", Value::Enum(mode))
            .unwrap();
        server.set_parent(m, Some(ws)).unwrap();
        m
    };
    let at = |server: &mut Dom, name: &str, parent: InstanceId, x: f32, anchored: bool| {
        let p = part(server, name, parent);
        let frame = rook_types::CFrame::from_position((x, 0.0, 0.0).into());
        server
            .set_property_by_name(p, "CFrame", Value::CFrame(frame))
            .unwrap();
        server
            .set_property_by_name(p, "Anchored", Value::Bool(anchored))
            .unwrap();
        p
    };
    let near = at(&mut server, "Near", ws, 40.0, true);
    at(&mut server, "Edge", ws, 320.0, true);
    at(&mut server, "Past", ws, 390.0, true);
    at(&mut server, "Far", ws, 900.0, true);
    let parent = at(&mut server, "Parent", ws, 900.0, true);
    at(&mut server, "Child", parent, 40.0, true);
    let holder = at(&mut server, "Holder", ws, 40.0, true);
    at(&mut server, "Left", holder, 900.0, true);
    let atomic = model(&mut server, "Atomic", 1);
    at(&mut server, "A1", atomic, 40.0, true);
    at(&mut server, "A2", atomic, 900.0, true);
    let plain = model(&mut server, "Plain", 0);
    at(&mut server, "P2", plain, 900.0, true);
    let whole = model(&mut server, "Persistent", 2);
    at(&mut server, "K", whole, 900.0, true);
    let (loose, tail) = (
        at(&mut server, "Loose", ws, 40.0, false),
        at(&mut server, "Tail", ws, 900.0, false),
    );
    let (root, hung) = (
        at(&mut server, "Root", ws, 40.0, true),
        at(&mut server, "Hung", ws, 900.0, false),
    );
    for (a, b) in [(loose, tail), (root, hung)] {
        let weld = server.create_by_name("WeldConstraint").unwrap();
        server
            .set_property_by_name(weld, "Part0", Value::Ref(Some(a.to_ref())))
            .unwrap();
        server
            .set_property_by_name(weld, "Part1", Value::Ref(Some(b.to_ref())))
            .unwrap();
        server.set_parent(weld, Some(a)).unwrap();
    }

    let mut index = Index::new(&server);
    let mut source = Source::new(None);
    source.stream(Radii::read(&server).unwrap(), &index);
    let mut sink = Sink::new();
    sink.snapshot(&source.snapshot(&server), &mut client);
    let nobody = rustc_hash::FxHashSet::default();
    let mut step = |server: &Dom, client: &mut Dom, source: &mut Source, x: f32, now: f64| {
        let changes = index.ingest(server);
        source.note(&index, &changes);
        let foci = Foci {
            focus: &[Vector3::new(x, 0.0, 0.0)],
            around: &[],
            persistent: &nobody,
            now,
        };
        let mut joined = |part| match part {
            p if p == loose => vec![loose, tail],
            p if p == tail => vec![loose, tail],
            p if p == root || p == hung => vec![root],
            _ => Vec::new(),
        };
        source.restream(server, &index, &foci, &mut joined);
        sink.apply(&source.updates(server), client);
        let ws = client.find_service("Workspace").unwrap();
        let mut held: Vec<String> = (client.descendants(ws).into_iter())
            .filter(|&id| client.class_name(id) != "WeldConstraint")
            .map(|id| client.name(id).to_owned())
            .collect();
        held.sort();
        (held, sink.client_id(near))
    };

    let (held, first) = step(&server, &mut client, &mut source, 0.0, 0.0);
    assert_eq!(
        held,
        [
            "A1",
            "A2",
            "Atomic",
            "Child",
            "Edge",
            "Holder",
            "K",
            "Loose",
            "Near",
            "Parent",
            "Persistent",
            "Plain",
            "Root",
            "Tail"
        ]
    );
    let (held, _) = step(&server, &mut client, &mut source, 900.0, 1.0);
    assert!(held.contains(&"Near".to_owned()), "{held:?}");
    let (held, _) = step(&server, &mut client, &mut source, 900.0, 7.0);
    assert_eq!(
        held,
        [
            "A1",
            "A2",
            "Atomic",
            "Far",
            "Holder",
            "Hung",
            "K",
            "Left",
            "Loose",
            "P2",
            "Parent",
            "Persistent",
            "Plain",
            "Root",
            "Tail"
        ]
    );
    let (_, back) = step(&server, &mut client, &mut source, 0.0, 8.0);
    assert_eq!(back, first);
}
