//! The GUI laid out at a size of its own, smaller than the target it's
//! drawn into (`Renderer::set_gui_size`), as a page lays it out in CSS
//! pixels over a canvas of the display's: every length the game gives in
//! pixels is the GUI's, and the GUI is drawn at the target's.

use glam::Vec2;
use rook_types::{GlyphMask, GuiGroup, GuiShape, GuiViewport, Paint, WorldCanvas, WorldPlace};

use super::*;

/// The GUI's size at 1 GUI pixel a pixel.
const GUI: (u32, u32) = (64, 32);

fn flat() -> Lighting {
    Lighting {
        ambient: [1.0; 3],
        outdoor_ambient: [0.0; 3],
        sun_color: [0.0; 3],
        ..Lighting::default()
    }
}

/// A distance field of a disc 20 texels across in a 32-texel square.
fn disc() -> Arc<GlyphMask> {
    let pixels = (0..32 * 32)
        .map(|i| {
            let (x, y) = ((i % 32) as f32 + 0.5, (i / 32) as f32 + 0.5);
            let out = Vec2::new(x - 16.0, y - 16.0).length() - 10.0;
            (128.0 - out * 8.0).clamp(0.0, 255.0) as u8
        })
        .collect();
    Arc::new(GlyphMask {
        key: 7,
        width: 32,
        height: 32,
        pixels,
        distance: true,
    })
}

/// A world with a line in it `pixels` wide, and a ViewportFrame's world:
/// a ball lit from the side, its shade changing from pixel to pixel.
fn scene(pixels: f32) -> Scene {
    // Upright, on the right of the view, clear of the GUI.
    let mut line = part(PartShape::Block, 21.0, [1.0, 0.0, 0.0], 0.0);
    line.rotation = Mat3::from_rotation_x(std::f32::consts::FRAC_PI_2);
    line.size = Vec3::new(1.0, 1.0, 40.0);
    line.grows = Some(Grow::Across { pixels });
    let mut ball = part(PartShape::Ball, 0.0, [0.0, 0.0, 1.0], 0.0);
    ball.space = Space::Viewport(1);
    let look = Viewport {
        camera: Some(Camera::look_at(Vec3::new(0.0, 0.0, 6.0), Vec3::ZERO)),
        ambient: [0.2; 3],
        light_color: [1.0; 3],
        towards_light: Vec3::new(1.0, 1.0, 1.0).normalize(),
        background: [1.0, 1.0, 1.0, 1.0],
    };
    Scene {
        parts: vec![line, ball],
        viewports: [(1, look)].into_iter().collect(),
        lighting: flat(),
        ..Scene::default()
    }
}

