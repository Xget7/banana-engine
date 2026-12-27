use crate::tests::*;

#[test]
fn style_rules_set_what_an_object_leaves_unset() {
    expect(
        r#"
        local gui = Instance.new("ScreenGui")
        local sheet = Instance.new("StyleSheet")
        sheet:SetAttribute("Gap", UDim.new(0, 7))
        sheet.Parent = gui
        local link = Instance.new("StyleLink")
        link.StyleSheet = sheet
        link.Parent = gui
        local rule = Instance.new("StyleRule")
        rule.Selector = ".wide"
        rule:SetProperties({ Size = UDim2.fromOffset(200, 10), BackgroundTransparency = 0.5 })
        rule.Parent = sheet
        local corner = Instance.new("StyleRule")
        corner.Selector = "Frame.wide::UICorner"
        corner:SetProperties({ CornerRadius = "$Gap" })
        corner.Parent = sheet
        local f = Instance.new("Frame")
        f:AddTag("wide")
        f.BackgroundTransparency = 0.25
        f.Parent = gui
        task.wait()
        print(f.Size, f:GetStyled("Size"), f.BackgroundTransparency, f:GetStyled("CornerRadius", "::UICorner"))
        print("layout", f.AbsoluteSize)
        f:RemoveTag("wide")
        task.wait()
        print(f.Size, f:FindFirstChild("UICorner"))
        "#,
        3,
        &[
            "{0, 0}, {0, 0} {0, 200}, {0, 10} 0.25 0, 7",
            "layout 200, 10",
            "{0, 0}, {0, 0} nil",
        ],
    );
}

#[test]
fn render_step_bindings_run_by_priority() {
    expect(
        r#"
        local rs = game:GetService("RunService")
        rs:BindToRenderStep("late", 300, function() print("late") end)
        rs:BindToRenderStep("early", 100, function(dt) print("early", dt > 0) end)
        task.wait()
        rs:UnbindFromRenderStep("late")
        "#,
        2,
        &["early true", "late", "early true"],
    );
}

#[test]
fn starter_gui_core_calls() {
    expect(
        r#"
        local sg = game:GetService("StarterGui")
        print(pcall(sg.SetCore, sg, "ResetButtonCallback", false))
        print(sg:GetCore("PointsNotificationsActive"))
        sg:SetCoreGuiEnabled(Enum.CoreGuiType.Backpack, false)
        print(sg:GetCoreGuiEnabled(Enum.CoreGuiType.Backpack), sg:GetCoreGuiEnabled(Enum.CoreGuiType.All))
        sg:SetCoreGuiEnabled(Enum.CoreGuiType.All, true)
        print(sg:GetCoreGuiEnabled(Enum.CoreGuiType.Backpack))
        "#,
        1,
        &["true", "true", "false false", "true"],
    );
}

