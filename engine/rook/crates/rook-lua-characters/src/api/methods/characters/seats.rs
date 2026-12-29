//! Seats: a `Seat` or `VehicleSeat` holds a character by a `Weld` named
//! `SeatWeld`, from the seat to the character's root part
//! (docs/behavior/characters/seats.md, measured on Roblox's servers).
//!
//! The weld is what sitting is: `Seat.Occupant`, `Humanoid.SeatPart` and
//! `Humanoid.Sit` follow it, whoever made it (measured: a weld a script
//! makes by hand seats its Humanoid too). Neither `Occupant` nor
//! `SeatPart` replicates, so each side keeps them from the welds it sees.
//! The server makes the weld when a character touches a free seat or a
//! script calls `Sit`; whoever simulates the Humanoid ends it, when the
//! Humanoid leaves the Seated state (a jump, `Sit` turned off, death): a
//! client destroys its copy of the weld and tells the server, as Roblox's
//! client does.
// TODO: a VehicleSeat's speed HUD.

use crate::characters_area::AT;
use glam::{Mat3, Vec3};
use mlua::Lua;
use rook_dom::{Change, Dom, DomError, InstanceId};
use rook_physics::assembly::{Assembly, move_part, set_velocity};
use rook_types::{CFrame, Value};
use rustc_hash::FxHashMap;

use super::{humanoid_of_root, humanoid_root};
use crate::api::methods::mutate;
use crate::api::methods::ownership::network_owner;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, with_world};
use crate::runtime::world::{MessageType, World};

const WELD: &str = "SeatWeld";

/// How long a seat a Humanoid left refuses that Humanoid (creator-docs
/// Seat: "currently 3 seconds", "per-character per-seat").
const COOLDOWN: f64 = 3.0;

/// Both of the weld's frames are turned -90 degrees about X (measured).
const TURNED: Mat3 = Mat3::from_cols(
    Vec3::new(1.0, 0.0, 0.0),
    Vec3::new(0.0, 0.0, -1.0),
    Vec3::new(0.0, 1.0, 0.0),
);

/// How far under the root part's bottom the seat's top is held (measured:
/// R6 with a root 2 high, whatever its HipHeight; R15 at HeightScale 0.9,
/// 1 and 1.05).
const UNDER_R6: f32 = 0.5;

/// A Humanoid held in a seat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sitting {
    seat: InstanceId,
    humanoid: InstanceId,
}

/// The seat welds in effect and what follows from them.
#[derive(Debug, Default)]
pub(crate) struct Seats {
    /// How far the journal has been read for welds that may seat someone.
    cursor: u64,
    /// Welds that appeared or changed since the last [`keep`].
    noticed: Vec<InstanceId>,
    /// Who sits where, by seat weld.
    sitting: FxHashMap<InstanceId, Sitting>,
    /// When each Humanoid last left each seat.
    left: FxHashMap<(InstanceId, InstanceId), f64>,
    touching: FxHashMap<(InstanceId, InstanceId), InstanceId>,
    /// On a client: the seats its Humanoids got up from, for the server.
    stood: Vec<InstanceId>,
    asked: Vec<InstanceId>,
}

impl Seats {
    /// Read the journal for welds that may have begun to seat someone: one
    /// of the journal's readers (`rook_engine::DataModel::read_journal`).
    pub(crate) fn note_changes(&mut self, dom: &Dom) {
        let db = dom.database();
        let named = |id: InstanceId| {
            !dom.is_destroyed(id) && dom.class_name(id) == "Weld" && dom.name(id) == WELD
        };
        for change in dom.journal().since(self.cursor) {
            match change {
                Change::Reparented { subtree, .. } => {
                    self.noticed
                        .extend(subtree.iter().copied().filter(|&i| named(i)));
                }
                Change::Property { id, property }
                    if matches!(db.property(*property).name, "Name" | "Part1") && named(*id) =>
                {
                    self.noticed.push(*id);
                }
                _ => {}
            }
        }
        self.cursor = dom.journal().end();
    }

