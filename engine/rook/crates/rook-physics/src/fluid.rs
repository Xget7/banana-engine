use glam::Vec3;
use rook_dom::{Dom, InstanceId};
use rook_types::{CFrame, PartShape};

use crate::assembly::Assembly;

pub const SEA_LEVEL_AIR_DENSITY: f32 = 0.00129;

const DRAG_COEFFICIENT: f32 = 1.2;

const DENSITY_SCALE_HEIGHT: f32 = 100_000.0;

const CYLINDER_SIDES: u32 = 23;

const BALL_DRAG: f32 = 2.060_54;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FluidForce {
    pub force: Vec3,
    pub torque: Vec3,
    pub center_of_pressure: Vec3,
}

pub fn air_density(dom: &Dom, altitude: f32) -> f32 {
    let base = dom
        .find_service("Workspace")
        .and_then(|ws| dom.float_property(ws, "AirDensity"))
        .unwrap_or(SEA_LEVEL_AIR_DENSITY);
    if !base.is_finite() || base <= 0.0 {
        return 0.0;
    }
    if altitude > 0.0 {
        base * 0.05f32.powf(altitude / DENSITY_SCALE_HEIGHT)
    } else {
        base
    }
}

pub fn wind(dom: &Dom) -> Vec3 {
    dom.find_service("Workspace")
        .and_then(|ws| dom.vector3_property(ws, "GlobalWind"))
        .unwrap_or(Vec3::ZERO)
}

pub fn evaluate_part(
    dom: &Dom,
    part: InstanceId,
    linear: Vec3,
    angular: Vec3,
    cframe: CFrame,
) -> FluidForce {
    if !cframe.position.is_finite() || !cframe.rotation.is_finite() {
        return FluidForce::default();
    }
    let assembly = Assembly::of(dom, part);
    let members = match &assembly {
        Some(assembly) => assembly
            .members
            .iter()
            .map(|member| (member.part, member.offset))
            .collect(),
        None => vec![(part, CFrame::IDENTITY)],
    };
    let own = assembly
        .and_then(|assembly| assembly.offset_of(part))
        .unwrap_or(CFrame::IDENTITY);
    let root = cframe * own.inverse();
    let mut bodies = Vec::new();
    let (mut weighted, mut volume) = (Vec3::ZERO, 0.0);
    for (member, offset) in members {
        let Some(size) = dom.vector3_property(member, "Size") else {
            continue;
        };
        if !size.is_finite() || size.min_element() <= 0.0 {
            continue;
        }
        let pose = if member == part {
            cframe
        } else {
            root * offset
        };
        let shape = crate::part_shape(dom, member);
        let center = pose.position + pose.rotation * (size * centroid(shape));
        weighted += center * shape.volume(size);
        volume += shape.volume(size);
        if dom
            .bool_property(member, "EnableFluidForces")
            .unwrap_or(true)
        {
            let velocity = linear + angular.cross(pose.position - cframe.position);
            let (force, torque) = drag(dom, shape, size, velocity, angular, pose);
            bodies.push((force, torque, center));
        }
    }
    if bodies.is_empty() {
        return FluidForce::default();
    }
    let center = weighted / volume;
    let (mut force, mut torque) = (Vec3::ZERO, Vec3::ZERO);
    for (part_force, part_torque, part_center) in bodies {
        force += part_force;
        torque += part_torque + (part_center - center).cross(part_force);
    }
    let across = force.cross(torque);
    let (turning, spread) = (torque.length_squared(), across.length_squared());
    let center_of_pressure = if !force.is_finite() {
        Vec3::NAN
    } else if force.length_squared() > 1e-12
        && turning > 1e-10
        && spread > 1e-6 * turning * force.length_squared()
    {
        cframe.position + across * (turning / spread)
    } else {
        cframe.position
    };
    FluidForce {
        force,
        torque,
        center_of_pressure,
    }
}

fn centroid(shape: PartShape) -> Vec3 {
    match shape {
        PartShape::Wedge => Vec3::new(0.0, -1.0 / 6.0, 1.0 / 6.0),
        PartShape::CornerWedge => Vec3::new(0.125, -0.25, -0.125),
        PartShape::Block | PartShape::Cylinder | PartShape::Ball => Vec3::ZERO,
    }
}

