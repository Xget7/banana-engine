use crate::tests::*;

#[test]
fn drawing_shapes_and_combine_modes() {
    expect(
        r#"
        local service = game:GetService("AssetService")
        local image = service:CreateEditableImage({Size = Vector2.new(8, 8)})
        local ok, err = pcall(function() image:DrawLine("bad", Vector2.zero, Color3.new()) end)
        assert(not ok and string.find(err, "Unable to cast string to Vector2", 1, true))
        ok, err = pcall(function() image:DrawCircle(Vector2.zero, 1, "bad") end)
        assert(not ok and string.find(err, "Unable to cast string to Color3", 1, true))
        local function bytes(x, y)
            local b = image:ReadPixelsBuffer(Vector2.new(x, y), Vector2.new(1, 1))
            return buffer.readu8(b, 0), buffer.readu8(b, 1), buffer.readu8(b, 2), buffer.readu8(b, 3)
        end
        local r, g, b, a = bytes(0, 0)
        local whole0 = image:ReadPixelsBuffer(Vector2.zero, image.Size)
        print("blank", r, g, b, a, buffer.len(whole0))

        image:DrawRectangle(Vector2.new(1, 1), Vector2.new(2, 2), Color3.fromRGB(255, 0, 0))
        r, g, b, a = bytes(1, 1)
        local r2, g2, b2, a2 = bytes(2, 2)
        local r3, g3, b3, a3 = bytes(3, 3)
        print("rect", r, g, b, a, r2, a2, r3, a3)
        print("outside", (pcall(function() return image:DrawRectangle(Vector2.new(8, 0), Vector2.new(1, 1), Color3.new(1, 1, 1)) end)),
            (pcall(function() return image:DrawRectangle(Vector2.new(0, 0), Vector2.new(-1, 1), Color3.new(1, 1, 1)) end)))
        image:DrawRectangle(Vector2.new(4, 1), Vector2.new(1, 1), Color3.fromRGB(255, 0, 0), 0.5)
        r, g, b, a = bytes(4, 1)
        print("half alpha", r, g, b, a)

        -- Add and AlphaBlend modes over opaque and transparent destinations.
        local add = service:CreateEditableImage({Size = Vector2.new(2, 2)})
        local blend = service:CreateEditableImage({Size = Vector2.new(2, 2)})
        add:DrawRectangle(Vector2.zero, Vector2.new(1, 1), Color3.fromRGB(255, 0, 0))
        add:DrawRectangle(Vector2.zero, Vector2.new(1, 1), Color3.fromRGB(0, 0, 255), 0, Enum.ImageCombineType.Add)
        local ab = add:ReadPixelsBuffer(Vector2.zero, Vector2.new(1, 1))
        print("add", buffer.readu8(ab, 0), buffer.readu8(ab, 1), buffer.readu8(ab, 2), buffer.readu8(ab, 3))
        blend:DrawRectangle(Vector2.zero, Vector2.new(1, 1), Color3.fromRGB(255, 255, 255))
        blend:DrawRectangle(Vector2.zero, Vector2.new(1, 1), Color3.new(0, 0, 0), 0.5, Enum.ImageCombineType.AlphaBlend)
        ab = blend:ReadPixelsBuffer(Vector2.zero, Vector2.new(1, 1))
        print("alpha blend", buffer.readu8(ab, 0), buffer.readu8(ab, 3))

        -- Circle and line clipping and antialiasing.
        local shapes = service:CreateEditableImage({Size = Vector2.new(9, 9)})
        shapes:DrawCircle(Vector2.new(4, 4), 2, Color3.fromRGB(0, 255, 0), 0, Enum.ImageCombineType.Overwrite, Enum.AntiAliasing.Disabled)
        local sb = shapes:ReadPixelsBuffer(Vector2.new(4, 4), Vector2.new(1, 1))
        local edge = shapes:ReadPixelsBuffer(Vector2.new(6, 4), Vector2.new(1, 1))
        local corner = shapes:ReadPixelsBuffer(Vector2.new(8, 8), Vector2.new(1, 1))
        print("circle", buffer.readu8(sb, 1), buffer.readu8(sb, 3), buffer.readu8(edge, 1), buffer.readu8(corner, 3))
        local soft = service:CreateEditableImage({Size = Vector2.new(9, 9)})
        soft:DrawCircle(Vector2.new(4, 4), 2, Color3.fromRGB(0, 255, 0))
        local soft_edge = soft:ReadPixelsBuffer(Vector2.new(6, 4), Vector2.new(1, 1))
        print("circle aa", buffer.readu8(soft_edge, 1), buffer.readu8(soft_edge, 3) > 0, buffer.readu8(soft_edge, 3) < 255)
        local lines = service:CreateEditableImage({Size = Vector2.new(8, 8)})
        lines:DrawLine(Vector2.new(-5, 0), Vector2.new(20, 0), Color3.fromRGB(255, 0, 0), 0, Enum.ImageCombineType.Overwrite, Enum.AntiAliasing.Disabled)
        local lb = lines:ReadPixelsBuffer(Vector2.new(3, 0), Vector2.new(1, 1))
        local lside = lines:ReadPixelsBuffer(Vector2.new(3, 1), Vector2.new(1, 1))
        print("line", buffer.readu8(lb, 0), buffer.readu8(lb, 3), buffer.readu8(lside, 3))
        print("shape errors", (pcall(function() return shapes:DrawCircle(Vector2.zero, -1, Color3.new()) end)),
            (pcall(function() return shapes:DrawLine("bad", Vector2.zero, Color3.new()) end)),
            (pcall(function() return shapes:DrawRectangle(Vector2.zero, Vector2.zero, "bad") end)))
        "#,
        0,
        &[
            "blank 0 0 0 0 256",
            "rect 255 0 0 255 255 255 0 0",
            "outside false false",
            "half alpha 255 0 0 128",
            "add 255 0 255 255",
            "alpha blend 126 191",
            "circle 255 255 255 0",
            "circle aa 255 true true",
            "line 255 255 0",
            "shape errors false false false",
        ],
    );
}

