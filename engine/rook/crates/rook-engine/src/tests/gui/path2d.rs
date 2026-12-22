use crate::tests::*;

fn path2d_session() -> (Session, usize, usize) {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    let gui = service(&server, "StarterGui");
    let screen = add_under(&server, gui, "ScreenGui", "Hud", "");
    let panel = add_under(&server, screen, "Frame", "Panel", "");
    let field = add_under(&server, screen, "TextBox", "Field", "");
    {
        let mut w = server.runtime.world_mut();
        let dom = &mut w.dom;
        let set = |dom: &mut rook_dom::Dom, id, name: &str, value| {
            dom.set_property_by_name(id, name, value).unwrap();
        };
        set(
            dom,
            panel,
            "Position",
            rook_types::Value::UDim2(rook_types::UDim2::new(0.25, 0, 0.25, 0)),
        );
        set(
            dom,
            panel,
            "Size",
            rook_types::Value::UDim2(rook_types::UDim2::new(0.25, 0, 0.25, 0)),
        );
        set(
            dom,
            field,
            "Position",
            rook_types::Value::UDim2(rook_types::UDim2::new(0.0, 0, 0.0, 400)),
        );
        set(
            dom,
            field,
            "Size",
            rook_types::Value::UDim2(rook_types::UDim2::new(0.0, 100, 0.0, 30)),
        );
    }
    add_under(
        &server,
        screen,
        "LocalScript",
        "Path2DProbe",
        r#"
        local players = game:GetService("Players")
        local uis = game:GetService("UserInputService")
        local gui = players.LocalPlayer:WaitForChild("PlayerGui")
        local hud = gui:WaitForChild("Hud")
        local panel = hud:WaitForChild("Panel")
        local field = hud:WaitForChild("Field")
        local function n(v)
            return string.format("%g", math.round(v * 100) / 100 + 0)
        end
        local function vec(v)
            return n(v.X) .. "," .. n(v.Y)
        end
        local hits = 0
        local path = Instance.new("Path2D")
        path.Name = "Curve"
        path.Thickness = 0
        path.Parent = panel
        path.ControlPointChanged:Connect(function() hits += 1 end)
        path:SetControlPoints({
            Path2DControlPoint.new(UDim2.fromScale(0, 0.5), UDim2.fromScale(0, 0), UDim2.fromScale(1 / 3, 0)),
            Path2DControlPoint.new(UDim2.fromScale(1, 0.5), UDim2.fromScale(-1 / 3, 0), UDim2.fromScale(0, 0)),
        })
        local marker = Instance.new("Frame")
        marker.Name = "Marker"
        marker.Size = UDim2.fromOffset(10, 10)
        marker.Parent = panel
        local function report(tag)
            marker.Position = path:GetPositionOnCurveArcLength(0.25)
            local rel = marker.AbsolutePosition - panel.AbsolutePosition
            local rect = path:GetBoundingRect()
            local tangent = path:GetTangentOnCurveArcLength(0.25)
            print(tag, n(path:GetLength()), vec(rel),
                n(rect.Min.X), n(rect.Min.Y), n(rect.Max.X), n(rect.Max.Y),
                n(tangent.X), n(tangent.Y),
                field:IsFocused(), uis:GetFocusedTextBox() == field,
                panel.Visible, path.Visible, marker.Visible)
        end
        task.wait(0.05)
        field:CaptureFocus()
        report("initial")
        path:UpdateControlPoint(2, Path2DControlPoint.new(UDim2.fromScale(1, 0.5), UDim2.fromScale(-1 / 3, 0)))
        print("events", hits)
        panel.Size = UDim2.fromScale(0.5, 0.5)
        task.wait()
        report("resized")
        panel.Visible = false
        task.wait()
        report("hidden")
        path.Visible = false
        print("hidden path", path.Visible, panel.Visible, n(path:GetLength()), field:IsFocused(), uis:GetFocusedTextBox() == field, hits)
        field:ReleaseFocus()
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let small = session.join("Small", 1).unwrap();
    let large = session.join("Large", 2).unwrap();
    session.client_mut(small).unwrap().set_viewport(320, 600);
    session.client_mut(large).unwrap().set_viewport(1920, 1080);
    session.run_for(0.7);
    (session, small, large)
}

/// A Path2D with scaled control points under a scaled panel samples the
/// same curve at each viewport, reflows its bounds and sampled marker when
/// the panel resizes, fires ControlPointChanged per mutation, keeps its
/// data queryable while hidden and leaves TextBox focus intact on two
/// viewport sizes.
#[test]
fn path2d_queries_reflow_and_keep_focus_on_two_viewports() {
    let (session, small, large) = path2d_session();
    let small_lines = lines(session.client(small).unwrap());
    let large_lines = lines(session.client(large).unwrap());
    assert_eq!(
        small_lines,
        [
            "initial 80 20,67.75 80 261.25 160 261.25 80 0 true true true true true",
            "events 2",
            "resized 160 40,135.5 80 329 240 329 160 0 true true true true true",
            "hidden 160 40,135.5 80 329 240 329 160 0 true true false true true",
            "hidden path false false 160 true true 2",
        ]
    );
    assert_eq!(
        large_lines,
        [
            "initial 480 120,127.75 480 441.25 960 441.25 480 0 true true true true true",
            "events 2",
            "resized 960 240,255.5 480 569 1440 569 960 0 true true true true true",
            "hidden 960 240,255.5 480 569 1440 569 960 0 true true false true true",
            "hidden path false false 960 true true 2",
        ]
    );
}

#[test]
fn path2d_samples_and_bounds_match_studio() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    let gui = service(&server, "StarterGui");
    let screen = add_under(&server, gui, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Curve",
        r#"
        local frame = Instance.new("Frame")
        frame.Size = UDim2.fromOffset(400, 200)
        frame.Parent = script.Parent
        local path = Instance.new("Path2D")
        path.Parent = frame
        path:SetControlPoints({
            Path2DControlPoint.new(UDim2.new(0.1, 10, 0.2, -10), UDim2.new(), UDim2.new(0.05, 0, 0, 0)),
            Path2DControlPoint.new(UDim2.new(0.8, 60, 0.9, 40), UDim2.new(0.05, 0, 0, 0), UDim2.new()),
        })
        local function n(v)
            return string.format("%g", math.round(v * 1000) / 1000 + 0)
        end
        local function xy(v)
            return n(v.X) .. "," .. n(v.Y)
        end
        local function scale(u)
            return n(u.X.Scale) .. "," .. n(u.Y.Scale)
        end
        local rect = path:GetBoundingRect()
        print("rect", xy(rect.Min), xy(rect.Max))
        print("length", n(path:GetLength()))
        local captured = {
            [0] = Vector2.new(60, 0),
            [0.25] = Vector2.new(442.839, 241.466),
            [0.5] = Vector2.new(496.633, 284.515),
            [0.75] = Vector2.new(428.405, 257.407),
            [1] = Vector2.new(-50.036, 5.407),
        }
        for _, t in { 0, 0.25, 0.5, 0.75, 1 } do
            print(t, scale(path:GetPositionOnCurve(t)), xy(path:GetTangentOnCurve(t)),
                scale(path:GetPositionOnCurveArcLength(t)),
                (path:GetTangentOnCurveArcLength(t) - captured[t]).Magnitude < 0.005)
        end
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Curve", 1).unwrap();
    session.run_for(0.2);
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "rect 49,87 381.873,279",
            "length 383.3",
            "0 0.125,0.15 60,0 0.125,0.15 true",
            "0.25 0.282,0.298 401.25,213.75 0.34,0.361 true",
            "0.5 0.575,0.625 495,285 0.549,0.596 true",
            "0.75 0.849,0.952 341.25,213.75 0.758,0.84 true",
            "1 0.95,1.1 -60,0 0.951,1.1 true",
        ]
    );
}

