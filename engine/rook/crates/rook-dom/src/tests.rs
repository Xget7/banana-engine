use super::*;

fn part(dom: &mut Dom, name: &str) -> InstanceId {
    let id = dom.create_by_name("Part").unwrap();
    dom.set_name(id, name.to_owned()).unwrap();
    id
}

#[test]
fn services_and_full_names() {
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    assert_eq!(dom.get_service("Workspace").unwrap(), ws);
    assert!(dom.get_service("Part").is_err());
    let p = part(&mut dom, "Brick");
    dom.set_parent(p, Some(ws)).unwrap();
    assert_eq!(dom.full_name(p), "Workspace.Brick");
    assert_eq!(dom.full_name(dom.root()), "Game");
    // Services can't be reparented.
    assert!(matches!(
        dom.set_parent(ws, None),
        Err(DomError::ParentLocked { .. })
    ));
}

/// `find_service` finds the root's first child of a class as children
/// come and go, without looking through them.
#[test]
fn find_service_follows_the_roots_children() {
    let mut dom = Dom::new();
    let root = dom.root();
    let [a, b] = ["A", "B"].map(|n| {
        let f = dom.create_by_name("Folder").unwrap();
        dom.set_name(f, n.to_owned()).unwrap();
        dom.set_parent(f, Some(root)).unwrap();
        f
    });
    assert_eq!(dom.find_service("Folder"), Some(a));
    dom.set_parent(a, None).unwrap();
    assert_eq!(dom.find_service("Folder"), Some(b));
    dom.set_parent(a, Some(root)).unwrap();
    assert_eq!(dom.find_service("Folder"), Some(b));
    dom.set_parent(b, None).unwrap();
    assert_eq!(dom.find_service("Folder"), Some(a));
    dom.set_parent(a, None).unwrap();
    assert_eq!(dom.find_service("Folder"), None);
}

/// Typed reads give what's set, else the default, as `property` does.
#[test]
fn typed_reads_match_property() {
    let mut dom = Dom::new();
    let p = part(&mut dom, "P");
    assert_eq!(dom.str_property(p, "Name").as_deref(), Some("P"));
    assert_eq!(dom.float_property(p, "Transparency"), Some(0.0));
    dom.set_property_by_name(p, "Transparency", Value::Float32(0.5))
        .unwrap();
    assert_eq!(dom.float_property(p, "Transparency"), Some(0.5));
    let size = dom.property_by_name(p, "Size").unwrap().as_vector3();
    assert_eq!(dom.vector3_property(p, "Size"), size);
}

#[test]
fn defaults_come_from_the_database() {
    let mut dom = Dom::new();
    let p = part(&mut dom, "P");
    let size = dom.property_by_name(p, "Size").unwrap();
    assert_eq!(
        size,
        Value::Vector3(rook_types::Vector3::new(4.0, 1.2, 2.0))
    );
    assert_eq!(
        dom.property_by_name(p, "Name"),
        Some(Value::String("P".into()))
    );
    // `size` is the legacy alias.
    assert_eq!(dom.property_by_name(p, "size"), Some(size));
}

/// Files save every property, mostly at their class defaults; one kept at
/// its default holds only its id but still counts as set.
#[test]
fn a_property_set_to_its_default_stays_set() {
    let mut dom = Dom::new();
    let p = part(&mut dom, "P");
    let transparency = dom.property_id(p, "Transparency").unwrap();
    let stored = |dom: &Dom| {
        let props = dom.get(p).unwrap().properties();
        (props.get(transparency).cloned(), props.defaulted().to_vec())
    };
    dom.load_property(p, transparency, Value::Float32(0.0));
    assert!(dom.is_set(p, transparency));
    assert_eq!(stored(&dom), (None, vec![transparency]));
    assert_eq!(dom.float_property(p, "Transparency"), Some(0.0));

    dom.set_property(p, transparency, Value::Float32(0.5))
        .unwrap();
    assert_eq!(stored(&dom), (Some(Value::Float32(0.5)), vec![]));
    dom.set_property(p, transparency, Value::Float32(0.0))
        .unwrap();
    assert!(dom.is_set(p, transparency));
    assert_eq!(stored(&dom), (None, vec![transparency]));

    // Unsetting it changes nothing a reader sees.
    let end = dom.journal().end();
    dom.reset_property(p, transparency).unwrap();
    assert!(!dom.is_set(p, transparency));
    assert_eq!(dom.journal().end(), end);
}

