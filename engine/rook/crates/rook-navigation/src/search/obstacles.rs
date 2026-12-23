use std::cmp::Ordering;
use std::collections::BinaryHeap;

use super::super::Agent;
use super::super::geometry::{Geometry, NavSnapshot};
use super::endpoints::{PartInfo, query_blocking, solid_footprints_overlap};
use glam::{Vec2, Vec3, Vec3Swizzles};
use rustc_hash::FxHashSet;

const CELL_EPS: f32 = 1e-6;
const GRID_EPS: f32 = 1e-4;
const CORNER_MARGIN: f32 = 0.5;
const MAX_OBSTACLE_VERTICES: usize = 700;
const MAX_CELLS: usize = 60_000;

pub(super) struct ObstacleRoute {
    pub(super) points: Vec<Vec2>,
    pub(super) jump_index: Option<usize>,
}

pub(super) enum Outcome {
    Route(ObstacleRoute),
    NoPath,
    Fallback,
}

type Cells = FxHashSet<(i32, i32)>;

pub(super) fn route(
    world: &NavSnapshot,
    start: Vec3,
    finish: Vec3,
    ground: f32,
    agent: &Agent,
    start_hit: &PartInfo,
    finish_hit: &PartInfo,
) -> Outcome {
    if !start.is_finite() || !finish.is_finite() || !ground.is_finite() {
        return Outcome::Fallback;
    }
    let reach = agent.radius.max(0.0) + super::SEARCH_RADIUS;
    let min = start.xz().min(finish.xz()) - Vec2::splat(reach);
    let max = start.xz().max(finish.xz()) + Vec2::splat(reach);
    let Some(parts) = query_blocking(world, min, max, ground, agent) else {
        return Outcome::Fallback;
    };
    if parts.is_empty() {
        return Outcome::Fallback;
    }
    let mut parent: Vec<usize> = (0..parts.len()).collect();
    fn find(parent: &mut [usize], mut x: usize) -> usize {
        while parent[x] != x {
            parent[x] = parent[parent[x]];
            x = parent[x];
        }
        x
    }
    for a in 0..parts.len() {
        for b in (a + 1)..parts.len() {
            if solid_footprints_overlap(&parts[a], &parts[b]) {
                let ra = find(&mut parent, a);
                let rb = find(&mut parent, b);
                if ra != rb {
                    parent[rb] = ra;
                }
            }
        }
    }
    let mut component_ids = Vec::with_capacity(parts.len());
    let mut component_cells: Vec<Cells> = Vec::new();
    let mut all_cells: Cells = FxHashSet::default();
    for (index, part) in parts.iter().enumerate() {
        let root = find(&mut parent, index);
        let component = match component_ids.iter().position(|&id| id == root) {
            Some(id) => id,
            None => {
                component_ids.push(root);
                component_cells.push(FxHashSet::default());
                component_ids.len() - 1
            }
        };
        let Some(cells) = rasterize_part(part) else {
            return Outcome::Fallback;
        };
        for cell in cells {
            if all_cells.len() >= MAX_CELLS && !all_cells.contains(&cell) {
                return Outcome::Fallback;
            }
            all_cells.insert(cell);
            component_cells[component].insert(cell);
        }
    }
    if all_cells.is_empty() {
        return Outcome::Fallback;
    }
    let start_axis_aligned = start_hit.axis_aligned;
    let finish_axis_aligned = finish_hit.axis_aligned;
    let Some(start_point) = project_point(start.xz(), &all_cells, start_axis_aligned) else {
        return Outcome::Fallback;
    };
    let Some(finish_point) = project_point(finish.xz(), &all_cells, finish_axis_aligned) else {
        return Outcome::Fallback;
    };
    if !start_point.is_finite() || !finish_point.is_finite() {
        return Outcome::Fallback;
    }
    let start_floor = Vec3::new(start_point.x, ground, start_point.y);
    let finish_floor = Vec3::new(finish_point.x, ground, finish_point.y);
    let world_geometry = Geometry::read_snapshot(
        world,
        &[start_floor, finish_floor],
        agent,
        super::SEARCH_RADIUS,
    );
    let Some((floor_lo, floor_hi)) = world_geometry.support_bounds() else {
        return Outcome::Fallback;
    };
    let floor_center = (floor_lo + floor_hi) * 0.5;
    if let Some((takeoff_t, landing_t)) =
        find_gap(&world_geometry, ground, start_point, finish_point)
    {
        if !agent.can_jump {
            return Outcome::NoPath;
        }
        return gap_route(
            &world_geometry,
            ground,
            agent,
            &all_cells,
            start_point,
            finish_point,
            takeoff_t,
            landing_t,
            floor_lo,
            floor_center,
        );
    }
    let start_component = parts
        .iter()
        .position(|part| part.id == start_hit.id)
        .map(|index| find(&mut parent, index));
    let finish_component = parts
        .iter()
        .position(|part| part.id == finish_hit.id)
        .map(|index| find(&mut parent, index));
    let allowed_verts = match (start_component, finish_component) {
        (Some(a), Some(b)) if a == b => {
            let component = component_ids.iter().position(|&id| id == a);
            match component {
                Some(component) => boundary_verts(&component_cells[component]),
                None => boundary_verts(&all_cells),
            }
        }
        _ => boundary_verts(&all_cells),
    };
    let Some(bbox_center_x) = cells_center_x(&all_cells) else {
        return Outcome::Fallback;
    };
    let Some(raw) = shortest_path(
        start_point,
        finish_point,
        &all_cells,
        &allowed_verts,
        floor_center,
        bbox_center_x,
    ) else {
        return Outcome::Fallback;
    };
    let Some(points) = finish_polyline(&raw, &all_cells, agent, false) else {
        return Outcome::Fallback;
    };
    if points.len() < 2 {
        return Outcome::Fallback;
    }
    Outcome::Route(ObstacleRoute {
        points,
        jump_index: None,
    })
}

