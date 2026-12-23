use glam::{Mat3, Mat4, Vec3};

use crate::Camera;

#[cfg(feature = "shadow-cache-lab")]
mod cache;
pub(crate) mod cascades;
#[cfg(feature = "shadow-cache-lab")]
pub(crate) use cache::ShadowCache;

/// The shadow map's width and height in texels.
pub(crate) const SHADOW_SIZE: u32 = 2048;
/// Parts this far further towards the sun than the fitted box (a tall
/// tower behind the camera) still cast into it.
const CASTER_REACH: f32 = 500.0;
/// And this far towards the sun, in studs.
const DEPTH_BIAS_STUDS: f32 = 0.05;
const MARGIN_TEXELS: f32 = 8.0;

/// The sun's view for one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ShadowView {
    /// World to the shadow map's clip space (reverse Z: towards the sun is
    /// greater).
    pub view_proj: Mat4,
    pub texel: f32,
    /// [`DEPTH_BIAS_STUDS`] in depth units.
    pub depth_bias: f32,
}

impl Camera {
    /// Test world regions against both render views, including distant
    /// geometry and off-screen sun casters. Keep the neighborhood of
    /// Camera.Focus too: the light voxels extend 512 studs on each side
    /// of a center displaced up to 236 studs ahead, with recenter slack.
    pub fn geometry_demand(
        &self,
        aspect: f32,
        lighting: &crate::Lighting,
    ) -> impl Fn(Vec3, Vec3) -> bool + use<> {
        use crate::{Aabb, Frustum};
        let view = Frustum::of(self.view_projection(aspect));
        let sun = lighting.sun_direction.normalize_or(Vec3::Y);
        let shadow = (lighting.global_shadows && lighting.sun_shadow_maps && sun.y > 0.)
            .then(|| Frustum::of(cascades::whole(self, aspect, sun).view_proj));
        let focus = self.focus();
        move |min, max| {
            let region = Aabb { min, max };
            !focus.is_finite()
                || (focus - focus.clamp(min, max)).abs().max_element() <= 1024.
                || view.sees(region, 0.)
                || shadow.is_some_and(|v| v.sees(region, 0.))
        }
    }
}

impl ShadowView {
    pub(crate) fn fit(camera: &Camera, aspect: f32, sun: Vec3, (near, far): (f32, f32)) -> Self {
        // Tangent of the angle to the view's corners.
        let k = (camera.fov_y.to_radians() / 2.0).tan() * (1.0 + aspect * aspect).sqrt();
        let cosine = (1.0 + k * k).sqrt().recip();
        let ahead = ((near + far) / (2.0 * cosine)).min(far * cosine);
        let radius = (far * far + ahead * ahead - 2.0 * far * ahead * cosine).sqrt();
        // Whole studs, so a float wobble in the fit can't resize texels.
        let radius = (radius * (1.0 + 2.0 * MARGIN_TEXELS / SHADOW_SIZE as f32)).ceil();
        let texel = 2.0 * radius / SHADOW_SIZE as f32;

        // The sun's axes; no translation, so the texel grid is fixed in
        // the world and only the window over it moves.
        let forward = -sun;
        let up = if sun.y.abs() > 0.99 { Vec3::X } else { Vec3::Y };
        let right = forward.cross(up).normalize();
        let up = right.cross(forward);
        let view = Mat4::from_mat3(Mat3::from_cols(right, up, sun).transpose());

        let center = view.transform_point3(camera.position + camera.forward() * ahead);
        let x = (center.x / texel).floor() * texel;
        let y = (center.y / texel).floor() * texel;
        // Distance along `forward`, from the plane through the origin.
        let mid = -center.z;
        let near = mid - radius - CASTER_REACH;
        let far = mid + radius;
        // Reverse Z, as in the main pass: near is depth 1, far 0.
        let proj = glam::camera::rh::proj::directx::orthographic(
            x - radius,
            x + radius,
            y - radius,
            y + radius,
            far,
            near,
        );
        Self {
            view_proj: proj * view,
            texel,
            depth_bias: DEPTH_BIAS_STUDS / (far - near),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texel_of(view: &ShadowView, p: Vec3) -> glam::Vec2 {
        let clip = view.view_proj.project_point3(p);
        let half = SHADOW_SIZE as f32 / 2.0;
        glam::Vec2::new(clip.x * half, clip.y * half)
    }

    /// Moving the camera moves the map by whole texels, so a point in the
    /// world stays at the same place within its texel; turning it keeps
    /// the texel size.
    #[test]
    fn the_map_moves_in_whole_texels() {
        let sun = Vec3::new(0.3, 0.8, 0.5).normalize();
        let a = Camera::look_at(Vec3::new(0.0, 20.0, 40.0), Vec3::ZERO);
        let mut b = a;
        b.position += Vec3::new(3.37, 0.0, -1.91);
        let mut c = a;
        c.rotation = Mat3::from_rotation_y(1.0) * a.rotation;
        let (va, vb, vc) = (
            ShadowView::fit(&a, 16.0 / 9.0, sun, (0.0, 128.0)),
            ShadowView::fit(&b, 16.0 / 9.0, sun, (0.0, 128.0)),
            ShadowView::fit(&c, 16.0 / 9.0, sun, (0.0, 128.0)),
        );
        assert_eq!(va.texel, vb.texel);
        assert_eq!(va.texel, vc.texel);
        let p = Vec3::new(5.3, 1.0, -7.7);
        let (ta, tb) = (texel_of(&va, p), texel_of(&vb, p));
        let shift = ta - tb;
        assert!(
            (shift - shift.round()).abs().max_element() < 1e-2,
            "{shift}"
        );
        // Towards the sun is nearer: greater depth.
        let near = va.view_proj.project_point3(p + sun * 10.0).z;
        assert!(near > va.view_proj.project_point3(p).z);
    }
}
