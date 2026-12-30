//! Materials, collision groups and touches. Expected values were observed
//! in Studio 0.742.

use glam::{Mat3, Vec3};
use rook_dom::{Dom, InstanceId};
use rook_types::{CFrame, CustomPhysicalProperties, PhysicalProperties, Value};

use super::{block, child, floor, part, part_of, position, set, v3};
use crate::Physics;
use crate::contacts::Touch;
use crate::contacts::groups::{CollisionGroups, GroupError};
use crate::contacts::materials;

fn part_mass(dom: &Dom, part: InstanceId) -> f32 {
    Physics::new().part_mass(dom, part)
}

fn material(dom: &mut Dom, id: InstanceId, name: &str) {
    let e = dom.database().enum_by_name("Material").unwrap();
    let n = e.items.iter().find(|(n, _)| *n == name).unwrap().1;
    set(dom, id, "Material", Value::Enum(n));
}

fn custom(dom: &mut Dom, id: InstanceId, d: f32, f: f32, e: f32, fw: f32, ew: f32) {
    let c = CustomPhysicalProperties::new(d, f, e, fw, ew, 1.0);
    set(
        dom,
        id,
        "CustomPhysicalProperties",
        Value::PhysicalProperties(PhysicalProperties::Custom(c)),
    );
}

/// Step at 60 Hz, collecting touches as (part, other, began).
fn run(physics: &mut Physics, dom: &mut Dom, seconds: f64) -> Vec<Touch> {
    let mut touches = Vec::new();
    for _ in 0..(seconds * 60.0).round() as u32 {
        physics.sync(dom);
        physics.step(1.0 / 60.0);
        physics.write_back(dom);
        touches.extend(physics.take_touches(dom));
    }
    touches
}

#[test]
fn mass_follows_material_shape_and_custom_properties() {
    let mut dom = Dom::new();
    let p = block(&mut dom, Vec3::ZERO, true);
    let mass = |dom: &Dom| part_mass(dom, p);
    assert!((mass(&dom) - 5.6).abs() < 1e-4);
    material(&mut dom, p, "Wood");
    assert!((mass(&dom) - 2.8).abs() < 1e-4);
    material(&mut dom, p, "Metal");
    assert!((mass(&dom) - 62.8).abs() < 1e-3);
    custom(&mut dom, p, 2.0, 0.1, 0.9, 1.0, 1.0);
    assert!((mass(&dom) - 16.0).abs() < 1e-4);

    let shaped = |shape: u32, size: Vec3| {
        let mut dom = Dom::new();
        let p = part(&mut dom, Vec3::ZERO, size, true);
        set(&mut dom, p, "Shape", Value::Enum(shape));
        part_mass(&dom, p)
    };
    assert!(
        (shaped(0, Vec3::splat(2.0)) - 2.932_153).abs() < 1e-4,
        "ball"
    );
    assert!(
        (shaped(2, Vec3::new(4.0, 2.0, 2.0)) - 8.796_459).abs() < 1e-4,
        "cylinder"
    );
    let class = |class: &str| {
        let mut dom = Dom::new();
        let p = part_of(&mut dom, class, Vec3::ZERO, Vec3::splat(2.0), true);
        part_mass(&dom, p)
    };
    assert!((class("WedgePart") - 2.8).abs() < 1e-4);
    assert!((class("CornerWedgePart") - 1.866_666_7).abs() < 1e-4);
}

#[test]
fn materials_mix_by_weight() {
    assert_eq!(materials::of_material(512).density, 0.35);
    assert_eq!(materials::of_material(9999), materials::PLASTIC);
    assert!((materials::mix(0.3, 1.0, 0.02, 3.0) - 0.09).abs() < 1e-6);
    assert!((materials::mix(0.2, 3.0, 0.8, 1.0) - 0.35).abs() < 1e-6);
    let p = materials::Properties {
        density: 1e6,
        friction: -1.0,
        elasticity: 5.0,
        friction_weight: 1000.0,
        elasticity_weight: -1.0,
        acoustic_absorption: 5.0,
    }
    .clamped();
    assert_eq!(
        (
            p.density,
            p.friction,
            p.elasticity,
            p.friction_weight,
            p.elasticity_weight,
            p.acoustic_absorption
        ),
        (100.0, 0.0, 1.0, 100.0, 0.0, 1.0)
    );
}

/// The friction a block with `(block_f, block_w)` friction and weight shows
/// sliding at 20 studs/s over a floor with `(floor_f, floor_w)`: it slows
/// by mu·g.
fn sliding_friction((floor_f, floor_w): (f32, f32), (block_f, block_w): (f32, f32)) -> f32 {
    let mut dom = Dom::new();
    let floor = part(&mut dom, Vec3::ZERO, Vec3::new(200.0, 1.0, 10.0), true);
    let block = block(&mut dom, Vec3::new(-80.0, 1.5, 0.0), false);
    custom(&mut dom, floor, 1.0, floor_f, 0.0, floor_w, 1.0);
    custom(&mut dom, block, 1.0, block_f, 0.0, block_w, 1.0);
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 0.5);
    set(
        &mut dom,
        block,
        "AssemblyLinearVelocity",
        Value::Vector3(rook_types::Vector3::new(20.0, 0.0, 0.0)),
    );
    run(&mut physics, &mut dom, 0.05);
    let speed = |dom: &Dom| {
        dom.vector3_property(block, "AssemblyLinearVelocity")
            .unwrap()
            .x
    };
    let v1 = speed(&dom);
    run(&mut physics, &mut dom, 0.25);
    (v1 - speed(&dom)) / 0.25 / 196.2
}

#[test]
fn friction_is_mixed_in_the_simulation() {
    // Studio measured mu ≈ 0.09 for 0.3 (weight 1) against 0.02 (weight 3).
    let mu = sliding_friction((0.3, 1.0), (0.02, 3.0));
    assert!((mu - 0.09).abs() < 0.015, "{mu}");
    // Equal weights average plainly, with no contact hook on either part.
    let mu = sliding_friction((0.3, 1.0), (0.02, 1.0));
    assert!((mu - 0.16).abs() < 0.015, "{mu}");
}

#[test]
fn collision_group_data_round_trips() {
    // Default, NoClip, FlyNoClip, as a place saves them.
    let bytes: Vec<u8> = vec![
        1, 3, 0, 4, 249, 255, 255, 255, 7, 68, 101, 102, 97, 117, 108, 116, 1, 4, 250, 255, 255,
        255, 6, 78, 111, 67, 108, 105, 112, 2, 4, 248, 255, 255, 255, 9, 70, 108, 121, 78, 111, 67,
        108, 105, 112,
    ];
    let groups = CollisionGroups::decode(&bytes).unwrap();
    assert_eq!(groups.0.len(), 3);
    assert_eq!(groups.0[1].name, "NoClip");
    assert_eq!(groups.0[0].mask, -7);
    assert!(!groups.collidable("Default", "NoClip"));
    assert_eq!(groups.encode(), bytes);
}

#[test]
fn older_collision_groups_string_is_read() {
    let groups = CollisionGroups::decode_legacy("Default^0^-1\\RookOld^1^-3").unwrap();
    let pairs: Vec<_> = groups.0.iter().map(|g| (g.name.as_str(), g.mask)).collect();
    assert_eq!(pairs, [("Default", -1), ("RookOld", -3)]);
    assert!(!groups.collidable("RookOld", "RookOld"));
    assert!(CollisionGroups::decode_legacy("").is_none());
}

#[test]
fn collision_groups_follow_studio() {
    let mut g = CollisionGroups::default();
    g.register("A").unwrap();
    g.register("B").unwrap();
    g.register("A").unwrap();
    g.set_collidable("A", "B", false).unwrap();
    assert_eq!(
        (g.get("A").unwrap().mask, g.get("B").unwrap().mask),
        (-5, -3)
    );
    assert!(!g.collidable("B", "A") && g.collidable("A", "A") && g.collidable("A", "Z"));
    assert_eq!(
        g.set_collidable("A", "Z", false),
        Err(GroupError::NotRegistered)
    );
    assert_eq!(g.unregister("Default"), Err(GroupError::Default));
    assert_eq!(g.rename("A", "Default"), Err(GroupError::Default));
    assert_eq!(g.register(""), Err(GroupError::EmptyName));
    assert_eq!(g.register(&"x".repeat(101)), Err(GroupError::LongName));
    g.rename("B", "C").unwrap();
    g.unregister("C").unwrap();
    assert_eq!(
        g.get("A").unwrap().mask,
        -1,
        "unregistering restores the bit"
    );
    // New groups take the lowest free id; 32 at most.
    g.register("D").unwrap();
    assert_eq!(g.id_of("D"), 2);
    for i in 0..29 {
        g.register(&format!("G{i}")).unwrap();
    }
    assert_eq!(g.register("H"), Err(GroupError::Full));

    // They live on Workspace.
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    g.write(&mut dom).unwrap();
    assert_eq!(CollisionGroups::read(&dom), g);
    assert!(dom.binary_property(ws, "CollisionGroupData").is_some());
}