fn rasterize_part(part: &PartInfo) -> Option<Vec<(i32, i32)>> {
    let lo = part.lo;
    let hi = part.hi;
    if !lo.is_finite() || !hi.is_finite() {
        return None;
    }
    let start_x = lo.x.floor() as i32;
    let end_x = hi.x.ceil() as i32;
    let start_z = lo.z.floor() as i32;
    let end_z = hi.z.ceil() as i32;
    if end_x < start_x || end_z < start_z {
        return None;
    }
    if (end_x - start_x) as i64 * (end_z - start_z) as i64 > MAX_CELLS as i64 {
        return None;
    }
    let mut cells = Vec::new();
    for i in start_x..end_x {
        for j in start_z..end_z {
            if cell_intersects(part, i, j) {
                cells.push((i, j));
            }
        }
    }
    Some(cells)
}

fn cell_intersects(part: &PartInfo, i: i32, j: i32) -> bool {
    let x0 = i as f32;
    let z0 = j as f32;
    let x1 = x0 + 1.0;
    let z1 = z0 + 1.0;
    if let Some(oriented) = part.oriented {
        let perp = Vec2::new(-oriented.axis.y, oriented.axis.x);
        let corners = [
            Vec2::new(x0, z0),
            Vec2::new(x1, z0),
            Vec2::new(x0, z1),
            Vec2::new(x1, z1),
        ];
        for axis in [Vec2::X, Vec2::Y, oriented.axis, perp] {
            let center = oriented.center.dot(axis);
            let radius = oriented.half.x * oriented.axis.dot(axis).abs()
                + oriented.half.y * perp.dot(axis).abs();
            let mut min = f32::INFINITY;
            let mut max = f32::NEG_INFINITY;
            for corner in corners {
                let value = corner.dot(axis);
                min = min.min(value);
                max = max.max(value);
            }
            if !(max > center - radius + CELL_EPS && min < center + radius - CELL_EPS) {
                return false;
            }
        }
        return true;
    }
    x1 > part.lo.x + CELL_EPS
        && x0 < part.hi.x - CELL_EPS
        && z1 > part.lo.z + CELL_EPS
        && z0 < part.hi.z - CELL_EPS
}

