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
}

impl crate::Physics {
    /// Update the rigid body now. The next simulation write-back exposes
    /// velocity to scripts, as observed in Studio 0.751.
    pub fn apply_impulse(&mut self, dom: &mut Dom, part: InstanceId, impulse: Impulse) {
        self.sync(dom);
        let Some(h) = self.body_of(part) else {
            return;
        };
        let body = &mut self.world.bodies[h];
        if !body.is_dynamic() || self.bodies[&h].remote {
            return;
        }
        // A script can apply an impulse before the first physics step or
        // immediately after changing a part's size or its welds.
        body.recompute_mass_properties_from_colliders(&self.world.colliders);
        match impulse {
            Impulse::Linear(v) if v.is_finite() => body.apply_impulse(v, true),
            Impulse::Angular(v) if v.is_finite() => body.apply_torque_impulse(v, true),
            Impulse::AtPosition(v, at) if v.is_finite() && at.is_finite() => {
                body.apply_impulse_at_point(v, at, true);
            }
            _ => return,
        }
        self.steady.remove(&h);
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
    match Assembly::of(dom, part) {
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
    let cf = cf.written().orthonormalize();
    if asm.members.len() > 1 {
        asm.place_around(dom, part, cf)?;
    } else {
        write_cframe(dom, part, cf)?;
    }
    let members = || asm.members.iter().map(|m| m.part);
    write_velocity(dom, members(), "AssemblyLinearVelocity", linear)?;
    write_velocity(dom, members(), "AssemblyAngularVelocity", angular)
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
/// instead. Parts' CFrames are orthonormalized as they're written, as Roblox's are
/// (creator-docs CFrame:Orthonormalize). Without that, rounding error in a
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
        let cf = cf.written().orthonormalize();
        if moved.contains(&part) {
            continue;
        }
        // A joint holds its parts by reference: a part nothing refers to
        // is alone in its assembly, which needn't be built to say so.
        if dom.referrers(part).is_empty() {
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
