use std::fmt;

use glam::{Vec2, Vec3};

use crate::{Dom, EditableMesh, InstanceId, MeshTriangle, content_object_id};
use rook_types::Value;

#[derive(Debug, Clone, PartialEq)]
pub enum TextureTransferError {
    NotATextureTransfer,
    Destroyed,
    InvalidHierarchy(&'static str),
    MissingContent(&'static str),
    UnsupportedContent(&'static str),
    NoUVs,
    NoSharedUVs,
    InvalidBounds,
    NoProjectedGeometry,
    NotPrepared,
    Invalidated,
}

impl fmt::Display for TextureTransferError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotATextureTransfer => write!(f, "Instance is not a WrapTextureTransfer"),
            Self::Destroyed => write!(f, "WrapTextureTransfer has been destroyed"),
            Self::InvalidHierarchy(detail) => write!(f, "{detail}"),
            Self::MissingContent(detail) => write!(f, "{detail} is missing"),
            Self::UnsupportedContent(detail) => write!(
                f,
                "{detail} is not a local EditableMesh; offline texture transfer needs local mesh content"
            ),
            Self::NoUVs => write!(f, "WrapTextureTransfer cage mesh has no usable UVs"),
            Self::NoSharedUVs => write!(
                f,
                "WrapTextureTransfer reference cage has no shared UVs with the target cage"
            ),
            Self::InvalidBounds => write!(
                f,
                "WrapTextureTransfer UV bounds must be finite and increasing on both axes"
            ),
            Self::NoProjectedGeometry => {
                write!(f, "WrapTextureTransfer projection has no covered triangles")
            }
            Self::NotPrepared => write!(
                f,
                "WrapTextureTransfer projection mesh data has not been prepared"
            ),
            Self::Invalidated => write!(
                f,
                "WrapTextureTransfer projection mesh data is invalid; call PrepareProjectionMeshDataAsync again"
            ),
        }
    }
}

impl std::error::Error for TextureTransferError {}

#[derive(Debug, Clone, PartialEq)]
enum MeshSource {
    Object(InstanceId),
    Asset(String),
}

#[derive(Debug, Clone, PartialEq)]
struct TransferInputs {
    transfer: InstanceId,
    decal: InstanceId,
    mesh_part: InstanceId,
    target_mesh: MeshSource,
    wrap_target: InstanceId,
    cage_mesh: MeshSource,
    reference_mesh: Option<MeshSource>,
    uv_min: Vec2,
    uv_max: Vec2,
    part_size: Vec3,
    target_triangles: Vec<MeshTriangle>,
    cage_triangles: Vec<MeshTriangle>,
    reference_triangles: Option<Vec<MeshTriangle>>,
}

#[derive(Debug, Clone)]
pub(crate) struct PreparedProjection {
    inputs: TransferInputs,
    mesh: EditableMesh,
}

fn finite_triangle(triangle: &MeshTriangle) -> bool {
    triangle.positions.iter().all(|p| p.is_finite()) && triangle.uvs.iter().all(|uv| uv.is_finite())
}

fn closest_on_triangle(point: Vec3, [a, b, c]: [Vec3; 3]) -> Option<(Vec3, [f32; 3])> {
    if !point.is_finite() || !a.is_finite() || !b.is_finite() || !c.is_finite() {
        return None;
    }
    let ab = b - a;
    let ac = c - a;
    let normal = ab.cross(ac);
    if !normal.length_squared().is_finite() || normal.length_squared() <= 1e-20 {
        return None;
    }
    let ap = point - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return Some((a, [1.0, 0.0, 0.0]));
    }
    let bp = point - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 {
        return Some((b, [0.0, 1.0, 0.0]));
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return Some((a + ab * v, [1.0 - v, v, 0.0]));
    }
    let cp = point - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        return Some((c, [0.0, 0.0, 1.0]));
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return Some((a + ac * w, [1.0 - w, 0.0, w]));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return Some((b + (c - b) * w, [0.0, 1.0 - w, w]));
    }
    let denominator = va + vb + vc;
    if !denominator.is_finite() || denominator.abs() <= 1e-20 {
        return None;
    }
    let v = vb / denominator;
    let w = vc / denominator;
    Some((a + ab * v + ac * w, [1.0 - v - w, v, w]))
}

