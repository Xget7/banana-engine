//! Skeletons and FACS poses: bones, per-vertex skinning and facial poses
//! attached to virtual bones.

use super::*;

impl EditableMesh {
    fn validate_bone_name(&self, name: &str, except: Option<i64>) -> Result<(), MeshError> {
        if name.chars().count() > MAX_BONE_NAME {
            return Err(MeshError::invalid(format!(
                "Bone names can be at most {MAX_BONE_NAME} characters"
            )));
        }
        if self
            .bones
            .iter()
            .any(|(&id, bone)| Some(id) != except && bone.name == name)
        {
            return Err(MeshError::invalid(format!(
                "A bone named \"{name}\" already exists"
            )));
        }
        Ok(())
    }

    pub fn add_bone(
        &mut self,
        name: String,
        parent: Option<i64>,
        cframe: CFrame,
        is_virtual: bool,
    ) -> Result<i64, MeshError> {
        if self.fixed_size {
            return Err(MeshError::FixedSize);
        }
        if self.bones.len() >= MAX_BONES as usize {
            return Err(MeshError::Limit {
                limit: MAX_BONES,
                element: "bones",
            });
        }
        self.validate_bone_name(&name, None)?;
        if let Some(parent) = parent {
            self.check_bone(parent)?;
        }
        let id = self.next.alloc(IdKind::Bone).ok_or(MeshError::Limit {
            limit: MAX_BONES,
            element: "bones",
        })?;
        self.bones.insert(
            id,
            Bone {
                name,
                parent,
                cframe,
                is_virtual,
            },
        );
        let first_real = self.virtual_bones();
        self.bone_order.push(id);
        if is_virtual {
            let last = self.bone_order.len() - 1;
            self.bone_order.swap(first_real, last);
        }
        Ok(id)
    }

    fn virtual_bones(&self) -> usize {
        self.bone_order
            .iter()
            .take_while(|id| self.bones[id].is_virtual)
            .count()
    }

    fn list_bone_as(&mut self, bone_id: i64, is_virtual: bool) {
        let virtual_count = self.virtual_bones();
        let Some(at) = self.bone_order.iter().position(|&id| id == bone_id) else {
            return;
        };
        match (at < virtual_count, is_virtual) {
            (false, true) => self.bone_order.swap(at, virtual_count),
            (true, false) => self.bone_order.swap(at, virtual_count - 1),
            _ => {}
        }
    }

    pub fn remove_bone(&mut self, bone_id: i64) -> Result<(), MeshError> {
        self.check_bone(bone_id)?;
        if self.fixed_size {
            return Err(MeshError::FixedSize);
        }
        self.list_bone_as(bone_id, false);
        self.bone_order
            .iter()
            .position(|&id| id == bone_id)
            .map(|at| self.bone_order.swap_remove(at));
        self.bones.remove(&bone_id);
        for bone in self.bones.values_mut() {
            if bone.parent == Some(bone_id) {
                bone.parent = None;
            }
        }
        for skinning in self.skinning.values_mut() {
            let mut kept_bones = Vec::with_capacity(skinning.bones.len());
            let mut kept_weights = Vec::with_capacity(skinning.weights.len());
            for (i, &id) in skinning.bones.iter().enumerate() {
                if id != bone_id {
                    kept_bones.push(id);
                    kept_weights.push(skinning.weights.get(i).copied().unwrap_or(0.0));
                }
            }
            skinning.bones = kept_bones;
            skinning.weights = kept_weights;
        }
        for pose in self.facs_poses.values_mut() {
            pose.remove(&bone_id);
        }
        self.facs_poses.retain(|_, pose| !pose.is_empty());
        for pose in self.facs_correctives.values_mut() {
            pose.remove(&bone_id);
        }
        self.facs_correctives.retain(|_, pose| !pose.is_empty());
        Ok(())
    }

    pub fn get_bone_by_name(&self, name: &str) -> Result<i64, MeshError> {
        self.bones
            .iter()
            .find(|(_, bone)| bone.name == name)
            .map(|(&id, _)| id)
            .ok_or_else(|| MeshError::invalid(format!("No bone named \"{name}\"")))
    }

    pub fn get_bones(&self) -> Vec<i64> {
        self.bone_order.clone()
    }

    pub fn get_bone_name(&self, bone_id: i64) -> Result<String, MeshError> {
        self.check_bone(bone_id)?;
        Ok(self.bones[&bone_id].name.clone())
    }

