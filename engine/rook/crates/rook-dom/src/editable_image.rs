//! EditableImage's pixels: an RGBA8 buffer up to 1024 by 1024, with
//! rectangle, line, circle and image drawing, raw pixel buffer reads and
//! writes, and offline mesh projection (`projection.rs`), all described in
//! `docs/behavior/meshes/editable-image.md`.
//!
//! Pixel coordinates put the top-left pixel's center at (0, 0) and the
//! bottom-right pixel at (width - 1, height - 1), as the Creator Hub
//! describes. Drawing blends straight-alpha RGBA pixels in floating point
//! and rounds back to bytes; exact Studio rounding and antialiasing
//! coverage are Inference.

use glam::Vec2;
use rook_types::Color3;
use std::sync::atomic::{AtomicU64, Ordering};

mod projection;
#[cfg(test)]
mod tests;

pub use projection::{DrawProjectionBrush, Projector, SampleProjectionBrush};

/// The largest width or height an EditableImage may have.
pub const MAX_IMAGE_DIMENSION: u32 = 1024;
/// The size `AssetService:CreateEditableImage` uses without options.
pub const DEFAULT_IMAGE_DIMENSION: u32 = 512;
const DESTROYED_IMAGE_BYTES: u64 = 4;

/// Why an EditableImage operation failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ImageError {
    #[error("EditableImage size must be between 1 and {MAX_IMAGE_DIMENSION} pixels on each axis")]
    InvalidSize,
    #[error("{0}")]
    InvalidArgument(String),
    #[error("{0}")]
    OutOfBounds(String),
    #[error("Pixel buffer length is {got} bytes, expected {expected}")]
    BufferLength { expected: usize, got: usize },
}

impl ImageError {
    fn invalid(message: impl Into<String>) -> Self {
        Self::InvalidArgument(message.into())
    }
}

/// An image's size and RGBA8 pixels, row-major from the top-left.
#[derive(Debug, Clone)]
pub struct EditableImage {
    width: u32,
    height: u32,
    /// Red, green, blue, alpha for each pixel; length is width * height * 4.
    pixels: Vec<u8>,
    generation: u64,
}

impl PartialEq for EditableImage {
    fn eq(&self, other: &Self) -> bool {
        self.width == other.width && self.height == other.height && self.pixels == other.pixels
    }
}

impl Eq for EditableImage {}

static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);

fn next_generation() -> u64 {
    NEXT_GENERATION.fetch_add(1, Ordering::Relaxed)
}

impl EditableImage {
    /// A transparent black image of `width` by `height` pixels.
    pub fn blank(width: u32, height: u32) -> Result<Self, ImageError> {
        if !(1..=MAX_IMAGE_DIMENSION).contains(&width)
            || !(1..=MAX_IMAGE_DIMENSION).contains(&height)
        {
            return Err(ImageError::InvalidSize);
        }
        let len = width as usize * height as usize * 4;
        Ok(Self {
            width,
            height,
            pixels: vec![0; len],
            generation: next_generation(),
        })
    }

    /// The default 512 by 512 blank image.
    pub fn default_blank() -> Self {
        Self::blank(DEFAULT_IMAGE_DIMENSION, DEFAULT_IMAGE_DIMENSION)
            .expect("512 is a valid EditableImage size")
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// The pixels as four bytes (red, green, blue, alpha) per pixel.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn pixels_mut(&mut self) -> &mut [u8] {
        self.generation = next_generation();
        &mut self.pixels
    }