fn boundary_verts(cells: &Cells) -> Vec<Vec2> {
    let mut verts: FxHashSet<(i32, i32)> = FxHashSet::default();
    for &(i, j) in cells {
        for (x, z) in [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)] {
            if [(-1, -1), (0, -1), (-1, 0), (0, 0)]
                .iter()
                .any(|&(dx, dz)| !cells.contains(&(x + dx, z + dz)))
            {
                verts.insert((x, z));
            }
        }
    }
    let mut out: Vec<Vec2> = verts
        .into_iter()
        .map(|(x, z)| Vec2::new(x as f32, z as f32))
        .collect();
    out.sort_unstable_by(|a, b| a.x.total_cmp(&b.x).then_with(|| a.y.total_cmp(&b.y)));
    out
}

fn cells_center_x(cells: &Cells) -> Option<f32> {
    let mut min = i32::MAX;
    let mut max = i32::MIN;
    for &(i, _) in cells {
        min = min.min(i);
        max = max.max(i + 1);
    }
    (min <= max).then_some((min as f32 + max as f32) * 0.5)
}

fn project_point(query: Vec2, cells: &Cells, axis_aligned: bool) -> Option<Vec2> {
    let mut best: Option<(f32, Vec2)> = None;
    for &(i, j) in cells {
        if !cells.contains(&(i + 1, j)) {
            consider_edge(
                query,
                Vec2::new((i + 1) as f32, j as f32),
                Vec2::new((i + 1) as f32, (j + 1) as f32),
                axis_aligned,
                &mut best,
            );
        }
        if !cells.contains(&(i - 1, j)) {
            consider_edge(
                query,
                Vec2::new(i as f32, j as f32),
                Vec2::new(i as f32, (j + 1) as f32),
                axis_aligned,
                &mut best,
            );
        }
        if !cells.contains(&(i, j + 1)) {
            consider_edge(
                query,
                Vec2::new(i as f32, (j + 1) as f32),
                Vec2::new((i + 1) as f32, (j + 1) as f32),
                axis_aligned,
                &mut best,
            );
        }
        if !cells.contains(&(i, j - 1)) {
            consider_edge(
                query,
                Vec2::new(i as f32, j as f32),
                Vec2::new((i + 1) as f32, j as f32),
                axis_aligned,
                &mut best,
            );
        }
    }
    best.map(|(_, point)| point)
}

fn consider_edge(
    query: Vec2,
    a: Vec2,
    b: Vec2,
    axis_aligned: bool,
    best: &mut Option<(f32, Vec2)>,
) {
    let edge = b - a;
    let len2 = edge.length_squared();
    if !len2.is_finite() || len2 <= 0.0 {
        return;
    }
    let t = ((query - a).dot(edge) / len2).clamp(0.0, 1.0);
    let point = a + edge * t;
    if !point.is_finite() {
        return;
    }
    let dist2 = query.distance_squared(point);
    let better = match *best {
        None => true,
        Some((best_dist, best_point)) => {
            if dist2 < best_dist - 1e-5 {
                true
            } else if (dist2 - best_dist).abs() <= 1e-5 {
                tie_point(point, best_point, axis_aligned)
            } else {
                false
            }
        }
    };
    if better {
        *best = Some((dist2, point));
    }
}

fn tie_point(point: Vec2, current: Vec2, axis_aligned: bool) -> bool {
    if axis_aligned {
        if (point.y - current.y).abs() > 1e-5 {
            point.y > current.y
        } else {
            point.x > current.x
        }
    } else if (point.x - current.x).abs() > 1e-5 {
        point.x < current.x
    } else {
        point.y < current.y
    }
}

