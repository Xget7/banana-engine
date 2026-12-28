use rook_dom::{Dom, DomError, InstanceId};
use rook_reflection::PropertyId;
use rook_types::Value;
use rustc_hash::FxHashSet;

use super::loading::{clip_content_id, register_animation_clip};
use crate::characters_area::AT;
use crate::runtime::world::World;

const MOST_PARTS: usize = 4096;
const MOST_DEPTH: usize = 256;
const MOST_BYTES: usize = 1 << 20;
const PLAYER_CLIPS: usize = 64;
const PLAYER_BYTES: usize = 4 << 20;

const CLIPS: [&str; 2] = ["KeyframeSequence", "CurveAnimation"];
const INSIDE: [&str; 10] = [
    "Keyframe",
    "KeyframeMarker",
    "Pose",
    "NumberPose",
    "Folder",
    "FloatCurve",
    "Vector3Curve",
    "RotationCurve",
    "EulerRotationCurve",
    "MarkerCurve",
];

#[derive(Debug, Clone, PartialEq)]
pub struct SharedClip {
    pub id: String,
    pub parts: Vec<ClipPart>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipPart {
    pub parent: usize,
    pub class: String,
    pub name: String,
    pub properties: Vec<(PropertyId, Value)>,
    pub attributes: Vec<(String, Value)>,
    pub tags: Vec<String>,
}

impl SharedClip {
    pub fn bytes(&self) -> usize {
        let value = |v: &Value| format!("{v:?}").len();
        let part = |p: &ClipPart| {
            let properties: usize = p.properties.iter().map(|(_, v)| value(v)).sum();
            let attributes: usize = (p.attributes.iter())
                .map(|(name, v)| name.len() + value(v))
                .sum();
            let tags: usize = p.tags.iter().map(String::len).sum();
            p.name.len() + p.class.len() + properties + attributes + tags
        };
        self.id.len() + self.parts.iter().map(part).sum::<usize>()
    }

    pub fn is_valid(&self) -> bool {
        let Some((root, inside)) = self.parts.split_first() else {
            return false;
        };
        self.parts.len() <= MOST_PARTS
            && CLIPS.contains(&root.class.as_str())
            && inside.iter().all(|p| INSIDE.contains(&p.class.as_str()))
            && self.is_shallow_tree()
            && !self.parts.iter().any(ClipPart::refers)
            && self.bytes() <= MOST_BYTES
    }