    /// Changes whenever this image's pixels may have changed.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    fn touched(&mut self) {
        self.generation = next_generation();
    }

    /// Read pixel `(x, y)`'s RGBA bytes, or zeros outside the image.
    pub fn pixel(&self, x: i64, y: i64) -> [u8; 4] {
        if x < 0 || y < 0 || x >= i64::from(self.width) || y >= i64::from(self.height) {
            return [0, 0, 0, 0];
        }
        let i = (y as usize * self.width as usize + x as usize) * 4;
        [
            self.pixels[i],
            self.pixels[i + 1],
            self.pixels[i + 2],
            self.pixels[i + 3],
        ]
    }

    fn set_pixel(&mut self, x: i64, y: i64, rgba: [u8; 4]) -> bool {
        if x < 0 || y < 0 || x >= i64::from(self.width) || y >= i64::from(self.height) {
            return false;
        }
        let i = (y as usize * self.width as usize + x as usize) * 4;
        if self.pixels[i..i + 4] == rgba {
            return false;
        }
        self.pixels[i..i + 4].copy_from_slice(&rgba);
        true
    }

    fn draw_pixel(
        &mut self,
        x: i64,
        y: i64,
        color: [f32; 3],
        alpha: f32,
        combine: u32,
        alpha_mode: u32,
    ) -> bool {
        if !alpha.is_finite() || alpha < 0.0 || !color.iter().all(|c| c.is_finite()) {
            return false;
        }
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        let source = [byte(color[0]), byte(color[1]), byte(color[2]), byte(alpha)];
        self.composite_pixel(x, y, source, 1.0, combine, alpha_mode)
    }

    fn composite_pixel(
        &mut self,
        x: i64,
        y: i64,
        source: [u8; 4],
        fade: f32,
        combine: u32,
        alpha_mode: u32,
    ) -> bool {
        if x < 0 || y < 0 || x >= i64::from(self.width) || y >= i64::from(self.height) {
            return false;
        }
        let d = self.pixel(x, y);
        let mut out = combine_pixel(d, source, combine, fade);
        match alpha_mode {
            // LockCanvasAlpha: the canvas alpha is not modified.
            2 => out[3] = d[3],
            // LockCanvasColor: the canvas color is not modified.
            3 => out[..3].copy_from_slice(&d[..3]),
            _ => {}
        }
        self.set_pixel(x, y, out)
    }

    /// `DrawRectangle`: top-left pixel coordinates, integer pixel coverage.
    pub fn draw_rectangle(
        &mut self,
        position: Vec2,
        size: Vec2,
        color: Color3,
        transparency: f32,
        combine: u32,
        alpha_mode: u32,
    ) -> Result<(), ImageError> {
        if !position.is_finite() || !size.is_finite() {
            return Err(ImageError::invalid(
                "DrawRectangle position and size must be finite",
            ));
        }
        if position.x < 0.0
            || position.y < 0.0
            || position.x >= self.width as f32
            || position.y >= self.height as f32
        {
            return Err(ImageError::OutOfBounds(
                "DrawRectangle position must be inside the image bounds".into(),
            ));
        }
        if size.x < 0.0 || size.y < 0.0 {
            return Err(ImageError::invalid(
                "DrawRectangle size must not be negative",
            ));
        }
        let x0 = position.x.floor() as i64;
        let y0 = position.y.floor() as i64;
        let x1 = ((position.x + size.x).ceil() as i64).min(i64::from(self.width));
        let y1 = ((position.y + size.y).ceil() as i64).min(i64::from(self.height));
        let rgb = [color.r, color.g, color.b];
        let alpha = 1.0 - transparency.clamp(0.0, 1.0);
        let mut changed = false;
        for y in y0..y1 {
            for x in x0..x1 {
                changed |= self.draw_pixel(x, y, rgb, alpha, combine, alpha_mode);
            }
        }
        if changed {
            self.touched();
        }
        Ok(())
    }

    /// `DrawLine`: one pixel thick between `p1` and `p2`; positions may lie
    /// outside the image.
    #[expect(
        clippy::too_many_arguments,
        reason = "one parameter per Creator Hub drawing option"
    )]
    pub fn draw_line(
        &mut self,
        p1: Vec2,
        p2: Vec2,
        color: Color3,
        transparency: f32,
        combine: u32,
        anti_alias: bool,
        alpha_mode: u32,
    ) -> Result<(), ImageError> {
        if !p1.is_finite() || !p2.is_finite() {
            return Err(ImageError::invalid("DrawLine points must be finite"));
        }
        let min_x = (((p1.x.min(p2.x)) - 1.0).floor() as i64).max(0);
        let max_x = (((p1.x.max(p2.x)) + 1.0).ceil() as i64).min(i64::from(self.width) - 1);
        let min_y = (((p1.y.min(p2.y)) - 1.0).floor() as i64).max(0);
        let max_y = (((p1.y.max(p2.y)) + 1.0).ceil() as i64).min(i64::from(self.height) - 1);
        let rgb = [color.r, color.g, color.b];
        let base = 1.0 - transparency.clamp(0.0, 1.0);
        let mut changed = false;
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let p = Vec2::new(x as f32, y as f32);
                let dist = distance_to_segment(p, p1, p2);
                let coverage = if anti_alias {
                    (1.0 - dist).clamp(0.0, 1.0)
                } else if dist <= 0.5 + 1e-4 {
                    1.0
                } else {
                    0.0
                };
                if coverage > 0.0 {
                    changed |= self.draw_pixel(x, y, rgb, base * coverage, combine, alpha_mode);
                }
            }
        }
        if changed {
            self.touched();
        }
        Ok(())
    }

    /// `DrawCircle`: radius in pixels around a center; the center may lie
    /// outside the image.
    #[expect(
        clippy::too_many_arguments,
        reason = "one parameter per Creator Hub drawing option"
    )]
    pub fn draw_circle(
        &mut self,
        center: Vec2,
        radius: f32,
        color: Color3,
        transparency: f32,
        combine: u32,
        anti_alias: bool,
        alpha_mode: u32,
    ) -> Result<(), ImageError> {
        if !center.is_finite() || !radius.is_finite() || radius < 0.0 {
            return Err(ImageError::invalid(
                "DrawCircle center and radius must be finite and radius non-negative",
            ));
        }
        let min_x = ((center.x - radius - 1.0).floor() as i64).max(0);
        let max_x = ((center.x + radius + 1.0).ceil() as i64).min(i64::from(self.width) - 1);
        let min_y = ((center.y - radius - 1.0).floor() as i64).max(0);
        let max_y = ((center.y + radius + 1.0).ceil() as i64).min(i64::from(self.height) - 1);
        let rgb = [color.r, color.g, color.b];
        let base = 1.0 - transparency.clamp(0.0, 1.0);
        let mut changed = false;
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let p = Vec2::new(x as f32, y as f32);
                let dist = p.distance(center);
                let coverage = if anti_alias {
                    (radius + 0.5 - dist).clamp(0.0, 1.0)
                } else if dist <= radius {
                    1.0
                } else {
                    0.0
                };
                if coverage > 0.0 {
                    changed |= self.draw_pixel(x, y, rgb, base * coverage, combine, alpha_mode);
                }
            }
        }
        if changed {
            self.touched();
        }
        Ok(())
    }

    /// `DrawImage`: copy `source` onto this image at `position` (which may
    /// lie outside the image; pixels off the canvas are clipped).
    pub fn draw_image(
        &mut self,
        position: Vec2,
        source: &EditableImage,
        combine: u32,
        alpha_mode: u32,
    ) {
        if !position.is_finite() {
            return;
        }
        let ox = position.x.floor() as i64;
        let oy = position.y.floor() as i64;
        let mut changed = false;
        for sy in 0..i64::from(source.height) {
            for sx in 0..i64::from(source.width) {
                let p = source.pixel(sx, sy);
                // Darken to Difference leave the canvas under a clear source pixel.
                if p[3] == 0 && combine >= 8 {
                    continue;
                }
                changed |= self.composite_pixel(ox + sx, oy + sy, p, 1.0, combine, alpha_mode);
            }
        }
        if changed {
            self.touched();
        }
    }

    /// `DrawImageTransformed`: scale, rotate and place the source's pivot
    /// at `position`. Bilinear sampling is the default; `pixelated` picks
    /// nearest neighbor.
    #[expect(
        clippy::too_many_arguments,
        reason = "one parameter per Creator Hub transform option"
    )]
    pub fn draw_image_transformed(
        &mut self,
        position: Vec2,
        scale: Vec2,
        rotation_degrees: f32,
        source: &EditableImage,
        combine: u32,
        pixelated: bool,
        pivot: Vec2,
        alpha_mode: u32,
    ) -> Result<(), ImageError> {
        if !position.is_finite()
            || !scale.is_finite()
            || !rotation_degrees.is_finite()
            || !pivot.is_finite()
        {
            return Err(ImageError::invalid(
                "DrawImageTransformed transformations must be finite",
            ));
        }
        if scale.x == 0.0 || scale.y == 0.0 {
            return Err(ImageError::invalid(
                "DrawImageTransformed scale must not be zero",
            ));
        }
        let theta = rotation_degrees.to_radians();
        let (sin, cos) = theta.sin_cos();
        // Destination bounding box of the source's pixel rectangle.
        let corners = [
            Vec2::new(0.0, 0.0),
            Vec2::new(source.width as f32, 0.0),
            Vec2::new(0.0, source.height as f32),
            Vec2::new(source.width as f32, source.height as f32),
        ];
        let (mut min_x, mut min_y) = (f32::INFINITY, f32::INFINITY);
        let (mut max_x, mut max_y) = (f32::NEG_INFINITY, f32::NEG_INFINITY);
        for c in corners {
            let local = (c - pivot) * scale;
            let dest =
                position + Vec2::new(local.x * cos - local.y * sin, local.x * sin + local.y * cos);
            min_x = min_x.min(dest.x);
            min_y = min_y.min(dest.y);
            max_x = max_x.max(dest.x);
            max_y = max_y.max(dest.y);
        }
        let x0 = ((min_x - 1.0).floor() as i64).max(0);
        let x1 = ((max_x + 1.0).ceil() as i64).min(i64::from(self.width) - 1);
        let y0 = ((min_y - 1.0).floor() as i64).max(0);
        let y1 = ((max_y + 1.0).ceil() as i64).min(i64::from(self.height) - 1);
        let [to_x, to_y] = source_rows(position, scale, (sin, cos), pivot);
        let mut changed = false;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let sx = to_x[0] * px + to_x[1] * py + to_x[2];
                let sy = to_y[0] * px + to_y[1] * py + to_y[2];
                if !(0.0..source.width as f32).contains(&sx)
                    || !(0.0..source.height as f32).contains(&sy)
                {
                    continue;
                }
                let sample_x = (sx - 0.5).clamp(0.0, source.width as f32 - 1.0);
                let sample_y = (sy - 0.5).clamp(0.0, source.height as f32 - 1.0);
                let Some(sample) = sample_image(source, sample_x, sample_y, pixelated) else {
                    continue;
                };
                changed |= self.draw_pixel(
                    x,
                    y,
                    [sample[0], sample[1], sample[2]],
                    sample[3],
                    combine,
                    alpha_mode,
                );
            }
        }
        if changed {
            self.touched();
        }
        Ok(())
    }

    fn pixel_rect(
        &self,
        position: Vec2,
        size: Vec2,
        method: &str,
    ) -> Result<(usize, usize, usize, usize), ImageError> {
        if !position.is_finite() || !size.is_finite() {
            return Err(ImageError::invalid(format!(
                "{method} position and size must be finite"
            )));
        }
        let x = position.x.round() as i64;
        let y = position.y.round() as i64;
        let w = size.x.round() as i64;
        let h = size.y.round() as i64;
        if x < 0 || y < 0 || w < 0 || h < 0 {
            return Err(ImageError::invalid(format!(
                "{method} position and size must be non-negative"
            )));
        }
        if x + w > i64::from(self.width) || y + h > i64::from(self.height) {
            return Err(ImageError::OutOfBounds(format!(
                "{method} region must lie inside the image bounds"
            )));
        }
        Ok((x as usize, y as usize, w as usize, h as usize))
    }

    /// `ReadPixelsBuffer`: a rectangular region as RGBA bytes, row-major.
    pub fn read_pixels(&self, position: Vec2, size: Vec2) -> Result<Vec<u8>, ImageError> {
        let (x, y, w, h) = self.pixel_rect(position, size, "ReadPixelsBuffer")?;
        let mut out = Vec::with_capacity(w * h * 4);
        for row in y..y + h {
            let start = (row * self.width as usize + x) * 4;
            out.extend_from_slice(&self.pixels[start..start + w * 4]);
        }
        Ok(out)
    }

    /// `WritePixelsBuffer`: copy RGBA bytes into a rectangular region.
    pub fn write_pixels(
        &mut self,
        position: Vec2,
        size: Vec2,
        bytes: &[u8],
    ) -> Result<(), ImageError> {
        let (x, y, w, h) = self.pixel_rect(position, size, "WritePixelsBuffer")?;
        let expected = w * h * 4;
        if bytes.len() != expected {
            return Err(ImageError::BufferLength {
                expected,
                got: bytes.len(),
            });
        }
        let mut changed = false;
        for (row_index, row) in (y..y + h).enumerate() {
            let dst = (row * self.width as usize + x) * 4;
            let src = row_index * w * 4;
            if self.pixels[dst..dst + w * 4] != bytes[src..src + w * 4] {
                self.pixels[dst..dst + w * 4].copy_from_slice(&bytes[src..src + w * 4]);
                changed = true;
            }
        }
        if changed {
            self.touched();
        }
        Ok(())
    }
}

