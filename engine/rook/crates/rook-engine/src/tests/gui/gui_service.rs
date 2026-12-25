use crate::tests::*;

fn run_lines(dm: &mut Server, source: &str, seconds: f64) -> Vec<String> {
    dm.run_extra_script(source).unwrap();
    dm.run_for(seconds);
    lines(dm)
}

/// Per-client getters and setters start at Studio's documented defaults,
/// accept valid toggles, reject bad arguments and don't leak between
/// worlds or from the server.
#[test]
fn gui_service_state_defaults_validate_and_isolate() {
    let state = r#"
        local gs = game:GetService("GuiService")
        print("initial", gs:GetEmotesMenuOpen(), gs:GetGameplayPausedNotificationEnabled(), gs:GetInspectMenuEnabled())
        gs:SetEmotesMenuOpen(true)
        gs:SetGameplayPausedNotificationEnabled(false)
        gs:SetInspectMenuEnabled(false)
        print("changed", gs:GetEmotesMenuOpen(), gs:GetGameplayPausedNotificationEnabled(), gs:GetInspectMenuEnabled())
        gs:SetEmotesMenuOpen(true)
        gs:SetGameplayPausedNotificationEnabled(false)
        gs:SetInspectMenuEnabled(false)
        print("same", gs:GetEmotesMenuOpen(), gs:GetGameplayPausedNotificationEnabled(), gs:GetInspectMenuEnabled())
        local cases = {
            { "emotes value", function() gs:SetEmotesMenuOpen("yes") end },
            { "emotes missing", function() gs:SetEmotesMenuOpen() end },
            { "paused value", function() gs:SetGameplayPausedNotificationEnabled(1) end },
            { "paused nil", function() gs:SetGameplayPausedNotificationEnabled(nil) end },
            { "inspect value", function() gs:SetInspectMenuEnabled({}) end },
            { "inspect missing", function() gs:SetInspectMenuEnabled() end },
        }
        for _, c in cases do
            local ok, err = pcall(c[2])
            print(c[1], ok, err)
        end
        for _, name in { "GetEmotesMenuOpen", "GetGameplayPausedNotificationEnabled", "GetInspectMenuEnabled" } do
            local ok, err = pcall(function() return gs[name]() end)
            print("dot", name, ok, err)
        end
        print("after", gs:GetEmotesMenuOpen(), gs:GetGameplayPausedNotificationEnabled(), gs:GetInspectMenuEnabled())
    "#;
    let mut first = DataModel::new_client(&Options::default()).unwrap();
    let mut second = DataModel::new_client(&Options::default()).unwrap();
    let mut server = Server::new(&Options::default()).unwrap();
    assert_eq!(
        run_lines(&mut first, state, 0.05),
        [
            "initial false true true",
            "changed true false false",
            "same true false false",
            "emotes value false Unable to cast string to bool",
            "emotes missing false Argument 1 missing or nil",
            "paused value true nil",
            "paused nil false Argument 1 missing or nil",
            "inspect value false Unable to cast Array to bool",
            "inspect missing false Argument 1 missing or nil",
            "dot GetEmotesMenuOpen false Expected ':' not '.' calling member function GetEmotesMenuOpen",
            "dot GetGameplayPausedNotificationEnabled false Expected ':' not '.' calling member function GetGameplayPausedNotificationEnabled",
            "dot GetInspectMenuEnabled false Expected ':' not '.' calling member function GetInspectMenuEnabled",
            "after true true false",
        ]
    );
    assert_eq!(
        run_lines(
            &mut second,
            r#"
            local gs = game:GetService("GuiService")
            print("other", gs:GetEmotesMenuOpen(), gs:GetGameplayPausedNotificationEnabled(), gs:GetInspectMenuEnabled())
            "#,
            0.05,
        ),
        ["other false true true"]
    );
    assert_eq!(
        run_lines(
            &mut server,
            r#"
            local gs = game:GetService("GuiService")
            print("server", gs:GetEmotesMenuOpen(), gs:GetGameplayPausedNotificationEnabled(), gs:GetInspectMenuEnabled())
            gs:SetEmotesMenuOpen(true)
            gs:SetGameplayPausedNotificationEnabled(false)
            gs:SetInspectMenuEnabled(false)
            print("stays", gs:GetEmotesMenuOpen(), gs:GetGameplayPausedNotificationEnabled(), gs:GetInspectMenuEnabled())
            local ok, err = pcall(function() gs:SetEmotesMenuOpen("yes") end)
            print("bad", ok, err)
            "#,
            0.05,
        ),
        [
            "server false true true",
            "stays true false true",
            "bad false Unable to cast string to bool",
        ]
    );
}

