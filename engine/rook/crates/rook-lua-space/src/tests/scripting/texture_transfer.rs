use glam::{Vec2, Vec3};
use rook_dom::{InstanceId, object_ref};
use rook_types::{Content, Value, Vector3};

use crate::tests::*;

fn quad(dom: &mut Dom, z: f32, with_uvs: bool) -> InstanceId {
    let id = dom.create_by_name("EditableMesh").unwrap();
    let mesh = dom.editable_mesh_mut(id).unwrap();
    let vertices = [
        mesh.add_vertex(Vec3::new(-0.5, -0.5, z)).unwrap(),
        mesh.add_vertex(Vec3::new(0.5, -0.5, z)).unwrap(),
        mesh.add_vertex(Vec3::new(0.5, 0.5, z)).unwrap(),
        mesh.add_vertex(Vec3::new(-0.5, 0.5, z)).unwrap(),
    ];
    let face = mesh.add_face(&vertices).unwrap();
    if with_uvs {
        let uvs = [
            mesh.add_uv(Vec2::new(0.0, 0.0)).unwrap(),
            mesh.add_uv(Vec2::new(1.0, 0.0)).unwrap(),
            mesh.add_uv(Vec2::new(1.0, 1.0)).unwrap(),
            mesh.add_uv(Vec2::new(0.0, 1.0)).unwrap(),
        ];
        mesh.set_face_uvs(face, &uvs).unwrap();
    }
    id
}

fn content(id: InstanceId) -> Value {
    Value::Content(Content::from_referent(object_ref(id)))
}

fn fixture() -> Runtime {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    {
        let dom = &mut rt.world_mut().dom;
        let workspace = dom.find_service("Workspace").unwrap();
        let part = dom.create_by_name("MeshPart").unwrap();
        dom.set_name(part, "Head".into()).unwrap();
        dom.set_parent(part, Some(workspace)).unwrap();
        dom.set_property_by_name(part, "Size", Value::Vector3(Vector3::new(1.0, 1.0, 1.0)))
            .unwrap();
        let mesh = quad(dom, 0.0, false);
        dom.set_property_by_name(part, "MeshContent", content(mesh))
            .unwrap();
        let wrap_target = dom.create_by_name("WrapTarget").unwrap();
        dom.set_name(wrap_target, "Target".into()).unwrap();
        dom.set_parent(wrap_target, Some(part)).unwrap();
        let cage = quad(dom, 0.0, true);
        dom.set_name(cage, "Cage".into()).unwrap();
        dom.set_parent(cage, Some(part)).unwrap();
        dom.set_property_by_name(wrap_target, "CageMeshContent", content(cage))
            .unwrap();
        let decal = dom.create_by_name("Decal").unwrap();
        dom.set_name(decal, "Face".into()).unwrap();
        dom.set_parent(decal, Some(part)).unwrap();
        let transfer = dom.create_by_name("WrapTextureTransfer").unwrap();
        dom.set_name(transfer, "Transfer".into()).unwrap();
        dom.set_parent(transfer, Some(decal)).unwrap();
    }
    rt
}

const PAINT: &str = r#"
    local assets = game:GetService("AssetService")
    _G.paint = function(transfer)
        local function image(size)
            return assets:CreateEditableImage({Size = size})
        end
        local decalImage = image(Vector2.new(2, 2))
        decalImage:DrawRectangle(Vector2.zero, Vector2.new(2, 2), Color3.fromRGB(255, 0, 0))
        local targetImage = image(Vector2.new(4, 4))
        targetImage:DrawRectangle(Vector2.zero, targetImage.Size, Color3.fromRGB(255, 255, 255))
        local projection = {
            Direction = Vector3.new(0, 0, -1), Position = Vector3.new(0, 0, 0.5),
            Size = Vector3.new(1, 1, 1), Up = Vector3.new(0, 1, 0),
        }
        targetImage:DrawImageProjected(transfer, projection, {
            Decal = decalImage, AlphaBlendType = Enum.ImageAlphaType.Default,
            ColorBlendType = Enum.ImageCombineType.AlphaBlend, FadeAngle = 90, BlendIntensity = 1,
        })
        local source = image(Vector2.new(2, 2))
        local pixels = buffer.create(16)
        local values = {255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255}
        for i = 0, 15 do buffer.writeu8(pixels, i, values[i + 1]) end
        source:WritePixelsBuffer(Vector2.zero, Vector2.new(2, 2), pixels)
        local sampled = image(Vector2.new(4, 4))
        sampled:SampleImageProjected(transfer, source, projection, {
            AlphaBlendType = Enum.ImageAlphaType.Default,
            ColorBlendType = Enum.ImageCombineType.AlphaBlend, FadeAngle = 180,
        })
        local function get(img, x, y)
            local b = img:ReadPixelsBuffer(Vector2.new(x, y), Vector2.new(1, 1))
            return string.format("%d,%d,%d,%d", buffer.readu8(b, 0), buffer.readu8(b, 1),
                buffer.readu8(b, 2), buffer.readu8(b, 3))
        end
        return get(targetImage, 0, 0), get(targetImage, 3, 3),
            get(sampled, 0, 0), get(sampled, 3, 0), get(sampled, 0, 3), get(sampled, 3, 3)
    end
