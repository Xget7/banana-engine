use rook_types::Content;
use rustc_hash::{FxHashMap, FxHashSet};

use super::refs::Refs;
use super::*;

/// The client half: which client instance copies which server one.
#[derive(Debug, Default)]
pub struct Sink {
    to_client: FxHashMap<InstanceId, InstanceId>,
    to_server: FxHashMap<InstanceId, InstanceId>,
    hidden: FxHashMap<InstanceId, InstanceId>,
    hidden_copies: FxHashMap<InstanceId, InstanceId>,
    departed: FxHashMap<InstanceId, InstanceId>,
    departed_copies: FxHashMap<InstanceId, InstanceId>,
    awaited: FxHashMap<(InstanceId, PropertyId), Option<InstanceId>>,
    /// Server targets of reference properties, by the client property
    /// holding them. A script may set a reference before parenting its
    /// target (`Player.Character` is set before the character enters
    /// Workspace): that one is nil until the target arrives.
    refs: Refs,
    /// Server instances mapped during the current call, whose references
    /// resolve at its end.
    arrived: Vec<InstanceId>,
    offered: FxHashSet<InstanceId>,
    returning: FxHashSet<InstanceId>,
    awaiting_parent: FxHashSet<InstanceId>,
    generated: FxHashMap<u64, u64>,
    releasing: FxHashSet<u64>,
    holding: FxHashSet<InstanceId>,
    stale: bool,
    orphans: FxHashSet<InstanceId>,
    joined: Vec<InstanceId>,
    placed: Vec<InstanceId>,
    cursor: u64,
}

#[derive(Debug)]
pub struct Batch<'a> {
    next: usize,
    awaiting_parent: FxHashSet<InstanceId>,
    placing: Placing<'a>,
    hiding: Option<Hiding>,
}

#[derive(Debug)]
struct Hiding {
    root: InstanceId,
    recorded: Vec<(InstanceId, InstanceId)>,
    leaving: Vec<InstanceId>,
    announced: FxHashSet<InstanceId>,
}