fn point_blocked_interior(point: Vec2, cells: &Cells) -> bool {
    let rx = point.x.round();
    let rz = point.y.round();
    let xi = (point.x - rx).abs() <= GRID_EPS;
    let zi = (point.y - rz).abs() <= GRID_EPS;
    if !xi && !zi {
        return cells.contains(&(point.x.floor() as i32, point.y.floor() as i32));
    }
    if xi && !zi {
        let k = rx as i32;
        let j = point.y.floor() as i32;
        return cells.contains(&(k - 1, j)) && cells.contains(&(k, j));
    }
    if zi && !xi {
        let k = rz as i32;
        let i = point.x.floor() as i32;
        return cells.contains(&(i, k - 1)) && cells.contains(&(i, k));
    }
    let i = rx as i32;
    let k = rz as i32;
    [(-1, -1), (0, -1), (-1, 0), (0, 0)]
        .iter()
        .all(|&(dx, dz)| cells.contains(&(i + dx, k + dz)))
}

fn point_on_boundary(point: Vec2, cells: &Cells) -> bool {
    let rx = point.x.round();
    let rz = point.y.round();
    let xi = (point.x - rx).abs() <= GRID_EPS;
    let zi = (point.y - rz).abs() <= GRID_EPS;
    if !xi && !zi {
        return false;
    }
    if xi && !zi {
        let k = rx as i32;
        let j = point.y.floor() as i32;
        return cells.contains(&(k - 1, j)) != cells.contains(&(k, j));
    }
    if zi && !xi {
        let k = rz as i32;
        let i = point.x.floor() as i32;
        return cells.contains(&(i, k - 1)) != cells.contains(&(i, k));
    }
    let i = rx as i32;
    let k = rz as i32;
    let count = [(-1, -1), (0, -1), (-1, 0), (0, 0)]
        .iter()
        .filter(|&&(dx, dz)| cells.contains(&(i + dx, k + dz)))
        .count();
    count > 0 && count < 4
}

fn seg_clear(a: Vec2, b: Vec2, cells: &Cells) -> bool {
    if !a.is_finite() || !b.is_finite() {
        return false;
    }
    let mut ts = vec![0.0f32, 1.0f32];
    if (b.x - a.x).abs() > 1e-9 {
        let lo = a.x.min(b.x);
        let hi = a.x.max(b.x);
        let mut k = lo.floor() as i32 + 1;
        while (k as f32) < hi - GRID_EPS {
            let value = k as f32;
            if value > lo + GRID_EPS {
                ts.push((value - a.x) / (b.x - a.x));
            }
            k += 1;
        }
    }
    if (b.y - a.y).abs() > 1e-9 {
        let lo = a.y.min(b.y);
        let hi = a.y.max(b.y);
        let mut k = lo.floor() as i32 + 1;
        while (k as f32) < hi - GRID_EPS {
            let value = k as f32;
            if value > lo + GRID_EPS {
                ts.push((value - a.y) / (b.y - a.y));
            }
            k += 1;
        }
    }
    ts.sort_unstable_by(f32::total_cmp);
    for pair in ts.windows(2) {
        let (t0, t1) = (pair[0], pair[1]);
        if t1 - t0 <= 1e-7 {
            continue;
        }
        let tm = (t0 + t1) * 0.5;
        let point = a + (b - a) * tm;
        if point_blocked_interior(point, cells) {
            return false;
        }
    }
    true
}

#[derive(Clone, Copy)]
struct Cost {
    length: f64,
    secondary: f64,
    tertiary: f64,
}

fn compare_cost(a: &Cost, b: &Cost) -> Ordering {
    if (a.length - b.length).abs() > 1e-6 {
        a.length.total_cmp(&b.length)
    } else if (a.secondary - b.secondary).abs() > 1e-6 {
        a.secondary.total_cmp(&b.secondary)
    } else {
        a.tertiary.total_cmp(&b.tertiary)
    }
}

fn add_cost(a: Cost, b: Cost) -> Cost {
    Cost {
        length: a.length + b.length,
        secondary: a.secondary + b.secondary,
        tertiary: a.tertiary + b.tertiary,
    }
}

#[derive(Clone, Copy)]
struct HeapEntry {
    cost: Cost,
    index: usize,
}

impl PartialEq for HeapEntry {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index && compare_cost(&self.cost, &other.cost) == Ordering::Equal
    }
}

impl Eq for HeapEntry {}

