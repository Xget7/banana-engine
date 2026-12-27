mod contact;
mod cut;

use std::cell::Cell;

use glam::{DVec3, Vec3};
use rook_content::decode::mesh::Mesh;
use rook_physics::{MeshHulls, mesh_hulls};
use rook_types::{CFrame, Hull, PartShape, SavedMass, Vector3 as RVector3};

const EPS: f64 = 1e-6;
const AREA_EPS: f64 = 1e-10;
const TOUCH_EPS_SQ: f64 = 1e-8;
const MESH_KEY: [u8; 31] = [
    86, 46, 110, 88, 49, 32, 48, 4, 52, 105, 12, 119, 12, 1, 94, 0, 26, 96, 55, 105, 29, 82, 43, 7,
    79, 36, 89, 101, 83, 4, 122,
];
const CELL_VOLUME_EPS: f64 = 1e-8;
const MESH_INPUT_FACES: usize = 4096;
const CYLINDER_SIDES: u8 = 24;
const CYLINDER_FACES: usize = CYLINDER_SIDES as usize + 2;
const BALL_GRID: u8 = 6;
const BALL_FACES: usize = 12 * BALL_GRID as usize * BALL_GRID as usize;
const MESH_OUTPUT_TRIANGLES: u32 = 20_000;
const MESH_WORK: usize = 4_000_000;

thread_local! {
    static WORK_LEFT: Cell<Option<usize>> = const { Cell::new(None) };
}

fn spend(polygons: usize) -> bool {
    WORK_LEFT.get().is_none_or(|left| {
        let left = left.saturating_sub(polygons);
        WORK_LEFT.set(Some(left));
        left > 0
    })
}

struct Budget(Option<usize>);

impl Budget {
    fn of(work: usize) -> Self {
        Self(WORK_LEFT.replace(Some(work)))
    }
}

impl Drop for Budget {
    fn drop(&mut self) {
        WORK_LEFT.set(self.0);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BooleanKind {
    Union,
    Intersect,
    Subtract,
}

impl BooleanKind {
    pub fn method(self) -> &'static str {
        match self {
            Self::Union => "UnionAsync",
            Self::Intersect => "IntersectAsync",
            Self::Subtract => "SubtractAsync",
        }
    }

    pub fn verb(self) -> &'static str {
        match self {
            Self::Union => "union",
            Self::Intersect => "intersect",
            Self::Subtract => "subtract",
        }
    }

    pub fn class(self) -> &'static str {
        match self {
            Self::Intersect => "IntersectOperation",
            Self::Union | Self::Subtract => "UnionOperation",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Union | Self::Subtract => "Union",
            Self::Intersect => "Intersection",
        }
    }

    pub fn run_precise(
        self,
        solids: &[InputSolid],
        split_apart: bool,
    ) -> Result<Vec<SolidPiece>, String> {
        match self {
            Self::Union => boolean(self, solids, split_apart, true),
            Self::Intersect | Self::Subtract => self.run(solids, split_apart),
        }
    }

    pub fn run(self, solids: &[InputSolid], split_apart: bool) -> Result<Vec<SolidPiece>, String> {
        match self {
            Self::Union => union(solids, split_apart),
            Self::Intersect => intersect(solids, split_apart),
            Self::Subtract => subtract(solids, split_apart),
        }
    }
}

#[derive(Debug, Clone)]
pub struct InputSolid {
    pub shape: PartShape,
    pub frame: CFrame,
    pub size: Vec3,
    pub color: [u8; 4],
    pub faces: Option<Vec<[Vec3; 3]>>,
}

const FIDELITY_BYTE: usize = 10;
const HULLS_START: usize = 51;

const BOUNDS_SLACK: f64 = 1e-3;

#[derive(Debug)]
pub struct SolidPiece {
    pub min: DVec3,
    pub max: DVec3,
    pub mesh: Vec<u8>,
    pub collision: Vec<u8>,
    pub triangles: u32,
}

impl SolidPiece {
    pub fn enclose(&mut self) {
        let Ok(mesh) = Mesh::decode(&self.mesh) else {
            return;
        };
        let triangles: Vec<[Vec3; 3]> = (mesh.indices.as_chunks::<3>().0.iter())
            .map(|triangle| triangle.map(|i| Vec3::from(mesh.positions[i as usize])))
            .collect();
        let hulls = mesh_hulls(&triangles, MeshHulls::Whole);
        if !hulls.is_empty() {
            self.collision.truncate(HULLS_START);
            for hull in &hulls {
                push_hull(&mut self.collision, hull);
            }
        }
    }

    pub fn is_centred(&self) -> bool {
        (self.min + self.max).abs_diff_eq(DVec3::ZERO, BOUNDS_SLACK)
    }

    pub fn set_fidelity(&mut self, fidelity: u32) {
        const BOX: u32 = 2;
        const HULL: u32 = 1;
        const PRECISE: u32 = 3;
        if let Some(byte) = self.collision.get_mut(FIDELITY_BYTE) {
            *byte = match fidelity {
                BOX => 0,
                HULL => 1,
                PRECISE => 3,
                _ => 2,
            };
        }
    }
}

#[derive(Debug)]
pub struct Surface {
    triangles: Vec<[DVec3; 3]>,
}

impl Surface {
    fn from_polygons(polygons: &[Polygon], label: &str) -> Result<Self, String> {
        let mut triangles = Vec::new();
        for_each_triangle(polygons, |a, b, c| triangles.push([a, b, c]));
        if triangles.is_empty() {
            return Err(format!(
                "GeometryService:CalculateConstraintsToPreserve found no surface triangles for {label}"
            ));
        }
        Ok(Self { triangles })
    }

    pub fn primitive(
        shape: PartShape,
        frame: CFrame,
        size: Vec3,
        label: &str,
    ) -> Result<Self, String> {
        let solid = InputSolid {
            shape,
            frame,
            size,
            color: [255, 255, 255, 255],
            faces: None,
        };
        let polygons = solid_polygons_named(&solid, "CalculateConstraintsToPreserve")?;
        Self::from_polygons(&polygons, label)
    }

    pub fn mesh(bytes: &[u8], frame: CFrame, label: &str) -> Result<Self, String> {
        let mesh = Mesh::decode(bytes).map_err(|error| {
            format!(
                "GeometryService:CalculateConstraintsToPreserve could not decode local mesh geometry for {label}: {error}"
            )
        })?;
        let mut triangles = Vec::with_capacity(mesh.indices.len() / 3);
        for tri in mesh.indices.as_chunks::<3>().0 {
            let mut points = [DVec3::ZERO; 3];
            for (slot, &index) in tri.iter().enumerate() {
                let local = mesh.positions[index as usize];
                let world = frame
                    .point_to_world_space(RVector3::new(local[0], local[1], local[2]))
                    .0;
                points[slot] =
                    DVec3::new(f64::from(world.x), f64::from(world.y), f64::from(world.z));
            }
            if (points[1] - points[0])
                .cross(points[2] - points[0])
                .length_squared()
                > 0.0
            {
                triangles.push(points);
            }
        }
        if triangles.is_empty() {
            return Err(format!(
                "GeometryService:CalculateConstraintsToPreserve found no surface geometry for {label}"
            ));
        }
        Ok(Self { triangles })
    }

    pub fn distance(&self, point: DVec3) -> f64 {
        let mut best = f64::INFINITY;
        for [a, b, c] in &self.triangles {
            let distance = closest_point_on_triangle(point, *a, *b, *c).distance_squared(point);
            if distance < best {
                best = distance;
            }
        }
        if best.is_finite() {
            best.sqrt()
        } else {
            f64::INFINITY
        }
    }

    pub fn touches(&self, other: &Self) -> bool {
        if self.triangles.is_empty() || other.triangles.is_empty() {
            return false;
        }
        if self
            .triangles
            .iter()
            .any(|triangle| point_inside_triangles(&other.triangles, triangle[0]))
            || other
                .triangles
                .iter()
                .any(|triangle| point_inside_triangles(&self.triangles, triangle[0]))
        {
            return true;
        }
        for first in &self.triangles {
            for second in &other.triangles {
                if triangles_touch_or_overlap(first, second) {
                    return true;
                }
            }
        }
        false
    }
}

fn closest_point_on_triangle(point: DVec3, a: DVec3, b: DVec3, c: DVec3) -> DVec3 {
    let ab = b - a;
    let ac = c - a;
    let ap = point - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = point - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return a + ab * v;
    }
    let cp = point - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return a + ac * w;
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return b + (c - b) * w;
    }
    let denom = va + vb + vc;
    if denom.abs() <= f64::EPSILON {
        let best = [
            closest_point_on_segment(point, a, b),
            closest_point_on_segment(point, b, c),
            closest_point_on_segment(point, c, a),
        ];
        return best
            .into_iter()
            .min_by(|left, right| {
                left.distance_squared(point)
                    .total_cmp(&right.distance_squared(point))
            })
            .unwrap_or(a);
    }
    let inv = 1.0 / denom;
    let v = vb * inv;
    let w = vc * inv;
    a + ab * v + ac * w
}

fn closest_point_on_segment(point: DVec3, a: DVec3, b: DVec3) -> DVec3 {
    let ab = b - a;
    let length = ab.length_squared();
    if length <= f64::EPSILON {
        return a;
    }
    let t = ((point - a).dot(ab) / length).clamp(0.0, 1.0);
    a + ab * t
}

fn point_triangle_distance_sq(point: DVec3, a: DVec3, b: DVec3, c: DVec3) -> f64 {
    closest_point_on_triangle(point, a, b, c).distance_squared(point)
}

