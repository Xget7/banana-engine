use rustc_hash::{FxHashMap, FxHashSet};

use super::*;

/// The client half: which client instance copies which server one.
#[derive(Debug, Default)]
pub struct Sink {
    to_client: FxHashMap<InstanceId, InstanceId>,
    to_server: FxHashMap<InstanceId, InstanceId>,
    /// Server targets of reference properties, by the client property
    /// holding them. Kept while a target leaves what the client sees, so
    /// the property becomes nil then and points at the new client copy if
    /// the target returns (ObjectValue.Value: nil until the referenced
    /// object streams in). A script may also set a reference before
    /// parenting its target (`Player.Character` is set before the
    /// character enters Workspace); that one is nil until it arrives too.
    refs: FxHashMap<(InstanceId, PropertyId), InstanceId>,
    /// The same references by server target.
    refs_for: FxHashMap<InstanceId, FxHashSet<(InstanceId, PropertyId)>>,
    /// Server instances mapped during the current call, whose references
    /// resolve at its end.
    arrived: Vec<InstanceId>,
}

impl Sink {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn client_id(&self, server: InstanceId) -> Option<InstanceId> {
        self.to_client.get(&server).copied()
    }

    pub fn server_id(&self, client: InstanceId) -> Option<InstanceId> {
        self.to_server.get(&client).copied()
    }

    fn map(&mut self, server: InstanceId, client: InstanceId) {
        self.to_client.insert(server, client);
        self.to_server.insert(client, server);
        if self.refs_for.contains_key(&server) {
            self.arrived.push(server);
        }
    }

    fn unregister_ref(&mut self, key: (InstanceId, PropertyId)) -> Option<InstanceId> {
        let old = self.refs.remove(&key)?;
        if let Some(set) = self.refs_for.get_mut(&old) {
            set.remove(&key);
            if set.is_empty() {
                self.refs_for.remove(&old);
            }
        }
        Some(old)
    }

    /// Store a property's value on a client instance, through the
    /// journal or not. References follow the target to its client copy, or
    /// become nil while the target isn't there.
    fn store(
        &mut self,
        client: &mut Dom,
        cid: InstanceId,
        property: PropertyId,
        value: &Value,
        journaled: bool,
    ) {
        let key = (cid, property);
        self.unregister_ref(key);
        let value = match value {
            Value::Ref(Some(target)) => {
                let target = InstanceId::from_ref(*target);
                self.refs.insert(key, target);
                self.refs_for.entry(target).or_default().insert(key);
                Value::Ref(self.client_id(target).map(InstanceId::to_ref))
            }
            other => self.to_client_value(other),
        };
        if journaled {
            warn_failed(
                client.set_property(cid, property, value),
                client,
                cid,
                "setting a property",
            );
        } else {
            client.load_property(cid, property, value);
        }
    }

    fn resolve_arrived(&mut self, client: &mut Dom, journaled: bool) {
        for server in std::mem::take(&mut self.arrived) {
            let Some(keys) = self.refs_for.get(&server).cloned() else {
                continue;
            };
            let Some(target) = self.client_id(server) else {
                continue;
            };
            for key @ (cid, property) in keys {
                if self.refs.get(&key) != Some(&server) || client.is_destroyed(cid) {
                    continue;
                }
                let value = Value::Ref(Some(target.to_ref()));
                if journaled {
                    let result = client.set_property(cid, property, value);
                    warn_failed(result, client, cid, "setting a reference");
                } else {
                    client.load_property(cid, property, value);
                }
            }
        }
    }

