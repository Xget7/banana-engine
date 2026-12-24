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

fn pan_mode(source: &str, is_client: bool) -> Vec<String> {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = is_client;
    let script = if is_client {
        "Workspace.LocalScript"
    } else {
        "Workspace.Script"
    };
    rt.run_source(script, source, None).unwrap();
    finish(&rt, 0)
}

#[test]
fn set_camera_pan_mode_changes_nothing_on_either_side() {
    let source = r#"
        local cam = Instance.new("Camera")
        cam.Parent = workspace
        cam.CFrame = CFrame.new(1, 2, 3)
        cam.Focus = CFrame.new(4, 5, 6)
        cam.FieldOfView = 50
        cam.CameraType = Enum.CameraType.Scriptable
        local other = Instance.new("Camera")
        other.CFrame = CFrame.new(7, 8, 9)
        local changed = 0
        cam.Changed:Connect(function() changed = changed + 1 end)
        local function state(label)
            print(label, cam.CFrame == CFrame.new(1, 2, 3), cam.Focus == CFrame.new(4, 5, 6), cam.FieldOfView, cam.CameraType == Enum.CameraType.Scriptable, cam.ViewportSize, cam.NearPlaneZ, cam.CameraSubject == nil, changed)
        end
        state("before")
        print("returns", cam:SetCameraPanMode(), cam:SetCameraPanMode(nil), cam:SetCameraPanMode(Enum.CameraPanMode.Classic), cam:SetCameraPanMode(Enum.CameraPanMode.EdgeBump), cam:SetCameraPanMode(1), cam:SetCameraPanMode(Enum.CameraPanMode.Classic, "extra"))
        state("after")
        print("other", other.CFrame == CFrame.new(7, 8, 9))
    "#;
    let expected = [
        "before true true 50 true 1, 1 -0.5 true 0",
        "returns nil nil nil nil nil",
        "after true true 50 true 1, 1 -0.5 true 0",
        "other true",
    ];
    assert_eq!(pan_mode(source, false), expected);
    assert_eq!(pan_mode(source, true), expected);
}

#[test]
fn set_camera_pan_mode_rejects_values_that_are_not_the_enum() {
    expect(
        r#"
        local cam = Instance.new("Camera")
        local function bad(label, value)
            local ok, err = pcall(function() cam:SetCameraPanMode(value) end)
            print(label, ok, err)
        end
        bad("material", Enum.Material.Wood)
        bad("number", 99)
        bad("string", "NotAMode")
        bad("table", {})
        bad("bool", true)
        "#,
        0,
        &[
            "material false Unable to cast Material to CameraPanMode",
            "number false Unable to cast double to CameraPanMode",
            "string false Unable to cast string to CameraPanMode",
            "table false Unable to cast Array to CameraPanMode",
            "bool false Unable to cast bool to CameraPanMode",
        ],
    );
}

#[test]
fn field_of_view_views_match_studio_on_a_detached_camera() {
    expect(
        r#"
        local c = Instance.new("Camera")
        local function show(label)
            print(label, string.format("%.4f/%.4f/%.4f", c.FieldOfView, c.DiagonalFieldOfView, c.MaxAxisFieldOfView))
        end
        for _, a in {30, 45, 60, 70, 80, 90, 100, 120} do
            c.FieldOfView = a
            show("vertical" .. a)
            c.DiagonalFieldOfView = a
            show("diagonal" .. a)
        end
        "#,
        0,
        &[
            "vertical30 30.0000/16.3429/30.0000",
            "diagonal30 40.2078/30.0000/40.2078",
            "vertical45 45.0000/37.8789/45.0000",
            "diagonal45 48.9396/45.0000/48.9396",
            "vertical60 60.0000/67.3801/60.0000",
            "diagonal60 56.4969/60.0000/56.4969",
            "vertical70 70.0000/88.8765/70.0000",
            "diagonal70 61.2252/70.0000/61.2252",
            "vertical80 80.0000/109.2400/80.0000",
            "diagonal80 65.8644/80.0000/65.8644",
            "vertical90 90.0000/126.8699/90.0000",
            "diagonal90 70.5288/90.0000/70.5288",
            "vertical100 100.0000/141.2114/100.0000",
            "diagonal100 75.3313/100.0000/75.3313",
            "vertical120 120.0000/161.0754/120.0000",
            "diagonal120 85.8828/120.0000/85.8828",
        ],
    );
}

