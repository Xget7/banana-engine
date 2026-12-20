//! MeshPart:ApplyMesh (BE-115): copies mesh content, texture content,
//! fidelities, MeshSize and saved collision geometry.

use crate::runtime::scheduler::Clock;
use crate::tests::*;
use glam::Vec3;
use rook_content::decode::mesh::union::physics;
use rook_dom::{Dom, InstanceId};
use rook_types::{CFrame, Content, Hull, Value, Vector3};

fn cuboid(min: Vec3, max: Vec3) -> Hull {
    let positions = (0..8)
        .map(|i| {
            let pick = |bit, lo: f32, hi: f32| if i & bit == 0 { lo } else { hi };
            [
                pick(4, min.x, max.x),
                pick(2, min.y, max.y),
                pick(1, min.z, max.z),
            ]
        })
        .collect();
    let indices = vec![
        0, 1, 3, 0, 3, 2, 4, 6, 7, 4, 7, 5, 0, 4, 5, 0, 5, 1, 2, 3, 7, 2, 7, 6, 0, 2, 6, 0, 6, 4,
        1, 5, 7, 1, 7, 3,
    ];
    Hull { positions, indices }
}

/// A 1 × 1 × 1 hull inside a 2 × 2 × 2 InitialSize and part box.
fn small_cube() -> Vec<u8> {
    physics::encode(&[cuboid(Vec3::splat(-0.5), Vec3::splat(0.5))])
}

fn mesh_part(
    dom: &mut Dom,
    workspace: InstanceId,
    name: &str,
    position: Vec3,
    content: Option<&str>,
    geometry: bool,
) -> InstanceId {
    let id = dom.create_by_name("MeshPart").unwrap();
    dom.set_name(id, name.to_owned()).unwrap();
    dom.set_property_by_name(id, "Anchored", Value::Bool(true))
        .unwrap();
    dom.set_property_by_name(id, "Size", Value::Vector3(Vector3::new(2.0, 2.0, 2.0)))
        .unwrap();
    dom.set_property_by_name(id, "CFrame", Value::CFrame(CFrame::from_position(position)))
        .unwrap();
    if let Some(url) = content {
        dom.set_property_by_name(id, "MeshContent", Value::Content(Content::from_uri(url)))
            .unwrap();
    }
    if geometry {
        dom.set_property_by_name(
            id,
            "InitialSize",
            Value::Vector3(Vector3::new(2.0, 2.0, 2.0)),
        )
        .unwrap();
        dom.set_property_by_name(
            id,
            "PhysicalConfigData",
            Value::BinaryString(small_cube().into()),
        )
        .unwrap();
    }
    dom.set_parent(id, Some(workspace)).unwrap();
    id
}

fn lines(rt: &Runtime) -> Vec<String> {
    rt.take_log().into_iter().map(|e| e.message).collect()
}

fn apply_mesh_runtime() -> Runtime {
    let mut dom = Dom::new();
    let workspace = dom.get_service("Workspace").unwrap();
    mesh_part(
        &mut dom,
        workspace,
        "Source",
        Vec3::new(10.0, 0.0, 0.0),
        Some("rbxassetid://123"),
        true,
    );
    mesh_part(
        &mut dom,
        workspace,
        "Target",
        Vec3::new(20.0, 0.0, 0.0),
        Some("rbxassetid://old"),
        false,
    );
    Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap()
}

