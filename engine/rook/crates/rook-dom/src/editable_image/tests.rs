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
fn combine_modes_and_alpha_locks() {
    let white = [1.0, 1.0, 1.0, 1.0];
    let red = [1.0, 0.0, 0.0, 1.0];
    let blue_half = [0.0, 0.0, 1.0, 0.5];
    assert_eq!(combine_pixel(white, red, 2), red);
    assert_eq!(combine_pixel(red, blue_half, 3), [1.0, 0.0, 0.5, 1.5]);
    assert_eq!(
        combine_pixel(white, [0.5, 1.0, 1.0, 1.0], 4),
        [0.5, 1.0, 1.0, 1.0]
    );
    assert_eq!(combine_pixel(red, blue_half, 7), [1.0, 0.0, -0.5, 0.5]);
    let blended = combine_pixel(white, blue_half, 5);
    assert!((blended[0] - 0.5).abs() < 1e-6);
    assert!((blended[3] - 1.0).abs() < 1e-6);
    let over = combine_pixel([0.0, 0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.5], 1);
    assert!((over[0] - 1.0).abs() < 1e-6 && (over[3] - 0.5).abs() < 1e-6);

    let mut image = EditableImage::blank(2, 2).unwrap();
    image
        .write_pixels(Vec2::ZERO, Vec2::new(1.0, 1.0), &[255, 0, 0, 128])
        .unwrap();
    image
        .draw_rectangle(
            Vec2::ZERO,
            Vec2::new(1.0, 1.0),
            Color3::new(0.0, 0.0, 1.0),
            0.0,
            2,
            2,
        )
        .unwrap();
    assert_eq!(pixel(&image, 0, 0), [0, 0, 255, 128]);
    image
        .draw_rectangle(
            Vec2::ZERO,
            Vec2::new(1.0, 1.0),
            Color3::new(0.0, 1.0, 0.0),
            0.0,
            2,
            3,
        )
        .unwrap();
    assert_eq!(pixel(&image, 0, 0), [0, 0, 255, 255]);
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
fn projected_occlusion_and_facing_choose_the_nearest_front_surface() {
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
            assert_eq!(destination.pixel(x, y), [0, 0, 0, 0], "far ({x}, {y})");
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
    assert_eq!(sample_destination.pixels(), sentinel.pixels());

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
fn projected_alpha_combine_locks_and_fade() {
    let mut destination = solid(4, 4, [255, 255, 255, 255]);
    let translucent_red = solid(4, 4, [255, 0, 0, 128]);
    destination
        .draw_image_projected(
            &identity_quad(),
            identity_projector(),
            draw_brush(),
            &translucent_red,
        )
        .unwrap();
    assert_eq!(destination.pixel(0, 0), [255, 127, 127, 255]);
    assert_eq!(destination.pixel(3, 3), [255, 127, 127, 255]);

    let mut destination = solid(4, 4, [255, 255, 255, 255]);
    let mut half = draw_brush();
    half.blend_intensity = 0.5;
    destination
        .draw_image_projected(
            &identity_quad(),
            identity_projector(),
            half,
            &solid(4, 4, [255, 0, 0, 255]),
        )
        .unwrap();
    assert_eq!(destination.pixel(2, 1), [255, 128, 128, 255]);

    let unchanged = solid(4, 4, [10, 20, 30, 255]);
    let mut destination = unchanged.clone();
    let mut zero = draw_brush();
    zero.blend_intensity = 0.0;
    destination
        .draw_image_projected(
            &identity_quad(),
            identity_projector(),
            zero,
            &solid(4, 4, [255, 0, 0, 255]),
        )
        .unwrap();
    assert_eq!(destination.pixels(), unchanged.pixels());

    let mut locked_alpha = EditableImage::blank(4, 4).unwrap();
    locked_alpha
        .write_pixels(Vec2::ZERO, Vec2::new(1.0, 1.0), &[10, 20, 30, 200])
        .unwrap();
    let mut brush = draw_brush();
    brush.color_combine = 2;
    brush.alpha_mode = 2;
    locked_alpha
        .draw_image_projected(
            &identity_quad(),
            identity_projector(),
            brush,
            &solid(4, 4, [0, 0, 255, 255]),
        )
        .unwrap();
    assert_eq!(locked_alpha.pixel(0, 0), [0, 0, 255, 200]);

    let mut locked_color = EditableImage::blank(4, 4).unwrap();
    locked_color
        .write_pixels(Vec2::ZERO, Vec2::new(1.0, 1.0), &[10, 20, 30, 200])
        .unwrap();
    let mut brush = draw_brush();
    brush.color_combine = 2;
    brush.alpha_mode = 3;
    locked_color
        .draw_image_projected(
            &identity_quad(),
            identity_projector(),
            brush,
            &solid(4, 4, [0, 0, 255, 255]),
        )
        .unwrap();
    assert_eq!(locked_color.pixel(0, 0), [10, 20, 30, 255]);

    let tilted = {
        let mut mesh = EditableMesh::new(false);
        add_triangle(
            &mut mesh,
            [
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(0.866_025_4, 0.0, -0.5),
                Vec3::new(0.0, 1.0, 0.0),
            ],
            [
                Vec2::new(0.0, 1.0),
                Vec2::new(1.0, 1.0),
                Vec2::new(0.0, 0.0),
            ],
        );
        mesh
    };
    let tilted_projector = Projector::new(
        Vec3::new(0.5, 0.5, 1.5),
        Vec3::new(0.0, 0.0, -1.0),
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(2.0, 2.0, 4.0),
    )
    .unwrap();
    let mut destination = EditableImage::blank(8, 8).unwrap();
    let mut brush = draw_brush();
    brush.fade_angle_degrees = 0.0;
    destination
        .draw_image_projected(
            &tilted,
            tilted_projector,
            brush,
            &solid(1, 1, [255, 0, 0, 255]),
        )
        .unwrap();
    let alpha = destination.pixel(1, 6)[3];
    assert!((169..=171).contains(&alpha), "faded alpha {alpha}");

    for fade in [45.0, 90.0] {
        let mut destination = EditableImage::blank(8, 8).unwrap();
        let mut brush = draw_brush();
        brush.fade_angle_degrees = fade;
        destination
            .draw_image_projected(
                &tilted,
                tilted_projector,
                brush,
                &solid(1, 1, [255, 0, 0, 255]),
            )
            .unwrap();
        assert_eq!(destination.pixel(1, 6)[3], 255, "fade {fade}");
    }

    let mut destination = solid(4, 4, [255, 255, 255, 255]);
    destination
        .sample_image_projected(
            &identity_quad(),
            &translucent_red,
            identity_projector(),
            sample_brush(),
        )
        .unwrap();
    assert_eq!(destination.pixel(0, 0), [255, 127, 127, 255]);

    let mut destination = EditableImage::blank(8, 8).unwrap();
    let mut brush = sample_brush();
    brush.fade_angle_degrees = 0.0;
    destination
        .sample_image_projected(
            &tilted,
            &solid(1, 1, [255, 0, 0, 255]),
            tilted_projector,
            brush,
        )
        .unwrap();
    let alpha = destination.pixel(3, 4)[3];
    assert!((169..=171).contains(&alpha), "sample faded alpha {alpha}");

    let mut destination = EditableImage::blank(8, 8).unwrap();
    destination
        .sample_image_projected(
            &tilted,
            &solid(1, 1, [255, 0, 0, 255]),
            tilted_projector,
            sample_brush(),
        )
        .unwrap();
    assert_eq!(destination.pixel(3, 4)[3], 255);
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
