use crate::tests::*;

/// A VirtualInput injects keys, text, mouse position, buttons, deltas and
/// pointer actions through the client's real input pipeline; engine frame
/// steps deliver them to UserInputService, ContextActionService and a
/// focused TextBox.
#[test]
fn virtual_input_injects_events_into_the_client_pipeline() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Virtual",
        r#"
        local uis = game:GetService("UserInputService")
        local cas = game:GetService("ContextActionService")
        local vi = uis:CreateVirtualInput()
        cas:BindAction("q", function(name, state) print("bound", state.Name) end,
            false, Enum.KeyCode.Q)
        uis.InputBegan:Connect(function(input, processed)
            if input.UserInputType == Enum.UserInputType.Keyboard then
                print("key begin", input.KeyCode.Name, processed)
            elseif input.UserInputType == Enum.UserInputType.MouseButton1 then
                print("mouse begin", input.UserInputType.Name, input.Position.X,
                    input.Position.Y)
            end
        end)
        uis.InputEnded:Connect(function(input, processed)
            if input.UserInputType == Enum.UserInputType.Keyboard then
                print("key end", input.KeyCode.Name, processed)
            elseif input.UserInputType == Enum.UserInputType.MouseButton1 then
                print("mouse end", input.UserInputType.Name)
            end
        end)
        uis.InputChanged:Connect(function(input)
            if input.UserInputType == Enum.UserInputType.MouseMovement then
                print("move", input.Delta.X, input.Delta.Y)
            elseif input.UserInputType == Enum.UserInputType.MouseWheel then
                print("wheel", input.Position.Z)
            end
        end)
        uis.InputChanged:Connect(function(input, processed)
            if input.UserInputType == Enum.UserInputType.TextInput then
                print("typed", processed)
            end
        end)
        uis.PointerAction:Connect(function(wheel, pan, pinch)
            print("pointer", wheel, pan.X, pan.Y, pinch)
        end)
        local box = Instance.new("TextBox")
        box.Size = UDim2.fromOffset(200, 40)
        box.Parent = script.Parent
        task.wait(0.05)
        vi:SendKey(true, Enum.KeyCode.Q)
        task.wait(0.05)
        vi:SendKey(false, Enum.KeyCode.Q)
        task.wait(0.05)
        box:CaptureFocus()
        task.wait(0.05)
        vi:SendTextInput("hel\nlo")
        task.wait(0.05)
        print("text", box.Text)
        vi:SendKey(true, Enum.KeyCode.Backspace)
        vi:SendKey(false, Enum.KeyCode.Backspace)
        task.wait(0.05)
        print("after bs", box.Text)
        box:ReleaseFocus(false)
        task.wait(0.05)
        vi:SendMousePosition(Vector2.new(40, 50))
        task.wait(0.05)
        print("mouse loc", uis:GetMouseLocation())
        vi:SendMouseButton(Vector2.new(40, 50), Enum.UserInputType.MouseButton1, true)
        task.wait(0.05)
        vi:SendMouseButton(Vector2.new(40, 50), Enum.UserInputType.MouseButton1, false)
        task.wait(0.05)
        local ok, err = pcall(function() vi:SendMouseDelta(Vector2.new(3, -2)) end)
        print("unlocked delta", ok, err)
        uis.MouseBehavior = Enum.MouseBehavior.LockCenter
        vi:SendMouseDelta(Vector2.new(3, -2))
        task.wait(0.05)
        vi:SendPointerAction(Vector2.new(10, 20), { Wheel = 1 })
        task.wait(0.05)
        vi:SendPointerAction(Vector2.new(10, 20), {
            Pan = Vector2.new(2, 3), Pinch = 0.5,
        })
        task.wait(0.05)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Virtual", 1).unwrap();
    session.run_for(1.2);
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "bound Begin",
            "key begin Q true",
            "bound End",
            "key end Q true",
            "typed true",
            "text hel lo",
            "key begin Backspace true",
            "key end Backspace true",
            "after bs hel l",
            "move 0 0",
            "mouse loc 40, 50",
            "mouse begin MouseButton1 40 -8",
            "mouse end MouseButton1",
            "unlocked delta false VirtualInput::SendMouseDelta: cursor is not locked.",
            "move 0 0",
            "move 3 -2",
            "wheel 1",
            "pointer 1 0 0 0",
            "wheel 3",
            "pointer 0 5 7.5 0.5",
        ]
    );
}

/// VirtualInput validation: bad arguments and state transitions fail
/// without queueing input, and a destroyed target rejects later sends.
#[test]
fn virtual_input_rejects_invalid_arguments_and_states() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Virtual",
        r#"
        local uis = game:GetService("UserInputService")
        local vi = uis:CreateVirtualInput()
        local function check(label, f)
            local ok, err = pcall(f)
            print(label, ok, err)
        end
        check("key-missing", function() vi:SendKey(true) end)
        check("key-type", function() vi:SendKey(true, true) end)
        check("key-core", function() vi:SendKey(true, Enum.KeyCode.Escape) end)
        check("key-repeat", function()
            vi:SendKey(true, Enum.KeyCode.A, true)
        end)
        check("key-repeat-release", function()
            vi:SendKey(false, Enum.KeyCode.Backspace, true)
        end)
        vi:SendKey(true, Enum.KeyCode.Backspace, true)
        task.wait(0.05)
        vi:SendKey(false, Enum.KeyCode.Backspace, false)
        task.wait(0.05)
        check("mouse-type", function()
            vi:SendMouseButton(Vector2.new(1, 1), Enum.UserInputType.Keyboard, true)
        end)
        check("mouse-pos", function()
            vi:SendMouseButton(Vector2.new(1e9, 1), Enum.UserInputType.MouseButton1,
                true)
        end)
        check("mouse-down", function()
            vi:SendMousePosition(Vector2.new(5, 5))
            vi:SendMouseButton(Vector2.new(5, 5), Enum.UserInputType.MouseButton1, true)
            vi:SendMouseButton(Vector2.new(5, 5), Enum.UserInputType.MouseButton1, true)
        end)
        task.wait(0.05)
        check("mouse-up", function()
            vi:SendMouseButton(Vector2.new(5, 5), Enum.UserInputType.MouseButton1, false)
        end)
        task.wait(0.05)
        check("mouse-up-again", function()
            vi:SendMouseButton(Vector2.new(5, 5), Enum.UserInputType.MouseButton1, false)
        end)
        check("pointer-type", function()
            vi:SendPointerAction(Vector2.new(1, 1), true)
        end)
        check("pointer-pan", function()
            vi:SendPointerAction(Vector2.new(1, 1), { Pan = 3 })
        end)
        check("pointer-wheel-text", function()
            vi:SendPointerAction(Vector2.new(1, 1), { Wheel = "x", Pinch = "x" })
        end)
        check("text-type", function() vi:SendTextInput({}) end)
        local target = Instance.new("ScreenGui")
        target.Parent = game.Players.LocalPlayer:WaitForChild("PlayerGui")
        local vi2 = uis:CreateVirtualInput(target)
        target:Destroy()
        check("target-destroyed", function()
            vi2:SendMousePosition(Vector2.new(1, 1))
        end)
        print("done")
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Virtual", 1).unwrap();
    session.run_for(0.8);
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "key-missing false Argument 2 missing or nil",
            "key-type false Unable to cast bool to KeyCode",
            "key-core false VirtualInput::SendKey: key is permanently bound to a CoreGUI core action. VirtualInput cannot process this key.",
            "key-repeat false VirtualInput::SendKey: isRepeatedKey is only valid for text manipulation keys.",
            "key-repeat-release true nil",
            "mouse-type false VirtualInput::SendMouseButton: unsupported button type.",
            "mouse-pos false VirtualInput position must be finite and within 1,000,000 pixels",
            "mouse-down false VirtualInput::SendMouseButton: duplicate button state.",
            "mouse-up true nil",
            "mouse-up-again false VirtualInput::SendMouseButton: duplicate button state.",
            "pointer-type false Unable to cast bool to Dictionary",
            "pointer-pan false Variant cast failed",
            "pointer-wheel-text true nil",
            "text-type true nil",
            "target-destroyed false VirtualInput target has been destroyed",
            "done",
        ]
    );
}

