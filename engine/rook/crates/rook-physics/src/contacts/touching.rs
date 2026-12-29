use rapier3d::parry::query::gjk::{CsoPoint, GJKResult, VoronoiSimplex, closest_points};
use rapier3d::parry::shape::{Shape, SupportMap};
use rapier3d::prelude::{Pose, Real, ShapeType, Vector};

use super::rolling::Manifold;

const SAME: Real = 0.999;
const SHRUNK: Real = 1.0e-2;
const DEEPER: Real = 1.0e-4;
const APART: Real = 1.0e-2;

pub(super) fn searched(g1: &dyn Shape, g2: &dyn Shape) -> bool {
    let types = [g1.shape_type(), g2.shape_type()];
    let faced = |t: &ShapeType| {
        matches!(
            t,
            ShapeType::Cuboid | ShapeType::ConvexPolyhedron | ShapeType::Cylinder
        )
    };
    types.iter().all(faced) && types != [ShapeType::Cuboid; 2]
}

struct Shrunk<'a> {
    shape: &'a dyn SupportMap,
    middle: Vector,
}

impl<'a> Shrunk<'a> {
    fn new(shape: &'a dyn SupportMap) -> Self {
        let ends = Vector::AXES
            .iter()
            .flat_map(|&axis| [axis, -axis])
            .map(|way| shape.local_support_point(way));
        Self {
            shape,
            middle: ends.sum::<Vector>() / 6.0,
        }
    }
}

impl SupportMap for Shrunk<'_> {
    fn local_support_point(&self, way: Vector) -> Vector {
        self.shape
            .local_support_point(way)
            .lerp(self.middle, SHRUNK)
    }
}

fn depth(pos12: &Pose, one: &dyn SupportMap, two: &dyn SupportMap, normal: Vector) -> Real {
    (one.local_support_point(normal) - two.support_point(pos12, -normal)).dot(normal)
}

pub(super) fn apart(
    pos12: &Pose,
    g1: &dyn Shape,
    g2: &dyn Shape,
    before: Vector,
    manifold: &Manifold,
) -> Option<Vector> {
    let found = manifold.local_n1;
    if manifold.points.is_empty() || found.dot(before) > SAME {
        return None;
    }
    let (one, two) = (g1.as_support_map()?, g2.as_support_map()?);
    let shrunk = Shrunk::new(two);
    let start = pos12.translation.try_normalize().unwrap_or(Vector::Y);
    let mut simplex = VoronoiSimplex::new();
    simplex.reset(CsoPoint::from_shapes(pos12, one, &shrunk, start));
    let nearest = closest_points(pos12, one, &shrunk, Real::MAX, true, &mut simplex);
    let GJKResult::ClosestPoints(_, _, normal) = nearest else {
        return None;
    };
    let shallow = depth(pos12, one, two, normal);
    let wrong = found == Vector::ZERO || depth(pos12, one, two, found) > shallow + DEEPER;
    wrong.then(|| normal * (shallow + APART))
}

pub(super) fn measured_from(manifold: &mut Manifold, clear: Manifold, moved: Vector) {
    let by = moved.dot(clear.local_n1);
    manifold.local_n1 = clear.local_n1;
    manifold.local_n2 = clear.local_n2;
    manifold.points = clear.points;
    for point in &mut manifold.points {
        point.dist -= by;
    }
}