fn segment_segment_distance_sq(p1: DVec3, q1: DVec3, p2: DVec3, q2: DVec3) -> f64 {
    let d1 = q1 - p1;
    let d2 = q2 - p2;
    let r = p1 - p2;
    let a = d1.dot(d1);
    let e = d2.dot(d2);
    let f = d2.dot(r);
    let (s, t) = if a <= f64::EPSILON && e <= f64::EPSILON {
        (0.0, 0.0)
    } else if a <= f64::EPSILON {
        (0.0, (f / e).clamp(0.0, 1.0))
    } else {
        let c = d1.dot(r);
        if e <= f64::EPSILON {
            ((-c / a).clamp(0.0, 1.0), 0.0)
        } else {
            let b = d1.dot(d2);
            let denom = a * e - b * b;
            let mut s = if denom.abs() > 1e-12 {
                ((b * f - c * e) / denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let mut t = (b * s + f) / e;
            if t < 0.0 {
                t = 0.0;
                s = (-c / a).clamp(0.0, 1.0);
            } else if t > 1.0 {
                t = 1.0;
                s = ((b - c) / a).clamp(0.0, 1.0);
            }
            (s, t)
        }
    };
    let c1 = p1 + d1 * s;
    let c2 = p2 + d2 * t;
    (c1 - c2).length_squared()
}

fn segment_intersects_triangle(p: DVec3, q: DVec3, a: DVec3, b: DVec3, c: DVec3) -> bool {
    let normal = (b - a).cross(c - a);
    if normal.length_squared() <= 1e-24 {
        return false;
    }
    let dp = normal.dot(p - a);
    let dq = normal.dot(q - a);
    if (dp > EPS && dq > EPS) || (dp < -EPS && dq < -EPS) {
        return false;
    }
    if dp.abs() <= EPS && dq.abs() <= EPS {
        return false;
    }
    let denom = dp - dq;
    if denom.abs() <= EPS {
        return false;
    }
    let t = dp / denom;
    if !(0.0..=1.0).contains(&t) {
        return false;
    }
    let hit = p + (q - p) * t;
    point_triangle_distance_sq(hit, a, b, c) <= EPS * EPS
}

fn triangles_touch_or_overlap(first: &[DVec3; 3], second: &[DVec3; 3]) -> bool {
    let epsilon = EPS * EPS;
    for index in 0..3 {
        if point_triangle_distance_sq(first[index], second[0], second[1], second[2]) <= epsilon {
            return true;
        }
        if point_triangle_distance_sq(second[index], first[0], first[1], first[2]) <= epsilon {
            return true;
        }
    }
    let first_edges = [
        (first[0], first[1]),
        (first[1], first[2]),
        (first[2], first[0]),
    ];
    let second_edges = [
        (second[0], second[1]),
        (second[1], second[2]),
        (second[2], second[0]),
    ];
    for &(a, b) in &first_edges {
        for &(c, d) in &second_edges {
            if segment_segment_distance_sq(a, b, c, d) <= epsilon {
                return true;
            }
        }
        if segment_intersects_triangle(a, b, second[0], second[1], second[2]) {
            return true;
        }
    }
    for &(c, d) in &second_edges {
        if segment_intersects_triangle(c, d, first[0], first[1], first[2]) {
            return true;
        }
    }
    false
}

fn point_inside_triangles(triangles: &[[DVec3; 3]], point: DVec3) -> bool {
    let directions = [
        DVec3::new(0.213, 0.487, 0.847).normalize(),
        DVec3::new(-0.732, 0.361, 0.575).normalize(),
        DVec3::new(0.559, -0.742, 0.371).normalize(),
    ];
    let mut votes = 0u32;
    for dir in directions {
        let mut hits = 0u32;
        for triangle in triangles {
            if ray_triangle(point, dir, triangle[0], triangle[1], triangle[2]) {
                hits += 1;
            }
        }
        if hits % 2 == 1 {
            votes += 1;
        }
    }
    votes >= 2
}

#[derive(Debug, Clone)]
struct Polygon {
    vertices: Vec<DVec3>,
    normal: DVec3,
    w: f64,
    face: u32,
    color: [u8; 4],
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Plane {
    normal: DVec3,
    w: f64,
}

impl Polygon {
    fn new(vertices: &[DVec3], face: u32, color: [u8; 4]) -> Option<Self> {
        let vertices = clean(vertices);
        if vertices.len() < 3 {
            return None;
        }
        let normal = newell_normal(&vertices);
        if normal.length_squared() <= AREA_EPS * AREA_EPS {
            return None;
        }
        let normal = normal.normalize();
        let w = normal.dot(vertices[0]);
        Some(Self {
            vertices,
            normal,
            w,
            face,
            color,
        })
    }

    fn with_plane(
        vertices: &[DVec3],
        normal: DVec3,
        w: f64,
        face: u32,
        color: [u8; 4],
    ) -> Option<Self> {
        let vertices = clean(vertices);
        if vertices.len() < 3 || area(&vertices, normal) <= AREA_EPS {
            return None;
        }
        Some(Self {
            vertices,
            normal,
            w,
            face,
            color,
        })
    }

    fn flip(&mut self) {
        self.vertices.reverse();
        self.normal = -self.normal;
        self.w = -self.w;
    }
}

fn clean(input: &[DVec3]) -> Vec<DVec3> {
    let mut out: Vec<DVec3> = Vec::with_capacity(input.len());
    for &p in input {
        if out.last().is_none_or(|q| q.distance_squared(p) > EPS * EPS) {
            out.push(p);
        }
    }
    while out.len() > 1 && out[0].distance_squared(*out.last().unwrap()) <= EPS * EPS {
        out.pop();
    }
    let mut changed = true;
    while changed && out.len() >= 3 {
        changed = false;
        let n = out.len();
        let mut next = Vec::with_capacity(n);
        for i in 0..n {
            let prev = out[(i + n - 1) % n];
            let cur = out[i];
            let nextp = out[(i + 1) % n];
            let a = cur - prev;
            let b = nextp - cur;
            let cross = a.cross(b).length();
            let scale = a.length() * b.length();
            if a.dot(b) >= 0.0 && cross <= EPS * scale.max(EPS) {
                changed = true;
                continue;
            }
            next.push(cur);
        }
        out = next;
    }
    out
}

fn newell_normal(vertices: &[DVec3]) -> DVec3 {
    let mut n = DVec3::ZERO;
    let origin = vertices[0];
    for i in 0..vertices.len() {
        let a = vertices[i] - origin;
        let b = vertices[(i + 1) % vertices.len()] - origin;
        n += a.cross(b);
    }
    n
}

fn area(vertices: &[DVec3], normal: DVec3) -> f64 {
    let origin = vertices[0];
    let mut sum = DVec3::ZERO;
    for i in 1..vertices.len() - 1 {
        let a = vertices[i] - origin;
        let b = vertices[i + 1] - origin;
        sum += a.cross(b);
    }
    sum.dot(normal).abs() * 0.5
}

fn face_id(normal: DVec3) -> u32 {
    let a = normal.abs();
    if a.x >= a.y && a.x >= a.z {
        if normal.x >= 0.0 { 1 } else { 4 }
    } else if a.y >= a.z {
        if normal.y >= 0.0 { 2 } else { 5 }
    } else if normal.z >= 0.0 {
        3
    } else {
        6
    }
}

impl Plane {
    fn split(
        &self,
        poly: &Polygon,
        coplanar_front: &mut Vec<Polygon>,
        coplanar_back: &mut Vec<Polygon>,
        front: &mut Vec<Polygon>,
        back: &mut Vec<Polygon>,
    ) {
        const COPLANAR: u8 = 0;
        const FRONT: u8 = 1;
        const BACK: u8 = 2;
        const SPANNING: u8 = 3;
        let mut polygon_type = 0u8;
        let mut types = Vec::with_capacity(poly.vertices.len());
        for v in &poly.vertices {
            let d = self.normal.dot(*v) - self.w;
            let t = if d < -EPS {
                BACK
            } else if d > EPS {
                FRONT
            } else {
                COPLANAR
            };
            polygon_type |= t;
            types.push(t);
        }
        match polygon_type {
            COPLANAR => {
                if self.normal.dot(poly.normal) > 0.0 {
                    coplanar_front.push(poly.clone());
                } else {
                    coplanar_back.push(poly.clone());
                }
            }
            FRONT => front.push(poly.clone()),
            BACK => back.push(poly.clone()),
            SPANNING => {
                let mut f = Vec::new();
                let mut b = Vec::new();
                let n = poly.vertices.len();
                for i in 0..n {
                    let j = (i + 1) % n;
                    let ti = types[i];
                    let tj = types[j];
                    let vi = poly.vertices[i];
                    let vj = poly.vertices[j];
                    if ti != BACK {
                        f.push(vi);
                    }
                    if ti != FRONT {
                        b.push(vi);
                    }
                    if (ti | tj) == SPANNING {
                        let di = self.normal.dot(vi) - self.w;
                        let dj = self.normal.dot(vj) - self.w;
                        let denom = di - dj;
                        if denom.abs() > EPS {
                            let t = di / denom;
                            let v = vi.lerp(vj, t);
                            f.push(v);
                            b.push(v);
                        }
                    }
                }
                if let Some(p) = Polygon::with_plane(&f, poly.normal, poly.w, poly.face, poly.color)
                {
                    front.push(p);
                }
                if let Some(p) = Polygon::with_plane(&b, poly.normal, poly.w, poly.face, poly.color)
                {
                    back.push(p);
                }
            }
            _ => {}
        }
    }
}

#[derive(Debug, Clone, Default)]
struct Node {
    plane: Option<Plane>,
    front: Option<Box<Node>>,
    back: Option<Box<Node>>,
    polygons: Vec<Polygon>,
}

impl Node {
    fn build(&mut self, mut polygons: Vec<Polygon>) {
        if polygons.is_empty() || !spend(polygons.len()) {
            return;
        }
        if self.plane.is_none() {
            let splitter = polygons.remove(0);
            self.plane = Some(Plane {
                normal: splitter.normal,
                w: splitter.w,
            });
            self.polygons.push(splitter);
        }
        let plane = self.plane.unwrap();
        let mut front = Vec::new();
        let mut back = Vec::new();
        let mut coplanar_front = Vec::new();
        let mut coplanar_back = Vec::new();
        for poly in polygons.drain(..) {
            plane.split(
                &poly,
                &mut coplanar_front,
                &mut coplanar_back,
                &mut front,
                &mut back,
            );
        }
        self.polygons.append(&mut coplanar_front);
        self.polygons.append(&mut coplanar_back);
        if !front.is_empty() {
            if self.front.is_none() {
                self.front = Some(Box::new(Node::default()));
            }
            if let Some(node) = &mut self.front {
                node.build(front);
            }
        }
        if !back.is_empty() {
            if self.back.is_none() {
                self.back = Some(Box::new(Node::default()));
            }
            if let Some(node) = &mut self.back {
                node.build(back);
            }
        }
    }

    fn clip_polygons(&self, polygons: Vec<Polygon>) -> Vec<Polygon> {
        let Some(plane) = self.plane else {
            return polygons;
        };
        if !spend(polygons.len()) {
            return Vec::new();
        }
        let mut coplanar_front = Vec::new();
        let mut coplanar_back = Vec::new();
        let mut front = Vec::new();
        let mut back = Vec::new();
        for poly in polygons {
            plane.split(
                &poly,
                &mut coplanar_front,
                &mut coplanar_back,
                &mut front,
                &mut back,
            );
        }
        front.extend(coplanar_front);
        back.extend(coplanar_back);
        if let Some(node) = &self.front {
            front = node.clip_polygons(front);
        }
        if let Some(node) = &self.back {
            back = node.clip_polygons(back);
        } else {
            back.clear();
        }
        front.extend(back);
        front
    }

    fn clip_to(&mut self, bsp: &Node) {
        let polygons = std::mem::take(&mut self.polygons);
        self.polygons = bsp.clip_polygons(polygons);
        if let Some(node) = &mut self.front {
            node.clip_to(bsp);
        }
        if let Some(node) = &mut self.back {
            node.clip_to(bsp);
        }
    }

    fn invert(&mut self) {
        for poly in &mut self.polygons {
            poly.flip();
        }
        if let Some(plane) = &mut self.plane {
            plane.normal = -plane.normal;
            plane.w = -plane.w;
        }
        if let Some(node) = &mut self.front {
            node.invert();
        }
        if let Some(node) = &mut self.back {
            node.invert();
        }
        std::mem::swap(&mut self.front, &mut self.back);
    }

    fn append_polygons(&self, out: &mut Vec<Polygon>) {
        out.extend(self.polygons.iter().cloned());
        if let Some(node) = &self.front {
            node.append_polygons(out);
        }
        if let Some(node) = &self.back {
            node.append_polygons(out);
        }
    }
}

fn union_pair(a: Vec<Polygon>, b: Vec<Polygon>) -> Vec<Polygon> {
    let mut left = Node::default();
    left.build(a);
    let mut right = Node::default();
    right.build(b);
    left.clip_to(&right);
    right.clip_to(&left);
    right.invert();
    right.clip_to(&left);
    right.invert();
    let mut extra = Vec::new();
    right.append_polygons(&mut extra);
    left.build(extra);
    let mut out = Vec::new();
    left.append_polygons(&mut out);
    out
}

fn intersect_pair(a: Vec<Polygon>, b: Vec<Polygon>) -> Vec<Polygon> {
    let mut left = Node::default();
    left.build(a);
    let mut right = Node::default();
    right.build(b);
    left.invert();
    right.clip_to(&left);
    right.invert();
    left.clip_to(&right);
    right.clip_to(&left);
    let mut extra = Vec::new();
    right.append_polygons(&mut extra);
    left.build(extra);
    left.invert();
    let mut out = Vec::new();
    left.append_polygons(&mut out);
    out
}

fn subtract_pair(a: Vec<Polygon>, b: Vec<Polygon>) -> Vec<Polygon> {
    let mut left = Node::default();
    left.build(a);
    let mut right = Node::default();
    right.build(b);
    left.invert();
    left.clip_to(&right);
    right.clip_to(&left);
    right.invert();
    right.clip_to(&left);
    right.invert();
    let mut extra = Vec::new();
    right.append_polygons(&mut extra);
    left.build(extra);
    left.invert();
    let mut out = Vec::new();
    left.append_polygons(&mut out);
    out
}

fn signed_volume(polygons: &[Polygon]) -> f64 {
    let mut volume = 0.0;
    for_each_triangle(polygons, |a, b, c| {
        let a = a.to_array();
        let b = b.to_array();
        let c = c.to_array();
        volume += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0]))
            / 6.0;
    });
    volume
}

fn valid_cell(polygons: Vec<Polygon>) -> Option<Vec<Polygon>> {
    if polygons.len() < 4 {
        return None;
    }
    let volume = signed_volume(&polygons).abs();
    (volume.is_finite() && volume > CELL_VOLUME_EPS).then_some(polygons)
}

fn clip_face(
    vertices: &[DVec3],
    plane: Plane,
    keep_front: bool,
    cut_points: &mut Vec<DVec3>,
) -> Vec<DVec3> {
    let n = vertices.len();
    let mut out = Vec::with_capacity(n + 1);
    for i in 0..n {
        let a = vertices[i];
        let b = vertices[(i + 1) % n];
        let da = plane.normal.dot(a) - plane.w;
        let db = plane.normal.dot(b) - plane.w;
        if da.abs() <= EPS {
            cut_points.push(a);
        }
        let inside = if keep_front { da >= -EPS } else { da <= EPS };
        if inside {
            out.push(a);
        }
        if (da > EPS && db < -EPS) || (da < -EPS && db > EPS) {
            let t = da / (da - db);
            let p = a.lerp(b, t);
            let p = p - plane.normal * (plane.normal.dot(p) - plane.w);
            cut_points.push(p);
            out.push(p);
        }
    }
    out
}

