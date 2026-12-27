mod api {
    pub(crate) use rook_lua::api::*;

    pub(crate) mod methods {
        pub(crate) use rook_lua::api::methods::*;

        pub(crate) mod context_actions;
        pub(crate) mod controller;
        pub(crate) mod gui;
        pub(crate) mod input;
        pub(crate) mod input_actions;
        pub(crate) mod localization;
        pub(crate) mod style;
        pub(crate) mod user_settings;
    }
}
mod calls {
    pub(crate) mod interface;
}
mod interface_area;
mod styles;

pub use calls::interface::InterfaceRuntime;
pub use interface_area::{INTERFACE, InterfaceWorld};

use rook_dom::Dom;
use rook_lua::runtime::scheduler::Clock;
use rook_lua::*;

pub fn register() {
    rook_lua::runtime::area::register(&interface_area::AREA);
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