impl PartialOrd for HeapEntry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for HeapEntry {
    fn cmp(&self, other: &Self) -> Ordering {
        compare_cost(&other.cost, &self.cost).then_with(|| other.index.cmp(&self.index))
    }
}

fn edge_cost(
    a: Vec2,
    b: Vec2,
    path_start: Vec2,
    floor_center: Vec2,
    bbox_center_x: f32,
    direction: Vec2,
) -> Cost {
    let length = a.distance(b) as f64;
    let mid = (a + b) * 0.5;
    let secondary = -length * ((mid.y - floor_center.y) as f64).abs();
    let tertiary = if bbox_center_x < floor_center.x - 1e-4 {
        -length * mid.y as f64
    } else if bbox_center_x > floor_center.x + 1e-4 {
        length * mid.y as f64
    } else {
        let cross = direction.x * (mid.y - path_start.y) - direction.y * (mid.x - path_start.x);
        -length * cross as f64
    };
    Cost {
        length,
        secondary,
        tertiary,
    }
}

fn shortest_path(
    start: Vec2,
    finish: Vec2,
    cells: &Cells,
    allowed_verts: &[Vec2],
    floor_center: Vec2,
    bbox_center_x: f32,
) -> Option<Vec<Vec2>> {
    if start.distance(finish) <= 1e-5 {
        return Some(vec![start]);
    }
    let mut nodes = vec![start, finish];
    for &vert in allowed_verts {
        if vert.distance(start) <= 1e-5 || vert.distance(finish) <= 1e-5 {
            continue;
        }
        if nodes.len() >= MAX_OBSTACLE_VERTICES {
            return None;
        }
        nodes.push(vert);
    }
    let delta = finish - start;
    let direction = if delta.length() > 1e-9 {
        delta / delta.length()
    } else {
        Vec2::X
    };
    let count = nodes.len();
    let mut dist: Vec<Option<Cost>> = vec![None; count];
    let mut prev: Vec<usize> = vec![usize::MAX; count];
    let zero = Cost {
        length: 0.0,
        secondary: 0.0,
        tertiary: 0.0,
    };
    dist[0] = Some(zero);
    let mut heap = BinaryHeap::new();
    heap.push(HeapEntry {
        cost: zero,
        index: 0,
    });
    while let Some(entry) = heap.pop() {
        let Some(current) = dist[entry.index] else {
            continue;
        };
        if compare_cost(&entry.cost, &current) != Ordering::Equal {
            continue;
        }
        if entry.index == 1 {
            break;
        }
        for next in 0..count {
            if next == entry.index {
                continue;
            }
            if !seg_clear(nodes[entry.index], nodes[next], cells) {
                continue;
            }
            let step = edge_cost(
                nodes[entry.index],
                nodes[next],
                start,
                floor_center,
                bbox_center_x,
                direction,
            );
            let candidate = add_cost(entry.cost, step);
            let better = match dist[next] {
                None => true,
                Some(existing) => compare_cost(&candidate, &existing) == Ordering::Less,
            };
            if better {
                dist[next] = Some(candidate);
                prev[next] = entry.index;
                heap.push(HeapEntry {
                    cost: candidate,
                    index: next,
                });
            }
        }
    }
    dist[1]?;
    let mut path = Vec::new();
    let mut current = 1usize;
    loop {
        path.push(nodes[current]);
        if current == 0 {
            break;
        }
        current = prev[current];
        if current == usize::MAX {
            return None;
        }
    }
    path.reverse();
    let mut out = vec![path[0]];
    for index in 1..path.len().saturating_sub(1) {
        let a = *out.last()?;
        let b = path[index];
        let c = path[index + 1];
        let v1 = b - a;
        let v2 = c - b;
        let l1 = v1.length();
        let l2 = v2.length();
        if l1 <= 1e-6 || l2 <= 1e-6 {
            continue;
        }
        if v1.perp_dot(v2).abs() / (l1 * l2) > 1e-5 {
            out.push(b);
        }
    }
    out.push(*path.last()?);
    Some(out)
}

