//! Camera rays and projection (`ViewportPointToRay`, `ScreenPointToRay`,
//! `WorldToViewportPoint`, `WorldToScreenPoint`), the near plane, and the
//! roll a view is drawn with (`SetRoll`, `GetRoll`, `GetRenderCFrame`).
//! The engine's mouse uses [`viewport_ray`] too, so Mouse.Hit and scripts'
//! rays agree.
//!
//! Behavior observed in Studio 0.742: `FieldOfView` is vertical; a ray
//! starts on the camera's near plane, moved `depth` studs further along
//! its unit direction; a server's camera has a 1 × 1 viewport.

use crate::characters_area::CharactersWorld;
use glam::{Vec2, Vec3};
use mlua::Lua;
use rook_dom::{Dom, InstanceId};
use rook_types::{CFrame, Vector3};

use super::RawMethod;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::convert::vector3_to_lua;
use crate::runtime::ctx::{ApiResult, Outcome, with_world};
use crate::runtime::world::World;
use crate::types::{LCFrame, LRay};

const RAY_START: f32 = 0.5;

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("Camera", "ViewportPointToRay") => viewport_point_to_ray,
        ("Camera", "ScreenPointToRay") => screen_point_to_ray,
        ("Camera", "WorldToViewportPoint") => world_to_viewport_point,
        ("Camera", "WorldToScreenPoint") => world_to_screen_point,
        ("Camera", "SetRoll") => set_roll,
        ("Camera", "GetRoll") => get_roll,
        ("Camera", "GetRenderCFrame") => get_render_cframe,
        _ => return None,
    })
}

/// How far in front of `camera` its near plane is (`-NearPlaneZ`):
/// 0.1 studs for a client's current camera, 0.5 for any other (Observed
/// in Studio 0.747, on a playtest's client and server).
pub(crate) fn near_plane(w: &World, camera: InstanceId) -> f32 {
    if w.is_client && is_current(&w.dom, camera) {
        0.1
    } else {
        0.5
    }
}

fn is_current(dom: &Dom, camera: InstanceId) -> bool {
    dom.find_service("Workspace")
        .and_then(|ws| dom.ref_property(ws, "CurrentCamera"))
        == Some(camera)
}

pub(crate) fn viewport(dom: &Dom, camera: InstanceId) -> Vec2 {
    match dom.vector2_property(camera, "ViewportSize") {
        Some(v) if v.x() > 0.0 && v.y() > 0.0 => v.0,
        _ => Vec2::ONE,
    }
}

pub(crate) fn diagonal_fov(vertical: f32) -> f32 {
    let t = (vertical.to_radians() * 0.5).tan();
    (2.0 * (2.0 * t * t).atan()).to_degrees()
}

pub(crate) fn vertical_fov(diagonal: f32) -> f32 {
    let t = (diagonal.clamp(0.0, 180.0).to_radians() * 0.5).tan();
    (2.0 * (t / 2.0).sqrt().atan()).to_degrees()
}

#[derive(Debug, Clone, Copy)]
pub struct Lens {
    pub cframe: CFrame,
    /// Vertical field of view, in degrees.
    pub fov: f32,
    /// Viewport size in pixels.
    pub viewport: Vec2,
}

impl Lens {
    pub fn of(dom: &Dom, camera: InstanceId) -> Self {
        let cframe = dom
            .cframe_property(camera, "CFrame")
            .unwrap_or(CFrame::IDENTITY);
        // Creator Hub: clamped between 1 and 120 degrees, which the
        // property keeps too; a value loaded outside it would otherwise
        // flip the rays once tan(fov / 2) turns negative.
        let fov = dom
            .float_property(camera, "FieldOfView")
            .unwrap_or(70.0)
            .clamp(1.0, 120.0);
        let viewport = viewport(dom, camera);
        Self {
            cframe,
            fov,
            viewport,
        }
    }

    fn tan(&self) -> Vec2 {
        let t = (self.fov.to_radians() * 0.5).tan();
        Vec2::new(t * self.viewport.x / self.viewport.y, t)
    }
}

