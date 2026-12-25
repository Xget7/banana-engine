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
        local a = Instance.new("InputAction", Instance.new("InputContext"))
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
        local ctx = Instance.new("InputContext")
        local a = Instance.new("InputAction", ctx)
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

        local d1 = Instance.new("InputAction", ctx)
        d1.Type = Enum.InputActionType.Direction1D
        print("d1", d1:GetState())
        d1.StateChanged:Connect(function(v) print("d1 changed", v) end)
        d1:Fire(0.5)
        print("d1 state", d1:GetState())
        d1:Fire(0.5)
        local ok4, err4 = pcall(function() d1:Fire(true) end)
        print("d1 bad", ok4, err4)

        local d2 = Instance.new("InputAction", ctx)
        d2.Type = Enum.InputActionType.Direction2D
        print("d2", d2:GetState())
        d2.StateChanged:Connect(function(v) print("d2 changed", v) end)
        d2:Fire(Vector2.new(0.5, -0.25))
        print("d2 state", d2:GetState())
        d2:Fire(Vector2.new(0.5, -0.25))
        local ok5, err5 = pcall(function() d2:Fire(1) end)
        print("d2 bad", ok5, err5)

        local d3 = Instance.new("InputAction", ctx)
        d3.Type = Enum.InputActionType.Direction3D
        print("d3", d3:GetState())
        d3.StateChanged:Connect(function(v) print("d3 changed", v) end)
        d3:Fire(Vector3.new(1, 2, 3))
        print("d3 state", d3:GetState())
        local ok6, err6 = pcall(function() d3:Fire(Vector2.new(1, 2)) end)
        print("d3 bad", ok6, err6)

        local vp = Instance.new("InputAction", ctx)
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
            "Pressed",
            "Changed true",
            "state true",
            "Released",
            "Changed false",
            "state2 false",
            "bad-type false Action:Fire() on InputActionType.Bool should be called with a bool state",
            "missing false Argument 1 missing or nil",
            "denied false BoolState is not a valid member of InputAction \"InputContext.InputAction\"",
            "d1 0",
            "d1 changed 0.5",
            "d1 state 0.5",
            "d1 bad false Action:Fire() on InputActionType.Direction1D should be called with a number state",
            "d2 0, 0",
            "d2 changed 0.5, -0.25",
            "d2 state 0.5, -0.25",
            "d2 bad false Action:Fire() on InputActionType.Direction2D should be called with a Vector2 state",
            "d3 0, 0, 0",
            "d3 changed 1, 2, 3",
            "d3 state 1, 2, 3",
            "d3 bad false Action:Fire() on InputActionType.Direction3D should be called with a Vector3 state",
            "vp -1, -1",
            "vp changed 10, 20",
            "vp state 10, 20",
            "vp bad false Action:Fire() on InputActionType.ViewportPosition should be called with a Vector2 state",
            "Pressed",
            "Changed true",
            "Released",
            "Changed false",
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
            "server bad false InputBinding:Fire() on InputActionType.Bool should be called with a bool state",
        ]
    );
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "defaults true true Automatic Bool false",
            "auto false InputBinding:Fire() can only be called when Type is Scriptable",
            "Pressed",
            "Changed true",
            "state true",
            "bad false InputBinding:Fire() on InputActionType.Bool should be called with a bool state",
            "missing false Argument 1 missing or nil",
            "Released",
            "Changed false",
            "disabled false",
            "Pressed",
            "Changed true",
            "re-enabled true",
            "Released",
            "Changed false",
            "ctx reset false",
            "ctx ignored false",
            "Pressed",
            "Changed true",
            "ctx reenabled true",
            "bad-parent true nil",
            "unparented true nil",
            "d changed 0.25",
            "d state 0.25",
        ]
    );
}

fn server_lines(source: &str) -> Vec<String> {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(&server, "ServerScriptService", "Actions", source);
    server.start();
    let mut session = Session::new(server, Options::default());
    session.run_for(0.1);
    lines(session.server())
}

