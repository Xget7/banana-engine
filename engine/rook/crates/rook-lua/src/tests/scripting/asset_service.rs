use crate::Runtime;
use crate::runtime::scheduler::Clock;
use crate::tests::*;
use rook_dom::Dom;

#[test]
fn create_and_copy_editable_meshes_and_images() {
    expect(
        r#"
        local service = game:GetService("AssetService")
        local mesh = service:CreateEditableMesh()
        print("mesh", mesh.ClassName, mesh:IsA("EditableMesh"), mesh.FixedSize, #mesh:GetVertices())
        local a = mesh:AddVertex(Vector3.new(0, 0, 0))
        local b = mesh:AddVertex(Vector3.new(2, 0, 0))
        local c = mesh:AddVertex(Vector3.new(0, 2, 0))
        local f = mesh:AddTriangle(a, b, c)
        local content = Content.fromObject(mesh)
        print("mesh content", content.SourceType.Name, content.Object == mesh, tostring(content))
        local copy = service:CreateEditableMeshAsync(content)
        print("mesh copy", copy ~= mesh, copy.FixedSize, #copy:GetVertices(), copy:GetFaceVertices(f)[1] == a)
        print("copy fixed", (pcall(function() return copy:AddVertex(Vector3.new()) end)))
        local mutable = service:CreateEditableMeshAsync(content, {FixedSize = false})
        mutable:AddVertex(Vector3.new(5, 5, 5))
        print("copy mutable", mutable.FixedSize, #mutable:GetVertices(), #copy:GetVertices(), #mesh:GetVertices())
        mesh:SetPosition(a, Vector3.new(9, 9, 9))
        print("snapshot", copy:GetPosition(a).X, mesh:GetPosition(a).X)
        print("mesh errors",
            (pcall(function() return service:CreateEditableMeshAsync(Content.fromAssetId(123)) end)),
            (pcall(function() return service:CreateEditableMeshAsync(Content.fromObject(mesh), {FixedSize = 5}) end)),
            (pcall(function() return service:CreateEditableMeshAsync("bad") end)),
            (pcall(function() return service:CreateEditableMesh(5) end)))

        local image = service:CreateEditableImage()
        local small = service:CreateEditableImage({Size = Vector2.new(32, 16)})
        print("images", image.ClassName, image.Size.X, image.Size.Y, small.Size.X, small.Size.Y)
        local ic = Content.fromObject(small)
        print("image content", ic.SourceType.Name, ic.Object == small, tostring(ic))
        local icopy = service:CreateEditableImageAsync(ic)
        print("image copy", icopy ~= small, icopy.Size.X, icopy.Size.Y)
        print("image errors",
            (pcall(function() return service:CreateEditableImage({Size = Vector2.new(2048, 1)}) end)),
            (pcall(function() return service:CreateEditableImage({Size = 5}) end)),
            (pcall(function() return service:CreateEditableImageAsync(Content.fromObject(mesh)) end)),
            (pcall(function() return service:CreateEditableImageAsync(Content.fromAssetId(1)) end)))
        "#,
        0,
        &[
            "mesh EditableMesh true false 0",
            "mesh content Object true Content{SourceType=Object, Object=EditableMesh}",
            "mesh copy true true 3 true",
            "copy fixed false",
            "copy mutable false 4 3 3",
            "snapshot 0 9",
            "mesh errors false false false false",
            "images EditableImage 512 512 32 16",
            "image content Object true Content{SourceType=Object, Object=EditableImage}",
            "image copy true 32 16",
            "image errors false false false false",
        ],
    );
}

#[test]
fn opaque_data_model_content_snapshots() {
    expect(
        r#"
        local service = game:GetService("AssetService")
        local mesh = service:CreateEditableMesh()
        local v = mesh:AddVertex(Vector3.new(1, 2, 3))
        local ok, opaque = service:CreateDataModelContentAsync(Content.fromObject(mesh))
        print("opaque mesh", ok == Enum.CreateContentResult.Success, opaque.SourceType.Name, opaque.Uri == nil, opaque.Object == nil, tostring(opaque))
        mesh:SetPosition(v, Vector3.new(9, 9, 9))
        local copy = service:CreateEditableMeshAsync(opaque)
        print("opaque copy", copy.FixedSize, copy:GetPosition(v).X, copy:GetPosition(v).Y, #copy:GetVertices())
        local image = service:CreateEditableImage({Size = Vector2.new(4, 3)})
        local ok2, opaqueImage = service:CreateDataModelContentAsync(Content.fromObject(image))
        local icopy = service:CreateEditableImageAsync(opaqueImage)
        print("opaque image", ok2 == Enum.CreateContentResult.Success, opaqueImage.SourceType.Name, icopy.Size.X, icopy.Size.Y)
        print("opaque errors",
            (pcall(function() return service:CreateDataModelContentAsync(Content.fromAssetId(1)) end)),
            (pcall(function() return service:CreateDataModelContentAsync(Content.none) end)),
            (pcall(function() return service:CreateDataModelContentAsync(5) end)),
            (pcall(function() return service:CreateEditableMeshAsync(opaqueImage) end)))
        print("opaque contents differ", opaque ~= opaqueImage, opaque == opaque)
        "#,
        0,
        &[
            "opaque mesh true Opaque true true Content{SourceType=Opaque}",
            "opaque copy true 1 2 1",
            "opaque image true Opaque 4 3",
            "opaque errors false false false false",
            "opaque contents differ true true",
        ],
    );
}

#[test]
fn mesh_parts_decals_and_surface_appearances() {
    expect(
        r#"
        local service = game:GetService("AssetService")
        local mesh = service:CreateEditableMesh()
        local a = mesh:AddVertex(Vector3.new(0, 0, 0))
        local b = mesh:AddVertex(Vector3.new(1, 0, 0))
        local c = mesh:AddVertex(Vector3.new(0, 1, 0))
        mesh:AddTriangle(a, b, c)
        local image = service:CreateEditableImage({Size = Vector2.new(8, 8)})
        local meshContent = Content.fromObject(mesh)
        local imageContent = Content.fromObject(image)

        local mp = service:CreateMeshPartAsync(meshContent, {
            CollisionFidelity = Enum.CollisionFidelity.Hull,
            RenderFidelity = Enum.RenderFidelity.Precise,
            FluidFidelity = Enum.FluidFidelity.UsePreciseGeometry,
        })
        print("meshpart", mp.ClassName, mp.Parent == nil, mp.RenderFidelity.Name, mp.FluidFidelity.Name, mp.CollisionFidelity.Name)
        local plain = service:CreateMeshPartAsync(Content.fromAssetId(123))
        print("meshpart default", plain.RenderFidelity.Name, plain.FluidFidelity.Name)
        print("meshpart errors",
            (pcall(function() return service:CreateMeshPartAsync(imageContent) end)),
            (pcall(function() return service:CreateMeshPartAsync(Content.none) end)),
            (pcall(function() return service:CreateMeshPartAsync("bad") end)),
            (pcall(function() return service:CreateMeshPartAsync(meshContent, {RenderFidelity = 5}) end)),
            (pcall(function() return service:CreateMeshPartAsync(meshContent, 5) end)))

        local sa = service:CreateSurfaceAppearanceAsync({
            ColorMap = imageContent,
            NormalMap = Content.fromAssetId(5),
            RoughnessMap = Content.fromUri("rbxasset://x.png"),
            MetalnessMap = imageContent,
            EmissiveMask = Content.fromAssetId(6),
            Unknown = 1,
        })
        print("surface", sa.ClassName, sa.Parent == nil, sa.ColorMapContent.Object == image,
            sa.MetalnessMapContent.Object == image, sa.NormalMapContent.Uri, sa.RoughnessMapContent.Uri, sa.EmissiveMaskContent.Uri)
        print("surface errors",
            (pcall(function() return service:CreateSurfaceAppearanceAsync("bad") end)),
            (pcall(function() return service:CreateSurfaceAppearanceAsync({ColorMap = 5}) end)))

        local decal = service:CreateDecalAsync({
            TextureContent = imageContent,
            NormalMapContent = imageContent,
            RoughnessMapContent = imageContent,
        })
        print("decal", decal.ClassName, decal.Parent == nil, decal.TextureContent.Object == image,
            decal.NormalMapContent.Object == image, decal.RoughnessMapContent.Object == image)
        print("decal errors",
            (pcall(function() return service:CreateDecalAsync({}) end)),
            (pcall(function() return service:CreateDecalAsync({TextureContent = Content.fromAssetId(1)}) end)),
            (pcall(function() return service:CreateDecalAsync({TextureContent = Content.fromUri("rbxasset://r.png")}) end)),
            (pcall(function() return service:CreateDecalAsync({TextureContent = 5}) end)),
            (pcall(function() return service:CreateDecalAsync("bad") end)))

        local target = Instance.new("Decal")
        target.TextureContent = imageContent
        service:ComposeDecalAsync(target, {
            {ColorMap = Content.fromAssetId(6), NormalMap = Content.fromAssetId(7), UVScale = Vector2.new(1, 1)},
        })
        print("composed", target.TextureContent.SourceType.Name, target.NormalMapContent.SourceType.Name)
        local tooMany = {}
        for i = 1, 9 do tooMany[i] = {ColorMap = Content.fromAssetId(6)} end
        print("compose errors",
            (pcall(function() return service:ComposeDecalAsync(Instance.new("Part"), {{ColorMap = imageContent}}) end)),
            (pcall(function() return service:ComposeDecalAsync(target, tooMany) end)),
            (pcall(function() return service:ComposeDecalAsync(target, {{NormalMap = imageContent}}) end)),
            (pcall(function() return service:ComposeDecalAsync(target, {{ColorMap = 5}}) end)),
            (pcall(function() return service:ComposeDecalAsync(target, "bad") end)))
        "#,
        0,
        &[
            "meshpart MeshPart true Precise UsePreciseGeometry Hull",
            "meshpart default Automatic Automatic",
            "meshpart errors false false false false false",
            "surface SurfaceAppearance true true true rbxassetid://5 rbxasset://x.png rbxassetid://6",
            "surface errors false false",
            "decal Decal true true true true",
            "decal errors false false false false false",
            "composed None None",
            "compose errors false false false false false",
        ],
    );
}

#[test]
fn create_mesh_part_async_defaults_collision_fidelity_and_keeps_hull() {
    expect(
        r#"
        local service = game:GetService("AssetService")
        local mesh = service:CreateEditableMesh()
        local a = mesh:AddVertex(Vector3.new(0, 0, 0))
        local b = mesh:AddVertex(Vector3.new(1, 0, 0))
        local c = mesh:AddVertex(Vector3.new(0, 1, 0))
        mesh:AddTriangle(a, b, c)
        local content = Content.fromObject(mesh)
        local plain = service:CreateMeshPartAsync(content)
        print("default", plain.ClassName, plain.Parent == nil,
            plain.RenderFidelity.Name, plain.FluidFidelity.Name, plain.CollisionFidelity.Name)
        local empty = service:CreateMeshPartAsync(content, {})
        print("empty options", empty.CollisionFidelity.Name)
        local renderOnly = service:CreateMeshPartAsync(content, {RenderFidelity = Enum.RenderFidelity.Precise})
        print("render only", renderOnly.CollisionFidelity.Name, renderOnly.RenderFidelity.Name)
        local explicitDefault = service:CreateMeshPartAsync(content, {CollisionFidelity = Enum.CollisionFidelity.Default})
        print("explicit default", explicitDefault.CollisionFidelity.Name)
        local hull = service:CreateMeshPartAsync(content, {CollisionFidelity = Enum.CollisionFidelity.Hull})
        print("explicit hull", hull.CollisionFidelity.Name)
        print("source unchanged", #mesh:GetVertices(), #mesh:GetFaces())
        "#,
        0,
        &[
            "default MeshPart true Automatic Automatic Default",
            "empty options Default",
            "render only Default Precise",
            "explicit default Default",
            "explicit hull Hull",
            "source unchanged 3 1",
        ],
    );
}

#[test]
fn compose_decal_rejects_object_layers_without_changing_the_target() {
    expect(
        r#"
        local service = game:GetService("AssetService")
        local image = service:CreateEditableImage({Size = Vector2.new(2, 2)})
        local objectContent = Content.fromObject(image)
        local colorUri = Content.fromAssetId(123)
        local normalUri = Content.fromUri("rbxasset://normal.png")
        local target = Instance.new("Decal")
        target.TextureContent = Content.fromAssetId(10)
        target.ColorMapContent = colorUri
        local function state()
            return target.TextureContent.SourceType.Name,
                target.TextureContent == Content.fromAssetId(10),
                target.ColorMapContent == colorUri,
                target.NormalMapContent.SourceType.Name,
                target.MetalnessMapContent.SourceType.Name,
                target.RoughnessMapContent.SourceType.Name,
                target.EmissiveMaskContent.SourceType.Name
        end
        local ok, err = pcall(function()
            return service:ComposeDecalAsync(target, {{ColorMap = objectContent}})
        end)
        print("reject color", ok,
            tostring(err) == "AssetService:ComposeDecalAsync Key 'ColorMap' should be a Content URI")
        print("color unchanged", state())
        local ok2, err2 = pcall(function()
            return service:ComposeDecalAsync(target, {{ColorMap = colorUri, NormalMap = objectContent}})
        end)
        print("reject optional", ok2,
            tostring(err2) == "AssetService:ComposeDecalAsync Key 'NormalMap' should be a Content URI")
        print("optional unchanged", state())
        service:ComposeDecalAsync(target, {{ColorMap = colorUri, NormalMap = normalUri}})
        print("valid control", target.TextureContent.SourceType.Name,
            target.ColorMapContent.SourceType.Name,
            target.NormalMapContent.SourceType.Name,
            target.MetalnessMapContent.SourceType.Name,
            target.RoughnessMapContent.SourceType.Name,
            target.EmissiveMaskContent.SourceType.Name)
        "#,
        0,
        &[
            "reject color false true",
            "color unchanged Uri true true None None None None",
            "reject optional false true",
            "optional unchanged Uri true true None None None None",
            "valid control None None None None None None",
        ],
    );
}

#[test]
fn web_backed_members_fail_clearly_offline() {
    expect(
        r#"
        local service = game:GetService("AssetService")
        local model = Instance.new("Model")
        local image = service:CreateEditableImage({Size = Vector2.new(4, 4)})
        local search = Instance.new("AudioSearchParams")
        local function offline(label, f)
            local ok, err = pcall(f)
            local text = tostring(err)
            print(label, ok, text:find("not available offline", 1, true) ~= nil,
                text:find("is not implemented in Rook yet", 1, true) ~= nil)
        end
        offline("CreateAssetAsync", function() return service:CreateAssetAsync(model, Enum.AssetType.Model) end)
        offline("CreateAssetVersionAsync", function() return service:CreateAssetVersionAsync(model, Enum.AssetType.Model, 123) end)
        offline("CreatePlaceAsync", function() return service:CreatePlaceAsync("Place", 1, "Desc") end)
        offline("GetAssetIdsForPackageAsync", function() return service:GetAssetIdsForPackageAsync(123) end)
        offline("GetAssetIdsForPackage", function() return service:GetAssetIdsForPackage(123) end)
        offline("GetAudioMetadataAsync", function() return service:GetAudioMetadataAsync({1, 2}) end)
        offline("GetBundleDetailsAsync", function() return service:GetBundleDetailsAsync(14) end)
        offline("GetGamePlacesAsync", function() return service:GetGamePlacesAsync() end)
        offline("LoadAssetAsync", function() return service:LoadAssetAsync(257) end)
        offline("SavePlaceAsync", function() return service:SavePlaceAsync({PlaceId = 1}) end)
        offline("SearchAudioAsync", function() return service:SearchAudioAsync(search) end)
        offline("SearchAudio", function() return service:SearchAudio(search) end)
        offline("GetCreatorAssetID", function() return service:GetCreatorAssetID(5) end)
        print("removed", (pcall(function() return service:CreatePlaceInPlayerInventoryAsync(Instance.new("Player"), "Place", 1, "") end)))
        print("prompt", (pcall(function() return service:PromptCreatePlatformContentAsync(Instance.new("Player"), image, Enum.AssetType.Image) end)))
        print("promptvideo", (pcall(function() return service:PromptImportAnimationClipFromVideoAsync(Instance.new("Player"), function() end) end)))
        local invalid = {}
        local function bad(label, f)
            local ok = pcall(f)
            if ok then table.insert(invalid, label) end
        end
        bad("asset object", function() return service:CreateAssetAsync("bad", Enum.AssetType.Model) end)
        bad("asset type", function() return service:CreateAssetAsync(model, "bad") end)
        bad("asset version id", function() return service:CreateAssetVersionAsync(model, Enum.AssetType.Model, "abc") end)
        bad("place name", function() return service:CreatePlaceAsync(nil, 1) end)
        bad("place id", function() return service:CreatePlaceAsync("Place", "abc") end)
        bad("package id", function() return service:GetAssetIdsForPackageAsync("abc") end)
        bad("audio table", function() return service:GetAudioMetadataAsync("abc") end)
        bad("bundle id", function() return service:GetBundleDetailsAsync("abc") end)
        bad("load id", function() return service:LoadAssetAsync("abc") end)
        bad("save options", function() return service:SavePlaceAsync("abc") end)
        bad("search params", function() return service:SearchAudioAsync(Instance.new("Part")) end)
        bad("creator id", function() return service:GetCreatorAssetID("abc") end)
        bad("removed player", function() return service:CreatePlaceInPlayerInventoryAsync(Instance.new("Part"), "Place", 1) end)
        bad("prompt player", function() return service:PromptCreatePlatformContentAsync(Instance.new("Part"), image, Enum.AssetType.Image) end)
        bad("prompt type", function() return service:PromptCreatePlatformContentAsync(Instance.new("Player"), image, Enum.AssetType.Model) end)
        bad("prompt callback", function() return service:PromptImportAnimationClipFromVideoAsync(Instance.new("Player"), 5) end)
        print("invalid rejected", #invalid == 0)
        if #invalid > 0 then print("unexpected", table.concat(invalid, ",")) end
        "#,
        0,
        &[
            "CreateAssetAsync false true false",
            "CreateAssetVersionAsync false true false",
            "CreatePlaceAsync false true false",
            "GetAssetIdsForPackageAsync false true false",
            "GetAssetIdsForPackage false true false",
            "GetAudioMetadataAsync false true false",
            "GetBundleDetailsAsync false true false",
            "GetGamePlacesAsync false true false",
            "LoadAssetAsync false true false",
            "SavePlaceAsync false true false",
            "SearchAudioAsync false true false",
            "SearchAudio false true false",
            "GetCreatorAssetID false true false",
            "removed false",
            "prompt false",
            "promptvideo false",
            "invalid rejected true",
        ],
    );
}

#[test]
fn refusals_read_as_studio_words_them() {
    expect(
        r#"
        local service = game:GetService("AssetService")
        local mesh = service:CreateEditableMesh()
        local content = Content.fromObject(mesh)
        for _, call in {
            { "CreateDataModelContentAsync", Content.none },
            { "CreateEditableImageAsync", Content.none },
            { "CreateEditableImageAsync", content },
            { "GetAudioMetadataAsync", 5 },
        } do
            print(select(2, pcall(service[call[1]], service, call[2])))
        end
        mesh:Destroy()
        print(select(2, pcall(service.CreateMeshPartAsync, service, content)))
        print(type(service.CreatePlatformContentAsync), type(service.GetComposedDecalLayers))
        "#,
        0,
        &[
            "The input content type is not supported by AssetService::CreateDataModelContentAsync yet!",
            "Failed to load texture",
            "AssetService:CreateEditableImageAsync: Object is expected to be an EditableImage",
            "Unable to cast double to Array",
            "Invalid mesh. Cannot create a MeshPart from an empty mesh. Mesh has no faces.",
            "function function",
        ],
    );
}

#[test]
fn only_a_client_runs_out_of_editable_memory() {
    for (client, expected) in [
        (true, "8 7 true true false true"),
        (false, "12 12 true true true true"),
    ] {
        let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        rt.world_mut().is_client = client;
        rt.run_source(
            "Workspace.Script",
            r#"
            local service = game:GetService("AssetService")
            local meshes = {}
            for i = 1, 12 do
                meshes[i] = service:CreateEditableMesh()
                if not meshes[i] then
                    break
                end
            end
            local held = #meshes
            local function image(width, height)
                return service:CreateEditableImage({Size = Vector2.new(width, height)}) ~= nil
            end
            for i = 6, held do
                meshes[i]:Destroy()
            end
            local images = 0
            while images < 12 and image(1024, 1024) do
                images += 1
            end
            local most, rest, over = image(1024, 519), image(32, 1), image(1, 1)
            meshes[1]:Destroy()
            print(held, images, most, rest, over, service:CreateEditableMesh() ~= nil)
            "#,
            None,
        )
        .unwrap();
        let lines: Vec<_> = rt.take_log().into_iter().map(|e| e.message).collect();
        assert_eq!(lines, [expected], "client {client}");
    }
}
