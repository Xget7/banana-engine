use crate::joints::constraints::SERVO_GAIN;
use crate::joints::held_frame;
use crate::joints::power::power;
use crate::joints::soft;
use crate::*;

const ALONG: f32 = 0.99;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum DriveSource {
    /// RotateV or RotateP.
    Surface(HingeInput),
    /// A constraint's actuator.
    Actuator(Drive),
}

#[derive(Debug)]
pub(crate) struct Driven {
    pub(crate) joint: ImpulseJointHandle,
    /// What turns it, and about which axis of its joint.
    pub(crate) turn: Option<(JointAxis, DriveSource)>,
    /// What slides it along its joint's X axis.
    pub(crate) slide: Option<Drive>,
    /// How long a Sin input has run.
    time: f64,
    /// RotateP's angle, which steps toward its input; `None` until the
    /// joint's angle is first read.
    angle: Option<f32>,
}

const CARRIER_INERTIA: f32 = 0.5;

impl Driven {
    fn actuators(&self) -> [Option<(JointAxis, Drive)>; 2] {
        let turn = self.turn.and_then(|(axis, source)| match source {
            DriveSource::Actuator(drive) => Some((axis, drive)),
            DriveSource::Surface(_) => None,
        });
        [turn, self.slide.map(|drive| (JointAxis::LinX, drive))]
    }
}

#[derive(Debug)]
pub(crate) struct BuiltConstraint {
    pub(crate) spec: Spec,
    pub(crate) bodies: [RigidBodyHandle; 2],
    offsets: [CFrame; 2],
    pub(crate) ends: [Pose; 2],
    pub(crate) joints: Vec<ImpulseJointHandle>,
}

/// Rapier's revolute joints turn about their frames' X axis; a Roblox
/// hinge turns about its C0/C1 Z axis.
fn hinge_pose(cf: CFrame) -> Pose {
    pose_of(&cf) * Pose::from_rotation(Rotation::from_rotation_y(-std::f32::consts::FRAC_PI_2))
}

impl Physics {
    /// The last step's applied force and torque on the side `body_id` of
    /// constraint `id`: 0 for Attachment0's part, 1 for Attachment1's, in
    /// world coordinates. The impulse joint's rows are in its first
    /// frame's basis, so their linear and angular impulses are rotated by
    /// that frame. Rapier runs `num_solver_iterations` substeps per 240 Hz
    /// step and writes the last substep's impulse, so it is scaled by the
    /// substep count over the step's duration. Inference: Roblox's
    /// deprecated debug method doesn't document how `bodyId` indexes the
    /// two bodies; other ids, constraints without a simulated joint, and
    /// mover constraints report zero. Motor and limit impulses aren't
    /// included yet.
    pub fn constraint_debug(&self, id: InstanceId, body_id: i64) -> (glam::Vec3, glam::Vec3) {
        let Some(side) = (body_id == 0 || body_id == 1).then_some(body_id as usize) else {
            return (glam::Vec3::ZERO, glam::Vec3::ZERO);
        };
        let Some(c) = (self.constraints.get(&id)).filter(|_| !self.mover_ids.contains(&id)) else {
            return (glam::Vec3::ZERO, glam::Vec3::ZERO);
        };
        let Some(joint) = (c.joints.first()).and_then(|&j| self.world.impulse_joints.get(j)) else {
            return (glam::Vec3::ZERO, glam::Vec3::ZERO);
        };
        let Some(body1) = self.world.bodies.get(c.bodies[0]) else {
            return (glam::Vec3::ZERO, glam::Vec3::ZERO);
        };
        let Some(body2) = self.world.bodies.get(c.bodies[1]) else {
            return (glam::Vec3::ZERO, glam::Vec3::ZERO);
        };
        let frame1 = crate::convert::cframe_of(body1.position())
            * crate::convert::cframe_of(&joint.data.local_frame1);
        let frame2 = crate::convert::cframe_of(body2.position())
            * crate::convert::cframe_of(&joint.data.local_frame2);
        let imp = joint.impulses;
        let substeps = self.world.integration_parameters.num_solver_iterations as f32;
        let scale = STEP_HZ as f32 * substeps;
        let sign = if side == 0 { 1.0 } else { -1.0 };
        let linear = frame1.rotation * glam::Vec3::new(imp[0], imp[1], imp[2]) * scale;
        let angular = frame1.rotation * glam::Vec3::new(imp[3], imp[4], imp[5]) * scale;
        let force = linear * sign;
        let (frame, body) = if side == 0 {
            (&frame1, body1)
        } else {
            (&frame2, body2)
        };
        let lever = frame.position - body.center_of_mass();
        let torque = lever.cross(force) + angular * sign;
        (force, torque)
    }

