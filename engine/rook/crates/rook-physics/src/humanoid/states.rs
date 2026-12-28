//! The state machine, run once a frame after the steps, as Roblox updates
//! states before Heartbeat (measured transitions and timings in
//! `docs/behavior/characters/movement.md`).

use super::*;

const SWIM_EXIT: f32 = 1.2;

/// A grounded state turns to Freefall after this long without a floor
/// (measured: 0.1 s off a ledge, at any gravity).
const COYOTE: f32 = 0.1;
const HELD: f32 = 1.0 / 60.0 - 1e-3;

pub(super) const SPAWN_GRACE: f32 = 0.03;
pub(super) const FIRST_FRAME: f32 = 1.0 / 60.0;

pub(super) fn legless(d: &Drive) -> bool {
    d.standing_height <= d.root_size.y / 2.0
}

const LEGLESS_REACH: f32 = 2.5;

pub(super) fn reach(d: &Drive) -> f32 {
    if legless(d) {
        return LEGLESS_REACH;
    }
    0.8 * (d.standing_height - d.root_size.y / 2.0) + 0.3
}

/// How far above standing height a falling root lands: 0.4 per stud of
/// legs (standing height less half the root), 0.13 per stud of the root's
/// height, and 0.05 (measured landing slowly with HipHeight 0.5 to 4 and
/// root heights 1.4 to 3: 1.11 for the default R15 body, within 0.02).
fn landing(d: &Drive) -> f32 {
    landing_reach(d.standing_height, d.root_size.y)
}

pub(super) fn landing_reach(standing_height: f32, root_height: f32) -> f32 {
    let legs = standing_height - root_height / 2.0;
    0.4 * legs + 0.13 * root_height + 0.05
}

/// A root getting up has stood once it's within this of standing height
/// (Approximation: Studio's getting up wasn't timed this finely).
pub(super) const STOOD_UP: f32 = 0.5;

/// Landed lasts two frames (measured).
const LANDED_TIME: f32 = 0.03;
const CLIMB_AFTER: f32 = 7.0 / 60.0 - 1e-3;

/// How long FallingDown and Ragdoll last before GettingUp (measured: 3.0 s
/// and one 60 Hz frame).
const FALLING_DOWN_TIME: f32 = 3.0;
const RAGDOLL_TIME: f32 = 1.0 / 60.0 - 1e-3;
const TIPPED_GETTING_UP_TIME: f32 = 0.05;

/// A Running Humanoid whose root's up vector has less Y than this falls
/// down (measured: it rights itself from 45 degrees, falls from 46, either
/// way over; in the air it rights itself from 60).
const STANDS_UP_Y: f32 = 0.7;

/// Gravity stays off this long after a jump (measured: the launch frame
/// rose as if the first half of it were weightless).
const CLIENT_JUMP_LIFT: f32 = 1.0 / 120.0;
const SERVER_JUMP_LIFT: f32 = 1.0 / 240.0;

impl Controller {
    /// The states of a Humanoid whose root nothing here can move, once a
    /// frame: Seated and Dead, which need no body. The rest wait for one.
    pub(super) fn transition_held(&mut self) {
        let starts_anchored =
            self.drive.anchored && self.state == State::Running && self.time == 0.0;
        if starts_anchored || (self.drive.anchored && self.state == State::FallingDown) {
            self.requested = None;
        }
        let jumped = self.jump_off_seat();
        let d = &self.drive;
        let next = if jumped || self.state == State::Dead {
            None
        } else if d.dead {
            Some(State::Dead)
        } else if self.state == State::Seated {
            if d.jump {
                self.clear_jump = true;
                self.clear_sit = true;
                Some(State::Running)
            } else {
                (!d.sit).then_some(State::Running)
            }
        } else if d.sit {
            Some(State::Seated)
        } else {
            starts_anchored.then_some(State::FallingDown)
        };
        if let Some(next) = next
            && self.enabled(next)
        {
            self.changes.push((self.state, next));
            self.rising = self.state == State::Seated;
            self.unseated |= self.rising;
            self.state = next;
            self.time = 0.0;
            self.unsupported = 0.0;
        }
        if self.clear_jump {
            self.drive.jump = false;
        }
        if self.clear_sit {
            self.drive.sit = false;
        }
    }