#[test]
fn virtual_input_measures_positions_from_its_screen_insets() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Virtual",
        r#"
        local uis = game:GetService("UserInputService")
        local vi = uis:CreateVirtualInput()
        local button = Instance.new("TextButton")
        button.Position = UDim2.fromOffset(100, 0)
        button.Size = UDim2.fromOffset(40, 20)
        button.Parent = script.Parent
        button.Activated:Connect(function() print("activated") end)
        vi:GetPropertyChangedSignal("ScreenInsets"):Connect(function()
            print("changed", vi.ScreenInsets.Name)
        end)
        print("default", vi.ScreenInsets)
        for _, insets in { "None", "DeviceSafeInsets", "CoreUISafeInsets", "TopbarSafeInsets" } do
            vi.ScreenInsets = Enum.ScreenInsets[insets]
            vi:SendMousePosition(Vector2.new(5, 10))
            task.wait(0.05)
            print(insets, uis:GetMouseLocation())
        end
        vi.ScreenInsets = Enum.ScreenInsets.CoreUISafeInsets
        local middle = button.AbsolutePosition + button.AbsoluteSize / 2
        for _, down in { true, false } do
            vi:SendMouseButton(middle, Enum.UserInputType.MouseButton1, down)
            task.wait(0.05)
        end
        vi:SendPointerAction(Vector2.new(7, 8), { Wheel = 1 })
        task.wait(0.05)
        print("wheel", uis:GetMouseLocation())
        local function check(label, f)
            local ok, err = pcall(f)
            print(label, ok, err)
        end
        check("limit", function() vi:SendMousePosition(Vector2.new(0, 999990)) end)
        check("wrong type", function() vi.ScreenInsets = true end)
        check("read only", function() vi.ClassName = "Part" end)
        check("unknown", function() vi.Nope = 1 end)
        local window = uis:CreateVirtualInput(script.Parent)
        window:SendMousePosition(Vector2.new(1, 2))
        window.ScreenInsets = Enum.ScreenInsets.CoreUISafeInsets
        for _, send in {
            function() window:SendMousePosition(Vector2.new(1, 2)) end,
            function() window:SendMouseButton(Vector2.new(1, 2), Enum.UserInputType.MouseButton1, true) end,
            function() window:SendPointerAction(Vector2.new(1, 2), { Wheel = 1 }) end,
        } do
            print("window", (pcall(send)))
        end
        window:SendKey(true, Enum.KeyCode.Q)
        print("done")
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Virtual", 1).unwrap();
    session.run_for(1.2);
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "default Enum.ScreenInsets.None",
            "None 5, 10",
            "changed DeviceSafeInsets",
            "DeviceSafeInsets 5, 10",
            "changed CoreUISafeInsets",
            "CoreUISafeInsets 5, 68",
            "changed TopbarSafeInsets",
            "TopbarSafeInsets 5, 10",
            "changed CoreUISafeInsets",
            "activated",
            "wheel 7, 66",
            "limit false VirtualInput position must be finite and within 1,000,000 pixels",
            "wrong type false Unable to assign property ScreenInsets. EnumItem, number, or string expected, got boolean",
            "read only false Unable to assign property ClassName. Property is read only",
            "unknown false Nope is not a valid member of VirtualInput \"VirtualInput\"",
            "window false",
            "window false",
            "window false",
            "done",
        ]
    );
}

#[test]
fn a_virtual_button_jumps_in_its_delta_and_never_hovers() {
    let out = touch_session(
        r#"
        uis.InputChanged:Connect(function() print("moved") end)
        for _, name in { "MouseEnter", "MouseLeave", "MouseButton1Click", "MouseButton1Up", "Activated" } do
            button[name]:Connect(function() print(name) end)
        end
        uis.InputBegan:Connect(function(input) print("began", input.Delta.X, input.Delta.Y) end)
        button.InputBegan:Connect(function(input)
            if input.UserInputType == Enum.UserInputType.MouseMovement then print("hover") end
        end)
        local inside, outside = Vector2.new(120, 130), Vector2.new(120, 330)
        local function press(at, down)
            vi:SendMouseButton(at, Enum.UserInputType.MouseButton1, down)
            task.wait(0.05)
        end
        press(inside, true)
        press(outside, false)
        press(inside, true)
        vi:SendMousePosition(outside)
        task.wait(0.05)
        press(outside, false)
        print("hovered first")
        vi:SendMousePosition(inside)
        task.wait(0.05)
        press(inside, true)
        vi:SendMousePosition(outside)
        task.wait(0.05)
        press(outside, false)
        print("other button")
        button.MouseButton2Up:Connect(function() print("MouseButton2Up") end)
        vi:SendMouseButton(outside, Enum.UserInputType.MouseButton2, true)
        task.wait(0.05)
        vi:SendMouseButton(inside, Enum.UserInputType.MouseButton2, false)
        task.wait(0.05)
        "#,
    );
    assert_eq!(
        out,
        [
            "began 120 188",
            "MouseButton1Click",
            "began 0 -200",
            "moved",
            "MouseButton1Click",
            "hovered first",
            "MouseEnter",
            "hover",
            "moved",
            "began 0 -200",
            "MouseLeave",
            "moved",
            "other button",
            "began 0 0"
        ]
    );
}