#[test]
fn collision_groups_live_on_each_world_root() {
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    let storage = dom.get_service("ReplicatedStorage").unwrap();
    let wm = child(&mut dom, "WorldModel", storage, &[]);
    let mut ws_groups = CollisionGroups::read_world(&dom, ws);
    ws_groups.register("A").unwrap();
    ws_groups.write_world(&mut dom, ws).unwrap();
    let mut wm_groups = CollisionGroups::read_world(&dom, wm);
    wm_groups.register("B").unwrap();
    wm_groups.set_collidable("B", "Default", false).unwrap();
    wm_groups.write_world(&mut dom, wm).unwrap();
    assert_eq!(CollisionGroups::read_world(&dom, ws), ws_groups);
    assert_eq!(CollisionGroups::read_world(&dom, wm), wm_groups);
    assert_eq!(CollisionGroups::read(&dom), ws_groups);
    assert_ne!(ws_groups, wm_groups);
    // Registering Default is denied; renaming validates both names.
    assert_eq!(ws_groups.register("Default"), Err(GroupError::Default));
    assert_eq!(ws_groups.rename("", "A"), Err(GroupError::EmptyName));
    ws_groups.rename("Missing", "NewName").unwrap();
    assert_eq!(ws_groups.rename("A", ""), Err(GroupError::EmptyName));
}

fn touches_of(touches: &[Touch], began: bool) -> usize {
    touches.iter().filter(|t| t.began == began).count()
}

/// The part made first fires first (measured in Studio with every order
/// of making and parenting a floor and a falling block), even when the
/// later one reuses a destroyed instance's slot.
#[test]
fn the_part_made_first_fires_first() {
    let mut dom = Dom::new();
    let spare = block(&mut dom, Vec3::new(50.0, 0.0, 0.0), true);
    let drop = block(&mut dom, Vec3::new(0.0, 5.0, 0.0), false);
    dom.destroy(spare).unwrap();
    let floor = floor(&mut dom);
    assert!(dom.creation_order(floor) > dom.creation_order(drop));
    let mut physics = Physics::new();
    let touches = run(&mut physics, &mut dom, 1.0);
    let first = touches[0];
    assert_eq!((first.part, first.other, first.began), (drop, floor, true));
}

#[test]
fn dropped_parts_touch_the_floor() {
    let mut dom = Dom::new();
    let floor = floor(&mut dom);
    let drop = block(&mut dom, Vec3::new(0.0, 5.0, 0.0), false);
    let ghost = block(&mut dom, Vec3::new(5.0, 5.0, 0.0), false);
    set(&mut dom, ghost, "CanCollide", Value::Bool(false));
    let shy = block(&mut dom, Vec3::new(-5.0, 5.0, 0.0), false);
    set(&mut dom, shy, "CanTouch", Value::Bool(false));
    let mut physics = Physics::new();
    let touches = run(&mut physics, &mut dom, 1.5);

    let with = |p| {
        touches
            .iter()
            .filter(|t| t.part == p || t.other == p)
            .copied()
            .collect::<Vec<_>>()
    };
    let first = with(drop)[0];
    assert_eq!((first.part, first.other, first.began), (floor, drop, true));
    // The non-colliding part falls through: in, then out.
    let g = with(ghost);
    assert_eq!((touches_of(&g, true), touches_of(&g, false)), (1, 1));
    assert!(position(&dom, ghost).y < -5.0);
    // CanTouch off: nothing.
    assert!(with(shy).is_empty());
    assert!(position(&dom, drop).y < 2.5);
}

#[test]
fn a_weld_that_joins_or_leaves_an_assembly_repeats_its_touches() {
    for welded_to_the_floor in [false, true] {
        let mut dom = Dom::new();
        let floor = floor(&mut dom);
        let drop = block(&mut dom, Vec3::new(0.0, 1.0, 0.0), false);
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 1.0);
        let base = if welded_to_the_floor { floor } else { drop };
        let hat = block(&mut dom, Vec3::new(0.0, 12.0, 0.0), false);
        super::joints::weld(&mut dom, base, hat);
        let repeats = |touches: Vec<Touch>| -> Vec<_> {
            let row = |t: &Touch| (t.part, t.other, t.began);
            touches.iter().map(row).collect()
        };
        let expected = [(floor, drop, false), (floor, drop, true)];
        assert_eq!(repeats(run(&mut physics, &mut dom, 0.5)), expected);
        dom.destroy(hat).unwrap();
        assert_eq!(repeats(run(&mut physics, &mut dom, 0.5)), expected);
    }
}

#[test]
fn rebuilding_a_resting_body_fires_nothing() {
    let mut dom = Dom::new();
    floor(&mut dom);
    let block = block(&mut dom, Vec3::new(0.0, 1.5, 0.0), false);
    custom(&mut dom, block, 0.7, 0.3, 0.0, 1.0, 1.0);
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 1.0);
    // Changing the material rebuilds the body under the same contact.
    material(&mut dom, block, "Wood");
    let touches = run(&mut physics, &mut dom, 0.2);
    assert!(touches.is_empty(), "{touches:?}");
}

#[test]
fn groups_that_dont_collide_pass_through_but_still_touch() {
    let mut dom = Dom::new();
    floor(&mut dom);
    let drop = block(&mut dom, Vec3::new(0.0, 5.0, 0.0), false);
    let mut g = CollisionGroups::default();
    g.register("Ghosts").unwrap();
    g.set_collidable("Ghosts", "Default", false).unwrap();
    g.write(&mut dom).unwrap();
    set(
        &mut dom,
        drop,
        "CollisionGroup",
        Value::String("Ghosts".into()),
    );
    let mut physics = Physics::new();
    let touches = run(&mut physics, &mut dom, 1.0);
    assert!(position(&dom, drop).y < -5.0, "fell through");
    assert_eq!(touches_of(&touches, true), 1, "{touches:?}");

    // Whether they still touch, as each combination of Workspace's two
    // settings saved in a place decided in Studio: the RolloutState wins
    // unless it's at Default.
    for (old, rollout, touch) in [(true, 0, false), (false, 2, false), (true, 1, true)] {
        let mut dom = Dom::new();
        floor(&mut dom);
        let drop = block(&mut dom, Vec3::new(0.0, 5.0, 0.0), false);
        g.write(&mut dom).unwrap();
        let ws = dom.find_service("Workspace").unwrap();
        set(&mut dom, ws, "TouchesUseCollisionGroups", Value::Bool(old));
        set(
            &mut dom,
            ws,
            "TouchEventsUseCollisionGroups",
            Value::Enum(rollout),
        );
        set(
            &mut dom,
            drop,
            "CollisionGroup",
            Value::String("Ghosts".into()),
        );
        let mut physics = Physics::new();
        let touches = run(&mut physics, &mut dom, 1.0);
        assert_eq!(!touches.is_empty(), touch, "{old} {rollout}: {touches:?}");
    }
}

/// A rubber block at rest on a rubber ramp at 30°, which holds it.
fn block_on_ramp(dom: &mut Dom) -> (InstanceId, InstanceId) {
    let tilt = CFrame::from_position(Vec3::new(0.0, 30.0, 0.0))
        * CFrame::angles(0.0, 0.0, 30f32.to_radians());
    let ramp = floor(dom);
    set(dom, ramp, "CFrame", Value::CFrame(tilt));
    let block = block(dom, Vec3::ZERO, false);
    let on_top = tilt * CFrame::from_position(Vec3::new(0.0, 1.5, 0.0));
    set(dom, block, "CFrame", Value::CFrame(on_top));
    material(dom, ramp, "Rubber");
    material(dom, block, "Rubber");
    (ramp, block)
}

#[test]
fn friction_changes_act_at_once_on_resting_parts() {
    // Observed in Studio 0.742: a part at rest on a 30° ramp slid as soon
    // as its friction (or, here, the ramp's) was set to 0. The density
    // stays the same, so only the friction changes.
    for change_ramp in [false, true] {
        let mut dom = Dom::new();
        let (ramp, block) = block_on_ramp(&mut dom);
        let mut physics = Physics::new();
        run(&mut physics, &mut dom, 3.0);
        let rested = position(&dom, block);
        run(&mut physics, &mut dom, 0.5);
        assert!(
            (position(&dom, block) - rested).length() < 0.01,
            "rubber holds"
        );
        let root = physics.root_of(block);
        let density = materials::of_part(&dom, block).density;
        custom(
            &mut dom,
            if change_ramp { ramp } else { block },
            density,
            0.0,
            0.5,
            100.0,
            1.0,
        );
        run(&mut physics, &mut dom, 0.5);
        assert!(
            (position(&dom, block) - rested).length() > 1.0,
            "slides once friction is 0 (ramp changed: {change_ramp})"
        );
        assert_eq!(physics.root_of(block), root);
    }
}