    /// The seat `humanoid` sits in.
    pub(crate) fn seat_of(&self, humanoid: InstanceId) -> Option<InstanceId> {
        self.held(|s| s.humanoid == humanoid).map(|(_, s)| s.seat)
    }

    fn held(&self, which: impl Fn(&Sitting) -> bool) -> Option<(InstanceId, Sitting)> {
        (self.sitting.iter())
            .find(|(_, s)| which(s))
            .map(|(&weld, &s)| (weld, s))
    }

    pub(crate) fn take_asked(&mut self) -> Vec<InstanceId> {
        std::mem::take(&mut self.asked)
    }

    /// The seats this client's Humanoids got up from since the last call.
    pub(crate) fn take_stood(&mut self) -> Vec<InstanceId> {
        std::mem::take(&mut self.stood)
    }

    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.noticed.retain(|&w| w != id);
        self.sitting
            .retain(|&weld, s| weld != id && s.seat != id && s.humanoid != id);
        self.left.retain(|&(h, s), _| h != id && s != id);
        self.touching
            .retain(|&(seat, limb), h| seat != id && limb != id && *h != id);
        self.stood.retain(|&s| s != id);
        self.asked.retain(|&s| s != id);
    }
}

fn is_seat(dom: &Dom, id: InstanceId) -> bool {
    dom.is_a(id, "Seat") || dom.is_a(id, "VehicleSeat")
}

fn living(dom: &Dom, humanoid: InstanceId) -> bool {
    !dom.is_destroyed(humanoid)
        && dom
            .number_property(humanoid, "Health_XML")
            .is_none_or(|h| h > 0.0)
}

/// Whom `weld` seats where: a Weld named SeatWeld in a seat, whose `Part1`
/// is a Humanoid's root part.
fn seats(dom: &Dom, weld: InstanceId) -> Option<Sitting> {
    if dom.is_destroyed(weld) || dom.class_name(weld) != "Weld" || dom.name(weld) != WELD {
        return None;
    }
    let seat = dom.parent(weld).filter(|&s| is_seat(dom, s))?;
    let root = dom.ref_property(weld, "Part1")?;
    let humanoid = humanoid_of_root(dom, root).filter(|&h| !dom.is_destroyed(h))?;
    Some(Sitting { seat, humanoid })
}

/// `weld` began to seat someone: the seat and the Humanoid say so.
fn began(w: &mut World, weld: InstanceId, s: Sitting) -> Result<(), DomError> {
    w.area[AT].seats.sitting.insert(weld, s);
    let (seat, humanoid) = (s.seat.to_ref(), s.humanoid.to_ref());
    let dom = &mut w.dom;
    dom.set_property_by_name(s.seat, "Occupant", Value::Ref(Some(humanoid)))?;
    dom.set_property_by_name(s.humanoid, "SeatPart", Value::Ref(Some(seat)))?;
    dom.set_property_by_name(s.humanoid, "Sit", Value::Bool(true))
}

/// `weld` seats its Humanoid no more: the seat is free, though not for
/// that Humanoid at once, and the Humanoid no longer sits (measured:
/// `Occupant` and `Sit` at once; Approximation: `SeatPart` too, which
/// Roblox clears at the Humanoid's next step). A VehicleSeat's controls
/// let go (creator-docs VehicleSeat: they go back to 0 unless kept set).
fn ended(w: &mut World, weld: InstanceId, s: Sitting) -> Result<(), DomError> {
    w.area[AT].seats.sitting.remove(&weld);
    let now = w.scheduler.now();
    w.area[AT].seats.left.insert((s.humanoid, s.seat), now);
    if !w.dom.is_destroyed(s.seat) {
        w.dom
            .set_property_by_name(s.seat, "Occupant", Value::Ref(None))?;
        if w.dom.is_a(s.seat, "VehicleSeat") {
            set_controls(w, s.seat, 0.0, 0.0)?;
        }
    }
    if !w.dom.is_destroyed(s.humanoid) {
        w.dom
            .set_property_by_name(s.humanoid, "Sit", Value::Bool(false))?;
        w.dom
            .set_property_by_name(s.humanoid, "SeatPart", Value::Ref(None))?;
    }
    Ok(())
}