/// The ray through viewport pixel (`x`, `y`): its origin on the near plane
/// and its unit direction (`Camera:ViewportPointToRay` with depth 0).
pub fn viewport_ray(lens: &Lens, x: f32, y: f32) -> (Vec3, Vec3) {
    let ndc = Vec2::new(
        2.0 * x / lens.viewport.x - 1.0,
        1.0 - 2.0 * y / lens.viewport.y,
    );
    let t = ndc * lens.tan();
    let local = Vec3::new(t.x, t.y, -1.0);
    let rot = lens.cframe.rotation;
    let origin = lens.cframe.position + rot * (local * RAY_START);
    (origin, (rot * local).normalize())
}

/// Where a world point lands in the viewport: pixel x and y, its depth in
/// front of the camera, and whether it's on screen.
pub(crate) fn project(lens: &Lens, point: Vec3) -> (Vec3, bool) {
    let local = lens.cframe.rotation.transpose() * (point - lens.cframe.position);
    let depth = -local.z;
    let t = lens.tan();
    let ndc = Vec2::new(local.x / (depth * t.x), local.y / (depth * t.y));
    let x = (ndc.x + 1.0) * 0.5 * lens.viewport.x;
    let y = (1.0 - ndc.y) * 0.5 * lens.viewport.y;
    let visible = depth > 0.0 && ndc.x.abs() <= 1.0 && ndc.y.abs() <= 1.0;
    (Vec3::new(x, y, depth), visible)
}

fn point_to_ray(lua: &Lua, this: InstanceId, a: &Args, inset: f32) -> ApiResult<Outcome> {
    let (x, y) = (a.number(0)? as f32, a.number(1)? as f32);
    let depth = a.number_or(2, 0.0)? as f32;
    let (lens, near) = with_world(lua, |w| (Lens::of(&w.dom, this), near_plane(w, this)));
    let (origin, dir) = viewport_ray(&lens, x, y + inset);
    let start = lens.cframe.position.lerp(origin, near / RAY_START);
    let origin = start + dir * depth;
    let ray = rbx_types::Ray::new(Vector3(origin).into(), Vector3(dir).into());
    Outcome::ret(lua, LRay(ray))
}

fn viewport_point_to_ray(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    point_to_ray(lua, this, a, 0.0)
}

fn screen_point_to_ray(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let inset = if with_world(lua, |w| is_current(&w.dom, this)) {
        crate::api::methods::gui::screen::gui_inset(lua)
    } else {
        0.0
    };
    point_to_ray(lua, this, a, inset)
}

fn world_to_point(lua: &Lua, this: InstanceId, a: &Args, inset: f32) -> ApiResult<Outcome> {
    let point = a.vector3(0)?.0;
    let lens = with_world(lua, |w| Lens::of(&w.dom, this));
    let (p, visible) = project(&lens, point);
    let p = Vec3::new(p.x, p.y - inset, p.z);
    Outcome::ret(lua, (vector3_to_lua(Vector3(p)), visible))
}

fn world_to_viewport_point(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    world_to_point(lua, this, a, 0.0)
}

fn world_to_screen_point(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    world_to_point(
        lua,
        this,
        a,
        crate::api::methods::gui::screen::gui_inset(lua),
    )
}

// Roll

/// `Camera:SetRoll(angle)`: a Scriptable camera keeps the roll, in
/// radians as given, until its CameraType changes; any other camera
/// ignores it (Observed in Studio 0.747).
fn set_roll(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let roll = a.number(0)? as f32;
    with_world(lua, |w| {
        if w.dom.enum_item_property(this, "CameraType") == Some("Scriptable") {
            w.camera_rolls.insert(this, roll);
        }
    });
    Outcome::ret(lua, ())
}

/// `Camera:GetRoll()`: the roll `SetRoll` gave, not the CFrame's own
/// (Observed: 0 for a CFrame rolled by 0.2).
fn get_roll(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let roll = with_world(lua, |w| w.camera_roll(this));
    Outcome::ret(lua, f64::from(roll))
}

/// `Camera:GetRenderCFrame()`: the CFrame turned by the roll about its
/// look vector, clockwise as seen from behind (Observed: a roll of 0.5
/// on an unturned CFrame gives `CFrame.Angles(0, 0, -0.5)`).
fn get_render_cframe(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let cframe = with_world(lua, |w| render_cframe(w, this));
    Outcome::ret(lua, LCFrame(cframe))
}

