use crate::tests::*;

/// InputAction state defaults, scripted Fire transitions, deduplication,
/// mismatched-state errors, Enabled reset and denied RobloxScript state
/// properties, with the same engine-side behavior on server and client.
#[test]
fn input_action_get_state_and_fire() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Actions",
        r#"
        local a = Instance.new("InputAction")
        print("server default", a.Type.Name, a.Enabled, a:GetState())
        a:Fire(true)
        print("server fired", a:GetState())
        "#,
    );
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Actions",
        r#"
        local a = Instance.new("InputAction")
        print("default", a.Type.Name, a.Enabled, a:GetState())
        a.Pressed:Connect(function() print("Pressed") end)
        a.Released:Connect(function() print("Released") end)
        a.StateChanged:Connect(function(v) print("Changed", v) end)
        a:Fire(true)
        print("state", a:GetState())
        a:Fire(true)
        a:Fire(false)
        print("state2", a:GetState())
        local ok, err = pcall(function() a:Fire(1) end)
        print("bad-type", ok, err)
        local ok2, err2 = pcall(function() a:Fire() end)
        print("missing", ok2, err2)
        local ok3, err3 = pcall(function() return a.BoolState end)
        print("denied", ok3, err3)

        local d1 = Instance.new("InputAction")
        d1.Type = Enum.InputActionType.Direction1D
        print("d1", d1:GetState())
        d1.StateChanged:Connect(function(v) print("d1 changed", v) end)
        d1:Fire(0.5)
        print("d1 state", d1:GetState())
        d1:Fire(0.5)
        local ok4, err4 = pcall(function() d1:Fire(true) end)
        print("d1 bad", ok4, err4)

        local d2 = Instance.new("InputAction")
        d2.Type = Enum.InputActionType.Direction2D
        print("d2", d2:GetState())
        d2.StateChanged:Connect(function(v) print("d2 changed", v) end)
        d2:Fire(Vector2.new(0.5, -0.25))
        print("d2 state", d2:GetState())
        d2:Fire(Vector2.new(0.5, -0.25))
        local ok5, err5 = pcall(function() d2:Fire(1) end)
        print("d2 bad", ok5, err5)

        local d3 = Instance.new("InputAction")
        d3.Type = Enum.InputActionType.Direction3D
        print("d3", d3:GetState())
        d3.StateChanged:Connect(function(v) print("d3 changed", v) end)
        d3:Fire(Vector3.new(1, 2, 3))
        print("d3 state", d3:GetState())
        local ok6, err6 = pcall(function() d3:Fire(Vector2.new(1, 2)) end)
        print("d3 bad", ok6, err6)

        local vp = Instance.new("InputAction")
        vp.Type = Enum.InputActionType.ViewportPosition
        print("vp", vp:GetState())
        vp.StateChanged:Connect(function(v) print("vp changed", v) end)
        vp:Fire(Vector2.new(10, 20))
        print("vp state", vp:GetState())
        local ok7, err7 = pcall(function() vp:Fire(1) end)
        print("vp bad", ok7, err7)

        a:Fire(true)
        a.Enabled = false
        print("disabled", a:GetState())
        a:Fire(true)
        print("disabled fire", a:GetState())
        a.Enabled = true
        print("reenabled", a:GetState())
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Actions", 1).unwrap();
    session.run_for(0.1);
    assert_eq!(
        lines(session.server()),
        ["server default Bool true false", "server fired true"]
    );
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "default Bool true false",
            "Changed true",
            "Pressed",
            "state true",
            "Changed false",
            "Released",
            "state2 false",
            "bad-type false invalid argument #1 to 'Fire' (boolean expected, got number)",
            "missing false Argument 1 missing or nil",
            "denied false BoolState is not a valid member of InputAction \"InputAction\"",
            "d1 0",
            "d1 changed 0.5",
            "d1 state 0.5",
            "d1 bad false invalid argument #1 to 'Fire' (number expected, got boolean)",
            "d2 0, 0",
            "d2 changed 0.5, -0.25",
            "d2 state 0.5, -0.25",
            "d2 bad false invalid argument #1 to 'Fire' (Vector2 expected, got number)",
            "d3 0, 0, 0",
            "d3 changed 1, 2, 3",
            "d3 state 1, 2, 3",
            "d3 bad false invalid argument #1 to 'Fire' (Vector3 expected, got Vector2)",
            "vp 0, 0",
            "vp changed 10, 20",
            "vp state 10, 20",
            "vp bad false invalid argument #1 to 'Fire' (Vector2 expected, got number)",
            "Changed true",
            "Pressed",
            "disabled false",
            "disabled fire false",
            "reenabled false",
        ]
    );
}