/// An anchored floor on its own is static geometry, with no body; a
/// velocity given later makes it a conveyor, and destroying it drops what
/// rests on it.
#[test]
fn a_shared_static_floor_becomes_a_conveyor_and_goes() {
    let mut dom = Dom::new();
    let floor = floor(&mut dom);
    let block = block(&mut dom, Vec3::new(0.0, 1.5, 0.0), false);
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 1.0);
    let rest = position(&dom, block);
    set(
        &mut dom,
        floor,
        "AssemblyLinearVelocity",
        super::v3(5.0, 0.0, 0.0),
    );
    run(&mut physics, &mut dom, 1.0);
    let carried = position(&dom, block);
    assert!(carried.x - rest.x > 3.0, "{rest} -> {carried}");
    dom.destroy(floor).unwrap();
    run(&mut physics, &mut dom, 0.5);
    let fell = position(&dom, block);
    assert!(carried.y - fell.y > 5.0, "{carried} -> {fell}");
}

/// Static parts' colliders hang off no body, so moving one (a script
/// turning a sign every frame) costs its own collider alone, and what
/// rests on it meets it where it is now: on a body, Rapier reads every
/// collider on it again whenever one moves.
#[test]
fn static_parts_have_no_body() {
    let mut dom = Dom::new();
    let floor = floor(&mut dom);
    let block = block(&mut dom, Vec3::new(0.0, 1.5, 0.0), false);
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 1.0);
    let rest = position(&dom, block);
    let lower = CFrame::from_position(position(&dom, floor) - Vec3::Y * 2.0);
    set(&mut dom, floor, "CFrame", Value::CFrame(lower));
    run(&mut physics, &mut dom, 1.0);
    // It rests on the floor where the floor is now.
    let now = position(&dom, block);
    assert!((rest.y - now.y - 2.0).abs() < 0.1, "{rest} -> {now}");
    let collider = physics.statics[&floor].collider.unwrap().0;
    assert!(physics.world.colliders[collider].parent().is_none());
    assert!(physics.world.bodies[physics.shared].colliders().is_empty());
}

/// Measured: boxes dropped flat from 0.5 to 30 studs lean at most 1.6
/// degrees. Bounced one point at a time, one from 2 studs ended on its side.
#[test]
fn a_box_dropped_flat_lands_flat() {
    for (size, height) in [
        (Vec3::new(2.0, 2.0, 1.0), 2.0),
        (Vec3::new(2.0, 2.0, 1.0), 6.0),
        (Vec3::new(4.0, 1.0, 4.0), 2.0),
        (Vec3::splat(2.0), 2.0),
    ] {
        let mut dom = Dom::new();
        floor(&mut dom);
        let start = Vec3::new(0.0, 0.5 + size.y / 2.0 + height, 0.0);
        let b = part(&mut dom, start, size, false);
        let mut physics = Physics::new();
        let mut most = 0f32;
        for _ in 0..240 {
            physics.sync(&mut dom);
            physics.step(1.0 / 60.0);
            physics.write_back(&mut dom);
            let up = dom.cframe_property(b, "CFrame").unwrap().up_vector().0;
            most = most.max(up.angle_between(Vec3::Y).to_degrees());
        }
        assert!(most < 2.0, "{size} from {height} leaned {most} degrees");
    }
}

#[test]
fn a_part_that_bounces_while_sliding_stays_level_as_in_studio() {
    for (size, height, speed, elasticity, left, turn) in [
        (Vec3::new(4.0, 1.0, 4.0), 6.0, 30.0, 0.5, 8.2, 0.0),
        (Vec3::new(4.0, 1.0, 4.0), 6.0, 30.0, 1.0, 1.1, 0.0),
        (Vec3::new(2.0, 2.0, 1.0), 1.0, 16.0, 0.5, 5.5, 0.0),
        (Vec3::new(2.0, 6.0, 1.0), 6.0, 20.0, 0.5, 5.3, 1.8),
    ] {
        let mut dom = Dom::new();
        let ground = floor(&mut dom);
        let start = Vec3::new(0.0, 0.5 + size.y / 2.0 + height, 5.0);
        let b = part(&mut dom, start, size, false);
        for p in [ground, b] {
            custom(&mut dom, p, 1.0, 0.3, elasticity, 1.0, 1.0);
        }
        set(&mut dom, b, "AssemblyLinearVelocity", v3(0.0, 0.0, -speed));
        let mut physics = Physics::new();
        let mut rose = false;
        for _ in 0..60 {
            run(&mut physics, &mut dom, 1.0 / 60.0);
            rose = dom
                .vector3_property(b, "AssemblyLinearVelocity")
                .is_some_and(|v| v.y > 1.0);
            if rose {
                break;
            }
        }
        let v = dom.vector3_property(b, "AssemblyLinearVelocity").unwrap();
        let w = dom.vector3_property(b, "AssemblyAngularVelocity").unwrap();
        assert!(
            rose && (-v.z - left).abs() < 1.5 && (w.length() - turn).abs() < 0.5,
            "{size} at {speed}, elasticity {elasticity}: {v} {w}"
        );
    }
}

#[test]
fn a_blow_that_turns_the_sliding_around_does_not_rub_as_in_studio() {
    for (along, left, turn) in [(-22.0, -22.0, 1.3), (0.0, 0.0, 1.3), (22.0, 12.6, 4.1)] {
        let mut dom = Dom::new();
        let ground = floor(&mut dom);
        let tilt = Mat3::from_rotation_x((-4.0_f32).to_radians());
        let low = (tilt * Vec3::new(0.0, -0.5, -2.0)).y;
        let at = Vec3::new(0.0, 0.8 - low, 0.0);
        let plate = part(&mut dom, at, Vec3::new(4.0, 1.0, 4.0), false);
        let top = part(
            &mut dom,
            at + tilt * Vec3::new(0.0, 2.0, 0.0),
            Vec3::new(2.0, 3.0, 1.0),
            false,
        );
        for p in [plate, top] {
            let turned = CFrame {
                position: position(&dom, p),
                rotation: tilt,
            };
            set(&mut dom, p, "CFrame", Value::CFrame(turned));
            custom(&mut dom, p, 0.7, 0.3, 0.5, 1.0, 1.0);
        }
        custom(&mut dom, ground, 2.4, 0.7, 0.2, 0.3, 1.0);
        let ends = [
            ("Part0", Value::Ref(Some(plate.to_ref()))),
            ("Part1", Value::Ref(Some(top.to_ref()))),
        ];
        child(&mut dom, "WeldConstraint", plate, &ends);
        let mut physics = Physics::new();
        set(
            &mut dom,
            plate,
            "AssemblyLinearVelocity",
            v3(0.0, -11.0, along),
        );
        set(
            &mut dom,
            plate,
            "AssemblyAngularVelocity",
            v3(-22.0, 0.0, 0.0),
        );
        for _ in 0..2 {
            run(&mut physics, &mut dom, 1.0 / 60.0);
        }
        let v = dom
            .vector3_property(plate, "AssemblyLinearVelocity")
            .unwrap();
        let w = dom
            .vector3_property(plate, "AssemblyAngularVelocity")
            .unwrap();
        assert!(
            v.y > 0.0 && (v.z - left).abs() < 0.6 && (w.x - turn).abs() < 0.6,
            "{along}: {v} {w}"
        );
    }
}

#[test]
fn a_part_that_does_not_bounce_lands_flat_without_turning_as_in_studio() {
    for (speed, left) in [(30.0, 14.8), (8.0, 0.0)] {
        let size = Vec3::new(4.0, 1.0, 4.0);
        let mut dom = Dom::new();
        let ground = floor(&mut dom);
        let b = part(&mut dom, Vec3::new(0.0, 7.0, 5.0), size, false);
        for p in [ground, b] {
            custom(&mut dom, p, 1.0, 0.3, 0.0, 1.0, 1.0);
        }
        set(&mut dom, b, "AssemblyLinearVelocity", v3(0.0, 0.0, -speed));
        let mut physics = Physics::new();
        let mut fell = false;
        for _ in 0..60 {
            run(&mut physics, &mut dom, 1.0 / 60.0);
            let down = dom.vector3_property(b, "AssemblyLinearVelocity").unwrap().y;
            if fell && down > -1.0 {
                break;
            }
            fell = down < -1.0;
        }
        let v = dom.vector3_property(b, "AssemblyLinearVelocity").unwrap();
        let w = dom.vector3_property(b, "AssemblyAngularVelocity").unwrap();
        assert!(
            fell && v.y.abs() < 1.0 && (-v.z - left).abs() < 2.5 && w.length() < 0.3,
            "at {speed}: {v} {w}"
        );
    }
}

