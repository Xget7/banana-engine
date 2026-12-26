use super::*;

#[derive(Debug, Default)]
pub(crate) struct AttributeRefs {
    holders: FxHashSet<InstanceId>,
    local: FxHashMap<RemoteRef, InstanceId>,
    remote: FxHashMap<InstanceId, RemoteRef>,
}

fn is_reference(value: &Value) -> bool {
    matches!(value, Value::Ref(Some(_)) | Value::RemoteRef(_))
}

impl Dom {
    pub fn attribute(&self, id: InstanceId, name: &str) -> Option<&Value> {
        self.slot(id)?.attributes.get(name)
    }

    pub fn set_attribute(
        &mut self,
        id: InstanceId,
        name: &str,
        value: Option<Value>,
    ) -> Result<(), DomError> {
        debug_assert!(!value.as_ref().is_some_and(is_reference));
        self.write_attribute(id, name, value)
    }

    pub fn set_reference_attribute(
        &mut self,
        id: InstanceId,
        name: &str,
        value: Value,
    ) -> Result<(), DomError> {
        self.write_attribute(id, name, Some(value))?;
        self.attribute_refs.holders.insert(id);
        Ok(())
    }

    pub fn load_attribute(&mut self, id: InstanceId, name: &str, value: Value) {
        let refers = is_reference(&value);
        let Ok(inst) = self.inst_mut(id) else {
            return;
        };
        inst.attributes.insert(name.to_owned(), value);
        if refers {
            self.attribute_refs.holders.insert(id);
        }
    }

    pub fn attribute_target(&self, value: &Value) -> Option<InstanceId> {
        match value {
            Value::Ref(Some(r)) => {
                let id = InstanceId::from_ref(*r);
                self.slot(id).map(|_| id)
            }
            Value::RemoteRef(remote) => self.attribute_refs.local.get(remote).copied(),
            _ => None,
        }
    }

    pub fn map_remote(&mut self, remote: RemoteRef, local: InstanceId) {
        if let Some(old) = self.attribute_refs.local.insert(remote, local) {
            self.attribute_refs.remote.remove(&old);
        }
        self.attribute_refs.remote.insert(local, remote);
    }

