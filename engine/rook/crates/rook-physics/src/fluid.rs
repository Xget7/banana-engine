//! Aerodynamic fluid forces for FluidForceSensor (BE-181, BE-249).
//!
//! Creator Hub documents the sensor outputs and Workspace air properties
//! but not the exact force model (Experimental; "the behavior of the
//! aerodynamic force model may change"). Rook approximates a part as its
//! `Size` box, applying flat-plate normal pressure on windward faces:
//! `F = -n * 0.5 * rho * Cd * A * (v_rel . n)^2` for each face moving into
//! the air, at the face center in world coordinates. Tangential skin drag,
//! wake effects, shape-specific geometry and turbulence are not modelled.

use glam::Vec3;
use rook_dom::{Dom, InstanceId};
use rook_types::{CFrame, Vector3};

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
    let ws = dom.find_service("Workspace");
    let base = ws
        .and_then(|ws| {
            let pid = dom.property_id(ws, "AirDensity")?;
            dom.is_set(ws, pid)
                .then(|| dom.float_property(ws, "AirDensity"))
                .flatten()
        })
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
/// pressure offset from it for `part` at `cframe` moving with world-space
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
    let half = size * 0.5;
    let mut force = Vec3::ZERO;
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
                    let world = cframe.point_to_world_space(Vector3(local)).0;
                    let point_velocity = linear + angular.cross(world - cframe.position);
                    let relative = point_velocity - wind;
                    let normal_speed = relative.dot(world_normal);
                    if normal_speed > 0.0 {
                        let pressure =
                            0.5 * density * DRAG_COEFFICIENT * area * normal_speed * normal_speed;
                        let f = -world_normal * pressure;
                        force += f;
                        torque += (world - cframe.position).cross(f);
                    }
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
        center_of_pressure,
    }
}

/// Evaluate for a FluidForceSensor's parent BasePart at its current pose
/// and assembly velocities. `None` when the parent isn't a BasePart.
pub fn evaluate_parent(dom: &Dom, sensor: InstanceId) -> Option<FluidForce> {
    let part = dom.parent(sensor).filter(|&p| dom.is_a(p, "BasePart"))?;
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
    use rook_types::Value;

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
        let base = air_density(&dom, 0.0);
        assert!((base - SEA_LEVEL_AIR_DENSITY).abs() < 1e-6, "{base}");
        assert_eq!(air_density(&dom, -100.0), base);
        let high = air_density(&dom, 100_000.0);
        assert!((high - base * 0.05).abs() < base * 1e-4, "{high}");
        let ws = dom.get_service("Workspace").unwrap();
        dom.set_property_by_name(ws, "AirDensity", Value::Float32(0.002))
            .unwrap();
        assert!((air_density(&dom, 0.0) - 0.002).abs() < 1e-7);
        let zero = evaluate_part(&dom, part, Vec3::ZERO, Vec3::ZERO, CFrame::IDENTITY);
        assert_eq!(zero, FluidForce::default());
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
        let expected = -0.5 * SEA_LEVEL_AIR_DENSITY * DRAG_COEFFICIENT * 4.0 * 100.0;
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
        // Turning the cube 45 degrees about Y pushes it sideways too.
        let turned = CFrame::angles(0.0, std::f32::consts::PI / 6.0, 0.0);
        let rotated = evaluate_part(&dom, part, Vec3::new(10.0, 0.0, 0.0), Vec3::ZERO, turned);
        assert!(rotated.force.x < 0.0, "{rotated:?}");
        assert!(rotated.force.z.abs() > 0.01, "{rotated:?}");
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
}