#[test]
fn a_part_that_turns_into_the_floor_gains_no_speed() {
    let ways = (1..12).flat_map(|s| (0..8).map(move |r| (s as f32 * 2.5, r as f32 * 5.0 - 10.0)));
    for (spin, rise) in ways {
        let mut dom = Dom::new();
        let ground = floor(&mut dom);
        let b = part(
            &mut dom,
            Vec3::new(0.0, 2.6, 0.0),
            Vec3::new(2.0, 1.0, 6.0),
            false,
        );
        for p in [ground, b] {
            custom(&mut dom, p, 1.0, 0.3, 0.5, 1.0, 1.0);
        }
        set(&mut dom, b, "AssemblyLinearVelocity", v3(0.0, rise, 0.0));
        set(&mut dom, b, "AssemblyAngularVelocity", v3(spin, 0.0, 0.0));
        let mut physics = Physics::new();
        for frame in 0..120 {
            run(&mut physics, &mut dom, 1.0 / 60.0);
            let v = dom.vector3_property(b, "AssemblyLinearVelocity").unwrap();
            let w = dom.vector3_property(b, "AssemblyAngularVelocity").unwrap();
            let start = 37.0 / 12.0 * spin * spin / 2.0 + 196.2 * 2.6 + rise * rise / 2.0;
            let now = v.length_squared() / 2.0
                + w.x * w.x * 37.0 / 24.0
                + 196.2 * dom.cframe_property(b, "CFrame").unwrap().position.y;
            assert!(
                now <= start * 1.01,
                "spin {spin}, rise {rise}, frame {frame}: {v} {w}"
            );
        }
    }
}

fn drop_on_the_floor() -> (Vec<f32>, usize) {
    let mut dom = Dom::new();
    floor(&mut dom);
    let b = block(&mut dom, Vec3::new(0.0, 6.0, 0.0), false);
    let mut physics = Physics::new();
    let (mut tops, mut touches) = (Vec::new(), 0);
    let (mut last, mut rising) = (4.5, false);
    for _ in 0..480 {
        physics.sync(&mut dom);
        physics.step(1.0 / 240.0);
        physics.write_back(&mut dom);
        touches += physics
            .take_touches(&dom)
            .iter()
            .filter(|t| t.began)
            .count();
        let height = position(&dom, b).y - 1.5;
        if rising && height <= last {
            tops.push(last);
        }
        (rising, last) = (height > last, height);
    }
    (tops, touches)
}

#[test]
fn a_dropped_box_rebounds_as_high_as_in_studio() {
    let (tops, touches) = drop_on_the_floor();
    for (top, studio) in tops.iter().zip([1.227, 0.342, 0.094]) {
        assert!((top - studio).abs() < 0.025, "{tops:?}");
    }
    assert_eq!(touches, 5, "{tops:?}");
}

#[test]
fn a_perfectly_elastic_ball_never_gains_height() {
    let mut dom = Dom::new();
    let ground = floor(&mut dom);
    let ball = block(&mut dom, Vec3::new(0.0, 6.0, 0.0), false);
    set(&mut dom, ball, "Shape", Value::Enum(0));
    for part in [ground, ball] {
        custom(&mut dom, part, 0.7, 0.3, 1.0, 1.0, 1.0);
    }
    let mut physics = Physics::new();
    let mut highest = 0f32;
    for frame in 0..480 {
        physics.sync(&mut dom);
        physics.step(1.0 / 60.0);
        physics.write_back(&mut dom);
        if frame > 60 {
            highest = highest.max(position(&dom, ball).y - 1.5);
        }
    }
    assert!((3.0..=4.5).contains(&highest), "{highest}");
}