fn cap_polygon(
    points: &[DVec3],
    source: Plane,
    normal: DVec3,
    w: f64,
    face: u32,
    color: [u8; 4],
) -> Option<Polygon> {
    let mut pts: Vec<DVec3> = Vec::new();
    for &p in points {
        let p = p - source.normal * (source.normal.dot(p) - source.w);
        if pts.iter().all(|q| q.distance_squared(p) > EPS * EPS) {
            pts.push(p);
        }
    }
    if pts.len() < 3 {
        return None;
    }
    let center = pts.iter().copied().sum::<DVec3>() / pts.len() as f64;
    let helper = if normal.x.abs() < 0.9 {
        DVec3::X
    } else {
        DVec3::Y
    };
    let u = normal.cross(helper).normalize();
    let v = normal.cross(u);
    pts.sort_by(|a, b| {
        let da = *a - center;
        let db = *b - center;
        let aa = da.dot(v).atan2(da.dot(u));
        let ab = db.dot(v).atan2(db.dot(u));
        aa.total_cmp(&ab)
    });
    Polygon::with_plane(&pts, normal, w, face, color)
}

fn split_cell(polygons: &[Polygon], plane: Plane) -> (Option<Vec<Polygon>>, Option<Vec<Polygon>>) {
    if !spend(polygons.len()) {
        return (None, None);
    }
    let mut min_d = f64::INFINITY;
    let mut max_d = f64::NEG_INFINITY;
    for poly in polygons {
        for v in &poly.vertices {
            let d = plane.normal.dot(*v) - plane.w;
            min_d = min_d.min(d);
            max_d = max_d.max(d);
        }
    }
    if min_d >= -EPS {
        return (valid_cell(polygons.to_vec()), None);
    }
    if max_d <= EPS {
        return (None, valid_cell(polygons.to_vec()));
    }
    let mut front = Vec::with_capacity(polygons.len() + 1);
    let mut back = Vec::with_capacity(polygons.len() + 1);
    let mut cut_points = Vec::new();
    for poly in polygons {
        let f = clip_face(&poly.vertices, plane, true, &mut cut_points);
        if let Some(p) = Polygon::with_plane(&f, poly.normal, poly.w, poly.face, poly.color) {
            front.push(p);
        }
        let b = clip_face(&poly.vertices, plane, false, &mut cut_points);
        if let Some(p) = Polygon::with_plane(&b, poly.normal, poly.w, poly.face, poly.color) {
            back.push(p);
        }
    }
    let face = polygons.first().map_or(0, |p| p.face);
    let color = polygons.first().map_or([255, 255, 255, 255], |p| p.color);
    if let Some(cap) = cap_polygon(&cut_points, plane, -plane.normal, -plane.w, face, color) {
        front.push(cap);
    }
    if let Some(cap) = cap_polygon(&cut_points, plane, plane.normal, plane.w, face, color) {
        back.push(cap);
    }
    (valid_cell(front), valid_cell(back))
}

fn solid_planes(polygons: &[Polygon]) -> Vec<Plane> {
    let mut planes: Vec<Plane> = Vec::new();
    for poly in polygons {
        let plane = Plane {
            normal: poly.normal,
            w: poly.w,
        };
        if !planes
            .iter()
            .any(|p| p.normal.distance(plane.normal) <= EPS && (p.w - plane.w).abs() <= EPS)
        {
            planes.push(plane);
        }
    }
    planes
}

fn convex_pieces(solid: &InputSolid, polygons: &[Polygon], precise: bool) -> Vec<Vec<Polygon>> {
    if solid.faces.is_none() {
        if solid.shape == PartShape::Cylinder && !precise {
            let ring: Vec<Vec3> = (0..CYLINDER_SIDES)
                .map(|side| {
                    let turn = f32::from(side) / f32::from(CYLINDER_SIDES);
                    let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
                    Vec3::new(0.0, cos, sin) * 0.5
                })
                .collect();
            if let Ok(hull) = faces_polygons(solid, &prism(&ring), BooleanKind::Union.method()) {
                return vec![hull];
            }
        }
        return vec![polygons.to_vec()];
    }
    let (min, max) = bounds(polygons);
    let (center, size) = ((min + max) * 0.5, max - min + DVec3::ONE);
    let around: Vec<Polygon> = (PartShape::Block.faces().into_iter().flatten())
        .filter_map(|face| {
            let corners: Vec<DVec3> = (face.iter())
                .map(|p| center + p.as_dvec3() * size)
                .collect();
            Polygon::new(&corners, 1, solid.color)
        })
        .collect();
    let mut tree = Node::default();
    tree.build(polygons.to_vec());
    let mut pieces = Vec::new();
    inside_cells(&tree, &around, &mut pieces);
    pieces
}

fn inside_cells(node: &Node, cell: &[Polygon], pieces: &mut Vec<Vec<Polygon>>) {
    let Some(plane) = node.plane else {
        return;
    };
    let (front, back) = split_cell(cell, plane);
    if let (Some(cell), Some(child)) = (front, &node.front) {
        inside_cells(child, &cell, pieces);
    }
    match (back, &node.back) {
        (Some(cell), Some(child)) => inside_cells(child, &cell, pieces),
        (Some(cell), None) => pieces.push(cell),
        (None, _) => {}
    }
}

fn intersect_cells(solids: &[Vec<Vec<Polygon>>]) -> Vec<Vec<Polygon>> {
    let mut all = Vec::new();
    for (index, solid) in solids.iter().enumerate().skip(1) {
        for piece in solid {
            let mut cells = solids[0].clone();
            for plane in solid_planes(piece) {
                cells = cells
                    .iter()
                    .filter_map(|cell| split_cell(cell, plane).1)
                    .collect();
            }
            for taken in solids[1..index].iter().flatten() {
                cells = outside(cells, &solid_planes(taken));
            }
            all.extend(cells);
        }
    }
    all
}

fn outside(mut remaining: Vec<Vec<Polygon>>, planes: &[Plane]) -> Vec<Vec<Polygon>> {
    let mut outside_all = Vec::new();
    for &plane in planes {
        let mut next = Vec::new();
        for cell in remaining {
            let (front, back) = split_cell(&cell, plane);
            outside_all.extend(front);
            next.extend(back);
        }
        remaining = next;
    }
    outside_all
}

fn subtract_cells(solids: &[Vec<Vec<Polygon>>]) -> Vec<Vec<Polygon>> {
    let mut cells = solids[0].clone();
    for piece in solids[1..].iter().flatten() {
        cells = outside(cells, &solid_planes(piece));
    }
    cells
}

fn solid_polygons(solid: &InputSolid, op: BooleanKind) -> Result<Vec<Polygon>, String> {
    solid_polygons_named(solid, op.method())
}

fn solid_polygons_named(solid: &InputSolid, method: &str) -> Result<Vec<Polygon>, String> {
    if let Some(faces) = &solid.faces {
        return Ok(faces
            .iter()
            .filter_map(|face| {
                let [a, b, c] = face.map(Vec3::as_dvec3);
                let normal = (b - a).cross(c - a).normalize_or_zero();
                let world = face.map(|p| {
                    (solid.frame)
                        .point_to_world_space(RVector3::new(p.x, p.y, p.z))
                        .0
                        .as_dvec3()
                });
                Polygon::new(&world, face_id(normal), solid.color)
            })
            .collect());
    }
    if solid.shape == PartShape::Cylinder && method == BooleanKind::Union.method() {
        let ring: Vec<Vec3> = [
            (3.0, 0.0),
            (3.0, 1.0),
            (3.0, 2.0),
            (3.0, 3.0),
            (2.0, 3.0),
            (1.0, 3.0),
        ]
        .into_iter()
        .map(|(y, z)| Vec3::new(0.0, y, z).normalize() * 0.5)
        .collect();
        let ring: Vec<Vec3> = (0..4)
            .flat_map(|turn| {
                (ring.iter()).map(move |&p| (0..turn).fold(p, |p, _| Vec3::new(0.0, -p.z, p.y)))
            })
            .collect();
        return faces_polygons(solid, &prism(&ring), method);
    }
    if solid.shape == PartShape::Ball && method == BooleanKind::Union.method() {
        return faces_polygons(solid, &ball(), method);
    }
    let faces = solid.shape.faces().ok_or_else(|| {
        format!(
            "GeometryService:{method} does not support curved {:?} geometry offline yet",
            solid.shape
        )
    })?;
    faces_polygons(solid, faces, method)
}

fn prism(ring: &[Vec3]) -> Vec<Vec<Vec3>> {
    let end = |x: f32, p: Vec3| Vec3::new(x, p.y, p.z);
    let mut faces: Vec<Vec<Vec3>> = (0..ring.len())
        .map(|i| {
            let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
            vec![end(-0.5, p), end(-0.5, q), end(0.5, q), end(0.5, p)]
        })
        .collect();
    faces.push(ring.iter().map(|&p| end(0.5, p)).collect());
    faces.push(ring.iter().rev().map(|&p| end(-0.5, p)).collect());
    faces
}

fn ball() -> Vec<[Vec3; 3]> {
    let step = |i: u8| f32::from(i) / f32::from(BALL_GRID) * 2.0 - 1.0;
    let mut triangles = Vec::with_capacity(BALL_FACES);
    for axis in 0..3 {
        for side in [-1.0_f32, 1.0] {
            let point = |i: u8, j: u8| {
                let mut p = Vec3::ZERO;
                p[axis] = side;
                p[(axis + 1) % 3] = step(i);
                p[(axis + 2) % 3] = step(j);
                p.normalize() * 0.5
            };
            for i in 0..BALL_GRID {
                for j in 0..BALL_GRID {
                    let mut q = [
                        point(i, j),
                        point(i + 1, j),
                        point(i + 1, j + 1),
                        point(i, j + 1),
                    ];
                    if side < 0.0 {
                        q.reverse();
                    }
                    let [a, b, c, d] = q;
                    let folds_in = (b - a).cross(c - a).dot(d - a) > 0.0;
                    triangles.extend(if folds_in {
                        [[b, c, d], [b, d, a]]
                    } else {
                        [[a, b, c], [a, c, d]]
                    });
                }
            }
        }
    }
    triangles
}

fn faces_polygons<F: AsRef<[Vec3]>>(
    solid: &InputSolid,
    faces: &[F],
    method: &str,
) -> Result<Vec<Polygon>, String> {
    let extent = solid.shape.extent(solid.size);
    if !extent.is_finite() || extent.min_element() <= 0.0 {
        return Err(format!(
            "GeometryService:{method} requires finite positive part sizes"
        ));
    }
    let rotation = solid.frame.rotation.as_dmat3();
    let position = solid.frame.position.as_dvec3();
    let mut out = Vec::with_capacity(faces.len());
    for face in faces {
        let face = face.as_ref();
        let mut local = Vec::with_capacity(face.len());
        let mut vertices = Vec::with_capacity(face.len());
        for &p in face {
            let l = DVec3::new(
                f64::from(p.x) * f64::from(extent.x),
                f64::from(p.y) * f64::from(extent.y),
                f64::from(p.z) * f64::from(extent.z),
            );
            local.push(l);
            vertices.push(position + rotation * l.as_vec3().as_dvec3());
        }
        let local_normal = newell_normal(&local).normalize_or_zero();
        let face = face_id(local_normal);
        let polygon = Polygon::new(&vertices, face, solid.color).ok_or_else(|| {
            format!("GeometryService:{method} encountered a degenerate part face")
        })?;
        out.push(polygon);
    }
    Ok(out)
}

fn hull_from(polygons: &[Polygon]) -> Hull {
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for poly in polygons {
        let mut ids = Vec::with_capacity(poly.vertices.len());
        for v in &poly.vertices {
            let point = [v.x as f32, v.y as f32, v.z as f32];
            let id = positions
                .iter()
                .position(|p| {
                    let d = Vec3::from_array(*p) - Vec3::from_array(point);
                    d.length_squared() <= 1e-8
                })
                .unwrap_or_else(|| {
                    positions.push(point);
                    positions.len() - 1
                });
            ids.push(id as u32);
        }
        for i in 1..ids.len().saturating_sub(1) {
            indices.extend_from_slice(&[ids[0], ids[i], ids[i + 1]]);
        }
    }
    Hull { positions, indices }
}

fn hull_centroid(hull: &Hull) -> DVec3 {
    let mut sum = DVec3::ZERO;
    for p in &hull.positions {
        sum += DVec3::new(f64::from(p[0]), f64::from(p[1]), f64::from(p[2]));
    }
    if hull.positions.is_empty() {
        DVec3::ZERO
    } else {
        sum / hull.positions.len() as f64
    }
}

