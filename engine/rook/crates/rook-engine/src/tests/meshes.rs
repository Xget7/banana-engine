//! EditableMesh integration: scripts build and edit offline mesh geometry
//! on a server and a client. Nothing here is drawn or collided with.

use crate::tests::*;

fn add_editable_mesh(dm: &DataModel, name: &str) -> InstanceId {
    let mut w = dm.runtime().world_mut();
    let workspace = w.dom.find_service("Workspace").unwrap();
    let id = w.dom.create_by_name("EditableMesh").unwrap();
    w.dom.set_name(id, name.into()).unwrap();
    w.dom.set_parent(id, Some(workspace)).unwrap();
    id
}

fn add_editable_mesh_under(server: &Server, name: &str) -> InstanceId {
    let mut w = server.runtime.world_mut();
    let workspace = w.dom.find_service("Workspace").unwrap();
    let id = w.dom.create_by_name("EditableMesh").unwrap();
    w.dom.set_name(id, name.into()).unwrap();
    w.dom.set_parent(id, Some(workspace)).unwrap();
    id
}

#[test]
fn server_script_edits_editable_mesh_without_rendering_it() {
    let mut s = Server::new(&Options::default()).unwrap();
    let mesh = add_editable_mesh_under(&s, "Mesh");
    s.start();
    s.take_render_changes();
    s.run_extra_script(
        r#"
        local m = workspace.Mesh
        local a = m:AddVertex(Vector3.new(0, 0, 0))
        local b = m:AddVertex(Vector3.new(4, 0, 0))
        local c = m:AddVertex(Vector3.new(0, 4, 0))
        local f = m:AddTriangle(a, b, c)
        local n = m:AddNormal(Vector3.new(0, 0, 1))
        m:SetFaceNormals(f, {n, n, n})
        local hit = m:RaycastLocal(Vector3.new(1, 1, 3), Vector3.new(0, 0, -4))
        local closest = m:FindClosestPointOnSurface(Vector3.new(1, 1, 3))
        print("server mesh", hit == nil, closest == f, m:GetSize().X, m:GetSize().Y, #m:GetVertices())
        local q = m:AddFace(a, b, m:AddVertex(Vector3.new(4, 4, 0)), c)
        m:Triangulate()
        print("triangles", #m:GetFaces(), m:GetFaces()[1] == f, m:GetFaces()[2] == q, (pcall(function() return m:GetFaceVertices(q) end)))
        m:Destroy()
        print("destroyed", (pcall(function() return m:GetVertices() end)))
        "#,
    )
    .unwrap();
    assert_eq!(
        lines(&s),
        [
            "server mesh false true 4 4 3",
            "triangles 3 true false false",
            "destroyed true",
        ]
    );
    let changes = s.take_render_changes();
    assert!(!changes.full, "EditableMesh edits draw nothing yet");
    assert!(changes.parts.is_empty());
    assert!(s.runtime().world().dom.editable_mesh(mesh).is_none());
}

#[test]
fn client_script_edits_editable_mesh_locally() {
    let mut client = DataModel::new_client(&Options::default()).unwrap();
    let mesh = add_editable_mesh(&client, "Mesh");
    client
        .run_extra_script(
            r#"
            local m = workspace.Mesh
            local v = m:BatchAdd(Enum.MeshAttribute.Vertex, {
                Vector3.new(0, 0, 0), Vector3.new(2, 0, 0), Vector3.new(0, 2, 0),
            })
            local f = m:BatchAdd(Enum.MeshAttribute.Face, {{v[1], v[2], v[3]}})[1]
            m:SetFaceUVs(f, {m:AddUV(Vector2.new(0, 0)), m:AddUV(Vector2.new(1, 0)), m:AddUV(Vector2.new(0, 1))})
            print("client mesh", #m:GetVertices(), f ~= nil, m.FixedSize)
            local bone = m:AddBone({Name = "Jaw", CFrame = CFrame.new(), Virtual = true})
            m:SetVertexBones(v[1], {bone})
            m:SetVertexBoneWeights(v[1], {1})
            print("client bone", m:GetBoneName(bone), m:GetVertexBoneWeights(v[1])[1])
            m:Clear()
            print("cleared", #m:GetVertices(), #m:GetFaces(), #m:GetBones())
            "#,
        )
        .unwrap();
    let out = step_until(&mut client, |out| out.iter().any(|l| l == "cleared 0 0 0"));
    assert_eq!(
        out,
        [
            "client mesh 3 true false",
            "client bone Jaw 1",
            "cleared 0 0 0",
        ]
    );
    assert!(client.runtime().world().dom.editable_mesh(mesh).is_some());
}

#[test]
fn scripts_create_assets_locally_through_asset_service() {
    let mut s = Server::new(&Options::default()).unwrap();
    s.start();
    s.run_extra_script(
        r#"
        local service = game:GetService("AssetService")
        local mesh = service:CreateEditableMesh()
        local a = mesh:AddVertex(Vector3.new(0, 0, 0))
        local b = mesh:AddVertex(Vector3.new(2, 0, 0))
        local c = mesh:AddVertex(Vector3.new(0, 2, 0))
        local f = mesh:AddTriangle(a, b, c)
        local content = Content.fromObject(mesh)
        local copy = service:CreateEditableMeshAsync(content)
        local part = service:CreateMeshPartAsync(content, {
            CollisionFidelity = Enum.CollisionFidelity.Hull,
            RenderFidelity = Enum.RenderFidelity.Precise,
            FluidFidelity = Enum.FluidFidelity.UsePreciseGeometry,
        })
        print("asset mesh", mesh.FixedSize, copy.FixedSize, copy:GetFaceVertices(f)[1] == a,
            part.ClassName, part.Parent == nil, part.RenderFidelity.Name, part.FluidFidelity.Name)
        local image = service:CreateEditableImage({Size = Vector2.new(4, 4)})
        local decal = service:CreateDecalAsync({TextureContent = Content.fromObject(image)})
        print("asset image", image.Size.X, image.Size.Y, decal.TextureContent.Object == image)
        local ok, opaque = service:CreateDataModelContentAsync(content)
        print("asset opaque", ok == Enum.CreateContentResult.Success, opaque.SourceType.Name)
        local offlineOk, offlineErr = pcall(function() return service:LoadAssetAsync(1) end)
        print("asset offline", offlineOk, tostring(offlineErr):find("offline", 1, true) ~= nil)
        "#,
    )
    .unwrap();
    assert_eq!(
        lines(&s),
        [
            "asset mesh false true true MeshPart true Precise UsePreciseGeometry",
            "asset image 4 4 true",
            "asset opaque true Opaque",
            "asset offline false true",
        ]
    );
    let _ = s.take_render_changes();
}

#[test]
fn client_script_uses_local_asset_service() {
    let mut client = DataModel::new_client(&Options::default()).unwrap();
    client
        .run_extra_script(
            r#"
            local service = game:GetService("AssetService")
            local mesh = service:CreateEditableMesh()
            mesh:AddVertex(Vector3.new(1, 2, 3))
            local copy = service:CreateEditableMeshAsync(Content.fromObject(mesh))
            local image = service:CreateEditableImage({Size = Vector2.new(2, 6)})
            print("client assets", #copy:GetVertices(), copy:GetPosition(copy:GetVertices()[1]).Z, image.Size.X, image.Size.Y)
            "#,
        )
        .unwrap();
    let out = step_until(&mut client, |out| {
        out.iter().any(|l| l == "client assets 1 3 2 6")
    });
    assert_eq!(out, ["client assets 1 3 2 6"]);
}

#[test]
fn scripts_edit_editable_images_and_destroy_cleans_up() {
    let mut s = Server::new(&Options::default()).unwrap();
    s.start();
    s.take_render_changes();
    s.run_extra_script(
        r#"
        local service = game:GetService("AssetService")
        local image = service:CreateEditableImage({Size = Vector2.new(6, 6)})
        image:DrawRectangle(Vector2.zero, Vector2.new(2, 2), Color3.fromRGB(255, 0, 0))
        local src = service:CreateEditableImage({Size = Vector2.new(2, 2)})
        src:DrawRectangle(Vector2.zero, Vector2.new(2, 2), Color3.fromRGB(0, 255, 0))
        image:DrawImage(Vector2.new(2, 2), src)
        local circle = service:CreateEditableImage({Size = Vector2.new(5, 5)})
        circle:DrawCircle(Vector2.new(2, 2), 1, Color3.fromRGB(0, 0, 255), 0,
            Enum.ImageCombineType.Overwrite, Enum.AntiAliasing.Disabled)
        local pixels = circle:ReadPixelsBuffer(Vector2.new(2, 2), Vector2.new(1, 1))
        local composite = image:ReadPixelsBuffer(Vector2.new(3, 3), Vector2.new(1, 1))
        local rect = image:ReadPixelsBuffer(Vector2.new(1, 1), Vector2.new(1, 1))
        print("image draws", buffer.readu8(pixels, 2), buffer.readu8(pixels, 3),
            buffer.readu8(composite, 1), buffer.readu8(rect, 0), buffer.readu8(rect, 3))
        local buf = buffer.create(4)
        buffer.writeu8(buf, 0, 10)
        buffer.writeu8(buf, 1, 20)
        buffer.writeu8(buf, 2, 30)
        buffer.writeu8(buf, 3, 255)
        image:WritePixelsBuffer(Vector2.new(5, 5), Vector2.new(1, 1), buf)
        local back = image:ReadPixelsBuffer(Vector2.new(5, 5), Vector2.new(1, 1))
        print("image buffer", buffer.readu8(back, 0), buffer.readu8(back, 2))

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
        local decal = service:CreateEditableImage({Size = Vector2.new(2, 2)})
        decal:DrawRectangle(Vector2.zero, Vector2.new(2, 2), Color3.fromRGB(255, 0, 0))
        local drawn = service:CreateEditableImage({Size = Vector2.new(4, 4)})
        drawn:DrawImageProjected(mesh, projection, {
            Decal = decal, AlphaBlendType = Enum.ImageAlphaType.Default,
            ColorBlendType = Enum.ImageCombineType.AlphaBlend, FadeAngle = 90, BlendIntensity = 1,
        })
        local db = drawn:ReadPixelsBuffer(Vector2.new(3, 3), Vector2.new(1, 1))
        local sampled = service:CreateEditableImage({Size = Vector2.new(4, 4)})
        sampled:SampleImageProjected(mesh, decal, projection, {
            AlphaBlendType = Enum.ImageAlphaType.Default,
            ColorBlendType = Enum.ImageCombineType.AlphaBlend, FadeAngle = 180,
        })
        local sb = sampled:ReadPixelsBuffer(Vector2.zero, Vector2.new(1, 1))
        print("image projected", buffer.readu8(db, 0), buffer.readu8(db, 1), buffer.readu8(db, 3),
            buffer.readu8(sb, 0), buffer.readu8(sb, 3))
        image:Destroy()
        print("image destroyed", (pcall(function() return image:ReadPixelsBuffer(Vector2.zero, Vector2.new(1, 1)) end)))
        "#,
    )
    .unwrap();
    assert_eq!(
        lines(&s),
        [
            "image draws 255 255 255 255 255",
            "image buffer 10 30",
            "image projected 255 0 255 255 255",
            "image destroyed false",
        ]
    );
    let changes = s.take_render_changes();
    assert!(!changes.full, "EditableImage drawing draws nothing yet");
    assert!(changes.parts.is_empty());
}

#[test]
fn wrap_methods_load_their_meshes_from_files() {
    let dir = std::env::temp_dir()
        .join("rook-engine-tests")
        .join(format!("cage-files-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("content/meshes")).unwrap();
    let corner = |x: f32, y: f32| format!("[{x},{y},0][0,0,1][{},{},0]", x + 0.5, y + 0.5);
    let triangle = |c: [(f32, f32); 3]| c.map(|(x, y)| corner(x, y)).concat();
    let (a, b, c, d) = ((-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5));
    let quad = format!(
        "version 1.01\n2\n{}{}",
        triangle([a, b, c]),
        triangle([a, c, d])
    );
    std::fs::write(dir.join("content/meshes/quad.mesh"), quad).unwrap();
    let mut s = Server::new(&install_options(&dir)).unwrap();
    {
        let mut w = s.runtime.world_mut();
        let workspace = w.dom.find_service("Workspace").unwrap();
        let mut make = |class: &str, name: &str, parent| {
            let id = w.dom.create_by_name(class).unwrap();
            w.dom.set_name(id, name.into()).unwrap();
            w.dom.set_parent(id, Some(parent)).unwrap();
            id
        };
        let part = make("MeshPart", "Head", workspace);
        let target = make("WrapTarget", "Target", part);
        let lost = make("WrapTarget", "Lost", part);
        let decal = make("Decal", "Face", part);
        make("WrapTextureTransfer", "Transfer", decal);
        let deformer = make("WrapDeformer", "Deformer", part);
        w.dom
            .set_property_by_name(part, "Anchored", Value::Bool(true))
            .unwrap();
        for (id, property, file) in [
            (part, "MeshContent", "quad"),
            (target, "CageMeshContent", "quad"),
            (lost, "CageMeshContent", "none"),
            (deformer, "CageMeshContent", "quad"),
        ] {
            let uri = format!("rbxasset://meshes/{file}.mesh");
            let content = Value::Content(rook_types::Content::from_uri(uri));
            w.dom.set_property_by_name(id, property, content).unwrap();
        }
    }
    add_script(
        &s,
        "ServerScriptService",
        "Wrap",
        "local head = workspace.Head \
         local transfer = head.Face.Transfer \
         local image = game:GetService('AssetService'):CreateEditableImage({ Size = Vector2.new(16, 16) }) \
         print(pcall(function() return head.Target:CreateTextureInCageSpaceAsync(image).Size end)) \
         print(pcall(function() return head.Target:CreateTextureInTargetSpaceAsync(image, transfer).Size end)) \
         print(select('#', transfer:PrepareProjectionMeshDataAsync())) \
         print(pcall(function() return head.Lost:CreateTextureInCageSpaceAsync(image) end)) \
         print(pcall(function() return head.Deformer:GetDeformedCFrameAsync(CFrame.new()).Position end)) \
         print(pcall(function() return #head.Deformer:CreateEditableMeshAsync():GetFaces() end)) \
         local assets, file = game:GetService('AssetService'), Content.fromUri('rbxasset://meshes/quad.mesh') \
         print(pcall(function() local m = assets:CreateEditableMeshAsync(file) return #m:GetFaces(), #m:GetVertices(), #m:GetUVs() end)) \
         print(pcall(function() local size = assets:CreateMeshPartAsync(file).Size return size.X, size.Y end))",
    );
    s.start();
    let log = step_until(&mut s, |log| log.len() >= 8);
    assert_eq!(log[..3], ["true 16, 16", "true 16, 16", "0"]);
    assert!(
        log[3].ends_with("Wrap cannot load mesh content \"rbxasset://meshes/none.mesh\" offline"),
        "{log:?}"
    );
    assert_eq!(
        log[4..],
        ["true 0, 0, 0", "true 2", "true 2 6 6", "true 1 1"]
    );
}
