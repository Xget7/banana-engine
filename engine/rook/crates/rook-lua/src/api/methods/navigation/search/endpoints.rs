use std::collections::VecDeque;

use glam::{Vec2, Vec3, Vec3Swizzles};
#[cfg(test)]
use rook_dom::Dom;
use rook_dom::InstanceId;
#[cfg(test)]
use rook_physics::Physics;
use rook_types::PartShape;

use super::super::Agent;
use super::super::geometry::{NavSnapshot, STEP, SnapshotPart};

const EPS: f32 = 1e-4;
const TOP_BIAS: f32 = 7.0;
const CLEAR_MARGIN: f32 = 0.01;
const CONTAIN_EPS: f32 = 1e-4;
const TILT_EPS: f32 = 1e-12;
const MAX_QUERY_PARTS: usize = 256;
const MAX_UNION_MEMBERS: usize = 64;

#[derive(Clone, Copy)]
pub(super) struct Oriented {
    pub(super) axis: Vec2,
    pub(super) center: Vec2,
    pub(super) half: Vec2,
}

impl Oriented {
    fn perp(self) -> Vec2 {
        Vec2::new(-self.axis.y, self.axis.x)
    }

    fn local(self, p: Vec2) -> Vec2 {
        let d = p - self.center;
        Vec2::new(self.axis.dot(d), self.perp().dot(d))
    }

    fn world(self, q: Vec2) -> Vec2 {
        self.center + self.axis * q.x + self.perp() * q.y
    }

    fn contains_strict(self, p: Vec2) -> bool {
        let q = self.local(p);
        q.x > -self.half.x + CONTAIN_EPS
            && q.x < self.half.x - CONTAIN_EPS
            && q.y > -self.half.y + CONTAIN_EPS
            && q.y < self.half.y - CONTAIN_EPS
    }

    fn contains_within(self, p: Vec2, tolerance: f32) -> bool {
        let q = self.local(p);
        q.x >= -self.half.x - tolerance
            && q.x <= self.half.x + tolerance
            && q.y >= -self.half.y - tolerance
            && q.y <= self.half.y + tolerance
    }

    fn expanded_intersects(self, a: Vec2, b: Vec2, radius: f32) -> bool {
        let lo = Vec2::new(-self.half.x - radius, -self.half.y - radius);
        let hi = Vec2::new(self.half.x + radius, self.half.y + radius);
        segment_intersects_rect(self.local(a), self.local(b), lo, hi)
    }
}

#[derive(Clone, Copy)]
struct Planar {
    center: Vec2,
    axis: Vec2,
    perp: Vec2,
    half: Vec2,
}

#[derive(Clone)]
pub(super) struct PartInfo {
    pub(super) id: InstanceId,
    pub(super) lo: Vec3,
    pub(super) hi: Vec3,
    pub(super) axis_aligned: bool,
    pub(super) oriented: Option<Oriented>,
    pub(super) snapshot: SnapshotPart,
}

impl PartInfo {
    fn upright_block(&self) -> bool {
        self.axis_aligned || self.oriented.is_some()
    }

    fn planar(&self) -> Planar {
        if let Some(oriented) = self.oriented {
            Planar {
                center: oriented.center,
                axis: oriented.axis,
                perp: oriented.perp(),
                half: oriented.half,
            }
        } else {
            Planar {
                center: Vec2::new((self.lo.x + self.hi.x) * 0.5, (self.lo.z + self.hi.z) * 0.5),
                axis: Vec2::X,
                perp: Vec2::Y,
                half: Vec2::new((self.hi.x - self.lo.x) * 0.5, (self.hi.z - self.lo.z) * 0.5),
            }
        }
    }

    fn support(&self, normal: Vec2) -> f32 {
        if let Some(oriented) = self.oriented {
            oriented.center.dot(normal)
                + oriented.half.x * oriented.axis.dot(normal).abs()
                + oriented.half.y * oriented.perp().dot(normal).abs()
        } else {
            let x = if normal.x >= 0.0 {
                self.hi.x
            } else {
                self.lo.x
            };
            let z = if normal.y >= 0.0 {
                self.hi.z
            } else {
                self.lo.z
            };
            normal.x * x + normal.y * z
        }
    }

    fn contains_xz(&self, p: Vec2, tolerance: f32) -> bool {
        if let Some(oriented) = self.oriented {
            oriented.contains_within(p, tolerance)
        } else {
            p.x >= self.lo.x - tolerance
                && p.x <= self.hi.x + tolerance
                && p.y >= self.lo.z - tolerance
                && p.y <= self.hi.z + tolerance
        }
    }