fn split_bodies(polygons: Vec<Polygon>) -> Result<Vec<Vec<Polygon>>, &'static str> {
    let shells = contact::split_components(polygons);
    if shells.len() <= 1 {
        return Ok(shells);
    }
    let mut bodies = Vec::new();
    let mut cavities = Vec::new();
    for shell in shells {
        if signed_volume(&shell) < 0.0 {
            cavities.push(shell);
        } else {
            bodies.push(shell);
        }
    }
    if bodies.is_empty() {
        return Ok(cavities);
    }
    for cavity in cavities {
        let mut sum = DVec3::ZERO;
        let mut count = 0usize;
        for poly in &cavity {
            for v in &poly.vertices {
                sum += *v;
                count += 1;
            }
        }
        let probe = if count == 0 {
            DVec3::ZERO
        } else {
            sum / count as f64
        };
        let found = bodies
            .iter()
            .enumerate()
            .filter(|(_, body)| point_inside(body, probe))
            .min_by(|(_, a), (_, b)| signed_volume(a).abs().total_cmp(&signed_volume(b).abs()))
            .map(|(index, _)| index);
        let Some(index) = found else {
            return Err("could not attach a cavity shell to its solid");
        };
        bodies[index].extend(cavity);
    }
    Ok(bodies)
}

fn ray_triangle(origin: DVec3, dir: DVec3, a: DVec3, b: DVec3, c: DVec3) -> bool {
    let e1 = b - a;
    let e2 = c - a;
    let p = dir.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-12 {
        return false;
    }
    let inv = 1.0 / det;
    let tvec = origin - a;
    let u = tvec.dot(p) * inv;
    if !(-1e-9..=1.0 + 1e-9).contains(&u) {
        return false;
    }
    let q = tvec.cross(e1);
    let v = dir.dot(q) * inv;
    if v < -1e-9 || u + v > 1.0 + 1e-9 {
        return false;
    }
    let t = e2.dot(q) * inv;
    t > 1e-7
}

fn point_inside(polygons: &[Polygon], point: DVec3) -> bool {
    let directions = [
        DVec3::new(0.213, 0.487, 0.847).normalize(),
        DVec3::new(-0.732, 0.361, 0.575).normalize(),
        DVec3::new(0.559, -0.742, 0.371).normalize(),
    ];
    let mut votes = 0u32;
    for dir in directions {
        let mut hits = 0u32;
        for poly in polygons {
            for i in 1..poly.vertices.len().saturating_sub(1) {
                if ray_triangle(
                    point,
                    dir,
                    poly.vertices[0],
                    poly.vertices[i],
                    poly.vertices[i + 1],
                ) {
                    hits += 1;
                }
            }
        }
        if hits % 2 == 1 {
            votes += 1;
        }
    }
    votes >= 2
}

fn bounds(polygons: &[Polygon]) -> (DVec3, DVec3) {
    let mut min = DVec3::splat(f64::INFINITY);
    let mut max = DVec3::splat(f64::NEG_INFINITY);
    for poly in polygons {
        for v in &poly.vertices {
            min = min.min(*v);
            max = max.max(*v);
        }
    }
    (min, max)
}

fn triangle_count(polygons: &[Polygon]) -> u32 {
    polygons
        .iter()
        .map(|p| p.vertices.len().saturating_sub(2) as u32)
        .sum()
}

fn for_each_triangle(polygons: &[Polygon], mut f: impl FnMut(DVec3, DVec3, DVec3)) {
    for poly in polygons {
        for i in 1..poly.vertices.len().saturating_sub(1) {
            f(poly.vertices[0], poly.vertices[i], poly.vertices[i + 1]);
        }
    }
}

fn saved_mass(polygons: &[Polygon], method: &str) -> Result<SavedMass, String> {
    let mut volume = 0.0_f64;
    let mut first = [0.0_f64; 3];
    let mut second = [[0.0_f64; 3]; 3];
    for_each_triangle(polygons, |a, b, c| {
        let a = a.to_array();
        let b = b.to_array();
        let c = c.to_array();
        let det = a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0]);
        volume += det / 6.0;
        for i in 0..3 {
            first[i] += det * (a[i] + b[i] + c[i]) / 24.0;
            for j in 0..3 {
                let pairs = a[i] * a[j] + b[i] * b[j] + c[i] * c[j];
                let sum = (a[i] + b[i] + c[i]) * (a[j] + b[j] + c[j]);
                second[i][j] += det * (pairs + sum) / 120.0;
            }
        }
    });
    if volume < 0.0 {
        volume = -volume;
        for value in &mut first {
            *value = -*value;
        }
        for row in &mut second {
            for value in row {
                *value = -*value;
            }
        }
    }
    if !volume.is_finite() || volume <= 1e-8 {
        return Err(format!(
            "GeometryService:{method} produced no measurable solid volume"
        ));
    }
    let center = first.map(|c| c / volume);
    let about = |i: usize, j: usize| second[i][j] - volume * center[i] * center[j];
    let (xx, yy, zz) = (about(0, 0), about(1, 1), about(2, 2));
    Ok(SavedMass {
        volume: volume as f32,
        center: Vec3::new(center[0] as f32, center[1] as f32, center[2] as f32),
        inertia: [
            (yy + zz) as f32,
            -about(0, 1) as f32,
            -about(0, 2) as f32,
            (xx + zz) as f32,
            -about(1, 2) as f32,
            (xx + yy) as f32,
        ],
    })
}

fn encode_mesh(polygons: &[Polygon]) -> Vec<u8> {
    let vertex_count: usize = polygons.iter().map(|p| p.vertices.len()).sum();
    let mut bytes = b"CSGMDL".to_vec();
    bytes.extend_from_slice(&2u32.to_le_bytes());
    bytes.extend_from_slice(&[0u8; 32]);
    bytes.extend_from_slice(&(vertex_count as u32).to_le_bytes());
    bytes.extend_from_slice(&84u32.to_le_bytes());
    let mut indices = Vec::new();
    let mut offset = 0u32;
    for poly in polygons {
        let n = poly.normal;
        let dominant = if n.x.abs() >= n.y.abs() && n.x.abs() >= n.z.abs() {
            0
        } else if n.y.abs() >= n.z.abs() {
            1
        } else {
            2
        };
        for v in &poly.vertices {
            let p = [v.x as f32, v.y as f32, v.z as f32];
            for value in p {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
            for value in [n.x as f32, n.y as f32, n.z as f32] {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
            bytes.extend_from_slice(&[poly.color[0], poly.color[1], poly.color[2], 255]);
            bytes.extend_from_slice(&poly.face.to_le_bytes());
            let (u, vv) = match dominant {
                0 => (p[2], p[1]),
                1 => (p[0], p[2]),
                _ => (p[0], p[1]),
            };
            bytes.extend_from_slice(&u.to_le_bytes());
            bytes.extend_from_slice(&vv.to_le_bytes());
            bytes.extend_from_slice(&[0u8; 44]);
        }
        for i in 1..poly.vertices.len().saturating_sub(1) {
            indices.extend_from_slice(&[offset, offset + i as u32, offset + i as u32 + 1]);
        }
        offset += poly.vertices.len() as u32;
    }
    bytes.extend_from_slice(&(indices.len() as u32).to_le_bytes());
    for index in indices {
        bytes.extend_from_slice(&index.to_le_bytes());
    }
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte ^= MESH_KEY[i % MESH_KEY.len()];
    }
    bytes
}

fn encode_collision(polygons: &[Polygon], hulls: &[Hull], method: &str) -> Result<Vec<u8>, String> {
    let mass = saved_mass(polygons, method)?;
    let mut bytes = b"CSGPHS".to_vec();
    bytes.extend_from_slice(&7u32.to_le_bytes());
    bytes.push(2);
    let header = [
        mass.volume,
        mass.center.x,
        mass.center.y,
        mass.center.z,
        mass.inertia[0],
        mass.inertia[1],
        mass.inertia[2],
        mass.inertia[3],
        mass.inertia[4],
        mass.inertia[5],
    ];
    for value in header {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    for hull in hulls {
        push_hull(&mut bytes, hull);
    }
    Ok(bytes)
}

fn push_hull(bytes: &mut Vec<u8>, h: &Hull) {
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&[0u8; 16]);
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&[0u8; 12]);
    bytes.extend_from_slice(&1f32.to_le_bytes());
    bytes.extend_from_slice(&(h.positions.len() as u32 * 3).to_le_bytes());
    bytes.extend_from_slice(&4u32.to_le_bytes());
    for f in h.positions.iter().flatten() {
        bytes.extend_from_slice(&f.to_le_bytes());
    }
    bytes.extend_from_slice(&(h.indices.len() as u32).to_le_bytes());
    for index in &h.indices {
        bytes.extend_from_slice(&index.to_le_bytes());
    }
}

fn piece(polygons: &[Polygon], hulls: &[Hull], method: &str) -> Result<SolidPiece, String> {
    let (min, max) = bounds(polygons);
    if !min.is_finite() || !max.is_finite() {
        return Err(format!(
            "GeometryService:{method} produced non-finite bounds"
        ));
    }
    let mesh = encode_mesh(polygons);
    let collision = encode_collision(polygons, hulls, method)?;
    let triangles = triangle_count(polygons);
    Ok(SolidPiece {
        min,
        max,
        mesh,
        collision,
        triangles,
    })
}

fn dedup_points(points: &[DVec3], eps: f64) -> Vec<DVec3> {
    let eps_sq = eps * eps;
    let mut out: Vec<DVec3> = Vec::with_capacity(points.len());
    for &point in points {
        if out.iter().all(|seen| seen.distance_squared(point) > eps_sq) {
            out.push(point);
        }
    }
    out
}

fn point_bounds(points: &[DVec3]) -> (DVec3, DVec3) {
    let mut min = DVec3::splat(f64::INFINITY);
    let mut max = DVec3::splat(f64::NEG_INFINITY);
    for &point in points {
        min = min.min(point);
        max = max.max(point);
    }
    (min, max)
}

fn transform_points(points: &[DVec3], frame: CFrame) -> Vec<DVec3> {
    let rotation = frame.rotation;
    let x = DVec3::new(
        f64::from(rotation.x_axis.x),
        f64::from(rotation.x_axis.y),
        f64::from(rotation.x_axis.z),
    );
    let y = DVec3::new(
        f64::from(rotation.y_axis.x),
        f64::from(rotation.y_axis.y),
        f64::from(rotation.y_axis.z),
    );
    let z = DVec3::new(
        f64::from(rotation.z_axis.x),
        f64::from(rotation.z_axis.y),
        f64::from(rotation.z_axis.z),
    );
    let position = DVec3::new(
        f64::from(frame.position.x),
        f64::from(frame.position.y),
        f64::from(frame.position.z),
    );
    points
        .iter()
        .map(|point| position + x * point.x + y * point.y + z * point.z)
        .collect()
}

