use crate::tests::*;

/// ContextActionService: the highest priority binding hears a key first,
/// then the newest among equals; Pass hands it on, anything else keeps
/// it. Unbinding uncovers the binding beneath.
#[test]
fn bindings_take_keys_by_priority_then_newest() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Bind",
        r#"
        local cas = game:GetService("ContextActionService")
        local function say(name, state)
            print(name, state.Name)
        end
        cas:BindActionAtPriority("high", function(name, state)
            say(name, state)
            return Enum.ContextActionResult.Pass
        end, false, 3000, Enum.KeyCode.E)
        cas:BindAction("old", say, false, Enum.KeyCode.E)
        cas:BindAction("new", say, false, "e")
        task.wait(0.2)
        cas:UnbindAction("new")
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Binder", 1).unwrap();
    session.run_for(0.1);
    let press = |session: &mut Session| {
        for down in [true, false] {
            session.input(
                index,
                InputEvent::Key {
                    code: "E".into(),
                    down,
                },
            );
        }
    };
    press(&mut session);
    session.run_for(0.3);
    press(&mut session);
    session.run_for(0.1);
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "high Cancel",
            "high Cancel",
            "high Begin",
            "new Begin",
            "high End",
            "new End",
            "new Cancel",
            "high Begin",
            "old Begin",
            "high End",
            "old End",
        ]
    );
}

/// A script locking the mouse holds it, and the held mouse's movement
/// reaches InputChanged as a Delta (what the default camera turns by).
#[test]
fn a_locked_mouse_moves_by_deltas() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Lock",
        r#"
        local uis = game:GetService("UserInputService")
        uis.MouseBehavior = Enum.MouseBehavior.LockCenter
        uis.InputChanged:Connect(function(input)
            print(input.UserInputType.Name, input.Delta.X, input.Delta.Y)
        end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Looker", 1).unwrap();
    session.run_for(0.1);
    assert_eq!(
        session.client(index).unwrap().mouse_lock(),
        crate::MouseLock::Center
    );
    session.input(index, InputEvent::MouseMotion { dx: 3.0, dy: -2.0 });
    session.run_for(0.05);
    assert_eq!(
        lines(session.client(index).unwrap()),
        ["MouseMovement 3 -2"]
    );
}

/// `GetMouseDelta` is the frame's movement: every motion event since the
/// last frame added up, and zero once the mouse stops (a camera that turns by
/// it every frame would otherwise keep turning).
#[test]
fn mouse_delta_is_the_frames_movement() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Look",
        r#"
        local uis = game:GetService("UserInputService")
        uis.MouseBehavior = Enum.MouseBehavior.LockCenter
        local last = Vector2.zero
        game:GetService("RunService").RenderStepped:Connect(function()
            local d = uis:GetMouseDelta()
            if d ~= last then
                print(d.X, d.Y)
                last = d
            end
        end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Looker", 1).unwrap();
    session.run_for(0.1);
    session.input(index, InputEvent::MouseMotion { dx: 3.0, dy: -2.0 });
    session.input(index, InputEvent::MouseMotion { dx: 1.0, dy: 1.0 });
    session.run_for(0.1);
    assert_eq!(lines(session.client(index).unwrap()), ["4 -1", "0 0"]);
}

/// A mouse locked to the center is at the center from the frame the lock
/// comes, before it moves: the engine holds it there, not a window's
/// warp, so a host that only reports its cursor (or none) still gives
/// scripts the center.
#[test]
fn a_mouse_locked_to_the_center_is_there_at_once() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Lock",
        r#"
        local uis = game:GetService("UserInputService")
        task.wait(0.1)
        uis.MouseBehavior = Enum.MouseBehavior.LockCenter
        task.wait(0.05)
        print(uis:GetMouseLocation())
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Looker", 1).unwrap();
    session.client_mut(index).unwrap().set_viewport(800, 600);
    session.input(index, InputEvent::MouseMove { x: 10.0, y: 20.0 });
    session.run_for(0.2);
    let client = session.client(index).unwrap();
    assert_eq!(client.mouse_position(), (400.0, 300.0));
    assert_eq!(lines(client), ["400, 300"]);
}

