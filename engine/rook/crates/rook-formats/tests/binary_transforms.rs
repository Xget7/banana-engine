use std::io::Cursor;

use rbx_dom_weak::{Instance, InstanceBuilder, WeakDom};
use rbx_types::{Attributes, BinaryString, CFrame, Matrix3, Variant, Vector3};
use rook_dom::Dom;
use rook_formats::{Format, compare, copy_into_dom, from_dom, load, save, save_with_report};

const TINY: f32 = 6.123_234e-17;

fn matrix(rows: [[f32; 3]; 3]) -> Matrix3 {
    let [x, y, z] = rows.map(|[x, y, z]| Vector3::new(x, y, z));
    Matrix3::new(x, y, z)
}

fn grip() -> Matrix3 {
    matrix([[1.0, 0.0, -0.0], [0.0, TINY, 1.0], [0.0, -1.0, TINY]])
}

fn face() -> Matrix3 {
    matrix([
        [1.0, 7.871_375_6e-9, 3.029_981_3e-15],
        [-7.871_375_6e-9, 1.0, -4.144_425_8e-16],
        [-3.029_981_3e-15, 4.144_425_5e-16, 1.0],
    ])
}

fn basic_rotations() -> Vec<Matrix3> {
    (0..=u8::MAX)
        .filter_map(|id| Matrix3::from_basic_rotation_id(id).ok())
        .collect()
}

fn at(orientation: Matrix3) -> CFrame {
    CFrame::new(
        Vector3::new(-0.0, -0.149_954_51, -1.463_061_2e-7),
        orientation,
    )
}

fn bits(value: &CFrame) -> [u32; 12] {
    let CFrame {
        position: p,
        orientation: m,
    } = value;
    [
        p.x, p.y, p.z, m.x.x, m.x.y, m.x.z, m.y.x, m.y.y, m.y.z, m.z.x, m.z.y, m.z.z,
    ]
    .map(f32::to_bits)
}

fn transforms(dom: &WeakDom) -> Vec<(String, String, Option<[u32; 12]>)> {
    let mut out = Vec::new();
    let mut pending: Vec<_> = dom.root().children().iter().rev().copied().collect();
    while let Some(referent) = pending.pop() {
        let instance = dom.get_by_ref(referent).unwrap();
        let mut values: Vec<_> = (instance.properties.iter())
            .filter_map(|(name, value)| {
                let value = match value {
                    Variant::CFrame(value) => Some(bits(value)),
                    Variant::OptionalCFrame(value) => value.as_ref().map(bits),
                    _ => return None,
                };
                Some((instance.name.clone(), name.to_string(), value))
            })
            .collect();
        values.sort();
        out.extend(values);
        pending.extend(instance.children().iter().rev());
    }
    out
}

fn assert_exact(from: &WeakDom, to: &WeakDom) {
    let differences = compare(from, to);
    assert!(differences.is_empty(), "{differences:#?}");
    assert_eq!(transforms(from), transforms(to));
}

fn attachments(rotations: &[Matrix3]) -> WeakDom {
    let mut part = InstanceBuilder::new("Part").with_property("CFrame", at(Matrix3::identity()));
    for (index, rotation) in rotations.iter().enumerate() {
        part.add_child(
            InstanceBuilder::new("Attachment")
                .with_name(format!("A{index}"))
                .with_property("CFrame", at(*rotation)),
        );
    }
    WeakDom::new(InstanceBuilder::new("DataModel").with_child(part))
}

fn models(pivots: &[Option<Matrix3>]) -> WeakDom {
    let mut root = InstanceBuilder::new("DataModel");
    for (index, pivot) in pivots.iter().enumerate() {
        root.add_child(
            InstanceBuilder::new("Model")
                .with_name(format!("M{index}"))
                .with_property("WorldPivotData", pivot.map(at)),
        );
    }
    WeakDom::new(root)
}