const WATCH: &str = r#"
    local events = {}
    local function watch(action, tag)
        action.StateChanged:Connect(function(v)
            table.insert(events, tag .. ":changed:" .. tostring(v))
        end)
        action.Pressed:Connect(function() table.insert(events, tag .. ":pressed") end)
        action.Released:Connect(function() table.insert(events, tag .. ":released") end)
    end
    local function take()
        local text = table.concat(events, " ")
        table.clear(events)
        return text == "" and "none" or text
    end
    local function scriptable(action)
        local binding = Instance.new("InputBinding", action)
        binding.Type = Enum.InputBindingType.Scriptable
        return binding
    end
"#;

#[test]
fn input_action_fire_without_a_context_does_nothing() {
    let source = format!(
        "{WATCH}{}",
        r#"
        local function case(kind, good, bad)
            local action = Instance.new("InputAction")
            action.Type = Enum.InputActionType[kind]
            watch(action, kind)
            print(kind, action:GetState())
            print(pcall(action.Fire, action, good))
            print(pcall(action.Fire, action, bad))
            print(pcall(action.Fire, action))
            print(action:GetState(), take())
        end
        case("Bool", true, 1)
        case("Direction1D", 0.5, true)
        case("Direction2D", Vector2.new(0.5, -0.25), 1)
        case("Direction3D", Vector3.new(1, 2, 3), Vector2.new(1, 2))
        case("ViewportPosition", Vector2.new(10, 20), 1)
        "#
    );
    let mut expected = Vec::new();
    for (kind, state) in [
        ("Bool", "false"),
        ("Direction1D", "0"),
        ("Direction2D", "0, 0"),
        ("Direction3D", "0, 0, 0"),
        ("ViewportPosition", "-1, -1"),
    ] {
        expected.extend([
            format!("{kind} {state}"),
            "true".into(),
            "true".into(),
            "false Argument 1 missing or nil".into(),
            format!("{state} none"),
        ]);
    }
    assert_eq!(server_lines(&source), expected);
}

#[test]
fn input_action_reports_state_lost_to_other_changes() {
    let source = format!(
        "{WATCH}{}",
        r#"
        local lone = Instance.new("InputAction")
        watch(lone, "lone")
        lone.Type = Enum.InputActionType.Direction1D
        print("retype", lone:GetState(), take())

        local ctx = Instance.new("InputContext")
        local action = Instance.new("InputAction", ctx)
        watch(action, "bind")
        local binding = scriptable(action)
        action.Enabled = false
        action.Enabled = true
        ctx.Enabled = false
        ctx.Enabled = true
        print("already default", take())
        binding:Fire(true)
        print("fire", action:GetState(), take())
        action.Enabled = false
        print("action off", action:GetState(), take())
        action.Enabled = true
        binding:Fire(true)
        take()
        ctx.Enabled = false
        print("context off", action:GetState(), take())
        ctx.Enabled = true
        binding:Fire(true)
        take()
        Instance.new("InputBinding", action)
        print("new binding", action:GetState(), take())
        "#
    );
    assert_eq!(
        server_lines(&source),
        [
            "retype 0 lone:changed:0",
            "already default none",
            "fire true bind:pressed bind:changed:true",
            "action off false bind:released bind:changed:false",
            "context off false bind:released bind:changed:false",
            "new binding false bind:released bind:changed:false",
        ]
    );
}

