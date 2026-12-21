use crate::tests::*;

const HIDDEN_NAMES: &str = r#"
        local m = Instance.new("Motor6D")
        for _, name in {"ChildName", "ParentName"} do
            print(name, pcall(function() return m[name] end))
        end
        m.Part0 = Instance.new("Part")
        m.Part1 = Instance.new("Part")
        for _, name in {"ChildName", "ParentName"} do
            print(name, (pcall(function() return m[name] end)))
            local child = Instance.new("Folder", m)
            child.Name = name
            print(m[name] == child, (pcall(function() m[name] = "Probe" end)),
                (pcall(function() m:GetPropertyChangedSignal(name) end)))
            child:Destroy()
            print((pcall(function() return m[name] end)))
        end
        print(m.Name, typeof(m:GetPropertyChangedSignal("Name")),
            (pcall(function() return m.EnableSkinning end)))
        "#;

const HIDDEN_NAMES_LINES: [&str; 9] = [
    r#"ChildName false ChildName is not a valid member of Motor6D "Motor6D""#,
    r#"ParentName false ParentName is not a valid member of Motor6D "Motor6D""#,
    "ChildName false",
    "true false false",
    "false",
    "ParentName false",
    "true false false",
    "false",
    "Motor6D RBXScriptSignal false",
];

#[test]
fn motor6d_hidden_names_allow_named_children() {
    expect(HIDDEN_NAMES, 0, &HIDDEN_NAMES_LINES);
}

#[test]
fn motor6d_hidden_names_match_on_server_and_client() {
    for client in [false, true] {
        let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        rt.world_mut().is_client = client;
        rt.run_source("Workspace.Script", HIDDEN_NAMES, None)
            .unwrap();
        assert_eq!(finish(&rt, 0), HIDDEN_NAMES_LINES, "client={client}");
    }
}
