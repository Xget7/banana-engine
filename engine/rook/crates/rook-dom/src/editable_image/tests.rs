use super::*;

fn pixel(image: &EditableImage, x: i64, y: i64) -> [u8; 4] {
    image.pixel(x, y)
}

fn opaque_count(image: &EditableImage) -> usize {
    image
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[3] != 0)
        .count()
}

#[test]
fn size_bounds_and_buffer_round_trips() {
    assert!(EditableImage::blank(0, 1).is_err());
    assert!(EditableImage::blank(1, 0).is_err());
    assert!(EditableImage::blank(1025, 1).is_err());
    let default = EditableImage::default_blank();
    assert_eq!((default.width(), default.height()), (512, 512));
    assert_eq!(default.pixels().len(), 512 * 512 * 4);

    let mut image = EditableImage::blank(4, 4).unwrap();
    let bytes: Vec<u8> = (0..16).map(|i| i as u8).collect();
    image
        .write_pixels(Vec2::new(1.0, 1.0), Vec2::new(2.0, 2.0), &bytes)
        .unwrap();
    assert_eq!(
        image
            .read_pixels(Vec2::new(1.0, 1.0), Vec2::new(2.0, 2.0))
            .unwrap(),
        bytes
    );
    assert_eq!(pixel(&image, 0, 0), [0, 0, 0, 0]);
    assert!(matches!(
        image.write_pixels(Vec2::ZERO, Vec2::new(1.0, 1.0), &[1, 2, 3]),
        Err(ImageError::BufferLength {
            expected: 4,
            got: 3
        })
    ));
    assert!(matches!(
        image.read_pixels(Vec2::new(3.0, 3.0), Vec2::new(2.0, 1.0)),
        Err(ImageError::OutOfBounds(_))
    ));
    assert!(matches!(
        image.read_pixels(Vec2::new(0.0, 0.0), Vec2::new(-1.0, 1.0)),
        Err(ImageError::InvalidArgument(_))
    ));
    assert!(matches!(
        image.write_pixels(Vec2::new(3.0, 3.0), Vec2::new(2.0, 1.0), &[0; 8]),
        Err(ImageError::OutOfBounds(_))
    ));
}

#[test]
fn rectangle_circle_and_line_draw_expected_pixels() {
    let mut image = EditableImage::blank(8, 8).unwrap();
    image
        .draw_rectangle(
            Vec2::new(1.0, 1.0),
            Vec2::new(2.0, 2.0),
            Color3::new(1.0, 0.0, 0.0),
            0.0,
            2,
            1,
        )
        .unwrap();
    assert_eq!(pixel(&image, 1, 1), [255, 0, 0, 255]);
    assert_eq!(pixel(&image, 2, 2), [255, 0, 0, 255]);
    assert_eq!(pixel(&image, 0, 0), [0, 0, 0, 0]);
    assert_eq!(pixel(&image, 3, 3), [0, 0, 0, 0]);
    image
        .draw_rectangle(
            Vec2::new(1.0, 1.0),
            Vec2::new(1.0, 1.0),
            Color3::new(0.0, 0.0, 1.0),
            0.5,
            2,
            1,
        )
        .unwrap();
    assert_eq!(pixel(&image, 1, 1), [0, 0, 255, 128]);
    assert!(
        image
            .draw_rectangle(
                Vec2::new(8.0, 0.0),
                Vec2::new(1.0, 1.0),
                Color3::new(1.0, 1.0, 1.0),
                0.0,
                2,
                1
            )
            .is_err()
    );
    assert!(
        image
            .draw_rectangle(
                Vec2::ZERO,
                Vec2::new(-1.0, 1.0),
                Color3::new(1.0, 1.0, 1.0),
                0.0,
                2,
                1
            )
            .is_err()
    );

    let mut circle = EditableImage::blank(9, 9).unwrap();
    circle
        .draw_circle(
            Vec2::new(4.0, 4.0),
            2.0,
            Color3::new(0.0, 1.0, 0.0),
            0.0,
            2,
            false,
            1,
        )
        .unwrap();
    assert_eq!(pixel(&circle, 4, 4), [0, 255, 0, 255]);
    assert_eq!(pixel(&circle, 6, 4), [0, 255, 0, 255]);
    assert_eq!(pixel(&circle, 8, 8), [0, 0, 0, 0]);
    let mut soft = EditableImage::blank(9, 9).unwrap();
    soft.draw_circle(
        Vec2::new(4.0, 4.0),
        2.0,
        Color3::new(0.0, 1.0, 0.0),
        0.0,
        2,
        true,
        1,
    )
    .unwrap();
    let edge = pixel(&soft, 6, 4)[3];
    assert!(edge > 0 && edge < 255, "soft edge alpha {edge}");

    let mut lines = EditableImage::blank(8, 8).unwrap();
    lines
        .draw_line(
            Vec2::new(-5.0, 0.0),
            Vec2::new(20.0, 0.0),
            Color3::new(1.0, 0.0, 0.0),
            0.0,
            2,
            false,
            1,
        )
        .unwrap();
    assert_eq!(pixel(&lines, 3, 0), [255, 0, 0, 255]);
    assert_eq!(pixel(&lines, 3, 1), [0, 0, 0, 0]);
    assert!(
        lines
            .draw_circle(
                Vec2::ZERO,
                -1.0,
                Color3::new(1.0, 0.0, 0.0),
                0.0,
                2,
                true,
                1
            )
            .is_err()
    );
}

