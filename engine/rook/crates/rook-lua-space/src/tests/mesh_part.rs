//! MeshPart:ApplyMesh (BE-115): copies mesh content, texture content,
//! fidelities, MeshSize and saved collision geometry.

use crate::runtime::scheduler::{Clock, Queue};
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
    crate::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap()
}

#[test]
fn apply_mesh_copies_content_geometry_and_fidelity() {
    let rt = apply_mesh_runtime();
    rt.run_source_in(
        "CommandBar",
        "CommandBar",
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

const SHAPES: &str = r#"
    local assets = game:GetService("AssetService")
    local function prism(outline, fan)
        local mesh = assets:CreateEditableMesh()
        local front, back = {}, {}
        for i, p in outline do
            front[i] = mesh:AddVertex(Vector3.new(p.X, p.Y, 2))
            back[i] = mesh:AddVertex(Vector3.new(p.X, p.Y, 0))
        end
        for _, t in fan do
            mesh:AddTriangle(front[t[1]], front[t[2]], front[t[3]])
            mesh:AddTriangle(back[t[1]], back[t[3]], back[t[2]])
        end
        for i = 1, #outline do
            local j = i % #outline + 1
            mesh:AddTriangle(back[i], back[j], front[j])
            mesh:AddTriangle(back[i], front[j], front[i])
        end
        return mesh
    end
    local function wedge()
        return prism({Vector2.new(0, 0), Vector2.new(4, 0), Vector2.new(0, 6)}, {{1, 2, 3}})
    end
    local function corner()
        return prism({Vector2.new(0, 0), Vector2.new(6, 0), Vector2.new(6, 1),
            Vector2.new(1, 1), Vector2.new(1, 6), Vector2.new(0, 6)},
            {{1, 2, 3}, {1, 3, 4}, {1, 4, 5}, {1, 5, 6}})
    end
    local function place(part, x)
        part.Anchored = true
        part.CFrame = CFrame.new(x, 0, 0)
        part.Parent = workspace
    end
    local function top(x, z)
        local hit = workspace:Raycast(Vector3.new(x, 50, z), Vector3.new(0, -100, 0))
        return hit and math.round(hit.Position.Y * 100) / 100
    end
"#;

fn run_shapes(source: &str) -> Vec<String> {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source("Workspace.Script", &format!("{SHAPES}{source}"), None)
        .unwrap();
    lines(&rt)
}

#[test]
fn a_mesh_part_made_from_a_mesh_takes_its_size_and_hull() {
    assert_eq!(
        run_shapes(
            r#"
            local mesh = wedge()
            local content = Content.fromObject(mesh)
            for i, name in {"Default", "Hull", "PreciseConvexDecomposition", "Box"} do
                local part = assets:CreateMeshPartAsync(content,
                    {CollisionFidelity = Enum.CollisionFidelity[name]})
                part.CustomPhysicalProperties = PhysicalProperties.new(1, 0.3, 0.5)
                place(part, i * 100)
                print(name, part.Size, part.MeshSize, part.CollisionFidelity.Name,
                    top(i * 100 + 2, 1), top(i * 100 + 0.2, 1), top(i * 100 - 1, 1),
                    math.round(part:GetMass() * 100) / 100)
            end
            local _, opaque = assets:CreateDataModelContentAsync(content)
            local copy = assets:CreateMeshPartAsync(opaque)
            place(copy, 600)
            print("opaque", copy.Size, copy.MeshSize, copy.CollisionFidelity.Name, top(602, 1))
            "#
        ),
        [
            "Default 4, 6, 2 4, 6, 2 Default 3 5.7 nil 24",
            "Hull 4, 6, 2 4, 6, 2 Hull 3 5.7 nil 24",
            "PreciseConvexDecomposition 4, 6, 2 4, 6, 2 PreciseConvexDecomposition 3 5.7 nil 24",
            "Box 4, 6, 2 4, 6, 2 Hull 6 6 nil 24",
            "opaque 4, 6, 2 4, 6, 2 Default 3",
        ]
    );
}

#[test]
fn only_the_whole_hull_fills_a_concave_mesh() {
    assert_eq!(
        run_shapes(
            r#"
            local content = Content.fromObject(corner())
            for i, name in {"Hull", "Default", "PreciseConvexDecomposition"} do
                local part = assets:CreateMeshPartAsync(content,
                    {CollisionFidelity = Enum.CollisionFidelity[name]})
                place(part, i * 100)
                print(name, top(i * 100 + 3, 1) > 3, math.abs(top(i * 100 + 5, 1) - 1) < 0.2)
            end
            "#
        ),
        [
            "Hull true false",
            "Default false true",
            "PreciseConvexDecomposition false true",
        ]
    );
}

#[test]
fn collision_follows_a_mesh_edit_only_after_apply_mesh() {
    assert_eq!(
        run_shapes(
            r#"
            local mesh = wedge()
            local content = Content.fromObject(mesh)
            local part = assets:CreateMeshPartAsync(content)
            place(part, 0)
            part.Size = Vector3.new(8, 12, 4)
            print("scaled", part.MeshSize, top(4, 1))
            for _, id in mesh:GetVertices() do
                mesh:SetPosition(id, mesh:GetPosition(id) * Vector3.new(1, 2, 1))
            end
            print("edited", part.MeshSize, top(4, 1))
            local rebuilt = assets:CreateMeshPartAsync(content)
            print("rebuilt", rebuilt.Size, rebuilt.MeshSize)
            part:ApplyMesh(rebuilt)
            print("applied", part.Size, part.MeshSize, part.MeshContent.Object == mesh, top(4, 1))
            part.Size = part.MeshSize
            print("native", top(2, 1))
            "#
        ),
        [
            "scaled 4, 6, 2 6",
            "edited 4, 6, 2 6",
            "rebuilt 4, 12, 2 4, 12, 2",
            "applied 8, 12, 4 4, 12, 2 true 6",
            "native 6",
        ]
    );
}

#[test]
fn a_flat_mesh_reads_studios_smallest_side() {
    assert_eq!(
        run_shapes(
            r#"
            local mesh = assets:CreateEditableMesh()
            mesh:AddTriangle(mesh:AddVertex(Vector3.zero), mesh:AddVertex(Vector3.new(4, 0, 0)),
                mesh:AddVertex(Vector3.new(0, 0, 4)))
            local part = assets:CreateMeshPartAsync(Content.fromObject(mesh))
            print("flat", part.Size == part.MeshSize, part.MeshSize.Y == Vector3.new(0, 0.001, 0).Y)
            place(part, 0)
            print("triangle", top(0.5, 3), top(3, 3), top(-1, 3))
            "#
        ),
        ["flat true true", "triangle 0 nil nil"]
    );
}

#[test]
fn a_mesh_without_faces_is_refused() {
    assert_eq!(
        run_shapes(
            r#"
            local made, message = pcall(function()
                return assets:CreateMeshPartAsync(Content.fromObject(assets:CreateEditableMesh()))
            end)
            print("empty", made, (string.gsub(message, "^[^%s]+:%d+: ", "")))
            local uri = assets:CreateMeshPartAsync(Content.fromAssetId(1))
            print("uri", uri.Size == Instance.new("MeshPart").Size, uri.MeshSize)
            "#
        ),
        [
            "empty false Invalid mesh. Cannot create a MeshPart from an empty mesh. Mesh has no faces.",
            "uri true 0, 0, 0"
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

fn surface_slots_runtime() -> Runtime {
    let mut dom = Dom::new();
    let workspace = dom.get_service("Workspace").unwrap();
    mesh_part(
        &mut dom,
        workspace,
        "Empty",
        Vec3::new(0.0, 0.0, 0.0),
        None,
        false,
    );
    mesh_part(
        &mut dom,
        workspace,
        "Loaded",
        Vec3::new(10.0, 0.0, 0.0),
        Some("rbxassetid://123"),
        false,
    );
    crate::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap()
}

/// The cycle 7 relay probe exactly (`out/relay-coverage/cycle7/run1` and
/// `run2/cases/probes/mesh.luau`), with the conformance runner's `log` as
/// `print`. Studio 0.751.0.7511598 Edit's captured rows follow it.
const SURFACE_SLOTS_PROBE: &str = r#"
    local function log(...) print(...) end
    local function check(name,fn) local ok,v=pcall(fn) log(name,tostring(ok),tostring(v)) end
    local p=Instance.new("MeshPart")
    local a=Instance.new("SurfaceAppearance",p)
    check("default",function()return a.SurfaceSlot end)
    for _,v in {-2,-1,0,2,3.5} do check("slot"..v,function()a.SurfaceSlot=v return a.SurfaceSlot end) end
    check("slots",function()return #p:GetSurfaceSlotsAsync() end)
    check("plain",function()a:Destroy() return #p:GetSurfaceSlotsAsync() end)
    p:Destroy()
"#;

#[test]
fn get_surface_slots_replays_the_measured_studio_probe() {
    let rt = surface_slots_runtime();
    rt.run_source("Workspace.Script", SURFACE_SLOTS_PROBE, None)
        .unwrap();
    assert_eq!(
        lines(&rt),
        [
            "default true -1",
            "slot-2 true -2",
            "slot-1 true -1",
            "slot0 true 0",
            "slot2 true 2",
            "slot3.5 true 3",
            "slots false MeshPart:GetSurfaceSlotsAsync is not yet enabled",
            "plain false MeshPart:GetSurfaceSlotsAsync is not yet enabled",
        ]
    );
}

const SURFACE_SLOTS_SOURCE: &str = r#"
    local empty = workspace:FindFirstChild("Empty")
    local loaded = workspace:FindFirstChild("Loaded")
    local loose = Instance.new("MeshPart")
    local function try(label, f)
        local ok, result = pcall(f)
        if ok then
            print(label, true, type(result), #result, next(result) == nil)
        else
            print(label, false, result)
        end
    end
    try("loose", function() return loose:GetSurfaceSlotsAsync() end)
    loose.Parent = workspace
    try("loose parented", function() return loose:GetSurfaceSlotsAsync() end)
    try("empty", function() return empty:GetSurfaceSlotsAsync() end)
    try("loaded", function() return loaded:GetSurfaceSlotsAsync() end)
    try("wrong receiver", function() return Instance.new("Part"):GetSurfaceSlotsAsync() end)
    local appearance = Instance.new("SurfaceAppearance")
    print("slot default", appearance.SurfaceSlot)
    appearance.SurfaceSlot = 2
    appearance.Parent = empty
    print("slot set", appearance.SurfaceSlot, pcall(function() return #empty:GetSurfaceSlotsAsync() end))
"#;

#[test]
fn get_surface_slots_checks_availability_before_the_hierarchy() {
    let rt = surface_slots_runtime();
    rt.run_source("Workspace.Script", SURFACE_SLOTS_SOURCE, None)
        .unwrap();
    assert_eq!(
        lines(&rt),
        [
            "loose false MeshPart:GetSurfaceSlotsAsync is not yet enabled",
            "loose parented false MeshPart:GetSurfaceSlotsAsync is not yet enabled",
            "empty false MeshPart:GetSurfaceSlotsAsync is not yet enabled",
            "loaded false MeshPart:GetSurfaceSlotsAsync is not yet enabled",
            "wrong receiver false GetSurfaceSlotsAsync is not a valid member of Part \"Part\"",
            "slot default -1",
            "slot set 2 false MeshPart:GetSurfaceSlotsAsync is not yet enabled",
        ]
    );
}

#[test]
fn get_surface_slots_works_on_a_client() {
    let rt = surface_slots_runtime();
    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.Script",
        r#"
        local empty = workspace:FindFirstChild("Empty")
        local loaded = workspace:FindFirstChild("Loaded")
        print("client", pcall(function() return #empty:GetSurfaceSlotsAsync() end))
        print("client loaded", pcall(function() return loaded:GetSurfaceSlotsAsync() end))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        lines(&rt),
        [
            "client false MeshPart:GetSurfaceSlotsAsync is not yet enabled",
            "client loaded false MeshPart:GetSurfaceSlotsAsync is not yet enabled",
        ]
    );
}

#[test]
fn mesh_part_fidelity_writes_require_capability() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local mp = Instance.new("MeshPart")
        local function try(label, f)
            local ok, err = pcall(f)
            print(label, ok, err)
        end
        try("render", function() mp.RenderFidelity = Enum.RenderFidelity.Precise end)
        try("collision", function() mp.CollisionFidelity = Enum.CollisionFidelity.PreciseConvexDecomposition end)
        try("fluid", function() mp.FluidFidelity = Enum.FluidFidelity.UsePreciseGeometry end)
        try("render reset", function() mp:ResetPropertyToDefault("RenderFidelity") end)
        try("collision reset", function() mp:ResetPropertyToDefault("CollisionFidelity") end)
        try("fluid reset", function() mp:ResetPropertyToDefault("FluidFidelity") end)
        print("kept", mp.RenderFidelity, mp.CollisionFidelity, mp.FluidFidelity,
            mp:IsPropertyModified("RenderFidelity"), mp:IsPropertyModified("CollisionFidelity"),
            mp:IsPropertyModified("FluidFidelity"))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        lines(&rt),
        [
            "render false The current thread cannot write 'RenderFidelity' (lacking capability PluginOrOpenCloud)",
            "collision false The current thread cannot write 'CollisionFidelity' (lacking capability PluginOrOpenCloud)",
            "fluid false The current thread cannot write 'FluidFidelity' (lacking capability PluginOrOpenCloud)",
            "render reset false The current thread cannot write 'RenderFidelity' (lacking capability PluginOrOpenCloud)",
            "collision reset false The current thread cannot write 'CollisionFidelity' (lacking capability PluginOrOpenCloud)",
            "fluid reset false The current thread cannot write 'FluidFidelity' (lacking capability PluginOrOpenCloud)",
            "kept Enum.RenderFidelity.Automatic Enum.CollisionFidelity.Box Enum.FluidFidelity.Automatic false false false",
        ]
    );
}

#[test]
fn mesh_part_fidelity_writes_require_capability_on_a_client() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.Script",
        r#"
        local mp = Instance.new("MeshPart")
        print("render", pcall(function() mp.RenderFidelity = Enum.RenderFidelity.Precise end))
        print("collision", pcall(function() mp.CollisionFidelity = Enum.CollisionFidelity.PreciseConvexDecomposition end))
        print("fluid", pcall(function() mp.FluidFidelity = Enum.FluidFidelity.UsePreciseGeometry end))
        print("kept", mp.RenderFidelity, mp.CollisionFidelity, mp.FluidFidelity)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        lines(&rt),
        [
            "render false The current thread cannot write 'RenderFidelity' (lacking capability PluginOrOpenCloud)",
            "collision false The current thread cannot write 'CollisionFidelity' (lacking capability PluginOrOpenCloud)",
            "fluid false The current thread cannot write 'FluidFidelity' (lacking capability PluginOrOpenCloud)",
            "kept Enum.RenderFidelity.Automatic Enum.CollisionFidelity.Box Enum.FluidFidelity.Automatic",
        ]
    );
}

#[test]
fn mesh_part_fidelity_writes_work_for_command_bar() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source_in(
        "CommandBar",
        "CommandBar",
        r#"
        local src = Instance.new("MeshPart")
        local dst = Instance.new("MeshPart")
        src.RenderFidelity = Enum.RenderFidelity.Precise
        src.CollisionFidelity = Enum.CollisionFidelity.PreciseConvexDecomposition
        src.FluidFidelity = Enum.FluidFidelity.UsePreciseGeometry
        print("written", src.RenderFidelity, src.FluidFidelity,
            src:IsPropertyModified("CollisionFidelity"))
        dst:ApplyMesh(src)
        print("copied", dst.RenderFidelity, dst.FluidFidelity,
            dst:IsPropertyModified("CollisionFidelity"))
        src:ResetPropertyToDefault("RenderFidelity")
        src:ResetPropertyToDefault("FluidFidelity")
        print("reset", src.RenderFidelity, src.FluidFidelity)
        "#,
    )
    .unwrap();
    assert_eq!(
        lines(&rt),
        [
            "written Enum.RenderFidelity.Precise Enum.FluidFidelity.UsePreciseGeometry true",
            "copied Enum.RenderFidelity.Precise Enum.FluidFidelity.UsePreciseGeometry true",
            "reset Enum.RenderFidelity.Automatic Enum.FluidFidelity.Automatic",
        ]
    );
}

#[test]
fn mesh_apply_matches_measured_studio_rows() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local src = Instance.new("MeshPart")
        local dst = Instance.new("MeshPart")
        local plain = Instance.new("MeshPart")
        local function try(label, f)
            local ok, err = pcall(f)
            print(label, ok, err)
        end
        print("defaults", src.RenderFidelity, src.CollisionFidelity, src.FluidFidelity)
        try("render", function()
            src.RenderFidelity = Enum.RenderFidelity.Precise
            return src.RenderFidelity
        end)
        try("collision", function()
            src.CollisionFidelity = Enum.CollisionFidelity.PreciseConvexDecomposition
            return src.CollisionFidelity
        end)
        try("fluid", function()
            src.FluidFidelity = Enum.FluidFidelity.UsePreciseGeometry
            return src.FluidFidelity
        end)
        print("source", src.RenderFidelity, src.CollisionFidelity, src.FluidFidelity)
        try("missing", function() return dst:ApplyMesh() end)
        try("nil", function() return dst:ApplyMesh(nil) end)
        try("part", function() return dst:ApplyMesh(Instance.new("Part")) end)
        try("number", function() return dst:ApplyMesh(5) end)
        try("string", function() return dst:ApplyMesh("x") end)
        try("table", function() return dst:ApplyMesh({}) end)
        try("wrong", function() return Instance.new("Part"):ApplyMesh(src) end)
        try("extra", function() return dst:ApplyMesh(src, "extra") end)
        print("target", dst.RenderFidelity, dst.CollisionFidelity, dst.FluidFidelity)
        try("source to dst", function() return dst:ApplyMesh(src) end)
        print("applied", dst.RenderFidelity, dst.CollisionFidelity, dst.FluidFidelity)
        try("self", function() return dst:ApplyMesh(dst) end)
        try("repeat", function() return dst:ApplyMesh(src) end)
        try("plain", function() return dst:ApplyMesh(plain) end)
        print("reset", dst.RenderFidelity, dst.CollisionFidelity, dst.FluidFidelity)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        lines(&rt),
        [
            "defaults Enum.RenderFidelity.Automatic Enum.CollisionFidelity.Box Enum.FluidFidelity.Automatic",
            "render false The current thread cannot write 'RenderFidelity' (lacking capability PluginOrOpenCloud)",
            "collision false The current thread cannot write 'CollisionFidelity' (lacking capability PluginOrOpenCloud)",
            "fluid false The current thread cannot write 'FluidFidelity' (lacking capability PluginOrOpenCloud)",
            "source Enum.RenderFidelity.Automatic Enum.CollisionFidelity.Box Enum.FluidFidelity.Automatic",
            "missing false Argument 1 missing or nil",
            "nil false ApplyMesh requires an MeshPart object",
            "part false ApplyMesh requires an MeshPart object",
            "number false Unable to cast value to Object",
            "string false Unable to cast value to Object",
            "table false Unable to cast value to Object",
            "wrong false ApplyMesh is not a valid member of Part \"Part\"",
            "extra true nil",
            "target Enum.RenderFidelity.Automatic Enum.CollisionFidelity.Box Enum.FluidFidelity.Automatic",
            "source to dst true nil",
            "applied Enum.RenderFidelity.Automatic Enum.CollisionFidelity.Box Enum.FluidFidelity.Automatic",
            "self true nil",
            "repeat true nil",
            "plain true nil",
            "reset Enum.RenderFidelity.Automatic Enum.CollisionFidelity.Box Enum.FluidFidelity.Automatic",
        ]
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
        try("table", function() mp:ApplyMesh({}) end)
        try("wrong receiver", function() Instance.new("Part"):ApplyMesh(mp) end)
        try("self", function() mp:ApplyMesh(mp) end)
        "#,
        0,
        &[
            "missing false Argument 1 missing or nil",
            "nil false ApplyMesh requires an MeshPart object",
            "part false ApplyMesh requires an MeshPart object",
            "number false Unable to cast value to Object",
            "string false Unable to cast value to Object",
            "table false Unable to cast value to Object",
            "wrong receiver false ApplyMesh is not a valid member of Part \"Part\"",
            "self true nil",
        ],
    );
}

#[test]
fn apply_mesh_reports_the_legacy_ids_as_changed() {
    let rt = apply_mesh_runtime();
    rt.run_source(
        "Workspace.Script",
        r#"
        local src = workspace:FindFirstChild("Source")
        local dst = workspace:FindFirstChild("Target")
        src.TextureID = "rbxassetid://456"
        local seen = {}
        dst.Changed:Connect(function(name)
            if name == "MeshId" or name == "TextureID" then
                table.insert(seen, name)
            end
        end)
        dst:ApplyMesh(src)
        task.wait()
        table.sort(seen)
        print(table.concat(seen, ","))
        table.clear(seen)
        dst:ApplyMesh(src)
        task.wait()
        print(#seen)
        "#,
        None,
    )
    .unwrap();
    for _ in 0..3 {
        rt.world_mut().scheduler.begin_frame();
        rt.resume_due(Queue::Task);
    }
    assert_eq!(lines(&rt), ["MeshId,TextureID", "0"]);
}

#[test]
fn apply_mesh_reports_the_legacy_views_of_what_it_copies() {
    expect_core(
        r###"
        local source = Instance.new("MeshPart")
        source.TextureID = "rbxassetid://456"
        local target = Instance.new("MeshPart")
        local changed = {}
        target.Changed:Connect(function(name)
            if name == "TextureID" or name == "TextureContent" then
                table.insert(changed, name)
            end
        end)
        target:ApplyMesh(source)
        task.wait()
        table.sort(changed)
        print(table.concat(changed, ","))
        "###,
        5,
        &["TextureContent,TextureID"],
    );
}

#[test]
fn a_box_mesh_part_reads_hull_collides_as_its_box_and_weighs_as_its_mesh() {
    expect(
        r#"
        local assets = game:GetService("AssetService")
        local function prism(outline, fan)
            local mesh = assets:CreateEditableMesh()
            local front, back = {}, {}
            for i, p in outline do
                front[i] = mesh:AddVertex(Vector3.new(p.X, p.Y, 2))
                back[i] = mesh:AddVertex(Vector3.new(p.X, p.Y, 0))
            end
            for _, t in fan do
                mesh:AddTriangle(front[t[1]], front[t[2]], front[t[3]])
                mesh:AddTriangle(back[t[1]], back[t[3]], back[t[2]])
            end
            for i = 1, #outline do
                local j = i % #outline + 1
                mesh:AddTriangle(back[i], back[j], front[j])
                mesh:AddTriangle(back[i], front[j], front[i])
            end
            return mesh
        end
        local wedge = prism({ Vector2.zero, Vector2.new(4, 0), Vector2.new(0, 6) }, { { 1, 2, 3 } })
        local corner = prism({ Vector2.zero, Vector2.new(6, 0), Vector2.new(6, 1), Vector2.one,
            Vector2.new(1, 6), Vector2.new(0, 6) }, { { 1, 2, 3 }, { 1, 3, 4 }, { 1, 4, 5 }, { 1, 5, 6 } })
        local box = prism({ Vector2.zero, Vector2.new(4, 0), Vector2.new(4, 6), Vector2.new(0, 6) },
            { { 1, 2, 3 }, { 1, 3, 4 } })
        print("box", assets:CreateMeshPartAsync(Content.fromObject(box),
            { CollisionFidelity = Enum.CollisionFidelity.Box }).CollisionFidelity.Name)
        for _, mesh in { wedge, corner } do
            for _, fidelity in (if mesh == wedge then { "Default", "Hull", "Box" } else { "Hull", "Box" }) do
                local part = assets:CreateMeshPartAsync(Content.fromObject(mesh), {
                    CollisionFidelity = Enum.CollisionFidelity[fidelity] })
                part.Anchored = true
                part.CustomPhysicalProperties = PhysicalProperties.new(1, 0.3, 0.5)
                part.Parent = workspace
                local params = RaycastParams.new()
                params.FilterType = Enum.RaycastFilterType.Include
                params.FilterDescendantsInstances = { part }
                local hit = workspace:Raycast(Vector3.new(2, 40, 1), Vector3.new(0, -80, 0), params)
                print(fidelity, part.CollisionFidelity.Name, string.format("%.4f %.3f", part:GetMass(), hit.Position.Y),
                    part:Clone().CollisionFidelity.Name)
                part:Destroy()
            end
        end
        "#,
        2,
        &[
            "box Box",
            "Default Default 24.0000 3.000 Default",
            "Hull Hull 24.0000 3.000 Hull",
            "Box Hull 24.0000 6.000 Hull",
            "Hull Hull 22.0000 5.000 Hull",
            "Box Hull 22.0000 6.000 Hull",
        ],
    );
}

#[test]
fn a_flat_mesh_hull_is_a_heavy_wide_box_and_other_fidelities_its_triangles() {
    expect(
        r#"
        local assets = game:GetService("AssetService")
        local V = Vector3.new
        local function make(points, fidelity)
            local mesh = assets:CreateEditableMesh()
            local v = {}
            for i, p in points do v[i] = mesh:AddVertex(p) end
            mesh:AddTriangle(v[1], v[2], v[3])
            local part = assets:CreateMeshPartAsync(Content.fromObject(mesh), { CollisionFidelity = fidelity })
            part.Anchored = true
            part.CustomPhysicalProperties = PhysicalProperties.new(1, 0.3, 0.5)
            part.CFrame = CFrame.new(0, 1500, 0)
            part.Parent = workspace
            return part
        end
        local function ends(part)
            local params = RaycastParams.new()
            params.FilterType = Enum.RaycastFilterType.Include
            params.FilterDescendantsInstances = { part }
            local out = {}
            for _, axis in { V(1, 0, 0), V(0, 1, 0), V(0, 0, 1) } do
                for _, sign in { 1, -1 } do
                    local hit = workspace:Raycast(part.Position + axis * sign * 100, -axis * sign * 200, params)
                    local at = hit and hit.Position - part.Position
                    table.insert(out, at and string.format("%g %g %g", math.round(at.X * 100) / 100 + 0,
                        math.round(at.Y * 100) / 100 + 0, math.round(at.Z * 100) / 100 + 0) or "-")
                end
            end
            return table.concat(out, " | ")
        end
        local corner = { V(0, 0, 0), V(4, 0, 0), V(0, 0, 4) }
        local wide = { V(0, 0, 0), V(8, 0, 0), V(0, 0, 8) }
        local upright = { V(0, 0, 0), V(4, 0, 0), V(0, 4, 0) }
        for _, points in { corner, wide, upright } do
            local hull = make(points, Enum.CollisionFidelity.Hull)
            print(math.round(hull:GetMass() * 1000) / 1000, ends(hull))
            hull:Destroy()
        end
        for _, points in { corner, { V(4, 0, 4), V(0, 0, 4), V(4, 0, 0) } } do
            local thin = make(points, Enum.CollisionFidelity.Default)
            print(math.round(thin:GetMass() * 1000000) / 1000000, ends(thin))
            thin:Destroy()
        end
        "#,
        0,
        &[
            "20 6 0 0 | -2 0 0 | 0 10 0 | 0 -10 0 | 0 0 6 | 0 0 -2",
            "80 12 0 0 | -4 0 0 | 0 20 0 | 0 -20 0 | 0 0 12 | 0 0 -4",
            "20 6 0 0 | -2 0 0 | 0 6 0 | 0 -2 0 | 0 0 10 | 0 0 -10",
            "0.016008 4 0 0 | 0 0 0 | 0 0 0 | 0 0 0 | 0 0 4 | 0 0 0",
            "0.016008 4 0 0 | 4 0 0 | - | - | 0 0 4 | 0 0 4",
        ],
    );
}

#[test]
fn create_mesh_part_takes_a_content_id() {
    let out = run(
        r#"
        local insert = game:GetService("InsertService")
        local mesh = game:GetService("AssetService"):CreateEditableMesh()
        local function attempt(...)
            local ok, got = pcall(insert.CreateMeshPartAsync, insert, ...)
            print(ok, if ok then got.MeshContent.Uri else got)
        end
        local box, render = Enum.CollisionFidelity.Box, Enum.RenderFidelity.Automatic
        attempt("rbxassetid://123", box, render)
        attempt(Content.fromObject(mesh), box, render)
        attempt(Content.fromAssetId(1), box, render)
        attempt(Content.none, box, render)
        attempt("", box, render)
        attempt("bad", box, render)
        attempt("rbxassetid://1")
        attempt(5, box, render)
        attempt("rbxassetid://1", Enum.Material.Wood, render)
        attempt("rbxassetid://1", box, 5)
        "#,
        0,
    );
    assert_eq!(
        out,
        [
            "true rbxassetid://123",
            "false Unable to cast Content to ContentId",
            "false Unable to cast Content to ContentId",
            "false Unable to cast Content to ContentId",
            "false Mesh content must not be empty",
            "false Mesh content \"bad\" is not a valid content id",
            "false Argument 2 missing or nil",
            "false Unable to cast double to ContentId",
            "false Unable to cast Material to CollisionFidelity",
            "false Unable to cast double to RenderFidelity",
        ]
    );
}
