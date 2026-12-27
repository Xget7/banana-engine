use rbx_dom_weak::{Instance, WeakDom};
use rbx_types::Variant;
use rook_dom::Dom;
use rook_formats::{
    Difference, Format, SaveError, compare, copy_into_dom, from_dom, load, save, save_with_report,
};

const PROPERTY: &str = "VoxelGridAssetContentMap";
const EMPTY_GRID: &str = ">AQU=<";
const FILLED_GRID: &str = ">AQUBAg==<";
const OTHER_GRID: &str = ">AQY=<";
const FILLED: &str = r#"[{"probe":1,"text":"a &amp; b &lt;c&gt;"}]"#;
const FILLED_TEXT: &str = r#"[{"probe":1,"text":"a & b <c>"}]"#;

fn place(property: &str) -> String {
    format!(
        r#"<roblox version="4">
  <Item class="Workspace" referent="RBX0">
    <Properties><string name="Name">Workspace</string></Properties>
    <Item class="Terrain" referent="RBX1">
      <Properties>
        <string name="Name">Terrain</string>
        {property}
        <BinaryString name="SmoothGrid">AQU=</BinaryString>
        <float name="WaterWaveSize">0.25</float>
      </Properties>
    </Item>
    <Item class="Script" referent="RBX2">
      <Properties>
        <string name="Name">Decoy</string>
        <string name="VoxelGridAssetContentMap">not terrain</string>
        <ProtectedString name="Source"><![CDATA[<Item class="Terrain"><Properties><string name="VoxelGridAssetContentMap">x</string><AssetContentMap name="VoxelGridAssetContentMap">y</AssetContentMap></Properties></Item>]]></ProtectedString>
      </Properties>
    </Item>
  </Item>
</roblox>"#
    )
}

