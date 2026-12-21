//! Geometry shared by search, simplification and dynamic obstruction checks.

use std::cmp::Ordering;

use glam::{Vec2, Vec3, Vec3Swizzles};
use rook_dom::{Dom, InstanceId};
use rook_physics::{Filter, Physics, Region, part_box, part_shape};
use rook_types::{CFrame, PartShape};

use super::Agent;

pub(super) mod footprint;

pub(super) const STEP: f32 = 0.5;
const SUPPORT_REACH: f32 = 65.0;
const FLAT_EPSILON: f32 = 1e-4;

#[derive(Clone, Copy)]
struct Rect {
    lo: Vec2,
    hi: Vec2,
}

impl Rect {
    fn contains(&self, p: Vec2) -> bool {
        self.lo.cmple(p).all() && p.cmple(self.hi).all()
    }

    // Intersect the line's x and z parameter intervals. Merely touching
    // the edge is allowed. A bounding rectangle over a diagonal would
    // wrongly report obstructions well away from the segment.
    fn intersects(&self, a: Vec2, b: Vec2) -> bool {
        let mut enter = 0.0f32;
        let mut exit = 1.0f32;
        for axis in 0..2 {
            let d = b[axis] - a[axis];
            if d == 0.0 {
                if a[axis] <= self.lo[axis] || a[axis] >= self.hi[axis] {
                    return false;
                }
            } else {
                let t0 = (self.lo[axis] - a[axis]) / d;
                let t1 = (self.hi[axis] - a[axis]) / d;
                enter = enter.max(t0.min(t1));
                exit = exit.min(t0.max(t1));
            }
        }
        enter < exit
    }
}

// Project onto the block's local horizontal axes. Its world bounding
// box includes empty corners when the block is rotated.
fn project(axis: Vec2, p: Vec2) -> Vec2 {
    Vec2::new(axis.dot(p), axis.perp_dot(p))
}

pub(super) fn upright_contains(dom: &Dom, part: InstanceId, point: Vec2) -> Option<bool> {
    Some(footprint::Footprint::of(dom, part)?.contains_strict(point))
}

#[derive(Clone, Copy)]
struct Wall {
    axis: Vec2,
    area: Rect,
}

impl Wall {
    fn world(area: Rect) -> Self {
        Self {
            axis: Vec2::X,
            area,
        }
    }

    fn contains(&self, p: Vec2) -> bool {
        if self.axis == Vec2::X {
            self.area.contains(p)
        } else {
            self.area.contains(project(self.axis, p))
        }
    }

    fn intersects(&self, a: Vec2, b: Vec2) -> bool {
        if self.axis == Vec2::X {
            self.area.intersects(a, b)
        } else {
            self.area
                .intersects(project(self.axis, a), project(self.axis, b))
        }
    }
}

#[derive(Clone, Copy)]
struct Surface {
    axis: Vec2,
    area: Rect,
    top: f32,
}

impl Surface {
    fn contains(&self, p: Vec2) -> bool {
        self.area.contains(project(self.axis, p))
    }

    fn bias(&self, p: Vec2) -> Vec2 {
        let q = project(self.axis, p);
        let perp = Vec2::new(-self.axis.y, self.axis.x);
        let mut bias = Vec2::ZERO;
        if q.x == self.area.lo.x {
            bias += self.axis;
        } else if q.x == self.area.hi.x {
            bias -= self.axis;
        }
        if q.y == self.area.lo.y {
            bias += perp;
        } else if q.y == self.area.hi.y {
            bias -= perp;
        }
        bias
    }
}

fn measured_material_rank(material: &str) -> u8 {
    match material {
        "Wood" => 4,
        "Grass" => 3,
        "Plastic" => 2,
        "Concrete" => 1,
        _ => 0,
    }
}

fn material_order(material: &str) -> (u8, &str) {
    (measured_material_rank(material), material)
}

fn axis_aligned(surface: &Surface) -> bool {
    surface.axis.x == 0.0 || surface.axis.y == 0.0
}

fn overlaps_open_cell(surface: &Surface, cell: &Rect) -> bool {
    let corners = [
        cell.lo,
        Vec2::new(cell.hi.x, cell.lo.y),
        Vec2::new(cell.lo.x, cell.hi.y),
        cell.hi,
    ];
    let first = project(surface.axis, corners[0]);
    let mut lo = first;
    let mut hi = first;
    for corner in corners.into_iter().skip(1) {
        let projected = project(surface.axis, corner);
        lo = lo.min(projected);
        hi = hi.max(projected);
    }
    surface.area.lo.x < hi.x
        && lo.x < surface.area.hi.x
        && surface.area.lo.y < hi.y
        && lo.y < surface.area.hi.y
}

