use rook_dom::{Dom, InstanceId};
use rook_formats::{Format, copy_into_dom, from_dom, load, save};
use rook_types::Value;

fn child(dom: &mut Dom, parent: InstanceId, class: &str) -> InstanceId {
    let id = dom.create_by_name(class).unwrap();
    dom.set_parent(id, Some(parent)).unwrap();
    id
}

fn set_item(dom: &mut Dom, id: InstanceId, property: &str, item: u32) {
    dom.set_property_by_name(id, property, Value::Enum(item))
        .unwrap();
}

fn found(dom: &Dom, class: &str) -> InstanceId {
    dom.descendants(dom.root())
        .into_iter()
        .find(|&id| dom.class_name(id) == class)
        .unwrap_or_else(|| panic!("{class} was not loaded"))
}

#[test]
fn classes_and_properties_newer_than_the_pin_survive_both_formats() {
    let mut dom = Dom::new();
    let game = dom.create_by_name("DataModel").unwrap();
    let folder = child(&mut dom, game, "Folder");
    for class in ["AudioStreamReader", "AudioStreamWriter"] {
        let stream = child(&mut dom, folder, class);
        set_item(&mut dom, stream, "Layout", 0);
        set_item(&mut dom, stream, "WindowSize", 2);
    }
    let haze = child(&mut dom, folder, "Atmosphere");
    dom.set_property_by_name(haze, "StartDistance", Value::Float32(250.5))
        .unwrap();
    let command = child(&mut dom, folder, "TextChatCommand");
    set_item(&mut dom, command, "MatchMode", 2);
    dom.set_property_by_name(command, "DeliverMessage", Value::Bool(true))
        .unwrap();
    let saved = from_dom(&dom, &[folder]);
    for format in [Format::Binary, Format::Xml] {
        let loaded = load(&save(&saved, format).unwrap()).unwrap();
        assert_eq!(loaded.skipped, [], "{format:?}");
        let mut back = Dom::new();
        let root = back.root();
        copy_into_dom(&loaded.dom, &mut back, root);
        for class in ["AudioStreamReader", "AudioStreamWriter"] {
            let stream = found(&back, class);
            assert_eq!(back.enum_item_property(stream, "Layout"), Some("Mono"));
            assert_eq!(back.enum_item_property(stream, "WindowSize"), Some("Large"));
        }
        let haze = found(&back, "Atmosphere");
        assert_eq!(back.float_property(haze, "StartDistance"), Some(250.5));
        let command = found(&back, "TextChatCommand");
        assert_eq!(
            back.enum_item_property(command, "MatchMode"),
            Some("WholeWord")
        );
        assert_eq!(back.bool_property(command, "DeliverMessage"), Some(true));
    }
}