/// Bring `Occupant`, `SeatPart` and `Sit` up to date with the seat welds,
/// once a frame before physics: welds that stopped seating their Humanoid
/// (destroyed, moved, renamed, their `Part1` changed or gone), then the
/// noticed ones that began to.
pub(crate) fn keep(lua: &Lua) {
    let idle = with_world(lua, |w| {
        // What replication brought since the journal was last read counts
        // now: the weld and the `Sit` it came with take effect together.
        w.area[AT].seats.note_changes(&w.dom);
        w.area[AT].seats.noticed.is_empty()
            && w.area[AT].seats.sitting.is_empty()
            && w.area[AT].seats.left.is_empty()
    });
    if idle {
        return;
    }
    let mut sat = Vec::new();
    let result = mutate(lua, |w| {
        let now = w.scheduler.now();
        w.area[AT]
            .seats
            .left
            .retain(|_, &mut at| now - at < COOLDOWN);
        let over: Vec<(InstanceId, Sitting)> = (w.area[AT].seats.sitting.iter())
            .filter(|&(&weld, s)| seats(&w.dom, weld) != Some(*s))
            .map(|(&weld, &s)| (weld, s))
            .collect();
        for (weld, s) in over {
            ended(w, weld, s)?;
        }
        for weld in std::mem::take(&mut w.area[AT].seats.noticed) {
            let Some(s) = seats(&w.dom, weld) else {
                continue;
            };
            // Measured: one seat holds one Humanoid, one Humanoid sits in
            // one seat.
            let taken = (w.area[AT].seats.sitting.values())
                .any(|o| o.seat == s.seat || o.humanoid == s.humanoid);
            if !taken {
                began(w, weld, s)?;
                sat.push(s.humanoid);
            }
        }
        Ok(())
    });
    let result =
        result.and_then(|()| (sat.into_iter()).try_for_each(|h| super::movement::seated(lua, h)));
    if let Err(e) = result {
        tracing::debug!("keeping seats failed: {e:?}");
    }
}

/// The frames of the weld seating `root` on `seat`.
fn frames(dom: &Dom, seat: InstanceId, humanoid: InstanceId, root: InstanceId) -> (CFrame, CFrame) {
    let half = |part| {
        dom.vector3_property(part, "Size")
            .map_or(0.5, |s| s.y / 2.0)
    };
    let below = if dom.enum_item_property(humanoid, "RigType") == Some("R15") {
        hips_below(dom, root)
    } else {
        -(half(root) + UNDER_R6)
    };
    let at = |y| CFrame {
        position: Vec3::new(0.0, y, 0.0),
        rotation: TURNED,
    };
    (at(half(seat)), at(below))
}

fn hips_below(dom: &Dom, root: InstanceId) -> f32 {
    let character = dom.parent(root);
    let limb = |name| character.and_then(|c| dom.find_first_child(c, name, false));
    let height = |part: InstanceId, name| {
        dom.find_first_child(part, name, false)
            .and_then(|a| dom.cframe_property(a, "CFrame"))
            .map_or(0.0, |frame| frame.position.y)
    };
    let torso = limb("LowerTorso").map_or(0.0, |lower| {
        height(lower, "LeftHipRigAttachment") - height(lower, "RootRigAttachment")
    });
    let thigh = limb("LeftUpperLeg")
        .and_then(|leg| dom.vector3_property(leg, "Size"))
        .map_or(0.0, |size| size.z / 2.0);
    height(root, "RootRigAttachment") + torso - thigh
}

struct Motion {
    center: Vec3,
    linear: Vec3,
    angular: Vec3,
}