    fn expanded_intersects(&self, a: Vec2, b: Vec2, radius: f32) -> bool {
        if let Some(oriented) = self.oriented {
            oriented.expanded_intersects(a, b, radius)
        } else {
            let pad = Vec2::splat(radius);
            segment_intersects_rect(a, b, self.lo.xz() - pad, self.hi.xz() + pad)
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Face {
    XMin,
    XMax,
    ZMin,
    ZMax,
    LocalXMin,
    LocalXMax,
    LocalZMin,
    LocalZMax,
}

struct Candidate {
    hit: PartInfo,
    normal: Vec2,
    plane: f32,
    point: Vec2,
    anchor: Vec2,
    members: Vec<InstanceId>,
}

pub(super) struct Endpoint {
    pub(super) point: Vec2,
    pub(super) projected: bool,
    pub(super) anchor: Vec2,
}

pub(super) struct Plan {
    pub(super) start: Endpoint,
    pub(super) finish: Endpoint,
    pub(super) top: Option<f32>,
    pub(super) raised: Option<Raised>,
    pub(super) obstacle: Option<super::obstacles::ObstacleRoute>,
}

pub(super) struct Side {
    pub(super) point: Vec2,
    pub(super) anchor: Vec2,
}

pub(super) struct Raised {
    pub(super) start_on_top: bool,
    pub(super) top: f32,
    pub(super) lo: Vec3,
    pub(super) hi: Vec3,
    pub(super) id: InstanceId,
    pub(super) point: Vec2,
    pub(super) side: Option<Side>,
}

fn axis_aligned(v: Vec3) -> bool {
    let a = v.abs();
    (a.x >= 1.0 - EPS && a.y <= EPS && a.z <= EPS)
        || (a.x <= EPS && a.y >= 1.0 - EPS && a.z <= EPS)
        || (a.x <= EPS && a.y <= EPS && a.z >= 1.0 - EPS)
}

fn supported_part(part: &SnapshotPart) -> bool {
    if !part.is_part() || part.shape() != PartShape::Block {
        return false;
    }
    let cf = part.cframe();
    cf.position.is_finite()
        && cf.rotation.is_finite()
        && axis_aligned(cf.rotation.x_axis)
        && axis_aligned(cf.rotation.y_axis)
        && axis_aligned(cf.rotation.z_axis)
}

fn oriented_footprint(part: &SnapshotPart) -> Option<Oriented> {
    if !part.is_part() || part.shape() != PartShape::Block {
        return None;
    }
    let cf = part.cframe();
    if !cf.position.is_finite() || !cf.rotation.is_finite() {
        return None;
    }
    if cf.rotation.y_axis.xz().length_squared() > TILT_EPS {
        return None;
    }
    let raw_axis = cf.rotation.x_axis.xz();
    if raw_axis.length_squared() <= TILT_EPS {
        return None;
    }
    let axis = raw_axis.normalize();
    if !axis.is_finite() {
        return None;
    }
    let size = part.raw_size()?;
    if !size.is_finite() || size.x <= 0.0 || size.y <= 0.0 || size.z <= 0.0 {
        return None;
    }
    let half = Vec2::new(size.x * 0.5, size.z * 0.5);
    if !half.is_finite() || half.x <= 0.0 || half.y <= 0.0 {
        return None;
    }
    Some(Oriented {
        axis,
        center: cf.position.xz(),
        half,
    })
}

pub(super) fn query_blocking(
    world: &NavSnapshot,
    min_xz: Vec2,
    max_xz: Vec2,
    ground: f32,
    agent: &Agent,
) -> Option<Vec<PartInfo>> {
    let (min_xz, max_xz) = (min_xz.min(max_xz), min_xz.max(max_xz));
    let y_lo = ground - 1.0;
    let y_hi = ground + agent.height + 1.0;
    let size = Vec3::new(max_xz.x - min_xz.x, y_hi - y_lo, max_xz.y - min_xz.y);
    if !size.is_finite() || size.min_element() <= 0.0 {
        return None;
    }
    let center = Vec3::new(
        (min_xz.x + max_xz.x) * 0.5,
        (y_lo + y_hi) * 0.5,
        (min_xz.y + max_xz.y) * 0.5,
    );
    if !center.is_finite() {
        return None;
    }
    let parts = world.parts_in_bounds(
        center - size * 0.5,
        center + size * 0.5,
        MAX_QUERY_PARTS + 1,
    );
    if parts.len() > MAX_QUERY_PARTS {
        return None;
    }
    let mut out = Vec::new();
    for part in parts {
        let Some((lo, hi)) = part.boxed() else {
            continue;
        };
        let cost = world.part_rate(part.id, agent);
        if (hi.y - ground).abs() <= STEP {
            if cost.is_finite() {
                continue;
            }
        } else if hi.y <= ground + STEP || lo.y >= ground + agent.height {
            continue;
        }
        let axis_aligned = supported_part(part);
        let oriented = if axis_aligned {
            None
        } else {
            oriented_footprint(part)
        };
        out.push(PartInfo {
            id: part.id,
            lo,
            hi,
            axis_aligned,
            oriented,
            snapshot: *part,
        });
    }
    out.sort_unstable_by_key(|a| a.id);
    Some(out)
}

fn rects_overlap(a: &PartInfo, b: &PartInfo) -> bool {
    a.lo.x + EPS < b.hi.x && b.lo.x + EPS < a.hi.x && a.lo.z + EPS < b.hi.z && b.lo.z + EPS < a.hi.z
}

pub(super) fn solid_footprints_overlap(a: &PartInfo, b: &PartInfo) -> bool {
    if !(a.lo.y + EPS < b.hi.y && b.lo.y + EPS < a.hi.y) {
        return false;
    }
    let (pa, pb) = (a.planar(), b.planar());
    let delta = pa.center - pb.center;
    for axis in [pa.axis, pa.perp, pb.axis, pb.perp] {
        let ra = pa.half.x * axis.dot(pa.axis).abs() + pa.half.y * axis.dot(pa.perp).abs();
        let rb = pb.half.x * axis.dot(pb.axis).abs() + pb.half.y * axis.dot(pb.perp).abs();
        if delta.dot(axis).abs() >= ra + rb - EPS {
            return false;
        }
    }
    true
}

fn union_component_snapshot(
    world: &NavSnapshot,
    base: &PartInfo,
    ground: f32,
    agent: &Agent,
) -> Option<Vec<PartInfo>> {
    let mut members = vec![base.clone()];
    let mut pending = VecDeque::from([base.clone()]);
    let pad = Vec2::splat(STEP);
    while let Some(current) = pending.pop_front() {
        let parts = query_blocking(
            world,
            current.lo.xz() - pad,
            current.hi.xz() + pad,
            ground,
            agent,
        )?;
        for part in parts {
            if members.iter().any(|member| member.id == part.id) {
                continue;
            }
            if !part.upright_block() {
                if solid_footprints_overlap(&current, &part) {
                    return None;
                }
                continue;
            }
            if !solid_footprints_overlap(&current, &part) {
                continue;
            }
            if members.len() >= MAX_UNION_MEMBERS {
                return None;
            }
            members.push(part.clone());
            pending.push_back(part);
        }
    }
    Some(members)
}

fn locate_snapshot(
    world: &NavSnapshot,
    point: Vec3,
    ground: f32,
    agent: &Agent,
) -> Result<Option<PartInfo>, ()> {
    let pad = agent.radius.max(1.0) + STEP;
    let xz = Vec2::new(point.x, point.z);
    let Some(parts) = query_blocking(
        world,
        xz - Vec2::splat(pad),
        xz + Vec2::splat(pad),
        ground,
        agent,
    ) else {
        return Err(());
    };
    let mut found = Vec::new();
    for part in parts {
        let inside_aabb = point.x > part.lo.x + EPS
            && point.x < part.hi.x - EPS
            && point.z > part.lo.z + EPS
            && point.z < part.hi.z - EPS;
        let inside_xz = if let Some(oriented) = part.oriented {
            oriented.contains_strict(xz)
        } else if part.axis_aligned {
            inside_aabb
        } else {
            if !inside_aabb {
                continue;
            }
            if part.snapshot.upright_contains_point(xz) == Some(false) {
                continue;
            }
            return Err(());
        };
        let inside_y = point.y > part.lo.y + EPS && point.y < part.hi.y - EPS;
        if !inside_xz || !inside_y {
            continue;
        }
        found.push(part);
    }
    Ok(found.into_iter().next())
}

fn protrudes_face(part: &PartInfo, normal: Vec2, plane: f32) -> bool {
    part.support(normal) > plane + EPS
}

struct FaceSpec {
    face: Face,
    normal: Vec2,
    plane: f32,
    distance: f32,
    point: Vec2,
    anchor: Vec2,
    owner: InstanceId,
}

fn append_member_faces(member: &PartInfo, p: Vec2, reach: f32, out: &mut Vec<FaceSpec>) {
    if let Some(oriented) = member.oriented {
        let q = oriented.local(p);
        let perp = oriented.perp();
        let half = oriented.half;
        let mut add = |face: Face, normal: Vec2, local: Vec2, tangent_ok: bool| {
            if !tangent_ok {
                return;
            }
            let projected = oriented.world(local);
            let plane = normal.dot(projected);
            let distance = plane - normal.dot(p);
            if !distance.is_finite() || distance <= EPS {
                return;
            }
            let anchor = projected + normal * reach;
            if !projected.is_finite() || !anchor.is_finite() || !plane.is_finite() {
                return;
            }
            out.push(FaceSpec {
                face,
                normal,
                plane,
                distance,
                point: projected,
                anchor,
                owner: member.id,
            });
        };
        add(
            Face::LocalXMin,
            -oriented.axis,
            Vec2::new(-half.x, q.y),
            q.y >= -half.y - EPS && q.y <= half.y + EPS,
        );
        add(
            Face::LocalXMax,
            oriented.axis,
            Vec2::new(half.x, q.y),
            q.y >= -half.y - EPS && q.y <= half.y + EPS,
        );
        add(
            Face::LocalZMin,
            -perp,
            Vec2::new(q.x, -half.y),
            q.x >= -half.x - EPS && q.x <= half.x + EPS,
        );
        add(
            Face::LocalZMax,
            perp,
            Vec2::new(q.x, half.y),
            q.x >= -half.x - EPS && q.x <= half.x + EPS,
        );
        return;
    }
    let lo = member.lo.xz();
    let hi = member.hi.xz();
    let mut add = |face: Face, normal: Vec2, projected: Vec2, tangent_ok: bool| {
        if !tangent_ok {
            return;
        }
        let plane = normal.dot(projected);
        let distance = plane - normal.dot(p);
        if !distance.is_finite() || distance <= EPS {
            return;
        }
        let anchor = projected + normal * reach;
        if !projected.is_finite() || !anchor.is_finite() || !plane.is_finite() {
            return;
        }
        out.push(FaceSpec {
            face,
            normal,
            plane,
            distance,
            point: projected,
            anchor,
            owner: member.id,
        });
    };
    let z_span = p.y >= lo.y - EPS && p.y <= hi.y + EPS;
    let x_span = p.x >= lo.x - EPS && p.x <= hi.x + EPS;
    add(
        Face::XMin,
        Vec2::new(-1.0, 0.0),
        Vec2::new(lo.x, p.y),
        z_span,
    );
    add(
        Face::XMax,
        Vec2::new(1.0, 0.0),
        Vec2::new(hi.x, p.y),
        z_span,
    );
    add(
        Face::ZMin,
        Vec2::new(0.0, -1.0),
        Vec2::new(p.x, lo.y),
        x_span,
    );
    add(
        Face::ZMax,
        Vec2::new(0.0, 1.0),
        Vec2::new(p.x, hi.y),
        x_span,
    );
}

fn support_center_snapshot(
    world: &NavSnapshot,
    point: Vec2,
    ground: f32,
    agent: &Agent,
) -> Option<Vec2> {
    let pad = Vec2::splat(STEP);
    let min_xz = point - pad;
    let max_xz = point + pad;
    let y_lo = ground - STEP;
    let y_hi = ground + STEP;
    let size = Vec3::new(max_xz.x - min_xz.x, y_hi - y_lo, max_xz.y - min_xz.y);
    if !size.is_finite() || size.min_element() <= 0.0 {
        return None;
    }
    let center = Vec3::new(
        (min_xz.x + max_xz.x) * 0.5,
        (y_lo + y_hi) * 0.5,
        (min_xz.y + max_xz.y) * 0.5,
    );
    if !center.is_finite() {
        return None;
    }
    let parts = world.parts_in_bounds(
        center - size * 0.5,
        center + size * 0.5,
        MAX_QUERY_PARTS + 1,
    );
    if parts.len() > MAX_QUERY_PARTS {
        return None;
    }
    let mut lo = Vec2::splat(f32::INFINITY);
    let mut hi = Vec2::splat(f32::NEG_INFINITY);
    let mut found = false;
    for part in parts {
        let Some((part_lo, part_hi)) = part.boxed() else {
            continue;
        };
        if (part_hi.y - ground).abs() > EPS {
            continue;
        }
        let cost = world.part_rate(part.id, agent);
        if !cost.is_finite() {
            continue;
        }
        let (extent_lo, extent_hi) = if let Some(oriented) = oriented_footprint(part) {
            if !oriented.contains_within(point, EPS) {
                continue;
            }
            let reach =
                oriented.axis.abs() * oriented.half.x + oriented.perp().abs() * oriented.half.y;
            (oriented.center - reach, oriented.center + reach)
        } else if supported_part(part) {
            if point.x < part_lo.x - EPS
                || point.x > part_hi.x + EPS
                || point.y < part_lo.z - EPS
                || point.y > part_hi.z + EPS
            {
                continue;
            }
            (
                Vec2::new(part_lo.x, part_lo.z),
                Vec2::new(part_hi.x, part_hi.z),
            )
        } else {
            continue;
        };
        lo = lo.min(extent_lo);
        hi = hi.max(extent_hi);
        found = true;
    }
    if found { Some((lo + hi) * 0.5) } else { None }
}

struct TieContext {
    union: bool,
    reference: bool,
    offset_x: f32,
    x_min: bool,
    x_max: bool,
    z_min: bool,
    z_max: bool,
}

fn axis_face_rank(face: Face, context: &TieContext) -> u8 {
    if !context.reference {
        return match face {
            Face::XMin => {
                if context.union {
                    3
                } else {
                    2
                }
            }
            Face::XMax => {
                if context.union {
                    2
                } else {
                    3
                }
            }
            Face::ZMin => {
                if context.union {
                    1
                } else {
                    0
                }
            }
            Face::ZMax => {
                if context.union {
                    0
                } else {
                    1
                }
            }
            _ => 4,
        };
    }
    let four_way = context.x_min && context.x_max && context.z_min && context.z_max;
    if four_way && !context.union && context.offset_x.abs() <= EPS {
        return match face {
            Face::XMin => 0,
            Face::XMax => 1,
            Face::ZMin => 2,
            Face::ZMax => 3,
            _ => 4,
        };
    }
    if !context.z_min && !context.z_max {
        return match face {
            Face::XMin => {
                if context.union {
                    1
                } else {
                    0
                }
            }
            Face::XMax => {
                if context.union {
                    0
                } else {
                    1
                }
            }
            _ => 2,
        };
    }
    let prefer_z_min = context.offset_x < -EPS;
    let z_min_rank = if context.z_min && context.z_max && !prefer_z_min {
        1
    } else {
        0
    };
    let z_max_rank = if context.z_min && context.z_max && prefer_z_min {
        1
    } else {
        0
    };
    let (x_min_rank, x_max_rank) = if context.union { (3, 2) } else { (2, 3) };
    match face {
        Face::XMin => x_min_rank,
        Face::XMax => x_max_rank,
        Face::ZMin => z_min_rank,
        Face::ZMax => z_max_rank,
        _ => 4,
    }
}

fn face_rank(face: Face, context: &TieContext) -> u8 {
    match face {
        Face::LocalXMin => 8,
        Face::LocalXMax => 9,
        Face::LocalZMin => 10,
        Face::LocalZMax => 11,
        _ => axis_face_rank(face, context),
    }
}

fn face_tie(face: Face) -> u8 {
    match face {
        Face::XMin => 0,
        Face::XMax => 1,
        Face::ZMin => 2,
        Face::ZMax => 3,
        Face::LocalXMin => 4,
        Face::LocalXMax => 5,
        Face::LocalZMin => 6,
        Face::LocalZMax => 7,
    }
}

fn exposure_for(
    world: &NavSnapshot,
    candidate: &Candidate,
    ground: f32,
    agent: &Agent,
) -> Option<bool> {
    let point = candidate.point;
    let parts = query_blocking(
        world,
        point - Vec2::splat(STEP),
        point + Vec2::splat(STEP),
        ground,
        agent,
    )?;
    for part in parts {
        if candidate.members.contains(&part.id)
            && !protrudes_face(&part, candidate.normal, candidate.plane)
        {
            continue;
        }
        if part.contains_xz(point, EPS) {
            return Some(false);
        }
    }
    Some(true)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Clearance {
    Clear,
    Other,
    Member,
    Failed,
}

fn clearance_of(
    world: &NavSnapshot,
    a: Vec2,
    b: Vec2,
    own: &Candidate,
    ground: f32,
    agent: &Agent,
) -> Clearance {
    let reach = agent.radius + CLEAR_MARGIN + 1.0;
    let min = a.min(b) - Vec2::splat(reach);
    let max = a.max(b) + Vec2::splat(reach);
    if !min.is_finite() || !max.is_finite() {
        return Clearance::Failed;
    }
    let Some(parts) = query_blocking(world, min, max, ground, agent) else {
        return Clearance::Failed;
    };
    let mut other = false;
    for part in parts {
        if own.members.contains(&part.id) && !protrudes_face(&part, own.normal, own.plane) {
            continue;
        }
        if part.expanded_intersects(a, b, agent.radius) {
            if own.members.contains(&part.id) {
                return Clearance::Member;
            }
            other = true;
        }
    }
    if other {
        Clearance::Other
    } else {
        Clearance::Clear
    }
}

fn candidate_for_snapshot(
    world: &NavSnapshot,
    point: Vec3,
    hit: &PartInfo,
    ground: f32,
    agent: &Agent,
) -> Option<Candidate> {
    let members = union_component_snapshot(world, hit, ground, agent)?;
    let reach = agent.radius + CLEAR_MARGIN;
    if !reach.is_finite() || reach <= 0.0 {
        return None;
    }
    let p = point.xz();
    let reference = support_center_snapshot(world, p, ground, agent);
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    for member in &members {
        min_x = min_x.min(member.lo.x);
        max_x = max_x.max(member.hi.x);
    }
    let offset_x = match reference {
        Some(center) if min_x.is_finite() && max_x.is_finite() => (min_x + max_x) * 0.5 - center.x,
        _ => 0.0,
    };
    let mut faces = Vec::new();
    for member in &members {
        append_member_faces(member, p, reach, &mut faces);
    }
    let member_ids: Vec<InstanceId> = members.iter().map(|member| member.id).collect();
    let union = members.len() > 1;
    while !faces.is_empty() {
        let mut minimum = f32::INFINITY;
        for face in &faces {
            minimum = minimum.min(face.distance);
        }
        if !minimum.is_finite() {
            return None;
        }
        let mut context = TieContext {
            union,
            reference: reference.is_some(),
            offset_x,
            x_min: false,
            x_max: false,
            z_min: false,
            z_max: false,
        };
        for face in &faces {
            if face.distance > minimum + EPS {
                continue;
            }
            match face.face {
                Face::XMin => context.x_min = true,
                Face::XMax => context.x_max = true,
                Face::ZMin => context.z_min = true,
                Face::ZMax => context.z_max = true,
                _ => {}
            }
        }
        let mut best: Option<usize> = None;
        for (index, face) in faces.iter().enumerate() {
            if face.distance > minimum + EPS {
                continue;
            }
            let better = match best {
                None => true,
                Some(current) => {
                    let other = &faces[current];
                    let key = (
                        face_rank(face.face, &context),
                        face.owner,
                        face_tie(face.face),
                    );
                    let current_key = (
                        face_rank(other.face, &context),
                        other.owner,
                        face_tie(other.face),
                    );
                    key < current_key
                }
            };
            if better {
                best = Some(index);
            }
        }
        let spec = faces.swap_remove(best?);
        let candidate = Candidate {
            hit: hit.clone(),
            normal: spec.normal,
            plane: spec.plane,
            point: spec.point,
            anchor: spec.anchor,
            members: member_ids.clone(),
        };
        match exposure_for(world, &candidate, ground, agent) {
            None => return None,
            Some(false) => continue,
            Some(true) => {}
        }
        for member in &members {
            if member.expanded_intersects(candidate.anchor, candidate.anchor, agent.radius) {
                return None;
            }
        }
        match clearance_of(
            world,
            candidate.point,
            candidate.anchor,
            &candidate,
            ground,
            agent,
        ) {
            Clearance::Clear => return Some(candidate),
            Clearance::Other => continue,
            Clearance::Member | Clearance::Failed => return None,
        }
    }
    None
}

fn face_exposed(world: &NavSnapshot, candidate: &Candidate, ground: f32, agent: &Agent) -> bool {
    exposure_for(world, candidate, ground, agent).unwrap_or(false)
}

fn segment_intersects_rect(a: Vec2, b: Vec2, lo: Vec2, hi: Vec2) -> bool {
    let mut enter = 0.0f32;
    let mut exit = 1.0f32;
    for axis in 0..2 {
        let d = b[axis] - a[axis];
        if d.abs() <= 1e-7 {
            if a[axis] < lo[axis] || a[axis] > hi[axis] {
                return false;
            }
        } else {
            let t0 = (lo[axis] - a[axis]) / d;
            let t1 = (hi[axis] - a[axis]) / d;
            enter = enter.max(t0.min(t1));
            exit = exit.min(t0.max(t1));
        }
    }
    enter <= exit
}

fn clear_of_others(
    world: &NavSnapshot,
    a: Vec2,
    b: Vec2,
    own: &Candidate,
    ground: f32,
    agent: &Agent,
) -> bool {
    clearance_of(world, a, b, own, ground, agent) == Clearance::Clear
}

pub(super) fn plan_snapshot(
    world: &NavSnapshot,
    start: Vec3,
    finish: Vec3,
    ground: f32,
    agent: &Agent,
) -> Option<Plan> {
    if !agent.radius.is_finite() || agent.radius <= 0.0 {
        return None;
    }
    let start_hit = locate_snapshot(world, start, ground, agent).ok()?;
    let finish_hit = locate_snapshot(world, finish, ground, agent).ok()?;
    let start_candidate = match &start_hit {
        Some(hit) => candidate_for_snapshot(world, start, hit, ground, agent),
        None => None,
    };
    let finish_candidate = match &finish_hit {
        Some(hit) => candidate_for_snapshot(world, finish, hit, ground, agent),
        None => None,
    };
    let projects_above = |candidate: &Candidate, point: Vec3| {
        let depth = candidate.point.distance(point.xz());
        nearer_top(candidate.hit.hi.y, ground, point.y, depth)
    };
    let above_start = start_candidate
        .as_ref()
        .is_some_and(|c| projects_above(c, start));
    let above_finish = finish_candidate
        .as_ref()
        .is_some_and(|c| projects_above(c, finish));
    if above_start || above_finish {
        if above_start && above_finish {
            let (first, last) = (start_candidate?, finish_candidate?);
            let top = first.hit.hi.y;
            if first.hit.id != last.hit.id || top - ground >= 65.0 || first.hit.lo.y > ground + EPS
            {
                return None;
            }
            for point in [start, finish] {
                if (point.xz() - first.hit.lo.xz()).min_element() < agent.radius
                    || (first.hit.hi.xz() - point.xz()).min_element() < agent.radius
                {
                    return None;
                }
            }
            let endpoint = |p: Vec3| Endpoint {
                point: p.xz(),
                anchor: p.xz(),
                projected: false,
            };
            return Some(Plan {
                start: endpoint(start),
                finish: endpoint(finish),
                top: Some(top),
                raised: None,
                obstacle: None,
            });
        }
        let (candidate, point, start_on_top, other) = if above_start {
            (
                start_candidate.as_ref()?,
                start,
                true,
                finish_candidate.as_ref(),
            )
        } else {
            (
                finish_candidate.as_ref()?,
                finish,
                false,
                start_candidate.as_ref(),
            )
        };
        let side = match other {
            Some(other) if other.hit.id == candidate.hit.id => {
                if !clear_of_others(world, other.point, other.anchor, other, ground, agent) {
                    return None;
                }
                Some(Side {
                    point: other.point,
                    anchor: other.anchor,
                })
            }
            Some(_) => return None,
            None => None,
        };
        let top = candidate.hit.hi.y;
        if !top.is_finite()
            || top <= ground
            || top - ground >= 65.0
            || candidate.hit.lo.y > ground + EPS
        {
            return None;
        }
        let endpoint = |p: Vec2| Endpoint {
            point: p,
            anchor: p,
            projected: false,
        };
        return Some(Plan {
            start: endpoint(Vec2::new(start.x, start.z)),
            finish: endpoint(Vec2::new(finish.x, finish.z)),
            top: None,
            raised: Some(Raised {
                start_on_top,
                top,
                lo: candidate.hit.lo,
                hi: candidate.hit.hi,
                id: candidate.hit.id,
                point: point.xz(),
                side,
            }),
            obstacle: None,
        });
    }
    if let (Some(start_part), Some(finish_part)) = (&start_hit, &finish_hit) {
        match super::obstacles::route(world, start, finish, ground, agent, start_part, finish_part)
        {
            super::obstacles::Outcome::Route(route) => {
                let first = *route.points.first()?;
                let last = *route.points.last()?;
                return Some(Plan {
                    start: Endpoint {
                        point: first,
                        projected: true,
                        anchor: first,
                    },
                    finish: Endpoint {
                        point: last,
                        projected: true,
                        anchor: last,
                    },
                    top: None,
                    raised: None,
                    obstacle: Some(route),
                });
            }
            super::obstacles::Outcome::NoPath => return None,
            super::obstacles::Outcome::Fallback => {}
        }
    }
    if (start_hit.is_some() && start_candidate.is_none())
        || (finish_hit.is_some() && finish_candidate.is_none())
    {
        return None;
    }
    if let (Some(first), Some(second)) = (&start_candidate, &finish_candidate) {
        if first.point.distance(second.point) <= EPS {
            return None;
        }
        if first.hit.id != second.hit.id
            && rects_overlap(&first.hit, &second.hit)
            && (!face_exposed(world, first, ground, agent)
                || !face_exposed(world, second, ground, agent))
        {
            return None;
        }
    }
    if let Some(first) = &start_candidate
        && !clear_of_others(world, first.point, first.anchor, first, ground, agent)
    {
        return None;
    }
    if let Some(second) = &finish_candidate
        && !clear_of_others(world, second.point, second.anchor, second, ground, agent)
    {
        return None;
    }
    let start_point = Vec2::new(start.x, start.z);
    let finish_point = Vec2::new(finish.x, finish.z);
    let start_endpoint = match start_candidate {
        Some(candidate) => Endpoint {
            point: candidate.point,
            projected: true,
            anchor: candidate.anchor,
        },
        None => Endpoint {
            point: start_point,
            projected: false,
            anchor: start_point,
        },
    };
    let finish_endpoint = match finish_candidate {
        Some(candidate) => Endpoint {
            point: candidate.point,
            projected: true,
            anchor: candidate.anchor,
        },
        None => Endpoint {
            point: finish_point,
            projected: false,
            anchor: finish_point,
        },
    };
    Some(Plan {
        start: start_endpoint,
        finish: finish_endpoint,
        top: None,
        raised: None,
        obstacle: None,
    })
}

#[cfg(test)]
fn locate(
    dom: &Dom,
    _physics: &mut Physics,
    point: Vec3,
    ground: f32,
    agent: &Agent,
) -> Result<Option<PartInfo>, ()> {
    let world = NavSnapshot::capture(dom);
    locate_snapshot(&world, point, ground, agent)
}

#[cfg(test)]
fn candidate_for(
    dom: &Dom,
    _physics: &mut Physics,
    point: Vec3,
    hit: &PartInfo,
    ground: f32,
    agent: &Agent,
) -> Option<Candidate> {
    let world = NavSnapshot::capture(dom);
    candidate_for_snapshot(&world, point, hit, ground, agent)
}

#[cfg(test)]
fn union_component(
    dom: &Dom,
    _physics: &mut Physics,
    base: &PartInfo,
    ground: f32,
    agent: &Agent,
) -> Option<Vec<PartInfo>> {
    let world = NavSnapshot::capture(dom);
    union_component_snapshot(&world, base, ground, agent)
}

#[cfg(test)]
fn support_center(
    dom: &Dom,
    _physics: &mut Physics,
    point: Vec2,
    ground: f32,
    agent: &Agent,
) -> Option<Vec2> {
    let world = NavSnapshot::capture(dom);
    support_center_snapshot(&world, point, ground, agent)
}

#[cfg(test)]
fn plan(
    dom: &Dom,
    _physics: &mut Physics,
    start: Vec3,
    finish: Vec3,
    ground: f32,
    agent: &Agent,
) -> Option<Plan> {
    let world = NavSnapshot::capture(dom);
    plan_snapshot(&world, start, finish, ground, agent)
}

fn nearer_top(top: f32, ground: f32, query: f32, depth: f32) -> bool {
    top.ceil() - query - TOP_BIAS < depth.hypot(query - ground.ceil())
}

#[test]
fn endpoint_switches_at_measured_distance_boundaries() {
    for (rise, side, above) in [
        (8., 0.75, 0.76),
        (9., 1.50, 1.51),
        (10., 2.08, 2.09),
        (11., 2.62, 2.63),
    ] {
        let floor = 2000.25;
        assert!(!nearer_top(floor + rise, floor, floor + side, 1.0));
        assert!(nearer_top(floor + rise, floor, floor + above, 1.0));
    }
}

#[cfg(test)]
mod union_tests {
    use super::*;
    use crate::api::methods::navigation::Agent;
    use glam::Vec3;
    use rook_dom::{Dom, InstanceId};
    use rook_physics::Physics;
    use rook_types::{CFrame, Value, Vector3};

    fn block(dom: &mut Dom, center: Vec3, size: Vec3) -> InstanceId {
        let workspace = dom.get_service("Workspace").unwrap();
        let id = dom.create_by_name("Part").unwrap();
        dom.set_property_by_name(id, "CFrame", Value::CFrame(CFrame::from_position(center)))
            .unwrap();
        dom.set_property_by_name(id, "Size", Value::Vector3(Vector3(size)))
            .unwrap();
        dom.set_property_by_name(id, "Anchored", Value::Bool(true))
            .unwrap();
        dom.set_parent(id, Some(workspace)).unwrap();
        id
    }

    fn base_info(dom: &Dom, id: InstanceId) -> PartInfo {
        let world = NavSnapshot::capture(dom);
        let snapshot = *world.part(id).unwrap();
        let (lo, hi) = snapshot.boxed().unwrap();
        let axis_aligned = supported_part(&snapshot);
        let oriented = if axis_aligned {
            None
        } else {
            oriented_footprint(&snapshot)
        };
        PartInfo {
            id,
            lo,
            hi,
            axis_aligned,
            oriented,
            snapshot,
        }
    }

    fn agent(radius: f32) -> Agent {
        Agent {
            radius,
            radius_explicit: true,
            ..Agent::default()
        }
    }

    #[test]
    fn overlapping_blocks_keep_union_projection_and_membership() {
        let mut dom = Dom::new();
        let first = block(
            &mut dom,
            Vec3::new(2.0, 20.0, 2.0),
            Vec3::new(4.0, 40.0, 4.0),
        );
        let second = block(
            &mut dom,
            Vec3::new(4.0, 20.0, 2.0),
            Vec3::new(4.0, 40.0, 4.0),
        );
        let agent = agent(2.0);
        let mut physics = Physics::new();
        let start = Vec3::new(1.0, 1.0, 2.0);
        let hit = locate(&dom, &mut physics, start, 0.0, &agent)
            .unwrap()
            .unwrap();
        let candidate = candidate_for(&dom, &mut physics, start, &hit, 0.0, &agent).unwrap();
        assert_eq!(candidate.members.len(), 2);
        assert!(candidate.members.contains(&first));
        assert!(candidate.members.contains(&second));
        assert_eq!(candidate.normal, Vec2::new(-1.0, 0.0));
        assert_eq!(candidate.point, Vec2::new(0.0, 2.0));
        assert!(
            candidate
                .anchor
                .distance(Vec2::new(-(2.0 + CLEAR_MARGIN), 2.0))
                <= EPS
        );
        let plan = plan(
            &dom,
            &mut physics,
            start,
            Vec3::new(20.0, 1.0, 20.0),
            0.0,
            &agent,
        )
        .unwrap();
        assert!(plan.start.projected);
        assert_eq!(plan.start.point, Vec2::new(0.0, 2.0));
        assert!(
            plan.start
                .anchor
                .distance(Vec2::new(-(2.0 + CLEAR_MARGIN), 2.0))
                <= EPS
        );
        let again = candidate_for(&dom, &mut physics, start, &hit, 0.0, &agent).unwrap();
        assert_eq!(again.members, candidate.members);
        assert_eq!(again.point, candidate.point);
        assert_eq!(again.anchor, candidate.anchor);
    }

    #[test]
    fn concave_union_denies_anchor_inside_another_branch() {
        let mut dom = Dom::new();
        block(
            &mut dom,
            Vec3::new(-3.0, 20.0, 1.0),
            Vec3::new(4.0, 40.0, 10.0),
        );
        block(
            &mut dom,
            Vec3::new(3.0, 20.0, 1.0),
            Vec3::new(4.0, 40.0, 10.0),
        );
        block(
            &mut dom,
            Vec3::new(0.0, 20.0, -4.0),
            Vec3::new(10.0, 40.0, 6.0),
        );
        let agent = agent(2.0);
        let mut physics = Physics::new();
        let start = Vec3::new(-2.0, 1.0, 2.0);
        let hit = locate(&dom, &mut physics, start, 0.0, &agent)
            .unwrap()
            .unwrap();
        let members = union_component(&dom, &mut physics, &hit, 0.0, &agent).unwrap();
        assert_eq!(members.len(), 3);
        assert!(candidate_for(&dom, &mut physics, start, &hit, 0.0, &agent).is_none());
        assert!(
            plan(
                &dom,
                &mut physics,
                start,
                Vec3::new(0.0, 1.0, 20.0),
                0.0,
                &agent,
            )
            .is_none()
        );
    }

    #[test]
    fn concave_union_keeps_clear_open_face_projection() {
        let mut dom = Dom::new();
        block(
            &mut dom,
            Vec3::new(-3.0, 20.0, 1.0),
            Vec3::new(4.0, 40.0, 10.0),
        );
        block(
            &mut dom,
            Vec3::new(7.0, 20.0, 1.0),
            Vec3::new(4.0, 40.0, 10.0),
        );
        block(
            &mut dom,
            Vec3::new(2.0, 20.0, -4.0),
            Vec3::new(14.0, 40.0, 6.0),
        );
        let agent = agent(2.0);
        let mut physics = Physics::new();
        let start = Vec3::new(-2.0, 1.0, 2.0);
        let hit = locate(&dom, &mut physics, start, 0.0, &agent)
            .unwrap()
            .unwrap();
        let members = union_component(&dom, &mut physics, &hit, 0.0, &agent).unwrap();
        assert_eq!(members.len(), 3);
        let candidate = candidate_for(&dom, &mut physics, start, &hit, 0.0, &agent).unwrap();
        assert_eq!(candidate.normal, Vec2::new(1.0, 0.0));
        assert_eq!(candidate.point, Vec2::new(-1.0, 2.0));
        assert!(
            candidate
                .anchor
                .distance(Vec2::new(1.0 + CLEAR_MARGIN, 2.0))
                <= EPS
        );
        let plan = plan(
            &dom,
            &mut physics,
            start,
            Vec3::new(0.0, 1.0, 20.0),
            0.0,
            &agent,
        )
        .unwrap();
        assert!(plan.start.projected);
        assert_eq!(plan.start.point, Vec2::new(-1.0, 2.0));
        assert!(
            plan.start
                .anchor
                .distance(Vec2::new(1.0 + CLEAR_MARGIN, 2.0))
                <= EPS
        );
    }

    #[test]
    fn union_traversal_bounds_chains_and_query_scans() {
        let agent = agent(2.0);
        let mut dom = Dom::new();
        let mut first = None;
        for i in 0..MAX_UNION_MEMBERS {
            let id = block(
                &mut dom,
                Vec3::new(i as f32 * 1.5, 1.0, 0.0),
                Vec3::new(2.0, 2.0, 2.0),
            );
            if first.is_none() {
                first = Some(id);
            }
        }
        let mut physics = Physics::new();
        let base = base_info(&dom, first.unwrap());
        let members = union_component(&dom, &mut physics, &base, 0.0, &agent).unwrap();
        assert_eq!(members.len(), MAX_UNION_MEMBERS);
        block(
            &mut dom,
            Vec3::new(MAX_UNION_MEMBERS as f32 * 1.5, 1.0, 0.0),
            Vec3::new(2.0, 2.0, 2.0),
        );
        let base = base_info(&dom, first.unwrap());
        assert!(union_component(&dom, &mut physics, &base, 0.0, &agent).is_none());

        let mut crowded = Dom::new();
        let first = block(
            &mut crowded,
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(2.0, 2.0, 2.0),
        );
        for _ in 0..MAX_QUERY_PARTS {
            block(
                &mut crowded,
                Vec3::new(0.0, 1.0, 0.0),
                Vec3::new(2.0, 2.0, 2.0),
            );
        }
        let mut physics = Physics::new();
        let base = base_info(&crowded, first);
        assert!(union_component(&crowded, &mut physics, &base, 0.0, &agent).is_none());
    }

    #[test]
    fn unsupported_overlap_denies_union_traversal() {
        let mut dom = Dom::new();
        let supported = block(
            &mut dom,
            Vec3::new(0.0, 20.0, 0.0),
            Vec3::new(4.0, 40.0, 4.0),
        );
        let unsupported = block(
            &mut dom,
            Vec3::new(3.0, 20.0, 0.0),
            Vec3::new(4.0, 40.0, 4.0),
        );
        dom.set_property_by_name(unsupported, "Shape", Value::Enum(0))
            .unwrap();
        let agent = agent(2.0);
        let mut physics = Physics::new();
        let base = base_info(&dom, supported);
        assert!(union_component(&dom, &mut physics, &base, 0.0, &agent).is_none());
        assert!(
            plan(
                &dom,
                &mut physics,
                Vec3::new(-1.0, 1.0, 0.0),
                Vec3::new(20.0, 1.0, 20.0),
                0.0,
                &agent,
            )
            .is_none()
        );
    }

    fn block_yaw(dom: &mut Dom, center: Vec3, size: Vec3, yaw: f32) -> InstanceId {
        let workspace = dom.get_service("Workspace").unwrap();
        let id = dom.create_by_name("Part").unwrap();
        let cf = CFrame {
            position: center,
            rotation: CFrame::angles(0.0, yaw, 0.0).rotation,
        };
        dom.set_property_by_name(id, "CFrame", Value::CFrame(cf))
            .unwrap();
        dom.set_property_by_name(id, "Size", Value::Vector3(Vector3(size)))
            .unwrap();
        dom.set_property_by_name(id, "Anchored", Value::Bool(true))
            .unwrap();
        dom.set_parent(id, Some(workspace)).unwrap();
        id
    }

    fn union_floor(dom: &mut Dom) {
        let top = 2000.25;
        block(
            dom,
            Vec3::new(160.0, top - 0.5, 160.0),
            Vec3::new(60.0, 1.0, 60.0),
        );
    }

    fn union_blocker(dom: &mut Dom, x: f32, z: f32, width: f32, height: f32) -> InstanceId {
        let top = 2000.25;
        block(
            dom,
            Vec3::new(x, top + height * 0.5, z),
            Vec3::new(width, height, width),
        )
    }

    fn union_blocker_depth(
        dom: &mut Dom,
        x: f32,
        z: f32,
        width: f32,
        height: f32,
        depth: f32,
    ) -> InstanceId {
        let top = 2000.25;
        block(
            dom,
            Vec3::new(x, top + height * 0.5, z),
            Vec3::new(width, height, depth),
        )
    }

    #[test]
    fn occupied_approach_uses_clear_exposed_face_in_both_directions() {
        let mut dom = Dom::new();
        union_floor(&mut dom);
        union_blocker(&mut dom, 155.0, 160.0, 12.0, 40.0);
        union_blocker(&mut dom, 165.0, 160.0, 12.0, 40.0);
        union_blocker(&mut dom, 145.0, 160.0, 4.0, 40.0);
        let agent = agent(2.0);
        let mut physics = Physics::new();
        let a = Vec3::new(151.0, 2000.5, 160.0);
        let b = Vec3::new(169.0, 2000.5, 160.0);
        for (start, finish) in [(a, b), (b, a)] {
            let planned = plan(&dom, &mut physics, start, finish, 2000.25, &agent).unwrap();
            assert!(planned.start.projected && planned.finish.projected);
            assert!(super::super::find_path(&dom, &mut physics, start, finish, &agent).is_some());
        }
    }

    #[test]
    fn rotated_overlap_projects_onto_measured_cell_boundary_in_both_directions() {
        let mut dom = Dom::new();
        union_floor(&mut dom);
        union_blocker(&mut dom, 155.0, 160.0, 12.0, 40.0);
        let _rotated = block_yaw(
            &mut dom,
            Vec3::new(165.0, 2020.25, 160.0),
            Vec3::new(12.0, 40.0, 12.0),
            std::f32::consts::FRAC_PI_4,
        );
        let agent = agent(2.0);
        let mut physics = Physics::new();
        let a = Vec3::new(151.0, 2000.5, 160.0);
        let b = Vec3::new(169.0, 2000.5, 160.0);
        for (start, finish) in [(a, b), (b, a)] {
            let planned = plan(&dom, &mut physics, start, finish, 2000.25, &agent).unwrap();
            let (rect_endpoint, rotated_endpoint) = if start == b {
                (planned.finish, planned.start)
            } else {
                (planned.start, planned.finish)
            };
            assert!(rect_endpoint.projected && rotated_endpoint.projected);
            assert!(rect_endpoint.point.distance(Vec2::new(149.0, 160.0)) <= EPS);
            assert!(rotated_endpoint.point.distance(Vec2::new(171.0, 157.0)) <= EPS);
            assert!(super::super::find_path(&dom, &mut physics, start, finish, &agent).is_some());
        }
    }

    #[test]
    fn flush_covering_blocker_projects_onto_the_exposed_union_boundary() {
        let mut dom = Dom::new();
        union_floor(&mut dom);
        union_blocker(&mut dom, 155.0, 160.0, 12.0, 40.0);
        union_blocker_depth(&mut dom, 155.0, 167.0, 12.0, 40.0, 18.0);
        union_blocker_depth(&mut dom, 146.0, 160.0, 6.0, 40.0, 26.0);
        let agent = agent(2.0);
        let mut physics = Physics::new();
        let a = Vec3::new(149.5, 2000.5, 155.0);
        let b = Vec3::new(149.5, 2000.5, 171.0);
        for (start, finish) in [(a, b), (b, a)] {
            let planned = plan(&dom, &mut physics, start, finish, 2000.25, &agent).unwrap();
            assert!(planned.start.projected && planned.finish.projected);
            let (expected_start, expected_finish) = if start == a {
                (Vec2::new(149.5, 154.0), Vec2::new(149.0, 173.0))
            } else {
                (Vec2::new(149.0, 173.0), Vec2::new(149.5, 154.0))
            };
            assert!(planned.start.point.distance(expected_start) <= EPS);
            assert!(planned.finish.point.distance(expected_finish) <= EPS);
            assert!(super::super::find_path(&dom, &mut physics, start, finish, &agent).is_some());
        }
    }

    #[test]
    fn blocked_faces_do_not_report_false_clearance() {
        let mut dom = Dom::new();
        union_floor(&mut dom);
        union_blocker(&mut dom, 160.0, 160.0, 8.0, 40.0);
        for (x, z, sx, sz) in [
            (165.5, 160.0, 2.0, 10.0),
            (154.5, 160.0, 2.0, 10.0),
            (160.0, 165.5, 10.0, 2.0),
            (160.0, 154.5, 10.0, 2.0),
        ] {
            block(&mut dom, Vec3::new(x, 2020.25, z), Vec3::new(sx, 40.0, sz));
        }
        let agent = agent(2.0);
        let mut physics = Physics::new();
        assert!(
            plan(
                &dom,
                &mut physics,
                Vec3::new(160.0, 2000.5, 160.0),
                Vec3::new(180.0, 2000.5, 180.0),
                2000.25,
                &agent,
            )
            .is_none()
        );
    }

    #[test]
    fn rotated_bounding_box_corner_is_not_treated_as_a_blocker() {
        let mut dom = Dom::new();
        union_floor(&mut dom);
        let rotated = block_yaw(
            &mut dom,
            Vec3::new(160.0, 2020.25, 160.0),
            Vec3::new(8.0, 40.0, 8.0),
            std::f32::consts::FRAC_PI_4,
        );
        let snapshot = NavSnapshot::capture(&dom);
        assert!(oriented_footprint(snapshot.part(rotated).unwrap()).is_some());
        let agent = agent(2.0);
        let mut physics = Physics::new();
        let start = Vec3::new(155.0, 2000.5, 155.0);
        let hit = locate(&dom, &mut physics, start, 2000.25, &agent).unwrap();
        assert!(hit.is_none());
        let planned = plan(
            &dom,
            &mut physics,
            start,
            Vec3::new(170.0, 2000.5, 155.0),
            2000.25,
            &agent,
        )
        .unwrap();
        assert!(!planned.start.projected);
    }

    fn floor_at(dom: &mut Dom, center: Vec2, top: f32) {
        block(
            dom,
            Vec3::new(center.x, top - 0.5, center.y),
            Vec3::new(60.0, 1.0, 60.0),
        );
    }

    #[test]
    fn union_face_ties_follow_support_side_and_reverse_controls() {
        let agent = agent(2.0);
        for (center, top) in [
            (Vec2::new(400.0, -250.0), 100.25f32),
            (Vec2::new(50.0, 120.0), 2000.25f32),
        ] {
            for (offset, expected_z) in [(-7.5f32, -5.0f32), (0.0, 5.0), (6.25, 5.0)] {
                let mut dom = Dom::new();
                floor_at(&mut dom, center, top);
                let x = center.x + offset;
                block(
                    &mut dom,
                    Vec3::new(x - 1.5, top + 20.0, center.y),
                    Vec3::new(10.0, 40.0, 10.0),
                );
                block(
                    &mut dom,
                    Vec3::new(x + 1.5, top + 20.0, center.y),
                    Vec3::new(10.0, 40.0, 10.0),
                );
                let mut physics = Physics::new();
                let start = Vec3::new(x, top + 0.25, center.y);
                let finish = Vec3::new(x + 14.0, top + 0.25, center.y);
                let planned = plan(&dom, &mut physics, start, finish, top, &agent).unwrap();
                assert!(planned.start.projected);
                let expected = Vec2::new(x, center.y + expected_z);
                assert!(
                    planned.start.point.distance(expected) <= EPS,
                    "{center:?} {offset} {:?}",
                    planned.start.point
                );
                assert!(
                    super::super::find_path(&dom, &mut physics, start, finish, &agent).is_some()
                );
                let reversed = plan(&dom, &mut physics, finish, start, top, &agent).unwrap();
                assert!(reversed.finish.projected);
                assert!(
                    reversed.finish.point.distance(expected) <= EPS,
                    "{center:?} {offset} {:?}",
                    reversed.finish.point
                );
                assert!(
                    super::super::find_path(&dom, &mut physics, finish, start, &agent).is_some()
                );
            }
        }
    }

    #[test]
    fn single_blocker_center_ties_follow_support_side_and_x_center() {
        let agent = agent(2.0);
        let center = Vec2::new(320.0, -75.0);
        let top = 1500.25;
        for (offset, expected) in [
            (-9.0f32, Vec2::new(311.0, -80.0)),
            (0.0, Vec2::new(315.0, -75.0)),
            (9.0, Vec2::new(329.0, -70.0)),
        ] {
            let mut dom = Dom::new();
            floor_at(&mut dom, center, top);
            let x = center.x + offset;
            block(
                &mut dom,
                Vec3::new(x, top + 20.0, center.y),
                Vec3::new(10.0, 40.0, 10.0),
            );
            let mut physics = Physics::new();
            let inside = Vec3::new(x, top + 0.25, center.y);
            let outside = Vec3::new(center.x - 20.0, top + 0.25, center.y);
            let planned = plan(&dom, &mut physics, inside, outside, top, &agent).unwrap();
            assert!(planned.start.projected);
            assert!(
                planned.start.point.distance(expected) <= EPS,
                "{offset} {:?}",
                planned.start.point
            );
            assert!(super::super::find_path(&dom, &mut physics, inside, outside, &agent).is_some());
            let reversed = plan(&dom, &mut physics, outside, inside, top, &agent).unwrap();
            assert!(reversed.finish.projected);
            assert!(
                reversed.finish.point.distance(expected) <= EPS,
                "{offset} {:?}",
                reversed.finish.point
            );
            assert!(super::super::find_path(&dom, &mut physics, outside, inside, &agent).is_some());
        }
    }

    #[test]
    fn rotated_face_ties_prefer_local_x_in_both_directions() {
        let agent = agent(2.0);
        let center = Vec2::new(480.0, 90.0);
        let top = 2000.25;
        for (inside_local, expected_local) in [
            (Vec2::new(0.0, 0.0), Vec2::new(-5.0, 0.0)),
            (Vec2::new(1.5, 1.5), Vec2::new(5.0, 1.5)),
        ] {
            let mut dom = Dom::new();
            floor_at(&mut dom, center, top);
            let rotated = block_yaw(
                &mut dom,
                Vec3::new(center.x, top + 20.0, center.y),
                Vec3::new(10.0, 40.0, 10.0),
                std::f32::consts::FRAC_PI_4,
            );
            let snapshot = NavSnapshot::capture(&dom);
            let oriented = oriented_footprint(snapshot.part(rotated).unwrap()).unwrap();
            let world = oriented.world(inside_local);
            let inside = Vec3::new(world.x, top + 0.25, world.y);
            let outside = Vec3::new(center.x + 20.0, top + 0.25, center.y);
            let mut physics = Physics::new();
            let planned = plan(&dom, &mut physics, inside, outside, top, &agent).unwrap();
            assert!(planned.start.projected);
            let local = oriented.local(planned.start.point);
            assert!(
                local.distance(expected_local) <= EPS,
                "{inside_local:?} {local:?}"
            );
            assert!(super::super::find_path(&dom, &mut physics, inside, outside, &agent).is_some());
            let reversed = plan(&dom, &mut physics, outside, inside, top, &agent).unwrap();
            assert!(reversed.finish.projected);
            let local = oriented.local(reversed.finish.point);
            assert!(
                local.distance(expected_local) <= EPS,
                "{inside_local:?} {local:?}"
            );
            assert!(super::super::find_path(&dom, &mut physics, outside, inside, &agent).is_some());
        }
    }

    fn rotated_bridge(dom: &mut Dom, center: Vec2, top: f32, yaw: f32) -> InstanceId {
        block_yaw(
            dom,
            Vec3::new(center.x, top - 0.5, center.y),
            Vec3::new(40.0, 1.0, 6.0),
            yaw,
        )
    }

    fn bridge_oriented(dom: &Dom, bridge: InstanceId) -> Oriented {
        let snapshot = NavSnapshot::capture(dom);
        oriented_footprint(snapshot.part(bridge).unwrap()).unwrap()
    }

    type Recorded<'a> = ([f32; 2], &'a [[f32; 2]]);

    fn captured_agent() -> Agent {
        Agent {
            can_jump: false,
            waypoint_spacing: f32::INFINITY,
            ..agent(1.0)
        }
    }

    fn assert_recorded(dom: &Dom, start: Vec3, goal: Vec3, agent: &Agent, tail: &[[f32; 2]]) {
        let mut physics = Physics::new();
        let mut expected = vec![start];
        expected.extend(tail.iter().map(|p| Vec3::new(p[0], start.y, p[1])));
        for (from, to) in [(start, goal), (goal, start)] {
            let route = super::super::find_path(dom, &mut physics, from, to, agent).unwrap();
            assert_eq!(route.points.len(), expected.len(), "{from:?} {to:?}");
            for (point, recorded) in route.points.iter().zip(&expected) {
                assert!(
                    (*point - *recorded).abs().max_element() <= EPS,
                    "{from:?} {to:?} {point:?} {recorded:?}"
                );
            }
            expected.reverse();
        }
    }

    #[test]
    fn rotated_platform_accepts_supported_goals_with_real_clearance() {
        let top = 100.0;
        let center = Vec2::new(-120.0, 85.0);
        let agent = agent(1.0);
        for degrees in [0.0f32, 15.0, 30.0, 45.0, -45.0, 60.0, 90.0] {
            let yaw = degrees.to_radians();
            let mut dom = Dom::new();
            let bridge = rotated_bridge(&mut dom, center, top, yaw);
            let oriented = bridge_oriented(&dom, bridge);
            let at = |local: Vec2| {
                let world = oriented.world(local);
                Vec3::new(world.x, top, world.y)
            };
            let start_local = Vec2::ZERO;
            let start = at(start_local);
            let mut physics = Physics::new();
            for goal_local in [
                Vec2::new(10.0, 0.0),
                Vec2::new(10.0, 1.0),
                Vec2::new(10.0, 1.9),
                Vec2::new(10.0, 2.0),
                Vec2::new(10.0, -2.0),
                Vec2::new(18.5, 0.0),
                Vec2::new(19.0, 0.0),
                Vec2::new(19.0, 2.0),
            ] {
                let goal = at(goal_local);
                let planned = plan(&dom, &mut physics, start, goal, top, &agent).unwrap();
                assert!(!planned.start.projected && !planned.finish.projected);
                assert!(planned.start.point.distance(start.xz()) <= EPS);
                assert!(planned.finish.point.distance(goal.xz()) <= EPS);
                for (from, to) in [(start, goal), (goal, start)] {
                    let route = super::super::find_path(&dom, &mut physics, from, to, &agent)
                        .unwrap_or_else(|| {
                            panic!(
                                "yaw {degrees} local {goal_local:?} reverse {}",
                                from == goal
                            )
                        });
                    let first = route.points.first().unwrap().xz();
                    let last = route.points.last().unwrap().xz();
                    assert!(first.distance(from.xz()) <= EPS);
                    assert!(last.distance(to.xz()) <= EPS);
                    for point in route.points {
                        let local = oriented.local(point.xz());
                        assert!(local.x.abs() <= 20.0 - agent.radius + EPS);
                        assert!(local.y.abs() <= 3.0 - agent.radius + EPS);
                    }
                }
            }
        }
    }

    #[test]
    fn rotated_platform_snaps_off_support_goals_to_its_edge() {
        let top = 100.0;
        let center = Vec2::new(320.0, -275.0);
        let agent = captured_agent();
        let cases: [(f32, [Recorded; 4]); 3] = [
            (
                std::f32::consts::FRAC_PI_4,
                [
                    ([0.0, 3.5], &[[322.0, -272.5251]]),
                    ([0.0, 10.0], &[[322.0, -272.0]]),
                    ([0.0, 40.0], &[[322.0, -272.0]]),
                    ([0.0, 80.0], &[[322.0, -272.0]]),
                ],
            ),
            (
                -std::f32::consts::FRAC_PI_4,
                [
                    ([0.0, 3.5], &[[318.0, -272.5251]]),
                    ([0.0, 10.0], &[[318.0, -272.0]]),
                    ([0.0, 40.0], &[[318.0, -272.0]]),
                    ([0.0, 80.0], &[[318.0, -272.0]]),
                ],
            ),
            (
                0.6,
                [
                    ([0.0, 3.5], &[[321.9763, -272.1113]]),
                    ([0.0, 10.0], &[[323.0, -272.0]]),
                    ([0.0, 40.0], &[[323.0, -272.0]]),
                    ([0.0, 80.0], &[[323.0, -272.0]]),
                ],
            ),
        ];
        for (yaw, goals) in cases {
            let mut dom = Dom::new();
            let bridge = rotated_bridge(&mut dom, center, top, yaw);
            let oriented = bridge_oriented(&dom, bridge);
            let at = |local: Vec2| {
                let world = oriented.world(local);
                Vec3::new(world.x, top, world.y)
            };
            let start = at(Vec2::ZERO);
            let mut physics = Physics::new();
            for (goal_local, tail) in goals {
                let goal_local = Vec2::from_array(goal_local);
                let goal = at(goal_local);
                assert!(
                    locate(&dom, &mut physics, goal, top, &agent)
                        .unwrap()
                        .is_none()
                );
                for (from, to) in [(start, goal), (goal, start)] {
                    let planned = plan(&dom, &mut physics, from, to, top, &agent).unwrap();
                    assert!(!planned.start.projected && !planned.finish.projected);
                    assert!(planned.start.point.distance(from.xz()) <= EPS);
                    assert!(planned.finish.point.distance(to.xz()) <= EPS);
                }
                assert_recorded(&dom, start, goal, &agent, tail);
            }
        }
        let mut dom = Dom::new();
        rotated_bridge(&mut dom, center, top, std::f32::consts::FRAC_PI_4);
        let corner = Vec3::new(center.x + 15.0, top, center.y + 15.0);
        let start = Vec3::new(center.x, top, center.y);
        let mut physics = Physics::new();
        assert!(
            locate(&dom, &mut physics, corner, top, &agent)
                .unwrap()
                .is_none()
        );
        for (from, to) in [(start, corner), (corner, start)] {
            let planned = plan(&dom, &mut physics, from, to, top, &agent).unwrap();
            assert!(!planned.start.projected && !planned.finish.projected);
            assert!(planned.start.point.distance(from.xz()) <= EPS);
            assert!(planned.finish.point.distance(to.xz()) <= EPS);
        }
    }

    #[test]
    fn rotated_platform_ignores_the_radius_edge_and_snaps_past_its_own() {
        let top = 100.0;
        let center = Vec2::new(320.0, -275.0);
        let agent = captured_agent();
        let cases: [(f32, [Recorded; 4]); 7] = [
            (
                0.0,
                [
                    ([19.9, 0.0], &[[339.9, -275.0]]),
                    ([10.0, 3.1], &[[330.0, -272.0]]),
                    ([10.0, -3.1], &[[330.0, -278.0]]),
                    ([20.1, 0.0], &[[340.0, -275.0]]),
                ],
            ),
            (
                15.0,
                [
                    ([19.9, 0.0], &[[339.2219, -280.1505]]),
                    ([10.0, 3.1], &[[330.4616, -274.5938]]),
                    ([10.0, -3.1], &[[328.8569, -280.5826]]),
                    ([20.1, 0.0], &[[339.4151, -280.2023]]),
                ],
            ),
            (
                30.0,
                [
                    ([19.9, 0.0], &[[337.2339, -284.95]]),
                    ([10.0, 3.1], &[[330.2103, -277.3153]]),
                    ([10.0, -3.1], &[[327.1103, -282.6847]]),
                    ([20.1, 0.0], &[[337.4071, -285.05]]),
                ],
            ),
            (
                45.0,
                [
                    ([19.9, 0.0], &[[334.0, -289.0714]]),
                    ([10.0, 3.1], &[[328.6237, -281.4521], [329.2631, -280.0]]),
                    ([10.0, -3.1], &[[326.4521, -283.6237], [325.0, -284.2631]]),
                    ([20.1, 0.0], &[[334.0, -289.2129]]),
                ],
            ),
            (
                -45.0,
                [
                    ([19.9, 0.0], &[[334.0, -260.9286]]),
                    ([10.0, 3.1], &[[326.4521, -266.3763], [325.0, -265.7369]]),
                    ([10.0, -3.1], &[[328.6237, -268.5479], [329.2631, -270.0]]),
                    ([20.1, 0.0], &[[334.0, -260.7871]]),
                ],
            ),
            (
                60.0,
                [
                    ([19.9, 0.0], &[[329.95, -292.2339]]),
                    ([10.0, 3.1], &[[327.6847, -282.1103]]),
                    ([10.0, -3.1], &[[322.3153, -285.2103]]),
                    ([20.1, 0.0], &[[330.05, -292.4071]]),
                ],
            ),
            (
                90.0,
                [
                    ([19.9, 0.0], &[[320.0, -294.9]]),
                    ([10.0, 3.1], &[[323.0, -285.0]]),
                    ([10.0, -3.1], &[[317.0, -285.0]]),
                    ([20.1, 0.0], &[[320.0, -295.0]]),
                ],
            ),
        ];
        for (degrees, goals) in cases {
            let yaw = degrees.to_radians();
            let mut dom = Dom::new();
            let bridge = rotated_bridge(&mut dom, center, top, yaw);
            let oriented = bridge_oriented(&dom, bridge);
            let at = |local: Vec2| {
                let world = oriented.world(local);
                Vec3::new(world.x, top, world.y)
            };
            let start = at(Vec2::ZERO);
            let mut physics = Physics::new();
            for goal_local in [
                Vec2::new(10.0, 2.0),
                Vec2::new(10.0, -2.0),
                Vec2::new(19.0, 0.0),
                Vec2::new(19.0, 2.0),
            ] {
                let goal = at(goal_local);
                let planned = plan(&dom, &mut physics, start, goal, top, &agent).unwrap();
                assert!(!planned.start.projected && !planned.finish.projected);
                assert!(planned.start.point.distance(start.xz()) <= EPS);
                assert!(planned.finish.point.distance(goal.xz()) <= EPS);
                for (from, to) in [(start, goal), (goal, start)] {
                    assert!(
                        super::super::find_path(&dom, &mut physics, from, to, &agent).is_some(),
                        "yaw {degrees} local {goal_local:?}"
                    );
                }
            }
            for goal_local in [
                Vec2::new(10.0, 2.001),
                Vec2::new(10.0, 2.01),
                Vec2::new(10.0, 2.1),
                Vec2::new(10.0, 2.9),
                Vec2::new(10.0, -2.001),
                Vec2::new(10.0, -2.01),
                Vec2::new(10.0, -2.9),
                Vec2::new(19.001, 0.0),
                Vec2::new(19.01, 0.0),
            ] {
                let goal = at(goal_local);
                let planned = plan(&dom, &mut physics, start, goal, top, &agent).unwrap();
                assert!(!planned.start.projected && !planned.finish.projected);
                assert!(planned.start.point.distance(start.xz()) <= EPS);
                assert!(planned.finish.point.distance(goal.xz()) <= EPS);
                for (from, to) in [(start, goal), (goal, start)] {
                    let route = super::super::find_path(&dom, &mut physics, from, to, &agent)
                        .unwrap_or_else(|| {
                            panic!(
                                "yaw {degrees} local {goal_local:?} reverse {}",
                                from == goal
                            )
                        });
                    let first = route.points.first().unwrap().xz();
                    let last = route.points.last().unwrap().xz();
                    assert!(first.distance(from.xz()) <= EPS);
                    assert!(last.distance(to.xz()) <= EPS);
                    for point in route.points {
                        let local = oriented.local(point.xz());
                        assert!(local.x.abs() <= 20.0 + EPS);
                        assert!(local.y.abs() <= 3.0 + EPS);
                    }
                }
            }
            for (goal_local, tail) in goals {
                let goal_local = Vec2::from_array(goal_local);
                let goal = at(goal_local);
                let planned = plan(&dom, &mut physics, start, goal, top, &agent).unwrap();
                assert!(!planned.start.projected && !planned.finish.projected);
                assert_recorded(&dom, start, goal, &agent, tail);
            }
        }
    }

    #[test]
    fn support_center_query_is_bounded() {
        let mut dom = Dom::new();
        floor_at(&mut dom, Vec2::new(0.0, 0.0), 0.0);
        for _ in 0..MAX_QUERY_PARTS {
            block(
                &mut dom,
                Vec3::new(0.0, -0.5, 0.0),
                Vec3::new(60.0, 1.0, 60.0),
            );
        }
        let agent = agent(2.0);
        let mut physics = Physics::new();
        assert!(support_center(&dom, &mut physics, Vec2::ZERO, 0.0, &agent).is_none());
    }
}
