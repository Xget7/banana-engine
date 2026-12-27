//! Legacy surface joints: `MakeJoints` joins touching faces by their
//! surface types. The rules, observed in Studio 0.741, are in
//! `docs/behavior/physics/joints.md`.

use rustc_hash::{FxHashMap, FxHashSet};

use glam::{Mat3, Vec3};
use rook_dom::{Dom, DomError, InstanceId};
use rook_types::{CFrame, PartShape, SurfaceType, Value};

use crate::joints::part_joints;
use crate::shape::{part_shape, workspace_parts};

/// The faces in the order +X, +Y, +Z, -X, -Y, -Z, with each one's surface
/// property and joint frame (columns: X, Y, Z = outward normal).
const FACES: [(&str, [[f32; 3]; 3]); 6] = [
    ("RightSurface", [[0., 0., -1.], [0., 1., 0.], [1., 0., 0.]]),
    ("TopSurface", [[-1., 0., 0.], [0., 0., 1.], [0., 1., 0.]]),
    ("BackSurface", [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]]),
    ("LeftSurface", [[0., 0., 1.], [0., 1., 0.], [-1., 0., 0.]]),
    ("BottomSurface", [[1., 0., 0.], [0., 0., 1.], [0., -1., 0.]]),
    ("FrontSurface", [[-1., 0., 0.], [0., 1., 0.], [0., 0., -1.]]),
];

const TOP: usize = 1;
const FRONT: usize = 5;
/// A wedge's slope, numbered after the six box faces.
const SLOPE: usize = 6;
const BOX_FACES: &[usize] = &[0, 1, 2, 3, 4, 5];
const WEDGE_FACES: &[usize] = &[0, 2, 3, 4, SLOPE];

/// Faces closer than this (either way) touch.
const DISTANCE: f32 = 0.01;
/// Edges line up when the sine of the angle between them is below this.
const ALIGNMENT: f32 = 0.01;

fn surface(dom: &Dom, part: InstanceId, property: &str) -> SurfaceType {
    SurfaceType::from_u32(dom.enum_property(part, property).unwrap_or(0))
}

/// The joint a motor surface makes.
fn rotating_joint(surface: SurfaceType) -> Option<&'static str> {
    match surface {
        SurfaceType::Hinge => Some("Rotate"),
        SurfaceType::Motor => Some("RotateV"),
        SurfaceType::SteppingMotor => Some("RotateP"),
        _ => None,
    }
}

fn connects(surface: SurfaceType) -> bool {
    matches!(
        surface,
        SurfaceType::Studs | SurfaceType::Inlet | SurfaceType::Universal
    )
}

/// The joint class two touching surfaces make, and whether the other
/// part's surface decided it (making that part Part0).
fn joint_class(mine: SurfaceType, theirs: SurfaceType) -> Option<(&'static str, bool)> {
    if let Some(class) = rotating_joint(mine) {
        return Some((class, false));
    }
    if let Some(class) = rotating_joint(theirs) {
        return Some((class, true));
    }
    let either = |s| mine == s || theirs == s;
    if either(SurfaceType::Weld) {
        Some(("Weld", false))
    } else if either(SurfaceType::Glue) {
        Some(("Glue", false))
    } else if connects(mine)
        && connects(theirs)
        && (mine != theirs || mine == SurfaceType::Universal)
    {
        Some(("Snap", false))
    } else {
        None
    }
}

struct Box {
    id: InstanceId,
    cf: CFrame,
    half: Vec3,
    min: Vec3,
    max: Vec3,
    faces: &'static [usize],
}

impl Box {
    fn of(dom: &Dom, id: InstanceId) -> Option<Self> {
        let faces = match part_shape(dom, id) {
            PartShape::Wedge => WEDGE_FACES,
            PartShape::Block | PartShape::CornerWedge | PartShape::Ball | PartShape::Cylinder => {
                BOX_FACES
            }
        };
        let (cf, size) = crate::shape::size_box(dom, id)?;
        let reach = cf.box_reach(size) + Vec3::splat(DISTANCE);
        Some(Self {
            id,
            cf,
            half: size * 0.5,
            min: cf.position - reach,
            max: cf.position + reach,
            faces,
        })
    }

    fn has_slope(&self) -> bool {
        self.faces.contains(&SLOPE)
    }

    fn near(&self, other: &Self) -> bool {
        self.min.cmple(other.max).all() && other.min.cmple(self.max).all()
    }

