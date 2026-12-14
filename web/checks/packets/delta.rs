// Included only in the private copy of rook_render::remote. Everything
// outside the two journalled lists keeps its normal representation.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Delta {
    poses: Vec<(glam::Vec3, glam::Mat3)>,
    lights: Option<(usize, Vec<LocalLight>)>,
}

impl RemoteFrame {
    pub fn thin(&mut self, previous: &mut (usize, usize)) -> Delta {
        let mut delta = Delta::default();
        let patch = &mut self.scene;
        if let SceneChange::Parts { changed, moved, .. } = &self.changes.change
            && !moved.is_empty()
            && patch.entries.len() == changed.len() + moved.len()
            && moved.iter().all(|&i| i < previous.0)
        {
            // A change and a move in the same frame can touch the same
            // entry. Its previous appearance cannot stand in for the new one.
            let rewritten = changed.iter().copied().collect::<FxHashSet<_>>();
            let tail = &patch.entries[changed.len()..];
            if tail
                .iter()
                .zip(moved)
                .all(|((i, _), j)| i == j && !rewritten.contains(i))
            {
                delta.poses = tail.iter().map(|(_, p)| (p.position, p.rotation)).collect();
                patch.entries.truncate(changed.len());
            }
        }
        previous.0 = patch.parts;
        if let Some(lights) = &patch.lights {
            let len = lights.len();
            let ids = &self.changes.lights;
            if !matches!(self.changes.change, SceneChange::Full)
                && len == previous.1
                && !ids.is_empty()
                && ids.len() < len
                && ids.iter().all(|&i| i < len)
            {
                delta.lights = Some((len, ids.iter().map(|&i| lights[i]).collect()));
                patch.lights = None;
            }
            previous.1 = len;
        }
        delta
    }

    // Rebuild the original patch before applying it. A rejected frame
    // never writes to the scene and the receiver can request a fresh tape.
    pub fn restore(&mut self, delta: Delta, base: &Scene) -> Result<(), &'static str> {
        if !delta.poses.is_empty() {
            let SceneChange::Parts { moved, changed, .. } = &self.changes.change else {
                return Err("poses without movement");
            };
            if moved.len() != delta.poses.len() || self.scene.entries.len() != changed.len() {
                return Err("wrong number of poses");
            }
            self.scene.entries.reserve(moved.len());
            for (&i, (position, rotation)) in moved.iter().zip(delta.poses) {
                let mut part = *base.parts.get(i).ok_or("missing pose base")?;
                if i >= self.scene.parts {
                    return Err("invalid pose index");
                }
                part.position = position;
                part.rotation = rotation;
                self.scene.entries.push((i, part));
            }
        }
        if let Some((len, lights)) = delta.lights {
            if self.scene.lights.is_some()
                || base.lights.len() != len
                || self.changes.lights.len() != lights.len()
                || lights.is_empty()
            {
                return Err("invalid light base");
            }
            let mut list = base.lights.clone();
            for (&i, light) in self.changes.lights.iter().zip(lights) {
                *list.get_mut(i).ok_or("invalid light index")? = light;
            }
            self.scene.lights = Some(list);
        }
        Ok(())
    }
}
