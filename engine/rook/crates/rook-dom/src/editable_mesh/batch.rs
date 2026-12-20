//! Batch operations: create, read, write and remove several elements in
//! one call. Array lengths are checked first; writes then apply in order
//! and stop at the first invalid element, keeping earlier writes (the
//! Creator Hub's batching rule), while removals are all-or-nothing.

use super::*;

fn attr_kind(attr: MeshAttr) -> Option<IdKind> {
    match attr {
        MeshAttr::Vertex => Some(IdKind::Vertex),
        MeshAttr::Normal => Some(IdKind::Normal),
        MeshAttr::Color => Some(IdKind::Color),
        MeshAttr::Uv => Some(IdKind::Uv),
        MeshAttr::Face => None,
    }
}

fn unsupported(method: &str, attr: MeshAttr) -> MeshError {
    MeshError::invalid(format!(
        "MeshAttribute.{attr:?} is not supported by {method}"
    ))
}

impl EditableMesh {
    pub fn batch_add_vertices(&mut self, positions: &[Vec3]) -> Result<Vec<i64>, MeshError> {
        if self.fixed_size {
            return Err(MeshError::FixedSize);
        }
        if self.vertices.len() + positions.len() > MAX_VERTICES as usize {
            return Err(MeshError::Limit {
                limit: MAX_VERTICES,
                element: "vertices",
            });
        }
        let mut out = Vec::with_capacity(positions.len());
        for &p in positions {
            out.push(self.add_vertex(p)?);
        }
        Ok(out)
    }

    pub fn batch_add_normals(&mut self, normals: &[Option<Vec3>]) -> Result<Vec<i64>, MeshError> {
        if self.fixed_size {
            return Err(MeshError::FixedSize);
        }
        let mut out = Vec::with_capacity(normals.len());
        for &n in normals {
            out.push(self.add_normal(n)?);
        }
        Ok(out)
    }

    pub fn batch_add_uvs(&mut self, uvs: &[Vec2]) -> Result<Vec<i64>, MeshError> {
        if self.fixed_size {
            return Err(MeshError::FixedSize);
        }
        let mut out = Vec::with_capacity(uvs.len());
        for &uv in uvs {
            out.push(self.add_uv(uv)?);
        }
        Ok(out)
    }

    pub fn batch_add_colors(&mut self, colors: &[(Color3, f32)]) -> Result<Vec<i64>, MeshError> {
        if self.fixed_size {
            return Err(MeshError::FixedSize);
        }
        let mut out = Vec::with_capacity(colors.len());
        for &(color, alpha) in colors {
            out.push(self.add_color(color, alpha)?);
        }
        Ok(out)
    }

    pub fn batch_add_faces(&mut self, faces: &[Vec<i64>]) -> Result<Vec<i64>, MeshError> {
        if self.fixed_size {
            return Err(MeshError::FixedSize);
        }
        let mut triangles = 0u32;
        for face in faces {
            self.validate_face_vertices(face)?;
            triangles += if face.len() == 4 { 2 } else { 1 };
        }
        if self.triangle_count() + triangles > MAX_TRIANGLES {
            return Err(MeshError::Limit {
                limit: MAX_TRIANGLES,
                element: "triangles",
            });
        }
        let mut out = Vec::with_capacity(faces.len());
        for face in faces {
            out.push(self.add_face(face)?);
        }
        Ok(out)
    }

    pub fn batch_remove_faces(&mut self, faces: &[i64]) -> Result<(), MeshError> {
        for &face in faces {
            self.check_face(face)?;
        }
        if self.fixed_size {
            return Err(MeshError::FixedSize);
        }
        let mut unique: Vec<i64> = faces.to_vec();
        unique.sort_unstable();
        unique.dedup();
        for face in unique {
            self.remove_face(face)?;
        }
        Ok(())
    }

    pub fn batch_set_positions(&mut self, ids: &[i64], values: &[Vec3]) -> Result<(), MeshError> {
        if ids.len() != values.len() {
            return Err(MeshError::invalid(
                "ids and values must have the same length",
            ));
        }
        for (&id, &value) in ids.iter().zip(values) {
            self.set_position(id, value)?;
        }
        Ok(())
    }

    pub fn batch_set_normals(&mut self, ids: &[i64], values: &[Vec3]) -> Result<(), MeshError> {
        if ids.len() != values.len() {
            return Err(MeshError::invalid(
                "ids and values must have the same length",
            ));
        }
        for (&id, &value) in ids.iter().zip(values) {
            self.set_normal(id, value)?;
        }
        Ok(())
    }