    pub(super) fn jump_asked(&mut self, jump: bool) -> bool {
        let requested = self.requested == Some(State::Jumping);
        if requested {
            self.requested = None;
        }
        let d = &self.drive;
        let refused = self.pinned_off
            && matches!(
                self.state,
                State::Running | State::RunningNoPhysics | State::StrafingNoPhysics
            );
        let jumps = jump
            && (!refused || self.avatar)
            && d.jump_speed > 0.0
            && !d.dead
            && !d.sit
            && !d.platform_stand
            && matches!(
                self.state,
                State::Running
                    | State::RunningNoPhysics
                    | State::StrafingNoPhysics
                    | State::Landed
                    | State::Climbing
                    | State::Swimming
            );
        self.clear_jump |= jumps;
        if (requested || jumps) && self.enter(State::Jumping) {
            self.launch = true;
        } else if jumps && !refused && !self.drive.played && !self.enabled(State::Jumping) {
            self.launch = self.enter(State::Freefall);
        }
        requested || jumps
    }

    fn jump_off_seat(&mut self) -> bool {
        let asked = self.requested == Some(State::Jumping);
        let jumps = self.drive.jump && self.drive.seated;
        if self.state != State::Seated || !(asked || jumps) || self.drive.dead {
            return false;
        }
        if asked {
            self.requested = None;
        }
        if !self.enter(State::Jumping) {
            return asked;
        }
        self.launch = true;
        self.clear_sit = true;
        self.clear_jump |= self.drive.jump;
        true
    }

    pub(super) fn command(&mut self) {
        let jump = self.drive.jump;
        if self.jump_off_seat() {
        } else if self.requested != Some(State::Jumping)
            && let Some(asked) = self.asked()
        {
            self.enter(asked);
            self.forced = self.state == asked;
        } else if self.state != State::Seated
            && !self.jump_asked(jump)
            && !(self.forced && self.time <= HELD && !self.drive.dead)
            && let Some(Some(next)) = self.commanded()
        {
            self.enter(next);
        }
        if self.clear_jump {
            self.drive.jump = false;
        }
        if self.clear_sit {
            self.drive.sit = false;
        }
    }

    fn commanded(&mut self) -> Option<Option<State>> {
        let d = &self.drive;
        let state = self.state;
        if state == State::Dead || state == State::Physics || state == State::None {
            return Some(None);
        }
        if d.dead {
            return Some(Some(State::Dead));
        }
        if d.platform_stand {
            return Some((state != State::PlatformStanding).then_some(State::PlatformStanding));
        }
        if state == State::PlatformStanding {
            return Some(Some(State::Running));
        }
        if state == State::Seated {
            if d.jump {
                self.clear_jump = true;
                self.clear_sit = true;
                return Some(Some(State::Running));
            }
            return Some((!d.sit).then_some(State::Running));
        }
        d.sit.then_some(Some(State::Seated))
    }

    fn asked(&mut self) -> Option<State> {
        (self.requested.take()).filter(|&asked| asked != State::None && self.enabled(asked))
    }

    pub(super) fn take_request(&mut self) {
        if let Some(asked) = self.asked() {
            self.enter(asked);
        }
    }

    fn enter(&mut self, next: State) -> bool {
        let mut next = next;
        if next == State::Landed && !self.enabled(State::Landed) {
            next = State::Running;
        }
        if next == self.state || !self.enabled(next) {
            return false;
        }
        self.changes.push((self.state, next));
        self.dropped &= !matches!(next, State::Landed | State::Jumping);
        self.rising = self.state == State::Seated;
        self.unseated |= self.rising;
        self.state = next;
        self.time = 0.0;
        self.forced = false;
        self.tipped = false;
        true
    }
}

