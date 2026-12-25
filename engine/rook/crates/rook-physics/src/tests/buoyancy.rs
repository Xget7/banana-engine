use glam::{IVec3, Vec3};
use rook_dom::{Dom, InstanceId};
use rook_terrain::{Grid, TerrainMaterial, Voxel};
use rook_types::{BinaryString, CFrame, CustomPhysicalProperties, PhysicalProperties, Value};

use super::{child, part, part_of, position, run, set, v3};
use crate::Physics;

const SURFACE: f32 = 12.0;

pub(super) fn pool() -> Dom {
    let mut dom = Dom::new();
    let mut grid = Grid::new();
    for x in -12..12 {
        for z in -12..12 {
            for (y, material) in [(-5, TerrainMaterial::Ground), (-4, TerrainMaterial::Ground)]
                .into_iter()
                .chain((-3..3).map(|y| (y, TerrainMaterial::Water)))
            {
                grid.set(IVec3::new(x, y, z), Voxel::new(material, 255));
            }
        }
    }
    let ws = dom.get_service("Workspace").unwrap();
    let terrain = dom.create_by_name("Terrain").unwrap();
    let bytes = Value::BinaryString(BinaryString::from(grid.encode()));
    set(&mut dom, terrain, "SmoothGrid", bytes);
    dom.set_parent(terrain, Some(ws)).unwrap();
    dom
}

fn weigh(dom: &mut Dom, id: InstanceId, density: f32) {
    let c = CustomPhysicalProperties::new(density, 0.3, 0.5, 1.0, 1.0, 1.0);
    let value = Value::PhysicalProperties(PhysicalProperties::Custom(c));
    set(dom, id, "CustomPhysicalProperties", value);
}

fn cube(dom: &mut Dom, at: Vec3, density: f32) -> InstanceId {
    let id = part(dom, at, Vec3::splat(4.0), false);
    weigh(dom, id, density);
    id
}

#[test]
fn parts_settle_at_the_height_studio_floats_them() {
    let (ball, block, cylinder) = (0, 1, 2);
    let rows = [
        (block, Vec3::splat(4.0), 0.2, 13.2),
        (block, Vec3::splat(4.0), 0.5, 12.0),
        (block, Vec3::splat(4.0), 0.9, 10.4),
        (ball, Vec3::splat(4.0), 0.2, 12.8),
        (cylinder, Vec3::new(6.0, 4.0, 4.0), 0.3, 12.7),
        (block, Vec3::splat(4.0), 2.0, -8.0),
    ];
    for (shape, size, density, height) in rows {
        let mut dom = pool();
        let id = part(&mut dom, Vec3::new(0.0, 14.0, 0.0), size, false);
        set(&mut dom, id, "Shape", Value::Enum(shape));
        weigh(&mut dom, id, density);
        run(&mut Physics::new(), &mut dom, 6.0);
        let y = position(&dom, id).y;
        assert!((y - height).abs() < 0.1, "{shape} {density}: {y}");
    }
}

#[test]
fn water_slows_a_part_by_its_cross_section_and_leaves_its_spin() {
    for (size, speed) in [(2.0, 0.9), (4.0, 4.5), (8.0, 9.6)] {
        let mut dom = pool();
        let id = part(
            &mut dom,
            Vec3::new(-20.0, 0.0, 0.0),
            Vec3::splat(size),
            false,
        );
        weigh(&mut dom, id, 1.0);
        set(&mut dom, id, "AssemblyLinearVelocity", v3(20.0, 0.0, 0.0));
        set(&mut dom, id, "AssemblyAngularVelocity", v3(0.0, 6.0, 0.0));
        run(&mut Physics::new(), &mut dom, 0.5);
        let v = dom.vector3_property(id, "AssemblyLinearVelocity").unwrap();
        let w = dom.vector3_property(id, "AssemblyAngularVelocity").unwrap();
        assert!((v.x - speed).abs() < speed * 0.1 + 0.2, "{size}: {v}");
        assert!(w.y > 5.8, "{size}: {w}");
        assert!(position(&dom, id).y.abs() < 0.1, "{size}");
    }
}

#[test]
fn water_drags_a_partly_sunk_block_by_its_leading_half_as_studio_does() {
    let rows = [
        (0.25, 0.591, 0.254),
        (0.5, 1.039, 0.105),
        (0.75, 0.893, 0.57),
        (1.25, 0.941, 0.94),
    ];
    for (share, down, up) in rows {
        let speed_after = |speed: f32| {
            let mut dom = pool();
            let id = cube(
                &mut dom,
                Vec3::new(0.0, SURFACE + 2.0 - 4.0 * share, 0.0),
                0.5,
            );
            set(&mut dom, id, "AssemblyLinearVelocity", v3(0.0, speed, 0.0));
            run(&mut Physics::new(), &mut dom, 1.0 / 60.0);
            dom.vector3_property(id, "AssemblyLinearVelocity")
                .unwrap()
                .y
        };
        let still = speed_after(0.0);
        for (speed, studio) in [(-2.0, down), (2.0, up)] {
            let drag = (speed_after(speed) - speed - still) / (-speed * 5.85 / 60.0);
            assert!((drag - studio).abs() < 0.05, "{share} {speed}: {drag}");
        }
    }
}