#[test]
fn a_reference_set_to_nil_lets_go_of_its_target() {
    let mut dom = Dom::new();
    let a = part(&mut dom, "A");
    let weld = dom.create_by_name("Weld").unwrap();
    let part0 = dom.property_id(weld, "Part0").unwrap();
    dom.set_property(weld, part0, Value::Ref(Some(a.to_ref())))
        .unwrap();
    dom.set_property(weld, part0, Value::Ref(None)).unwrap();
    assert!(dom.referrers(a).is_empty());
    assert!(dom.is_set(weld, part0));
}

#[test]
fn own_defaults_fill_what_the_database_leaves_out() {
    let mut dom = Dom::new();
    let uis = dom.get_service("UserInputService").unwrap();
    assert_eq!(dom.bool_property(uis, "MouseIconEnabled"), Some(true));
}

#[test]
fn cycles_are_rejected() {
    let mut dom = Dom::new();
    let a = part(&mut dom, "A");
    let b = part(&mut dom, "B");
    dom.set_parent(b, Some(a)).unwrap();
    assert!(matches!(
        dom.set_parent(a, Some(a)),
        Err(DomError::OwnParent(_))
    ));
    let err = dom.set_parent(a, Some(b)).unwrap_err();
    assert_eq!(
        err.to_string(),
        "Attempt to set parent of A to A.B would result in circular reference"
    );
}

#[test]
fn destroy_locks_and_recurses() {
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    let a = part(&mut dom, "A");
    let b = part(&mut dom, "B");
    dom.set_parent(b, Some(a)).unwrap();
    dom.set_parent(a, Some(ws)).unwrap();
    dom.destroy(a).unwrap();
    assert_eq!(dom.parent(a), None);
    assert!(dom.is_destroyed(b));
    assert_eq!(dom.parent(b), None);
    let err = dom.set_parent(a, Some(ws)).unwrap_err();
    assert_eq!(
        err.to_string(),
        "The Parent property of A is locked, current parent: NULL, new parent Workspace"
    );
    // Destroyed instances still read.
    assert_eq!(dom.name(a), "A");
}

#[test]
fn clone_skips_non_archivable_and_remaps_refs() {
    let mut dom = Dom::new();
    let model = dom.create_by_name("Model").unwrap();
    let a = part(&mut dom, "A");
    let b = part(&mut dom, "B");
    dom.set_parent(a, Some(model)).unwrap();
    dom.set_parent(b, Some(model)).unwrap();
    let primary = dom.property_id(model, "PrimaryPart").unwrap();
    dom.set_property(model, primary, Value::Ref(Some(a.to_ref())))
        .unwrap();
    let archivable = dom.property_id(b, "Archivable").unwrap();
    dom.set_property(b, archivable, Value::Bool(false)).unwrap();

    let copy = dom.clone_instance(model).unwrap();
    assert_eq!(dom.parent(copy), None);
    let kids = dom.children(copy).to_vec();
    assert_eq!(kids.len(), 1);
    assert_eq!(
        dom.property(copy, primary),
        Some(Value::Ref(Some(kids[0].to_ref())))
    );
    assert_eq!(dom.clone_instance(b), None);
}

#[test]
fn attribute_refs_follow_a_clone_and_hold_their_target() {
    let mut dom = Dom::new();
    let model = dom.create_by_name("Model").unwrap();
    let inside = part(&mut dom, "Inside");
    let outside = part(&mut dom, "Outside");
    dom.set_parent(inside, Some(model)).unwrap();
    for (name, target) in [("Inside", inside), ("Self", model), ("Outside", outside)] {
        dom.set_reference_attribute(model, name, Value::Ref(Some(target.to_ref())))
            .unwrap();
    }

    let copy = dom.clone_instance(model).unwrap();
    let target = |dom: &Dom, name| dom.attribute_target(dom.attribute(copy, name).unwrap());
    assert_eq!(target(&dom, "Inside"), Some(dom.children(copy)[0]));
    assert_eq!(target(&dom, "Self"), Some(copy));
    assert_eq!(target(&dom, "Outside"), Some(outside));

    dom.destroy(outside).unwrap();
    assert_eq!(collect(&mut dom), []);
    dom.set_attribute(copy, "Outside", None).unwrap();
    assert_eq!(collect(&mut dom), []);
    dom.set_attribute(model, "Outside", None).unwrap();
    assert_eq!(collect(&mut dom), [outside]);
}