    /// Face `f`'s outward normal, its center and its two tangent axes with
    /// their half extents, in world space.
    fn face(&self, f: usize) -> (Vec3, Vec3, [(Vec3, f32); 2]) {
        let r = self.cf.rotation;
        if f == SLOPE {
            // From the bottom front edge up to the top back one, through
            // the center; it faces up and forward.
            let h = self.half;
            let up = Vec3::new(0.0, h.y, h.z);
            return (
                r * Vec3::new(0.0, h.z, -h.y).normalize(),
                self.cf.position,
                [(r.col(0), h.x), (r * up.normalize(), up.length())],
            );
        }
        let axis = f % 3;
        let sign = if f < 3 { 1.0 } else { -1.0 };
        let normal = r.col(axis) * sign;
        let center = self.cf.position + normal * self.half[axis];
        let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
        (
            normal,
            center,
            [(r.col(a), self.half[a]), (r.col(b), self.half[b])],
        )
    }
}

fn faces_touch(dom: &Dom, a: &Box, fa: usize, b: &Box, fb: usize) -> bool {
    let (na, ca, ta) = a.face(fa);
    let (nb, cb, tb) = b.face(fb);
    if na.dot(nb) > -(1.0 - ALIGNMENT * ALIGNMENT / 2.0) {
        return false;
    }
    let d = cb - ca;
    if d.dot(na).abs() >= DISTANCE {
        return false;
    }
    let lined_up = ta
        .iter()
        .all(|&(axis, _)| tb.iter().any(|(t, _)| axis.cross(*t).length() < ALIGNMENT));
    if !lined_up && !turns(dom, a, fa) && !turns(dom, b, fb) {
        return false;
    }
    ta.iter().chain(&tb).all(|&(along, _)| {
        let reach = |face: &[(Vec3, f32); 2]| {
            face.iter()
                .map(|&(axis, half)| axis.dot(along).abs() * half)
                .sum::<f32>()
        };
        reach(&ta) + reach(&tb) - d.dot(along).abs() > 1e-4
    })
}

fn turns(dom: &Dom, part: &Box, face: usize) -> bool {
    let face = if face == SLOPE { FRONT } else { face };
    rotating_joint(surface(dom, part.id, FACES[face].0)).is_some()
}

fn face_frame(f: usize) -> Mat3 {
    let [x, y, z] = FACES[f].1;
    Mat3::from_cols(Vec3::from(x), Vec3::from(y), Vec3::from(z))
}

impl crate::Physics {
    /// `MakeJoints` for each of `parts`, in order: each joins the
    /// Workspace parts whose boxes come within reach of its own, found
    /// through physics' part boxes, so a call costs what is near it.
    pub fn make_joints(&mut self, dom: &mut Dom, parts: &[InstanceId]) -> Result<(), DomError> {
        profiling::scope!("Physics::make_joints");
        // Every query before any joint: a new joint changes the world.
        self.sync(dom);
        let mut near = Vec::new();
        for &p in parts {
            // Both boxes are padded by DISTANCE when they're compared.
            if let Some(b) = Box::of(dom, p) {
                let pad = Vec3::splat(DISTANCE);
                near.extend(self.parts_by_box(&*dom, b.min - pad, b.max + pad));
            }
        }
        near.sort_unstable();
        near.dedup();
        join_callers(dom, &near, parts, true)
    }

    /// `Workspace:JoinToOutsiders(objects, jointType)`: joins each selected
    /// part to touching Workspace parts outside the selection by their
    /// surfaces, never two selected parts together (creator-docs
    /// Workspace:JoinToOutsiders). `Enum.JointCreationMode.All` and
    /// `Surface` behave the same; `None` is handled by the caller.
    pub fn join_to_outsiders(
        &mut self,
        dom: &mut Dom,
        parts: &[InstanceId],
    ) -> Result<(), DomError> {
        profiling::scope!("Physics::join_to_outsiders");
        self.sync(dom);
        let mut near = Vec::new();
        for &p in parts {
            if let Some(b) = Box::of(dom, p) {
                let pad = Vec3::splat(DISTANCE);
                near.extend(self.parts_by_box(&*dom, b.min - pad, b.max + pad));
            }
        }
        near.sort_unstable();
        near.dedup();
        join_callers(dom, &near, parts, false)
    }
}

/// `MakeJoints` for every part in Workspace, as a place that joins on
/// load does.
pub fn make_joints_on_load(dom: &mut Dom) -> Result<(), DomError> {
    let mut parts = workspace_parts(dom);
    parts.retain(|&part| !dom.ancestors(part).any(|a| dom.is_unknown_class(a)));
    join_callers(dom, &parts, &parts, true)
}

