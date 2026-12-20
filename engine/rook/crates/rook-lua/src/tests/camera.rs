//! Camera rays and projection through Lua: the GUI-inset difference between
//! screen and viewport coordinates, the property defaults and limits, and
//! the no-top-bar server (creator-docs Camera; see
//! docs/behavior/characters/camera.md).

use crate::tests::*;
use rook_types::Value;

/// A client whose current camera has `width` by `height` pixels; only the
/// window can write a camera's viewport, so the fixture does it here.
fn client_with_viewport(width: f32, height: f32) -> Runtime {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    let ws = rt.world().dom.find_service("Workspace").unwrap();
    let camera = rt.world_mut().dom.create_by_name("Camera").unwrap();
    rt.world_mut().dom.set_parent(camera, Some(ws)).unwrap();
    rt.world_mut()
        .dom
        .set_property_by_name(ws, "CurrentCamera", Value::Ref(Some(camera.to_ref())))
        .unwrap();
    rt.world_mut()
        .dom
        .set_property_by_name(
            camera,
            "ViewportSize",
            Value::Vector2(rook_types::Vector2::new(width, height)),
        )
        .unwrap();
    rt
}

#[test]
fn screen_points_are_viewport_points_below_the_top_bar() {
    let rt = client_with_viewport(800.0, 600.0);
    rt.run_source(
        "Workspace.LocalScript",
        r#"
        local cam = workspace.CurrentCamera
        cam.CFrame = CFrame.new(10, 20, 30)
        cam.FieldOfView = 70
        local inset = 58
        local function r(x)
            return string.format("%.3f", x)
        end
        local v = cam:ViewportPointToRay(120, 90)
        local s = cam:ScreenPointToRay(120, 90)
        local shifted = cam:ViewportPointToRay(120, 90 + inset)
        print("ray", r((s.Origin - shifted.Origin).Magnitude), r((s.Direction - shifted.Direction).Magnitude))
        local p = Vector3.new(0, 20, 0)
        local vp, von = cam:WorldToViewportPoint(p)
        local sp, son = cam:WorldToScreenPoint(p)
        print("project", r(sp.X - vp.X), r(sp.Y - (vp.Y - inset)), r(sp.Z - vp.Z), von, son)
        local c, con = cam:WorldToViewportPoint(cam.CFrame * Vector3.new(0, 0, -10))
        print("center", r(c.X), r(c.Y), r(c.Z), con)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "ray 0.000 0.000",
            "project 0.000 0.000 0.000 true true",
            "center 400.000 300.000 10.000 true",
        ]
    );
}

#[test]
fn camera_properties_match_the_creator_hub() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.LocalScript",
        r#"
        local c = Instance.new("Camera")
        print("defaults", c.FieldOfView, c.ViewportSize, c.NearPlaneZ)
        c.FieldOfView = 200
        print("high", c.FieldOfView)
        c.FieldOfView = -5
        print("low", c.FieldOfView)
        c.FieldOfView = 0
        print("zero", c.FieldOfView)
        c.FieldOfView = 45
        print("normal", c.FieldOfView)
        local current = Instance.new("Camera")
        current.Parent = workspace
        workspace.CurrentCamera = current
        print("current", current.ViewportSize, string.format("%.1f", current.NearPlaneZ))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "defaults 70 1, 1 -0.5",
            "high 120",
            "low 1",
            "zero 1",
            "normal 45",
            "current 1, 1 -0.1",
        ]
    );
}

#[test]
fn a_server_has_no_top_bar_inset() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local c = Instance.new("Camera")
        c.CFrame = CFrame.new(10, 20, 30)
        local v = c:ViewportPointToRay(1, 1)
        local s = c:ScreenPointToRay(1, 1)
        print("server", s.Origin == v.Origin, s.Direction == v.Direction)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(finish(&rt, 0), ["server true true"]);
}
