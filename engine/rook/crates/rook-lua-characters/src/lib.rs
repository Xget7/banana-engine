mod animation;
mod api {
    pub(crate) use rook_lua::api::*;

    pub(crate) mod methods {
        pub(crate) use rook_lua::api::methods::*;

        pub(crate) mod animation;
        pub(crate) mod camera;
        pub(crate) mod characters;
        pub(crate) mod player_scripts;
        pub(crate) mod prompts;
        pub(crate) mod teleport;
        pub(crate) mod tools;
    }

    pub(crate) mod properties {
        pub(crate) use rook_lua::api::properties::*;

        pub(crate) mod animation;
        pub(crate) mod float_curve;
        pub(crate) mod grip;
        pub(crate) mod marker_curve;
        pub(crate) mod rotation_curve;
        pub(crate) mod value_curve;
    }
}
mod calls {
    pub(crate) mod animation;
    pub(crate) mod characters;
    pub(crate) mod prompts;
    pub(crate) mod tools;
}
mod characters_area;

pub use animation::clips::{ClipPart, SharedClip};
pub use animation::read_animation;
pub use animation::replication::{TrackChange, TrackChanged, TrackMessage};
pub use api::methods::camera::rays::{Lens, rolled, viewport_ray};
pub use api::methods::characters::movement::OwnState;
pub use api::methods::characters::movement::disabled_states as humanoid_disabled_states;
pub use api::methods::characters::movement::drives as humanoid_drives;
pub use api::methods::characters::movement::face_camera;
pub use api::methods::characters::movement::walks::{Goal as WalkGoal, Told, WalkOrder};
pub use api::methods::characters::{
    Avatar, BuildDefaultScript, BuildRig, DefaultScript, DefaultScripts, Dressed, RigSource, Scales,
};
pub use api::methods::prompts::{Action as PromptAction, ActionKind as PromptActionKind};
pub use api::methods::tools::{Activation as ToolActivation, ToolMove};
pub use characters_area::{CharactersWorld, prelude};

use rook_dom::Dom;
use rook_lua::runtime::scheduler::Clock;
use rook_lua::*;

pub fn register() {
    rook_lua::runtime::area::register(&characters_area::AREA);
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