    pub fn batch_reset_normals(&mut self, ids: &[i64]) -> Result<(), MeshError> {
        for &id in ids {
            self.reset_normal(id)?;
        }
        Ok(())
    }

    pub fn batch_set_uvs(&mut self, ids: &[i64], values: &[Vec2]) -> Result<(), MeshError> {
        if ids.len() != values.len() {
            return Err(MeshError::invalid(
                "ids and values must have the same length",
            ));
        }
        for (&id, &value) in ids.iter().zip(values) {
            self.set_uv(id, value)?;
        }
        Ok(())
    }

    pub fn batch_set_colors(&mut self, ids: &[i64], values: &[Color3]) -> Result<(), MeshError> {
        if ids.len() != values.len() {
            return Err(MeshError::invalid(
                "ids and values must have the same length",
            ));
        }
        for (&id, &value) in ids.iter().zip(values) {
            self.set_color(id, value)?;
        }
        Ok(())
    }

    pub fn batch_set_color_alphas(&mut self, ids: &[i64], values: &[f32]) -> Result<(), MeshError> {
        if ids.len() != values.len() {
            return Err(MeshError::invalid(
                "ids and values must have the same length",
            ));
        }
        for (&id, &value) in ids.iter().zip(values) {
            self.set_color_alpha(id, value)?;
        }
        Ok(())
    }

    pub fn batch_get_positions(&self, ids: &[i64]) -> Result<Vec<Vec3>, MeshError> {
        ids.iter().map(|&id| self.get_position(id)).collect()
    }

    pub fn batch_get_normals(&self, ids: &[i64]) -> Result<Vec<Vec3>, MeshError> {
        ids.iter().map(|&id| self.get_normal(id)).collect()
    }

    pub fn batch_get_uvs(&self, ids: &[i64]) -> Result<Vec<Vec2>, MeshError> {
        ids.iter().map(|&id| self.get_uv(id)).collect()
    }

    pub fn batch_get_colors(&self, ids: &[i64]) -> Result<(Vec<Color3>, Vec<f32>), MeshError> {
        let mut colors = Vec::with_capacity(ids.len());
        let mut alphas = Vec::with_capacity(ids.len());
        for &id in ids {
            colors.push(self.get_color(id)?);
            alphas.push(self.get_color_alpha(id)?);
        }
        Ok((colors, alphas))
    }

    pub fn batch_set_face_attributes(
        &mut self,
        faces: &[i64],
        attrs: &[Vec<i64>],
    ) -> Result<(), MeshError> {
        if faces.len() != attrs.len() {
            return Err(MeshError::invalid(
                "faceIds and attrIdArrays must have the same length",
            ));
        }
        let Some(first) = attrs.iter().flat_map(|a| a.iter()).next().copied() else {
            // No attribute IDs at all: still validate the face IDs.
            for &face in faces {
                self.check_face(face)?;
            }
            return Ok(());
        };
        let kind = self
            .existing_kind(first)
            .ok_or_else(|| MeshError::invalid(format!("Invalid attribute ID {first}")))?;
        if !matches!(
            kind,
            IdKind::Vertex | IdKind::Normal | IdKind::Uv | IdKind::Color
        ) {
            return Err(MeshError::invalid(format!("Invalid attribute ID {first}")));
        }
        for (&face_id, ids) in faces.iter().zip(attrs) {
            self.check_face(face_id)?;
            let corners = self.faces[&face_id].vertices.len();
            if ids.len() != corners {
                return Err(MeshError::invalid(format!(
                    "Face {face_id} has {corners} corners, got {} attribute IDs",
                    ids.len()
                )));
            }
            for &id in ids {
                match self.existing_kind(id) {
                    Some(k) if k == kind => {}
                    Some(k) => {
                        return Err(MeshError::invalid(format!(
                            "Cannot mix {} and {} IDs in one batch",
                            kind.name(),
                            k.name()
                        )));
                    }
                    None => return Err(MeshError::invalid(format!("Invalid attribute ID {id}"))),
                }
            }
            if let Some(face) = self.faces.get_mut(&face_id) {
                match kind {
                    IdKind::Vertex => face.vertices = ids.clone(),
                    IdKind::Normal => face.normals = ids.clone(),
                    IdKind::Uv => face.uvs = ids.clone(),
                    IdKind::Color => face.colors = ids.clone(),
                    _ => unreachable!("checked attribute kind"),
                }
            }
        }
        Ok(())
    }

