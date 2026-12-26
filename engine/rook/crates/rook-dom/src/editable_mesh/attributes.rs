//! Attribute values and per-corner assignment: normals, UVs and colors,
//! and the lookups that report which faces and vertices use an ID.

use super::*;

impl EditableMesh {
    pub fn add_normal(&mut self, normal: Option<Vec3>) -> Result<i64, MeshError> {
        if self.fixed_size {
            return Err(MeshError::FixedSize);
        }
        self.new_normal_raw(normal)
    }

    pub(crate) fn new_normal_raw(&mut self, normal: Option<Vec3>) -> Result<i64, MeshError> {
        let id = self.next.alloc(IdKind::Normal).ok_or(MeshError::Limit {
            limit: u32::MAX,
            element: "normals",
        })?;
        self.normals.insert(id, normal);
        Ok(id)
    }

    pub fn add_uv(&mut self, uv: Vec2) -> Result<i64, MeshError> {
        if self.fixed_size {
            return Err(MeshError::FixedSize);
        }
        self.new_uv_raw(uv)
    }

    pub(crate) fn new_uv_raw(&mut self, uv: Vec2) -> Result<i64, MeshError> {
        let id = self.next.alloc(IdKind::Uv).ok_or(MeshError::Limit {
            limit: u32::MAX,
            element: "UVs",
        })?;
        self.uvs.insert(id, uv);
        Ok(id)
    }

    pub fn add_color(&mut self, color: Color3, alpha: f32) -> Result<i64, MeshError> {
        if self.fixed_size {
            return Err(MeshError::FixedSize);
        }
        self.new_color_raw(color, alpha)
    }

    pub(crate) fn new_color_raw(&mut self, color: Color3, alpha: f32) -> Result<i64, MeshError> {
        let id = self.next.alloc(IdKind::Color).ok_or(MeshError::Limit {
            limit: u32::MAX,
            element: "colors",
        })?;
        self.colors
            .insert(id, (quantize_color(color), Self::quantize(alpha)));
        Ok(id)
    }

    pub fn set_position(&mut self, vertex_id: i64, position: Vec3) -> Result<(), MeshError> {
        self.check_vertex(vertex_id)?;
        if let Some(p) = self.vertices.get_mut(&vertex_id) {
            *p = position;
        }
        Ok(())
    }

    pub fn get_position(&self, vertex_id: i64) -> Result<Vec3, MeshError> {
        self.check_vertex(vertex_id)?;
        Ok(self
            .vertices
            .get(&vertex_id)
            .copied()
            .expect("checked vertex exists"))
    }

    pub fn get_vertices(&self) -> Vec<i64> {
        self.vertices.keys().copied().collect()
    }

    pub fn get_faces(&self) -> Vec<i64> {
        self.faces.keys().copied().collect()
    }

    pub fn get_normals(&self) -> Vec<i64> {
        self.normals.keys().copied().collect()
    }

    pub fn get_uvs(&self) -> Vec<i64> {
        self.uvs.keys().copied().collect()
    }

    pub fn get_colors(&self) -> Vec<i64> {
        self.colors.keys().copied().collect()
    }

    pub fn get_normal(&self, normal_id: i64) -> Result<Vec3, MeshError> {
        self.check_normal(normal_id)?;
        Ok(self.normal_value(normal_id))
    }

    pub fn set_normal(&mut self, normal_id: i64, normal: Vec3) -> Result<(), MeshError> {
        self.check_normal(normal_id)?;
        if let Some(slot) = self.normals.get_mut(&normal_id) {
            *slot = Some(normal);
        }
        Ok(())
    }

    pub fn reset_normal(&mut self, normal_id: i64) -> Result<(), MeshError> {
        self.check_normal(normal_id)?;
        if let Some(slot) = self.normals.get_mut(&normal_id) {
            *slot = None;
        }
        Ok(())
    }

    pub fn get_uv(&self, uv_id: i64) -> Result<Vec2, MeshError> {
        self.check_uv(uv_id)?;
        Ok(self.uvs.get(&uv_id).copied().expect("checked UV exists"))
    }

    pub fn set_uv(&mut self, uv_id: i64, uv: Vec2) -> Result<(), MeshError> {
        self.check_uv(uv_id)?;
        if let Some(slot) = self.uvs.get_mut(&uv_id) {
            *slot = uv;
        }
        Ok(())
    }

    pub fn get_color(&self, color_id: i64) -> Result<Color3, MeshError> {
        self.check_color(color_id)?;
        Ok(self
            .colors
            .get(&color_id)
            .copied()
            .expect("checked color exists")
            .0)
    }