#[test]
fn journal_records_moves_with_context() {
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    let start = dom.journal().end();
    let a = part(&mut dom, "A");
    dom.set_parent(a, Some(ws)).unwrap();
    let moved = dom
        .journal()
        .since(start)
        .iter()
        .find_map(|c| match c {
            Change::Reparented {
                new_ancestors,
                subtree,
                ..
            } => Some((new_ancestors.clone(), subtree.clone())),
            _ => None,
        })
        .unwrap();
    assert_eq!(moved, (vec![ws, dom.root()], vec![a]));
    let end = dom.journal().end();
    dom.journal_mut().trim(end);
    assert!(dom.journal().since(end).is_empty());
}

#[test]
fn attributes_and_tags() {
    let mut dom = Dom::new();
    let a = part(&mut dom, "A");
    dom.set_attribute(a, "Speed", Some(Value::Float64(5.0)))
        .unwrap();
    assert_eq!(dom.attribute(a, "Speed"), Some(&Value::Float64(5.0)));
    dom.set_attribute(a, "Speed", None).unwrap();
    assert_eq!(dom.attribute(a, "Speed"), None);
    dom.add_tag(a, "Lava").unwrap();
    dom.add_tag(a, "Lava").unwrap();
    assert!(dom.has_tag(a, "Lava"));
    assert_eq!(dom.get(a).unwrap().tags().len(), 1);
}

/// The tag and class indexes follow tagging, clones, files, leaving the
/// tree and freeing; lookups list only what's in the DataModel (tags) and
/// what's not yet freed (classes), in id order.
#[test]
fn tag_and_class_indexes() {
    let mut dom = Dom::new();
    let spawn = dom.database().class_by_name("SpawnLocation").unwrap().id;
    let early = dom.create(spawn);
    dom.track_class(spawn);
    let a = part(&mut dom, "A");
    let b = part(&mut dom, "B");
    let root = dom.root();
    dom.set_parent(a, Some(root)).unwrap();
    dom.set_parent(b, Some(root)).unwrap();
    dom.add_tag(b, "Lava").unwrap();
    dom.add_tag(a, "Lava").unwrap();
    assert_eq!(dom.tagged("Lava"), [a, b]);
    let copy = dom.clone_instance(a).unwrap();
    assert_eq!(dom.tagged("Lava"), [a, b], "a clone starts unparented");
    dom.set_parent(copy, Some(root)).unwrap();
    assert_eq!(dom.tagged("Lava").len(), 3);
    dom.set_tags(copy, vec!["Ice".into()]).unwrap();
    assert_eq!(dom.tagged("Lava"), [a, b]);
    assert_eq!(dom.all_tags(), ["Ice", "Lava"]);
    dom.remove_tag(b, "Lava").unwrap();
    dom.set_parent(a, None).unwrap();
    assert!(dom.tagged("Lava").is_empty());
    let late = dom.create(spawn);
    let cloned = dom.clone_instance(late).unwrap();
    assert_eq!(dom.instances_of(spawn).unwrap(), [early, late, cloned]);
    dom.destroy(late).unwrap();
    collect(&mut dom);
    collect(&mut dom);
    assert_eq!(dom.instances_of(spawn).unwrap(), [early, cloned]);
}

/// What the engine does at two trims: announce, then free.
fn collect(dom: &mut Dom) -> Vec<InstanceId> {
    collect_holding(dom, |_| false)
}

fn collect_holding(dom: &mut Dom, held: impl Fn(InstanceId) -> bool) -> Vec<InstanceId> {
    dom.announce_collectable(&held);
    dom.free_collected(&held)
}

#[test]
fn stale_ids_never_alias() {
    let mut dom = Dom::new();
    let a = part(&mut dom, "A");
    dom.destroy(a).unwrap();
    assert_eq!(collect(&mut dom), [a]);
    let b = part(&mut dom, "B");
    assert_ne!(a, b);
    assert_eq!(InstanceId::from_ref(b.to_ref()), b);
}

