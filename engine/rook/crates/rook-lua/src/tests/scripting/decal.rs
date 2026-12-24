//! Decal and Texture script surface (BE-171): identity and defaults, each
//! property's write, the denials the pinned API keeps, and the image
//! aliases.

use crate::tests::*;

/// A Decal is a FaceInstance (not a Texture) and a Texture is a Decal; the
/// properties the renderer reads start at the API's defaults.
#[test]
fn decal_identity_and_defaults() {
    expect(
        r#"
        local d = Instance.new("Decal")
        print("decal", d.ClassName, d:IsA("FaceInstance"), d:IsA("Instance"), d:IsA("Texture"))
        print("defaults", d.Face, d.Color3, d.Transparency, d.ZIndex,
            string.format("%q", d.Texture), string.format("%q", d.ColorMap),
            d.AutoLocalize, d.EmissiveStrength, d.EmissiveTint, d.ResampleMode,
            d.Rotation, d.UVOffset, d.UVScale, d.Shiny, d.Specular,
            d.LocalTransparencyModifier)
        local t = Instance.new("Texture")
        print("texture", t.ClassName, t:IsA("Decal"), t:IsA("FaceInstance"),
            t.Face, t.StudsPerTileU, t.StudsPerTileV, t.OffsetStudsU, t.OffsetStudsV, t.ZIndex)
        d:Destroy()
        t:Destroy()
        "#,
        2,
        &[
            "decal Decal true true false",
            "defaults Enum.NormalId.Front 1, 1, 1 0 1 \"\" \"\" true 1 1, 1, 1 Enum.ResamplerMode.Default 0 0, 0 1, 1 20 0 0",
            "texture Texture true true Enum.NormalId.Front 2 2 0 0 1",
        ],
    );
}

/// Every property Creator Hub lists for a game script round-trips.
#[test]
fn decal_properties_round_trip() {
    expect(
        r#"
        local d = Instance.new("Decal")
        d.Face = Enum.NormalId.Left
        d.Color3 = Color3.fromRGB(10, 20, 30)
        d.ColorMap = "rbxassetid://11"
        d.EmissiveStrength = 0.5
        d.EmissiveTint = Color3.fromRGB(1, 2, 3)
        d.ResampleMode = Enum.ResamplerMode.Pixelated
        d.Rotation = 45
        d.Texture = "rbxassetid://14"
        d.Transparency = 0.25
        d.UVOffset = Vector2.new(0.5, 0.25)
        d.UVScale = Vector2.new(2, 3)
        d.ZIndex = 7
        d.Shiny = 5.5
        d.Specular = 0.5
        d.LocalTransparencyModifier = 0.5
        print("numbers", d.Face, d.ZIndex, d.Transparency, d.Rotation,
            d.EmissiveStrength, d.Shiny, d.Specular, d.LocalTransparencyModifier)
        print("colors", d.Color3 == Color3.fromRGB(10, 20, 30),
            d.EmissiveTint == Color3.fromRGB(1, 2, 3))
        print("vectors", d.UVOffset == Vector2.new(0.5, 0.25), d.UVScale == Vector2.new(2, 3))
        print("enum", d.ResampleMode)
        print("content", d.Texture, tostring(d.TextureContent), d.ColorMap, tostring(d.ColorMapContent))
        d:Destroy()
        "#,
        2,
        &[
            "numbers Enum.NormalId.Left 7 0.25 45 0.5 5.5 0.5 0.5",
            "colors true true",
            "vectors true true",
            "enum Enum.ResamplerMode.Pixelated",
            "content rbxassetid://14 Content{SourceType=Uri, Uri=rbxassetid://14} rbxassetid://11 Content{SourceType=Uri, Uri=rbxassetid://11}",
        ],
    );
}

/// The Content properties are separate from their legacy ContentId names:
/// setting one leaves the other, in both directions.
#[test]
fn texture_and_color_map_are_separate_properties() {
    expect(
        r#"
        local d = Instance.new("Decal")
        local function show(label)
            print(label, d.Texture, tostring(d.TextureContent),
                d.ColorMap, tostring(d.ColorMapContent))
        end
        show("start")
        d.Texture = "rbxassetid://21"
        show("texture")
        d.ColorMap = "rbxassetid://22"
        show("color map")
        d.ColorMapContent = Content.fromUri("rbxassetid://23")
        show("color map content")
        d.TextureContent = Content.fromUri("rbxassetid://24")
        show("texture content")
        -- A web URL is stored as its asset id.
        d.Texture = "http://www.roblox.com/asset/?id=25"
        print("rewritten", d.Texture)
        d:Destroy()
        "#,
        2,
        &[
            "start  Content{SourceType=None}  Content{SourceType=None}",
            "texture rbxassetid://21 Content{SourceType=Uri, Uri=rbxassetid://21}  Content{SourceType=None}",
            "color map rbxassetid://21 Content{SourceType=Uri, Uri=rbxassetid://21} rbxassetid://22 Content{SourceType=Uri, Uri=rbxassetid://22}",
            "color map content rbxassetid://21 Content{SourceType=Uri, Uri=rbxassetid://21} rbxassetid://23 Content{SourceType=Uri, Uri=rbxassetid://23}",
            "texture content rbxassetid://24 Content{SourceType=Uri, Uri=rbxassetid://24} rbxassetid://23 Content{SourceType=Uri, Uri=rbxassetid://23}",
            "rewritten rbxassetid://25",
        ],
    );
}