    /// Whether a joint between `b0` and `b1` moves anything in this world:
    /// one side is simulated here. Rapier solves every joint with an awake
    /// kinematic side, so a client following another machine's
    /// contraption solved all of its joints each step for nothing; such
    /// joints aren't made, as Jolt leaves a constraint with no dynamic
    /// body out of its solve. A body that starts being simulated here is
    /// rebuilt, which makes its joints again.
    fn joins_here(&self, b0: RigidBodyHandle, b1: RigidBodyHandle) -> bool {
        [b0, b1]
            .iter()
            .any(|&b| self.world.bodies.get(b).is_some_and(RigidBody::is_dynamic))
    }

    /// `part`, on the shared body, moved there: the joints of the
    /// constraints holding it take its new place. Nothing about a
    /// constraint changed but where one end sits in its body, so it isn't
    /// read again and its joint isn't made again; one with no joint
    /// (neither side is simulated here) holds nothing to place, and a move
    /// can't give it one: only a body starting to be simulated does, whose
    /// rebuild reads its constraints again. Movers are read again.
    pub(crate) fn place_held(&mut self, part: InstanceId) {
        let holders: Vec<InstanceId> = self.attached.holders(part).collect();
        for id in holders {
            if !self.constraint_ids.contains(&id) || self.mover_ids.contains(&id) {
                self.dirty.insert(id);
                continue;
            }
            let read = self.readings.get(&id).map(|r| r.parts);
            let Some(parts) = read.or_else(|| Some(self.constraints.get(&id)?.spec.parts)) else {
                continue;
            };
            let [Some(f0), Some(f1)] = parts.map(|p| self.frame_of(p)) else {
                self.dirty.insert(id);
                continue;
            };
            if let Some(reading) = self.readings.get_mut(&id) {
                reading.place([f0, f1]);
            }
            let Some(c) = self.constraints.get(&id) else {
                continue;
            };
            let offsets = [f0.1, f1.1];
            if offsets == c.offsets {
                continue;
            }
            // Something else changed under it: read it again.
            if !self.place_constraint(id, offsets) {
                self.dirty.insert(id);
            }
        }
    }

    fn place_constraint(&mut self, id: InstanceId, offsets: [CFrame; 2]) -> bool {
        let Some(c) = self.constraints.get_mut(&id) else {
            return false;
        };
        let [Some(b0), Some(b1)] = c.bodies.map(|b| self.world.bodies.get(b)) else {
            return false;
        };
        c.offsets = offsets;
        c.ends = c.spec.ends(offsets);
        let loose = |b: &RigidBodyHandle| self.world.bodies[*b].is_dynamic();
        self.rehung.extend(c.bodies.into_iter().filter(loose));
        for (piece, &joint) in c.spec.pieces.iter().zip(&c.joints) {
            let sides = piece.sides();
            let mut data = piece.joint(
                sides.map(|i| c.ends[i]),
                sides.map(|i| [b0, b1][i].position()),
            );
            let Some(j) = self.world.impulse_joints.get_mut(joint, true) else {
                return false;
            };
            data.softness = j.data.softness;
            j.data = data;
        }
        true
    }

    pub fn awaits_soft_joint(&self, dom: &Dom, id: InstanceId) -> bool {
        !self.soft_built.contains(&id)
            && active_joint(dom, id).is_some_and(|j| j.kind == JointKind::Soft)
    }