/// Distance from point `p` to the segment `a`-`b`.
fn distance_to_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_squared();
    if len2 <= 1e-12 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

fn source_rows(position: Vec2, scale: Vec2, (sin, cos): (f32, f32), pivot: Vec2) -> [[f32; 3]; 2] {
    let (a, b) = (cos * scale.x, -sin * scale.y);
    let (c, d) = (sin * scale.x, cos * scale.y);
    let x = position.x - (a * pivot.x + b * pivot.y);
    let y = position.y - (c * pivot.x + d * pivot.y);
    let over = 1.0 / (a * d - b * c);
    [
        [d * over, -b * over, (b * y - d * x) * over],
        [-c * over, a * over, (c * x - a * y) * over],
    ]
}

/// Sample `image` at continuous pixel coordinates `(sx, sy)`; `None`
/// outside the image. Bilinear reads blend four pixels with out-of-bounds
/// neighbors as transparent black.
fn sample_image(image: &EditableImage, sx: f32, sy: f32, pixelated: bool) -> Option<[f32; 4]> {
    if !sx.is_finite() || !sy.is_finite() {
        return None;
    }
    let w = image.width as i64;
    let h = image.height as i64;
    if pixelated {
        let x = (sx + 0.5).floor() as i64;
        let y = (sy + 0.5).floor() as i64;
        if x < 0 || y < 0 || x >= w || y >= h {
            return None;
        }
        let p = image.pixel(x, y);
        return Some([
            f32::from(p[0]) / 255.0,
            f32::from(p[1]) / 255.0,
            f32::from(p[2]) / 255.0,
            f32::from(p[3]) / 255.0,
        ]);
    }
    if sx < -0.5 || sy < -0.5 || sx > (w - 1) as f32 + 0.5 || sy > (h - 1) as f32 + 0.5 {
        return None;
    }
    let x0 = sx.floor() as i64;
    let y0 = sy.floor() as i64;
    let tx = sx - x0 as f32;
    let ty = sy - y0 as f32;
    let mut out = [0.0f32; 4];
    for (dy, wy) in [(0, 1.0 - ty), (1, ty)] {
        for (dx, wx) in [(0, 1.0 - tx), (1, tx)] {
            let weight = wx * wy;
            if weight == 0.0 {
                continue;
            }
            let x = x0 + dx;
            let y = y0 + dy;
            if x < 0 || y < 0 || x >= w || y >= h {
                continue;
            }
            let p = image.pixel(x, y);
            for c in 0..4 {
                out[c] += f32::from(p[c]) / 255.0 * weight;
            }
        }
    }
    Some(out)
}

