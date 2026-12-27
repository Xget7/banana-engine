use crate::tests::*;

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