fn boundary_straight_face(a: Vec2, b: Vec2, cells: &Cells) -> bool {
    if a.distance(b) <= 1e-5 {
        return false;
    }
    for t in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
        if !point_on_boundary(a.lerp_monotonic(b, t), cells) {
            return false;
        }
    }
    true
}

fn round_corners(raw: &[Vec2], radius: f32) -> Option<Vec<Vec2>> {
    if raw.len() <= 2 {
        return Some(raw.to_vec());
    }
    let mut out = Vec::with_capacity(raw.len());
    out.push(raw[0]);
    for index in 1..raw.len() - 1 {
        let a = raw[index - 1];
        let c = raw[index];
        let b = raw[index + 1];
        let u = c - a;
        let v = b - c;
        let lu = u.length();
        let lv = v.length();
        if lu <= 1e-6 || lv <= 1e-6 {
            return None;
        }
        let u = u / lu;
        let v = v / lv;
        let sum = u + v;
        let cross = u.perp_dot(v);
        let normal = if cross > 0.0 {
            Vec2::new(sum.y, -sum.x)
        } else {
            Vec2::new(-sum.y, sum.x)
        };
        let len = normal.length();
        if !len.is_finite() || len <= 1e-6 {
            out.push(c);
            continue;
        }
        let normal = normal / len;
        let point = c + normal * radius;
        if !point.is_finite() {
            return None;
        }
        out.push(point);
    }
    out.push(*raw.last()?);
    Some(out)
}

fn finish_polyline(
    raw: &[Vec2],
    cells: &Cells,
    agent: &Agent,
    force_space_direct: bool,
) -> Option<Vec<Vec2>> {
    if raw.len() < 2 {
        return None;
    }
    if raw.len() == 2 && !force_space_direct && boundary_straight_face(raw[0], raw[1], cells) {
        return Some(raw.to_vec());
    }
    let radius = agent.radius + CORNER_MARGIN;
    if !radius.is_finite() || radius <= 0.0 {
        return None;
    }
    let rounded = round_corners(raw, radius)?;
    let points3: Vec<Vec3> = rounded
        .iter()
        .map(|point| Vec3::new(point.x, 0.0, point.y))
        .collect();
    let spaced = super::space(&points3, agent.waypoint_spacing)?;
    let out: Vec<Vec2> = spaced
        .into_iter()
        .map(|point| Vec2::new(point.x, point.z))
        .collect();
    (out.len() >= 2).then_some(out)
}

fn supported(world: &Geometry, ground: f32, point: Vec2) -> bool {
    world
        .support(Vec3::new(point.x, ground, point.y))
        .is_some_and(|support| (support.top - ground).abs() <= 1e-4)
}

fn support_boundary(
    world: &Geometry,
    ground: f32,
    start: Vec2,
    finish: Vec2,
    a: f32,
    b: f32,
) -> Option<f32> {
    let a_supported = supported(world, ground, start.lerp_monotonic(finish, a));
    let b_supported = supported(world, ground, start.lerp_monotonic(finish, b));
    if a_supported == b_supported {
        return None;
    }
    let (mut supported_t, mut unsupported_t) = if a_supported { (a, b) } else { (b, a) };
    for _ in 0..32 {
        let middle = (supported_t + unsupported_t) * 0.5;
        if supported(world, ground, start.lerp_monotonic(finish, middle)) {
            supported_t = middle;
        } else {
            unsupported_t = middle;
        }
    }
    Some(supported_t)
}

