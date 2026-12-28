//! Offline triangle/UV projection for `EditableImage`: projecting a decal
//! onto mesh UV space and sampling mesh texture pixels into projector space
//! (`docs/behavior/meshes/editable-image.md`).
//!
//! The projector is orthographic. Its image plane is centered at
//! `Position`, its `Size.X` and `Size.Y` span the decal's left-right and
//! top-bottom axes, and the volume reaches half of `Size.Z` to each side of
//! the plane along `Direction`, the far face included and the near face not.
//! Pixel coordinates map UV and projector bounds as texture edges (pixel
//! centers at `(index + 0.5) / size`), and textures are read by the nearest
//! texel.

use glam::{Vec2, Vec3};

use crate::EditableMesh;

use super::{EditableImage, ImageError};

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

/// Angular fade of a front-facing surface: the cosine of its angle over the
/// cosine of `fade_angle`, at most 1. From 90 degrees on nothing fades.
fn fade_factor(cos_angle: f32, fade_angle: f32) -> f32 {
    if fade_angle >= 90.0 {
        return 1.0;
    }
    (cos_angle / fade_angle.to_radians().cos()).clamp(0.0, 1.0)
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

fn covers(point: Vec2, corners: [Vec2; 3]) -> bool {
    let [a, b, c] = corners.map(Vec2::as_dvec2);
    let point = point.as_dvec2();
    let turn = (b - a).perp_dot(c - a).signum();
    [(a, b), (b, c), (c, a)]
        .into_iter()
        .all(|(from, to)| (to - from).perp_dot(point - from) * turn >= 0.0)
}

fn interpolate3(values: [f32; 3], weights: [f32; 3]) -> f32 {
    values[0] * weights[0] + values[1] * weights[1] + values[2] * weights[2]
}

fn interpolate_vec2(values: [Vec2; 3], weights: [f32; 3]) -> Vec2 {
    values[0] * weights[0] + values[1] * weights[1] + values[2] * weights[2]
}

struct Triangle {
    positions: [Vec3; 3],
    uvs: [Vec2; 3],
    normals: [Vec3; 3],
    normal: Vec3,
}

fn solid_triangles(mesh: &EditableMesh) -> Vec<Triangle> {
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
        out.push(Triangle {
            positions,
            uvs,
            normals: triangle.normals,
            normal: normal / length,
        });
    }
    out
}

fn front_facing_triangles(mesh: &EditableMesh, direction: Vec3) -> Vec<Triangle> {
    let mut out = solid_triangles(mesh);
    out.retain(|triangle| triangle.normal.dot(direction) < -1e-6);
    out
}

/// A triangle projected into projector `(h, v, depth)` space,
/// with its bounds on the image plane.
struct ProjectedTriangle {
    triangle: Triangle,
    plane: [(f32, f32, f32); 3],
    min_h: f32,
    max_h: f32,
    min_v: f32,
    max_v: f32,
}

fn projected_triangles(triangles: Vec<Triangle>, projector: &Projector) -> Vec<ProjectedTriangle> {
    let mut out = Vec::with_capacity(triangles.len());
    for triangle in triangles {
        let mut plane = [(0.0, 0.0, 0.0); 3];
        let (mut min_h, mut max_h) = (f32::INFINITY, f32::NEG_INFINITY);
        let (mut min_v, mut max_v) = (f32::INFINITY, f32::NEG_INFINITY);
        for (index, &position) in triangle.positions.iter().enumerate() {
            let (h, v, depth) = projector.local(position);
            plane[index] = (h, v, depth);
            min_h = min_h.min(h);
            max_h = max_h.max(h);
            min_v = min_v.min(v);
            max_v = max_v.max(v);
        }
        out.push(ProjectedTriangle {
            triangle,
            plane,
            min_h,
            max_h,
            min_v,
            max_v,
        });
    }
    out
}

