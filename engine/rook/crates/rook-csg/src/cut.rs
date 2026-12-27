use std::collections::{BTreeMap, BTreeSet};

use glam::{DVec2, DVec3};

use super::contact::split_components;
use super::{EPS, Polygon, bounds, point_inside, signed_volume, spend};

const TOLERANCE: f64 = 1e-5;

pub(super) struct Points {
    tolerance: f64,
    at: Vec<DVec3>,
    cells: BTreeMap<[i64; 3], Vec<usize>>,
}

impl Points {
    pub(super) fn within(tolerance: f64) -> Self {
        Self {
            tolerance,
            at: Vec::new(),
            cells: BTreeMap::new(),
        }
    }

    pub(super) fn into_points(self) -> Vec<DVec3> {
        self.at
    }

    pub(super) fn weld(&mut self, p: DVec3) -> usize {
        let cell = (p / (self.tolerance * 10.0))
            .floor()
            .to_array()
            .map(|c| c as i64);
        for x in -1..=1 {
            for y in -1..=1 {
                for z in -1..=1 {
                    let near = [cell[0] + x, cell[1] + y, cell[2] + z];
                    let found = (self.cells.get(&near).into_iter().flatten()).find(|&&i| {
                        self.at[i].distance_squared(p) <= self.tolerance * self.tolerance
                    });
                    if let Some(&i) = found {
                        return i;
                    }
                }
            }
        }
        self.at.push(p);
        self.cells.entry(cell).or_default().push(self.at.len() - 1);
        self.at.len() - 1
    }
}

struct Face<'a> {
    polygon: &'a Polygon,
    corners: Vec<usize>,
    low: DVec3,
    high: DVec3,
    segments: Vec<[usize; 2]>,
}

type Edge = [usize; 2];

fn edge(a: usize, b: usize) -> Edge {
    [a.min(b), a.max(b)]
}

fn faces<'a>(points: &mut Points, polygons: &'a [Polygon]) -> Vec<Face<'a>> {
    (polygons.iter())
        .map(|polygon| {
            let (low, high) = bounds(std::slice::from_ref(polygon));
            Face {
                polygon,
                corners: polygon.vertices.iter().map(|&p| points.weld(p)).collect(),
                low: low - DVec3::splat(TOLERANCE),
                high: high + DVec3::splat(TOLERANCE),
                segments: Vec::new(),
            }
        })
        .collect()
}

fn distances(points: &Points, face: &Face, plane: &Polygon) -> Vec<f64> {
    (face.corners.iter())
        .map(|&i| {
            let d = plane.normal.dot(points.at[i]) - plane.w;
            if d.abs() <= TOLERANCE { 0.0 } else { d }
        })
        .collect()
}

fn one_side(d: &[f64]) -> bool {
    d.iter().all(|&d| d > 0.0) || d.iter().all(|&d| d < 0.0)
}

fn overlaps_in_plane(points: &Points, a: &Face, b: &Face) -> bool {
    [a, b].iter().all(|face| {
        let n = face.corners.len();
        (0..n).all(|i| {
            let p = points.at[face.corners[i]];
            let q = points.at[face.corners[(i + 1) % n]];
            let out = (q - p).cross(face.polygon.normal).normalize_or_zero();
            let other = if std::ptr::eq(*face, a) { b } else { a };
            (other.corners.iter()).any(|&c| out.dot(points.at[c] - p) < -TOLERANCE)
        })
    })
}

fn section(points: &Points, face: &Face, d: &[f64], along: DVec3) -> Option<[(f64, DVec3); 2]> {
    let n = face.corners.len();
    let mut hits = Vec::new();
    for i in 0..n {
        let j = (i + 1) % n;
        let (a, b) = (face.corners[i], face.corners[j]);
        if d[i] == 0.0 {
            hits.push(points.at[a]);
        } else if d[i] * d[j] < 0.0 {
            let (first, second, da, db) = if a < b {
                (a, b, d[i], d[j])
            } else {
                (b, a, d[j], d[i])
            };
            hits.push(points.at[first].lerp(points.at[second], da / (da - db)));
        }
    }
    let low = hits.iter().map(|&p| (along.dot(p), p));
    let first = low.clone().min_by(|a, b| a.0.total_cmp(&b.0))?;
    let last = low.max_by(|a, b| a.0.total_cmp(&b.0))?;
    Some([first, last])
}

