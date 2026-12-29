//! Unions and MeshParts collide, are queried and weigh as the geometry saved
//! in them, not their box.

use super::*;

use std::sync::Arc;

use rook_content::decode::mesh::union::physics;
use rook_types::Hull;

use crate::query::Filter;
use crate::{MeshHulls, mesh_hulls};
use glam::Mat3;

const O: Vec3 = Vec3::new(0.0, 1000.0, 0.0);

/// A box's corners and faces, as a hull.
fn cuboid(min: Vec3, max: Vec3) -> Hull {
    let positions = (0..8)
        .map(|i| {
            let pick = |bit, lo: f32, hi: f32| if i & bit == 0 { lo } else { hi };
            [
                pick(4, min.x, max.x),
                pick(2, min.y, max.y),
                pick(1, min.z, max.z),
            ]
        })
        .collect();
    let indices = vec![
        0, 1, 3, 0, 3, 2, 4, 6, 7, 4, 7, 5, 0, 4, 5, 0, 5, 1, 2, 3, 7, 2, 7, 6, 0, 2, 6, 0, 6, 4,
        1, 5, 7, 1, 7, 3,
    ];
    Hull { positions, indices }
}

/// Two 2-stud blocks with a 2-stud gap between them along X: a 6 × 2 × 2
/// shape.
fn gap() -> Value {
    Value::BinaryString(
        physics::encode(&[
            cuboid(Vec3::new(-3.0, -1.0, -1.0), Vec3::new(-1.0, 1.0, 1.0)),
            cuboid(Vec3::new(1.0, -1.0, -1.0), Vec3::new(3.0, 1.0, 1.0)),
        ])
        .into(),
    )
}

fn saved(dom: &mut Dom, id: InstanceId, blob: Value) {
    set(dom, id, "PhysicalConfigData", blob);
}

fn shaped(dom: &mut Dom, class: &str, at: Vec3, anchored: bool) -> InstanceId {
    let id = part_of(dom, class, O + at, Vec3::new(6.0, 2.0, 2.0), anchored);
    set(dom, id, "InitialSize", v3(6.0, 2.0, 2.0));
    id
}

fn union(dom: &mut Dom, at: Vec3, anchored: bool) -> InstanceId {
    shaped(dom, "UnionOperation", at, anchored)
}

/// What a ray down -Z at `x` hits first.
fn ray_at(physics: &mut Physics, dom: &mut Dom, x: f32) -> Option<f32> {
    let filter = Filter::legacy_ray(Vec::new(), false);
    physics
        .raycast(
            dom,
            O + Vec3::new(x, 0.0, 5.0),
            Vec3::new(0.0, 0.0, -20.0),
            &filter,
        )
        .map(|h| (h.distance * 1000.0).round() / 1000.0)
}

#[test]
fn rays_pass_through_saved_gaps() {
    for class in ["UnionOperation", "MeshPart"] {
        let mut dom = Dom::new();
        let u = shaped(&mut dom, class, Vec3::ZERO, true);
        let mut physics = Physics::new();
        // Its box without geometry.
        assert_eq!(ray_at(&mut physics, &mut dom, 0.0), Some(4.0));
        saved(&mut dom, u, gap());
        assert_eq!(ray_at(&mut physics, &mut dom, 0.0), None, "{class}");
        assert_eq!(ray_at(&mut physics, &mut dom, 2.0), Some(4.0));
        // A block collides as its box.
        saved(
            &mut dom,
            u,
            Value::BinaryString(b"CSGPHS\0\0\0\0BLOCK".to_vec().into()),
        );
        assert_eq!(ray_at(&mut physics, &mut dom, 0.0), Some(4.0));
    }
}

#[test]
fn older_files_save_it_in_physics_data() {
    let mut dom = Dom::new();
    let u = shaped(&mut dom, "MeshPart", Vec3::ZERO, true);
    set(&mut dom, u, "PhysicsData", gap());
    let mut physics = Physics::new();
    assert_eq!(ray_at(&mut physics, &mut dom, 0.0), None);
}

