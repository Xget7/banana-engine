use super::*;
use rook_dom::Dom;
use rook_net::{Foci, Index, Radii};
use rook_physics::assembly::{Assembly, Clusters};
use rook_physics::ownership::Holds;
use rook_types::{Value, Vector3};

fn position(dom: &Dom, part: InstanceId) -> Option<Vector3> {
    match dom.property(part, cframe_property())? {
        Value::CFrame(frame) => Some(Vector3::new(
            frame.position.x,
            frame.position.y,
            frame.position.z,
        )),
        _ => None,
    }
}

fn joined(dom: &Dom, part: InstanceId, clusters: &mut Clusters) -> Vec<InstanceId> {
    if rook_physics::joints::part_joints(dom, part).is_empty() {
        return Vec::new();
    }
    let Some(assembly) = Assembly::of_with(dom, part, clusters) else {
        return Vec::new();
    };
    (assembly.members.iter().map(|m| m.part))
        .filter(|&p| !assembly.anchored || dom.bool_property(p, "Anchored") == Some(true))
        .collect()
}

impl ServerHost {
    pub(super) fn start_streaming(&mut self, source: &mut Source) {
        let w = self.server.runtime().world();
        let Some(radii) = Radii::read(&w.dom) else {
            return;
        };
        let index = self.streaming.get_or_insert_with(|| Index::new(&w.dom));
        source.stream(radii, index);
    }

    fn note_held_areas(&self) {
        if self.streaming.is_none() {
            return;
        }
        let holds = (self.clients.iter())
            .filter_map(|link| {
                let area = link.source.held_area()?;
                let holds = Holds::new(move |dom: &Dom, parts: &[InstanceId]| {
                    let mut clusters = Clusters::default();
                    parts.iter().all(|&part| {
                        area.wants(dom, part)
                            || Assembly::of_with(dom, part, &mut clusters)
                                .is_some_and(|a| a.members.iter().any(|m| area.wants(dom, m.part)))
                    })
                });
                Some((link.player?, holds))
            })
            .collect();
        self.server.runtime().world_mut().client_holds = holds;
    }

    pub(super) fn keep_simulated(&self, client: usize, owned: &mut Vec<InstanceId>) {
        let Some(index) = &self.streaming else {
            return;
        };
        let w = self.server.runtime().world();
        let source = &self.clients[client].source;
        let mut clusters = Clusters::default();
        let mut decided: FxHashMap<InstanceId, bool> = FxHashMap::default();
        owned.retain(|&part| {
            if let Some(&simulated) = decided.get(&part) {
                return simulated;
            }
            let mut members: Vec<InstanceId> = Assembly::of_with(&w.dom, part, &mut clusters)
                .map(|a| a.members.iter().map(|m| m.part).collect())
                .unwrap_or_default();
            members.push(part);
            let simulated =
                source.visible(&w.dom, part) && members.iter().any(|&p| source.wants(index, p));
            decided.extend(members.into_iter().map(|p| (p, simulated)));
            simulated
        });
    }

    pub(super) fn restream(&mut self, clients: std::ops::Range<usize>) {
        let Some(index) = &mut self.streaming else {
            return;
        };
        profiling::scope!("Server::restream");
        let w = self.server.runtime().world();
        let dom = &w.dom;
        let changes = index.ingest(dom);
        if !changes.is_empty() {
            for link in &mut self.clients {
                link.source.note(index, &changes);
            }
        }
        let now = w.scheduler.now();
        let mut clusters = Clusters::default();
        let mut asked = Vec::new();
        for link in &mut self.clients[clients] {
            let Some(player) = link.player else {
                continue;
            };
            let chosen = dom
                .ref_property(player, "ReplicationFocus")
                .or_else(|| rook_lua::character_root(dom, player));
            if let Some(at) = chosen.and_then(|part| position(dom, part)) {
                link.focus = Some(at);
            }
            let mut focus: Vec<Vector3> = link.focus.into_iter().collect();
            focus.extend(
                (w.replication_foci(player).into_iter()).filter_map(|part| position(dom, part)),
            );
            let around: Vec<Vector3> = (w.pending_stream_requests(player).into_iter())
                .map(|(at, _)| at)
                .collect();
            let persistent = (w.persistent_players.iter())
                .filter(|(_, players)| players.contains(&player))
                .map(|(&model, _)| model)
                .collect();
            if !around.is_empty() {
                asked.push(player);
            }
            let foci = Foci {
                focus: &focus,
                around: &around,
                persistent: &persistent,
                now,
            };
            (link.source).restream(dom, index, &foci, &mut |part| {
                joined(dom, part, &mut clusters)
            });
        }
        drop(w);
        self.note_held_areas();
        for player in asked {
            self.server.runtime().answer_stream_requests(player);
        }
    }
}
