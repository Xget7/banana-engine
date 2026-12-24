use glam::Vec3;
use rook_dom::{Dom, InstanceId};
use rook_types::{CFrame, PartShape};

use crate::assembly::Assembly;

pub const SEA_LEVEL_AIR_DENSITY: f32 = 0.00129;

const REFINED_AREA_SHARE: f32 = 0.095;

const SLIVER_ASPECT: f32 = 12.0;

const DENSITY_SCALE_HEIGHT: f32 = 100_000.0;

const CYLINDER_SIDES: u32 = 23;

const CYLINDER_SPIN_DRAG: f32 = 0.842_87;

const CYLINDER_SPIN_REACH: f32 = 25.0 / 32.0;

const CYLINDER_AXIAL_TORQUE: f32 = 0.006_582;

const CYLINDER_CAP_TORQUE: f32 = 0.675_97;

const CYLINDER_SIDE_TORQUE: f32 = 0.043_475;

const BALL_DRAG: f32 = 2.060_54;

const BALL_SPIN_DRAG: f32 = 0.805_8;

const BALL_SPIN_TORQUE: f32 = 0.007_944;

const BALL_TORQUE_DRAG: f32 = 1.129;

const BALL_TWIST_TORQUE: f32 = 0.001_067;

const BALL_TWIST_FORCE: f32 = 0.001_757_7;

const BALL_TWIST_DRAG: f32 = 0.607;

const BALL_TWIST: Vec3 = Vec3::new(1.0, -1.0, 0.0);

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

type Triangle = [Vec3; 3];

fn triangles(shape: PartShape, size: Vec3) -> Vec<Triangle> {
    let mut triangles = Vec::new();
    if let Some(faces) = shape.faces() {
        for face in faces {
            let corner = |index: usize| face[index] * size;
            if face.len() == 4 {
                triangles.push([corner(0), corner(1), corner(3)]);
                triangles.push([corner(1), corner(2), corner(3)]);
            } else {
                triangles.push([corner(0), corner(1), corner(2)]);
            }
        }
        return triangles;
    }
    let extent = shape.extent(size);
    let (half, radius) = (extent.x * 0.5, extent.y * 0.5);
    let step = std::f32::consts::TAU / CYLINDER_SIDES as f32;
    let rim = |side: u32, x: f32| {
        let angle = side as f32 * step;
        Vec3::new(x, radius * angle.cos(), radius * angle.sin())
    };
    for side in 0..CYLINDER_SIDES {
        let next = (side + 1) % CYLINDER_SIDES;
        triangles.push([rim(side, -half), rim(next, -half), rim(side, half)]);
        triangles.push([rim(next, -half), rim(next, half), rim(side, half)]);
        triangles.push([Vec3::X * half, rim(side, half), rim(next, half)]);
        triangles.push([Vec3::NEG_X * half, rim(next, -half), rim(side, -half)]);
    }
    triangles
}

fn area_vector([a, b, c]: Triangle) -> Vec3 {
    (b - a).cross(c - a) * 0.5
}

fn quarters([a, b, c]: Triangle) -> [Triangle; 4] {
    let (ab, bc, ca) = ((a + b) * 0.5, (b + c) * 0.5, (c + a) * 0.5);
    [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]
}

fn push_triangle(
    triangle: Triangle,
    center: Vec3,
    velocity: Vec3,
    angular: Vec3,
    density: f32,
) -> (Vec3, Vec3) {
    let area = area_vector(triangle);
    let Some(normal) = area.try_normalize() else {
        return (Vec3::ZERO, Vec3::ZERO);
    };
    let at = triangle.iter().sum::<Vec3>() / 3.0 - center;
    let flow = velocity + angular.cross(at);
    let force = normal * (-0.5 * density * area.length() * flow.length() * flow.dot(normal));
    (force, at.cross(force))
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
    let spin = cframe.rotation.transpose() * angular;
    if shape == PartShape::Ball {
        let radius = shape.extent(size).x * 0.5;
        let (force, torque) = ball_drag(radius, local, spin, density);
        return (cframe.rotation * force, cframe.rotation * torque);
    }
    if shape == PartShape::Cylinder {
        let (force, torque) = cylinder_drag(size, local, spin, density);
        return (cframe.rotation * force, cframe.rotation * torque);
    }
    let (force, torque) = surface_drag(shape, size, local, spin, density);
    (cframe.rotation * force, cframe.rotation * torque)
}

