use rbx_dom_weak::{Instance, WeakDom};
use rbx_types::{Content, Ref, SharedString, Variant};
use rook_dom::{
    Dom, EditableMesh, GENERATED_CONTENT_PREFIX, InstanceId, MAX_TRIANGLES, MAX_VERTICES,
    generated_content_id,
};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::{Converted, LoadError, Placing, SaveError};

pub(crate) const MESH_PROPERTY: &str = "RookGeneratedMesh";
const EMBEDDED_URI: &str = "rbxrookgenerated://buffer";
const MAGIC: &[u8] = b"RKGM\x01";
const UNFRAGMENTED: [f32; 3] = [1.0; 3];
const HEADER: usize = 13;
const BUFFER_VERTICES: usize = 600_000;
const BUFFER_TRIANGLES: usize = 200_000;

type Fragment = (EditableMesh, [f32; 3]);

pub fn embed_generated_meshes(weak: &mut WeakDom, dom: &Dom) -> Result<(), SaveError> {
    let mut budget = Budget::buffer();
    let mut counted: FxHashSet<SharedString> = FxHashSet::default();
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
                .or_insert_with(|| {
                    encode(dom.generated_mesh(id)?, dom.fragmented_size(id)?.to_array())
                        .map(SharedString::new)
                })
                .clone()
        });
        match blob {
            Some(blob) => {
                if counted.insert(blob.clone()) {
                    budget
                        .take(blob.data())
                        .ok_or_else(|| SaveError::Binary(over_budget()))?;
                }
                *content = Content::from_uri(EMBEDDED_URI);
                instance
                    .properties
                    .insert(MESH_PROPERTY.into(), Variant::SharedString(blob));
            }
            None => *content = Content::none(),
        }
    }
    Ok(())
}

pub fn copy_serialized_into_dom(
    weak: &mut WeakDom,
    dom: &mut Dom,
    parent: InstanceId,
) -> Result<Converted, LoadError> {
    let mut budget = Budget::buffer();
    let mut meshes: Vec<(Option<Fragment>, Vec<Ref>)> = Vec::new();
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
        let index = match seen.get(&blob) {
            Some(&index) => index,
            None => {
                let mesh = decode(blob.data());
                if mesh.is_some() {
                    budget
                        .take(blob.data())
                        .ok_or_else(|| LoadError::Binary(over_budget()))?;
                }
                meshes.push((mesh, Vec::new()));
                seen.insert(blob, meshes.len() - 1);
                meshes.len() - 1
            }
        };
        meshes[index].1.push(referent);
    }
    let mut placing = Placing::new(&*weak, parent);
    let mut unlimited = usize::MAX;
    let converted = placing
        .place(dom, &mut unlimited)
        .expect("placed without a limit");
    for (mesh, parts) in meshes {
        let Some((mesh, whole)) = mesh else {
            continue;
        };
        let parts: Vec<InstanceId> = (parts.iter())
            .filter_map(|r| converted.placed.get(r).copied())
            .collect();
        if parts.is_empty() {
            continue;
        }
        let id = dom.store_fragment_mesh(mesh, whole.into());
        let uri = format!("{GENERATED_CONTENT_PREFIX}{id}");
        for part in parts {
            let content = rook_types::Content::from_uri(uri.clone());
            dom.set_property_by_name(part, "MeshContent", rook_types::Value::Content(content))
                .expect("a MeshPart takes MeshContent");
        }
    }
    Ok(converted)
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

fn encode(mesh: &EditableMesh, whole: [f32; 3]) -> Option<Vec<u8>> {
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
    if whole != UNFRAGMENTED {
        for axis in whole {
            bytes.extend_from_slice(&axis.to_le_bytes());
        }
    }
    Some(bytes)
}

struct Budget {
    vertices: usize,
    triangles: usize,
}

impl Budget {
    fn buffer() -> Self {
        Self {
            vertices: BUFFER_VERTICES,
            triangles: BUFFER_TRIANGLES,
        }
    }

    fn take(&mut self, blob: &[u8]) -> Option<()> {
        let (vertices, triangles, _) = counts(blob)?;
        self.vertices = self.vertices.checked_sub(vertices)?;
        self.triangles = self.triangles.checked_sub(triangles)?;
        Some(())
    }
}

fn over_budget() -> String {
    format!(
        "generated meshes hold more than {BUFFER_VERTICES} vertices or {BUFFER_TRIANGLES} triangles"
    )
}

fn counts(blob: &[u8]) -> Option<(usize, usize, &[u8])> {
    let (counts, body) = blob.strip_prefix(MAGIC)?.split_first_chunk::<8>()?;
    let count =
        |at: usize| usize::try_from(u32::from_le_bytes(counts[at..at + 4].try_into().ok()?)).ok();
    Some((count(0)?, count(4)?, body))
}

fn decode(blob: &[u8]) -> Option<Fragment> {
    let (vertices, triangles, body) = counts(blob)?;
    if vertices > MAX_VERTICES as usize || triangles > MAX_TRIANGLES as usize {
        return None;
    }
    let (positions, rest) = body.split_at_checked(12 * vertices)?;
    let (corners, whole) = rest.split_at_checked(6 * triangles)?;
    let whole = match whole.as_chunks::<4>() {
        ([], []) => UNFRAGMENTED,
        (&[x, y, z], []) => [x, y, z].map(f32::from_le_bytes),
        _ => return None,
    };
    if !whole.iter().all(|axis| axis.is_finite() && *axis > 0.0) {
        return None;
    }
    let positions: Vec<_> = (positions.as_chunks::<4>().0.as_chunks::<3>().0.iter())
        .map(|position| {
            let [x, y, z] = position.map(f32::from_le_bytes);
            rook_types::Vector3::new(x, y, z).0
        })
        .collect();
    if !positions.iter().all(|position| position.is_finite()) {
        return None;
    }
    let triangles: Vec<_> = (corners.as_chunks::<2>().0.as_chunks::<3>().0.iter())
        .map(|triangle| triangle.map(|corner| usize::from(u16::from_le_bytes(corner))))
        .collect();
    let mesh = EditableMesh::from_triangles(&positions, &triangles).ok()?;
    Some((mesh, whole))
}

#[cfg(test)]
mod tests;
