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
        vi:SendTextInput("hello")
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
            "text hello",
            "key begin Backspace true",
            "key end Backspace true",
            "after bs hell",
            "move 0 0",
            "mouse loc 40, 50",
            "move 0 0",
            "mouse begin MouseButton1 40 -8",
            "move 0 0",
            "mouse end MouseButton1",
            "unlocked delta false Mouse cursor must be locked to send mouse delta",
            "move 3 -2",
            "wheel 1",
            "pointer 1 0 0 0",
            "pointer 0 2 3 0.5",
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
            "key-core false SendKey cannot simulate a key bound to a core action",
            "key-repeat false isRepeatedKey can only be true for a text-manipulation key press",
            "key-repeat-release false isRepeatedKey can only be true for a text-manipulation key press",
            "mouse-type false SendMouseButton only supports MouseButton1, MouseButton2, or MouseButton3",
            "mouse-pos false VirtualInput position must be finite and within 1,000,000 pixels",
            "mouse-down false Mouse button is already pressed",
            "mouse-up true nil",
            "mouse-up-again false Mouse button is not pressed",
            "pointer-type false invalid argument #2 to 'SendPointerAction' (table expected, got boolean)",
            "pointer-pan false pointerAction.Pan must be a Vector2",
            "text-type false invalid argument #1 to 'SendTextInput' (string expected, got table)",
            "target-destroyed false VirtualInput target has been destroyed",
            "done",
        ]
    );
}