    pub(crate) fn retune_soft(&mut self, dom: &Dom, id: InstanceId) -> bool {
        let Some(j) = active_joint(dom, id).filter(|j| j.kind == JointKind::Soft) else {
            return false;
        };
        let Some(&handle) = self.hinges.get(&id) else {
            return false;
        };
        let (Some((_, off0)), Some((_, off1))) = (self.frame_of(j.part0), self.frame_of(j.part1))
        else {
            return false;
        };
        let h = self.world.integration_parameters.dt;
        let Some(held) = self.world.impulse_joints.get_mut(handle, true) else {
            return false;
        };
        held.data = soft::joint(dom, id, [off0, off1], h);
        true
    }

    /// Join two bodies with a hinge (Rotate, RotateP, RotateV).
    pub(crate) fn add_hinge(&mut self, dom: &Dom, id: InstanceId) {
        let Some(j) =
            active_joint(dom, id).filter(|j| matches!(j.kind, JointKind::Hinge | JointKind::Soft))
        else {
            return;
        };
        let (Some((b0, off0)), Some((b1, off1))) = (self.frame_of(j.part0), self.frame_of(j.part1))
        else {
            return;
        };
        if j.kind == JointKind::Soft {
            self.soft_built.insert(id);
        }
        if b0 == b1 {
            return;
        }
        self.joints.insert(id, [j.part0, j.part1]);
        if !self.joins_here(b0, b1) {
            return;
        }
        if j.kind == JointKind::Soft {
            let h = self.world.integration_parameters.dt;
            let joint = soft::joint(dom, id, [off0, off1], h);
            let handle = self.world.insert_impulse_joint(b0, b1, joint);
            self.hinges.insert(id, handle);
            return;
        }
        let (c0, c1) = joints::hinge_frames(dom, &j);
        let mut joint = GenericJointBuilder::new(JointAxesMask::LOCKED_REVOLUTE_AXES)
            .local_frame1(hinge_pose(off0 * c0))
            .local_frame2(hinge_pose(off1 * c1))
            // Inference: hinged parts touch face to face and still turn
            // freely in Roblox, so they mustn't rub.
            .contacts_enabled(false);
        joint.0.bearing_friction = constraints::BEARING_FRICTION;
        let handle = self.world.insert_impulse_joint(b0, b1, joint);
        self.hinges.insert(id, handle);
        if let Some(input) = hinge_input(dom, &j) {
            self.drives.insert(
                id,
                Driven {
                    joint: handle,
                    turn: Some((JointAxis::AngX, DriveSource::Surface(input))),
                    slide: None,
                    time: 0.0,
                    angle: None,
                },
            );
        }
    }

    /// Note an instance that may be a mover or a constraint.
    pub(crate) fn notice(&mut self, dom: &Dom, id: InstanceId) {
        let class = dom.class_name(id);
        self.notice_manager(id, class);
        let (mover, constraint) = (movers::is_mover(class), constraints::is_constraint(class));
        if mover {
            self.mover_ids.insert(id);
        }
        if constraint {
            self.constraint_ids.insert(id);
        }
        if mover || constraint {
            self.dirty.insert(id);
        }
    }

    /// Re-read the movers that changed or whose parts did, and every
    /// fired rocket, whose target may have moved. A mover that changed
    /// wakes the bodies it acts on.
    pub(crate) fn refresh_movers(&mut self, dom: &Dom, dirty: &FxHashSet<InstanceId>) {
        profiling::scope!("Physics::refresh_movers");
        let changed = dirty.iter().filter(|i| self.mover_ids.contains(i));
        let ids: Vec<InstanceId> = changed.chain(self.rockets.keys()).copied().collect();
        let ws = dom.find_service("Workspace");
        for id in ids {
            let destroyed = dom.is_destroyed(id);
            if destroyed {
                self.mover_ids.remove(&id);
                self.rockets.remove(&id);
                self.held_thrusts.remove(&id);
            }
            let fired = self.rockets.contains_key(&id);
            let read = std::cell::RefCell::new(Vec::new());
            let mover = ws
                .filter(|ws| !destroyed && dom.is_ancestor_of(*ws, id))
                .and_then(|_| {
                    Mover::read(dom, id, fired, |p| {
                        read.borrow_mut().push(p);
                        self.frame_of(p)
                    })
                });
            self.attached.set(id, read.into_inner());
            let old = self.movers.remove(&id);
            if old != mover {
                let bodies: Vec<_> = old.iter().chain(&mover).flat_map(Mover::bodies).collect();
                for b in bodies {
                    self.world.wake_up(b, true);
                }
            }
            if let Some(m) = mover {
                self.movers.insert(id, m);
            }
        }
    }