#[test]
fn drawing_images_transformed_and_raw_buffers() {
    expect(
        r#"
        local service = game:GetService("AssetService")
        local function put(image, x, y, r, g, b, a)
            local buf = buffer.create(4)
            buffer.writeu8(buf, 0, r)
            buffer.writeu8(buf, 1, g)
            buffer.writeu8(buf, 2, b)
            buffer.writeu8(buf, 3, a)
            image:WritePixelsBuffer(Vector2.new(x, y), Vector2.new(1, 1), buf)
        end
        local function get(image, x, y)
            local b = image:ReadPixelsBuffer(Vector2.new(x, y), Vector2.new(1, 1))
            return string.format("%d,%d,%d,%d", buffer.readu8(b, 0), buffer.readu8(b, 1), buffer.readu8(b, 2), buffer.readu8(b, 3))
        end
        local src = service:CreateEditableImage({Size = Vector2.new(2, 2)})
        src:DrawRectangle(Vector2.zero, Vector2.new(2, 2), Color3.fromRGB(0, 0, 255))
        put(src, 0, 0, 255, 0, 0, 255)
        put(src, 1, 0, 0, 255, 0, 255)
        put(src, 0, 1, 0, 0, 255, 255)
        put(src, 1, 1, 255, 255, 255, 255)
        local whole = src:ReadPixelsBuffer(Vector2.zero, Vector2.new(2, 2))
        print("raw", buffer.len(whole), buffer.readu8(whole, 0), buffer.readu8(whole, 4), buffer.readu8(whole, 12), buffer.readu8(whole, 15))

        local dst = service:CreateEditableImage({Size = Vector2.new(8, 8)})
        dst:DrawImage(Vector2.new(1, 1), src)
        print("draw image", get(dst, 1, 1), get(dst, 2, 1), get(dst, 2, 2))
        dst:DrawImage(Vector2.new(-1, -1), src, Enum.ImageCombineType.Overwrite)
        print("clip image", get(dst, 0, 0), get(dst, 3, 3))
        local clear = service:CreateEditableImage({Size = Vector2.new(1, 1)})
        dst:DrawImage(Vector2.new(5, 5), clear, Enum.ImageCombineType.Overwrite)
        print("overwrite clear", get(dst, 5, 5))

        local placed = service:CreateEditableImage({Size = Vector2.new(8, 8)})
        placed:DrawImageTransformed(Vector2.new(3, 2), Vector2.new(1, 1), 0, src, {SamplingMode = Enum.ResamplerMode.Pixelated, PivotPoint = Vector2.zero})
        print("placed", get(placed, 3, 2), get(placed, 4, 2), get(placed, 3, 3), get(placed, 5, 2))
        local rotated = service:CreateEditableImage({Size = Vector2.new(8, 8)})
        rotated:DrawImageTransformed(Vector2.new(4, 0), Vector2.new(1, 1), 90, src, {SamplingMode = Enum.ResamplerMode.Pixelated, PivotPoint = Vector2.zero})
        print("rotated", get(rotated, 4, 1), get(rotated, 3, 0), get(rotated, 4, 0))
        local centered = service:CreateEditableImage({Size = Vector2.new(8, 8)})
        centered:DrawImageTransformed(Vector2.new(4, 4), Vector2.new(1, 1), 0, src, {SamplingMode = Enum.ResamplerMode.Pixelated})
        print("centered", get(centered, 4, 4), get(centered, 3, 3), get(centered, 5, 5))

        -- Buffers, bounds, length checks and isolation.
        local b = service:CreateEditableImage({Size = Vector2.new(4, 4)})
        local two = buffer.create(16)
        for i = 0, 15 do buffer.writeu8(two, i, i * 16) end
        b:WritePixelsBuffer(Vector2.new(1, 1), Vector2.new(2, 2), two)
        local back = b:ReadPixelsBuffer(Vector2.new(1, 1), Vector2.new(2, 2))
        print("buffer roundtrip", buffer.len(back), buffer.readu8(back, 0), buffer.readu8(back, 15), buffer.readu8(b:ReadPixelsBuffer(Vector2.zero, Vector2.new(1, 1)), 0))
        print("buffer errors",
            (pcall(function() return b:WritePixelsBuffer(Vector2.new(1, 1), Vector2.new(2, 2), buffer.create(4)) end)),
            (pcall(function() return b:WritePixelsBuffer(Vector2.new(3, 3), Vector2.new(2, 2), two) end)),
            (pcall(function() return b:ReadPixelsBuffer(Vector2.new(3, 3), Vector2.new(2, 2)) end)),
            (pcall(function() return b:ReadPixelsBuffer(Vector2.new(0, 0), Vector2.new(-1, 1)) end)),
            (pcall(function() return b:WritePixelsBuffer(Vector2.new(0, 0), Vector2.new(1, 1), "bad") end)),
            (pcall(function() return b:WritePixelsBuffer(Vector2.new(0, 0), Vector2.new(1, 1)) end)))
        local other = service:CreateEditableImage({Size = Vector2.new(4, 4)})
        local ob = other:ReadPixelsBuffer(Vector2.new(1, 1), Vector2.new(1, 1))
        print("isolation", buffer.readu8(ob, 0), buffer.readu8(ob, 3))
        print("transform errors",
            (pcall(function() return placed:DrawImageTransformed(Vector2.zero, Vector2.new(0, 1), 0, src) end)),
            (pcall(function() return placed:DrawImageTransformed(Vector2.zero, Vector2.new(1, 1), 0, Instance.new("Part")) end)),
            (pcall(function() return placed:DrawImageTransformed(Vector2.zero, Vector2.new(1, 1), 0, src, 5) end)),
            (pcall(function() return placed:DrawImage(Vector2.zero, "bad") end)))
        "#,
        0,
        &[
            "raw 16 255 0 255 255",
            "draw image 255,0,0,255 0,255,0,255 255,255,255,255",
            "clip image 255,255,255,255 0,0,0,0",
            "overwrite clear 0,0,0,0",
            "placed 255,0,0,255 0,255,0,255 0,0,255,255 0,0,0,0",
            "rotated 0,0,0,0 255,0,0,255 0,0,0,0",
            "centered 255,255,255,255 255,0,0,255 0,0,0,0",
            "buffer roundtrip 16 0 240 0",
            "buffer errors false false false false false false",
            "isolation 0 0",
            "transform errors false false false false",
        ],
    );
}

