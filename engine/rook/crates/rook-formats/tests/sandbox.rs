#![expect(
    clippy::disallowed_methods,
    reason = "compares the raw values that were saved"
)]

use rbx_types::SecurityCapabilities;
use rook_dom::Dom;
use rook_formats::{Format, copy_into_dom, from_dom, load, save};
use rook_types::Value;

#[test]
fn sandbox_marks_survive_both_formats_and_cloning() {
    let held = SecurityCapabilities::from_bits((1 << 23) | (1 << 51));
    let mut dom = Dom::new();
    let game = dom.create_by_name("DataModel").unwrap();
    let model = dom.create_by_name("Model").unwrap();
    dom.set_parent(model, Some(game)).unwrap();
    dom.set_property_by_name(model, "Sandboxed", Value::Bool(true))
        .unwrap();
    dom.set_property_by_name(model, "Capabilities", Value::SecurityCapabilities(held))
        .unwrap();
    let script = dom.create_by_name("Script").unwrap();
    dom.set_parent(script, Some(model)).unwrap();
    let saved = from_dom(&dom, &[model]);
    for format in [Format::Binary, Format::Xml] {
        let loaded = load(&save(&saved, format).unwrap()).unwrap();
        assert_eq!(loaded.skipped, [], "{format:?}");
        let mut back = Dom::new();
        let root = back.root();
        copy_into_dom(&loaded.dom, &mut back, root);
        let model = back.find_first_child(root, "Model", false).unwrap();
        assert_eq!(
            back.bool_property(model, "Sandboxed"),
            Some(true),
            "{format:?}"
        );
        assert_eq!(
            back.property_by_name(model, "Capabilities"),
            Some(Value::SecurityCapabilities(held)),
            "{format:?}"
        );
        let script = back.find_first_child(model, "Script", false).unwrap();
        assert_eq!(back.sandbox_grant(script), Some(0), "{format:?}");
        let copy = back.clone_instance(model).unwrap();
        assert_eq!(
            back.property_by_name(copy, "Capabilities"),
            Some(Value::SecurityCapabilities(held)),
            "{format:?}"
        );
        let copied = back.clone_instance(script).unwrap();
        assert_eq!(back.sandbox_grant(copied), Some(0), "{format:?}");
    }
}