/// Combine straight-alpha source and canvas bytes by `Enum.ImageCombineType`
/// value (1 to 14), with the rounding of each mode measured in Studio.
/// `fade` below 1 weakens a projected surface seen at an angle.
fn combine_pixel(d: [u8; 4], s: [u8; 4], mode: u32, fade: f32) -> [u8; 4] {
    let d = d.map(i32::from);
    let s = s.map(i32::from);
    let alpha = s[3];
    match mode {
        1 => source_over(d, s, unit(alpha) * fade),
        // AlphaBlend: every channel, alpha too, moves to the source by its alpha.
        5 => lerp(d, s, unit(alpha) * fade),
        // NormalMapBlend: the AlphaBlend bytes, read as a normal and renormalized.
        6 => {
            let mixed = lerp(d, s, unit(alpha) * fade);
            let n = glam::Vec3::from_array(std::array::from_fn(|i| {
                f32::from(mixed[i]) / 255.0 * 2.0 - 1.0
            }))
            .try_normalize()
            .unwrap_or(glam::Vec3::Z);
            let n = (n * 0.5 + glam::Vec3::splat(0.5)) * 255.0;
            [
                n.x.round() as u8,
                n.y.round() as u8,
                n.z.round() as u8,
                mixed[3],
            ]
        }
        3 | 4 | 7..=14 => {
            let target: [i32; 4] = std::array::from_fn(|i| match mode {
                3 if i == 3 => d[3] + alpha,
                3 => d[i] + s[i] * alpha / 255,
                4 => (d[i] * s[i] + 254) / 255,
                7 if i == 3 => d[3] - alpha,
                7 => d[i] - s[i] * alpha / 255,
                _ if i == 3 => blend(d[3], alpha, mode),
                _ => d[i] + (blend(d[i], s[i], mode) - d[i]) * alpha / 255,
            });
            std::array::from_fn(|i| {
                let step = (target[i] - d[i]) as f64 * f64::from(fade);
                (d[i] + (step + step.signum() * ROUNDING).trunc() as i32).clamp(0, 255) as u8
            })
        }
        // Overwrite (2) and unknown values write the source.
        _ => lerp(d, s, fade),
    }
}