#[test]
fn saved_geometry_scales_with_size() {
    let mut dom = Dom::new();
    let u = union(&mut dom, Vec3::ZERO, true);
    let mut physics = Physics::new();
    saved(&mut dom, u, gap());
    set(&mut dom, u, "Size", v3(12.0, 2.0, 4.0));
    // The gap is now x in (-2, 2), and the faces 2 studs from the center.
    assert_eq!(ray_at(&mut physics, &mut dom, 1.5), None);
    assert_eq!(ray_at(&mut physics, &mut dom, 3.0), Some(3.0));
}

/// Saved without `InitialSize`, hulls stretch from their own bounds to
/// `Size`, and the part weighs as its box (Studio 0.746).
#[test]
fn no_initial_size_stretches_from_the_hulls_bounds() {
    let mut dom = Dom::new();
    let u = part_of(&mut dom, "MeshPart", O, Vec3::new(12.0, 2.0, 2.0), true);
    saved(&mut dom, u, gap());
    let mut physics = Physics::new();
    assert_eq!(ray_at(&mut physics, &mut dom, 1.5), None);
    assert_eq!(ray_at(&mut physics, &mut dom, 3.0), Some(4.0));
    assert!((physics.part_mass(&dom, u) - 12.0 * 2.0 * 2.0 * 0.7).abs() < 1e-3);
}

/// Numbers from Studio: `GetMass` and `AssemblyCenterOfMass` follow the
/// saved mass, and the part turns on it.
#[test]
fn saved_mass_weighs_and_turns_the_part() {
    let mut dom = Dom::new();
    let u = shaped(&mut dom, "MeshPart", Vec3::ZERO, false);
    set(&mut dom, u, "Size", v3(12.0, 2.0, 2.0));
    let mut blob = b"CSGPHS\x06\0\0\0".to_vec();
    for f in [1.5_f32, -0.25, 0.5, 0.0, 3.0, 0.0, 0.0, 5.0, 0.0, 7.0] {
        blob.extend_from_slice(&f.to_le_bytes());
    }
    let Value::BinaryString(hulls) = gap() else {
        unreachable!()
    };
    blob.extend_from_slice(&AsRef::<[u8]>::as_ref(&hulls)[10..]);
    saved(&mut dom, u, Value::BinaryString(blob.into()));
    let mut physics = Physics::new();
    physics.sync(&mut dom);
    // Twice as long, so 3 at Plastic's 0.7.
    assert!((physics.part_mass(&dom, u) - 2.1).abs() < 1e-5);
    let asm = Assembly::of(&dom, u).unwrap();
    assert!((asm.mass(&dom, &physics) - 2.1).abs() < 1e-5);
    let center = asm.center_of_mass(&dom, &physics) - O;
    assert!(
        (center - Vec3::new(-0.5, 0.5, 0.0)).length() < 1e-4,
        "{center}"
    );
    let body = physics.body_of(u).unwrap();
    let props = physics.world.bodies[body].mass_properties().local_mprops;
    assert!((props.local_com - Vec3::new(-0.5, 0.5, 0.0)).length() < 1e-4);
    let inertia = props.principal_inertia();
    let (mut i, want) = (inertia.to_array(), [6.0 * 0.7, 37.0 * 0.7, 41.0 * 0.7]);
    i.sort_by(f32::total_cmp);
    for (a, b) in i.iter().zip(want) {
        assert!((a - b).abs() < 1e-3, "{inertia}");
    }
}

/// Versions without saved mass weigh what their hulls hold.
#[test]
fn hulls_weigh_their_volume() {
    let mut dom = Dom::new();
    let u = shaped(&mut dom, "MeshPart", Vec3::ZERO, true);
    saved(&mut dom, u, gap());
    let physics = Physics::new();
    assert!((physics.part_mass(&dom, u) - 16.0 * 0.7).abs() < 1e-4);
}