#[test]
fn apply_mesh_copies_content_geometry_and_fidelity() {
    let rt = apply_mesh_runtime();
    rt.run_source(
        "Workspace.Script",
        r#"
        local src = workspace:FindFirstChild("Source")
        local dst = workspace:FindFirstChild("Target")
        src.TextureID = "rbxassetid://456"
        src.RenderFidelity = Enum.RenderFidelity.Precise
        src.FluidFidelity = Enum.FluidFidelity.UsePreciseGeometry
        dst.TextureID = "rbxassetid://old"
        dst.RenderFidelity = Enum.RenderFidelity.Performance
        dst.FluidFidelity = Enum.FluidFidelity.Automatic
        local beforeSize, beforePose, beforeColor, beforeMaterial = dst.Size, dst.CFrame, dst.Color, dst.Material
        local beforeRay = workspace:Raycast(Vector3.new(25, 0.75, 0), Vector3.new(-10, 0, 0))
        print("before", dst.MeshId, dst.TextureID, dst.MeshSize)
        print("before ray", beforeRay ~= nil and beforeRay.Instance == dst,
            beforeRay and math.round(beforeRay.Position.X * 10) / 10)
        print("before mass", math.round(src:GetMass() * 100) / 100,
            math.round(dst:GetMass() * 100) / 100)
        dst:ApplyMesh(src)
        print("after", dst.MeshId, dst.TextureID, dst.MeshSize == src.MeshSize,
            dst.RenderFidelity == Enum.RenderFidelity.Precise,
            dst.FluidFidelity == Enum.FluidFidelity.UsePreciseGeometry,
            dst.CollisionFidelity == src.CollisionFidelity)
        print("kept", dst.Size == beforeSize, dst.CFrame == beforePose,
            dst.Color == beforeColor, dst.Material == beforeMaterial)
        local afterRay = workspace:Raycast(Vector3.new(25, 0.75, 0), Vector3.new(-10, 0, 0))
        print("after ray", afterRay == nil, math.round(dst:GetMass() * 100) / 100)
        print("repeat", pcall(function()
            dst:ApplyMesh(src)
            dst:ApplyMesh(dst)
        end), dst.MeshId, math.round(dst:GetMass() * 100) / 100)
        local plain = Instance.new("MeshPart")
        dst:ApplyMesh(plain)
        print("reset", dst.MeshId == "", dst.TextureID == "",
            dst.MeshSize == Vector3.zero,
            dst.RenderFidelity == Enum.RenderFidelity.Automatic,
            dst.FluidFidelity == Enum.FluidFidelity.Automatic,
            dst.CollisionFidelity == plain.CollisionFidelity,
            math.round(dst:GetMass() * 100) / 100)
        local resetRay = workspace:Raycast(Vector3.new(25, 0.75, 0), Vector3.new(-10, 0, 0))
        print("reset ray", resetRay ~= nil and resetRay.Instance == dst)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        lines(&rt),
        [
            "before rbxassetid://old rbxassetid://old 0, 0, 0",
            "before ray true 21",
            "before mass 0.7 5.6",
            "after rbxassetid://123 rbxassetid://456 true true true true",
            "kept true true true true",
            "after ray true 0.7",
            "repeat true rbxassetid://123 0.7",
            "reset true true true true true true 5.6",
            "reset ray true",
        ]
    );
}

#[test]
fn apply_mesh_works_on_a_client() {
    let rt = apply_mesh_runtime();
    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.Script",
        r#"
        local src = workspace:FindFirstChild("Source")
        local dst = workspace:FindFirstChild("Target")
        src.TextureID = "rbxassetid://456"
        dst.TextureID = "rbxassetid://old"
        dst:ApplyMesh(src)
        print("client", dst.MeshId, dst.TextureID, dst.MeshSize == src.MeshSize,
            math.round(dst:GetMass() * 100) / 100)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        lines(&rt),
        ["client rbxassetid://123 rbxassetid://456 true 0.7"]
    );
}

#[test]
fn apply_mesh_argument_errors() {
    expect(
        r#"
        local mp = Instance.new("MeshPart")
        local function try(label, f)
            local ok, err = pcall(f)
            print(label, ok, err)
        end
        try("missing", function() mp:ApplyMesh() end)
        try("nil", function() mp:ApplyMesh(nil) end)
        try("part", function() mp:ApplyMesh(Instance.new("Part")) end)
        try("number", function() mp:ApplyMesh(5) end)
        try("string", function() mp:ApplyMesh("x") end)
        try("wrong receiver", function() Instance.new("Part"):ApplyMesh(mp) end)
        try("self", function() mp:ApplyMesh(mp) end)
        "#,
        0,
        &[
            "missing false Argument 1 missing or nil",
            "nil false Unable to cast value to Object",
            "part false Unable to cast value to Object",
            "number false Unable to cast value to Object",
            "string false Unable to cast value to Object",
            "wrong receiver false ApplyMesh is not a valid member of Part \"Part\"",
            "self true nil",
        ],
    );
}
