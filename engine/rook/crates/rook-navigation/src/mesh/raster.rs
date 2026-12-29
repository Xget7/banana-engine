use glam::{IVec2, Mat3, Vec2, Vec3, Vec3Swizzles};
use rook_types::PartShape;

use super::super::geometry::SnapshotPart;

const SNAP: f32 = 1e-3;
const AXIS: f32 = 1e-5;
const SLIVER: f32 = 1e-5;
const HALF_CELL: f32 = 0.5;
const BARRED: u8 = u8::MAX;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Area {
    pub(super) clearance: u8,
    pub(super) zone: u8,
}

impl Area {
    pub(super) fn is_floor(self) -> bool {
        self.clearance != 0
    }

    pub(super) fn is_barred(self) -> bool {
        self.zone == BARRED
    }
}

#[derive(Clone, Debug)]
pub(super) struct Rates(Vec<f32>);

impl Default for Rates {
    fn default() -> Self {
        Self(vec![1.0])
    }
}

impl Rates {
    pub(super) fn zone(&mut self, rate: f32) -> Option<u8> {
        if !rate.is_finite() {
            return Some(BARRED);
        }
        let known = self.0.iter().position(|&known| known == rate);
        let at = known.unwrap_or_else(|| {
            self.0.push(rate);
            self.0.len() - 1
        });
        u8::try_from(at).ok().filter(|&zone| zone != BARRED)
    }

    pub(super) fn apart(&mut self) -> Option<u8> {
        self.separate(1.0)
    }

    pub(super) fn separate(&mut self, rate: f32) -> Option<u8> {
        if !rate.is_finite() {
            return Some(BARRED);
        }
        let at = u8::try_from(self.0.len())
            .ok()
            .filter(|&zone| zone != BARRED)?;
        self.0.push(rate);
        Some(at)
    }

    pub(super) fn of(&self, area: Area) -> f32 {
        self.0
            .get(usize::from(area.zone))
            .copied()
            .unwrap_or(f32::INFINITY)
    }

