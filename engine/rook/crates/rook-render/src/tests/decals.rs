//! Decals and Textures over a part: where each face puts them, how they
//! stack, tint, fade, and stop drawing when their image is missing or
//! replaced, with synthetic images whose corners are known colors.

use super::*;
use glam::Vec2;
use rook_types::Tiling;

/// Flat lighting: what the image says, with no sun or sky.
fn flat() -> Lighting {
    Lighting {
        ambient: [1.0; 3],
        outdoor_ambient: [0.0; 3],
        sun_color: [0.0; 3],
        ..Lighting::default()
    }
}

/// A `size` × `size` image of one color.
fn solid(rgba: [u8; 4], size: u32) -> Arc<Image> {
    Arc::new(Image {
        width: size,
        height: size,
        format: rook_content::decode::image::ImageFormat::Png,
        encoding: rook_content::decode::image::Encoding::Rgba8,
        mips: rook_content::decode::image::mips(rgba.repeat((size * size) as usize), size, size),
        translucent: rgba[3] < 255,
        gui_size: (size, size),
        stored_values: false,
    })
}

fn block(size: f32) -> PartInstance {
    let mut p = part(PartShape::Block, 0.0, [0.5; 3], 0.0);
    p.size = Vec3::splat(size);
    p
}

/// An image layer over `base`.
fn over(base: PartInstance, image: ImageHash, placement: ImagePlacement, z: i32) -> PartInstance {
    PartInstance {
        layer: Layer::Image {
            image,
            placement,
            z,
            on_transparent: base.transparency > 0.0,
        },
        color: [1.0; 3],
        transparency: 0.0,
        ..base
    }
}

