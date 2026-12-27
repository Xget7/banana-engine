use crate::tests::*;

#[test]
fn engine_calls_pass_results_and_errors_through() {
    expect(
        r##"
        local m = Instance.new("Model")
        local p = Instance.new("Part")
        p.Parent = m
        print(select("#", m:GetBoundingBox()), select("#", Instance.new("Folder"):Destroy()), select("#", warn()))
        local f = Instance.new("BindableFunction")
        f.OnInvoke = function(a, b) return b, a, nil end
        print(select("#", f:Invoke(1, 2)), f:Invoke(1, 2))
        local kids = m:GetChildren()
        print(#kids, kids[1] == p, m:GetChildren()[1] == kids[1])
        print(pcall(function() return m.Nope end))
        print(pcall(function() m.Nope = 1 end))
        print(pcall(function() return m[1] end))
        print(m["Part"] == p, rawequal(m.Destroy, p.Destroy))
        "##,
        0,
        &[
            "WARN ",
            "2 0 0",
            "3 2 1 nil",
            "1 true true",
            "false Nope is not a valid member of Model \"Model\"",
            "false Nope is not a valid member of Model \"Model\"",
            "false 1 is not a valid member of Model \"Model\"",
            "true true",
        ],
    );
}

#[test]
fn casts_name_each_kind_of_value_as_studio_does() {
    expect(
        r#"
        local filter = Instance.new("AudioFilter")
        local kinds = {
            { "boolean", true }, { "empty", {} }, { "array", { 1 } }, { "dictionary", { a = 1 } },
            { "function", function() end }, { "thread", coroutine.create(function() end) },
            { "buffer", buffer.create(1) }, { "vector", Vector3.new(1, 2, 3) },
            { "cframe", CFrame.new(1, 2, 3) }, { "color", Color3.new(1, 0, 0) },
            { "instance", Instance.new("Folder") }, { "enum", Enum.Material.Wood },
            { "proxy", newproxy() },
        }
        for _, kind in kinds do
            print(kind[1], select(2, pcall(workspace.Raycast, workspace, Vector3.zero, Vector3.zero, kind[2])))
        end
        print(pcall(filter.GetGainAt, filter, function() end))
        print(pcall(filter.GetGainAt, filter, coroutine.create(function() end)))
        print(pcall(filter.GetGainAt, filter, CFrame.new()))
        "#,
        0,
        &[
            "boolean Unable to cast bool to RaycastParams",
            "empty Unable to cast Array to RaycastParams",
            "array Unable to cast Array to RaycastParams",
            "dictionary Unable to cast Dictionary to RaycastParams",
            "function Unable to cast Function to RaycastParams",
            "thread Unable to cast null to RaycastParams",
            "buffer Unable to cast buffer to RaycastParams",
            "vector Unable to cast Vector3 to RaycastParams",
            "cframe Unable to cast CoordinateFrame to RaycastParams",
            "color Unable to cast Color3 to RaycastParams",
            "instance Unable to cast Instance to RaycastParams",
            "enum Unable to cast Material to RaycastParams",
            "proxy Unable to cast null to RaycastParams",
            "false Unable to cast Function to float",
            "false Unable to cast null to float",
            "false Unable to cast CoordinateFrame to float",
        ],
    );
}