fn surfaces(shape: PartShape, size: Vec3) -> Vec<(Vec3, Vec3)> {
    if let Some(faces) = shape.faces() {
        return faces
            .iter()
            .map(|face| {
                let corners: Vec<Vec3> = face.iter().map(|&corner| corner * size).collect();
                let area = corners
                    .iter()
                    .zip(corners.iter().cycle().skip(1))
                    .map(|(a, b)| a.cross(*b) * 0.5)
                    .sum();
                (area, corners.iter().sum::<Vec3>() / corners.len() as f32)
            })
            .collect();
    }
    let extent = shape.extent(size);
    let (half, radius) = (extent.x * 0.5, extent.y * 0.5);
    let step = std::f32::consts::TAU / CYLINDER_SIDES as f32;
    let width = 2.0 * radius * (step * 0.5).sin();
    let cap = 0.5 * CYLINDER_SIDES as f32 * radius * radius * step.sin();
    let mut surfaces = vec![
        (Vec3::X * cap, Vec3::X * half),
        (Vec3::NEG_X * cap, Vec3::NEG_X * half),
    ];
    surfaces.extend((0..CYLINDER_SIDES).map(|side| {
        let angle = (side as f32 + 0.5) * step;
        let normal = Vec3::new(0.0, angle.cos(), angle.sin());
        (
            normal * width * extent.x,
            normal * radius * (step * 0.5).cos(),
        )
    }));
    surfaces
}

fn drag(
    dom: &Dom,
    shape: PartShape,
    size: Vec3,
    velocity: Vec3,
    angular: Vec3,
    cframe: CFrame,
) -> (Vec3, Vec3) {
    let density = air_density(dom, cframe.position.y);
    if density == 0.0 {
        return (Vec3::ZERO, Vec3::ZERO);
    }
    let local = cframe.rotation.transpose() * velocity;
    let pressure = -density * velocity.length();
    let (mut force, mut torque) = (Vec3::ZERO, Vec3::ZERO);
    if shape == PartShape::Ball {
        let radius = shape.extent(size).x * 0.5;
        force = local * (BALL_DRAG * radius * radius);
    } else {
        let center = size * centroid(shape);
        for (area, at) in surfaces(shape, size) {
            let Some(normal) = area.try_normalize() else {
                continue;
            };
            let push = area * (0.5 * normal.dot(local));
            force += push;
            torque += (at - center).cross(push);
        }
    }
    let mut force = cframe.rotation * (force * pressure);
    let mut torque = cframe.rotation * (torque * pressure);
    if angular == Vec3::ZERO || shape == PartShape::Ball {
        return (force, torque);
    }
    let half = size * 0.5;
    const SAMPLES: [f32; 3] = [-2.0 / 3.0, 0.0, 2.0 / 3.0];
    for axis in 0..3 {
        for sign in [1.0f32, -1.0] {
            let mut local_normal = Vec3::ZERO;
            local_normal[axis] = sign;
            let (ta, tb) = ((axis + 1) % 3, (axis + 2) % 3);
            let (a, b) = (size[ta], size[tb]);
            let area = a * b / (SAMPLES.len() * SAMPLES.len()) as f32;
            let mut local_center = Vec3::ZERO;
            local_center[axis] = half[axis] * sign;
            let world_normal = cframe.rotation * local_normal;
            for sa in SAMPLES {
                for sb in SAMPLES {
                    let mut point = local_center;
                    point[ta] = half[ta] * sa;
                    point[tb] = half[tb] * sb;
                    let offset = cframe.rotation * point;
                    let relative = velocity + angular.cross(offset);
                    let normal_speed = relative.dot(world_normal).max(0.0);
                    let translation = velocity.dot(world_normal).max(0.0);
                    let delta = (normal_speed - translation) * (normal_speed + translation);
                    let f = -world_normal * (0.5 * density * DRAG_COEFFICIENT * area * delta);
                    force += f;
                    torque += offset.cross(f);
                }
            }
        }
    }
    (force, torque)
}

fn fluid_forces_enabled(dom: &Dom) -> bool {
    let Some(ws) = dom.find_service("Workspace") else {
        return false;
    };
    matches!(
        dom.enum_item_property(ws, "FluidForces"),
        Some("Experimental" | "Enabled")
    )
}