#[test]
fn parts_fall_through_a_unions_gaps() {
    let mut dom = Dom::new();
    let flat = union(&mut dom, Vec3::ZERO, true);
    let boxed = union(&mut dom, Vec3::new(20.0, 0.0, 0.0), true);
    let mut physics = Physics::new();
    saved(&mut dom, flat, gap());
    let through = part(&mut dom, O + Vec3::new(0.0, 3.0, 0.0), Vec3::ONE, false);
    let on = part(&mut dom, O + Vec3::new(20.0, 3.0, 0.0), Vec3::ONE, false);
    run(&mut physics, &mut dom, 1.0);
    assert!(
        position(&dom, through).y < O.y - 5.0,
        "{:?}",
        position(&dom, through)
    );
    assert!((position(&dom, on).y - (O.y + 1.5)).abs() < 0.05);
    let _ = boxed;
}

fn prism(sides: u32, radius: f32, at: Vec3) -> Hull {
    let positions = (0..sides)
        .flat_map(|i| {
            let (sin, cos) = (std::f32::consts::TAU * i as f32 / sides as f32).sin_cos();
            [-1.0, 1.0].map(|y| (at + Vec3::new(radius * cos, y, radius * sin)).to_array())
        })
        .collect();
    let mut indices = Vec::new();
    for i in 1..sides - 1 {
        indices.extend([1, 2 * i + 3, 2 * i + 1, 0, 2 * i, 2 * i + 2]);
    }
    for i in 0..sides {
        let j = (i + 1) % sides;
        indices.extend([2 * i, 2 * i + 1, 2 * j + 1, 2 * i, 2 * j + 1, 2 * j]);
    }
    Hull { positions, indices }
}

fn hulled(dom: &mut Dom, at: Vec3, size: Vec3, hulls: &[Hull], anchored: bool) -> InstanceId {
    let id = part_of(dom, "MeshPart", O + at, size, anchored);
    set(dom, id, "InitialSize", v3(size.x, size.y, size.z));
    saved(dom, id, Value::BinaryString(physics::encode(hulls).into()));
    id
}

#[test]
fn parts_rest_anywhere_on_a_face_with_many_corners() {
    let lid = |sides| vec![prism(sides, 6.0, Vec3::ZERO)];
    let pair = vec![
        prism(16, 3.0, Vec3::X * -3.0),
        prism(16, 3.0, Vec3::X * 3.0),
    ];
    let spots = [
        (0.0, 0.0),
        (-3.0, 0.0),
        (3.0, 1.0),
        (0.0, -3.0),
        (0.0, 3.0),
        (3.5, -2.5),
        (-2.5, 3.0),
    ];
    let spread = [(-3.0, 0.0), (3.0, 0.0), (-3.0, 1.5), (3.0, -1.5)];
    let cases = [
        ("6 sides", lid(6), Vec3::new(12.0, 2.0, 12.0), &spots[..]),
        ("8 sides", lid(8), Vec3::new(12.0, 2.0, 12.0), &spots[..]),
        ("16 sides", lid(16), Vec3::new(12.0, 2.0, 12.0), &spots[..]),
        ("32 sides", lid(32), Vec3::new(12.0, 2.0, 12.0), &spots[..]),
        ("5 sides", lid(5), Vec3::new(12.0, 2.0, 12.0), &spots[..3]),
        ("two hulls", pair, Vec3::new(12.0, 2.0, 6.0), &spread[..]),
    ];
    for (name, hulls, size, spots) in cases {
        let mut dom = Dom::new();
        hulled(&mut dom, Vec3::ZERO, size, &hulls, true);
        let boxes: Vec<_> = spots
            .iter()
            .map(|&(x, z)| part(&mut dom, O + Vec3::new(x, 2.0, z), Vec3::ONE, false))
            .collect();
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 3.0);
        for (id, spot) in boxes.into_iter().zip(spots) {
            let height = position(&dom, id).y - O.y;
            assert!((height - 1.5).abs() < 0.05, "{name} at {spot:?}: {height}");
        }
    }
}