const ROUNDING: f64 = 1e-4;

fn unit(byte: i32) -> f32 {
    byte as f32 / 255.0
}

/// Studio truncates single-precision results, so 127 can come out as 126.
fn to_byte(value: f32) -> u8 {
    (value * 255.0) as u8
}

fn lerp(d: [i32; 4], s: [i32; 4], weight: f32) -> [u8; 4] {
    std::array::from_fn(|i| to_byte(unit(d[i]) * (1.0 - weight) + unit(s[i]) * weight))
}

fn source_over(d: [i32; 4], s: [i32; 4], source_alpha: f32) -> [u8; 4] {
    let below = unit(d[3]) * (1.0 - source_alpha);
    let alpha = source_alpha + below;
    if alpha <= 0.0 {
        return [0; 4];
    }
    std::array::from_fn(|i| {
        if i == 3 {
            to_byte(alpha)
        } else {
            to_byte((unit(s[i]) * source_alpha + unit(d[i]) * below) / alpha)
        }
    })
}

/// The per-channel function of Darken (8) to Difference (14), on bytes.
fn blend(d: i32, s: i32, mode: u32) -> i32 {
    let hard = |base: i32, top: i32| {
        if top < 128 {
            2 * base * top / 255
        } else {
            255 - 2 * (255 - base) * (255 - top) / 255
        }
    };
    match mode {
        8 => d.min(s),
        9 => d.max(s),
        10 => 255 - (255 - d) * (255 - s) / 255,
        11 => hard(s, d),
        12 => {
            let (d, s) = (f64::from(d) / 255.0, f64::from(s) / 255.0);
            let out = if s <= 0.5 {
                d - (1.0 - 2.0 * s) * d * (1.0 - d)
            } else {
                let lifted = if d <= 0.25 {
                    ((16.0 * d - 12.0) * d + 4.0) * d
                } else {
                    d.sqrt()
                };
                d + (2.0 * s - 1.0) * (lifted - d)
            };
            (out * 255.0 + ROUNDING) as i32
        }
        13 => hard(d, s),
        _ => (d - s).abs(),
    }
}

