use rook_dom::InstanceId;

use crate::runtime::world::World;

/// The names a character's root part goes by, in the order they're looked
/// for.
const ROOT_NAMES: [&str; 3] = ["HumanoidRootPart", "Torso", "UpperTorso"];

/// A character's root part, the one answer to "where is this character"
/// (movement, `Humanoid.RootPart`, ClickDetector reach, the client's pose
/// sync, lassos): its model's HumanoidRootPart, else a legacy body's
/// Torso, else an R15 body's UpperTorso (Observed for `RootPart`; a lasso
/// measured starting at the HumanoidRootPart, not the Torso beside it).
pub fn root_part(dom: &rook_dom::Dom, model: InstanceId) -> Option<InstanceId> {
    ROOT_NAMES
        .into_iter()
        .filter_map(|name| dom.find_first_child(model, name, false))
        .find(|&p| dom.is_a(p, "BasePart"))
}

pub fn character_root(dom: &rook_dom::Dom, player: InstanceId) -> Option<InstanceId> {
    root_part(dom, dom.ref_property(player, "Character")?)
}

pub fn humanoid_root(dom: &rook_dom::Dom, humanoid: InstanceId) -> Option<InstanceId> {
    root_part(dom, dom.parent(humanoid)?)
}

/// The Humanoid whose root part `part` is. Cheap for any other part: it
/// looks no further than the part's name.
pub fn humanoid_of_root(dom: &rook_dom::Dom, part: InstanceId) -> Option<InstanceId> {
    if !ROOT_NAMES.contains(&dom.name(part)) {
        return None;
    }
    let model = dom.parent(part)?;
    let humanoid = dom.find_first_child_of_class(model, "Humanoid")?;
    (root_part(dom, model) == Some(part)).then_some(humanoid)
}

pub(crate) fn players_of(w: &World, this: InstanceId) -> Vec<InstanceId> {
    w.dom
        .children(this)
        .iter()
        .copied()
        .filter(|c| w.dom.is_a(*c, "Player"))
        .collect()
}
