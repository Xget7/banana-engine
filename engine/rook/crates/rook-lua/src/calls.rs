//! What the engine asks of a [`crate::Runtime`], by topic: each part is an
//! `impl Runtime` block of the calls one area of the engine makes.

pub(crate) mod animation;
pub(crate) mod capture;
pub(crate) mod characters;
pub(crate) mod content;
pub(crate) mod frame;
pub(crate) mod gui_drag;
pub(crate) mod hosting;
pub(crate) mod input;
pub(crate) mod prompts;
pub(crate) mod remotes;
pub(crate) mod run_service;
pub(crate) mod scripts;
pub(crate) mod terrain;
pub(crate) mod tools;
pub(crate) mod tweens;
pub(crate) mod world_drag;
