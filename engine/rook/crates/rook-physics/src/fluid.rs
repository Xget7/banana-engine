//! Aerodynamic fluid forces for FluidForceSensor (BE-181, BE-249).
//!
//! Creator Hub documents the sensor outputs and Workspace air properties
//! but not the exact force model (Experimental; "the behavior of the
//! aerodynamic force model may change"). Rook approximates a part as its
//! `Size` box, using area-weighted translation and a rotational correction:
//! `F = -n * 0.5 * rho * Cd * A * (v_rel . n)^2` for the change on each face moving into
//! the air, at the face center in world coordinates. Tangential skin drag,
//! wake effects, shape-specific geometry and turbulence are not modelled.

use glam::Vec3;
use rook_dom::{Dom, InstanceId};
use rook_types::CFrame;

/// Sea-level air density in Roblox units (creator-docs physics/units:
/// 0.00129 RMU/stud³).
pub const SEA_LEVEL_AIR_DENSITY: f32 = 0.00129;

/// Flat-plate normal drag coefficient (Approximation; Creator Hub doesn't
/// publish the beta model's coefficients).
const DRAG_COEFFICIENT: f32 = 1.2;

/// Altitude where air density falls to 5% of its ground-level value
/// (Workspace.AirDensity docs).
const DENSITY_SCALE_HEIGHT: f32 = 100_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FluidForce {
    pub force: Vec3,
    pub torque: Vec3,
    pub center_of_pressure: Vec3,
}

/// Ground-level air density from Workspace.AirDensity, decaying with
/// altitude to 5% at 100,000 studs and fixed below zero.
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

/// Workspace.GlobalWind, the ambient air velocity in studs/s.
pub fn wind(dom: &Dom) -> Vec3 {
    dom.find_service("Workspace")
        .and_then(|ws| dom.vector3_property(ws, "GlobalWind"))
        .unwrap_or(Vec3::ZERO)
}

/// Evaluate the fluid force, torque about `cframe.position`, and center of
/// pressure in world space for `part` at `cframe` moving with world-space
/// `linear` and `angular` velocities.
pub fn evaluate_part(
    dom: &Dom,
    part: InstanceId,
    linear: Vec3,
    angular: Vec3,
    cframe: CFrame,
) -> FluidForce {
    let Some(size) = dom.vector3_property(part, "Size") else {
        return FluidForce::default();
    };
    if !size.is_finite()
        || size.min_element() <= 0.0
        || !linear.is_finite()
        || !angular.is_finite()
        || !cframe.position.is_finite()
        || !cframe.rotation.is_finite()
    {
        return FluidForce::default();
    }
    let density = air_density(dom, cframe.position.y);
    if density == 0.0 {
        return FluidForce::default();
    }
    let wind = wind(dom);
    let velocity = linear - wind;
    let local_velocity = cframe.rotation.transpose() * velocity;
    let areas = Vec3::new(size.y * size.z, size.z * size.x, size.x * size.y);
    let mut force = cframe.rotation * (areas * local_velocity) * (-density * velocity.length());
    if angular == Vec3::ZERO {
        return FluidForce {
            force,
            torque: Vec3::ZERO,
            center_of_pressure: cframe.position,
        };
    }
    let half = size * 0.5;
    let mut torque = Vec3::ZERO;
    // Nine sample cells per face capture the pressure distribution from
    // linear and angular motion; face centers alone miss spin torque.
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
                    let mut local = local_center;
                    local[ta] = half[ta] * sa;
                    local[tb] = half[tb] * sb;
                    let offset = cframe.rotation * local;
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
    let f2 = force.length_squared();
    let center_of_pressure = if f2 > 1e-12 {
        force.cross(torque) / f2
    } else {
        Vec3::ZERO
    };
    FluidForce {
        force,
        torque,
        center_of_pressure: cframe.position + center_of_pressure,
    }
}

fn fluid_forces_enabled(dom: &Dom, part: InstanceId) -> bool {
    let Some(ws) = dom.find_service("Workspace") else {
        return false;
    };
    if !dom
        .bool_property(part, "EnableFluidForces")
        .unwrap_or(false)
    {
        return false;
    }
    matches!(
        dom.enum_item_property(ws, "FluidForces"),
        Some("Experimental" | "Enabled")
    )
}

/// Evaluate for a FluidForceSensor's parent BasePart at its current pose
/// and assembly velocities. `None` when the parent isn't a BasePart.
pub fn evaluate_parent(dom: &Dom, sensor: InstanceId) -> Option<FluidForce> {
    let part = dom.parent(sensor).filter(|&p| dom.is_a(p, "BasePart"))?;
    if !fluid_forces_enabled(dom, part) {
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
    Some(evaluate_part(dom, part, linear, angular, cframe))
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
        dom.set_property_by_name(
            ws,
            "GlobalWind",
            Value::Vector3(Vector3(Vec3::new(10.0, 0.0, 0.0))),
        )
        .unwrap();
        let still = evaluate_part(&dom, part, Vec3::ZERO, Vec3::ZERO, CFrame::IDENTITY);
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
}
