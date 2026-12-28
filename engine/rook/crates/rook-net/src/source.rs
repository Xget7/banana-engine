use super::generated::Generated;
use super::streaming::View;
use super::*;

/// The server half: what one client should see.
#[derive(Debug, Default)]
pub struct Source {
    /// Server journal position already described.
    cursor: u64,
    /// The server-side Player this client is, for PlayerReplicated containers.
    pub(crate) player: Option<InstanceId>,
    /// Values this client sent the server itself (its character's pose),
    /// which it isn't sent back while the server's value is still that.
    echoes: FxHashMap<(InstanceId, PropertyId), Value>,
    /// Server instances this client made its own copy of first (by the
    /// client's id), adopted when they're first sent.
    adopted: FxHashMap<InstanceId, InstanceId>,
    generated: Generated,
    owned: Owned,
    known_owned: Owned,
    view: Option<Box<View>>,
    entering: Vec<InstanceId>,
    leaving: Vec<InstanceId>,
}

#[derive(Debug, Default)]
struct Owned {
    parts: Vec<InstanceId>,
    character: Option<InstanceId>,
}

impl Owned {
    fn holds(&self, server: &Dom, part: InstanceId) -> bool {
        self.parts.binary_search(&part).is_ok()
            || (self.character).is_some_and(|model| server.is_ancestor_of(model, part))
    }
}

impl Source {
    pub fn new(player: Option<InstanceId>) -> Self {
        Self {
            cursor: 0,
            player,
            echoes: FxHashMap::default(),
            adopted: FxHashMap::default(),
            generated: Generated::default(),
            owned: Owned::default(),
            known_owned: Owned::default(),
            view: None,
            entering: Vec::new(),
            leaving: Vec::new(),
        }
    }

    pub fn stream(&mut self, radii: Radii, index: &Index) {
        self.view = Some(Box::new(View::new(radii, index)));
    }

    pub fn note(&mut self, index: &Index, changes: &Changes) {
        if let Some(view) = &mut self.view {
            view.note(index, changes);
        }
    }

    pub fn restream(
        &mut self,
        server: &Dom,
        index: &Index,
        foci: &Foci<'_>,
        companions: &mut dyn FnMut(InstanceId) -> Vec<InstanceId>,
    ) {
        let Some(view) = &mut self.view else {
            return;
        };
        let (entered, left) = view.update(server, index, foci, companions);
        self.entering.extend(entered);
        self.leaving.extend(left);
    }

    pub fn holds(&self, id: InstanceId) -> bool {
        (self.view.as_ref()).is_none_or(|view| !view.withheld.contains(&id))
    }

    pub fn held_area(&self) -> Option<HeldArea> {
        self.view.as_ref().map(|view| view.held_area())
    }

    pub fn wants(&self, index: &Index, part: InstanceId) -> bool {
        (self.view.as_ref()).is_none_or(|view| view.wants(index, part))
    }

    fn stream_updates(&mut self, server: &Dom, out: &mut Vec<Update>) {
        if self.entering.is_empty() && self.leaving.is_empty() {
            return;
        }
        for id in std::mem::take(&mut self.leaving) {
            if !self.holds(id) && server.get(id).is_some() {
                out.push(Update::Hide(id));
            }
        }
        let mut sent: rustc_hash::FxHashSet<InstanceId> = rustc_hash::FxHashSet::default();
        for update in out.iter() {
            if let Update::Place { tree, .. } = update {
                tree.ids(&mut sent);
            }
        }
        for id in std::mem::take(&mut self.entering) {
            if sent.contains(&id) || !self.visible(server, id) {
                continue;
            }
            if let Some(parent) = server.parent(id) {
                let tree = self.node(server, id);
                tree.ids(&mut sent);
                out.push(Update::Place { parent, tree });
            }
        }
    }

    pub fn set_owned(&mut self, parts: &[InstanceId], character: Option<InstanceId>) {
        parts.clone_into(&mut self.owned.parts);
        self.owned.character = character;
    }

