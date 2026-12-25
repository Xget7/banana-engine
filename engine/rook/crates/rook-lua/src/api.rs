pub(crate) mod globals;
pub(crate) mod instance;
pub(crate) mod methods;
pub(crate) mod properties;
pub(crate) mod sandbox;
pub(crate) mod scripts;
pub(crate) mod signal;

pub(crate) use methods::physics::models::pivot_of;

use mlua::Lua;

pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    instance::install(lua)?;
    signal::install(lua)?;
    globals::install(lua)?;
    scripts::install(lua)?;
    methods::content::assets::install(lua)?;
    methods::web::requests::install(lua)?;
    methods::web::http::install(lua)?;
    methods::remotes::install(lua)?;
    methods::gui::layouts::install(lua)?;
    methods::gui::text::install(lua)?;
    methods::characters::wrap::files::install(lua)?;
    methods::gui::text_chat::install(lua)?;
    methods::instances::collections::install(lua)?;
    Ok(())
}
