use glam::{Vec2, Vec2Swizzles, Vec3Swizzles};
use rook_dom::{Dom, InstanceId};
use rook_physics::part_shape;
use rook_types::{CFrame, PartShape};

use super::{Rect, project};

const CONTAIN_EPS: f32 = 1e-4;
const AXIS_ALIGNED_EPS: f32 = 1e-5;
const TILT_EPS: f32 = 1e-12;

#[derive(Clone, Copy, Debug)]
pub(in super::super) struct Footprint {
    axis: Vec2,
    center: Vec2,
    half: Vec2,
    origin: Vec2,
}

impl Footprint {
    pub(in super::super) fn of(dom: &Dom, part: InstanceId) -> Option<Self> {
        let cf = dom
            .cframe_property(part, "CFrame")
            .unwrap_or(CFrame::IDENTITY);
        if !dom.is_a(part, "Part")
            || part_shape(dom, part) != PartShape::Block
            || !cf.position.is_finite()
            || !cf.rotation.is_finite()
            || cf.rotation.y_axis.xz().length_squared() > TILT_EPS
        {
            return None;
        }
        let raw_axis = cf.rotation.x_axis.xz();
        if raw_axis.length_squared() <= TILT_EPS {
            return None;
        }
        let axis = raw_axis.normalize();
        if !axis.is_finite() {
            return None;
        }
        let size = dom.vector3_property(part, "Size")?;
        if !size.is_finite() || size.x <= 0.0 || size.y <= 0.0 || size.z <= 0.0 {
            return None;
        }
        let center = project(axis, cf.position.xz());
        let half = Vec2::new(size.x * 0.5, size.z * 0.5);
        if !center.is_finite() || !half.is_finite() || half.x <= 0.0 || half.y <= 0.0 {
            return None;
        }
        Some(Self {
            axis,
            center,
            half,
            origin: cf.position.xz(),
        })
    }

    pub(in super::super) fn upright(center: Vec2, half: Vec2) -> Self {
        Self {
            axis: Vec2::X,
            center,
            half,
            origin: center,
        }
    }

    pub(in super::super) fn contains_strict(self, point: Vec2) -> bool {
        let q = project(self.axis, point);
        let lo = self.center - self.half;
        let hi = self.center + self.half;
        q.x > lo.x + CONTAIN_EPS
            && q.x < hi.x - CONTAIN_EPS
            && q.y > lo.y + CONTAIN_EPS
            && q.y < hi.y - CONTAIN_EPS
    }

    pub(in super::super) fn contains(self, point: Vec2) -> bool {
        if self.axis_aligned() {
            let half = if self.axis.x.abs() > self.axis.y.abs() {
                self.half
            } else {
                self.half.yx()
            };
            let lo = (self.origin - half + CONTAIN_EPS).floor();
            let hi = (self.origin + half - CONTAIN_EPS).ceil();
            return point.cmpge(lo - CONTAIN_EPS).all() && point.cmplt(hi - CONTAIN_EPS).all();
        }
        let offset = project(self.axis, point) - self.center;
        offset.cmpge(-self.half - CONTAIN_EPS).all() && offset.cmplt(self.half - CONTAIN_EPS).all()
    }

    #[cfg(test)]
    pub(in super::super) fn expanded_contains(self, point: Vec2, radius: f32) -> bool {
        self.expanded_rect(radius)
            .contains(project(self.axis, point))
    }

    pub(super) fn axis(self) -> Vec2 {
        self.axis
    }

    pub(super) fn axis_aligned(self) -> bool {
        self.axis.x.abs() <= AXIS_ALIGNED_EPS || self.axis.y.abs() <= AXIS_ALIGNED_EPS
    }

