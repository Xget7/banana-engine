use crate::tests::*;

#[test]
fn engine_calls_pass_results_and_errors_through() {
    // No results, several results, a callback's results (the shim calls it
    // from Lua), instance arrays, and string errors from `inst.Key` both ways.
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
fn method_arguments_cast_to_their_declared_types() {
    expect(
        r#"
        local function try(object, method, ...)
            local ok, e = pcall(object[method], object, ...)
            print(method, ok, ok or e)
        end
        local part = Instance.new("Part")
        local filter = Instance.new("AudioFilter")
        local emitter = Instance.new("ParticleEmitter")
        local attachment = Instance.new("Attachment")
        local path = Instance.new("Path2D")
        local detector = Instance.new("UIDragDetector")
        local sensor = Instance.new("FluidForceSensor", part)
        try(filter, "GetGainAt", "x")
        try(filter, "GetGainAt", {})
        try(emitter, "Emit", "x")
        try(emitter, "Emit", {})
        try(attachment, "SetAxis", "x")
        try(attachment, "SetSecondaryAxis", true)
        try(path, "SetControlPoints", 5)
        try(path, "SetControlPoints")
        try(path, "GetPositionOnCurve", "x")
        try(detector, "SetDragStyleFunction", "x")
        try(detector, "AddConstraintFunction", "x", function() end)
        try(detector, "AddConstraintFunction", 1, "x")
        try(sensor, "EvaluateAsync", Vector3.zero, Vector3.zero, Vector3.zero)
        try(game:GetService("ReflectionService"), "GetClasses", "x")
        try(game:GetService("SharedTableRegistry"), "SetSharedTable", "a", 5)
        "#,
        0,
        &[
            "GetGainAt false Unable to cast string to float",
            "GetGainAt false Unable to cast Array to float",
            "Emit false Unable to cast string to int",
            "Emit false Unable to cast Array to int",
            "SetAxis false Unable to cast string to Vector3",
            "SetSecondaryAxis false Unable to cast bool to Vector3",
            "SetControlPoints false Unable to cast double to Array",
            "SetControlPoints false Argument 1 missing or nil",
            "GetPositionOnCurve false Unable to cast string to float",
            "SetDragStyleFunction false Unable to cast string to Function",
            "AddConstraintFunction false Unable to cast string to int",
            "AddConstraintFunction false Unable to cast string to Function",
            "EvaluateAsync false Unable to cast Vector3 to CoordinateFrame",
            "GetClasses false Unable to cast string to Dictionary",
            "SetSharedTable false Unable to cast double to SharedTable",
        ],
    );
}

#[test]
fn a_method_name_casts_to_the_type_its_own_class_declares() {
    expect(
        r#"
        local function try(object, method, ...)
            print(object.ClassName, select(2, pcall(object[method], object, ...)))
        end
        try(game:GetService("ContextActionService"), "SetPosition", "action", "x")
        local mesh = game:GetService("AssetService"):CreateEditableMesh()
        try(mesh, "SetPosition", 1, "x")
        try(mesh, "SetPosition", "x", Vector3.zero)
        "#,
        0,
        &[
            "ContextActionService Unable to cast string to UDim2",
            "EditableMesh Unable to cast string to Vector3",
            "EditableMesh Unable to cast string to int64",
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

#[test]
fn members_with_their_own_text_keep_it() {
    expect(
        r#"
        local function try(fn) print(select(2, pcall(fn))) end
        local model = Instance.new("Model")
        local folder = Instance.new("Folder")
        try(function() model:AddPersistentPlayer(coroutine.create(print)) end)
        try(function() model:AddPersistentPlayer(folder) end)
        local mesh = game:GetService("AssetService"):CreateEditableMesh()
        try(function() mesh:GetPosition(true) end)
        try(function() Instance.new("StyleSheet"):InsertStyleRule(folder) end)
        try(function() Random.new(1):NextInteger("x", 2) end)
        "#,
        0,
        &[
            "PersistentPerPlayer player not specified.",
            "PersistentPerPlayer player not specified.",
            "Unexpected EditableMesh id type. Expected Vertex id, received value that doesn't appear to be an id",
            "InsertStyleRule(): Expected StyleRule, got nil",
            "Workspace.Script:10: invalid argument #2 (number expected, got string)",
        ],
    );
}