fn on_flat_shape(point: Vec2, corners: [Vec2; 3]) -> bool {
    let [a, b, c] = corners;
    let (from, to) = [(a, b), (b, c), (c, a)]
        .into_iter()
        .max_by(|l, r| {
            l.0.distance_squared(l.1)
                .total_cmp(&r.0.distance_squared(r.1))
        })
        .unwrap_or((a, b));
    let along = to - from;
    let length = along.length_squared();
    let t = if length > 0.0 {
        ((point - from).dot(along) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let away = point - (from + along * t);
    away.x > -0.5 && away.x <= 0.5 && away.y > -0.5 && away.y <= 0.5
}

/// The texel that holds the normalized position, clamped to the image.
fn texel(image: &EditableImage, x: f32, y: f32) -> [u8; 4] {
    let index = |n: f32, size: u32| {
        ((n * size as f32 + 1e-4).floor().max(0.0) as i64).min(i64::from(size) - 1)
    };
    image.pixel(index(x, image.width), index(y, image.height))
}

impl EditableImage {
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
        let cleared = self.clear_flat_triangles(mesh, &projector, brush);
        let triangles = projected_triangles(solid_triangles(mesh), &projector);
        let epsilon = projector.tolerance();
        let half = projector.half_extents();
        let width = self.width;
        let height = self.height;
        let width_f = width as f32;
        let height_f = height as f32;
        let mut covered = vec![false; width as usize * height as usize];
        let mut changed = cleared;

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

            if projected
                .plane
                .iter()
                .all(|corner| corner.2 > projector.size.z * 0.5 + epsilon)
            {
                continue;
            }

            let facing = triangle
                .normals
                .map(|normal| -normal.dot(projector.direction));

            for y in y0..=y1 {
                for x in x0..=x1 {
                    let point = Vec2::new(x as f32, y as f32);
                    let Some(weights) = barycentric(point, pixels[0], pixels[1], pixels[2]) else {
                        continue;
                    };
                    if !covers(point, pixels) {
                        continue;
                    }
                    let cos_theta = interpolate3(facing, weights);
                    if cos_theta.is_nan() || cos_theta <= 1e-6 {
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
                    if depth <= epsilon - projector.size.z * 0.5
                        || h.abs() > half.x + epsilon
                        || v.abs() > half.y + epsilon
                    {
                        continue;
                    }
                    let pixel_index = y as usize * width as usize + x as usize;
                    let on_edge = weights.iter().any(|&weight| weight <= 1e-4);
                    if on_edge && covered[pixel_index] {
                        continue;
                    }
                    let normalized_x = (h / projector.size.x + 0.5).clamp(0.0, 1.0);
                    let normalized_y = (0.5 - v / projector.size.y).clamp(0.0, 1.0);
                    covered[pixel_index] = true;
                    changed |= self.composite_pixel(
                        x,
                        y,
                        texel(decal, normalized_x, normalized_y),
                        fade_factor(cos_theta.min(1.0), brush.fade_angle_degrees),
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

    fn clear_flat_triangles(
        &mut self,
        mesh: &EditableMesh,
        projector: &Projector,
        brush: DrawProjectionBrush,
    ) -> bool {
        if brush.color_combine >= 8 {
            return false;
        }
        let size = Vec2::new(self.width as f32, self.height as f32);
        let half = projector.half_extents() + Vec2::splat(projector.tolerance());
        let mut changed = false;
        for triangle in mesh.triangles() {
            let inside_projector = triangle.positions.iter().all(|&position| {
                let (h, v, depth) = projector.local(position);
                projector.covers_depth(depth) && h.abs() <= half.x && v.abs() <= half.y
            });
            if !inside_projector || !triangle.uvs.iter().all(|uv| uv.is_finite()) {
                continue;
            }
            let [a, b, c] = triangle.positions;
            let normal = (b - a).cross(c - a);
            let collapsed = normal.length() <= 1e-12;
            let pixels = triangle.uvs.map(|uv| uv * size - Vec2::splat(0.5));
            let flat = (pixels[1] - pixels[0])
                .perp_dot(pixels[2] - pixels[0])
                .abs()
                <= 1e-10;
            let faces_away = !collapsed && normal.normalize().dot(projector.direction) >= -1e-6;
            if !(collapsed || flat) || faces_away {
                continue;
            }
            let low = pixels[0].min(pixels[1]).min(pixels[2]).floor();
            let high = pixels[0].max(pixels[1]).max(pixels[2]).ceil();
            let low = low.max(Vec2::ZERO);
            let high = high.min(size - Vec2::ONE);
            for y in low.y as i64..=high.y as i64 {
                for x in low.x as i64..=high.x as i64 {
                    let point = Vec2::new(x as f32, y as f32);
                    let hit = if flat {
                        on_flat_shape(point, pixels)
                    } else {
                        barycentric(point, pixels[0], pixels[1], pixels[2])
                            .is_some_and(|weights| inside(weights, 1e-4))
                    };
                    if hit {
                        changed |= self.composite_pixel(
                            x,
                            y,
                            [0; 4],
                            1.0,
                            brush.color_combine,
                            brush.alpha_mode,
                        );
                    }
                }
            }
        }
        changed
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
                if !uv.is_finite() {
                    continue;
                }
                let cos_theta = (-triangle.normal.dot(projector.direction)).clamp(-1.0, 1.0);
                changed |= self.composite_pixel(
                    i64::from(x),
                    i64::from(y),
                    texel(source, uv.x, uv.y),
                    fade_factor(cos_theta, brush.fade_angle_degrees),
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
