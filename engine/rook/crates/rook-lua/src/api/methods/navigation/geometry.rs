//! Geometry shared by search, simplification and dynamic obstruction checks.

use glam::{Vec2, Vec3, Vec3Swizzles};
use rook_dom::Dom;
use rook_physics::{Filter, Physics, Region, part_box, part_shape};
use rook_types::{CFrame, PartShape};

use super::Agent;

pub(super) const STEP: f32 = 0.5;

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

#[derive(Default)]
pub(super) struct Geometry {
    walls: Vec<Rect>,
    floors: Vec<Surface>,
    materials: Vec<(Surface, f32)>,
}

impl Geometry {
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
        let mut geometry = Self::default();
        for part in physics.parts_in_bounds(dom, region, &filter, 0) {
            let Some((lo, hi)) = part_box(dom, part) else {
                continue;
            };
            if (hi.y - ground).abs() <= STEP {
                let cost = dom
                    .enum_item_property(part, "Material")
                    .and_then(|name| agent.costs.get(name))
                    .copied()
                    .unwrap_or(1.0);
                if cost.is_finite() {
                    let cf = dom
                        .cframe_property(part, "CFrame")
                        .unwrap_or(CFrame::IDENTITY);
                    if !dom.is_a(part, "Part")
                        || part_shape(dom, part) != PartShape::Block
                        || cf.rotation.y_axis.xz().length_squared() > 1e-12
                    {
                        continue;
                    }
                    let Some(size) = dom.vector3_property(part, "Size") else {
                        continue;
                    };
                    let axis = cf.rotation.x_axis.xz().normalize();
                    let center = project(axis, cf.position.xz());
                    let extent = size.xz() * 0.5;
                    let surface = Surface {
                        axis,
                        area: Rect {
                            lo: center - extent,
                            hi: center + extent,
                        },
                        top: hi.y,
                    };
                    geometry.floors.push(surface);
                    if !agent.costs.is_empty() {
                        geometry.materials.push((surface, cost));
                    }
                    continue;
                }
            } else if hi.y <= ground + STEP || lo.y >= ground + agent.height {
                continue;
            }
            geometry.walls.push(Rect {
                lo: lo.xz() - agent.radius,
                hi: hi.xz() + agent.radius,
            });
        }
        join_tiles(&mut geometry.floors, agent.radius);
        geometry
            .materials
            .sort_by(|(a, _), (b, _)| b.top.total_cmp(&a.top));
        geometry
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

    pub(super) fn cost(&self, p: Vec3) -> f32 {
        self.materials
            .iter()
            .find(|(floor, _)| floor.contains(p.xz()))
            .map_or(1.0, |(_, cost)| *cost)
    }

    pub(super) fn weighted(&self) -> bool {
        !self.materials.is_empty()
    }
}
