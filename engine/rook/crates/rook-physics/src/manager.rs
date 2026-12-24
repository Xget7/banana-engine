mod motion;
mod sensor;

use super::*;

use joints::movers::{State, stoppable, swing, turn};
use sensing::{Ahead, Feeler, horizontal};
use sensor::{Reach, Source, Surface};

pub use sensor::Sensed;

const OWN_REACH: f32 = 1.0;

#[derive(Debug, Default)]
pub(crate) struct Managers {
    ids: FxHashSet<InstanceId>,
    current: FxHashMap<InstanceId, InstanceId>,
    controllers: FxHashSet<InstanceId>,
    unsensed: std::collections::BTreeSet<InstanceId>,
    holding: FxHashSet<RigidBodyHandle>,
    driving: Vec<Manager>,
}

#[derive(Debug, Default)]
pub struct Readied {
    pub active: Vec<(InstanceId, bool)>,
    pub sensors: Vec<InstanceId>,
    pub first: Vec<InstanceId>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Balance {
    speed: f32,
    torque: f32,
    rigid: bool,
}

#[derive(Debug, Clone, PartialEq)]
enum Kind {
    Ground {
        balance: Balance,
        turn_speed: f32,
        speeds_up_in: f32,
        slows_down_in: f32,
        offset: f32,
        friction: f32,
        friction_weight: f32,
    },
    Air {
        balance: Balance,
        turn_speed: f32,
        turn_torque: f32,
        force: f32,
        keeps_moving: bool,
        keeps_turning: bool,
    },
    Swim {
        speeds: glam::Vec3,
        torques: glam::Vec3,
        rigid: bool,
    },
    Climb {
        balance: Balance,
        force: f32,
    },
}

#[derive(Debug, Clone, PartialEq)]
struct Manager {
    root: InstanceId,
    controller: InstanceId,
    half_height: f32,
    up: glam::Vec3,
    facing: glam::Vec3,
    full_speed: f32,
    velocity: glam::Vec3,
    kind: Kind,
    source: Source,
    sensed: Option<InstanceId>,
}

fn number(dom: &Dom, id: InstanceId, name: &str) -> f32 {
    dom.float_property(id, name)
        .filter(|v| !v.is_nan())
        .unwrap_or(0.0)
}

fn vector(dom: &Dom, id: InstanceId, name: &str) -> glam::Vec3 {
    dom.vector3_property(id, name)
        .filter(|v| v.is_finite())
        .unwrap_or_default()
}

fn flag(dom: &Dom, id: InstanceId, name: &str) -> bool {
    dom.bool_property(id, name) == Some(true)
}

impl Manager {
    fn read(dom: &Dom, id: InstanceId) -> Option<Self> {
        let root = dom.ref_property(id, "RootPart")?;
        let controller = dom.ref_property(id, "ActiveController")?;
        let size = dom.vector3_property(root, "Size")?;
        let n = |name| number(dom, controller, name);
        let turn_speed = number(dom, id, "BaseTurnSpeed").max(0.0);
        let rigid = flag(dom, controller, "BalanceRigidityEnabled");
        let balance = || Balance {
            speed: n("BalanceSpeed").max(0.0),
            torque: n("BalanceMaxTorque").max(0.0),
            rigid,
        };
        let mut source = Source::Unneeded;
        let mut sensed = None;
        let kind = match dom.class_name(controller) {
            "GroundController" => {
                sensed = dom.ref_property(id, "GroundSensor");
                source = match sensed {
                    Some(_) => Source::read(dom, sensed),
                    None => Source::Sensing(Reach::own(
                        root,
                        size,
                        n("GroundOffset").max(0.0) + OWN_REACH,
                    )),
                };
                Kind::Ground {
                    balance: balance(),
                    turn_speed: turn_speed * n("TurnSpeedFactor").max(0.0),
                    speeds_up_in: n("AccelerationTime"),
                    slows_down_in: n("DecelerationTime"),
                    offset: n("GroundOffset"),
                    friction: n("Friction").max(0.0),
                    friction_weight: n("FrictionWeight").max(0.0),
                }
            }
            "AirController" => Kind::Air {
                balance: balance(),
                turn_speed: turn_speed * n("TurnSpeedFactor").max(0.0),
                turn_torque: n("TurnMaxTorque").max(0.0),
                force: n("MoveMaxForce").max(0.0),
                keeps_moving: flag(dom, controller, "MaintainLinearMomentum"),
                keeps_turning: flag(dom, controller, "MaintainAngularMomentum"),
            },
            "SwimController" => Kind::Swim {
                speeds: turn_speed
                    * glam::Vec3::new(
                        n("PitchSpeedFactor").max(0.0),
                        1.0,
                        n("RollSpeedFactor").max(0.0),
                    ),
                torques: glam::Vec3::new(
                    n("PitchMaxTorque").max(0.0),
                    f32::INFINITY,
                    n("RollMaxTorque").max(0.0),
                ),
                rigid,
            },
            "ClimbController" => {
                sensed = dom.ref_property(id, "ClimbSensor");
                source = Source::read(dom, sensed);
                Kind::Climb {
                    balance: balance(),
                    force: n("MoveMaxForce").max(0.0),
                }
            }
            _ => return None,
        };
        let full_speed = number(dom, id, "BaseMoveSpeed") * n("MoveSpeedFactor");
        Some(Self {
            root,
            controller,
            half_height: size.y * 0.5,
            up: vector(dom, id, "UpDirection").normalize_or(glam::Vec3::Y),
            facing: vector(dom, id, "FacingDirection").normalize_or_zero(),
            full_speed,
            velocity: vector(dom, id, "MovingDirection").clamp_length_max(1.0) * full_speed,
            kind,
            sensed: sensed.filter(|_| matches!(source, Source::Sensing(_))),
            source,
        })
    }
}

impl Physics {
    pub(crate) fn notice_manager(&mut self, id: InstanceId, class: &str) {
        match class {
            "ControllerManager" => {
                self.managers.ids.insert(id);
            }
            "GroundController" | "AirController" | "SwimController" | "ClimbController" => {
                self.managers.controllers.insert(id);
            }
            "ControllerPartSensor" | "FluidForceSensor" => {
                self.managers.unsensed.insert(id);
            }
            _ => {}
        }
    }