    /// Build, rebuild or remove the joints of constraints that changed or
    /// whose parts did.
    pub(crate) fn refresh_constraints(&mut self, dom: &Dom, dirty: &FxHashSet<InstanceId>) {
        profiling::scope!("Physics::refresh_constraints");
        let changed = dirty.iter().filter(|i| self.constraint_ids.contains(i));
        let ids: Vec<InstanceId> = changed.copied().collect();
        #[cfg(test)]
        self.reread.extend(&ids);
        let ws = dom.find_service("Workspace");
        let mut rejoined = Vec::new();
        for id in ids {
            if dom.is_destroyed(id) {
                self.constraint_ids.remove(&id);
            }
            let placed = ws.is_some_and(|ws| dom.is_ancestor_of(ws, id));
            self.refresh_passing(
                id,
                (placed.then_some(id)).and_then(|id| constraints::passing_pair(dom, id)),
            );
            let spec = placed.then(|| Spec::read(dom, id)).flatten();
            let parts = (spec.as_ref().map(|s| s.parts))
                .or_else(|| constraints::rigid_pair(dom, id).filter(|_| placed))
                .map_or(Vec::new(), Vec::from);
            self.attached.set(id, parts);
            self.refresh_reading(id, spec.as_ref());
            let wanted = spec.filter(|s| !s.pieces.is_empty()).and_then(|spec| {
                let (b0, o0) = self.frame_of(spec.parts[0])?;
                let (b1, o1) = self.frame_of(spec.parts[1])?;
                (b0 != b1 && self.joins_here(b0, b1)).then_some((spec, [b0, b1], [o0, o1]))
            });
            let kept = self.constraints.get(&id).is_some_and(|c| {
                (c.joints.iter()).all(|&j| self.world.impulse_joints.get(j).is_some())
                    && wanted.as_ref().is_some_and(|(spec, bodies, offsets)| {
                        c.spec == *spec && c.bodies == *bodies && c.offsets == *offsets
                    })
            });
            if !kept {
                rejoined.extend(self.constraints.get(&id).into_iter().flat_map(|c| c.bodies));
                self.unmake_constraint(id);
                if let Some((spec, bodies, offsets)) = wanted {
                    self.make_constraint(id, spec, bodies, offsets);
                    rejoined.extend(bodies);
                }
            }
            self.refresh_drives(dom, id, kept);
        }
        rejoined.sort_unstable_by_key(|h| h.into_raw_parts());
        rejoined.dedup();
        for h in rejoined {
            self.brace_carrier(dom, h);
        }
    }

    fn brace_carrier(&mut self, dom: &Dom, h: RigidBodyHandle) {
        let Some(own) = self.collider_inertia(h) else {
            return;
        };
        let Some(body) = self.bodies.get(&h) else {
            return;
        };
        let mut partners: Vec<RigidBodyHandle> = (body.asm.members.iter())
            .flat_map(|m| self.attached.holders(m.part))
            .filter(|&id| dom.class_name(id) == "HingeConstraint")
            .filter_map(|id| self.constraints.get(&id))
            .flat_map(|c| c.bodies)
            .filter(|&b| b != h)
            .collect();
        partners.sort_unstable_by_key(|h| h.into_raw_parts());
        partners.dedup();
        let mut carried: Vec<f32> = (partners.iter())
            .map(|&b| self.collider_inertia(b).unwrap_or(f32::INFINITY))
            .collect();
        carried.sort_unstable_by(|a, b| b.total_cmp(a));
        let lacks = (carried.get(1).copied())
            .filter(|&i| i < f32::INFINITY)
            .map_or(0.0, |i| (i * CARRIER_INERTIA - own).max(0.0));
        if let Some(rb) = self.world.bodies.get_mut(h) {
            let braced = MassProperties::new(Vector::ZERO, 0.0, Vector::splat(lacks));
            rb.set_additional_mass_properties(braced, false);
        }
    }