fn cylinder_drag(size: Vec3, velocity: Vec3, spin: Vec3, density: f32) -> (Vec3, Vec3) {
    let extent = PartShape::Cylinder.extent(size);
    let (length, radius) = (extent.x, extent.y * 0.5);
    let turned = surface_drag(PartShape::Cylinder, size, Vec3::ZERO, spin, density).1;
    let speed = velocity.length();
    if speed == 0.0 {
        return (Vec3::ZERO, turned);
    }
    let (force, torque) = surface_drag(PartShape::Cylinder, size, velocity, Vec3::ZERO, density);
    let (axial, across) = (spin * Vec3::X, spin * Vec3::new(0.0, 1.0, 1.0));
    let half = length * 0.5;
    let reach = radius * radius * 0.5 + CYLINDER_SPIN_REACH * half * half;
    let swept = CYLINDER_SPIN_DRAG
        * (radius * radius * axial.length_squared() + reach * across.length_squared()).sqrt();
    let along = CYLINDER_AXIAL_TORQUE * radius.powi(3) * length;
    let tumbling =
        CYLINDER_CAP_TORQUE * radius.powi(4) + CYLINDER_SIDE_TORQUE * radius * length.powi(3);
    let damping = (axial * along + across * tumbling) * (density * speed);
    (force * (1.0 + swept / speed), torque + turned - damping)
}

fn surface_drag(
    shape: PartShape,
    size: Vec3,
    local: Vec3,
    spin: Vec3,
    density: f32,
) -> (Vec3, Vec3) {
    let center = size * centroid(shape);
    let triangles = triangles(shape, size);
    let surface: f32 = triangles
        .iter()
        .map(|&triangle| area_vector(triangle).length())
        .sum();
    let (mut force, mut torque) = (Vec3::ZERO, Vec3::ZERO);
    for triangle in triangles {
        let [a, b, c] = triangle;
        let area = area_vector(triangle).length();
        let longest = (b - a)
            .length_squared()
            .max((c - b).length_squared())
            .max((a - c).length_squared());
        let push = |triangle| push_triangle(triangle, center, local, spin, density);
        let (mut part_force, mut part_torque) = push(triangle);
        if area > REFINED_AREA_SHARE * surface && longest < SLIVER_ASPECT * area {
            let (mut fine_force, mut fine_torque) = (Vec3::ZERO, Vec3::ZERO);
            for quarter in quarters(triangle) {
                let (f, t) = push(quarter);
                fine_force += f;
                fine_torque += t;
            }
            part_force = fine_force + (fine_force - part_force) / 3.0;
            part_torque = fine_torque + (fine_torque - part_torque) / 3.0;
        }
        force += part_force;
        torque += part_torque;
    }
    (force, torque)
}

