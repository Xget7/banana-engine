use crate::tests::api::*;

#[test]
fn method_arguments_convert_as_the_reflection_layer_does() {
    expect(
        r#"
        local filter = Instance.new("AudioFilter")
        print(filter:GetGainAt(true) == filter:GetGainAt(1), filter:GetGainAt(false) == filter:GetGainAt(0))
        print(pcall(function() Instance.new("ParticleEmitter"):Emit(true) end))
        print(pcall(function() return #Instance.new("AudioPlayer"):GetConnectedWires({}) end))
        print(pcall(function() Instance.new("WireframeHandleAdornment"):AddText(Vector3.zero, true) end))
        local description = Instance.new("HumanoidDescription")
        print(pcall(function() return #description:GetAccessories(1) end))
        print(pcall(function() return #description:GetAccessories("true") end))
        print(pcall(function() return #description:GetAccessories("x") end))
        print(pcall(function() game:GetService("TextService"):GetFamilyInfoAsync(5) end))
        "#,
        0,
        &[
            "true true",
            "true",
            "true 0",
            "true",
            "true 0",
            "true 0",
            "false Unable to cast string to bool",
            "false Unable to cast double to ContentId",
        ],
    );
}

#[test]
fn conversions_studio_accepts_run() {
    expect(
        r#"
        local thread = coroutine.create(print)
        print(pcall(function() Instance.new("UIDragDetector"):SetDragStyleFunction(thread) end))
        print(#Instance.new("HumanoidDescription"):GetAccessories("True"))
        print(game:GetService("Players"):GetPlayerByUserId(true))
        print(pcall(function() Instance.new("WrapDeformer"):SetCageMeshContent(5, CFrame.identity) end))
        print(Color3.new():Lerp(Color3.new(1, 1, 1), true))
        "#,
        0,
        &["true", "0", "nil", "true", "1, 1, 1"],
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
