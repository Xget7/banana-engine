//! Spatial visibility independent of GPU slot order. Nearby parts of
//! different meshes share a world cell. The index stores no GPU addresses,
//! so growing a batch can relocate it without reindexing any resident part.

use super::*;
use glam::IVec3;

const SIDE: f32 = 32.;
const UNINDEXED: u32 = u32::MAX;

// Keep the entire part in one loose cell. Large parts that would extend
// beyond its bounds get their own frustum test instead.
fn cell(key: IVec3) -> Aabb {
    let base = key.as_vec3() * SIDE;
    Aabb {
        min: base - SIDE * 0.5,
        max: base + SIDE * 1.5,
    }
}

#[derive(Debug)]
struct Cell {
    key: IVec3,
    users: u32,
}

#[derive(Debug, Default)]
pub(super) struct Grid {
    ids: FxHashMap<IVec3, u32>,
    cells: Vec<Cell>,
    free: Vec<u32>,
    // Batch index and local slot, independent of Z order and pool moves.
    slots: Vec<Vec<u32>>,
}

#[derive(Clone, Copy)]
pub(super) enum State {
    Outside,
    Inside,
    Edge,
}

impl Grid {
    pub(super) fn update(&mut self, batch: usize, at: usize, bounds: Aabb) {
        if batch >= self.slots.len() {
            self.slots.resize_with(batch + 1, Vec::new);
        }
        let slots = &mut self.slots[batch];
        if at >= slots.len() {
            slots.resize(at + 1, UNINDEXED);
        }
        let old = &mut slots[at];
        let next = (!bounds.is_empty())
            .then(|| {
                // Halve before adding to avoid overflow on very distant parts.
                let centre = bounds.min * 0.5 + bounds.max * 0.5;
                (centre / SIDE).floor().as_ivec3()
            })
            .filter(|&key| {
                let b = cell(key);
                b.min.cmple(bounds.min).all() && b.max.cmpge(bounds.max).all()
            });
        if *old != UNINDEXED {
            let prior = &mut self.cells[*old as usize];
            if Some(prior.key) == next {
                return;
            }
            prior.users -= 1;
            if prior.users == 0 {
                self.ids.remove(&prior.key);
                self.free.push(*old);
            }
        }
        let Some(key) = next else {
            *old = UNINDEXED;
            return;
        };
        *old = *self.ids.entry(key).or_insert_with(|| {
            let record = Cell { key, users: 0 };
            if let Some(id) = self.free.pop() {
                self.cells[id as usize] = record;
                id
            } else {
                self.cells.push(record);
                (self.cells.len() - 1) as u32
            }
        });
        self.cells[*old as usize].users += 1;
    }

    pub(super) fn classify(&self, view: &Frustum, margin: f32) -> Vec<State> {
        self.cells
            .iter()
            .map(|entry| {
                let bounds = cell(entry.key);
                if entry.users == 0 || !view.sees(bounds, margin) {
                    State::Outside
                } else if view.holds(bounds, margin) {
                    State::Inside
                } else {
                    State::Edge
                }
            })
            .collect()
    }
}