fn upstream(dom: &WeakDom) -> Vec<u8> {
    let mut out = Vec::new();
    rbx_binary::Serializer::new()
        .reflection_database(rook_reflection::rbx_database())
        .serialize(&mut out, dom, dom.root().children())
        .unwrap();
    out
}

fn saved_and_loaded(dom: &WeakDom) -> WeakDom {
    load(&save(dom, Format::Binary).unwrap()).unwrap().dom
}

fn through_runtime(dom: &WeakDom) -> WeakDom {
    let mut runtime = Dom::new();
    let game = runtime.create_by_name("DataModel").unwrap();
    copy_into_dom(dom, &mut runtime, game);
    let roots = runtime.children(game).to_vec();
    from_dom(&runtime, &roots)
}

#[test]
fn near_axis_cframes_survive_binary() {
    let basic = Matrix3::identity();
    let dom = attachments(&[grip(), basic, face(), basic, grip()]);
    assert_exact(&dom, &saved_and_loaded(&dom));
}

#[test]
fn near_axis_world_pivots_survive_binary() {
    let basic = Matrix3::identity();
    let dom = models(&[Some(face()), None, Some(basic), Some(grip()), None]);
    assert_exact(&dom, &saved_and_loaded(&dom));
}

#[test]
fn every_axis_rotation_keeps_small_changes_in_each_component() {
    let basics = basic_rotations();
    assert_eq!(basics.len(), 24);
    let mut changed = Vec::new();
    for basic in &basics {
        for component in 0..9 {
            let mut rotation = *basic;
            let row = match component / 3 {
                0 => &mut rotation.x,
                1 => &mut rotation.y,
                _ => &mut rotation.z,
            };
            let value = match component % 3 {
                0 => &mut row.x,
                1 => &mut row.y,
                _ => &mut row.z,
            };
            *value = if *value == 0.0 {
                f32::from_bits(1)
            } else {
                f32::from_bits(value.to_bits() - 1)
            };
            changed.push(rotation);
        }
    }
    let dom = attachments(&changed);
    assert_exact(&dom, &saved_and_loaded(&dom));
}

#[test]
fn negative_zero_and_scaled_axes_survive_binary() {
    let dom = attachments(&[
        matrix([[1.0, -0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]),
        matrix([[0.5, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 0.25]]),
    ]);
    assert_exact(&dom, &saved_and_loaded(&dom));
}

#[test]
fn rotations_that_look_like_internal_values_survive_binary() {
    let two = 2.0f32.to_bits();
    let rotations: Vec<_> = (0..4)
        .flat_map(|index| {
            let odd = matrix([
                [f32::from_bits(two + index), f32::from_bits(index), 0.0],
                [0.0, 0.0, 0.0],
                [0.0, 0.0, 0.0],
            ]);
            [odd, grip(), face()]
        })
        .collect();
    let dom = attachments(&rotations);
    assert_exact(&dom, &saved_and_loaded(&dom));
}

#[test]
fn near_axis_transforms_survive_the_runtime_dom() {
    for dom in [
        attachments(&[grip(), face()]),
        models(&[Some(grip()), None]),
    ] {
        let runtime = through_runtime(&dom);
        assert_eq!(transforms(&runtime), transforms(&dom));
        assert_exact(&runtime, &saved_and_loaded(&runtime));
    }
}

#[test]
fn aliases_missing_values_and_unknown_names_keep_exact_transforms() {
    let part = |name: &str| InstanceBuilder::new("Part").with_name(name);
    let dom = WeakDom::new(
        InstanceBuilder::new("DataModel")
            .with_child(
                InstanceBuilder::new("Camera")
                    .with_name("Alias")
                    .with_property("CoordinateFrame", at(face())),
            )
            .with_child(part("Missing"))
            .with_child(
                part("Unknown")
                    .with_property("CFrame", at(face()))
                    .with_property("FutureFrame", at(grip())),
            )
            .with_child(
                InstanceBuilder::new("FutureClass")
                    .with_name("Future")
                    .with_property("Frame", at(grip()))
                    .with_property("Pivot", Some(at(face()))),
            ),
    );
    let loaded = transforms(&saved_and_loaded(&dom));
    let find = |instance: &str, property: &str| {
        let mut found = (loaded.iter()).filter(|(i, p, _)| i == instance && p == property);
        let value = found.next().unwrap().2;
        assert!(found.next().is_none());
        value
    };
    assert_eq!(find("Alias", "CFrame"), Some(bits(&at(face()))));
    assert_eq!(find("Missing", "CFrame"), Some(bits(&CFrame::identity())));
    assert_eq!(find("Unknown", "FutureFrame"), Some(bits(&at(grip()))));
    assert_eq!(find("Future", "Frame"), Some(bits(&at(grip()))));
    assert_eq!(find("Future", "Pivot"), Some(bits(&at(face()))));
}

#[test]
fn a_content_map_and_exact_transforms_are_saved_together() {
    let map = BinaryString::from(vec![2u8, 0, 0, 0, 0, 0, 0, 0, 0]);
    let terrain = InstanceBuilder::new("Terrain")
        .with_property("VoxelGridAssetContentMap", map)
        .with_property("CFrame", at(face()));
    let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_child(terrain));
    let loaded = saved_and_loaded(&dom);
    assert_eq!(transforms(&dom), transforms(&loaded));
    let is_terrain = |instance: &&Instance| instance.class == "Terrain";
    let property = "VoxelGridAssetContentMap".into();
    assert_eq!(
        (dom.descendants().find(is_terrain).unwrap().properties).get(&property),
        (loaded.descendants().find(is_terrain).unwrap().properties).get(&property),
    );
}

