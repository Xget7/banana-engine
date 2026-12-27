pub mod globals;
pub mod instance;
pub mod methods;
pub mod model_bounds;
pub mod properties;
pub(crate) mod sandbox;
pub mod scripts;
pub mod signal;

pub use model_bounds::pivot_of;

use mlua::Lua;

pub fn install(lua: &Lua) -> mlua::Result<()> {
    instance::install(lua)?;
    signal::install(lua)?;
    globals::install(lua)?;
    scripts::install(lua)?;
    methods::content::assets::install(lua)?;
    methods::web::requests::install(lua)?;
    methods::web::http::install(lua)?;
    methods::remotes::install(lua)?;
    methods::wrap_files::install(lua)?;
    crate::runtime::area::install(lua)?;
    methods::instances::collections::install(lua)?;
    Ok(())
}
