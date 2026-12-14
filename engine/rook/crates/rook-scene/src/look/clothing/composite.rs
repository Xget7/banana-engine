//! Painting classic clothing templates into a body part's texture layout
//! on the CPU, through one of Roblox's compositing meshes
//! (`avatar/compositing/*.mesh` in the packages).
//!
//! Observed in the packages (2026-12-12): a compositing mesh's vertices
//! sit in the target image's pixels (X across, Y up from its bottom row),
//! and its UVs point into the 585 × 559 clothing template. So every pixel
//! the mesh covers gets the template's pixel at the interpolated UV, and a
//! body mesh's own UVs then read the result as its texture.

use rook_content::decode::image::Image;
use rook_content::decode::mesh::Mesh;

/// An RGBA8 image being painted, rows top first, transparent at first.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Canvas {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// A template's full-size pixels (RGBA8, rows top first), tinted by its
/// clothing's `Color3`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Template<'a> {
    pub width: u32,
    pub height: u32,
    pub pixels: &'a [u8],
    pub tint: [f32; 3],
}

impl<'a> Template<'a> {
    /// `image`'s largest level, if it's RGBA8 (an uploaded PNG or JPEG is).
    pub(super) fn of(image: &'a Image, tint: [f32; 3]) -> Option<Self> {
        let pixels = image.mips.first()?;
        (image.width > 0
            && image.height > 0
            && image.encoding == rook_content::decode::image::Encoding::Rgba8
            && pixels.len() == image.width as usize * image.height as usize * 4)
            .then_some(Self {
                width: image.width,
                height: image.height,
                pixels,
                tint,
            })
    }

    /// Clamp to texel centres and interpolate premultiplied samples.
    /// Transparent template pixels must not bleed their RGB into seams.
    fn sample(&self, at: [f32; 2]) -> [f32; 4] {
        let axis = |uv: f32, n: u32| {
            let last = n as usize - 1;
            let p = (uv * n as f32 - 0.5).clamp(0., last as f32);
            let i = p as usize;
            (i, (i + 1).min(last), p - i as f32)
        };
        let (x, right, u) = axis(at[0], self.width);
        let (y, down, v) = axis(at[1], self.height);
        let mut sum = [0.; 4];
        for (col, row, w) in [
            (x, y, (1. - u) * (1. - v)),
            (right, y, u * (1. - v)),
            (x, down, (1. - u) * v),
            (right, down, u * v),
        ] {
            let i = (row * self.width as usize + col) * 4;
            let p = &self.pixels[i..i + 4];
            let a = w * f32::from(p[3]);
            for k in 0..3 {
                sum[k] += f32::from(p[k]) * a;
            }
            sum[3] += a;
        }
        if sum[3] == 0. {
            return [0.; 4];
        }
        let rgb = |k: usize| sum[k] * self.tint[k] / (255. * sum[3]);
        [rgb(0), rgb(1), rgb(2), sum[3] / 255.]
    }
}

/// What goes on a canvas, in order, each over what came before.
#[derive(Debug, Clone, Copy)]
pub(super) enum Paint<'a> {
    /// The whole template, through the mesh (a Shirt's or Pants').
    Template(Template<'a>),
    /// An image stretched over one rectangle of the template's layout
    /// (`min`, `max`, 0 to 1 across and down): a T-shirt on the torso's
    /// front square.
    Over(Template<'a>, [f32; 2], [f32; 2]),
}

impl Paint<'_> {
    fn sample(&self, at: [f32; 2]) -> Option<[f32; 4]> {
        match self {
            Self::Template(t) => Some(t.sample(at)),
            Self::Over(t, min, max) => {
                let inside = (0..2).all(|k| at[k] >= min[k] && at[k] < max[k]);
                inside.then(|| {
                    t.sample([
                        (at[0] - min[0]) / (max[0] - min[0]),
                        (at[1] - min[1]) / (max[1] - min[1]),
                    ])
                })
            }
        }
    }
}

