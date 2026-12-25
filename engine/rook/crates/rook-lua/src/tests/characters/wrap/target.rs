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
fn target_transfers_texture_to_cage_space() {
    let lines = run_in(
        scene(),
        &format!(
            r#"
        {IMAGE}
        local input = image(4, 1, {{
            {{0, 0, 255, 0, 0}},
            {{1, 0, 0, 255, 0}},
            {{2, 0, 0, 0, 255}},
            {{3, 0, 255, 255, 255}},
        }})
        local target = workspace.Body.Target
        local out = target:CreateTextureInCageSpaceAsync(input)
        print("size", out.Size, out.ClassName)
        pixels(out, 4, 1)
        local bounded = target:CreateTextureInCageSpaceAsync(input, {{MinUVBounds = Vector2.new(0, 0), MaxUVBounds = Vector2.new(0.5, 0.5)}})
        print("bounded", bounded.Size)
        pixels(bounded, 4, 1)
        "#
        ),
    );
    assert_eq!(
        lines,
        [
            "size 4, 1 EditableImage",
            "px 0 0 0 0 255 255",
            "px 1 0 255 255 255 255",
            "px 2 0 255 255 255 255",
            "px 3 0 255 255 255 255",
            "bounded 4, 1",
            "px 0 0 0 64 191 255",
            "px 1 0 64 64 255 255",
            "px 2 0 191 191 255 255",
            "px 3 0 255 255 255 255",
        ]
    );
}

#[test]
fn target_transfers_texture_to_target_space() {
    let lines = run_in(
        scene(),
        &format!(
            r#"
        {IMAGE}
        local input = image(2, 2, {{
            {{0, 0, 255, 0, 0}},
            {{1, 0, 0, 255, 0}},
            {{0, 1, 0, 0, 255}},
            {{1, 1, 255, 255, 255}},
        }})
        local identity = workspace.Identity
        local out = identity.Target:CreateTextureInTargetSpaceAsync(input, identity.Decal.Transfer)
        print("size", out.Size)
        pixels(out, 2, 2)
        local transfer = identity.Decal.Transfer
        transfer.UVMinBound = Vector2.new(0.5, 0.5)
        transfer.UVMaxBound = Vector2.new(1, 1)
        local bounded = identity.Target:CreateTextureInTargetSpaceAsync(input, transfer)
        pixels(bounded, 2, 2)
        "#
        ),
    );
    assert_eq!(
        lines,
        [
            "size 2, 2",
            "px 0 0 255 0 0 255",
            "px 1 0 0 255 0 255",
            "px 0 1 0 0 255 255",
            "px 1 1 255 255 255 255",
            "px 0 0 0 0 0 0",
            "px 1 0 0 0 0 0",
            "px 0 1 0 0 0 0",
            "px 1 1 128 128 128 255",
        ]
    );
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
