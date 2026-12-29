mod faces;
pub mod groups;
mod leaning;
pub mod materials;
mod mixing;
mod passing;
mod rolling;
mod summaries;
mod touches;
mod touching;
mod unsinking;

use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Mutex;

use rapier3d::prelude::*;
use rook_dom::InstanceId;

use crate::contacts::materials::{Properties, mix};

pub(crate) use leaning::Lean;
pub(crate) use mixing::{
    Bounced, Mixer, SKIN, SLIDING, friction, hooks_for, leave_bounces, pack, pack_velocity,
    unpack_velocity,
};
pub(crate) use passing::Passing;
pub(crate) use rolling::Rolling;
pub use summaries::CollisionSummary;
pub use touches::Touch;
pub(crate) use touches::{Collector, Tracker};
pub(crate) use unsinking::{BY_MASS, Speeds};
