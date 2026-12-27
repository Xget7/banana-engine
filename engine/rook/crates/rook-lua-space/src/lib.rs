mod api {
    pub(crate) use rook_lua::api::*;

    pub(crate) mod methods {
        pub(crate) use rook_lua::api::methods::*;

        pub(crate) mod asset_service;
        pub(crate) mod audio;
        pub(crate) mod editable_image;
        pub(crate) mod editable_mesh;
        pub(crate) mod effects;
        pub(crate) mod lighting;
        pub(crate) mod materials;
        pub(crate) mod navigation;
        pub(crate) mod physics;
        pub(crate) mod procedural_models;
        pub(crate) mod terrain;
        pub(crate) mod world_drag;
    }

    pub(crate) mod properties {
        pub(crate) use rook_lua::api::properties::*;

        pub(crate) mod sound;
    }
}
pub mod audio_api;
mod calls {
    pub(crate) mod space;
}
mod space_area;

pub use api::methods::terrain::MaterialSlotChange;
pub use calls::space::SpaceRuntime;
pub use space_area::{SPACE, SpaceWorld};

use rook_dom::Dom;
use rook_lua::runtime::scheduler::Clock;
use rook_lua::*;

pub fn register() {
    rook_lua::runtime::area::register(&space_area::AREA);
}

pub fn new(dom: Dom, clock: Clock) -> mlua::Result<Runtime> {
    register();
    Runtime::new(dom, clock)
}

pub fn new_client(dom: Dom, clock: Clock) -> mlua::Result<Runtime> {
    register();
    Runtime::new_client(dom, clock)
}

#[cfg(test)]
mod tests;
