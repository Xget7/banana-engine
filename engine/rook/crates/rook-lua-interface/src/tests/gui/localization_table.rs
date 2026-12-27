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
        local function read(label, locale, key)
            local ok, value = pcall(function() return t:GetString(locale, key) end)
            print(label, ok and q(value) or tostring(value))
        end
        t:SetEntryValue("k1", "", "", "en-us", "Hello")
        dump("create")
        t:SetEntryValue("k1", "", "", "FR-fr", "Bonjour")
        dump("value")
        read("string", "fr-fr", "k1")
        read("string case", "FR-FR", "k1")
        read("string underscore", "fr_FR", "k1")
        read("string missing locale", "de-de", "k1")
        read("string language", "fr", "k1")
        read("string missing key", "fr-fr", "nope")
        read("string key case", "fr-fr", "K1")
        t:SetEntrySource("k1", "", "", "Hi")
        print("translator", q(t:GetTranslator("en-gb"):FormatByKey("k1")), q(t:GetTranslator("fr"):FormatByKey("k1")))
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
        dump("remove locale case")
        t:RemoveTargetLocale("de-de")
        dump("remove locale exact")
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
        attempt("contents shape", function() t:SetContents('[{"Key":"k","Values":{}}]') end)
        attempt("contents syntax", function() t:SetContents("not json") end)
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
            "string [Bonjour]",
            "string case [Bonjour]",
            "string underscore [Bonjour]",
            "string missing locale LocalizationTable entry with key \"k1\" does not contain locale \"de-de\"",
            "string language LocalizationTable entry with key \"k1\" does not contain locale \"fr\"",
            "string missing key LocalizationTable does not contain key \"nope\"",
            "string key case LocalizationTable does not contain key \"K1\"",
            "translator [Hello] [Bonjour]",
            "metadata 1 k1|Hi|Screen.Frame|ex {1}|en-us=Hello,fr-fr=Bonjour",
            "rename 1 key1|Hi|Screen.Frame|ex {1}|de-de=Hallo,en-us=Hello,fr-fr=Bonjour",
            "remove value 1 key1|Hi|Screen.Frame|ex {1}|en-us=Hello,fr-fr=Bonjour",
            "remove locale case 1 key1|Hi|Screen.Frame|ex {1}|de-de=Hallo,en-us=Hello,fr-fr=Bonjour",
            "remove locale exact 1 key1|Hi|Screen.Frame|ex {1}|en-us=Hello,fr-fr=Bonjour",
            "legacy source 2 key1|Hi|Screen.Frame|ex {1}|en-us=Hello,fr-fr=Bonjour / legacy|Legacy|||en-us=Legacy",
            "legacy value 2 key1|Hi|Screen.Frame|ex {1}|en-us=Hello,fr-fr=Bonjour / legacy|Legacy|||en-us=Legacy,fr-fr=Heritage",
            "remove key 1 key1|Hi|Screen.Frame|ex {1}|en-us=Hello,fr-fr=Bonjour",
            "noop true",
            "empty err Cannot create entry with empty source text and no key.",
            "open err Incomplete parameter or unescaped '{' at end of string.",
            "close err Unescaped '}' at end of string, not part of a parameter token.",
            "empty param err Empty parameter token at [5]",
            "valid param ok",
            "formatted ok X",
            "missing err Argument 1 missing or nil",
            "bad type err Argument 2 missing or nil",
            "silent ok",
            "contents shape err Entry does not have \"values\"",
            "contents syntax err JSON parse error: Unspecific syntax error.",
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

#[test]
fn localization_table_get_string_uses_an_exact_locale() {
    expect(
        r#"
        local t = Instance.new("LocalizationTable")
        t:SetEntries({{ Key = "greet", Source = "Hello", Values = { ["fr-fr"] = "Bonjour", es = "Hola" } }})
        local function read(label, locale, key)
            local ok, value = pcall(function() return t:GetString(locale, key) end)
            print(label, ok and ("[" .. value .. "]") or tostring(value))
        end
        for _, locale in { "fr-fr", "fr", "fr-ca", "FR-FR", "fr_FR", "es", "es-es", "de", "en-us", "" } do
            read("[" .. locale .. "] greet", locale, "greet")
        end
        read("missing key", "fr-fr", "missing")
        read("empty key", "fr-fr", "")
        read("key case", "fr-fr", "Greet")
        local pt = Instance.new("LocalizationTable")
        pt:SetEntries({{ Key = "Item", Source = "Item", Values = { ["pt-br"] = "Teste", ["en-us"] = "Thing" } }})
        local function lookup(label, locale, key)
            local ok, value = pcall(function() return pt:GetString(locale, key) end)
            print(label, ok and ("[" .. value .. "]") or tostring(value))
        end
        for _, locale in { "pt-BR", "pt", "pt_br", "en-us", "en", "EN-US" } do
            lookup("[" .. locale .. "] Item", locale, "Item")
        end
        lookup("item case", "pt-BR", "item")
        "#,
        1,
        &[
            "[fr-fr] greet [Bonjour]",
            "[fr] greet LocalizationTable entry with key \"greet\" does not contain locale \"fr\"",
            "[fr-ca] greet LocalizationTable entry with key \"greet\" does not contain locale \"fr-ca\"",
            "[FR-FR] greet [Bonjour]",
            "[fr_FR] greet [Bonjour]",
            "[es] greet [Hola]",
            "[es-es] greet LocalizationTable entry with key \"greet\" does not contain locale \"es-es\"",
            "[de] greet LocalizationTable entry with key \"greet\" does not contain locale \"de\"",
            "[en-us] greet LocalizationTable entry with key \"greet\" does not contain locale \"en-us\"",
            "[] greet LocalizationTable entry with key \"greet\" does not contain locale \"\"",
            "missing key LocalizationTable does not contain key \"missing\"",
            "empty key LocalizationTable does not contain key \"\"",
            "key case LocalizationTable does not contain key \"Greet\"",
            "[pt-BR] Item [Teste]",
            "[pt] Item LocalizationTable entry with key \"Item\" does not contain locale \"pt\"",
            "[pt_br] Item [Teste]",
            "[en-us] Item [Thing]",
            "[en] Item LocalizationTable entry with key \"Item\" does not contain locale \"en\"",
            "[EN-US] Item [Thing]",
            "item case LocalizationTable does not contain key \"item\"",
        ],
    );
}

#[test]
fn localization_table_remove_target_locale_matches_exactly() {
    expect(
        r#"
        for _, locale in ipairs({ "de-de", "de-DE", "fr-fr" }) do
            local t = Instance.new("LocalizationTable")
            t:SetEntryValue("door", "", "", "en-us", "Door")
            t:SetEntryValue("door", "", "", "de-de", "Tür")
            t:RemoveTargetLocale(locale)
            local v = t:GetEntries()[1].Values
            print(locale, v["en-us"], v["de-de"])
            t:Destroy()
        end
        "#,
        1,
        &["de-de Door nil", "de-DE Door Tür", "fr-fr Door Tür"],
    );
}