impl Motion {
    fn keep(self, w: &mut World, seat: InstanceId) -> Result<(), DomError> {
        let Some(assembly) = Assembly::of(&w.dom, seat) else {
            return Ok(());
        };
        let center = assembly.center_of_mass(&w.dom, &w.physics);
        let linear = self.linear + self.angular.cross(center - self.center);
        set_velocity(&mut w.dom, seat, "AssemblyLinearVelocity", linear)?;
        set_velocity(&mut w.dom, seat, "AssemblyAngularVelocity", self.angular)
    }
}

fn move_to_seat(
    w: &mut World,
    seat: InstanceId,
    root: InstanceId,
    offset: CFrame,
) -> Result<Option<Motion>, DomError> {
    let (Some(at), Some(assembly)) = (
        w.dom.cframe_property(seat, "CFrame"),
        Assembly::of(&w.dom, seat),
    ) else {
        return Ok(None);
    };
    if assembly.offset_of(root).is_some() {
        return Ok(None);
    }
    let motion = (!assembly.anchored).then(|| {
        let read = |name| w.dom.vector3_property(seat, name).unwrap_or(Vec3::ZERO);
        Motion {
            center: assembly.center_of_mass(&w.dom, &w.physics),
            linear: read("AssemblyLinearVelocity"),
            angular: read("AssemblyAngularVelocity"),
        }
    });
    move_part(&mut w.dom, root, at * offset)?;
    Ok(motion)
}

/// Weld `humanoid`'s root part to `seat`.
fn seat_on(lua: &Lua, seat: InstanceId, humanoid: InstanceId) {
    let result = mutate(lua, |w| {
        let Some(root) = humanoid_root(&w.dom, humanoid) else {
            return Ok(());
        };
        let (c0, c1) = frames(&w.dom, seat, humanoid, root);
        w.physics.note_server_write(&w.dom, root);
        let motion = move_to_seat(w, seat, root, c0 * c1.inverse())?;
        let weld = w.dom.create_by_name("Weld")?;
        w.dom.set_name(weld, WELD.to_owned())?;
        let dom = &mut w.dom;
        dom.set_property_by_name(weld, "Part0", Value::Ref(Some(seat.to_ref())))?;
        dom.set_property_by_name(weld, "Part1", Value::Ref(Some(root.to_ref())))?;
        dom.set_property_by_name(weld, "C0", Value::CFrame(c0))?;
        dom.set_property_by_name(weld, "C1", Value::CFrame(c1))?;
        dom.set_parent(weld, Some(seat))?;
        if let Some(motion) = motion {
            motion.keep(w, seat)?;
        }
        began(w, weld, Sitting { seat, humanoid })
    });
    let result = result.and_then(|()| super::movement::seated(lua, humanoid));
    if let Err(e) = result {
        tracing::debug!("seating a character failed: {e:?}");
    }
}

/// End a sitting: the weld goes.
fn vacate(lua: &Lua, weld: InstanceId, s: Sitting) {
    if let Err(e) = crate::runtime::removal::destroy(lua, weld) {
        tracing::debug!("removing a seat's weld failed: {e}");
    }
    if let Err(e) = mutate(lua, |w| ended(w, weld, s)) {
        tracing::debug!("leaving a seat failed: {e:?}");
    }
}

/// Whether `seat` would take `humanoid` now: free, the Humanoid alive, not
/// sitting, and not within [`COOLDOWN`] of leaving this seat. `Disabled`
/// is for [`touched`] alone.
fn takes(w: &World, seat: InstanceId, humanoid: InstanceId) -> bool {
    let dom = &w.dom;
    let taken =
        (w.area[AT].seats.sitting.values()).any(|s| s.seat == seat || s.humanoid == humanoid);
    let cooling = (w.area[AT].seats.left.get(&(humanoid, seat)))
        .is_some_and(|&at| w.scheduler.now() - at < COOLDOWN);
    !taken && !cooling && living(dom, humanoid) && dom.bool_property(humanoid, "Sit") != Some(true)
}

