//! A parent-first stream of typed instances. Re-encoding an RBXM can drop
//! properties or resolve references differently. Keep every original Ref,
//! including references to siblings that haven't been inserted yet.
use rbx_dom_weak::{
    InstanceBuilder, Ustr, UstrMap, WeakDom,
    types::{Ref, Variant},
};
use rook_formats::{Format, Loaded};
use serde::de::DeserializeOwned;

type Node = (Ref, Ref, Ustr, String, UstrMap<Variant>);

pub(crate) fn encode(bytes: &[u8]) -> Option<Vec<u8>> {
    let model = rook_formats::load(bytes).ok()?;
    // Legacy XML has an upgrade report used by diagnostics. Let the
    // ordinary reader handle it, including restoration of control chars.
    if model.legacy.is_some() || !model.skipped.is_empty() {
        return None;
    }
    let mut packet = rmp_serde::to_vec(&model.dom.descendants().count()).ok()?;
    for node in model.dom.descendants() {
        let row = (
            node.referent(),
            node.parent(),
            node.class,
            &node.name,
            &node.properties,
        );
        rmp_serde::encode::write(&mut packet, &row).ok()?;
    }
    Some(packet)
}

pub(crate) struct Restoring {
    format: Format,
    packet: Vec<u8>,
    at: usize,
    left: usize,
    dom: WeakDom,
}

impl Restoring {
    pub(crate) fn new(original: &[u8], packet: Vec<u8>) -> Option<Self> {
        let format = Format::detect(original)?;
        let mut at = 0;
        let count: usize = read(&packet, &mut at)?;
        let root: Node = read(&packet, &mut at)?;
        if root.0.is_none() || root.1.is_some() {
            return None;
        }
        Some(Self {
            format,
            at,
            left: count.checked_sub(1)?,
            dom: WeakDom::new(build(root)),
            packet,
        })
    }

    pub(crate) fn advance(&mut self, rows: usize) -> Option<bool> {
        for _ in 0..rows.min(self.left) {
            let row: Node = read(&self.packet, &mut self.at)?;
            if row.0.is_none()
                || self.dom.get_by_ref(row.0).is_some()
                || self.dom.get_by_ref(row.1).is_none()
            {
                return None;
            }
            self.dom.insert(row.1, build(row));
            self.left -= 1;
        }
        Some(self.left == 0)
    }

    pub(crate) fn finish(self) -> Loaded {
        Loaded {
            format: self.format,
            dom: self.dom,
            legacy: None,
            skipped: Vec::new(),
        }
    }
}

fn read<T: DeserializeOwned>(packet: &[u8], at: &mut usize) -> Option<T> {
    let mut rest = packet.get(*at..)?;
    let value = rmp_serde::from_read(&mut rest).ok()?;
    *at = packet.len() - rest.len();
    Some(value)
}

fn build((id, _, class, name, properties): Node) -> InstanceBuilder {
    InstanceBuilder::new(class)
        .with_referent(id)
        .with_name(name)
        .with_properties(properties)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn restore(original: &[u8], packet: &[u8]) -> Option<Loaded> {
        let mut restoring = Restoring::new(original, packet.to_vec())?;
        while !restoring.advance(1)? {}
        Some(restoring.finish())
    }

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