/// A clipped fill, a ring with round corners, a group of two halves, an
/// outlined glyph and a ViewportFrame, every length `k` times its size
/// at 1 GUI pixel a pixel.
fn gui(k: f32) -> Arc<[Arc<[GuiQuad]>]> {
    let v = |x: f32, y: f32| Vec2::new(x, y) * k;
    let fill = |center: Vec2, size: Vec2, color: [f32; 4]| GuiQuad {
        center,
        size,
        rotation: 0.0,
        color,
        clip: GuiQuad::NO_CLIP,
        paint: Paint::Solid,
        shape: None,
        gradient: None,
    };
    let clipped = GuiQuad {
        clip: [2.0 * k, 3.0 * k, 11.0 * k, 12.0 * k],
        ..fill(v(8.0, 8.0), v(12.0, 12.0), [1.0, 0.0, 0.0, 1.0])
    };
    let ring = GuiQuad {
        shape: Some(GuiShape {
            center: v(24.0, 8.0),
            size: v(13.0, 13.0),
            radii: [4.5 * k; 4],
            ring: 1.5 * k,
            bevel: false,
        }),
        ..fill(v(24.0, 8.0), v(13.0, 13.0), [1.0; 4])
    };
    let side = (14.0 * k) as u32;
    let group = GuiGroup {
        key: 2,
        size: [side, side],
        quads: vec![
            fill(v(3.5, 7.0), v(7.0, 14.0), [1.0, 0.0, 0.0, 1.0]),
            fill(v(10.5, 7.0), v(7.0, 14.0), [1.0, 1.0, 0.0, 1.0]),
        ],
    };
    let grouped = GuiQuad {
        paint: Paint::Group(Arc::new(group)),
        ..fill(v(8.0, 24.0), v(14.0, 14.0), [1.0; 4])
    };
    let mask = disc();
    let outline = GuiQuad {
        paint: Paint::Outline(mask.clone(), 1.5 * k),
        ..fill(v(24.0, 24.0), v(12.0, 12.0), [0.0, 1.0, 0.0, 1.0])
    };
    let glyph = GuiQuad {
        paint: Paint::Glyph(mask),
        ..fill(v(24.0, 24.0), v(12.0, 12.0), [1.0; 4])
    };
    let frame = GuiQuad {
        paint: Paint::Viewport(GuiViewport {
            key: 1,
            size: [(16.0 * k) as u32, (32.0 * k) as u32],
        }),
        ..fill(v(40.0, 16.0), v(16.0, 32.0), [1.0; 4])
    };
    let quads = vec![clipped, ring, grouped, outline, glyph, frame];
    Arc::new([Arc::from(quads)])
}

/// Two squares in front of the line, `8 × k` pixels across: one lit as
/// the world is, one drawn with the screen's GUI. Where they are.
fn world(k: f32) -> (WorldCanvases, Vec<(usize, Option<WorldPlace>)>) {
    let side = 8.0 * k;
    let square = |color: [f32; 4], untoned: bool| {
        Arc::new(WorldCanvas {
            quads: vec![GuiQuad {
                center: Vec2::splat(side / 2.0),
                size: Vec2::splat(side),
                rotation: 0.0,
                color,
                clip: GuiQuad::NO_CLIP,
                paint: Paint::Solid,
                shape: None,
                gradient: None,
            }],
            size: Vec2::splat(side),
            light_influence: 0.0,
            brightness: 1.0,
            always_on_top: false,
            max_distance: f32::INFINITY,
            untoned,
        })
    };
    let canvases = vec![
        square([0.0, 1.0, 1.0, 1.0], false),
        square([1.0, 0.0, 1.0, 1.0], true),
    ];
    let place = |y: f32| WorldPlace::Billboard {
        anchor: Vec3::new(12.0, y, 8.0),
        studs: Vec3::ZERO,
        size_studs: Vec2::ZERO,
        size_pixels: Vec2::splat(side),
        shift: Vec2::ZERO,
    };
    let places = vec![(0, Some(place(5.0))), (1, Some(place(-5.0)))];
    (WorldCanvases::List(canvases), places)
}

fn camera() -> Camera {
    Camera::look_at(Vec3::new(0.0, 0.0, 20.0), Vec3::ZERO)
}

/// `r`'s frame at `(width, height)` of the world and the GUI, every
/// length given in pixels `k` times its size at 1 GUI pixel a pixel.
fn draw(r: &mut Renderer, k: f32, (width, height): (u32, u32)) -> Vec<u8> {
    r.set_scene(&scene(4.0 * k));
    let (canvases, places) = world(k);
    r.set_gui(Some(&gui(k)), Some(&canvases));
    r.place_world_gui(places);
    r.render_to_image(width, height, &camera()).unwrap()
}

/// Where a pixel is, and its colors in two frames.
type Apart = (u32, u32, [u8; 4], [u8; 4]);