fn at(pixels: &[u8], w: u32, x: u32, y: u32) -> [u8; 3] {
    let i = ((y * w + x) * 4) as usize;
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

fn reddish(c: [u8; 3]) -> bool {
    c[0] > c[1].saturating_add(80) && c[0] > c[2].saturating_add(80)
}

fn whitish(c: [u8; 3]) -> bool {
    c.iter().all(|&v| v > 150)
}

/// Seen from outside each face, the 2 × 2 image (red, green / blue,
/// white) has its top-left red and bottom-right white: each face's image
/// is upright and unmirrored.
#[test]
fn every_face_draws_its_image_upright() {
    let Ok(mut r) = Renderer::headless() else {
        return;
    };
    let hash = ImageHash([31; 32]);
    r.take_images([(hash, image())]);
    let base = block(4.0);
    let (w, h) = (64, 64);
    for face in NormalId::ALL {
        let (right, up) = face.image_axes();
        let normal = face.normal();
        let camera = Camera {
            position: normal * 20.0,
            rotation: Mat3::from_cols(right, up, normal),
            fov_y: 20.0,
            focus: None,
        };
        let scene = Scene {
            parts: vec![base, over(base, hash, ImagePlacement::Face(face), 1)],
            lighting: flat(),
            ..Scene::default()
        };
        r.set_scene(&scene);
        r.finish_uploads();
        let pixels = r.render_to_image(w, h, &camera).unwrap();
        let top_left = at(&pixels, w, 32 - 9, 32 - 9);
        let bottom_right = at(&pixels, w, 32 + 9, 32 + 9);
        assert!(reddish(top_left), "{face:?} top-left {top_left:?}");
        assert!(
            whitish(bottom_right),
            "{face:?} bottom-right {bottom_right:?}"
        );
    }
}

/// A decal draws only on its own face: from the opposite side the part
/// shows, without the image.
#[test]
fn a_decal_draws_on_one_side_only() {
    let Ok(mut r) = Renderer::headless() else {
        return;
    };
    let hash = ImageHash([32; 32]);
    r.take_images([(hash, solid([255, 0, 0, 255], 2))]);
    let base = block(4.0);
    let scene = Scene {
        parts: vec![
            base,
            over(base, hash, ImagePlacement::Face(NormalId::Front), 1),
        ],
        lighting: flat(),
        ..Scene::default()
    };
    r.set_scene(&scene);
    r.finish_uploads();
    let (w, h) = (32, 32);
    let camera = |z: f32| Camera {
        fov_y: 20.0,
        ..Camera::look_at(Vec3::new(0.0, 0.0, z), Vec3::ZERO)
    };
    let seen = r.render_to_image(w, h, &camera(-20.0)).unwrap();
    let behind = r.render_to_image(w, h, &camera(20.0)).unwrap();
    assert!(reddish(at(&seen, w, 16, 16)), "{:?}", at(&seen, w, 16, 16));
    assert!(
        !reddish(at(&behind, w, 16, 16)),
        "{:?}",
        at(&behind, w, 16, 16)
    );
}

/// A higher `ZIndex` draws on top whatever the order of the parts.
#[test]
fn a_higher_z_index_draws_on_top() {
    let Ok(mut r) = Renderer::headless() else {
        return;
    };
    let (red, green) = (ImageHash([33; 32]), ImageHash([34; 32]));
    r.take_images([
        (red, solid([255, 0, 0, 255], 2)),
        (green, solid([0, 255, 0, 255], 2)),
    ]);
    let base = block(4.0);
    let face = ImagePlacement::Face(NormalId::Back);
    for parts in [
        vec![base, over(base, red, face, 1), over(base, green, face, 2)],
        vec![base, over(base, green, face, 2), over(base, red, face, 1)],
    ] {
        r.set_scene(&Scene {
            parts,
            lighting: flat(),
            ..Scene::default()
        });
        r.finish_uploads();
        let camera = Camera::look_at(Vec3::new(0.0, 0.0, 20.0), Vec3::ZERO);
        let pixels = r.render_to_image(32, 32, &camera).unwrap();
        let middle = at(&pixels, 32, 16, 16);
        assert!(
            middle[1] > middle[0].saturating_add(80),
            "green on top: {middle:?}"
        );
    }
}

/// `Color3` tints the image and `Transparency` fades it, and at 1 draws
/// nothing.
#[test]
fn color_tints_and_transparency_fades() {
    let Ok(mut r) = Renderer::headless() else {
        return;
    };
    let hash = ImageHash([35; 32]);
    r.take_images([(hash, solid([255, 255, 255, 255], 2))]);
    let base = block(4.0);
    let face = ImagePlacement::Face(NormalId::Back);
    let camera = Camera::look_at(Vec3::new(0.0, 0.0, 20.0), Vec3::ZERO);
    let draw = |r: &mut Renderer, color: [f32; 3], transparency: f32| {
        let mut layer = over(base, hash, face, 1);
        layer.color = color;
        layer.transparency = transparency;
        r.set_scene(&Scene {
            parts: vec![base, layer],
            lighting: flat(),
            ..Scene::default()
        });
        r.finish_uploads();
        let pixels = r.render_to_image(32, 32, &camera).unwrap();
        at(&pixels, 32, 16, 16)
    };
    let plain = draw(&mut r, [1.0; 3], 0.0);
    assert!(whitish(plain), "{plain:?}");
    let tinted = draw(&mut r, [1.0, 0.0, 0.0], 0.0);
    assert!(reddish(tinted), "{tinted:?}");
    let half = draw(&mut r, [1.0; 3], 0.5);
    assert!(
        half[0] > plain[0] / 2 && half[0] < plain[0],
        "half over {}: {half:?}",
        plain[0]
    );
    let gone = draw(&mut r, [1.0; 3], 1.0);
    r.set_scene(&Scene {
        parts: vec![base],
        lighting: flat(),
        ..Scene::default()
    });
    r.finish_uploads();
    let bare = at(&r.render_to_image(32, 32, &camera).unwrap(), 32, 16, 16);
    assert_eq!(gone, bare);
}

/// A decal on an invisible part still draws, and one whose image is
/// missing draws nothing.
#[test]
fn an_invisible_part_keeps_its_decal_and_a_missing_image_draws_nothing() {
    let Ok(mut r) = Renderer::headless() else {
        return;
    };
    let hash = ImageHash([36; 32]);
    r.take_images([(hash, solid([255, 0, 0, 255], 2))]);
    let mut invisible = block(4.0);
    invisible.transparency = 1.0;
    let camera = Camera::look_at(Vec3::new(0.0, 0.0, 20.0), Vec3::ZERO);
    r.set_scene(&Scene {
        parts: vec![
            invisible,
            over(invisible, hash, ImagePlacement::Face(NormalId::Back), 1),
        ],
        lighting: flat(),
        ..Scene::default()
    });
    r.finish_uploads();
    let shown = at(&r.render_to_image(32, 32, &camera).unwrap(), 32, 16, 16);
    assert!(reddish(shown), "{shown:?}");

    let missing = ImageHash([37; 32]);
    let base = block(4.0);
    r.set_scene(&Scene {
        parts: vec![
            base,
            over(base, missing, ImagePlacement::Face(NormalId::Back), 1),
        ],
        lighting: flat(),
        ..Scene::default()
    });
    r.finish_uploads();
    let bare = {
        r.set_scene(&Scene {
            parts: vec![base],
            lighting: flat(),
            ..Scene::default()
        });
        r.finish_uploads();
        at(&r.render_to_image(32, 32, &camera).unwrap(), 32, 16, 16)
    };
    r.set_scene(&Scene {
        parts: vec![
            base,
            over(base, missing, ImagePlacement::Face(NormalId::Back), 1),
        ],
        lighting: flat(),
        ..Scene::default()
    });
    r.finish_uploads();
    assert_eq!(
        at(&r.render_to_image(32, 32, &camera).unwrap(), 32, 16, 16),
        bare
    );
}

/// A decal whose image changes to one that isn't loaded stops drawing its
/// old image, and draws the new one once it's up.
#[test]
fn a_changed_image_does_not_keep_the_old_one() {
    let Ok(mut r) = Renderer::headless() else {
        return;
    };
    let (old, new) = (ImageHash([38; 32]), ImageHash([39; 32]));
    r.take_images([(old, solid([255, 0, 0, 255], 2))]);
    let base = block(4.0);
    let mut scene = Scene {
        parts: vec![
            base,
            over(base, old, ImagePlacement::Face(NormalId::Back), 1),
        ],
        lighting: flat(),
        ..Scene::default()
    };
    r.set_scene(&scene);
    r.finish_uploads();
    let camera = Camera::look_at(Vec3::new(0.0, 0.0, 20.0), Vec3::ZERO);
    let red = at(&r.render_to_image(32, 32, &camera).unwrap(), 32, 16, 16);
    assert!(reddish(red), "{red:?}");
    scene.parts[1].layer = Layer::Image {
        image: new,
        placement: ImagePlacement::Face(NormalId::Back),
        z: 1,
        on_transparent: false,
    };
    r.update_parts(&scene, &[1]);
    r.finish_uploads();
    let nothing = at(&r.render_to_image(32, 32, &camera).unwrap(), 32, 16, 16);
    assert!(!reddish(nothing), "old image kept: {nothing:?}");
    r.take_images([(new, solid([0, 255, 0, 255], 2))]);
    r.update_parts(&scene, &[1]);
    r.finish_uploads();
    let green = at(&r.render_to_image(32, 32, &camera).unwrap(), 32, 16, 16);
    assert!(green[1] > green[0].saturating_add(80), "{green:?}");
}

/// A Texture repeats its image over the face by `StudsPerTile` and shifts
/// it by its offset, where a Decal stretches it once.
#[test]
fn textures_tile_and_decals_stretch() {
    let Ok(mut r) = Renderer::headless() else {
        return;
    };
    let hash = ImageHash([40; 32]);
    r.take_images([(hash, image())]);
    let base = block(4.0);
    let camera = Camera {
        fov_y: 20.0,
        ..Camera::look_at(Vec3::new(0.0, 0.0, 20.0), Vec3::ZERO)
    };
    // A quarter into the face's top-left, and exactly one two-stud tile
    // further: a repeating image shows the same color at both.
    let (near, far) = (17, 37);
    let sample = |r: &mut Renderer, placement: ImagePlacement| {
        r.set_scene(&Scene {
            parts: vec![base, over(base, hash, placement, 1)],
            lighting: flat(),
            ..Scene::default()
        });
        r.finish_uploads();
        let pixels = r.render_to_image(64, 64, &camera).unwrap();
        (at(&pixels, 64, near, near), at(&pixels, 64, far, far))
    };
    let tiling = |studs: f32, offset: f32| {
        ImagePlacement::Tiled(
            NormalId::Back,
            Tiling {
                studs_per_tile: Vec2::splat(studs),
                offset: Vec2::splat(offset),
            },
        )
    };
    let (a, b) = sample(&mut r, ImagePlacement::Face(NormalId::Back));
    assert!(reddish(a), "stretched near: {a:?}");
    assert!(!reddish(b), "stretched far: {b:?}");
    let (a, b) = sample(&mut r, tiling(2.0, 0.0));
    assert!(reddish(a), "tiled near: {a:?}");
    assert!(reddish(b), "tiled far repeats the near: {b:?}");
    // Half a tile of offset moves the image half a tile along.
    let (a, _) = sample(&mut r, tiling(2.0, 1.0));
    assert!(!reddish(a), "offset: {a:?}");
}