    /// The client made `client`, its own copy of server instance `server`
    /// (in the client's ids): it keeps that one instead of receiving a
    /// second.
    pub fn adopt(&mut self, server: InstanceId, client: InstanceId) {
        self.adopted.insert(server, client);
    }

    /// The server took `value` for `property` from this client: a change
    /// to it that still holds `value` isn't sent back.
    pub fn echo(&mut self, id: InstanceId, property: PropertyId, value: Value) {
        self.echoes.insert((id, property), value);
    }

    fn echoed(&self, id: InstanceId, property: PropertyId, value: &Value) -> bool {
        self.echoes.get(&(id, property)) == Some(value)
    }

    /// Whether `id` and all its ancestors may be seen by this client.
    pub fn visible(&self, server: &Dom, id: InstanceId) -> bool {
        let root = server.root();
        let mut cur = Some(id);
        while let Some(c) = cur {
            if c == root {
                return true;
            }
            let Some(inst) = server.get(c) else {
                return false;
            };
            if inst.is_destroyed() {
                return false;
            }
            let parent = server.parent(c);
            if !self.admits(server, c, parent) {
                return false;
            }
            cur = parent;
        }
        // Detached from the DataModel.
        false
    }

    fn reaches(&self, server: &Dom, ancestors: &[InstanceId]) -> bool {
        ancestors.last() == Some(&server.root())
            && ancestors
                .windows(2)
                .all(|pair| self.admits(server, pair[0], Some(pair[1])))
    }

    fn admits(&self, server: &Dom, id: InstanceId, parent: Option<InstanceId>) -> bool {
        if !self.holds(id) {
            return false;
        }
        match shown_to(server, id, parent) {
            Audience::Nobody => false,
            Audience::Player(player) => Some(player) == self.player,
            Audience::Everyone => true,
        }
    }

    /// Everything a new client starts with. Later [`Source::updates`]
    /// describe changes after this.
    pub fn snapshot(&mut self, server: &Dom) -> Snapshot {
        let services: Vec<(String, Node)> = server
            .children(server.root())
            .iter()
            .filter(|s| self.visible(server, **s))
            .map(|&s| (server.class_name(s).to_owned(), self.node(server, s)))
            .collect();
        self.cursor = server.journal().end();
        self.generated = Generated::default();
        if !self.generated.idle(server) {
            for (_, service) in &services {
                self.generated.node(service);
            }
        }
        Snapshot {
            root: self.alone(server, server.root()),
            services,
            generated: self.generated.added(server),
        }
    }

    pub fn velocities(&self, server: &Dom, part: InstanceId) -> impl Iterator<Item = Update> {
        let seen = self.visible(server, part);
        (Pose::get().velocities.into_iter())
            .filter(move |_| seen)
            .filter_map(move |property| {
                let value = server.property(part, property)?;
                Some(Update::Property {
                    id: part,
                    property,
                    value,
                })
            })
    }

    pub fn updates(&mut self, server: &Dom) -> Vec<Update> {
        self.updates_until(server, server.journal().end())
    }