pub(crate) fn touched(lua: &Lua, part: InstanceId, other: InstanceId, began: bool) {
    let humanoid = with_world(lua, |w| {
        if !is_seat(&w.dom, part) {
            return None;
        }
        let dom = &w.dom;
        let touching = &mut w.area[AT].seats.touching;
        if !began {
            touching.remove(&(part, other));
            return None;
        }
        let humanoid = dom
            .ancestors(other)
            .find_map(|a| dom.find_first_child_of_class(a, "Humanoid"))?;
        let already = (touching.iter())
            .any(|(&(seat, limb), &h)| seat == part && h == humanoid && limb != other);
        touching.insert((part, other), humanoid);
        if already && network_owner(w, other).is_some() {
            return None;
        }
        let enabled = w.dom.bool_property(part, "Disabled") != Some(true);
        (enabled && takes(w, part, humanoid)).then_some(humanoid)
    });
    if let Some(humanoid) = humanoid {
        seat_on(lua, part, humanoid);
    }
}

/// `Seat:Sit(humanoid)` and `VehicleSeat:Sit(humanoid)`: a disabled seat
/// still takes the Humanoid, as `Disabled` stops only [`touched`]. An
/// occupied one warns, and a Humanoid sitting elsewhere leaves that seat
/// without being taken by this one (measured).
pub(super) fn sit(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if crate::runtime::ctx::args::type_name(a.get(0)) == "userdata" {
        return Outcome::ret(lua, ());
    }
    let humanoid = a.instance(0)?;
    let leaving = with_world(lua, |w| {
        let standing =
            w.dom.get(humanoid).is_some() && w.dom.bool_property(humanoid, "Sit") == Some(false);
        w.area[AT]
            .seats
            .held(|s| s.humanoid == humanoid && s.seat != this)
            .filter(|_| standing)
    });
    if let Some((weld, s)) = leaving {
        vacate(lua, weld, s);
    }
    enum Does {
        Nothing,
        Warns,
        Leaves(InstanceId, Sitting),
        Sits,
        Asks,
    }
    let does = with_world(lua, |w| {
        let own = w.is_client && w.dom.get(this).is_some_and(|i| !i.is_replicated());
        if own || !w.dom.is_a(humanoid, "Humanoid") {
            Does::Nothing
        } else if w.area[AT].seats.held(|s| s.seat == this).is_some() {
            w.push_log(MessageType::Warning, "Sit : This Seat is occupied".into());
            Does::Warns
        } else if let Some((weld, s)) = w.area[AT].seats.held(|s| s.humanoid == humanoid) {
            Does::Leaves(weld, s)
        } else if takes(w, this, humanoid) {
            if w.is_client && own_character(w, humanoid) {
                Does::Asks
            } else {
                Does::Sits
            }
        } else {
            Does::Nothing
        }
    });
    match does {
        Does::Nothing | Does::Warns => {}
        Does::Leaves(weld, s) => vacate(lua, weld, s),
        Does::Sits => seat_on(lua, this, humanoid),
        Does::Asks => with_world(lua, |w| w.area[AT].seats.asked.push(this)),
    }
    Outcome::ret(lua, ())
}

pub(crate) fn asked_by(lua: &Lua, player: InstanceId, seat: InstanceId) {
    let found = with_world(lua, |w| {
        let character = w.dom.ref_property(player, "Character")?;
        let humanoid = w.dom.find_first_child_of_class(character, "Humanoid")?;
        (is_seat(&w.dom, seat) && takes(w, seat, humanoid)).then_some(humanoid)
    });
    if let Some(humanoid) = found {
        seat_on(lua, seat, humanoid);
    }
}

