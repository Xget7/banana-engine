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
        print("cf", string.format("%.3f %.3f %.3f", cf.X, cf.Y, cf.Z), cf.LookVector == CFrame.new().LookVector)
        deformer:SetCageMeshContent(content, CFrame.new())
        print("origin2", deformer.CageOrigin)
        local again = deformer:CreateEditableMeshAsync()
        for i, v in ipairs(again:GetVertices()) do print("w", i, again:GetPosition(v)) end
        local cf2 = deformer:GetDeformedCFrameAsync(CFrame.new(0.25, 0.25, 0))
        print("cf2", string.format("%.3f %.3f %.3f", cf2.X, cf2.Y, cf2.Z), cf2.LookVector == CFrame.new().LookVector)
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
            "cf 0.250 0.250 2.015 true",
            "origin2 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1",
            "w 1 -0.5, -0.5, 0",
            "w 2 0.5, -0.5, 0",
            "w 3 0.5, 0.5, 0",
            "w 4 -0.5, 0.5, 0",
            "cf2 0.250 0.250 1.007 true",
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
        print("cf", string.format("%.3f %.3f %.3f", cf.X, cf.Y, cf.Z))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        ["client -0.5, -0.5, 0 true", "cf 0.500 0.500 1.010"]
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

fn run_with_install(dom: Dom, source: &str, content: &std::path::Path) -> Vec<String> {
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source("Workspace.Script", source, None).unwrap();
    for _ in 0..8 {
        for (request, wanted, _) in rt.take_content_requests() {
            let rook_content::ContentRef::File(path) = wanted else {
                panic!("{wanted:?}");
            };
            let bytes = rook_platform::get()
                .files
                .read(&content.join(path))
                .unwrap();
            let mesh = rook_content::decode::mesh::Mesh::decode(&bytes).unwrap();
            rt.deliver_mesh(request, Some(&mesh));
        }
    }
    finish(&rt, 0)
}

#[test]
fn deformed_avatar_meshes_follow_studio() {
    let chosen = std::env::var_os("ROOK_ROBLOX_INSTALL");
    let places = rook_content::resolver::install::Places::from_env(|n| std::env::var_os(n));
    let Some(content) = std::env::var_os("ROBLOX_PACKAGES")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            rook_content::resolver::install::newest_from(chosen.as_deref(), &places)
                .map(|install| install.content[0].clone())
        })
    else {
        eprintln!("skipped: no Roblox content found");
        return;
    };
    let lopsided = "p + Vector3.new(if p.X > 0 then 0.5 else 0, 0, if p.Y > 0 then 0.25 else 0)";
    let grown = "Vector3.new(p.X * 1.5, p.Y * 1.25 + 0.3, p.Z)";
    let limb = [
        [[-0.435, 0.935, 0.5], [-0.685, 0.935, 0.625]],
        [[-0.435, -1.0, 0.435], [-0.685, -1.0, 0.31]],
        [[-0.5, 0.935, -0.435], [-0.75, 0.935, -0.31]],
    ];
    let torso = [
        [[-0.935, 0.935, 0.5], [-1.185, 0.935, 0.625]],
        [[-0.935, -1.0, 0.435], [-1.185, -1.0, 0.31]],
        [[-1.0, 0.935, -0.435], [-1.25, 0.935, -0.31]],
    ];
    let head_lopsided = [
        [[0.294, -0.578, 0.294], [0.471, -0.578, 0.226]],
        [[-0.156, 0.301, 0.581], [-0.179, 0.301, 0.644]],
        [[-0.213, 0.601, -0.213], [-0.4, 0.601, -0.048]],
    ];
    let head_grown = [
        [[0.294, -0.578, 0.294], [0.432, -0.718, 0.294]],
        [[-0.401, -0.578, -0.108], [-0.57, -0.715, -0.108]],
        [[-0.213, 0.601, -0.213], [-0.33, 0.75, -0.213]],
    ];
    let cases = [
        ("meshes/torso", "meshes/torso", lopsided, torso, 0.0015),
        ("meshes/rightleg", "meshes/rightleg", lopsided, limb, 0.0015),
        ("meshes/leftarm", "meshes/leftarm", lopsided, limb, 0.0015),
        ("heads/head", "heads/headH", lopsided, head_lopsided, 0.075),
        ("heads/head", "heads/headH", grown, head_grown, 0.075),
    ];
    let mut wrong = Vec::new();
    for (mesh, cage, moved, samples, tolerance) in cases {
        let uri = |name: &str| format!("rbxasset://avatar/{name}.mesh");
        let mut dom = Dom::new();
        let workspace = dom.get_service("Workspace").unwrap();
        let part = dom.create_by_name("MeshPart").unwrap();
        dom.set_name(part, "Body".to_owned()).unwrap();
        set(
            &mut dom,
            part,
            "MeshContent",
            Value::Content(Content::from_uri(uri(mesh))),
        );
        dom.set_parent(part, Some(workspace)).unwrap();
        let target = wrap_child(&mut dom, part, "WrapTarget", "Target");
        set(
            &mut dom,
            target,
            "CageMeshContent",
            Value::Content(Content::from_uri(uri(cage))),
        );
        wrap_child(&mut dom, part, "WrapDeformer", "Deformer");
        let wanted: Vec<String> = samples
            .iter()
            .map(|[[x, y, z], _]| format!("Vector3.new({x}, {y}, {z})"))
            .collect();
        let lines = run_with_install(
            dom,
            &format!(
                r#"
            local AssetService = game:GetService("AssetService")
            local function load(uri)
                return AssetService:CreateEditableMeshAsync(Content.fromUri(uri), {{FixedSize = false}})
            end
            local source = load("{source}")
            local cage = load("{cage}")
            for _, id in cage:GetVertices() do
                local p = cage:GetPosition(id)
                cage:SetPosition(id, {moved})
            end
            local deformer = workspace.Body.Deformer
            deformer:SetCageMeshContent(Content.fromObject(cage))
            local started = os.clock()
            local out = deformer:CreateEditableMeshAsync()
            warn(os.clock() - started)
            for _, at in {{{wanted}}} do
                local best, nearest
                for _, id in source:GetVertices() do
                    local d = (source:GetPosition(id) - at).Magnitude
                    if not nearest or d < nearest then best, nearest = id, d end
                end
                local p = out:GetPosition(best)
                print(p.X, p.Y, p.Z)
            end
            "#,
                source = uri(mesh),
                cage = uri(cage),
                wanted = wanted.join(", "),
            ),
            &content,
        );
        for line in lines.iter().filter(|l| l.starts_with("WARN")) {
            eprintln!("{mesh} {line}");
        }
        let got: Vec<Vec3> = lines
            .iter()
            .filter(|l| !l.starts_with("WARN"))
            .map(|line| {
                let n: Vec<f32> = line.split(' ').map(|w| w.parse().unwrap()).collect();
                Vec3::new(n[0], n[1], n[2])
            })
            .collect();
        assert_eq!(got.len(), samples.len(), "{mesh}: {lines:?}");
        for (got, [_, expected]) in got.iter().zip(samples) {
            let off = got.distance(Vec3::from_array(expected));
            if off > tolerance {
                wrong.push(format!("{mesh} {expected:?} off by {off}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
