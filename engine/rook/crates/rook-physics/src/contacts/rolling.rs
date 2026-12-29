use rapier3d::parry::query::details::{
    NormalConstraints, contact_manifolds_composite_shape_composite_shape,
    contact_manifolds_composite_shape_shape,
};
use rapier3d::parry::query::{
    ClosestPoints, Contact, ContactManifold, ContactManifoldsWorkspace, DefaultQueryDispatcher,
    NonlinearRigidMotion, PersistentQueryDispatcher, QueryDispatcher, ShapeCastHit,
    ShapeCastOptions, ShapeDistance, ShapeIntersection, Unsupported,
};
use rapier3d::parry::shape::{Cuboid, Cylinder, PackedFeatureId, Shape};
use rapier3d::prelude::{
    ContactData, ContactManifoldData, Pose, Real, ShapeType, TrackedContact, Vector,
};

use super::{faces, touching};

const TURNED: Real = 1.0e-5;
const ROLLING: Real = 0.1;

#[derive(Default)]
pub(crate) struct Rolling {
    of_pieces: bool,
}

pub(super) type Manifold = ContactManifold<ContactManifoldData, ContactData>;

fn compounded(g1: &dyn Shape, g2: &dyn Shape) -> bool {
    let types = [g1.shape_type(), g2.shape_type()];
    types.contains(&ShapeType::Compound)
        && !types.iter().any(|t| {
            matches!(
                t,
                ShapeType::HalfSpace | ShapeType::HeightField | ShapeType::Voxels
            )
        })
}

fn rolls(g1: &dyn Shape, g2: &dyn Shape) -> bool {
    g1.shape_type() == ShapeType::Cylinder || g2.shape_type() == ShapeType::Cylinder
}

fn refresh_if_turned(pos12: &Pose, manifold: &mut Manifold) {
    let first = manifold
        .subshape_pos1()
        .map_or_else(Default::default, |p| p.rotation);
    let second = manifold
        .subshape_pos2()
        .map_or_else(Default::default, |p| p.rotation);
    let normal2 = first.inverse() * pos12.rotation * second * manifold.local_n2;
    if (manifold.local_n1 + normal2).length_squared() > TURNED * TURNED {
        manifold.mark_shapes_deformed();
    }
}

fn on_a_face(pos12: &Pose, cuboid: &Cuboid, cylinder: &Cylinder) -> Option<(Vector, [Vector; 2])> {
    let centre = pos12.translation;
    let axle = pos12.rotation * Vector::Y;
    let half = cuboid.half_extents;
    let reach = axle.abs() * cylinder.half_height
        + (Vector::ONE - axle * axle)
            .max(Vector::ZERO)
            .map(Real::sqrt)
            * cylinder.radius;
    let face = (0..3).find(|&k| {
        let inside = |i: usize| i == k || centre[i].abs() + reach[i] <= half[i];
        centre[k].abs() > half[k] && inside(0) && inside(1) && inside(2)
    })?;
    let normal = Vector::AXES[face] * centre[face].signum();
    let along = normal.dot(axle);
    if along.abs() > ROLLING {
        return None;
    }
    let down = (axle * along - normal).normalize() * cylinder.radius;
    let ends = [-1.0, 1.0].map(|end| centre + axle * (end * cylinder.half_height) + down);
    Some((normal, ends))
}

fn roll_on_a_face(
    pos12: &Pose,
    g1: &dyn Shape,
    g2: &dyn Shape,
    prediction: Real,
    manifolds: &mut Vec<Manifold>,
) -> bool {
    let (cuboid, cylinder, flipped) = match (g1.as_cuboid(), g2.as_cuboid()) {
        (Some(cuboid), None) => (cuboid, g2.as_cylinder(), false),
        (None, Some(cuboid)) => (cuboid, g1.as_cylinder(), true),
        _ => return false,
    };
    let Some(cylinder) = cylinder else {
        return false;
    };
    let from_cuboid = if flipped { pos12.inverse() } else { *pos12 };
    let Some((normal, ends)) = on_a_face(&from_cuboid, cuboid, cylinder) else {
        return false;
    };
    if manifolds.is_empty() {
        manifolds.push(Manifold::new());
    }
    manifolds.truncate(1);
    let manifold = &mut manifolds[0];
    let old = manifold.points.clone();
    manifold.clear();
    let face = cuboid.half_extents.dot(normal.abs());
    let on_cylinder = from_cuboid.inverse();
    let other = on_cylinder.rotation * -normal;
    for (id, end) in ends.into_iter().enumerate() {
        let dist = end.dot(normal) - face;
        if dist > prediction {
            continue;
        }
        let (flat, round) = (end - normal * dist, on_cylinder * end);
        let feature = PackedFeatureId::vertex(id as u32);
        let (p1, p2) = if flipped {
            (round, flat)
        } else {
            (flat, round)
        };
        manifold
            .points
            .push(TrackedContact::new(p1, p2, feature, feature, dist));
    }
    (manifold.local_n1, manifold.local_n2) = if flipped {
        (other, normal)
    } else {
        (normal, other)
    };
    manifold.match_contacts(&old);
    true
}

impl QueryDispatcher for Rolling {
    fn intersection_test(
        &self,
        pos12: &Pose,
        g1: &dyn Shape,
        g2: &dyn Shape,
    ) -> Result<ShapeIntersection, Unsupported> {
        DefaultQueryDispatcher.intersection_test(pos12, g1, g2)
    }