pub fn evaluate_parent(dom: &Dom, sensor: InstanceId) -> Option<FluidForce> {
    let part = dom.parent(sensor).filter(|&p| dom.is_a(p, "BasePart"))?;
    if !fluid_forces_enabled(dom) {
        return Some(FluidForce::default());
    }
    let cframe = dom
        .cframe_property(part, "CFrame")
        .unwrap_or(CFrame::IDENTITY);
    let linear = dom
        .vector3_property(part, "AssemblyLinearVelocity")
        .unwrap_or(Vec3::ZERO);
    let angular = dom
        .vector3_property(part, "AssemblyAngularVelocity")
        .unwrap_or(Vec3::ZERO);
    Some(evaluate_part(
        dom,
        part,
        linear - wind(dom),
        angular,
        cframe,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rook_types::{Value, Vector3};

    fn setup() -> (Dom, InstanceId) {
        let mut dom = Dom::new();
        let ws = dom.get_service("Workspace").unwrap();
        let part = dom.create_by_name("Part").unwrap();
        dom.set_property_by_name(part, "Size", Value::Vector3(Vector3(Vec3::splat(2.0))))
            .unwrap();
        dom.set_parent(part, Some(ws)).unwrap();
        (dom, part)
    }

    #[test]
    fn density_is_sea_level_below_and_decays_to_five_percent() {
        let (mut dom, part) = setup();
        let ws = dom.get_service("Workspace").unwrap();
        let property = dom.float_property(ws, "AirDensity").unwrap();
        let base = air_density(&dom, 0.0);
        assert!(base > 0.0, "{base}");
        assert!((base - property).abs() < 1e-6, "{base} != {property}");
        assert_eq!(air_density(&dom, -100.0), base);
        let high = air_density(&dom, 100_000.0);
        assert!((high - base * 0.05).abs() < base * 1e-4, "{high}");
        dom.set_property_by_name(ws, "AirDensity", Value::Float32(0.002))
            .unwrap();
        assert!((air_density(&dom, 0.0) - 0.002).abs() < 1e-7);
        let zero = evaluate_part(&dom, part, Vec3::ZERO, Vec3::ZERO, CFrame::IDENTITY);
        assert_eq!(zero, FluidForce::default());
    }

    #[test]
    fn sensor_outputs_follow_fluid_force_enablement() {
        let (mut dom, part) = setup();
        let sensor = dom.create_by_name("FluidForceSensor").unwrap();
        dom.set_parent(sensor, Some(part)).unwrap();
        dom.set_property_by_name(
            part,
            "AssemblyLinearVelocity",
            Value::Vector3(Vector3(Vec3::new(10.0, 0.0, 0.0))),
        )
        .unwrap();
        let manual = evaluate_part(
            &dom,
            part,
            Vec3::new(10.0, 0.0, 0.0),
            Vec3::ZERO,
            CFrame::IDENTITY,
        );
        assert!(manual.force.x < 0.0, "{manual:?}");
        assert_eq!(evaluate_parent(&dom, sensor), Some(FluidForce::default()));
        let ws = dom.get_service("Workspace").unwrap();
        dom.set_property_by_name(ws, "FluidForces", Value::Enum(1))
            .unwrap();
        let enabled = evaluate_parent(&dom, sensor).unwrap();
        assert!(enabled.force.x < 0.0, "{enabled:?}");
        dom.set_property_by_name(part, "EnableFluidForces", Value::Bool(false))
            .unwrap();
        assert_eq!(evaluate_parent(&dom, sensor), Some(FluidForce::default()));
    }

    #[test]
    fn windward_face_drag_opposes_motion_and_scales_with_speed_squared() {
        let (dom, part) = setup();
        let moving = evaluate_part(
            &dom,
            part,
            Vec3::new(10.0, 0.0, 0.0),
            Vec3::ZERO,
            CFrame::IDENTITY,
        );
        let expected = -0.48;
        assert!((moving.force.x - expected).abs() < 1e-5, "{moving:?}");
        assert!(moving.force.y == 0.0 && moving.force.z == 0.0);
        assert!(moving.torque.length() < 1e-6);
        assert!(moving.center_of_pressure.length() < 1e-6);
        let slower = evaluate_part(
            &dom,
            part,
            Vec3::new(5.0, 0.0, 0.0),
            Vec3::ZERO,
            CFrame::IDENTITY,
        );
        assert!((moving.force.x / slower.force.x - 4.0).abs() < 1e-4);
        let turned = CFrame::angles(0.0, std::f32::consts::PI / 6.0, 0.0);
        let rotated = evaluate_part(&dom, part, Vec3::new(10.0, 0.0, 0.0), Vec3::ZERO, turned);
        assert!(rotated.force.distance(moving.force) < 1e-5);
    }

    #[test]
    fn box_translation_uses_local_face_areas_and_world_pressure_center() {
        let (mut dom, part) = setup();
        dom.set_property_by_name(
            part,
            "Size",
            Value::Vector3(Vector3(Vec3::new(3.0, 5.0, 7.0))),
        )
        .unwrap();
        let mut pose = CFrame::IDENTITY;
        pose.position = Vec3::new(20.0, -5.0, 30.0);
        let diagonal = evaluate_part(&dom, part, Vec3::new(2.0, -3.0, 6.0), Vec3::ZERO, pose);
        assert!(diagonal.force.distance(Vec3::new(-0.588, 0.5292, -0.756)) < 1e-5);
        assert_eq!(diagonal.center_of_pressure, pose.position);
        pose.rotation = CFrame::angles(0.0, std::f32::consts::FRAC_PI_4, 0.0).rotation;
        let rotated = evaluate_part(&dom, part, Vec3::X * 10.0, Vec3::ZERO, pose);
        assert!(rotated.force.distance(Vec3::new(-3.0, 0.0, 1.2)) < 1e-5);
        assert_eq!(rotated.torque, Vec3::ZERO);
    }

    #[test]
    fn wind_moves_stationary_part_and_spin_produces_restoring_torque() {
        let (mut dom, part) = setup();
        let ws = dom.get_service("Workspace").unwrap();
        let sensor = dom.create_by_name("FluidForceSensor").unwrap();
        dom.set_parent(sensor, Some(part)).unwrap();
        dom.set_property_by_name(ws, "FluidForces", Value::Enum(1))
            .unwrap();
        dom.set_property_by_name(
            ws,
            "GlobalWind",
            Value::Vector3(Vector3(Vec3::new(10.0, 0.0, 0.0))),
        )
        .unwrap();
        let still = evaluate_parent(&dom, sensor).unwrap();
        assert!(still.force.x > 0.0, "{still:?}");
        dom.set_property_by_name(ws, "GlobalWind", Value::Vector3(Vector3(Vec3::ZERO)))
            .unwrap();
        let spinning = evaluate_part(
            &dom,
            part,
            Vec3::ZERO,
            Vec3::new(0.0, 5.0, 0.0),
            CFrame::IDENTITY,
        );
        assert!(spinning.torque.y < 0.0, "{spinning:?}");
    }

    #[test]
    fn measured_pure_spin_torque_matches_printed_studio_control() {
        let (dom, part) = setup();
        let spinning = evaluate_part(
            &dom,
            part,
            Vec3::ZERO,
            Vec3::new(0.0, 5.0, 0.0),
            CFrame::IDENTITY,
        );
        assert!(spinning.force.length() < 1e-6, "{spinning:?}");
        assert!((spinning.torque.x).abs() < 1e-6, "{spinning:?}");
        assert!(
            ((spinning.torque.y * 1000.0).round() / 1000.0 + 0.028).abs() < 1e-6,
            "{spinning:?}"
        );
        assert!((spinning.torque.z).abs() < 1e-6, "{spinning:?}");
        assert_eq!(spinning.center_of_pressure, Vec3::ZERO);
    }

    #[test]
    fn measured_translation_controls_match_studio_to_four_decimals() {
        let (mut dom, part) = setup();
        let set_size = |dom: &mut Dom, size: Vec3| {
            dom.set_property_by_name(part, "Size", Value::Vector3(Vector3(size)))
                .unwrap();
        };
        let check = |dom: &Dom, velocity: Vec3, pose: CFrame, expected: Vec3| {
            let result = evaluate_part(dom, part, velocity, Vec3::ZERO, pose);
            assert!(
                result.force.distance(expected) < 1e-4,
                "{result:?} expected {expected:?}"
            );
            assert_eq!(result.torque, Vec3::ZERO);
            assert_eq!(result.center_of_pressure, pose.position);
        };
        let yaw = |angle: f32| CFrame::angles(0.0, angle, 0.0);
        set_size(&mut dom, Vec3::splat(2.0));
        check(
            &dom,
            Vec3::X * 10.0,
            CFrame::IDENTITY,
            Vec3::new(-0.48, 0.0, 0.0),
        );
        check(
            &dom,
            Vec3::X * 5.0,
            CFrame::IDENTITY,
            Vec3::new(-0.12, 0.0, 0.0),
        );
        check(
            &dom,
            Vec3::X * -20.0,
            CFrame::IDENTITY,
            Vec3::new(1.92, 0.0, 0.0),
        );
        check(
            &dom,
            Vec3::new(6.0, 8.0, 0.0),
            CFrame::IDENTITY,
            Vec3::new(-0.288, -0.384, 0.0),
        );
        set_size(&mut dom, Vec3::new(6.0, 2.0, 2.0));
        check(
            &dom,
            Vec3::Y * 10.0,
            CFrame::IDENTITY,
            Vec3::new(0.0, -1.44, 0.0),
        );
        set_size(&mut dom, Vec3::new(2.0, 4.0, 3.0));
        check(
            &dom,
            Vec3::X * 10.0,
            yaw(std::f32::consts::FRAC_PI_2),
            Vec3::new(-0.96, 0.0, 0.0),
        );
        set_size(&mut dom, Vec3::new(3.0, 5.0, 7.0));
        let mut pose = yaw(std::f32::consts::FRAC_PI_4);
        pose.position = Vec3::new(20.0, -5.0, 30.0);
        check(
            &dom,
            Vec3::new(3.0, 0.0, 4.0),
            pose,
            Vec3::new(-0.21, 0.0, -0.42),
        );
        check(&dom, Vec3::Y * 10.0, pose, Vec3::new(0.0, -2.52, 0.0));
        check(&dom, Vec3::X * 10.0, pose, Vec3::new(-3.0, 0.0, 1.2));
        let mut unrotated = CFrame::IDENTITY;
        unrotated.position = pose.position;
        check(
            &dom,
            Vec3::new(2.0, -3.0, 6.0),
            unrotated,
            Vec3::new(-0.588, 0.5292, -0.756),
        );
    }

    fn shaped(shape: u32, class: &str, size: Vec3) -> (Dom, InstanceId) {
        let mut dom = Dom::new();
        let ws = dom.get_service("Workspace").unwrap();
        let part = dom.create_by_name(class).unwrap();
        if class == "Part" {
            dom.set_property_by_name(part, "Shape", Value::Enum(shape))
                .unwrap();
        }
        dom.set_property_by_name(part, "Size", Value::Vector3(Vector3(size)))
            .unwrap();
        dom.set_parent(part, Some(ws)).unwrap();
        (dom, part)
    }

    fn rounded(v: Vec3) -> [f32; 3] {
        v.to_array().map(|x| (x * 100.0).round() / 100.0)
    }

    #[test]
    fn translation_drag_follows_the_shape_as_in_studio() {
        let size = Vec3::new(4.0, 6.0, 2.0);
        type Row = (u32, &'static str, Vec3, Vec3, [f32; 3], [f32; 3]);
        let rows: [Row; 11] = [
            (
                0,
                "Part",
                Vec3::splat(4.0),
                Vec3::X * 20.0,
                [-3.96, 0.0, 0.0],
                [0.0; 3],
            ),
            (
                0,
                "Part",
                Vec3::splat(4.0),
                Vec3::new(12.0, 16.0, 0.0),
                [-2.37, -3.16, 0.0],
                [0.0; 3],
            ),
            (
                2,
                "Part",
                Vec3::new(6.0, 4.0, 4.0),
                Vec3::X * 20.0,
                [-5.96, 0.0, 0.0],
                [0.0; 3],
            ),
            (
                2,
                "Part",
                Vec3::new(6.0, 4.0, 4.0),
                Vec3::Y * 20.0,
                [0.0, -9.02, 0.0],
                [0.0; 3],
            ),
            (
                2,
                "Part",
                Vec3::new(6.0, 4.0, 4.0),
                Vec3::new(12.0, 16.0, 0.0),
                [-3.57, -7.22, 0.0],
                [0.0; 3],
            ),
            (
                1,
                "WedgePart",
                size,
                Vec3::X * 20.0,
                [-2.88, 0.0, 0.0],
                [0.0; 3],
            ),
            (
                1,
                "WedgePart",
                size,
                Vec3::Y * 20.0,
                [0.0, -2.53, 1.82],
                [0.98, 0.0, 0.0],
            ),
            (
                1,
                "WedgePart",
                size,
                Vec3::Z * 20.0,
                [0.0, 1.82, -11.22],
                [-10.62, 0.0, 0.0],
            ),
            (
                1,
                "CornerWedgePart",
                size,
                Vec3::X * 20.0,
                [-2.64, 0.8, 0.0],
                [0.07, 0.22, 0.39],
            ),
            (
                1,
                "CornerWedgePart",
                size,
                Vec3::Y * 20.0,
                [0.8, -2.76, -0.91],
                [0.16, 0.09, 1.13],
            ),
            (
                1,
                "CornerWedgePart",
                size,
                Vec3::Z * 20.0,
                [0.0, -0.91, -5.61],
                [-2.27, 0.94, -0.15],
            ),
        ];
        for (shape, class, size, velocity, force, torque) in rows {
            let (dom, part) = shaped(shape, class, size);
            let got = evaluate_part(&dom, part, velocity, Vec3::ZERO, CFrame::IDENTITY);
            assert_eq!(
                (rounded(got.force), rounded(got.torque)),
                (force, torque),
                "{class} {shape} {velocity}"
            );
        }
        let (dom, part) = shaped(1, "WedgePart", size);
        let got = evaluate_part(&dom, part, Vec3::Y * 20.0, Vec3::ZERO, CFrame::IDENTITY);
        let center = got
            .center_of_pressure
            .to_array()
            .map(|x| (x * 10.0).round() / 10.0);
        assert_eq!(center, [0.0, 0.2, 0.3]);
        for (class, velocity, expected) in [
            ("WedgePart", Vec3::new(12.0, 16.0, 0.0), [0.0, 0.2, 0.3]),
            (
                "CornerWedgePart",
                Vec3::new(12.0, 16.0, 0.0),
                [-0.6, 0.3, 0.0],
            ),
        ] {
            let (dom, part) = shaped(1, class, size);
            let got = evaluate_part(&dom, part, velocity, Vec3::ZERO, CFrame::IDENTITY);
            let center = got
                .center_of_pressure
                .to_array()
                .map(|x| (x * 10.0).round() / 10.0);
            assert_eq!(center, expected, "{class}");
        }
    }

    #[test]
    fn evaluation_takes_the_given_velocity_and_reports_what_studio_reports() {
        let (mut dom, part) = shaped(1, "Part", Vec3::splat(2.0));
        let ws = dom.get_service("Workspace").unwrap();
        dom.set_property_by_name(ws, "GlobalWind", Value::Vector3(Vector3(Vec3::X * 10.0)))
            .unwrap();
        let force = |dom: &Dom, v: Vec3| evaluate_part(dom, part, v, Vec3::ZERO, CFrame::IDENTITY);
        assert_eq!(force(&dom, Vec3::ZERO).force, Vec3::ZERO);
        assert_eq!(
            rounded(force(&dom, Vec3::X * 10.0).force),
            [-0.48, 0.0, 0.0]
        );
        let nan = force(&dom, Vec3::new(f32::NAN, 0.0, 0.0));
        assert!(nan.force.is_nan() && nan.torque.is_nan() && nan.center_of_pressure.is_nan());
        dom.set_property_by_name(part, "EnableFluidForces", Value::Bool(false))
            .unwrap();
        assert_eq!(force(&dom, Vec3::X * 10.0), FluidForce::default());
    }

    #[test]
    fn evaluation_covers_the_whole_assembly() {
        let (mut dom, part) = shaped(1, "Part", Vec3::splat(2.0));
        let ws = dom.get_service("Workspace").unwrap();
        let other = dom.create_by_name("Part").unwrap();
        dom.set_property_by_name(other, "Size", Value::Vector3(Vector3(Vec3::splat(2.0))))
            .unwrap();
        let mut beside = CFrame::IDENTITY;
        beside.position = Vec3::X * 2.0;
        dom.set_property_by_name(other, "CFrame", Value::CFrame(beside))
            .unwrap();
        dom.set_parent(other, Some(ws)).unwrap();
        let weld = dom.create_by_name("Weld").unwrap();
        for (name, value) in [
            ("Part0", Value::Ref(Some(part.to_ref()))),
            ("Part1", Value::Ref(Some(other.to_ref()))),
            ("C0", Value::CFrame(beside)),
        ] {
            dom.set_property_by_name(weld, name, value).unwrap();
        }
        dom.set_parent(weld, Some(part)).unwrap();
        let got = evaluate_part(&dom, part, Vec3::Y * 10.0, Vec3::ZERO, CFrame::IDENTITY);
        assert_eq!(
            (rounded(got.force), rounded(got.torque)),
            ([0.0, -0.96, 0.0], [0.0; 3])
        );
    }
}