#[test]
fn exact_axis_rotations_keep_the_short_encoding() {
    let mut rotations = basic_rotations();
    rotations.push(matrix([[0.6, -0.8, 0.0], [0.8, 0.6, 0.0], [0.0, 0.0, 1.0]]));
    let pivots: Vec<_> = rotations.iter().copied().map(Some).chain([None]).collect();
    for dom in [attachments(&rotations), models(&pivots)] {
        let saved = save(&dom, Format::Binary).unwrap();
        assert_eq!(saved, upstream(&dom));
        assert_exact(&dom, &load(&saved).unwrap().dom);
    }
}

#[test]
fn saving_leaves_the_source_tree_unchanged() {
    let dom = attachments(&[grip(), face()]);
    let before = transforms(&dom);
    let first = save(&dom, Format::Binary).unwrap();
    assert_eq!(transforms(&dom), before);
    assert_eq!(first, save(&dom, Format::Binary).unwrap());
}

#[test]
fn strict_comparison_rejects_the_shortened_encoding() {
    for (dom, count) in [
        (attachments(&[grip(), Matrix3::identity(), face()]), 2),
        (models(&[Some(face()), None]), 1),
    ] {
        let shortened = rbx_binary::from_reader(Cursor::new(upstream(&dom))).unwrap();
        assert_eq!(compare(&dom, &shortened).len(), count);
        assert_ne!(transforms(&dom), transforms(&shortened));
    }
}

fn attribute_holder(class: &str, name: &str, rotations: &[Matrix3]) -> InstanceBuilder {
    let mut attributes = Attributes::new().with("Label", BinaryString::from(b"kept".to_vec()));
    for (index, rotation) in rotations.iter().enumerate() {
        attributes.insert(format!("Frame{index}"), Variant::CFrame(at(*rotation)));
    }
    InstanceBuilder::new(class)
        .with_name(name)
        .with_property("Attributes", attributes)
}

fn known_holders() -> InstanceBuilder {
    let identity = Matrix3::identity();
    InstanceBuilder::new("DataModel")
        .with_child(attribute_holder(
            "Folder",
            "Lossy",
            &[grip(), identity, face()],
        ))
        .with_child(attribute_holder("Folder", "Basic", &[identity]))
        .with_child(InstanceBuilder::new("Folder").with_name("Bare"))
        .with_child(attribute_holder("Part", "Brick", &[face()]))
}