    pub fn get_color_alpha(&self, color_id: i64) -> Result<f32, MeshError> {
        self.check_color(color_id)?;
        Ok(self
            .colors
            .get(&color_id)
            .copied()
            .expect("checked color exists")
            .1)
    }

    pub fn set_color(&mut self, color_id: i64, color: Color3) -> Result<(), MeshError> {
        self.check_color(color_id)?;
        if let Some(slot) = self.colors.get_mut(&color_id) {
            slot.0 = quantize_color(color);
        }
        Ok(())
    }

    pub fn set_color_alpha(&mut self, color_id: i64, alpha: f32) -> Result<(), MeshError> {
        self.check_color(color_id)?;
        if let Some(slot) = self.colors.get_mut(&color_id) {
            slot.1 = Self::quantize(alpha);
        }
        Ok(())
    }

    pub fn get_face_vertices(&self, face_id: i64) -> Result<Vec<i64>, MeshError> {
        self.check_face(face_id)?;
        Ok(self.faces[&face_id].vertices.clone())
    }

    pub fn get_face_normals(&self, face_id: i64) -> Result<Vec<i64>, MeshError> {
        self.check_face(face_id)?;
        Ok(self.faces[&face_id].normals.clone())
    }

    pub fn get_face_uvs(&self, face_id: i64) -> Result<Vec<i64>, MeshError> {
        self.check_face(face_id)?;
        Ok(self.faces[&face_id].uvs.clone())
    }

    pub fn get_face_colors(&self, face_id: i64) -> Result<Vec<i64>, MeshError> {
        self.check_face(face_id)?;
        Ok(self.faces[&face_id].colors.clone())
    }

    pub fn set_face_normals(&mut self, face_id: i64, ids: &[i64]) -> Result<(), MeshError> {
        self.check_face(face_id)?;
        let len = self.faces[&face_id].vertices.len();
        if ids.len() != len {
            return Err(MeshError::invalid(format!(
                "Expected {len} normal IDs, got {}",
                ids.len()
            )));
        }
        for &id in ids {
            self.check_normal(id)?;
        }
        if let Some(face) = self.faces.get_mut(&face_id) {
            face.normals = ids.to_vec();
        }
        Ok(())
    }

    pub fn set_face_uvs(&mut self, face_id: i64, ids: &[i64]) -> Result<(), MeshError> {
        self.check_face(face_id)?;
        let len = self.faces[&face_id].vertices.len();
        if ids.len() != len {
            return Err(MeshError::invalid(format!(
                "Expected {len} UV IDs, got {}",
                ids.len()
            )));
        }
        for &id in ids {
            self.check_uv(id)?;
        }
        if let Some(face) = self.faces.get_mut(&face_id) {
            face.uvs = ids.to_vec();
        }
        Ok(())
    }

    pub fn set_face_colors(&mut self, face_id: i64, ids: &[i64]) -> Result<(), MeshError> {
        self.check_face(face_id)?;
        let len = self.faces[&face_id].vertices.len();
        if ids.len() != len {
            return Err(MeshError::invalid(format!(
                "Expected {len} color IDs, got {}",
                ids.len()
            )));
        }
        for &id in ids {
            self.check_color(id)?;
        }
        if let Some(face) = self.faces.get_mut(&face_id) {
            face.colors = ids.to_vec();
        }
        Ok(())
    }

    pub fn get_vertex_face_normal(&self, vertex_id: i64, face_id: i64) -> Result<i64, MeshError> {
        self.corner_attribute(vertex_id, face_id, IdKind::Normal)
    }

    pub fn get_vertex_face_uv(&self, vertex_id: i64, face_id: i64) -> Result<i64, MeshError> {
        self.corner_attribute(vertex_id, face_id, IdKind::Uv)
    }

    pub fn get_vertex_face_color(&self, vertex_id: i64, face_id: i64) -> Result<i64, MeshError> {
        self.corner_attribute(vertex_id, face_id, IdKind::Color)
    }

    pub(super) fn corner_attribute(
        &self,
        vertex_id: i64,
        face_id: i64,
        kind: IdKind,
    ) -> Result<i64, MeshError> {
        self.check_vertex(vertex_id)?;
        self.check_face(face_id)?;
        let face = &self.faces[&face_id];
        let corner = self.corner(face, vertex_id).ok_or_else(|| {
            MeshError::invalid(format!(
                "Vertex {vertex_id} is not a corner of face {face_id}"
            ))
        })?;
        Ok(match kind {
            IdKind::Normal => face.normals[corner],
            IdKind::Uv => face.uvs[corner],
            IdKind::Color => face.colors[corner],
            _ => unreachable!("only corner attributes"),
        })
    }

