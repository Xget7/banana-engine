use mlua::Lua;
use rook_dom::InstanceId;

use crate::runtime::ctx::with_world;
use crate::runtime::world::World;

const ROOT_NAMES: [&str; 3] = ["HumanoidRootPart", "Torso", "UpperTorso"];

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

pub fn humanoid_of_root(dom: &rook_dom::Dom, part: InstanceId) -> Option<InstanceId> {
    if !ROOT_NAMES.contains(&dom.name(part)) {
        return None;
    }
    let model = dom.parent(part)?;
    let humanoid = dom.find_first_child_of_class(model, "Humanoid")?;
    (root_part(dom, model) == Some(part)).then_some(humanoid)
}

pub fn players_of(w: &World, this: InstanceId) -> Vec<InstanceId> {
    w.dom
        .children(this)
        .iter()
        .copied()
        .filter(|c| w.dom.is_a(*c, "Player"))
        .collect()
}

pub fn gui_inset(lua: &Lua) -> f32 {
    if with_world(lua, |w| w.is_client) {
        rook_gui::GUI_INSET
    } else {
        0.0
    }
}