impl OpaqueView<'_> {
    pub(super) fn refine(&self, batch: usize, run: Range<u32>) -> impl Iterator<Item = Range<u32>> {
        let world = self.batches;
        let start = world.list[batch].region.start;
        let grid = world.spatial.as_ref().filter(|_| world.changed.is_empty());
        let visible = move |at| {
            let Some(grid) = grid else {
                return true;
            };
            let id = grid.slots[batch][(at - start) as usize];
            match self.cells.get(id as usize).copied().unwrap_or(State::Edge) {
                State::Inside => true,
                State::Outside => false,
                State::Edge => self
                    .view
                    .sees(world.pool.instances[at as usize].world_box(), self.margin),
            }
        };
        // Bound fragmentation even when a stream alternates between distant
        // cells. Trim either end freely. Only split across a full hidden chunk.
        let mut remaining = run;
        std::iter::from_fn(move || {
            if grid.is_none() {
                return (!remaining.is_empty()).then(|| std::mem::take(&mut remaining));
            }
            let first = remaining.find(|&slot| visible(slot))?;
            let mut end = first + 1;
            for slot in remaining.by_ref() {
                if visible(slot) {
                    end = slot + 1;
                } else if slot + 1 - end == CULL_SLOTS {
                    break;
                }
            }
            Some(first..end)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Mat3, Mat4};

    fn key(shape: PartShape) -> BatchKey {
        BatchKey {
            shape: DrawShape::Part(shape),
            images: Default::default(),
            double_sided: false,
        }
    }

    fn at(x: f32, size: f32) -> Instance {
        let part = PartInstance::plain(
            key(PartShape::Block).shape,
            Vec3::new(x, 0., 0.5),
            Mat3::IDENTITY,
            Vec3::splat(size),
        );
        Instance::new(&part, (Vec3::splat(-0.5), Vec3::splat(0.5)), [0; 3])
    }

    fn entries(batches: &Batches, view: &Frustum, margin: f32) -> Vec<u32> {
        let visible = batches.opaque_view(view, margin);
        (0..batches.order.len())
            .flat_map(|k| {
                visible
                    .runs(k)
                    .flatten()
                    .map(move |n| batches.picked(k, n).0)
            })
            .collect()
    }

    #[test]
    fn unrelated_meshes_share_cells_without_reordering_opaque_ties() {
        let mut pool = Batches::default();
        pool.index_space();
        let block = key(PartShape::Block);
        let ball = key(PartShape::Ball);
        for (entry, mesh, x) in [
            (9, block, 300.),
            (8, block, 0.),
            (7, ball, 0.),
            (6, block, 0.),
            (5, ball, 0.),
            (4, ball, 300.),
            (3, block, 300.),
        ] {
            pool.occupy(0, mesh, entry, at(x, 1.));
        }
        pool.refit();
        let camera = Frustum::of(Mat4::IDENTITY);
        let sun = Frustum::of(Mat4::from_translation(-Vec3::X * 300.));
        assert_eq!(pool.spatial.as_ref().unwrap().ids.len(), 2);
        assert_eq!(entries(&pool, &camera, 0.), [8, 6, 7, 5]);
        // A small hidden gap between two shadow casters stays in one draw.
        assert_eq!(entries(&pool, &sun, 0.), [9, 8, 6, 3, 4]);
    }

    #[test]
    fn moves_vacancies_and_relocation_keep_the_index_current() {
        let mut pool = Batches::default();
        pool.index_space();
        let block = key(PartShape::Block);
        let (batch, slot) = pool.occupy(0, block, 17, at(0., 1.));
        let view = Frustum::of(Mat4::IDENTITY);
        for i in 1..100 {
            pool.set(batch, slot, at(100. * i as f32, 1.));
            pool.refit();
            assert!(entries(&pool, &view, 0.).is_empty());
        }
        assert_eq!(pool.spatial.as_ref().unwrap().cells.len(), 1);
        pool.vacate(batch, slot);
        pool.refit();
        assert!(pool.spatial.as_ref().unwrap().ids.is_empty());
        assert_eq!(pool.occupy(0, block, 23, at(0., 1.)), (batch, slot));
        pool.refit();
        let old = pool.list[batch].region.start;
        // Grow once. Later allocations can reuse the original address.
        for i in 0..pool.list[batch].region.len() as u32 {
            pool.occupy(0, block, 25 + i, at(300., 1.));
        }
        pool.refit();
        assert_ne!(pool.list[batch].region.start, old);
        assert_eq!(entries(&pool, &view, 0.), [23]);
        pool.set(batch, slot, at(3., 1.));
        pool.refit();
        assert!(entries(&pool, &view, 0.).is_empty());
        assert_eq!(entries(&pool, &view, 2.), [23]);
        pool.set(batch, slot, at(200., 401.));
        pool.refit();
        assert_eq!(entries(&pool, &view, 0.), [23]);
    }

    #[test]
    fn fragmented_input_costs_at_most_one_split_per_hidden_chunk() {
        let mut pool = Batches::default();
        pool.index_space();
        let block = key(PartShape::Block);
        for n in 0..64 {
            // Every original chunk contains visible slots. A gap spanning
            // two chunks still warrants one split, alternating slots don't.
            let visible = !(10..26).contains(&n) && n % 2 == 0;
            pool.occupy(0, block, n, at(if visible { 0. } else { 300. }, 1.));
        }
        pool.refit();
        let camera = Frustum::of(Mat4::IDENTITY);
        let pass = pool.opaque_view(&camera, 0.);
        let first = pool.list[0].region.start;
        let ranges: Vec<_> = pass
            .runs(0)
            .map(|r| r.start - first..r.end - first)
            .collect();
        assert_eq!(ranges, [0..9, 26..63]);
    }

    #[test]
    fn camera_cuts_preserve_every_visible_slot_in_order() {
        let mut pool = Batches::default();
        pool.index_space();
        let block = key(PartShape::Block);
        let mut parts = Vec::new();
        for i in 0..1024 {
            let pose = PartInstance::plain(
                block.shape,
                Vec3::new((i % 32) as f32 - 16., 0., (i / 32) as f32 - 16.) * 24.,
                Mat3::from_rotation_y(i as f32),
                Vec3::new(3., 2., if i % 37 == 0 { 170. } else { 6. }),
            );
            let part = Instance::new(&pose, (Vec3::splat(-0.5), Vec3::splat(0.5)), [0; 3]);
            pool.occupy(0, block, i, part);
            parts.push(part.world_box());
        }
        pool.refit();
        let (_, slots, chunks, _) = pool.draw(0);
        let (mut coarse, mut refined) = (0usize, 0usize);
        for i in 0..20 {
            let direction = Mat3::from_rotation_y(i as f32) * Vec3::Z;
            let camera = Camera::look_at(Vec3::ZERO, direction);
            let view = Frustum::of(camera.view_projection(1.4));
            let visible = entries(&pool, &view, MOTION_STUDS);
            coarse += cull::seen_runs(&view, chunks, CULL_SLOTS, MOTION_STUDS, slots.clone())
                .map(|span| span.len())
                .sum::<usize>();
            refined += visible.len();
            assert!(visible.windows(2).all(|pair| pair[0] < pair[1]));
            for (n, &bounds) in parts.iter().enumerate() {
                if view.sees(bounds, MOTION_STUDS) {
                    assert!(
                        visible.binary_search(&(n as u32)).is_ok(),
                        "camera {i} slot {n}"
                    );
                }
            }
        }
        assert!(refined < coarse, "submitted {refined} slots vs {coarse}");
        eprintln!("camera sweep submitted {refined} slots vs {coarse}");
    }
}