    /// References to server `target` from holders that remain on the
    /// client become nil when `target` leaves what the client sees. With
    /// `keep`, the reference is remembered for when the target returns.
    fn clear_refs_to(
        &mut self,
        client: &mut Dom,
        target: InstanceId,
        client_target: Option<InstanceId>,
        keep: bool,
    ) {
        let keys: Vec<(InstanceId, PropertyId)> = (self.refs_for.get(&target))
            .into_iter()
            .flatten()
            .copied()
            .collect();
        for key @ (cid, property) in keys {
            if let Some(client_target) = client_target
                && !client.is_destroyed(cid)
                && client.property(cid, property) == Some(Value::Ref(Some(client_target.to_ref())))
            {
                warn_failed(
                    client.set_property(cid, property, Value::Ref(None)),
                    client,
                    cid,
                    "clearing a reference",
                );
            }
            if !keep {
                self.unregister_ref(key);
            }
        }
    }

    /// The client freed `client`, a copy it destroyed itself: what the
    /// server later says of the original no longer reaches its slot,
    /// which a new instance may take. References held by it or pointing
    /// at it are dropped.
    pub fn forget(&mut self, client: &mut Dom, freed: InstanceId) {
        let server = self.to_server.remove(&freed);
        if let Some(s) = &server {
            self.to_client.remove(s);
        }
        let held: Vec<_> = self
            .refs
            .keys()
            .filter(|(cid, _)| *cid == freed)
            .copied()
            .collect();
        for key in held {
            self.unregister_ref(key);
        }
        if let Some(server) = server {
            self.clear_refs_to(client, server, Some(freed), false);
        }
    }

    fn unmap_subtree(&mut self, client: &mut Dom, root: InstanceId, keep_refs: bool) {
        let mut ids = vec![root];
        ids.extend(client.descendants(root));
        let gone: FxHashSet<InstanceId> = ids.iter().copied().collect();
        let mut removed = Vec::new();
        for &c in &ids {
            if let Some(s) = self.to_server.remove(&c) {
                self.to_client.remove(&s);
                removed.push((s, c));
            }
        }
        // A reference held by a removed instance goes with it.
        let held: Vec<_> = self
            .refs
            .keys()
            .filter(|(cid, _)| gone.contains(cid))
            .copied()
            .collect();
        for key in held {
            self.unregister_ref(key);
        }
        for (server, client_target) in removed {
            self.clear_refs_to(client, server, Some(client_target), keep_refs);
        }
    }

    /// Fill a fresh client DataModel. The client's journal is not touched
    /// (like loading a file).
    pub fn snapshot(&mut self, snapshot: &Snapshot, client: &mut Dom) {
        let was = client.journal().is_enabled();
        client.journal_mut().set_enabled(false);
        let root = client.root();
        mark_replicated(client, root);
        self.map(snapshot.root.id, root);
        for (class, service) in &snapshot.services {
            let Ok(cid) = client.get_service(class) else {
                continue;
            };
            mark_replicated(client, cid);
            self.map(service.id, cid);
            self.copy_data(service, client, cid, false);
            for child in &service.children {
                let c = self.build(child, client);
                client.attach_unchecked(c, cid);
            }
        }
        self.copy_data(&snapshot.root, client, client.root(), false);
        // References to instances created later in the walk.
        self.resolve_arrived(client, false);
        client.journal_mut().set_enabled(was);
    }