#[derive(Debug, Default)]
struct Placing<'a> {
    shared: Option<&'a mut dyn rook_dom::PropertySharing>,
    moves: Vec<(InstanceId, InstanceId)>,
    returning: FxHashSet<InstanceId>,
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

    pub fn offer(&mut self, client: InstanceId) {
        self.offered.insert(client);
    }

    fn map(&mut self, dom: &mut Dom, server: InstanceId, client: InstanceId) {
        dom.map_remote(RemoteRef(server.to_ref()), client);
        self.to_client.insert(server, client);
        self.to_server.insert(client, server);
        if self.refs.has_target(server) {
            self.arrived.push(server);
        }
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
        self.refs.remove(key);
        self.awaited.remove(&key);
        self.note_holder(client, cid, property);
        let value = match value {
            Value::Ref(Some(target)) => {
                let target = InstanceId::from_ref(*target);
                self.refs.insert(key, target);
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
            let Some(target) = self.client_id(server) else {
                continue;
            };
            for (cid, property) in self.refs.to(server) {
                if client.is_destroyed(cid) {
                    continue;
                }
                // Only a reference the server left nil follows the target
                // back; a client's local value stays until the server writes
                // that property again.
                let left = self.awaited.remove(&(cid, property)).flatten();
                if client.property(cid, property) != Some(Value::Ref(left.map(InstanceId::to_ref)))
                {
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

    /// The client freed `client`, a copy it destroyed itself: what the
    /// server later says of the original no longer reaches its slot,
    /// which a new instance may take. References held by it or pointing
    /// at it are dropped.
    pub fn forget(&mut self, freed: InstanceId) {
        self.offered.remove(&freed);
        self.stale |= self.holding.remove(&freed);
        self.orphans.remove(&freed);
        self.joined.retain(|&id| id != freed);
        self.awaited.retain(|key, _| key.0 != freed);
        if let Some(server) = self.departed_copies.remove(&freed)
            && self.departed.get(&server) == Some(&freed)
        {
            self.departed.remove(&server);
        }
        if let Some(server) = self.hidden_copies.remove(&freed) {
            self.hidden.remove(&server);
            self.refs.drop_target(server);
        }
        let server = self.to_server.remove(&freed);
        if let Some(s) = &server {
            self.to_client.remove(s);
        }
        self.refs.drop_holder(freed);
        if let Some(server) = server {
            self.refs.drop_target(server);
        }
    }

    fn unmap_subtree(&mut self, client: &Dom, root: InstanceId) {
        let mut gone = FxHashSet::from_iter(client.descendants(root));
        gone.insert(root);
        for &c in &gone {
            if let Some(s) = self.to_server.remove(&c) {
                self.to_client.remove(&s);
                self.refs.drop_target(s);
            }
            if let Some(s) = self.hidden_copies.remove(&c) {
                self.hidden.remove(&s);
                self.refs.drop_target(s);
            }
        }
        for &c in &gone {
            self.refs.drop_holder(c);
        }
    }

    fn hide_instances(&mut self, gone: &FxHashSet<InstanceId>) {
        for &c in gone {
            if let Some(s) = self.to_server.remove(&c) {
                self.to_client.remove(&s);
                self.hidden.insert(s, c);
                self.hidden_copies.insert(c, s);
            }
        }
        for &c in gone {
            self.refs.drop_holder(c);
        }
    }

    fn hide(&mut self, client: &mut Dom, root: InstanceId) {
        if client.is_destroyed(root) {
            self.unmap_subtree(client, root);
            return;
        }
        let mut gone = FxHashSet::from_iter(client.descendants(root));
        gone.insert(root);
        self.hide_instances(&gone);
        warn_failed(client.set_parent(root, None), client, root, "detaching");
    }

    fn hide_heard(&mut self, client: &mut Dom, hiding: Hiding) {
        let Hiding {
            root,
            recorded,
            leaving,
            announced,
        } = hiding;
        let heard = |client: &mut Dom, id: InstanceId, parent: Option<InstanceId>| {
            let mut moved = client.descendants(id);
            moved.insert(0, id);
            for d in moved {
                let mut ancestors = client.leaving_ancestors(id, parent);
                if announced.contains(&d) {
                    ancestors.retain(|a| !leaving.contains(a));
                }
                if !ancestors.is_empty() {
                    client.note_removing(ancestors, d);
                }
            }
            let result = client.move_announced(id, parent);
            warn_failed(result, client, id, "detaching");
        };
        let destroyed = client.is_destroyed(root);
        if !destroyed {
            heard(client, root, None);
        }
        let mut gone = FxHashSet::default();
        for (id, parent) in recorded {
            if client.is_destroyed(id) {
                self.unmap_subtree(client, id);
            } else if destroyed || client.is_destroyed(parent) {
                heard(client, id, None);
                self.unmap_subtree(client, id);
            } else {
                if client.parent(id) != Some(parent) {
                    heard(client, id, Some(parent));
                }
                gone.insert(id);
            }
        }
        if destroyed {
            self.unmap_subtree(client, root);
        } else {
            gone.insert(root);
            self.hide_instances(&gone);
        }
    }

    fn recall(&mut self, client: &mut Dom, server: InstanceId) -> Option<InstanceId> {
        let c = self.hidden.remove(&server)?;
        self.hidden_copies.remove(&c);
        if client.is_destroyed(c) {
            return None;
        }
        self.map(client, server, c);
        Some(c)
    }

    fn forget_hidden(&mut self, client: &mut Dom, server: InstanceId) {
        self.refs.drop_target(server);
        let Some(c) = self.hidden.remove(&server) else {
            return;
        };
        self.hidden_copies.remove(&c);
        self.departed.insert(server, c);
        self.departed_copies.insert(c, server);
        self.orphan(client, c);
    }

    fn orphan(&mut self, client: &mut Dom, root: InstanceId) {
        let local: Vec<InstanceId> = (client.descendants(root).into_iter())
            .filter(|&d| client.get(d).is_some_and(|i| !i.is_replicated()))
            .collect();
        for id in std::iter::once(root).chain(local) {
            client.abandon(id);
            self.orphans.insert(id);
        }
    }

    /// Fill a fresh client DataModel. The client's journal is not touched
    /// (like loading a file).
    pub fn snapshot(&mut self, snapshot: &Snapshot, client: &mut Dom) {
        let was = client.journal().is_enabled();
        let mut placing = Placing::default();
        client.journal_mut().set_enabled(false);
        for (id, mesh) in &snapshot.generated {
            self.keep(client, *id, mesh);
        }
        let root = client.root();
        mark_replicated(client, root);
        self.map(client, snapshot.root.id, root);
        for (class, service) in &snapshot.services {
            let Ok(cid) = client.get_service(class) else {
                continue;
            };
            mark_replicated(client, cid);
            self.map(client, service.id, cid);
            self.copy_data(service, client, cid, false);
            for child in &service.children {
                let c = self.build(child, client, &mut placing);
                client.attach_unchecked(c, cid);
            }
        }
        debug_assert!(placing.moves.is_empty());
        self.copy_data(&snapshot.root, client, client.root(), false);
        // References to instances created later in the walk.
        self.resolve_arrived(client, false);
        client.journal_mut().set_enabled(was);
        self.cursor = client.journal().end();
    }

    fn keep(&mut self, client: &mut Dom, server: u64, mesh: &GeneratedMesh) {
        let local = *self.generated.entry(server).or_insert_with(|| {
            if client.generated_mesh(server).is_none() {
                return server;
            }
            let mut free = u64::MAX;
            while client.generated_mesh(free).is_some() {
                free -= 1;
            }
            free
        });
        self.releasing.remove(&local);
        client.keep_generated_mesh(local, mesh.clone());
    }

    fn note_holder(&mut self, client: &Dom, holder: InstanceId, property: PropertyId) {
        self.stale |= self.holding.contains(&holder) && client.mesh_content_key() == Some(property);
    }

    fn release(&mut self, client: &mut Dom) {
        self.stale = false;
        self.holding = if self.releasing.is_empty() {
            FxHashSet::default()
        } else {
            client.release_generated_meshes(&mut self.releasing)
        };
        self.generated
            .retain(|_, local| client.generated_mesh(*local).is_some());
    }

    pub fn observe_local(&mut self, client: &Dom) {
        let end = client.journal().end();
        for change in client.journal().since(self.cursor) {
            if let Change::Reparented { id, .. } = change
                && client
                    .parent(*id)
                    .is_some_and(|p| self.orphans.contains(&p))
                && client.get(*id).is_some_and(|i| !i.is_replicated())
            {
                self.joined.push(*id);
            }
            let Change::Property { id, property } = change else {
                continue;
            };
            let key = (*id, *property);
            self.note_holder(client, *id, *property);
            self.refs.remove(key);
            self.awaited.remove(&key);
            if let Some(Value::Ref(Some(target))) = client.property(*id, *property)
                && let Some(&server) = self.to_server.get(&InstanceId::from_ref(target))
            {
                self.refs.insert(key, server);
            }
        }
        self.cursor = end;
    }

    pub fn take_placed(&mut self) -> Vec<InstanceId> {
        std::mem::take(&mut self.placed)
    }

    /// Apply updates from the server. The caller fires client signals for
    /// the client journal entries this produces.
    pub fn apply(&mut self, updates: &[Update], client: &mut Dom) {
        profiling::scope!("Sink::apply");
        let mut batch = self.begin(client);
        while self.resume(&mut batch, updates, client).is_some() {}
    }

    fn observe_scripts(&mut self, client: &mut Dom) {
        self.observe_local(client);
        for id in std::mem::take(&mut self.joined) {
            self.orphan(client, id);
        }
    }

    pub fn begin(&mut self, client: &mut Dom) -> Batch<'static> {
        self.begin_shared(client, None)
    }

    pub fn begin_shared<'a>(
        &mut self,
        client: &mut Dom,
        shared: Option<&'a mut dyn rook_dom::PropertySharing>,
    ) -> Batch<'a> {
        self.observe_scripts(client);
        self.placed.clear();
        Batch {
            next: 0,
            awaiting_parent: std::mem::take(&mut self.awaiting_parent),
            placing: Placing {
                shared,
                returning: std::mem::take(&mut self.returning),
                ..Placing::default()
            },
            hiding: None,
        }
    }

    pub fn settle(&mut self, client: &mut Dom) {
        self.resolve_arrived(client, true);
        self.cursor = client.journal().end();
    }

    pub fn record(&mut self, batch: &mut Batch<'_>, client: &Dom) {
        let Some(hiding) = &mut batch.hiding else {
            return;
        };
        if client.is_destroyed(hiding.root) {
            return;
        }
        hiding.recorded = (client.descendants(hiding.root).into_iter())
            .filter(|d| self.to_server.contains_key(d))
            .filter_map(|d| client.parent(d).map(|p| (d, p)))
            .collect();
    }

    pub fn announced(
        &mut self,
        batch: &mut Batch<'_>,
        leaving: Vec<InstanceId>,
        announced: Vec<InstanceId>,
    ) {
        if let Some(hiding) = &mut batch.hiding {
            hiding.leaving = leaving;
            hiding.announced = announced.into_iter().collect();
        }
    }

    pub fn resume(
        &mut self,
        batch: &mut Batch<'_>,
        updates: &[Update],
        client: &mut Dom,
    ) -> Option<InstanceId> {
        self.observe_scripts(client);
        if let Some(hiding) = batch.hiding.take() {
            if hiding.announced.is_empty() {
                self.hide(client, hiding.root);
            } else {
                self.hide_heard(client, hiding);
            }
        }
        let Batch {
            next,
            awaiting_parent,
            placing,
            hiding,
        } = batch;
        while let Some(update) = updates.get(*next) {
            *next += 1;
            match update {
                Update::Generated { id, mesh } => self.keep(client, *id, mesh),
                Update::ReleaseGenerated(id) => {
                    if let Some(&local) = self.generated.get(id) {
                        self.stale = true;
                        self.releasing.insert(local);
                    }
                }
                Update::Place { parent, tree } => {
                    let known = self.client_id(tree.id);
                    let Some(parent) = self.client_id(*parent) else {
                        awaiting_parent.extend(known);
                        continue;
                    };
                    if let Some(c) = known {
                        awaiting_parent.remove(&c);
                    }
                    let c = if let Some(c) = known {
                        self.send_again(tree, client, c, placing);
                        c
                    } else if let Some(c) = self.recall(client, tree.id) {
                        self.refresh(tree, client, c, placing);
                        self.order_as_sent(tree, client, c);
                        c
                    } else {
                        self.build(tree, client, placing)
                    };
                    warn_failed(client.set_parent(c, Some(parent)), client, c, "parenting");
                    for (child, parent) in placing.moves.drain(..) {
                        let result = client.set_parent(child, Some(parent));
                        warn_failed(result, client, child, "parenting");
                    }
                }
                Update::Adopt { server, client: c } => {
                    let free = self.offered.remove(c)
                        && client.get(*c).is_some_and(|i| !i.is_destroyed())
                        && self.server_id(*c).is_none()
                        && self.client_id(*server).is_none();
                    if free {
                        if let Some(old) = self.hidden.remove(server) {
                            self.hidden_copies.remove(&old);
                        }
                        mark_replicated(client, *c);
                        self.map(client, *server, *c);
                    }
                }
                Update::Leave(id) => {
                    if let Some(c) = self.client_id(*id)
                        && !client.is_destroyed(c)
                        && placing.returning.insert(c)
                    {
                        placing.returning.extend(client.descendants(c));
                        warn_failed(client.set_parent(c, None), client, c, "detaching");
                    }
                }
                Update::Hide(id) => {
                    if let Some(c) = self.client_id(*id) {
                        detach_from(client, c, awaiting_parent);
                        if client.is_destroyed(c) {
                            self.unmap_subtree(client, c);
                        } else {
                            *hiding = Some(Hiding {
                                root: c,
                                recorded: Vec::new(),
                                leaving: Vec::new(),
                                announced: FxHashSet::default(),
                            });
                            self.cursor = client.journal().end();
                            return Some(c);
                        }
                    }
                }
                Update::Destroying(id) => {
                    if let Some(c) = self.client_id(*id) {
                        detach_from(client, c, awaiting_parent);
                        self.unmap_subtree(client, c);
                        if !client.is_destroyed(c) {
                            let mut copies = client.descendants(c);
                            copies.push(c);
                            let result = client.destroy_replicated(c);
                            warn_failed(result, client, c, "destroying");
                            for copy in copies {
                                client.abandon(copy);
                                self.orphans.insert(copy);
                            }
                        }
                    } else {
                        self.forget_hidden(client, *id);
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
                Update::Placed(id) => self.placed.extend(self.to_client.get(id)),
                Update::Attribute { id, name, value } => {
                    if let Some(c) = self.client_id(*id) {
                        let value = value.as_ref().map(remote_value);
                        let result = write_attribute(client, c, name, value);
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
        if self.stale {
            self.release(client);
        }
        let mapped = &self.to_server;
        placing.returning.retain(|c| mapped.contains_key(c));
        awaiting_parent.retain(|c| mapped.contains_key(c));
        self.returning = std::mem::take(&mut placing.returning);
        self.awaiting_parent = std::mem::take(awaiting_parent);
        self.cursor = client.journal().end();
        None
    }

    /// Build a detached copy of a server subtree on the client.
    fn build(&mut self, node: &Node, client: &mut Dom, placing: &mut Placing<'_>) -> InstanceId {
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
        self.map(client, node.id, cid);
        for child in &node.children {
            if let Some(existing) = self.client_id(child.id) {
                if !client.is_destroyed(existing) {
                    self.send_again(child, client, existing, placing);
                    placing.moves.push((existing, cid));
                }
                continue;
            }
            if let Some(kept) = self.recall(client, child.id) {
                self.refresh(child, client, kept, placing);
                self.order_as_sent(child, client, kept);
                placing.moves.push((kept, cid));
                continue;
            }
            let c = self.build(child, client, placing);
            // Detached parent: no one is listening yet.
            warn_failed(client.set_parent(c, Some(cid)), client, c, "parenting");
        }
        self.copy_data(node, client, cid, false);
        if let Some(shared) = &mut placing.shared {
            shared.share(node.id, client, cid);
        }
        cid
    }

    fn send_again(
        &mut self,
        node: &Node,
        client: &mut Dom,
        cid: InstanceId,
        placing: &mut Placing<'_>,
    ) {
        if client.is_destroyed(cid) || placing.returning.is_empty() {
            return;
        }
        if !placing.returning.remove(&cid) {
            for child in &node.children {
                if let Some(c) = self.client_id(child.id) {
                    let returns = placing.returning.contains(&c);
                    self.send_again(child, client, c, placing);
                    if returns && client.parent(c) != Some(cid) && !client.is_destroyed(c) {
                        placing.moves.push((c, cid));
                    }
                }
            }
            return;
        }
        self.refresh(node, client, cid, placing);
    }

    fn refresh(
        &mut self,
        node: &Node,
        client: &mut Dom,
        cid: InstanceId,
        placing: &mut Placing<'_>,
    ) {
        let result = client.set_name(cid, node.name.clone());
        warn_failed(result, client, cid, "renaming");
        let unsent: Vec<PropertyId> = (client.get(cid).into_iter())
            .flat_map(|i| i.properties().ids())
            .filter(|p| source::always_sent(*p))
            .filter(|p| node.properties.iter().all(|(sent, _)| sent != p))
            .collect();
        for property in unsent {
            self.refs.remove((cid, property));
            let result = client.reset_property(cid, property);
            warn_failed(result, client, cid, "resetting a property");
        }
        for (property, value) in &node.properties {
            match value {
                Value::Ref(Some(target))
                    if client.is_a(cid, "ObjectValue")
                        && self.client_id(InstanceId::from_ref(*target)).is_none() =>
                {
                    self.refer_as_seen(client, cid, *property, InstanceId::from_ref(*target));
                }
                _ => self.store(client, cid, *property, value, true),
            }
        }
        let local: Vec<String> = (client.get(cid).into_iter())
            .flat_map(|i| i.attributes.iter())
            .map(|(name, _)| name.to_owned())
            .filter(|name| node.attributes.iter().all(|(sent, _)| sent != name))
            .collect();
        let sent = node
            .attributes
            .iter()
            .map(|(k, v)| (k, Some(remote_value(v))));
        for (name, value) in local.iter().map(|k| (k.as_str(), None)).chain(sent) {
            let result = write_attribute(client, cid, name, value);
            warn_failed(result, client, cid, "setting an attribute");
        }
        let _ = client.set_tags(cid, node.tags.clone());
        let stale: Vec<InstanceId> = (client.children(cid).iter().copied())
            .filter(|c| {
                matches!(client.get(*c), Some(i) if i.is_replicated())
                    && !self.to_server.contains_key(c)
            })
            .filter(|c| {
                self.hidden_copies
                    .get(c)
                    .is_none_or(|s| node.children.iter().all(|child| child.id != *s))
            })
            .collect();
        for c in stale {
            let result = if self.hidden_copies.contains_key(&c) || self.orphans.contains(&c) {
                client.set_parent(c, None)
            } else {
                client.destroy(c)
            };
            warn_failed(result, client, c, "removing");
        }
        for child in &node.children {
            if let Some(c) = self.client_id(child.id) {
                self.send_again(child, client, c, placing);
                if client.parent(c) != Some(cid) && !client.is_destroyed(c) {
                    placing.moves.push((c, cid));
                }
            } else if let Some(c) = self.recall(client, child.id) {
                self.refresh(child, client, c, placing);
                self.order_as_sent(child, client, c);
                if client.parent(c) != Some(cid) {
                    placing.moves.push((c, cid));
                }
            } else {
                let c = self.build(child, client, placing);
                warn_failed(client.set_parent(c, Some(cid)), client, c, "parenting");
            }
        }
    }

    fn order_as_sent(&self, node: &Node, client: &mut Dom, cid: InstanceId) {
        let sent = (node.children.iter()).filter_map(|child| self.client_id(child.id));
        client.order_last(cid, sent);
    }

    fn refer_as_seen(
        &mut self,
        client: &mut Dom,
        cid: InstanceId,
        property: PropertyId,
        server: InstanceId,
    ) {
        self.refs.insert((cid, property), server);
        let seen = (self.hidden.get(&server))
            .or_else(|| self.departed.get(&server))
            .copied()
            .filter(|&c| !client.is_destroyed(c));
        if let Some(c) = seen {
            let result = client.set_property(cid, property, Value::Ref(Some(c.to_ref())));
            warn_failed(result, client, cid, "setting a reference");
        }
        let left = match client.property(cid, property) {
            Some(Value::Ref(Some(left))) => Some(InstanceId::from_ref(left)),
            _ => None,
        };
        self.awaited.insert((cid, property), left);
    }

    fn copy_data(&mut self, node: &Node, client: &mut Dom, cid: InstanceId, journaled: bool) {
        client.expect_properties(cid, node.properties.len());
        for (property, value) in &node.properties {
            self.store(client, cid, *property, value, journaled);
        }
        client.settle_properties(cid);
        for (k, v) in node.attributes.iter() {
            client.load_attribute(cid, k, remote_value(v));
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
            Value::Content(content) if content.as_object().is_some() => {
                Value::Content(Content::none())
            }
            Value::Content(content) => content
                .as_uri()
                .and_then(rook_dom::generated_content_id)
                .and_then(|id| self.generated.get(&id).filter(|local| **local != id))
                .map_or_else(
                    || value.clone(),
                    |local| {
                        let uri = format!("{}{local}", rook_dom::GENERATED_CONTENT_PREFIX);
                        Value::Content(Content::from_uri(uri))
                    },
                ),
            other => other.clone(),
        }
    }
}

fn remote_value(value: &Value) -> Value {
    match value {
        Value::Ref(Some(server)) => Value::RemoteRef(RemoteRef(*server)),
        other => other.clone(),
    }
}

fn write_attribute(
    client: &mut Dom,
    id: InstanceId,
    name: &str,
    value: Option<Value>,
) -> Result<(), rook_dom::DomError> {
    match value {
        Some(value @ Value::RemoteRef(_)) => client.set_reference_attribute(id, name, value),
        value => client.set_attribute(id, name, value),
    }
}

fn detach_from(client: &mut Dom, leaving: InstanceId, kept: &FxHashSet<InstanceId>) {
    for &id in kept {
        if id != leaving
            && !client.is_destroyed(id)
            && client.ancestors(id).any(|ancestor| ancestor == leaving)
        {
            warn_failed(client.set_parent(id, None), client, id, "detaching");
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