/// How many pixels of `a` and `b` are more than 2 apart, and the first.
fn apart(a: &[u8], b: &[u8], width: u32) -> (usize, Option<Apart>) {
    let pixel = |p: &[u8], i: usize| [p[i], p[i + 1], p[i + 2], p[i + 3]];
    let off: Vec<usize> = (0..a.len() / 4)
        .filter(|&i| (0..3).any(|c| a[i * 4 + c].abs_diff(b[i * 4 + c]) > 2))
        .collect();
    let first = off.first().map(|&i| {
        let at = i as u32;
        (at % width, at / width, pixel(a, i * 4), pixel(b, i * 4))
    });
    (off.len(), first)
}

/// Laid out at half the target's size, the GUI draws as the same GUI laid
/// out at the target's size with every length doubled: where it's cut,
/// its rings' bands, its groups and its ViewportFrames' pictures at the
/// target's pixels, a text outline twice as thick, and world GUI and a
/// line kept a number of pixels big twice as big. A GUI size of the
/// target's own draws as none.
#[test]
fn a_gui_laid_out_smaller_draws_at_the_targets_pixels() {
    let (Ok(mut whole), Ok(mut dense), Ok(mut same)) = (
        Renderer::headless(),
        Renderer::headless(),
        Renderer::headless(),
    ) else {
        return;
    };
    let target = (GUI.0 * 2, GUI.1 * 2);
    let expected = draw(&mut whole, 2.0, target);
    dense.set_gui_size(Some(GUI));
    let got = draw(&mut dense, 1.0, target);
    let (off, first) = apart(&got, &expected, target.0);
    assert_eq!(off, 0, "first apart (x, y, got, expected): {first:?}");
    same.set_gui_size(Some(target));
    let own = draw(&mut same, 2.0, target);
    assert_eq!(apart(&own, &expected, target.0).0, 0);
    // Not alike by accident: what's there shows.
    let px = |p: &[u8], x: u32, y: u32| {
        let i = ((y * target.0 + x) * 4) as usize;
        [p[i], p[i + 1], p[i + 2]]
    };
    assert_eq!(px(&got, 10, 10), [255, 0, 0], "the clipped fill");
    assert_ne!(px(&got, 2, 2), [255, 0, 0], "cut off");
    // The group is 2 to 30 across, its halves meeting at 16.
    assert_eq!(px(&got, 15, 48), [255, 0, 0], "the group's left half");
    assert_eq!(px(&got, 16, 48), [255, 255, 0], "the group's right half");
    // Cyan through the tone curve, and magenta as given.
    let count = |like: &dyn Fn([u8; 3]) -> bool| {
        let all = (0..target.1).flat_map(|y| (0..target.0).map(move |x| (x, y)));
        all.filter(|&(x, y)| like(px(&got, x, y))).count()
    };
    // 16 pixels a side, give or take where their edges fall.
    let square = 15 * 15..=17 * 17;
    let lit = count(&|[r, g, b]| r < 40 && g > 160 && b > 160);
    assert!(square.contains(&lit), "the lit square: {lit} pixels");
    let untoned = count(&|c| c == [255, 0, 255]);
    assert!(
        square.contains(&untoned),
        "the square with the screen's GUI: {untoned} pixels"
    );
}

/// A GUI size given and taken away between frames draws as a renderer
/// that never had one: its groups and pictures drawn again at the
/// target's pixels, which at one and a half of the GUI's would show
/// stretched and blurred at one.
#[test]
fn groups_and_pictures_follow_the_gui_size() {
    let (Ok(mut changed), Ok(mut fresh)) = (Renderer::headless(), Renderer::headless()) else {
        return;
    };
    changed.set_gui_size(Some(GUI));
    let dense = draw(&mut changed, 1.0, (GUI.0 * 3 / 2, GUI.1 * 3 / 2));
    changed.set_gui_size(None);
    let got = changed.render_to_image(GUI.0, GUI.1, &camera()).unwrap();
    let expected = draw(&mut fresh, 1.0, GUI);
    assert_ne!(dense.len(), got.len());
    let (off, first) = apart(&got, &expected, GUI.0);
    assert_eq!(off, 0, "first apart (x, y, got, expected): {first:?}");
}