#[test]
fn destroy_cleans_up_and_projected_images_draw_and_sample() {
    expect(
        r#"
        local service = game:GetService("AssetService")
        local image = service:CreateEditableImage({Size = Vector2.new(4, 4)})
        image:DrawRectangle(Vector2.zero, image.Size, Color3.fromRGB(10, 20, 30))
        print("before destroy", image.Size.X, image.Size.Y, (pcall(function() image.Size = Vector2.new(1, 1) end)), image.Size.X)
        image:Destroy()
        local ok, err = pcall(function() return image:DrawRectangle(Vector2.zero, Vector2.new(1, 1), Color3.new()) end)
        print("after destroy", ok, tostring(err):find("destroyed", 1, true) ~= nil,
            (pcall(function() return image:ReadPixelsBuffer(Vector2.zero, Vector2.new(1, 1)) end)))
        image:Destroy()

        local mesh = service:CreateEditableMesh()
        local v1 = mesh:AddVertex(Vector3.new(0, 0, 0))
        local v2 = mesh:AddVertex(Vector3.new(1, 0, 0))
        local v3 = mesh:AddVertex(Vector3.new(1, 1, 0))
        local v4 = mesh:AddVertex(Vector3.new(0, 1, 0))
        local face = mesh:AddFace(v1, v2, v3, v4)
        mesh:SetFaceUVs(face, {
            mesh:AddUV(Vector2.new(0, 1)), mesh:AddUV(Vector2.new(1, 1)),
            mesh:AddUV(Vector2.new(1, 0)), mesh:AddUV(Vector2.new(0, 0)),
        })
        local projection = {
            Direction = Vector3.new(0, 0, -1), Position = Vector3.new(0.5, 0.5, 0.5),
            Size = Vector3.new(1, 1, 1), Up = Vector3.new(0, 1, 0),
        }
        local function brush(image, changes)
            local config = {
                Decal = image, FadeAngle = 90, BlendIntensity = 1,
                AlphaBlendType = Enum.ImageAlphaType.Default,
                ColorBlendType = Enum.ImageCombineType.AlphaBlend,
            }
            for field, value in changes or {} do config[field] = value end
            return config
        end
        local function sampling(changes)
            local config = {
                FadeAngle = 180,
                AlphaBlendType = Enum.ImageAlphaType.Default,
                ColorBlendType = Enum.ImageCombineType.AlphaBlend,
            }
            for field, value in changes or {} do config[field] = value end
            return config
        end
        local decal = service:CreateEditableImage({Size = Vector2.new(2, 2)})
        decal:DrawRectangle(Vector2.zero, Vector2.new(2, 2), Color3.fromRGB(255, 0, 0))
        local target = service:CreateEditableImage({Size = Vector2.new(4, 4)})
        target:DrawRectangle(Vector2.zero, target.Size, Color3.fromRGB(255, 255, 255))
        target:DrawImageProjected(mesh, projection, brush(decal))
        local tb = target:ReadPixelsBuffer(Vector2.zero, Vector2.new(1, 1))
        local tb2 = target:ReadPixelsBuffer(Vector2.new(3, 3), Vector2.new(1, 1))
        print("draw projected", buffer.readu8(tb, 0), buffer.readu8(tb, 1), buffer.readu8(tb, 3),
            buffer.readu8(tb2, 0), buffer.readu8(tb2, 3))

        local source = service:CreateEditableImage({Size = Vector2.new(2, 2)})
        local pixels = buffer.create(16)
        local values = {255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255}
        for i = 0, 15 do buffer.writeu8(pixels, i, values[i + 1]) end
        source:WritePixelsBuffer(Vector2.zero, Vector2.new(2, 2), pixels)
        local sampled = service:CreateEditableImage({Size = Vector2.new(4, 4)})
        sampled:SampleImageProjected(mesh, source, projection, sampling())
        local function get(img, x, y)
            local b = img:ReadPixelsBuffer(Vector2.new(x, y), Vector2.new(1, 1))
            return string.format("%d,%d,%d,%d", buffer.readu8(b, 0), buffer.readu8(b, 1),
                buffer.readu8(b, 2), buffer.readu8(b, 3))
        end
        print("sample projected", get(sampled, 0, 0), get(sampled, 3, 0),
            get(sampled, 0, 3), get(sampled, 3, 3))

        local guard = service:CreateEditableImage({Size = Vector2.new(2, 2)})
        guard:DrawRectangle(Vector2.zero, guard.Size, Color3.fromRGB(1, 2, 3))
        local before = get(guard, 1, 1)
        guard:DrawImageProjected(mesh, projection, brush(decal, {BlendIntensity = 0}))
        print("intensity zero", guard:ReadPixelsBuffer(Vector2.zero, Vector2.new(1, 1)) ~= nil, before, get(guard, 1, 1))
        before = get(guard, 1, 1)
        local unchanged_ok = pcall(function()
            return guard:DrawImageProjected(mesh, projection, brush(decal, {BlendIntensity = 2}))
        end)
        print("unchanged", unchanged_ok, before, get(guard, 1, 1))

        for _, field in {"Decal", "FadeAngle", "BlendIntensity"} do
            local config = brush(decal)
            config[field] = nil
            print("draw", pcall(function() return guard:DrawImageProjected(mesh, projection, config) end))
        end
        for _, field in {"AlphaBlendType", "ColorBlendType", "FadeAngle"} do
            local config = sampling()
            config[field] = nil
            print("sample", pcall(function() return guard:SampleImageProjected(mesh, source, projection, config) end))
        end
        print("decal only", pcall(function() return guard:DrawImageProjected(mesh, projection, {Decal = decal}) end))
        print("empty sample", pcall(function() return guard:SampleImageProjected(mesh, source, projection, {}) end))
        print("nothing drawn", before == get(guard, 1, 1))
        for _, field in {"AlphaBlendType", "ColorBlendType"} do
            local config = brush(decal)
            config[field] = nil
            print("optional", pcall(function() return target:DrawImageProjected(mesh, projection, config) end))
        end
        for _, field in {"Position", "Direction", "Size", "Up"} do
            local config = table.clone(projection)
            config[field] = nil
            print("drawing", pcall(function() return target:DrawImageProjected(mesh, config, brush(decal)) end))
            print("sampling", pcall(function() return target:SampleImageProjected(mesh, source, config, sampling()) end))
        end

        print("projection errors",
            (pcall(function() return target:DrawImageProjected(Instance.new("Part"), projection, brush(decal)) end)),
            (pcall(function() return target:DrawImageProjected(mesh, {}, brush(decal)) end)),
            (pcall(function() return target:DrawImageProjected(mesh, {
                Direction = Vector3.new(0, 0, 0), Position = Vector3.new(0, 0, 0),
                Size = Vector3.new(1, 1, 1), Up = Vector3.new(0, 1, 0),
            }, brush(decal)) end)),
            (pcall(function() return target:DrawImageProjected(mesh, projection, {}) end)),
            (pcall(function() return target:DrawImageProjected(mesh, projection, brush(Instance.new("Part"))) end)),
            (pcall(function() return target:DrawImageProjected(mesh, projection, brush(decal, {FadeAngle = 200})) end)),
            (pcall(function() return target:DrawImageProjected(mesh, projection, brush(decal, {BlendIntensity = 2})) end)),
            (pcall(function() return target:SampleImageProjected(mesh, "bad", projection, sampling()) end)),
            (pcall(function() return target:SampleImageProjected(mesh, source, projection, sampling({FadeAngle = -1})) end)),
            (pcall(function() return target:SampleImageProjected(mesh, source, projection) end)),
            (pcall(function() return target:DrawImageProjected() end)))

        local doomed = service:CreateEditableImage({Size = Vector2.new(2, 2)})
        doomed:Destroy()
        print("destroyed projection",
            (pcall(function() return target:DrawImageProjected(mesh, projection, brush(doomed)) end)),
            (pcall(function() return target:SampleImageProjected(mesh, doomed, projection, sampling()) end)))
        local deadMesh = service:CreateEditableMesh()
        deadMesh:Destroy()
        print("mesh destroyed",
            (pcall(function() return target:DrawImageProjected(deadMesh, projection, brush(decal)) end)))
        "#,
        0,
        &[
            "before destroy 4 4 false 4",
            "after destroy false true false",
            "draw projected 255 0 255 255 255",
            "sample projected 255,0,0,255 0,255,0,255 0,0,255,255 255,255,255,255",
            "intensity zero true 1,2,3,255 255,0,0,255",
            "unchanged false 255,0,0,255 255,0,0,255",
            "draw false EditableImage::DrawImageProjected Param BrushConfig, is missing Decal",
            "draw false EditableImage::DrawImageProjected Param BrushConfig, is missing FadeAngle",
            "draw false EditableImage::DrawImageProjected Param BrushConfig, is missing BlendIntensity",
            "sample false EditableImage::DrawImageProjected Param SampleImageProjectedBrushConfig, is missing AlphaBlendType",
            "sample false EditableImage::DrawImageProjected Param SampleImageProjectedBrushConfig, is missing ColorBlendType",
            "sample false EditableImage::DrawImageProjected Param SampleImageProjectedBrushConfig, is missing FadeAngle",
            "decal only false EditableImage::DrawImageProjected Param BrushConfig, is missing FadeAngle",
            "empty sample false EditableImage::DrawImageProjected Param SampleImageProjectedBrushConfig, is missing AlphaBlendType",
            "nothing drawn true",
            "optional true",
            "optional true",
            "drawing false EditableImage::DrawImageProjected Param ProjectionParams, is missing Position",
            "sampling false EditableImage::DrawImageProjected Param ProjectionParams, is missing Position",
            "drawing false EditableImage::DrawImageProjected Param ProjectionParams, is missing Direction",
            "sampling false EditableImage::DrawImageProjected Param ProjectionParams, is missing Direction",
            "drawing false EditableImage::DrawImageProjected Param ProjectionParams, is missing Size",
            "sampling false EditableImage::DrawImageProjected Param ProjectionParams, is missing Size",
            "drawing false EditableImage::DrawImageProjected Param ProjectionParams, is missing Up",
            "sampling false EditableImage::DrawImageProjected Param ProjectionParams, is missing Up",
            "projection errors false false false false false false false false false false false",
            "destroyed projection false false",
            "mesh destroyed false",
        ],
    );
}