impl crate::Dom {
    pub fn editable_image_bytes(&self) -> u64 {
        let live: u64 = self
            .editable_images
            .iter()
            .filter(|(id, _)| !self.is_destroyed(**id))
            .map(|(_, image)| u64::from(image.width) * u64::from(image.height) * 4)
            .sum();
        live + self.destroyed_editable_images * DESTROYED_IMAGE_BYTES
    }

    /// EditableImage `id`'s pixels, if it holds an image.
    pub fn editable_image(&self, id: crate::InstanceId) -> Option<&EditableImage> {
        self.check_not_freed(id);
        self.editable_images.get(&id)
    }

    /// EditableImage `id`'s pixels for editing, creating a blank default
    /// image if it has none yet.
    pub fn live_editable_image(&self, id: crate::InstanceId) -> Option<&EditableImage> {
        if self.get(id).is_some() && !self.is_destroyed(id) && self.is_a(id, "EditableImage") {
            self.editable_image(id)
        } else {
            None
        }
    }

    pub fn editable_image_mut(
        &mut self,
        id: crate::InstanceId,
    ) -> Result<&mut EditableImage, crate::DomError> {
        self.inst(id)?;
        self.editable_image_edits.insert(id);
        Ok(self
            .editable_images
            .entry(id)
            .or_insert_with(EditableImage::default_blank))
    }