    fn collider_inertia(&self, h: RigidBodyHandle) -> Option<f32> {
        let rb = self.world.bodies.get(h).filter(|rb| rb.is_dynamic())?;
        let whole = (rb.colliders().iter())
            .filter_map(|&c| self.world.colliders.get(c))
            .filter_map(|c| Some(c.mass_properties().transform_by(c.position_wrt_parent()?)))
            .fold(MassProperties::default(), |sum, m| sum + m);
        Some(whole.principal_inertia().max_element())
    }

    fn refresh_reading(&mut self, id: InstanceId, spec: Option<&Spec>) {
        let reading = spec.and_then(|spec| {
            let [Some(f0), Some(f1)] = spec.parts.map(|p| self.frame_of(p)) else {
                return None;
            };
            Reading::of(spec, [f0, f1])
        });
        match reading {
            Some(reading) => {
                self.readings.insert(id, reading);
            }
            None => self
                .parted
                .extend(self.readings.remove(&id).map(|r| (id, r))),
        }
    }

    pub(crate) fn write_active(&self, dom: &mut Dom, props: &Props, dirty: &FxHashSet<InstanceId>) {
        for &id in dirty {
            if !dom.is_a(id, "Constraint") {
                continue;
            }
            let active = if self.mover_ids.contains(&id) {
                self.movers.contains_key(&id)
            } else {
                let parts = self.attached.parts(id);
                !parts.is_empty() && parts.iter().all(|p| self.parts.contains_key(p))
            };
            let active = Value::Bool(active);
            rook_dom::ignore_stale(dom.set_property(id, props.readable.active, active));
        }
    }

    fn refresh_drives(&mut self, dom: &Dom, id: InstanceId, kept: bool) {
        let old = self.drives.get(&id).map(|d| (d.turn, d.slide));
        let Some(c) = self.constraints.get(&id) else {
            self.drives.remove(&id);
            self.note_wheels(id, &[]);
            return;
        };
        let Some(&joint) = c.joints.first() else {
            return;
        };
        let bodies = c.bodies;
        let drives = c.spec.drives(dom, id);
        let wheels = self.wheels_turned_by(&c.spec, &drives);
        self.note_wheels(id, &wheels);
        let Some(c) = self.constraints.get(&id) else {
            return;
        };
        let h = self.world.integration_parameters.dt;
        let stepped = c.spec.is_stepped()
            || (drives.iter().flatten()).any(|(_, d)| d.is_stepped(h, SERVO_GAIN));
        if stepped {
            self.stepped.insert(id);
        } else {
            self.stepped.remove(&id);
        }
        let [turn, slide] = drives;
        let turn = turn.map(|(axis, drive)| (axis, DriveSource::Actuator(drive)));
        let slide = slide.map(|(_, drive)| drive);
        if turn.is_none() && slide.is_none() {
            if self.drives.remove(&id).is_some()
                && let Some(j) = self.world.impulse_joints.get_mut(joint, true)
                && let Some(freed) = apply_drive(&j.data, JointAxis::LinX, Drive::Free, 0.0)
            {
                j.data = freed;
            }
            return;
        }
        if stepped && (!kept || old != Some((turn, slide))) {
            for b in bodies {
                self.world.wake_up(b, true);
            }
        }
        let d = self.drives.entry(id).or_insert(Driven {
            joint,
            turn,
            slide,
            time: 0.0,
            angle: None,
        });
        d.joint = joint;
        d.turn = turn;
        d.slide = slide;
    }

    fn unmake_constraint(&mut self, id: InstanceId) {
        let Some(old) = self.constraints.remove(&id) else {
            return;
        };
        for joint in old.joints {
            self.world.remove_impulse_joint(joint);
        }
        self.changed_links.extend(old.bodies);
        self.stepped.remove(&id);
        self.pivots.remove(&id);
        self.note_wheels(id, &[]);
    }

