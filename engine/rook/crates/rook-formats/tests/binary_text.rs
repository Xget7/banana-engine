use std::sync::Arc;

use rbx_dom_weak::{InstanceBuilder, WeakDom};
use rbx_types::{Attributes, BinaryString, Variant};
use rook_formats::{
    Format, Placing, copy_into_dom, from_dom_keeping, keep_replaced, load, save, save_keeping,
};

const MARKER: &[u8] = b"a~b";
const INVALID: &[u8] = b"a\xffb";

fn plain_chunks(saved: &[u8]) -> Vec<u8> {
    let number = |at: usize| u32::from_le_bytes(saved[at..at + 4].try_into().unwrap()) as usize;
    let mut out = saved[..32].to_vec();
    let mut at = 32;
    while at < saved.len() {
        let (compressed, size) = (number(at + 4), number(at + 8));
        let end = at + 16 + if compressed == 0 { size } else { compressed };
        let raw = &saved[at + 16..end];
        let data = match compressed {
            0 => raw.to_vec(),
            _ if raw.starts_with(&[0x28, 0xB5, 0x2F, 0xFD]) => {
                zstd::bulk::decompress(raw, size).unwrap()
            }
            _ => lz4_flex::block::decompress(raw, size).unwrap(),
        };
        out.extend_from_slice(&saved[at..at + 4]);
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(size as u32).to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&data);
        at = end;
    }
    out
}

fn count(bytes: &[u8], needle: &[u8]) -> usize {
    bytes.windows(needle.len()).filter(|w| *w == needle).count()
}

#[test]
fn invalid_text_in_a_binary_file_is_reported() {
    let text = "a~b";
    let dom = WeakDom::new(
        InstanceBuilder::new("DataModel")
            .with_child(
                InstanceBuilder::new("StringValue")
                    .with_name(text)
                    .with_property("Value", text),
            )
            .with_child(InstanceBuilder::new("Script").with_property("Source", text))
            .with_child(
                InstanceBuilder::new("BinaryStringValue")
                    .with_property("Value", BinaryString::from(MARKER.to_vec())),
            )
            .with_child(
                InstanceBuilder::new("Folder")
                    .with_name("é\u{FFFD}")
                    .with_property("Unheard", BinaryString::from(MARKER.to_vec()))
                    .with_property(
                        "Attributes",
                        Variant::Attributes(Attributes::new().with("k", text)),
                    ),
            ),
    );
    let mut file = plain_chunks(&save(&dom, Format::Binary).unwrap());
    assert_eq!(count(&file, MARKER), 6);
    assert!(load(&file).unwrap().skipped.is_empty());
    for at in 0..file.len() - MARKER.len() {
        if file[at..].starts_with(MARKER) {
            file[at..at + INVALID.len()].copy_from_slice(INVALID);
        }
    }

    let loaded = load(&file).unwrap();
    let mut reported: Vec<_> = (loaded.skipped.iter())
        .map(|skip| (&*skip.class, &*skip.property, &*skip.stored))
        .collect();
    reported.sort_unstable();
    assert_eq!(
        reported,
        [
            ("Script", "Source", INVALID),
            ("StringValue", "Name", INVALID),
            ("StringValue", "Value", INVALID),
        ]
    );

    let emitted = plain_chunks(&save(&loaded.dom, Format::Binary).unwrap());
    let replaced = "a\u{FFFD}b".as_bytes();
    assert_eq!(
        (count(&emitted, replaced), count(&emitted, INVALID)),
        (3, 3)
    );
    let xml = save(&loaded.dom, Format::Xml).unwrap();
    let source = [b"name=\"Source\">".as_slice(), replaced, b"</string>"].concat();
    assert_eq!(count(&xml, &source), 1, "{}", String::from_utf8_lossy(&xml));
}

#[test]
fn a_loaded_file_keeps_invalid_text_in_binary_and_says_what_xml_replaces() {
    let text = "a~b";
    let replaced = "a\u{FFFD}b";
    let dom = WeakDom::new(
        InstanceBuilder::new("DataModel")
            .with_child(
                InstanceBuilder::new("StringValue")
                    .with_name("untouched")
                    .with_property("Value", replaced),
            )
            .with_child(
                InstanceBuilder::new("StringValue")
                    .with_name(text)
                    .with_property("Value", text),
            )
            .with_child(InstanceBuilder::new("Script").with_property("Source", text)),
    );
    let mut file = plain_chunks(&save(&dom, Format::Binary).unwrap());
    for at in 0..file.len() - MARKER.len() {
        if file[at..].starts_with(MARKER) {
            file[at..at + INVALID.len()].copy_from_slice(INVALID);
        }
    }
    let mut loaded = load(&file).unwrap();
    let script = (loaded.dom.descendants())
        .find(|i| i.class == "Script")
        .unwrap()
        .referent();
    let script = loaded.dom.get_by_ref_mut(script).unwrap();
    script
        .properties
        .insert("Source".into(), Variant::String("edited".into()));

    let binary = loaded.save(Format::Binary).unwrap();
    let emitted = plain_chunks(&binary.bytes);
    assert_eq!(
        (count(&emitted, INVALID), count(&emitted, b"edited")),
        (2, 1)
    );
    assert_eq!(binary.replaced, []);

    let xml = loaded.save(Format::Xml).unwrap();
    let mut warned: Vec<_> = (xml.replaced.iter())
        .map(|text| (&*text.class, &*text.property, &*text.stored))
        .collect();
    warned.sort_unstable();
    assert_eq!(
        warned,
        [
            ("StringValue", "Name", INVALID),
            ("StringValue", "Value", INVALID),
        ]
    );
    assert_eq!(count(&xml.bytes, replaced.as_bytes()), 3);
}

#[test]
fn a_running_world_and_its_clones_keep_invalid_text_bytes() {
    let value = InstanceBuilder::new("StringValue").with_property("Value", "a~b");
    let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_child(value));
    let mut file = plain_chunks(&save(&dom, Format::Binary).unwrap());
    let at = file
        .windows(MARKER.len())
        .position(|w| w == MARKER)
        .unwrap();
    file[at..at + INVALID.len()].copy_from_slice(INVALID);
    let loaded = load(&file).unwrap();
    let mut runtime = rook_dom::Dom::new();
    let root = runtime.root();
    let converted = copy_into_dom(&loaded.dom, &mut runtime, root);
    keep_replaced(&mut runtime, &converted, &loaded.skipped);
    let original = converted.top[0];
    let copy = runtime.clone_instance(original).unwrap();

    for (edited, held) in [(None, 2), (Some(copy), 1), (Some(original), 0)] {
        if let Some(id) = edited {
            runtime
                .set_property_by_name(id, "Value", rook_types::Value::String("edited".into()))
                .unwrap();
        }
        let (weak, kept) = from_dom_keeping(&runtime, &[original, copy]);
        let saved = save_keeping(&weak, &kept, Format::Binary).unwrap();
        assert_eq!(count(&plain_chunks(&saved.bytes), INVALID), held);
    }

    let mut later = rook_dom::Dom::new();
    let root = later.root();
    let placed = Placing::new(Arc::new(load(&file).unwrap()), root)
        .place(&mut later, &mut usize::MAX.clone())
        .unwrap();
    let (weak, kept) = from_dom_keeping(&later, &placed.top);
    let saved = save_keeping(&weak, &kept, Format::Binary).unwrap();
    assert_eq!(count(&plain_chunks(&saved.bytes), INVALID), 1);
}