    /// Apply updates from the server. The caller fires client signals for
    /// the client journal entries this produces.
    pub fn apply(&mut self, updates: &[Update], client: &mut Dom) {
        profiling::scope!("Sink::apply");
        for update in updates {
            match update {
                Update::Place { parent, tree } => {
                    let Some(parent) = self.client_id(*parent) else {
                        continue;
                    };
                    let c = match self.client_id(tree.id) {
                        Some(c) => c,
                        None => self.build(tree, client),
                    };
                    warn_failed(client.set_parent(c, Some(parent)), client, c, "parenting");
                }
                Update::Adopt { server, client: c } => {
                    let free = client.get(*c).is_some_and(|i| !i.is_destroyed())
                        && self.server_id(*c).is_none()
                        && self.client_id(*server).is_none();
                    if free {
                        mark_replicated(client, *c);
                        self.map(*server, *c);
                    }
                }
                Update::Hide(id) => {
                    if let Some(c) = self.client_id(*id) {
                        self.unmap_subtree(client, c, true);
                        // The client may have destroyed its copy itself.
                        if !client.is_destroyed(c) {
                            warn_failed(client.destroy(c), client, c, "destroying");
                        }
                    }
                }
                Update::Destroying(id) => {
                    if let Some(c) = self.client_id(*id) {
                        self.unmap_subtree(client, c, false);
                        if !client.is_destroyed(c) {
                            warn_failed(client.destroy(c), client, c, "destroying");
                        }
                    } else {
                        self.clear_refs_to(client, *id, None, false);
                    }
                }
                Update::Name { id, name } => {
                    if let Some(c) = self.client_id(*id) {
                        warn_failed(client.set_name(c, name.clone()), client, c, "renaming");
                    }
                }
                Update::Property {
                    id,
                    property,
                    value,
                } => {
                    if let Some(c) = self.client_id(*id) {
                        self.store(client, c, *property, value, true);
                    }
                }
                Update::Attribute { id, name, value } => {
                    if let Some(c) = self.client_id(*id) {
                        let result = client.set_attribute(c, name, value.clone());
                        warn_failed(result, client, c, "setting an attribute");
                    }
                }
                Update::Voxels { id, bounds, voxels } => {
                    if let Some(c) = self.client_id(*id) {
                        let result = client.write_voxels(c, voxels, *bounds);
                        warn_failed(result, client, c, "writing voxels");
                    }
                }
                Update::TagAdded { id, tag } => {
                    if let Some(c) = self.client_id(*id) {
                        warn_failed(client.add_tag(c, tag), client, c, "adding a tag");
                    }
                }
                Update::TagRemoved { id, tag } => {
                    if let Some(c) = self.client_id(*id) {
                        warn_failed(client.remove_tag(c, tag), client, c, "removing a tag");
                    }
                }
            }
        }
        self.resolve_arrived(client, true);
    }

    /// Build a detached copy of a server subtree on the client.
    fn build(&mut self, node: &Node, client: &mut Dom) -> InstanceId {
        let cid = match &node.class {
            NodeClass::Unknown(name) => client.create_unknown(name),
            NodeClass::Known(class) => client.create(*class),
        };
        mark_replicated(client, cid);
        warn_failed(
            client.set_name(cid, node.name.clone()),
            client,
            cid,
            "naming",
        );
        self.map(node.id, cid);
        for child in &node.children {
            let c = self.build(child, client);
            // Detached parent: no one is listening yet.
            warn_failed(client.set_parent(c, Some(cid)), client, c, "parenting");
        }
        self.copy_data(node, client, cid, false);
        cid
    }

    fn copy_data(&mut self, node: &Node, client: &mut Dom, cid: InstanceId, journaled: bool) {
        client.expect_properties(cid, node.properties.len());
        for (property, value) in &node.properties {
            self.store(client, cid, *property, value, journaled);
        }
        client.settle_properties(cid);
        if let Some(c) = client.instance_mut(cid) {
            for (k, v) in node.attributes.iter() {
                c.attributes.insert(k.to_owned(), v.clone());
            }
        }
        let _ = client.set_tags(cid, node.tags.clone());
    }

    /// References follow the instance to its client copy, or become nil if
    /// the client can't see it.
    fn to_client_value(&self, value: &Value) -> Value {
        match value {
            Value::Ref(Some(target)) => Value::Ref(
                self.client_id(InstanceId::from_ref(*target))
                    .map(InstanceId::to_ref),
            ),
            other => other.clone(),
        }
    }
}

fn mark_replicated(client: &mut Dom, id: InstanceId) {
    if let Some(instance) = client.instance_mut(id) {
        instance.mark_replicated();
    }
}

/// Report a client write that failed: the client no longer matches the
/// server there.
fn warn_failed(result: Result<(), rook_dom::DomError>, client: &Dom, id: InstanceId, what: &str) {
    if let Err(e) = result {
        tracing::warn!("replication: {what} {} failed: {e}", client.full_name(id));
    }
}
