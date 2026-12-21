use std::collections::VecDeque;

use glam::{Vec2, Vec3, Vec3Swizzles};
use rook_dom::{Dom, InstanceId};
use rook_physics::{Filter, Physics, Region, part_box, part_shape};
use rook_types::{CFrame, PartShape};

use super::super::Agent;
use super::super::geometry::STEP;
use super::super::geometry::footprint::Footprint;

const EPS: f32 = 1e-4;
const TOP_BIAS: f32 = 7.0;
const CLEAR_MARGIN: f32 = 0.01;
const CONTAIN_EPS: f32 = 1e-4;
const TILT_EPS: f32 = 1e-12;
const MAX_QUERY_PARTS: usize = 256;
const MAX_UNION_MEMBERS: usize = 64;

#[derive(Clone, Copy)]
struct Oriented {
    axis: Vec2,
    center: Vec2,
    half: Vec2,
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
struct PartInfo {
    id: InstanceId,
    lo: Vec3,
    hi: Vec3,
    axis_aligned: bool,
    oriented: Option<Oriented>,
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
    face: Face,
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
    pub(super) same_face: bool,
    pub(super) top: Option<f32>,
    pub(super) raised: Option<Raised>,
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

fn supported_part(dom: &Dom, part: InstanceId) -> bool {
    if !dom.is_a(part, "Part") || part_shape(dom, part) != PartShape::Block {
        return false;
    }
    let cf = dom
        .cframe_property(part, "CFrame")
        .unwrap_or(CFrame::IDENTITY);
    cf.position.is_finite()
        && cf.rotation.is_finite()
        && axis_aligned(cf.rotation.x_axis)
        && axis_aligned(cf.rotation.y_axis)
        && axis_aligned(cf.rotation.z_axis)
}

fn oriented_footprint(dom: &Dom, part: InstanceId) -> Option<Oriented> {
    if !dom.is_a(part, "Part") || part_shape(dom, part) != PartShape::Block {
        return None;
    }
    let cf = dom
        .cframe_property(part, "CFrame")
        .unwrap_or(CFrame::IDENTITY);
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
    let size = dom.vector3_property(part, "Size")?;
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

fn query_blocking(
    dom: &mut Dom,
    physics: &mut Physics,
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
    let region = Region::Box {
        cframe: CFrame::from_position(center),
        size,
    };
    let filter = Filter {
        respect_can_collide: true,
        ..Filter::default()
    };
    let parts = physics.parts_in_bounds(dom, region, &filter, MAX_QUERY_PARTS + 1);
    if parts.len() > MAX_QUERY_PARTS {
        return None;
    }
    let mut out = Vec::new();
    for part in parts {
        let Some((lo, hi)) = part_box(dom, part) else {
            continue;
        };
        let material = dom
            .enum_item_property(part, "Material")
            .unwrap_or("Plastic");
        let cost = agent.costs.get(material).copied().unwrap_or(1.0);
        if (hi.y - ground).abs() <= STEP {
            if cost.is_finite() {
                continue;
            }
        } else if hi.y <= ground + STEP || lo.y >= ground + agent.height {
            continue;
        }
        let axis_aligned = supported_part(dom, part);
        let oriented = if axis_aligned {
            None
        } else {
            oriented_footprint(dom, part)
        };
        out.push(PartInfo {
            id: part,
            lo,
            hi,
            axis_aligned,
            oriented,
        });
    }
    out.sort_unstable_by_key(|a| a.id);
    Some(out)
}

fn rects_overlap(a: &PartInfo, b: &PartInfo) -> bool {
    a.lo.x + EPS < b.hi.x && b.lo.x + EPS < a.hi.x && a.lo.z + EPS < b.hi.z && b.lo.z + EPS < a.hi.z
}

fn solid_footprints_overlap(a: &PartInfo, b: &PartInfo) -> bool {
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

fn union_component(
    dom: &mut Dom,
    physics: &mut Physics,
    base: &PartInfo,
    ground: f32,
    agent: &Agent,
) -> Option<Vec<PartInfo>> {
    let mut members = vec![base.clone()];
    let mut pending = VecDeque::from([base.clone()]);
    let pad = Vec2::splat(STEP);
    while let Some(current) = pending.pop_front() {
        let parts = query_blocking(
            dom,
            physics,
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

fn locate(
    dom: &mut Dom,
    physics: &mut Physics,
    point: Vec3,
    ground: f32,
    agent: &Agent,
) -> Result<Option<PartInfo>, ()> {
    let pad = agent.radius.max(1.0) + STEP;
    let xz = Vec2::new(point.x, point.z);
    let Some(parts) = query_blocking(
        dom,
        physics,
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
            if super::super::geometry::upright_contains(dom, part.id, xz) == Some(false) {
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

fn face_rank(face: Face, union: bool) -> u8 {
    match face {
        Face::XMin | Face::LocalXMin => {
            if union {
                3
            } else {
                2
            }
        }
        Face::XMax | Face::LocalXMax => {
            if union {
                2
            } else {
                3
            }
        }
        Face::ZMin | Face::LocalZMin => {
            if union {
                1
            } else {
                0
            }
        }
        Face::ZMax | Face::LocalZMax => {
            if union {
                0
            } else {
                1
            }
        }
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
    dom: &mut Dom,
    physics: &mut Physics,
    candidate: &Candidate,
    ground: f32,
    agent: &Agent,
) -> Option<bool> {
    let point = candidate.point;
    let parts = query_blocking(
        dom,
        physics,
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
    dom: &mut Dom,
    physics: &mut Physics,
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
    let Some(parts) = query_blocking(dom, physics, min, max, ground, agent) else {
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

fn candidate_for(
    dom: &mut Dom,
    physics: &mut Physics,
    point: Vec3,
    hit: &PartInfo,
    ground: f32,
    agent: &Agent,
) -> Option<Candidate> {
    let members = union_component(dom, physics, hit, ground, agent)?;
    let reach = agent.radius + CLEAR_MARGIN;
    if !reach.is_finite() || reach <= 0.0 {
        return None;
    }
    let p = point.xz();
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
        let mut best: Option<usize> = None;
        for (index, face) in faces.iter().enumerate() {
            if face.distance > minimum + EPS {
                continue;
            }
            let better = match best {
                None => true,
                Some(current) => {
                    let other = &faces[current];
                    let key = (face_rank(face.face, union), face.owner, face_tie(face.face));
                    let current_key = (
                        face_rank(other.face, union),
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
            face: spec.face,
            normal: spec.normal,
            plane: spec.plane,
            point: spec.point,
            anchor: spec.anchor,
            members: member_ids.clone(),
        };
        match exposure_for(dom, physics, &candidate, ground, agent) {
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
            dom,
            physics,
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

fn same_outer_face(first: &Candidate, second: &Candidate) -> bool {
    first.face == second.face
        && (first.normal - second.normal).length_squared() <= EPS * EPS
        && (first.plane - second.plane).abs() <= EPS
}

fn face_span(face: Face, hit: &PartInfo) -> (f32, f32) {
    match face {
        Face::XMin | Face::XMax => (hit.lo.z, hit.hi.z),
        Face::ZMin | Face::ZMax => (hit.lo.x, hit.hi.x),
        _ => (0.0, 0.0),
    }
}

fn face_tangent(face: Face, point: Vec2) -> f32 {
    match face {
        Face::XMin | Face::XMax => point.y,
        _ => point.x,
    }
}

fn same_coplanar_face(first: &Candidate, second: &Candidate) -> bool {
    first.face == second.face
        && (first.normal - second.normal).length_squared() <= EPS * EPS
        && (first.plane - second.plane).abs() <= EPS
}

fn coplanar_face_part(dom: &Dom, part: &PartInfo, normal: Vec2, plane: f32, ground: f32) -> bool {
    if !supported_part(dom, part.id) || part.lo.y > ground + STEP {
        return false;
    }
    let support = part.support(normal);
    (support - plane).abs() <= EPS && part.support(-normal) + support > EPS
}

fn coplanar_face_route(
    dom: &mut Dom,
    physics: &mut Physics,
    first: &Candidate,
    second: &Candidate,
    ground: f32,
    agent: &Agent,
) -> bool {
    if !same_coplanar_face(first, second) {
        return false;
    }
    let face = first.face;
    if !matches!(face, Face::XMin | Face::XMax | Face::ZMin | Face::ZMax) {
        return false;
    }
    let normal = first.normal;
    let plane = first.plane;
    let a = first.point;
    let b = second.point;
    if !plane.is_finite() || !a.is_finite() || !b.is_finite() || a.distance(b) <= EPS {
        return false;
    }
    let reach = agent.radius + CLEAR_MARGIN + 1.0;
    let min = a.min(b) - Vec2::splat(reach);
    let max = a.max(b) + Vec2::splat(reach);
    if !min.is_finite() || !max.is_finite() {
        return false;
    }
    let Some(parts) = query_blocking(dom, physics, min, max, ground, agent) else {
        return false;
    };
    let mut spans = Vec::new();
    let mut face_parts = Vec::new();
    for part in &parts {
        if coplanar_face_part(dom, part, normal, plane, ground) {
            let (lo, hi) = face_span(face, part);
            if lo.is_finite() && hi.is_finite() && lo <= hi + EPS {
                spans.push((lo, hi));
                face_parts.push(part.id);
            }
        }
    }
    if spans.is_empty() {
        return false;
    }
    for part in &parts {
        if face_parts.contains(&part.id) {
            continue;
        }
        let blocked = match Footprint::of(dom, part.id) {
            Some(footprint) => footprint.expanded_intersects(a, b, agent.radius),
            None => segment_intersects_rect(
                a,
                b,
                part.lo.xz() - Vec2::splat(agent.radius),
                part.hi.xz() + Vec2::splat(agent.radius),
            ),
        };
        if blocked {
            return false;
        }
    }
    spans.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    let t0 = face_tangent(face, a);
    let t1 = face_tangent(face, b);
    if !t0.is_finite() || !t1.is_finite() {
        return false;
    }
    let mut cursor = t0.min(t1);
    let target = t0.max(t1);
    for (lo, hi) in spans {
        if hi <= cursor + EPS {
            continue;
        }
        if lo > cursor + EPS {
            return false;
        }
        cursor = hi;
        if cursor >= target - EPS {
            return true;
        }
    }
    false
}

fn face_exposed(
    dom: &mut Dom,
    physics: &mut Physics,
    candidate: &Candidate,
    ground: f32,
    agent: &Agent,
) -> bool {
    exposure_for(dom, physics, candidate, ground, agent).unwrap_or(false)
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
    dom: &mut Dom,
    physics: &mut Physics,
    a: Vec2,
    b: Vec2,
    own: &Candidate,
    ground: f32,
    agent: &Agent,
) -> bool {
    clearance_of(dom, physics, a, b, own, ground, agent) == Clearance::Clear
}

pub(super) fn plan(
    dom: &mut Dom,
    physics: &mut Physics,
    start: Vec3,
    finish: Vec3,
    ground: f32,
    agent: &Agent,
) -> Option<Plan> {
    if !agent.radius.is_finite() || agent.radius <= 0.0 {
        return None;
    }
    let start_hit = locate(dom, physics, start, ground, agent).ok()?;
    let finish_hit = locate(dom, physics, finish, ground, agent).ok()?;
    let start_candidate = match start_hit {
        Some(hit) => Some(candidate_for(dom, physics, start, &hit, ground, agent)?),
        None => None,
    };
    let finish_candidate = match finish_hit {
        Some(hit) => Some(candidate_for(dom, physics, finish, &hit, ground, agent)?),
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
                same_face: false,
                top: Some(top),
                raised: None,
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
                if !clear_of_others(
                    dom,
                    physics,
                    other.point,
                    other.anchor,
                    other,
                    ground,
                    agent,
                ) {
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
            same_face: false,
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
        });
    }
    let face_route = match (&start_candidate, &finish_candidate) {
        (Some(first), Some(second)) => {
            coplanar_face_route(dom, physics, first, second, ground, agent)
        }
        _ => false,
    };
    if let (Some(first), Some(second)) = (&start_candidate, &finish_candidate) {
        if first.point.distance(second.point) <= EPS {
            return None;
        }
        if first.hit.id != second.hit.id
            && rects_overlap(&first.hit, &second.hit)
            && !face_route
            && (same_outer_face(first, second)
                || !face_exposed(dom, physics, first, ground, agent)
                || !face_exposed(dom, physics, second, ground, agent))
        {
            return None;
        }
    }
    if !face_route {
        if let Some(first) = &start_candidate
            && !clear_of_others(
                dom,
                physics,
                first.point,
                first.anchor,
                first,
                ground,
                agent,
            )
        {
            return None;
        }
        if let Some(second) = &finish_candidate
            && !clear_of_others(
                dom,
                physics,
                second.point,
                second.anchor,
                second,
                ground,
                agent,
            )
        {
            return None;
        }
    }
    let same_face = matches!(
        (&start_candidate, &finish_candidate),
        (Some(first), Some(second))
            if first.hit.id == second.hit.id && same_coplanar_face(first, second)
    );
    if same_face && !face_route {
        let (Some(first), Some(second)) = (&start_candidate, &finish_candidate) else {
            return None;
        };
        if !clear_of_others(
            dom,
            physics,
            first.point,
            second.point,
            first,
            ground,
            agent,
        ) {
            return None;
        }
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
        same_face: face_route,
        top: None,
        raised: None,
    })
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
    use rook_physics::{Physics, part_box};
    use rook_types::{Value, Vector3};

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
        let (lo, hi) = part_box(dom, id).unwrap();
        let axis_aligned = supported_part(dom, id);
        let oriented = if axis_aligned {
            None
        } else {
            oriented_footprint(dom, id)
        };
        PartInfo {
            id,
            lo,
            hi,
            axis_aligned,
            oriented,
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
        let hit = locate(&mut dom, &mut physics, start, 0.0, &agent)
            .unwrap()
            .unwrap();
        let candidate = candidate_for(&mut dom, &mut physics, start, &hit, 0.0, &agent).unwrap();
        assert_eq!(candidate.members.len(), 2);
        assert!(candidate.members.contains(&first));
        assert!(candidate.members.contains(&second));
        assert!(candidate.face == Face::XMin);
        assert_eq!(candidate.point, Vec2::new(0.0, 2.0));
        assert!(
            candidate
                .anchor
                .distance(Vec2::new(-(2.0 + CLEAR_MARGIN), 2.0))
                <= EPS
        );
        let plan = plan(
            &mut dom,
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
        let again = candidate_for(&mut dom, &mut physics, start, &hit, 0.0, &agent).unwrap();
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
        let hit = locate(&mut dom, &mut physics, start, 0.0, &agent)
            .unwrap()
            .unwrap();
        let members = union_component(&mut dom, &mut physics, &hit, 0.0, &agent).unwrap();
        assert_eq!(members.len(), 3);
        assert!(candidate_for(&mut dom, &mut physics, start, &hit, 0.0, &agent).is_none());
        assert!(
            plan(
                &mut dom,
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
        let hit = locate(&mut dom, &mut physics, start, 0.0, &agent)
            .unwrap()
            .unwrap();
        let members = union_component(&mut dom, &mut physics, &hit, 0.0, &agent).unwrap();
        assert_eq!(members.len(), 3);
        let candidate = candidate_for(&mut dom, &mut physics, start, &hit, 0.0, &agent).unwrap();
        assert!(candidate.face == Face::XMax);
        assert_eq!(candidate.point, Vec2::new(-1.0, 2.0));
        assert!(
            candidate
                .anchor
                .distance(Vec2::new(1.0 + CLEAR_MARGIN, 2.0))
                <= EPS
        );
        let plan = plan(
            &mut dom,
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
    fn concave_protruding_member_blocks_same_face_segment() {
        let mut dom = Dom::new();
        block(
            &mut dom,
            Vec3::new(-2.0, 20.0, 0.0),
            Vec3::new(4.0, 40.0, 9.0),
        );
        block(
            &mut dom,
            Vec3::new(0.5, 20.0, 0.0),
            Vec3::new(3.0, 40.0, 1.0),
        );
        let agent = agent(2.0);
        let mut physics = Physics::new();
        assert!(
            plan(
                &mut dom,
                &mut physics,
                Vec3::new(-1.0, 1.0, -3.0),
                Vec3::new(-1.0, 1.0, 3.0),
                0.0,
                &agent,
            )
            .is_none()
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
        let members = union_component(&mut dom, &mut physics, &base, 0.0, &agent).unwrap();
        assert_eq!(members.len(), MAX_UNION_MEMBERS);
        block(
            &mut dom,
            Vec3::new(MAX_UNION_MEMBERS as f32 * 1.5, 1.0, 0.0),
            Vec3::new(2.0, 2.0, 2.0),
        );
        let base = base_info(&dom, first.unwrap());
        assert!(union_component(&mut dom, &mut physics, &base, 0.0, &agent).is_none());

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
        assert!(union_component(&mut crowded, &mut physics, &base, 0.0, &agent).is_none());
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
        assert!(union_component(&mut dom, &mut physics, &base, 0.0, &agent).is_none());
        assert!(
            plan(
                &mut dom,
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
            let planned = plan(&mut dom, &mut physics, start, finish, 2000.25, &agent).unwrap();
            assert!(planned.start.projected && planned.finish.projected);
            assert!(
                super::super::find_path(&mut dom, &mut physics, start, finish, &agent).is_some()
            );
        }
    }

    #[test]
    fn rotated_overlap_projects_on_oriented_faces_in_both_directions() {
        let mut dom = Dom::new();
        union_floor(&mut dom);
        union_blocker(&mut dom, 155.0, 160.0, 12.0, 40.0);
        let rotated = block_yaw(
            &mut dom,
            Vec3::new(165.0, 2020.25, 160.0),
            Vec3::new(12.0, 40.0, 12.0),
            std::f32::consts::FRAC_PI_4,
        );
        let oriented = oriented_footprint(&dom, rotated).unwrap();
        let agent = agent(2.0);
        let mut physics = Physics::new();
        let a = Vec3::new(151.0, 2000.5, 160.0);
        let b = Vec3::new(169.0, 2000.5, 160.0);
        for (start, finish) in [(a, b), (b, a)] {
            let planned = plan(&mut dom, &mut physics, start, finish, 2000.25, &agent).unwrap();
            let rotated_endpoint = if start == b {
                planned.start
            } else {
                planned.finish
            };
            assert!(rotated_endpoint.projected);
            let projected = oriented.local(rotated_endpoint.point);
            let anchor = oriented.local(rotated_endpoint.anchor);
            assert!((projected.abs().max_element() - 6.0).abs() <= 1e-3);
            assert!((anchor.abs().max_element() - (6.0 + 2.0 + CLEAR_MARGIN)).abs() <= 1e-3);
            assert!(
                super::super::find_path(&mut dom, &mut physics, start, finish, &agent).is_some()
            );
        }
    }

    #[test]
    fn flush_covering_blocker_chooses_an_uncovered_endpoint_face() {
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
            let planned = plan(&mut dom, &mut physics, start, finish, 2000.25, &agent).unwrap();
            assert!(planned.start.projected && planned.finish.projected);
            assert!((planned.start.point.x - 149.0).abs() > 0.1);
            assert!((planned.finish.point.x - 149.0).abs() > 0.1);
            assert!(
                super::super::find_path(&mut dom, &mut physics, start, finish, &agent).is_some()
            );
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
                &mut dom,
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
        assert!(oriented_footprint(&dom, rotated).is_some());
        let agent = agent(2.0);
        let mut physics = Physics::new();
        let start = Vec3::new(155.0, 2000.5, 155.0);
        let hit = locate(&mut dom, &mut physics, start, 2000.25, &agent).unwrap();
        assert!(hit.is_none());
        let planned = plan(
            &mut dom,
            &mut physics,
            start,
            Vec3::new(170.0, 2000.5, 155.0),
            2000.25,
            &agent,
        )
        .unwrap();
        assert!(!planned.start.projected);
    }
}