    fn first_sensed(&mut self, dom: &Dom) -> Vec<InstanceId> {
        let mut ready = Vec::new();
        self.managers.unsensed.retain(|&sensor| {
            if dom.is_destroyed(sensor) {
                return false;
            }
            let held = dom
                .parent(sensor)
                .is_some_and(|part| shape::is_part(dom, part) && self.parts.contains_key(&part));
            if held {
                ready.push(sensor);
            }
            !held
        });
        ready
    }

    pub fn ready_managers(&mut self, dom: &mut Dom) -> Readied {
        self.managers.driving.clear();
        self.managers.holding.clear();
        if !self.managers.unsensed.is_empty() {
            self.prepare(dom);
        }
        let first = self.first_sensed(dom);
        if self.managers.ids.is_empty() && self.managers.controllers.is_empty() {
            return Readied {
                first,
                ..Readied::default()
            };
        }
        self.managers.ids.retain(|&id| !dom.is_destroyed(id));
        (self.managers.controllers).retain(|&id| !dom.is_destroyed(id));
        self.prepare(dom);
        let mut idle = FxHashSet::default();
        self.managers.current.retain(|&manager, &mut controller| {
            let kept = !dom.is_destroyed(manager);
            if !kept {
                idle.insert(controller);
            }
            kept
        });
        let Some(ws) = dom.find_service("Workspace") else {
            return Readied {
                first,
                ..Readied::default()
            };
        };
        let mut ids: Vec<InstanceId> = self.managers.ids.iter().copied().collect();
        ids.sort_unstable();
        let mut active = FxHashSet::default();
        let mut sensors = Vec::new();
        for id in ids {
            match dom.ref_property(id, "ActiveController") {
                Some(controller) => {
                    self.managers.current.insert(id, controller);
                    idle.insert(controller);
                }
                None => idle.extend(self.managers.current.remove(&id)),
            }
            if !in_workspace_world(dom, ws, id) {
                continue;
            }
            let Some(manager) = Manager::read(dom, id) else {
                continue;
            };
            let Some(body) = self.body_of(manager.root) else {
                continue;
            };
            if self.bodies[&body].asm.anchored || !self.managers.holding.insert(body) {
                continue;
            }
            sensors.extend(manager.sensed);
            if matches!(manager.source, Source::Unneeded) || self.felt(&manager.source).is_some() {
                active.insert(manager.controller);
            }
            if !self.bodies[&body].remote {
                self.world.bodies[body].wake_up(true);
                self.managers.driving.push(manager);
            }
        }
        let mut changes: Vec<(InstanceId, bool)> = (self.managers.controllers.iter())
            .filter(|id| active.contains(id) || idle.contains(id))
            .map(|&id| (id, active.contains(&id)))
            .filter(|&(id, active)| flag(dom, id, "Active") != active)
            .collect();
        changes.sort_unstable();
        Readied {
            active: changes,
            sensors,
            first,
        }
    }

    pub fn is_managed(&self, root: InstanceId) -> bool {
        !self.managers.holding.is_empty()
            && (self.body_of(root)).is_some_and(|body| self.managers.holding.contains(&body))
    }

    pub(crate) fn steer_managed(&mut self, h: f32) {
        if self.managers.driving.is_empty() {
            return;
        }
        let managers = std::mem::take(&mut self.managers.driving);
        for manager in &managers {
            self.steer_manager(manager, h);
        }
        self.managers.driving = managers;
    }
}