#[test]
fn a_dead_landing_stays_as_deep_as_in_studio() {
    let mut wrong = Vec::new();
    for (shape, height) in [(1, 2.0), (1, 4.5), (1, 16.0), (0, 2.0), (0, 4.5), (0, 16.0)] {
        let mut dom = Dom::new();
        floor(&mut dom);
        let fallen = block(&mut dom, Vec3::Y * (1.5 + height), false);
        set(&mut dom, fallen, "Shape", Value::Enum(shape));
        custom(&mut dom, fallen, 0.7, 0.3, 0.0, 1.0, 100.0);
        let mut physics = Physics::new();
        super::run(&mut physics, &mut dom, 5.0);
        let depth = 1.5 - position(&dom, fallen).y;
        if !(0.045..0.055).contains(&depth) {
            wrong.push((shape, height, depth));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn a_box_that_bounced_settles_as_deep_as_in_studio() {
    let mut dom = Dom::new();
    let base = Vec3::new(6000.0, 500.0, 6000.0);
    part(&mut dom, base, Vec3::new(80.0, 2.0, 80.0), true);
    let fallen = block(&mut dom, base + Vec3::Y * 4.0, false);
    let mut physics = Physics::new();
    super::run(&mut physics, &mut dom, 5.0);
    let depth = 2.0 - (position(&dom, fallen).y - base.y);
    assert!((0.0015..0.003).contains(&depth), "{depth}");
}

/// Measured: a 2-stud ball dropped past a brick's edge drops straight when
/// it misses the brick or overlaps its edge by a few thousandths, and
/// catches the edge and rolls away when it overlaps by 0.06 or more (in
/// between it depends on where the steps fall, in Studio too).
#[test]
fn a_ball_falling_past_an_edge_only_feels_a_real_hit() {
    let drift = |overlap: f32| {
        let mut dom = Dom::new();
        floor(&mut dom);
        // The brick's +X face at x = -1, its top at y = 2.
        part(
            &mut dom,
            Vec3::new(-2.0, 1.25, 0.0),
            Vec3::new(2.0, 1.5, 4.0),
            true,
        );
        let start = Vec3::new(-overlap, 7.0, 0.0);
        let ball = part(&mut dom, start, Vec3::splat(2.0), false);
        set(&mut dom, ball, "Shape", Value::Enum(0));
        let mut physics = Physics::new();
        super::run(&mut physics, &mut dom, 1.5);
        position(&dom, ball).x - start.x
    };
    for overlap in [-0.01, 0.0036] {
        let d = drift(overlap);
        assert!(d.abs() < 0.1, "overlap {overlap}: rolled {d}");
    }
    let d = drift(0.2);
    assert!(d > 5.0, "overlap 0.2: rolled only {d}");
}

/// A landing part comes to rest on the floor's surface as before, not
/// [`SKIN`](crate::contacts) deep: Rapier reuses the contacts the falling
/// part's hook made once the hook is off, unless one step without the
/// skin made them again.
#[test]
fn landed_parts_rest_on_the_surface() {
    let mut dom = Dom::new();
    floor(&mut dom);
    let b = block(&mut dom, Vec3::new(0.0, 6.0, 0.0), false);
    let mut physics = Physics::new();
    super::run(&mut physics, &mut dom, 3.0);
    let depth = 1.5 - position(&dom, b).y;
    assert!(depth < 0.01, "rests {depth} deep");
}

#[test]
fn collision_summaries_follow_contact_and_stop_after_separation_or_unsubscribe() {
    let mut dom = Dom::new();
    let floor = part(
        &mut dom,
        Vec3::new(100.0, 50.0, -20.0),
        Vec3::new(20.0, 2.0, 20.0),
        true,
    );
    let block = part(
        &mut dom,
        Vec3::new(100.0, 54.0, -20.0),
        Vec3::splat(2.0),
        false,
    );
    custom(&mut dom, floor, 0.7, 0.3, 0.0, 1.0, 1.0);
    custom(&mut dom, block, 0.7, 0.3, 0.0, 1.0, 1.0);
    let mut physics = Physics::new();
    physics.subscribe_collision_summaries(floor);
    physics.subscribe_collision_summaries(block);
    let mut all = Vec::new();
    let mut max_frame = 0;
    for _ in 0..15 {
        physics.sync(&mut dom);
        physics.step(1.0 / 60.0);
        physics.write_back(&mut dom);
        let frame = physics.take_collision_summaries();
        max_frame = max_frame.max(frame.len());
        all.extend(frame);
    }
    let floor_summary = all
        .iter()
        .find(|s| s.part0 == floor && s.part1 == block)
        .copied()
        .expect("floor summary");
    let block_summary = all
        .iter()
        .find(|s| s.part0 == block && s.part1 == floor)
        .copied()
        .expect("block summary");
    assert!(floor_summary.time > 0.0);
    assert!((floor_summary.normal - Vec3::Y).length() < 1e-3);
    assert!((block_summary.normal + Vec3::Y).length() < 1e-3);
    assert!(
        (floor_summary.point - Vec3::new(100.0, 51.0, -20.0)).length() < 0.5,
        "{:?}",
        floor_summary.point
    );
    assert!((block_summary.point - floor_summary.point).length() < 0.05);
    assert!(floor_summary.area > 0.5, "{}", floor_summary.area);
    assert!((floor_summary.area - block_summary.area).abs() < 0.05);
    assert!((floor_summary.relative_velocity + block_summary.relative_velocity).length() < 0.05);
    assert!(floor_summary.relative_velocity.dot(floor_summary.normal) < -0.5);
    assert!(block_summary.relative_velocity.dot(block_summary.normal) < -0.5);
    assert!(max_frame > 1, "one frame held {max_frame} summaries");

    set(
        &mut dom,
        block,
        "CFrame",
        Value::CFrame(CFrame::from_position(Vec3::new(-100.0, 80.0, 80.0))),
    );
    let mut separated = Vec::new();
    for _ in 0..4 {
        physics.sync(&mut dom);
        physics.step(1.0 / 60.0);
        physics.write_back(&mut dom);
        separated.extend(physics.take_collision_summaries());
    }
    assert!(separated.is_empty(), "{separated:?}");

    physics.unsubscribe_collision_summaries(floor);
    physics.unsubscribe_collision_summaries(block);
    set(
        &mut dom,
        block,
        "CFrame",
        Value::CFrame(CFrame::from_position(Vec3::new(100.0, 54.0, -20.0))),
    );
    let mut unsubscribed = Vec::new();
    for _ in 0..15 {
        physics.sync(&mut dom);
        physics.step(1.0 / 60.0);
        physics.write_back(&mut dom);
        unsubscribed.extend(physics.take_collision_summaries());
    }
    assert!(unsubscribed.is_empty(), "{unsubscribed:?}");
}

#[test]
fn a_server_reads_the_collision_summaries_of_what_a_client_simulates() {
    let mut dom = Dom::new();
    let pad = floor(&mut dom);
    let crate_ = block(&mut dom, Vec3::new(0.0, 4.0, 0.0), false);
    let mut physics = Physics::with_authority(crate::Authority::Except(vec![crate_]));
    physics.sync(&mut dom);
    physics.subscribe_collision_summaries(pad);
    physics.subscribe_collision_summaries(crate_);
    let mut read = Vec::new();
    for frame in 1..=30 {
        let y = (4.0 - 0.15 * frame as f32).max(1.5);
        let at = CFrame::from_position(Vec3::new(0.0, y, 0.0));
        set(&mut dom, crate_, "CFrame", Value::CFrame(at));
        physics.receive_updates(&mut dom, f64::from(frame) / 60.0);
        physics.sync(&mut dom);
        physics.step(1.0 / 60.0);
        read.extend(physics.take_collision_summaries());
    }
    for (part, other) in [(pad, crate_), (crate_, pad)] {
        let own = read.iter().find(|s| s.part0 == part);
        let own = own.unwrap_or_else(|| panic!("no summary among {}", read.len()));
        assert_eq!(own.part1, other);
    }
}

#[test]
fn collision_summaries_skip_noncolliding_and_sleeping_pairs() {
    let mut dom = Dom::new();
    let pad = part(
        &mut dom,
        Vec3::new(-50.0, 20.0, 30.0),
        Vec3::new(10.0, 1.0, 10.0),
        true,
    );
    let ghost = part(
        &mut dom,
        Vec3::new(-50.0, 24.0, 30.0),
        Vec3::splat(2.0),
        false,
    );
    set(&mut dom, ghost, "CanCollide", Value::Bool(false));
    let mut physics = Physics::new();
    physics.subscribe_collision_summaries(pad);
    physics.subscribe_collision_summaries(ghost);
    let mut summaries = Vec::new();
    for _ in 0..40 {
        physics.sync(&mut dom);
        physics.step(1.0 / 60.0);
        physics.write_back(&mut dom);
        summaries.extend(physics.take_collision_summaries());
    }
    assert!(summaries.is_empty(), "{summaries:?}");

    let mut dom = Dom::new();
    let ground = floor(&mut dom);
    let resting = block(&mut dom, Vec3::new(0.0, 1.5, 0.0), false);
    let mut physics = Physics::new();
    physics.subscribe_collision_summaries(ground);
    physics.subscribe_collision_summaries(resting);
    run(&mut physics, &mut dom, 2.0);
    let before_sleep = physics.take_collision_summaries();
    assert!(!before_sleep.is_empty());
    assert_eq!(physics.awake_parts(), 0, "the block should be asleep");
    let mut sleepy = Vec::new();
    for _ in 0..30 {
        physics.sync(&mut dom);
        physics.step(1.0 / 60.0);
        physics.write_back(&mut dom);
        sleepy.extend(physics.take_collision_summaries());
    }
    assert!(sleepy.is_empty(), "{sleepy:?}");
}

#[test]
fn collision_summaries_include_terrain_contacts() {
    use glam::IVec3;
    use rook_terrain::{Grid, TerrainMaterial, Voxel};
    use rook_types::BinaryString;

    let mut grid = Grid::new();
    for x in 17..=32 {
        for z in -8..=7 {
            grid.set(
                IVec3::new(x, 10, z),
                Voxel::new(TerrainMaterial::Grass, 255),
            );
        }
    }
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    let terrain = dom.create_by_name("Terrain").unwrap();
    let bytes = Value::BinaryString(BinaryString::from(grid.encode()));
    set(&mut dom, terrain, "SmoothGrid", bytes);
    dom.set_parent(terrain, Some(ws)).unwrap();
    let block = part(
        &mut dom,
        Vec3::new(102.0, 52.0, 2.0),
        Vec3::new(2.0, 1.0, 2.0),
        false,
    );
    let mut physics = Physics::new();
    physics.subscribe_collision_summaries(terrain);
    physics.subscribe_collision_summaries(block);
    let mut all = Vec::new();
    for _ in 0..90 {
        physics.sync(&mut dom);
        physics.step(1.0 / 60.0);
        physics.write_back(&mut dom);
        all.extend(physics.take_collision_summaries());
    }
    assert!(
        !all.is_empty(),
        "no summaries; block at {:?}",
        position(&dom, block)
    );
    let from_terrain = all
        .iter()
        .find(|s| s.part0 == terrain && s.part1 == block)
        .copied()
        .expect("terrain summary");
    let from_block = all
        .iter()
        .find(|s| s.part0 == block && s.part1 == terrain)
        .copied()
        .expect("block summary");
    assert!(from_terrain.normal.y > 0.9, "{:?}", from_terrain.normal);
    assert!(from_block.normal.y < -0.9, "{:?}", from_block.normal);
    assert!(from_terrain.point.y > 45.5 && from_terrain.point.y < 47.0);
    let max_area = all
        .iter()
        .filter(|s| s.part0 == terrain && s.part1 == block)
        .map(|s| s.area)
        .fold(0.0, f32::max);
    assert!(max_area > 0.1, "{max_area} from {all:?}");
    assert!(position(&dom, block).y > 46.0);
}

#[test]
fn moving_a_spinning_cylinder_across_the_floor_center_reverses_its_roll() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    part(&mut dom, -Vec3::Y * 0.5, Vec3::new(400.0, 1.0, 60.0), true);
    let wheels = [-20.0, 20.0].map(|x| {
        let wheel = part(&mut dom, Vec3::new(x, 2.0, 0.0), Vec3::splat(4.0), false);
        set(&mut dom, wheel, "Shape", Value::Enum(2));
        wheel
    });
    run(&mut physics, &mut dom, 2.0);
    for wheel in wheels {
        set(
            &mut dom,
            wheel,
            "AssemblyAngularVelocity",
            v3(0.0, 2.0, 0.0),
        );
    }
    run(&mut physics, &mut dom, 0.05);
    let [left, right] =
        wheels.map(|w| dom.vector3_property(w, "AssemblyLinearVelocity").unwrap().z);
    assert!(
        left > 0.05 && (left + right).abs() < 0.01,
        "{left}, {right}"
    );
}

#[test]
fn a_cylinder_spun_fast_on_a_flat_floor_loses_most_of_its_spin() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    part(&mut dom, -Vec3::Y * 0.5, Vec3::new(500.0, 1.0, 500.0), true);
    let wheel = part(&mut dom, Vec3::new(75.0, 2.0, 0.0), Vec3::splat(4.0), false);
    set(&mut dom, wheel, "Shape", Value::Enum(2));
    run(&mut physics, &mut dom, 2.0);
    set(
        &mut dom,
        wheel,
        "AssemblyAngularVelocity",
        v3(0.0, 10.0, 0.0),
    );
    run(&mut physics, &mut dom, 0.5);
    let left = dom
        .vector3_property(wheel, "AssemblyAngularVelocity")
        .unwrap();
    assert!(left.length() < 1.5, "{left}");
}

#[test]
fn a_cylinder_at_rest_on_a_flat_floor_stays_there() {
    for (size, x) in [
        (Vec3::new(1.0, 4.0, 4.0), 0.0f32),
        (Vec3::new(1.0, 2.0, 2.0), 3.3),
        (Vec3::new(1.0, 6.0, 6.0), 0.0),
        (Vec3::new(4.0, 4.0, 4.0), 3.3),
    ] {
        let mut dom = Dom::new();
        let mut physics = Physics::new();
        part(
            &mut dom,
            Vec3::new(0.0, -0.5, 0.0),
            Vec3::new(400.0, 1.0, 400.0),
            true,
        );
        let start = Vec3::new(x, size.y * 0.5, x * 2.0);
        let p = part(&mut dom, start, size, false);
        let shapes = dom.database().enum_by_name("PartType").unwrap();
        let cylinder = shapes
            .items
            .iter()
            .find(|(n, _)| *n == "Cylinder")
            .unwrap()
            .1;
        set(&mut dom, p, "Shape", Value::Enum(cylinder));
        run(&mut physics, &mut dom, 3.0);
        let speed = dom
            .vector3_property(p, "AssemblyLinearVelocity")
            .map_or(0.0, Vec3::length);
        let at = dom.cframe_property(p, "CFrame").unwrap().position;
        let drift = Vec3::new(at.x - start.x, 0.0, at.z - start.z).length();
        assert!(
            speed < 0.0005 && drift < 0.05,
            "{size} at {x}: speed {speed}, drift {drift}"
        );
    }
}

#[test]
fn free_wheels_stay_still_on_a_long_floor() {
    let mut dom = Dom::new();
    let mut physics = Physics::new();
    part(
        &mut dom,
        Vec3::new(0.0, -0.5, 0.0),
        Vec3::new(60.0, 1.0, 1200.0),
        true,
    );
    let at = Vec3::new(0.0, 2.0, 0.0);
    let chassis = part(&mut dom, at, Vec3::new(4.0, 1.0, 14.0), false);
    let shapes = dom.database().enum_by_name("PartType").unwrap();
    let cylinder = shapes
        .items
        .iter()
        .find(|(n, _)| *n == "Cylinder")
        .unwrap()
        .1;
    let along = |position| CFrame {
        position,
        rotation: Mat3::from_rotation_y(std::f32::consts::FRAC_PI_2),
    };
    for (x, z) in [(-1.0, -6.0), (1.0, -6.0), (-1.0, 6.0), (1.0, 6.0)] {
        let place = at + Vec3::new(3.5 * x, 0.0, z);
        let wheel = part(&mut dom, place, Vec3::new(1.0, 4.0, 4.0), false);
        set(&mut dom, wheel, "Shape", Value::Enum(cylinder));
        child(
            &mut dom,
            "Rotate",
            chassis,
            &[
                ("Part0", Value::Ref(Some(chassis.to_ref()))),
                ("Part1", Value::Ref(Some(wheel.to_ref()))),
                ("C0", Value::CFrame(along(Vec3::new(3.0 * x, 0.0, z)))),
                ("C1", Value::CFrame(along(Vec3::new(-0.5 * x, 0.0, 0.0)))),
            ],
        );
    }
    run(&mut physics, &mut dom, 8.0);
    let speed = dom
        .vector3_property(chassis, "AssemblyLinearVelocity")
        .map_or(0.0, Vec3::length);
    assert!(speed < 0.0005, "{speed}");
}

#[test]
fn a_deep_overlap_ends_within_a_frame_and_a_shallow_one_stays() {
    for (edge, depth, left, other, rested, share) in [
        (2.0, 1.9, 0.05, None, false, 1.0),
        (2.0, 0.5, 0.05, None, false, 1.0),
        (2.0, 0.03, 0.03, None, false, 1.0),
        (8.0, 2.0, 0.05, Some(1.0), false, 0.5),
        (2.0, 1.0, 0.05, Some(10.0), false, 0.666),
        (2.0, 1.0, 0.05, Some(1.0), true, 1.0),
    ] {
        let mut dom = Dom::new();
        super::aligners::weightless(&mut dom);
        let size = Vec3::splat(edge);
        let at = Vec3::new(0.0, 50.0, 0.0);
        let held = part(&mut dom, at, size, other.is_none());
        if let Some(density) = other {
            custom(&mut dom, held, density, 0.0, 0.0, 0.0, 0.0);
        }
        let into = at + Vec3::X * (edge - depth);
        let apart = if rested { Vec3::X * edge } else { Vec3::ZERO };
        let free = part(&mut dom, into + apart, size, false);
        custom(&mut dom, free, 1.0, 0.0, 0.0, 0.0, 0.0);
        let mut physics = Physics::new();
        if rested {
            super::run(&mut physics, &mut dom, 1.0);
            let there = Value::CFrame(CFrame::from_position(into));
            set(&mut dom, free, "CFrame", there);
        }
        super::run(&mut physics, &mut dom, 1.0 / 60.0);
        let now = edge - (position(&dom, free).x - position(&dom, held).x);
        let speed = super::movers::velocity(&dom, free).length();
        let taken = (position(&dom, free).x - into.x) / (depth - left).max(f32::EPSILON);
        assert!((now - left).abs() < 0.015, "{edge} {depth}: {now}");
        assert!(speed < 0.5, "{edge} {depth}: {speed}");
        assert!(
            depth <= left || (taken - share).abs() < 0.03,
            "{edge} {depth} {other:?} {rested}: {taken}"
        );
        super::run(&mut physics, &mut dom, 1.0);
        let later = edge - (position(&dom, free).x - position(&dom, held).x);
        let speed = super::movers::velocity(&dom, free).length();
        assert!(
            (later - now).abs() < 0.002,
            "{edge} {depth}: {now} to {later}"
        );
        assert!(speed < 0.01, "{edge} {depth}: {speed}");
    }
}

#[test]
fn a_part_created_into_another_rests_as_deep_as_studio_leaves_it() {
    for (depth, left) in [(0.015, 0.017), (0.025, 0.027), (0.04, 0.042), (0.2, 0.0508)] {
        let mut dom = Dom::new();
        let at = Vec3::new(0.0, 50.0, 0.0);
        let held = part(&mut dom, at, Vec3::splat(2.0), true);
        let free = part(
            &mut dom,
            at + Vec3::Y * (2.0 - depth),
            Vec3::splat(2.0),
            false,
        );
        custom(&mut dom, free, 1.0, 0.3, 0.0, 1.0, 1.0);
        let mut physics = Physics::new();
        super::run(&mut physics, &mut dom, 1.0);
        let now = 2.0 - (position(&dom, free).y - position(&dom, held).y);
        assert!((now - left).abs() < 0.001, "{depth}: {now}");
    }
}

#[test]
fn a_jointed_part_freed_along_its_joint_is_parted_like_a_part() {
    for class in ["RopeConstraint", "PrismaticConstraint"] {
        let mut dom = Dom::new();
        super::aligners::weightless(&mut dom);
        let at = Vec3::new(0.0, 50.0, 0.0);
        part(&mut dom, at, Vec3::splat(2.0), true);
        let into = at + Vec3::X * 1.0;
        let hold = part(&mut dom, into + Vec3::Y * 8.0, Vec3::ONE, true);
        let free = part(&mut dom, into, Vec3::splat(2.0), false);
        custom(&mut dom, free, 1.0, 0.0, 0.0, 0.0, 0.0);
        let [a, b] = [(hold, -8.0), (free, 0.0)].map(|(parent, y)| {
            let frame = Value::CFrame(CFrame::from_position(Vec3::Y * y));
            child(&mut dom, "Attachment", parent, &[("CFrame", frame)])
        });
        child(
            &mut dom,
            class,
            free,
            &[
                ("Attachment0", Value::Ref(Some(a.to_ref()))),
                ("Attachment1", Value::Ref(Some(b.to_ref()))),
                ("Length", Value::Float32(40.0)),
            ],
        );
        let mut physics = Physics::new();
        super::run(&mut physics, &mut dom, 1.0);
        let now = position(&dom, free).x - at.x;
        let speed = super::movers::velocity(&dom, free).length();
        assert!((now - 1.95).abs() < 0.01, "{class}: {now}");
        assert!(speed < 0.01, "{class}: {speed}");
    }
}

#[test]
fn a_sunk_part_slides_on_to_the_next_floor() {
    for (rise, depth) in [(0.0, 0.2), (0.03, 0.2), (0.03, 0.04)] {
        let mut dom = Dom::new();
        let at = Vec3::new(0.0, 180.0, 0.0);
        for (x, width, top) in [(-4.0, 8.0, 0.0), (20.0, 40.0, rise)] {
            let floor = part(
                &mut dom,
                at + Vec3::new(x, top - 0.5, 0.0),
                Vec3::new(width, 1.0, 6.0),
                true,
            );
            custom(&mut dom, floor, 1.0, 0.0, 0.0, 100.0, 100.0);
        }
        let above = at + Vec3::new(-5.0, 1.0 - depth, 0.0);
        let free = part(&mut dom, above, Vec3::splat(2.0), false);
        custom(&mut dom, free, 1.0, 0.0, 0.0, 100.0, 100.0);
        let mut physics = Physics::new();
        super::run(&mut physics, &mut dom, 1.0);
        let push = v3(10.0, 0.0, 0.0);
        set(&mut dom, free, "AssemblyLinearVelocity", push);
        super::run(&mut physics, &mut dom, 1.0);
        let speed = super::movers::velocity(&dom, free).x;
        assert!(speed > 9.0, "{rise} {depth}: {speed}");
    }
}

#[test]
fn sunk_neighbors_that_only_touch_are_not_touching_parts() {
    for x in [9200.0, 10400.0] {
        let mut dom = Dom::new();
        let at = Vec3::new(x, 500.0, 9000.0);
        let floor = part(&mut dom, at, Vec3::new(40.0, 2.0, 40.0), true);
        let mut physics = Physics::new();
        super::run(&mut physics, &mut dom, 0.1);
        let mut beside = |x: f32| {
            let above = at + Vec3::new(x, 1.95, 0.0);
            part(&mut dom, above, Vec3::splat(2.0), false)
        };
        let [a, _] = [beside(-5.0), beside(-3.0)];
        super::run(&mut physics, &mut dom, 1.0);
        let touching = physics.touching_parts(&mut dom, a, false);
        assert_eq!(touching, vec![floor], "{x}");
    }
}

#[test]
fn a_freed_pair_ends_where_studio_leaves_it() {
    for (depth, held, heavier, moved) in [
        (1.0, false, 1.0, 0.475),
        (1.0, true, 1.0, 0.0),
        (0.5, false, 1.0, 0.225),
        (0.2, false, 1.0, 0.075),
        (1.0, false, 10.0, 0.6328),
    ] {
        let mut dom = Dom::new();
        super::aligners::weightless(&mut dom);
        let at = Vec3::new(0.0, 50.0, 0.0);
        let a = part(&mut dom, at, Vec3::splat(2.0), held);
        let b = part(
            &mut dom,
            at + Vec3::X * (2.0 - depth),
            Vec3::splat(2.0),
            false,
        );
        for (id, density) in [(a, 1.0), (b, heavier)] {
            custom(&mut dom, id, density, 0.0, 0.0, 0.0, 0.0);
        }
        let mut physics = Physics::new();
        super::run(&mut physics, &mut dom, 0.5);
        let left = 2.0 - (position(&dom, b).x - position(&dom, a).x);
        let went = at.x - position(&dom, a).x;
        assert!((left - 0.05).abs() < 0.001, "{depth} {held}: {left}");
        assert!((went - moved).abs() < 0.001, "{depth} {heavier}: {went}");
    }
}

#[test]
fn a_part_made_into_a_floor_keeps_the_spin_it_was_given() {
    for moved in [false, true] {
        let mut dom = Dom::new();
        let mut physics = Physics::new();
        super::aligners::weightless(&mut dom);
        let floor = part(&mut dom, Vec3::ZERO, Vec3::new(40.0, 2.0, 40.0), true);
        let made = Vec3::new(0.0, if moved { 20.0 } else { 1.5 }, 0.0);
        let block = part(&mut dom, made, Vec3::splat(2.0), false);
        for one in [floor, block] {
            custom(&mut dom, one, 1.0, 0.0, 0.0, 100.0, 1.0);
        }
        if moved {
            super::run(&mut physics, &mut dom, 0.1);
            let into = CFrame::from_position(Vec3::new(0.0, 1.5, 0.0));
            set(&mut dom, block, "CFrame", Value::CFrame(into));
        }
        let spin = Value::Vector3(rook_types::Vector3(Vec3::Y * 5.0));
        set(&mut dom, block, "AssemblyAngularVelocity", spin);
        super::run(&mut physics, &mut dom, 1.0 / 30.0);
        let left = super::movers::spin(&dom, block);
        assert!((left.y - 5.0).abs() < 0.1, "moved {moved}: {left}");
    }
}

#[test]
fn a_parted_pair_that_comes_apart_meets_again_at_its_faces() {
    let mut dom = Dom::new();
    super::aligners::weightless(&mut dom);
    let size = Vec3::splat(2.0);
    let at = Vec3::new(0.0, 50.0, 0.0);
    let held = part(&mut dom, at, size, true);
    let free = part(&mut dom, at + Vec3::X, size, false);
    let wall = part(&mut dom, at + Vec3::X * 5.0, size, true);
    custom(&mut dom, held, 1.0, 0.0, 0.0, 1.0, 100.0);
    for one in [free, wall] {
        custom(&mut dom, one, 1.0, 0.0, 1.0, 1.0, 1.0);
    }
    let away = Value::Vector3(rook_types::Vector3(Vec3::X * 4.0));
    set(&mut dom, free, "AssemblyLinearVelocity", away);
    let mut physics = Physics::new();
    super::run(&mut physics, &mut dom, 1.0);
    let depth = 2.0 - (position(&dom, free).x - position(&dom, held).x);
    assert!(depth < 0.02, "{depth}");
}

#[test]
fn several_contacts_on_one_new_body_push_it_once() {
    let slab = Vec3::new(4.0, 1.0, 4.0);
    let tiles: Vec<_> = [(-2.0, -2.0), (-2.0, 2.0), (2.0, -2.0), (2.0, 2.0)]
        .map(|(x, z)| (Vec3::new(x, 0.0, z), slab))
        .into();
    let floor = vec![(Vec3::ZERO, Vec3::new(16.0, 1.0, 8.0))];
    let wall = Vec3::new(2.0, 8.0, 8.0);
    let walls = vec![(Vec3::X * -2.5, wall), (Vec3::X * 2.8, wall)];
    let one = vec![(Vec3::Y, Vec3::new(4.0, 2.0, 4.0))];
    let row: Vec<_> = [-3.0, -1.0, 1.0, 3.0]
        .map(|x| (Vec3::new(x, 1.0, 0.0), Vec3::splat(2.0)))
        .into();
    let beam = vec![(Vec3::ZERO, Vec3::new(4.0, 2.0, 2.0))];
    let small = vec![(Vec3::ZERO, Vec3::new(8.0, 1.0, 8.0))];
    let stack: Vec<_> = [1.0, 2.5].map(|y| (Vec3::Y * y, Vec3::splat(2.0))).into();
    for (name, still, moving, welded, expected) in [
        ("tiles", tiles, one, false, vec![Vec3::Y * 1.45]),
        ("welded", floor, row, true, vec![Vec3::new(-3.0, 1.45, 0.0)]),
        ("walls", walls, beam, false, vec![Vec3::X * 0.15]),
        (
            "stack",
            small,
            stack,
            false,
            vec![Vec3::Y * 1.45, Vec3::Y * 3.4],
        ),
    ] {
        let mut dom = Dom::new();
        super::aligners::weightless(&mut dom);
        for (at, size) in still {
            part(&mut dom, at, size, true);
        }
        let parts: Vec<_> = moving
            .into_iter()
            .map(|(at, size)| part(&mut dom, at, size, false))
            .collect();
        for two in parts.windows(2).filter(|_| welded) {
            let ends = [
                ("Part0", Value::Ref(Some(two[0].to_ref()))),
                ("Part1", Value::Ref(Some(two[1].to_ref()))),
            ];
            child(&mut dom, "WeldConstraint", two[0], &ends);
        }
        let mut physics = Physics::new();
        super::run(&mut physics, &mut dom, 1.0 / 60.0);
        for (&part, expected) in parts.iter().zip(expected) {
            let at = position(&dom, part);
            assert!((at - expected).length() < 0.05, "{name}: {at}");
        }
    }
}

type Floors<'a> = &'a [(Vec3, Vec3)];

type Run<'a> = (
    &'a str,
    Floors<'a>,
    &'a Mover,
    Option<f32>,
    Vec3,
    Vec3,
    Vec3,
    f64,
);