fn ball_drag(radius: f32, velocity: Vec3, spin: Vec3, density: f32) -> (Vec3, Vec3) {
    let (speed, rim) = (velocity.length(), spin.length() * radius);
    let swept = speed + BALL_SPIN_DRAG * rim;
    let dragged = density * radius * radius;
    let force = velocity * (-BALL_DRAG * dragged * swept)
        + BALL_TWIST
            * spin
            * (BALL_TWIST_FORCE * dragged * radius * (rim + BALL_TWIST_DRAG * speed));
    let torque = spin
        * (-BALL_SPIN_TORQUE * dragged * radius * radius * (rim + BALL_TORQUE_DRAG * speed))
        + BALL_TWIST * velocity * (BALL_TWIST_TORQUE * dragged * radius * swept);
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
        assert!(rotated.torque.length() < 1e-5, "{rotated:?}");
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
            assert!(result.torque.length() < 1e-5, "{result:?}");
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

    #[test]
    fn a_moving_and_spinning_cylinder_is_pushed_and_slowed_as_in_studio() {
        let rows = [
            (
                (6.0, 4.0),
                (20.0, 0.0, 0.0),
                (5.0, 0.0, 0.0),
                -8.4655,
                (-0.0565, 0.0),
            ),
            (
                (6.0, 4.0),
                (20.0, 0.0, 0.0),
                (0.0, 5.0, 0.0),
                -9.7279,
                (0.0, -5.7085),
            ),
            (
                (6.0, 4.0),
                (20.0, 0.0, 0.0),
                (3.0, 4.0, 0.0),
                -9.3283,
                (-0.0339, -4.405),
            ),
            (
                (2.0, 4.0),
                (20.0, 0.0, 0.0),
                (0.0, 5.0, 0.0),
                -8.0488,
                (0.0, -1.9075),
            ),
            (
                (12.0, 4.0),
                (20.0, 0.0, 0.0),
                (0.0, 5.0, 0.0),
                -12.844,
                (0.0, -33.179),
            ),
            (
                (6.0, 8.0),
                (20.0, 0.0, 0.0),
                (0.0, 5.0, 0.0),
                -43.2875,
                (0.0, -48.8126),
            ),
        ];
        for ((length, width), velocity, spin, force, torque) in rows {
            let (dom, part) = shaped(2, "Part", Vec3::new(length, width, width));
            let got = evaluate_part(
                &dom,
                part,
                Vec3::from(velocity),
                Vec3::from(spin),
                CFrame::IDENTITY,
            );
            let near = |a: f32, b: f32| (a - b).abs() <= (b.abs() * 0.003).max(0.001);
            assert!(near(got.force.x, force), "{length} {spin:?} {got:?}");
            assert!(
                near(got.torque.x, torque.0) && near(got.torque.y, torque.1),
                "{length} {spin:?} {got:?}"
            );
        }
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

    fn assert_evaluation(
        dom: &Dom,
        part: InstanceId,
        linear: Vec3,
        angular: Vec3,
        pose: CFrame,
        expected: (Vec3, Vec3, Vec3),
    ) {
        let got = evaluate_part(dom, part, linear, angular, pose);
        assert!(
            got.force.abs_diff_eq(expected.0, 0.006)
                && got.torque.abs_diff_eq(expected.1, 0.006)
                && got.center_of_pressure.abs_diff_eq(expected.2, 0.051),
            "{got:?} expected {expected:?}"
        );
    }

    #[test]
    fn spinning_shapes_match_the_studio_fluid_capture() {
        let size = Vec3::new(4.0, 6.0, 2.0);
        let linear = Vec3::new(10.0, 0.0, 5.0);
        let spin = Vec3::new(0.0, 5.0, 2.0);
        let tilt = CFrame::angles(0.4, 0.7, -0.3);
        let (dom, part) = shaped(1, "Part", size);
        assert_evaluation(
            &dom,
            part,
            linear,
            spin,
            CFrame::IDENTITY,
            (
                Vec3::new(-2.28, 0.02, -2.29),
                Vec3::new(0.54, -3.143, -0.7),
                Vec3::new(-0.7, -0.3, 0.7),
            ),
        );
        assert_evaluation(
            &dom,
            part,
            linear,
            spin,
            tilt,
            (
                Vec3::new(-3.61, 1.05, -2.83),
                Vec3::new(1.22, -4.24, -2.63),
                Vec3::new(-0.7, -0.6, 0.6),
            ),
        );
        for (angular, torque) in [
            (Vec3::X * 5.0, Vec3::new(-4.71, 0.0, 0.0)),
            (Vec3::Y * 5.0, Vec3::new(0.0, -1.63, 0.0)),
            (Vec3::Z * 5.0, Vec3::new(0.0, 0.0, -1.13)),
        ] {
            let got = evaluate_part(&dom, part, Vec3::ZERO, angular, CFrame::IDENTITY);
            assert!(got.torque.abs_diff_eq(torque, 0.006), "{got:?}");
        }
        let (dom, part) = shaped(1, "WedgePart", size);
        assert_evaluation(
            &dom,
            part,
            linear,
            spin,
            CFrame::IDENTITY,
            (
                Vec3::new(-1.09, 0.31, -2.09),
                Vec3::new(-1.62, -2.79, -0.48),
                Vec3::new(-1.1, 0.5, 0.7),
            ),
        );
        let (dom, part) = shaped(1, "CornerWedgePart", size);
        assert_evaluation(
            &dom,
            part,
            linear,
            spin,
            CFrame::IDENTITY,
            (
                Vec3::new(-0.9, 0.27, -0.87),
                Vec3::new(0.47, -1.04, -0.96),
                Vec3::new(-0.7, -0.8, 0.5),
            ),
        );
        let (dom, part) = shaped(2, "Part", Vec3::new(6.0, 4.0, 4.0));
        let got = evaluate_part(&dom, part, Vec3::ZERO, Vec3::X * 5.0, CFrame::IDENTITY);
        assert!(
            got.torque.abs_diff_eq(Vec3::new(-0.02, 0.0, 0.0), 0.006),
            "{got:?}"
        );
    }

    #[test]
    fn spinning_ball_matches_the_studio_fluid_capture() {
        let (dom, part) = shaped(0, "Part", Vec3::splat(4.0));
        let (x, y, z) = (Vec3::X, Vec3::Y, Vec3::Z);
        let rows = [
            (Vec3::ZERO, x * 20.0, x * 0.013, x * -0.122),
            (Vec3::ZERO, y * 20.0, y * -0.013, y * -0.122),
            (x * 20.0, x * 5.0, x * -5.548, x * -0.019),
            (
                x * 5.0,
                y * 5.0,
                Vec3::new(-0.646, -0.001, 0.0),
                Vec3::new(0.001, -0.012, 0.0),
            ),
            (
                x * 20.0,
                y * 5.0,
                Vec3::new(-5.55, -0.002, 0.0),
                Vec3::new(0.006, -0.025, 0.0),
            ),
            (
                x * 10.0 + z * 5.0,
                y * 5.0 + z * 2.0,
                Vec3::new(-1.96, 0.0, -0.98),
                Vec3::new(0.0, -0.02, -0.01),
            ),
        ];
        for (linear, angular, force, torque) in rows {
            let got = evaluate_part(&dom, part, linear, angular, CFrame::IDENTITY);
            let close = if linear.z == 0.0 { 0.0006 } else { 0.006 };
            assert!(
                got.force.abs_diff_eq(force, close) && got.torque.abs_diff_eq(torque, close),
                "{linear} {angular} {got:?}"
            );
        }
    }

    #[test]
    fn ball_fluid_torque_and_force_scale_with_radius_as_in_studio() {
        let (dom, part) = shaped(0, "Part", Vec3::splat(16.0));
        let (linear, angular) = (Vec3::X * 20.0, Vec3::Y * 5.0);
        let got = evaluate_part(&dom, part, linear, angular, CFrame::IDENTITY);
        assert!(
            got.force
                .abs_diff_eq(Vec3::new(-165.3098, -0.2815, 0.0), 0.01)
                && got
                    .torque
                    .abs_diff_eq(Vec3::new(0.6846, -12.217, 0.0), 0.005),
            "{got:?}"
        );
    }

    #[test]
    fn large_faces_are_refined_and_slivers_are_not() {
        for (size, angular, torque) in [
            (
                Vec3::new(4.0, 2.0, 2.0),
                Vec3::X * 5.0,
                Vec3::X * -0.189_660,
            ),
            (
                Vec3::new(2.0, 4.0, 3.0),
                Vec3::X * 5.0,
                Vec3::X * -0.267_861,
            ),
            (
                Vec3::new(4.0, 4.0, 1.0),
                Vec3::X * 5.0,
                Vec3::X * -0.875_994,
            ),
            (
                Vec3::new(8.0, 1.0, 1.0),
                Vec3::Y * 5.0,
                Vec3::Y * -0.610_910,
            ),
        ] {
            let (dom, part) = shaped(1, "Part", size);
            let got = evaluate_part(&dom, part, Vec3::ZERO, angular, CFrame::IDENTITY);
            assert!(got.torque.abs_diff_eq(torque, 3e-4), "{size} {got:?}");
        }
    }
}