fn holders() -> WeakDom {
    let future = attribute_holder("FutureClass", "Future", &[grip()]);
    WeakDom::new(known_holders().with_child(future))
}

fn attribute_transforms(dom: &WeakDom) -> Vec<(String, String, [u32; 12])> {
    let mut out: Vec<_> = (dom.descendants())
        .filter_map(
            |instance| match instance.properties.get(&"Attributes".into()) {
                Some(Variant::Attributes(attributes)) => Some((instance, attributes)),
                _ => None,
            },
        )
        .flat_map(|(instance, attributes)| {
            (attributes.iter()).filter_map(|(name, value)| match value {
                Variant::CFrame(value) => Some((instance.name.clone(), name.clone(), bits(value))),
                _ => None,
            })
        })
        .collect();
    out.sort();
    out
}

fn assert_exact_attributes(from: &WeakDom, to: &WeakDom) {
    assert_exact(from, to);
    assert_eq!(attribute_transforms(from), attribute_transforms(to));
}

#[test]
fn near_axis_attribute_cframes_survive_binary() {
    let dom = holders();
    assert_eq!(attribute_transforms(&dom).len(), 6);
    assert_exact_attributes(&dom, &saved_and_loaded(&dom));
}

#[test]
fn near_axis_attribute_cframes_survive_the_runtime_dom() {
    let dom = holders();
    let runtime = through_runtime(&dom);
    assert_eq!(attribute_transforms(&runtime), attribute_transforms(&dom));
    assert_exact_attributes(&runtime, &saved_and_loaded(&runtime));
}

#[test]
fn strict_comparison_rejects_shortened_attribute_cframes() {
    let dom = WeakDom::new(known_holders());
    let shortened = load(&upstream(&dom)).unwrap().dom;
    assert_ne!(attribute_transforms(&dom), attribute_transforms(&shortened));
    let differences = compare(&dom, &shortened);
    assert_eq!(differences.len(), 2, "{differences:#?}");
}

#[test]
fn near_axis_attribute_cframes_survive_xml() {
    let dom = holders();
    let loaded = load(&save(&dom, Format::Xml).unwrap()).unwrap().dom;
    assert_eq!(attribute_transforms(&loaded), attribute_transforms(&dom));
}

#[test]
fn exact_attribute_rotations_keep_the_short_encoding() {
    let rotations = basic_rotations();
    let dom = WeakDom::new(
        InstanceBuilder::new("DataModel")
            .with_child(attribute_holder("Folder", "Basic", &rotations)),
    );
    let saved = save(&dom, Format::Binary).unwrap();
    assert_eq!(saved, upstream(&dom));
    assert_exact_attributes(&dom, &load(&saved).unwrap().dom);
}

#[test]
#[ignore = "set ROOK_TRANSFORM_FILES to binary files separated like PATH"]
fn listed_files_keep_every_transform() {
    let files = std::env::var_os("ROOK_TRANSFORM_FILES").expect("ROOK_TRANSFORM_FILES is set");
    let mut failed = Vec::new();
    for path in std::env::split_paths(&files) {
        #[expect(
            clippy::disallowed_methods,
            reason = "the files are on the machine running the tests"
        )]
        let bytes = std::fs::read(&path).unwrap();
        let first = load(&bytes).unwrap();
        let saved = save_with_report(&first.dom, Format::Binary).unwrap();
        assert!(saved.omitted.is_empty(), "{:#?}", saved.omitted);
        let again = load(&saved.bytes).unwrap();
        let differences = compare(&first.dom, &again.dom);
        let before = transforms(&first.dom);
        let after = transforms(&again.dom);
        let kept = before.iter().filter(|value| after.contains(value)).count();
        println!(
            "{}: {} differences, {} transforms before, {} after, {kept} kept",
            path.display(),
            differences.len(),
            before.len(),
            after.len(),
        );
        for difference in &differences {
            println!("  {difference:?}");
        }
        if !differences.is_empty() || before != after {
            failed.push(path);
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}