"#;

#[test]
fn prepared_transfer_projects_and_samples_real_pixels() {
    let rt = fixture();
    rt.run_source("Workspace.Script", PAINT, None).unwrap();
    rt.run_source(
        "Workspace.Script",
        r##"
        local transfer = workspace.Head.Face.Transfer
        print("returns", select("#", transfer:PrepareProjectionMeshDataAsync()))
        print("paint", _G.paint(transfer))
        "##,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "returns 0",
            "paint 255,0,0,255 255,0,0,255 0,0,255,255 255,255,255,255 255,0,0,255 0,255,0,255",
        ]
    );
}

#[test]
fn unprepared_invalidated_and_malformed_transfers_error() {
    let rt = fixture();
    rt.run_source("Workspace.Script", PAINT, None).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local transfer = workspace.Head.Face.Transfer
        local function message(err)
            local text = tostring(err)
            return text:match(":%d+: (.*)$") or text
        end
        local function attempt(f)
            local ok, err = pcall(f)
            print(ok, message(err))
        end
        attempt(function() return _G.paint(transfer) end)
        attempt(function()
            transfer.ReferenceCageMeshContent = Content.fromUri("rbxassetid://1")
            transfer:PrepareProjectionMeshDataAsync()
        end)
        transfer.ReferenceCageMeshContent = Content.none
        transfer:PrepareProjectionMeshDataAsync()
        transfer.UVMaxBound = Vector2.new(0.75, 0.75)
        attempt(function() return _G.paint(transfer) end)
        transfer:PrepareProjectionMeshDataAsync()
        print("paint after", _G.paint(transfer))
        workspace.Head.Cage:Destroy()
        attempt(function() return _G.paint(transfer) end)
        attempt(function() return transfer:PrepareProjectionMeshDataAsync() end)
        "#,
        None,
    )
    .unwrap();
    for (request, ..) in rt.take_content_requests() {
        rt.deliver_mesh(request, None);
    }
    assert_eq!(
        finish(&rt, 0),
        [
            "false WrapTextureTransfer projection mesh data has not been prepared",
            "false WrapTextureTransfer.ReferenceCageMeshContent is not a local EditableMesh; offline texture transfer needs local mesh content",
            "false WrapTextureTransfer projection mesh data is invalid; call PrepareProjectionMeshDataAsync again",
            "paint after 255,0,0,255 255,0,0,255 0,0,255,255 255,255,255,255 255,0,0,255 0,255,0,255",
            "false WrapTextureTransfer projection mesh data is invalid; call PrepareProjectionMeshDataAsync again",
            "false WrapTarget.CageMeshContent is missing",
        ]
    );
}

#[test]
fn transfer_hierarchy_and_lifecycle_errors() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local function message(err)
            local text = tostring(err)
            return text:match(":%d+: (.*)$") or text
        end
        local function attempt(f)
            local ok, err = pcall(f)
            print(ok, message(err))
        end
        local loose = Instance.new("WrapTextureTransfer")
        attempt(function() return loose:PrepareProjectionMeshDataAsync() end)
        local decal = Instance.new("Decal")
        loose.Parent = decal
        attempt(function() return loose:PrepareProjectionMeshDataAsync() end)
        local part = Instance.new("Part")
        decal.Parent = part
        attempt(function() return loose:PrepareProjectionMeshDataAsync() end)
        loose.Parent = nil
        part:Destroy()
        attempt(function() return loose:PrepareProjectionMeshDataAsync() end)
        local transfer = Instance.new("WrapTextureTransfer")
        transfer:Destroy()
        attempt(function() return transfer:PrepareProjectionMeshDataAsync() end)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "false PrepareProjectionMeshDataAsync: Expected a Decal on a MeshPart with mesh content and a valid WrapTarget in a DataModel.",
            "false WrapTextureTransfer's Decal must be parented to a MeshPart",
            "false WrapTextureTransfer's Decal must be parented to a MeshPart",
            "false PrepareProjectionMeshDataAsync: Expected a Decal on a MeshPart with mesh content and a valid WrapTarget in a DataModel.",
            "false WrapTextureTransfer has been destroyed",
        ]
    );
}
