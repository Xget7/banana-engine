use crate::tests::*;

#[test]
fn localization_table_entry_methods() {
    expect(
        r#"
        local t = Instance.new("LocalizationTable")
        t.Name = "T"
        t.SourceLocaleId = "en-us"
        local function dump(label)
            local out = {}
            for _, e in ipairs(t:GetEntries()) do
                local locales = {}
                for k, v in pairs(e.Values) do table.insert(locales, k .. "=" .. v) end
                table.sort(locales)
                table.insert(out, table.concat({ e.Key, e.Source, e.Context, e.Example }, "|") .. "|" .. table.concat(locales, ","))
            end
            print(label, #out, table.concat(out, " / "))
        end
        local function q(s) return "[" .. s .. "]" end
        local function attempt(label, f)
            local ok, err = pcall(f)
            print(label, ok and "ok" or ("err " .. tostring(err)))
        end
        t:SetEntryValue("k1", "", "", "en-us", "Hello")
        dump("create")
        t:SetEntryValue("k1", "", "", "FR-fr", "Bonjour")
        dump("value")
        print("string", q(t:GetString("fr-fr", "k1")), q(t:GetString("de-de", "k1")))
        t:SetEntrySource("k1", "", "", "Hi")
        print("fallback", q(t:GetString("de-de", "k1")), q(t:GetString("fr", "k1")))
        t:SetEntryContext("k1", "Hi", "", "Screen.Frame")
        t:SetEntryExample("k1", "Hi", "Screen.Frame", "ex {1}")
        dump("metadata")
        t:SetEntryKey("k1", "Hi", "Screen.Frame", "key1")
        t:SetEntryValue("key1", "Hi", "Screen.Frame", "de-de", "Hallo")
        dump("rename")
        t:RemoveEntryValue("key1", "Hi", "Screen.Frame", "DE-DE")
        dump("remove value")
        t:SetEntryValue("key1", "Hi", "Screen.Frame", "de-de", "Hallo")
        t:RemoveTargetLocale("de-DE")
        dump("remove locale")
        t:SetEntry("legacy", "en-us", "Legacy")
        dump("legacy source")
        t:SetEntry("legacy", "fr-fr", "Heritage")
        dump("legacy value")
        t:RemoveKey("legacy")
        dump("remove key")
        local before = t:GetContents()
        t:SetEntryKey("key1", "Hi", "Screen.Frame", "key1")
        t:SetEntrySource("key1", "Hi", "Screen.Frame", "Hi")
        print("noop", t:GetContents() == before)
        attempt("empty", function() t:SetEntryValue("", "", "", "en-us", "x") end)
        attempt("open", function() t:SetEntryValue("k2", "", "", "en-us", "bad {") end)
        attempt("close", function() t:SetEntryValue("k2", "", "", "en-us", "bad }") end)
        attempt("empty param", function() t:SetEntryValue("k2", "", "", "en-us", "bad {}") end)
        attempt("valid param", function() t:SetEntryValue("k2", "", "", "en-us", "ok {1:translate}") end)
        print("formatted", t:GetTranslator("en-us"):FormatByKey("k2", { "X" }))
        attempt("missing", function() t:SetEntryValue() end)
        attempt("bad type", function() t:RemoveEntry({}) end)
        attempt("silent", function() t:RemoveEntry("nope", "", "") end)
        local frame = Instance.new("Frame")
        attempt("wrong class", function() frame:RemoveEntry("", "", "") end)
        attempt("dotted", function() t.RemoveEntry("", "") end)
        local c = Instance.new("LocalizationTable")
        c:SetEntryValue("a", "", "", "en-us", "A")
        c:SetEntryValue("b", "", "", "en-us", "B")
        attempt("key conflict", function() c:SetEntryKey("b", "", "", "a") end)
        attempt("key create conflict", function() c:SetEntryKey("", "new", "nc", "a") end)
        c:SetEntryValue("", "one", "same", "en-us", "1")
        c:SetEntryValue("", "two", "same", "en-us", "2")
        attempt("source conflict", function() c:SetEntrySource("", "one", "same", "two") end)
        c:SetEntryValue("", "ctx", "x", "en-us", "1")
        c:SetEntryValue("", "ctx", "y", "en-us", "2")
        attempt("context conflict", function() c:SetEntryContext("", "ctx", "x", "y") end)
        local empty = Instance.new("LocalizationTable")
        empty:SetEntryValue("gone", "", "", "en-us", "")
        print("empty remove", #empty:GetEntries())
        local t1 = Instance.new("LocalizationTable")
        local t2 = Instance.new("LocalizationTable")
        t1:SetEntryValue("iso", "", "", "en-us", "One")
        print("isolation", #t2:GetEntries(), t1:GetEntries()[1].Values["en-us"])
        local got = t1:GetEntries()
        got[1].Key = "changed"
        got[1].Values["en-us"] = "Changed"
        print("fresh", t1:GetEntries()[1].Key, t1:GetEntries()[1].Values["en-us"])
        "#,
        1,
        &[
            "create 1 k1||||en-us=Hello",
            "value 1 k1||||en-us=Hello,fr-fr=Bonjour",
            "string [Bonjour] []",
            "fallback [Hi] [Bonjour]",
            "metadata 1 k1|Hi|Screen.Frame|ex {1}|en-us=Hello,fr-fr=Bonjour",
            "rename 1 key1|Hi|Screen.Frame|ex {1}|de-de=Hallo,en-us=Hello,fr-fr=Bonjour",
            "remove value 1 key1|Hi|Screen.Frame|ex {1}|en-us=Hello,fr-fr=Bonjour",
            "remove locale 1 key1|Hi|Screen.Frame|ex {1}|en-us=Hello,fr-fr=Bonjour",
            "legacy source 2 key1|Hi|Screen.Frame|ex {1}|en-us=Hello,fr-fr=Bonjour / legacy|Legacy|||en-us=Legacy",
            "legacy value 2 key1|Hi|Screen.Frame|ex {1}|en-us=Hello,fr-fr=Bonjour / legacy|Legacy|||en-us=Legacy,fr-fr=Heritage",
            "remove key 1 key1|Hi|Screen.Frame|ex {1}|en-us=Hello,fr-fr=Bonjour",
            "noop true",
            "empty err LocalizationTable:SetEntryValue: cannot create an entry with an empty key and source",
            "open err LocalizationTable:SetEntryValue: invalid format string 'bad {'",
            "close err LocalizationTable:SetEntryValue: invalid format string 'bad }'",
            "empty param err LocalizationTable:SetEntryValue: invalid format string 'bad {}'",
            "valid param ok",
            "formatted ok X",
            "missing err Argument 1 missing or nil",
            "bad type err invalid argument #1 to 'RemoveEntry' (string expected, got table)",
            "silent ok",
            "wrong class err RemoveEntry is not a valid member of Frame \"Frame\"",
            "dotted err Expected ':' not '.' calling member function RemoveEntry",
            "key conflict err LocalizationTable:SetEntryKey: an entry with this key, source and context already exists",
            "key create conflict err LocalizationTable:SetEntryKey: an entry with this key, source and context already exists",
            "source conflict err LocalizationTable:SetEntrySource: an entry with this key, source and context already exists",
            "context conflict err LocalizationTable:SetEntryContext: an entry with this key, source and context already exists",
            "empty remove 0",
            "isolation 0 One",
            "fresh iso One",
        ],
    );
}
