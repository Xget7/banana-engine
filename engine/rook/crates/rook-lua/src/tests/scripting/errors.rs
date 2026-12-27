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
