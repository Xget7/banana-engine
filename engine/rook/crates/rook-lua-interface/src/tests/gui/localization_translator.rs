use crate::tests::*;

#[test]
fn a_translator_resolves_text_as_studio_does() {
    expect(
        r#"
        local function run(f)
            local ok, value = pcall(f)
            return ok and tostring(value) or (string.gsub(string.gsub(tostring(value), "^[^\n]-:%d+: ", ""), "\n", ""))
        end
        local function make(entries, locale)
            local t = Instance.new("LocalizationTable")
            t:SetEntries(entries)
            return t:GetTranslator(locale)
        end
        local function entry(source, values, context, key)
            if type(values) == "string" then values = { es = values } end
            return { Key = key or "", Source = source, Context = context, Values = values }
        end
        local folder = Instance.new("Folder")
        folder.Name = "Menu"
        folder.Parent = workspace
        local button = Instance.new("Part")
        button.Name = "Button"
        button.Parent = folder
        local list = {
            entry("Plain", { es = "Llano", ["fr-fr"] = "Plat" }, nil, "plain"),
            entry("Both", { es = "Ambos", ["es-mx"] = "MX" }, nil, "both"),
            entry("Region", { ["es-es"] = "ES", ["es-ar"] = "AR" }, nil, "region"),
            entry("Colour", { ["en-gb"] = "British", es = "Color" }, nil, "colour"),
            entry("Hello {1}", "Hola {1}", nil, "hello"),
            entry("Hello world", "Hola mundo"),
            entry("{1} and {2}", "{2} y {1}"),
            entry("I am {name}", "Soy {name}", nil, "named"),
            entry("Coins {n:int}", "Monedas {n:int}", nil, "int"),
            entry("Speed {v:num}", { es = "Velocidad {v:num}", ["fr-fr"] = "Vitesse {v:num}" }, nil, "num"),
            entry("Pay {v:fixed}", "Paga {v:fixed}", nil, "fixed"),
            entry("Paint {c:translate}", "Pinta {c:translate}", nil, "paint"),
            entry("Red", "Rojo"),
            entry("Mixed {v}", "Mezcla {v:int}"),
            entry("Out {v}", "Fuera {w}"),
            entry("Play", "bare"),
            entry("Play", "tail", "Menu.Button"),
            entry("Play", "other", "Zzz"),
        }
        local es = make(list, "es")
        for _, locale in { "es", "es_MX", "es-es", "fr", "de", "en-us", "en" } do
            local t = make(list, locale)
            local out = { t.LocaleId }
            for _, key in { "plain", "both", "region", "colour" } do
                out[#out + 1] = run(function() return t:FormatByKey(key) end)
            end
            print(table.concat(out, "|"))
        end
        for _, text in {
            "Plain", "plain", "Hello two words", "Hello world", "Hello", "x and y and z", "Coins -3", "Coins 5.5",
            "Speed 1,234.5", "Speed 1234.5", "Pay 2.00", "Pay 2", "Paint Red", "Mixed 5", "Out q", "Missing",
        } do
            print(run(function() return es:Translate(workspace, text) end))
        end
        print(es:Translate(button, "Play"), es:Translate(folder, "Play"), run(function() return es:Translate(nil, "Play") end))
        for _, case in {
            { "hello", { "a", "b" } }, { "hello", { true } }, { "hello", { 0.1 + 0.2 } }, { "hello", { Vector3.new(1, 2, 3) } },
            { "hello", {} }, { "named", { name = "Ana" } }, { "named", { "Ana" } }, { "named", { id = 1 } },
            { "int", { n = 2.5 } }, { "int", { n = "7" } }, { "num", { v = -1234567.5 } }, { "fixed", { v = 2 } },
            { "paint", { c = "Red" } }, { "plain", "text" }, { "hello", "text" }, { "hello", nil },
        } do
            print(run(function() return es:FormatByKey(case[1], case[2]) end))
        end
        for _, locale in { "en-us", "fr", "es-es" } do
            print(make(list, locale):FormatByKey("num", { v = 1234567.891 }))
        end
        local foreign = Instance.new("LocalizationTable")
        foreign.SourceLocaleId = "es"
        foreign:SetEntries({ entry("Hola", { ["en-us"] = "Hi" }, nil, "k") })
        for _, locale in { "es-mx", "en-us", "de" } do
            local t = foreign:GetTranslator(locale)
            print(t:Translate(workspace, "Hola"), run(function() return t:FormatByKey("k") end))
        end
        "#,
        1,
        &[
            "es|Llano|Ambos|AR|Color",
            "es-mx|Llano|MX|ES|Color",
            "es-es|Llano|Ambos|ES|Color",
            "fr|Plat|Key both not found for locale fr|Key region not found for locale fr|Key colour not found for locale fr",
            "de|Key plain not found for locale de|Key both not found for locale de|Key region not found for locale de|Key colour not found for locale de",
            "en-us|Plain|Both|Region|British",
            "en|Plain|Both|Region|British",
            "Llano",
            "plain",
            "Hola two words",
            "Hola mundo",
            "Hello",
            "y and z y x",
            "Monedas -3",
            "Coins 5.5",
            "Velocidad 1.234,5",
            "Speed 1234.5",
            "Paga 2,00",
            "Pay 2",
            "Pinta Rojo",
            "Parameter format types did not match!",
            "Match expression missing parameter \"w\" used in replace expression.",
            "Missing",
            "tail other Context must be an Instance.",
            "Hola a",
            "Hola 1",
            "Hola 0.30",
            "Hola 1, 2, 3",
            "Parameter index \"1\" was out of range of empty array",
            "Soy Ana",
            "Parameter index \"0\" was out of range [1-1]",
            "Parameter name \"name\" not found in table",
            "Monedas 2",
            "Format type int requires numerical parameter.",
            "Velocidad -1.234.567,50",
            "Paga 2.00",
            "Pinta Rojo",
            "Llano",
            "Found parameter token but parameters was not a table",
            "Found parameter token, but had no parameters",
            "Speed 1,234,567.89",
            "Vitesse 1\u{a0}234\u{a0}567,89",
            "Velocidad 1.234.567,89",
            "Hola Hola",
            "Hi Hi",
            "Hola Key k not found for locale de",
        ],
    );
}

#[test]
fn an_entry_with_a_malformed_parameter_or_a_repeated_key_is_refused() {
    expect(
        r#"
        local function run(f)
            local ok, value = pcall(f)
            return ok and tostring(value) or (string.gsub(tostring(value), "^[^\n]-:%d+: ", ""))
        end
        local t = Instance.new("LocalizationTable")
        local function set(list) return run(function() t:SetEntries(list) return "set" end) end
        for _, source in { "v {}", "v {n:}", "v {:int}", "v {a b}", "v {n:INT}", "v {", "v }", "v {{1}}", "v {n:iso8601}" } do
            print(set({ { Source = source, Values = {} } }))
        end
        print(set({ { Key = "k", Source = "One", Values = {} }, { Key = "k", Source = "Two", Values = {} } }))
        print(set({ { Source = "One", Values = {} }, { Source = "One", Values = {} } }))
        print(set({ { Values = {} } }))
        t:SetEntries({ { Key = "k", Source = "s", Values = { es = "{n:float}" } }, { Source = "Color {1}", Values = { es = "Color {1}" } }, { Source = "Red", Values = { es = "Rojo" } } })
        local es = t:GetTranslator("es")
        print(run(function() return es:FormatByKey("k", { n = 1 }) end))
        print(es:Translate(workspace, "s"), es:Translate(workspace, "Color Red"))
        "#,
        1,
        &[
            "Entry at index 1 had invalid Key/Source/Context: \"v {}\". Empty parameter token at [3]",
            "Entry at index 1 had invalid Key/Source/Context: \"v {n:}\". Empty parameter format specifier at [5]",
            "Entry at index 1 had invalid Key/Source/Context: \"v {:int}\". Empty parameter name at [3]",
            "Entry at index 1 had invalid Key/Source/Context: \"v {a b}\". Invalid parameter name \"a b\". Parameter names can only contain letters (A-Z, a-z), digits (0-9), and underscores (_).",
            "Entry at index 1 had invalid Key/Source/Context: \"v {n:INT}\". Unknown format specifier \"INT\"",
            "Entry at index 1 had invalid Key/Source/Context: Incomplete parameter or unescaped '{' at end of string.",
            "Entry at index 1 had invalid Key/Source/Context: Unescaped '}' at end of string, not part of a parameter token.",
            "set",
            "set",
            "Entry at index 2 has the same (key) or (key,source,context) tuple as another entry. key: \"k\", source: \"Two\", context: \"\"",
            "set",
            "Entry at index 1 had invalid Key/Source/Context: Cannot create entry with empty source text and no key.",
            "Unknown format specifier \"float\"",
            "s Color Rojo",
        ],
    );
}

#[test]
fn date_specifiers_write_seconds_since_1970_in_utc() {
    expect(
        r#"
        local t = Instance.new("LocalizationTable")
        t:SetEntries({ { Key = "k", Source = "S", Values = { es = "{n:datetime}|{n:shorttime}|{n:shortdate}|{n:shortdatetime}|{n:iso8601}" } } })
        print(t:GetTranslator("es"):FormatByKey("k", { n = 5 }))
        "#,
        0,
        &["1970-01-01 00:00:05|00:00|01/01/1970|01/01/1970 00:00|1970-01-01T00:00:05Z"],
    );
}

#[test]
fn a_translator_falls_back_to_the_regions_studio_relates() {
    expect(
        r#"
        local function order(locale, list)
            local left, out = {}, {}
            for _, l in list do left[l] = l end
            while next(left) do
                local t = Instance.new("LocalizationTable")
                t:SetEntries({ { Key = "k", Source = "S", Values = left } })
                t.SourceLocaleId = "xx"
                local ok, text = pcall(function() return t:GetTranslator(locale):FormatByKey("k") end)
                if not ok then break end
                out[#out + 1] = text
                left[text] = nil
            end
            print(locale, table.concat(out, " "))
        end
        local english = { "en", "en-us", "en-gb", "en-au", "en-nz", "en-ca", "en-001" }
        for _, locale in { "en-au", "en-001" } do order(locale, english) end
        for _, locale in { "es-mx", "es-419" } do order(locale, { "es-ar", "es-es", "es-mx" }) end
        order("pt-ao", { "pt-br", "pt-pt" })
        order("de-at", { "de-ch", "de-de" })
        local chinese = { "zh", "zh-mo", "zh-cn", "zh-sg", "zh-hans", "zh-hans-cn", "zh-tw", "zh-hk", "zh-hant" }
        for _, locale in { "zh", "zh-cn", "zh-hk", "zh-hans" } do order(locale, chinese) end
        "#,
        1,
        &[
            "en-au en-au en en-us en-gb en-nz en-ca en-001",
            "en-001 en-001 en en-au en-ca en-gb en-nz en-us",
            "es-mx es-mx es-es es-ar",
            "es-419 es-ar es-es es-mx",
            "pt-ao pt-br pt-pt",
            "de-at de-ch de-de",
            "zh zh zh-mo",
            "zh-cn zh-cn zh-hans zh-sg zh-hant zh-tw zh-hk zh-hans-cn",
            "zh-hk zh-hk zh-hant zh-tw zh-hans zh-cn zh-sg",
            "zh-hans zh-hans zh-cn zh-hans-cn zh-sg",
        ],
    );
}