    fn is_shallow_tree(&self) -> bool {
        let mut depths = vec![0];
        for part in &self.parts[1..] {
            match depths.get(part.parent) {
                Some(&depth) if depth < MOST_DEPTH => depths.push(depth + 1),
                _ => return false,
            }
        }
        true
    }
}

impl ClipPart {
    fn refers(&self) -> bool {
        let is_ref = |value: &Value| matches!(value, Value::Ref(_));
        self.properties.iter().any(|(_, value)| is_ref(value))
            || self.attributes.iter().any(|(_, value)| is_ref(value))
    }
}

#[derive(Debug, Default)]
pub(crate) struct Holders {
    server: bool,
    players: FxHashSet<InstanceId>,
    bytes: usize,
}

pub(crate) fn pack(dom: &Dom, root: InstanceId) -> Vec<ClipPart> {
    let mut parts = Vec::new();
    let mut waiting = vec![(root, 0)];
    while let Some((id, parent)) = waiting.pop() {
        let Some(instance) = dom.get(id) else {
            continue;
        };
        let at = parts.len();
        parts.push(ClipPart {
            parent,
            class: dom.class_name(id).to_owned(),
            name: instance.name().to_owned(),
            properties: (instance.properties().iter())
                .filter(|(_, value)| !matches!(value, Value::Ref(_)))
                .map(|(property, value)| (property, value.clone()))
                .collect(),
            attributes: (instance.attributes.iter())
                .map(|(name, value)| (name.to_owned(), value.clone()))
                .collect(),
            tags: instance.tags().to_vec(),
        });
        waiting.extend(dom.children(id).iter().rev().map(|&child| (child, at)));
    }
    parts
}

pub(crate) fn build(dom: &mut Dom, parts: &[ClipPart]) -> Result<InstanceId, DomError> {
    let mut made: Vec<InstanceId> = Vec::with_capacity(parts.len());
    let filled = fill(dom, parts, &mut made);
    if filled.is_err() {
        for id in made {
            dom.destroy(id).ok();
        }
    }
    filled
}

fn fill(
    dom: &mut Dom,
    parts: &[ClipPart],
    made: &mut Vec<InstanceId>,
) -> Result<InstanceId, DomError> {
    for part in parts {
        let parent = made.get(part.parent).copied();
        let id = dom.create_by_name(&part.class)?;
        made.push(id);
        dom.set_name(id, part.name.clone())?;
        for (property, value) in &part.properties {
            dom.set_property(id, *property, value.clone())?;
        }
        for (name, value) in &part.attributes {
            dom.set_attribute(id, name, Some(value.clone()))?;
        }
        dom.set_tags(id, part.tags.clone())?;
        dom.set_parent(id, parent)?;
    }
    Ok(made[0])
}

pub(crate) fn registered_here(w: &mut World, id: &str) {
    let server = !w.is_client;
    let a = &mut w.area[AT].animation;
    if server {
        if !a.clip_holders.contains_key(id) {
            a.clip_order.push(id.to_owned());
        }
        a.clip_holders.entry(id.to_owned()).or_default().server = true;
    } else if a.clips_sent.insert(id.to_owned()) {
        a.clips_unsent.push(id.to_owned());
    }
}

pub(crate) fn shared(w: &World, id: &str) -> Option<SharedClip> {
    let &stored = w.area[AT].animation.registered_clips.get(id)?;
    Some(SharedClip {
        id: id.to_owned(),
        parts: pack(&w.dom, stored),
    })
}

pub(crate) fn offered(w: &World, player: InstanceId, told: &FxHashSet<String>) -> Vec<String> {
    let a = &w.area[AT].animation;
    (a.clip_order.iter())
        .filter(|id| !told.contains(*id))
        .filter(|&id| (a.clip_holders.get(id)).is_some_and(|h| !h.players.contains(&player)))
        .cloned()
        .collect()
}

fn room(w: &World, player: InstanceId, bytes: usize) -> bool {
    let held = (w.area[AT].animation.clip_holders.values()).filter(|h| h.players.contains(&player));
    let (count, total) = held.fold((0, 0), |(n, sum), h| (n + 1, sum + h.bytes));
    count < PLAYER_CLIPS && total + bytes <= PLAYER_BYTES
}

pub(crate) fn receive(
    w: &mut World,
    from: Option<InstanceId>,
    clip: &SharedClip,
) -> Option<InstanceId> {
    if !clip.is_valid() {
        return None;
    }
    let bytes = clip.bytes();
    if let Some(player) = from {
        if !room(w, player, bytes) {
            return None;
        }
        let a = &mut w.area[AT].animation;
        if a.registered_clips.contains_key(&clip.id)
            && let Some(held) = a.clip_holders.get_mut(&clip.id)
        {
            held.players.insert(player);
            return None;
        }
    }
    if w.area[AT].animation.registered_clips.contains_key(&clip.id) {
        return None;
    }
    let built = build(&mut w.dom, &clip.parts).ok()?;
    let stored =
        (clip_content_id(&w.dom, built) == clip.id).then(|| register_animation_clip(w, built).1);
    w.dom.destroy(built).ok();
    if stored.is_some()
        && let Some(player) = from
    {
        let a = &mut w.area[AT].animation;
        a.clip_order.push(clip.id.clone());
        let held = a.clip_holders.entry(clip.id.clone()).or_default();
        held.players.insert(player);
        held.bytes = bytes;
    }
    stored
}

pub(crate) fn release(w: &mut World, player: InstanceId) -> Vec<String> {
    let a = &mut w.area[AT].animation;
    let mut gone = Vec::new();
    a.clip_holders.retain(|id, held| {
        held.players.remove(&player);
        let kept = held.server || !held.players.is_empty();
        if !kept {
            gone.push(id.clone());
        }
        kept
    });
    a.clip_order.retain(|id| !gone.contains(id));
    for id in &gone {
        if let Some(stored) = w.area[AT].animation.registered_clips.remove(id) {
            w.dom.destroy(stored).ok();
        }
        let key = super::ClipKey::Registered(super::loading::hashed_clip_key(id));
        w.area[AT].animation.clips.remove(&key);
    }
    gone
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(parent: usize, class: &str) -> ClipPart {
        ClipPart {
            parent,
            class: class.to_owned(),
            name: class.to_owned(),
            properties: Vec::new(),
            attributes: Vec::new(),
            tags: Vec::new(),
        }
    }

    #[test]
    fn a_player_can_only_send_a_clip_of_poses_and_curves() {
        let chain = |depth: usize| {
            let mut parts = vec![part(0, "KeyframeSequence")];
            parts.extend((0..depth).map(|at| part(at, "Pose")));
            parts
        };
        let mut pointing = part(0, "Pose");
        pointing.attributes = vec![("At".to_owned(), Value::Ref(None))];
        let mut long = part(0, "Pose");
        long.name = "a".repeat(MOST_BYTES);
        for (name, parts, expected) in [
            ("a clip", chain(8), true),
            ("nothing", Vec::new(), false),
            ("another root", vec![part(0, "Model")], false),
            (
                "a script",
                vec![part(0, "KeyframeSequence"), part(0, "Script")],
                false,
            ),
            (
                "a part with no parent",
                vec![part(0, "KeyframeSequence"), part(1, "Pose")],
                false,
            ),
            ("a deep chain", chain(MOST_DEPTH + 1), false),
            (
                "a reference",
                vec![part(0, "KeyframeSequence"), pointing],
                false,
            ),
            (
                "a long name",
                vec![part(0, "KeyframeSequence"), long],
                false,
            ),
        ] {
            let clip = SharedClip {
                id: String::new(),
                parts,
            };
            assert_eq!(clip.is_valid(), expected, "{name}");
        }
    }
}
