//! The scene drawn with four samples a pixel: edges blend, what's inside
//! them is drawn as with one, and everything that reads the main pass's
//! targets (Highlights, the depth effects, ViewportFrames) still draws.

use rook_types::{GuiViewport, Paint};

use super::*;

const SIZE: u32 = 64;

/// Lit by Ambient alone, so a face is one color wherever it is.
fn flat() -> Lighting {
    Lighting {
        ambient: [1.0; 3],
        outdoor_ambient: [0.0; 3],
        sun_color: [0.0; 3],
        ..Lighting::default()
    }
}

/// Both renderers, or `None` without a GPU.
fn renderers() -> Option<(Renderer, Renderer)> {
    let one = Renderer::headless().ok()?;
    let four = Renderer::headless_antialiased(Antialiasing::Msaa4).ok()?;
    assert_eq!(one.antialiasing(), Antialiasing::Off);
    Some((one, four))
}

fn at(pixels: &[u8], x: u32, y: u32) -> [u8; 3] {
    let i = ((y * SIZE + x) * 4) as usize;
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

fn render(r: &mut Renderer, scene: &Scene, camera: &Camera) -> Vec<u8> {
    r.set_scene(scene);
    r.render_to_image(SIZE, SIZE, camera).unwrap()
}

/// A red block turned a little in front of a white wall: with one sample
/// each pixel is the block's or the wall's, with four the pixels its
/// slanted edges cross are blends of the two, and the rest are as before.
#[test]
fn four_samples_blend_a_slanted_edge() {
    let Some((mut one, mut four)) = renderers() else {
        return;
    };
    assert_eq!(four.antialiasing(), Antialiasing::Msaa4);
    let mut wall = part(PartShape::Block, 0.0, [1.0; 3], 0.0);
    wall.position.z = -4.0;
    wall.size = Vec3::new(60.0, 60.0, 1.0);
    let mut block = part(PartShape::Block, 0.0, [1.0, 0.0, 0.0], 0.0);
    block.rotation = Mat3::from_rotation_z(0.3);
    block.size = Vec3::new(6.0, 6.0, 1.0);
    let scene = Scene {
        parts: vec![wall, block],
        lighting: flat(),
        ..Scene::default()
    };
    let camera = Camera::look_at(Vec3::new(0.0, 0.0, 20.0), Vec3::ZERO);
    let (sharp, smooth) = (
        render(&mut one, &scene, &camera),
        render(&mut four, &scene, &camera),
    );
    let (red, white) = (at(&sharp, 32, 32), at(&sharp, 2, 2));
    assert_ne!(red, white);
    let pixels = || (0..SIZE).flat_map(|y| (0..SIZE).map(move |x| (x, y)));
    assert!(
        pixels().all(|(x, y)| [red, white].contains(&at(&sharp, x, y))),
        "one sample draws only the block's and the wall's colors"
    );
    assert_eq!((at(&smooth, 32, 32), at(&smooth, 2, 2)), (red, white));
    let blends = pixels()
        .map(|(x, y)| at(&smooth, x, y))
        .filter(|c| ![red, white].contains(c))
        .inspect(|c| {
            for i in 0..3 {
                let (lo, hi) = (red[i].min(white[i]), red[i].max(white[i]));
                assert!(
                    (lo..=hi).contains(&c[i]),
                    "{c:?} between {red:?} and {white:?}"
                );
            }
        })
        .count();
    // The block's edges cross some 70 pixels of the 64 × 64.
    assert!(blends > 40, "{blends} blended pixels");
}

/// A Highlight keeps its fill and its outline with four samples: the fill
/// wherever its part shows (the Highlight pass ties the main pass's depth
/// sample for sample), the outline around it, and with `on_top` through a
/// wall.
#[test]
fn highlights_fill_and_outline_with_four_samples() {
    let Ok(mut r) = Renderer::headless_antialiased(Antialiasing::Msaa4) else {
        return;
    };
    let highlight = |on_top| Highlight {
        fill: [0.0, 1.0, 0.0, 1.0],
        outline: [0.0, 0.0, 1.0, 1.0],
        on_top,
    };
    let lit = PartInstance {
        highlight: Some(1),
        ..part(PartShape::Block, 0.0, [1.0, 0.0, 0.0], 0.0)
    };
    let mut wall = part(PartShape::Block, 0.0, [0.5; 3], 0.0);
    wall.position.z = 4.0;
    wall.size = Vec3::new(20.0, 20.0, 1.0);
    let camera = Camera {
        fov_y: 20.0,
        ..Camera::look_at(Vec3::new(0.0, 0.0, 20.0), Vec3::ZERO)
    };
    let outlined = |pixels: &[u8]| {
        let row: Vec<[u8; 3]> = (0..SIZE).map(|x| at(pixels, x, 32)).collect();
        let blue = |c: &&[u8; 3]| c[2] > 200 && c[0] < 40 && c[1] < 40;
        let (left, right) = row.split_at(SIZE as usize / 2);
        (
            left.iter().filter(blue).count(),
            right.iter().filter(blue).count(),
        )
    };

    // In plain sight, not on top: the fill ties the part's own depth.
    let mut scene = Scene {
        parts: vec![lit],
        highlights: [(1, highlight(false))].into_iter().collect(),
        ..Scene::default()
    };
    let pixels = render(&mut r, &scene, &camera);
    assert_eq!(at(&pixels, 32, 32), [0, 255, 0]);
    let (left, right) = outlined(&pixels);
    assert!(left >= 1 && right >= 1, "outline {left} + {right}");

    // Behind the wall: drawn through it on top, hidden otherwise.
    scene.parts.push(wall);
    scene.highlights.insert(1, highlight(true));
    let pixels = render(&mut r, &scene, &camera);
    assert_eq!(at(&pixels, 32, 32), [0, 255, 0]);
    let (left, right) = outlined(&pixels);
    assert!(left >= 1 && right >= 1, "outline {left} + {right}");
    scene.highlights.insert(1, highlight(false));
    r.update_highlights(&scene);
    let pixels = r.render_to_image(SIZE, SIZE, &camera).unwrap();
    assert_eq!(outlined(&pixels), (0, 0));
    scene.highlights.clear();
    r.update_highlights(&scene);
    let plain = r.render_to_image(SIZE, SIZE, &camera).unwrap();
    assert_eq!(at(&pixels, 32, 32), at(&plain, 32, 32));
}

/// DepthOfField and the SunRays read the main pass's depth, one sample
/// standing for each pixel: with four samples they draw what they draw
/// with one, but at the edges.
#[test]
fn depth_effects_draw_with_four_samples() {
    let Some((mut one, mut four)) = renderers() else {
        return;
    };
    let scene = Scene {
        parts: vec![
            part(PartShape::Block, -3.0, [1.0, 0.0, 0.0], 0.0),
            part(PartShape::Ball, 3.0, [0.0, 1.0, 0.0], 0.0),
        ],
        post: PostEffects {
            sun_rays: Some(SunRays {
                intensity: 0.25,
                spread: 1.0,
                color: [1.0; 3],
            }),
            depth_of_field: Some(DepthOfField {
                far_intensity: 1.0,
                near_intensity: 1.0,
                focus_distance: 12.0,
                in_focus_radius: 2.0,
            }),
            ..PostEffects::default()
        },
        ..Scene::default()
    };
    let camera = Camera::look_at(Vec3::new(0.0, 2.0, 12.0), Vec3::ZERO);
    for r in [&mut one, &mut four] {
        r.set_quality(GraphicsQuality::Level(21));
    }
    let (sharp, smooth) = (
        render(&mut one, &scene, &camera),
        render(&mut four, &scene, &camera),
    );
    let off: u64 = sharp
        .iter()
        .zip(&smooth)
        .map(|(&a, &b)| u64::from(a.abs_diff(b)))
        .sum();
    let mean = off as f64 / sharp.len() as f64;
    assert!(mean < 4.0, "{mean} apart on average");
}

/// A ViewportFrame's picture is drawn with the scene's samples too, and
/// shows its world as with one.
#[test]
fn viewport_frames_draw_with_four_samples() {
    let Some((mut one, mut four)) = renderers() else {
        return;
    };
    let mut ball = part(PartShape::Ball, 0.0, [0.0, 0.0, 1.0], 0.0);
    ball.space = Space::Viewport(1);
    let scene = Scene {
        parts: vec![ball],
        viewports: [(
            1,
            Viewport {
                camera: Some(Camera::look_at(Vec3::new(0.0, 0.0, 6.0), Vec3::ZERO)),
                ambient: [1.0; 3],
                light_color: [0.0; 3],
                towards_light: Vec3::Y,
                background: [1.0, 1.0, 1.0, 1.0],
            },
        )]
        .into_iter()
        .collect(),
        ..Scene::default()
    };
    let frame = GuiQuad {
        center: glam::Vec2::splat(SIZE as f32 / 2.0),
        size: glam::Vec2::splat(SIZE as f32),
        rotation: 0.0,
        color: [1.0; 4],
        clip: GuiQuad::NO_CLIP,
        paint: Paint::Viewport(GuiViewport {
            key: 1,
            size: [SIZE; 2],
        }),
        shape: None,
        gradient: None,
    };
    let screen: Arc<[Arc<[GuiQuad]>]> = Arc::new([Arc::from(vec![frame])]);
    let camera = Camera::look_at(Vec3::new(0.0, 0.0, 20.0), Vec3::ZERO);
    let mut pictures = [&mut one, &mut four].map(|r| {
        r.set_scene(&scene);
        r.set_gui(Some(&screen), None);
        r.render_to_image(SIZE, SIZE, &camera).unwrap()
    });
    let [sharp, smooth] = &mut pictures;
    let (ball, background) = (at(sharp, 32, 32), at(sharp, 1, 1));
    assert!(
        ball[2] > ball[0] && background == [255; 3],
        "{ball:?} on {background:?}"
    );
    assert_eq!((at(smooth, 32, 32), at(smooth, 1, 1)), (ball, background));
}