    pub fn updates_until(&mut self, server: &Dom, end: u64) -> Vec<Update> {
        profiling::scope!("Source::updates");
        let mut out = Vec::new();
        let mut destroyed = rustc_hash::FxHashSet::default();
        let mut adopted = Vec::new();
        let mut hidden = false;
        let mut outdated = Vec::new();
        let visible = |id| self.visible(server, id);
        let pending = server.journal().since(self.cursor);
        let end = end.clamp(self.cursor, server.journal().end());
        let count =
            usize::try_from(end - self.cursor).map_or(pending.len(), |n| n.min(pending.len()));
        let mut dying = None;
        let mut arrivals = None;
        let mut moves = None;
        rook_types::count!(JournalReadReplication, count);
        for (position, change) in pending[..count].iter().enumerate() {
            match change {
                Change::Reparented {
                    id,
                    old_ancestors,
                    new_ancestors,
                    subtree,
                    ..
                } => {
                    let seen = visible(*id);
                    let arrives = self.reaches(server, new_ancestors);
                    if let Some(&client) = self.adopted.get(id) {
                        adopted.push(*id);
                        out.push(Update::Adopt {
                            server: *id,
                            client,
                        });
                    } else if !arrives && self.reaches(server, old_ancestors) {
                        let back = |&&i: &&InstanceId| if i == *id { seen } else { visible(i) };
                        let returning = subtree.iter().filter(back).copied();
                        out.extend(returning.map(Update::Leave));
                    }
                    match server.parent(*id) {
                        Some(_) if seen && !arrives => {}
                        Some(parent) if seen => {
                            let arrivals = arrivals
                                .get_or_insert_with(|| self.arrivals(server, &pending[..count]));
                            let mut tree = self.node_at(server, *id, position, arrivals);
                            if arrives && !self.reaches(server, old_ancestors) {
                                let dying = dying.get_or_insert_with(|| {
                                    destroyed_in_place(pending, count, server.parent_property())
                                });
                                self.keep_until_destroyed(server, &mut tree, position, dying);
                            }
                            out.push(Update::Place { parent, tree });
                        }
                        None if arrives
                            && self.outlives_cut(
                                server,
                                (*id, new_ancestors),
                                &pending[position + 1..],
                                count - position - 1,
                            ) =>
                        {
                            out.push(Update::Place {
                                parent: new_ancestors[0],
                                tree: self.node(server, *id),
                            });
                        }
                        _ => {
                            let passes = arrives
                                && !self.reaches(server, old_ancestors)
                                && visible(new_ancestors[0])
                                && moves
                                    .get_or_insert_with(|| Moves::new(&pending[..count]))
                                    .moves_on(*id, new_ancestors, position);
                            if passes {
                                out.push(Update::Place {
                                    parent: new_ancestors[0],
                                    tree: self.passing(server, *id),
                                });
                            }
                            hidden = true;
                            out.push(Update::Hide(*id));
                        }
                    }
                }
                Change::Destroying(id) => {
                    destroyed.insert(*id);
                    out.push(Update::Destroying(*id));
                }
                // The property first: most entries are ones no client
                // gets, and seeing whether one may costs a walk up the tree.
                Change::Property { id, property }
                    if (*property == server.name_property()
                        || rule(*property) != Rule::Withheld)
                        && visible(*id) =>
                {
                    if *property == server.name_property() {
                        out.push(Update::Name {
                            id: *id,
                            name: server.name(*id).to_owned(),
                        });
                    } else if *property != server.parent_property()
                        && let Some(value) = replicated_value(server, *id, *property)
                        && !self.echoed(*id, *property, &value)
                    {
                        outdated.push((*id, *property));
                        let pose = Pose::get();
                        let moving = *property == pose.cframe
                            && server.property(*id, pose.anchored) == Some(Value::Bool(false));
                        if moving {
                            if !server.journal().is_motion(self.cursor + position as u64) {
                                out.push(Update::Placed(*id));
                            } else if self.owned.holds(server, *id)
                                && self.known_owned.holds(server, *id)
                            {
                                continue;
                            }
                        }
                        out.push(Update::Property {
                            id: *id,
                            property: *property,
                            value,
                        });
                        // A moving part's velocities go with its pose, as
                        // Roblox sends them with its physics (observed: a
                        // client reads them); physics doesn't journal them.
                        if moving {
                            for v in pose.velocities {
                                if let Some(value) = server.property(*id, v) {
                                    out.push(Update::Property {
                                        id: *id,
                                        property: v,
                                        value,
                                    });
                                }
                            }
                        }
                    } else if *property == Pose::get().velocities[0]
                        && self.owned.parts.binary_search(id).is_ok()
                        && server.property(*id, Pose::get().anchored) == Some(Value::Bool(false))
                        && !server.journal().is_motion(self.cursor + position as u64)
                        && let Some(value) = server.property(*id, *property)
                    {
                        outdated.push((*id, *property));
                        out.push(Update::Property {
                            id: *id,
                            property: *property,
                            value,
                        });
                    }
                }
                Change::Attribute { id, name } if visible(*id) => out.push(Update::Attribute {
                    id: *id,
                    name: name.clone(),
                    value: server.attribute(*id, name).cloned(),
                }),
                Change::Voxels { id, bounds } if visible(*id) => {
                    if let Some(grid) = server.voxels(*id) {
                        out.push(Update::Voxels {
                            id: *id,
                            bounds: *bounds,
                            voxels: grid.region(*bounds),
                        });
                    }
                }
                Change::TagAdded { id, tag } if visible(*id) => out.push(Update::TagAdded {
                    id: *id,
                    tag: tag.clone(),
                }),
                Change::TagRemoved { id, tag } if visible(*id) => out.push(Update::TagRemoved {
                    id: *id,
                    tag: tag.clone(),
                }),
                _ => {}
            }
        }
        for id in adopted {
            self.adopted.remove(&id);
        }
        for key in outdated {
            self.echoes.remove(&key);
        }
        if hidden {
            let mut echoes = std::mem::take(&mut self.echoes);
            echoes.retain(|(id, _), _| self.visible(server, *id));
            self.echoes = echoes;
        }
        if !destroyed.is_empty() {
            self.echoes.retain(|(id, _), _| !destroyed.contains(id));
            self.adopted.retain(|id, _| !destroyed.contains(id));
        }
        self.cursor = end;
        self.stream_updates(server, &mut out);
        self.owned.parts.clone_into(&mut self.known_owned.parts);
        self.known_owned.character = self.owned.character;
        if !self.generated.idle(server) {
            for update in &out {
                self.generated.update(update);
            }
            let added = self.generated.added(server);
            let added = added
                .into_iter()
                .map(|(id, mesh)| Update::Generated { id, mesh });
            out.splice(0..0, added);
            let released = self.generated.released();
            out.extend(released.into_iter().map(Update::ReleaseGenerated));
        }
        out
    }