    pub fn set_vertex_face_normal(
        &mut self,
        vertex_id: i64,
        face_id: i64,
        normal_id: i64,
    ) -> Result<(), MeshError> {
        self.set_corner_attribute(vertex_id, face_id, IdKind::Normal, normal_id)
    }

    pub fn set_vertex_face_uv(
        &mut self,
        vertex_id: i64,
        face_id: i64,
        uv_id: i64,
    ) -> Result<(), MeshError> {
        self.set_corner_attribute(vertex_id, face_id, IdKind::Uv, uv_id)
    }

    pub fn set_vertex_face_color(
        &mut self,
        vertex_id: i64,
        face_id: i64,
        color_id: i64,
    ) -> Result<(), MeshError> {
        self.set_corner_attribute(vertex_id, face_id, IdKind::Color, color_id)
    }

    pub(crate) fn check_attribute(&self, kind: IdKind, id: i64) -> Result<(), MeshError> {
        match kind {
            IdKind::Vertex => self.check_vertex(id),
            IdKind::Face => self.check_face(id),
            IdKind::Normal => self.check_normal(id),
            IdKind::Uv => self.check_uv(id),
            IdKind::Color => self.check_color(id),
            IdKind::Bone => self.check_bone(id),
        }
    }

    fn set_corner_attribute(
        &mut self,
        vertex_id: i64,
        face_id: i64,
        kind: IdKind,
        attr_id: i64,
    ) -> Result<(), MeshError> {
        self.check_vertex(vertex_id)?;
        self.check_face(face_id)?;
        self.check_attribute(kind, attr_id)?;
        let corner = {
            let face = &self.faces[&face_id];
            self.corner(face, vertex_id).ok_or_else(|| {
                MeshError::invalid(format!(
                    "Vertex {vertex_id} is not a corner of face {face_id}"
                ))
            })?
        };
        if let Some(face) = self.faces.get_mut(&face_id) {
            match kind {
                IdKind::Normal => face.normals[corner] = attr_id,
                IdKind::Uv => face.uvs[corner] = attr_id,
                IdKind::Color => face.colors[corner] = attr_id,
                _ => unreachable!("only corner attributes"),
            }
        }
        Ok(())
    }

    /// Per-corner IDs of `kind` around `vertex_id`, one per referencing
    /// face corner in face and winding order (repeated IDs included).
    pub(crate) fn vertex_corner_attributes(
        &self,
        vertex_id: i64,
        kind: IdKind,
    ) -> Result<Vec<i64>, MeshError> {
        self.check_vertex(vertex_id)?;
        let mut out = Vec::new();
        for face in self.faces.values() {
            for (i, &v) in face.vertices.iter().enumerate() {
                if v != vertex_id {
                    continue;
                }
                out.push(match kind {
                    IdKind::Normal => face.normals[i],
                    IdKind::Uv => face.uvs[i],
                    IdKind::Color => face.colors[i],
                    _ => unreachable!("only attributes"),
                });
            }
        }
        Ok(out)
    }

    pub fn get_vertex_normals(&self, vertex_id: i64) -> Result<Vec<i64>, MeshError> {
        self.vertex_corner_attributes(vertex_id, IdKind::Normal)
    }

    pub fn get_vertex_uvs(&self, vertex_id: i64) -> Result<Vec<i64>, MeshError> {
        self.vertex_corner_attributes(vertex_id, IdKind::Uv)
    }

    pub fn get_vertex_colors(&self, vertex_id: i64) -> Result<Vec<i64>, MeshError> {
        self.vertex_corner_attributes(vertex_id, IdKind::Color)
    }

    /// Faces with a corner whose attribute of `kind` is `attr_id`.
    pub(crate) fn faces_with_attribute(
        &self,
        kind: IdKind,
        attr_id: i64,
    ) -> Result<Vec<i64>, MeshError> {
        self.check_attribute(kind, attr_id)?;
        let mut out = Vec::new();
        for (&face_id, face) in &self.faces {
            let used = match kind {
                IdKind::Vertex => face.vertices.contains(&attr_id),
                IdKind::Normal => face.normals.contains(&attr_id),
                IdKind::Uv => face.uvs.contains(&attr_id),
                IdKind::Color => face.colors.contains(&attr_id),
                IdKind::Face => face_id == attr_id,
                IdKind::Bone => false,
            };
            if used {
                out.push(face_id);
            }
        }
        Ok(out)
    }

