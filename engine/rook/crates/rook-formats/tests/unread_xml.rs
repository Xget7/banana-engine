use rook_formats::{Format, copy_into_dom, from_dom_keeping, keep_replaced, load, save_keeping};

#[test]
fn unread_xml_follows_its_owner_through_play_and_save() {
    let source = br#"<roblox version="4">
        <Item class="Folder"><Properties><string name="Name">A</string></Properties></Item>
        <Item class="Folder"><Properties><string name="Name">B</string>
        <FutureType name="Later"><X>1 &amp; 2</X></FutureType></Properties></Item>
    </roblox>"#;
    let loaded = load(source).unwrap();
    let mut world = rook_dom::Dom::new();
    let root = world.root();
    let placed = copy_into_dom(&loaded.dom, &mut world, root);
    keep_replaced(&mut world, &placed, &loaded.skipped);
    let copy = world.clone_instance(placed.top[1]).unwrap();
    let (tree, kept) = from_dom_keeping(&world, &[copy, placed.top[0]]);
    let saved = save_keeping(&tree, &kept, Format::Xml).unwrap();
    assert!(saved.unwritten.is_empty());
    let binary = save_keeping(&tree, &kept, Format::Binary).unwrap();
    assert_eq!(binary.unwritten, kept);
    let reopened = load(&saved.bytes).unwrap();
    assert_eq!(reopened.skipped.len(), 1);
    let value = &reopened.skipped[0];
    assert_eq!(value.referent, Some(reopened.dom.root().children()[0]));
    assert_eq!(value.stored, b"<X>1 &amp; 2</X>");
    let id = value.referent.unwrap();
    let mut edited = reopened;
    edited
        .dom
        .get_by_ref_mut(id)
        .unwrap()
        .properties
        .insert("Later".into(), rbx_types::Variant::String("edit".into()));
    let saved = edited.save(Format::Xml).unwrap();
    assert_eq!(saved.unwritten, edited.skipped);
    let back = load(&saved.bytes).unwrap();
    assert!(back.skipped.is_empty());
    assert_eq!(
        back.dom
            .get_by_ref(back.dom.root().children()[0])
            .unwrap()
            .properties
            .get(&"Later".into()),
        Some(&rbx_types::Variant::String("edit".into()))
    );
    edited.dom.destroy(id);
    let saved = edited.save(Format::Xml).unwrap();
    assert!(saved.unwritten.is_empty());
    assert!(load(&saved.bytes).unwrap().skipped.is_empty());
}