/// `MakeJoints` for each of `callers`, in order, against `candidates`
/// (the Workspace parts that may touch them; callers among them). With
/// `among_callers` false, pairs of two callers are left unjoined
/// (`JoinToOutsiders` doesn't join the selection to itself).
fn join_callers(
    dom: &mut Dom,
    candidates: &[InstanceId],
    callers: &[InstanceId],
    among_callers: bool,
) -> Result<(), DomError> {
    let world: Vec<Box> = candidates
        .iter()
        .filter_map(|&id| Box::of(dom, id))
        .collect();
    let index: FxHashMap<InstanceId, usize> =
        world.iter().enumerate().map(|(i, b)| (b.id, i)).collect();
    // Each caller's place in `callers`; a part listed twice calls once.
    let mut rank = FxHashMap::default();
    for (r, p) in callers.iter().enumerate() {
        if let Some(&i) = index.get(p) {
            rank.entry(i).or_insert(r);
        }
    }
    // The neighbors each caller tries. When both parts of a pair call, the
    // earlier tries first and the later tries again if that made no joint,
    // as in Studio: a wedge's slope joins differently from each side.
    let pairs = near_pairs(&world);
    let mut neighbors: Vec<Vec<usize>> = vec![Vec::new(); world.len()];
    for (a, b) in pairs {
        match (rank.get(&a), rank.get(&b)) {
            (Some(ra), Some(rb)) if among_callers => {
                let (first, second) = if ra <= rb { (a, b) } else { (b, a) };
                neighbors[first].push(second);
                // Only a slope joins differently from the other side.
                if world[a].has_slope() || world[b].has_slope() {
                    neighbors[second].push(first);
                }
            }
            (Some(_), None) => neighbors[a].push(b),
            (None, Some(_)) => neighbors[b].push(a),
            _ => {}
        }
    }
    let mut callers: Vec<(usize, usize)> = rank.into_iter().map(|(i, r)| (r, i)).collect();
    callers.sort_unstable();
    for (_, i) in callers {
        let me = &world[i];
        neighbors[i].sort_unstable();
        let mut joined: FxHashSet<InstanceId> = part_joints(dom, me.id)
            .iter()
            .map(|jt| jt.other(me.id))
            .collect();
        for &j in &neighbors[i] {
            let other = &world[j];
            if joined.contains(&other.id) {
                continue;
            }
            if let Some((fa, fb)) = touching_faces(dom, me, other)
                && join(dom, me, fa, other, fb)?.is_some()
            {
                joined.insert(other.id);
            }
        }
    }
    Ok(())
}

/// Pairs of boxes whose padded bounds overlap (sweep and prune along X).
fn near_pairs(boxes: &[Box]) -> Vec<(usize, usize)> {
    let mut order: Vec<usize> = (0..boxes.len()).collect();
    order.sort_unstable_by(|a, b| boxes[*a].min.x.total_cmp(&boxes[*b].min.x));
    let mut active: Vec<usize> = Vec::new();
    let mut pairs = Vec::new();
    for i in order {
        active.retain(|&j| boxes[j].max.x >= boxes[i].min.x);
        pairs.extend(
            active
                .iter()
                .filter(|&&j| boxes[i].near(&boxes[j]))
                .map(|&j| (j.min(i), j.max(i))),
        );
        active.push(i);
    }
    pairs
}

/// Whether the place joins touching parts by their surfaces when it loads.
/// `Workspace.ExplicitAutoJoints` (hidden; true in new places) turned this
/// off; places saved before it existed don't store it, and their parts
/// were joined at load, which is why they save almost no joints
/// (Inference: a 2008 place stores one Snap in 1,678 parts).
pub fn joins_on_load(dom: &Dom) -> bool {
    let Some(ws) = dom.find_service("Workspace") else {
        return false;
    };
    match dom.property_id(ws, "ExplicitAutoJoints") {
        Some(p) if dom.is_set(ws, p) => dom.property(ws, p) == Some(Value::Bool(false)),
        Some(_) => true,
        None => false,
    }
}

fn touching_faces(dom: &Dom, a: &Box, b: &Box) -> Option<(usize, usize)> {
    a.faces
        .iter()
        .flat_map(|&fa| b.faces.iter().map(move |&fb| (fa, fb)))
        .find(|&(fa, fb)| faces_touch(dom, a, fa, b, fb))
}