    /// Forget EditableImage `id`'s pixels now (it was destroyed).
    pub fn remove_editable_image(&mut self, id: crate::InstanceId) {
        self.editable_images.remove(&id);
        self.editable_image_edits.insert(id);
    }

    /// Which EditableImages changed pixels or left since the last call.
    /// Reads and writes that leave every byte the same are not reported.
    pub fn take_editable_image_changes(&mut self) -> Vec<crate::InstanceId> {
        let dirty = std::mem::take(&mut self.editable_image_edits);
        let mut changed = Vec::new();
        for id in dirty {
            match self.editable_images.get(&id) {
                Some(image) => {
                    let generation = image.generation();
                    if self.reported_editable_images.get(&id) != Some(&generation) {
                        self.reported_editable_images.insert(id, generation);
                        changed.push(id);
                    }
                }
                None => {
                    self.reported_editable_images.remove(&id);
                    changed.push(id);
                }
            }
        }
        changed
    }

    /// Forget pending pixel edits for a DataModel nothing draws yet.
    pub fn clear_editable_image_changes(&mut self) {
        self.editable_image_edits.clear();
        self.reported_editable_images.clear();
    }

    /// Keep an opaque content snapshot for this DataModel and return its id.
    pub fn store_opaque_content(&mut self, content: crate::OpaqueContent) -> u64 {
        self.next_opaque_content += 1;
        let id = self.next_opaque_content;
        self.opaque_contents.insert(id, content);
        id
    }

    /// The opaque snapshot with `id`, if this DataModel holds one.
    pub fn opaque_content(&self, id: u64) -> Option<&crate::OpaqueContent> {
        self.opaque_contents.get(&id)
    }
}