    pub fn batch_get_face_attributes(
        &self,
        attr: MeshAttr,
        faces: &[i64],
    ) -> Result<Vec<Vec<i64>>, MeshError> {
        let kind = attr_kind(attr).ok_or_else(|| unsupported("BatchGetFaceAttributes", attr))?;
        let mut out = Vec::with_capacity(faces.len());
        for &face_id in faces {
            self.check_face(face_id)?;
            let face = &self.faces[&face_id];
            out.push(match kind {
                IdKind::Vertex => face.vertices.clone(),
                IdKind::Normal => face.normals.clone(),
                IdKind::Color => face.colors.clone(),
                IdKind::Uv => face.uvs.clone(),
                _ => unreachable!("attribute kind"),
            });
        }
        Ok(out)
    }

    pub fn batch_get_vertex_attributes(
        &self,
        attr: MeshAttr,
        vertices: &[i64],
    ) -> Result<Vec<Vec<i64>>, MeshError> {
        let kind = match attr {
            MeshAttr::Face => IdKind::Face,
            MeshAttr::Vertex => return Err(unsupported("BatchGetVertexAttributes", attr)),
            _ => attr_kind(attr).ok_or_else(|| unsupported("BatchGetVertexAttributes", attr))?,
        };
        let mut out = Vec::with_capacity(vertices.len());
        for &vertex in vertices {
            out.push(match kind {
                IdKind::Face => self.get_vertex_faces(vertex)?,
                IdKind::Normal | IdKind::Color | IdKind::Uv => {
                    self.vertex_corner_attributes(vertex, kind)?
                }
                IdKind::Vertex => unreachable!("rejected above"),
                IdKind::Bone => unreachable!("attribute kind"),
            });
        }
        Ok(out)
    }

    pub fn batch_get_vertex_face_attributes(
        &self,
        attr: MeshAttr,
        vertices: &[i64],
        faces: &[i64],
    ) -> Result<Vec<i64>, MeshError> {
        let kind = attr_kind(attr)
            .filter(|k| matches!(k, IdKind::Normal | IdKind::Color | IdKind::Uv))
            .ok_or_else(|| unsupported("BatchGetVertexFaceAttributes", attr))?;
        if vertices.len() != faces.len() {
            return Err(MeshError::invalid(
                "vertexIds and faceIds must have the same length",
            ));
        }
        let mut out = Vec::with_capacity(vertices.len());
        for (&vertex, &face) in vertices.iter().zip(faces) {
            out.push(self.corner_attribute(vertex, face, kind)?);
        }
        Ok(out)
    }

    pub fn batch_set_vertex_face_attributes(
        &mut self,
        vertices: &[i64],
        faces: &[i64],
        attrs: &[i64],
    ) -> Result<(), MeshError> {
        if vertices.len() != faces.len() || vertices.len() != attrs.len() {
            return Err(MeshError::invalid(
                "vertexIds, faceIds and attrIds must have the same length",
            ));
        }
        let Some(&first) = attrs.first() else {
            return Ok(());
        };
        let kind = self
            .existing_kind(first)
            .filter(|k| matches!(k, IdKind::Normal | IdKind::Color | IdKind::Uv))
            .ok_or_else(|| MeshError::invalid(format!("Invalid attribute ID {first}")))?;
        for i in 0..attrs.len() {
            let attr = attrs[i];
            match self.existing_kind(attr) {
                Some(k) if k == kind => {}
                Some(k) => {
                    return Err(MeshError::invalid(format!(
                        "Cannot mix {} and {} IDs in one batch",
                        kind.name(),
                        k.name()
                    )));
                }
                None => return Err(MeshError::invalid(format!("Invalid attribute ID {attr}"))),
            }
            self.check_vertex(vertices[i])?;
            self.check_face(faces[i])?;
            let corner = {
                let face = &self.faces[&faces[i]];
                self.corner(face, vertices[i]).ok_or_else(|| {
                    MeshError::invalid(format!(
                        "Vertex {} is not a corner of face {}",
                        vertices[i], faces[i]
                    ))
                })?
            };
            if let Some(face) = self.faces.get_mut(&faces[i]) {
                match kind {
                    IdKind::Normal => face.normals[corner] = attr,
                    IdKind::Uv => face.uvs[corner] = attr,
                    IdKind::Color => face.colors[corner] = attr,
                    _ => unreachable!("attribute kind"),
                }
            }
        }
        Ok(())
    }
}
