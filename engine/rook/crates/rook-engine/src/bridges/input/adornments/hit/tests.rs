use glam::{Vec2, Vec3};

use super::*;

fn toward(x: f32, y: f32) -> Ray {
    Ray {
        origin: Vec3::new(x, y, 10.0),
        dir: Vec3::NEG_Z,
    }
}

#[test]
fn each_shape_is_hit_only_where_it_is() {
    let tube = |inner, angle| Tube {
        radius: 5.0,
        inner,
        height: 1.0,
        angle,
    };
    let quad = |x, y| {
        let ray = Ray {
            origin: Vec3::new(x, y, -10.0),
            dir: Vec3::Z,
        };
        front_of_quad(ray, Vec2::splat(6.0))
    };
    for (name, met, expected) in [
        (
            "box corner",
            cuboid(toward(2.9, 2.9), Vec3::splat(6.0)),
            true,
        ),
        (
            "past box",
            cuboid(toward(3.1, 0.0), Vec3::splat(6.0)),
            false,
        ),
        ("round corner", ball(toward(4.6, 4.6), 5.0), false),
        ("half toward -x", half_ball(toward(-1.9, 0.0), 2.0), true),
        ("half toward +x", half_ball(toward(0.1, 0.0), 2.0), false),
        ("hole", tube(3.0, 360.0).meets(toward(0.0, 0.0)), false),
        ("wall", tube(3.0, 360.0).meets(toward(4.0, 0.0)), true),
        (
            "inside slice",
            tube(0.0, 90.0).meets(toward(2.5, 2.5)),
            true,
        ),
        (
            "beside slice",
            tube(0.0, 90.0).meets(toward(-2.5, 2.5)),
            false,
        ),
        ("cone", cone(toward(4.0, 0.0), 5.0, 10.0), true),
        ("past cone", cone(toward(4.0, 4.0), 5.0, 10.0), false),
        ("image front", quad(2.9, 2.9), true),
        (
            "image back",
            front_of_quad(toward(0.0, 0.0), Vec2::splat(6.0)),
            false,
        ),
    ] {
        assert_eq!(met, expected, "{name}");
    }
}