/// A shown Modal button frees a locked mouse; hiding it, or turning Modal
/// off, locks it again. Asking costs nothing for the rest of the GUI: a
/// thousand asks over 5,000 other objects stay well under a frame.
#[test]
fn a_shown_modal_button_frees_the_mouse() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Lock",
        r#"
        game:GetService("UserInputService").MouseBehavior = Enum.MouseBehavior.LockCenter
        local hud = script.Parent
        for i = 1, 5000 do
            Instance.new("Frame", hud)
        end
        local menu = Instance.new("Frame")
        menu.Name = "Menu"
        local button = Instance.new("TextButton")
        button.Name = "Close"
        button.Modal = true
        button.Parent = menu
        menu.Parent = hud
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Looker", 1).unwrap();
    session.run_for(0.1);
    let lock = |session: &Session| session.client(index).unwrap().mouse_lock();
    assert_eq!(lock(&session), crate::MouseLock::Free);

    let client = session.client(index).unwrap();
    let start = std::time::Instant::now();
    for _ in 0..1000 {
        assert_eq!(client.mouse_lock(), crate::MouseLock::Free);
    }
    let took = start.elapsed();
    assert!(took.as_millis() < 100, "a thousand asks took {took:?}");

    let (menu, close) = {
        let w = client.runtime().world();
        let dom = &w.dom;
        let gui = dom.find_first_child_of_class(dom.local_player().unwrap(), "PlayerGui");
        let hud = dom.find_first_child(gui.unwrap(), "Hud", false).unwrap();
        let menu = dom.find_first_child(hud, "Menu", false).unwrap();
        (menu, dom.find_first_child(menu, "Close", false).unwrap())
    };
    let client = session.client_mut(index).unwrap();
    client.set_property(menu, "Visible", Value::Bool(false));
    session.run_for(0.05);
    assert_eq!(lock(&session), crate::MouseLock::Center);
    let client = session.client_mut(index).unwrap();
    client.set_property(menu, "Visible", Value::Bool(true));
    client.set_property(close, "Modal", Value::Bool(false));
    session.run_for(0.05);
    assert_eq!(lock(&session), crate::MouseLock::Center);
    let client = session.client_mut(index).unwrap();
    client.set_property(close, "Modal", Value::Bool(true));
    session.run_for(0.05);
    assert_eq!(lock(&session), crate::MouseLock::Free);
}

/// Touch buttons are created only when TouchEnabled is on; SetImage,
/// SetTitle, SetDescription and SetPosition update the button and the
/// binding info; UnbindAction destroys the button.
#[test]
fn context_action_customizes_touch_buttons() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Touch",
        r#"
        local cas = game:GetService("ContextActionService")
        local uis = game:GetService("UserInputService")
        while not uis.TouchEnabled do task.wait() end
        local function show(tag)
            local t = cas:GetBoundActionInfo("act")
            print(tag, t.description, t.title, t.image, t.createTouchButton,
                t.priorityLevel, t.stackOrder ~= nil, #t.inputTypes)
        end
        cas:BindAction("act", function() end, true, Enum.KeyCode.F)
        show("before")
        cas:BindAction("plain", function() end, false, Enum.KeyCode.G)
        print("plain", cas:GetBoundActionInfo("plain").createTouchButton)
        local button = cas:GetButton("act")
        print("button", button and button.ClassName,
            button and button.Parent and button.Parent.Name,
            button and button.Parent and button.Parent.Parent
                and button.Parent.Parent.Name)
        cas:SetPosition("act", UDim2.new(0, 10, 0, 20))
        print("position", button.Position.X.Scale, button.Position.X.Offset,
            button.Position.Y.Scale, button.Position.Y.Offset)
        cas:SetImage("act", "rbxassetid://123")
        cas:SetTitle("act", "Use")
        cas:SetDescription("act", "Do it")
        show("after")
        local image = button:FindFirstChildWhichIsA("ImageLabel")
        local label = button:FindFirstChildWhichIsA("TextLabel")
        print("props", image and image.Image, label and label.Text)
        print("look", button.Name, button.Image, image.Name, label.Name,
            label.TextSize, label.Font.Name, math.round(button.Parent.Size.X.Scale * 100))
        cas:SetTitle("act", "")
        cas:SetImage("act", "")
        local emptied = cas:GetBoundActionInfo("act")
        print("emptied", emptied.title, emptied.image, label.Text == "")
        cas:UnbindAction("act")
        print("gone", cas:GetButton("act"),
            cas:GetBoundActionInfo("act").title,
            cas:GetBoundActionInfo("act").description)
        cas:SetImage("none", "x")
        cas:SetTitle("none", "x")
        cas:SetDescription("none", "x")
        cas:SetPosition("none", UDim2.new())
        print("unbound ok")
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Toucher", 1).unwrap();
    session.run_for(0.02);
    let uis = session
        .client(index)
        .unwrap()
        .runtime()
        .world()
        .dom
        .find_service("UserInputService")
        .unwrap();
    session
        .client_mut(index)
        .unwrap()
        .set_property(uis, "TouchEnabled", Value::Bool(true));
    session.run_for(0.1);
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "before nil nil nil true 2000 true 1",
            "plain nil",
            "button ImageButton ContextButtonFrame ContextActionGui",
            "position 0 10 0 20",
            "after Do it Use rbxassetid://123 true 2000 true 1",
            "props rbxassetid://123 Use",
            "look ContextActionButton https://www.roblox.com/asset/?id=97166444 ActionIcon ActionTitle 18 SourceSansBold 30",
            "emptied nil nil true",
            "gone nil nil nil",
            "unbound ok",
        ]
    );
}