    fn keep_until_destroyed(
        &self,
        server: &Dom,
        node: &mut Node,
        position: usize,
        dying: &FxHashMap<InstanceId, Vec<(usize, InstanceId)>>,
    ) {
        for child in &mut node.children {
            self.keep_until_destroyed(server, child, position, dying);
        }
        for &(at, id) in dying.get(&node.id).into_iter().flatten() {
            if at > position && self.admits(server, id, Some(node.id)) {
                let mut kept = self.node(server, id);
                self.keep_until_destroyed(server, &mut kept, position, dying);
                node.children.push(kept);
            }
        }
    }

    fn arrivals(&self, server: &Dom, pending: &[Change]) -> FxHashMap<InstanceId, usize> {
        pending
            .iter()
            .enumerate()
            .filter_map(|(position, change)| match change {
                Change::Reparented {
                    id,
                    old_ancestors,
                    new_ancestors,
                    ..
                } if self.reaches(server, new_ancestors)
                    && !self.reaches(server, old_ancestors) =>
                {
                    Some((*id, position))
                }
                _ => None,
            })
            .collect()
    }

    fn passing(&self, server: &Dom, id: InstanceId) -> Node {
        let mut node = self.alone(server, id);
        node.children = server
            .children(id)
            .iter()
            .filter(|&&c| self.admits(server, c, Some(id)))
            .map(|&c| self.passing(server, c))
            .collect();
        node
    }

    fn outlives_cut(
        &self,
        server: &Dom,
        (id, ancestors): (InstanceId, &[InstanceId]),
        later: &[Change],
        cut: usize,
    ) -> bool {
        if !server.is_destroyed(id) || !self.admits(server, id, ancestors.first().copied()) {
            return false;
        }
        let holds = |other: &InstanceId| *other == id || ancestors.contains(other);
        let ended = later.iter().position(|change| match change {
            Change::Destroying(other) | Change::Reparented { id: other, .. } => holds(other),
            _ => false,
        });
        ended.is_some_and(|at| at >= cut && matches!(later[at], Change::Destroying(_)))
    }

