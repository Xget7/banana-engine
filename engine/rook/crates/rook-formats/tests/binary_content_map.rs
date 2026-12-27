use rbx_dom_weak::{InstanceBuilder, WeakDom};
use rbx_types::{BinaryString, Variant};
use rook_dom::Dom;
use rook_formats::{
    Format, SkippedProperty, copy_into_dom, from_dom, load, save, save_with_report,
};

const PROPERTY: &str = "VoxelGridAssetContentMap";
const TYPE: u8 = 0x23;
const OBSERVED: [u8; 9] = [2, 0, 0, 0, 0, 0, 0, 0, 0];

struct Chunk {
    name: [u8; 4],
    data: Vec<u8>,
}

fn u32_at(bytes: &[u8], at: usize) -> usize {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
}

fn chunks(bytes: &[u8]) -> Vec<Chunk> {
    let mut out = Vec::new();
    let mut at = 32;
    while at < bytes.len() {
        let (compressed, size) = (u32_at(bytes, at + 4), u32_at(bytes, at + 8));
        let stored = if compressed == 0 { size } else { compressed };
        let raw = &bytes[at + 16..at + 16 + stored];
        out.push(Chunk {
            name: bytes[at..at + 4].try_into().unwrap(),
            data: if compressed == 0 {
                raw.to_vec()
            } else {
                lz4_flex::block::decompress(raw, size).unwrap()
            },
        });
        at += 16 + stored;
    }
    out
}

fn assemble(header: &[u8], chunks: &[Chunk]) -> Vec<u8> {
    let mut out = header[..32].to_vec();
    for chunk in chunks {
        out.extend_from_slice(&chunk.name);
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(chunk.data.len() as u32).to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&chunk.data);
    }
    out
}

fn named(data: &[u8], name: &str) -> bool {
    let end = 8 + u32_at(data, 4);
    &data[8..end] == name.as_bytes()
}

fn with_property(bytes: &[u8], class: &str, property: &str, type_id: u8, values: &[u8]) -> Vec<u8> {
    let mut all = chunks(bytes);
    let inst = all
        .iter()
        .find(|chunk| &chunk.name == b"INST" && named(&chunk.data, class))
        .unwrap();
    let mut data = inst.data[..4].to_vec();
    data.extend_from_slice(&(property.len() as u32).to_le_bytes());
    data.extend_from_slice(property.as_bytes());
    data.push(type_id);
    data.extend_from_slice(values);
    let parents = all.iter().position(|c| &c.name == b"PRNT").unwrap();
    all.insert(
        parents,
        Chunk {
            name: *b"PROP",
            data,
        },
    );
    assemble(bytes, &all)
}

fn map_chunks(bytes: &[u8]) -> Vec<Vec<u8>> {
    chunks(bytes)
        .into_iter()
        .filter(|chunk| &chunk.name == b"PROP" && named(&chunk.data, PROPERTY))
        .map(|chunk| chunk.data[8 + PROPERTY.len()..].to_vec())
        .collect()
}

fn terrains(count: usize) -> WeakDom {
    let mut workspace = InstanceBuilder::new("Workspace")
        .with_child(InstanceBuilder::new("Folder"))
        .with_child(InstanceBuilder::new("Part"));
    for _ in 0..count {
        workspace
            .add_child(InstanceBuilder::new("Terrain").with_property("WaterWaveSize", 0.25f32));
    }
    WeakDom::new(InstanceBuilder::new("DataModel").with_child(workspace))
}

fn place(values: &[u8]) -> Vec<u8> {
    let bytes = save(&terrains(1), Format::Binary).unwrap();
    with_property(&bytes, "Terrain", PROPERTY, TYPE, values)
}

fn map_value(dom: &WeakDom) -> Option<&Variant> {
    dom.descendants()
        .find(|instance| instance.class == "Terrain")
        .unwrap()
        .properties
        .get(&PROPERTY.into())
}

fn through_runtime(dom: &WeakDom) -> WeakDom {
    let mut runtime = Dom::new();
    let game = runtime.create_by_name("DataModel").unwrap();
    copy_into_dom(dom, &mut runtime, game);
    let roots = runtime.children(game).to_vec();
    from_dom(&runtime, &roots)
}

fn stored(values: &[u8]) -> Variant {
    Variant::BinaryString(BinaryString::from(values.to_vec()))
}

#[test]
fn the_observed_value_survives_binary_and_the_runtime_dom() {
    let loaded = load(&place(&OBSERVED)).unwrap();
    assert_eq!(map_value(&loaded.dom), Some(&stored(&OBSERVED)));
    for dom in [&loaded.dom, &through_runtime(&loaded.dom)] {
        let bytes = save(dom, Format::Binary).unwrap();
        let mut expected = vec![TYPE];
        expected.extend_from_slice(&OBSERVED);
        assert_eq!(map_chunks(&bytes), [expected]);
        let again = load(&bytes).unwrap();
        assert_eq!(map_value(&again.dom), Some(&stored(&OBSERVED)));
    }
}

#[test]
fn an_unverified_value_is_kept_and_never_saved_silently() {
    let values = [2, 0, 0, 0, 1, 0, 0, 0, 7, 9];
    let loaded = load(&place(&values)).unwrap();
    assert_eq!(map_value(&loaded.dom), Some(&stored(&values)));
    for dom in [&loaded.dom, &through_runtime(&loaded.dom)] {
        for format in [Format::Binary, Format::Xml] {
            let error = save(dom, format).unwrap_err().to_string();
            assert!(
                error.contains("Terrain.VoxelGridAssetContentMap"),
                "{error}"
            );
        }
    }
}