fn meet(points: &mut Points, a: &mut Face, b: &mut Face) -> Option<()> {
    let of_a = distances(points, a, b.polygon);
    let of_b = distances(points, b, a.polygon);
    if one_side(&of_a) || one_side(&of_b) {
        return Some(());
    }
    if of_a.iter().all(|&d| d == 0.0) || of_b.iter().all(|&d| d == 0.0) {
        return (!overlaps_in_plane(points, a, b)).then_some(());
    }
    let along = (a.polygon.normal.cross(b.polygon.normal)).normalize_or_zero();
    let (Some(first), Some(second)) = (
        section(points, a, &of_a, along),
        section(points, b, &of_b, along),
    ) else {
        return Some(());
    };
    let start = if first[0].0 > second[0].0 {
        first[0]
    } else {
        second[0]
    };
    let end = if first[1].0 < second[1].0 {
        first[1]
    } else {
        second[1]
    };
    if end.0 - start.0 > TOLERANCE {
        let segment = [points.weld(start.1), points.weld(end.1)];
        if segment[0] != segment[1] {
            a.segments.push(segment);
            b.segments.push(segment);
        }
    }
    Some(())
}

fn along_segment(points: &Points, p: usize, a: usize, b: usize) -> Option<f64> {
    if p == a || p == b {
        return None;
    }
    let (p, a, b) = (points.at[p], points.at[a], points.at[b]);
    let t = (p - a).dot(b - a) / (b - a).length_squared();
    (t > 0.0 && t < 1.0 && a.lerp(b, t).distance(p) <= TOLERANCE).then_some(t)
}

fn chain(points: &Points, among: &[usize], a: usize, b: usize) -> Vec<usize> {
    let mut inner: Vec<(f64, usize)> = (among.iter())
        .filter_map(|&p| Some((along_segment(points, p, a, b)?, p)))
        .collect();
    inner.sort_by(|x, y| x.0.total_cmp(&y.0));
    inner.dedup_by_key(|x| x.1);
    let mut chain = vec![a];
    chain.extend(inner.into_iter().map(|x| x.1));
    chain.push(b);
    chain
}

fn turn(a: DVec2, b: DVec2, c: DVec2) -> f64 {
    (b - a).perp_dot(c - a)
}

fn signed_area(at: &BTreeMap<usize, DVec2>, ring: &[usize]) -> f64 {
    (0..ring.len())
        .map(|i| at[&ring[i]].perp_dot(at[&ring[(i + 1) % ring.len()]]))
        .sum::<f64>()
        * 0.5
}

fn contains(at: &BTreeMap<usize, DVec2>, ring: &[usize], p: DVec2) -> bool {
    let mut inside = false;
    for i in 0..ring.len() {
        let (a, b) = (at[&ring[i]], at[&ring[(i + 1) % ring.len()]]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            inside = !inside;
        }
    }
    inside
}

fn rings(at: &BTreeMap<usize, DVec2>, edges: &BTreeSet<Edge>) -> Option<Vec<Vec<usize>>> {
    let mut around: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for &[a, b] in edges {
        around.entry(a).or_default().push(b);
        around.entry(b).or_default().push(a);
    }
    for (&v, next) in &mut around {
        if next.len() < 2 {
            return None;
        }
        next.sort_by(|&a, &b| {
            let angle = |w: usize| (at[&w] - at[&v]).to_angle();
            angle(a).total_cmp(&angle(b))
        });
    }
    let mut walked = BTreeSet::new();
    let mut out = Vec::new();
    for &[a, b] in edges {
        for start in [(a, b), (b, a)] {
            let (mut u, mut v) = start;
            let mut ring = Vec::new();
            while walked.insert((u, v)) {
                ring.push(u);
                let next = &around[&v];
                let back = next.iter().position(|&w| w == u)?;
                (u, v) = (v, next[(back + next.len() - 1) % next.len()]);
            }
            if !ring.is_empty() {
                out.push(ring);
            }
        }
    }
    Some(out)
}

fn blocks(at: &BTreeMap<usize, DVec2>, a: usize, b: usize, p: usize, q: usize) -> bool {
    if [p, q].contains(&a) || [p, q].contains(&b) {
        return false;
    }
    let (a, b, p, q) = (at[&a], at[&b], at[&p], at[&q]);
    turn(a, b, p) * turn(a, b, q) <= 0.0 && turn(p, q, a) * turn(p, q, b) <= 0.0
}