/// Only seven touch buttons exist at once; unbinding frees a slot for the
/// next action.
#[test]
fn context_action_touch_buttons_are_capped_at_seven() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Many",
        r#"
        local cas = game:GetService("ContextActionService")
        local uis = game:GetService("UserInputService")
        while not uis.TouchEnabled do task.wait() end
        for i = 1, 9 do
            cas:BindAction("a" .. i, function() end, true, Enum.KeyCode.F)
        end
        local count = 0
        for i = 1, 9 do
            if cas:GetButton("a" .. i) then count += 1 end
        end
        print("count", count, #cas:GetButton("a1").Parent:GetChildren())
        local function at(name)
            local p = cas:GetButton(name).Position
            return p.X.Offset .. "," .. p.Y.Offset
        end
        print("slots", at("a1"), at("a2"), at("a3"), at("a4"), at("a5"), at("a6"), at("a7"))
        cas:UnbindAction("a3")
        cas:BindAction("again", function() end, true)
        print("refilled", at("again"))
        cas:UnbindAction("again")
        cas:UnbindAction("a1")
        cas:BindAction("b", function() end, true, Enum.KeyCode.G)
        print("reused", cas:GetButton("b") ~= nil, cas:GetButton("a1"),
            #cas:GetButton("a2").Parent:GetChildren())
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Toucher", 1).unwrap();
    session.run_for(0.02);
    let uis = session
        .client(index)
        .unwrap()
        .runtime()
        .world()
        .dom
        .find_service("UserInputService")
        .unwrap();
    session
        .client_mut(index)
        .unwrap()
        .set_property(uis, "TouchEnabled", Value::Bool(true));
    session.run_for(0.1);
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "count 7 7",
            "slots 123,70 30,60 180,160 85,-25 185,-25 185,260 216,65",
            "refilled 180,160",
            "reused true nil 6",
        ]
    );
}