const PATH_BOUNDS: &str = r#"
    local function host()
        if game:GetService("RunService"):IsServer() then
            return game:GetService("StarterGui")
        end
        return game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
    end
    local Point, at = Path2DControlPoint.new, UDim2.fromOffset
    local screen = Instance.new("ScreenGui")
    screen.Parent = host()
    local frame = Instance.new("Frame")
    frame.Position = at(100, 50)
    frame.Size = at(400, 200)
    frame.Parent = screen
    local path = Instance.new("Path2D")
    path.Parent = frame
    task.wait(0.1)
    local function report(label)
        local r = path:GetBoundingRect()
        local function n(v)
            return tostring(math.round(v * 1000) / 1000)
        end
        print(label, n(r.Min.X) .. "," .. n(r.Min.Y), n(r.Max.X) .. "," .. n(r.Max.Y))
    end
    path:SetControlPoints({ Point(at(20, 30)), Point(at(320, 130)) })
    for _, thickness in { 1, 4, 10, 0 } do
        path.Thickness = thickness
        report("line " .. thickness)
    end
    path.Thickness = 4
    path:SetControlPoints({
        Point(at(20, 30), at(0, 0), at(100, 120)),
        Point(at(320, 130), at(-100, -160), at(0, 0)),
    })
    report("curve")
    frame.Position = at(0, 0)
    report("moved")
    task.wait(0.1)
    report("laid out")
    frame.Position = at(100, 50)
    frame.Rotation = 90
    task.wait(0.1)
    report("turned")
    frame.Rotation = 0
    task.wait(0.1)
    path.Visible = false
    report("hidden")
"#;

#[test]
fn path2d_bounds_use_the_last_layout_and_only_clients_add_the_top_bar() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(&server, "ServerScriptService", "Bounds", PATH_BOUNDS);
    let starter = service(&server, "StarterPlayer");
    let scripts = add_under(
        &server,
        starter,
        "StarterPlayerScripts",
        "StarterPlayerScripts",
        "",
    );
    add_under(&server, scripts, "LocalScript", "Bounds", PATH_BOUNDS);
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Curve", 1).unwrap();
    session.run_for(1.0);
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "line 1 119,137 421,239",
            "line 4 117.5,135.5 422.5,240.5",
            "line 10 114.5,132.5 425.5,243.5",
            "line 0 120,138 420,238",
            "curve 117.5,135.5 422.5,240.5",
            "moved 117.5,135.5 422.5,240.5",
            "laid out 17.5,85.5 322.5,190.5",
            "turned 267.5,25.5 372.5,330.5",
            "hidden 117.5,135.5 422.5,240.5",
        ]
    );
    assert_eq!(
        lines(session.server()),
        [
            "line 1 119,79 421,181",
            "line 4 117.5,77.5 422.5,182.5",
            "line 10 114.5,74.5 425.5,185.5",
            "line 0 120,80 420,180",
            "curve 117.5,77.5 422.5,182.5",
            "moved 117.5,77.5 422.5,182.5",
            "laid out 17.5,27.5 322.5,132.5",
            "turned 267.5,-32.5 372.5,272.5",
            "hidden 117.5,77.5 422.5,182.5",
        ]
    );
}
