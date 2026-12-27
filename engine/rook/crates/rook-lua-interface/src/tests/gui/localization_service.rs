use crate::tests::*;

#[test]
fn localization_service_table_entries_and_country_region() {
    let out = run_with_player(
        false,
        r#"
        local ls = game:GetService("LocalizationService")
        local ReplicatedStorage = game:GetService("ReplicatedStorage")
        local function entry(key, source)
            return { Key = key, Source = source, Context = "", Values = { ["en-us"] = source .. "!" } }
        end
        local function order(result)
            local out = {}
            for _, entries in ipairs(result) do
                local keys = {}
                for _, e in ipairs(entries) do
                    table.insert(keys, e.Key .. ":" .. e.Source .. ":" .. tostring(e.Values["en-us"]))
                end
                table.sort(keys)
                table.insert(out, table.concat(keys, "+"))
            end
            return #result, table.concat(out, "|")
        end
        local top = Instance.new("LocalizationTable")
        top.Name = "Top"
        top:SetEntries({ entry("top", "Top") })
        local child = Instance.new("LocalizationTable")
        child.Name = "Child"
        child:SetEntries({ entry("child", "Child") })
        child.Parent = top
        local leaf = Instance.new("LocalizationTable")
        leaf.Name = "Leaf"
        leaf:SetEntries({ entry("leaf", "Leaf") })
        leaf.Parent = child
        top.Parent = ls
        local side = Instance.new("LocalizationTable")
        side.Name = "Side"
        side:SetEntries({ entry("side", "Side") })
        side.Parent = ls
        local root_base = Instance.new("LocalizationTable")
        root_base.Name = "RootBase"
        root_base:SetEntries({ entry("rootbase", "RootBase") })
        local root_mid = Instance.new("LocalizationTable")
        root_mid.Name = "RootMid"
        root_mid:SetEntries({ entry("rootmid", "RootMid") })
        root_mid.Parent = root_base
        local root_leaf = Instance.new("LocalizationTable")
        root_leaf.Name = "RootLeaf"
        root_leaf:SetEntries({ entry("rootleaf", "RootLeaf") })
        root_leaf.Parent = root_mid
        root_base.Parent = ReplicatedStorage
        local screen_root = Instance.new("LocalizationTable")
        screen_root.Name = "ScreenRoot"
        screen_root:SetEntries({ entry("screenroot", "ScreenRoot") })
        local screen = Instance.new("ScreenGui")
        screen.RootLocalizationTable = screen_root
        local frame = Instance.new("Frame")
        frame.RootLocalizationTable = root_leaf
        frame.Parent = screen
        local element = Instance.new("TextLabel")
        element.Parent = frame
        local direct = Instance.new("TextLabel")
        direct.Parent = screen
        local service = "leaf:Leaf:Leaf!|child:Child:Child!|top:Top:Top!|side:Side:Side!|"
        local with_root = "rootleaf:RootLeaf:RootLeaf!|rootmid:RootMid:RootMid!|rootbase:RootBase:RootBase!|" .. service
        local screen_only = "screenroot:ScreenRoot:ScreenRoot!|" .. service
        local n, text = order(ls:GetTableEntries())
        print("service", n, text == service, text)
        n, text = order(ls:GetTableEntries(nil))
        print("nil", n, text == service)
        n, text = order(ls:GetTableEntries(element))
        print("element", n, text == with_root)
        n, text = order(ls:GetTableEntries(direct))
        print("screen", n, text == screen_only)
        frame.RootLocalizationTable = nil
        n, text = order(ls:GetTableEntries(element))
        print("fallback", n, text == screen_only)
        screen.RootLocalizationTable = nil
        n, text = order(ls:GetTableEntries(element))
        print("service only", n, text == service)
        child:SetEntries({ entry("child2", "Child2") })
        n, text = order(ls:GetTableEntries(element))
        print("updated", text:find("child2:Child2:Child2!", 1, true) ~= nil, text:find("child:Child:", 1, true) == nil)
        local function attempt(label, f)
            local ok, err = pcall(f)
            print(label, ok and "ok" or tostring(err))
        end
        attempt("bad arg", function() ls:GetTableEntries(5) end)
        attempt("wrong class", function() return frame:GetTableEntries() end)
        attempt("dotted", function() return ls.GetTableEntries() end)
        local player = shared.player
        print("country", ls:GetCountryRegionForPlayerAsync(player))
        attempt("country missing", function() ls:GetCountryRegionForPlayerAsync() end)
        attempt("country nil", function() ls:GetCountryRegionForPlayerAsync(nil) end)
        attempt("country bad", function() ls:GetCountryRegionForPlayerAsync("x") end)
        attempt("country frame", function() ls:GetCountryRegionForPlayerAsync(frame) end)
        attempt("country wrong class", function() frame:GetCountryRegionForPlayerAsync(player) end)
        attempt("country dotted", function() return ls.GetCountryRegionForPlayerAsync(player) end)
        "#,
        1,
    );
    assert_eq!(
        out,
        [
            "service 5 true leaf:Leaf:Leaf!|child:Child:Child!|top:Top:Top!|side:Side:Side!|",
            "nil 5 true",
            "element 8 true",
            "screen 6 true",
            "fallback 6 true",
            "service only 5 true",
            "updated true true",
            "bad arg Unable to cast value to Object",
            "wrong class GetTableEntries is not a valid member of Frame \"ScreenGui.Frame\"",
            "dotted Expected ':' not '.' calling member function GetTableEntries",
            "country XX",
            "country missing Argument 1 missing or nil",
            "country nil Argument 1 missing or nil",
            "country bad Unable to cast value to Object",
            "country frame Instance was not a player",
            "country wrong class GetCountryRegionForPlayerAsync is not a valid member of Frame \"ScreenGui.Frame\"",
            "country dotted Expected ':' not '.' calling member function GetCountryRegionForPlayerAsync",
        ]
    );
}

