use glam::Vec3;

use super::ShadowView;
use crate::Camera;

pub(crate) const CASCADES: usize = 3;
const FAR: [f32; CASCADES] = [128.0, 300.0, 600.0];
const BLEND: f32 = 0.1;
pub(crate) const SHADOW_DISTANCE: f32 = FAR[CASCADES - 1];
const WIDTH_STUDS: f32 = 0.15;
const WIDTH_STUDS_BY_SOFTNESS: f32 = 0.5;
const MAX_TAPS: u32 = 4;

pub(crate) type Cascades = [ShadowView; CASCADES];

fn range(i: usize) -> (f32, f32) {
    let near = if i == 0 {
        0.0
    } else {
        FAR[i - 1] * (1.0 - BLEND)
    };
    (near, FAR[i])
}

#[cfg(feature = "prepared-visibility-lab")]
pub(crate) fn far(i: usize) -> f32 {
    FAR[i]
}

pub(crate) fn fit(camera: &Camera, aspect: f32, sun: Vec3) -> Cascades {
    std::array::from_fn(|i| ShadowView::fit(camera, aspect, sun, range(i)))
}

pub(crate) fn whole(camera: &Camera, aspect: f32, sun: Vec3) -> ShadowView {
    ShadowView::fit(camera, aspect, sun, (0.0, SHADOW_DISTANCE))
}

pub(crate) fn split_uniform() -> [f32; 4] {
    [FAR[0], FAR[1], BLEND, SHADOW_DISTANCE]
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Filter {
    pub width: f32,
    pub taps: u32,
}

impl Filter {
    pub(crate) fn new(softness: f32, texel: f32) -> Self {
        let studs = WIDTH_STUDS + WIDTH_STUDS_BY_SOFTNESS * softness.clamp(0.0, 1.0).sqrt();
        let width = (studs / texel).clamp(1.0, (2 * MAX_TAPS - 1) as f32);
        let taps = width.ceil() as u32 / 2 + 1;
        Self { width, taps }
    }

    #[cfg(feature = "prepared-visibility-lab")]
    pub(crate) fn reach(self) -> f32 {
        self.width / 2.0
    }

    pub(crate) fn uniform(softness: f32, view: ShadowView) -> [f32; 4] {
        let filter = Self::new(softness, view.texel);
        [
            filter.width,
            view.texel,
            view.depth_bias,
            filter.taps as f32,
        ]
    }
}

#[cfg(test)]
mod tests {
    use glam::Mat3;

    use super::*;
    use crate::lighting::shadow::SHADOW_SIZE;
    use crate::{Aabb, Frustum};

    fn cameras() -> [(Camera, f32); 3] {
        let wide = Camera::look_at(Vec3::new(12.0, 40.0, -7.0), Vec3::new(90.0, 0.0, 60.0));
        let mut narrow = wide;
        narrow.fov_y = 4.0;
        let mut turned = wide;
        turned.rotation = Mat3::from_rotation_y(2.0) * wide.rotation;
        [(wide, 16.0 / 9.0), (narrow, 1.0), (turned, 0.5)]
    }

    #[test]
    fn each_cascade_holds_all_the_camera_sees_in_its_range() {
        let sun = Vec3::new(0.3, 0.8, 0.5).normalize();
        for (camera, aspect) in cameras() {
            let inverse = camera.view_projection(aspect).inverse();
            for (i, view) in fit(&camera, aspect, sun).iter().enumerate() {
                let (near, far) = range(i);
                for x in [-1.0, -0.5, 0.0, 0.5, 1.0] {
                    for y in [-1.0, 0.0, 1.0] {
                        let ray = (inverse.project_point3(Vec3::new(x, y, 0.5)) - camera.position)
                            .normalize();
                        for distance in [near.max(1.0), (near + far) / 2.0, far] {
                            let clip = view
                                .view_proj
                                .project_point3(camera.position + ray * distance);
                            let edge = 1.0 - 8.0 / SHADOW_SIZE as f32;
                            assert!(
                                clip.x.abs() < edge && clip.y.abs() < edge,
                                "cascade {i} at {distance}: {clip}"
                            );
                            assert!((0.0..=1.0).contains(&clip.z), "cascade {i}: {clip}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn every_cascade_moves_in_whole_texels() {
        let sun = Vec3::new(0.3, 0.8, 0.5).normalize();
        let (camera, aspect) = cameras()[0];
        let mut moved = camera;
        moved.position += Vec3::new(0.037, 0.011, -0.29);
        let p = Vec3::new(5.3, 1.0, -7.7);
        let half = SHADOW_SIZE as f32 / 2.0;
        for (a, b) in fit(&camera, aspect, sun)
            .iter()
            .zip(fit(&moved, aspect, sun))
        {
            assert_eq!(a.texel, b.texel);
            let shift =
                (a.view_proj.project_point3(p) - b.view_proj.project_point3(p)).truncate() * half;
            assert!(
                (shift - shift.round()).abs().max_element() < 1e-2,
                "{shift}"
            );
        }
    }

    #[test]
    fn each_cascade_culls_to_its_own_box() {
        let camera = Camera::look_at(Vec3::new(0.0, 5.0, 0.0), Vec3::new(0.0, 5.0, -10.0));
        let views = fit(&camera, 16.0 / 9.0, Vec3::Y);
        let seen = |p: Vec3| {
            let part = Aabb {
                min: p - 1.0,
                max: p + 1.0,
            };
            views.map(|v| Frustum::of(v.view_proj).sees(part, 0.0))
        };
        assert!(seen(Vec3::new(0.0, 0.0, -20.0))[0]);
        assert_eq!(seen(Vec3::new(0.0, 0.0, -300.0)), [false, true, true]);
        assert_eq!(seen(Vec3::new(0.0, 0.0, -550.0)), [false, false, true]);
        assert!(seen(Vec3::new(0.0, 450.0, -20.0))[0]);
        assert_eq!(seen(Vec3::new(0.0, 0.0, 700.0)), [false; CASCADES]);
    }

    #[test]
    fn nearer_cascades_have_finer_texels() {
        let (camera, aspect) = cameras()[0];
        let [a, b, c] = fit(&camera, aspect, Vec3::Y).map(|v| v.texel);
        assert!(
            a < 0.11 && b < 0.25 && c < 0.5 && a < b && b < c,
            "{a} {b} {c}"
        );
    }

    #[test]
    fn the_filter_is_as_wide_in_studs_whatever_the_texel() {
        for softness in [0.0, 0.2, 0.5] {
            for texel in [0.1, 0.23, 0.46] {
                let f = Filter::new(softness, texel);
                assert!(2 * f.taps > f.width.ceil() as u32, "{f:?}");
                let width = f.width * texel;
                let wanted = (WIDTH_STUDS + WIDTH_STUDS_BY_SOFTNESS * softness.sqrt()).max(texel);
                assert!((width - wanted).abs() < 0.01, "{softness} {texel}: {f:?}");
            }
        }
    }
}
