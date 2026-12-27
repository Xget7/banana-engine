use crate::tests::*;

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
    let rt = crate::new(rook_dom::Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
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