/// `humanoid`, which this side simulates, left the Seated state: its seat
/// weld goes. A client's copy of the weld goes here and the server's when
/// it hears of it ([`left_by`]).
pub(super) fn stood_up(lua: &Lua, humanoid: InstanceId) {
    let Some((weld, s)) = with_world(lua, |w| w.area[AT].seats.held(|s| s.humanoid == humanoid))
    else {
        return;
    };
    vacate(lua, weld, s);
    with_world(lua, |w| {
        if w.is_client {
            w.area[AT].seats.stood.push(s.seat);
        }
    });
}

/// On the server: `player`'s client says its character got up from
/// `seat`. Only its own character's seat is vacated.
pub(crate) fn left_by(lua: &Lua, player: InstanceId, seat: InstanceId) {
    let found = with_world(lua, |w| {
        let character = w.dom.ref_property(player, "Character")?;
        (w.area[AT].seats).held(|s| s.seat == seat && w.dom.parent(s.humanoid) == Some(character))
    });
    if let Some((weld, s)) = found {
        vacate(lua, weld, s);
    }
}

/// A VehicleSeat's whole and fractional controls, which follow each
/// other (measured: `Throttle = 1` reads `ThrottleFloat` 1, and
/// `SteerFloat = 0.6` reads `Steer` 1, the nearest whole number).
pub(crate) fn set_controls(
    w: &mut World,
    seat: InstanceId,
    throttle: f32,
    steer: f32,
) -> Result<(), DomError> {
    for (whole, fraction, value) in [
        ("Throttle", "ThrottleFloat", throttle),
        ("Steer", "SteerFloat", steer),
    ] {
        let value = value.clamp(-1.0, 1.0);
        let dom = &mut w.dom;
        dom.set_property_by_name(seat, fraction, Value::Float32(value))?;
        dom.set_property_by_name(seat, whole, Value::Int32(value.round() as i32))?;
    }
    Ok(())
}

/// A VehicleSeat's control `name` set to `value`: the other form of the
/// same control follows.
pub(crate) fn set_control(
    w: &mut World,
    seat: InstanceId,
    name: &str,
    value: f32,
) -> Result<(), DomError> {
    let now = |w: &World, name| w.dom.float_property(seat, name).unwrap_or(0.0);
    match name {
        "Throttle" | "ThrottleFloat" => set_controls(w, seat, value, now(w, "SteerFloat")),
        _ => set_controls(w, seat, now(w, "ThrottleFloat"), value),
    }
}

/// On the server: `player`'s client says how it drives `seat`, which its
/// character must sit in (Roblox replicates the driver's `Throttle` and
/// `Steer`: creator-docs VehicleSeat).
pub(crate) fn driven_by(lua: &Lua, player: InstanceId, seat: InstanceId, controls: [f32; 2]) {
    let result = mutate(lua, |w| {
        let character = w.dom.ref_property(player, "Character");
        let sits = (w.area[AT].seats)
            .held(|s| s.seat == seat && w.dom.parent(s.humanoid) == character)
            .is_some();
        if sits && character.is_some() && w.dom.is_a(seat, "VehicleSeat") {
            set_controls(w, seat, controls[0], controls[1])?;
        }
        Ok(())
    });
    if let Err(e) = result {
        tracing::debug!("driving a seat failed: {e:?}");
    }
}

fn own_character(w: &World, humanoid: InstanceId) -> bool {
    let character = (w.dom.local_player()).and_then(|p| w.dom.ref_property(p, "Character"));
    character.is_some() && w.dom.parent(humanoid) == character
}

/// On a client: the VehicleSeat its character sits in, and how it drives
/// it now.
pub(crate) fn driving(w: &World) -> Option<(InstanceId, [f32; 2])> {
    let dom = &w.dom;
    let character = dom.ref_property(dom.local_player()?, "Character")?;
    let humanoid = dom.find_first_child_of_class(character, "Humanoid")?;
    let seat = (w.area[AT].seats.seat_of(humanoid)).filter(|&s| dom.is_a(s, "VehicleSeat"))?;
    let read = |name| dom.float_property(seat, name).unwrap_or(0.0);
    Some((seat, [read("ThrottleFloat"), read("SteerFloat")]))
}