#[test]
fn projected_draws_name_the_missing_dictionary_fields() {
    expect_core(
        r###"
        local assets = game:GetService("AssetService")
        local mesh = assets:CreateEditableMesh()
        local red = assets:CreateEditableImage({ Size = Vector2.new(2, 2) })
        local target = assets:CreateEditableImage({ Size = Vector2.new(4, 4) })
        local projection = {
            Direction = Vector3.new(0, 0, -1),
            Position = Vector3.new(0, 0, 1),
            Size = Vector3.one,
            Up = Vector3.yAxis,
        }
        local function report(brush, params)
            print(pcall(target.DrawImageProjected, target, mesh, params or projection, brush))
        end
        report({ Decal = red, FadeAngle = 90, BlendIntensity = 1 })
        report({})
        report({ Decal = red })
        report({ Decal = red, FadeAngle = 90 })
        report({ Decal = red }, { Direction = Vector3.zAxis, Size = Vector3.one, Up = Vector3.yAxis })
        print(pcall(target.DrawImageProjected, target, nil, {}, {}))
        "###,
        0,
        &[
            "true",
            "false EditableImage::DrawImageProjected Param BrushConfig, is missing Decal",
            "false EditableImage::DrawImageProjected Param BrushConfig, is missing FadeAngle",
            "false EditableImage::DrawImageProjected Param BrushConfig, is missing BlendIntensity",
            "false EditableImage::DrawImageProjected Param ProjectionParams, is missing Position",
            "false EditableImage::DrawImageProjected Param ProjectionParams, is missing Direction",
        ],
    );
}
