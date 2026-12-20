use crate::tests::*;

fn scrolling_session() -> (Session, usize, usize) {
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
        "ScrollProbe",
        r#"
        local uis = game:GetService("UserInputService")
        local player = game:GetService("Players").LocalPlayer
        local gui = player:WaitForChild("PlayerGui")
        local screen = Instance.new("ScreenGui")
        screen.Name = "ScrollHud"
        screen.Parent = gui
        local frame = Instance.new("ScrollingFrame")
        frame.Name = "List"
        frame.Position = UDim2.fromOffset(20, 120)
        frame.Size = UDim2.fromOffset(200, 120)
        frame.CanvasSize = UDim2.fromOffset(0, 800)
        frame.Parent = screen
        local child = Instance.new("Frame")
        child.Size = UDim2.fromScale(1, 0.1)
        child.Position = UDim2.fromOffset(0, 400)
        child.Parent = frame
        local box = Instance.new("TextBox")
        box.Name = "Focus"
        box.Position = UDim2.fromOffset(240, 120)
        box.Size = UDim2.fromOffset(60, 30)
        box.Parent = screen
        task.wait(0.1)
        box:CaptureFocus()
        assert(box:IsFocused() and uis:GetFocusedTextBox() == box)
        local vi = uis:CreateVirtualInput()
        local zero = Vector2.new(0, 0)
        print("start", frame:GetScrollVelocity() == zero, workspace.CurrentCamera.ViewportSize,
            frame.AbsoluteSize, frame.AbsoluteWindowSize)
        print("reset-zero", pcall(function() return frame:ResetScrollVelocity() end),
            frame:GetScrollVelocity() == zero)
        local plain = Instance.new("Frame")
        local ok1, err1 = pcall(function() return plain:GetScrollVelocity() end)
        local ok2, err2 = pcall(function() return frame.GetScrollVelocity() end)
        local ok3, err3 = pcall(function() return plain:ResetScrollVelocity() end)
        print("bad", ok1, err1)
        print("dot", ok2, err2)
        print("bad reset", ok3, err3)
        local bounds = {
            frame.AbsolutePosition, frame.AbsoluteSize, frame.AbsoluteWindowSize,
            box.AbsolutePosition, box.AbsoluteSize,
        }
        vi:SendPointerAction(Vector2.new(120, 238), { Wheel = -1 })
        task.wait()
        local rolling = frame:GetScrollVelocity()
        local pos1 = frame.CanvasPosition
        print("rolling", rolling.X == 0, rolling.Y > 0, rolling.Y <= 2500, pos1.Y >= 0, pos1.Y < 100)
        task.wait(0.05)
        local slower = frame:GetScrollVelocity()
        print("slower", slower.Y > 0, slower.Y < rolling.Y, frame.CanvasPosition.Y > pos1.Y)
        frame:ResetScrollVelocity()
        local stopped = frame.CanvasPosition
        print("reset", frame:GetScrollVelocity() == zero, stopped.Y > pos1.Y)
        task.wait(0.2)
        print("stays", frame:GetScrollVelocity() == zero, frame.CanvasPosition == stopped)
        local after = {
            frame.AbsolutePosition, frame.AbsoluteSize, frame.AbsoluteWindowSize,
            box.AbsolutePosition, box.AbsoluteSize,
        }
        local same = true
        for i = 1, 5 do if bounds[i] ~= after[i] then same = false end end
        print("layout", same)
        print("focus", box:IsFocused(), uis:GetFocusedTextBox() == box)
        box:ReleaseFocus()
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let small = session.join("Small", 1).unwrap();
    let large = session.join("Large", 2).unwrap();
    session.client_mut(small).unwrap().set_viewport(320, 600);
    session.client_mut(large).unwrap().set_viewport(1920, 1080);
    session.run_for(1.2);
    (session, small, large)
}

/// Wheel scrolling reports its current inertial velocity in pixels per
/// second, decays as it coasts, stops when reset, and leaves the frame
/// bounds, viewport and TextBox focus alone on two viewport sizes.
#[test]
fn scroll_velocity_tracks_the_wheel_and_resets_on_two_viewports() {
    let (session, small, large) = scrolling_session();
    let small_lines = lines(session.client(small).unwrap());
    let large_lines = lines(session.client(large).unwrap());
    for out in [&small_lines, &large_lines] {
        assert_eq!(out.len(), 11, "{out:?}");
        assert!(out[0].starts_with("start true "), "{out:?}");
        assert!(out[0].ends_with(" 200, 120 187, 120"), "{out:?}");
        assert_eq!(out[1], "reset-zero true true");
        assert_eq!(
            out[2],
            "bad false GetScrollVelocity is not a valid member of Frame \"Frame\""
        );
        assert_eq!(
            out[3],
            "dot false Expected ':' not '.' calling member function GetScrollVelocity"
        );
        assert_eq!(
            out[4],
            "bad reset false ResetScrollVelocity is not a valid member of Frame \"Frame\""
        );
        assert_eq!(out[5], "rolling true true true true true");
        assert_eq!(out[6], "slower true true true");
        assert_eq!(out[7], "reset true true");
        assert_eq!(out[8], "stays true true");
        assert_eq!(out[9], "layout true");
        assert_eq!(out[10], "focus true true");
    }
    assert!(small_lines[0].contains("320, 600"), "{small_lines:?}");
    assert!(large_lines[0].contains("1920, 1080"), "{large_lines:?}");
}

/// The server has no wheel input to coast a frame, so its velocity stays
/// zero and both calls still validate and succeed on a ScrollingFrame.
#[test]
fn scroll_velocity_is_zero_on_the_server() {
    let server = Server::new(&Options::default()).unwrap();
    server
        .run_extra_script(
            r#"
            local f = Instance.new("ScrollingFrame")
            local zero = Vector2.new(0, 0)
            print("server", f:GetScrollVelocity() == zero, pcall(function() return f:ResetScrollVelocity() end), f:GetScrollVelocity() == zero)
            local ok, err = pcall(function() return (Instance.new("Frame")):GetScrollVelocity() end)
            print("server bad", ok, err)
            "#,
        )
        .unwrap();
    assert_eq!(
        lines(&server),
        [
            "server true true true",
            "server bad false GetScrollVelocity is not a valid member of Frame \"Frame\"",
        ]
    );
}