fn bridge(at: &BTreeMap<usize, DVec2>, outer: &mut Vec<usize>, holes: &[Vec<usize>]) -> Option<()> {
    let mut waiting: Vec<&Vec<usize>> = holes.iter().collect();
    while let Some(hole) = waiting.pop() {
        let mut links = Vec::new();
        for (k, &from) in outer.iter().enumerate() {
            for (h, &to) in hole.iter().enumerate() {
                links.push((at[&from].distance_squared(at[&to]), k, h));
            }
        }
        links.sort_by(|a, b| a.0.total_cmp(&b.0));
        let clear = |from: usize, to: usize| {
            let walls = std::iter::once(&*outer)
                .chain(std::iter::once(hole))
                .chain(waiting.iter().copied());
            walls.into_iter().all(|ring| {
                (0..ring.len()).all(|i| !blocks(at, from, to, ring[i], ring[(i + 1) % ring.len()]))
            })
        };
        let inward = |k: usize, to: usize| {
            let n = outer.len();
            let (prev, here, next) = (
                at[&outer[(k + n - 1) % n]],
                at[&outer[k]],
                at[&outer[(k + 1) % n]],
            );
            let p = at[&to];
            if turn(prev, here, next) >= 0.0 {
                turn(prev, here, p) > 0.0 && turn(here, next, p) > 0.0
            } else {
                turn(prev, here, p) > 0.0 || turn(here, next, p) > 0.0
            }
        };
        let &(_, k, h) =
            (links.iter()).find(|&&(_, k, h)| inward(k, hole[h]) && clear(outer[k], hole[h]))?;
        let mut joined = outer[..=k].to_vec();
        joined.extend((0..=hole.len()).map(|i| hole[(h + i) % hole.len()]));
        joined.extend_from_slice(&outer[k..]);
        *outer = joined;
    }
    Some(())
}

fn clip_ears(at: &BTreeMap<usize, DVec2>, mut ring: Vec<usize>) -> Option<Vec<[usize; 3]>> {
    let mut out = Vec::new();
    while ring.len() > 3 {
        let n = ring.len();
        let mut best: Option<(f64, usize)> = None;
        for i in 0..n {
            let ear = [ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]];
            let [a, b, c] = ear.map(|v| at[&v]);
            let area = turn(a, b, c);
            let longest = (a.distance_squared(b))
                .max(b.distance_squared(c))
                .max(c.distance_squared(a));
            let quality = area / longest;
            if quality <= EPS || best.is_some_and(|(q, _)| q >= quality) {
                continue;
            }
            let blocked = ring.iter().any(|v| {
                !ear.contains(v) && {
                    let p = at[v];
                    let slack = -TOLERANCE * longest.sqrt();
                    turn(a, b, p) >= slack && turn(b, c, p) >= slack && turn(c, a, p) >= slack
                }
            });
            if !blocked {
                best = Some((quality, i));
            }
        }
        let (_, i) = best?;
        out.push([ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]]);
        ring.remove(i);
    }
    out.push([ring[0], ring[1], ring[2]]);
    Some(out)
}

fn regions(
    points: &Points,
    face: &Face,
    on_edges: &BTreeMap<Edge, Vec<usize>>,
) -> Option<Vec<Vec<[usize; 3]>>> {
    let n = face.corners.len();
    let mut used = Vec::new();
    let mut edges = BTreeSet::new();
    for i in 0..n {
        let (a, b) = (face.corners[i], face.corners[(i + 1) % n]);
        let among = on_edges.get(&edge(a, b)).map_or(&[][..], Vec::as_slice);
        let chain = chain(points, among, a, b);
        edges.extend(chain.windows(2).map(|w| edge(w[0], w[1])));
        used.extend(chain);
    }
    used.extend(face.segments.iter().flatten());
    for &[a, b] in &face.segments {
        let chain = chain(points, &used, a, b);
        edges.extend(chain.windows(2).map(|w| edge(w[0], w[1])));
    }
    let normal = face.polygon.normal;
    let right = normal.any_orthonormal_vector();
    let up = normal.cross(right);
    let at: BTreeMap<usize, DVec2> = (used.iter())
        .map(|&i| (i, DVec2::new(right.dot(points.at[i]), up.dot(points.at[i]))))
        .collect();
    let (outlines, holes): (Vec<_>, Vec<_>) =
        (rings(&at, &edges)?.into_iter()).partition(|ring| signed_area(&at, ring) > 0.0);
    let mut inner: Vec<Vec<Vec<usize>>> = vec![Vec::new(); outlines.len()];
    for hole in holes {
        let holder = (0..outlines.len())
            .filter(|&i| {
                !hole.iter().any(|v| outlines[i].contains(v))
                    && contains(&at, &outlines[i], at[&hole[0]])
            })
            .min_by(|&a, &b| {
                signed_area(&at, &outlines[a]).total_cmp(&signed_area(&at, &outlines[b]))
            });
        if let Some(i) = holder {
            inner[i].push(hole);
        }
    }
    (outlines.into_iter().zip(inner))
        .map(|(mut outline, holes)| {
            bridge(&at, &mut outline, &holes)?;
            clip_ears(&at, outline)
        })
        .collect()
}

