use std::cmp::Ordering;

use glam::{IVec2, IVec3};

use super::polygons::Polygon;

const INSERTION_LIMIT: usize = 7;
const NINTHER_LIMIT: usize = 40;

#[derive(Clone, Copy)]
struct Leaf {
    polygon: Option<usize>,
    lo: IVec3,
    hi: IVec3,
}

impl Leaf {
    fn new(shape: &Polygon, top: i32, polygon: Option<usize>) -> Option<Self> {
        let lo = shape.corners.iter().copied().reduce(IVec2::min)?;
        let hi = shape.corners.iter().copied().reduce(IVec2::max)?;
        Some(Self {
            polygon,
            lo: IVec3::new(lo.x, top, lo.y),
            hi: IVec3::new(hi.x, top, hi.y),
        })
    }
}

pub(super) fn scan_order(
    polygons: &[Polygon],
    top: i32,
    others: &[(i32, Vec<Polygon>)],
) -> Vec<usize> {
    let mut order = Vec::with_capacity(polygons.len());
    let mut first = 0;
    for shapes in polygons.chunk_by(|a, b| a.tile == b.tile) {
        let mut shapes: Vec<(&Polygon, i32, Option<usize>)> = shapes
            .iter()
            .zip(first..)
            .map(|(shape, index)| (shape, top, Some(index)))
            .collect();
        first += shapes.len();
        for (top, others) in others {
            let tile = shapes[0].0.tile;
            for other in others.iter().filter(|other| other.tile == tile) {
                let at = shapes
                    .iter()
                    .position(|(shape, below, _)| (shape.born, *below) > (other.born, *top))
                    .unwrap_or(shapes.len());
                shapes.insert(at, (other, *top, None));
            }
        }
        let mut leaves: Vec<Leaf> = shapes
            .into_iter()
            .filter_map(|(shape, top, index)| Leaf::new(shape, top, index))
            .collect();
        split(&mut leaves);
        order.extend(leaves.into_iter().filter_map(|leaf| leaf.polygon));
    }
    order
}

fn split(leaves: &mut [Leaf]) {
    if leaves.len() < 2 {
        return;
    }
    let (lo, hi) = leaves
        .iter()
        .fold((IVec3::MAX, IVec3::MIN), |(lo, hi), leaf| {
            (lo.min(leaf.lo), hi.max(leaf.hi))
        });
    let size = hi - lo;
    let axis = [1, 2].into_iter().fold(
        0,
        |best, axis| if size[axis] > size[best] { axis } else { best },
    );
    sort(leaves, &|a, b| a.lo[axis].cmp(&b.lo[axis]));
    let (near, far) = leaves.split_at_mut(leaves.len() / 2);
    split(near);
    split(far);
}

fn insertion<T>(items: &mut [T], compare: &impl Fn(&T, &T) -> Ordering) {
    for end in 1..items.len() {
        let mut at = end;
        while at > 0 && compare(&items[at - 1], &items[at]).is_gt() {
            items.swap(at - 1, at);
            at -= 1;
        }
    }
}

fn median<T>(items: &[T], [a, b, c]: [usize; 3], compare: &impl Fn(&T, &T) -> Ordering) -> usize {
    let order = |i: usize, j: usize| compare(&items[i], &items[j]);
    if order(a, b).is_lt() {
        if order(b, c).is_lt() {
            b
        } else if order(a, c).is_lt() {
            c
        } else {
            a
        }
    } else if order(b, c).is_gt() {
        b
    } else if order(a, c).is_lt() {
        a
    } else {
        c
    }
}

fn pivot<T>(items: &[T], compare: &impl Fn(&T, &T) -> Ordering) -> usize {
    let n = items.len();
    let (mut first, mut middle, mut last) = (0, n / 2, n - 1);
    if n == INSERTION_LIMIT {
        return middle;
    }
    if n > NINTHER_LIMIT {
        let step = n / 8;
        first = median(items, [first, first + step, first + 2 * step], compare);
        middle = median(items, [middle - step, middle, middle + step], compare);
        last = median(items, [last - 2 * step, last - step, last], compare);
    }
    median(items, [first, middle, last], compare)
}

fn exchange<T>(items: &mut [T], a: usize, b: usize, count: usize) {
    for i in 0..count {
        items.swap(a + i, b + i);
    }
}

fn sort<T>(items: &mut [T], compare: &impl Fn(&T, &T) -> Ordering) {
    let n = items.len();
    if n < INSERTION_LIMIT {
        insertion(items, compare);
        return;
    }
    items.swap(0, pivot(items, compare));
    let (mut equal_low, mut low) = (1, 1);
    let (mut high, mut equal_high) = (n, n);
    loop {
        while low < high {
            match compare(&items[low], &items[0]) {
                Ordering::Greater => break,
                Ordering::Equal => {
                    items.swap(equal_low, low);
                    equal_low += 1;
                }
                Ordering::Less => {}
            }
            low += 1;
        }
        while low < high {
            match compare(&items[high - 1], &items[0]) {
                Ordering::Less => break,
                Ordering::Equal => {
                    items.swap(high - 1, equal_high - 1);
                    equal_high -= 1;
                }
                Ordering::Greater => {}
            }
            high -= 1;
        }
        if low >= high {
            break;
        }
        items.swap(low, high - 1);
        low += 1;
        high -= 1;
    }
    let (less, greater) = (low - equal_low, equal_high - high);
    let count = equal_low.min(less);
    exchange(items, 0, low - count, count);
    let count = greater.min(n - equal_high);
    exchange(items, low, n - count, count);
    sort(&mut items[..less], compare);
    sort(&mut items[n - greater..], compare);
}
