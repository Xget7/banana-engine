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