fn find_gap(world: &Geometry, ground: f32, start: Vec2, finish: Vec2) -> Option<(f32, f32)> {
    let length = start.distance(finish);
    if !length.is_finite() || length <= 1e-4 {
        return None;
    }
    let steps = ((length / 0.25).ceil() as usize).max(1);
    let mut gap_start = None;
    let mut gap_end = None;
    let mut previous = true;
    for index in 1..=steps {
        let t = index as f32 / steps as f32;
        let is_supported = supported(world, ground, start.lerp_monotonic(finish, t));
        if previous && !is_supported {
            if gap_start.is_some() {
                return None;
            }
            gap_start = Some((index - 1, index));
        } else if !previous && is_supported {
            if gap_end.is_some() {
                return None;
            }
            gap_end = Some((index - 1, index));
        } else if !is_supported && gap_end.is_some() {
            return None;
        }
        previous = is_supported;
    }
    let (start_a, start_b) = gap_start?;
    let (end_a, end_b) = gap_end?;
    let takeoff_t = support_boundary(
        world,
        ground,
        start,
        finish,
        start_a as f32 / steps as f32,
        start_b as f32 / steps as f32,
    )?;
    let landing_t = support_boundary(
        world,
        ground,
        start,
        finish,
        end_a as f32 / steps as f32,
        end_b as f32 / steps as f32,
    )?;
    Some((takeoff_t, landing_t))
}

#[expect(clippy::too_many_arguments)]
fn gap_route(
    world: &Geometry,
    ground: f32,
    agent: &Agent,
    cells: &Cells,
    start: Vec2,
    finish: Vec2,
    takeoff_t: f32,
    landing_t: f32,
    floor_lo: Vec2,
    floor_center: Vec2,
) -> Outcome {
    let delta = finish - start;
    let axis = if delta.y.abs() <= 1e-4 && delta.x.abs() > 1e-4 {
        0
    } else if delta.x.abs() <= 1e-4 && delta.y.abs() > 1e-4 {
        1
    } else {
        return Outcome::Fallback;
    };
    let lateral = 1 - axis;
    let direction = if delta[axis] >= 0.0 { 1.0 } else { -1.0 };
    let snap_edge = |value: f32| {
        let rounded = value.round();
        if (value - rounded).abs() <= 1e-3 {
            rounded
        } else {
            value
        }
    };
    let start_edge = snap_edge(start[axis] + delta[axis] * takeoff_t);
    let far_edge = snap_edge(start[axis] + delta[axis] * landing_t);
    let low = start_edge.min(far_edge);
    let high = start_edge.max(far_edge);
    if (high.floor() as f64 - low.ceil() as f64) > 6.0 {
        return Outcome::NoPath;
    }
    let takeoff_axis = start_edge - direction * (agent.radius + 1.0);
    let landing_axis = far_edge + direction * 1.0;
    if !takeoff_axis.is_finite() || !landing_axis.is_finite() {
        return Outcome::Fallback;
    }
    if (landing_axis - takeoff_axis) * direction <= 1e-4 {
        return Outcome::Fallback;
    }
    let lane = floor_lo[lateral] + (agent.radius - CORNER_MARGIN);
    if !lane.is_finite() {
        return Outcome::Fallback;
    }
    let mut takeoff = start;
    takeoff[axis] = takeoff_axis;
    takeoff[lateral] = lane;
    let mut landing = finish;
    landing[axis] = landing_axis;
    landing[lateral] = lane;
    if !supported(world, ground, takeoff) || !supported(world, ground, landing) {
        return Outcome::Fallback;
    }
    let allowed = boundary_verts(cells);
    let Some(bbox_center_x) = cells_center_x(cells) else {
        return Outcome::Fallback;
    };
    let Some(first_raw) =
        shortest_path(start, takeoff, cells, &allowed, floor_center, bbox_center_x)
    else {
        return Outcome::Fallback;
    };
    let Some(first) = finish_polyline(&first_raw, cells, agent, true) else {
        return Outcome::Fallback;
    };
    let Some(second_raw) = shortest_path(
        landing,
        finish,
        cells,
        &allowed,
        floor_center,
        bbox_center_x,
    ) else {
        return Outcome::Fallback;
    };
    let Some(second) = finish_polyline(&second_raw, cells, agent, true) else {
        return Outcome::Fallback;
    };
    let jump_index = first.len();
    let mut points = first;
    points.extend(second);
    if points.len() < 2 {
        return Outcome::Fallback;
    }
    let mut jump_index = Some(jump_index);
    if jump_index.is_some_and(|index| index == 0 || index >= points.len()) {
        jump_index = None;
    }
    Outcome::Route(ObstacleRoute { points, jump_index })
}