    pub(super) fn expanded_rect(self, radius: f32) -> Rect {
        let pad = Vec2::splat(radius);
        Rect {
            lo: self.center - self.half - pad,
            hi: self.center + self.half + pad,
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;
    use rook_types::{Value, Vector3};

    use super::*;

    fn part(dom: &mut Dom, class: &str, size: Vec3, cf: CFrame) -> InstanceId {
        let id = dom.create_by_name(class).unwrap();
        dom.set_property_by_name(id, "Size", Value::Vector3(Vector3(size)))
            .unwrap();
        dom.set_property_by_name(id, "CFrame", Value::CFrame(cf))
            .unwrap();
        id
    }

    fn rotated_block(dom: &mut Dom, center: Vec3, yaw: f32) -> InstanceId {
        let cf = CFrame {
            position: center,
            rotation: CFrame::angles(0.0, yaw, 0.0).rotation,
        };
        part(dom, "Part", Vec3::new(8.0, 40.0, 8.0), cf)
    }

    #[test]
    fn upright_block_footprint_tracks_rotation_and_translation() {
        let mut dom = Dom::new();
        let center = Vec3::new(160.0, 2020.25, 160.0);
        let id = rotated_block(&mut dom, center, std::f32::consts::FRAC_PI_4);
        let footprint = Footprint::of(&dom, id).unwrap();
        assert!(footprint.contains_strict(Vec2::new(160.0, 160.0)));
        assert!(footprint.contains_strict(Vec2::new(160.0, 155.0)));
        assert!(footprint.contains_strict(Vec2::new(159.0, 160.0)));
        assert!(!footprint.contains_strict(Vec2::new(155.0, 155.0)));
        assert!(!footprint.contains_strict(Vec2::new(160.0, 154.0)));
        assert!(!footprint.contains_strict(Vec2::new(157.171_57, 157.171_57)));

        let mut dom = Dom::new();
        let id = rotated_block(&mut dom, Vec3::new(10.0, 20.0, -5.0), 0.6);
        let footprint = Footprint::of(&dom, id).unwrap();
        let axis = CFrame::angles(0.0, 0.6, 0.0)
            .rotation
            .x_axis
            .xz()
            .normalize();
        let perp = Vec2::new(-axis.y, axis.x);
        let world = |x: f32, y: f32| Vec2::new(10.0, -5.0) + axis * x + perp * y;
        assert!(footprint.contains_strict(world(0.0, 0.0)));
        assert!(footprint.contains_strict(world(3.9, -3.9)));
        assert!(!footprint.contains_strict(world(4.1, 0.0)));
        assert!(!footprint.contains_strict(world(0.0, 4.1)));
        assert!(!footprint.contains_strict(world(6.5, 6.5)));
    }

    #[test]
    fn a_squared_footprint_reaches_whole_studs_however_the_part_is_turned() {
        use std::f32::consts::{FRAC_PI_2, PI};
        for yaw in [0.0, FRAC_PI_2, PI] {
            for (at, last) in [(160.0, 164.0), (160.5, 165.0)] {
                let mut dom = Dom::new();
                let cf = CFrame {
                    position: Vec3::new(at, 103.0, at),
                    rotation: CFrame::angles(0.0, yaw, 0.0).rotation,
                };
                let id = part(&mut dom, "Part", Vec3::new(10.0, 8.0, 10.0), cf);
                let footprint = Footprint::of(&dom, id).unwrap();
                for (x, inside) in [
                    (154.0, false),
                    (155.0, true),
                    (last, true),
                    (last + 1.0, false),
                ] {
                    assert_eq!(
                        footprint.contains(Vec2::new(x, 160.0)),
                        inside,
                        "{yaw} {at} {x}"
                    );
                    assert_eq!(
                        footprint.contains(Vec2::new(160.0, x)),
                        inside,
                        "{yaw} {at} {x}"
                    );
                }
            }
        }
    }

    #[test]
    fn upright_block_footprint_uses_euclidean_radius_padding() {
        let mut dom = Dom::new();
        let id = rotated_block(
            &mut dom,
            Vec3::new(160.0, 2020.25, 160.0),
            std::f32::consts::FRAC_PI_4,
        );
        let footprint = Footprint::of(&dom, id).unwrap();
        let near = Vec2::new(156.4645, 156.4645);
        let far = Vec2::new(155.686_65, 155.686_65);
        assert!(!footprint.contains_strict(near));
        assert!(!footprint.contains_strict(far));
        assert!(footprint.expanded_contains(near, 2.0));
        assert!(!footprint.expanded_contains(far, 2.0));
        assert!(footprint.expanded_contains(Vec2::new(160.0, 155.0), 2.0));
        assert!(!footprint.expanded_contains(Vec2::new(155.0, 155.0), 2.0));
    }

    #[test]
    fn upright_block_footprint_rejects_unsupported_shapes_and_poses() {
        let identity = CFrame::from_position(Vec3::new(0.0, 20.0, 0.0));
        let ball = {
            let mut dom = Dom::new();
            let id = part(&mut dom, "Part", Vec3::new(8.0, 8.0, 8.0), identity);
            dom.set_property_by_name(id, "Shape", Value::Enum(0))
                .unwrap();
            Footprint::of(&dom, id).is_none()
        };
        let wedge = {
            let mut dom = Dom::new();
            let id = part(&mut dom, "WedgePart", Vec3::new(8.0, 8.0, 8.0), identity);
            Footprint::of(&dom, id).is_none()
        };
        let tilted = {
            let mut dom = Dom::new();
            let cf = CFrame {
                position: Vec3::new(0.0, 20.0, 0.0),
                rotation: CFrame::angles(0.2, std::f32::consts::FRAC_PI_4, 0.0).rotation,
            };
            let id = part(&mut dom, "Part", Vec3::new(8.0, 8.0, 8.0), cf);
            Footprint::of(&dom, id).is_none()
        };
        let degenerate = {
            let mut dom = Dom::new();
            let id = part(&mut dom, "Part", Vec3::new(0.0, 8.0, 8.0), identity);
            Footprint::of(&dom, id).is_none()
        };
        assert!(ball && wedge && tilted && degenerate);
        let mut dom = Dom::new();
        let id = part(&mut dom, "Part", Vec3::new(8.0, 40.0, 8.0), identity);
        let footprint = Footprint::of(&dom, id).unwrap();
        assert!(footprint.axis_aligned());
    }
}