/// Inspect-menu calls validate their arguments, stay local to clients and
/// drive the events Roblox's own CoreScripts can listen for. The internal
/// state is checked in `rook-lua`'s `gui::service` tests; here the game
/// script sees the calls and denials.
#[test]
fn inspect_menu_calls_validate_arguments() {
    let mut client = DataModel::new_client(&Options::default()).unwrap();
    let out = run_lines(
        &mut client,
        r#"
        local gs = game:GetService("GuiService")
        local desc = Instance.new("HumanoidDescription")
        print("open", pcall(function() return gs:InspectPlayerFromHumanoidDescription(desc, "MyPlayer") end))
        print("close", pcall(function() return gs:CloseInspectMenu() end))
        print("user", pcall(function() return gs:InspectPlayerFromUserId(772462) end))
        local bad = {
            { "desc count", function() return gs:InspectPlayerFromUserId("abc") end },
            { "user missing", function() return gs:InspectPlayerFromUserId() end },
            { "desc wrong", function() return gs:InspectPlayerFromHumanoidDescription(Instance.new("Frame"), "x") end },
            { "desc missing", function() return gs:InspectPlayerFromHumanoidDescription(nil, "x") end },
            { "name wrong", function() return gs:InspectPlayerFromHumanoidDescription(desc, {}) end },
            { "name missing", function() return gs:InspectPlayerFromHumanoidDescription(desc) end },
            { "desc destroyed", function()
                local d = Instance.new("HumanoidDescription")
                d:Destroy()
                return gs:InspectPlayerFromHumanoidDescription(d, "x")
            end },
        }
        for _, c in bad do
            local ok, err = pcall(c[2])
            print(c[1], ok, err)
        end
        local ok, err = pcall(function() gs.CloseInspectMenu() end)
        print("dot", ok, err)
        local ok2, err2 = pcall(function() return gs.CloseInspectMenuRequest:Connect(print) end)
        print("request event", ok2, err2)
        local ok3, err3 = pcall(function() return gs.EmotesMenuOpenChanged:Connect(print) end)
        print("emotes event", ok3, err3)
        local ok4, err4 = pcall(function() return gs.InspectMenuEnabledChangedSignal:Connect(print) end)
        print("enabled event", ok4, err4)
        "#,
        0.05,
    );
    assert_eq!(
        out,
        [
            "open true",
            "close true",
            "user true",
            "desc count false Unable to cast string to User",
            "user missing false Argument 1 missing or nil",
            "desc wrong false GuiService:InspectPlayerFromHumanoidDescription - Expected a HumanoidDescription object.",
            "desc missing false Argument 1 missing or nil",
            "name wrong true nil",
            "name missing false Argument 2 missing or nil",
            "desc destroyed false GuiService:InspectPlayerFromHumanoidDescription - Expected a HumanoidDescription object.",
            "dot false Expected ':' not '.' calling member function CloseInspectMenu",
            "request event false The current thread cannot connect 'CloseInspectMenuRequest' (lacking capability RobloxScript)",
            "emotes event false The current thread cannot connect 'EmotesMenuOpenChanged' (lacking capability RobloxScript)",
            "enabled event false The current thread cannot connect 'InspectMenuEnabledChangedSignal' (lacking capability RobloxScript)",
        ]
    );
}