    pub fn set_bone_name(&mut self, bone_id: i64, name: String) -> Result<(), MeshError> {
        self.check_bone(bone_id)?;
        self.validate_bone_name(&name, Some(bone_id))?;
        if let Some(bone) = self.bones.get_mut(&bone_id) {
            bone.name = name;
        }
        Ok(())
    }

    pub fn get_bone_cframe(&self, bone_id: i64) -> Result<CFrame, MeshError> {
        self.check_bone(bone_id)?;
        Ok(self.bones[&bone_id].cframe)
    }

    pub fn set_bone_cframe(&mut self, bone_id: i64, cframe: CFrame) -> Result<(), MeshError> {
        self.check_bone(bone_id)?;
        if let Some(bone) = self.bones.get_mut(&bone_id) {
            bone.cframe = cframe;
        }
        Ok(())
    }

    pub fn get_bone_is_virtual(&self, bone_id: i64) -> Result<bool, MeshError> {
        self.check_bone(bone_id)?;
        Ok(self.bones[&bone_id].is_virtual)
    }

    pub fn set_bone_is_virtual(&mut self, bone_id: i64, is_virtual: bool) -> Result<(), MeshError> {
        self.check_bone(bone_id)?;
        self.list_bone_as(bone_id, is_virtual);
        if let Some(bone) = self.bones.get_mut(&bone_id) {
            bone.is_virtual = is_virtual;
        }
        Ok(())
    }

    pub fn get_bone_parent(&self, bone_id: i64) -> Result<Option<i64>, MeshError> {
        self.check_bone(bone_id)?;
        Ok(self.bones[&bone_id].parent)
    }

    pub fn set_bone_parent(&mut self, bone_id: i64, parent: Option<i64>) -> Result<(), MeshError> {
        self.check_bone(bone_id)?;
        if let Some(parent) = parent {
            self.check_bone(parent)?;
            if parent == bone_id {
                return Err(MeshError::invalid("A bone cannot be its own parent"));
            }
            let mut current = Some(parent);
            while let Some(id) = current {
                if id == bone_id {
                    return Err(MeshError::invalid(
                        "Setting this parent would create a cycle in the bone hierarchy",
                    ));
                }
                current = self.bones.get(&id).and_then(|bone| bone.parent);
            }
        }
        if let Some(bone) = self.bones.get_mut(&bone_id) {
            bone.parent = parent;
        }
        Ok(())
    }

    pub fn get_vertex_bones(&self, vertex_id: i64) -> Result<Vec<i64>, MeshError> {
        self.check_vertex(vertex_id)?;
        Ok(self
            .skinning
            .get(&vertex_id)
            .map(|s| s.bones.clone())
            .unwrap_or_default())
    }

    pub fn set_vertex_bones(&mut self, vertex_id: i64, bone_ids: &[i64]) -> Result<(), MeshError> {
        self.check_vertex(vertex_id)?;
        if bone_ids.len() > 4 {
            return Err(MeshError::invalid(
                "A vertex can be influenced by at most 4 bones",
            ));
        }
        for &bone in bone_ids {
            self.check_bone(bone)?;
        }
        for i in 0..bone_ids.len() {
            for j in (i + 1)..bone_ids.len() {
                if bone_ids[i] == bone_ids[j] {
                    return Err(MeshError::invalid("Duplicate bone ID for a vertex"));
                }
            }
        }
        if bone_ids.is_empty() {
            self.skinning.remove(&vertex_id);
        } else {
            self.skinning.insert(
                vertex_id,
                Skinning {
                    bones: bone_ids.to_vec(),
                    weights: vec![0.0; bone_ids.len()],
                },
            );
        }
        Ok(())
    }

    pub fn get_vertex_bone_weights(&self, vertex_id: i64) -> Result<Vec<f32>, MeshError> {
        self.check_vertex(vertex_id)?;
        Ok(self
            .skinning
            .get(&vertex_id)
            .map(|s| s.weights.clone())
            .unwrap_or_default())
    }

