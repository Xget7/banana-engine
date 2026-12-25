use crate::tests::*;

/// Desktop has no accelerometer, gyroscope or headset: the sensor InputObjects
/// are persistent zero vectors (Accelerometer for acceleration and gravity,
/// Gyro for rotation), rotation's CFrame and every UserCFrame are the
/// identity, RecenterUserHeadCFrame does nothing, and bad UserCFrame
/// arguments are rejected. The server refuses the sensor queries.
#[test]
fn user_input_service_device_queries_without_hardware() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Sensors",
        r#"
        local uis = game:GetService("UserInputService")
        print("server", uis.AccelerometerEnabled, uis.GyroscopeEnabled, uis.VREnabled)
        for _, name in { "GetDeviceAcceleration", "GetDeviceGravity", "GetDeviceRotation" } do
            print("server sensor", pcall(function() return uis[name](uis) end))
        end
        print("server cf", uis:GetUserCFrame(Enum.UserCFrame.Head) == CFrame.new())
        "#,
    );
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Sensors",
        r#"
        local uis = game:GetService("UserInputService")
        local function sensor(tag, o)
            print(tag, o.ClassName, o.UserInputType.Name, o.KeyCode.Name, o.Position, o.Delta)
        end
        print("flags", uis.AccelerometerEnabled, uis.GyroscopeEnabled, uis.VREnabled)
        local a = uis:GetDeviceAcceleration()
        sensor("accel", a)
        print("same", uis:GetDeviceAcceleration() == a)
        local g = uis:GetDeviceGravity()
        sensor("gravity", g)
        print("same gravity", uis:GetDeviceGravity() == g)
        local d, cf = uis:GetDeviceRotation()
        sensor("rot", d)
        print("rotcf", cf == CFrame.new(), typeof(cf), uis:GetDeviceRotation() == d)
        print("recenter", pcall(function() uis:RecenterUserHeadCFrame() end))
        print("cf", uis:GetUserCFrame(Enum.UserCFrame.Head) == CFrame.new(),
            uis:GetUserCFrame(Enum.UserCFrame.LeftHand) == CFrame.new(),
            uis:GetUserCFrame(Enum.UserCFrame.Floor) == CFrame.new())
        local ok, err = pcall(function() return uis:GetUserCFrame() end)
        print("cf missing", ok, err)
        local ok2, err2 = pcall(function()
            return uis:GetUserCFrame(Enum.KeyCode.LeftShift)
        end)
        print("cf wrong", ok2, err2)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Sensors", 1).unwrap();
    session.run_for(0.1);
    assert_eq!(
        lines(session.server()),
        [
            "server false false false",
            "server sensor false GetDeviceAcceleration data can only be used from local scripts",
            "server sensor false GetDeviceGravity data can only be used from local scripts",
            "server sensor false GetDeviceRotation data can only be used from local scripts",
            "server cf true",
        ]
    );
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "flags false false false",
            "accel InputObject Accelerometer None 0, 0, 0 0, 0, 0",
            "same true",
            "gravity InputObject Accelerometer None 0, 0, 0 0, 0, 0",
            "same gravity true",
            "rot InputObject Gyro None 0, 0, 0 0, 0, 0",
            "rotcf true CFrame true",
            "recenter true",
            "cf true true true",
            "cf missing false Argument 1 missing or nil",
            "cf wrong false Unable to cast KeyCode to UserCFrame",
        ]
    );
}