#[test]
fn parts_placed_exactly_on_a_face_with_many_corners_stay_there() {
    for class in ["Part", "WedgePart"] {
        let mut dom = Dom::new();
        let mut placed = Vec::new();
        for i in 0..441 {
            let (row, column) = ((i / 21) as f32, (i % 21) as f32);
            let lid = Vec3::new(16.0 * row, 0.0, 16.0 * column);
            let sides = [prism(8, 6.0, Vec3::ZERO)];
            hulled(&mut dom, lid, Vec3::new(12.0, 2.0, 12.0), &sides, true);
            let at = O + lid + Vec3::new(0.3 * row - 3.0, 1.5, 0.3 * column - 3.0);
            placed.push((part_of(&mut dom, class, at, Vec3::ONE, false), at));
        }
        run(&mut Physics::new(), &mut dom, 0.6);
        let fell = |&&(id, at): &&(InstanceId, Vec3)| position(&dom, id).distance(at) > 0.1;
        assert_eq!(placed.iter().filter(fell).count(), 0, "{class}");
    }
}

#[test]
fn a_cylinder_rests_anywhere_on_a_face_with_many_corners() {
    let spots = [(0.0, 0.0), (-3.0, 0.0), (3.0, 1.0), (0.0, -3.0), (0.0, 3.0)];
    for (stance, rotation) in [
        ("lying", Mat3::IDENTITY),
        (
            "upright",
            Mat3::from_rotation_z(std::f32::consts::FRAC_PI_2),
        ),
    ] {
        let mut dom = Dom::new();
        hulled(
            &mut dom,
            Vec3::ZERO,
            Vec3::new(12.0, 2.0, 12.0),
            &[prism(16, 6.0, Vec3::ZERO)],
            true,
        );
        let cylinders = spots.map(|(x, z)| {
            let at = O + Vec3::new(x, 2.0, z);
            let id = part(&mut dom, at, Vec3::ONE, false);
            set(&mut dom, id, "Shape", Value::Enum(2));
            let turned = CFrame {
                position: at,
                rotation,
            };
            set(&mut dom, id, "CFrame", Value::CFrame(turned));
            id
        });
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 3.0);
        for (id, spot) in cylinders.into_iter().zip(spots) {
            let height = position(&dom, id).y - O.y;
            assert!(
                (height - 1.5).abs() < 0.05,
                "{stance} at {spot:?}: {height}"
            );
        }
    }
}

#[test]
fn a_part_with_many_corners_rests_on_another() {
    let round = |sides| [prism(sides, 1.0, Vec3::ZERO)];
    for (under, over) in [(16, 6), (16, 16), (4, 8)] {
        let mut dom = Dom::new();
        hulled(
            &mut dom,
            Vec3::ZERO,
            Vec3::new(12.0, 2.0, 12.0),
            &[prism(under, 6.0, Vec3::ZERO)],
            true,
        );
        let tops = [(0.0, 0.0), (-2.5, 0.0), (1.0, 2.5)].map(|(x, z)| {
            let at = Vec3::new(x, 2.5, z);
            hulled(&mut dom, at, Vec3::splat(2.0), &round(over), false)
        });
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 3.0);
        for id in tops {
            let height = position(&dom, id).y - O.y;
            assert!((height - 2.0).abs() < 0.05, "{over} on {under}: {height}");
        }
    }
}