#[test]
fn many_held_destroyed_instances_are_not_all_checked_at_every_trim() {
    let mut dom = Dom::new();
    let len = dom.len();
    let parts: Vec<_> = (0..5_000).map(|_| part(&mut dom, "Held")).collect();
    for &p in &parts {
        dom.destroy(p).unwrap();
    }
    let checks = std::cell::Cell::new(0);
    for _ in 0..100 {
        let brief = part(&mut dom, "Brief");
        dom.destroy(brief).unwrap();
        let freed = collect_holding(&mut dom, |id| {
            checks.set(checks.get() + 1);
            id != brief
        });
        assert_eq!(freed, [brief]);
    }
    assert!(checks.get() < 100_000, "{} checks", checks.get());
    for _ in 0..20 {
        collect(&mut dom);
    }
    assert_eq!(dom.len(), len);
}

#[test]
fn collects_destroyed_instances_nothing_holds() {
    let mut dom = Dom::new();
    let len = dom.len();
    let model = dom.create_by_name("Model").unwrap();
    let a = part(&mut dom, "A");
    let b = part(&mut dom, "B");
    for p in [a, b] {
        dom.set_parent(p, Some(model)).unwrap();
    }
    // A live ObjectValue holds `a`, so `a` stays; a handle holds `b`.
    let value = dom.create_by_name("ObjectValue").unwrap();
    let pointer = dom.property_id(value, "Value").unwrap();
    dom.set_property(value, pointer, Value::Ref(Some(a.to_ref())))
        .unwrap();
    dom.destroy(model).unwrap();
    assert_eq!(collect_holding(&mut dom, |id| id == b), [model]);
    assert!(dom.get(a).unwrap().is_destroyed());

    // Announced, then held before the next trim: not freed.
    dom.announce_collectable(|_| false);
    assert!(dom.free_collected(|id| id == b).is_empty());

    dom.set_property(value, pointer, Value::Ref(None)).unwrap();
    let mut freed = collect(&mut dom);
    freed.sort();
    let mut expected = vec![a, b];
    expected.sort();
    assert_eq!(freed, expected);
    assert_eq!(dom.len(), len + 1);
    assert!(dom.journal().since(0).contains(&Change::Collected(a)));
}

#[test]
fn destroyed_instances_hold_each_other() {
    let mut dom = Dom::new();
    let a = part(&mut dom, "A");
    let weld = dom.create_by_name("Weld").unwrap();
    let part0 = dom.property_id(weld, "Part0").unwrap();
    dom.set_property(weld, part0, Value::Ref(Some(a.to_ref())))
        .unwrap();
    dom.destroy(a).unwrap();
    dom.destroy(weld).unwrap();
    // A handle on the weld holds the part it points at.
    assert!(collect_holding(&mut dom, |id| id == weld).is_empty());
    assert_eq!(collect(&mut dom).len(), 2);
}

#[test]
fn a_content_object_holds_a_destroyed_instance() {
    let mut dom = Dom::new();
    let a = part(&mut dom, "A");
    let decal = dom.create_by_name("Decal").unwrap();
    let content = dom.property_id(decal, "TextureContent").unwrap();
    let object = rook_types::Content::from_referent(object_ref(a));
    dom.set_property(decal, content, Value::Content(object))
        .unwrap();
    let copy = dom.clone_instance(decal).unwrap();
    dom.destroy(a).unwrap();
    dom.destroy(decal).unwrap();
    assert_eq!(collect(&mut dom), [decal]);
    let none = Value::Content(rook_types::Content::none());
    dom.set_property(copy, content, none).unwrap();
    assert_eq!(collect(&mut dom), [a]);
}

#[test]
#[cfg(debug_assertions)]
#[should_panic = "was read after it was collected"]
fn reading_a_freed_instance_fails() {
    let mut dom = Dom::new();
    let a = part(&mut dom, "A");
    dom.destroy(a).unwrap();
    collect(&mut dom);
    let _ = dom.name(a);
}

#[test]
fn referrers_follow_reference_writes_clones_and_collection() {
    let mut dom = Dom::new();
    let a = part(&mut dom, "A");
    let b = part(&mut dom, "B");
    let weld = dom.create_by_name("Weld").unwrap();
    let part0 = dom.property_id(weld, "Part0").unwrap();
    let part1 = dom.property_id(weld, "Part1").unwrap();
    dom.set_property(weld, part0, Value::Ref(Some(a.to_ref())))
        .unwrap();
    dom.load_property(weld, part1, Value::Ref(Some(b.to_ref())));
    assert_eq!(dom.referrers(a), &[(weld, part0)]);
    assert_eq!(dom.referrers(b), &[(weld, part1)]);

    // Retargeting moves the entry.
    dom.set_property(weld, part1, Value::Ref(Some(a.to_ref())))
        .unwrap();
    assert!(dom.referrers(b).is_empty());
    assert_eq!(dom.referrers(a).len(), 2);

    // A clone's references are indexed under their (remapped) targets.
    let model = dom.create_by_name("Model").unwrap();
    dom.set_parent(a, Some(model)).unwrap();
    dom.set_parent(weld, Some(model)).unwrap();
    let copy = dom.clone_instance(model).unwrap();
    let copied_a = dom.find_first_child(copy, "A", false).unwrap();
    assert_eq!(dom.referrers(copied_a).len(), 2);
    assert_eq!(dom.referrers(a).len(), 2);

    dom.destroy(weld).unwrap();
    assert_eq!(collect(&mut dom), [weld]);
    assert!(dom.referrers(a).is_empty());
}

