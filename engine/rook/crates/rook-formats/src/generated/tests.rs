use rbx_dom_weak::{InstanceBuilder, WeakDom};
use rbx_types::{Content, SharedString, Variant};
use rook_dom::{Dom, generated_content_id};

use super::*;

fn blob(positions: &[[f32; 3]], triangles: &[[u16; 3]]) -> Vec<u8> {
    let mut bytes = MAGIC.to_vec();
    bytes.extend_from_slice(&(positions.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&(triangles.len() as u32).to_le_bytes());
    bytes.extend(positions.iter().flatten().flat_map(|v| v.to_le_bytes()));
    bytes.extend(triangles.iter().flatten().flat_map(|i| i.to_le_bytes()));
    bytes
}

fn read(parts: Vec<(&str, Option<Vec<u8>>)>) -> Result<Vec<Option<u64>>, String> {
    let mut root = InstanceBuilder::new("DataModel");
    for (uri, data) in parts {
        let mut part =
            InstanceBuilder::new("MeshPart").with_property("MeshContent", Content::from_uri(uri));
        if let Some(data) = data {
            part = part.with_property(
                MESH_PROPERTY,
                Variant::SharedString(SharedString::new(data)),
            );
        }
        root = root.with_child(part);
    }
    let mut dom = Dom::new();
    let parent = dom.root();
    let top = match copy_serialized_into_dom(&mut WeakDom::new(root), &mut dom, parent) {
        Ok(converted) => converted.top,
        Err(error) => {
            assert!(dom.children(parent).is_empty() && !dom.has_generated_meshes());
            return Err(error.to_string());
        }
    };
    let kept = top
        .into_iter()
        .map(|id| {
            assert!(dom.get(id).unwrap().unknown_properties.is_empty());
            let id = generated_content_id(&dom.content_property(id, "MeshContent")?)?;
            dom.generated_mesh(id).map(|_| id)
        })
        .collect();
    Ok(kept)
}

#[test]
fn a_part_takes_only_a_whole_valid_mesh() {
    let corners = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    let good = blob(&corners, &[[0, 1, 2]]);
    let edited = |edit: &dyn Fn(&mut Vec<u8>)| {
        let mut bytes = good.clone();
        edit(&mut bytes);
        bytes
    };
    let refused = [
        ("no data", EMBEDDED_URI, None),
        ("an old number", "rbxrookgenerated://1", None),
        (
            "a number with data",
            "rbxrookgenerated://1",
            Some(good.clone()),
        ),
        (
            "another format",
            EMBEDDED_URI,
            Some(edited(&|b| b[0] = b'X')),
        ),
        ("a later version", EMBEDDED_URI, Some(edited(&|b| b[4] = 2))),
        ("a short header", EMBEDDED_URI, Some(good[..8].to_vec())),
        (
            "cut off",
            EMBEDDED_URI,
            Some(edited(&|b| b.truncate(b.len() - 1))),
        ),
        ("trailing bytes", EMBEDDED_URI, Some(edited(&|b| b.push(0)))),
        (
            "too many vertices",
            EMBEDDED_URI,
            Some(edited(&|b| b[5..9].fill(0xff))),
        ),
        (
            "too many triangles",
            EMBEDDED_URI,
            Some(edited(&|b| b[9..13].fill(0xff))),
        ),
        (
            "a missing vertex",
            EMBEDDED_URI,
            Some(blob(&corners, &[[0, 1, 3]])),
        ),
        (
            "a repeated vertex",
            EMBEDDED_URI,
            Some(blob(&corners, &[[0, 1, 1]])),
        ),
        (
            "not a number",
            EMBEDDED_URI,
            Some(blob(
                &[[f32::NAN, 0.0, 0.0], corners[1], corners[2]],
                &[[0, 1, 2]],
            )),
        ),
    ];
    for (case, uri, data) in refused {
        assert_eq!(read(vec![(uri, data)]).unwrap(), [None], "{case}");
    }
    let kept = read(vec![
        (EMBEDDED_URI, Some(good.clone())),
        (EMBEDDED_URI, Some(good)),
    ])
    .unwrap();
    assert!(kept[0].is_some() && kept[0] == kept[1], "{kept:?}");
    let distinct = (0..200)
        .map(|n| (EMBEDDED_URI, Some(blob(&[[n as f32, 0.0, 0.0]], &[]))))
        .collect();
    assert!(read(distinct).unwrap().iter().all(Option::is_some));
}

#[test]
fn a_buffer_over_the_geometry_limit_is_not_read() {
    let triangles: Vec<[u16; 3]> = (0..20_000).map(|n| [n * 3, n * 3 + 1, n * 3 + 2]).collect();
    let full = |n: usize| {
        let mesh = blob(&vec![[n as f32, 0.0, 0.0]; 60_000], &triangles);
        (EMBEDDED_URI, Some(mesh))
    };
    let at_limit = || (0..10).map(full).collect::<Vec<_>>();
    let one_more = |data| {
        let mut parts = at_limit();
        parts.push((EMBEDDED_URI, Some(data)));
        read(parts)
    };
    let kept = one_more(blob(&[[f32::NAN, 0.0, 0.0]], &[])).unwrap();
    assert!(kept[..10].iter().all(Option::is_some) && kept[10].is_none());
    assert_eq!(
        one_more(blob(&[[0.0; 3]], &[])),
        Err("binary decode failed: \
             generated meshes hold more than 600000 vertices or 200000 triangles"
            .to_owned())
    );
}

#[test]
fn a_part_whose_mesh_is_gone_is_written_empty() {
    let part = InstanceBuilder::new("MeshPart")
        .with_property("MeshContent", Content::from_uri("rbxrookgenerated://0"));
    let mut weak = WeakDom::new(InstanceBuilder::new("DataModel").with_child(part));
    embed_generated_meshes(&mut weak, &Dom::new()).unwrap();
    let part = weak.get_by_ref(weak.root().children()[0]).unwrap();
    assert_eq!(part.properties.get(&MESH_PROPERTY.into()), None);
    assert_eq!(
        part.properties.get(&"MeshContent".into()),
        Some(&Variant::Content(Content::none()))
    );
}