// Merge only coplanar strips with a common full edge. The union stays
// rectangular, so testing both endpoints covers the entire segment.
// Join the tiles before insetting the perimeter for the agent's footprint.
fn join_tiles(tiles: &mut Vec<Surface>, radius: f32) {
    for axis in 0..2 {
        let cross = 1 - axis;
        tiles.sort_unstable_by(|a, b| {
            a.top
                .total_cmp(&b.top)
                .then_with(|| a.axis.x.total_cmp(&b.axis.x))
                .then_with(|| a.axis.y.total_cmp(&b.axis.y))
                .then_with(|| a.area.lo[cross].total_cmp(&b.area.lo[cross]))
                .then_with(|| a.area.hi[cross].total_cmp(&b.area.hi[cross]))
                .then_with(|| a.area.lo[axis].total_cmp(&b.area.lo[axis]))
        });
        tiles.dedup_by(|next, prev| {
            if next.top != prev.top
                || next.axis != prev.axis
                || next.area.lo[cross] != prev.area.lo[cross]
                || next.area.hi[cross] != prev.area.hi[cross]
                || next.area.lo[axis] > prev.area.hi[axis]
            {
                return false;
            }
            prev.area.hi[axis] = prev.area.hi[axis].max(next.area.hi[axis]);
            true
        });
    }
    for tile in tiles {
        let pad = radius * tile.axis.abs().element_sum();
        tile.area.lo += pad;
        tile.area.hi -= pad;
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Support {
    pub(super) top: f32,
    pub(super) material: &'static str,
}

#[derive(Default)]
pub(super) struct Geometry {
    walls: Vec<Wall>,
    floors: Vec<Surface>,
    materials: Vec<(Surface, f32)>,
    supports: Vec<(Surface, &'static str)>,
}

fn horizontal_surface(dom: &Dom, part: InstanceId, top: f32) -> Option<Surface> {
    let cf = dom
        .cframe_property(part, "CFrame")
        .unwrap_or(CFrame::IDENTITY);
    if !dom.is_a(part, "Part")
        || part_shape(dom, part) != PartShape::Block
        || cf.rotation.y_axis.xz().length_squared() > 1e-12
    {
        return None;
    }
    let size = dom.vector3_property(part, "Size")?;
    let axis = cf.rotation.x_axis.xz().normalize();
    let center = project(axis, cf.position.xz());
    let extent = size.xz() * 0.5;
    Some(Surface {
        axis,
        area: Rect {
            lo: center - extent,
            hi: center + extent,
        },
        top,
    })
}

fn floor_surface(
    dom: &Dom,
    part: InstanceId,
    top: f32,
    agent: &Agent,
) -> Option<(Surface, &'static str)> {
    let material = dom
        .enum_item_property(part, "Material")
        .unwrap_or("Plastic");
    let cost = agent.costs.get(material).copied().unwrap_or(1.0);
    if !cost.is_finite() {
        return None;
    }
    Some((horizontal_surface(dom, part, top)?, material))
}

#[derive(Clone, Copy)]
struct EndpointSurface {
    surface: Surface,
    bottom: f32,
    supported: bool,
}

fn endpoint_support(blocks: &[EndpointSurface], p: Vec3, height: f32) -> Option<f32> {
    let point = p.xz();
    let mut covering = Vec::new();
    let mut bottoms = Vec::new();
    for &block in blocks {
        if !block.surface.contains(point) {
            continue;
        }
        covering.push(block);
        bottoms.push(block.bottom);
    }
    bottoms.sort_unstable_by(f32::total_cmp);
    let mut selected: Option<(f32, f32)> = None;
    for block in covering {
        if !block.supported {
            continue;
        }
        let surface = block.surface;
        let distance = (p.y - surface.top.ceil()).abs();
        if distance >= SUPPORT_REACH {
            continue;
        }
        let above = bottoms.partition_point(|&bottom| bottom <= surface.top + FLAT_EPSILON);
        if let Some(&bottom) = bottoms.get(above)
            && bottom.floor() - surface.top.ceil() < height
        {
            continue;
        }
        let better = match selected {
            None => true,
            Some((current_distance, current_top)) => {
                distance
                    .total_cmp(&current_distance)
                    .then_with(|| surface.top.total_cmp(&current_top))
                    == Ordering::Less
            }
        };
        if better {
            selected = Some((distance, surface.top));
        }
    }
    selected.map(|(_, top)| top)
}

#[cfg(test)]
fn nearest_support(surfaces: &[Surface], p: Vec3) -> Option<f32> {
    let mut selected: Option<(f32, f32)> = None;
    for surface in surfaces {
        if !surface.contains(p.xz()) {
            continue;
        }
        let distance = (p.y - surface.top.ceil()).abs();
        if distance >= SUPPORT_REACH {
            continue;
        }
        let better = match selected {
            None => true,
            Some((current_distance, current_top)) => {
                distance
                    .total_cmp(&current_distance)
                    .then_with(|| surface.top.total_cmp(&current_top))
                    == Ordering::Less
            }
        };
        if better {
            selected = Some((distance, surface.top));
        }
    }
    selected.map(|(_, top)| top)
}

impl Geometry {
    fn build(dom: &Dom, parts: &[InstanceId], ground: f32, agent: &Agent) -> Self {
        let mut geometry = Self::default();
        for &part in parts {
            let Some((lo, hi)) = part_box(dom, part) else {
                continue;
            };
            if (hi.y - ground).abs() <= STEP {
                let material = dom
                    .enum_item_property(part, "Material")
                    .unwrap_or("Plastic");
                let cost = agent.costs.get(material).copied().unwrap_or(1.0);
                if cost.is_finite() {
                    let Some((surface, material)) = floor_surface(dom, part, hi.y, agent) else {
                        continue;
                    };
                    geometry.floors.push(surface);
                    geometry.supports.push((surface, material));
                    if !agent.costs.is_empty() {
                        geometry.materials.push((surface, cost));
                    }
                    continue;
                }
            } else if hi.y <= ground + STEP || lo.y >= ground + agent.height {
                continue;
            }
            let world = Rect {
                lo: lo.xz() - agent.radius,
                hi: hi.xz() + agent.radius,
            };
            let wall = match footprint::Footprint::of(dom, part) {
                Some(footprint) if !footprint.axis_aligned() => Wall {
                    axis: footprint.axis(),
                    area: footprint.expanded_rect(agent.radius),
                },
                _ => Wall::world(world),
            };
            geometry.walls.push(wall);
        }
        join_tiles(&mut geometry.floors, agent.radius);
        geometry
            .materials
            .sort_by(|(a, _), (b, _)| b.top.total_cmp(&a.top));
        geometry
    }

    pub(super) fn read(
        dom: &mut Dom,
        physics: &mut Physics,
        points: &[Vec3],
        agent: &Agent,
        margin: f32,
    ) -> Self {
        let ground = points[0].y;
        let mut min = points[0];
        let mut max = points[0];
        for &p in points {
            min = min.min(p);
            max = max.max(p);
        }
        let reach = agent.radius + margin;
        min -= Vec3::new(reach, STEP + 0.01, reach);
        max += Vec3::new(reach, agent.height, reach);
        let size = max - min;
        let center = min + size * 0.5;
        if !size.is_finite() || !center.is_finite() || size.min_element() <= 0.0 {
            return Self::default();
        }
        let region = Region::Box {
            cframe: CFrame::from_position(center),
            size,
        };
        let filter = Filter {
            respect_can_collide: true,
            ..Filter::default()
        };
        let parts = physics.parts_in_bounds(dom, region, &filter, 0);
        Self::build(dom, &parts, ground, agent)
    }

    pub(super) fn read_supported(
        dom: &mut Dom,
        physics: &mut Physics,
        start: Vec3,
        finish: Vec3,
        agent: &Agent,
        margin: f32,
    ) -> Option<(Self, f32)> {
        if !start.is_finite() || !finish.is_finite() {
            return None;
        }
        let reach = agent.radius + margin;
        let mut min = start.min(finish);
        let mut max = start.max(finish);
        min -= Vec3::new(reach, SUPPORT_REACH + 1.0 + STEP, reach);
        max += Vec3::new(reach, SUPPORT_REACH + 1.0 + agent.height, reach);
        let size = max - min;
        let center = min + size * 0.5;
        if !size.is_finite() || !center.is_finite() || size.min_element() <= 0.0 {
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
        let parts = physics.parts_in_bounds(dom, region, &filter, 0);
        let mut blocks = Vec::new();
        for &part in &parts {
            let Some((lo, hi)) = part_box(dom, part) else {
                continue;
            };
            let Some(surface) = horizontal_surface(dom, part, hi.y) else {
                continue;
            };
            let material = dom
                .enum_item_property(part, "Material")
                .unwrap_or("Plastic");
            let cost = agent.costs.get(material).copied().unwrap_or(1.0);
            blocks.push(EndpointSurface {
                surface,
                bottom: lo.y,
                supported: cost.is_finite(),
            });
        }
        let ground = endpoint_support(&blocks, start, agent.height)?;
        let finish_ground = endpoint_support(&blocks, finish, agent.height)?;
        if (ground - finish_ground).abs() > FLAT_EPSILON {
            return None;
        }
        let start_floor = Vec3::new(start.x, ground, start.z);
        let finish_floor = Vec3::new(finish.x, ground, finish.z);
        let geometry = Self::read(dom, physics, &[start_floor, finish_floor], agent, margin);
        Some((geometry, ground))
    }

    pub(super) fn clear(&self, a: Vec3, b: Vec3) -> bool {
        let (a, b) = (a.xz(), b.xz());
        // A convex support must cover the entire sweep. Conservative for
        // tiled ground, but never interpolate across a gap between parts.
        self.floors
            .iter()
            .any(|floor| floor.contains(a) && floor.contains(b))
            && !self.walls.iter().any(|wall| wall.intersects(a, b))
    }

    pub(super) fn initial_contact(&self, a: Vec3, b: Vec3) -> bool {
        const TILE: f32 = 64.0;
        let (a, b) = (a.xz(), b.xz());
        if !self
            .floors
            .iter()
            .any(|floor| floor.contains(a) && floor.contains(b))
        {
            return true;
        }
        let seam = Vec2::new((a.x.min(b.x) / TILE).floor() * TILE + TILE, a.y);
        let crosses_junction = a.y == b.y && a.y.rem_euclid(TILE) == 0.0 && seam.x < a.x.max(b.x);
        self.walls.iter().any(|wall| {
            wall.intersects(a, b)
                && !(crosses_junction
                    && wall.contains(seam)
                    && !wall.contains(a)
                    && !wall.contains(b))
        })
    }

    pub(super) fn cost(&self, p: Vec3) -> f32 {
        self.materials
            .iter()
            .find(|(floor, _)| floor.contains(p.xz()))
            .map_or(1.0, |(_, cost)| *cost)
    }

    pub(super) fn weighted(&self) -> bool {
        !self.materials.is_empty()
    }

    pub(super) fn support(&self, p: Vec3) -> Option<Support> {
        let point = p.xz();
        let mut selected: Option<(&(Surface, &'static str), Vec2)> = None;
        for candidate in &self.supports {
            let (surface, material) = *candidate;
            if !surface.contains(point) {
                continue;
            }
            let bias = surface.bias(point);
            let better = match selected {
                None => true,
                Some((current, current_bias)) => {
                    let (current_surface, current_material) = *current;
                    match surface.top.total_cmp(&current_surface.top) {
                        Ordering::Greater => true,
                        Ordering::Less => false,
                        Ordering::Equal => {
                            bias.x
                                .total_cmp(&current_bias.x)
                                .then_with(|| bias.y.total_cmp(&current_bias.y))
                                .then_with(|| surface.axis.x.total_cmp(&current_surface.axis.x))
                                .then_with(|| surface.axis.y.total_cmp(&current_surface.axis.y))
                                .then_with(|| {
                                    surface.area.lo.x.total_cmp(&current_surface.area.lo.x)
                                })
                                .then_with(|| {
                                    surface.area.lo.y.total_cmp(&current_surface.area.lo.y)
                                })
                                .then_with(|| {
                                    surface.area.hi.x.total_cmp(&current_surface.area.hi.x)
                                })
                                .then_with(|| {
                                    surface.area.hi.y.total_cmp(&current_surface.area.hi.y)
                                })
                                .then_with(|| material.cmp(current_material))
                                == Ordering::Greater
                        }
                    }
                }
            };
            if better {
                selected = Some((candidate, bias));
            }
        }
        let selected = selected?;
        let (candidate, _) = selected;
        let (surface, material) = *candidate;
        let mut chosen = material;
        if axis_aligned(&surface) {
            let cell = Rect {
                lo: Vec2::new(point.x.floor(), point.y.floor()),
                hi: Vec2::new(point.x.floor() + 1.0, point.y.floor() + 1.0),
            };
            let mut preferred = material_order(chosen);
            for candidate in &self.supports {
                let (candidate_surface, candidate_material) = *candidate;
                if candidate_surface.top.total_cmp(&surface.top) != Ordering::Equal
                    || !axis_aligned(&candidate_surface)
                    || !overlaps_open_cell(&candidate_surface, &cell)
                {
                    continue;
                }
                let order = material_order(candidate_material);
                if order > preferred {
                    preferred = order;
                    chosen = candidate_material;
                }
            }
        }
        Some(Support {
            top: surface.top,
            material: chosen,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn surface(axis: Vec2, lo: Vec2, hi: Vec2, top: f32) -> Surface {
        Surface {
            axis,
            area: Rect { lo, hi },
            top,
        }
    }

    fn geometry(supports: Vec<(&'static str, Surface)>) -> Geometry {
        Geometry {
            supports: supports
                .into_iter()
                .map(|(material, surface)| (surface, material))
                .collect(),
            ..Geometry::default()
        }
    }

    fn label(world: &Geometry, p: Vec3) -> &'static str {
        world.support(p).unwrap().material
    }

    fn split_x(seam: f32, left: &'static str, right: &'static str) -> Vec<(&'static str, Surface)> {
        vec![
            (
                left,
                surface(
                    Vec2::X,
                    Vec2::new(seam - 30.0, -15.0),
                    Vec2::new(seam, 15.0),
                    10.0,
                ),
            ),
            (
                right,
                surface(
                    Vec2::X,
                    Vec2::new(seam, -15.0),
                    Vec2::new(seam + 30.0, 15.0),
                    10.0,
                ),
            ),
        ]
    }

    fn split_z(
        seam: f32,
        negative: &'static str,
        positive: &'static str,
    ) -> Vec<(&'static str, Surface)> {
        vec![
            (
                negative,
                surface(
                    Vec2::X,
                    Vec2::new(-15.0, seam - 30.0),
                    Vec2::new(15.0, seam),
                    10.0,
                ),
            ),
            (
                positive,
                surface(
                    Vec2::X,
                    Vec2::new(-15.0, seam),
                    Vec2::new(15.0, seam + 30.0),
                    10.0,
                ),
            ),
        ]
    }

    #[test]
    fn support_tie_takes_positive_x_side_in_either_order() {
        let negative = surface(Vec2::X, Vec2::new(-30.0, -15.0), Vec2::new(0.0, 15.0), 10.0);
        let positive = surface(Vec2::X, Vec2::new(0.0, -15.0), Vec2::new(30.0, 15.0), 10.0);
        let p = Vec3::new(0.0, 10.0, 0.0);
        assert_eq!(
            label(
                &geometry(vec![("negative", negative), ("positive", positive)]),
                p
            ),
            "positive"
        );
        assert_eq!(
            label(
                &geometry(vec![("positive", positive), ("negative", negative)]),
                p
            ),
            "positive"
        );
    }

    #[test]
    fn support_tie_takes_positive_z_side_in_either_order() {
        let negative = surface(Vec2::X, Vec2::new(-15.0, -30.0), Vec2::new(15.0, 0.0), 10.0);
        let positive = surface(Vec2::X, Vec2::new(-15.0, 0.0), Vec2::new(15.0, 30.0), 10.0);
        let p = Vec3::new(0.0, 10.0, 0.0);
        assert_eq!(
            label(
                &geometry(vec![("negative", negative), ("positive", positive)]),
                p
            ),
            "positive"
        );
        assert_eq!(
            label(
                &geometry(vec![("positive", positive), ("negative", negative)]),
                p
            ),
            "positive"
        );
    }

    #[test]
    fn support_tie_uses_world_side_with_reversed_axis() {
        let negative_world_x = surface(
            Vec2::NEG_X,
            Vec2::new(0.0, -15.0),
            Vec2::new(30.0, 15.0),
            10.0,
        );
        let positive_world_x = surface(
            Vec2::NEG_X,
            Vec2::new(-30.0, -15.0),
            Vec2::new(0.0, 15.0),
            10.0,
        );
        let p = Vec3::new(0.0, 10.0, 0.0);
        assert_eq!(
            label(
                &geometry(vec![
                    ("negative", negative_world_x),
                    ("positive", positive_world_x)
                ]),
                p
            ),
            "positive"
        );
        assert_eq!(
            label(
                &geometry(vec![
                    ("positive", positive_world_x),
                    ("negative", negative_world_x)
                ]),
                p
            ),
            "positive"
        );
    }

    #[test]
    fn support_tie_at_corner_takes_positive_quadrant_in_any_order() {
        let tiles = [
            (
                "minus_minus",
                surface(Vec2::X, Vec2::new(-30.0, -30.0), Vec2::new(0.0, 0.0), 10.0),
            ),
            (
                "minus_plus",
                surface(Vec2::X, Vec2::new(-30.0, 0.0), Vec2::new(0.0, 30.0), 10.0),
            ),
            (
                "plus_minus",
                surface(Vec2::X, Vec2::new(0.0, -30.0), Vec2::new(30.0, 0.0), 10.0),
            ),
            (
                "plus_plus",
                surface(Vec2::X, Vec2::new(0.0, 0.0), Vec2::new(30.0, 30.0), 10.0),
            ),
        ];
        let p = Vec3::new(0.0, 10.0, 0.0);
        for order in [[0, 1, 2, 3], [3, 2, 1, 0], [2, 0, 3, 1], [1, 3, 0, 2]] {
            let supports = order
                .into_iter()
                .map(|i| tiles[i])
                .collect::<Vec<(&'static str, Surface)>>();
            assert_eq!(label(&geometry(supports), p), "plus_plus");
        }
    }

    #[test]
    fn support_still_prefers_the_highest_tied_surface() {
        let lower = surface(Vec2::X, Vec2::new(0.0, -30.0), Vec2::new(30.0, 30.0), 10.0);
        let higher = surface(Vec2::X, Vec2::new(-30.0, -30.0), Vec2::new(0.0, 30.0), 11.0);
        let p = Vec3::new(0.0, 11.0, 0.0);
        assert_eq!(
            label(&geometry(vec![("lower", lower), ("higher", higher)]), p),
            "higher"
        );
        assert_eq!(
            label(&geometry(vec![("higher", higher), ("lower", lower)]), p),
            "higher"
        );
    }

    #[test]
    fn support_tie_with_same_bounds_is_order_independent() {
        let same = surface(
            Vec2::X,
            Vec2::new(-30.0, -30.0),
            Vec2::new(30.0, 30.0),
            10.0,
        );
        let p = Vec3::new(0.0, 10.0, 0.0);
        assert_eq!(
            label(&geometry(vec![("Wood", same), ("Grass", same)]), p),
            label(&geometry(vec![("Grass", same), ("Wood", same)]), p)
        );
    }

    #[test]
    fn support_tie_with_overlapping_bounds_is_order_independent() {
        let first = surface(
            Vec2::X,
            Vec2::new(-30.0, -30.0),
            Vec2::new(30.0, 30.0),
            10.0,
        );
        let second = surface(
            Vec2::X,
            Vec2::new(-20.0, -20.0),
            Vec2::new(20.0, 20.0),
            10.0,
        );
        let p = Vec3::new(0.0, 10.0, 0.0);
        assert_eq!(
            label(&geometry(vec![("first", first), ("second", second)]), p),
            label(&geometry(vec![("second", second), ("first", first)]), p)
        );
    }
    #[test]
    fn support_shared_half_integer_cell_prefers_measured_material_order() {
        let materials = ["Wood", "Grass", "Plastic", "Concrete"];
        for high_index in 0..materials.len() {
            let high = materials[high_index];
            for &low in &materials[high_index + 1..] {
                for (left, right) in [(high, low), (low, high)] {
                    let forward = split_x(106.5, left, right);
                    let reverse = forward.iter().rev().copied().collect::<Vec<_>>();
                    for supports in [forward, reverse] {
                        for x in [106.0, 106.25, 106.5, 106.75] {
                            let p = Vec3::new(x, 10.0, 0.0);
                            assert_eq!(label(&geometry(supports.clone()), p), high);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn support_shared_half_integer_cell_prefers_material_across_z_and_negative_seams() {
        for (seam, zs) in [
            (106.5, [106.0, 106.25, 106.5, 106.75]),
            (-64.5, [-65.0, -64.75, -64.5, -64.25]),
        ] {
            for (negative, positive) in [("Concrete", "Wood"), ("Wood", "Concrete")] {
                let forward = split_z(seam, negative, positive);
                let reverse = forward.iter().rev().copied().collect::<Vec<_>>();
                for supports in [forward, reverse] {
                    for z in zs {
                        let p = Vec3::new(0.0, 10.0, z);
                        assert_eq!(label(&geometry(supports.clone()), p), "Wood");
                    }
                }
            }
        }
    }

    #[test]
    fn support_shared_negative_x_cell_prefers_wood_in_either_order() {
        for seam in [-64.5, -0.5] {
            for (left, right) in [("Concrete", "Wood"), ("Wood", "Concrete")] {
                let forward = split_x(seam, left, right);
                let reverse = forward.iter().rev().copied().collect::<Vec<_>>();
                for supports in [forward, reverse] {
                    for x in [seam - 0.5, seam - 0.25, seam, seam + 0.25] {
                        let p = Vec3::new(x, 10.0, 0.0);
                        assert_eq!(label(&geometry(supports.clone()), p), "Wood");
                    }
                }
            }
        }
    }

    #[test]
    fn support_integral_seam_keeps_positive_side_bias_against_precedence() {
        for seam in [0.0, 256.0, -64.0] {
            for (left, right) in [("Wood", "Concrete"), ("Concrete", "Wood")] {
                let forward = split_x(seam, left, right);
                let reverse = forward.iter().rev().copied().collect::<Vec<_>>();
                for supports in [forward, reverse] {
                    for x in [seam - 1.0, seam - 0.75, seam - 0.25] {
                        let p = Vec3::new(x, 10.0, 0.0);
                        assert_eq!(label(&geometry(supports.clone()), p), left);
                    }
                    for x in [seam, seam + 0.25, seam + 0.75, seam + 1.0] {
                        let p = Vec3::new(x, 10.0, 0.0);
                        assert_eq!(label(&geometry(supports.clone()), p), right);
                    }
                }
            }
        }
    }

    #[test]
    fn support_shared_half_integer_cell_same_material_stays_same() {
        for material in ["Wood", "Concrete"] {
            let forward = split_x(106.5, material, material);
            let reverse = forward.iter().rev().copied().collect::<Vec<_>>();
            for supports in [forward, reverse] {
                for x in [105.75, 106.0, 106.25, 106.5, 106.75, 107.0] {
                    let p = Vec3::new(x, 10.0, 0.0);
                    assert_eq!(label(&geometry(supports.clone()), p), material);
                }
            }
        }
    }

    #[test]
    fn support_shared_cell_unmeasured_materials_fall_back_deterministically() {
        let forward = split_x(106.5, "Steel", "Granite");
        let reverse = forward.iter().rev().copied().collect::<Vec<_>>();
        let point = Vec3::new(106.75, 10.0, 0.0);
        assert_eq!(
            label(&geometry(forward), point),
            label(&geometry(reverse), point)
        );
    }

    #[test]
    fn support_shared_cell_respects_different_surface_heights() {
        let lower = surface(
            Vec2::X,
            Vec2::new(70.0, -15.0),
            Vec2::new(106.5, 15.0),
            10.0,
        );
        let higher = surface(
            Vec2::X,
            Vec2::new(106.5, -15.0),
            Vec2::new(140.0, 15.0),
            11.0,
        );
        for supports in [
            vec![("Wood", lower), ("Concrete", higher)],
            vec![("Concrete", higher), ("Wood", lower)],
        ] {
            assert_eq!(
                label(&geometry(supports.clone()), Vec3::new(106.25, 10.0, 0.0)),
                "Wood"
            );
            assert_eq!(
                label(&geometry(supports.clone()), Vec3::new(106.75, 11.0, 0.0)),
                "Concrete"
            );
        }
    }

    #[test]
    fn projection_bound_is_strict_around_ceiling_support_top() {
        let base = Rect {
            lo: Vec2::new(-30.0, -30.0),
            hi: Vec2::new(30.0, 30.0),
        };
        let fractional = [surface(Vec2::X, base.lo, base.hi, 2000.25)];
        assert_eq!(
            nearest_support(&fractional, Vec3::new(0.0, 2065.75, 0.0)),
            Some(2000.25)
        );
        assert_eq!(
            nearest_support(&fractional, Vec3::new(0.0, 2066.0, 0.0)),
            None
        );
        assert_eq!(
            nearest_support(&fractional, Vec3::new(0.0, 1936.25, 0.0)),
            Some(2000.25)
        );
        assert_eq!(
            nearest_support(&fractional, Vec3::new(0.0, 1936.0, 0.0)),
            None
        );
        let integral = [surface(Vec2::X, base.lo, base.hi, 2001.0)];
        assert_eq!(
            nearest_support(&integral, Vec3::new(0.0, 2065.75, 0.0)),
            Some(2001.0)
        );
        assert_eq!(
            nearest_support(&integral, Vec3::new(0.0, 2066.0, 0.0)),
            None
        );
        assert_eq!(
            nearest_support(&integral, Vec3::new(0.0, 1936.25, 0.0)),
            Some(2001.0)
        );
        assert_eq!(
            nearest_support(&integral, Vec3::new(0.0, 1936.0, 0.0)),
            None
        );
    }

    #[test]
    fn stacked_selection_compares_projected_heights_and_breaks_ties_downward() {
        let lower = surface(Vec2::X, Vec2::splat(-30.0), Vec2::splat(30.0), 40.25);
        for (top, midpoint) in [(60.25, 51.0), (61.25, 51.5)] {
            let higher = surface(Vec2::X, Vec2::splat(-30.0), Vec2::splat(30.0), top);
            for surfaces in [[lower, higher], [higher, lower]] {
                let choose = |y| nearest_support(&surfaces, Vec3::new(0.0, y, 0.0));
                assert_eq!(choose(midpoint - 0.25), Some(40.25));
                assert_eq!(choose(midpoint), Some(40.25));
                assert_eq!(choose(midpoint + 0.01), Some(top));
            }
        }
    }

    #[test]
    fn projection_uses_the_nearest_floor_under_a_stack() {
        let base = Rect {
            lo: Vec2::new(-30.0, -30.0),
            hi: Vec2::new(30.0, 30.0),
        };
        let lower = surface(Vec2::X, base.lo, base.hi, 40.0);
        let higher = surface(Vec2::X, base.lo, base.hi, 60.0);
        for surfaces in [[lower, higher], [higher, lower]] {
            assert_eq!(
                nearest_support(&surfaces, Vec3::new(0.0, 40.0, 0.0)),
                Some(40.0)
            );
            assert_eq!(
                nearest_support(&surfaces, Vec3::new(0.0, 60.0, 0.0)),
                Some(60.0)
            );
        }
    }

    fn endpoint_block(top: f32, bottom: f32) -> EndpointSurface {
        EndpointSurface {
            surface: surface(Vec2::X, Vec2::new(-30.0, -30.0), Vec2::new(30.0, 30.0), top),
            bottom,
            supported: true,
        }
    }

    #[test]
    fn endpoint_headroom_skips_each_blocked_level_to_the_nearest_clear_floor() {
        let lower = endpoint_block(2000.25, 1999.25);
        let middle = endpoint_block(2004.25, 2003.25);
        let upper = endpoint_block(2008.25, 2006.25);
        let point = Vec3::new(0.0, 2000.5, 0.0);
        for blocks in [
            [lower, middle, upper],
            [upper, middle, lower],
            [middle, upper, lower],
        ] {
            assert_eq!(endpoint_support(&blocks, point, 5.0), Some(2008.25));
        }
        let near = endpoint_block(2004.25, 2003.25);
        let far = endpoint_block(2010.25, 2009.25);
        for blocks in [[lower, near, far], [far, near, lower]] {
            assert_eq!(endpoint_support(&blocks, point, 3.0), Some(2004.25));
        }
    }

    #[test]
    fn endpoint_headroom_keeps_reach_and_ignores_flush_walls() {
        let lower = endpoint_block(2000.25, 1999.25);
        let wall = endpoint_block(2008.25, 2000.25);
        let point = Vec3::new(0.0, 2000.5, 0.0);
        for blocks in [[lower, wall], [wall, lower]] {
            assert_eq!(endpoint_support(&blocks, point, 5.0), Some(2000.25));
        }
        let slab = EndpointSurface {
            supported: false,
            ..endpoint_block(2004.25, 2003.25)
        };
        let distant = endpoint_block(2070.25, 2069.25);
        for blocks in [vec![lower, slab, distant], vec![distant, slab, lower]] {
            assert_eq!(endpoint_support(&blocks, point, 5.0), None);
        }
    }

    #[test]
    fn endpoint_headroom_isolates_points_and_handles_dense_stacks() {
        let slab = surface(
            Vec2::X,
            Vec2::new(-10.0, -10.0),
            Vec2::new(10.0, 10.0),
            2004.25,
        );
        let mut blocks = vec![
            endpoint_block(2000.25, 1999.25),
            EndpointSurface {
                surface: slab,
                bottom: 2003.25,
                supported: true,
            },
        ];
        let covered = Vec3::new(0.0, 2000.5, 0.0);
        let clear = Vec3::new(20.0, 2000.5, 0.0);
        assert_eq!(endpoint_support(&blocks, covered, 5.0), Some(2004.25));
        assert_eq!(endpoint_support(&blocks, clear, 5.0), Some(2000.25));
        blocks.truncate(1);
        blocks.extend((0..20_000).map(|_| endpoint_block(2000.25, 1999.25)));
        assert_eq!(endpoint_support(&blocks, covered, 5.0), Some(2000.25));
    }

    use glam::Vec3;
    use rook_physics::part_box;
    use rook_types::{Value, Vector3};

    fn test_part(dom: &mut Dom, class: &str, size: Vec3, cf: CFrame) -> InstanceId {
        let id = dom.create_by_name(class).unwrap();
        dom.set_property_by_name(id, "Size", Value::Vector3(Vector3(size)))
            .unwrap();
        dom.set_property_by_name(id, "CFrame", Value::CFrame(cf))
            .unwrap();
        id
    }

    fn test_floor(dom: &mut Dom) -> InstanceId {
        test_part(
            dom,
            "Part",
            Vec3::new(400.0, 1.0, 400.0),
            CFrame::from_position(Vec3::new(0.0, -0.5, 0.0)),
        )
    }

    fn rotated_block(dom: &mut Dom, center: Vec3, size: Vec3, yaw: f32) -> InstanceId {
        let cf = CFrame {
            position: center,
            rotation: CFrame::angles(0.0, yaw, 0.0).rotation,
        };
        test_part(dom, "Part", size, cf)
    }

    fn build_walls(dom: &Dom, parts: &[InstanceId], radius: f32) -> Geometry {
        let agent = Agent {
            radius,
            ..Agent::default()
        };
        Geometry::build(dom, parts, 0.0, &agent)
    }

    fn at(x: f32, z: f32) -> Vec3 {
        Vec3::new(x, 0.0, z)
    }

    #[test]
    fn upright_contains_tests_translation_rotation_and_boundaries() {
        let mut dom = Dom::new();
        let center = Vec3::new(160.0, 2020.25, 160.0);
        let id = rotated_block(
            &mut dom,
            center,
            Vec3::new(8.0, 40.0, 8.0),
            std::f32::consts::FRAC_PI_4,
        );
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(160.0, 160.0)),
            Some(true)
        );
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(160.0, 155.0)),
            Some(true)
        );
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(155.0, 155.0)),
            Some(false)
        );
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(160.0, 154.0)),
            Some(false)
        );
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(157.171_57, 157.171_57)),
            Some(false)
        );
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(157.3, 157.3)),
            Some(true)
        );

        let mut dom = Dom::new();
        let center = Vec3::new(10.0, 20.0, -5.0);
        let id = rotated_block(&mut dom, center, Vec3::new(8.0, 40.0, 8.0), 0.6);
        let axis = CFrame::angles(0.0, 0.6, 0.0)
            .rotation
            .x_axis
            .xz()
            .normalize();
        let perp = Vec2::new(-axis.y, axis.x);
        let world = |x: f32, y: f32| Vec2::new(10.0, -5.0) + axis * x + perp * y;
        assert_eq!(upright_contains(&dom, id, world(0.0, 0.0)), Some(true));
        assert_eq!(upright_contains(&dom, id, world(3.9, -3.9)), Some(true));
        assert_eq!(upright_contains(&dom, id, world(4.1, 0.0)), Some(false));
        assert_eq!(upright_contains(&dom, id, world(6.0, 6.0)), Some(false));

        let mut dom = Dom::new();
        let id = rotated_block(
            &mut dom,
            Vec3::new(10.0, 20.0, -5.0),
            Vec3::new(2.0, 40.0, 8.0),
            std::f32::consts::FRAC_PI_2,
        );
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(13.5, -4.5)),
            Some(true)
        );
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(14.5, -5.0)),
            Some(false)
        );
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(10.0, -3.5)),
            Some(false)
        );

        let mut dom = Dom::new();
        let id = rotated_block(
            &mut dom,
            Vec3::new(0.0, 20.0, 0.0),
            Vec3::new(2.0, 40.0, 8.0),
            0.0,
        );
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(0.9998, 0.0)),
            Some(true)
        );
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(0.99995, 0.0)),
            Some(false)
        );
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(0.9997, 0.0)),
            Some(true)
        );
        assert_eq!(upright_contains(&dom, id, Vec2::new(1.0, 0.0)), Some(false));
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(0.0, 3.9998)),
            Some(true)
        );
        assert_eq!(
            upright_contains(&dom, id, Vec2::new(0.0, 3.99995)),
            Some(false)
        );
        assert_eq!(upright_contains(&dom, id, Vec2::new(0.0, 4.0)), Some(false));
    }

    #[test]
    fn upright_contains_rejects_unsupported_shapes_and_poses() {
        let identity = CFrame::from_position(Vec3::new(0.0, 20.0, 0.0));
        let point = Vec2::new(0.0, 0.0);
        let mut dom = Dom::new();
        let ball = test_part(&mut dom, "Part", Vec3::new(8.0, 8.0, 8.0), identity);
        dom.set_property_by_name(ball, "Shape", Value::Enum(0))
            .unwrap();
        assert_eq!(upright_contains(&dom, ball, point), None);
        let mut dom = Dom::new();
        let wedge = test_part(&mut dom, "WedgePart", Vec3::new(8.0, 8.0, 8.0), identity);
        assert_eq!(upright_contains(&dom, wedge, point), None);
        let mut dom = Dom::new();
        let tilted = test_part(
            &mut dom,
            "Part",
            Vec3::new(8.0, 8.0, 8.0),
            CFrame {
                position: Vec3::new(0.0, 20.0, 0.0),
                rotation: CFrame::angles(0.2, std::f32::consts::FRAC_PI_4, 0.0).rotation,
            },
        );
        assert_eq!(upright_contains(&dom, tilted, point), None);
        let mut dom = Dom::new();
        let zero = rotated_block(
            &mut dom,
            Vec3::new(0.0, 20.0, 0.0),
            Vec3::new(0.0, 40.0, 8.0),
            0.0,
        );
        assert_eq!(upright_contains(&dom, zero, point), None);
        let mut dom = Dom::new();
        let mesh = test_part(&mut dom, "MeshPart", Vec3::new(8.0, 8.0, 8.0), identity);
        assert_eq!(upright_contains(&dom, mesh, point), None);
    }

    #[test]
    fn oriented_wall_blocks_crossings_and_clears_rotated_corners() {
        let mut dom = Dom::new();
        let floor = test_floor(&mut dom);
        let blocker = rotated_block(
            &mut dom,
            Vec3::new(160.0, 20.0, 160.0),
            Vec3::new(8.0, 40.0, 8.0),
            std::f32::consts::FRAC_PI_4,
        );
        let world = build_walls(&dom, &[floor, blocker], 2.0);
        assert!(!world.clear(at(160.0, 160.0), at(160.0, 160.0)));
        assert!(!world.clear(at(160.0, 155.0), at(160.0, 155.0)));
        assert!(world.clear(at(155.0, 155.0), at(155.0, 155.0)));
        assert!(world.clear(at(170.0, 155.0), at(170.0, 155.0)));
        assert!(world.clear(at(155.0, 155.0), at(155.5, 154.8)));
        assert!(!world.clear(at(155.0, 155.0), at(170.0, 155.0)));
        assert!(!world.clear(at(156.4645, 156.4645), at(156.4645, 156.4645)));
        assert!(world.clear(at(155.686_65, 155.686_65), at(155.686_65, 155.686_65)));
        assert!(!world.initial_contact(at(155.0, 155.0), at(155.5, 154.8)));
        assert!(world.initial_contact(at(155.0, 155.0), at(170.0, 155.0)));
    }

    #[test]
    fn oriented_wall_tracks_translation_and_arbitrary_yaw() {
        let mut dom = Dom::new();
        let floor = test_floor(&mut dom);
        let center = Vec2::new(25.0, -10.0);
        let cf = CFrame {
            position: Vec3::new(center.x, 20.0, center.y),
            rotation: CFrame::angles(0.0, 0.6, 0.0).rotation,
        };
        let blocker = test_part(&mut dom, "Part", Vec3::new(8.0, 40.0, 8.0), cf);
        let world = build_walls(&dom, &[floor, blocker], 2.0);
        let axis = cf.rotation.x_axis.xz().normalize();
        let perp = Vec2::new(-axis.y, axis.x);
        let local = |x: f32, y: f32| {
            let p = center + axis * x + perp * y;
            at(p.x, p.y)
        };
        assert!(!world.clear(local(0.0, 0.0), local(0.0, 0.0)));
        assert!(!world.clear(local(3.9, 3.9), local(3.9, 3.9)));
        assert!(!world.clear(local(5.9, 0.0), local(5.9, 0.0)));
        assert!(world.clear(local(6.1, 0.0), local(6.1, 0.0)));
        assert!(world.clear(local(7.0, -7.0), local(7.0, 7.0)));
        assert!(!world.clear(local(-8.0, 0.0), local(8.0, 0.0)));
        assert!(world.clear(local(6.5, 6.5), local(7.0, 6.5)));
        assert!(world.initial_contact(local(-8.0, 0.0), local(8.0, 0.0)));
        assert!(!world.initial_contact(local(7.0, -7.0), local(7.0, 7.0)));
    }

    #[test]
    fn oriented_wall_radius_controls_clearance() {
        let c = std::f32::consts::FRAC_PI_4.cos();
        for (radius, offset, expected_clear) in [
            (1.0, 5.5, true),
            (2.0, 5.5, false),
            (2.0, 6.5, true),
            (3.0, 6.5, false),
        ] {
            let mut dom = Dom::new();
            let floor = test_floor(&mut dom);
            let blocker = rotated_block(
                &mut dom,
                Vec3::new(0.0, 20.0, 0.0),
                Vec3::new(8.0, 40.0, 8.0),
                std::f32::consts::FRAC_PI_4,
            );
            let world = build_walls(&dom, &[floor, blocker], radius);
            let p = at(-offset * c, -offset * c);
            assert_eq!(
                world.clear(p, p),
                expected_clear,
                "radius {radius} offset {offset}"
            );
        }
    }

    #[test]
    fn axis_aligned_walls_keep_world_aabb_bounds() {
        for yaw in [
            0.0,
            std::f32::consts::FRAC_PI_2,
            std::f32::consts::PI,
            3.0 * std::f32::consts::FRAC_PI_2,
        ] {
            let mut dom = Dom::new();
            let floor = test_floor(&mut dom);
            let blocker = rotated_block(
                &mut dom,
                Vec3::new(10.0, 20.0, -5.0),
                Vec3::new(2.0, 40.0, 8.0),
                yaw,
            );
            let world = build_walls(&dom, &[floor, blocker], 2.0);
            assert_eq!(world.walls.len(), 1, "yaw {yaw}");
            let (lo, hi) = part_box(&dom, blocker).unwrap();
            assert_eq!(world.walls[0].axis, Vec2::X, "yaw {yaw}");
            assert_eq!(world.walls[0].area.lo, lo.xz() - 2.0, "yaw {yaw}");
            assert_eq!(world.walls[0].area.hi, hi.xz() + 2.0, "yaw {yaw}");
        }
    }

    #[test]
    fn unsupported_shapes_keep_conservative_world_aabb_walls() {
        let mut dom = Dom::new();
        let floor = test_floor(&mut dom);
        let ball = test_part(
            &mut dom,
            "Part",
            Vec3::new(8.0, 8.0, 8.0),
            CFrame::from_position(Vec3::new(10.0, 4.0, -5.0)),
        );
        dom.set_property_by_name(ball, "Shape", Value::Enum(0))
            .unwrap();
        let world = build_walls(&dom, &[floor, ball], 2.0);
        let (lo, hi) = part_box(&dom, ball).unwrap();
        assert_eq!(world.walls.len(), 1);
        assert_eq!(world.walls[0].axis, Vec2::X);
        assert_eq!(world.walls[0].area.lo, lo.xz() - 2.0);
        assert_eq!(world.walls[0].area.hi, hi.xz() + 2.0);
        assert!(!world.clear(at(15.5, 0.5), at(15.5, 0.5)));

        let mut dom = Dom::new();
        let floor = test_floor(&mut dom);
        let wedge = test_part(
            &mut dom,
            "WedgePart",
            Vec3::new(8.0, 40.0, 8.0),
            CFrame::from_position(Vec3::new(10.0, 20.0, -5.0)),
        );
        let world = build_walls(&dom, &[floor, wedge], 2.0);
        let (lo, hi) = part_box(&dom, wedge).unwrap();
        assert_eq!(world.walls.len(), 1);
        assert_eq!(world.walls[0].axis, Vec2::X);
        assert_eq!(world.walls[0].area.lo, lo.xz() - 2.0);
        assert_eq!(world.walls[0].area.hi, hi.xz() + 2.0);
        assert!(!world.clear(at(15.5, 0.5), at(15.5, 0.5)));

        let mut dom = Dom::new();
        let floor = test_floor(&mut dom);
        let tilted = test_part(
            &mut dom,
            "Part",
            Vec3::new(8.0, 40.0, 8.0),
            CFrame {
                position: Vec3::new(10.0, 20.0, -5.0),
                rotation: CFrame::angles(0.2, std::f32::consts::FRAC_PI_4, 0.0).rotation,
            },
        );
        let world = build_walls(&dom, &[floor, tilted], 2.0);
        let (lo, hi) = part_box(&dom, tilted).unwrap();
        assert_eq!(world.walls.len(), 1);
        assert_eq!(world.walls[0].axis, Vec2::X);
        assert_eq!(world.walls[0].area.lo, lo.xz() - 2.0);
        assert_eq!(world.walls[0].area.hi, hi.xz() + 2.0);
        let corner = at(hi.x + 2.0 - 0.1, hi.z + 2.0 - 0.1);
        assert!(!world.clear(corner, corner));
    }
}