#[test]
fn a_binding_cancels_the_action_it_covers_replaces_or_unbinds() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Covers",
        r#"
        local cas = game:GetService("ContextActionService")
        local heard = {}
        local function hear(name, state, object)
            table.insert(heard, name .. " " .. state.Name .. " " .. object.UserInputType.Name)
        end
        local function step(label, fn)
            fn()
            print(label, table.concat(heard, ", "))
            table.clear(heard)
        end
        step("first", function() cas:BindAction("one", hear, false, Enum.KeyCode.P) end)
        step("covers", function() cas:BindAction("two", hear, false, Enum.KeyCode.P) end)
        step("below", function()
            cas:BindActionAtPriority("low", hear, false, 1, Enum.KeyCode.P)
        end)
        step("unbinds", function() cas:UnbindAction("one") end)
        step("moves", function() cas:BindAction("two", hear, false, Enum.KeyCode.Q) end)
        step("same input", function() cas:BindAction("two", hear, false, Enum.KeyCode.Q) end)
        step("all", function() cas:UnbindAllActions() end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Binder", 1).unwrap();
    session.run_for(0.2);
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "first ",
            "covers one Cancel None",
            "below two Cancel None",
            "unbinds one Cancel None",
            "moves two Cancel None",
            "same input two Cancel None, two Cancel None",
            "all ",
        ]
    );
}

/// Invalid arguments to the customization methods fail with the usual
/// argument errors.
#[test]
fn context_action_customization_rejects_invalid_arguments() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Bad",
        r#"
        local cas = game:GetService("ContextActionService")
        local function check(label, f)
            local ok, err = pcall(f)
            print(label, ok, err)
        end
        check("desc-missing", function() cas:SetDescription(nil, "d") end)
        check("desc-type", function() cas:SetDescription("a", true) end)
        check("img-type", function() cas:SetImage("a", {}) end)
        check("title-type", function() cas:SetTitle(true, "t") end)
        check("pos-type", function() cas:SetPosition("a", "p") end)
        check("button-missing", function() return cas:GetButton() end)
        check("button-type", function() return cas:GetButton({}) end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Toucher", 1).unwrap();
    session.run_for(0.1);
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "desc-missing false Argument 1 missing or nil",
            "desc-type true nil",
            "img-type true nil",
            "title-type true nil",
            "pos-type false Unable to cast string to UDim2",
            "button-missing false Argument 1 missing or nil",
            "button-type true nil",
        ]
    );
}

/// GetCurrentLocalToolIcon is the equipped Tool's TextureId on the client.
#[test]
fn context_action_reports_the_local_tools_icon() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    let pack = service(&server, "StarterPack");
    let tool = add_under(&server, pack, "Tool", "Sword", "");
    add_under(&server, tool, "Part", "Handle", "");
    add_script(
        &server,
        "ServerScriptService",
        "Icons",
        r#"
        local cas = game:GetService("ContextActionService")
        print("server", cas:GetCurrentLocalToolIcon() == "")
        print("bind", pcall(function()
            cas:BindAction("Parity", function() end, false, Enum.KeyCode.Q)
        end))
        "#,
    );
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
        "Icons",
        r#"
        local cas = game:GetService("ContextActionService")
        local player = game:GetService("Players").LocalPlayer
        local character = player.Character or player.CharacterAdded:Wait()
        local backpack = player:WaitForChild("Backpack")
        local tool = backpack:WaitForChild("Sword")
        tool.TextureId = "rbxassetid://456"
        print("initial", cas:GetCurrentLocalToolIcon())
        tool.Parent = character
        task.wait(0.1)
        print("held", cas:GetCurrentLocalToolIcon())
        tool.Parent = backpack
        task.wait(0.1)
        print("unequipped", cas:GetCurrentLocalToolIcon())
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Holder", 1).unwrap();
    session.run_for(0.5);
    assert_eq!(
        lines(session.server()),
        [
            "server true",
            "bind false ContextActionService:BindAction can only be called from a local script",
        ]
    );
    assert_eq!(
        lines(session.client(index).unwrap()),
        ["initial ", "held rbxassetid://456", "unequipped "]
    );
}