#[test]
fn a_part_slides_across_a_face_with_many_corners_without_sinking_or_hopping() {
    for (sides, speed) in [(8, 16.0), (8, 60.0), (16, 16.0), (16, 60.0), (32, 60.0)] {
        let mut dom = Dom::new();
        hulled(
            &mut dom,
            Vec3::ZERO,
            Vec3::new(40.0, 2.0, 40.0),
            &[prism(sides, 20.0, Vec3::ZERO)],
            true,
        );
        let boxes = [0.0, 2.0, -4.0, 7.0]
            .map(|z| part(&mut dom, O + Vec3::new(-15.0, 1.5, z), Vec3::ONE, false));
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 0.5);
        for id in boxes {
            set(&mut dom, id, "AssemblyLinearVelocity", v3(speed, 0.0, 0.0));
        }
        for _ in 0..90 {
            run(&mut physics, &mut dom, 1.0 / 60.0);
            for id in boxes {
                let height = position(&dom, id).y - O.y;
                assert!(
                    (1.45..2.2).contains(&height),
                    "{sides} sides at {speed}: {height}"
                );
            }
        }
    }
}

/// A moving part that doesn't collide keeps its box (for speed).
#[test]
fn moving_non_colliding_parts_keep_their_box() {
    let mut dom = Dom::new();
    let u = union(&mut dom, Vec3::ZERO, false);
    set(&mut dom, u, "CanCollide", Value::Bool(false));
    let mut physics = Physics::new();
    saved(&mut dom, u, gap());
    assert_eq!(ray_at(&mut physics, &mut dom, 0.0), Some(4.0));
}

/// The shape a simulation's collider for `part` holds.
fn shape_of(physics: &mut Physics, dom: &mut Dom, part: InstanceId) -> SharedShape {
    ray_at(physics, dom, 0.0);
    let (&collider, _) = (physics.colliders.iter())
        .find(|(_, p)| **p == part)
        .expect("the part has a collider");
    physics.world.colliders[collider].shared_shape().clone()
}

/// A session's server and its clients each simulate their own copy of one
/// place. They share what its saved geometry was worked into, and it goes
/// with the last of them.
#[test]
fn simulations_of_one_place_share_its_saved_shapes() {
    // Geometry no other test has, so no other test shares these shapes.
    let blob = || {
        Value::BinaryString(
            physics::encode(&[
                cuboid(Vec3::new(-3.0, -1.0, -1.0), Vec3::new(-0.5, 1.0, 1.0)),
                cuboid(Vec3::new(0.5, -1.0, -1.0), Vec3::new(3.0, 1.0, 1.0)),
            ])
            .into(),
        )
    };
    let place = |size: Vec3| {
        let mut dom = Dom::new();
        let u = union(&mut dom, Vec3::ZERO, true);
        saved(&mut dom, u, blob());
        set(&mut dom, u, "Size", v3(size.x, size.y, size.z));
        (dom, u, Physics::new())
    };
    let size = Vec3::new(6.0, 2.0, 2.0);
    let (mut server_dom, server_part, mut server) = place(size);
    let (mut client_dom, client_part, mut client) = place(size);
    let (mut other_dom, other_part, mut other) = place(size * 2.0);
    let on_server = shape_of(&mut server, &mut server_dom, server_part);
    let on_client = shape_of(&mut client, &mut client_dom, client_part);
    let resized = shape_of(&mut other, &mut other_dom, other_part);
    assert!(Arc::ptr_eq(&on_server.0, &on_client.0));
    assert!(!Arc::ptr_eq(&on_server.0, &resized.0));
    // The copy's rays see the gap the shared shape has.
    assert_eq!(ray_at(&mut client, &mut client_dom, 0.0), None);
    assert_eq!(ray_at(&mut client, &mut client_dom, 2.0), Some(4.0));

    let shape = Arc::downgrade(&on_server.0);
    drop((on_server, on_client, server, client));
    assert!(shape.upgrade().is_none(), "nothing else kept the shape");
    // A simulation started after the others closed works it out again.
    let (mut later_dom, later_part, mut later) = place(size);
    shape_of(&mut later, &mut later_dom, later_part);
    assert_eq!(ray_at(&mut later, &mut later_dom, 0.0), None);
}

