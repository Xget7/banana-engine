//! Moving an assembly's parts as scripts and the engine do: a part's
//! velocity, and a new CFrame that carries its welded parts with it.

use super::*;

/// The deprecated `BasePart.Velocity`: the assembly's velocity at the
/// part's position, `AssemblyLinearVelocity + AssemblyAngularVelocity ×
/// (position − center of mass)` (observed: a part 3.56 studs from the
/// center of mass of an assembly spinning at 2 rad/s reads 7.11). An
/// anchored part reads its own AssemblyLinearVelocity, which it keeps.
pub fn part_velocity(dom: &Dom, physics: &crate::Physics, part: InstanceId) -> glam::Vec3 {
    velocity(dom, physics, part, None)
}

/// The velocity of a world-space point carried by the part's assembly.
pub fn velocity_at_position(
    dom: &Dom,
    physics: &crate::Physics,
    part: InstanceId,
    point: glam::Vec3,
) -> glam::Vec3 {
    if crate::shape::world_of(dom, part).is_none() {
        return glam::Vec3::ZERO;
    }
    velocity(dom, physics, part, Some(point))
}

fn velocity(
    dom: &Dom,
    physics: &crate::Physics,
    part: InstanceId,
    point: Option<glam::Vec3>,
) -> glam::Vec3 {
    let vector = |id, name| dom.vector3_property(id, name).unwrap_or(glam::Vec3::ZERO);
    let linear = vector(part, "AssemblyLinearVelocity");
    let angular = vector(part, "AssemblyAngularVelocity");
    if angular == glam::Vec3::ZERO {
        return linear;
    }
    let position = |id| {
        dom.cframe_property(id, "CFrame")
            .map_or(glam::Vec3::ZERO, |c| c.position)
    };
    let com = match Assembly::of(dom, part) {
        Some(asm) if !asm.anchored || point.is_some() => asm.center_of_mass(dom, physics),
        _ => position(part),
    };
    linear + angular.cross(point.unwrap_or_else(|| position(part)) - com)
}

/// A world-space impulse applied to one simulated assembly.
#[derive(Debug, Clone, Copy)]
pub enum Impulse {
    Linear(glam::Vec3),
    Angular(glam::Vec3),
    AtPosition(glam::Vec3, glam::Vec3),
    Speed(glam::Vec3),
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Kick {
    pub(crate) linear: glam::Vec3,
    pub(crate) angular: glam::Vec3,
    pub(crate) speed: glam::Vec3,
}

impl crate::Physics {
    pub fn apply_impulse(&mut self, dom: &mut Dom, part: InstanceId, impulse: Impulse) {
        self.sync(dom);
        let Some(h) = self.body_of(part) else {
            return;
        };
        self.kick(h, impulse);
    }

    pub(crate) fn kick(&mut self, h: rapier3d::prelude::RigidBodyHandle, impulse: Impulse) {
        let (Some(home), Some(body)) = (self.bodies.get(&h), self.world.bodies.get_mut(h)) else {
            return;
        };
        if !body.is_dynamic() || home.remote {
            return;
        }
        let given = match impulse {
            Impulse::Linear(v)
            | Impulse::Angular(v)
            | Impulse::Speed(v)
            | Impulse::AtPosition(v, _) => v,
        };
        if !given.is_finite() {
            return;
        }
        let mut added = Kick::default();
        match impulse {
            Impulse::Linear(v) => added.linear = v,
            Impulse::Angular(v) => added.angular = v,
            Impulse::AtPosition(v, at) => {
                body.recompute_mass_properties_from_colliders(&self.world.colliders);
                added.linear = v;
                added.angular = (at - body.center_of_mass()).cross(v);
            }
            Impulse::Speed(v) => added.speed = v,
        }
        let kick = self.kicks.entry(home.asm.root()).or_default();
        kick.linear += added.linear;
        kick.angular += added.angular;
        kick.speed += added.speed;
    }

