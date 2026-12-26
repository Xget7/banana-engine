use rbx_dom_weak::types::{Attributes, Ref, Variant};
use rbx_dom_weak::{Instance, InstanceBuilder, WeakDom};
use rook_formats::{Format, load, save_with_report};

fn named<'a>(dom: &'a WeakDom, name: &str) -> &'a Instance {
    (dom.descendants())
        .find(|instance| instance.name == name)
        .unwrap_or_else(|| panic!("no {name}"))
}

fn attributes<'a>(dom: &'a WeakDom, name: &str) -> &'a Attributes {
    match named(dom, name).properties.get(&"Attributes".into()) {
        Some(Variant::Attributes(attributes)) => attributes,
        other => panic!("{name} has {other:?}"),
    }
}

fn target<'a>(dom: &'a WeakDom, holder: &str, attribute: &str) -> Option<&'a str> {
    match attributes(dom, holder).get(attribute) {
        Some(Variant::Ref(target)) => dom.get_by_ref(*target).map(|i| i.name.as_str()),
        other => panic!("{holder}.{attribute} is {other:?}"),
    }
}

fn keeps_neighbors(dom: &WeakDom, case: &str) {
    let part = attributes(dom, "Part409");
    assert!(
        matches!(part.get("APlain"), Some(Variant::BinaryString(v)) if AsRef::<[u8]>::as_ref(v) == b"keep"),
        "{case}: {part:?}"
    );
    assert_eq!(part.get("ZCount"), Some(&Variant::Float64(409.0)), "{case}");
}

#[test]
fn studio_binary_references_open_and_save() {
    macro_rules! case {
        ($name:literal, $target:expr) => {
            (
                $name,
                include_bytes!(concat!("fixtures/attribute_refs/", $name, ".rbxm")).as_slice(),
                $target,
            )
        };
    }
    for (case, bytes, expected) in [
        case!("inside", Some(Some("Test409"))),
        case!("insideHandle", Some(Some("Test409"))),
        case!("self", Some(Some("Part409"))),
        case!("child", Some(Some("Second"))),
        case!("outside", Some(None)),
        case!("empty", Some(None)),
        case!("plain", None),
    ] {
        let loaded = load(bytes).unwrap();
        assert_eq!(loaded.skipped, [], "{case}");
        let saved = save_with_report(&loaded.dom, Format::Binary).unwrap();
        assert_eq!(saved.omitted_attributes, [], "{case}");
        for dom in [&loaded.dom, &load(&saved.bytes).unwrap().dom] {
            keeps_neighbors(dom, case);
            match expected {
                Some(expected) => assert_eq!(target(dom, "Part409", "MRef"), expected, "{case}"),
                None => assert_eq!(attributes(dom, "Part409").get("MRef"), None, "{case}"),
            }
        }
    }
}

#[test]
fn studio_xml_references_are_reported_and_leave_their_neighbors() {
    let loaded = load(include_bytes!("fixtures/attribute_refs/inside.rbxmx")).unwrap();
    keeps_neighbors(&loaded.dom, "inside");
    assert_eq!(attributes(&loaded.dom, "Part409").get("MRef"), None);
    let skipped: Vec<_> = (loaded.skipped.iter())
        .map(|s| (s.class.as_str(), s.property.as_str()))
        .collect();
    assert_eq!(skipped, [("Part", "Attributes.MRef")]);
}

#[test]
fn binary_references_reach_their_targets_in_a_larger_tree() {
    let folder = |name: &str, referent: Ref| {
        InstanceBuilder::new("Folder")
            .with_name(name)
            .with_referent(referent)
    };
    let [a, b, c, d, outside] = std::array::from_fn(|_| Ref::new());
    let links = |pairs: &[(&str, Ref)]| {
        let mut attributes = Attributes::new();
        for &(name, target) in pairs {
            attributes.insert(name.into(), Variant::Ref(target));
        }
        attributes
    };
    let dom = WeakDom::new(
        InstanceBuilder::new("DataModel")
            .with_child(
                folder("A", a)
                    .with_property(
                        "Attributes",
                        links(&[("ToB", b), ("ToC", c), ("ToD", d), ("Out", outside)]),
                    )
                    .with_child(folder("B", b).with_child(folder("C", c))),
            )
            .with_child(folder("D", d).with_property("Attributes", links(&[("ToA", a)])))
            .with_child(folder("E", Ref::new()).with_property(
                "Attributes",
                Attributes::new().with("Plain", Variant::Float64(1.0)),
            )),
    );
    let saved = save_with_report(&dom, Format::Binary).unwrap();
    assert_eq!(saved.omitted_attributes, []);
    let loaded = load(&saved.bytes).unwrap();
    for (holder, attribute, expected) in [
        ("A", "ToB", Some("B")),
        ("A", "ToC", Some("C")),
        ("A", "ToD", Some("D")),
        ("A", "Out", None),
        ("D", "ToA", Some("A")),
    ] {
        assert_eq!(
            target(&loaded.dom, holder, attribute),
            expected,
            "{attribute}"
        );
    }
    assert_eq!(
        attributes(&loaded.dom, "E").get("Plain"),
        Some(&Variant::Float64(1.0))
    );
}