#[test]
fn what_is_dragged_stays_under_a_virtual_mouse() {
    let out = touch_session(
        r#"
        Instance.new("UIDragDetector", button)
        button.InputBegan:Connect(function(input)
            if input.UserInputType == Enum.UserInputType.MouseMovement then print("hover") end
        end)
        local function step(send)
            send()
            task.wait(0.05)
        end
        step(function() vi:SendMousePosition(Vector2.new(120, 130)) end)
        step(function() vi:SendMouseButton(Vector2.new(120, 130), Enum.UserInputType.MouseButton1, true) end)
        step(function() vi:SendMousePosition(Vector2.new(320, 330)) end)
        "#,
    );
    assert_eq!(out, ["hover"]);
}

#[test]
fn what_appears_under_a_still_virtual_mouse_hears_it_when_it_moves() {
    let out = touch_session(
        r#"
        for _, name in { "InputBegan", "InputChanged", "InputEnded" } do
            button[name]:Connect(function() print(name) end)
        end
        local function step(label, fn)
            print(label)
            fn()
            task.wait(0.05)
        end
        local function to(x) vi:SendMousePosition(Vector2.new(x, 130)) end
        button.Visible = false
        step("rest", function() to(120) end)
        step("show", function() button.Visible = true end)
        step("hide", function() button.Visible = false end)
        step("show", function() button.Visible = true end)
        step("move", function() to(122) end)
        "#,
    );
    assert_eq!(out, ["rest", "show", "hide", "show", "move", "InputBegan"]);
}

#[test]
fn a_virtual_move_hovers_and_a_button_jump_only_presses() {
    let out = touch_session(
        r#"
        for _, name in { "MouseEnter", "MouseLeave" } do
            button[name]:Connect(function() print(name) end)
        end
        button:GetPropertyChangedSignal("GuiState"):Connect(function() print(button.GuiState.Name) end)
        local inside, outside = Vector2.new(120, 130), Vector2.new(120, 330)
        local function step(label, fn)
            print(label)
            fn()
            task.wait(0.05)
        end
        local function press(at, down)
            vi:SendMouseButton(at, Enum.UserInputType.MouseButton1, down)
        end
        step("over", function() vi:SendMousePosition(inside) end)
        step("away", function() vi:SendMousePosition(outside) end)
        step("jump down", function() press(inside, true) end)
        step("up", function() press(inside, false) end)
        step("over", function() vi:SendMousePosition(inside + Vector2.one) end)
        step("down", function() press(inside, true) end)
        step("jump up", function() press(outside, false) end)
        step("away", function() vi:SendMousePosition(outside) end)
        step("over", function() vi:SendMousePosition(inside) end)
        step("hide", function() button.Visible = false end)
        "#,
    );
    assert_eq!(
        out.join(" "),
        "over MouseEnter Hover away MouseLeave Idle jump down Press up Hover over MouseEnter \
         down Press jump up Idle away MouseLeave over MouseEnter Hover hide Idle"
    );
}

#[test]
fn a_virtual_mouse_moves_on_after_what_it_was_over_is_collected() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    let source = format!(
        r#"{TOUCH}
        button.Visible = false
        local function to(x) vi:SendMousePosition(Vector2.new(x, 130)) end
        do
            local over = Instance.new("Frame")
            over.Position, over.Size = button.Position, button.Size
            over.Parent = script.Parent
            task.wait(0.05)
            to(120)
            task.wait(0.05)
            over.BackgroundColor3 = Color3.new(1, 0, 0)
            over:Destroy()
        end
        task.wait(1)
        to(122)
        task.wait(0.05)
        print("moved")
        "#
    );
    add_under(&server, screen, "LocalScript", "Touch", &source);
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Touch", 1).unwrap();
    session.run_for(0.6);
    let client = session.client_mut(index).unwrap();
    client.runtime.lua().gc_collect().unwrap();
    client.runtime.lua().gc_collect().unwrap();
    session.run_for(1.0);
    assert_eq!(lines(session.client(index).unwrap()), ["moved"]);
}

#[test]
fn a_locked_virtual_mouse_reports_the_center() {
    let out = touch_session(
        r#"
        uis.InputChanged:Connect(function(input) print(input.Delta.X, input.Delta.Y) end)
        local function step(label, fn)
            fn()
            task.wait(0.05)
            print(label)
        end
        step("moved", function() vi:SendMousePosition(Vector2.new(120, 130)) end)
        step("locked", function() uis.MouseBehavior = Enum.MouseBehavior.LockCenter end)
        step("delta", function() vi:SendMouseDelta(Vector2.new(4, 3)) end)
        step("released", function() uis.MouseBehavior = Enum.MouseBehavior.Default end)
        "#,
    );
    assert_eq!(
        out,
        [
            "0 0", "moved", "0 0", "locked", "4 3", "delta", "0 0", "released"
        ]
    );
}

#[test]
fn a_virtual_pinch_is_a_wheel_input() {
    let out = touch_session(
        r#"
        uis.InputChanged:Connect(function(input)
            print(input.UserInputType.Name, input.Position.Z)
        end)
        for _, pinch in { 1.5, 0 } do
            vi:SendPointerAction(Vector2.new(120, 130), { Pinch = pinch })
            task.wait(0.05)
        end
        "#,
    );
    assert_eq!(out, ["MouseWheel 1.5"]);
}

#[test]
fn a_mouse_is_idle_each_frame_and_turns_once_for_each_unit_scrolled() {
    let out = touch_session(
        r#"
        local mouse = game:GetService("Players").LocalPlayer:GetMouse()
        local forward, backward, idle, frames = 0, 0, 0, 0
        mouse.WheelForward:Connect(function() forward += 1 end)
        mouse.WheelBackward:Connect(function() backward += 1 end)
        local at = Vector2.new(120, 130)
        for _, gesture in {
            { Wheel = 0.25 },
            { Wheel = -3 },
            { Wheel = 1, Pan = Vector2.new(0, 4) },
            { Pinch = 2 },
            { Pan = Vector2.new(4, 0) },
        } do
            forward, backward = 0, 0
            vi:SendPointerAction(at, gesture)
            task.wait(0.05)
            print(forward, backward)
        end
        local run = game:GetService("RunService")
        mouse.Idle:Connect(function() idle += 1 end)
        run.RenderStepped:Connect(function() frames += 1 end)
        task.wait(0.5)
        print("idle each frame", frames > 0 and math.abs(idle - frames) <= 1)
        "#,
    );
    assert_eq!(
        out,
        ["1 0", "0 3", "5 0", "2 0", "0 0", "idle each frame true"]
    );
}

