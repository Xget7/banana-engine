mod api {
    pub(crate) use rook_lua::api::*;

    pub(crate) mod methods {
        pub(crate) use rook_lua::api::methods::*;

        pub(crate) mod chat;
        pub(crate) mod content;
        pub(crate) mod core;
        pub(crate) mod network;
        pub(crate) mod replicated_first;
        pub(crate) mod serialization;
        pub(crate) mod service_calls;
        pub(crate) mod web;
    }
}
mod calls {
    pub(crate) mod services;
}
mod services_area;

pub use api::methods::core::studio_test::{StudioTestRequest, StudioTestRuntime};
pub use api::methods::web::capture::{CaptureFrame, CaptureRequest};
pub use calls::services::ServicesRuntime;
pub use services_area::{SERVICES, ServicesWorld};

use rook_dom::Dom;
use rook_lua::runtime::scheduler::Clock;
use rook_lua::*;

pub fn register() {
    rook_lua::runtime::area::register(&services_area::AREA);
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
