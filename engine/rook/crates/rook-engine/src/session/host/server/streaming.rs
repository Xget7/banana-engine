use super::*;
use rook_dom::Dom;
use rook_net::{Foci, Index, Radii};
use rook_physics::assembly::{Assembly, Clusters};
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
        for player in asked {
            self.server.runtime().answer_stream_requests(player);
        }
    }
}