#[test]
fn a_refused_virtual_button_and_one_sent_where_the_cursor_is_are_no_movement() {
    let out = touch_session(
        r#"
        local at = Vector2.new(120, 130)
        vi:SendMousePosition(at)
        task.wait(0.05)
        uis.LastInputTypeChanged:Connect(function(kind) print(kind.Name) end)
        local function send(down)
            print(pcall(vi.SendMouseButton, vi, at, Enum.UserInputType.MouseButton2, down))
            task.wait(0.05)
        end
        send(true)
        send(true)
        vi:SendKey(true, Enum.KeyCode.K)
        vi:SendKey(false, Enum.KeyCode.K)
        task.wait(0.05)
        send(false)
        "#,
    );
    assert_eq!(
        out,
        [
            "true",
            "MouseButton2",
            "false VirtualInput::SendMouseButton: duplicate button state.",
            "Keyboard",
            "true",
            "MouseButton2",
        ]
    );
}

#[test]
fn a_virtual_touch_holds_the_left_button_and_keeps_the_preferred_input() {
    let out = touch_session(
        r#"
        for _, state in { Begin, End } do
            vi:SendTouch(1, state, Vector2.new(400, 400))
            task.wait(0.05)
            local held = uis:GetMouseButtonsPressed()
            print(uis.PreferredInput.Name, #held, held[1] and held[1].UserInputType.Name)
        end
        "#,
    );
    assert_eq!(
        out,
        ["KeyboardAndMouse 1 MouseButton1", "KeyboardAndMouse 0 nil"]
    );
}

#[test]
fn a_keys_input_object_is_at_the_mouse_in_window_coordinates() {
    let out = touch_session(
        r#"
        for _, signal in { uis.InputBegan, uis.InputEnded } do
            signal:Connect(function(input)
                if input.UserInputType == Enum.UserInputType.Keyboard then
                    print(input.Position.X, input.Position.Y)
                end
            end)
        end
        for _, at in { Vector2.new(120, 130), Vector2.new(20, 0) } do
            vi:SendMousePosition(at)
            task.wait(0.05)
            for _, down in { true, false } do
                vi:SendKey(down, Enum.KeyCode.J)
                task.wait(0.05)
            end
        end
        "#,
    );
    assert_eq!(out, ["120 188", "120 188", "20 58", "20 58"]);
}

const TOUCH: &str = r#"
    local uis = game:GetService("UserInputService")
    local vi = uis:CreateVirtualInput()
    vi.ScreenInsets = Enum.ScreenInsets.CoreUISafeInsets
    local Begin, Change, End = Enum.UserInputState.Begin, Enum.UserInputState.Change,
        Enum.UserInputState.End
    local button = Instance.new("TextButton")
    button.Position = UDim2.fromOffset(100, 100)
    button.Size = UDim2.fromOffset(100, 100)
    button.Parent = script.Parent
    task.wait(0.05)
"#;

fn touch_session(script: &str) -> Vec<String> {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    let source = format!("{TOUCH}{script}");
    add_under(&server, screen, "LocalScript", "Touch", &source);
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Touch", 1).unwrap();
    session.client_mut(index).unwrap().set_viewport(800, 600);
    session.run_for(3.0);
    lines(session.client(index).unwrap())
}

#[test]
fn a_virtual_finger_touches_the_screen() {
    let out = touch_session(
        r#"
        local first
        for _, name in { "TouchStarted", "TouchMoved", "TouchEnded" } do
            uis[name]:Connect(function(touch, processed)
                first = first or touch
                print(name, touch.UserInputType.Name, touch.UserInputState.Name,
                    touch.Position, touch.Delta, processed, touch == first)
            end)
        end
        uis.InputBegan:Connect(function(input) print("InputBegan", input.UserInputType.Name) end)
        button.InputBegan:Connect(function(input) print("button", input.UserInputState.Name) end)
        button.InputChanged:Connect(function(input) print("button", input.UserInputState.Name) end)
        button.InputEnded:Connect(function(input) print("button", input.UserInputState.Name) end)
        button.Activated:Connect(function(input, count) print("activated", input == first, count) end)
        button.TouchTap:Connect(function(at) print("tap", #at, at[1]) end)
        uis.TouchTap:Connect(function(at, processed) print("uis tap", at[1], processed) end)
        vi:SendTouch(1, Begin, Vector2.new(120, 130))
        print("queued")
        task.wait(0.05)
        print(uis:GetLastInputType().Name, uis.PreferredInput.Name)
        vi:SendTouch(1.2, Change, Vector2.new(123, 128))
        task.wait(0.05)
        vi:SendTouch(1, End, Vector2.new(123, 128))
        "#,
    );
    assert_eq!(
        out,
        [
            "queued",
            "button Begin",
            "InputBegan Touch",
            "TouchStarted Touch Begin 120, 130, 0 0, 0, 0 true true",
            "Touch KeyboardAndMouse",
            "button Change",
            "TouchMoved Touch Change 123, 128, 0 3, -2, 0 true true",
            "activated true 0",
            "button End",
            "TouchEnded Touch End 123, 128, 0 0, 0, 0 true true",
            "tap 1 123, 186",
            "uis tap 123, 128 true",
        ]
    );
}

#[test]
fn a_virtual_finger_keeps_the_element_it_touched_down_on() {
    let out = touch_session(
        r#"
        button.Activated:Connect(function() print("activated") end)
        button.InputChanged:Connect(function(input) print("changed", input.Position.X) end)
        button.InputEnded:Connect(function(input) print("ended", input.Position.X) end)
        uis.TouchEnded:Connect(function(_, processed) print("lifted", processed) end)
        uis.TouchStarted:Connect(function(touch, processed) print("down", touch.Position.X, processed) end)
        vi:SendTouch(1, Begin, Vector2.new(120, 130))
        vi:SendTouch(2, Begin, Vector2.new(20, 20))
        vi:SendTouch(1, Change, Vector2.new(300, 130))
        vi:SendTouch(1, End, Vector2.new(300, 130))
        "#,
    );
    assert_eq!(
        out,
        [
            "down 120 true",
            "down 20 false",
            "changed 300",
            "ended 300",
            "lifted false"
        ]
    );
}

#[test]
fn a_held_finger_long_presses_instead_of_tapping() {
    let out = touch_session(
        r#"
        button.Activated:Connect(function() print("activated") end)
        button.TouchTap:Connect(function() print("tap") end)
        uis.TouchTapInWorld:Connect(function(at) print("world", at) end)
        button.TouchLongPress:Connect(function(at, state) print("button", #at, state.Name) end)
        uis.TouchLongPress:Connect(function(_, state, processed)
            print("service", state.Name, processed)
        end)
        vi:SendTouch(1, Begin, Vector2.new(120, 130))
        task.wait(1.2)
        print("lifting")
        vi:SendTouch(1, End, Vector2.new(120, 130))
        task.wait(0.05)
        vi:SendTouch(2, Begin, Vector2.new(20, 20))
        vi:SendTouch(2, End, Vector2.new(20, 20))
        "#,
    );
    assert_eq!(
        out,
        [
            "button 1 Begin",
            "service Begin true",
            "lifting",
            "activated",
            "button 1 End",
            "service End true",
            "world 20, 78",
        ]
    );
}

#[test]
fn a_dragged_finger_pans_and_enters_what_it_crosses() {
    let out = touch_session(
        r#"
        button.InputBegan:Connect(function() print("entered") end)
        button.MouseButton1Up:Connect(function() print("up") end)
        button.Activated:Connect(function() print("activated") end)
        button.TouchPan:Connect(function(_, total, _, state) print("button", total.X, state.Name) end)
        uis.TouchPan:Connect(function(_, total, _, state, processed)
            print("service", total.X, state.Name, processed)
        end)
        vi:SendTouch(1, Begin, Vector2.new(50, 130))
        for _, x in { 60, 70, 150, 250 } do
            vi:SendTouch(1, Change, Vector2.new(x, 130))
        end
        vi:SendTouch(1, End, Vector2.new(250, 130))
        "#,
    );
    assert_eq!(
        out,
        [
            "service 20 Begin false",
            "entered",
            "button 100 Change",
            "service 100 Change true",
            "service 200 Change true",
            "service 200 End false",
        ]
    );
}

#[test]
fn a_finger_drags_past_the_slop_and_swipes_when_it_lifts() {
    let out = touch_session(
        r#"
        uis.TouchDrag:Connect(function(to, touches, processed)
            print("drag", to.Name, touches, processed)
        end)
        uis.TouchEnded:Connect(function() print("ended") end)
        button.TouchSwipe:Connect(function(to, touches) print("button", to.Name, touches) end)
        uis.TouchSwipe:Connect(function(to, touches, processed)
            print("swipe", to.Name, touches, processed)
        end)
        local At = Vector2.new(150, 150)
        for _, row in {
            { 12, 0, 0.03 }, { 16, 0, 0.2 }, { 40, 0, 0 }, { 40, 0, 0.05 }, { 40, 0, 0.3 },
            { -45, 0, 0.05 }, { 0, -45, 0.05 }, { 45, 45, 0.05 },
        } do
            local delta = Vector2.new(row[1], row[2])
            print("row", row[1], row[2], row[3])
            vi:SendTouch(1, Begin, At)
            task.wait(0.05)
            vi:SendTouch(1, Change, At + delta)
            if row[3] > 0 then
                task.wait(row[3])
            end
            vi:SendTouch(1, End, At + delta)
            task.wait(0.05)
        end
        "#,
    );
    let row = |delta: &str, drag: Option<&str>, swipe: Option<&str>| {
        let mut lines = vec![format!("row {delta}")];
        lines.extend(drag.map(|to| format!("drag {to} 1 true")));
        lines.push("ended".into());
        if let Some(to) = swipe {
            lines.extend([format!("button {to} 1"), format!("swipe {to} 1 true")]);
        }
        lines
    };
    let expected = [
        row("12 0 0.03", None, Some("Right")),
        row("16 0 0.2", Some("Right"), None),
        row("40 0 0", Some("Right"), None),
        row("40 0 0.05", Some("Right"), Some("Right")),
        row("40 0 0.3", Some("Right"), None),
        row("-45 0 0.05", Some("Left"), Some("Left")),
        row("0 -45 0.05", Some("Up"), Some("Up")),
        row("45 45 0.05", Some("Down"), Some("Down")),
    ];
    assert_eq!(out, expected.concat());
}

#[test]
fn distance_and_time_tell_a_tap_a_long_press_and_a_pan_apart() {
    let out = touch_session(
        r#"
        local heard = {}
        uis.TouchTap:Connect(function() table.insert(heard, "tap") end)
        uis.TouchLongPress:Connect(function(_, state)
            if state == Begin then table.insert(heard, "long") end
        end)
        uis.TouchPan:Connect(function(_, _, _, state)
            if state == Begin then table.insert(heard, "pan") end
        end)
        local At = Vector2.new(400, 300)
        for _, row in {
            { 4, 0.1 }, { 5, 0.1 }, { 0, 0.3 }, { 0, 0.6 }, { 5, 0.6 }, { 10, 0.1 }, { 11, 0.1 },
        } do
            heard = {}
            vi:SendTouch(1, Begin, At)
            vi:SendTouch(1, Change, At + Vector2.new(row[1], 0))
            task.wait(row[2])
            vi:SendTouch(1, End, At + Vector2.new(row[1], 0))
            task.wait(0.05)
            print(row[1], row[2], table.concat(heard, " "))
        end
        "#,
    );
    assert_eq!(
        out,
        [
            "4 0.1 tap",
            "5 0.1 ",
            "0 0.3 ",
            "0 0.6 long",
            "5 0.6 ",
            "10 0.1 ",
            "11 0.1 pan",
        ]
    );
}

#[test]
fn pan_and_pinch_velocity_is_the_change_since_the_gesture_began() {
    let out = touch_session(
        r#"
        local panned, pinched
        local function since(from, velocity) return math.floor(velocity * (time() - from) * 100 + 0.5) / 100 end
        local panning = uis.TouchPan:Connect(function(_, total, velocity, state)
            if state == Begin then panned = time() end
            print("pan", state.Name, total.X, since(panned, velocity.X))
        end)
        uis.TouchPinch:Connect(function(points, scale, velocity, state)
            if state == Begin then pinched = time() end
            print("pinch", state.Name, #points, math.floor(scale * 100 + 0.5) / 100, since(pinched, velocity))
        end)
        local At = Vector2.new(400, 300)
        vi:SendTouch(1, Begin, At)
        for _, x in { 8, 16, 24 } do
            task.wait(0.05)
            vi:SendTouch(1, Change, At + Vector2.new(x, 0))
        end
        task.wait(0.05)
        vi:SendTouch(1, End, At + Vector2.new(24, 0))
        task.wait(0.05)
        panning:Disconnect()
        vi:SendTouch(1, Begin, At)
        vi:SendTouch(2, Begin, At + Vector2.new(100, 0))
        for _, x in { 110, 120, 130 } do
            task.wait(0.05)
            vi:SendTouch(2, Change, At + Vector2.new(x, 0))
        end
        task.wait(0.05)
        vi:SendTouch(2, End, At + Vector2.new(130, 0))
        "#,
    );
    assert_eq!(
        out,
        [
            "pan Begin 16 0",
            "pan Change 24 16",
            "pan End 24 16",
            "pinch Begin 2 1.2 0",
            "pinch Change 2 1.3 0.2",
            "pinch End 2 1.3 0.2",
        ]
    );
}

#[test]
fn two_fingers_share_one_pan_rotation_tap_and_long_press() {
    let out = touch_session(
        r#"
        local function x(points)
            local out = {}
            for _, p in points do table.insert(out, p.X) end
            return table.concat(out, " ")
        end
        uis.TouchTap:Connect(function(points) print("tap", x(points)) end)
        uis.TouchLongPress:Connect(function(points, state)
            if state ~= Change then print("long", state.Name, x(points)) end
        end)
        uis.TouchPan:Connect(function(points, total, _, state) print("pan", state.Name, x(points), total.X) end)
        uis.TouchRotate:Connect(function(_, rotation, _, state)
            print("rotate", state.Name, math.floor(rotation * 100 + 0.5) / 100)
        end)
        local At = Vector2.new(400, 300)
        local function send(finger, state, dx, dy)
            vi:SendTouch(finger, state, At + Vector2.new(dx, dy or 0))
        end
        send(1, Begin, 0)
        send(2, Begin, 100)
        task.wait(0.05)
        send(1, Enum.UserInputState.End, 0)
        send(2, Enum.UserInputState.End, 100)
        task.wait(0.05)
        send(1, Begin, 0)
        send(2, Begin, 100)
        task.wait(0.6)
        send(1, Enum.UserInputState.End, 0)
        task.wait(0.05)
        send(2, Enum.UserInputState.End, 100)
        task.wait(0.05)
        send(1, Begin, 0)
        send(2, Begin, 100)
        task.wait(0.05)
        send(1, Change, 24)
        send(2, Change, 124)
        task.wait(0.05)
        send(2, Enum.UserInputState.End, 124)
        task.wait(0.05)
        send(1, Enum.UserInputState.End, 24)
        task.wait(0.05)
        send(1, Begin, 100)
        send(2, Begin, 0)
        for _, dy in { 8, 10 } do
            task.wait(0.05)
            send(1, Change, 100, dy)
        end
        "#,
    );
    assert_eq!(
        out,
        [
            "tap 400 500",
            "long Begin 400",
            "long End 400",
            "long Begin 500",
            "long End 500",
            "pan Begin 424 524 24",
            "pan Change 424 524 24",
            "pan End 424 24",
            "rotate Begin 0.1",
        ]
    );
}

#[test]
fn send_touch_refuses_what_a_finger_cannot_do() {
    let out = touch_session(
        r#"
        local At = Vector2.new(20, 20)
        local function try(label, ...)
            local ok, err = pcall(vi.SendTouch, vi, ...)
            print(label, ok, err)
        end
        try("zero", 0, Begin, At)
        try("cancel", 1, Enum.UserInputState.Cancel, At)
        try("change", 1, Change, At)
        try("end", 1, End, At)
        try("nan", 1, Begin, Vector2.new(0 / 0, 0))
        try("far", 1, Begin, Vector2.new(2e6, 0))
        try("text", "abc", Begin, At)
        try("missing")
        try("missing position", 1, Begin)
        for finger = 1, 32 do vi:SendTouch(finger, Begin, At) end
        try("again", 1, Begin, At)
        try("one more", 33, Begin, At)
        uis:CreateVirtualInput():SendTouch(1, Begin, At)
        "#,
    );
    let range = "VirtualInput::SendTouch: position is outside the supported range.";
    assert_eq!(
        out,
        [
            "zero false VirtualInput::SendTouch: touchId must be a positive integer.".to_owned(),
            "cancel false VirtualInput::SendTouch: state must be Begin, Change or End.".into(),
            "change false VirtualInput::SendTouch: touchId 1 is not down.".into(),
            "end false VirtualInput::SendTouch: touchId 1 is not down.".into(),
            format!("nan false {range}"),
            format!("far false {range}"),
            "text false Unable to cast string to int".into(),
            "missing false Argument 1 missing or nil".into(),
            "missing position false Argument 3 missing or nil".into(),
            "again false VirtualInput::SendTouch: touchId 1 is already down.".into(),
            "one more false VirtualInput already has 32 touches down".into(),
        ]
    );
}

#[test]
fn a_tap_clicks_the_detector_under_the_finger() {
    let out = touch_session(
        r#"
        local camera = workspace.CurrentCamera
        camera.CameraType = Enum.CameraType.Scriptable
        camera.CFrame = CFrame.new(0, 100, 10)
        local part = Instance.new("Part")
        part.Anchored = true
        part.Size = Vector3.new(4, 4, 1)
        part.Position = Vector3.new(0, 100, 0)
        part.Parent = workspace
        local detector = Instance.new("ClickDetector")
        detector.MaxActivationDistance = 1e6
        detector.Parent = part
        detector.MouseClick:Connect(function(player) print("clicked", player.Name) end)
        button:Destroy()
        task.wait(0.05)
        vi.ScreenInsets = Enum.ScreenInsets.None
        local middle = camera.ViewportSize / 2
        vi:SendTouch(1, Begin, middle)
        task.wait(0.05)
        vi:SendTouch(1, End, middle)
        vi:SendTouch(1, Begin, middle)
        vi:SendTouch(1, End, Vector2.new(1, 1))
        "#,
    );
    assert_eq!(out, ["clicked Touch"]);
}

#[test]
fn a_mouse_button_keeps_its_input_object_and_the_modifiers_of_its_last_step() {
    let out = touch_session(
        r#"
        local uis = game:GetService("UserInputService")
        local vi = uis:CreateVirtualInput()
        local held
        uis.InputBegan:Connect(function(input)
            if input.UserInputType == Enum.UserInputType.MouseButton3 then
                held = input
            end
        end)
        local function step(label, send)
            send()
            task.wait(0.05)
            local down = {}
            for i, name in { "Shift", "Ctrl", "Alt" } do
                down[i] = held:IsModifierKeyDown(Enum.ModifierKey[name]) and "1" or "0"
            end
            print(label, table.concat(down), held.UserInputState.Name)
        end
        local function button(down)
            vi:SendMouseButton(Vector2.new(400, 300), Enum.UserInputType.MouseButton3, down)
        end
        step("pressed", function() button(true) end)
        step("with-shift", function() vi:SendKey(true, Enum.KeyCode.LeftShift) end)
        step("with-shift-and-ctrl", function() vi:SendKey(true, Enum.KeyCode.RightControl) end)
        step("with-ctrl", function() vi:SendKey(false, Enum.KeyCode.LeftShift) end)
        step("with-none", function() vi:SendKey(false, Enum.KeyCode.RightControl) end)
        local first = held
        step("released", function() button(false) end)
        vi:SendKey(true, Enum.KeyCode.LeftShift)
        step("pressed-with-shift", function() button(true) end)
        print("same-object", first == held)
        step("shift-gone", function() vi:SendKey(false, Enum.KeyCode.LeftShift) end)
        step("released-again", function() button(false) end)
        "#,
    );
    assert_eq!(
        out,
        [
            "pressed 000 Begin",
            "with-shift 000 Begin",
            "with-shift-and-ctrl 000 Begin",
            "with-ctrl 000 Begin",
            "with-none 000 Begin",
            "released 000 End",
            "pressed-with-shift 100 Begin",
            "same-object true",
            "shift-gone 100 Begin",
            "released-again 000 End",
        ]
    );
}

#[test]
fn an_empty_pointer_action_needs_no_input_pipeline() {
    let server = Server::new(&Options::default()).unwrap();
    server
        .run_extra_script(
            r#"
            local vi = game:GetService("UserInputService"):CreateVirtualInput()
            local function wheel(amount)
                return pcall(function()
                    vi:SendPointerAction(Vector2.new(200, 200), { Wheel = amount })
                end)
            end
            print("wheel", wheel(-1))
            print("zero-wheel", wheel(0))
            "#,
        )
        .unwrap();
    assert_eq!(
        lines(&server),
        [
            "wheel false VirtualInput: the input pipeline is not attached to this VirtualInput's DataModel.",
            "zero-wheel true",
        ]
    );
}

#[test]
fn a_repeated_key_begins_nothing_and_core_keys_are_refused() {
    let out = touch_session(
        r#"
        uis.InputBegan:Connect(function(input) print("began", input.KeyCode.Name) end)
        uis.InputEnded:Connect(function(input) print("ended", input.KeyCode.Name) end)
        local function send(down, code, repeated)
            local ok = pcall(function() vi:SendKey(down, code, repeated) end)
            task.wait(0.05)
            return ok
        end
        print(send(true, Enum.KeyCode.Left, true), send(false, Enum.KeyCode.Left, true))
        send(true, Enum.KeyCode.Left, false)
        send(true, Enum.KeyCode.Left, true)
        send(false, Enum.KeyCode.Left, false)
        for _, name in { "Tab", "F7", "ButtonStart", "DPadUp", "ButtonSelect" } do
            print(name, send(true, Enum.KeyCode[name], false))
        end
        "#,
    );
    assert_eq!(
        out,
        [
            "true true",
            "began Left",
            "ended Left",
            "Tab false",
            "F7 false",
            "ButtonStart false",
            "DPadUp false",
            "began ButtonSelect",
            "ButtonSelect true",
        ]
    );
}

#[test]
fn a_modal_button_or_a_core_menu_refuses_a_locked_delta() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Virtual",
        r#"
        local uis = game:GetService("UserInputService")
        local gui = game:GetService("GuiService")
        local vi = uis:CreateVirtualInput()
        uis.MouseBehavior = Enum.MouseBehavior.LockCenter
        local function check(label)
            task.wait(0.05)
            print(label, (pcall(vi.SendMouseDelta, vi, Vector2.new(3, -2))))
        end
        local modal = Instance.new("TextButton")
        modal.Size = UDim2.fromOffset(20, 20)
        modal.Modal = true
        modal.Parent = script.Parent
        check("modal")
        modal:Destroy()
        check("modal gone")
        gui:SetEmotesMenuOpen(true)
        check("emotes")
        gui:SetEmotesMenuOpen(false)
        gui:InspectPlayerFromHumanoidDescription(Instance.new("HumanoidDescription"), "x")
        check("inspect")
        gui:CloseInspectMenu()
        check("closed")
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Virtual", 1).unwrap();
    session.run_for(1.0);
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "modal false",
            "modal gone true",
            "emotes false",
            "inspect false",
            "closed true",
        ]
    );
}

#[test]
fn a_virtual_key_returns_focus_to_a_box_left_without_input() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Virtual",
        r#"
        local uis = game:GetService("UserInputService")
        local vi = uis:CreateVirtualInput()
        local a, b
        local function box(name, y)
            local made = Instance.new("TextBox")
            made.Name, made.ClearTextOnFocus, made.Text = name, false, "kept"
            made.Size = UDim2.fromOffset(200, 40)
            made.Position = UDim2.fromOffset(0, y)
            made.Parent = script.Parent
            return made
        end
        local function key(code, down)
            vi:SendKey(down, Enum.KeyCode[code])
            task.wait(0.05)
            assert(uis:IsKeyDown(Enum.KeyCode[code]) == down, "key not delivered")
        end
        local function click(down)
            vi:SendMouseButton(Vector2.new(600, 500), Enum.UserInputType.MouseButton1, down)
            task.wait(0.05)
        end
        local function leave(target)
            target:CaptureFocus()
            target:ReleaseFocus()
        end
        local cases = {
            { "new press", function() leave(a) key("K", true) end },
            { "cleared", function()
                a.ClearTextOnFocus = true
                leave(a)
                a.Text = "seed"
                key("K", true)
            end },
            { "release of a held key", function()
                key("J", true) leave(a) key("J", false)
            end },
            { "only once", function()
                key("J", true) key("K", true) leave(a) key("J", false)
                assert(a:IsFocused(), "not refocused")
                a:ReleaseFocus()
                key("K", false)
            end },
            { "typed into", function()
                a:CaptureFocus() key("K", true) a:ReleaseFocus() key("K", false)
            end },
            { "clicked away", function()
                a:CaptureFocus() click(true) click(false)
                assert(not a:IsFocused(), "still focused")
                key("K", true)
            end },
            { "destroyed", function() leave(a) a:Destroy() key("K", true) end },
            { "out of the tree", function()
                leave(a) a.Parent = nil key("K", true)
            end },
            { "key not held", function() leave(a) key("K", false) end },
            { "first release", function() leave(a) key("L", false) end },
            { "other box last", function() leave(a) leave(b) key("K", true) end },
            { "moved on", function()
                a:CaptureFocus() leave(b) key("K", true)
            end },
        }
        a = box("A", 0)
        task.wait(0.05)
        leave(a)
        print("ready")
        uis.InputEnded:Wait()
        key("K", true)
        print("hardware", uis:GetFocusedTextBox(), a.Text)
        for _, case in cases do
            key("J", false)
            key("K", false)
            local focused = uis:GetFocusedTextBox()
            if focused then focused:ReleaseFocus() end
            if a then a:Destroy() end
            if b then b:Destroy() end
            a, b = box("A", 0), box("B", 60)
            task.wait(0.05)
            case[2]()
            print(case[1], uis:GetFocusedTextBox(), a.Text)
        end
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Virtual", 1).unwrap();
    session.client_mut(index).unwrap().set_viewport(800, 600);
    session.run_for(1.2);
    assert_eq!(lines(session.client(index).unwrap()), ["ready"]);
    for down in [true, false] {
        let code = "K".into();
        session.input(index, InputEvent::Key { code, down });
    }
    session.run_for(6.0);
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "hardware nil kept",
            "new press A kept",
            "cleared A ",
            "release of a held key A kept",
            "only once nil kept",
            "typed into nil kept",
            "clicked away nil kept",
            "destroyed nil kept",
            "out of the tree nil kept",
            "key not held nil kept",
            "first release A kept",
            "other box last B kept",
            "moved on B kept",
        ]
    );
}