enum Mover {
    Cube,
    Ball,
    Wheel,
}

/// Where a mover sent at `velocity` over floors whose tops are at 0.5 is
/// after `seconds`, and how far it has tipped, in degrees.
fn slide(
    floors: &[(Vec3, Vec3)],
    mover: &Mover,
    friction: Option<f32>,
    start: Vec3,
    velocity: Vec3,
    belt: Vec3,
    seconds: f64,
) -> (Vec3, f32) {
    let mut dom = Dom::new();
    let v = |v| Value::Vector3(rook_types::Vector3(v));
    let parts: Vec<InstanceId> = floors
        .iter()
        .map(|&(at, size)| part(&mut dom, at, size, true))
        .collect();
    let moving = block(&mut dom, start, false);
    if let Mover::Ball = mover {
        set(&mut dom, moving, "Shape", Value::Enum(0));
    }
    if let Mover::Wheel = mover {
        let e = dom.database().enum_by_name("PartType").unwrap();
        let cylinder = e.items.iter().find(|(n, _)| *n == "Cylinder").unwrap().1;
        set(&mut dom, moving, "Shape", Value::Enum(cylinder));
        let across = CFrame {
            position: start,
            rotation: Mat3::from_rotation_y(std::f32::consts::FRAC_PI_2),
        };
        set(&mut dom, moving, "CFrame", Value::CFrame(across));
    }
    if let Some(friction) = friction {
        for &id in parts.iter().chain([&moving]) {
            custom(&mut dom, id, 1.0, friction, 0.0, 100.0, 100.0);
        }
    }
    let mut physics = Physics::new();
    run(&mut physics, &mut dom, 1.0);
    for &id in &parts {
        set(&mut dom, id, "AssemblyLinearVelocity", v(belt));
    }
    set(&mut dom, moving, "AssemblyLinearVelocity", v(velocity));
    run(&mut physics, &mut dom, seconds);
    let end = dom.cframe_property(moving, "CFrame").unwrap();
    let tilt = if let Mover::Cube = mover {
        end.rotation.y_axis.y.clamp(-1.0, 1.0).acos().to_degrees()
    } else {
        0.0
    };
    (end.position, tilt)
}