#[test]
fn a_union_created_into_a_part_is_parted_like_a_part() {
    let mut dom = Dom::new();
    super::aligners::weightless(&mut dom);
    let wall = part_of(&mut dom, "Part", O, Vec3::splat(2.0), true);
    let free = union(&mut dom, Vec3::new(3.0, 0.0, 0.0), false);
    saved(&mut dom, free, gap());
    let mut physics = Physics::new();
    super::run(&mut physics, &mut dom, 1.0);
    let now = position(&dom, free).x - position(&dom, wall).x;
    let speed = super::movers::velocity(&dom, free).length();
    assert!((now - 3.95).abs() < 0.01, "{now}");
    assert!(speed < 0.01, "{speed}");
}

fn cup() -> Vec<[Vec3; 3]> {
    let mut points = vec![Vec3::Y];
    for (radius, y) in [(6.0, 1.0), (6.0, -1.0), (4.0, -1.0), (4.0, 0.0)] {
        points.extend((0..16).map(|i| {
            let (sin, cos) = (std::f64::consts::TAU * f64::from(i) / 16.0).sin_cos();
            let written = |v: f64| ((v * 1e6).round() / 1e6) as f32;
            Vec3::new(written(radius * cos), y, written(radius * sin))
        }));
    }
    points.push(Vec3::ZERO);
    let next = |i: usize| (i + 1) % 16;
    let mut faces: Vec<[usize; 3]> = (0..16).map(|i| [0, 1 + next(i), 1 + i]).collect();
    for ring in 0..3 {
        for i in 0..16 {
            let (a, b) = (1 + ring * 16 + i, 1 + ring * 16 + next(i));
            faces.push([a, b, b + 16]);
            faces.push([a, b + 16, a + 16]);
        }
    }
    faces.extend((0..16).map(|i| [49 + i, 49 + next(i), 65]));
    faces.iter().map(|f| f.map(|i| points[i])).collect()
}

#[test]
fn boxes_stay_on_top_of_a_hollowed_mesh_cut_precisely() {
    let mut dom = Dom::new();
    hulled(
        &mut dom,
        Vec3::ZERO,
        Vec3::new(12.0, 2.0, 12.0),
        &mesh_hulls(&cup(), MeshHulls::Decomposed),
        true,
    );
    let spots = [(-3.0, 0.0), (-1.5, -1.5)];
    let boxes = spots.map(|(x, z)| part(&mut dom, O + Vec3::new(x, 2.0, z), Vec3::ONE, false));
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 4.0);
    for (id, spot) in boxes.into_iter().zip(spots) {
        let height = position(&dom, id).y - O.y;
        assert!((height - 1.5).abs() < 0.05, "{spot:?}: {height}");
    }
}

#[test]
fn only_a_moving_body_takes_fewer_pieces_of_a_mesh_cut_at_run_time() {
    let steps: Vec<Hull> = (0..60)
        .map(|i| {
            let x = i as f32 - 30.0;
            cuboid(
                Vec3::new(x, 0.0, 0.0),
                Vec3::new(x + 1.0, 1.0 + (i % 2) as f32, 1.0),
            )
        })
        .collect();
    let file = physics::encode(&steps);
    let mut live = file.clone();
    physics::mark_live(&mut live);
    for (blob, anchored, pieces) in [(&live, true, 60), (&live, false, 32), (&file, false, 60)] {
        let mut dom = Dom::new();
        let id = union(&mut dom, Vec3::ZERO, anchored);
        saved(&mut dom, id, Value::BinaryString(blob.clone().into()));
        let mut physics = Physics::new();
        physics.sync(&mut dom);
        let built: Vec<usize> = (physics.world.colliders.iter())
            .filter_map(|(_, c)| c.shape().as_compound().map(|c| c.shapes().len()))
            .collect();
        assert_eq!(built, [pieces], "anchored {anchored}");
    }
}