#[test]
fn the_first_virtual_release_of_a_key_never_pressed_is_delivered_once() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Virtual",
        r#"
        local uis = game:GetService("UserInputService")
        local cas = game:GetService("ContextActionService")
        local mouse = game:GetService("Players").LocalPlayer:GetMouse()
        local first, second = uis:CreateVirtualInput(), uis:CreateVirtualInput()
        local released
        uis.InputBegan:Connect(function(input, processed)
            print("began", input.KeyCode.Name, processed, input == released)
        end)
        uis.InputEnded:Connect(function(input, processed)
            released = input
            print("ended", input.KeyCode.Name, processed, input.UserInputState.Name)
        end)
        mouse.KeyUp:Connect(function(key)
            if key ~= "m" then print("mouse", key) end
        end)
        cas:BindAction("bound", function(_, state, input)
            print("action", state.Name, input.KeyCode.Name)
        end, false, Enum.KeyCode.M)
        local function send(input, code, down)
            input:SendKey(down, Enum.KeyCode[code])
            task.wait(0.05)
        end
        task.wait(0.05)
        send(first, "J", false)
        send(first, "J", false)
        send(second, "J", false)
        send(first, "M", false)
        send(first, "M", false)
        local box = Instance.new("TextBox")
        box.Parent = script.Parent
        box:CaptureFocus()
        send(first, "L", false)
        box:ReleaseFocus()
        send(first, "L", false)
        send(first, "N", false)
        send(first, "N", true)
        print("down", uis:IsKeyDown(Enum.KeyCode.N), uis:IsKeyDown(Enum.KeyCode.J))
        send(first, "N", false)
        print("hardware")
        task.wait(1)
        send(first, "H", false)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Virtual", 1).unwrap();
    session.run_for(1.2);
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "mouse j",
            "ended J false End",
            "action End M",
            "ended M true End",
            "ended L true End",
            "mouse n",
            "ended N false End",
            "began N false true",
            "down true false",
            "mouse n",
            "ended N false End",
            "hardware",
        ]
    );
    let code = "H".into();
    session.input(index, InputEvent::Key { code, down: false });
    session.run_for(1.5);
    assert_eq!(
        lines(session.client(index).unwrap()),
        ["mouse h", "ended H false End"]
    );
}