impl Canvas {
    pub(super) fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            pixels: vec![0; width as usize * height as usize * 4],
        }
    }

    /// Paint `paints` through `mesh`'s full-detail triangles, whose V runs
    /// down the template (as Rook decodes every mesh file).
    pub(super) fn paint(&mut self, mesh: &Mesh, paints: &[Paint]) {
        let full = mesh
            .levels
            .starts
            .first()
            .map_or(mesh.indices.len(), |&s| s as usize);
        let (w, h) = (self.width as f32, self.height as f32);
        let corner = |i: u32| {
            let i = i as usize;
            let p = mesh.positions.get(i)?;
            let uv = mesh.uvs.get(i)?;
            Some(([p[0], h - p[1]], *uv))
        };
        // The edge tolerance admits both triangles sharing a seam. Paint
        // each destination once so translucent edges do not get darker.
        let mut covered = vec![false; self.pixels.len() / 4];
        for tri in mesh.indices[..full].as_chunks::<3>().0 {
            let (Some(a), Some(b), Some(c)) = (corner(tri[0]), corner(tri[1]), corner(tri[2]))
            else {
                continue;
            };
            let area = edge(a.0, b.0, c.0);
            if area.abs() < 1e-6 {
                continue;
            }
            let lo = |k: usize| a.0[k].min(b.0[k]).min(c.0[k]).floor().max(0.0) as u32;
            let hi = |k: usize, end: f32| a.0[k].max(b.0[k]).max(c.0[k]).ceil().min(end) as u32;
            for y in lo(1)..hi(1, h) {
                for x in lo(0)..hi(0, w) {
                    let p = [x as f32 + 0.5, y as f32 + 0.5];
                    let weights =
                        [edge(b.0, c.0, p), edge(c.0, a.0, p), edge(a.0, b.0, p)].map(|e| e / area);
                    // A little past the edges, so neighbouring triangles
                    // leave no unpainted seam between them.
                    if weights.iter().any(|&l| l < -1e-3) {
                        continue;
                    }
                    let index = (y * self.width + x) as usize;
                    if std::mem::replace(&mut covered[index], true) {
                        continue;
                    }
                    let at = [0, 1]
                        .map(|k| weights[0] * a.1[k] + weights[1] * b.1[k] + weights[2] * c.1[k]);
                    for paint in paints {
                        if let Some(color) = paint.sample(at) {
                            self.blend(x, y, color);
                        }
                    }
                }
            }
        }
    }

    /// `color` (straight alpha) over the pixel at `x`, `y`.
    fn blend(&mut self, x: u32, y: u32, [r, g, b, a]: [f32; 4]) {
        let i = (y as usize * self.width as usize + x as usize) * 4;
        let dst = &mut self.pixels[i..i + 4];
        let under = f32::from(dst[3]) / 255.0;
        let out = a + under * (1.0 - a);
        if out <= 0.0 {
            return;
        }
        for (k, src) in [r, g, b].into_iter().enumerate() {
            let below = f32::from(dst[k]) / 255.0;
            let mixed = (src * a + below * under * (1.0 - a)) / out;
            dst[k] = (mixed * 255.0).round() as u8;
        }
        dst[3] = (out * 255.0).round() as u8;
    }
}

