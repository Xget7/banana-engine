use mlua::{AnyUserData, Function, Lua, Table};

use super::layouts;
use crate::api::instance::{borrowed_id, push_instance};
use crate::runtime::ctx::with_world;

pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    let std: Table = lua.named_registry_value("rook.std")?;
    std.set(
        "pages",
        lua.create_function(|lua, inst: AnyUserData| {
            let id = borrowed_id(&inst)?;
            layouts::refresh(lua, None, false);
            let pages = with_world(lua, |w| w.gui.pages(&mut w.dom, id));
            (pages.into_iter())
                .map(|p| push_instance(lua, p))
                .collect::<mlua::Result<Vec<_>>>()
        })?,
    )?;
    std.set(
        "turn_pages",
        lua.create_function(|lua, (inst, at): (AnyUserData, Option<f32>)| {
            let id = borrowed_id(&inst)?;
            with_world(lua, |w| w.gui.turn_pages(id, at));
            Ok(())
        })?,
    )?;
    let pages: Table = lua
        .load(include_str!("../../luau/page_layout.luau"))
        .set_name("=[rook] UIPageLayout")
        .call(std.clone())?;
    std.set("page_layout", pages)?;
    let actions: Table = lua
        .load(include_str!("../../luau/context_action.luau"))
        .set_name("=[rook] ContextActionService")
        .call(std.clone())?;
    lua.set_named_registry_value("rook.context_action", actions.get::<Function>("input")?)?;
    std.set("context_action", actions)?;
    Ok(())
}