fn seam_order(centres: &[Vec3], ids: &mut [usize], out: &mut Vec<usize>) {
    if ids.len() <= 2 {
        out.extend_from_slice(ids);
        return;
    }
    let (min, max) = ids.iter().fold(
        (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
        |(min, max), &id| (min.min(centres[id]), max.max(centres[id])),
    );
    let extent = max - min;
    let axis = if extent.z >= extent.x.max(extent.y) {
        2
    } else {
        usize::from(extent.y >= extent.x)
    };
    let middle = (min[axis] + max[axis]) * 0.5;
    let (mut low, mut high) = (0, ids.len());
    loop {
        while low < high && centres[ids[low]][axis] < middle {
            low += 1;
        }
        while low < high && centres[ids[high - 1]][axis] >= middle {
            high -= 1;
        }
        if low >= high {
            break;
        }
        ids.swap(low, high - 1);
        low += 1;
        high -= 1;
    }
    if low == 0 || low == ids.len() {
        low = ids.len() / 2;
    }
    let (first, second) = ids.split_at_mut(low);
    seam_order(centres, second, out);
    seam_order(centres, first, out);
}

pub fn cage_seam_ranks(centres: &[Vec3]) -> Vec<usize> {
    let mut ids: Vec<usize> = (0..centres.len()).collect();
    let mut order = Vec::with_capacity(centres.len());
    seam_order(centres, &mut ids, &mut order);
    let mut ranks = vec![0; centres.len()];
    for (rank, id) in order.into_iter().enumerate() {
        ranks[id] = rank;
    }
    ranks
}

fn nearest_cage_uv(point: Vec3, cage: &[MeshTriangle], ranks: &[usize]) -> Option<Vec2> {
    let mut best: Option<(f32, usize, Vec2)> = None;
    for (triangle, &rank) in cage.iter().zip(ranks) {
        let Some((hit, weights)) = closest_on_triangle(point, triangle.positions) else {
            continue;
        };
        let distance = hit.distance_squared(point);
        if !distance.is_finite() {
            continue;
        }
        if best.is_none_or(|(closest, held, _)| {
            distance < closest || (distance == 0.0 && closest == 0.0 && rank < held)
        }) {
            let uv = triangle.uvs[0] * weights[0]
                + triangle.uvs[1] * weights[1]
                + triangle.uvs[2] * weights[2];
            if uv.is_finite() {
                best = Some((distance, rank, uv));
            }
        }
    }
    best.map(|(_, _, uv)| uv)
}

fn triangle_weights(point: Vec2, [a, b, c]: [Vec2; 3]) -> Option<[f32; 3]> {
    if !point.is_finite() || !a.is_finite() || !b.is_finite() || !c.is_finite() {
        return None;
    }
    let v0 = b - a;
    let v1 = c - a;
    let v2 = point - a;
    let denominator = v0.x * v1.y - v1.x * v0.y;
    if !denominator.is_finite() || denominator.abs() <= 1e-12 {
        return None;
    }
    let v = (v2.x * v1.y - v1.x * v2.y) / denominator;
    let w = (v0.x * v2.y - v2.x * v0.y) / denominator;
    Some([1.0 - v - w, v, w])
}

fn point_near_segment(point: Vec2, a: Vec2, b: Vec2) -> bool {
    let ab = b - a;
    let length = ab.length_squared();
    if !length.is_finite() || length <= 1e-12 {
        return point.distance(a) <= 1e-4;
    }
    let t = ((point - a).dot(ab) / length).clamp(0.0, 1.0);
    point.distance(a + ab * t) <= 1e-4
}

fn uv_covered(uv: Vec2, reference: &[MeshTriangle]) -> bool {
    for triangle in reference {
        if let Some(weights) = triangle_weights(uv, triangle.uvs) {
            if weights.iter().all(|&w| (-1e-4..=1.0 + 1e-4).contains(&w)) {
                return true;
            }
        } else if triangle
            .uvs
            .iter()
            .any(|corner| corner.distance(uv) <= 1e-4)
            || (0..3).any(|i| point_near_segment(uv, triangle.uvs[i], triangle.uvs[(i + 1) % 3]))
        {
            return true;
        }
    }
    false
}

fn resolve_bounds(
    uv_min: Vec2,
    uv_max: Vec2,
    cage: &[MeshTriangle],
) -> Result<(Vec2, Vec2), TextureTransferError> {
    let mut cage_min = Vec2::splat(f32::INFINITY);
    let mut cage_max = Vec2::splat(f32::NEG_INFINITY);
    for triangle in cage {
        for uv in triangle.uvs {
            cage_min = cage_min.min(uv);
            cage_max = cage_max.max(uv);
        }
    }
    if !cage_min.is_finite()
        || !cage_max.is_finite()
        || cage_min.x >= cage_max.x
        || cage_min.y >= cage_max.y
    {
        return Err(TextureTransferError::NoUVs);
    }
    let min = Vec2::new(
        if uv_min.x.is_finite() {
            uv_min.x
        } else {
            cage_min.x
        },
        if uv_min.y.is_finite() {
            uv_min.y
        } else {
            cage_min.y
        },
    );
    let max = Vec2::new(
        if uv_max.x.is_finite() {
            uv_max.x
        } else {
            cage_max.x
        },
        if uv_max.y.is_finite() {
            uv_max.y
        } else {
            cage_max.y
        },
    );
    if !min.is_finite() || !max.is_finite() || min.x >= max.x || min.y >= max.y {
        return Err(TextureTransferError::InvalidBounds);
    }
    Ok((min, max))
}

fn build_projection(inputs: &TransferInputs) -> Result<EditableMesh, TextureTransferError> {
    let mut cage: Vec<MeshTriangle> = inputs
        .cage_triangles
        .iter()
        .copied()
        .filter(finite_triangle)
        .collect();
    if let Some(reference) = &inputs.reference_triangles {
        let reference: Vec<MeshTriangle> =
            reference.iter().copied().filter(finite_triangle).collect();
        cage.retain(|triangle| triangle.uvs.iter().all(|&uv| uv_covered(uv, &reference)));
        if cage.is_empty() {
            return Err(TextureTransferError::NoSharedUVs);
        }
    }
    if cage.is_empty() {
        return Err(TextureTransferError::NoUVs);
    }
    let (min, max) = resolve_bounds(inputs.uv_min, inputs.uv_max, &cage)?;
    let span = max - min;
    let window = Vec2::new(min.x, 1.0 - max.y);
    cage.retain(|triangle| {
        let center = (triangle.uvs[0] + triangle.uvs[1] + triangle.uvs[2]) / 3.0;
        center.cmpge(min).all() && center.cmple(max).all()
    });
    if cage.is_empty() {
        return Err(TextureTransferError::NoUVs);
    }

    let mut mesh_min = Vec3::splat(f32::INFINITY);
    let mut mesh_max = Vec3::splat(f32::NEG_INFINITY);
    for triangle in &inputs.target_triangles {
        for position in triangle.positions {
            if position.is_finite() {
                mesh_min = mesh_min.min(position);
                mesh_max = mesh_max.max(position);
            }
        }
    }
    let mesh_size = mesh_max - mesh_min;
    let scale = Vec3::new(
        if mesh_size.x.abs() > 1e-9 && inputs.part_size.x.is_finite() {
            inputs.part_size.x / mesh_size.x
        } else {
            1.0
        },
        if mesh_size.y.abs() > 1e-9 && inputs.part_size.y.is_finite() {
            inputs.part_size.y / mesh_size.y
        } else {
            1.0
        },
        if mesh_size.z.abs() > 1e-9 && inputs.part_size.z.is_finite() {
            inputs.part_size.z / mesh_size.z
        } else {
            1.0
        },
    );

    let centres: Vec<Vec3> = cage
        .iter()
        .map(|t| (t.positions[0] + t.positions[1] + t.positions[2]) / 3.0)
        .collect();
    let ranks = cage_seam_ranks(&centres);
    let unbounded = !inputs.uv_min.is_finite() && !inputs.uv_max.is_finite();
    let mut prepared = EditableMesh::new(false);
    for triangle in &inputs.target_triangles {
        if !triangle.positions.iter().all(|p| p.is_finite()) {
            continue;
        }
        let mut uvs = [Vec2::ZERO; 3];
        let mut covered = true;
        for (index, position) in triangle.positions.iter().enumerate() {
            let Some(uv) = nearest_cage_uv(*position, &cage, &ranks) else {
                covered = false;
                break;
            };
            uvs[index] = (uv - window) / span;
        }
        let outside = |uv: &Vec2| {
            uv.cmplt(Vec2::splat(-1e-4)).any() || uv.cmpgt(Vec2::splat(1.0 + 1e-4)).any()
        };
        if !covered || (unbounded && uvs.iter().any(outside)) {
            continue;
        }
        let vertices = triangle.positions.map(|p| p * scale);
        let mut ids = [0i64; 3];
        for (index, position) in vertices.iter().enumerate() {
            ids[index] = prepared
                .add_vertex(*position)
                .map_err(|_| TextureTransferError::NoProjectedGeometry)?;
        }
        let face = prepared
            .add_face(&ids)
            .map_err(|_| TextureTransferError::NoProjectedGeometry)?;
        let mut uv_ids = [0i64; 3];
        for (index, uv) in uvs.iter().enumerate() {
            uv_ids[index] = prepared
                .add_uv(*uv)
                .map_err(|_| TextureTransferError::NoProjectedGeometry)?;
        }
        prepared
            .set_face_uvs(face, &uv_ids)
            .map_err(|_| TextureTransferError::NoProjectedGeometry)?;
        let mut normal_ids = [0i64; 3];
        for (index, normal) in triangle.normals.iter().enumerate() {
            normal_ids[index] = prepared
                .add_normal(Some(*normal))
                .map_err(|_| TextureTransferError::NoProjectedGeometry)?;
        }
        prepared
            .set_face_normals(face, &normal_ids)
            .map_err(|_| TextureTransferError::NoProjectedGeometry)?;
    }
    if prepared.face_ids().next().is_none() {
        return Err(TextureTransferError::NoProjectedGeometry);
    }
    Ok(prepared)
}

impl Dom {
    pub fn asset_mesh(&self, uri: &str) -> Option<&EditableMesh> {
        self.asset_meshes.get(uri)
    }

    pub fn keep_asset_mesh(&mut self, uri: String, mesh: EditableMesh) {
        self.asset_meshes.insert(uri, mesh);
    }

    fn source_mesh(&self, source: &MeshSource) -> Option<&EditableMesh> {
        match source {
            MeshSource::Object(id) => self
                .editable_mesh(*id)
                .filter(|_| self.is_a(*id, "EditableMesh")),
            MeshSource::Asset(uri) => self.asset_mesh(uri),
        }
    }

    pub fn prepare_texture_transfer(&mut self, id: InstanceId) -> Result<(), TextureTransferError> {
        let inputs = self.texture_transfer_inputs(id)?;
        let mesh = build_projection(&inputs)?;
        self.texture_transfers
            .insert(id, PreparedProjection { inputs, mesh });
        Ok(())
    }

    pub fn texture_transfer_mesh(
        &self,
        id: InstanceId,
    ) -> Result<EditableMesh, TextureTransferError> {
        let Some(prepared) = self.texture_transfers.get(&id) else {
            return Err(TextureTransferError::NotPrepared);
        };
        match self.texture_transfer_inputs(id) {
            Ok(inputs) if inputs == prepared.inputs => Ok(prepared.mesh.clone()),
            _ => Err(TextureTransferError::Invalidated),
        }
    }

    fn texture_transfer_inputs(
        &self,
        id: InstanceId,
    ) -> Result<TransferInputs, TextureTransferError> {
        if self.get(id).is_none() || self.is_destroyed(id) {
            return Err(TextureTransferError::Destroyed);
        }
        if !self.is_a(id, "WrapTextureTransfer") {
            return Err(TextureTransferError::NotATextureTransfer);
        }
        let decal = match self.parent(id) {
            None => {
                return Err(TextureTransferError::InvalidHierarchy(
                    "PrepareProjectionMeshDataAsync: Expected a Decal on a MeshPart with mesh content and a valid WrapTarget in a DataModel.",
                ));
            }
            Some(parent) if self.is_a(parent, "Decal") => parent,
            Some(_) => {
                return Err(TextureTransferError::InvalidHierarchy(
                    "WrapTextureTransfer must be parented to a Decal",
                ));
            }
        };
        let mesh_part = self
            .parent(decal)
            .filter(|&parent| self.is_a(parent, "MeshPart"))
            .ok_or(TextureTransferError::InvalidHierarchy(
                "WrapTextureTransfer's Decal must be parented to a MeshPart",
            ))?;
        let target_mesh = self
            .local_content_object(mesh_part, "MeshContent", "MeshPart.MeshContent")?
            .ok_or(TextureTransferError::MissingContent("MeshPart.MeshContent"))?;
        if self.source_mesh(&target_mesh).is_none() {
            return Err(TextureTransferError::MissingContent("MeshPart.MeshContent"));
        }
        let wrap_target = self
            .find_first_child_of_class(mesh_part, "WrapTarget")
            .ok_or(TextureTransferError::InvalidHierarchy(
                "MeshPart has no WrapTarget child",
            ))?;
        let cage_mesh = self
            .local_content_object(wrap_target, "CageMeshContent", "WrapTarget.CageMeshContent")?
            .ok_or(TextureTransferError::MissingContent(
                "WrapTarget.CageMeshContent",
            ))?;
        if self.source_mesh(&cage_mesh).is_none() {
            return Err(TextureTransferError::MissingContent(
                "WrapTarget.CageMeshContent",
            ));
        }
        let reference_mesh = self.local_content_object(
            id,
            "ReferenceCageMeshContent",
            "WrapTextureTransfer.ReferenceCageMeshContent",
        )?;
        if let Some(reference) = &reference_mesh
            && self.source_mesh(reference).is_none()
        {
            return Err(TextureTransferError::MissingContent(
                "WrapTextureTransfer.ReferenceCageMeshContent",
            ));
        }
        let uv_min = self.bounded_vector2_property(id, "UVMinBound", Vec2::splat(f32::INFINITY));
        let uv_max =
            self.bounded_vector2_property(id, "UVMaxBound", Vec2::splat(f32::NEG_INFINITY));
        let part_size = match self.property_by_name(mesh_part, "Size") {
            Some(Value::Vector3(v)) => v.0,
            _ => Vec3::ONE,
        };
        let target_triangles = self
            .source_mesh(&target_mesh)
            .map(EditableMesh::triangles)
            .unwrap_or_default();
        let cage_triangles = self
            .source_mesh(&cage_mesh)
            .map(EditableMesh::triangles)
            .unwrap_or_default();
        let reference_triangles = reference_mesh
            .as_ref()
            .and_then(|reference| self.source_mesh(reference))
            .map(EditableMesh::triangles);
        Ok(TransferInputs {
            transfer: id,
            decal,
            mesh_part,
            target_mesh,
            wrap_target,
            cage_mesh,
            reference_mesh,
            uv_min,
            uv_max,
            part_size,
            target_triangles,
            cage_triangles,
            reference_triangles,
        })
    }

    fn local_content_object(
        &self,
        id: InstanceId,
        property: &str,
        label: &'static str,
    ) -> Result<Option<MeshSource>, TextureTransferError> {
        match self.property_by_name(id, property) {
            Some(Value::Content(content)) => {
                if let Some(reference) = content.as_object() {
                    let object = content_object_id(&reference)
                        .ok_or(TextureTransferError::UnsupportedContent(label))?;
                    if self.get(object).is_none() || self.is_destroyed(object) {
                        return Err(TextureTransferError::MissingContent(label));
                    }
                    Ok(Some(MeshSource::Object(object)))
                } else if let Some(uri) = content.as_uri().filter(|uri| !uri.is_empty()) {
                    self.asset_mesh(uri)
                        .map(|_| Some(MeshSource::Asset(uri.to_owned())))
                        .ok_or(TextureTransferError::UnsupportedContent(label))
                } else {
                    Ok(None)
                }
            }
            _ => Ok(None),
        }
    }

    fn bounded_vector2_property(&self, id: InstanceId, name: &str, unset: Vec2) -> Vec2 {
        let Some(property) = self.property_id(id, name) else {
            return unset;
        };
        if !self.is_set(id, property) {
            return unset;
        }
        match self.property(id, property) {
            Some(Value::Vector2(v)) => v.0,
            _ => unset,
        }
    }
}

#[cfg(test)]
mod tests;