/// Twice the signed area of `a`, `b`, `p`.
fn edge(a: [f32; 2], b: [f32; 2], p: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A quad covering a `w` × `h` canvas, its UVs over the template's
    /// rectangle `min` to `max` (0 to 1 down, as in the file).
    fn quad(w: f32, h: f32, min: [f32; 2], max: [f32; 2]) -> Mesh {
        // Bottom-left, bottom-right, top-right, top-left of the canvas
        // (Y up), the template's bottom-left first (V down).
        Mesh {
            positions: vec![[0.0, 0.0, 0.0], [w, 0.0, 0.0], [w, h, 0.0], [0.0, h, 0.0]],
            uvs: vec![
                [min[0], max[1]],
                [max[0], max[1]],
                [max[0], min[1]],
                [min[0], min[1]],
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
            ..Mesh::default()
        }
    }

    /// A 2 × 2 template: red, green on top; blue, clear below.
    fn template() -> Vec<u8> {
        vec![
            255, 0, 0, 255, 0, 255, 0, 255, //
            0, 0, 255, 255, 0, 0, 0, 0,
        ]
    }

    #[test]
    fn bilinear_filter_ignores_clear_rgb_and_clamps_edges() {
        let t = Template {
            width: 2,
            height: 1,
            pixels: &[255, 0, 0, 255, 0, 255, 0, 0],
            tint: [0.5, 1., 1.],
        };
        assert_eq!(t.sample([0.5, 0.5]), [0.5, 0., 0., 0.5]);
        assert_eq!(t.sample([-2., 1.]), [0.5, 0., 0., 1.]);
        assert_eq!(t.sample([1., 0.]), [0.; 4]);
        let pixels = template();
        let quad = Template {
            width: 2,
            height: 2,
            pixels: &pixels,
            tint: [1.; 3],
        };
        assert_eq!(quad.sample([0.5, 0.5]), [1. / 3., 1. / 3., 1. / 3., 0.75]);
    }

    #[test]
    fn translucent_shared_diagonal_is_painted_once() {
        let t = Template {
            width: 1,
            height: 1,
            pixels: &[255, 0, 0, 128],
            tint: [1.; 3],
        };
        let mut canvas = Canvas::new(4, 4);
        canvas.paint(&quad(4., 4., [0., 0.], [1., 1.]), &[Paint::Template(t)]);
        let (pixels, rest) = canvas.pixels.as_chunks::<4>();
        assert!(rest.is_empty() && pixels.iter().all(|p| *p == [255, 0, 0, 128]));
    }

    fn pixel(canvas: &Canvas, x: u32, y: u32) -> [u8; 4] {
        let i = (y * canvas.width + x) as usize * 4;
        canvas.pixels[i..i + 4].try_into().unwrap()
    }

    /// The mesh carries the template's pixels to where its vertices say,
    /// top rows to top rows, and leaves what the template leaves clear.
    #[test]
    fn a_template_goes_where_the_compositing_mesh_puts_it() {
        let pixels = template();
        let t = Template {
            width: 2,
            height: 2,
            pixels: &pixels,
            tint: [1.0; 3],
        };
        let mut canvas = Canvas::new(4, 4);
        canvas.paint(
            &quad(4.0, 4.0, [0.0, 0.0], [1.0, 1.0]),
            &[Paint::Template(t)],
        );
        assert_eq!(pixel(&canvas, 0, 0), [255, 0, 0, 255]);
        assert_eq!(pixel(&canvas, 3, 0), [0, 255, 0, 255]);
        assert_eq!(pixel(&canvas, 0, 3), [0, 0, 255, 255]);
        assert_eq!(pixel(&canvas, 3, 3), [0, 0, 0, 0]);
    }

    /// A version 2.00 mesh file as Roblox's compositing meshes are: a
    /// 12-byte header, 36-byte vertices (position, normal, UV and W), the
    /// `quad`'s corners, then its two faces.
    fn binary_quad(w: f32, h: f32) -> Vec<u8> {
        let mut bytes = b"version 2.00\n".to_vec();
        bytes.extend(12u16.to_le_bytes());
        bytes.extend([36u8, 12]);
        bytes.extend(4u32.to_le_bytes());
        bytes.extend(2u32.to_le_bytes());
        let quad = quad(w, h, [0.0, 0.0], [1.0, 1.0]);
        for (p, uv) in quad.positions.iter().zip(&quad.uvs) {
            for f in [p[0], p[1], p[2], 0.0, 0.0, 1.0, uv[0], uv[1], 0.0] {
                bytes.extend(f.to_le_bytes());
            }
        }
        for i in quad.indices {
            bytes.extend(i.to_le_bytes());
        }
        bytes
    }

    /// Measured from the packages' compositing meshes (2026-12-12): their
    /// files' V runs down the template, and Rook decodes it as it is, so
    /// the template's top rows land at the top of the canvas.
    #[test]
    fn a_decoded_compositing_mesh_keeps_the_template_upright() {
        let mesh = Mesh::decode(&binary_quad(4.0, 4.0)).unwrap();
        let pixels = template();
        let t = Template {
            width: 2,
            height: 2,
            pixels: &pixels,
            tint: [1.0; 3],
        };
        let mut canvas = Canvas::new(4, 4);
        canvas.paint(&mesh, &[Paint::Template(t)]);
        assert_eq!(pixel(&canvas, 0, 0), [255, 0, 0, 255]);
        assert_eq!(pixel(&canvas, 0, 3), [0, 0, 255, 255]);
    }

    /// Later paints go over earlier ones where they're opaque, and a
    /// clothing's `Color3` tints its template.
    #[test]
    fn later_paints_go_over_and_tints_multiply() {
        let under = vec![255u8; 16];
        let over = template();
        let mut canvas = Canvas::new(2, 2);
        let white = Template {
            width: 2,
            height: 2,
            pixels: &under,
            tint: [1.0, 0.5, 1.0],
        };
        let top = Template {
            width: 2,
            height: 2,
            pixels: &over,
            tint: [1.0; 3],
        };
        canvas.paint(
            &quad(2.0, 2.0, [0.0, 0.0], [1.0, 1.0]),
            &[Paint::Template(white), Paint::Template(top)],
        );
        assert_eq!(pixel(&canvas, 0, 0), [255, 0, 0, 255]);
        assert_eq!(pixel(&canvas, 1, 1), [255, 128, 255, 255]);
    }

    /// A T-shirt fills only its square of the layout, stretched over it.
    #[test]
    fn an_image_over_a_square_stays_in_it() {
        let shirt = template();
        let t = Template {
            width: 2,
            height: 2,
            pixels: &shirt,
            tint: [1.0; 3],
        };
        let mut canvas = Canvas::new(4, 4);
        let over = Paint::Over(t, [0.5, 0.5], [1.0, 1.0]);
        canvas.paint(&quad(4.0, 4.0, [0.0, 0.0], [1.0, 1.0]), &[over]);
        assert_eq!(pixel(&canvas, 0, 0), [0, 0, 0, 0]);
        assert_eq!(pixel(&canvas, 2, 2), [255, 0, 0, 255]);
        assert_eq!(pixel(&canvas, 3, 3), [0, 0, 0, 0]);
    }
}