fn closed(points: &mut Points, polygons: &[Polygon]) -> bool {
    let mut open: BTreeMap<(usize, usize), i32> = BTreeMap::new();
    for polygon in polygons {
        let ring: Vec<usize> = polygon.vertices.iter().map(|&p| points.weld(p)).collect();
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            *open.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 };
        }
    }
    open.values().all(|&balance| balance == 0)
}

pub(super) fn union(a: &[Polygon], b: &[Polygon]) -> Option<Vec<Polygon>> {
    let mut points = Points::within(TOLERANCE);
    let mut left = faces(&mut points, a);
    let mut right = faces(&mut points, b);
    for first in &mut left {
        for second in &mut right {
            if first.low.cmple(second.high).all() && second.low.cmple(first.high).all() {
                if !spend(1) {
                    return None;
                }
                meet(&mut points, first, second)?;
            }
        }
    }
    let mut on_edges: BTreeMap<Edge, Vec<usize>> = BTreeMap::new();
    for face in left.iter().chain(&right) {
        let n = face.corners.len();
        for &p in face.segments.iter().flatten() {
            for i in 0..n {
                let (a, b) = (face.corners[i], face.corners[(i + 1) % n]);
                if along_segment(&points, p, a, b).is_some() {
                    on_edges.entry(edge(a, b)).or_default().push(p);
                }
            }
        }
    }
    let mut out = Vec::new();
    for (side, other) in [(&left, b), (&right, a)] {
        let (low, high) = bounds(other);
        let outside =
            |p: DVec3| p.cmplt(low).any() || p.cmpgt(high).any() || !point_inside(other, p);
        for face in side {
            let n = face.corners.len();
            let whole = face.segments.is_empty()
                && (0..n).all(|i| {
                    !on_edges.contains_key(&edge(face.corners[i], face.corners[(i + 1) % n]))
                });
            let polygon = face.polygon;
            if whole {
                let centre = polygon.vertices.iter().sum::<DVec3>() / n as f64;
                if outside(centre) {
                    out.push(polygon.clone());
                }
                continue;
            }
            for region in regions(&points, face, &on_edges)? {
                let sample = region[0].iter().map(|&i| points.at[i]).sum::<DVec3>() / 3.0;
                if !outside(sample) {
                    continue;
                }
                for triangle in region {
                    out.push(Polygon::with_plane(
                        &triangle.map(|i| points.at[i]),
                        polygon.normal,
                        polygon.w,
                        polygon.face,
                        polygon.color,
                    )?);
                }
            }
        }
    }
    (!out.is_empty() && closed(&mut points, &out)).then_some(out)
}

fn sheets(polygons: &[Polygon]) -> Vec<Vec<&Polygon>> {
    let mut out: Vec<Vec<&Polygon>> = Vec::new();
    for polygon in polygons {
        let found = out.iter_mut().find(|sheet| {
            let first = sheet[0];
            first.color == polygon.color
                && first.face == polygon.face
                && first.normal.dot(polygon.normal) > 1.0 - 1e-9
                && (first.w - polygon.w).abs() <= TOLERANCE
        });
        match found {
            Some(sheet) => sheet.push(polygon),
            None => out.push(vec![polygon]),
        }
    }
    out
}

struct Sheet<'a> {
    polygons: Vec<&'a Polygon>,
    at: BTreeMap<usize, DVec2>,
    outlines: Vec<Vec<usize>>,
}

fn outline<'a>(points: &mut Points, polygons: Vec<&'a Polygon>) -> Option<Sheet<'a>> {
    let normal = polygons[0].normal;
    let right = normal.any_orthonormal_vector();
    let up = normal.cross(right);
    let loops: Vec<Vec<usize>> = (polygons.iter())
        .map(|polygon| polygon.vertices.iter().map(|&p| points.weld(p)).collect())
        .collect();
    let among: Vec<usize> = loops.iter().flatten().copied().collect();
    let mut sides = BTreeSet::new();
    for corners in &loops {
        for i in 0..corners.len() {
            let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
            for side in chain(points, &among, a, b).windows(2) {
                let (from, to) = (side[0], side[1]);
                if from != to && !sides.remove(&(to, from)) && !sides.insert((from, to)) {
                    return None;
                }
            }
        }
    }
    let at: BTreeMap<usize, DVec2> = (among.iter())
        .map(|&i| (i, DVec2::new(right.dot(points.at[i]), up.dot(points.at[i]))))
        .collect();
    let edges = sides.into_iter().map(|(a, b)| edge(a, b)).collect();
    let outlines = rings(&at, &edges)?;
    Some(Sheet {
        polygons,
        at,
        outlines,
    })
}

