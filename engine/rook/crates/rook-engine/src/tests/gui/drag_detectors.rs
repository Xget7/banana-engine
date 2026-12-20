use crate::tests::*;

fn drag_session() -> (Session, usize, usize) {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    let starter = service(&server, "StarterPlayer");
    let scripts = add_under(
        &server,
        starter,
        "StarterPlayerScripts",
        "StarterPlayerScripts",
        "",
    );
    add_under(
        &server,
        scripts,
        "LocalScript",
        "DragProbe",
        r#"
        local players = game:GetService("Players")
        local uis = game:GetService("UserInputService")
        local gui = players.LocalPlayer:WaitForChild("PlayerGui")
        local screen = Instance.new("ScreenGui")
        screen.Name = "DragProbe"
        screen.Parent = gui
        local panel = Instance.new("Frame")
        panel.Name = "Panel"
        panel.Position = UDim2.fromOffset(50, 50)
        panel.Size = UDim2.fromOffset(80, 40)
        panel.Parent = screen
        local ref = Instance.new("Frame")
        ref.Name = "Ref"
        ref.Position = UDim2.fromOffset(5, 6)
        ref.Rotation = 30
        ref.Parent = screen
        local field = Instance.new("TextBox")
        field.Name = "Field"
        field.Size = UDim2.fromOffset(100, 30)
        field.Position = UDim2.fromOffset(180, 300)
        field.Parent = screen
        local det = Instance.new("UIDragDetector")
        det.Name = "Drag"
        det.DragStyle = Enum.UIDragDetectorDragStyle.Scriptable
        det.DragRelativity = Enum.UIDragDetectorDragRelativity.Relative
        det.ResponseStyle = Enum.UIDragDetectorResponseStyle.Offset
        det.MinDragTranslation = UDim2.fromOffset(-100, -100)
        det.MaxDragTranslation = UDim2.fromOffset(100, 100)
        det.Parent = panel
        task.wait(0.05)
        field:CaptureFocus()
        det:SetDragStyleFunction(function(input)
            return UDim2.fromOffset(input.X - start_x, input.Y - start_y), 0
        end)
        local order = {}
        det:AddConstraintFunction(1, function(p, r)
            table.insert(order, "high")
            return UDim2.fromOffset(p.X.Offset * 2, p.Y.Offset), r
        end)
        det:AddConstraintFunction(0, function(p, r)
            table.insert(order, "low")
            return UDim2.fromOffset(p.X.Offset + 5, p.Y.Offset), r
        end)
        local events = 0
        det.DragStart:Connect(function(pos)
            start_x, start_y = pos.X, pos.Y
            events += 1
            print("start", pos.X, pos.Y)
        end)
        det.DragContinue:Connect(function(pos)
            events += 1
        end)
        det.DragEnd:Connect(function(pos)
            events += 1
            print("end", pos.X, pos.Y)
        end)
        local function v(p)
            return string.format("%g,%g", math.round(p.X * 100) / 100 + 0, math.round(p.Y * 100) / 100 + 0)
        end
        local hits = 0
        panel:GetPropertyChangedSignal("AbsolutePosition"):Connect(function() hits += 1 end)
        local p0 = det:GetReferencePosition()
        print("ref", p0 == panel.Position, det:GetReferenceRotation(), v(panel.AbsolutePosition), v(panel.AbsoluteSize))
        det.ReferenceUIInstance = ref
        local p1 = det:GetReferencePosition()
        print("override", p1 == ref.Position, det:GetReferenceRotation())
        det.ReferenceUIInstance = nil
        task.wait(2)
        local d = det.DragUDim2
        print("done", events, #order, table.concat(order, ","), d.X.Scale, d.X.Offset, d.Y.Scale, d.Y.Offset, det.DragRotation, v(panel.AbsolutePosition), v(panel.AbsoluteSize), hits > 0, field:IsFocused(), uis:GetFocusedTextBox() == field)
        field:CaptureFocus()
        task.wait(0.05)
        panel.Visible = false
        task.wait(0.05)
        print("hidden", panel.Visible, v(panel.AbsolutePosition), v(panel.AbsoluteSize), field:IsFocused(), uis:GetFocusedTextBox() == field)
        field:ReleaseFocus()
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let small = session.join("Small", 1).unwrap();
    let large = session.join("Large", 2).unwrap();
    session.client_mut(small).unwrap().set_viewport(320, 600);
    session.client_mut(large).unwrap().set_viewport(1920, 1080);
    session.run_for(0.3);
    (session, small, large)
}

#[test]
fn uidrag_detector_scriptable_drag_constraints_and_focus_on_two_viewports() {
    let (mut session, small, large) = drag_session();
    for _ in 0..6 {
        // Let the probe reach its task.wait(2) before the drag begins.
        session.run_for(0.05);
    }
    for index in [small, large] {
        session.input(index, InputEvent::MouseMove { x: 90.0, y: 128.0 });
        session.input(
            index,
            InputEvent::MouseButton {
                button: 1,
                down: true,
            },
        );
        session.input(index, InputEvent::MouseMove { x: 130.0, y: 148.0 });
        session.input(index, InputEvent::MouseMove { x: 110.0, y: 138.0 });
        session.input(
            index,
            InputEvent::MouseButton {
                button: 1,
                down: false,
            },
        );
        session.run_for(0.1);
    }
    session.run_for(2.1);
    let small_lines = lines(session.client(small).unwrap());
    let large_lines = lines(session.client(large).unwrap());
    assert_eq!(
        small_lines,
        [
            "ref true 0 50,50 80,40",
            "override true 30",
            "start 90 128",
            "end 110 138",
            "done 4 4 low,high,low,high 0 50 0 10 0 100,60 80,40 true false false",
            "hidden false 100,60 80,40 true true",
        ]
    );
    assert_eq!(large_lines, small_lines);
}
