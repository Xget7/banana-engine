mod geometry;
mod islands;
mod jump;
mod links;
mod mesh;
mod modifiers;
mod paths;
mod search;

pub use paths::{InvalidStart, Navigation, Ticket, Transition, Waypoint};

use std::collections::BTreeMap;

use rook_reflection::database;

const JUMP: &str = "Jump";
const JUMP_COST: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Walk,
    Jump,
    Custom(usize),
}

impl Action {
    fn value(self) -> u32 {
        static VALUES: std::sync::LazyLock<[u32; 3]> = std::sync::LazyLock::new(|| {
            let action = database()
                .enum_by_name("PathWaypointAction")
                .expect("PathWaypointAction")
                .id;
            ["Walk", JUMP, "Custom"].map(|name| {
                database()
                    .enum_info(action)
                    .item_value(name)
                    .expect("PathWaypointAction item")
            })
        });
        VALUES[match self {
            Self::Walk => 0,
            Self::Jump => 1,
            Self::Custom(_) => 2,
        }]
    }
}

#[derive(Clone, Debug)]
pub struct Agent {
    pub radius: f32,
    pub radius_explicit: bool,
    pub height: f32,
    pub can_jump: bool,
    pub waypoint_spacing: f32,
    pub costs: BTreeMap<String, f32>,
}

impl Default for Agent {
    fn default() -> Self {
        Self {
            radius: 2.0,
            radius_explicit: false,
            height: 5.0,
            can_jump: true,
            waypoint_spacing: 4.0,
            costs: BTreeMap::new(),
        }
    }
}

impl Agent {
    fn rate(&self, area: &str) -> f32 {
        self.costs.get(area).copied().unwrap_or(1.0)
    }

    fn jump_rate(&self) -> f32 {
        self.costs.get(JUMP).copied().unwrap_or(JUMP_COST)
    }
}