    /// `id` and its visible subtree as the server has it now.
    fn node(&self, server: &Dom, id: InstanceId) -> Node {
        self.node_at(server, id, 0, &FxHashMap::default())
    }

    fn node_at(
        &self,
        server: &Dom,
        id: InstanceId,
        position: usize,
        arrivals: &FxHashMap<InstanceId, usize>,
    ) -> Node {
        let mut node = self.alone(server, id);
        node.children = server
            .children(id)
            .iter()
            .filter(|c| arrivals.get(c).is_none_or(|&at| at <= position))
            .filter(|c| self.visible(server, **c))
            .map(|&c| self.node_at(server, c, position, arrivals))
            .collect();
        node
    }

    /// `id` as the server has it now, without what is under it.
    fn alone(&self, server: &Dom, id: InstanceId) -> Node {
        let inst = server.get(id).expect("visible instance exists");
        // Most of what is set is sent, so room for all of it is taken at
        // once: growing each list as it filled was four tenths of the walk.
        let set = inst.properties().ids();
        let mut properties: Vec<(PropertyId, Value)> = Vec::with_capacity(set.size_hint().0);
        properties.extend(
            set.filter_map(|p| Some((p, replicated_value(server, id, p)?)))
                // A Terrain's voxels, which it doesn't hold as a property:
                // a new copy takes them whole.
                .chain(server.voxel_property(id)),
        );
        properties.shrink_to_fit();
        Node {
            id,
            class: match &inst.unknown_class {
                Some(name) => NodeClass::Unknown(name.to_string()),
                None => NodeClass::Known(inst.class),
            },
            name: inst.name().to_owned(),
            properties,
            attributes: inst.attributes.clone(),
            tags: inst.tags().to_vec(),
            children: Vec::new(),
        }
    }
}

struct Moves(FxHashMap<InstanceId, Vec<(usize, bool)>>);

impl Moves {
    fn new(pending: &[Change]) -> Self {
        let mut found: FxHashMap<InstanceId, Vec<(usize, bool)>> = FxHashMap::default();
        for (position, change) in pending.iter().enumerate() {
            match change {
                Change::Reparented { id, .. } => {
                    found.entry(*id).or_default().push((position, true));
                }
                Change::Destroying(id) => found.entry(*id).or_default().push((position, false)),
                _ => {}
            }
        }
        Self(found)
    }

    fn after(&self, id: InstanceId, position: usize) -> Option<(usize, bool)> {
        let all = self.0.get(&id)?;
        all.get(all.partition_point(|&(at, _)| at <= position))
            .copied()
    }

    fn moves_on(&self, id: InstanceId, ancestors: &[InstanceId], position: usize) -> bool {
        self.after(id, position).is_some_and(|(own, reparented)| {
            reparented
                && ancestors
                    .iter()
                    .filter_map(|&ancestor| self.after(ancestor, position))
                    .all(|(at, _)| own < at)
        })
    }
}