    fn wheels_turned_by(
        &self,
        spec: &Spec,
        [turn, _]: &[Option<(JointAxis, Drive)>; 2],
    ) -> Vec<InstanceId> {
        let turns = !spec.slides()
            && matches!(
                turn,
                Some((_, Drive::Speed { max_torque, .. }))
                    if *max_torque > 0.0
            );
        if !turns {
            return Vec::new();
        }
        (spec.parts.iter().zip(&spec.frames))
            .filter(|(part, frame)| {
                frame.rotation.x_axis.x.abs() > ALONG
                    && self
                        .colliders_of(**part)
                        .any(|(_, c)| c.shape().as_cylinder().is_some())
            })
            .map(|(&part, _)| part)
            .collect()
    }

    fn note_wheels(&mut self, id: InstanceId, wheels: &[InstanceId]) {
        let mut changed: Vec<InstanceId> = Vec::new();
        self.wheels.retain(|&part, turner| {
            let stays = *turner != id || wheels.contains(&part);
            if !stays {
                changed.push(part);
            }
            stays
        });
        for &part in wheels {
            if self.wheels.insert(part, id).is_none() {
                changed.push(part);
            }
        }
        for part in changed {
            let colliders: Vec<_> = self.colliders_of(part).map(|(h, _)| h).collect();
            for collider in colliders {
                self.set_hooks(collider);
            }
        }
    }

    fn colliders_of(&self, part: InstanceId) -> impl Iterator<Item = (ColliderHandle, &Collider)> {
        let body = match self.parts.get(&part) {
            Some(&Home::Body(h)) => self.world.bodies.get(h),
            _ => None,
        };
        let handles = body.map_or(&[][..], RigidBody::colliders);
        handles
            .iter()
            .filter(move |h| self.colliders.get(h) == Some(&part))
            .filter_map(|&h| Some((h, self.world.colliders.get(h)?)))
    }

    fn make_constraint(
        &mut self,
        id: InstanceId,
        spec: Spec,
        bodies: [RigidBodyHandle; 2],
        offsets: [CFrame; 2],
    ) {
        let [Some(p0), Some(p1)] = bodies.map(|b| self.world.bodies.get(b).map(|b| *b.position()))
        else {
            return;
        };
        let ends = spec.ends(offsets);
        let joints = (spec.pieces.iter())
            .map(|piece| {
                let sides = piece.sides();
                let joint = piece.joint(sides.map(|i| ends[i]), sides.map(|i| [&p0, &p1][i]));
                let [b0, b1] = sides.map(|i| bodies[i]);
                self.world.insert_impulse_joint(b0, b1, joint)
            })
            .collect();
        let built = BuiltConstraint {
            spec,
            bodies,
            offsets,
            ends,
            joints,
        };
        if built.spec.drags() {
            self.pivots.insert(id);
        }
        self.constraints.insert(id, built);
        self.changed_links.extend(bodies);
    }

    pub(crate) fn step_constraints(&mut self) {
        profiling::scope!("Physics::step_constraints");
        let gravity = self.world.gravity;
        let h = self.world.integration_parameters.dt;
        for id in &self.stepped {
            let Some(c) = self.constraints.get(id) else {
                continue;
            };
            let [Some(b0), Some(b1)] = c.bodies.map(|b| self.world.bodies.get(b)) else {
                continue;
            };
            if !is_awake(b0) && !is_awake(b1) {
                continue;
            }
            let drives = self.drives.get(id).map_or([None; 2], Driven::actuators);
            for (i, (piece, &handle)) in c.spec.pieces.iter().zip(&c.joints).enumerate() {
                let Some(joint) = self.world.impulse_joints.get(handle) else {
                    continue;
                };
                let sides = piece.sides();
                let bodies = sides.map(|i| [b0, b1][i]);
                let mut now = joint.data;
                let ends = sides.map(|i| c.ends[i]);
                if let Some(aimed) = piece.aimed(ends, bodies.map(RigidBody::position)) {
                    [now.local_frame1, now.local_frame2] = aimed;
                }
                let drives = if i == 0 {
                    [drives[0].or_else(|| piece.rubs()), drives[1]]
                } else {
                    [None; 2]
                };
                let wake = power(&mut now, piece.stops(), drives, bodies, gravity, h);
                if now != joint.data
                    && let Some(j) = self.world.impulse_joints.get_mut(handle, wake)
                {
                    j.data = now;
                }
            }
        }
    }

