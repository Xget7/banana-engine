use rbx_dom_weak::{Instance, WeakDom};
use rbx_types::{Content, Ref, SharedString, Variant};
use rook_dom::{
    Dom, EditableMesh, GENERATED_CONTENT_PREFIX, InstanceId, MAX_TRIANGLES, MAX_VERTICES,
    generated_content_id,
};
use rustc_hash::FxHashMap;

use crate::{Converted, Placing};

pub(crate) const MESH_PROPERTY: &str = "RookGeneratedMesh";
const EMBEDDED_URI: &str = "rbxrookgenerated://buffer";
const MAGIC: &[u8] = b"RKGM\x01";
const HEADER: usize = 13;
const BUFFER_VERTICES: usize = 600_000;
const BUFFER_TRIANGLES: usize = 200_000;

pub fn embed_generated_meshes(weak: &mut WeakDom, dom: &Dom) {
    let mut blobs: FxHashMap<u64, Option<SharedString>> = FxHashMap::default();
    let refs: Vec<Ref> = weak.descendants().map(Instance::referent).collect();
    for referent in refs {
        let Some(instance) = weak.get_by_ref_mut(referent) else {
            continue;
        };
        let Some(Variant::Content(content)) = instance.properties.get_mut(&"MeshContent".into())
        else {
            continue;
        };
        let Some(uri) = content
            .as_uri()
            .filter(|uri| uri.starts_with(GENERATED_CONTENT_PREFIX))
        else {
            continue;
        };
        let blob = generated_content_id(uri).and_then(|id| {
            blobs
                .entry(id)
                .or_insert_with(|| encode(dom.generated_mesh(id)?).map(SharedString::new))
                .clone()
        });
        match blob {
            Some(blob) => {
                *content = Content::from_uri(EMBEDDED_URI);
                instance
                    .properties
                    .insert(MESH_PROPERTY.into(), Variant::SharedString(blob));
            }
            None => *content = Content::none(),
        }
    }
}

pub fn copy_serialized_into_dom(
    weak: &mut WeakDom,
    dom: &mut Dom,
    parent: InstanceId,
) -> Converted {
    let mut budget = Budget {
        vertices: BUFFER_VERTICES,
        triangles: BUFFER_TRIANGLES,
    };
    let mut meshes: Vec<(Option<EditableMesh>, Vec<Ref>)> = Vec::new();
    let mut seen: FxHashMap<SharedString, usize> = FxHashMap::default();
    let refs: Vec<Ref> = weak.descendants().map(Instance::referent).collect();
    for referent in refs {
        let Some(instance) = weak.get_by_ref_mut(referent) else {
            continue;
        };
        let embedded = matches!(
            instance.properties.get(&"MeshContent".into()),
            Some(Variant::Content(content)) if content.as_uri() == Some(EMBEDDED_URI)
        );
        let blob = instance.properties.remove(&MESH_PROPERTY.into());
        empty_generated_references(instance);
        if !embedded || instance.class != "MeshPart" {
            continue;
        }
        let Some(Variant::SharedString(blob)) = blob else {
            continue;
        };
        let index = *seen.entry(blob.clone()).or_insert_with(|| {
            meshes.push((decode(blob.data(), &mut budget), Vec::new()));
            meshes.len() - 1
        });
        meshes[index].1.push(referent);
    }
    let mut placing = Placing::new(&*weak, parent);
    let mut unlimited = usize::MAX;
    let converted = placing
        .place(dom, &mut unlimited)
        .expect("placed without a limit");
    for (mesh, parts) in meshes {
        let Some(mesh) = mesh else {
            continue;
        };
        let parts: Vec<InstanceId> = parts.iter().filter_map(|&r| placing.placed(r)).collect();
        if parts.is_empty() {
            continue;
        }
        let id = dom.store_generated_mesh(mesh);
        let uri = format!("{GENERATED_CONTENT_PREFIX}{id}");
        for part in parts {
            let content = rook_types::Content::from_uri(uri.clone());
            dom.set_property_by_name(part, "MeshContent", rook_types::Value::Content(content))
                .expect("a MeshPart takes MeshContent");
        }
    }
    converted
}

pub(crate) fn empty_generated_references(instance: &mut Instance) {
    for value in instance.properties.values_mut() {
        if let Variant::Content(content) = value
            && content
                .as_uri()
                .is_some_and(|uri| uri.starts_with(GENERATED_CONTENT_PREFIX))
        {
            *content = Content::none();
        }
    }
}

fn encode(mesh: &EditableMesh) -> Option<Vec<u8>> {
    let vertices = mesh.get_vertices();
    let faces = mesh.get_faces();
    let mut bytes = Vec::with_capacity(HEADER + 12 * vertices.len() + 6 * faces.len());
    bytes.extend_from_slice(MAGIC);
    for count in [vertices.len(), faces.len()] {
        bytes.extend_from_slice(&u32::try_from(count).ok()?.to_le_bytes());
    }
    let mut indices = FxHashMap::default();
    for (index, &vertex) in vertices.iter().enumerate() {
        indices.insert(vertex, u16::try_from(index).ok()?);
        for axis in mesh.get_position(vertex).ok()?.to_array() {
            bytes.extend_from_slice(&axis.to_le_bytes());
        }
    }
    for face in faces {
        let corners = mesh.get_face_vertices(face).ok()?;
        let corners: [i64; 3] = corners.try_into().ok()?;
        for corner in corners {
            bytes.extend_from_slice(&indices.get(&corner)?.to_le_bytes());
        }
    }
    Some(bytes)
}

struct Budget {
    vertices: usize,
    triangles: usize,
}

fn decode(blob: &[u8], budget: &mut Budget) -> Option<EditableMesh> {
    let (counts, body) = blob.strip_prefix(MAGIC)?.split_first_chunk::<8>()?;
    let count =
        |at: usize| usize::try_from(u32::from_le_bytes(counts[at..at + 4].try_into().ok()?)).ok();
    let (vertices, triangles) = (count(0)?, count(4)?);
    if vertices > MAX_VERTICES as usize
        || triangles > MAX_TRIANGLES as usize
        || vertices > budget.vertices
        || triangles > budget.triangles
        || body.len() != 12 * vertices + 6 * triangles
    {
        return None;
    }
    budget.vertices -= vertices;
    budget.triangles -= triangles;
    let (positions, corners) = body.split_at(12 * vertices);
    let mut mesh = EditableMesh::new(false);
    let mut ids = Vec::with_capacity(vertices);
    for position in positions.as_chunks::<4>().0.as_chunks::<3>().0 {
        let [x, y, z] = position.map(f32::from_le_bytes);
        let position = rook_types::Vector3::new(x, y, z).0;
        if !position.is_finite() {
            return None;
        }
        ids.push(mesh.add_vertex(position).ok()?);
    }
    for triangle in corners.as_chunks::<2>().0.as_chunks::<3>().0 {
        let [a, b, c] = triangle.map(|corner| usize::from(u16::from_le_bytes(corner)));
        mesh.add_triangle(*ids.get(a)?, *ids.get(b)?, *ids.get(c)?)
            .ok()?;
    }
    Some(mesh)
}

#[cfg(test)]
mod tests;