/// Unbinding an action while its input is held sends it Cancel with a
/// fresh Unknown/None InputObject, then stops delivering the release.
/// Binding another action over a held input cancels the one in progress.
#[test]
fn context_action_cancels_in_progress_bindings() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Watch",
        r#"
        local cas = game:GetService("ContextActionService")
        local function watch(tag)
            return function(name, state, input)
                print(tag, name, state.Name, input.UserInputType.Name,
                    input.KeyCode.Name, input.Position.Z)
            end
        end
        cas:BindAction("a", watch("a"), false, Enum.KeyCode.E)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Watcher", 1).unwrap();
    session.run_for(0.1);
    session.input(
        index,
        InputEvent::Key {
            code: "E".into(),
            down: true,
        },
    );
    session.run_for(0.02);
    session
        .client(index)
        .unwrap()
        .run_extra_script(r#"game:GetService("ContextActionService"):UnbindAction("a")"#)
        .unwrap();
    session.run_for(0.02);
    session.input(
        index,
        InputEvent::Key {
            code: "E".into(),
            down: false,
        },
    );
    session.run_for(0.05);
    assert_eq!(
        lines(session.client(index).unwrap()),
        ["a a Begin Keyboard E 0", "a a Cancel None None 0"]
    );

    // Bound over while held: the old binding is cancelled, the new one
    // hears the release.
    session
        .client(index)
        .unwrap()
        .run_extra_script(
            r#"
            local cas = game:GetService("ContextActionService")
            cas:BindAction("b", function(name, state, input)
                print("b", name, state.Name, input.UserInputType.Name,
                    input.KeyCode.Name, input.Position.Z)
            end, false, Enum.KeyCode.E)
            "#,
        )
        .unwrap();
    session.input(
        index,
        InputEvent::Key {
            code: "E".into(),
            down: true,
        },
    );
    session.run_for(0.02);
    session
        .client(index)
        .unwrap()
        .run_extra_script(
            r#"
            game:GetService("ContextActionService"):BindAction("c", function(name, state, input)
                print("c", name, state.Name, input.UserInputType.Name,
                    input.KeyCode.Name, input.Position.Z)
            end, false, Enum.KeyCode.E)
            "#,
        )
        .unwrap();
    session.run_for(0.02);
    session.input(
        index,
        InputEvent::Key {
            code: "E".into(),
            down: false,
        },
    );
    session.run_for(0.05);
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "b b Begin Keyboard E 0",
            "b b Cancel None None 0",
            "c c End Keyboard E 0",
        ]
    );
}

#[test]
fn a_held_action_hears_cancel_twice_when_rebound_and_none_when_all_are_unbound() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Watch",
        r#"
        local cas = game:GetService("ContextActionService")
        local vi = game:GetService("UserInputService"):CreateVirtualInput()
        local function bind(tag)
            cas:BindAction("a", function(_, state) print(tag, state.Name) end, false, Enum.KeyCode.E)
        end
        local function key(down)
            vi:SendKey(down, Enum.KeyCode.E)
            task.wait(0.05)
        end
        task.wait(0.05)
        bind("first")
        key(true)
        bind("second")
        task.wait(0.05)
        key(false)
        key(true)
        cas:UnbindAllActions()
        task.wait(0.05)
        key(false)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Watcher", 1).unwrap();
    session.run_for(1.0);
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "first Begin",
            "first Cancel",
            "first Cancel",
            "second End",
            "second Begin",
        ]
    );
}

#[test]
fn input_type_binds_activation_binds_and_the_action_list_take_and_refuse_arguments() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Binds",
        r#"
        local cas = game:GetService("ContextActionService")
        local function show(label, ...)
            local ok, err = pcall(...)
            print(label, ok, ok and "" or (string.gsub(err, "^.-:%d+: ", "")))
        end
        show("types", cas.BindActionToInputTypes, cas, "a", print, false, Enum.KeyCode.H)
        show("types bad", cas.BindActionToInputTypes, cas, "a", 5)
        show("activate", cas.BindActivate, cas, Enum.UserInputType.Gamepad1, Enum.KeyCode.ButtonR2)
        show("activate bad", cas.BindActivate, cas, 5)
        show("deactivate", cas.UnbindActivate, cas, Enum.UserInputType.Gamepad1, Enum.KeyCode.ButtonR2)
        show("deactivate bad", cas.UnbindActivate, cas, "x")
        print("listed", cas:GetAllBoundActionInfo().a.inputTypes[1].Name)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Looker", 1).unwrap();
    session.run_for(0.2);
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "types true ",
            "types bad false Unable to cast double to Function",
            "activate true ",
            "activate bad false Unable to cast double to UserInputType",
            "deactivate true ",
            "deactivate bad false Unable to cast string to UserInputType",
            "listed H",
        ]
    );
}