    pub(super) fn least(&self) -> f32 {
        self.0.iter().copied().fold(1.0, f32::min)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Window {
    pub(super) lo: IVec2,
    pub(super) hi: IVec2,
}

impl Window {
    pub(super) fn cells(self) -> usize {
        let size = (self.hi - self.lo).max(IVec2::ZERO);
        size.x as usize * size.y as usize
    }

    pub(super) fn index(self, cell: IVec2) -> Option<usize> {
        (cell.cmpge(self.lo).all() && cell.cmplt(self.hi).all()).then(|| {
            let at = cell - self.lo;
            at.y as usize * (self.hi.x - self.lo.x) as usize + at.x as usize
        })
    }

    pub(super) fn iter(self) -> impl Iterator<Item = IVec2> {
        (self.lo.y..self.hi.y)
            .flat_map(move |z| (self.lo.x..self.hi.x).map(move |x| IVec2::new(x, z)))
    }

    pub(super) fn border(self) -> impl Iterator<Item = IVec2> {
        self.iter()
            .filter(move |cell| cell.cmpeq(self.lo).any() || cell.cmpeq(self.hi - 1).any())
    }

    fn clamp(self, lo: IVec2, hi: IVec2) -> Self {
        Self {
            lo: lo.max(self.lo),
            hi: hi.min(self.hi),
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Grid<T> {
    pub(super) window: Window,
    data: Vec<T>,
}

impl<T: Copy + Default> Grid<T> {
    pub(super) fn new(window: Window) -> Self {
        Self {
            window,
            data: vec![T::default(); window.cells()],
        }
    }

    pub(super) fn get(&self, cell: IVec2) -> T {
        self.window
            .index(cell)
            .and_then(|i| self.data.get(i).copied())
            .unwrap_or_default()
    }

    pub(super) fn row(&self, z: i32, from: i32, to: i32) -> &[T] {
        let from = from.max(self.window.lo.x);
        let to = to.min(self.window.hi.x);
        self.window
            .index(IVec2::new(from, z))
            .filter(|_| from < to)
            .and_then(|start| self.data.get(start..start + (to - from) as usize))
            .unwrap_or_default()
    }

    pub(super) fn at(&self, index: usize) -> T {
        self.data.get(index).copied().unwrap_or_default()
    }

    pub(super) fn set_at(&mut self, index: usize, value: T) {
        if let Some(slot) = self.data.get_mut(index) {
            *slot = value;
        }
    }

    pub(super) fn set(&mut self, cell: IVec2, value: T) {
        if let Some(slot) = self.window.index(cell).and_then(|i| self.data.get_mut(i)) {
            *slot = value;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Outline {
    Aligned,
    Turned([Vec2; 4]),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Block {
    pub(super) lo: IVec2,
    pub(super) hi: IVec2,
    pub(super) bottom: i32,
    pub(super) top: i32,
    pub(super) surface: f32,
    pub(super) material: &'static str,
    outline: Outline,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Solid {
    Block(Block),
    Unknown(Block),
}

impl Solid {
    pub(super) fn block(self) -> Block {
        match self {
            Self::Block(block) | Self::Unknown(block) => block,
        }
    }
}

fn aligned(rotation: Mat3) -> bool {
    rotation
        .to_cols_array()
        .iter()
        .all(|v| v.abs() <= AXIS || (v.abs() - 1.0).abs() <= AXIS)
}

fn low(value: f32) -> i32 {
    (value + SNAP).floor() as i32
}

fn high(value: f32) -> i32 {
    (value - SNAP).ceil() as i32
}

fn separation(corners: [Vec2; 4], point: Vec2) -> f32 {
    let edges = || (0..4).map(|i| (corners[(i + 3) % 4], corners[i]));
    let sides = edges().map(|(a, b)| (b - a).perp_dot(point - a));
    let (lo, hi) = sides.fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), side| {
        (lo.min(side), hi.max(side))
    });
    if lo >= 0.0 || hi <= 0.0 {
        return 0.0;
    }
    edges()
        .map(|(a, b)| {
            let along = b - a;
            let t = (along.dot(point - a) / along.length_squared()).clamp(0.0, 1.0);
            point.distance(a + along * t)
        })
        .fold(f32::INFINITY, f32::min)
}

impl Block {
    #[cfg(test)]
    pub(super) fn flat(window: Window, top: i32) -> Self {
        Self {
            lo: window.lo,
            hi: window.hi,
            bottom: 0,
            top,
            surface: top as f32,
            material: "Plastic",
            outline: Outline::Aligned,
        }
    }

    pub(super) fn covers(&self, cell: IVec2) -> bool {
        if cell.cmplt(self.lo).any() || cell.cmpge(self.hi).any() {
            return false;
        }
        match self.outline {
            Outline::Aligned => true,
            Outline::Turned(corners) => {
                let point = cell.as_vec2() + HALF_CELL;
                let center = (corners[0] + corners[2]) * 0.5;
                [corners[1] - corners[0], corners[3] - corners[0]]
                    .iter()
                    .all(|side| {
                        let length = side.length();
                        ((point - center).dot(*side) / length).abs()
                            < length * 0.5 + HALF_CELL - SLIVER
                    })
            }
        }
    }

    pub(super) fn distance(&self, point: Vec2) -> f32 {
        match self.outline {
            Outline::Aligned => point.distance(point.clamp(self.lo.as_vec2(), self.hi.as_vec2())),
            Outline::Turned(corners) => separation(corners, point),
        }
    }

    pub(super) fn cells(&self, window: Window) -> impl Iterator<Item = IVec2> {
        let block = *self;
        window
            .clamp(self.lo, self.hi)
            .iter()
            .filter(move |&cell| block.covers(cell))
    }
}

pub(super) fn solid(part: &SnapshotPart) -> Option<Solid> {
    let (lo, hi) = part.boxed()?;
    let mut block = Block {
        lo: IVec2::new(low(lo.x), low(lo.z)),
        hi: IVec2::new(high(hi.x), high(hi.z)),
        bottom: low(lo.y),
        top: high(hi.y),
        surface: hi.y,
        material: part.material,
        outline: Outline::Aligned,
    };
    if !part.is_part() || part.shape() != PartShape::Block {
        return Some(Solid::Unknown(block));
    }
    let rotation = part.cframe().rotation;
    if aligned(rotation) {
        return Some(Solid::Block(block));
    }
    if (rotation.y_axis - Vec3::Y).abs().max_element() > AXIS {
        return Some(Solid::Unknown(block));
    }
    let half = part.raw_size()? * 0.5;
    let center = part.cframe().position.xz();
    let across = rotation.x_axis.xz() * half.x;
    let along = rotation.z_axis.xz() * half.z;
    block.outline = Outline::Turned([
        center - across - along,
        center + across - along,
        center + across + along,
        center - across + along,
    ]);
    Some(Solid::Block(block))
}