#[test]
fn the_observed_value_is_reported_when_xml_leaves_it_out() {
    let loaded = load(&place(&OBSERVED)).unwrap();
    let binary = save_with_report(&loaded.dom, Format::Binary).unwrap();
    assert!(binary.omitted.is_empty(), "{:#?}", binary.omitted);
    let err = save(&loaded.dom, Format::Xml).unwrap_err();
    assert!(err.to_string().contains(PROPERTY));
    let xml = save_with_report(&loaded.dom, Format::Xml).unwrap();
    assert_eq!(xml.omitted.len(), 1);
    assert_eq!(xml.omitted[0].value, stored(&OBSERVED));
    assert!(!String::from_utf8(xml.bytes).unwrap().contains(PROPERTY));
}

#[test]
fn values_shared_by_several_terrains_are_reported_and_not_split() {
    let bytes = save(&terrains(2), Format::Binary).unwrap();
    let values = [OBSERVED, OBSERVED].concat();
    let loaded = load(&with_property(&bytes, "Terrain", PROPERTY, TYPE, &values)).unwrap();
    assert_eq!(map_value(&loaded.dom), None);
    assert_eq!(
        loaded.skipped,
        [SkippedProperty {
            referent: None,
            item_referent: None,
            class: "Terrain".to_owned(),
            property: PROPERTY.to_owned(),
            type_name: "0x23".to_owned(),
            stored: values,
        }]
    );

    let mut dom = terrains(2);
    let terrain = dom.descendants().find(|i| i.class == "Terrain").unwrap();
    let terrain = terrain.referent();
    let properties = &mut dom.get_by_ref_mut(terrain).unwrap().properties;
    properties.insert(
        "SmoothGrid".into(),
        Variant::BinaryString(vec![1, 5].into()),
    );
    for value in [stored(&OBSERVED), Variant::String("[]".to_owned())] {
        let properties = &mut dom.get_by_ref_mut(terrain).unwrap().properties;
        properties.insert(PROPERTY.into(), value);
        let saved = save_with_report(&dom, Format::Binary).unwrap();
        assert!(map_chunks(&saved.bytes).is_empty());
        assert_eq!(saved.omitted.len(), 1);
        assert_eq!(saved.omitted[0].referent, terrain);
    }

    let properties = &mut dom.get_by_ref_mut(terrain).unwrap().properties;
    properties.insert(PROPERTY.into(), stored(&OBSERVED));
    let saved = save_with_report(&dom, Format::Xml).unwrap();
    assert!(!String::from_utf8(saved.bytes).unwrap().contains(PROPERTY));
    assert_eq!(saved.omitted.len(), 1);
    assert_eq!(saved.omitted[0].referent, terrain);
}

#[test]
fn a_repeated_value_is_reported() {
    let twice = with_property(&place(&OBSERVED), "Terrain", PROPERTY, TYPE, &[1]);
    let loaded = load(&twice).unwrap();
    assert_eq!(map_value(&loaded.dom), Some(&stored(&OBSERVED)));
    assert_eq!(loaded.skipped.len(), 1);
    assert_eq!(loaded.skipped[0].stored, [1]);
}

#[test]
fn unreadable_binary_types_are_reported() {
    let bytes = save(&terrains(1), Format::Binary).unwrap();
    let bytes = with_property(&bytes, "Folder", PROPERTY, TYPE, &OBSERVED);
    let bytes = with_property(&bytes, "Terrain", "Other", TYPE, &[1, 2]);
    let bytes = with_property(&bytes, "Terrain", PROPERTY, 0x24, &[3]);
    let bytes = with_property(&bytes, "Part", "Source", 0x1D, &[0, 0, 0, 0]);
    let loaded = load(&bytes).unwrap();
    assert_eq!(map_value(&loaded.dom), None);
    let skipped: Vec<_> = (loaded.skipped.iter())
        .map(|s| {
            (
                s.class.as_str(),
                s.property.as_str(),
                s.type_name.as_str(),
                s.stored.as_slice(),
            )
        })
        .collect();
    assert_eq!(
        skipped,
        [
            ("Folder", PROPERTY, "0x23", OBSERVED.as_slice()),
            ("Terrain", "Other", "0x23", &[1, 2]),
            ("Terrain", PROPERTY, "0x24", &[3]),
        ]
    );
}

#[test]
fn a_chunk_without_a_type_is_ignored() {
    let bytes = place(&[]);
    let mut all = chunks(&bytes);
    let map = all
        .iter_mut()
        .find(|chunk| &chunk.name == b"PROP" && named(&chunk.data, PROPERTY))
        .unwrap();
    map.data.pop();
    let loaded = load(&assemble(&bytes, &all)).unwrap();
    assert_eq!(map_value(&loaded.dom), None);
    assert!(loaded.skipped.is_empty());
}

#[test]
fn files_without_the_property_gain_nothing() {
    let saved = save_with_report(&terrains(1), Format::Binary).unwrap();
    assert!(saved.omitted.is_empty());
    assert!(map_chunks(&saved.bytes).is_empty());
    let loaded = load(&saved.bytes).unwrap();
    assert!(loaded.skipped.is_empty());
    assert_eq!(map_value(&loaded.dom), None);
}