fn corners_of(points: &Points, ring: &[usize]) -> Vec<usize> {
    let n = ring.len();
    (0..n)
        .filter(|&i| {
            let (a, b) = (ring[(i + n - 1) % n], ring[(i + 1) % n]);
            along_segment(points, ring[i], a, b).is_none()
        })
        .map(|i| ring[i])
        .collect()
}

pub(super) fn merged(polygons: &[Polygon]) -> Option<Vec<Polygon>> {
    let mut out = Vec::new();
    for shell in split_components(polygons.to_vec()) {
        out.extend(merged_shell(&shell)?);
    }
    let volume = signed_volume(polygons);
    let drift = (signed_volume(&out) - volume).abs();
    (!out.is_empty() && drift <= TOLERANCE * volume.abs().max(1.0)).then_some(out)
}

fn merged_shell(polygons: &[Polygon]) -> Option<Vec<Polygon>> {
    let mut points = Points::within(TOLERANCE);
    let sheets: Vec<Sheet> = (sheets(polygons).into_iter())
        .map(|sheet| outline(&mut points, sheet))
        .collect::<Option<_>>()?;
    let corners: Vec<usize> = (sheets.iter())
        .flat_map(|sheet| &sheet.outlines)
        .flat_map(|ring| corners_of(&points, ring))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let mut out = Vec::new();
    for sheet in &sheets {
        let mut at = sheet.at.clone();
        let normal = sheet.polygons[0].normal;
        let right = normal.any_orthonormal_vector();
        let up = normal.cross(right);
        let w = sheet.polygons[0].w;
        let here: Vec<usize> = (corners.iter().copied())
            .filter(|&i| (normal.dot(points.at[i]) - w).abs() <= TOLERANCE)
            .collect();
        let rings: Vec<Vec<usize>> = (sheet.outlines.iter())
            .map(|ring| {
                let kept: Vec<usize> = (ring.iter().copied())
                    .filter(|v| corners.binary_search(v).is_ok())
                    .collect();
                let mut full = Vec::new();
                for i in 0..kept.len() {
                    let side = chain(&points, &here, kept[i], kept[(i + 1) % kept.len()]);
                    full.extend_from_slice(&side[..side.len() - 1]);
                }
                full
            })
            .collect();
        for &i in rings.iter().flatten() {
            at.insert(i, DVec2::new(right.dot(points.at[i]), up.dot(points.at[i])));
        }
        let (outlines, holes): (Vec<_>, Vec<_>) =
            (rings.into_iter()).partition(|ring| signed_area(&at, ring) > 0.0);
        let mut inner: Vec<Vec<Vec<usize>>> = vec![Vec::new(); outlines.len()];
        for hole in holes {
            let holder = (0..outlines.len())
                .filter(|&i| {
                    !hole.iter().any(|v| outlines[i].contains(v))
                        && contains(&at, &outlines[i], at[&hole[0]])
                })
                .min_by(|&a, &b| {
                    signed_area(&at, &outlines[a]).total_cmp(&signed_area(&at, &outlines[b]))
                });
            if let Some(i) = holder {
                inner[i].push(hole);
            }
        }
        for (mut ring, holes) in outlines.into_iter().zip(inner) {
            bridge(&at, &mut ring, &holes)?;
            for triangle in clip_ears(&at, ring)? {
                let [a, b, c] = triangle.map(|i| at[&i]);
                let sample = (a + b + c) / 3.0;
                let covered = sheet.polygons.iter().any(|polygon| {
                    let shape: Vec<DVec2> = (polygon.vertices.iter())
                        .map(|&p| DVec2::new(right.dot(p), up.dot(p)))
                        .collect();
                    (0..shape.len())
                        .all(|i| turn(shape[i], shape[(i + 1) % shape.len()], sample) >= 0.0)
                });
                if !covered {
                    continue;
                }
                let polygon = sheet.polygons[0];
                out.push(Polygon::with_plane(
                    &triangle.map(|i| points.at[i]),
                    polygon.normal,
                    polygon.w,
                    polygon.face,
                    polygon.color,
                )?);
            }
        }
    }
    closed(&mut points, &out).then_some(out)
}