#[test]
fn core_names_are_unknown_until_the_core_scripts_register_theirs() {
    let rt = crate::Runtime::new(rook_dom::Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    {
        let mut w = rt.world_mut();
        let holder = w.dom.create_by_name("Folder").unwrap();
        w.core_scripts = Some(holder);
    }
    rt.run_source(
        "Workspace.Script",
        r#"
        local sg = game:GetService("StarterGui")
        print(pcall(sg.GetCore, sg, "PointsNotificationsActive"))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        ["false GetCore: PointsNotificationsActive has not been registered by the CoreScripts"]
    );
}

#[test]
fn tags_teams_and_translators() {
    expect(
        r#"
        local cs = game:GetService("CollectionService")
        local p = Instance.new("Part", workspace)
        cs:AddTag(p, "Lava")
        print(#cs:GetTagged("Lava"), cs:HasTag(p, "Lava"), cs:GetTags(p)[1])
        local teams = game:GetService("Teams")
        Instance.new("Team", teams).Name = "Red"
        print(#teams:GetTeams())
        local t = Instance.new("LocalizationTable")
        t:SetEntries({ { Key = "Hi", Source = "Hello {1}", Values = { de = "Hallo {name}" } } })
        print(t:GetTranslator("en-us"):FormatByKey("Hi", { "Ana" }))
        print(t:GetTranslator("de-de"):FormatByKey("Hi", { name = "Ben" }))
        "#,
        1,
        &["1 true Lava", "1", "Hello Ana", "Hallo Ben"],
    );
}

#[test]
fn date_time_and_settings() {
    expect(
        r#"
        local d = DateTime.fromUniversalTime(2020, 2, 30, 13, 5)
        print(d.UnixTimestamp, d:ToIsoDate(), d:FormatUniversalTime("LL", "en-us"))
        print(UserSettings().GameSettings.ComputerMovementMode)
        -- Only Roblox's own code reads most of the player's settings.
        print(pcall(function() return UserSettings().GameSettings.ReducedMotion end))
        "#,
        1,
        &[
            "1583067900 2020-03-01T13:05:00.000Z March 1, 2020",
            "Enum.ComputerMovementMode.Default",
            "false The current thread cannot read 'ReducedMotion' (lacking capability RobloxScript)",
        ],
    );
}

/// MemStorageService keeps strings by key and calls the callbacks bound
/// to one when it's set or fired; BindAndFire calls the new callback at
/// once if the key holds something, and a connection unbinds.
#[test]
fn mem_storage_keeps_items_and_calls_bindings() {
    let lines = run_core(
        r#"
        local m = game:GetService("MemStorageService")
        print(m:GetItem("k", "none"), m:HasItem("k"))
        local c = m:Bind("k", function(v) print("bound", v) end)
        m:SetItem("k", "a")
        m:BindAndFire("k", function(v) print("fired", v) end)
        m:Fire("k", "b")
        c:Disconnect()
        m:SetItem("k", "c")
        print(m:GetItem("k"), m:RemoveItem("k"), m:HasItem("k"))
        "#,
        1,
    );
    assert_eq!(
        lines,
        [
            "none false",
            "bound a",
            "fired a",
            "bound b",
            "fired b",
            "fired c",
            "c true false",
        ]
    );
}

#[test]
fn layout_node_tree_is_for_core_scripts() {
    let source = r#"
        local screen = Instance.new("ScreenGui")
        screen.Name = "ServerGui"
        screen.Parent = game:GetService("StarterGui")
        local frame = Instance.new("Frame")
        frame.Name = "Panel"
        frame.Size = UDim2.fromOffset(100, 50)
        frame.Parent = screen
        local ok, tree = pcall(function() return screen:GetLayoutNodeTree() end)
        if not ok then
            print(tree)
            return
        end
        local child = tree.Children[1]
        print(tree.Instance == screen, tree.ClassName, tree.Name, #tree.Children,
            child.Instance == frame, child.Name, child.AbsoluteSize, child.Visible)
    "#;
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    for core in [true, false] {
        let script = rt.world_mut().dom.create_by_name("Script").unwrap();
        let code = mlua::chunk::Compiler::new().compile(source).unwrap();
        rt.world_mut().bytecode.insert(
            script,
            Compiled {
                code: code.into(),
                core,
            },
        );
        assert!(rt.run_script(script));
    }
    let printed: Vec<String> = rt
        .take_log()
        .into_iter()
        .map(|entry| entry.message)
        .collect();
    assert_eq!(
        printed,
        [
            "true ScreenGui ServerGui 1 true Panel 100, 50 true",
            "Internal Permission is required for this feature."
        ]
    );
}

#[test]
fn a_core_name_that_does_not_cast() {
    let calls = r#"
        local sg = game:GetService("StarterGui")
        for _, name in { "SetCore", "GetCore" } do
            local ok, out
            local thread = task.spawn(function() ok, out = pcall(sg[name], sg, newproxy()) end)
            print(name, coroutine.status(thread), ok, out)
        end
    "#;
    for (client, expected) in [
        (
            true,
            [
                "SetCore dead false SetCore: nil has not been registered by the CoreScripts",
                "GetCore dead false GetCore: nil has not been registered by the CoreScripts",
            ],
        ),
        (
            false,
            ["SetCore dead true nil", "GetCore suspended nil nil"],
        ),
    ] {
        assert_eq!(run_with_player(client, calls, 1), expected);
    }
}