#[test]
fn a_body_crosses_from_one_floor_to_the_next_as_over_one_floor() {
    let slab = |x: f32, z: f32, w: f32, d: f32| (Vec3::new(x, 0.0, z), Vec3::new(w, 1.0, d));
    let long = [slab(0.0, 0.0, 40.0, 40.0)];
    let halves_x = [slab(-10.0, 0.0, 20.0, 40.0), slab(10.0, 0.0, 20.0, 40.0)];
    let halves_z = [slab(0.0, -10.0, 40.0, 20.0), slab(0.0, 10.0, 40.0, 20.0)];
    let quarters = [
        slab(-10.0, -10.0, 20.0, 20.0),
        slab(10.0, -10.0, 20.0, 20.0),
        slab(-10.0, 10.0, 20.0, 20.0),
        slab(10.0, 10.0, 20.0, 20.0),
    ];
    let tiles: Vec<_> = (0..10)
        .map(|i| slab(-18.0 + 4.0 * i as f32, 0.0, 4.0, 40.0))
        .collect();
    let x = |speed| Vec3::new(speed, 0.0, 0.0);
    let z = |speed| Vec3::new(0.0, 0.0, speed);
    let both = |speed: f32| Vec3::new(speed, 0.0, speed) * std::f32::consts::FRAC_1_SQRT_2;
    let (cube, ball, wheel) = (Mover::Cube, Mover::Ball, Mover::Wheel);
    let (slick, default) = (Some(0.0), None);
    let still = Vec3::ZERO;
    let at = Vec3::new(-3.0, 1.5, 0.0);
    let beside = Vec3::new(0.0, 1.5, -3.0);
    let corner = Vec3::new(-3.0, 1.5, -2.5);
    let near = Vec3::new(-1.5, 1.5, 0.0);
    #[rustfmt::skip]
    let rows: [Run; 11] = [
        ("slick at 10", &halves_x, &cube, slick, at, x(10.0), still, 0.6),
        ("slick at 40", &halves_x, &cube, slick, at, x(40.0), still, 0.25),
        ("default friction at 10", &halves_x, &cube, default, near, x(10.0), still, 0.6),
        ("default friction at 40", &halves_x, &cube, default, at, x(40.0), still, 0.25),
        ("along z", &halves_z, &cube, slick, beside, z(10.0), still, 0.6),
        ("diagonally", &quarters, &cube, slick, corner, both(14.0), still, 0.6),
        ("4 stud tiles", &tiles, &cube, slick, at, x(10.0), still, 1.0),
        ("ball", &halves_x, &ball, default, at, x(10.0), still, 0.6),
        ("wheel", &halves_x, &wheel, default, at, x(10.0), still, 0.6),
        ("wheel on tiles", &tiles, &wheel, default, at, x(20.0), still, 0.6),
        ("carried by the floors", &halves_x, &cube, default, at, still, x(10.0), 0.8),
    ];
    for (name, floors, mover, friction, start, velocity, belt, seconds) in rows {
        let whole = slide(&long, mover, friction, start, velocity, belt, seconds);
        let parted = slide(floors, mover, friction, start, velocity, belt, seconds);
        let off = if let Mover::Cube = mover { 0.1 } else { 0.2 };
        assert!(
            parted.0.distance(whole.0) < off && (parted.1 - whole.1).abs() < 2.0,
            "{name}: {parted:?} against {whole:?}"
        );
    }

    let low_step = [
        slab(-10.0, 0.0, 20.0, 40.0),
        (Vec3::new(10.0, 0.03, 0.0), Vec3::new(20.0, 1.0, 40.0)),
    ];
    let (end, tilt) = slide(&low_step, &cube, slick, at, x(10.0), still, 0.6);
    assert!(end.x > 2.5 && tilt < 10.0, "a 0.03 step: {end} {tilt}");

    let high_step = [
        slab(-10.0, 0.0, 20.0, 40.0),
        (Vec3::new(10.0, 0.5, 0.0), Vec3::new(20.0, 1.0, 40.0)),
    ];
    let wall = [
        long[0],
        (Vec3::new(1.0, 2.5, 0.0), Vec3::new(2.0, 4.0, 40.0)),
    ];
    let pane = [
        long[0],
        (Vec3::new(0.05, 2.5, 0.0), Vec3::new(0.1, 4.0, 40.0)),
    ];
    let stopped: [(&str, Floors, f32); 3] = [
        ("a 0.5 step", &high_step, 10.0),
        ("a wall", &wall, 40.0),
        ("a thin wall", &pane, 100.0),
    ];
    for (name, floors, speed) in stopped {
        let (end, _) = slide(floors, &cube, slick, at, x(speed), still, 0.3);
        assert!(end.x < -0.8, "{name}: {end}");
    }
}