#[test]
fn translator_calls_refuse_what_studio_refuses() {
    let out = run_with_player(
        true,
        r#"
        local ls = game:GetService("LocalizationService")
        for _, row in {
            { "player", function() return ls:GetTranslatorForPlayer() end },
            { "player cast", function() return ls:GetTranslatorForPlayer(newproxy()) end },
            { "async", function() return ls:GetTranslatorForPlayerAsync() end },
            { "async cast", function() return ls:GetTranslatorForPlayerAsync(newproxy()) end },
            { "key", function() return ls:GetTranslatorForPlayer(shared.player):FormatByKey("k") end },
        } do
            print(row[1], select(2, pcall(row[2])))
        end
        local waiting = task.spawn(function() ls:GetTranslatorForLocaleAsync(newproxy()) end)
        print("locale cast", coroutine.status(waiting))
        "#,
        3,
    );
    assert_eq!(
        out,
        [
            "player Argument 1 missing or nil",
            "player cast Player cannot be nil",
            "async Argument 1 missing or nil",
            "async cast Argument 1 is invalid: expected 'Instance' instance type",
            "key Key k not found for locale en-us",
            "locale cast suspended",
        ]
    );
}

#[test]
fn a_table_of_contents_that_is_not_a_list_is_refused_in_studio_words() {
    expect(
        r#"
        local words = Instance.new("LocalizationTable")
        print(select(2, pcall(function() words:SetEntries(5) end)))
        print(select(2, pcall(function() words:SetContents({}) end)))
        "#,
        0,
        &["entries was not an array.", "Root is not an array"],
    );
}

#[test]
fn translating_for_something_that_is_not_an_instance_is_refused() {
    expect(
        r#"
        local translator = Instance.new("LocalizationTable"):GetTranslator("es")
        print(pcall(function() return translator:Translate(5, "Five") end))
        print(translator:Translate(workspace, "Five"))
        "#,
        0,
        &["false Unable to cast value to Object", "Five"],
    );
}
