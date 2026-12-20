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
            "paused value false Unable to cast double to bool",
            "paused nil false Argument 1 missing or nil",
            "inspect value false Unable to cast Array to bool",
            "inspect missing false Argument 1 missing or nil",
            "dot GetEmotesMenuOpen false Expected ':' not '.' calling member function GetEmotesMenuOpen",
            "dot GetGameplayPausedNotificationEnabled false Expected ':' not '.' calling member function GetGameplayPausedNotificationEnabled",
            "dot GetInspectMenuEnabled false Expected ':' not '.' calling member function GetInspectMenuEnabled",
            "after true false false",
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
            "stays false true true",
            "bad false Unable to cast string to bool",
        ]
    );
}

/// Notifications get an id on the client, call OnDisplay on the next task
/// turn so it can read the id, call OnDismiss once, and ignore malformed
/// definitions without queueing anything.
#[test]
fn notifications_display_dismiss_once_and_reject_bad_input() {
    let mut client = DataModel::new_client(&Options::default()).unwrap();
    let out = run_lines(
        &mut client,
        r#"
        local gs = game:GetService("GuiService")
        local log = {}
        local id
        id = gs:SendNotification({
            Title = "Hello",
            Text = "Body",
            Icon = "rbxassetid://1",
            Buttons = {
                { Text = "OK", OnActivated = function() table.insert(log, "click") end },
            },
            OnDisplay = function() table.insert(log, "display:" .. tostring(id)) end,
            OnDismiss = function() table.insert(log, "dismiss:" .. tostring(id)) end,
        })
        print("returned", type(id), #id > 0, id)
        print("before wait", #log)
        task.wait()
        print("after wait", #log, log[1])
        id2 = id
        table.insert(log, "before dismiss")
        print("dismiss", gs:DismissNotification(id), log[#log - 1], log[#log])
        print("again", gs:DismissNotification(id))
        print("unknown", gs:DismissNotification("nope"))
        local second = gs:SendNotification({})
        print("second", second ~= id, #second > 0)
        print("dismiss second", gs:DismissNotification(second))
        local cancelled_log = {}
        local cancelled = gs:SendNotification({
            OnDisplay = function() table.insert(cancelled_log, "display") end,
            OnDismiss = function() table.insert(cancelled_log, "dismiss") end,
        })
        print("cancel", gs:DismissNotification(cancelled), table.concat(cancelled_log, ","))
        task.wait()
        print("cancel after", table.concat(cancelled_log, ","))
        local bad = {
            { "not a table", function() return gs:SendNotification("x") end },
            { "missing", function() return gs:SendNotification() end },
            { "bad title", function() return gs:SendNotification({ Title = 5 }) end },
            { "bad icon", function() return gs:SendNotification({ Icon = {} }) end },
            { "bad display", function() return gs:SendNotification({ OnDisplay = "x" }) end },
            { "bad dismiss", function() return gs:SendNotification({ OnDismiss = 5 }) end },
            { "bad buttons", function() return gs:SendNotification({ Buttons = "x" }) end },
            { "bad button", function() return gs:SendNotification({ Buttons = { 5 } }) end },
            { "bad activated", function() return gs:SendNotification({ Buttons = { { Text = "x", OnActivated = 5 } } }) end },
            { "bad id", function() return gs:DismissNotification(true) end },
            { "no id", function() return gs:DismissNotification() end },
        }
        for _, c in bad do
            local ok, err = pcall(c[2])
            print(c[1], ok, err)
        end
        print("final", #log)
        "#,
        0.1,
    );
    assert_eq!(
        out,
        [
            "returned string true notification-1",
            "before wait 0",
            "after wait 1 display:notification-1",
            "dismiss true before dismiss dismiss:notification-1",
            "again false",
            "unknown false",
            "second true true",
            "dismiss second true",
            "cancel true dismiss",
            "cancel after dismiss",
            "not a table false invalid argument #1 to 'SendNotification' (table expected, got string)",
            "missing false invalid argument #1 to 'SendNotification' (table expected, got nil)",
            "bad title false Title must be a string, got number",
            "bad icon false Icon must be a string, got table",
            "bad display false OnDisplay must be a function, got string",
            "bad dismiss false OnDismiss must be a function, got number",
            "bad buttons false Buttons must be an array, got string",
            "bad button false Buttons[1] must be a table",
            "bad activated false OnActivated must be a function, got number",
            "bad id false invalid argument #1 to 'DismissNotification' (string expected, got boolean)",
            "no id false Argument 1 missing or nil",
            "final 3",
        ]
    );
}

/// A server has no notification UI: definitions are still checked, and
/// valid calls report that nothing could be queued; notification state
/// is local to each client.
#[test]
fn notifications_are_local_to_a_client() {
    let mut first = DataModel::new_client(&Options::default()).unwrap();
    let mut second = DataModel::new_client(&Options::default()).unwrap();
    let mut server = Server::new(&Options::default()).unwrap();
    let first_out = run_lines(
        &mut first,
        r#"
        local gs = game:GetService("GuiService")
        local log = {}
        local id = gs:SendNotification({
            Title = "Hi",
            OnDisplay = function() table.insert(log, "display") end,
            OnDismiss = function() table.insert(log, "dismiss") end,
        })
        task.wait()
        print("first", id, table.concat(log, ","))
        "#,
        0.05,
    );
    assert_eq!(first_out, ["first notification-1 display"]);
    let second_out = run_lines(
        &mut second,
        r#"
        local gs = game:GetService("GuiService")
        print("other dismiss", gs:DismissNotification("notification-1"))
        local log = {}
        local id = gs:SendNotification({ OnDisplay = function() table.insert(log, "other display") end })
        task.wait()
        print("other", id, table.concat(log, ","), gs:DismissNotification("notification-2"))
        "#,
        0.05,
    );
    assert_eq!(
        second_out,
        [
            "other dismiss false",
            "other notification-1 other display false"
        ]
    );
    assert_eq!(
        run_lines(
            &mut server,
            r#"
            local gs = game:GetService("GuiService")
            local log = {}
            local id = gs:SendNotification({ OnDisplay = function() table.insert(log, "server display") end })
            task.wait()
            print("server", id, #id, #log, gs:DismissNotification("notification-1"))
            local ok, err = pcall(function() gs:SendNotification({ OnDisplay = 5 }) end)
            print("server bad", ok, err)
            "#,
            0.05,
        ),
        [
            "server  0 0 false",
            "server bad false OnDisplay must be a function, got number"
        ]
    );
    let still_first = run_lines(
        &mut first,
        r#"
        local gs = game:GetService("GuiService")
        local log = {}
        gs:SendNotification({ OnDisplay = function() table.insert(log, "other") end })
        task.wait()
        print("still", gs:DismissNotification("notification-1"), table.concat(log, ","))
        "#,
        0.05,
    );
    assert_eq!(still_first, ["still true other"]);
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
        local ok2, err2 = pcall(function() return gs.CloseInspectMenuRequest end)
        print("request event", ok2, err2)
        local ok3, err3 = pcall(function() return gs.EmotesMenuOpenChanged end)
        print("emotes event", ok3, err3)
        local ok4, err4 = pcall(function() return gs.InspectMenuEnabledChangedSignal end)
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
            "desc count false invalid argument #1 to 'InspectPlayerFromUserId' (number expected, got string)",
            "user missing false Argument 1 missing or nil",
            "desc wrong false invalid argument #1 to 'InspectPlayerFromHumanoidDescription' (HumanoidDescription expected, got Instance)",
            "desc missing false Argument 1 missing or nil",
            "name wrong false invalid argument #2 to 'InspectPlayerFromHumanoidDescription' (string expected, got table)",
            "name missing false Argument 2 missing or nil",
            "desc destroyed false invalid argument #1 to 'InspectPlayerFromHumanoidDescription' (HumanoidDescription expected, got Instance)",
            "dot false Expected ':' not '.' calling member function CloseInspectMenu",
            "request event false The current thread cannot access 'CloseInspectMenuRequest' (lacking capability RobloxScript)",
            "emotes event false The current thread cannot access 'EmotesMenuOpenChanged' (lacking capability RobloxScript)",
            "enabled event false The current thread cannot access 'InspectMenuEnabledChangedSignal' (lacking capability RobloxScript)",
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
            "tuple name false invalid argument #1 to 'AddSelectionTuple' (string expected, got boolean)",
            "tuple missing false Argument 2 missing or nil",
            "tuple arg false Unable to cast value to Object",
            "tuple nil false Argument 2 missing or nil",
            "remove name false invalid argument #1 to 'RemoveSelectionGroup' (string expected, got boolean)",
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
        local events = {}
        gs:SetEmotesMenuOpen(true)
        gs:SetInspectMenuEnabled(false)
        gs:SetGameplayPausedNotificationEnabled(false)
        local id
        id = gs:SendNotification({
            Title = "Hello",
            Text = "World",
            OnDisplay = function() table.insert(events, "display:" .. id) end,
            OnDismiss = function() table.insert(events, "dismiss:" .. id) end,
        })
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
        print("notify", id, table.concat(events, ","))
        print("dismiss", gs:DismissNotification(id), gs:DismissNotification(id), table.concat(events, ","))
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
            "notify notification-1 display:notification-1",
            "dismiss true false display:notification-1,dismiss:notification-1",
            "released true",
        ]
    );
    assert_eq!(
        lines(session.client(large).unwrap()),
        [
            "layout 480, 511 960, 255.5 true",
            "focus true true",
            "state true false false",
            "notify notification-1 display:notification-1",
            "dismiss true false display:notification-1,dismiss:notification-1",
            "released true",
        ]
    );
    assert!(lines(session.server()).is_empty());
}