    /// Set each driven joint's motor for this frame of `dt` seconds and
    /// `steps` steps.
    pub(crate) fn drive_joints(&mut self, dt: f64, steps: u32) {
        profiling::scope!("Physics::drive_joints");
        for (id, d) in &mut self.drives {
            if self.stepped.contains(id) {
                continue;
            }
            let Some(j) = self.world.impulse_joints.get(d.joint) else {
                continue;
            };
            let (Some(rb1), Some(rb2)) = (
                self.world.bodies.get(j.body1()),
                self.world.bodies.get(j.body2()),
            ) else {
                continue;
            };
            let at = [*rb1.position(), *rb2.position()];
            let ends = [j.data.local_frame1, j.data.local_frame2];
            let mut driven = None;
            if let Some((axis, source)) = d.turn {
                let angle = revolute_angle(ends, axis, at);
                let drive = match source {
                    DriveSource::Actuator(drive) => drive,
                    DriveSource::Surface(input) => {
                        d.time = if input.input == SurfaceInput::Sin {
                            d.time + dt
                        } else {
                            0.0
                        };
                        let value = input.value(d.time);
                        if input.stepping {
                            let held = *d.angle.get_or_insert(angle);
                            let max = ROTATE_P_STEP * steps as f32;
                            let next = value.map_or(held, |v| held + (v - held).clamp(-max, max));
                            d.angle = Some(next);
                            Drive::Angle { angle: next }
                        } else {
                            // NoInput holds the hinge against anything.
                            Drive::Speed {
                                speed: ROTATE_V_SPEED * value.unwrap_or(0.0),
                                max_torque: value.map_or(Real::MAX, |v| input.strength * v.abs()),
                                acceleration: f32::INFINITY,
                            }
                        }
                    }
                };
                driven = apply_drive(&j.data, axis, drive, angle);
            }
            if let Some(drive) = d.slide {
                let at = slide_position(ends, at);
                let so_far = driven.unwrap_or(j.data);
                driven = apply_drive(&so_far, JointAxis::LinX, drive, at).or(driven);
            }
            if let Some(new) = driven
                && let Some(j) = self.world.impulse_joints.get_mut(d.joint, true)
            {
                j.data = new;
            }
        }
    }
}

fn is_awake(body: &RigidBody) -> bool {
    body.is_dynamic() && !body.is_sleeping()
}

/// `Enum.InputType`: how a motor surface drives its hinge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum SurfaceInput {
    /// Holds still (observed: an impulse doesn't turn it).
    NoInput,
    /// ParamB.
    Constant,
    /// `ParamA · sin(ParamB · t)`, t counted from when the input became
    /// Sin (observed).
    Sin,
}

/// What drives a RotateV or RotateP: the inputs of Part0's surface that
/// the joint sits on, the face C0's Z axis points out of (Inference: for
/// joints MakeJoints creates, that's the Motor or SteppingMotor surface,
/// as Part0 is the part whose surface decided the joint). Changes apply
/// live (observed).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct HingeInput {
    /// RotateP (a stepping motor, driven to an angle) rather than RotateV
    /// (driven at a speed).
    pub(crate) stepping: bool,
    pub(crate) input: SurfaceInput,
    pub(crate) param_a: f32,
    pub(crate) param_b: f32,
    /// RotateV's torque limit per unit of input ([`rotate_v_strength`]).
    pub(crate) strength: f32,
}

impl HingeInput {
    /// The input's value `t` seconds after it became Sin: RotateV's speed
    /// in units of [`ROTATE_V_SPEED`], or RotateP's angle in radians.
    /// `None` holds the hinge where it is.
    pub(crate) fn value(&self, t: f64) -> Option<f32> {
        match self.input {
            SurfaceInput::NoInput => None,
            SurfaceInput::Constant => Some(self.param_b),
            SurfaceInput::Sin => Some(self.param_a * (f64::from(self.param_b) * t).sin() as f32),
        }
    }
}

/// RotateV turns at this many radians per second per unit of input
/// (observed: ParamB 0.1, 0.5, 1 and 2 turn at 3.1, 15.5, 31 and 62).
pub(crate) const ROTATE_V_SPEED: f32 = 31.0;