#[test]
fn legacy_mouse_hears_virtual_keys_that_nothing_takes() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Mice",
        r#"
        local uis = game:GetService("UserInputService")
        local cas = game:GetService("ContextActionService")
        local mouse = game:GetService("Players").LocalPlayer:GetMouse()
        local vi = uis:CreateVirtualInput()
        mouse.KeyDown:Connect(function(key) print("mouse down", key) end)
        mouse.KeyUp:Connect(function(key) print("mouse up", key) end)
        uis.InputBegan:Connect(function(_, processed) print("began", processed) end)
        uis.InputEnded:Connect(function(_, processed) print("ended", processed) end)
        local Sink, Pass = Enum.ContextActionResult.Sink, Enum.ContextActionResult.Pass
        local function bind(code, begin, finish)
            cas:BindAction(code, function(_, state)
                print("action", state.Name)
                return if state == Enum.UserInputState.Begin then begin else finish
            end, false, Enum.KeyCode[code])
        end
        local function send(code, down)
            vi:SendKey(down, Enum.KeyCode[code])
            task.wait(0.05)
        end
        bind("H", Sink, Sink)
        uis.InputEnded:Wait()
        task.wait(0.1)
        print("virtual")
        local cases = {
            { "G" },
            { "H" },
            { "K", Pass, Pass },
            { "L", Sink, Pass },
            { "T", Sink, Sink, unbind = true },
        }
        for _, case in cases do
            local code = case[1]
            if case[2] then bind(code, case[2], case[3]) end
            print(code)
            send(code, true)
            if case.unbind then
                cas:UnbindAction(code)
                task.wait(0.05)
            end
            send(code, false)
        end
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Mice", 1).unwrap();
    session.run_for(1.2);
    for down in [true, false] {
        let code = "H".into();
        session.input(index, InputEvent::Key { code, down });
    }
    session.run_for(2.0);
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "action Begin",
            "began true",
            "mouse down h",
            "action End",
            "ended true",
            "mouse up h",
            "virtual",
            "G",
            "mouse down g",
            "began false",
            "mouse up g",
            "ended false",
            "H",
            "action Begin",
            "began true",
            "action End",
            "ended true",
            "K",
            "action Begin",
            "mouse down k",
            "began false",
            "action End",
            "mouse up k",
            "ended false",
            "L",
            "action Begin",
            "began true",
            "action End",
            "mouse up l",
            "ended false",
            "T",
            "action Begin",
            "began true",
            "action Cancel",
            "mouse up t",
            "ended false",
        ]
    );
}