fn destroyed_in_place(
    pending: &[Change],
    count: usize,
    parent: PropertyId,
) -> FxHashMap<InstanceId, Vec<(usize, InstanceId)>> {
    let mut destroying = FxHashMap::default();
    let mut moved = rustc_hash::FxHashSet::default();
    let mut out: FxHashMap<InstanceId, Vec<(usize, InstanceId)>> = FxHashMap::default();
    let mut left = FxHashMap::default();
    for (position, change) in pending[..count].iter().enumerate() {
        match change {
            Change::Destroying(id) => {
                destroying.insert(*id, position);
            }
            Change::Reparented {
                id, old_ancestors, ..
            } => {
                if moved.insert(*id)
                    && let Some(&at) = destroying.get(id)
                    && let Some(&old) = old_ancestors.first()
                {
                    out.entry(old).or_default().push((position, *id));
                    left.insert(*id, at);
                }
            }
            _ => {}
        }
    }
    let Some(&first) = left.values().min() else {
        return out;
    };
    let mut written = rustc_hash::FxHashSet::default();
    for (position, change) in pending.iter().enumerate().skip(first + 1) {
        let id = match change {
            Change::Property { id, property } if *property != parent => id,
            Change::Attribute { id, .. }
            | Change::TagAdded { id, .. }
            | Change::TagRemoved { id, .. }
            | Change::Voxels { id, .. } => id,
            _ => continue,
        };
        if left.get(id).is_some_and(|&at| position > at) {
            written.insert(*id);
        }
    }
    for dying in out.values_mut() {
        dying.retain(|(_, id)| !written.contains(id));
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Audience {
    Nobody,
    Player(InstanceId),
    Everyone,
}

impl Audience {
    pub fn includes(self, player: InstanceId) -> bool {
        match self {
            Self::Nobody => false,
            Self::Player(only) => only == player,
            Self::Everyone => true,
        }
    }
}

pub fn audience(server: &Dom, ancestors: &[InstanceId]) -> Audience {
    if ancestors.last() != Some(&server.root()) {
        return Audience::Nobody;
    }
    let mut seen = Audience::Everyone;
    for pair in ancestors.windows(2) {
        match shown_to(server, pair[0], Some(pair[1])) {
            Audience::Everyone => {}
            Audience::Player(player) if seen.includes(player) => seen = Audience::Player(player),
            _ => return Audience::Nobody,
        }
    }
    seen
}

fn shown_to(server: &Dom, id: InstanceId, parent: Option<InstanceId>) -> Audience {
    let Some(inst) = server.get(id) else {
        return Audience::Nobody;
    };
    let flags = server.database().class(inst.class).flags;
    // The API dump marks Chat NotReplicated, but Roblox's chat
    // window waits for what it holds on clients.
    if server.is_provided(id) || (flags.not_replicated && server.class_name(id) != "Chat") {
        return Audience::Nobody;
    }
    match parent {
        _ if !flags.player_replicated => Audience::Everyone,
        Some(player) => Audience::Player(player),
        None => Audience::Nobody,
    }
}

pub(super) fn always_sent(property: PropertyId) -> bool {
    rule(property) == Rule::Sent
}

/// A property's value as a client receives it, or `None` if it's withheld.
fn replicated_value(server: &Dom, id: InstanceId, property: PropertyId) -> Option<Value> {
    if withheld(server, id, property) {
        return None;
    }
    server.property(id, property)
}

fn withheld(server: &Dom, id: InstanceId, property: PropertyId) -> bool {
    match rule(property) {
        Rule::Sent => false,
        Rule::Withheld => true,
        // An anchored part's velocity carries what stands on it (a
        // conveyor) on the clients that simulate their characters too
        // (observed: a client-owned character rides one). A moving part's
        // goes with its pose instead.
        Rule::Anchored => server.bool_property(id, "Anchored") != Some(true),
        // Server `Script` source stays on the server; RunContext Client
        // scripts run on the client, so their source goes.
        Rule::Source => {
            server.class_name(id) == "Script"
                && server.enum_property(id, "RunContext")
                    != Some(rook_types::RunContext::Client.value())
        }
    }
}

/// A part's pose properties, which replication sends together.
struct Pose {
    cframe: PropertyId,
    anchored: PropertyId,
    velocities: [PropertyId; 2],
}

impl Pose {
    fn get() -> &'static Self {
        static POSE: std::sync::LazyLock<Pose> = std::sync::LazyLock::new(|| {
            let db = rook_reflection::database();
            let part = db.class_by_name("BasePart").expect("BasePart class").id;
            let id = |name| db.find_property(part, name).expect(name).id;
            Pose {
                cframe: id("CFrame"),
                anchored: id("Anchored"),
                velocities: [id("AssemblyLinearVelocity"), id("AssemblyAngularVelocity")],
            }
        });
        &POSE
    }
}

/// Whether a property's changes reach clients, as far as the property
/// alone says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rule {
    Sent,
    Withheld,
    /// Sent for anchored parts only.
    Anchored,
    /// `Source`: withheld for server Scripts.
    Source,
}

