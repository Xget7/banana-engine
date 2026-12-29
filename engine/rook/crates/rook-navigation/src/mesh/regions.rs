use glam::IVec2;

use super::outline::NEIGHBORS;
use super::raster::{Area, Grid, Window};

pub(super) const BORDER_REGION: u32 = 1 << 31;

const CLIMB: i32 = 1;

#[derive(Clone, Copy)]
pub(super) struct Field<'a> {
    pub(super) areas: &'a Grid<Area>,
    pub(super) heights: Option<&'a Grid<i32>>,
}

impl Field<'_> {
    pub(super) fn height(&self, cell: IVec2) -> i32 {
        self.heights.map_or(0, |heights| heights.get(cell))
    }

    pub(super) fn joins(&self, from: IVec2, to: IVec2) -> bool {
        self.areas.get(to).is_floor() && (self.height(from) - self.height(to)).abs() <= CLIMB
    }
}

pub(super) struct Regions<'a> {
    pub(super) ids: Grid<u32>,
    pub(super) field: Field<'a>,
}

impl Regions<'_> {
    pub(super) fn label(&self, tile: Window, cell: IVec2) -> u32 {
        let region = self.ids.get(cell);
        if region == 0 || tile.index(cell).is_some() {
            return region;
        }
        border(tile, cell)
    }

    pub(super) fn beyond(&self, tile: Window, from: IVec2, to: IVec2) -> u32 {
        if self.field.joins(from, to) {
            self.label(tile, to)
        } else {
            0
        }
    }
}

fn border(tile: Window, cell: IVec2) -> u32 {
    let side = [
        cell.x < tile.lo.x,
        cell.x >= tile.hi.x,
        cell.y < tile.lo.y,
        cell.y >= tile.hi.y,
    ]
    .iter()
    .take_while(|&&outside| !outside)
    .count();
    BORDER_REGION | side as u32
}

#[derive(Clone, Copy, Default)]
struct Sweep {
    above: Above,
    cells: usize,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Above {
    #[default]
    Nothing,
    One(usize),
    Several,
}

pub(super) fn sweep(field: Field, bounds: Window) -> Vec<Vec<IVec2>> {
    let mut regions: Vec<Vec<IVec2>> = Vec::new();
    let mut owner = Grid::<usize>::new(bounds);
    for z in bounds.lo.y..bounds.hi.y {
        let runs = runs(field, bounds, z);
        let mut beneath = vec![0; regions.len()];
        let mut sweeps = vec![Sweep::default(); runs.len()];
        for (sweep, run) in sweeps.iter_mut().zip(&runs) {
            for &cell in run {
                let above = cell - IVec2::Y;
                let Some(region) = owner.get(above).checked_sub(1) else {
                    continue;
                };
                if field.areas.get(above) != field.areas.get(cell) || !field.joins(above, cell) {
                    continue;
                }
                if sweep.above == Above::Nothing || sweep.above == Above::One(region) {
                    sweep.above = Above::One(region);
                    sweep.cells += 1;
                    beneath[region] += 1;
                } else {
                    sweep.above = Above::Several;
                }
            }
        }
        for (sweep, run) in sweeps.into_iter().zip(runs) {
            let region = match sweep.above {
                Above::One(region) if beneath[region] == sweep.cells => region,
                _ => {
                    regions.push(Vec::new());
                    regions.len() - 1
                }
            };
            for &cell in &run {
                owner.set(cell, region + 1);
            }
            regions[region].extend(run);
        }
    }
    regions
}

fn runs(field: Field, bounds: Window, z: i32) -> Vec<Vec<IVec2>> {
    let mut runs: Vec<Vec<IVec2>> = Vec::new();
    let mut before = Area::default();
    for x in bounds.lo.x..bounds.hi.x {
        let cell = IVec2::new(x, z);
        let area = field.areas.get(cell);
        if area.is_floor() && (area != before || !field.joins(cell - IVec2::X, cell)) {
            runs.push(Vec::new());
        }
        if area.is_floor()
            && let Some(run) = runs.last_mut()
        {
            run.push(cell);
        }
        before = area;
    }
    runs
}

struct Region {
    id: u32,
    area: Area,
    cells: Vec<IVec2>,
    around: Vec<u32>,
}

impl Region {
    fn touches_once(&self, other: &Self) -> bool {
        self.area == other.area && self.around.iter().filter(|&&id| id == other.id).count() == 1
    }