#[test]
fn input_action_handlers_may_change_the_action_again() {
    let source = format!(
        "{WATCH}{}",
        r#"
        local ctx = Instance.new("InputContext")
        local first = Instance.new("InputAction", ctx)
        local second = Instance.new("InputAction", ctx)
        watch(first, "first")
        watch(second, "second")
        local a, b = scriptable(first), scriptable(second)

        a:Fire(true)
        b:Fire(true)
        take()
        local again = first.Released:Connect(function()
            ctx.Enabled = true
            ctx.Enabled = false
            first.Enabled = false
        end)
        ctx.Enabled = false
        print("again", first:GetState(), second:GetState(), take())
        again:Disconnect()

        first.Enabled = true
        ctx.Enabled = true
        a:Fire(true)
        b:Fire(true)
        take()
        first.Released:Connect(function()
            first:Destroy()
            second:Destroy()
        end)
        ctx.Enabled = false
        print("destroyed", first.Parent, second.Parent, take())

        local typed = Instance.new("InputAction", ctx)
        watch(typed, "typed")
        typed.StateChanged:Connect(function()
            if typed.Type == Enum.InputActionType.Direction1D then
                typed.Type = Enum.InputActionType.Bool
            end
        end)
        typed.Type = Enum.InputActionType.Direction1D
        print("typed", typed:GetState(), take())
        "#
    );
    let got = server_lines(&source);
    assert_eq!(got.len(), 3, "{got:?}");
    for (tag, line, times) in [
        ("first", &got[0], 1),
        ("second", &got[0], 1),
        ("first", &got[1], 0),
    ] {
        assert_eq!(
            line.matches(&format!("{tag}:released")).count(),
            times,
            "{line}"
        );
    }
    assert!(got[0].starts_with("again false false "), "{}", got[0]);
    assert!(got[1].starts_with("destroyed nil nil "), "{}", got[1]);
    assert_eq!(got[2].matches("typed:changed:0").count(), 1, "{}", got[2]);
    assert_eq!(
        got[2].matches("typed:changed:false").count(),
        1,
        "{}",
        got[2]
    );
}

#[test]
fn input_binding_fire_names_the_state_its_action_expects() {
    let source = format!(
        "{WATCH}{}",
        r#"
        local function case(kind, bad)
            local action = Instance.new("InputAction", Instance.new("InputContext"))
            action.Type = Enum.InputActionType[kind]
            local binding = scriptable(action)
            print(pcall(binding.Fire, binding, bad))
            print(pcall(binding.Fire, binding))
        end
        case("Bool", 1)
        case("Direction1D", true)
        case("Direction2D", 1)
        case("Direction3D", Vector2.new(1, 0))
        case("ViewportPosition", 1)
        "#
    );
    let mut expected = Vec::new();
    for (kind, state) in [
        ("Bool", "bool"),
        ("Direction1D", "number"),
        ("Direction2D", "Vector2"),
        ("Direction3D", "Vector3"),
        ("ViewportPosition", "Vector2"),
    ] {
        expected.extend([
            format!(
                "false InputBinding:Fire() on InputActionType.{kind} should be called with a {state} state"
            ),
            "false Argument 1 missing or nil".into(),
        ]);
    }
    assert_eq!(server_lines(&source), expected);
}

#[test]
fn input_action_resets_when_its_bindings_or_context_change() {
    let source = format!(
        "{WATCH}{}",
        r#"
        local function case(label, change)
            local context = Instance.new("InputContext")
            local action = Instance.new("InputAction", context)
            action.Changed:Connect(function(name) table.insert(events, "Changed=" .. name) end)
            watch(action, "a")
            local binding = scriptable(action)
            binding:Fire(true)
            take()
            change(action, context, binding)
            print(label, action:GetState(), take())
        end
        case("add scriptable", function(action)
            local other = Instance.new("InputBinding")
            other.Type = Enum.InputBindingType.Scriptable
            other.Parent = action
        end)
        case("add automatic", function(action) Instance.new("InputBinding", action) end)
        case("binding type", function(_, _, binding)
            binding.Type = Enum.InputBindingType.Automatic
        end)
        case("remove binding", function(_, _, binding) binding.Parent = nil end)
        case("destroy binding", function(_, _, binding) binding:Destroy() end)
        case("leave context", function(action) action.Parent = nil end)
        case("destroy context", function(_, context) context:Destroy() end)
        case("move within context", function(action, context)
            action.Parent = Instance.new("Folder", context)
        end)
        case("move context", function(_, context) context.Parent = Instance.new("Folder") end)
        "#
    );
    let lost = "false a:released a:changed:false";
    assert_eq!(
        server_lines(&source),
        [
            format!("add scriptable {lost}"),
            format!("add automatic {lost}"),
            format!("binding type {lost}"),
            "remove binding true none".into(),
            "destroy binding true none".into(),
            format!("leave context {lost} Changed=Parent"),
            format!("destroy context {lost} Changed=Parent"),
            "move within context true Changed=Parent".into(),
            "move context true none".into(),
        ]
    );
}