    fn distance(
        &self,
        pos12: &Pose,
        g1: &dyn Shape,
        g2: &dyn Shape,
    ) -> Result<ShapeDistance, Unsupported> {
        DefaultQueryDispatcher.distance(pos12, g1, g2)
    }

    fn contact(
        &self,
        pos12: &Pose,
        g1: &dyn Shape,
        g2: &dyn Shape,
        prediction: Real,
    ) -> Result<Option<Contact>, Unsupported> {
        DefaultQueryDispatcher.contact(pos12, g1, g2, prediction)
    }

    fn closest_points(
        &self,
        pos12: &Pose,
        g1: &dyn Shape,
        g2: &dyn Shape,
        max_dist: Real,
    ) -> Result<ClosestPoints, Unsupported> {
        DefaultQueryDispatcher.closest_points(pos12, g1, g2, max_dist)
    }

    fn cast_shapes(
        &self,
        pos12: &Pose,
        local_vel12: Vector,
        g1: &dyn Shape,
        g2: &dyn Shape,
        options: ShapeCastOptions,
    ) -> Result<Option<ShapeCastHit>, Unsupported> {
        DefaultQueryDispatcher.cast_shapes(pos12, local_vel12, g1, g2, options)
    }

    fn cast_shapes_nonlinear(
        &self,
        motion1: &NonlinearRigidMotion,
        g1: &dyn Shape,
        motion2: &NonlinearRigidMotion,
        g2: &dyn Shape,
        start_time: Real,
        end_time: Real,
        stop_at_penetration: bool,
    ) -> Result<Option<ShapeCastHit>, Unsupported> {
        DefaultQueryDispatcher.cast_shapes_nonlinear(
            motion1,
            g1,
            motion2,
            g2,
            start_time,
            end_time,
            stop_at_penetration,
        )
    }
}

impl PersistentQueryDispatcher<ContactManifoldData, ContactData> for Rolling {
    fn contact_manifolds(
        &self,
        pos12: &Pose,
        g1: &dyn Shape,
        g2: &dyn Shape,
        prediction: Real,
        manifolds: &mut Vec<Manifold>,
        workspace: &mut Option<ContactManifoldsWorkspace>,
    ) -> Result<(), Unsupported> {
        if roll_on_a_face(pos12, g1, g2, prediction, manifolds) {
            return Ok(());
        }
        if rolls(g1, g2) {
            manifolds
                .iter_mut()
                .for_each(|m| refresh_if_turned(pos12, m));
        }
        if compounded(g1, g2) {
            let pieces = Rolling { of_pieces: true };
            match (g1.as_composite_shape(), g2.as_composite_shape()) {
                (Some(first), Some(second)) => {
                    contact_manifolds_composite_shape_composite_shape(
                        &pieces, pos12, first, second, prediction, manifolds, workspace,
                    );
                    return Ok(());
                }
                (Some(first), None) => {
                    contact_manifolds_composite_shape_shape(
                        &pieces, pos12, first, g2, prediction, manifolds, workspace, false,
                    );
                    return Ok(());
                }
                (None, Some(second)) => {
                    let back = pos12.inverse();
                    contact_manifolds_composite_shape_shape(
                        &pieces, &back, second, g1, prediction, manifolds, workspace, true,
                    );
                    return Ok(());
                }
                (None, None) => {}
            }
        }
        if faces::needs_whole_faces(g1, g2) || touching::searched(g1, g2) {
            if manifolds.is_empty() {
                manifolds.push(Manifold::new());
            }
            return self.contact_manifold_convex_convex(
                pos12,
                g1,
                g2,
                None,
                None,
                prediction,
                &mut manifolds[0],
            );
        }
        DefaultQueryDispatcher.contact_manifolds(pos12, g1, g2, prediction, manifolds, workspace)
    }

    fn contact_manifold_convex_convex(
        &self,
        pos12: &Pose,
        g1: &dyn Shape,
        g2: &dyn Shape,
        normal_constraints1: Option<&dyn NormalConstraints>,
        normal_constraints2: Option<&dyn NormalConstraints>,
        prediction: Real,
        manifold: &mut Manifold,
    ) -> Result<(), Unsupported> {
        if !self.of_pieces && rolls(g1, g2) {
            refresh_if_turned(pos12, manifold);
        }
        let searched = touching::searched(g1, g2)
            && normal_constraints1.is_none()
            && normal_constraints2.is_none();
        let whole = faces::needs_whole_faces(g1, g2);
        let before = manifold.local_n1;
        let old = (whole || searched).then(|| manifold.points.clone());
        DefaultQueryDispatcher.contact_manifold_convex_convex(
            pos12,
            g1,
            g2,
            normal_constraints1,
            normal_constraints2,
            prediction,
            manifold,
        )?;
        let Some(old) = old else {
            return Ok(());
        };
        if searched && let Some(moved) = touching::apart(pos12, g1, g2, before, manifold) {
            let mut clear = Manifold::new();
            clear.local_n1 = moved;
            DefaultQueryDispatcher.contact_manifold_convex_convex(
                &Pose::from_parts(pos12.translation + moved, pos12.rotation),
                g1,
                g2,
                None,
                None,
                prediction + moved.length(),
                &mut clear,
            )?;
            touching::measured_from(manifold, clear, moved);
            manifold.match_contacts(&old);
        }
        if whole {
            faces::whole_faces(pos12, g1, g2, prediction, &old, manifold);
        }
        Ok(())
    }
}