impl Physics {
    pub(super) fn transition(&self, c: &mut Controller, r: &Rooted, dt: f32, ends_frame: bool) {
        c.time += dt;
        c.walked = if c.drive.walk == glam::Vec3::ZERO {
            0.0
        } else {
            c.walked + dt
        };
        let root = self.root_pose(r).position.y;
        let supported = !c.airborne
            && c.floor.is_some_and(|f| {
                let held = c.settling || c.dropped || legless(&c.drive);
                !held || root - (f.y + c.drive.standing_height) <= landing(&c.drive)
            });
        if supported {
            c.unsupported = 0.0;
            c.settling = false;
            c.dropped &= !c.state.grounded();
        } else {
            if !(c.carried && c.floor.is_none()) {
                c.unsupported += dt;
            }
            c.airborne |= legless(&c.drive) && !c.drive.r6;
        }
        if c.forced && c.time <= HELD {
            c.clear_jump = false;
            c.clear_sit = false;
            return;
        }
        let fresh = std::mem::take(&mut c.fresh);
        if let Some(next) = self.next_state(c, r, ends_frame) {
            c.clear_jump |= next == State::Landed && c.drive.jump && !c.drive.played;
            c.enter(next);
        }
        if fresh && c.state == State::Running && c.changes.is_empty() {
            c.changes.push((State::RunningNoPhysics, State::Running));
        }
        // Jump and Sit come once a frame and are cleared after it; the
        // frame's later steps see them used up, as they are.
        if c.clear_jump {
            c.drive.jump = false;
        }
        if c.clear_sit {
            c.drive.sit = false;
        }
    }

    /// Where the state machine goes from here, if anywhere.
    fn next_state(&self, c: &mut Controller, r: &Rooted, ends_frame: bool) -> Option<State> {
        if let Some(next) = c.commanded() {
            return next;
        }
        let d = &c.drive;
        let state = c.state;
        let climbable = c.climb.is_some();
        let in_water = c.water.is_some();
        let landed = || {
            let root = self.root_pose(r).position.y;
            let v = self.world.bodies[r.body].linvel();
            (d.r6 || !legless(d))
                && (ends_frame || !legless(d))
                && c.floor.is_some_and(|f| {
                    root - (f.y + d.standing_height) <= landing(d) && v.y - f.velocity.y <= 0.0
                })
        };
        let fallen = || (self.root_pose(r).rotation * glam::Vec3::Y).y < STANDS_UP_Y;
        match state {
            State::FallingDown => (c.time >= FALLING_DOWN_TIME).then_some(State::GettingUp),
            State::Ragdoll => {
                (c.time >= RAGDOLL_TIME && c.floor.is_some()).then_some(State::GettingUp)
            }
            // Measured: it stays GettingUp while rising from upside down.
            State::GettingUp => {
                c.tipped |= fallen();
                let long = if c.tipped {
                    TIPPED_GETTING_UP_TIME
                } else {
                    HELD
                };
                let root = self.root_pose(r).position.y;
                let stood = c
                    .floor
                    .is_none_or(|f| f.y + d.standing_height - root <= STOOD_UP);
                (c.time >= long && !fallen() && (stood || !c.tipped)).then_some(State::Running)
            }
            State::Jumping => Some(State::Freefall),
            State::Freefall if in_water => Some(State::Swimming),
            State::Freefall if climbable && d.walk != glam::Vec3::ZERO => Some(State::Climbing),
            State::Freefall if c.time > HELD && landed() => Some(State::Landed),
            State::Landed => (c.time >= LANDED_TIME).then_some(State::Running),
            State::Running | State::RunningNoPhysics | State::StrafingNoPhysics => {
                if fallen() {
                    Some(State::FallingDown)
                } else if in_water {
                    Some(State::Swimming)
                } else if climbable && c.walked >= CLIMB_AFTER {
                    Some(State::Climbing)
                } else {
                    (c.unsupported >= COYOTE && c.time > HELD).then_some(State::Freefall)
                }
            }
            State::Climbing if !climbable => Some(State::Running),
            State::Swimming if !in_water => {
                let low = self.root_pose(r).position - glam::Vec3::Y * SWIM_EXIT;
                let held = d.torso && self.water_surface(low).is_some();
                (!held).then_some(if c.forced || d.torso {
                    State::GettingUp
                } else if c.floor.is_some() {
                    State::Running
                } else {
                    State::Freefall
                })
            }
            _ => None,
        }
    }

    pub(super) fn launch(&mut self, c: &mut Controller, r: &Rooted) {
        if !std::mem::take(&mut c.launch) || !matches!(c.state, State::Jumping | State::Freefall) {
            return;
        }
        let floor = c.floor.as_ref().map_or(glam::Vec3::ZERO, |f| f.velocity);
        let rb = &mut self.world.bodies[r.body];
        let mut v = rb.linvel();
        v.y = floor.y + c.drive.jump_speed;
        rb.set_linvel(v, true);
        c.lift = if c.drive.client {
            CLIENT_JUMP_LIFT
        } else {
            SERVER_JUMP_LIFT
        };
    }
}
