use crate::tests::*;

#[test]
fn errors_are_plain_strings() {
    expect(
        r#"
        local ok, e = pcall(function() return workspace.Nope end)
        print(ok, type(e), e)
        ok, e = pcall(function() Instance.new("Part").Size = "big" end)
        print(e)
        ok, e = pcall(function() Instance.new("NotAClass") end)
        print(e)
        ok, e = pcall(function() workspace.Parent = nil end)
        print(e)
        ok, e = pcall(function() game:GetService("DataStoreService").Parent = workspace end)
        print(e)
        ok, e = pcall(function() game:GetService("MemoryStoreService").Parent = nil end)
        print(e)
        "#,
        0,
        &[
            "false string Nope is not a valid member of Workspace \"Workspace\"",
            "Unable to assign property Size. Vector3 expected, got string",
            "Unable to create an Instance of type \"NotAClass\"",
            "The Parent property of Workspace is locked, current parent: Game, new parent NULL",
            "Cannot change Parent of type DataStoreService",
            "The Parent property of MemoryStoreService is locked, current parent: Game, new parent NULL",
        ],
    );
}

#[test]
fn uncaught_errors_report_with_stack() {
    let out = run("local x = nil\nprint(x.y)", 0);
    assert_eq!(out.len(), 1);
    assert!(
        out[0].starts_with("ERR Workspace.Script:2: attempt to index nil with 'y'"),
        "{out:?}"
    );
    assert!(
        out[0].contains("Stack Begin\nScript 'Workspace.Script', Line 2"),
        "{out:?}"
    );
}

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
fn instance_list_arguments_want_a_table() {
    expect(
        r#"
        local function try(object, method, ...)
            print(method, select(2, pcall(object[method], object, ...)))
        end
        local sheet = Instance.new("StyleSheet")
        try(sheet, "SetDerives")
        try(sheet, "SetDerives", nil)
        try(sheet, "SetDerives", "x")
        try(sheet, "SetDerives", { 5 })
        try(sheet, "SetStyleRules")
        try(sheet, "SetStyleRules", 5)
        "#,
        0,
        &[
            "SetDerives Argument 1 missing or nil",
            "SetDerives Expected table argument, got nil",
            "SetDerives Expected table argument, got string",
            "SetDerives Unable to cast value to Object",
            "SetStyleRules Argument 1 missing or nil",
            "SetStyleRules Expected table argument, got number",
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
fn string_arguments_take_every_kind_as_text() {
    expect(
        r#"
        local kinds = {
            true, {}, { 1 }, { a = 1 }, function() end, coroutine.create(function() end),
            buffer.create(1), Vector3.new(1, 2, 3), CFrame.new(1, 2, 3), Color3.new(1, 0, 0),
            Instance.new("Folder"), Enum.Material.Wood,
        }
        for _, value in kinds do
            local curve = Instance.new("MarkerCurve")
            curve:InsertMarkerAtTime(1, value)
            print(curve:GetMarkerAtIndex(1).Value)
        end
        "#,
        0,
        &[
            "true",
            "{}",
            "{}",
            "{}",
            "function",
            "nil",
            "buffer { Size = 1 }",
            "1, 2, 3",
            "1, 2, 3, 1, 0, 0, 0, 1, 0, 0, 0, 1",
            "1, 0, 0",
            "Instance",
            "Wood",
        ],
    );
}

#[test]
fn methods_written_against_the_lua_state_read_strings_the_same_way() {
    expect(
        r#"
        local part = Instance.new("Part")
        local folder = Instance.new("Folder")
        local CollectionService = game:GetService("CollectionService")
        local HttpService = game:GetService("HttpService")
        for _, value in { true, {}, function() end, Vector3.new(1, 2, 3), folder } do
            print(
                part:IsA(value),
                CollectionService:HasTag(part, value),
                folder:WaitForChild(value, 0),
                select(2, pcall(function() return folder:QueryDescendants(value) end))
            )
        end
        print(pcall(function() return folder:QueryDescendants() end))
        print(pcall(function() return folder:QueryDescendants({}) end))
        print(HttpService:JSONDecode(true), type(HttpService:JSONDecode({})))
        print(pcall(function() return HttpService:JSONDecode(print) end))
        "#,
        12,
        &[
            "false false nil Workspace.Script:11: invalid argument #2 (string expected, got boolean)",
            "false false nil Workspace.Script:11: invalid argument #2 (string expected, got table)",
            "false false nil Workspace.Script:11: invalid argument #2 (string expected, got function)",
            "false false nil Workspace.Script:11: invalid argument #2 (string expected, got Vector3)",
            "true false nil Workspace.Script:11: invalid argument #2 (string expected, got Instance)",
            "false Workspace.Script:14: missing argument #2 (string expected)",
            "false Workspace.Script:15: invalid argument #2 (string expected, got table)",
            "true table",
            "false Can't parse JSON",
        ],
    );
}

#[test]
fn array_and_dictionary_arguments_refuse_the_other_kind_of_table() {
    expect(
        r#"
        local path = Instance.new("Path2D")
        local query = Instance.new("StyleQuery")
        local sheet = Instance.new("StyleSheet")
        local function try(object, method, value)
            print(method, pcall(object[method], object, value))
        end
        try(path, "SetControlPoints", {})
        try(path, "SetControlPoints", { a = 1 })
        try(path, "SetControlPoints", { 1 })
        try(query, "SetConditions", {})
        try(query, "SetConditions", { a = 1 })
        try(query, "SetConditions", { 1 })
        try(sheet, "SetStyleRules", { a = 1 })
        try(sheet, "SetStyleRules", { 1 })
        "#,
        0,
        &[
            "SetControlPoints true",
            "SetControlPoints false Unable to cast Dictionary to Array",
            "SetControlPoints false Variant cast failed",
            "SetConditions true",
            "SetConditions true",
            "SetConditions false Unable to cast Array to Dictionary",
            "SetStyleRules true",
            "SetStyleRules false Unable to cast value to Object",
        ],
    );
}

#[test]
fn instance_lists_name_the_luau_type_they_got() {
    expect(
        r#"
        local sheet = Instance.new("StyleSheet")
        for _, value in { true, print, buffer.create(1), Vector3.zero, CFrame.new(), Instance.new("Folder"), Enum.Material.Wood } do
            print(select(2, pcall(sheet.SetStyleRules, sheet, value)))
        end
        print(select(2, pcall(sheet.SetStyleRules, sheet, coroutine.create(print))))
        "#,
        0,
        &[
            "Expected table argument, got boolean",
            "Expected table argument, got function",
            "Expected table argument, got buffer",
            "Expected table argument, got vector",
            "Expected table argument, got userdata",
            "Expected table argument, got userdata",
            "Expected table argument, got userdata",
            "Expected table argument, got thread",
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
fn a_class_argument_reads_a_bare_userdata_as_null_and_some_members_name_the_class() {
    expect(
        r#"
        local function try(object, method, ...)
            print(method, select(2, pcall(object[method], object, ...)))
        end
        local folder = Instance.new("Folder")
        try(workspace, "IsDescendantOf", newproxy())
        try(Instance.new("Humanoid"), "ApplyDescription", newproxy())
        try(game:GetService("GamePassService"), "PlayerHasPass", folder, 0)
        try(game:GetService("SocialService"), "PromptLinkSharing", newproxy())
        try(game:GetService("GenerationService"), "GenerateMeshAsync", {}, folder, {})
        "#,
        0,
        &[
            "IsDescendantOf true",
            "ApplyDescription Argument 1 is invalid: expected 'HumanoidDescription' instance type",
            "PlayerHasPass Argument 1 is invalid: expected 'Player' instance type",
            "PromptLinkSharing Argument 1 is invalid: expected 'Player' instance type",
            "GenerateMeshAsync Argument 2 is invalid: expected 'Player' instance type",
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

#[test]
fn a_bare_userdata_is_null_to_the_casts_written_outside_the_argument_reader() {
    expect(
        r#"
        local tweens = game:GetService("TweenService")
        print(select(2, pcall(tweens.GetValue, tweens, newproxy(), Enum.EasingStyle.Linear, Enum.EasingDirection.In)))
        local camera = workspace.CurrentCamera or Instance.new("Camera")
        print(select(2, pcall(camera.GetPartsObscuringTarget, camera, newproxy(), {})))
        local frame = Instance.new("Frame")
        print(select(2, pcall(frame.TweenPosition, frame, newproxy())))
        "#,
        0,
        &[
            "Unable to cast null to float",
            "Unable to cast null to Array",
            "Unable to cast null to UDim2",
        ],
    );
}

#[test]
fn a_wrong_type_names_a_rect_and_a_parent_as_studio_does() {
    expect(
        r#"
        local function try(f) print(select(2, pcall(f))) end
        try(function() Instance.new("ImageLabel").SliceCenter = "x" end)
        try(function() Instance.new("Folder").Parent = 5 end)
        "#,
        0,
        &[
            "Unable to assign property SliceCenter. Rect2D expected, got string",
            "invalid argument #3 (Instance expected, got number)",
        ],
    );
}

#[test]
fn an_attribute_name_with_an_illegal_character_names_it() {
    expect(
        r#"
        print(select(2, pcall(function() Instance.new("Folder"):SetAttribute({}, 5) end)))
        "#,
        0,
        &[r#"Attribute name contains illegal character '{' ("{}")"#],
    );
}
