use super::*;
use crate::sensing::{Floor, Footprint};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sensed {
    pub part: InstanceId,
    pub position: glam::Vec3,
    pub normal: glam::Vec3,
    pub material: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Mode {
    Floor,
    Classic,
    Ladder { bottom: f32, top: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Reach {
    part: InstanceId,
    half: glam::Vec3,
    distance: f32,
    mode: Mode,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Source {
    Unneeded,
    Nothing,
    Sensing(Reach),
    Given {
        part: InstanceId,
        position: glam::Vec3,
        normal: glam::Vec3,
    },
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Surface {
    pub(super) part: InstanceId,
    pub(super) collider: Option<ColliderHandle>,
    pub(super) hit: glam::Vec3,
    pub(super) level: glam::Vec3,
    pub(super) normal: glam::Vec3,
    pub(super) velocity: glam::Vec3,
}

impl Surface {
    fn standing(floor: Floor, at: glam::Vec3) -> Self {
        Self {
            part: floor.part,
            collider: Some(floor.collider),
            hit: floor.point,
            level: glam::Vec3::new(at.x, floor.y, at.z),
            normal: floor.normal,
            velocity: floor.velocity,
        }
    }
}

impl Reach {
    pub(super) fn own(part: InstanceId, size: glam::Vec3, distance: f32) -> Self {
        Self {
            part,
            half: size * 0.5,
            distance,
            mode: Mode::Floor,
        }
    }

    pub(super) fn read(dom: &Dom, sensor: InstanceId) -> Option<Self> {
        let part = dom.parent(sensor).filter(|&p| is_part(dom, p))?;
        let mode = match dom.enum_item_property(sensor, "SensorMode") {
            Some("Ladder" | "ClassicLadder") => {
                let offset = number(dom, sensor, "LadderSearchOffset").max(0.0);
                let height = number(dom, sensor, "LadderSearchHeight").max(0.0);
                Mode::Ladder {
                    bottom: -offset,
                    top: height - offset,
                }
            }
            Some("ClassicFloor") => Mode::Classic,
            _ => Mode::Floor,
        };
        Some(Self {
            part,
            half: dom.vector3_property(part, "Size")? * 0.5,
            distance: number(dom, sensor, "SearchDistance").clamp(0.0, query::MAX_RAY_LENGTH),
            mode,
        })
    }
}

impl Source {
    pub(super) fn read(dom: &Dom, sensor: Option<InstanceId>) -> Self {
        let Some(sensor) = sensor.filter(|&s| dom.is_a(s, "ControllerPartSensor")) else {
            return Self::Nothing;
        };
        if dom.enum_item_property(sensor, "UpdateType") != Some("Manual") {
            return Reach::read(dom, sensor).map_or(Self::Nothing, Self::Sensing);
        }
        let given = || {
            Some(Self::Given {
                part: dom.ref_property(sensor, "SensedPart")?,
                position: (dom.cframe_property(sensor, "HitFrame")?.position)
                    .is_finite()
                    .then_some(dom.cframe_property(sensor, "HitFrame")?.position)?,
                normal: vector(dom, sensor, "HitNormal").try_normalize()?,
            })
        };
        given().unwrap_or(Self::Nothing)
    }
}

impl Physics {
    pub fn sense_part(&mut self, dom: &mut Dom, sensor: InstanceId) -> Option<Sensed> {
        self.prepare(dom);
        let felt = self.reached(&Reach::read(dom, sensor)?)?;
        Some(Sensed {
            part: felt.part,
            position: felt.hit,
            normal: felt.normal,
            material: self.material_of(dom, felt.collider?, felt.part),
        })
    }

    pub(super) fn felt(&self, source: &Source) -> Option<Surface> {
        match *source {
            Source::Unneeded | Source::Nothing => None,
            Source::Sensing(ref reach) => self.reached(reach),
            Source::Given {
                part,
                position,
                normal,
            } => {
                let collider = self.collider_of(part)?;
                Some(Surface {
                    part,
                    collider,
                    hit: position,
                    level: position,
                    normal,
                    velocity: collider.map_or(glam::Vec3::ZERO, |c| self.velocity_at(c, position)),
                })
            }
        }
    }

    fn collider_of(&self, part: InstanceId) -> Option<Option<ColliderHandle>> {
        Some(match self.parts.get(&part)? {
            Home::Static => self.statics.get(&part)?.collider.map(|(c, _)| c),
            Home::Body(body) => {
                let body = self.bodies.get(body)?;
                let member = body.asm.members.iter().position(|m| m.part == part)?;
                body.colliders
                    .get(member)
                    .copied()
                    .flatten()
                    .map(|(c, _)| c)
            }
        })
    }

    fn reached(&self, reach: &Reach) -> Option<Surface> {
        let (feeler, frame) = match self.parts.get(&reach.part)? {
            Home::Static => {
                let at = self.statics.get(&reach.part)?;
                (Feeler::Still(at.collider.map(|(c, _)| c)), at.cframe)
            }
            Home::Body(body) => {
                let members = &self.bodies.get(body)?.asm.members;
                let offset = members.iter().find(|m| m.part == reach.part)?.offset;
                let pose = cframe_of(self.world.bodies.get(*body)?.position());
                (Feeler::Sensor(*body), pose * offset)
            }
        };
        match reach.mode {
            Mode::Floor => {
                let floor = self.sole_under(feeler, &frame, reach.half, reach.distance)?;
                Some(Surface::standing(floor, frame.position))
            }
            Mode::Classic => {
                let foot = Footprint {
                    frame,
                    half: reach.half,
                    start: reach.half.y,
                    length: reach.distance,
                };
                let floor = self.floor_under(feeler, &foot)?;
                Some(Surface::standing(floor, frame.position))
            }
            Mode::Ladder { bottom, top } => {
                let way = horizontal(frame.rotation * glam::Vec3::NEG_Z).try_normalize()?;
                let climb = self.climb_ahead(
                    feeler,
                    &Ahead {
                        at: frame.position,
                        way,
                        heights: [frame.position.y + bottom, frame.position.y + top],
                        reach: reach.half.z + reach.distance,
                    },
                )?;
                Some(Surface {
                    part: climb.part,
                    collider: Some(climb.collider),
                    hit: climb.point,
                    level: climb.point,
                    normal: -way,
                    velocity: self.velocity_at(climb.collider, climb.point),
                })
            }
        }
    }
}
