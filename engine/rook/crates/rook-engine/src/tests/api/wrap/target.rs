use super::*;

fn scene() -> Dom {
    let mut dom = Dom::new();
    let standard = [
        Vec2::new(0.0, 0.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(0.0, 1.0),
    ];
    let shifted = standard.map(|uv| uv + Vec2::new(0.5, 0.0));

    let mesh = square_mesh(&mut dom, "ShiftedMesh", shifted);
    let body = mesh_part(&mut dom, "Body", mesh);
    let cage = square_mesh(&mut dom, "BodyCage", standard);
    let target = wrap_child(&mut dom, body, "WrapTarget", "Target");
    set_cage(&mut dom, target, Some(cage));

    let mesh = square_mesh(&mut dom, "IdentityMesh", standard);
    let identity = mesh_part(&mut dom, "Identity", mesh);
    let cage = square_mesh(&mut dom, "IdentityCage", standard);
    let target = wrap_child(&mut dom, identity, "WrapTarget", "Target");
    set_cage(&mut dom, target, Some(cage));
    let decal = wrap_child(&mut dom, identity, "Decal", "Decal");
    wrap_child(&mut dom, decal, "WrapTextureTransfer", "Transfer");
    let decal2 = wrap_child(&mut dom, identity, "Decal", "Decal2");
    let transfer2 = wrap_child(&mut dom, decal2, "WrapTextureTransfer", "Transfer2");
    let reference = square_mesh(&mut dom, "ReferenceCage", shifted);
    set(
        &mut dom,
        transfer2,
        "ReferenceCageMeshContent",
        Value::Content(Content::from_referent(rook_dom::object_ref(reference))),
    );

    let mesh = square_mesh(&mut dom, "BareMesh", standard);
    mesh_part(&mut dom, "Bare", mesh);
    let mesh = square_mesh(&mut dom, "CagelessMesh", standard);
    let cageless = mesh_part(&mut dom, "Cageless", mesh);
    wrap_child(&mut dom, cageless, "WrapTarget", "Target");

    let decal3 = wrap_child(&mut dom, body, "Decal", "OtherDecal");
    wrap_child(&mut dom, decal3, "WrapTextureTransfer", "OtherTransfer");
    let workspace = dom.get_service("Workspace").unwrap();
    wrap_child(&mut dom, workspace, "WrapTextureTransfer", "Loose");
    dom
}

const IMAGE: &str = r#"
local AssetService = game:GetService("AssetService")
local function image(width, height, colors)
    local image = AssetService:CreateEditableImage({Size = Vector2.new(width, height)})
    for _, c in ipairs(colors) do
        image:DrawRectangle(Vector2.new(c[1], c[2]), Vector2.new(1, 1), Color3.fromRGB(c[3], c[4], c[5]))
    end
    return image
end
local function pixels(image, width, height)
    for y = 0, height - 1 do
        for x = 0, width - 1 do
            local b = image:ReadPixelsBuffer(Vector2.new(x, y), Vector2.new(1, 1))
            print("px", x, y, buffer.readu8(b, 0), buffer.readu8(b, 1), buffer.readu8(b, 2), buffer.readu8(b, 3))
        end
    end
end
"#;

#[test]
fn bake_follows_studio_rules() {
    let square = [
        Vec2::new(0.0, 0.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(0.0, 1.0),
    ];
    let cases: [(&str, [Vec2; 4], &str, [&str; 4]); 7] = [
        (
            "cage space draws the mesh in the mirrored window and reads texel i at i",
            square.map(|uv| uv * Vec2::new(1.0, 0.75) + Vec2::new(0.0, 0.25)),
            "return target:CreateTextureInCageSpaceAsync(input)",
            ["0 0 0 0", "30 10 0 255", "30 70 0 255", "30 130 0 255"],
        ),
        (
            "cage space mirrors the given bounds too",
            square,
            "return target:CreateTextureInCageSpaceAsync(input, {MinUVBounds = Vector2.new(0, 0.5), MaxUVBounds = Vector2.new(1, 1)})",
            ["30 15 0 255", "30 45 0 255", "30 75 0 255", "30 105 0 255"],
        ),
        (
            "cage space keeps what the first mesh triangle drew",
            square,
            "return target:CreateTextureInCageSpaceAsync(input)",
            ["30 30 0 255", "30 90 0 255", "30 150 0 255", "30 180 0 255"],
        ),
        (
            "a cage triangle with no UV area still gives its corner a UV",
            square,
            "return target:CreateTextureInCageSpaceAsync(input)",
            ["30 30 0 255", "30 90 0 255", "30 150 0 255", "30 180 0 255"],
        ),
        (
            "target space halves alpha at the window edge",
            square,
            "return target:CreateTextureInTargetSpaceAsync(input, transfer)",
            ["30 30 0 128", "30 90 0 128", "30 150 0 128", "30 180 0 128"],
        ),
        (
            "target space is opaque well inside the window",
            square.map(|uv| uv * 0.5 + Vec2::splat(0.25)),
            "transfer.UVMinBound = Vector2.zero; transfer.UVMaxBound = Vector2.one; return target:CreateTextureInTargetSpaceAsync(input, transfer)",
            [
                "75 75 0 255",
                "75 105 0 255",
                "75 135 0 255",
                "75 165 0 255",
            ],
        ),
        (
            "target space outside the window is transparent",
            square,
            "transfer.UVMinBound = Vector2.new(0.5, 0.5); transfer.UVMaxBound = Vector2.one; return target:CreateTextureInTargetSpaceAsync(input, transfer)",
            ["0 0 0 0", "0 0 0 0", "0 0 0 0", "0 0 0 0"],
        ),
    ];
    for (name, cage_uvs, call, expected) in cases {
        let mut dom = Dom::new();
        let mesh = square_mesh(&mut dom, "Mesh", square);
        let part = mesh_part(&mut dom, "Body", mesh);
        if name.contains("first mesh triangle") {
            let editable = dom.editable_mesh_mut(mesh).unwrap();
            let corners = editable.triangles();
            for face in corners {
                let ids = face.positions.map(|p| editable.add_vertex(p).unwrap());
                let uvs = face
                    .uvs
                    .map(|uv| editable.add_uv(uv * 0.1 + Vec2::splat(0.9)).unwrap());
                let added = editable.add_face(&ids).unwrap();
                editable.set_face_uvs(added, &uvs).unwrap();
            }
        }
        let cage = square_mesh(&mut dom, "Cage", cage_uvs);
        if name.contains("no UV area") {
            let editable = dom.editable_mesh_mut(cage).unwrap();
            let face = editable.face_ids().nth(1).unwrap();
            let ids = [(); 3].map(|()| editable.add_uv(Vec2::new(0.0, 1.0)).unwrap());
            editable.set_face_uvs(face, &ids).unwrap();
        }
        let target = wrap_child(&mut dom, part, "WrapTarget", "Target");
        set_cage(&mut dom, target, Some(cage));
        let decal = wrap_child(&mut dom, part, "Decal", "Decal");
        wrap_child(&mut dom, decal, "WrapTextureTransfer", "Transfer");
        let lines = run_in(
            dom,
            &format!(
                r#"
            {IMAGE}
            local colors = {{}}
            for y = 0, 3 do
                for x = 0, 3 do
                    table.insert(colors, {{x, y, x * 60, y * 60, 0}})
                end
            end
            local input = image(4, 4, colors)
            local target = workspace.Body.Target
            local transfer = workspace.Body.Decal.Transfer
            local out = (function()
                {call}
            end)()
            for y = 0, 3 do
                local b = out:ReadPixelsBuffer(Vector2.new(0, y), Vector2.new(1, 1))
                print(buffer.readu8(b, 0), buffer.readu8(b, 1), buffer.readu8(b, 2), buffer.readu8(b, 3))
            end
            "#
            ),
        );
        assert_eq!(lines, expected, "{name}");
    }
}

#[test]
fn target_rejects_bad_inputs() {
    let lines = run_in(
        scene(),
        &format!(
            r#"
        {IMAGE}
        local input = image(2, 2, {{{{0, 0, 255, 0, 0}}}})
        local body = workspace.Body
        local identity = workspace.Identity
        local target = body.Target
        local part = Instance.new("Part")
        part.Parent = workspace
        print("none", pcall(function() target:CreateTextureInCageSpaceAsync() end))
        print("string", pcall(function() target:CreateTextureInCageSpaceAsync("x") end))
        print("part", pcall(function() target:CreateTextureInCageSpaceAsync(part) end))
        print("options", pcall(function() target:CreateTextureInCageSpaceAsync(input, "x") end))
        print("unknown", pcall(function() target:CreateTextureInCageSpaceAsync(input, {{Foo = 1}}) end))
        print("key", pcall(function() target:CreateTextureInCageSpaceAsync(input, {{[1] = 2}}) end))
        print("bounds", pcall(function() target:CreateTextureInCageSpaceAsync(input, {{MinUVBounds = 1}}) end))
        print("range", pcall(function() target:CreateTextureInCageSpaceAsync(input, {{MinUVBounds = Vector2.new(1, 1), MaxUVBounds = Vector2.new(0, 0)}}) end))
        print("noTransfer", pcall(function() identity.Target:CreateTextureInTargetSpaceAsync(input) end))
        print("nilTransfer", pcall(function() identity.Target:CreateTextureInTargetSpaceAsync(input, nil) end))
        print("notTransfer", pcall(function() identity.Target:CreateTextureInTargetSpaceAsync(input, workspace) end))
        print("loose", pcall(function() identity.Target:CreateTextureInTargetSpaceAsync(input, workspace.Loose) end))
        print("other", pcall(function() identity.Target:CreateTextureInTargetSpaceAsync(input, body.OtherDecal.OtherTransfer) end))
        print("reference", pcall(function() identity.Target:CreateTextureInTargetSpaceAsync(input, identity.Decal2.Transfer2) end))
        print("cageless", pcall(function() workspace.Cageless.Target:CreateTextureInCageSpaceAsync(input) end))
        local bare = Instance.new("WrapTarget")
        bare.Parent = workspace.Bare
        print("bare", pcall(function() bare:CreateTextureInCageSpaceAsync(input) end))
        local dead = AssetService:CreateEditableImage()
        dead:Destroy()
        print("dead", pcall(function() target:CreateTextureInCageSpaceAsync(dead) end))
        local looseTarget = Instance.new("WrapTarget")
        print("orphan", pcall(function() looseTarget:CreateTextureInCageSpaceAsync(input) end))
        target.Parent = workspace
        print("moved", pcall(function() target:CreateTextureInCageSpaceAsync(input) end))
        target.Parent = body
        local again = target:CreateTextureInCageSpaceAsync(input)
        print("again", again.Size)
        target:Destroy()
        print("destroyed", target.Parent)
        "#,
        ),
    );
    assert_eq!(
        lines,
        [
            "none false Argument 1 missing or nil",
            "string false Unable to cast value to Object",
            "part false Parameter 1 must be EditableImage",
            "options false Unable to cast string to Dictionary",
            "unknown false Unrecognized option 'Foo'",
            "key false Unable to cast Array to Dictionary",
            "bounds false Unable to cast double to Vector2",
            "range false CreateTextureInCageSpaceAsync: MaxUVBounds must be greater than MinUVBounds in both x and y.",
            "noTransfer false Argument 2 missing or nil",
            "nilTransfer false Argument 2 missing or nil",
            "notTransfer false Parameter 2 must be WrapTextureTransfer",
            "loose false WrapTextureTransfer must be parented to a Decal",
            "other false WrapTextureTransfer's Decal must be parented to the same MeshPart as the WrapTarget",
            "reference false WrapTarget cage mesh shares no UVs with the reference cage",
            "cageless false CreateTextureInCageSpaceAsync: Failed to get mesh data for reference mesh part or cage.",
            "bare false CreateTextureInCageSpaceAsync: Failed to get mesh data for reference mesh part or cage.",
            "dead false Parameter 1 must be EditableImage",
            "orphan false WrapTarget must be parented to a MeshPart",
            "moved false WrapTarget must be parented to a MeshPart",
            "again 2, 2",
            "destroyed nil",
        ]
    );
}
