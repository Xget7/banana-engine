//! Offline triangle/UV projection for `EditableImage`: projecting a decal
//! onto mesh UV space and sampling mesh texture pixels into projector space
//! (`docs/behavior/meshes/editable-image.md`).
//!
//! The projector is orthographic. Its image plane is centered at
//! `Position`, its `Size.X` and `Size.Y` span the decal's left-right and
//! top-bottom axes, and the volume reaches half of `Size.Z` to each side of
//! the plane along `Direction`, the far face included and the near face not. Pixel coordinates map UV and projector bounds as texture
//! edges (texel centers at `(index + 0.5) / size`, clamped at the border),
//! matching the Creator Hub's pixel-center convention. Exact Studio
//! projection bounds, sampling and falloff remain Inference until measured.

use glam::{Vec2, Vec3};

use crate::EditableMesh;

use super::{EditableImage, ImageError, sample_image};

/// An orthographic projection volume in a mesh's local space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Projector {
    pub position: Vec3,
    pub direction: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub size: Vec3,
}

impl Projector {
    /// Build a projector from `ProjectionParams`: `Position`, `Direction`,
    /// `Size` and `Up`. `Direction` and `Up` need not be unit length but
    /// must be nonzero and not parallel; `Size` must be positive.
    pub fn new(position: Vec3, direction: Vec3, up: Vec3, size: Vec3) -> Result<Self, ImageError> {
        if !position.is_finite() || !direction.is_finite() || !up.is_finite() || !size.is_finite() {
            return Err(ImageError::InvalidArgument(
                "Projection parameters must be finite".into(),
            ));
        }
        if size.x <= 0.0 || size.y <= 0.0 || size.z <= 0.0 {
            return Err(ImageError::InvalidArgument(
                "Projection Size components must be positive".into(),
            ));
        }
        let direction_length = direction.length();
        if direction_length <= 1e-12 {
            return Err(ImageError::InvalidArgument(
                "Projection Direction must be nonzero".into(),
            ));
        }
        let direction = direction / direction_length;
        let right = direction.cross(up);
        let right_length = right.length();
        if right_length <= 1e-6 {
            return Err(ImageError::InvalidArgument(
                "Projection Up must not be parallel to Direction".into(),
            ));
        }
        let right = right / right_length;
        let up = right.cross(direction);
        Ok(Self {
            position,
            direction,
            right,
            up,
            size,
        })
    }

    /// Projector-local `(h, v, depth)` for a mesh-local point.
    fn local(&self, point: Vec3) -> (f32, f32, f32) {
        let relative = point - self.position;
        (
            relative.dot(self.right),
            relative.dot(self.up),
            relative.dot(self.direction),
        )
    }

    fn half_extents(&self) -> Vec2 {
        Vec2::new(self.size.x * 0.5, self.size.y * 0.5)
    }

    fn covers_depth(&self, depth: f32) -> bool {
        let half = self.size.z * 0.5;
        let epsilon = self.tolerance();
        depth > epsilon - half && depth <= half + epsilon
    }

    /// Small tolerance scaled to the largest projector dimension.
    fn tolerance(&self) -> f32 {
        1e-5 * self.size.max_element().max(1e-6)
    }
}

/// Options for `EditableImage:DrawImageProjected`'s `BrushConfig`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawProjectionBrush {
    pub color_combine: u32,
    pub alpha_mode: u32,
    pub fade_angle_degrees: f32,
    pub blend_intensity: f32,
}

/// Options for `EditableImage:SampleImageProjected`'s
/// `SampleImageProjectedBrushConfig`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SampleProjectionBrush {
    pub color_combine: u32,
    pub alpha_mode: u32,
    pub fade_angle_degrees: f32,
}

/// Angular fade: full strength up to `fade_angle`, reaching zero at 90
/// degrees. `fade_angle >= 90` keeps facing surfaces at full strength
/// (a hard edge at the 90-degree facing cutoff); 180 disables the fade.
fn fade_factor(angle_degrees: f32, fade_angle: f32) -> f32 {
    if !angle_degrees.is_finite() || !fade_angle.is_finite() {
        return 0.0;
    }
    if angle_degrees <= fade_angle {
        return 1.0;
    }
    if fade_angle >= 90.0 {
        return 0.0;
    }
    ((90.0 - angle_degrees) / (90.0 - fade_angle)).clamp(0.0, 1.0)
}

fn validate_fade(angle: f32, label: &str) -> Result<(), ImageError> {
    if !angle.is_finite() || !(0.0..=180.0).contains(&angle) {
        return Err(ImageError::InvalidArgument(format!(
            "{label} FadeAngle must be a finite number between 0 and 180 degrees"
        )));
    }
    Ok(())
}