/// InputBinding:Fire works only on Scriptable bindings parented to an
/// InputAction, updates its parent action's state, deduplicates and
/// respects action and ancestor InputContext Enabled.
#[test]
fn input_binding_fire_updates_parent_action() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Bindings",
        r#"
        local action = Instance.new("InputAction")
        local binding = Instance.new("InputBinding", action)
        binding.Type = Enum.InputBindingType.Scriptable
        binding:Fire(true)
        print("server", action:GetState())
        local ok, err = pcall(function() binding:Fire(2) end)
        print("server bad", ok, err)
        "#,
    );
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Bindings",
        r#"
        local ctx = Instance.new("InputContext")
        ctx.Name = "Play"
        local action = Instance.new("InputAction", ctx)
        local binding = Instance.new("InputBinding", action)
        print("defaults", ctx.Enabled, action.Enabled, binding.Type.Name, action.Type.Name,
            action:GetState())
        action.Pressed:Connect(function() print("Pressed") end)
        action.Released:Connect(function() print("Released") end)
        action.StateChanged:Connect(function(v) print("Changed", v) end)
        local ok, err = pcall(function() binding:Fire(true) end)
        print("auto", ok, err)
        binding.Type = Enum.InputBindingType.Scriptable
        binding:Fire(true)
        print("state", action:GetState())
        binding:Fire(true)
        local ok2, err2 = pcall(function() binding:Fire(1) end)
        print("bad", ok2, err2)
        local ok3, err3 = pcall(function() binding:Fire() end)
        print("missing", ok3, err3)
        action.Enabled = false
        binding:Fire(false)
        print("disabled", action:GetState())
        action.Enabled = true
        binding:Fire(true)
        print("re-enabled", action:GetState())
        ctx.Enabled = false
        print("ctx reset", action:GetState())
        binding:Fire(true)
        print("ctx ignored", action:GetState())
        ctx.Enabled = true
        binding:Fire(true)
        print("ctx reenabled", action:GetState())
        binding.Parent = ctx
        local ok4, err4 = pcall(function() binding:Fire(false) end)
        print("bad-parent", ok4, err4)
        local lone = Instance.new("InputBinding")
        lone.Type = Enum.InputBindingType.Scriptable
        local ok5, err5 = pcall(function() lone:Fire(true) end)
        print("unparented", ok5, err5)
        local d = Instance.new("InputAction")
        d.Type = Enum.InputActionType.Direction1D
        local db = Instance.new("InputBinding", d)
        db.Type = Enum.InputBindingType.Scriptable
        d.StateChanged:Connect(function(v) print("d changed", v) end)
        db:Fire(0.25)
        print("d state", d:GetState())
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Bindings", 1).unwrap();
    session.run_for(0.1);
    assert_eq!(
        lines(session.server()),
        [
            "server true",
            "server bad false invalid argument #1 to 'Fire' (boolean expected, got number)",
        ]
    );
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "defaults true true Automatic Bool false",
            "auto false InputBinding:Fire() can only be called on a Scriptable binding",
            "Changed true",
            "Pressed",
            "state true",
            "bad false invalid argument #1 to 'Fire' (boolean expected, got number)",
            "missing false Argument 1 missing or nil",
            "disabled false",
            "Changed true",
            "Pressed",
            "re-enabled true",
            "ctx reset false",
            "ctx ignored false",
            "Changed true",
            "Pressed",
            "ctx reenabled true",
            "bad-parent false InputBinding:Fire() requires a parent InputAction",
            "unparented false InputBinding:Fire() requires a parent InputAction",
            "d changed 0.25",
            "d state 0.25",
        ]
    );
}