fn map_element(inner: &str) -> String {
    format!(r#"<AssetContentMap name="{PROPERTY}">{inner}</AssetContentMap>"#)
}

fn terrain(dom: &WeakDom) -> &Instance {
    dom.descendants()
        .find(|instance| instance.class == "Terrain")
        .expect("Terrain exists")
}

fn map_value(dom: &WeakDom) -> Option<&Variant> {
    terrain(dom).properties.get(&PROPERTY.into())
}

fn through_runtime(dom: &WeakDom) -> WeakDom {
    let mut runtime = Dom::new();
    let game = runtime.create_by_name("DataModel").unwrap();
    copy_into_dom(dom, &mut runtime, game);
    let roots = runtime.children(game).to_vec();
    from_dom(&runtime, &roots)
}

#[test]
fn content_maps_survive_xml_and_the_runtime_dom() {
    for (stored, text) in [(FILLED, FILLED_TEXT), ("[]", "[]")] {
        let loaded = load(place(&map_element(stored)).as_bytes()).unwrap();
        assert_eq!(
            map_value(&loaded.dom),
            Some(&Variant::String(text.to_owned()))
        );
        for dom in [&loaded.dom, &through_runtime(&loaded.dom)] {
            let bytes = save(dom, Format::Xml).unwrap();
            let xml = std::str::from_utf8(&bytes).unwrap();
            assert_eq!(xml.matches(&map_element(stored)).count(), 1, "{xml}");
            assert!(xml.contains(&format!(
                r#"<string name="{PROPERTY}">not terrain</string>"#
            )));
            let again = load(&bytes).unwrap();
            let differences = compare(&loaded.dom, &again.dom);
            assert!(differences.is_empty(), "{differences:#?}");
        }
    }
}

#[test]
fn content_map_text_forms_load() {
    for (element, text) in [
        (map_element("<![CDATA[[{\"a\":1}]]]>"), "[{\"a\":1}]"),
        (map_element("[&#13;]"), "[\r]"),
        (map_element(""), ""),
        (format!(r#"<AssetContentMap name="{PROPERTY}"/>"#), ""),
    ] {
        for prefix in ["", "\u{FEFF}"] {
            let source = format!("{prefix}{}", place(&element));
            let loaded = load(source.as_bytes()).unwrap();
            assert_eq!(
                map_value(&loaded.dom),
                Some(&Variant::String(text.to_owned())),
                "{element}"
            );
            assert!(loaded.skipped.is_empty(), "{:#?}", loaded.skipped);
            let again = load(&save(&loaded.dom, Format::Xml).unwrap()).unwrap();
            assert!(compare(&loaded.dom, &again.dom).is_empty(), "{element}");
        }
    }
}

#[test]
fn binary_refuses_a_filled_content_map_and_reports_an_empty_one() {
    let filled = load(place(&map_element(FILLED)).as_bytes()).unwrap();
    for dom in [&filled.dom, &through_runtime(&filled.dom)] {
        let error = save(dom, Format::Binary).unwrap_err();
        assert!(
            matches!(&error, SaveError::Binary(message)
                if message.contains("Terrain.VoxelGridAssetContentMap")),
            "{error}"
        );
    }

    let source = place(&map_element("[]")).replace(EMPTY_GRID, OTHER_GRID);
    let empty = load(source.as_bytes()).unwrap();
    let err = save(&empty.dom, Format::Binary).unwrap_err();
    assert!(err.to_string().contains(PROPERTY));
    let saved = save_with_report(&empty.dom, Format::Binary).unwrap();
    assert_eq!(saved.omitted.len(), 1);
    let omitted = &saved.omitted[0];
    assert_eq!(omitted.referent, terrain(&empty.dom).referent());
    assert_eq!(omitted.class, "Terrain");
    assert_eq!(omitted.property, PROPERTY);
    assert_eq!(omitted.value, Variant::String("[]".to_owned()));
    let again = load(&saved.bytes).unwrap();
    assert_eq!(map_value(&again.dom), None);
    let xml = save_with_report(&empty.dom, Format::Xml).unwrap();
    assert!(xml.omitted.is_empty());
    assert!(
        compare(&empty.dom, &again.dom).contains(&Difference::PropertyMissing {
            path: "Workspace[0].Terrain[0]".to_owned(),
            property: PROPERTY.to_owned(),
        })
    );
}

#[test]
fn properties_of_unreadable_xml_types_are_reported() {
    let nested = map_element("<entry>1</entry>");
    let source = place(&format!(
        r#"<FutureType name="Later"><A>1</A></FutureType>
        <AssetContentMap name="Other">[2]</AssetContentMap>
        <FutureType name="Bare"/>
        {nested}"#
    ));
    let loaded = load(source.as_bytes()).unwrap();
    assert_eq!(map_value(&loaded.dom), None);
    let skipped: Vec<_> = (loaded.skipped.iter())
        .map(|s| {
            assert_eq!(s.item_referent.as_deref(), Some("RBX1"));
            assert_eq!(s.class, "Terrain");
            (
                s.property.as_str(),
                s.type_name.as_str(),
                std::str::from_utf8(&s.stored).unwrap(),
            )
        })
        .collect();
    assert_eq!(
        skipped,
        [
            ("Later", "FutureType", "<A>1</A>"),
            ("Other", "AssetContentMap", "[2]"),
            ("Bare", "FutureType", ""),
            (PROPERTY, "AssetContentMap", "<entry>1</entry>"),
        ]
    );
    assert_eq!(
        terrain(&loaded.dom).properties.get(&"WaterWaveSize".into()),
        Some(&Variant::Float32(0.25))
    );
}

#[test]
fn skipped_properties_are_reported_after_a_legacy_upgrade() {
    let source = place(
        r#"<FutureType name="Later">1</FutureType><float name="WaterWaveSpeed">1.#INF</float>"#,
    );
    let loaded = load(source.as_bytes()).unwrap();
    assert!(loaded.legacy.is_some());
    assert_eq!(loaded.skipped.len(), 1);
    assert_eq!(loaded.skipped[0].property, "Later");
}

#[test]
fn readable_properties_are_not_reported() {
    let loaded = load(place("").as_bytes()).unwrap();
    assert!(loaded.skipped.is_empty(), "{:#?}", loaded.skipped);
    assert_eq!(map_value(&loaded.dom), None);
    assert!(save(&loaded.dom, Format::Binary).is_ok());
}

#[test]
fn an_empty_map_converts_to_binary_and_back_beside_empty_and_filled_grids() {
    for grid in [EMPTY_GRID, FILLED_GRID] {
        converts_both_ways(&place(&map_element("[]")).replace(EMPTY_GRID, grid));
    }
}

fn converts_both_ways(source: &str) {
    let loaded = load(source.as_bytes()).unwrap();
    for dom in [&loaded.dom, &through_runtime(&loaded.dom)] {
        let saved = save_with_report(dom, Format::Binary).unwrap();
        assert!(saved.omitted.is_empty(), "{:#?}", saved.omitted);
        let binary = load(&saved.bytes).unwrap();
        assert!(binary.skipped.is_empty(), "{:#?}", binary.skipped);
        assert_eq!(
            map_value(&binary.dom),
            Some(&Variant::BinaryString(
                vec![2, 0, 0, 0, 0, 0, 0, 0, 0].into()
            ))
        );
        for dom in [&binary.dom, &through_runtime(&binary.dom)] {
            let xml = save_with_report(dom, Format::Xml).unwrap();
            assert!(xml.omitted.is_empty(), "{:#?}", xml.omitted);
            let again = load(&xml.bytes).unwrap();
            assert_eq!(
                terrain(&again.dom).properties,
                terrain(&loaded.dom).properties
            );
        }
    }
}

#[test]
fn only_the_observed_empty_text_and_grid_version_convert() {
    let grid = r#"<BinaryString name="SmoothGrid">AQU=</BinaryString>"#;
    for (text, source) in [
        ("", place(&map_element(""))),
        ("[ ]", place(&map_element("[ ]"))),
        ("[]", place(&map_element("[]")).replace(grid, "")),
        (
            "[]",
            place(&map_element("[]")).replace(EMPTY_GRID, OTHER_GRID),
        ),
        (
            "[ ]",
            place(&map_element("[ ]")).replace(EMPTY_GRID, FILLED_GRID),
        ),
    ] {
        let loaded = load(source.as_bytes()).unwrap();
        assert!(save(&loaded.dom, Format::Binary).is_err(), "{text:?}");
        let saved = save_with_report(&loaded.dom, Format::Binary).unwrap();
        assert_eq!(saved.omitted.len(), 1);
        assert_eq!(saved.omitted[0].value, Variant::String(text.to_owned()));
        assert_eq!(map_value(&load(&saved.bytes).unwrap().dom), None);
    }
}

fn with_grid(map: &Variant, grid: &[u8]) -> WeakDom {
    let mut dom = load(place("").as_bytes()).unwrap().dom;
    let referent = terrain(&dom).referent();
    let properties = &mut dom.get_by_ref_mut(referent).unwrap().properties;
    properties.insert(PROPERTY.into(), map.clone());
    properties.insert("SmoothGrid".into(), Variant::BinaryString(grid.into()));
    dom
}

#[test]
fn conversion_never_changes_grid_bytes() {
    let header: &[u8] = &[1, 5];
    let every_byte: Vec<u8> = [1, 5].into_iter().chain(0..=255).collect();
    let filled: Vec<u8> = [1, 5]
        .into_iter()
        .chain([0; 12])
        .chain([0x82, 255].repeat(128))
        .collect();
    let text = Variant::String("[]".to_owned());
    let bytes = Variant::BinaryString(vec![2, 0, 0, 0, 0, 0, 0, 0, 0].into());
    for (grid, converts, in_runtime) in [
        (header, true, header),
        (&filled, true, &filled),
        (&[1, 5, 0], true, &[1, 5, 0]),
        (&[1, 5, 255, 255, 255], true, &[1, 5, 255, 255, 255]),
        (&every_byte, true, &every_byte),
        (&[], false, header),
        (&[1], false, &[1]),
        (&[2, 5, 0], false, &[2, 5, 0]),
    ] {
        for (map, format) in [(&text, Format::Binary), (&bytes, Format::Xml)] {
            let direct = with_grid(map, grid);
            let runtime = through_runtime(&direct);
            let cases = [
                (&direct, grid, converts),
                (&runtime, in_runtime, converts || grid.is_empty()),
            ];
            for (dom, kept, converts) in cases {
                let saved = save_with_report(dom, format).unwrap();
                assert_eq!(saved.omitted.is_empty(), converts, "{format:?} {grid:?}");
                assert_eq!(save(dom, format).is_ok(), converts, "{format:?} {grid:?}");
                let again = load(&saved.bytes).unwrap();
                assert_eq!(
                    terrain(&again.dom).properties.get(&"SmoothGrid".into()),
                    Some(&Variant::BinaryString(kept.into())),
                    "{format:?} {grid:?}"
                );
            }
        }
    }
}

#[test]
fn only_the_two_empty_content_maps_compare_equal_across_formats() {
    let changed = |a: &WeakDom, b: &WeakDom| {
        compare(a, b).iter().any(|difference| {
            matches!(
                difference,
                Difference::PropertyChanged { path, property, .. }
                    if property == PROPERTY && path.contains("Terrain")
            )
        })
    };
    let empty = load(place(&map_element("[]")).as_bytes()).unwrap().dom;
    let binary = load(&save(&empty, Format::Binary).unwrap()).unwrap().dom;
    assert!(!changed(&empty, &binary));
    assert!(!changed(&binary, &empty));
    let filled = load(place(&map_element(FILLED)).as_bytes()).unwrap().dom;
    assert!(changed(&filled, &binary));
}