/// The joint class `me`'s face `fa` makes with `other`'s face `fb`, and
/// Part0 with the face its joint is framed at, then Part1.
fn joint_between<'a>(
    dom: &Dom,
    me: &'a Box,
    fa: usize,
    other: &'a Box,
    fb: usize,
) -> Option<(&'static str, &'a Box, usize, &'a Box)> {
    if fa == SLOPE {
        let f = [TOP, FRONT]
            .into_iter()
            .find(|&f| surface(dom, me.id, FACES[f].0) == SurfaceType::Weld)?;
        return Some(("Weld", me, f, other));
    }
    let mine = surface(dom, me.id, FACES[fa].0);
    let theirs = surface(dom, other.id, FACES[if fb == SLOPE { FRONT } else { fb }].0);
    if fb == SLOPE && (rotating_joint(mine).is_some() || rotating_joint(theirs).is_some()) {
        return None;
    }
    let (class, swapped) = joint_class(mine, theirs)?;
    Some(if swapped {
        (class, other, fb, me)
    } else {
        (class, me, fa, other)
    })
}

fn join(
    dom: &mut Dom,
    me: &Box,
    fa: usize,
    other: &Box,
    fb: usize,
) -> Result<Option<InstanceId>, DomError> {
    let Some((class, p0, f0, p1)) = joint_between(dom, me, fa, other, fb) else {
        return Ok(None);
    };
    let frame = face_frame(f0);
    let c0 = CFrame {
        position: frame.z_axis * p0.half[f0 % 3],
        rotation: frame,
    };
    let c1 = p1.cf.inverse() * p0.cf * c0;
    let joint = dom.create_by_name(class)?;
    let set = |dom: &mut Dom, name, v| dom.set_property_by_name(joint, name, v);
    set(dom, "Part0", Value::Ref(Some(p0.id.to_ref())))?;
    set(dom, "Part1", Value::Ref(Some(p1.id.to_ref())))?;
    set(dom, "C0", Value::CFrame(c0))?;
    set(dom, "C1", Value::CFrame(c1))?;
    dom.set_parent(joint, Some(p0.id))?;
    Ok(Some(joint))
}

fn workspace_box(dom: &Dom, id: InstanceId) -> Option<Box> {
    let ws = dom.find_service("Workspace")?;
    if !crate::shape::is_part(dom, id) || !crate::shape::in_workspace_world(dom, ws, id) {
        return None;
    }
    Box::of(dom, id)
}

fn joined(dom: &Dom, a: InstanceId, b: InstanceId) -> bool {
    part_joints(dom, a)
        .iter()
        .any(|j| j.other(a) == b || j.other(b) == a)
}

fn joinable_faces(dom: &Dom, a: &Box, b: &Box) -> Option<(usize, usize)> {
    let (fa, fb) = touching_faces(dom, a, b)?;
    joint_between(dom, a, fa, b, fb).map(|_| (fa, fb))
}

/// Pairs of Workspace parts from `a_parts` and `b_parts` whose faces touch
/// and whose surface types make a joint, skipping pairs already joined.
/// Used by JointsService's join-after-move preview and creation.
pub fn permissible_pairs(
    dom: &Dom,
    a_parts: &[InstanceId],
    b_parts: &[InstanceId],
) -> Vec<(InstanceId, InstanceId)> {
    let a_boxes: Vec<Box> = a_parts
        .iter()
        .filter_map(|&id| workspace_box(dom, id))
        .collect();
    let b_boxes: Vec<Box> = b_parts
        .iter()
        .filter_map(|&id| workspace_box(dom, id))
        .collect();
    let mut pairs = Vec::new();
    for a in &a_boxes {
        for b in &b_boxes {
            if a.id == b.id || joined(dom, a.id, b.id) {
                continue;
            }
            if joinable_faces(dom, a, b).is_some() {
                pairs.push((a.id, b.id));
            }
        }
    }
    pairs
}

/// Create the surface joints for each touching Workspace pair in `pairs`,
/// returning the new joint instances.
pub fn join_pairs(
    dom: &mut Dom,
    pairs: &[(InstanceId, InstanceId)],
) -> Result<Vec<InstanceId>, DomError> {
    let mut created = Vec::new();
    for &(a, b) in pairs {
        let (Some(ba), Some(bb)) = (workspace_box(dom, a), workspace_box(dom, b)) else {
            continue;
        };
        if a == b || joined(dom, a, b) {
            continue;
        }
        let Some((fa, fb)) = touching_faces(dom, &ba, &bb) else {
            continue;
        };
        if let Some(joint) = join(dom, &ba, fa, &bb, fb)? {
            created.push(joint);
        }
    }
    Ok(created)
}
