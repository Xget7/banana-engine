//! The scene drawn smaller than the target (`Renderer::set_render_scale`)
//! and stretched over it by the tone pass, with the GUI drawn at the
//! target's own size over it.

use rook_types::Paint;

use super::*;

const SIZE: u32 = 64;

fn at(pixels: &[u8], x: u32, y: u32) -> [u8; 3] {
    let i = ((y * SIZE + x) * 4) as usize;
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

/// A red block in front of a white wall, lit by Ambient alone so each is
/// one color, filling the middle of a 64-pixel view.
fn block_on_a_wall() -> (Scene, Camera) {
    let mut wall = part(PartShape::Block, 0.0, [1.0; 3], 0.0);
    wall.position.z = -4.0;
    wall.size = Vec3::new(60.0, 60.0, 1.0);
    let mut block = part(PartShape::Block, 0.0, [1.0, 0.0, 0.0], 0.0);
    block.size = Vec3::new(8.0, 8.0, 1.0);
    let scene = Scene {
        parts: vec![wall, block],
        lighting: Lighting {
            ambient: [1.0; 3],
            outdoor_ambient: [0.0; 3],
            sun_color: [0.0; 3],
            ..Lighting::default()
        },
        ..Scene::default()
    };
    (
        scene,
        Camera::look_at(Vec3::new(0.0, 0.0, 20.0), Vec3::ZERO),
    )
}

fn solid(center: glam::Vec2, size: glam::Vec2, color: [f32; 4]) -> GuiQuad {
    GuiQuad {
        center,
        size,
        rotation: 0.0,
        color,
        clip: GuiQuad::NO_CLIP,
        paint: Paint::Solid,
        shape: None,
        gradient: None,
    }
}

/// The scale stays between a quarter and one, and a frame at one is the
/// frame drawn before any scale was set, after one smaller.
#[test]
fn a_whole_scale_draws_the_frame_unscaled() {
    let Ok(mut r) = Renderer::headless() else {
        return;
    };
    assert_eq!(r.render_scale(), 1.0);
    for (asked, got) in [(2.0, 1.0), (0.1, 0.25), (f32::NAN, 1.0), (0.5, 0.5)] {
        r.set_render_scale(asked);
        assert_eq!(r.render_scale(), got, "{asked}");
    }
    let (scene, camera) = block_on_a_wall();
    r.set_scene(&scene);
    r.set_render_scale(1.0);
    let whole = r.render_to_image(SIZE, SIZE, &camera).unwrap();
    assert_eq!(r.scene_size(), (SIZE, SIZE));
    r.set_render_scale(0.5);
    let half = r.render_to_image(SIZE, SIZE, &camera).unwrap();
    assert_eq!(r.scene_size(), (SIZE / 2, SIZE / 2));
    assert_ne!(half, whole);
    r.set_render_scale(1.0);
    assert_eq!(r.render_to_image(SIZE, SIZE, &camera).unwrap(), whole);
}

/// At half scale the scene is drawn at half the size and stretched: the
/// block and the wall keep their colors away from the block's edges,
/// which blend over more pixels. The GUI over it is drawn at the
/// target's size, its edge as sharp as at a whole scale.
#[test]
fn a_smaller_scene_stretches_under_a_sharp_gui() {
    let (Ok(mut whole), Ok(mut half)) = (Renderer::headless(), Renderer::headless()) else {
        return;
    };
    half.set_render_scale(0.5);
    let (scene, camera) = block_on_a_wall();
    // Blue over the left 10 pixels, its edge on the wall well clear of
    // the block.
    let blue = [0.0, 0.0, 1.0, 1.0];
    let gui = solid(
        glam::Vec2::new(5.0, 32.0),
        glam::Vec2::new(10.0, 64.0),
        blue,
    );
    let screen: Arc<[Arc<[GuiQuad]>]> = Arc::new([Arc::from(vec![gui])]);
    let [sharp, stretched] = [&mut whole, &mut half].map(|r| {
        r.set_scene(&scene);
        r.set_gui(Some(&screen), None);
        r.render_to_image(SIZE, SIZE, &camera).unwrap()
    });
    let (red, white) = (at(&sharp, 32, 32), at(&sharp, 60, 4));
    assert_eq!(
        (at(&stretched, 32, 32), at(&stretched, 60, 4)),
        (red, white)
    );
    for y in [4, 32, 60] {
        assert_eq!(at(&stretched, 9, y), [0, 0, 255], "row {y}");
        assert_eq!(at(&stretched, 10, y), white, "row {y}");
    }
    let blends = |pixels: &[u8]| {
        (10..SIZE)
            .filter(|&x| ![red, white].contains(&at(pixels, x, 32)))
            .count()
    };
    assert!(
        blends(&stretched) > blends(&sharp),
        "{} blended pixels stretched, {} sharp",
        blends(&stretched),
        blends(&sharp)
    );
}

/// Blur's Size is in the target's pixels: the scene drawn at half scale
/// blurs by half as many of its own, so the block's edge spreads over as
/// many of the target's pixels as at a whole scale.
#[test]
fn blur_keeps_its_size_on_the_target() {
    let (Ok(mut whole), Ok(mut half)) = (Renderer::headless(), Renderer::headless()) else {
        return;
    };
    half.set_render_scale(0.5);
    let (mut scene, camera) = block_on_a_wall();
    scene.post.blur = 12.0;
    let [sharp, stretched] = [&mut whole, &mut half].map(|r| {
        r.set_scene(&scene);
        r.render_to_image(SIZE, SIZE, &camera).unwrap()
    });
    // How far the block's right edge spreads: pixels on row 32 between
    // its red and the wall's white, by the green channel.
    let spread = |pixels: &[u8]| {
        (32..SIZE)
            .filter(|&x| (40..=215).contains(&at(pixels, x, 32)[1]))
            .count() as f32
    };
    let (a, b) = (spread(&sharp), spread(&stretched));
    assert!(a >= 4.0, "{a} pixels");
    assert!((b / a - 1.0).abs() < 0.3, "{b} pixels stretched, {a} whole");
}

/// The Highlight mask is drawn at the scene's size and read where each
/// pixel stretches from, so a part's fill still covers it; with four
/// samples as well.
#[test]
fn highlights_fill_at_a_smaller_scale() {
    let Ok(mut r) = Renderer::headless_antialiased(Antialiasing::Msaa4) else {
        return;
    };
    r.set_render_scale(0.5);
    let (mut scene, camera) = block_on_a_wall();
    scene.parts[1].highlight = Some(1);
    scene.highlights = [(
        1,
        Highlight {
            fill: [0.0, 1.0, 0.0, 1.0],
            outline: [0.0, 0.0, 1.0, 1.0],
            on_top: false,
        },
    )]
    .into_iter()
    .collect();
    r.set_scene(&scene);
    let pixels = r.render_to_image(SIZE, SIZE, &camera).unwrap();
    assert_eq!(r.scene_size(), (SIZE / 2, SIZE / 2));
    assert_eq!(at(&pixels, 32, 32), [0, 255, 0]);
    let row: Vec<[u8; 3]> = (0..SIZE).map(|x| at(&pixels, x, 32)).collect();
    assert!(row.iter().any(|c| c[2] > 200 && c[1] < 60), "{row:?}");
}

/// Adapting the scale measures each frame's GPU time from timestamps,
/// without waiting for the GPU: frames well within the budget keep the
/// scene whole, and frames over it draw it smaller, a step a half second.
#[test]
fn the_gpu_frame_time_sets_the_scale() {
    let Ok(mut r) = Renderer::headless() else {
        return;
    };
    if !r
        .device
        .features()
        .contains(wgpu::Features::TIMESTAMP_QUERY)
    {
        return;
    }
    let (scene, camera) = block_on_a_wall();
    r.set_scene(&scene);
    assert_eq!(r.gpu_frame_ms(), None);
    let frames = |r: &mut Renderer, budget: std::time::Duration, count: usize| {
        for _ in 0..count {
            r.adapt_render_scale(budget);
            r.render_to_image(SIZE, SIZE, &camera).unwrap();
        }
    };
    let second = std::time::Duration::from_secs(1);
    frames(&mut r, second, 40);
    let ms = r.gpu_frame_ms().expect("a half second of frames measured");
    assert!(ms > 0.0 && ms < 100.0, "{ms} ms");
    assert_eq!(r.render_scale(), 1.0);
    // A budget no frame fits: a step down a window, to half and no less.
    let none = std::time::Duration::from_nanos(1);
    frames(&mut r, none, 31);
    assert!(r.render_scale() < 1.0, "{}", r.render_scale());
    frames(&mut r, none, 31 * 6);
    assert_eq!(r.render_scale(), 0.5);
    assert_eq!(r.scene_size(), (SIZE / 2, SIZE / 2));
}