/// [`Rule`]s by property, worked out once: replication looks at every
/// journal entry, for every client.
fn rule(property: PropertyId) -> Rule {
    static RULES: std::sync::LazyLock<Vec<Rule>> = std::sync::LazyLock::new(|| {
        let db = rook_reflection::database();
        (0..db.property_count())
            .map(|i| rule_of(db, db.property(PropertyId(i as u32))))
            .collect()
    });
    RULES[property.0 as usize]
}

fn rule_of(db: &rook_reflection::Database, prop: &rook_reflection::Property) -> Rule {
    // Properties that serialize under another name (`Size` as `size`,
    // `Color` as `Color3uint8`, `Shape` as `shape`) are marked NotReplicated
    // in the API dump because Roblox replicates them under that other name.
    // The value still reaches clients.
    let replicated_as_other = matches!(
        prop.kind,
        PropertyKind::Canonical(Serialization::SerializesAs(_))
    );
    if prop.flags.not_replicated && !replicated_as_other && !replicated_by_twin(db, prop) {
        return match prop.name {
            "AssemblyLinearVelocity" | "AssemblyAngularVelocity" => Rule::Anchored,
            _ => Rule::Withheld,
        };
    }
    if prop.name == "Source" {
        return Rule::Source;
    }
    // Properties that only exist to carry another one in files.
    let carrier = matches!(prop.kind, PropertyKind::Alias { .. })
        || matches!(
            prop.kind,
            PropertyKind::Canonical(Serialization::Migrate { .. })
        );
    if carrier { Rule::Withheld } else { Rule::Sent }
}

/// Whether Roblox sends a NotReplicated property to clients through a
/// hidden twin that Rook doesn't store, so Rook must send the property
/// itself. The list and how it was found are in
/// `docs/behavior/replication.md`.
fn replicated_by_twin(db: &rook_reflection::Database, prop: &rook_reflection::Property) -> bool {
    if matches!(
        (db.class(prop.owner).name, prop.name),
        ("Sound", "PlaybackSpeed")
            | ("Player", "Team")
            | ("Workspace", "CollisionGroups")
            | ("Terrain", "SmoothGrid")
            | ("TextSource", "UserId")
    ) {
        return true;
    }
    let replicated = |name: &str| {
        db.find_property(prop.owner, name)
            .is_some_and(|twin| twin.owner == prop.owner && !twin.flags.not_replicated)
    };
    ["Replicator", "Replicate", "Replicating"]
        .iter()
        .any(|suffix| replicated(&format!("{}{suffix}", prop.name)))
        || prop.name.strip_suffix("Xml").is_some_and(replicated)
}

#[cfg(test)]
mod twin_tests {
    use super::*;

    /// Exactly these saved, NotReplicated properties reach clients.
    #[test]
    fn replicated_twins() {
        let db = rook_reflection::database();
        let mut found: Vec<String> = (0..db.property_count())
            .map(|i| db.property(PropertyId(i as u32)))
            .filter(|p| p.flags.not_replicated && replicated_by_twin(db, p))
            .map(|p| format!("{}.{}", db.class(p.owner).name, p.name))
            .collect();
        found.sort();
        assert_eq!(
            found,
            [
                "BallSocketConstraint.MaxFrictionTorqueXml",
                "BasePart.CollisionGroup",
                "Humanoid.Jump",
                "Instance.Attributes",
                "MeshPart.RenderFidelity",
                "Player.AccountAge",
                "Player.MembershipType",
                "Player.Team",
                "Sound.PlaybackSpeed",
                "Sound.Playing",
                "Sound.TimePosition",
                "Terrain.SmoothGrid",
                "TextSource.UserId",
                "VideoFrame.Playing",
                "VideoFrame.TimePosition",
                "Workspace.CollisionGroups",
            ]
        );
    }
}