    pub(crate) fn apply_kicks(&mut self) {
        for (root, kick) in self.kicks.drain() {
            let Some(crate::Home::Body(h)) = self.parts.get(&root).copied() else {
                continue;
            };
            let home = &self.bodies[&h];
            let body = &mut self.world.bodies[h];
            if home.asm.root() != root || home.remote || !body.is_dynamic() {
                continue;
            }
            body.recompute_mass_properties_from_colliders(&self.world.colliders);
            body.set_linvel(body.linvel() + kick.speed, true);
            body.apply_impulse(kick.linear, true);
            body.apply_torque_impulse(kick.angular, true);
            self.steady.remove(&h);
        }
    }
}

/// Set `AssemblyLinearVelocity` or `AssemblyAngularVelocity` (`name`) the
/// way a script does: it's the whole assembly's, so every member reads it
/// back at once (observed, also through `Velocity` on a welded part).
pub fn set_velocity(
    dom: &mut Dom,
    part: InstanceId,
    name: &str,
    value: glam::Vec3,
) -> Result<(), DomError> {
    match Assembly::read(dom, part) {
        Some(asm) => write_velocity(dom, asm.members.iter().map(|m| m.part), name, value),
        None => write_velocity(dom, [part], name, value),
    }
}

fn write_velocity(
    dom: &mut Dom,
    members: impl IntoIterator<Item = InstanceId>,
    name: &str,
    value: glam::Vec3,
) -> Result<(), DomError> {
    // Observed: a NaN or infinite number anywhere writes zero.
    let value = if value.is_finite() {
        value
    } else {
        glam::Vec3::ZERO
    };
    let value = Value::Vector3(rook_types::Vector3(value));
    for m in members {
        dom.set_property_by_name(m, name, value.clone())?;
    }
    Ok(())
}

/// Put `asm`, the assembly of `part`, where a simulation of it has it:
/// [`move_part`] and [`set_velocity`] for its linear and angular
/// velocities, without finding the assembly again for each. A client
/// sends such a pose for every assembly it simulates, every frame.
pub fn take_pose(
    dom: &mut Dom,
    asm: &Assembly,
    part: InstanceId,
    cf: CFrame,
    [linear, angular]: [glam::Vec3; 2],
) -> Result<(), DomError> {
    let cf = cf.written().rigid();
    let start = dom.journal().end();
    let members = || asm.members.iter().map(|m| m.part);
    let written = if asm.members.len() > 1 {
        asm.place_around(dom, part, cf)
    } else {
        write_cframe(dom, part, cf)
    }
    .and_then(|()| write_velocity(dom, members(), "AssemblyLinearVelocity", linear))
    .and_then(|()| write_velocity(dom, members(), "AssemblyAngularVelocity", angular));
    dom.journal_mut().mark_motion(start);
    written
}

/// Set a part's CFrame the way a script does: its whole assembly moves
/// with it (observed, even when another part is anchored).
pub fn move_part(dom: &mut Dom, part: InstanceId, cf: CFrame) -> Result<(), DomError> {
    move_parts(dom, [(part, cf)])
}

/// [`move_part`] for several parts moved together (a model's), each move
/// given relative to the same starting poses: a part whose assembly an
/// earlier one already moved is skipped.
///
/// A CFrame with a NaN or infinite number in it is [`CFrame::written`]
/// instead. Parts' CFrames are made [`CFrame::rigid`] as they're written, as
/// Roblox's are (creator-docs CFrame:Orthonormalize). Without that, rounding error in a
/// rotation grows threefold with each `SetPrimaryPartCFrame(Get.. * r)`,
/// whose inverse assumes an orthonormal rotation, until parts balloon.
pub fn move_parts(
    dom: &mut Dom,
    moves: impl IntoIterator<Item = (InstanceId, CFrame)>,
) -> Result<(), DomError> {
    let mut moved = FxHashSet::default();
    // Moving parts changes no joint, so the joints found for one part
    // serve the rest: a model moved every frame walks each cluster once
    // a call, not once a part.
    let mut clusters = Clusters::default();
    for (part, cf) in moves {
        let cf = cf.written().rigid();
        if moved.contains(&part) {
            continue;
        }
        // A joint holds its parts by reference: a part nothing refers to
        // is alone in its assembly, which needn't be built to say so.
        let attached = |&at| !dom.referrers(at).is_empty();
        if dom.referrers(part).is_empty() && !dom.children(part).iter().any(attached) {
            write_cframe(dom, part, cf)?;
            continue;
        }
        match Assembly::of_with(dom, part, &mut clusters) {
            Some(asm) if asm.members.len() > 1 => {
                asm.place_around(dom, part, cf)?;
                moved.extend(asm.members.iter().map(|m| m.part));
            }
            _ => write_cframe(dom, part, cf)?,
        }
    }
    Ok(())
}