/// Where `camera` looks from as drawn: its CFrame with its roll.
fn render_cframe(w: &World, camera: InstanceId) -> CFrame {
    let cframe = w
        .dom
        .cframe_property(camera, "CFrame")
        .unwrap_or(CFrame::IDENTITY);
    rolled(cframe, w.camera_roll(camera))
}

/// `cframe` rolled by `roll` radians, as a camera draws it.
pub fn rolled(cframe: CFrame, roll: f32) -> CFrame {
    if roll == 0.0 {
        return cframe;
    }
    CFrame {
        position: cframe.position,
        rotation: cframe.rotation * glam::Mat3::from_rotation_z(-roll),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: [Vec2; 3] = [
        Vec2::new(800.0, 600.0),
        Vec2::new(600.0, 800.0),
        Vec2::new(1920.0, 1080.0),
    ];

    fn lens(position: Vec3) -> Lens {
        Lens {
            cframe: CFrame::from_position(position),
            fov: 70.0,
            viewport: Vec2::ONE,
        }
    }

    fn sized(viewport: Vec2) -> Lens {
        Lens {
            viewport,
            ..lens(Vec3::ZERO)
        }
    }

    fn close(a: f32, b: f32, tolerance: f32) -> bool {
        (a - b).abs() <= tolerance
    }

    /// The world point a pixel stands for, from the definition: a vertical
    /// field of view `fov`, the horizontal one its aspect ratio widens or
    /// narrows, and `depth` studs in front of the camera.
    fn analytic(l: &Lens, x: f32, y: f32, depth: f32) -> Vec3 {
        let t = (l.fov.to_radians() * 0.5).tan();
        let aspect = l.viewport.x / l.viewport.y;
        let ndc = Vec2::new(2.0 * x / l.viewport.x - 1.0, 1.0 - 2.0 * y / l.viewport.y);
        let local = Vec3::new(ndc.x * t * aspect * depth, ndc.y * t * depth, -depth);
        l.cframe.position + l.cframe.rotation * local
    }

    #[test]
    fn diagonal_field_of_view_matches_studio() {
        for (vertical, diagonal) in [
            (30.0, 16.3429),
            (45.0, 37.8789),
            (60.0, 67.3801),
            (70.0, 88.8765),
            (80.0, 109.24),
            (90.0, 126.8699),
            (100.0, 141.2114),
            (120.0, 161.0753),
        ] {
            let got = diagonal_fov(vertical);
            assert!(
                (got - diagonal).abs() < 1e-3,
                "{vertical}: {got} against {diagonal}"
            );
        }
    }

    #[test]
    fn vertical_field_of_view_inverts_the_diagonal() {
        for diagonal in [30.0, 45.0, 60.0, 70.0, 80.0, 90.0, 100.0, 120.0] {
            let vertical = vertical_fov(diagonal);
            let back = diagonal_fov(vertical);
            assert!(
                (back - diagonal).abs() < 1e-3,
                "{diagonal}: {vertical} gave {back}"
            );
        }
        for vertical in [1.0, 30.0, 70.0, 120.0] {
            let back = vertical_fov(diagonal_fov(vertical));
            assert!((back - vertical).abs() < 1e-3, "{vertical} gave {back}");
        }
    }

    #[test]
    fn rays_start_on_the_near_plane() {
        // Observed on a server camera at (10, 20, 30).
        let l = lens(Vec3::new(10.0, 20.0, 30.0));
        let (o, d) = viewport_ray(&l, 0.5, 0.5);
        assert!((o - Vec3::new(10.0, 20.0, 29.5)).length() < 1e-5);
        assert!((d - Vec3::NEG_Z).length() < 1e-6);
        let (o, d) = viewport_ray(&l, 0.0, 0.0);
        assert!(
            (o - Vec3::new(9.649_897, 20.350_103, 29.5)).length() < 1e-4,
            "{o}"
        );
        assert!(
            (d - Vec3::new(-0.497_543, 0.497_543, -0.710_565)).length() < 1e-5,
            "{d}"
        );
    }

    #[test]
    fn field_of_view_is_vertical_and_the_aspect_ratio_widens_the_other_axis() {
        let half = (70.0_f32.to_radians() * 0.5).tan();
        for size in SIZES {
            let l = sized(size);
            let aspect = size.x / size.y;
            let (_, top) = viewport_ray(&l, size.x * 0.5, 0.0);
            assert!(close(top.x, 0.0, 1e-6), "{size}: {top}");
            assert!(close(top.y / -top.z, half, 1e-6), "{size}: {top}");
            let (_, left) = viewport_ray(&l, 0.0, size.y * 0.5);
            assert!(close(left.y, 0.0, 1e-6), "{size}: {left}");
            assert!(
                close(-left.x / -left.z, half * aspect, 1e-6),
                "{size}: {left}"
            );
            // Negative control: an implementation that ignored the aspect
            // ratio would give the corner equal reaches on both axes.
            let (_, corner) = viewport_ray(&l, 0.0, 0.0);
            assert!(
                close(-corner.x / corner.y, aspect, 1e-6),
                "{size}: {corner}"
            );
            if aspect != 1.0 {
                assert!(!close(-corner.x / corner.y, 1.0, 1e-3), "{size}: {corner}");
            }
        }
    }

    #[test]
    fn projection_matches_the_analytic_point() {
        for size in SIZES {
            let l = sized(size);
            for (x, y) in [
                (size.x * 0.5, size.y * 0.5),
                (size.x * 0.25, size.y * 0.75),
                (0.5, 0.5),
                (size.x - 0.5, size.y - 0.5),
            ] {
                let (p, visible) = project(&l, analytic(&l, x, y, 12.5));
                assert!(visible, "{size}: {x},{y}");
                assert!(
                    close(p.x, x, 1e-2) && close(p.y, y, 1e-2) && close(p.z, 12.5, 1e-4),
                    "{size}: {x},{y} gave {p}"
                );
            }
        }
    }

    #[test]
    fn projection_inverts_the_ray() {
        for size in SIZES {
            let l = sized(size);
            for (x, y) in [
                (size.x * 0.5, size.y * 0.5),
                (size.x * 0.1, size.y * 0.9),
                (0.5, 0.5),
                (size.x - 0.5, size.y - 0.5),
            ] {
                let (o, d) = viewport_ray(&l, x, y);
                // The origin is on the near plane, half a stud out.
                assert!(close(-(l.cframe.rotation.transpose() * o).z, 0.5, 1e-6));
                for depth in [0.0, 5.0, 100.0] {
                    let p = o + d * depth;
                    let (q, visible) = project(&l, p);
                    assert!(visible, "{size}: {x},{y} at {depth}");
                    assert!(
                        close(q.x, x, 1e-2) && close(q.y, y, 1e-2),
                        "{size}: {x},{y} at {depth} gave {q}"
                    );
                    // Depth is measured square to the image plane.
                    assert!(close(q.z, 0.5 + depth * -d.z, 1e-3), "{q}");
                    // And the point is on the ray's line of sight.
                    let to = (p - l.cframe.position).normalize();
                    assert!((to - d).length() < 1e-5, "{size}: {to} against {d}");
                }
            }
        }
    }

    #[test]
    fn points_outside_the_viewport_are_not_visible() {
        let l = sized(Vec2::new(800.0, 600.0));
        for (x, y, visible) in [
            (-0.5, 300.0, false),
            (800.5, 300.0, false),
            (400.0, -0.5, false),
            (400.0, 600.5, false),
            (0.01, 300.0, true),
            (799.99, 300.0, true),
            (400.0, 0.01, true),
            (400.0, 599.99, true),
        ] {
            let (p, seen) = project(&l, analytic(&l, x, y, 10.0));
            assert_eq!(seen, visible, "{x},{y} gave {p}");
        }
    }

    #[test]
    fn points_behind_the_camera_are_not_visible() {
        let l = sized(Vec2::new(800.0, 600.0));
        // Straight behind: its pixel would be the center.
        let (p, visible) = project(&l, Vec3::new(0.0, 0.0, 10.0));
        assert!(!visible);
        assert!(close(p.z, -10.0, 1e-5), "{p}");
        // Behind and off to one side: dividing by the negative depth puts it
        // back inside the viewport, so only the depth check hides it.
        let t = (l.fov.to_radians() * 0.5).tan() * l.viewport.x / l.viewport.y;
        let behind = Vec3::new(-5.0 * t, 0.0, 10.0);
        let (p, visible) = project(&l, behind);
        assert!(close(p.x, 600.0, 1e-3), "{p}");
        assert!(!visible, "{p}");
        // Exactly on the camera's plane has no depth either.
        assert!(!project(&l, Vec3::ZERO).1);
    }
}
