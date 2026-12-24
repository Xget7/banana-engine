use std::sync::Arc;

use rook_dom::Dom;

use crate::Runtime;
use crate::runtime::scheduler::Clock;
use crate::tests::*;

#[test]
fn text_bounds_params_defaults_and_explicit_settings() {
    expect(
        r#"
        local p = Instance.new("GetTextBoundsParams")
        local f = p.Font
        print("defaults", p.Text == "", p.Width == 0, p.Size == 20, p.RichText == false)
        print("font", f ~= nil, f and f.Family == "rbxasset://fonts/families/SourceSansPro.json" or false, f and f.Weight == Enum.FontWeight.Regular or false, f and f.Style == Enum.FontStyle.Normal or false)
        print("enum", p.Font == Font.fromEnum(Enum.Font.SourceSans))
        local label = Instance.new("TextLabel")
        print("label", label.Font == Enum.Font.Legacy, label.FontFace.Family == "rbxasset://fonts/families/LegacyArial.json")
        p.Font = Font.fromEnum(Enum.Font.Legacy)
        p.Size = 13
        p.Text = "Hello"
        p.Width = 120
        p.RichText = true
        print("explicit", p.Font == Font.fromEnum(Enum.Font.Legacy), p.Font.Family == "rbxasset://fonts/families/LegacyArial.json", p.Size == 13, p.Text == "Hello", p.Width == 120, p.RichText == true)
        local custom = Font.new("rbxasset://fonts/families/Arimo.json", Enum.FontWeight.Bold, Enum.FontStyle.Italic)
        p.Font = custom
        print("custom", p.Font == custom, p.Font.Family == "rbxasset://fonts/families/Arimo.json", p.Font.Weight == Enum.FontWeight.Bold, p.Font.Style == Enum.FontStyle.Italic)
        local other = Instance.new("GetTextBoundsParams")
        print("second", other.Font == Font.fromEnum(Enum.Font.SourceSans), other.Size == 20)
        "#,
        0,
        &[
            "defaults true true true true",
            "font true true true true",
            "enum true",
            "label true true",
            "explicit true true true true true true",
            "custom true true true true",
            "second true true",
        ],
    );
}

fn font_config() -> Option<rook_content::Config> {
    let mut config = rook_content::Config::empty();
    let chosen = std::env::var_os("ROOK_ROBLOX_INSTALL");
    let places = rook_content::resolver::install::Places::from_env(|name| std::env::var_os(name));
    config.install = rook_content::resolver::install::newest_from(chosen.as_deref(), &places);
    let mut candidates = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        let home = std::path::PathBuf::from(home);
        candidates.push(home.join("Library/Application Support/Rook/content/packages"));
        candidates.push(home.join(".local/share/rook/content/packages"));
    }
    if let Some(dir) = std::env::var_os("XDG_DATA_HOME") {
        candidates.push(std::path::PathBuf::from(dir).join("rook/content/packages"));
    }
    if let Some(dir) = std::env::var_os("LOCALAPPDATA") {
        candidates.push(std::path::PathBuf::from(dir).join("Rook/content/packages"));
    }
    let files = &rook_platform::get().files;
    if let Some(dir) = candidates.into_iter().find(|dir| files.exists(dir)) {
        config.folders.push(dir);
    }
    let family = rook_content::ContentRef::parse("rbxasset://fonts/families/SourceSansPro.json")
        .expect("a file");
    if rook_content::Resolver::new(config.clone())
        .locate_local(&family)
        .is_some()
    {
        return Some(config);
    }
    let required = std::env::var("ROOK_TEST_FONTS").is_ok_and(|v| v == "required");
    assert!(!required, "no Roblox fonts found");
    None
}

#[test]
fn text_service_measures_omitted_bounds_font_and_size_as_defaults() {
    let Some(config) = font_config() else {
        return;
    };
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut()
        .gui
        .set_content(Arc::new(rook_content::Resolver::new(config)));
    rt.run_source(
        "Workspace.Script",
        r#"
        local text = game:GetService("TextService")
        local function measure(setup)
            local p = Instance.new("GetTextBoundsParams")
            p.Text = "Wg"
            setup(p)
            local ok, result = pcall(function() return text:GetTextBoundsAsync(p) end)
            p:Destroy()
            assert(ok, tostring(result))
            return result
        end
        local default = measure(function() end)
        local explicit = measure(function(p)
            p.Font = Font.fromEnum(Enum.Font.SourceSans)
            p.Size = 20
        end)
        local size40 = measure(function(p) p.Size = 40 end)
        local explicit40 = measure(function(p)
            p.Font = Font.fromEnum(Enum.Font.SourceSans)
            p.Size = 40
        end)
        local legacy = measure(function(p) p.Font = Font.fromEnum(Enum.Font.Legacy) end)
        local explicitLegacy = measure(function(p)
            p.Font = Font.fromEnum(Enum.Font.Legacy)
            p.Size = 20
        end)
        local bold = measure(function(p) p.Font = Font.fromEnum(Enum.Font.SourceSansBold) end)
        local explicitBold = measure(function(p)
            p.Font = Font.fromEnum(Enum.Font.SourceSansBold)
            p.Size = 20
        end)
        print("default", default == explicit, default.Y == 20)
        print("size", size40 == explicit40, size40.X > default.X, size40.Y == 40)
        print("legacy", legacy == explicitLegacy, legacy ~= default)
        print("bold", bold == explicitBold, bold ~= default)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "default true true",
            "size true true true",
            "legacy true true",
            "bold true true",
        ]
    );
}

