//! What the engine asks of a [`crate::Runtime`], by topic: each part is an
//! `impl Runtime` block of the calls one area of the engine makes.

pub(crate) mod capture;
pub mod content;
pub mod frame;
pub(crate) mod gui_drag;
pub(crate) mod hosting;
pub mod input;
pub(crate) mod remotes;
pub(crate) mod run_service;
pub mod scripts;
pub(crate) mod space;
pub(crate) mod tweens;