#[test]
fn image_drawing_clips_transforms_and_clears() {
    let mut src = EditableImage::blank(2, 2).unwrap();
    src.write_pixels(
        Vec2::ZERO,
        Vec2::new(2.0, 2.0),
        &[
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 0,
        ],
    )
    .unwrap();
    let mut dst = EditableImage::blank(6, 6).unwrap();
    dst.draw_image(Vec2::new(1.0, 1.0), &src, 5, 1);
    assert_eq!(pixel(&dst, 1, 1), [255, 0, 0, 255]);
    assert_eq!(pixel(&dst, 2, 2), [0, 0, 0, 0]);
    dst.draw_image(Vec2::new(-1.0, -1.0), &src, 2, 1);
    assert_eq!(pixel(&dst, 0, 0), [255, 255, 255, 0]);
    // A different combine with SourceOver leaves a transparent hole alone.
    let mut hole = EditableImage::blank(2, 2).unwrap();
    hole.write_pixels(
        Vec2::ZERO,
        Vec2::new(2.0, 2.0),
        &[255, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    )
    .unwrap();
    dst.draw_image(Vec2::new(4.0, 4.0), &hole, 2, 1);
    assert_eq!(pixel(&dst, 4, 4), [255, 0, 0, 255]);
    assert_eq!(pixel(&dst, 5, 4), [0, 0, 0, 0]);

    let mut placed = EditableImage::blank(8, 8).unwrap();
    placed
        .draw_image_transformed(
            Vec2::new(3.0, 2.0),
            Vec2::new(1.0, 1.0),
            0.0,
            &src,
            5,
            true,
            Vec2::ZERO,
            1,
        )
        .unwrap();
    assert_eq!(pixel(&placed, 3, 2), [255, 0, 0, 255]);
    assert_eq!(pixel(&placed, 4, 2), [0, 255, 0, 255]);
    assert_eq!(pixel(&placed, 3, 3), [0, 0, 255, 255]);
    assert_eq!(pixel(&placed, 5, 3), [0, 0, 0, 0]);
    let mut rotated = EditableImage::blank(8, 8).unwrap();
    rotated
        .draw_image_transformed(
            Vec2::new(4.0, 0.0),
            Vec2::new(1.0, 1.0),
            90.0,
            &src,
            5,
            true,
            Vec2::ZERO,
            1,
        )
        .unwrap();
    assert_eq!(pixel(&rotated, 3, 0), [255, 0, 0, 255]);
    assert_eq!(pixel(&rotated, 3, 1), [0, 255, 0, 255]);
    assert_eq!(pixel(&rotated, 2, 0), [0, 0, 255, 255]);
    assert_eq!(pixel(&rotated, 4, 0), [0, 0, 0, 0]);
    let mut bilinear = EditableImage::blank(4, 4).unwrap();
    bilinear
        .draw_image_transformed(
            Vec2::new(0.0, 0.0),
            Vec2::new(2.0, 2.0),
            0.0,
            &src,
            2,
            false,
            Vec2::ZERO,
            1,
        )
        .unwrap();
    assert_eq!(pixel(&bilinear, 0, 0), [255, 0, 0, 255]);
    assert_eq!(pixel(&bilinear, 1, 0), [191, 64, 0, 255]);
    assert_eq!(pixel(&bilinear, 3, 3), [255, 255, 255, 0]);
    let mid = pixel(&bilinear, 1, 1);
    assert!(
        mid[0] > 0 && mid[1] > 0 && mid[2] > 0,
        "bilinear blend {mid:?}"
    );
    assert!(
        placed
            .draw_image_transformed(
                Vec2::ZERO,
                Vec2::new(0.0, 1.0),
                0.0,
                &src,
                5,
                true,
                Vec2::ZERO,
                1
            )
            .is_err()
    );
}

#[test]
fn combine_modes_match_studio_bytes() {
    let opaque = ([200, 60, 120, 255], [40, 180, 90, 128]);
    let faint = ([200, 60, 120, 64], [40, 180, 90, 192]);
    let clear_source = ([200, 60, 120, 128], [40, 180, 90, 0]);
    let low_alpha = ([10, 240, 130, 200], [250, 20, 150, 77]);
    for (mode, (canvas, source), expected) in [
        (1, opaque, [119, 120, 104, 255]),
        (1, faint, [52, 170, 92, 207]),
        (2, clear_source, [40, 180, 90, 0]),
        (3, faint, [230, 195, 187, 255]),
        (4, opaque, [32, 43, 43, 128]),
        (4, low_alpha, [10, 19, 77, 61]),
        (5, opaque, [119, 120, 104, 191]),
        (6, opaque, [86, 91, 13, 191]),
        (7, opaque, [180, 0, 75, 127]),
        (7, low_alpha, [0, 234, 85, 123]),
        (8, opaque, [120, 60, 105, 128]),
        (8, clear_source, [200, 60, 120, 128]),
        (9, faint, [200, 150, 120, 192]),
        (10, opaque, [204, 129, 144, 255]),
        (11, opaque, [182, 72, 102, 255]),
        (12, opaque, [185, 73, 111, 255]),
        (13, opaque, [131, 100, 102, 255]),
        (14, opaque, [180, 90, 75, 127]),
        (14, clear_source, [200, 60, 120, 128]),
    ] {
        let mut image = solid(1, 1, canvas);
        image.draw_image(Vec2::ZERO, &solid(1, 1, source), mode, 1);
        assert_eq!(pixel(&image, 0, 0), expected, "mode {mode} on {canvas:?}");
    }
}

#[test]
fn draw_image_transformed_matches_studio_pixel_grid() {
    let mut src = EditableImage::blank(2, 2).unwrap();
    src.write_pixels(
        Vec2::ZERO,
        Vec2::new(2.0, 2.0),
        &[
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
        ],
    )
    .unwrap();

    let mut placed = EditableImage::blank(8, 8).unwrap();
    placed
        .draw_image_transformed(
            Vec2::new(3.0, 2.0),
            Vec2::new(1.0, 1.0),
            0.0,
            &src,
            2,
            true,
            Vec2::ZERO,
            1,
        )
        .unwrap();
    assert_eq!(pixel(&placed, 3, 2), [255, 0, 0, 255]);
    assert_eq!(pixel(&placed, 4, 2), [0, 255, 0, 255]);
    assert_eq!(pixel(&placed, 3, 3), [0, 0, 255, 255]);
    assert_eq!(pixel(&placed, 4, 3), [255, 255, 255, 255]);
    assert_eq!(opaque_count(&placed), 4);
    assert_eq!(pixel(&placed, 2, 2), [0, 0, 0, 0]);
    assert_eq!(pixel(&placed, 5, 2), [0, 0, 0, 0]);
    assert_eq!(pixel(&placed, 3, 4), [0, 0, 0, 0]);

    let mut scaled = EditableImage::blank(8, 8).unwrap();
    scaled
        .draw_image_transformed(
            Vec2::new(1.0, 1.0),
            Vec2::new(2.0, 2.0),
            0.0,
            &src,
            2,
            true,
            Vec2::ZERO,
            1,
        )
        .unwrap();
    assert_eq!(opaque_count(&scaled), 16);
    assert_eq!(pixel(&scaled, 1, 1), [255, 0, 0, 255]);
    assert_eq!(pixel(&scaled, 2, 2), [255, 0, 0, 255]);
    assert_eq!(pixel(&scaled, 3, 1), [0, 255, 0, 255]);
    assert_eq!(pixel(&scaled, 4, 1), [0, 255, 0, 255]);
    assert_eq!(pixel(&scaled, 1, 4), [0, 0, 255, 255]);
    assert_eq!(pixel(&scaled, 4, 4), [255, 255, 255, 255]);
    assert_eq!(pixel(&scaled, 0, 0), [0, 0, 0, 0]);
    assert_eq!(pixel(&scaled, 5, 5), [0, 0, 0, 0]);
    assert_eq!(pixel(&scaled, 6, 1), [0, 0, 0, 0]);
}

#[test]
fn draw_image_transformed_matches_studio_bytes_at_rounding_ties() {
    let mut src = EditableImage::blank(2, 2).unwrap();
    src.write_pixels(
        Vec2::ZERO,
        Vec2::splat(2.0),
        &[
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
        ],
    )
    .unwrap();
    for (position, scale, degrees, pivot, y, studio) in [
        (
            Vec2::ONE,
            Vec2::new(1.5, 2.5),
            0.0,
            Vec2::ZERO,
            2,
            "00000000 e5001aff 80801aff 1aff1aff 00000000 00000000 00000000 00000000",
        ),
        (
            Vec2::ONE,
            Vec2::new(1.5, 2.5),
            0.0,
            Vec2::ZERO,
            4,
            "00000000 1900e6ff 8080e6ff e6ffe6ff 00000000 00000000 00000000 00000000",
        ),
        (
            Vec2::splat(4.0),
            Vec2::splat(2.0),
            45.0,
            Vec2::ONE,
            3,
            "00000000 00000000 2500daff 7f2580ff 808025ff 25da00ff 00000000 00000000",
        ),
        (
            Vec2::splat(4.0),
            Vec2::splat(2.0),
            135.0,
            Vec2::ONE,
            3,
            "00000000 00000000 dadaffff 8080daff 7f2580ff da0025ff 00000000 00000000",
        ),
        (
            Vec2::splat(4.0),
            Vec2::splat(2.0),
            135.0,
            Vec2::ONE,
            4,
            "00000000 00000000 daffdaff 80da80ff 7f8025ff da2500ff 00000000 00000000",
        ),
    ] {
        let mut target = EditableImage::blank(8, 8).unwrap();
        target
            .draw_image_transformed(position, scale, degrees, &src, 2, false, pivot, 1)
            .unwrap();
        let row: Vec<String> = (0..8)
            .map(|x| {
                pixel(&target, x, y)
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect()
            })
            .collect();
        assert_eq!(row.join(" "), studio, "scale {scale} at {degrees} degrees");
    }
}

#[test]
fn draw_image_transformed_clips_and_mirrors_negative_axes() {
    let mut src = EditableImage::blank(2, 2).unwrap();
    src.write_pixels(
        Vec2::ZERO,
        Vec2::new(2.0, 2.0),
        &[
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
        ],
    )
    .unwrap();

    let mut clipped = EditableImage::blank(4, 4).unwrap();
    clipped
        .draw_image_transformed(
            Vec2::new(-1.0, 1.0),
            Vec2::new(2.0, 2.0),
            0.0,
            &src,
            2,
            true,
            Vec2::ZERO,
            1,
        )
        .unwrap();
    assert_eq!(opaque_count(&clipped), 9);
    assert_eq!(pixel(&clipped, 0, 0), [0, 0, 0, 0]);
    assert_eq!(pixel(&clipped, 0, 1), [255, 0, 0, 255]);
    assert_eq!(pixel(&clipped, 0, 2), [255, 0, 0, 255]);
    assert_eq!(pixel(&clipped, 0, 3), [0, 0, 255, 255]);
    assert_eq!(pixel(&clipped, 2, 1), [0, 255, 0, 255]);
    assert_eq!(pixel(&clipped, 2, 3), [255, 255, 255, 255]);
    assert_eq!(pixel(&clipped, 3, 1), [0, 0, 0, 0]);
    assert_eq!(pixel(&clipped, 3, 3), [0, 0, 0, 0]);

    let mut stretched = EditableImage::blank(6, 4).unwrap();
    stretched
        .draw_image_transformed(
            Vec2::new(1.0, 1.0),
            Vec2::new(2.0, 1.0),
            0.0,
            &src,
            2,
            true,
            Vec2::ZERO,
            1,
        )
        .unwrap();
    assert_eq!(opaque_count(&stretched), 8);
    assert_eq!(pixel(&stretched, 1, 1), [255, 0, 0, 255]);
    assert_eq!(pixel(&stretched, 2, 1), [255, 0, 0, 255]);
    assert_eq!(pixel(&stretched, 3, 1), [0, 255, 0, 255]);
    assert_eq!(pixel(&stretched, 4, 1), [0, 255, 0, 255]);
    assert_eq!(pixel(&stretched, 1, 2), [0, 0, 255, 255]);
    assert_eq!(pixel(&stretched, 4, 2), [255, 255, 255, 255]);
    assert_eq!(pixel(&stretched, 5, 1), [0, 0, 0, 0]);

    let mut mirrored = EditableImage::blank(8, 8).unwrap();
    mirrored
        .draw_image_transformed(
            Vec2::new(5.0, 5.0),
            Vec2::new(-2.0, -2.0),
            0.0,
            &src,
            2,
            true,
            Vec2::ZERO,
            1,
        )
        .unwrap();
    assert_eq!(opaque_count(&mirrored), 16);
    assert_eq!(pixel(&mirrored, 1, 1), [255, 255, 255, 255]);
    assert_eq!(pixel(&mirrored, 2, 2), [255, 255, 255, 255]);
    assert_eq!(pixel(&mirrored, 1, 4), [0, 255, 0, 255]);
    assert_eq!(pixel(&mirrored, 4, 1), [0, 0, 255, 255]);
    assert_eq!(pixel(&mirrored, 3, 3), [255, 0, 0, 255]);
    assert_eq!(pixel(&mirrored, 4, 4), [255, 0, 0, 255]);
    assert_eq!(pixel(&mirrored, 0, 0), [0, 0, 0, 0]);
    assert_eq!(pixel(&mirrored, 5, 5), [0, 0, 0, 0]);

    let mut flipped = EditableImage::blank(8, 8).unwrap();
    flipped
        .draw_image_transformed(
            Vec2::new(4.0, 1.0),
            Vec2::new(-1.0, 1.0),
            0.0,
            &src,
            2,
            true,
            Vec2::ZERO,
            1,
        )
        .unwrap();
    assert_eq!(opaque_count(&flipped), 4);
    assert_eq!(pixel(&flipped, 3, 1), [255, 0, 0, 255]);
    assert_eq!(pixel(&flipped, 2, 1), [0, 255, 0, 255]);
    assert_eq!(pixel(&flipped, 3, 2), [0, 0, 255, 255]);
    assert_eq!(pixel(&flipped, 2, 2), [255, 255, 255, 255]);
    assert_eq!(pixel(&flipped, 4, 1), [0, 0, 0, 0]);

    let mut negative_rotation = EditableImage::blank(8, 8).unwrap();
    negative_rotation
        .draw_image_transformed(
            Vec2::new(2.0, 2.0),
            Vec2::new(1.0, 1.0),
            -90.0,
            &src,
            2,
            true,
            Vec2::ZERO,
            1,
        )
        .unwrap();
    let mut full_rotation = EditableImage::blank(8, 8).unwrap();
    full_rotation
        .draw_image_transformed(
            Vec2::new(2.0, 2.0),
            Vec2::new(1.0, 1.0),
            270.0,
            &src,
            2,
            true,
            Vec2::ZERO,
            1,
        )
        .unwrap();
    assert_eq!(opaque_count(&negative_rotation), 4);
    assert_eq!(negative_rotation, full_rotation);
}

#[test]
fn dom_owns_images_isolated_and_drops_them() {
    let mut dom = crate::Dom::new();
    let id = dom.create_by_name("EditableImage").unwrap();
    assert_eq!(dom.editable_image(id).unwrap().width(), 512);
    *dom.editable_image_mut(id).unwrap() = EditableImage::blank(2, 2).unwrap();
    let copy = dom.clone_instance(id).unwrap();
    dom.editable_image_mut(copy)
        .unwrap()
        .draw_rectangle(
            Vec2::ZERO,
            Vec2::new(1.0, 1.0),
            Color3::new(1.0, 0.0, 0.0),
            0.0,
            2,
            1,
        )
        .unwrap();
    assert_eq!(pixel(dom.editable_image(id).unwrap(), 0, 0), [0, 0, 0, 0]);
    assert_eq!(
        pixel(dom.editable_image(copy).unwrap(), 0, 0),
        [255, 0, 0, 255]
    );
    dom.destroy(id).unwrap();
    dom.announce_collectable(|_| false);
    dom.free_collected(|_| false);
    assert!(!dom.editable_images.contains_key(&id));
    assert!(dom.editable_images.contains_key(&copy));
    dom.remove_editable_image(copy);
    assert!(!dom.editable_images.contains_key(&copy));
}

#[test]
fn a_destroyed_image_keeps_one_pixel_charged_after_it_is_freed() {
    let mut dom = crate::Dom::new();
    let images = [(2, 2), (64, 32)].map(|(width, height)| {
        let id = dom.create_by_name("EditableImage").unwrap();
        *dom.editable_image_mut(id).unwrap() = EditableImage::blank(width, height).unwrap();
        id
    });
    let mesh = dom.create_by_name("EditableMesh").unwrap();
    assert_eq!(dom.editable_image_bytes(), (4 + 2048) * 4);
    for id in images.into_iter().chain([mesh]) {
        dom.destroy(id).unwrap();
    }
    dom.remove_editable_image(images[0]);
    assert_eq!(dom.editable_image_bytes(), 2 * 4);
    let held = |id| id == images[0];
    dom.announce_collectable(held);
    assert_eq!(dom.editable_image_bytes(), 2 * 4);
    dom.free_collected(held);
    assert_eq!(dom.editable_image_bytes(), 2 * 4);
    dom.announce_collectable(|_| false);
    dom.free_collected(|_| false);
    assert!(dom.editable_images.is_empty());
    assert_eq!(dom.editable_image_bytes(), 2 * 4);
}

use glam::Vec3;

use crate::EditableMesh;

fn pattern4() -> EditableImage {
    let mut bytes = Vec::new();
    for y in 0..4u8 {
        for x in 0..4u8 {
            bytes.extend_from_slice(&[20 + x * 60, 30 + y * 60, 40 + (x * 4 + y) * 10, 255]);
        }
    }
    let mut image = EditableImage::blank(4, 4).unwrap();
    image
        .write_pixels(Vec2::ZERO, Vec2::new(4.0, 4.0), &bytes)
        .unwrap();
    image
}

fn solid(width: u32, height: u32, rgba: [u8; 4]) -> EditableImage {
    let mut image = EditableImage::blank(width, height).unwrap();
    let mut bytes = Vec::with_capacity((width * height * 4) as usize);
    for _ in 0..width * height {
        bytes.extend_from_slice(&rgba);
    }
    image
        .write_pixels(Vec2::ZERO, Vec2::new(width as f32, height as f32), &bytes)
        .unwrap();
    image
}

fn add_quad(mesh: &mut EditableMesh, positions: [Vec3; 4], uvs: [Vec2; 4]) -> i64 {
    let vertices: Vec<i64> = positions
        .iter()
        .map(|&position| mesh.add_vertex(position).unwrap())
        .collect();
    let face = mesh.add_face(&vertices).unwrap();
    let uv_ids: Vec<i64> = uvs.iter().map(|&uv| mesh.add_uv(uv).unwrap()).collect();
    mesh.set_face_uvs(face, &uv_ids).unwrap();
    face
}

fn add_triangle(mesh: &mut EditableMesh, positions: [Vec3; 3], uvs: [Vec2; 3]) -> i64 {
    let vertices: Vec<i64> = positions
        .iter()
        .map(|&position| mesh.add_vertex(position).unwrap())
        .collect();
    let face = mesh
        .add_triangle(vertices[0], vertices[1], vertices[2])
        .unwrap();
    let uv_ids: Vec<i64> = uvs.iter().map(|&uv| mesh.add_uv(uv).unwrap()).collect();
    mesh.set_face_uvs(face, &uv_ids).unwrap();
    face
}

fn identity_quad() -> EditableMesh {
    let mut mesh = EditableMesh::new(false);
    add_quad(
        &mut mesh,
        [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(1.0, 1.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        ],
        [
            Vec2::new(0.0, 1.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(0.0, 0.0),
        ],
    );
    mesh
}

fn identity_projector() -> Projector {
    Projector::new(
        Vec3::new(0.5, 0.5, 0.5),
        Vec3::new(0.0, 0.0, -1.0),
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(1.0, 1.0, 1.0),
    )
    .unwrap()
}

fn draw_brush() -> DrawProjectionBrush {
    DrawProjectionBrush {
        color_combine: 5,
        alpha_mode: 1,
        fade_angle_degrees: 90.0,
        blend_intensity: 1.0,
    }
}

fn sample_brush() -> SampleProjectionBrush {
    SampleProjectionBrush {
        color_combine: 5,
        alpha_mode: 1,
        fade_angle_degrees: 180.0,
    }
}

fn transformed_pair() -> (EditableMesh, Projector, EditableMesh) {
    let rotate = |p: Vec3| Vec3::new(-p.y * 2.5 + 10.0, p.x * 2.5 - 3.0, p.z * 2.5 + 7.0);
    let mut original = EditableMesh::new(false);
    let positions = [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(1.0, 1.0, 0.0),
        Vec3::new(0.0, 1.0, 0.0),
    ];
    let uvs = [
        Vec2::new(0.0, 1.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(0.0, 0.0),
    ];
    add_quad(&mut original, positions, uvs);
    let mut transformed = EditableMesh::new(false);
    add_quad(&mut transformed, positions.map(rotate), uvs);
    let projector = Projector::new(
        Vec3::new(8.75, -1.75, 8.25),
        Vec3::new(0.0, 0.0, -5.0),
        Vec3::new(-3.0, 0.0, 0.0),
        Vec3::new(2.5, 2.5, 2.5),
    )
    .unwrap();
    (original, projector, transformed)
}

#[test]
fn projection_depth_is_centred_on_the_position() {
    let red = solid(2, 2, [255, 0, 0, 255]);
    let white = solid(4, 4, [255, 255, 255, 255]);
    let blank = EditableImage::blank(4, 4).unwrap();
    for z in [
        -1.0, -0.5, -0.25, 0.0, 0.25, 0.5, 0.75, 0.99, 1.0, 1.01, 2.0,
    ] {
        for depth in [1.0_f32, 4.0] {
            for direction in [-1.0, 1.0] {
                let projector = Projector::new(
                    Vec3::new(0.5, 0.5, z),
                    Vec3::new(0.0, 0.0, direction),
                    Vec3::Y,
                    Vec3::new(1.0, 1.0, depth),
                )
                .unwrap();
                let painted = direction < 0.0 && z > -depth / 2.0 && z <= depth / 2.0;
                let mut drawn = white.clone();
                drawn
                    .draw_image_projected(&identity_quad(), projector, draw_brush(), &red)
                    .unwrap();
                let mut sampled = blank.clone();
                sampled
                    .sample_image_projected(&identity_quad(), &red, projector, sample_brush())
                    .unwrap();
                let case = format!("z {z} depth {depth} direction {direction}");
                let drew = if painted { &red } else { &white };
                assert_eq!(drawn.pixel(0, 0), drew.pixel(0, 0), "draw {case}");
                let took = if painted { &red } else { &blank };
                assert_eq!(sampled.pixel(0, 0), took.pixel(0, 0), "sample {case}");
            }
        }
    }
}

#[test]
fn a_drawn_surface_is_cut_at_the_near_limit_only() {
    let mut mesh = EditableMesh::new(false);
    let positions = [
        Vec3::new(-0.5, -0.5, 0.5),
        Vec3::new(0.5, -0.5, -0.5),
        Vec3::new(0.5, 0.5, -0.5),
        Vec3::new(-0.5, 0.5, 0.5),
    ];
    let uvs = [
        Vec2::new(0.0, 1.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(0.0, 0.0),
    ];
    add_quad(&mut mesh, positions, uvs);
    let projector =
        Projector::new(Vec3::ZERO, Vec3::NEG_Z, Vec3::Y, Vec3::new(4.0, 4.0, 0.5)).unwrap();
    let mut drawn = EditableImage::blank(64, 64).unwrap();
    drawn
        .draw_image_projected(
            &mesh,
            projector,
            draw_brush(),
            &solid(2, 2, [255, 0, 0, 255]),
        )
        .unwrap();
    let painted = (0..64 * 64)
        .filter(|i| drawn.pixel(i % 64, i / 64)[3] > 0)
        .count();
    assert_eq!(painted, 3072);
}

#[test]
fn a_drawn_triangle_takes_the_texel_centres_inside_it_or_on_its_edge() {
    let red = solid(1, 1, [255, 0, 0, 255]);
    for (past, alpha) in [(-0.001_f32, 255), (0.0, 255), (0.00003, 0), (0.001, 0)] {
        let left = (4.5 + past) / 8.0;
        let uvs = [
            Vec2::new(left, 1.0),
            Vec2::new(1.0, 0.5),
            Vec2::new(left, 0.0),
        ];
        let mut mesh = EditableMesh::new(false);
        let positions = uvs.map(|uv| Vec3::new(uv.x, 1.0 - uv.y, 0.0));
        add_triangle(&mut mesh, positions, uvs);
        let mut canvas = EditableImage::blank(8, 8).unwrap();
        canvas
            .draw_image_projected(&mesh, identity_projector(), draw_brush(), &red)
            .unwrap();
        assert_eq!(canvas.pixel(4, 3)[3], alpha, "edge {past} past the centre");
    }
}

#[test]
fn projected_draw_maps_decal_through_mesh_uv() {
    let decal = pattern4();
    let projected = pattern4();
    let mut destination = EditableImage::blank(4, 4).unwrap();
    destination
        .draw_image_projected(
            &identity_quad(),
            identity_projector(),
            draw_brush(),
            &projected,
        )
        .unwrap();
    for y in 0..4 {
        for x in 0..4 {
            assert_eq!(
                destination.pixel(x, y),
                decal.pixel(x, y),
                "pixel ({x}, {y})"
            );
        }
    }

    let (original, projector, transformed) = transformed_pair();
    let mut from_original = EditableImage::blank(4, 4).unwrap();
    from_original
        .draw_image_projected(&original, identity_projector(), draw_brush(), &decal)
        .unwrap();
    let mut from_transformed = EditableImage::blank(4, 4).unwrap();
    from_transformed
        .draw_image_projected(&transformed, projector, draw_brush(), &decal)
        .unwrap();
    assert_eq!(from_original.pixels(), from_transformed.pixels());
    assert_eq!(from_transformed.pixels(), decal.pixels());

    let projector = Projector::new(
        Vec3::new(0.5, 0.5, 1.0),
        Vec3::NEG_Z,
        Vec3::Y,
        Vec3::new(1.0, 1.0, 4.0),
    )
    .unwrap();
    let black = solid(1, 1, [0, 0, 0, 255]);
    for (tilt, fade, grey) in [(20.0_f32, 0.0, 15), (50.0, 30.0, 65), (50.0, 60.0, 0)] {
        let (sin, cos) = tilt.to_radians().sin_cos();
        let corner = |x: f32, y: f32| Vec3::new(0.5 + (x - 0.5) * cos, y, -(x - 0.5) * sin);
        let mut tilted = EditableMesh::new(false);
        add_quad(
            &mut tilted,
            [
                corner(0.0, 0.0),
                corner(1.0, 0.0),
                corner(1.0, 1.0),
                corner(0.0, 1.0),
            ],
            [
                Vec2::new(0.0, 1.0),
                Vec2::new(1.0, 1.0),
                Vec2::new(1.0, 0.0),
                Vec2::new(0.0, 0.0),
            ],
        );
        let mut brush = draw_brush();
        brush.color_combine = 2;
        brush.fade_angle_degrees = fade;
        let mut canvas = solid(4, 4, [255, 255, 255, 255]);
        canvas
            .draw_image_projected(&tilted, projector, brush, &black)
            .unwrap();
        assert_eq!(
            canvas.pixel(1, 1),
            [grey, grey, grey, 255],
            "tilt {tilt} fade {fade}"
        );
    }
}

#[test]
fn projected_sample_inverts_projection_and_handles_transforms() {
    let source = pattern4();
    let mut destination = EditableImage::blank(4, 4).unwrap();
    destination
        .sample_image_projected(
            &identity_quad(),
            &source,
            identity_projector(),
            sample_brush(),
        )
        .unwrap();
    assert_eq!(destination.pixels(), source.pixels());

    let (original, projector, transformed) = transformed_pair();
    let mut from_original = EditableImage::blank(4, 4).unwrap();
    from_original
        .sample_image_projected(&original, &source, identity_projector(), sample_brush())
        .unwrap();
    let mut from_transformed = EditableImage::blank(4, 4).unwrap();
    from_transformed
        .sample_image_projected(&transformed, &source, projector, sample_brush())
        .unwrap();
    assert_eq!(from_original.pixels(), source.pixels());
    assert_eq!(from_original.pixels(), from_transformed.pixels());
}

#[test]
fn projected_draw_fades_by_vertex_normals_and_paints_later_faces_over() {
    let red = solid(1, 1, [255, 0, 0, 255]);
    let mut brush = draw_brush();
    brush.color_combine = 2;
    brush.fade_angle_degrees = 80.0;
    let half = 80.0_f32.to_radians().cos() / 2.0;
    for (z, alpha) in [(1.0_f32, 255), (half, 127), (0.0, 0), (-1.0, 0)] {
        let mut mesh = identity_quad();
        for face in mesh.face_ids().collect::<Vec<_>>() {
            for id in mesh.get_face_normals(face).unwrap() {
                let normal = Vec3::new((1.0 - z * z).sqrt(), 0.0, z);
                mesh.set_normal(id, normal).unwrap();
            }
        }
        let mut canvas = EditableImage::blank(4, 4).unwrap();
        canvas
            .draw_image_projected(&mesh, identity_projector(), brush, &red)
            .unwrap();
        assert_eq!(canvas.pixel(0, 0)[3], alpha, "normal z {z}");
    }

    let whole = [
        Vec2::new(0.0, 1.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(0.0, 0.0),
    ];
    let mut mesh = EditableMesh::new(false);
    for (left, right) in [(0.0, 0.5), (0.5, 1.0)] {
        let corners = [
            Vec3::new(left, 0.0, 0.0),
            Vec3::new(right, 0.0, 0.0),
            Vec3::new(right, 1.0, 0.0),
            Vec3::new(left, 1.0, 0.0),
        ];
        add_quad(&mut mesh, corners, whole);
    }
    let mut decal = EditableImage::blank(2, 1).unwrap();
    decal
        .write_pixels(
            Vec2::ZERO,
            Vec2::new(2.0, 1.0),
            &[255, 0, 0, 255, 0, 0, 255, 255],
        )
        .unwrap();
    let mut canvas = EditableImage::blank(4, 4).unwrap();
    canvas
        .draw_image_projected(&mesh, identity_projector(), brush, &decal)
        .unwrap();
    assert_eq!(canvas.pixel(0, 0), [0, 0, 255, 255]);
}

#[test]
fn projected_facing_and_nearest_sample_surface() {
    let red = solid(1, 1, [255, 0, 0, 255]);
    let left_uvs = [
        Vec2::new(0.0, 1.0),
        Vec2::new(0.5, 1.0),
        Vec2::new(0.5, 0.0),
        Vec2::new(0.0, 0.0),
    ];
    let right_uvs = [
        Vec2::new(0.5, 1.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(0.5, 0.0),
    ];
    let plane = |z: f32| {
        [
            Vec3::new(0.0, 0.0, z),
            Vec3::new(1.0, 0.0, z),
            Vec3::new(1.0, 1.0, z),
            Vec3::new(0.0, 1.0, z),
        ]
    };
    let reversed = |z: f32| {
        [
            Vec3::new(0.0, 1.0, z),
            Vec3::new(1.0, 1.0, z),
            Vec3::new(1.0, 0.0, z),
            Vec3::new(0.0, 0.0, z),
        ]
    };

    let mut occluded_mesh = EditableMesh::new(false);
    add_quad(&mut occluded_mesh, plane(0.5), left_uvs);
    add_quad(&mut occluded_mesh, plane(0.0), right_uvs);
    let mut destination = EditableImage::blank(4, 4).unwrap();
    destination
        .draw_image_projected(&occluded_mesh, identity_projector(), draw_brush(), &red)
        .unwrap();
    for y in 0..4 {
        for x in 0..2 {
            assert_eq!(destination.pixel(x, y), [255, 0, 0, 255], "near ({x}, {y})");
        }
        for x in 2..4 {
            assert_eq!(destination.pixel(x, y), [255, 0, 0, 255], "far ({x}, {y})");
        }
    }

    let mut backfacing_mesh = EditableMesh::new(false);
    add_quad(&mut backfacing_mesh, reversed(0.5), left_uvs);
    add_quad(&mut backfacing_mesh, plane(0.0), right_uvs);
    let mut destination = EditableImage::blank(4, 4).unwrap();
    destination
        .draw_image_projected(&backfacing_mesh, identity_projector(), draw_brush(), &red)
        .unwrap();
    for y in 0..4 {
        for x in 0..2 {
            assert_eq!(destination.pixel(x, y), [0, 0, 0, 0], "backface ({x}, {y})");
        }
        for x in 2..4 {
            assert_eq!(destination.pixel(x, y), [255, 0, 0, 255], "far ({x}, {y})");
        }
    }

    let mut source = EditableImage::blank(2, 2).unwrap();
    source
        .write_pixels(
            Vec2::ZERO,
            Vec2::new(2.0, 2.0),
            &[
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
            ],
        )
        .unwrap();
    let red_uvs = [Vec2::new(0.25, 0.25); 4];
    let blue_uvs = [Vec2::new(0.25, 0.75); 4];

    let mut sample_occluded = EditableMesh::new(false);
    add_quad(&mut sample_occluded, plane(0.5), red_uvs);
    add_quad(&mut sample_occluded, plane(0.0), blue_uvs);
    let mut destination = EditableImage::blank(4, 4).unwrap();
    destination
        .sample_image_projected(
            &sample_occluded,
            &source,
            identity_projector(),
            sample_brush(),
        )
        .unwrap();
    for y in 0..4 {
        for x in 0..4 {
            assert_eq!(
                destination.pixel(x, y),
                [255, 0, 0, 255],
                "sample near ({x}, {y})"
            );
        }
    }

    let mut sample_backfacing = EditableMesh::new(false);
    add_quad(&mut sample_backfacing, reversed(0.5), red_uvs);
    add_quad(&mut sample_backfacing, plane(0.0), blue_uvs);
    let mut destination = EditableImage::blank(4, 4).unwrap();
    destination
        .sample_image_projected(
            &sample_backfacing,
            &source,
            identity_projector(),
            sample_brush(),
        )
        .unwrap();
    for y in 0..4 {
        for x in 0..4 {
            assert_eq!(
                destination.pixel(x, y),
                [0, 0, 255, 255],
                "sample far ({x}, {y})"
            );
        }
    }

    let mut only_backface = EditableMesh::new(false);
    add_quad(&mut only_backface, reversed(0.5), red_uvs);
    let sentinel = solid(4, 4, [0, 255, 0, 255]);
    let mut destination = sentinel.clone();
    destination
        .sample_image_projected(
            &only_backface,
            &source,
            identity_projector(),
            sample_brush(),
        )
        .unwrap();
    assert_eq!(destination.pixels(), sentinel.pixels());
}

#[test]
fn projected_bounds_uv_and_degenerate_triangles_are_clipped() {
    let red = solid(1, 1, [255, 0, 0, 255]);

    let mut wide = EditableMesh::new(false);
    add_quad(
        &mut wide,
        [
            Vec3::new(-0.5, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(1.0, 1.0, 0.0),
            Vec3::new(-0.5, 1.0, 0.0),
        ],
        [
            Vec2::new(0.0, 1.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(0.0, 0.0),
        ],
    );
    let mut destination = EditableImage::blank(4, 4).unwrap();
    destination
        .draw_image_projected(&wide, identity_projector(), draw_brush(), &red)
        .unwrap();
    for y in 0..4 {
        assert_eq!(destination.pixel(0, y), [0, 0, 0, 0]);
        for x in 1..4 {
            assert_eq!(destination.pixel(x, y), [255, 0, 0, 255]);
        }
    }

    let mut partial_uv = EditableMesh::new(false);
    add_quad(
        &mut partial_uv,
        [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(1.0, 1.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        ],
        [
            Vec2::new(0.0, 1.0),
            Vec2::new(0.5, 1.0),
            Vec2::new(0.5, 0.0),
            Vec2::new(0.0, 0.0),
        ],
    );
    let mut destination = EditableImage::blank(4, 4).unwrap();
    destination
        .draw_image_projected(&partial_uv, identity_projector(), draw_brush(), &red)
        .unwrap();
    for y in 0..4 {
        for x in 0..2 {
            assert_eq!(destination.pixel(x, y), [255, 0, 0, 255]);
        }
        for x in 2..4 {
            assert_eq!(destination.pixel(x, y), [0, 0, 0, 0]);
        }
    }

    let sentinel = solid(4, 4, [0, 255, 0, 255]);
    let red_square = solid(4, 4, [255, 0, 0, 255]);
    let mut outside_uv = EditableMesh::new(false);
    add_quad(
        &mut outside_uv,
        [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(1.0, 1.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        ],
        [Vec2::new(1.25, 0.5); 4],
    );
    let mut sample_destination = sentinel.clone();
    sample_destination
        .sample_image_projected(&outside_uv, &red, identity_projector(), sample_brush())
        .unwrap();
    assert_eq!(sample_destination.pixels(), red_square.pixels());

    let mut shifted = EditableMesh::new(false);
    add_quad(
        &mut shifted,
        [
            Vec3::new(10.0, 0.0, 0.0),
            Vec3::new(11.0, 0.0, 0.0),
            Vec3::new(11.0, 1.0, 0.0),
            Vec3::new(10.0, 1.0, 0.0),
        ],
        [Vec2::new(0.5, 0.5); 4],
    );
    let mut sample_destination = sentinel.clone();
    sample_destination
        .sample_image_projected(&shifted, &red, identity_projector(), sample_brush())
        .unwrap();
    assert_eq!(sample_destination.pixels(), sentinel.pixels());

    let mut deep = EditableMesh::new(false);
    add_quad(
        &mut deep,
        [
            Vec3::new(0.0, 0.0, -2.0),
            Vec3::new(1.0, 0.0, -2.0),
            Vec3::new(1.0, 1.0, -2.0),
            Vec3::new(0.0, 1.0, -2.0),
        ],
        [Vec2::new(0.5, 0.5); 4],
    );
    let mut sample_destination = sentinel.clone();
    sample_destination
        .sample_image_projected(&deep, &red, identity_projector(), sample_brush())
        .unwrap();
    assert_eq!(sample_destination.pixels(), sentinel.pixels());

    let mut degenerate = EditableMesh::new(false);
    add_triangle(
        &mut degenerate,
        [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(2.0, 0.0, 0.0),
        ],
        [Vec2::new(0.5, 0.5); 3],
    );
    add_triangle(
        &mut degenerate,
        [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
        ],
        [Vec2::new(0.5, 0.5); 3],
    );
    add_triangle(
        &mut degenerate,
        [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        ],
        [Vec2::new(0.25, 0.25); 3],
    );
    add_triangle(
        &mut degenerate,
        [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(f32::NAN, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        ],
        [Vec2::new(0.25, 0.25); 3],
    );
    let mut draw_destination = sentinel.clone();
    draw_destination
        .draw_image_projected(&degenerate, identity_projector(), draw_brush(), &red)
        .unwrap();
    assert_eq!(draw_destination.pixels(), sentinel.pixels());

    let mut planar_degenerate = EditableMesh::new(false);
    add_triangle(
        &mut planar_degenerate,
        [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(2.0, 0.0, 0.0),
        ],
        [Vec2::new(0.5, 0.5); 3],
    );
    add_triangle(
        &mut planar_degenerate,
        [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
        ],
        [Vec2::new(0.5, 0.5); 3],
    );
    let mut sample_destination = sentinel.clone();
    sample_destination
        .sample_image_projected(
            &planar_degenerate,
            &red,
            identity_projector(),
            sample_brush(),
        )
        .unwrap();
    assert_eq!(sample_destination.pixels(), sentinel.pixels());

    let empty = EditableMesh::new(false);
    let mut draw_destination = sentinel.clone();
    draw_destination
        .draw_image_projected(&empty, identity_projector(), draw_brush(), &red)
        .unwrap();
    assert_eq!(draw_destination.pixels(), sentinel.pixels());
}

#[test]
fn projected_draw_clears_what_a_flat_triangle_covers() {
    let spread = [
        Vec2::new(0.0, 0.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(0.0, 1.0),
    ];
    let line = [
        Vec2::new(0.0, 0.0),
        Vec2::new(0.5, 0.5),
        Vec2::new(1.0, 1.0),
    ];
    let dot = [Vec2::new(0.5, 0.5); 3];
    let corner = [Vec3::ZERO, Vec3::X, Vec3::Y];
    let collinear = [
        Vec3::ZERO,
        Vec3::new(0.5, 0.5, 0.0),
        Vec3::new(1.0, 1.0, 0.0),
    ];
    type Cleared = fn(i64, i64) -> bool;
    let cases: [(&str, [Vec3; 3], [Vec2; 3], Cleared); 3] = [
        ("collinear points", collinear, spread, |x, y| x + y <= 7),
        ("flat uv", corner, line, |x, y| x == y),
        ("one uv", corner, dot, |x, y| x == 4 && y == 4),
    ];
    let white = [255, 255, 255, 255];
    for (name, positions, uvs, cleared) in cases {
        let mut mesh = EditableMesh::new(false);
        add_triangle(&mut mesh, positions, uvs);
        let mut brush = draw_brush();
        brush.color_combine = 2;
        let mut canvas = solid(8, 8, white);
        canvas
            .draw_image_projected(&mesh, identity_projector(), brush, &solid(1, 1, white))
            .unwrap();
        for y in 0..8 {
            for x in 0..8 {
                let expected = if cleared(x, y) { [0; 4] } else { white };
                assert_eq!(canvas.pixel(x, y), expected, "{name} at ({x}, {y})");
            }
        }
    }
}

#[test]
fn projected_validation_rejects_bad_inputs_without_changes() {
    assert!(Projector::new(Vec3::ZERO, Vec3::ZERO, Vec3::Y, Vec3::ONE).is_err());
    assert!(Projector::new(Vec3::ZERO, Vec3::NEG_Z, Vec3::Z, Vec3::ONE).is_err());
    assert!(Projector::new(Vec3::ZERO, Vec3::NEG_Z, Vec3::Y, Vec3::new(1.0, 0.0, 1.0)).is_err());
    assert!(
        Projector::new(
            Vec3::new(f32::NAN, 0.0, 0.0),
            Vec3::NEG_Z,
            Vec3::Y,
            Vec3::ONE
        )
        .is_err()
    );

    let sentinel = solid(4, 4, [0, 255, 0, 255]);
    let mesh = identity_quad();
    let projector = identity_projector();
    let decal = solid(4, 4, [255, 0, 0, 255]);

    let mut bad_brush = draw_brush();
    bad_brush.fade_angle_degrees = 181.0;
    let mut destination = sentinel.clone();
    assert!(
        destination
            .draw_image_projected(&mesh, projector, bad_brush, &decal)
            .is_err()
    );
    assert_eq!(destination.pixels(), sentinel.pixels());

    let mut bad_brush = draw_brush();
    bad_brush.blend_intensity = 1.5;
    let mut destination = sentinel.clone();
    assert!(
        destination
            .draw_image_projected(&mesh, projector, bad_brush, &decal)
            .is_err()
    );
    assert_eq!(destination.pixels(), sentinel.pixels());

    let mut bad_brush = sample_brush();
    bad_brush.fade_angle_degrees = f32::NAN;
    let mut destination = sentinel.clone();
    assert!(
        destination
            .sample_image_projected(&mesh, &decal, projector, bad_brush)
            .is_err()
    );
    assert_eq!(destination.pixels(), sentinel.pixels());
}
