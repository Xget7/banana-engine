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
            "initial 80 20,67.75 0 67.75 80 67.75 80 0 true true true true true",
            "events 2",
            "resized 160 40,135.5 0 135.5 160 135.5 160 0 true true true true true",
            "hidden 160 40,135.5 0 135.5 160 135.5 160 0 true true false true true",
            "hidden path false false 160 true true 2",
        ]
    );
    assert_eq!(
        large_lines,
        [
            "initial 480 120,127.75 0 127.75 480 127.75 480 0 true true true true true",
            "events 2",
            "resized 960 240,255.5 0 255.5 960 255.5 960 0 true true true true true",
            "hidden 960 240,255.5 0 255.5 960 255.5 960 0 true true false true true",
            "hidden path false false 960 true true 2",
        ]
    );
}