#[test]
fn escape_that_ends_a_box_keeps_its_release_processed() {
    for virtual_input in [false, true] {
        let mut server = Server::new(&Options::default()).unwrap();
        let starter = service(&server, "StarterGui");
        let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
        let script = r#"
            local uis = game:GetService("UserInputService")
            local cas = game:GetService("ContextActionService")
            local mouse = game:GetService("Players").LocalPlayer:GetMouse()
            mouse.KeyDown:Connect(function() print("mouse down") end)
            mouse.KeyUp:Connect(function() print("mouse up") end)
            uis.InputBegan:Connect(function(input, processed)
                if input.KeyCode == Enum.KeyCode.Escape then print("began", processed) end
            end)
            uis.InputEnded:Connect(function(input, processed)
                if input.KeyCode == Enum.KeyCode.Escape then print("ended", processed) end
            end)
            cas:BindAction("escape", function(_, state)
                print("action", state.Name)
                return Enum.ContextActionResult.Pass
            end, false, Enum.KeyCode.Escape)
            local box = Instance.new("TextBox")
            box.Parent = script.Parent
            box:CaptureFocus()
            if VIRTUAL then
                local vi = uis:CreateVirtualInput(script.Parent)
                for _ = 1, 2 do
                    vi:SendKey(true, Enum.KeyCode.Escape)
                    task.wait(0.05)
                    vi:SendKey(false, Enum.KeyCode.Escape)
                    task.wait(0.05)
                end
            end
        "#
        .replace("VIRTUAL", &virtual_input.to_string());
        add_under(&server, screen, "LocalScript", "Escape", &script);
        server.start();
        let mut session = Session::new(server, Options::default());
        let index = session.join("Escape", 1).unwrap();
        session.run_for(1.2);
        if !virtual_input {
            for down in [true, false, true, false] {
                let code = "Escape".into();
                session.input(index, InputEvent::Key { code, down });
                session.run_for(0.1);
            }
        }
        assert_eq!(
            lines(session.client(index).unwrap()),
            [
                "began true",
                "ended true",
                "action Begin",
                "began false",
                "action End",
                "ended false",
            ],
            "virtual {virtual_input}"
        );
    }
}