/// CreateVirtualInput makes an Object for the main viewport or a
/// parented LayerCollector target on both sides; it rejects a target that is
/// unparented, destroyed, not a LayerCollector or not an Instance, and a
/// server VirtualInput cannot send input.
#[test]
fn user_input_service_creates_virtual_input_with_checked_target() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Virtual",
        r#"
        local uis = game:GetService("UserInputService")
        local ok, vi = pcall(function() return uis:CreateVirtualInput() end)
        if not ok then
            print("server", ok, vi)
            return
        end
        print("server", ok, typeof(vi), vi.ClassName, typeof(workspace))
        for _, name in {"SendMouseButton", "SendMousePosition", "SendMouseDelta",
            "SendTextInput", "SendPointerAction"} do
            local success, result = pcall(function() return vi[name](vi) end)
            print("missing", name, success, result)
        end
        task.wait(0.15)
        local calls = {
            {"key", function() vi:SendKey(true, Enum.KeyCode.Q) end},
            {"mouse-button", function()
                vi:SendMouseButton(Vector2.new(10, 10),
                    Enum.UserInputType.MouseButton1, true)
            end},
            {"mouse-position", function() vi:SendMousePosition(Vector2.new(10, 10)) end},
            {"mouse-delta", function() vi:SendMouseDelta(Vector2.new(2, 3)) end},
            {"text", function() vi:SendTextInput("server") end},
            {"pointer", function()
                vi:SendPointerAction(Vector2.new(10, 10), { Wheel = 1 })
            end},
        }
        for _, call in calls do
            local success, result = pcall(call[2])
            print("deny", call[1], success, result)
        end
        "#,
    );
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Virtual",
        r#"
        local uis = game:GetService("UserInputService")
        uis.InputBegan:Connect(function(input)
            print("client input", input.UserInputType.Name, input.KeyCode.Name)
        end)
        local vi = uis:CreateVirtualInput()
        print("main", vi.ClassName, typeof(vi))
        for _, name in {"SendMouseButton", "SendMousePosition", "SendMouseDelta",
            "SendTextInput", "SendPointerAction"} do
            local success, result = pcall(function() return vi[name](vi) end)
            print("missing", name, success, result)
        end
        local target = Instance.new("ScreenGui")
        print("other type", typeof(target), typeof(workspace))
        local ok, err = pcall(function() return uis:CreateVirtualInput(target) end)
        print("unparented", ok, err)
        target.Parent = game.Players.LocalPlayer:WaitForChild("PlayerGui")
        local yes = uis:CreateVirtualInput(target)
        print("target", yes.ClassName, yes ~= vi, typeof(yes))
        local ok2, err2 = pcall(function() return uis:CreateVirtualInput(workspace) end)
        print("not-layer", ok2, err2)
        local ok3, err3 = pcall(function() return uis:CreateVirtualInput("x") end)
        print("not-instance", ok3, err3)
        target:Destroy()
        local ok4, err4 = pcall(function() return uis:CreateVirtualInput(target) end)
        print("destroyed", ok4, err4)
        task.wait(0.25)
        print("client done")
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Virtual", 1).unwrap();
    session.run_for(0.3);
    assert_eq!(
        lines(session.server()),
        [
            "server true Object VirtualInput Instance",
            "missing SendMouseButton false Argument 1 missing or nil",
            "missing SendMousePosition false Argument 1 missing or nil",
            "missing SendMouseDelta false Argument 1 missing or nil",
            "missing SendTextInput false Argument 1 missing or nil",
            "missing SendPointerAction false Argument 1 missing or nil",
            "deny key false VirtualInput: the input pipeline is not attached to this VirtualInput's DataModel.",
            "deny mouse-button false VirtualInput: the input pipeline is not attached to this VirtualInput's DataModel.",
            "deny mouse-position false VirtualInput: the input pipeline is not attached to this VirtualInput's DataModel.",
            "deny mouse-delta false VirtualInput: the input pipeline is not attached to this VirtualInput's DataModel.",
            "deny text false VirtualInput: the input pipeline is not attached to this VirtualInput's DataModel.",
            "deny pointer false VirtualInput: the input pipeline is not attached to this VirtualInput's DataModel.",
        ]
    );
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "main VirtualInput Object",
            "missing SendMouseButton false Argument 1 missing or nil",
            "missing SendMousePosition false Argument 1 missing or nil",
            "missing SendMouseDelta false Argument 1 missing or nil",
            "missing SendTextInput false Argument 1 missing or nil",
            "missing SendPointerAction false Argument 1 missing or nil",
            "other type Instance Instance",
            "unparented false VirtualInput target must be parented to the DataModel",
            "target VirtualInput true Object",
            "not-layer false VirtualInput target must be a LayerCollector",
            "not-instance false Unable to cast value to Object",
            "destroyed false VirtualInput target has been destroyed",
            "client done",
        ]
    );
}