/// Selection groups validate names and instances, accept varargs in
/// AddSelectionTuple, and tolerate removing an unknown group.
#[test]
fn selection_group_calls_validate_arguments() {
    let mut client = DataModel::new_client(&Options::default()).unwrap();
    let out = run_lines(
        &mut client,
        r#"
        local gs = game:GetService("GuiService")
        local screen = Instance.new("ScreenGui")
        local button = Instance.new("TextButton")
        local other = Instance.new("TextButton")
        button.Parent = screen
        other.Parent = screen
        local good = {
            { pcall(function() return gs:AddSelectionParent("menu", screen) end) },
            { pcall(function() return gs:AddSelectionTuple("row", button, other) end) },
            { pcall(function() return gs:RemoveSelectionGroup("row") end) },
            { pcall(function() return gs:RemoveSelectionGroup("absent") end) },
            { pcall(function() return gs:AddSelectionParent("menu", button) end) },
        }
        for i, r in good do print("good", i, r[1], r[2]) end
        local bad = {
            { "parent name", function() return gs:AddSelectionParent(nil, screen) end },
            { "parent arg", function() return gs:AddSelectionParent("x", "frame") end },
            { "parent missing", function() return gs:AddSelectionParent("x") end },
            { "parent nil", function() return gs:AddSelectionParent("x", nil) end },
            { "parent destroyed", function()
                local f = Instance.new("Frame")
                f:Destroy()
                return gs:AddSelectionParent("x", f)
            end },
            { "tuple name", function() return gs:AddSelectionTuple(false, button) end },
            { "tuple missing", function() return gs:AddSelectionTuple("x") end },
            { "tuple arg", function() return gs:AddSelectionTuple("x", button, 5) end },
            { "tuple nil", function() return gs:AddSelectionTuple("x", nil) end },
            { "tuple no name", function() return gs:AddSelectionTuple() end },
            { "remove name", function() return gs:RemoveSelectionGroup(true) end },
            { "remove missing", function() return gs:RemoveSelectionGroup() end },
        }
        for _, c in bad do
            local ok, err = pcall(c[2])
            print(c[1], ok, err)
        end
        "#,
        0.05,
    );
    assert_eq!(
        out,
        [
            "good 1 true nil",
            "good 2 true nil",
            "good 3 true nil",
            "good 4 true nil",
            "good 5 true nil",
            "parent name false Argument 1 missing or nil",
            "parent arg false Unable to cast value to Object",
            "parent missing false Argument 2 missing or nil",
            "parent nil false Argument 2 missing or nil",
            "parent destroyed false selectionParent has been destroyed",
            "tuple name true nil",
            "tuple missing true nil",
            "tuple arg true nil",
            "tuple nil true nil",
            "tuple no name false Argument 1 missing or nil",
            "remove name true nil",
            "remove missing false Argument 1 missing or nil",
        ]
    );
}

/// State changes through GuiService don't move, resize, refocus or repaint
/// the local player's ScreenGui on two viewport sizes, and each client's
/// state and callbacks stay its own.
#[test]
fn gui_service_calls_keep_layout_and_focus_on_two_viewports() {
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
        "Probe",
        r#"
        local gs = game:GetService("GuiService")
        local uis = game:GetService("UserInputService")
        local player = game:GetService("Players").LocalPlayer
        local gui = player:WaitForChild("PlayerGui")
        local screen = Instance.new("ScreenGui")
        screen.Name = "StateHud"
        screen.Parent = gui
        local frame = Instance.new("Frame")
        frame.Name = "Panel"
        frame.Size = UDim2.fromScale(0.5, 0.25)
        frame.Position = UDim2.fromScale(0.25, 0.5)
        frame.Parent = screen
        local box = Instance.new("TextBox")
        box.Name = "Input"
        box.Size = UDim2.fromScale(1, 1)
        box.Parent = frame
        task.wait()
        box:CaptureFocus()
        assert(box:IsFocused() and uis:GetFocusedTextBox() == box)
        local before = { frame.AbsolutePosition, frame.AbsoluteSize, box.AbsolutePosition, box.AbsoluteSize }
        task.wait(0.2)
        gs:SetEmotesMenuOpen(true)
        gs:SetInspectMenuEnabled(false)
        gs:SetGameplayPausedNotificationEnabled(false)
        gs:AddSelectionParent("menu", screen)
        gs:AddSelectionTuple("row", box)
        gs:InspectPlayerFromUserId(player.UserId)
        gs:InspectPlayerFromHumanoidDescription(Instance.new("HumanoidDescription"), "Someone")
        gs:CloseInspectMenu()
        task.wait(0.1)
        local after = { frame.AbsolutePosition, frame.AbsoluteSize, box.AbsolutePosition, box.AbsoluteSize }
        local same = true
        for i = 1, 4 do if before[i] ~= after[i] then same = false end end
        print("layout", frame.AbsolutePosition, frame.AbsoluteSize, same)
        print("focus", box:IsFocused(), uis:GetFocusedTextBox() == box)
        print("state", gs:GetEmotesMenuOpen(), gs:GetGameplayPausedNotificationEnabled(), gs:GetInspectMenuEnabled())
        box:ReleaseFocus()
        print("released", uis:GetFocusedTextBox() == nil)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let small = session.join("Small", 1).unwrap();
    let large = session.join("Large", 2).unwrap();
    session.client_mut(small).unwrap().set_viewport(320, 600);
    session.client_mut(large).unwrap().set_viewport(1920, 1080);
    session.run_for(0.6);
    assert_eq!(
        lines(session.client(small).unwrap()),
        [
            "layout 80, 271 160, 135.5 true",
            "focus true true",
            "state true false false",
            "released true",
        ]
    );
    assert_eq!(
        lines(session.client(large).unwrap()),
        [
            "layout 480, 511 960, 255.5 true",
            "focus true true",
            "state true false false",
            "released true",
        ]
    );
    assert!(lines(session.server()).is_empty());
}
