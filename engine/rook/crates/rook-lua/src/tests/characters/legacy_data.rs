use crate::tests::*;

#[test]
fn legacy_player_data_calls_check_arguments_and_keep_nothing() {
    expect_with_player(
        r#"
        local player = game:GetService("Players"):GetPlayers()[1]
        local function row(name, ...)
            local result = table.pack(pcall(player[name], player, ...))
            local out = { name }
            for i = 2, result.n do
                out[#out + 1] = tostring(result[i])
            end
            if not result[1] then
                out[2] = (string.gsub(out[2], "^[^%s]+:%d+: ", ""))
            end
            print(table.concat(out, " "))
        end
        print(player.DataReady, player:WaitForDataReady(), player:waitForDataReady(1), player.DataReady)
        for _, case in {
            { "Boolean", true }, { "Number", 5 }, { "String", "abc" }, { "Instance", workspace },
        } do
            local kind, value = case[1], case[2]
            row("Save" .. kind, "k", value)
            row("Load" .. kind, "k")
            row("save" .. kind, {}, value)
            row("load" .. kind, false)
            row("Save" .. kind)
            row("Save" .. kind, nil, value)
            row("Save" .. kind, "k")
            row("Load" .. kind, nil)
        end
        row("SaveInstance", "k", nil)
        row("SaveBoolean", "k", nil)
        row("SaveBoolean", "k", 5)
        row("SaveBoolean", "k", "12")
        row("SaveBoolean", "k", {})
        row("SaveNumber", "k", "12")
        row("SaveNumber", "k", false)
        row("SaveNumber", "k", "text")
        row("SaveNumber", "k", workspace)
        row("SaveString", "k", workspace)
        row("SaveString", "k", {})
        row("SaveInstance", "k", 5)
        "#,
        0,
        &[
            "false true true false",
            "SaveBoolean",
            "LoadBoolean false",
            "saveBoolean",
            "loadBoolean false",
            "SaveBoolean Argument 1 missing or nil",
            "SaveBoolean Argument 1 missing or nil",
            "SaveBoolean Argument 2 missing or nil",
            "LoadBoolean Argument 1 missing or nil",
            "SaveNumber",
            "LoadNumber 0",
            "saveNumber",
            "loadNumber 0",
            "SaveNumber Argument 1 missing or nil",
            "SaveNumber Argument 1 missing or nil",
            "SaveNumber Argument 2 missing or nil",
            "LoadNumber Argument 1 missing or nil",
            "SaveString",
            "LoadString ",
            "saveString",
            "loadString ",
            "SaveString Argument 1 missing or nil",
            "SaveString Argument 1 missing or nil",
            "SaveString Argument 2 missing or nil",
            "LoadString Argument 1 missing or nil",
            "SaveInstance",
            "LoadInstance nil",
            "saveInstance",
            "loadInstance nil",
            "SaveInstance Argument 1 missing or nil",
            "SaveInstance Argument 1 missing or nil",
            "SaveInstance Argument 2 missing or nil",
            "LoadInstance Argument 1 missing or nil",
            "SaveInstance",
            "SaveBoolean Argument 2 missing or nil",
            "SaveBoolean",
            "SaveBoolean Unable to cast string to bool",
            "SaveBoolean Unable to cast Array to bool",
            "SaveNumber",
            "SaveNumber",
            "SaveNumber Unable to cast string to double",
            "SaveNumber Unable to cast Instance to double",
            "SaveString",
            "SaveString",
            "SaveInstance Unable to cast value to Object",
        ],
    );
}