/// RotateV's torque limit per unit of input per unit of [`rotate_v_strength`]'s
/// geometric inertia (observed with a 1 and a 2 stud cube: 8.3e5 and
/// 2.7e7 at ParamB 10).
pub(crate) const ROTATE_V_TORQUE: f32 = 5.0e5;

/// RotateV's torque limit per unit of input. A rotor gains speed steadily
/// at this torque until it turns at its input's speed, so a heavy one
/// spins up over seconds (observed). The limit comes from the smaller of
/// the two parts, by size alone: the same with either part's density
/// changed, and the same whichever part is the small one (observed).
///
/// Inference: modeled as the part's moment of inertia about the hinge
/// axis at unit density. That is exact for 1 and 2 stud cubes and for
/// plates up to 1 stud thick (the limit grows with thickness, observed
/// from 0.2 to 2 studs), but Roblox's limit grows in steps with size:
/// cubes from 0.5 to 8 studs measured from a quarter to three and a half
/// times this.
pub(crate) fn rotate_v_strength(dom: &Dom, j: &Joint) -> f32 {
    let inertia = |part, frame: &str| {
        let size = dom
            .vector3_property(part, "Size")
            .unwrap_or(glam::Vec3::ZERO);
        let axis = held_frame(dom, j.id, frame).rotation.z_axis;
        let volume = size.x * size.y * size.z;
        let sq = size * size;
        let diagonal = glam::Vec3::new(sq.y + sq.z, sq.x + sq.z, sq.x + sq.y) * (volume / 12.0);
        (axis * axis).dot(diagonal)
    };
    ROTATE_V_TORQUE * inertia(j.part0, "C0").min(inertia(j.part1, "C1"))
}

/// RotateP moves its angle this many radians per 240 Hz step toward the
/// input (observed: 2.4 rad/s, in 0.01 rad steps, whatever the distance).
pub(crate) const ROTATE_P_STEP: f32 = 0.01;

/// The input driving `j` if it's a RotateV or RotateP.
pub(crate) fn hinge_input(dom: &Dom, j: &Joint) -> Option<HingeInput> {
    let stepping = match dom.class_name(j.id) {
        "RotateV" => false,
        "RotateP" => true,
        _ => return None,
    };
    let z = held_frame(dom, j.id, "C0").rotation.z_axis;
    let a = z.abs();
    let face = if a.x >= a.y && a.x >= a.z {
        if z.x > 0.0 { "Right" } else { "Left" }
    } else if a.y >= a.z {
        if z.y > 0.0 { "Top" } else { "Bottom" }
    } else if z.z > 0.0 {
        "Back"
    } else {
        "Front"
    };
    let input = match dom.enum_item_property(j.part0, &format!("{face}SurfaceInput")) {
        Some("Constant") => SurfaceInput::Constant,
        Some("Sin") => SurfaceInput::Sin,
        _ => SurfaceInput::NoInput,
    };
    Some(HingeInput {
        stepping,
        input,
        param_a: dom
            .float_property(j.part0, &format!("{face}ParamA"))
            .unwrap_or(0.0),
        param_b: dom
            .float_property(j.part0, &format!("{face}ParamB"))
            .unwrap_or(0.0),
        strength: rotate_v_strength(dom, j),
    })
}

/// Advance a Motor's CurrentAngle toward DesiredAngle over `dt` seconds.
/// Returns whether it moved. MaxVelocity is radians per 60 Hz frame
/// (observed: 0.1 per frame).
pub(crate) fn step_motor(dom: &mut Dom, props: &Props, j: &Joint, dt: f64) -> bool {
    if !matches!(j.kind, JointKind::Motor | JointKind::Motor6D) {
        return false;
    }
    let [current_angle, desired_angle, max_velocity] = props.motor;
    let read = |p| {
        dom.property(j.id, p)
            .and_then(|v| v.as_number())
            .unwrap_or(0.0) as f32
    };
    let current = read(current_angle);
    let desired = read(desired_angle);
    if current == desired {
        return false;
    }
    let max = read(max_velocity).abs() * (dt * 60.0) as f32;
    let next = current + (desired - current).clamp(-max, max);
    rook_dom::ignore_stale(dom.set_property(j.id, current_angle, Value::Float32(next)));
    next != current
}