/// Only what is drawn somewhere new comes back: a part redrawn at the
/// same pose (a resting part an awake assembly keeps drawing) doesn't, one
/// drawn at a new pose does, and so does one back at its `CFrame`.
#[test]
fn set_drawn_returns_what_moves() {
    let mut dom = Dom::new();
    let (still, moving, landed) = (
        part(&mut dom, "A"),
        part(&mut dom, "B"),
        part(&mut dom, "C"),
    );
    let at = |x: f32| rook_types::CFrame::from_position(glam::Vec3::new(x, 0.0, 0.0));
    let mut first = dom.set_drawn([(still, at(1.0)), (moving, at(2.0)), (landed, at(3.0))]);
    first.sort_unstable();
    let mut all = vec![still, moving, landed];
    all.sort_unstable();
    assert_eq!(first, all);
    let moved = dom.set_drawn([(still, at(1.0)), (moving, at(2.5))]);
    assert_eq!(moved, vec![moving, landed]);
    assert_eq!(
        dom.set_drawn([(still, at(1.0)), (moving, at(2.5))]),
        Vec::new()
    );
}

#[test]
fn dead_generated_meshes_stay_bounded_and_live_ones_are_kept() {
    let mesh_of = |faces: usize| {
        let mut mesh = EditableMesh::new(false);
        let corners = [glam::Vec3::X, glam::Vec3::Y, glam::Vec3::Z];
        let [a, b, c] = corners.map(|corner| mesh.add_vertex(corner).unwrap());
        for _ in 0..faces {
            mesh.add_triangle(a, b, c).unwrap();
        }
        mesh
    };
    let add = |dom: &mut Dom, mesh: &EditableMesh| {
        let id = dom.store_generated_mesh(mesh.clone());
        let uri = format!("{GENERATED_CONTENT_PREFIX}{id}");
        let part = dom.create_by_name("MeshPart").unwrap();
        let content = Value::Content(rook_types::Content::from_uri(uri));
        dom.set_property_by_name(part, "MeshContent", content)
            .unwrap();
        (id, part)
    };
    for (faces, churn, bound) in [(1, 1000, 100), (5_000, 100, 40)] {
        let mesh = mesh_of(faces);
        let mut dom = Dom::new();
        let live = if faces == 1 { 100 } else { 0 };
        let kept: Vec<_> = (0..live).map(|_| add(&mut dom, &mesh)).collect();
        for _ in 0..churn {
            let (_, part) = add(&mut dom, &mesh);
            dom.destroy(part).unwrap();
            collect(&mut dom);
            assert!(dom.generated_mesh_count() <= kept.len() + bound);
        }
        for (id, _) in kept {
            assert!(dom.generated_mesh(id).is_some());
        }
    }
}

#[test]
fn ordering_children_last_keeps_each_one_exactly_once() {
    let mut dom = Dom::new();
    let parent = part(&mut dom, "Parent");
    let [a, b, c] = ["A", "B", "C"].map(|name| {
        let child = part(&mut dom, name);
        dom.set_parent(child, Some(parent)).unwrap();
        child
    });
    let other = part(&mut dom, "Other");

    for (last, expected) in [
        (&[b, a][..], [c, b, a]),
        (&[a, a], [b, c, a]),
        (&[b, a, b], [c, b, a]),
        (&[other, a, other], [b, c, a]),
        (&[other], [a, b, c]),
        (&[], [a, b, c]),
    ] {
        dom.order_last(parent, [a, b, c].into_iter());
        dom.order_last(parent, last.iter().copied());
        assert_eq!(dom.children(parent), expected, "{last:?}");
        assert_eq!(dom.parent(other), None, "{last:?}");
    }
}
