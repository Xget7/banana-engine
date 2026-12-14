use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Read},
};
fn main() {
    let mut bytes = Vec::new();
    io::stdin().read_to_end(&mut bytes).unwrap();
    let loaded = match rook_formats::load(&bytes) {
        Ok(data) => data,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1)
        }
    };
    let unresolved = if loaded.format == rook_formats::Format::Xml {
        unresolved_xml(&bytes)
    } else {
        vec![]
    };
    let db = rook_reflection::database();
    let tree = &loaded.dom;
    let mut classes = BTreeMap::new();
    let mut unknown = BTreeSet::new();
    let mut properties = BTreeSet::new();
    let mut dependencies = BTreeSet::new();
    let mut services = BTreeSet::new();
    let mut scripts = 0;
    let mut count = 0;
    let mut refs = 0;
    let mut missing = 0;
    for node in tree.descendants() {
        if node.referent() == tree.root_ref() {
            continue;
        }
        let class = node.class.as_str();
        count += 1;
        *classes.entry(class).or_insert(0usize) += 1;
        if matches!(class, "Script" | "LocalScript" | "ModuleScript") {
            scripts += 1
        }
        let reflected = db.class_by_name(class);
        if reflected.is_some_and(|c| c.flags.service) {
            services.insert(class);
        }
        if reflected.is_none() {
            unknown.insert(class);
        }
        for (key, value) in &node.properties {
            if reflected.is_some_and(|c| db.find_property(c.id, key.as_str()).is_none()) {
                properties.insert(format!("{class}.{key}"));
            }
            let content = match value {
                rbx_types::Variant::ContentId(v) => Some(v.as_str()),
                rbx_types::Variant::Content(v) => v.as_uri(),
                _ => None,
            };
            if let Some(uri) = content.filter(|u| !u.is_empty()) {
                dependencies.insert(uri);
            }
            if let rbx_types::Variant::Ref(r) = value
                && r.is_some()
            {
                refs += 1;
                if tree.get_by_ref(*r).is_none() {
                    missing += 1
                }
            }
        }
    }
    let roots: Vec<_> = tree
        .root()
        .children()
        .iter()
        .filter_map(|r| tree.get_by_ref(*r))
        .map(|n| json!([n.class.as_str(), n.name]))
        .collect();
    println!(
        "{}",
        json!({"format":format!("{:?}",loaded.format),"count":count,"roots":roots,"classes":classes,"unknownClasses":unknown,"unrecognizedProperties":properties,"scripts":scripts,"references":refs,"missingReferences":missing.max(unresolved.len()),"unresolvedXmlIds":unresolved,"assetReferences":dependencies,"services":services,"legacy":loaded.legacy.is_some(),"reflectionClasses":db.classes().len()})
    );
}

#[test]
fn all_reflected_names_round_trip() {
    let db = rook_reflection::database();
    let mut xml = String::from("<roblox version=\"4\">");
    for (i, c) in db.classes().iter().enumerate() {
        xml.push_str(&format!("<Item class=\"{}\" referent=\"R{i}\"><Properties><string name=\"Name\">Entity{i}</string></Properties></Item>",c.name));
    }
    xml.push_str("</roblox>");
    let parsed = rook_formats::load(xml.as_bytes()).unwrap();
    let expected: BTreeSet<_> = db.classes().iter().map(|c| c.name).collect();
    for format in [rook_formats::Format::Xml, rook_formats::Format::Binary] {
        let data = rook_formats::save(&parsed.dom, format).unwrap();
        let decoded = rook_formats::load(&data).unwrap();
        let actual: BTreeSet<_> = decoded
            .dom
            .root()
            .children()
            .iter()
            .map(|r| decoded.dom.get_by_ref(*r).unwrap().class.as_str())
            .collect();
        let missing: Vec<_> = expected.difference(&actual).collect();
        println!(
            "{format:?} {}/{} class names. Missing {missing:?}",
            actual.len(),
            expected.len()
        );
        assert!(missing.is_empty());
        let mut dom = rook_dom::Dom::new();
        let parent = dom.create_by_name("Model").unwrap();
        let made = rook_formats::into_dom(decoded.dom, &mut dom, parent);
        let names: BTreeSet<_> = made.top.iter().map(|id| dom.class_name(*id)).collect();
        assert_eq!(names, expected);
        println!(
            "Loaded {} class names into the Rook instance tree",
            names.len()
        );
    }
}

// The XML reader can normalize references to omitted objects to null.
// Check the serialized IDs before reporting the resolved tree.
fn unresolved_xml(bytes: &[u8]) -> Vec<String> {
    use quick_xml::{Reader, events::Event};
    let mut reader = Reader::from_reader(bytes);
    let mut ids = BTreeSet::new();
    let mut refs = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(n) | Event::Empty(n)) if n.name().as_ref() == "Item" => {
                if let Ok(Some(attr)) = n.try_get_attribute("referent") {
                    ids.insert(attr.value.into_owned());
                }
            }
            Ok(Event::Start(n)) if n.name().as_ref() == "Ref" => {
                if let Ok(text) = reader.read_text(n.name()) {
                    let id = text.trim();
                    if !id.is_empty() && id != "null" && id != "nil" {
                        refs.push(id.to_owned())
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => (),
        }
    }
    refs.retain(|id| !ids.contains(id));
    refs
}
#[test]
fn finds_omitted_xml_objects() {
    let xml=br#"<Item referent="A"><Ref name="Value">B</Ref><Ref name="PrimaryPart">A</Ref><Ref name="Absent">null</Ref></Item>"#;
    assert_eq!(unresolved_xml(xml), ["B"]);
}