#[test]
fn text_service_metrics_follow_server_and_client_sides() {
    let Some(config) = font_config() else {
        return;
    };
    let script = r#"
        local text = game:GetService("TextService")
        local function bounds(font, size, value, rich)
            local p = Instance.new("GetTextBoundsParams")
            p.Font = Font.fromEnum(font)
            p.Size = size
            p.Text = value
            p.Width = 8000
            if rich ~= nil then p.RichText = rich end
            local result = text:GetTextBoundsAsync(p)
            p:Destroy()
            return result
        end
        local function size(font, valueSize, value)
            return text:GetTextSize(value, valueSize, font, Vector2.new(8000, 400))
        end
        local legacy24 = bounds(Enum.Font.Legacy, 24, "HHHHHHHH")
        print("legacy24", legacy24.X, legacy24.Y)
        local legacyFraction = bounds(Enum.Font.Legacy, 23.75, "HHHHHHHH")
        local legacySize = size(Enum.Font.Legacy, 23.75, "HHHHHHHH")
        print("fraction", legacyFraction.X, legacyFraction.Y, legacySize.X, legacySize.Y)
        local arial32 = size(Enum.Font.Arial, 32, "HHHHHHHH")
        print("arial32", arial32.X, arial32.Y)
        local escaped = bounds(Enum.Font.Legacy, 24, "a &amp; b &lt;", true)
        local plain = bounds(Enum.Font.Legacy, 24, "a & b <", false)
        print("rich", escaped.X, escaped.Y, plain.X, plain.Y, escaped == plain)
        local base = bounds(Enum.Font.SourceSans, 24, "HHHHHHHH", false)
        local wrap = Instance.new("GetTextBoundsParams")
        wrap.Font = Font.fromEnum(Enum.Font.SourceSans)
        wrap.Size = 24
        wrap.Text = "HHHHHHHH"
        wrap.Width = base.X - 1
        local wrapped = text:GetTextBoundsAsync(wrap)
        wrap.Width = base.X
        local fits = text:GetTextBoundsAsync(wrap)
        wrap:Destroy()
        print("wrap", wrapped.X, wrapped.Y, fits.X, fits.Y)
    "#;
    let measure = |client: bool| -> Vec<String> {
        let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        rt.world_mut()
            .gui
            .set_content(Arc::new(rook_content::Resolver::new(config.clone())));
        rt.world_mut().is_client = client;
        let name = if client {
            "Workspace.LocalScript"
        } else {
            "Workspace.Script"
        };
        rt.run_source(name, script, None).unwrap();
        finish(&rt, 0)
    };
    assert_eq!(
        measure(false),
        [
            "legacy24 186 36",
            "fraction 176 34 186 36",
            "arial32 166 32",
            "rich 103 36 103 36 true",
            "wrap 91 48 104 24",
        ]
    );
    assert_eq!(
        measure(true),
        [
            "legacy24 184 36",
            "fraction 176 35 184 36",
            "arial32 164 32",
            "rich 102 36 102 36 true",
            "wrap 89 48 102 24",
        ]
    );
}

#[test]
fn filter_and_translate_passes_text_through_offline() {
    expect(
        r#"
        local text = game:GetService("TextService")
        local result = text:FilterAndTranslateStringAsync("hello", 5, { "fr-fr", "ja-jp" })
        print(result.ClassName, result.SourceText:GetNonChatStringForBroadcastAsync())
        print(result:GetTranslationForLocale("fr-fr"):GetNonChatStringForUserAsync(6))
        print(result:GetTranslationForLocale("de-de"))
        local locales = {}
        for locale, translation in result:GetTranslations() do
            table.insert(locales, locale .. "=" .. translation:GetNonChatStringForBroadcastAsync())
        end
        table.sort(locales)
        print(table.concat(locales, " "))
        for _, call in {
            function() text:FilterAndTranslateStringAsync() end,
            function() text:FilterAndTranslateStringAsync("hello") end,
            function() text:FilterAndTranslateStringAsync("hello", 5) end,
            function() text:FilterAndTranslateStringAsync("hello", 5, "fr-fr") end,
            function() text:FilterAndTranslateStringAsync("hello", 5, { 1 }) end,
            function() text:FilterAndTranslateStringAsync("hello", 5, {}, "nope") end,
        } do
            print(select(2, pcall(call)))
        end
        "#,
        1,
        &[
            "TextFilterTranslatedResult hello",
            "hello",
            "nil",
            "fr-fr=hello ja-jp=hello",
            "Argument 1 missing or nil",
            "Argument 2 missing or nil",
            "Argument 3 missing or nil",
            "Unable to cast string to Array",
            "Unable to cast double to string",
            "Unable to cast string to TextFilterContext",
        ],
    );
}