    fn replace(&mut self, old: u32, new: u32) {
        for id in &mut self.around {
            if *id == old {
                *id = new;
            }
        }
        collapse(&mut self.around);
    }

    fn take(&mut self, other: &mut Self) {
        let rest = |around: &[u32], met: u32| {
            let at = around.iter().position(|&id| id == met).unwrap_or(0);
            let n = around.len();
            (1..n).map(|k| around[(at + k) % n]).collect::<Vec<_>>()
        };
        let mut around = rest(&self.around, other.id);
        around.extend(rest(&other.around, self.id));
        self.around = around;
        self.cells.append(&mut other.cells);
        other.around.clear();
    }
}

fn collapse(around: &mut Vec<u32>) {
    around.dedup();
    while around.len() > 1 && around.first() == around.last() {
        around.pop();
    }
}

fn surroundings(own: u32, label: impl Fn(IVec2, IVec2) -> u32, cells: &[IVec2]) -> Vec<u32> {
    let Some(start) = cells.iter().find_map(|&cell| {
        (0..NEIGHBORS.len())
            .find(|&side| label(cell, cell + NEIGHBORS[side]) != own)
            .map(|side| (cell, side))
    }) else {
        return Vec::new();
    };
    let (mut cell, mut side) = start;
    let mut around = Vec::new();
    loop {
        let next = cell + NEIGHBORS[side];
        let beyond = label(cell, next);
        if beyond == own {
            cell = next;
            side = (side + 3) % 4;
        } else {
            around.push(beyond);
            side = (side + 1) % 4;
        }
        if (cell, side) == start {
            break;
        }
    }
    collapse(&mut around);
    around
}

fn smallest_neighbor(regions: &[Region], region: &Region) -> Option<usize> {
    region
        .around
        .iter()
        .filter(|&&id| id != 0 && id & BORDER_REGION == 0)
        .filter_map(|&id| regions.iter().position(|other| other.id == id))
        .filter(|&i| region.touches_once(&regions[i]) && regions[i].touches_once(region))
        .min_by_key(|&i| regions[i].cells.len())
}

pub(super) fn absorb(
    field: Field,
    tile: Window,
    swept: Vec<Vec<IVec2>>,
    limit: usize,
) -> Vec<Vec<IVec2>> {
    let mut ids = Grid::<u32>::new(tile);
    for (id, cells) in (1..).zip(&swept) {
        for &cell in cells {
            ids.set(cell, id);
        }
    }
    let label = |from: IVec2, to: IVec2| {
        if !field.joins(from, to) {
            0
        } else if tile.index(to).is_some() {
            ids.get(to)
        } else {
            border(tile, to)
        }
    };
    let mut regions: Vec<Region> = (1..)
        .zip(swept)
        .map(|(id, cells)| Region {
            id,
            area: cells
                .first()
                .map_or(Area::default(), |&cell| field.areas.get(cell)),
            around: surroundings(id, label, &cells),
            cells,
        })
        .collect();
    let mut settled = false;
    while !settled {
        settled = true;
        for i in 0..regions.len() {
            let region = &regions[i];
            if region.cells.is_empty() || (region.cells.len() > limit && region.around.contains(&0))
            {
                continue;
            }
            let Some(target) = smallest_neighbor(&regions, region) else {
                continue;
            };
            let Ok([region, other]) = regions.get_disjoint_mut([i, target]) else {
                continue;
            };
            let (old, new) = (region.id, other.id);
            other.take(region);
            for region in &mut regions {
                region.replace(old, new);
            }
            settled = false;
        }
    }
    regions.retain(|region| !region.cells.is_empty());
    regions
        .into_iter()
        .map(|region| {
            let mut cells = region.cells;
            cells.sort_by_key(|cell| (cell.y, cell.x));
            cells
        })
        .collect()
}
