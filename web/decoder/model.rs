//! A parent-first stream of typed instances. Re-encoding an RBXM can drop
//! properties or resolve references differently. Keep every original Ref,
//! including references to siblings that haven't been inserted yet.
use rbx_dom_weak::{
    InstanceBuilder, Ustr, UstrMap, WeakDom,
    types::{Ref, Variant},
};
use rook_formats::{Format, Loaded};

type Node = (Ref, Ref, Ustr, String, UstrMap<Variant>);

pub(crate) fn encode(bytes: &[u8]) -> Option<Vec<u8>> {
    let model = rook_formats::load(bytes).ok()?;
    // Legacy XML has an upgrade report used by diagnostics. Let the
    // ordinary reader handle it, including restoration of control chars.
    if model.legacy.is_some() || !model.skipped.is_empty() {
        return None;
    }
    let rows: Vec<_> = model
        .dom
        .descendants()
        .map(|node| {
            (
                node.referent(),
                node.parent(),
                node.class,
                &node.name,
                &node.properties,
            )
        })
        .collect();
    rmp_serde::to_vec(&rows).ok()
}

pub(crate) fn restore(original: &[u8], packet: &[u8]) -> Option<Loaded> {
    let format = Format::detect(original)?;
    let mut rows = rmp_serde::from_slice::<Vec<Node>>(packet).ok()?.into_iter();
    let build = |(id, _, class, name, properties): Node| {
        InstanceBuilder::new(class)
            .with_referent(id)
            .with_name(name)
            .with_properties(properties)
    };
    let root = rows.next()?;
    if root.0.is_none() || root.1.is_some() {
        return None;
    }
    let mut dom = WeakDom::new(build(root));
    for row in rows {
        if row.0.is_none() || dom.get_by_ref(row.0).is_some() || dom.get_by_ref(row.1).is_none() {
            return None;
        }
        dom.insert(row.1, build(row));
    }
    Some(Loaded {
        format,
        dom,
        legacy: None,
        skipped: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skipped_xml_properties_require_the_full_reader() {
        let xml = br#"<roblox version="4"><Item class="Terrain" referent="R"><Properties>
            <FutureType name="Later">1</FutureType>
            </Properties></Item></roblox>"#;
        assert_eq!(rook_formats::load(xml).unwrap().skipped.len(), 1);
        assert!(encode(xml).is_none());
    }

    #[test]
    fn keeps_child_order_script_source_and_sibling_references() {
        let model = br#"<roblox version="4"><Item class="Model" referent="A"><Properties/>
            <Item class="ObjectValue" referent="B"><Properties><Ref name="Value">C</Ref></Properties></Item>
            <Item class="ModuleScript" referent="C"><Properties><ProtectedString name="Source">return 7</ProtectedString></Properties></Item>
            </Item></roblox>"#;
        let packet = encode(model).unwrap();
        let result = restore(model, &packet).unwrap();
        assert_eq!(result.script_sources().collect::<Vec<_>>(), ["return 7"]);
        let dom = result.dom;
        let children = dom.get_by_ref(dom.root().children()[0]).unwrap().children();
        assert_eq!(children.len(), 2);
        assert_eq!(
            dom.get_by_ref(children[0])
                .unwrap()
                .properties
                .get(&"Value".into()),
            Some(&Variant::Ref(children[1]))
        );
        assert!(restore(model, &packet[..packet.len() - 1]).is_none());
    }
}