/// The members the pinned API keeps from a game script stay denied: the
/// texture pack is not a member at all, the PBR maps and the localized
/// texture need Plugin or RobloxScript, and the four Content maps can be
/// read but not written.
#[test]
fn decal_restricted_members_keep_their_denials() {
    expect(
        r#"
        local d = Instance.new("Decal")
        local function try(label, fn)
            local ok, err = pcall(fn)
            print(label, ok, err)
        end
        for _, name in ipairs({"TexturePack", "TexturePackContent", "TexturePackMetadata"}) do
            try("read " .. name, function() return d[name] end)
            try("write " .. name, function() d[name] = Content.fromUri("rbxassetid://19") end)
        end
        try("read LocalizedTextureContent", function() return d.LocalizedTextureContent end)
        try("write LocalizedTextureContent", function()
            d.LocalizedTextureContent = Content.fromUri("rbxassetid://19")
        end)
        for _, name in ipairs({"NormalMap", "RoughnessMap", "MetalnessMap"}) do
            try("read " .. name, function() return d[name] end)
            try("write " .. name, function() d[name] = Content.fromUri("rbxassetid://19") end)
        end
        for _, name in ipairs({"EmissiveMaskContent", "NormalMapContent",
            "RoughnessMapContent", "MetalnessMapContent"}) do
            try("read " .. name, function() return d[name] end)
            try("write " .. name, function() d[name] = Content.fromUri("rbxassetid://19") end)
        end
        d:Destroy()
        "#,
        2,
        &[
            "read TexturePack false The current thread cannot read 'TexturePack' (lacking capability RobloxEngine)",
            "write TexturePack false The current thread cannot write 'TexturePack' (lacking capability RobloxEngine)",
            "read TexturePackContent false The current thread cannot read 'TexturePackContent' (lacking capability RobloxEngine)",
            "write TexturePackContent false The current thread cannot write 'TexturePackContent' (lacking capability RobloxEngine)",
            "read TexturePackMetadata false TexturePackMetadata is not a valid member of Decal \"Decal\"",
            "write TexturePackMetadata false TexturePackMetadata is not a valid member of Decal \"Decal\"",
            "read LocalizedTextureContent false The current thread cannot read 'LocalizedTextureContent' (lacking capability RobloxScript)",
            "write LocalizedTextureContent false The current thread cannot write 'LocalizedTextureContent' (lacking capability RobloxScript)",
            "read NormalMap false The current thread cannot read 'NormalMap' (lacking capability PluginOrOpenCloud)",
            "write NormalMap false The current thread cannot write 'NormalMap' (lacking capability PluginOrOpenCloud)",
            "read RoughnessMap false The current thread cannot read 'RoughnessMap' (lacking capability PluginOrOpenCloud)",
            "write RoughnessMap false The current thread cannot write 'RoughnessMap' (lacking capability PluginOrOpenCloud)",
            "read MetalnessMap false The current thread cannot read 'MetalnessMap' (lacking capability PluginOrOpenCloud)",
            "write MetalnessMap false The current thread cannot write 'MetalnessMap' (lacking capability PluginOrOpenCloud)",
            "read EmissiveMaskContent true Content{SourceType=None}",
            "write EmissiveMaskContent false The current thread cannot write 'EmissiveMaskContent' (lacking capability PluginOrOpenCloud)",
            "read NormalMapContent true Content{SourceType=None}",
            "write NormalMapContent false The current thread cannot write 'NormalMapContent' (lacking capability PluginOrOpenCloud)",
            "read RoughnessMapContent true Content{SourceType=None}",
            "write RoughnessMapContent false The current thread cannot write 'RoughnessMapContent' (lacking capability PluginOrOpenCloud)",
            "read MetalnessMapContent true Content{SourceType=None}",
            "write MetalnessMapContent false The current thread cannot write 'MetalnessMapContent' (lacking capability PluginOrOpenCloud)",
        ],
    );
}

/// A value of the wrong type is refused for the typed properties: Content,
/// Vector2, Color3 and the enums.
#[test]
fn decal_refuses_wrongly_typed_values() {
    expect(
        r#"
        local d = Instance.new("Decal")
        local function try(label, fn)
            local ok, err = pcall(fn)
            print(label, ok, err)
        end
        try("TextureContent", function() d.TextureContent = 5 end)
        try("ColorMapContent", function() d.ColorMapContent = 5 end)
        try("UVOffset", function() d.UVOffset = 5 end)
        try("UVScale", function() d.UVScale = 5 end)
        try("Color3", function() d.Color3 = "red" end)
        try("EmissiveTint", function() d.EmissiveTint = "red" end)
        try("ResampleMode", function() d.ResampleMode = 5 end)
        try("Face", function() d.Face = 7 end)
        d:Destroy()
        "#,
        2,
        &[
            "TextureContent false Unable to assign property TextureContent. Content expected, got number",
            "ColorMapContent false Unable to assign property ColorMapContent. Content expected, got number",
            "UVOffset false Unable to assign property UVOffset. Vector2 expected, got number",
            "UVScale false Unable to assign property UVScale. Vector2 expected, got number",
            "Color3 false Unable to assign property Color3. Color3 expected, got string",
            "EmissiveTint false Unable to assign property EmissiveTint. Color3 expected, got string",
            "ResampleMode false Unable to assign property ResampleMode. Invalid value 5 for enum ResamplerMode",
            "Face false Unable to assign property Face. Invalid value 7 for enum NormalId",
        ],
    );
}