    pub fn set_vertex_bone_weights(
        &mut self,
        vertex_id: i64,
        weights: &[f32],
    ) -> Result<(), MeshError> {
        self.check_vertex(vertex_id)?;
        let bones = self
            .skinning
            .get(&vertex_id)
            .map(|s| s.bones.len())
            .unwrap_or(0);
        if weights.len() != bones {
            return Err(MeshError::invalid(format!(
                "Expected {bones} bone weights, got {}",
                weights.len()
            )));
        }
        if weights
            .iter()
            .any(|w| !w.is_finite() || !(0.0..=1.0).contains(w))
        {
            return Err(MeshError::invalid("Bone weights must be between 0 and 1"));
        }
        if let Some(skinning) = self.skinning.get_mut(&vertex_id) {
            skinning.weights = weights
                .iter()
                .map(|&weight| Self::quantize(weight))
                .collect();
        } else if !weights.is_empty() {
            return Err(MeshError::invalid(
                "Call SetVertexBones before SetVertexBoneWeights",
            ));
        }
        Ok(())
    }

    fn validate_facs_bones(&self, pairs: &[(i64, CFrame)]) -> Result<(), MeshError> {
        for &(bone_id, _) in pairs {
            self.check_bone(bone_id)?;
            if !self.bones[&bone_id].is_virtual {
                return Err(MeshError::NotVirtual {
                    name: self.bones[&bone_id].name.clone(),
                    id: bone_id,
                });
            }
        }
        for i in 0..pairs.len() {
            for j in (i + 1)..pairs.len() {
                if pairs[i].0 == pairs[j].0 {
                    return Err(MeshError::invalid(format!(
                        "Bone {} is listed more than once in a FACS pose",
                        self.id_debug_string(pairs[i].0)
                            .unwrap_or_else(|_| pairs[i].0.to_string())
                    )));
                }
            }
        }
        Ok(())
    }

    pub fn get_facs_poses(&self) -> Vec<u32> {
        self.facs_poses.keys().copied().collect()
    }

    pub fn get_facs_pose(&self, action: u32) -> Vec<(i64, CFrame)> {
        self.facs_poses
            .get(&action)
            .map(|pose| pose.iter().map(|(&id, &c)| (id, c)).collect())
            .unwrap_or_default()
    }

    pub fn set_facs_pose(&mut self, action: u32, pairs: &[(i64, CFrame)]) -> Result<(), MeshError> {
        self.validate_facs_bones(pairs)?;
        if pairs.is_empty() {
            self.facs_poses.remove(&action);
        } else {
            self.facs_poses
                .insert(action, pairs.iter().map(|&(id, c)| (id, c)).collect());
        }
        Ok(())
    }

    pub fn set_facs_bone_pose(
        &mut self,
        action: u32,
        bone_id: i64,
        cframe: CFrame,
    ) -> Result<(), MeshError> {
        self.validate_facs_bones(&[(bone_id, cframe)])?;
        self.facs_poses
            .entry(action)
            .or_default()
            .insert(bone_id, cframe);
        Ok(())
    }

    fn canonical_actions(actions: &[u32]) -> Result<Vec<u32>, MeshError> {
        if !(actions.len() == 2 || actions.len() == 3) {
            return Err(MeshError::invalid(
                "A FACS corrective pose is identified by 2 or 3 action units",
            ));
        }
        let mut sorted = actions.to_vec();
        sorted.sort_unstable();
        for pair in sorted.windows(2) {
            if pair[0] == pair[1] {
                return Err(MeshError::invalid(
                    "A FACS corrective pose lists an action unit more than once",
                ));
            }
        }
        Ok(sorted)
    }

    pub fn get_facs_corrective_poses(&self) -> Vec<Vec<u32>> {
        self.facs_correctives.keys().cloned().collect()
    }

    pub fn get_facs_corrective_pose(
        &self,
        actions: &[u32],
    ) -> Result<Vec<(i64, CFrame)>, MeshError> {
        let key = Self::canonical_actions(actions)?;
        Ok(self
            .facs_correctives
            .get(&key)
            .map(|pose| pose.iter().map(|(&id, &c)| (id, c)).collect())
            .unwrap_or_default())
    }

    pub fn set_facs_corrective_pose(
        &mut self,
        actions: &[u32],
        pairs: &[(i64, CFrame)],
    ) -> Result<(), MeshError> {
        let key = Self::canonical_actions(actions)?;
        self.validate_facs_bones(pairs)?;
        if pairs.is_empty() {
            self.facs_correctives.remove(&key);
        } else {
            self.facs_correctives
                .insert(key, pairs.iter().map(|&(id, c)| (id, c)).collect());
        }
        Ok(())
    }
}