#[test]
fn max_axis_field_of_view_writes_clamp_to_studio_limits() {
    expect(
        r#"
        local c = Instance.new("Camera")
        for _, a in {10, 30, 60, 90, 120, 140} do
            c.MaxAxisFieldOfView = a
            print(string.format("%.4f/%.4f/%.4f", c.FieldOfView, c.DiagonalFieldOfView, c.MaxAxisFieldOfView))
        end
        "#,
        0,
        &[
            "10.0000/1.7541/10.0000",
            "30.0000/16.3429/30.0000",
            "60.0000/67.3801/60.0000",
            "90.0000/126.8699/90.0000",
            "120.0000/161.0754/120.0000",
            "120.0000/161.0754/120.0000",
        ],
    );
}

#[test]
fn field_of_view_mode_does_not_change_the_views() {
    expect(
        r#"
        local c = Instance.new("Camera")
        c.FieldOfView = 70
        print(string.format("%.4f/%.4f", c.DiagonalFieldOfView, c.MaxAxisFieldOfView), c.FieldOfViewMode)
        for _, mode in {Enum.FieldOfViewMode.Vertical, Enum.FieldOfViewMode.Diagonal, Enum.FieldOfViewMode.MaxAxis} do
            c.FieldOfViewMode = mode
            c.FieldOfView = 60
            print(mode.Name, string.format("%.3f/%.3f/%.3f", c.FieldOfView, c.DiagonalFieldOfView, c.MaxAxisFieldOfView))
        end
        "#,
        0,
        &[
            "88.8765/70.0000 Enum.FieldOfViewMode.Vertical",
            "Vertical 60.000/67.380/60.000",
            "Diagonal 60.000/67.380/60.000",
            "MaxAxis 60.000/67.380/60.000",
        ],
    );
}

#[test]
fn camera_subject_ignores_nil_and_retains_a_destroyed_humanoid() {
    expect(
        r#"
        local camera = Instance.new("Camera")
        local original = Instance.new("Humanoid")
        local replacement = Instance.new("Humanoid")
        local events = {}
        camera.CameraSubject = original
        camera:GetPropertyChangedSignal("CameraSubject"):Connect(function()
            local s = camera.CameraSubject
            table.insert(events, if s == nil then "nil" elseif s == original then "old" else "new")
        end)
        task.wait(0.1)
        table.clear(events)
        camera.CameraSubject = nil
        task.wait(0.1)
        print("writeNil", camera.CameraSubject == original, #events)
        camera.CameraSubject = original
        task.wait(0.1)
        table.clear(events)
        original:Destroy()
        task.wait(0.1)
        print("destroy", camera.CameraSubject == original, camera.CameraSubject == nil, #events, camera.CameraSubject.ClassName)
        camera.CameraSubject = replacement
        task.wait(0.1)
        print("replace", camera.CameraSubject == replacement, table.concat(events, ","))
        "#,
        40,
        &[
            "writeNil true 0",
            "destroy true false 0 Humanoid",
            "replace true new",
        ],
    );
}

#[test]
fn rays_start_on_each_cameras_near_plane_and_only_the_current_one_has_an_inset() {
    let rt = client_with_viewport(800.0, 600.0);
    rt.run_source(
        "Workspace.LocalScript",
        r#"
        local own = Instance.new("Camera")
        own.Parent = workspace
        for _, cam in { workspace.CurrentCamera, own } do
            cam.CFrame = CFrame.new()
            local v = cam:ViewportPointToRay(0.5, 0.5, 0)
            local s = cam:ScreenPointToRay(0.5, 0.5)
            print(string.format("%.2f", -v.Origin.Z), s.Origin == v.Origin and s.Direction == v.Direction)
        end
        "#,
        None,
    )
    .unwrap();
    assert_eq!(finish(&rt, 0), ["0.10 false", "0.50 true"]);
}

#[test]
fn a_cutoff_looks_no_further_than_studio_does_from_the_focus() {
    expect(
        r#"
        local cam = Instance.new("Camera", workspace)
        local function cutoff(away, at)
            local wall
            if at then
                wall = Instance.new("Part")
                wall.Anchored = true
                wall.Size = Vector3.new(400, 400, 2)
                wall.Position = Vector3.new(0, 0, at)
                wall.Parent = workspace
            end
            cam.CFrame = CFrame.new(0, 0, away)
            cam.Focus = CFrame.new()
            print(math.floor(cam:GetLargestCutoffDistance({}) * 10 + 0.5) / 10)
            if wall then
                wall:Destroy()
            end
        end
        cutoff(20000)
        cutoff(20000, 100)
        cutoff(20000, 14000)
        cutoff(500)
        "#,
        0,
        &["19000.5", "19900.5", "19000.5", "0"],
    );
}