#[test]
fn a_right_click_over_a_button_is_its_secondary_activation() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Clicks",
        r##"
        local vi = game:GetService("UserInputService"):CreateVirtualInput()
        local button = Instance.new("TextButton")
        button.Size = UDim2.fromOffset(100, 100)
        button.Parent = script.Parent
        script.Parent.IgnoreGuiInset = true
        button.SecondaryActivated:Connect(function(...)
            print("secondary", select("#", ...), (...).UserInputType.Name)
        end)
        button.MouseButton2Click:Connect(function() print("click") end)
        button.MouseButton2Up:Connect(function() print("up") end)
        local function press(kind, at)
            vi:SendMouseButton(at, kind, true)
            task.wait(0.05)
        end
        local function release(kind, at)
            vi:SendMousePosition(at)
            vi:SendMouseButton(at, kind, false)
            task.wait(0.05)
        end
        local over, away = Vector2.new(50, 50), Vector2.new(300, 300)
        local right = Enum.UserInputType.MouseButton2
        task.wait(0.05)
        vi:SendMousePosition(over)
        task.wait(0.05)
        press(right, over)
        release(right, over)
        print("left")
        press(Enum.UserInputType.MouseButton1, over)
        release(Enum.UserInputType.MouseButton1, over)
        print("away")
        press(right, over)
        release(right, away)
        "##,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Clicks", 1).unwrap();
    session.run_for(0.6);
    assert_eq!(
        lines(session.client(index).unwrap()),
        ["click", "secondary 1 MouseButton2", "up", "left", "away"]
    );
}

#[test]
fn the_wheel_over_a_page_layout_turns_one_page() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Pages",
        r##"
        local vi = game:GetService("UserInputService"):CreateVirtualInput()
        local holder = Instance.new("Frame")
        holder.Size = UDim2.fromOffset(100, 100)
        holder.Parent = script.Parent
        script.Parent.IgnoreGuiInset = true
        local layout = Instance.new("UIPageLayout")
        layout.Animated = false
        layout.SortOrder = Enum.SortOrder.LayoutOrder
        layout.Parent = holder
        for i = 1, 3 do
            local page = Instance.new("TextButton")
            page.Name, page.LayoutOrder = "P" .. i, i
            page.Parent = holder
        end
        local function wheel(at, amount)
            vi:SendMousePosition(at)
            vi:SendPointerAction(at, { Wheel = amount })
            task.wait(0.05)
            print(layout.CurrentPage.Name)
        end
        local over = Vector2.new(50, 50)
        task.wait(0.05)
        wheel(over, -3)
        wheel(over, 1)
        wheel(over, 1)
        wheel(Vector2.new(300, 300), -1)
        layout.ScrollWheelInputEnabled = false
        wheel(over, -1)
        "##,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Pages", 1).unwrap();
    session.run_for(0.5);
    assert_eq!(
        lines(session.client(index).unwrap()),
        ["P2", "P1", "P1", "P1", "P1"]
    );
}

#[test]
fn a_touch_screen_is_the_preferred_input_until_a_key() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Preferred",
        r#"
        local uis = game:GetService("UserInputService")
        uis:GetPropertyChangedSignal("PreferredInput"):Connect(function()
            print(uis.PreferredInput.Name)
        end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Toucher", 1).unwrap();
    session.run_for(0.1);
    session.input(index, InputEvent::TouchScreen);
    session.input(
        index,
        InputEvent::Key {
            code: "W".into(),
            down: true,
        },
    );
    session.run_for(0.1);
    assert_eq!(
        lines(session.client(index).unwrap()),
        ["Touch", "KeyboardAndMouse"]
    );
}