/// Barycentric weights of `point` in triangle `a, b, c`; `None` when the
/// triangle is degenerate or non-finite. Weights always sum to 1.
fn barycentric(point: Vec2, a: Vec2, b: Vec2, c: Vec2) -> Option<[f32; 3]> {
    if !point.is_finite() || !a.is_finite() || !b.is_finite() || !c.is_finite() {
        return None;
    }
    let v0 = b - a;
    let v1 = c - a;
    let v2 = point - a;
    let denominator = v0.x * v1.y - v1.x * v0.y;
    if !denominator.is_finite() || denominator.abs() <= 1e-12 {
        return None;
    }
    let v = (v2.x * v1.y - v1.x * v2.y) / denominator;
    let w = (v0.x * v2.y - v2.x * v0.y) / denominator;
    let u = 1.0 - v - w;
    Some([u, v, w])
}

fn inside(weights: [f32; 3], epsilon: f32) -> bool {
    weights
        .iter()
        .all(|&weight| (-epsilon..=1.0 + epsilon).contains(&weight))
}

fn interpolate3(values: [f32; 3], weights: [f32; 3]) -> f32 {
    values[0] * weights[0] + values[1] * weights[1] + values[2] * weights[2]
}

fn interpolate_vec2(values: [Vec2; 3], weights: [f32; 3]) -> Vec2 {
    values[0] * weights[0] + values[1] * weights[1] + values[2] * weights[2]
}

/// A finite, non-degenerate mesh triangle with its geometric normal.
struct Triangle {
    positions: [Vec3; 3],
    uvs: [Vec2; 3],
    normal: Vec3,
}

fn front_facing_triangles(mesh: &EditableMesh, direction: Vec3) -> Vec<Triangle> {
    let mut out = Vec::new();
    for triangle in mesh.triangles() {
        let positions = triangle.positions;
        let uvs = triangle.uvs;
        if !positions.iter().all(|p| p.is_finite()) || !uvs.iter().all(|uv| uv.is_finite()) {
            continue;
        }
        let normal = (positions[1] - positions[0]).cross(positions[2] - positions[0]);
        let length = normal.length();
        if !length.is_finite() || length <= 1e-12 {
            continue;
        }
        let normal = normal / length;
        if normal.dot(direction) >= -1e-6 {
            continue;
        }
        out.push(Triangle {
            positions,
            uvs,
            normal,
        });
    }
    out
}

/// A front-facing triangle projected into projector `(h, v, depth)` space,
/// including the bounds and depths used to test occlusion.
struct ProjectedTriangle {
    triangle: Triangle,
    plane: [(f32, f32, f32); 3],
    min_h: f32,
    max_h: f32,
    min_v: f32,
    max_v: f32,
    min_depth: f32,
}

fn projected_triangles(triangles: Vec<Triangle>, projector: &Projector) -> Vec<ProjectedTriangle> {
    let mut out = Vec::with_capacity(triangles.len());
    for triangle in triangles {
        let mut plane = [(0.0, 0.0, 0.0); 3];
        let (mut min_h, mut max_h) = (f32::INFINITY, f32::NEG_INFINITY);
        let (mut min_v, mut max_v) = (f32::INFINITY, f32::NEG_INFINITY);
        let mut min_depth = f32::INFINITY;
        for (index, &position) in triangle.positions.iter().enumerate() {
            let (h, v, depth) = projector.local(position);
            plane[index] = (h, v, depth);
            min_h = min_h.min(h);
            max_h = max_h.max(h);
            min_v = min_v.min(v);
            max_v = max_v.max(v);
            min_depth = min_depth.min(depth);
        }
        out.push(ProjectedTriangle {
            triangle,
            plane,
            min_h,
            max_h,
            min_v,
            max_v,
            min_depth,
        });
    }
    out
}

fn occluded(triangles: &[ProjectedTriangle], h: f32, v: f32, depth: f32, epsilon: f32) -> bool {
    let point = Vec2::new(h, v);
    for triangle in triangles {
        if triangle.min_depth >= depth - epsilon {
            continue;
        }
        if h < triangle.min_h - epsilon
            || h > triangle.max_h + epsilon
            || v < triangle.min_v - epsilon
            || v > triangle.max_v + epsilon
        {
            continue;
        }
        let a = Vec2::new(triangle.plane[0].0, triangle.plane[0].1);
        let b = Vec2::new(triangle.plane[1].0, triangle.plane[1].1);
        let c = Vec2::new(triangle.plane[2].0, triangle.plane[2].1);
        let Some(weights) = barycentric(point, a, b, c) else {
            continue;
        };
        if !inside(weights, 1e-5) {
            continue;
        }
        let depths = [
            triangle.plane[0].2,
            triangle.plane[1].2,
            triangle.plane[2].2,
        ];
        if interpolate3(depths, weights) < depth - epsilon {
            return true;
        }
    }
    false
}

