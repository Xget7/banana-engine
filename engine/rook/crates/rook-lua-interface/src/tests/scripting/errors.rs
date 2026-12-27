use crate::tests::*;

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