    /// Vertices on a corner whose attribute of `kind` is `attr_id`.
    pub(crate) fn vertices_with_attribute(
        &self,
        kind: IdKind,
        attr_id: i64,
    ) -> Result<Vec<i64>, MeshError> {
        self.check_attribute(kind, attr_id)?;
        if kind == IdKind::Vertex {
            return Ok(vec![attr_id]);
        }
        if kind == IdKind::Face {
            return Ok(self.faces[&attr_id].vertices.clone());
        }
        let mut out = Vec::new();
        for &vertex_id in self.vertices.keys() {
            let used = self.faces.values().any(|face| {
                face.vertices.iter().enumerate().any(|(i, &v)| {
                    v == vertex_id
                        && match kind {
                            IdKind::Normal => face.normals[i] == attr_id,
                            IdKind::Uv => face.uvs[i] == attr_id,
                            IdKind::Color => face.colors[i] == attr_id,
                            _ => false,
                        }
                })
            });
            if used {
                out.push(vertex_id);
            }
        }
        Ok(out)
    }

    pub fn get_faces_with_normal(&self, normal_id: i64) -> Result<Vec<i64>, MeshError> {
        self.faces_with_attribute(IdKind::Normal, normal_id)
    }

    pub fn get_faces_with_uv(&self, uv_id: i64) -> Result<Vec<i64>, MeshError> {
        self.faces_with_attribute(IdKind::Uv, uv_id)
    }

    pub fn get_faces_with_color(&self, color_id: i64) -> Result<Vec<i64>, MeshError> {
        self.faces_with_attribute(IdKind::Color, color_id)
    }

    pub fn get_vertices_with_normal(&self, normal_id: i64) -> Result<Vec<i64>, MeshError> {
        self.vertices_with_attribute(IdKind::Normal, normal_id)
    }

    pub fn get_vertices_with_uv(&self, uv_id: i64) -> Result<Vec<i64>, MeshError> {
        self.vertices_with_attribute(IdKind::Uv, uv_id)
    }

    pub fn get_vertices_with_color(&self, color_id: i64) -> Result<Vec<i64>, MeshError> {
        self.vertices_with_attribute(IdKind::Color, color_id)
    }

    /// Deprecated `GetFacesWithAttribute`: any attribute type's ID (or a
    /// vertex ID) maps to the faces using it.
    pub fn get_faces_with_attribute(&self, id: i64) -> Result<Vec<i64>, MeshError> {
        let kind = self
            .existing_kind(id)
            .ok_or_else(|| MeshError::invalid(format!("Invalid mesh ID {id}")))?;
        self.faces_with_attribute(kind, id)
    }

    /// Deprecated `GetVerticesWithAttribute`: a vertex, normal, UV or
    /// color ID maps to the vertices using it; a face ID to its corners.
    pub fn get_vertices_with_attribute(&self, id: i64) -> Result<Vec<i64>, MeshError> {
        let kind = self
            .existing_kind(id)
            .ok_or_else(|| MeshError::invalid(format!("Invalid mesh ID {id}")))?;
        self.vertices_with_attribute(kind, id)
    }

    /// Attributes a new face corner gets for `vertex`: the first existing
    /// face's corner attributes, or fresh auto normal, zero UV and white
    /// color when the vertex belongs to no face yet.
    pub(crate) fn corner_attributes_for(
        &mut self,
        vertex: i64,
    ) -> Result<(i64, i64, i64), MeshError> {
        if let Some(face) = self.first_face_of_vertex(vertex) {
            let i = face
                .vertices
                .iter()
                .position(|&v| v == vertex)
                .expect("found vertex");
            return Ok((face.normals[i], face.uvs[i], face.colors[i]));
        }
        if self.fixed_size {
            return Err(MeshError::FixedSize);
        }
        self.new_corner_attributes()
    }

    pub(super) fn new_corner_attributes(&mut self) -> Result<(i64, i64, i64), MeshError> {
        let normal = self.new_normal_raw(None)?;
        let uv = self.new_uv_raw(Vec2::ZERO)?;
        let color = self.new_color_raw(Color3::new(1.0, 1.0, 1.0), 1.0)?;
        Ok((normal, uv, color))
    }
}

fn quantize_color(color: Color3) -> Color3 {
    Color3::new(
        EditableMesh::quantize(color.r),
        EditableMesh::quantize(color.g),
        EditableMesh::quantize(color.b),
    )
}