/// Clamp continuous pixel coordinates to the centers of `size` texels.
fn texel_coordinate(normalized: f32, size: u32) -> f32 {
    (normalized * size as f32 - 0.5).clamp(0.0, (size - 1) as f32)
}

impl EditableImage {
    /// `DrawImageProjected`: project `decal` through `projector` onto the
    /// mesh's front-facing triangles and composite into this image at each
    /// triangle's UV coordinates. Closer front-facing surfaces occlude
    /// farther ones along the projector ray.
    pub fn draw_image_projected(
        &mut self,
        mesh: &EditableMesh,
        projector: Projector,
        brush: DrawProjectionBrush,
        decal: &EditableImage,
    ) -> Result<(), ImageError> {
        validate_fade(brush.fade_angle_degrees, "Projection")?;
        if !brush.blend_intensity.is_finite() || !(0.0..=1.0).contains(&brush.blend_intensity) {
            return Err(ImageError::InvalidArgument(
                "Projection BlendIntensity must be a finite number between 0 and 1".into(),
            ));
        }
        if brush.blend_intensity == 0.0 {
            return Ok(());
        }

        let triangles = projected_triangles(
            front_facing_triangles(mesh, projector.direction),
            &projector,
        );
        if triangles.is_empty() {
            return Ok(());
        }
        let epsilon = projector.tolerance();
        let half = projector.half_extents();
        let width = self.width;
        let height = self.height;
        let width_f = width as f32;
        let height_f = height as f32;
        // A quad splits into two triangles that meet on a diagonal; each
        // destination texel is composited once per call so shared edges do
        // not double-blend semi-transparent decals.
        let mut covered = vec![false; width as usize * height as usize];
        let mut changed = false;

        for projected in &triangles {
            let triangle = &projected.triangle;
            let pixels = [
                Vec2::new(
                    triangle.uvs[0].x * width_f - 0.5,
                    triangle.uvs[0].y * height_f - 0.5,
                ),
                Vec2::new(
                    triangle.uvs[1].x * width_f - 0.5,
                    triangle.uvs[1].y * height_f - 0.5,
                ),
                Vec2::new(
                    triangle.uvs[2].x * width_f - 0.5,
                    triangle.uvs[2].y * height_f - 0.5,
                ),
            ];
            let area = (pixels[1] - pixels[0]).perp_dot(pixels[2] - pixels[0]);
            if !area.is_finite() || area.abs() <= 1e-10 {
                continue;
            }
            let min_x = pixels.iter().map(|p| p.x).fold(f32::INFINITY, f32::min);
            let max_x = pixels.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max);
            let min_y = pixels.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
            let max_y = pixels.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
            let x0 = (min_x.floor() as i64).max(0);
            let x1 = (max_x.ceil() as i64).min(i64::from(width) - 1);
            let y0 = (min_y.floor() as i64).max(0);
            let y1 = (max_y.ceil() as i64).min(i64::from(height) - 1);
            if x0 > x1 || y0 > y1 {
                continue;
            }

            let cos_theta = (-triangle.normal.dot(projector.direction)).clamp(-1.0, 1.0);
            let angle = cos_theta.acos().to_degrees();
            let fade = fade_factor(angle, brush.fade_angle_degrees);
            if fade <= 0.0 {
                continue;
            }
            let alpha_scale = fade * brush.blend_intensity;

            for y in y0..=y1 {
                for x in x0..=x1 {
                    let point = Vec2::new(x as f32, y as f32);
                    let Some(weights) = barycentric(point, pixels[0], pixels[1], pixels[2]) else {
                        continue;
                    };
                    if !inside(weights, 1e-4) {
                        continue;
                    }
                    let h = interpolate3(
                        [
                            projected.plane[0].0,
                            projected.plane[1].0,
                            projected.plane[2].0,
                        ],
                        weights,
                    );
                    let v = interpolate3(
                        [
                            projected.plane[0].1,
                            projected.plane[1].1,
                            projected.plane[2].1,
                        ],
                        weights,
                    );
                    let depth = interpolate3(
                        [
                            projected.plane[0].2,
                            projected.plane[1].2,
                            projected.plane[2].2,
                        ],
                        weights,
                    );
                    if !h.is_finite() || !v.is_finite() || !depth.is_finite() {
                        continue;
                    }
                    if !projector.covers_depth(depth)
                        || h.abs() > half.x + epsilon
                        || v.abs() > half.y + epsilon
                    {
                        continue;
                    }
                    if occluded(&triangles, h, v, depth, epsilon) {
                        continue;
                    }
                    let pixel_index = y as usize * width as usize + x as usize;
                    if covered[pixel_index] {
                        continue;
                    }
                    let normalized_x = (h / projector.size.x + 0.5).clamp(0.0, 1.0);
                    let normalized_y = (0.5 - v / projector.size.y).clamp(0.0, 1.0);
                    let sx = texel_coordinate(normalized_x, decal.width);
                    let sy = texel_coordinate(normalized_y, decal.height);
                    let Some(sample) = sample_image(decal, sx, sy, false) else {
                        continue;
                    };
                    let alpha = sample[3] * alpha_scale;
                    if !alpha.is_finite() {
                        continue;
                    }
                    covered[pixel_index] = true;
                    changed |= self.draw_pixel(
                        x,
                        y,
                        [sample[0], sample[1], sample[2]],
                        alpha,
                        brush.color_combine,
                        brush.alpha_mode,
                    );
                }
            }
        }
        if changed {
            self.touched();
        }
        Ok(())
    }

    /// `SampleImageProjected`: cast one orthographic ray per pixel of this
    /// image through the projector volume, pick the closest front-facing
    /// mesh triangle, and composite the `source` texture sampled at its UV.
    pub fn sample_image_projected(
        &mut self,
        mesh: &EditableMesh,
        source: &EditableImage,
        projector: Projector,
        brush: SampleProjectionBrush,
    ) -> Result<(), ImageError> {
        validate_fade(brush.fade_angle_degrees, "Projection")?;
        let triangles = projected_triangles(
            front_facing_triangles(mesh, projector.direction),
            &projector,
        );
        if triangles.is_empty() {
            return Ok(());
        }
        let epsilon = projector.tolerance();
        let width = self.width;
        let height = self.height;
        let width_f = width as f32;
        let height_f = height as f32;
        let mut changed = false;

        for y in 0..height {
            let normalized_y = (y as f32 + 0.5) / height_f;
            let v = (0.5 - normalized_y) * projector.size.y;
            for x in 0..width {
                let normalized_x = (x as f32 + 0.5) / width_f;
                let h = (normalized_x - 0.5) * projector.size.x;
                let point = Vec2::new(h, v);
                let mut best: Option<(f32, [f32; 3], usize)> = None;
                for (index, projected) in triangles.iter().enumerate() {
                    if h < projected.min_h - epsilon
                        || h > projected.max_h + epsilon
                        || v < projected.min_v - epsilon
                        || v > projected.max_v + epsilon
                    {
                        continue;
                    }
                    let a = Vec2::new(projected.plane[0].0, projected.plane[0].1);
                    let b = Vec2::new(projected.plane[1].0, projected.plane[1].1);
                    let c = Vec2::new(projected.plane[2].0, projected.plane[2].1);
                    let Some(weights) = barycentric(point, a, b, c) else {
                        continue;
                    };
                    if !inside(weights, 1e-5) {
                        continue;
                    }
                    let depths = [
                        projected.plane[0].2,
                        projected.plane[1].2,
                        projected.plane[2].2,
                    ];
                    let depth = interpolate3(depths, weights);
                    if !projector.covers_depth(depth) {
                        continue;
                    }
                    if best.is_none_or(|(best_depth, ..)| depth < best_depth) {
                        best = Some((depth, weights, index));
                    }
                }
                let Some((_, weights, index)) = best else {
                    continue;
                };
                let triangle = &triangles[index].triangle;
                let uv = interpolate_vec2(triangle.uvs, weights);
                if !uv.is_finite()
                    || !(-1e-5..=1.0 + 1e-5).contains(&uv.x)
                    || !(-1e-5..=1.0 + 1e-5).contains(&uv.y)
                {
                    continue;
                }
                let cos_theta = (-triangle.normal.dot(projector.direction)).clamp(-1.0, 1.0);
                let angle = cos_theta.acos().to_degrees();
                let fade = fade_factor(angle, brush.fade_angle_degrees);
                if fade <= 0.0 {
                    continue;
                }
                let sx = texel_coordinate(uv.x.clamp(0.0, 1.0), source.width);
                let sy = texel_coordinate(uv.y.clamp(0.0, 1.0), source.height);
                let Some(sample) = sample_image(source, sx, sy, false) else {
                    continue;
                };
                let alpha = sample[3] * fade;
                if !alpha.is_finite() {
                    continue;
                }
                changed |= self.draw_pixel(
                    i64::from(x),
                    i64::from(y),
                    [sample[0], sample[1], sample[2]],
                    alpha,
                    brush.color_combine,
                    brush.alpha_mode,
                );
            }
        }
        if changed {
            self.touched();
        }
        Ok(())
    }
}
