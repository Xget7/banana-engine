use super::*;

fn scene() -> Dom {
    let mut dom = Dom::new();
    let standard = [
        Vec2::new(0.0, 0.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(0.0, 1.0),
    ];
    let mesh = square_mesh(&mut dom, "BodyMesh", standard);
    let part = mesh_part(&mut dom, "Body", mesh);
    let target_cage = square_mesh(&mut dom, "TargetCage", standard);
    let target = wrap_child(&mut dom, part, "WrapTarget", "Target");
    set_cage(&mut dom, target, Some(target_cage));
    let raised = [
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(1.0, 0.0, 1.0),
        Vec3::new(1.0, 1.0, 1.0),
        Vec3::new(0.0, 1.0, 1.0),
    ];
    let deformer_cage = quad_mesh(&mut dom, "DeformerCage", raised, standard);
    let deformer = wrap_child(&mut dom, part, "WrapDeformer", "Deformer");
    set_cage(&mut dom, deformer, Some(deformer_cage));
    let mismatch_cage = quad_mesh(
        &mut dom,
        "MismatchCage",
        [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(1.0, 1.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        ],
        [
            Vec2::new(0.5, 0.5),
            Vec2::new(1.5, 0.5),
            Vec2::new(1.5, 1.5),
            Vec2::new(0.5, 1.5),
        ],
    );
    let mismatch = wrap_child(&mut dom, part, "WrapDeformer", "Mismatch");
    set_cage(&mut dom, mismatch, Some(mismatch_cage));
    wrap_child(&mut dom, part, "WrapDeformer", "Empty");
    dom
}

#[test]
fn deformer_deforms_mesh_and_cframe() {
    let lines = run_in(
        scene(),
        r#"
        local part = workspace:WaitForChild("Body")
        local deformer = part:WaitForChild("Deformer")
        local content = deformer.CageMeshContent
        print("content", content.SourceType)
        deformer:SetCageMeshContent(content, CFrame.new(0, 0, 1))
        print("origin", deformer.CageOrigin)
        local out = deformer:CreateEditableMeshAsync()
        print("class", out.ClassName, out.FixedSize)
        for i, v in ipairs(out:GetVertices()) do print("v", i, out:GetPosition(v)) end
        local cf = deformer:GetDeformedCFrameAsync(CFrame.new(0.25, 0.25, 0))
        print("cf", cf.Position, cf.LookVector == CFrame.new().LookVector)
        deformer:SetCageMeshContent(content, CFrame.new())
        print("origin2", deformer.CageOrigin)
        local again = deformer:CreateEditableMeshAsync()
        for i, v in ipairs(again:GetVertices()) do print("w", i, again:GetPosition(v)) end
        local cf2 = deformer:GetDeformedCFrameAsync(CFrame.new(0.25, 0.25, 0))
        print("cf2", cf2.Position, cf2.LookVector == CFrame.new().LookVector)
        "#,
    );
    assert_eq!(
        lines,
        [
            "content Enum.ContentSourceType.Object",
            "origin 0, 0, 1, 1, 0, 0, 0, 1, 0, 0, 0, 1",
            "class EditableMesh true",
            "v 1 -0.5, -0.5, 0",
            "v 2 0.5, -0.5, 0",
            "v 3 0.5, 0.5, 0",
            "v 4 -0.5, 0.5, 0",
            "cf 0.25, 0.25, 2 true",
            "origin2 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1",
            "w 1 -0.5, -0.5, 0",
            "w 2 0.5, -0.5, 0",
            "w 3 0.5, 0.5, 0",
            "w 4 -0.5, 0.5, 0",
            "cf2 0.25, 0.25, 1 true",
        ]
    );
}

#[test]
fn deformer_works_on_a_client() {
    let rt = Runtime::new(scene(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.ClientScript",
        r#"
        local deformer = workspace.Body.Deformer
        local out = deformer:CreateEditableMeshAsync()
        local first = out:GetVertices()[1]
        print("client", out:GetPosition(first), out.FixedSize)
        local cf = deformer:GetDeformedCFrameAsync(CFrame.new(0.5, 0.5, 0))
        print("cf", cf.Position)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        ["client -0.5, -0.5, 0 true", "cf 0.5, 0.5, 1"]
    );
}

#[test]
fn deformer_rejects_bad_inputs() {
    let lines = run_in(
        scene(),
        r#"
        local part = workspace:WaitForChild("Body")
        local target = part:WaitForChild("Target")
        local deformer = part:WaitForChild("Deformer")
        local content = deformer.CageMeshContent
        local AssetService = game:GetService("AssetService")
        local image = AssetService:CreateEditableImage()
        print("none", pcall(function() deformer:SetCageMeshContent() end))
        print("string", pcall(function() deformer:SetCageMeshContent("x") end))
        print("empty", pcall(function() deformer:SetCageMeshContent(Content.none) end))
        print("image", pcall(function() deformer:SetCageMeshContent(Content.fromObject(image)) end))
        print("origin", pcall(function() deformer:SetCageMeshContent(content, "x") end))
        print("cfMissing", pcall(function() deformer:GetDeformedCFrameAsync() end))
        print("cfWrong", pcall(function() deformer:GetDeformedCFrameAsync("x") end))
        local loose = Instance.new("WrapDeformer")
        print("orphan", pcall(function() return loose:CreateEditableMeshAsync() end))
        print("orphanCf", pcall(function() return loose:GetDeformedCFrameAsync(CFrame.new()) end))
        local plain = Instance.new("Part")
        plain.Parent = workspace
        print(select(2, pcall(function() loose.Parent = plain end)))
        print("part", pcall(function() return loose:CreateEditableMeshAsync() end))
        local bare = Instance.new("MeshPart")
        bare.Parent = workspace
        loose.Parent = bare
        print("bare", pcall(function() return loose:CreateEditableMeshAsync() end))
        local empty = AssetService:CreateEditableMesh()
        deformer:SetCageMeshContent(Content.fromObject(empty))
        print("emptyCage", pcall(function() return deformer:CreateEditableMeshAsync() end))
        print("emptyCageCf", pcall(function() return deformer:GetDeformedCFrameAsync(CFrame.new()) end))
        deformer:SetCageMeshContent(content)
        print("mismatch", pcall(function() return part.Mismatch:CreateEditableMeshAsync() end))
        print("mismatchCf", pcall(function() return part.Mismatch:GetDeformedCFrameAsync(CFrame.new()) end))
        print("noCage", pcall(function() return part.Empty:CreateEditableMeshAsync() end))
        deformer:SetCageMeshContent(Content.fromUri("rbxassetid://1"))
        print("uri", pcall(function() return deformer:CreateEditableMeshAsync() end))
        deformer:SetCageMeshContent(content)
        target:Destroy()
        print("noTarget", pcall(function() return deformer:CreateEditableMeshAsync() end))
        deformer.Parent = workspace
        print("moved", pcall(function() return deformer:CreateEditableMeshAsync() end))
        deformer.Parent = bare
        print("bareCage", pcall(function() return deformer:CreateEditableMeshAsync() end))
        Instance.new("WrapTarget").Parent = bare
        deformer:SetCageMeshContent(content)
        print("uncaged", pcall(function() return deformer:CreateEditableMeshAsync() end))
        deformer:Destroy()
        print("destroyed", deformer.Parent)
        "#,
    );
    assert_eq!(
        lines,
        [
            "none false Argument 1 missing or nil",
            "string true",
            "empty true",
            "image false Mesh content must reference an EditableMesh",
            "origin false Unable to cast string to CoordinateFrame",
            "cfMissing false Argument 1 missing or nil",
            "cfWrong false Unable to cast string to CoordinateFrame",
            "orphan false WrapDeformer:CreateEditableMeshAsync(): WrapDeformer has no WrapTarget. Must be parented to a MeshPart with a WrapTarget or WrapLayer.",
            "orphanCf false WrapDeformer:GetDeformedCFrameAsync(): WrapDeformer has no WrapTarget. Must be parented to a MeshPart with a WrapTarget or WrapLayer.",
            "BaseWrap must be parented to a MeshPart.",
            "part false WrapDeformer:CreateEditableMeshAsync(): WrapDeformer has no WrapTarget. Must be parented to a MeshPart with a WrapTarget or WrapLayer.",
            "bare false WrapDeformer:CreateEditableMeshAsync(): WrapDeformer has no WrapTarget. Must be parented to a MeshPart with a WrapTarget or WrapLayer.",
            "emptyCage false WrapDeformer cage mesh has no faces",
            "emptyCageCf false WrapDeformer cage mesh has no faces",
            "mismatch false WrapDeformer cage mesh has no UVs matching the WrapTarget cage mesh",
            "mismatchCf false WrapDeformer cage mesh has no UVs matching the WrapTarget cage mesh",
            "noCage false WrapDeformer:CreateEditableMeshAsync(): WrapDeformer has no cage mesh set.",
            "uri false Wrap cannot load mesh content \"rbxassetid://1\" offline",
            "noTarget false WrapDeformer:CreateEditableMeshAsync(): WrapDeformer has no WrapTarget. Must be parented to a MeshPart with a WrapTarget or WrapLayer.",
            "moved false WrapDeformer:CreateEditableMeshAsync(): WrapDeformer has no WrapTarget. Must be parented to a MeshPart with a WrapTarget or WrapLayer.",
            "bareCage false WrapDeformer:CreateEditableMeshAsync(): WrapDeformer has no WrapTarget. Must be parented to a MeshPart with a WrapTarget or WrapLayer.",
            "uncaged false WrapDeformer:CreateEditableMeshAsync(): Failed to fetch assets",
            "destroyed nil",
        ]
    );
}
