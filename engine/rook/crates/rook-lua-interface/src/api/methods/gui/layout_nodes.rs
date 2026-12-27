//! LayerCollector:GetLayoutNodeTree: the laid-out GUI tree as a
//! Dictionary (creator-docs declares only `Dictionary` and marks it
//! deprecated; the keys here are Rook's own node shape).

use mlua::{Lua, Table};
use rook_dom::InstanceId;
use rook_gui::LayoutNode;
use rook_types::Vector2;

use crate::api::instance::push_instance;
use crate::api::methods::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::types::LVector2;

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("LayerCollector", "GetLayoutNodeTree") => get_layout_node_tree,
        _ => return None,
    })
}

fn get_layout_node_tree(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    if !crate::api::scripts::caller_is_core(lua) {
        return Err(ScriptError(
            "Internal Permission is required for this feature.".into(),
        ));
    }
    super::layouts::refresh(lua, None, false);
    let root = with_world(lua, |w| {
        w.gui.sync_for(&mut w.dom, this);
        w.gui.layout_node_tree(&w.dom, this)
    });
    let Some(root) = root else {
        return Outcome::ret(lua, lua.create_table()?);
    };
    let table = node_table(lua, &root)?;
    Outcome::ret(lua, table)
}

fn node_table(lua: &Lua, node: &LayoutNode) -> ApiResult<Table> {
    let table = lua.create_table()?;
    table.raw_set("Instance", push_instance(lua, node.instance)?)?;
    table.raw_set("ClassName", node.class_name.as_str())?;
    table.raw_set("Name", node.name.as_str())?;
    table.raw_set(
        "AbsolutePosition",
        LVector2(Vector2::new(node.position.x, node.position.y)),
    )?;
    table.raw_set(
        "AbsoluteSize",
        LVector2(Vector2::new(node.size.x, node.size.y)),
    )?;
    table.raw_set("AbsoluteRotation", node.rotation)?;
    table.raw_set("Visible", node.visible)?;
    let children = lua.create_table_with_capacity(node.children.len(), 0)?;
    for (i, child) in node.children.iter().enumerate() {
        children.raw_set(i + 1, node_table(lua, child)?)?;
    }
    table.raw_set("Children", children)?;
    Ok(table)
}