#[test]
fn a_light_cube_holds_a_heavy_one_as_firmly_as_in_studio() {
    for (density, under_floor, between) in [(10.0, 0.055, 0.06), (100.0, 0.065, 0.1)] {
        let mut dom = Dom::new();
        let mut physics = Physics::new();
        floor(&mut dom);
        let under = block(&mut dom, Vec3::new(0.0, 1.5, 0.0), false);
        let load = block(&mut dom, Vec3::new(0.0, 3.5, 0.0), false);
        for (id, density) in [(under, 1.0), (load, density)] {
            custom(&mut dom, id, density, 0.3, 0.0, 1.0, 1.0);
        }
        super::run(&mut physics, &mut dom, 2.0);
        let (low, high) = (position(&dom, under).y, position(&dom, load).y);
        assert!(1.5 - low < under_floor, "{density}: {}", 1.5 - low);
        let sunk = 2.0 - (high - low);
        assert!(sunk < between, "{density}: {sunk}");
        let speed = super::movers::velocity(&dom, load).length();
        assert!(speed < 0.05, "{density}: {speed}");
    }
}

#[test]
fn a_part_freed_on_a_socket_swings_out_of_a_wall_as_in_studio() {
    for (depth, x, y) in [(0.2, 0.199, 0.005), (1.0, 1.205, 0.186)] {
        let mut dom = Dom::new();
        super::aligners::weightless(&mut dom);
        let at = Vec3::new(0.0, 50.0, 0.0);
        part(&mut dom, at, Vec3::splat(2.0), true);
        let into = at + Vec3::X * (2.0 - depth);
        let hold = part(&mut dom, into + Vec3::Y * 8.0, Vec3::ONE, true);
        let free = part(&mut dom, into, Vec3::splat(2.0), false);
        custom(&mut dom, free, 1.0, 0.0, 0.0, 1.0, 1.0);
        let [a, b] = [(hold, -4.0), (free, 4.0)].map(|(parent, y)| {
            let frame = Value::CFrame(CFrame::from_position(Vec3::Y * y));
            child(&mut dom, "Attachment", parent, &[("CFrame", frame)])
        });
        let ends = [
            ("Attachment0", Value::Ref(Some(a.to_ref()))),
            ("Attachment1", Value::Ref(Some(b.to_ref()))),
        ];
        child(&mut dom, "BallSocketConstraint", free, &ends);
        let mut physics = Physics::new();
        super::run(&mut physics, &mut dom, 0.5);
        let moved = position(&dom, free) - into;
        let speed = super::movers::velocity(&dom, free).length();
        assert!(
            (moved - Vec3::new(x, y, 0.0)).length() < 0.003,
            "{depth}: {moved}"
        );
        assert!(speed < 0.01, "{depth}: {speed}");
    }
}

#[test]
fn a_resting_support_wakes_on_impact_or_when_its_floor_leaves() {
    for (offset, density, speed, wakes) in [
        (0.0, 100.0, 0.0, false),
        (3.0, 10.0, 0.0, false),
        (3.0, 100.0, 0.0, true),
        (3.0, 1.0, 3.0, true),
    ] {
        let mut dom = Dom::new();
        let mut physics = Physics::new();
        let ground = part(&mut dom, Vec3::ZERO, Vec3::new(3.0, 1.0, 4.0), true);
        let plank = part(&mut dom, Vec3::Y * 0.75, Vec3::new(8.0, 0.5, 2.0), false);
        custom(&mut dom, plank, 1.0, 0.5, 0.0, 1.0, 1.0);
        super::run(&mut physics, &mut dom, 1.5);
        assert!(physics.sleeps(plank));
        let rest = position(&dom, plank);
        let load = block(&mut dom, rest + Vec3::new(offset, 1.25, 0.0), false);
        custom(&mut dom, load, density, 0.5, 0.0, 1.0, 1.0);
        set(
            &mut dom,
            load,
            "AssemblyLinearVelocity",
            v3(0.0, -speed, 0.0),
        );
        super::run(&mut physics, &mut dom, 1.0);
        let end = position(&dom, plank);
        if wakes {
            assert!(end.y < rest.y - 0.1, "{density} {speed} {end}");
        } else {
            assert_eq!(rest, end, "{density} {speed}");
            let sunk = rest.y + 1.25 - position(&dom, load).y;
            assert!(sunk < 0.07, "{density} {speed} {sunk}");
            assert!(offset > 0.0 || sunk > 0.04, "{density} {speed} {sunk}");
            set(&mut dom, ground, "Anchored", Value::Bool(false));
            super::run(&mut physics, &mut dom, 0.2);
            assert!(position(&dom, plank).y < rest.y - 1.0);
            assert!(position(&dom, load).y < rest.y);
        }
    }
}
