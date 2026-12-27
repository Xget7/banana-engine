//! What runs scripts: the `World` a DataModel's scripts share, the
//! `scheduler` and Luau `threads` it resumes, `signal`s and their
//! connections, the `ctx` that hands script calls the World, compiled
//! `bytecode`, and what `collect`ion and `removal` free.

pub mod area;
pub mod bytecode;
pub mod collect;
pub mod ctx;
pub(crate) mod log_history;
pub mod removal;
pub mod scheduler;
pub mod signal;
pub mod styled;
pub mod threads;
pub mod world;