#[test]
fn a_finger_on_a_touch_button_presses_its_action() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Press",
        r#"
        local uis = game:GetService("UserInputService")
        local cas = game:GetService("ContextActionService")
        while not uis.TouchEnabled do task.wait() end
        cas:BindAction("act", function(_, state, object)
            print("action", state.Name, object.UserInputType.Name)
        end, true)
        local button = cas:GetButton("act")
        local function image()
            return string.sub(button.Image, -3)
        end
        for _, name in { "InputBegan", "InputEnded", "Activated", "MouseButton1Down",
            "MouseButton1Up", "MouseButton1Click", "TouchTap" } do
            button[name]:Connect(function() print(name, image()) end)
        end
        uis.InputBegan:Connect(function(_, processed) print("service began", processed) end)
        uis.InputEnded:Connect(function(_, processed) print("service ended", processed) end)
        task.wait(0.1)
        local vi = uis:CreateVirtualInput()
        vi.ScreenInsets = Enum.ScreenInsets.CoreUISafeInsets
        local at = button.AbsolutePosition + button.AbsoluteSize / 2
        vi:SendTouch(1, Enum.UserInputState.Begin, at)
        task.wait(0.1)
        vi:SendTouch(1, Enum.UserInputState.End, at)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Toucher", 1).unwrap();
    session.input(index, InputEvent::TouchScreen);
    session.run_for(1.0);
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "MouseButton1Down 444",
            "InputBegan 444",
            "action Begin Touch",
            "service began true",
            "MouseButton1Up 756",
            "Activated 756",
            "MouseButton1Click 756",
            "InputEnded 756",
            "action End Touch",
            "service ended true",
            "TouchTap 444",
        ]
    );
}

#[test]
fn stack_order_is_the_place_among_the_bindings_held_now() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Order",
        r#"
        local cas = game:GetService("ContextActionService")
        local function none() end
        local function bind(name)
            cas:BindAction(name, none, false, Enum.KeyCode.G)
        end
        local function say(name)
            print(name, cas:GetBoundActionInfo(name).stackOrder)
        end
        bind("A") say("A")
        bind("B") say("B")
        bind("A") say("A") say("B")
        cas:UnbindAction("A")
        cas:UnbindAction("B")
        bind("C") say("C")
        cas:BindActivate(Enum.UserInputType.Gamepad1, Enum.KeyCode.ButtonR2)
        bind("D") say("D")
        cas:UnbindAllActions()
        bind("E") say("E")
        cas:BindActionAtPriority("High", none, false, 3000, Enum.KeyCode.H)
        cas:BindActionAtPriority("Low", none, false, 1000, Enum.KeyCode.J)
        say("Low") say("E") say("High")
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Binder", 1).unwrap();
    session.run_for(0.1);
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "A 1", "B 2", "A 2", "B 1", "C 1", "D 3", "E 1", "Low 1", "E 2", "High 3"
        ]
    );
}

#[test]
fn a_core_binding_cancels_the_game_action_it_covers() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Game",
        r#"
        local cas = game:GetService("ContextActionService")
        local function say(name, state)
            print(name, state.Name)
        end
        cas:BindActionAtPriority("pad", say, false, 9000, Enum.KeyCode.ButtonX)
        cas:BindAction("other", say, false, Enum.KeyCode.J)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Binder", 1).unwrap();
    session.run_for(0.1);
    let client = session.client_mut(index).unwrap().runtime();
    let menu = client.world_mut().dom.create_by_name("Script").unwrap();
    let code = mlua::chunk::Compiler::new()
        .compile(
            r#"game:GetService("ContextActionService"):BindCoreAction("menu", function() end,
                false, Enum.KeyCode.ButtonX)"#,
        )
        .unwrap();
    let code = rook_lua::Compiled {
        code: code.into(),
        core: true,
    };
    client.world_mut().bytecode.insert(menu, code);
    client.run_script(menu);
    session.run_for(0.1);
    assert_eq!(lines(session.client(index).unwrap()), ["pad Cancel"]);
}