#[test]
fn water_rights_a_long_part() {
    let mut dom = pool();
    let id = part(
        &mut dom,
        Vec3::new(0.0, 12.0, 0.0),
        Vec3::new(2.0, 8.0, 2.0),
        false,
    );
    weigh(&mut dom, id, 0.15);
    let at = CFrame {
        position: Vec3::new(0.0, 12.0, 0.0),
        ..CFrame::angles(0.0, 0.0, 0.05)
    };
    set(&mut dom, id, "CFrame", Value::CFrame(at));
    let mut physics = Physics::new();
    let flattest = (0..100)
        .map(|_| {
            run(&mut physics, &mut dom, 0.05);
            let turn = dom.cframe_property(id, "CFrame").unwrap().rotation;
            turn.y_axis.y.abs()
        })
        .fold(1.0, f32::min);
    assert!(flattest < 0.2, "{flattest}");
}

#[test]
fn a_welded_assembly_floats_by_what_all_its_parts_displace() {
    for (ballast, can_collide, floats) in [(0.9, true, true), (0.2, false, false)] {
        let mut dom = pool();
        let a = cube(&mut dom, Vec3::new(0.0, 12.0, 0.0), 0.9);
        let b = cube(&mut dom, Vec3::new(0.0, 16.0, 0.0), ballast);
        set(&mut dom, b, "CanCollide", Value::Bool(can_collide));
        let ends = [
            ("Part0", Value::Ref(Some(a.to_ref()))),
            ("Part1", Value::Ref(Some(b.to_ref()))),
        ];
        child(&mut dom, "WeldConstraint", a, &ends);
        run(&mut Physics::new(), &mut dom, 6.0);
        let y = position(&dom, a).y.min(position(&dom, b).y);
        assert_eq!(y > 0.0, floats, "{ballast} {can_collide}: {y}");
    }
}

#[test]
fn a_part_takes_the_water_level_under_its_center() {
    for (x, floats) in [(46.0, true), (50.0, false)] {
        let mut dom = pool();
        let at = Vec3::new(x, 13.0, 0.0);
        let id = part_of(&mut dom, "Part", at, Vec3::new(8.0, 2.0, 4.0), false);
        weigh(&mut dom, id, 0.3);
        run(&mut Physics::new(), &mut dom, 4.0);
        let at = position(&dom, id);
        assert_eq!(at.y > 12.0, floats, "{x}: {at}");
    }
}

#[test]
fn a_sleeping_part_rises_when_water_fills_and_falls_when_it_drains() {
    let mut dom = pool();
    let ws = dom.find_service("Workspace").unwrap();
    let terrain = dom.find_first_child_of_class(ws, "Terrain").unwrap();
    let id = cube(&mut dom, Vec3::new(0.0, -7.9, 0.0), 0.5);
    let mut physics = Physics::new();
    let (low, high) = (IVec3::new(-12, -3, -12), IVec3::new(11, 2, 11));
    let fill = |physics: &mut Physics, dom: &mut Dom, voxel: Voxel| {
        physics.edit_terrain(dom, terrain, |grid| {
            for x in low.x..=high.x {
                for y in low.y..=high.y {
                    for z in low.z..=high.z {
                        grid.set(IVec3::new(x, y, z), voxel);
                    }
                }
            }
            let bounds = rook_terrain::grid::edit::Bounds {
                min: low,
                max: high,
            };
            ((), Some(bounds))
        });
        physics.write_terrain(dom);
    };
    fill(&mut physics, &mut dom, Voxel::AIR);
    run(&mut physics, &mut dom, 2.0);
    assert_eq!(physics.awake_parts(), 0);
    fill(
        &mut physics,
        &mut dom,
        Voxel::new(TerrainMaterial::Water, 255),
    );
    run(&mut physics, &mut dom, 8.0);
    let y = position(&dom, id).y;
    assert!((y - SURFACE).abs() < 0.1, "risen: {y}");
    fill(&mut physics, &mut dom, Voxel::AIR);
    run(&mut physics, &mut dom, 2.0);
    let y = position(&dom, id).y;
    assert!(y < -7.0, "drained: {y}");
}