    pub fn attribute_holders(&self, id: InstanceId) -> impl Iterator<Item = InstanceId> + '_ {
        (self.attribute_refs.holders.iter().copied())
            .filter(move |&holder| self.attribute_targets(holder).any(|target| target == id))
    }

    pub(crate) fn attribute_targets(
        &self,
        holder: InstanceId,
    ) -> impl Iterator<Item = InstanceId> + '_ {
        (self.instances.get(holder).into_iter())
            .flat_map(|inst| inst.attributes.values())
            .filter_map(|value| self.attribute_target(value))
    }

    pub(crate) fn holders_by_attribute(&self) -> FxHashMap<InstanceId, Vec<InstanceId>> {
        let mut out: FxHashMap<InstanceId, Vec<InstanceId>> = FxHashMap::default();
        for &holder in &self.attribute_refs.holders {
            for target in self.attribute_targets(holder) {
                out.entry(target).or_default().push(holder);
            }
        }
        out
    }

    pub(crate) fn clone_attribute_refs(&mut self, map: &FxHashMap<InstanceId, InstanceId>) {
        if self.attribute_refs.holders.is_empty() {
            return;
        }
        for (source, &copy) in map {
            if !self.attribute_refs.holders.contains(source) {
                continue;
            }
            let mapped: Vec<Option<InstanceId>> = (self.instances[copy].attributes.values())
                .map(|v| self.attribute_target(v).and_then(|t| map.get(&t)).copied())
                .collect();
            for (value, mapped) in (self.instances[copy].attributes.values_mut()).zip(mapped) {
                if let Some(mapped) = mapped {
                    *value = Value::Ref(Some(mapped.to_ref()));
                }
            }
            self.attribute_refs.holders.insert(copy);
        }
    }

    pub(crate) fn forget_attribute_refs(&mut self, id: InstanceId) {
        self.attribute_refs.holders.remove(&id);
        if let Some(remote) = self.attribute_refs.remote.remove(&id) {
            self.attribute_refs.local.remove(&remote);
        }
    }

    #[inline(always)]
    fn write_attribute(
        &mut self,
        id: InstanceId,
        name: &str,
        value: Option<Value>,
    ) -> Result<(), DomError> {
        let attrs = &mut self.inst_mut(id)?.attributes;
        let changed = match value {
            Some(v) => attrs.insert(name.to_owned(), v),
            None => attrs.remove(name),
        };
        if changed {
            self.journal.push(Change::Attribute {
                id,
                name: name.to_owned(),
            });
        }
        Ok(())
    }

    pub fn has_tag(&self, id: InstanceId, tag: &str) -> bool {
        self.instances
            .get(id)
            .is_some_and(|i| i.tags.iter().any(|t| t == tag))
    }

    pub fn add_tag(&mut self, id: InstanceId, tag: &str) -> Result<(), DomError> {
        let tags = &mut self.inst_mut(id)?.tags;
        if !tags.iter().any(|t| t == tag) {
            tags.push(tag.to_owned());
            self.tagged.entry(tag.to_owned()).or_default().insert(id);
            self.journal.push(Change::TagAdded {
                id,
                tag: tag.to_owned(),
            });
            self.note_tag_presence(id, tag, true);
        }
        Ok(())
    }

    pub fn remove_tag(&mut self, id: InstanceId, tag: &str) -> Result<(), DomError> {
        let tags = &mut self.inst_mut(id)?.tags;
        if let Some(pos) = tags.iter().position(|t| t == tag) {
            tags.remove(pos);
            self.untag(id, tag);
            self.journal.push(Change::TagRemoved {
                id,
                tag: tag.to_owned(),
            });
            self.note_tag_presence(id, tag, false);
        }
        Ok(())
    }

    /// Give `id` exactly `tags` without journaling it: an instance being
    /// made (loaded from a file, a clone, a replicated copy).
    pub fn set_tags(&mut self, id: InstanceId, tags: Vec<String>) -> Result<(), DomError> {
        let old = std::mem::take(&mut self.inst_mut(id)?.tags);
        self.untag_all(id, &old);
        for tag in &tags {
            self.tagged.entry(tag.clone()).or_default().insert(id);
        }
        self.inst_mut(id)?.tags = tags;
        Ok(())
    }

    /// The instances in the DataModel with `tag`, in id order (Studio's
    /// order follows neither the tree nor tagging, so scripts can't rely
    /// on one).
    pub fn tagged(&self, tag: &str) -> Vec<InstanceId> {
        let Some(ids) = self.tagged.get(tag) else {
            return Vec::new();
        };
        let mut out: Vec<InstanceId> = (ids.iter().copied())
            .filter(|&id| self.in_data_model(id))
            .collect();
        out.sort_unstable();
        out
    }

    /// Whether an instance in the DataModel has this tag.
    pub fn tag_in_use(&self, tag: &str) -> bool {
        (self.tagged.get(tag)).is_some_and(|ids| ids.iter().any(|&id| self.in_data_model(id)))
    }

    /// Every tag an instance in the DataModel has, sorted.
    pub fn all_tags(&self) -> Vec<String> {
        let mut out: Vec<String> = (self.tagged.iter())
            .filter(|(_, ids)| ids.iter().any(|&id| self.in_data_model(id)))
            .map(|(tag, _)| tag.clone())
            .collect();
        out.sort_unstable();
        out
    }

    fn note_tag_presence(&mut self, id: InstanceId, tag: &str, present: bool) {
        if self.in_data_model(id) {
            self.journal.push(Change::TagPresence {
                id,
                tag: tag.to_owned(),
                present,
            });
        }
    }

    fn in_data_model(&self, id: InstanceId) -> bool {
        self.is_ancestor_of(self.root, id)
    }

    fn untag(&mut self, id: InstanceId, tag: &str) {
        if let Some(ids) = self.tagged.get_mut(tag) {
            ids.remove(&id);
            if ids.is_empty() {
                self.tagged.remove(tag);
            }
        }
    }

    pub(crate) fn untag_all(&mut self, id: InstanceId, tags: &[String]) {
        for tag in tags {
            self.untag(id, tag);
        }
    }
}