fn convex_hull(points: &[DVec3], color: [u8; 4], method: &str) -> Result<Vec<Polygon>, String> {
    let (min, max) = point_bounds(points);
    let extent = (max - min).length();
    let max_abs = points
        .iter()
        .map(|point| point.abs().max_element())
        .fold(0.0_f64, f64::max);
    let scale = extent.max(max_abs);
    if !scale.is_finite() || scale <= 0.0 {
        return Err(format!(
            "GeometryService:{method} could not build a finite convex hull"
        ));
    }
    let eps = scale * 1e-8;
    let points = dedup_points(points, eps * 4.0);
    if points.len() < 4 {
        return Err(format!(
            "GeometryService:{method} requires a non-degenerate convex hull"
        ));
    }
    let mut planes: Vec<Plane> = Vec::new();
    let count = points.len();
    for i in 0..count {
        for j in (i + 1)..count {
            for k in (j + 1)..count {
                let raw = (points[j] - points[i]).cross(points[k] - points[i]);
                let area2 = raw.length();
                if area2 <= eps * scale {
                    continue;
                }
                let normal = raw / area2;
                let w = normal.dot(points[i]);
                let mut min_s = f64::INFINITY;
                let mut max_s = f64::NEG_INFINITY;
                for &point in &points {
                    let side = normal.dot(point) - w;
                    min_s = min_s.min(side);
                    max_s = max_s.max(side);
                }
                let (outward, offset) = if max_s <= eps && min_s >= -eps {
                    continue;
                } else if min_s >= -eps && max_s > eps {
                    (-normal, -w)
                } else if max_s <= eps && min_s < -eps {
                    (normal, w)
                } else {
                    continue;
                };
                if planes.iter().any(|plane| {
                    plane.normal.dot(outward) >= 1.0 - 1e-9
                        && (plane.w - offset).abs() <= eps * 16.0
                }) {
                    continue;
                }
                planes.push(Plane {
                    normal: outward,
                    w: offset,
                });
            }
        }
    }
    if planes.len() < 4 {
        return Err(format!(
            "GeometryService:{method} could not build a closed convex hull"
        ));
    }
    let mut polygons = Vec::with_capacity(planes.len());
    for plane in planes {
        let on_plane: Vec<DVec3> = points
            .iter()
            .copied()
            .filter(|point| (plane.normal.dot(*point) - plane.w).abs() <= eps * 4.0)
            .collect();
        let on_plane = dedup_points(&on_plane, eps * 4.0);
        if on_plane.len() < 3 {
            continue;
        }
        let helper = if plane.normal.x.abs() < 0.9 {
            DVec3::X
        } else {
            DVec3::Y
        };
        let u = plane.normal.cross(helper).normalize();
        let v = plane.normal.cross(u);
        let mut coords: Vec<(f64, f64, DVec3)> = on_plane
            .iter()
            .map(|point| {
                let offset = *point - plane.normal * plane.w;
                (offset.dot(u), offset.dot(v), *point)
            })
            .collect();
        coords.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let mut unique: Vec<(f64, f64, DVec3)> = Vec::with_capacity(coords.len());
        for item in coords {
            if unique.last().is_none_or(|last| {
                let dx = last.0 - item.0;
                let dy = last.1 - item.1;
                dx * dx + dy * dy > eps * eps * 16.0
            }) {
                unique.push(item);
            }
        }
        if unique.len() < 3 {
            continue;
        }
        let turn = |a: &(f64, f64, DVec3), b: &(f64, f64, DVec3), c: &(f64, f64, DVec3)| {
            (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
        };
        let collinear = eps * scale * 4.0;
        let mut ring: Vec<(f64, f64, DVec3)> = Vec::with_capacity(unique.len() + 1);
        for point in &unique {
            while ring.len() >= 2
                && turn(&ring[ring.len() - 2], &ring[ring.len() - 1], point) <= collinear
            {
                ring.pop();
            }
            ring.push(*point);
        }
        let lower = ring.len();
        for point in unique.iter().rev().skip(1) {
            while ring.len() > lower
                && turn(&ring[ring.len() - 2], &ring[ring.len() - 1], point) <= collinear
            {
                ring.pop();
            }
            ring.push(*point);
        }
        ring.pop();
        if ring.len() < 3 {
            continue;
        }
        let mut vertices: Vec<DVec3> = ring.into_iter().map(|item| item.2).collect();
        if newell_normal(&vertices).dot(plane.normal) < 0.0 {
            vertices.reverse();
        }
        if let Some(polygon) = Polygon::with_plane(
            &vertices,
            plane.normal,
            plane.w,
            face_id(plane.normal),
            color,
        ) {
            polygons.push(polygon);
        }
    }
    if polygons.len() < 4 {
        return Err(format!(
            "GeometryService:{method} could not build convex hull faces"
        ));
    }
    let volume = signed_volume(&polygons);
    if !volume.is_finite() || volume.abs() <= CELL_VOLUME_EPS {
        return Err(format!(
            "GeometryService:{method} produced no measurable convex hull volume"
        ));
    }
    if volume < 0.0 {
        for polygon in &mut polygons {
            polygon.flip();
        }
    }
    Ok(polygons)
}

pub fn sweep(solid: &InputSolid, frames: &[CFrame], method: &str) -> Result<SolidPiece, String> {
    if frames.is_empty() {
        return Err(format!(
            "GeometryService:{method} requires at least one CFrame"
        ));
    }
    let base = solid_polygons_named(solid, method)?;
    let raw_points: Vec<DVec3> = base
        .iter()
        .flat_map(|polygon| polygon.vertices.iter().copied())
        .collect();
    let (base_min, base_max) = point_bounds(&raw_points);
    let base_scale = (base_max - base_min).length().max(1e-6);
    let base_points = dedup_points(&raw_points, base_scale * 1e-8 * 4.0);
    let mut hull_polygons = Vec::new();
    if frames.len() == 1 {
        let points = transform_points(&base_points, frames[0]);
        hull_polygons.push(convex_hull(&points, solid.color, method)?);
    } else {
        for pair in frames.windows(2) {
            let mut points = transform_points(&base_points, pair[0]);
            points.extend(transform_points(&base_points, pair[1]));
            let (min, max) = point_bounds(&points);
            let scale = (max - min).length().max(1e-6);
            let points = dedup_points(&points, scale * 1e-8 * 4.0);
            hull_polygons.push(convex_hull(&points, solid.color, method)?);
        }
    }
    let hulls: Vec<Hull> = hull_polygons
        .iter()
        .map(|polygon| hull_from(polygon))
        .collect();
    let mut combined = hull_polygons.remove(0);
    for hull in hull_polygons {
        combined = union_pair(combined, hull);
    }
    if combined.is_empty() {
        return Err(format!("GeometryService:{method} produced no geometry"));
    }
    if signed_volume(&combined).abs() <= CELL_VOLUME_EPS {
        return Err(format!(
            "GeometryService:{method} produced no solid geometry"
        ));
    }
    piece(&combined, &hulls, method)
}

fn union(solids: &[InputSolid], split_apart: bool) -> Result<Vec<SolidPiece>, String> {
    boolean(BooleanKind::Union, solids, split_apart, false)
}

fn intersect(solids: &[InputSolid], split_apart: bool) -> Result<Vec<SolidPiece>, String> {
    boolean(BooleanKind::Intersect, solids, split_apart, false)
}

fn subtract(solids: &[InputSolid], split_apart: bool) -> Result<Vec<SolidPiece>, String> {
    boolean(BooleanKind::Subtract, solids, split_apart, false)
}

fn too_complex(op: BooleanKind) -> String {
    format!(
        "GeometryService:{} mesh geometry is too complex to {} offline",
        op.method(),
        op.verb()
    )
}

fn is_costly(solid: &InputSolid) -> bool {
    solid.faces.is_some() || is_curved(solid)
}

fn boolean(
    op: BooleanKind,
    solids: &[InputSolid],
    split_apart: bool,
    precise: bool,
) -> Result<Vec<SolidPiece>, String> {
    if !solids.iter().any(is_costly) {
        return combine(op, solids, split_apart, precise);
    }
    let faces: usize = (solids.iter())
        .map(|solid| match &solid.faces {
            Some(faces) => faces.len(),
            None if is_cylinder(solid) => CYLINDER_FACES,
            None if is_curved(solid) => BALL_FACES,
            None => 6,
        })
        .sum();
    if faces > MESH_INPUT_FACES {
        return Err(too_complex(op));
    }
    let _budget = Budget::of(MESH_WORK);
    let result = combine(op, solids, split_apart, precise);
    if WORK_LEFT.get() == Some(0) {
        return Err(too_complex(op));
    }
    result
}

fn joined_block_surface(solids: &[InputSolid], polygons: &[Vec<Polygon>]) -> Option<Vec<Polygon>> {
    let [first, second] = solids else {
        return None;
    };
    if first.color != second.color
        || solids.iter().any(|solid| {
            solid.faces.is_some()
                || solid.shape != PartShape::Block
                || solid.frame.rotation != CFrame::IDENTITY.rotation
        })
    {
        return None;
    }
    let (lo, hi) = bounds(&polygons[0]);
    let (other_lo, other_hi) = bounds(&polygons[1]);
    let axis = (0..3).find(|&axis| {
        (hi[axis] == other_lo[axis] || lo[axis] == other_hi[axis])
            && (0..3)
                .filter(|&side| side != axis)
                .all(|side| lo[side] == other_lo[side] && hi[side] == other_hi[side])
    })?;
    let (seam, outer) = if hi[axis] == other_lo[axis] {
        (hi[axis], other_hi[axis])
    } else {
        (lo[axis], other_lo[axis])
    };
    polygons[0]
        .iter()
        .map(|polygon| {
            let mut vertices = polygon.vertices.clone();
            for vertex in &mut vertices {
                if vertex[axis] == seam {
                    vertex[axis] = outer;
                }
            }
            Polygon::new(&vertices, polygon.face, polygon.color)
        })
        .collect()
}

fn combine(
    op: BooleanKind,
    solids: &[InputSolid],
    split_apart: bool,
    precise: bool,
) -> Result<Vec<SolidPiece>, String> {
    if solids.is_empty() {
        return Err(format!(
            "GeometryService:{} requires at least one part to {}",
            op.method(),
            op.verb()
        ));
    }
    let mut polygons_by_solid = Vec::with_capacity(solids.len());
    let mut pieces_by_solid = Vec::with_capacity(solids.len());
    for solid in solids {
        let polygons = solid_polygons(solid, op)?;
        pieces_by_solid.push(convex_pieces(solid, &polygons, precise));
        polygons_by_solid.push(polygons);
    }
    let joined_surface = if op == BooleanKind::Union {
        joined_block_surface(solids, &polygons_by_solid)
    } else {
        None
    };
    let single_piece = |polygons: &[Polygon], hulls: &[Hull]| {
        let mut result = piece(polygons, hulls, op.method())?;
        if let Some(surface) = &joined_surface {
            result.mesh = encode_mesh(surface);
            result.triangles = triangle_count(surface);
        }
        Ok::<_, String>(vec![result])
    };
    let mut hulls: Vec<Hull> = (pieces_by_solid.iter().flatten())
        .map(|piece| hull_from(piece))
        .collect();
    if op == BooleanKind::Union {
        polygons_by_solid = without_enclosed(solids, polygons_by_solid);
    }
    let ball = (solids.iter()).any(|solid| solid.faces.is_none() && solid.shape == PartShape::Ball);
    let mut combined = polygons_by_solid.remove(0);
    if op == BooleanKind::Intersect {
        polygons_by_solid = polygons_by_solid
            .into_iter()
            .reduce(union_pair)
            .into_iter()
            .collect();
    }
    for polygons in polygons_by_solid {
        combined = match op {
            BooleanKind::Union if ball => {
                cut::union(&combined, &polygons).unwrap_or_else(|| union_pair(combined, polygons))
            }
            BooleanKind::Union => union_pair(combined, polygons),
            BooleanKind::Intersect => intersect_pair(combined, polygons),
            BooleanKind::Subtract => subtract_pair(combined, polygons),
        };
    }
    if combined.is_empty() {
        if op == BooleanKind::Union {
            return Err("GeometryService:UnionAsync produced no geometry".into());
        }
        return Ok(Vec::new());
    }
    if triangle_count(&combined) > MESH_OUTPUT_TRIANGLES && solids.iter().any(is_costly) {
        return Err(too_complex(op));
    }
    if op != BooleanKind::Union && signed_volume(&combined).abs() <= CELL_VOLUME_EPS {
        return Ok(Vec::new());
    }
    if op != BooleanKind::Union {
        let cells = match op {
            BooleanKind::Intersect => intersect_cells(&pieces_by_solid),
            BooleanKind::Subtract => subtract_cells(&pieces_by_solid),
            BooleanKind::Union => unreachable!(),
        };
        hulls = cells.iter().map(|cell| hull_from(cell)).collect();
        if hulls.is_empty() {
            return Err(format!(
                "GeometryService:{} produced no collision hulls",
                op.method()
            ));
        }
    }
    if !split_apart {
        return single_piece(&combined, &hulls);
    }
    let groups =
        split_bodies(combined).map_err(|e| format!("GeometryService:{} {e}", op.method()))?;
    if groups.len() <= 1 {
        let group = groups.into_iter().next().unwrap_or_default();
        return single_piece(&group, &hulls);
    }
    assign_hulls(groups, hulls, op.method())?
        .into_iter()
        .map(|(group, hulls)| piece(&group, &hulls, op.method()))
        .collect()
}

fn is_cylinder(solid: &InputSolid) -> bool {
    solid.faces.is_none() && solid.shape == PartShape::Cylinder
}

fn is_curved(solid: &InputSolid) -> bool {
    solid.faces.is_none() && matches!(solid.shape, PartShape::Cylinder | PartShape::Ball)
}

fn strictly_inside(inner: &[Polygon], outer: &[Polygon]) -> bool {
    outer.iter().all(|face| {
        (inner.iter().flat_map(|p| &p.vertices)).all(|v| face.normal.dot(*v) - face.w < -EPS)
    })
}

fn without_enclosed(solids: &[InputSolid], polygons: Vec<Vec<Polygon>>) -> Vec<Vec<Polygon>> {
    let curved: Vec<usize> = (0..solids.len())
        .filter(|&i| is_curved(&solids[i]))
        .collect();
    if curved.is_empty() {
        return polygons;
    }
    let kept: Vec<bool> = (polygons.iter().enumerate())
        .map(|(i, inner)| {
            !curved.iter().any(|&j| {
                j != i
                    && spend(inner.len() + polygons[j].len())
                    && strictly_inside(inner, &polygons[j])
            })
        })
        .collect();
    (polygons.into_iter().zip(kept))
        .filter_map(|(polygons, kept)| kept.then_some(polygons))
        .collect()
}

type Solid = (Vec<Polygon>, Vec<Hull>);

fn assign_hulls(
    groups: Vec<Vec<Polygon>>,
    hulls: Vec<Hull>,
    method: &str,
) -> Result<Vec<Solid>, String> {
    let mut assigned: Vec<Vec<Hull>> = vec![Vec::new(); groups.len()];
    for hull in hulls {
        let centroid = hull_centroid(&hull);
        let found = groups.iter().position(|group| {
            let (min, max) = bounds(group);
            min.cmple(centroid).all() && max.cmpge(centroid).all() && point_inside(group, centroid)
        });
        let Some(index) = found else {
            return Err(format!(
                "GeometryService:{method} could not match a hull to its solid"
            ));
        };
        assigned[index].push(hull);
    }
    Ok(groups.into_iter().zip(assigned).collect())
}

const FRAGMENT: &str = "FragmentAsync";

fn bisected(cell: &[Polygon], site: DVec3, other: DVec3) -> Option<Vec<Polygon>> {
    let normal = (other - site).normalize();
    let w = normal.dot((site + other) * 0.5);
    split_cell(cell, Plane { normal, w }).1
}

fn shares_face(cell: &[Polygon], site: DVec3, other: DVec3) -> bool {
    let normal = (other - site).normalize();
    let w = normal.dot((site + other) * 0.5);
    cell.iter()
        .any(|p| p.normal.distance(normal) <= 1e-4 && (p.w - w).abs() <= 1e-4)
}

pub fn fragment(
    solid: &InputSolid,
    sites: &[(usize, DVec3)],
    split_apart: bool,
) -> Result<Vec<(usize, SolidPiece)>, String> {
    let base = solid_polygons_named(solid, FRAGMENT)?;
    let mut distinct: Vec<(usize, DVec3)> = Vec::with_capacity(sites.len());
    for &(group, site) in sites {
        if distinct
            .iter()
            .all(|(_, s)| s.distance_squared(site) > TOUCH_EPS_SQ)
        {
            distinct.push((group, site));
        }
    }
    let mut cells: Vec<(usize, DVec3, Vec<Polygon>)> = Vec::new();
    for (index, &(group, site)) in distinct.iter().enumerate() {
        let mut cell = Some(base.clone());
        for (other, &(_, neighbor)) in distinct.iter().enumerate() {
            if other != index {
                cell = cell.and_then(|cell| bisected(&cell, site, neighbor));
            }
        }
        if let Some(cell) = cell {
            cells.push((group, site, cell));
        }
    }
    cells.sort_by_key(|(group, ..)| *group);
    let mut body: Vec<usize> = (0..cells.len()).collect();
    for i in 0..cells.len() {
        for j in (i + 1)..cells.len() {
            let ((gi, si, ci), (gj, sj, cj)) = (&cells[i], &cells[j]);
            if gi != gj
                || (split_apart && !(shares_face(ci, *si, *sj) && shares_face(cj, *sj, *si)))
            {
                continue;
            }
            let (from, to) = (body[j], body[i]);
            for entry in &mut body {
                if *entry == from {
                    *entry = to;
                }
            }
        }
    }
    let mut out = Vec::new();
    for first in 0..cells.len() {
        if body[first] != first {
            continue;
        }
        let mut members = (first..cells.len()).filter(|&i| body[i] == first);
        let mut combined = cells[first].2.clone();
        let mut hulls = vec![hull_from(&combined)];
        members.next();
        for member in members {
            hulls.push(hull_from(&cells[member].2));
            combined = union_pair(combined, cells[member].2.clone());
        }
        out.push((cells[first].0, piece(&combined, &hulls, FRAGMENT)?));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rook_content::decode::mesh::Mesh;
    use rook_content::decode::mesh::union::physics;
    use rook_types::SavedCollision;

    fn solid(position: Vec3, size: Vec3) -> InputSolid {
        InputSolid {
            shape: PartShape::Block,
            frame: CFrame::from_position(position),
            size,
            color: [200, 100, 50, 255],
            faces: None,
        }
    }

    fn volume(polygons: &[Polygon]) -> f64 {
        let mut volume = 0.0;
        for_each_triangle(polygons, |a, b, c| {
            let a = a.to_array();
            let b = b.to_array();
            let c = c.to_array();
            volume += a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                + a[2] * (b[0] * c[1] - b[1] * c[0]);
        });
        volume.abs() / 6.0
    }

    fn polygons_of(solid: &InputSolid) -> Vec<Polygon> {
        solid_polygons(solid, BooleanKind::Union).unwrap()
    }

    #[test]
    fn concave_faces_keep_their_hole_in_collision() {
        let cut = solid(Vec3::new(0.0, 1.0, 0.0), Vec3::new(2.0, 3.0, 6.0));
        let body = solid(Vec3::ZERO, Vec3::new(6.0, 4.0, 4.0));
        let mut faces = Vec::new();
        for_each_triangle(
            &subtract_pair(polygons_of(&body), polygons_of(&cut)),
            |a, b, c| faces.push([a, b, c].map(DVec3::as_vec3)),
        );
        let slot = InputSolid {
            faces: Some(faces),
            ..body
        };
        let block = solid(Vec3::ZERO, Vec3::splat(4.0));
        for (kind, solids, expected) in [
            (BooleanKind::Union, vec![slot.clone()], 76.0),
            (
                BooleanKind::Intersect,
                vec![block.clone(), slot.clone()],
                44.0,
            ),
            (BooleanKind::Subtract, vec![block, slot], 20.0),
        ] {
            let pieces = kind.run(&solids, false).unwrap();
            let (hulls, mass) = collision(&pieces[0]);
            for hull in &hulls {
                let points: Vec<Vec3> = hull.positions.iter().copied().map(Vec3::from).collect();
                for face in hull.indices.as_chunks::<3>().0 {
                    let [a, b, c] = face.map(|i| points[i as usize]);
                    let normal = (b - a).cross(c - a).normalize_or_zero();
                    assert!(points.iter().all(|p| normal.dot(*p - a) < 1e-3), "{kind:?}");
                }
            }
            let covered: f64 = hulls.iter().map(hull_volume).sum();
            assert!((covered - expected).abs() < 1e-3, "{kind:?} {covered}");
            assert!((f64::from(mass.volume) - expected).abs() < 1e-3, "{kind:?}");
        }
    }

    fn mesh(polygons: &[Polygon]) -> InputSolid {
        let mut faces = Vec::new();
        for_each_triangle(polygons, |a, b, c| {
            faces.push([a, b, c].map(DVec3::as_vec3))
        });
        InputSolid {
            faces: Some(faces),
            ..solid(Vec3::ZERO, Vec3::ONE)
        }
    }

    fn comb(teeth: u8, across: bool) -> InputSolid {
        let width = f32::from(teeth) * 2.0;
        let turned = |v: Vec3| if across { Vec3::new(v.z, v.y, v.x) } else { v };
        let body = solid(Vec3::ZERO, Vec3::new(width, 4.0, width));
        let mut polygons = polygons_of(&body);
        for tooth in 0..teeth {
            let x = f32::from(tooth) * 2.0 - width / 2.0 + 0.5;
            let cut = solid(
                turned(Vec3::new(x, 1.0, 0.0)),
                turned(Vec3::new(1.0, 3.0, width + 2.0)),
            );
            polygons = subtract_pair(polygons, polygons_of(&cut));
        }
        mesh(&polygons)
    }

    fn burr(spokes: u8) -> InputSolid {
        let spoke = |i: u8| {
            let turn = f32::from(i) * 2.399;
            let mut spoke = solid(Vec3::ZERO, Vec3::new(8.0, 2.0, 2.0));
            spoke.frame.rotation =
                glam::Mat3::from_rotation_y(turn) * glam::Mat3::from_rotation_x(turn * 0.7);
            polygons_of(&spoke)
        };
        let polygons = (1..spokes).fold(spoke(0), |all, i| union_pair(all, spoke(i)));
        mesh(&polygons)
    }

    #[test]
    fn mesh_booleans_past_their_budget_fail_and_leave_none_behind() {
        let block = solid(Vec3::ZERO, Vec3::splat(7.0));
        let many = InputSolid {
            faces: Some(vec![[Vec3::ZERO, Vec3::X, Vec3::Y]; MESH_INPUT_FACES + 1]),
            ..block
        };
        for (case, kind, solids) in [
            ("input faces", BooleanKind::Union, vec![many]),
            ("work", BooleanKind::Subtract, vec![block, burr(12)]),
            (
                "output triangles",
                BooleanKind::Intersect,
                vec![comb(32, false), comb(32, true)],
            ),
        ] {
            let error = kind.run(&solids, true).err().unwrap_or_default();
            assert!(error.contains("too complex"), "{case}: {error}");
        }
        let unwound = std::panic::catch_unwind(|| {
            let _budget = Budget::of(8);
            panic!("unwinding out of a budget");
        });
        assert!(unwound.is_err());
        assert_eq!(WORK_LEFT.get(), None);
    }

    #[test]
    fn a_block_union_is_whole_however_much_work_came_before() {
        spend(usize::MAX - 8);
        let a = solid(Vec3::ZERO, Vec3::splat(4.0));
        let b = solid(Vec3::splat(2.0), Vec3::splat(4.0));
        let pieces = BooleanKind::Union.run(&[a, b], false).unwrap();
        let (hulls, mass) = collision(&pieces[0]);
        assert_eq!(hulls.len(), 2);
        assert!((mass.volume - 120.0).abs() < 1e-3, "{mass:?}");
    }

    #[test]
    fn overlapping_cubes_are_a_real_union() {
        let a = solid(Vec3::ZERO, Vec3::splat(4.0));
        let b = solid(Vec3::new(2.0, 2.0, 2.0), Vec3::splat(4.0));
        let polygons = union_pair(polygons_of(&a), polygons_of(&b));
        assert!((volume(&polygons) - 120.0).abs() < 1e-3);
        let (min, max) = bounds(&polygons);
        assert!((min - DVec3::splat(-2.0)).length() < 1e-4);
        assert!((max - DVec3::splat(4.0)).length() < 1e-4);
    }

    #[test]
    fn fixture_union_is_decodable_and_has_real_mass() {
        let a = solid(Vec3::new(0.0, 90.0, 0.0), Vec3::splat(4.0));
        let b = solid(Vec3::new(2.0, 90.0, 0.0), Vec3::splat(4.0));
        let main = a.frame;
        let mut local_a = a;
        let mut local_b = b;
        local_a.frame = main.inverse() * local_a.frame;
        local_b.frame = main.inverse() * local_b.frame;
        let pieces = union(&[local_a, local_b], false).unwrap();
        assert_eq!(pieces.len(), 1);
        let piece = &pieces[0];
        assert!((piece.max - piece.min - DVec3::new(6.0, 4.0, 4.0)).length() < 1e-4);
        let mesh = Mesh::decode(&piece.mesh).unwrap();
        assert!((mesh.bounds().1[0] - mesh.bounds().0[0] - 6.0).abs() < 1e-4);
        assert_eq!(piece.triangles as usize, mesh.indices.len() / 3);
        let saved = physics::decode(&piece.collision).unwrap();
        let SavedCollision::Hulls { hulls, mass } = saved else {
            panic!("expected hulls");
        };
        assert_eq!(hulls.len(), 2);
        assert!((mass.volume - 96.0).abs() < 1e-3, "{mass:?}");
        assert!(
            (mass.center - Vec3::new(1.0, 0.0, 0.0)).length() < 1e-3,
            "{mass:?}"
        );
    }

    #[test]
    fn wedge_and_block_keep_their_real_volumes() {
        let block = solid(Vec3::new(-3.0, 0.0, 0.0), Vec3::splat(2.0));
        let wedge = InputSolid {
            shape: PartShape::Wedge,
            frame: CFrame::from_position(Vec3::ZERO),
            size: Vec3::splat(2.0),
            color: [255, 255, 255, 255],
            faces: None,
        };
        let pieces = union(&[block, wedge], false).unwrap();
        assert_eq!(pieces.len(), 1);
        let SavedCollision::Hulls { hulls, mass } = physics::decode(&pieces[0].collision).unwrap()
        else {
            panic!("expected hulls");
        };
        assert_eq!(hulls.len(), 2);
        assert!((mass.volume - 12.0).abs() < 1e-3, "{mass:?}");
        let extent = pieces[0].max - pieces[0].min;
        assert!(
            (extent - DVec3::new(5.0, 2.0, 2.0)).length() < 1e-3,
            "{extent}"
        );
    }

    #[test]
    fn disjoint_solids_split_into_two_pieces() {
        let a = solid(Vec3::ZERO, Vec3::splat(2.0));
        let b = solid(Vec3::new(10.0, 0.0, 0.0), Vec3::splat(2.0));
        let pieces = union(&[a, b], true).unwrap();
        assert_eq!(pieces.len(), 2);
        assert!((pieces[0].max - pieces[0].min - DVec3::splat(2.0)).length() < 1e-4);
        assert!((pieces[1].max - pieces[1].min - DVec3::splat(2.0)).length() < 1e-4);
    }

    #[test]
    fn a_cylinder_union_around_a_hidden_block_keeps_its_own_surface() {
        for diameter in [1.0_f32, 4.0, 12.0, 40.0] {
            let parts = [
                shaped(
                    PartShape::Cylinder,
                    Vec3::ZERO,
                    Vec3::new(2.0, diameter, diameter),
                ),
                solid(Vec3::ZERO, Vec3::splat(0.2)),
            ];
            let piece = &union(&parts, false).unwrap()[0];
            assert_eq!(piece.triangles, 92);
            let (hulls, mass) = collision(piece);
            let ratio = f64::from(mass.volume) / f64::from(2.0 * diameter * diameter);
            assert!((ratio - 0.775_461).abs() < 1e-6);
            let mesh = Mesh::decode(&piece.mesh).unwrap();
            let apothems = [&mesh.positions, &hulls[0].positions].map(|positions| {
                (0..1440_u16)
                    .map(|step| (f32::from(step) * 0.25).to_radians().sin_cos())
                    .map(|(sin, cos)| {
                        (positions.iter())
                            .map(|p| p[1] * cos + p[2] * sin)
                            .fold(0.0_f32, f32::max)
                    })
                    .fold(f32::MAX, f32::min)
                    / (diameter / 2.0)
            });
            assert!((apothems[0] - 0.987_087).abs() < 5e-4);
            assert!((apothems[1] - 0.991_445).abs() < 1e-5);
        }
    }

    #[test]
    fn too_many_cylinders_are_refused_as_too_complex() {
        let parts: Vec<InputSolid> = (0..200_u8)
            .map(|i| {
                let at = Vec3::new(3.0 * f32::from(i), 0.0, 0.0);
                shaped(PartShape::Cylinder, at, Vec3::splat(2.0))
            })
            .collect();
        assert!(union(&parts, false).unwrap_err().contains("too complex"));
    }

    #[test]
    fn a_ball_union_is_the_hull_of_a_six_by_six_cube_sphere() {
        for diameter in [1.0_f32, 12.0, 100.0] {
            let parts = [
                shaped(PartShape::Ball, Vec3::ZERO, Vec3::splat(diameter)),
                solid(Vec3::ZERO, Vec3::splat(0.2)),
            ];
            let piece = &union(&parts, false).unwrap()[0];
            assert_eq!(piece.triangles, 432);
            let (hulls, mass) = collision(piece);
            assert_eq!(hulls[0].positions.len(), 218);
            let cube = f64::from(diameter).powi(3);
            assert!((f64::from(mass.volume) / cube - 0.507_284_9).abs() < 3e-7);
            assert!((hull_volume(&hulls[0]).abs() / cube - 0.507_284_9).abs() < 3e-7);
            assert!(mass.center.length() < 1e-6 * diameter);
        }
    }

    #[test]
    fn a_ball_cut_by_a_block_keeps_half_of_its_volume_outside() {
        let parts = [
            shaped(PartShape::Ball, Vec3::ZERO, Vec3::splat(4.0)),
            solid(Vec3::new(2.0, 0.0, 0.0), Vec3::new(4.0, 6.0, 6.0)),
        ];
        let piece = &union(&parts, false).unwrap()[0];
        let volume = f64::from(collision(piece).1.volume);
        assert!(
            (volume - (0.507_284_9 * 32.0 + 144.0)).abs() < 1e-3,
            "{volume}"
        );
    }

    fn shaped(shape: PartShape, position: Vec3, size: Vec3) -> InputSolid {
        InputSolid {
            shape,
            frame: CFrame::from_position(position),
            size,
            color: [255, 255, 255, 255],
            faces: None,
        }
    }

    fn hull_volume(hull: &Hull) -> f64 {
        let mut volume = 0.0;
        for tri in hull.indices.as_chunks::<3>().0 {
            let p = |i: u32| hull.positions[i as usize].map(f64::from);
            let (a, b, c) = (p(tri[0]), p(tri[1]), p(tri[2]));
            volume += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                + a[2] * (b[0] * c[1] - b[1] * c[0]))
                / 6.0;
        }
        volume.abs()
    }

    fn collision(piece: &SolidPiece) -> (Vec<Hull>, SavedMass) {
        let SavedCollision::Hulls { hulls, mass } = physics::decode(&piece.collision).unwrap()
        else {
            panic!("expected hulls");
        };
        (hulls, mass)
    }

    #[test]
    fn intersect_pair_covers_only_the_overlap() {
        let a = solid(Vec3::ZERO, Vec3::splat(4.0));
        let b = solid(Vec3::new(2.0, 0.0, 0.0), Vec3::splat(4.0));
        let polygons = intersect_pair(polygons_of(&a), polygons_of(&b));
        assert!((volume(&polygons) - 32.0).abs() < 1e-3);
        let (min, max) = bounds(&polygons);
        assert!((min - DVec3::new(0.0, -2.0, -2.0)).length() < 1e-4, "{min}");
        assert!((max - DVec3::new(2.0, 2.0, 2.0)).length() < 1e-4, "{max}");
    }

    #[test]
    fn subtract_pair_removes_the_overlap() {
        let a = solid(Vec3::ZERO, Vec3::splat(4.0));
        let b = solid(Vec3::new(1.0, 1.0, 1.0), Vec3::splat(2.0));
        let polygons = subtract_pair(polygons_of(&a), polygons_of(&b));
        assert!((volume(&polygons) - 56.0).abs() < 1e-3);
        let (min, max) = bounds(&polygons);
        assert!((min - DVec3::splat(-2.0)).length() < 1e-4, "{min}");
        assert!((max - DVec3::splat(2.0)).length() < 1e-4, "{max}");
    }

    #[test]
    fn disjoint_contained_identical_and_touching_operands() {
        let main = solid(Vec3::ZERO, Vec3::splat(4.0));
        let far = solid(Vec3::new(10.0, 0.0, 0.0), Vec3::splat(2.0));
        let inner = solid(Vec3::ZERO, Vec3::splat(2.0));
        let touching = solid(Vec3::new(4.0, 0.0, 0.0), Vec3::splat(4.0));

        assert!(intersect_pair(polygons_of(&main), polygons_of(&far)).is_empty());
        let cut = subtract_pair(polygons_of(&main), polygons_of(&far));
        assert!((volume(&cut) - 64.0).abs() < 1e-3);

        let overlap = intersect_pair(polygons_of(&main), polygons_of(&inner));
        assert!((volume(&overlap) - 8.0).abs() < 1e-3);
        let hollow = subtract_pair(polygons_of(&main), polygons_of(&inner));
        assert!((volume(&hollow) - 56.0).abs() < 1e-3);

        let same = intersect_pair(polygons_of(&main), polygons_of(&main));
        assert!((volume(&same) - 64.0).abs() < 1e-3);
        let gone = subtract_pair(polygons_of(&main), polygons_of(&main));
        assert!(gone.is_empty() || volume(&gone) < 1e-6);

        let touch_hit = intersect_pair(polygons_of(&main), polygons_of(&touching));
        assert!(touch_hit.is_empty() || volume(&touch_hit) < 1e-6);
        let touch_cut = subtract_pair(polygons_of(&main), polygons_of(&touching));
        assert!((volume(&touch_cut) - 64.0).abs() < 1e-3);

        let contain = subtract_pair(polygons_of(&inner), polygons_of(&main));
        assert!(contain.is_empty());
    }

    #[test]
    fn intersect_and_subtract_build_faithful_collision_hulls() {
        let main = solid(Vec3::ZERO, Vec3::splat(4.0));
        let offset = solid(Vec3::new(2.0, 0.0, 0.0), Vec3::splat(4.0));
        let pieces = intersect(&[main.clone(), offset], false).unwrap();
        assert_eq!(pieces.len(), 1);
        let (hulls, mass) = collision(&pieces[0]);
        assert!((mass.volume - 32.0).abs() < 1e-3, "{mass:?}");
        let hull_sum: f64 = hulls.iter().map(hull_volume).sum();
        assert!((hull_sum - 32.0).abs() < 1e-2, "{hull_sum}");
        for hull in &hulls {
            for p in &hull.positions {
                assert!(p[0] >= -1e-4 && p[0] <= 2.0 + 1e-4, "{p:?}");
            }
        }

        let corner = solid(Vec3::new(1.0, 1.0, 1.0), Vec3::splat(2.0));
        let pieces = subtract(&[main.clone(), corner], false).unwrap();
        assert_eq!(pieces.len(), 1);
        let (hulls, mass) = collision(&pieces[0]);
        assert!((mass.volume - 56.0).abs() < 1e-3, "{mass:?}");
        let hull_sum: f64 = hulls.iter().map(hull_volume).sum();
        assert!((hull_sum - 56.0).abs() < 1e-2, "{hull_sum}");
        assert!(hulls.len() >= 2);
        for hull in &hulls {
            let (lo, hi) = hull.positions.iter().fold(
                (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY)),
                |(lo, hi), p| {
                    let p = DVec3::new(f64::from(p[0]), f64::from(p[1]), f64::from(p[2]));
                    (lo.min(p), hi.max(p))
                },
            );
            let contains_corner =
                lo.x < 1.0 && hi.x > 1.0 && lo.y < 1.0 && hi.y > 1.0 && lo.z < 1.0 && hi.z > 1.0;
            assert!(!contains_corner, "{lo} {hi}");
        }

        let pieces = subtract(&[main.clone(), solid(Vec3::ZERO, Vec3::splat(2.0))], false).unwrap();
        let (hulls, mass) = collision(&pieces[0]);
        assert!((mass.volume - 56.0).abs() < 1e-3, "{mass:?}");
        let hull_sum: f64 = hulls.iter().map(hull_volume).sum();
        assert!((hull_sum - 56.0).abs() < 1e-2, "{hull_sum}");
        assert_eq!(hulls.len(), 6);

        let far = solid(Vec3::new(10.0, 0.0, 0.0), Vec3::splat(2.0));
        assert!(
            intersect(&[main.clone(), far.clone()], true)
                .unwrap()
                .is_empty()
        );
        let pieces = subtract(&[main.clone(), far], false).unwrap();
        assert_eq!(pieces.len(), 1);
        let (_, mass) = collision(&pieces[0]);
        assert!((mass.volume - 64.0).abs() < 1e-3, "{mass:?}");
        assert!(
            subtract(&[main.clone(), main.clone()], true)
                .unwrap()
                .is_empty()
        );

        let touching = solid(Vec3::new(4.0, 0.0, 0.0), Vec3::splat(4.0));
        assert!(
            intersect(&[main.clone(), touching.clone()], true)
                .unwrap()
                .is_empty()
        );
        let pieces = subtract(&[main, touching], true).unwrap();
        assert_eq!(pieces.len(), 1);
        let (hulls, mass) = collision(&pieces[0]);
        assert!((mass.volume - 64.0).abs() < 1e-3, "{mass:?}");
        let sum: f64 = hulls.iter().map(hull_volume).sum();
        assert!((sum - 64.0).abs() < 1e-2, "{sum}");
    }

    #[test]
    fn multiple_parts_and_multiple_cavities_stay_faithful() {
        let main = solid(Vec3::ZERO, Vec3::splat(4.0));
        let right = solid(Vec3::new(1.0, 0.0, 0.0), Vec3::splat(4.0));
        let up = solid(Vec3::new(0.0, 1.0, 0.0), Vec3::splat(4.0));
        let pieces = intersect(&[main.clone(), right, up], true).unwrap();
        assert_eq!(pieces.len(), 1);
        let (hulls, mass) = collision(&pieces[0]);
        assert!((mass.volume - 60.0).abs() < 1e-3, "{mass:?}");
        let sum: f64 = hulls.iter().map(hull_volume).sum();
        assert!((sum - 60.0).abs() < 1e-2, "{sum}");
        assert!((pieces[0].max - pieces[0].min - DVec3::new(4.0, 4.0, 4.0)).length() < 1e-3);

        let big = solid(Vec3::ZERO, Vec3::splat(6.0));
        let left_hole = solid(Vec3::new(-1.5, 0.0, 0.0), Vec3::splat(1.0));
        let right_hole = solid(Vec3::new(1.5, 0.0, 0.0), Vec3::splat(1.0));
        let pieces = subtract(&[big, left_hole, right_hole], true).unwrap();
        assert_eq!(pieces.len(), 1);
        let (hulls, mass) = collision(&pieces[0]);
        assert!((mass.volume - 214.0).abs() < 1e-2, "{mass:?}");
        let sum: f64 = hulls.iter().map(hull_volume).sum();
        assert!((sum - 214.0).abs() < 1e-2, "{sum}");

        let left_cut = solid(Vec3::new(-2.0, 0.0, 0.0), Vec3::splat(2.0));
        let right_cut = solid(Vec3::new(2.0, 0.0, 0.0), Vec3::splat(2.0));
        let pieces = subtract(&[main, left_cut, right_cut], true).unwrap();
        assert_eq!(pieces.len(), 1);
        let (hulls, mass) = collision(&pieces[0]);
        assert!((mass.volume - 56.0).abs() < 1e-3, "{mass:?}");
        let sum: f64 = hulls.iter().map(hull_volume).sum();
        assert!((sum - 56.0).abs() < 1e-2, "{sum}");
    }

    #[test]
    fn wedge_and_corner_wedge_booleans_keep_their_volumes() {
        let block = solid(Vec3::ZERO, Vec3::splat(2.0));
        let wedge = shaped(PartShape::Wedge, Vec3::ZERO, Vec3::splat(2.0));
        let corner = shaped(PartShape::CornerWedge, Vec3::ZERO, Vec3::splat(2.0));

        for (shape, expected) in [(wedge, 4.0_f64), (corner, 8.0_f64 / 3.0)] {
            let pieces = intersect(&[block.clone(), shape.clone()], false).unwrap();
            assert_eq!(pieces.len(), 1);
            let (hulls, mass) = collision(&pieces[0]);
            assert!((f64::from(mass.volume) - expected).abs() < 1e-3, "{mass:?}");
            let hull_sum: f64 = hulls.iter().map(hull_volume).sum();
            assert!((hull_sum - expected).abs() < 1e-2, "{hull_sum}");

            let pieces = subtract(&[block.clone(), shape], false).unwrap();
            assert_eq!(pieces.len(), 1);
            let (hulls, mass) = collision(&pieces[0]);
            assert!(
                (f64::from(mass.volume) - (8.0 - expected)).abs() < 1e-3,
                "{mass:?}"
            );
            let hull_sum: f64 = hulls.iter().map(hull_volume).sum();
            assert!((hull_sum - (8.0 - expected)).abs() < 1e-2, "{hull_sum}");
        }
    }

    #[test]
    fn subtract_can_split_two_remaining_bodies() {
        let main = solid(Vec3::ZERO, Vec3::splat(4.0));
        let slab = solid(Vec3::ZERO, Vec3::new(1.0, 6.0, 6.0));
        let pieces = subtract(&[main.clone(), slab.clone()], true).unwrap();
        assert_eq!(pieces.len(), 2);
        let total: f64 = pieces
            .iter()
            .map(|piece| {
                let (hulls, mass) = collision(piece);
                assert_eq!(hulls.len(), 1);
                mass.volume as f64
            })
            .sum();
        assert!((total - 48.0).abs() < 1e-3, "{total}");
        let merged = subtract(&[main, slab], false).unwrap();
        assert_eq!(merged.len(), 1);
        let (_, mass) = collision(&merged[0]);
        assert!((mass.volume - 48.0).abs() < 1e-3, "{mass:?}");
    }

    #[test]
    fn sweep_unions_convex_hulls_of_adjacent_frames() {
        let block = shaped(PartShape::Block, Vec3::ZERO, Vec3::splat(2.0));
        let single = sweep(&block, &[CFrame::IDENTITY], "SweepPartAsync").unwrap();
        assert!((f64::from(collision(&single).1.volume) - 8.0).abs() < 1e-3);

        let pair = sweep(
            &block,
            &[
                CFrame::IDENTITY,
                CFrame::from_position(Vec3::new(2.0, 0.0, 0.0)),
            ],
            "SweepPartAsync",
        )
        .unwrap();
        assert!((f64::from(collision(&pair).1.volume) - 16.0).abs() < 1e-3);
        assert!(
            (pair.min - DVec3::new(-1.0, -1.0, -1.0)).length() < 1e-4,
            "{}",
            pair.min
        );
        assert!(
            (pair.max - DVec3::new(3.0, 1.0, 1.0)).length() < 1e-4,
            "{}",
            pair.max
        );

        let rotated = sweep(
            &block,
            &[
                CFrame::IDENTITY,
                CFrame::angles(0.0, std::f32::consts::FRAC_PI_4, 0.0),
            ],
            "SweepPartAsync",
        )
        .unwrap();
        let expected = 8.0 * 2.0_f64.sqrt();
        let rotated_mass = collision(&rotated).1;
        assert!(
            (f64::from(rotated_mass.volume) - expected).abs() < 1e-2,
            "{rotated_mass:?}"
        );
        assert!(
            (rotated.max.x - 2.0_f64.sqrt()).abs() < 1e-3,
            "{}",
            rotated.max
        );

        let wedge = shaped(PartShape::Wedge, Vec3::ZERO, Vec3::splat(2.0));
        let wedge_piece = sweep(&wedge, &[CFrame::IDENTITY], "SweepPartAsync").unwrap();
        assert!((f64::from(collision(&wedge_piece).1.volume) - 4.0).abs() < 1e-3);
        let corner = shaped(PartShape::CornerWedge, Vec3::ZERO, Vec3::splat(2.0));
        let corner_piece = sweep(&corner, &[CFrame::IDENTITY], "SweepPartAsync").unwrap();
        assert!((f64::from(collision(&corner_piece).1.volume) - 8.0 / 3.0).abs() < 1e-3);

        let curved = shaped(PartShape::Ball, Vec3::ZERO, Vec3::splat(2.0));
        let error = sweep(&curved, &[CFrame::IDENTITY], "SweepPartAsync").unwrap_err();
        assert!(error.contains("SweepPartAsync"), "{error}");
        assert!(sweep(&block, &[], "SweepPartAsync").is_err());
    }

    #[test]
    fn encoded_results_declare_default_collision_fidelity() {
        let block = solid(Vec3::ZERO, Vec3::splat(2.0));
        let cut = solid(Vec3::ZERO, Vec3::splat(1.0));
        for piece in intersect(&[block.clone(), cut.clone()], false).unwrap() {
            assert_eq!(physics::fidelity(&piece.collision), Ok(0));
        }
        for piece in union(&[block.clone(), block.clone()], false).unwrap() {
            assert_eq!(physics::fidelity(&piece.collision), Ok(0));
        }
        for piece in subtract(&[block, cut], false).unwrap() {
            assert_eq!(physics::fidelity(&piece.collision), Ok(0));
        }
    }

    fn open_edges(piece: &SolidPiece) -> usize {
        let mesh = Mesh::decode(&piece.mesh).unwrap();
        let mut balance = std::collections::BTreeMap::new();
        for triangle in mesh.indices.as_chunks::<3>().0 {
            let p = triangle.map(|i| mesh.positions[i as usize].map(f32::to_bits));
            for i in 0..3 {
                let (a, b) = (p[i], p[(i + 1) % 3]);
                *balance.entry((a.min(b), a.max(b))).or_insert(0) += if a < b { 1 } else { -1 };
            }
        }
        balance.values().filter(|&&n| n != 0).count()
    }

    #[test]
    fn full_block_face_contact_preserves_color_seams() {
        let first = solid(Vec3::ZERO, Vec3::splat(4.0));
        let other = solid(Vec3::new(3.0, 0.0, 0.0), Vec3::new(2.0, 4.0, 4.0));
        let mut colored = other.clone();
        colored.color = [0, 0, 255, 255];
        let inset = solid(Vec3::new(4.0, 0.0, 0.0), Vec3::new(4.0, 2.0, 2.0));
        for split in [true, false] {
            for (inputs, triangles, max_x) in [
                ([first.clone(), other.clone()], 12, 4.0),
                ([other.clone(), first.clone()], 12, 4.0),
                ([first.clone(), colored.clone()], 20, 4.0),
                ([first.clone(), inset.clone()], 28, 6.0),
            ] {
                let pieces = union(&inputs, split).unwrap();
                assert_eq!(pieces.len(), 1);
                let result = &pieces[0];
                assert_eq!(result.triangles, triangles);
                assert_eq!(result.min, DVec3::splat(-2.0));
                assert_eq!(result.max, DVec3::new(max_x, 2.0, 2.0));
                if triangles == 12 {
                    assert_eq!(open_edges(result), 0);
                    assert_eq!(collision(result).1.volume, 96.0);
                }
            }
        }
    }

    #[test]
    fn a_ball_union_cuts_only_where_the_surfaces_cross() {
        let ball = |at, d| shaped(PartShape::Ball, at, Vec3::splat(d));
        let block = |x| solid(Vec3::new(x, 0.0, 0.0), Vec3::splat(2.0));
        for (other, triangles) in [
            (solid(Vec3::new(4.2, 0.35, 0.25), Vec3::splat(3.0)), 482),
            (ball(Vec3::new(5.0, 0.4, 0.3), 6.0), 908),
            (block(5.0), 444),
            (block(5.001), 444),
            (block(4.999), 462),
        ] {
            let piece = &union(&[ball(Vec3::ZERO, 8.0), other], false).unwrap()[0];
            assert_eq!((piece.triangles, open_edges(piece)), (triangles, 0));
        }
    }

    #[test]
    fn a_turned_block_far_from_the_main_part_keeps_its_volume() {
        for (length, at, union_volume, difference, overlap) in [
            (4.0, 100.0, 128.0, 64.0, None),
            (128.0, 64.0, 2085.2935, 2021.2935, Some(26.7065)),
        ] {
            let main = solid(Vec3::ZERO, Vec3::new(length, 4.0, 4.0));
            let mut other = solid(Vec3::new(at, 0.0, 0.0), Vec3::splat(4.0));
            other.frame = other.frame * CFrame::angles(0.5, 0.7, 0.3);
            let parts = [main, other];
            for (boolean, volume) in [
                (union as fn(&[InputSolid], bool) -> _, Some(union_volume)),
                (subtract, Some(difference)),
                (intersect, overlap),
            ] {
                let pieces = boolean(&parts, false).unwrap();
                let found: Vec<f32> = pieces.iter().map(|p| collision(p).1.volume).collect();
                assert_eq!(found.len(), usize::from(volume.is_some()), "{at}");
                assert!(
                    found.iter().zip(volume).all(|(a, b)| (a - b).abs() < 1e-2),
                    "{at} {found:?}"
                );
            }
        }
    }

    #[test]
    fn parts_stay_one_piece_only_when_they_share_area() {
        let cube = |at, size| solid(at, Vec3::splat(size));
        let ball = |at, size| shaped(PartShape::Ball, at, Vec3::splat(size));
        for (first, second, pieces) in [
            (ball(Vec3::ZERO, 8.0), ball(Vec3::X * 7.0, 6.0), 2),
            (
                cube(Vec3::ZERO, 4.0),
                cube(Vec3::new(3.0, 3.0, 3.0), 2.0),
                2,
            ),
            (
                cube(Vec3::ZERO, 4.0),
                cube(Vec3::new(3.0, 3.0, 0.0), 2.0),
                2,
            ),
            (
                cube(Vec3::ZERO, 4.0),
                cube(Vec3::new(4.0, 4.0, 0.0), 4.0),
                2,
            ),
            (
                cube(Vec3::ZERO, 4.0),
                cube(Vec3::new(3.0, 0.0, 0.0), 2.0),
                1,
            ),
            (
                cube(Vec3::ZERO, 4.0),
                cube(Vec3::new(4.0, 1.0, 1.0), 4.0),
                1,
            ),
            (
                cube(Vec3::ZERO, 4.0),
                cube(Vec3::new(2.0, 2.0, 2.0), 4.0),
                1,
            ),
        ] {
            let at = second.frame.position;
            let parts = [first, second];
            assert_eq!(union(&parts, true).unwrap().len(), pieces, "{at}");
            assert_eq!(union(&parts, false).unwrap().len(), 1, "{at}");
        }
    }

    #[test]
    fn a_sliver_face_stays_with_the_solid_it_touches() {
        let parts = [
            shaped(
                PartShape::Ball,
                Vec3::new(2.5, -2.5, 0.0),
                Vec3::new(2.0, 5.0, 1.5),
            ),
            shaped(
                PartShape::Cylinder,
                Vec3::new(2.0, -1.0, 0.5),
                Vec3::new(5.0, 4.0, 3.0),
            ),
            solid(Vec3::new(0.0, 2.0, -1.5), Vec3::new(4.0, 3.0, 5.0)),
        ];
        assert_eq!(union(&parts, true).unwrap().len(), 2);
    }
}
