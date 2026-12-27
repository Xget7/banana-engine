use crate::runtime::scheduler::Clock;
use crate::tests::*;
use glam::Vec3;
use rook_content::decode::mesh::union::physics;
use rook_dom::{Dom, InstanceId};
use rook_types::{CFrame, Content, Hull, SavedCollision, Value, Vector3};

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

fn solid() -> Vec<u8> {
    physics::encode(&[cuboid(
        Vec3::new(-3.0, -1.0, -1.0),
        Vec3::new(3.0, 1.0, 1.0),
    )])
}

fn gap() -> Vec<u8> {
    physics::encode(&[
        cuboid(Vec3::new(-3.0, -1.0, -1.0), Vec3::new(-1.0, 1.0, 1.0)),
        cuboid(Vec3::new(1.0, -1.0, -1.0), Vec3::new(3.0, 1.0, 1.0)),
    ])
}

fn set(dom: &mut Dom, id: InstanceId, name: &str, value: Value) {
    dom.set_property_by_name(id, name, value).unwrap();
}

fn operation(dom: &mut Dom, parent: InstanceId, class: &str, name: &str, at: Vec3) -> InstanceId {
    let id = dom.create_by_name(class).unwrap();
    dom.set_name(id, name.to_owned()).unwrap();
    set(dom, id, "Anchored", Value::Bool(true));
    set(dom, id, "Size", Value::Vector3(Vector3::new(6.0, 2.0, 2.0)));
    set(dom, id, "CFrame", Value::CFrame(CFrame::from_position(at)));
    set(
        dom,
        id,
        "Color",
        Value::Color3(rook_types::Color3::new(1.0, 0.0, 0.0)),
    );
    dom.set_parent(id, Some(parent)).unwrap();
    id
}

#[allow(clippy::too_many_arguments)]
fn geometry(
    dom: &mut Dom,
    id: InstanceId,
    mesh: &[u8],
    mesh2: &[u8],
    child: &[u8],
    child2: &[u8],
    asset: &str,
    collision: Vec<u8>,
    initial: Vec3,
    triangles: i32,
) {
    set(
        dom,
        id,
        "MeshData",
        Value::BinaryString(mesh.to_vec().into()),
    );
    set(
        dom,
        id,
        "MeshData2",
        Value::SharedString(rbx_types::SharedString::new(mesh2.to_vec())),
    );
    set(
        dom,
        id,
        "ChildData",
        Value::BinaryString(child.to_vec().into()),
    );
    set(
        dom,
        id,
        "ChildData2",
        Value::SharedString(rbx_types::SharedString::new(child2.to_vec())),
    );
    set(dom, id, "Content", Value::Content(Content::from_uri(asset)));
    set(
        dom,
        id,
        "PhysicalConfigData",
        Value::BinaryString(collision.into()),
    );
    set(
        dom,
        id,
        "InitialSize",
        Value::Vector3(Vector3::new(initial.x, initial.y, initial.z)),
    );
    set(dom, id, "TriangleCount", Value::Int32(triangles));
}

fn pair() -> (Runtime, InstanceId, InstanceId) {
    let mut dom = Dom::new();
    let workspace = dom.get_service("Workspace").unwrap();
    let target = operation(
        &mut dom,
        workspace,
        "IntersectOperation",
        "Target",
        Vec3::ZERO,
    );
    let source = operation(
        &mut dom,
        workspace,
        "UnionOperation",
        "Source",
        Vec3::new(100.0, 0.0, 0.0),
    );
    geometry(
        &mut dom,
        target,
        b"target-mesh",
        b"target-mesh2",
        b"target-child",
        b"target-child2",
        "rbxassetid://111",
        solid(),
        Vec3::new(6.0, 2.0, 2.0),
        12,
    );
    geometry(
        &mut dom,
        source,
        b"source-mesh",
        b"source-mesh2",
        b"source-child",
        b"source-child2",
        "rbxassetid://222",
        gap(),
        Vec3::new(4.0, 2.0, 2.0),
        34,
    );
    set(
        &mut dom,
        target,
        "PhysicsData",
        Value::BinaryString(b"target-physics".to_vec().into()),
    );
    set(
        &mut dom,
        source,
        "PhysicsData",
        Value::BinaryString(b"source-physics".to_vec().into()),
    );
    (
        Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap(),
        target,
        source,
    )
}

fn lines(rt: &Runtime) -> Vec<String> {
    rt.take_log().into_iter().map(|e| e.message).collect()
}

#[allow(
    clippy::disallowed_methods,
    reason = "the test compares the raw stored geometry Values of two parts, whatever their types"
)]
fn same_geometry(dom: &Dom, target: InstanceId, source: InstanceId) {
    for name in [
        "MeshData",
        "MeshData2",
        "ChildData",
        "ChildData2",
        "Content",
        "PhysicalConfigData",
        "PhysicsData",
    ] {
        assert_eq!(
            dom.property_by_name(target, name),
            dom.property_by_name(source, name),
            "{name}"
        );
    }
    assert_eq!(
        dom.vector3_property(target, "InitialSize"),
        dom.vector3_property(source, "InitialSize")
    );
    assert_eq!(
        dom.number_property(target, "TriangleCount"),
        dom.number_property(source, "TriangleCount")
    );
}

#[test]
fn substitute_copies_geometry_and_refreshes_collision() {
    let (rt, target, source) = pair();
    rt.run_source(
        "Workspace.Script",
        r#"
        local target = workspace:FindFirstChild("Target")
        local source = workspace:FindFirstChild("Source")
        local marker = Instance.new("Attachment")
        marker.Parent = target
        local down = Vector3.new(0, 0, -20)
        local before = workspace:Raycast(Vector3.new(0, 0, 5), down)
        print("before", before ~= nil and before.Instance == target,
            target.MeshSize, target.TriangleCount)
        print("ok", pcall(function() target:SubstituteGeometry(source) end))
        print("after", workspace:Raycast(Vector3.new(0, 0, 5), down))
        print("kept", target.Name, target.Parent == workspace,
            target.Size, target.CFrame == CFrame.new(0, 0, 0),
            target.Color == Color3.new(1, 0, 0),
            target:FindFirstChildOfClass("Attachment") ~= nil,
            source.Parent == workspace, source.MeshSize)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        lines(&rt),
        [
            "before true 6, 2, 2 12",
            "ok true",
            "after nil",
            "kept Target true 4, 2, 2 true true true true 4, 2, 2",
        ]
    );
    let dom = &rt.world().dom;
    same_geometry(dom, target, source);
    let collision = physics::decode(&dom.binary_property(target, "PhysicalConfigData").unwrap())
        .expect("the copied collision decodes");
    let SavedCollision::Hulls { hulls, .. } = collision else {
        panic!("not hulls");
    };
    assert_eq!(hulls.len(), 2);
    assert_eq!(
        dom.cframe_property(target, "CFrame"),
        Some(CFrame::IDENTITY)
    );
}

#[test]
fn invalid_source_leaves_the_receiver_unchanged() {
    let (rt, target, _) = pair();
    rt.run_source(
        "Workspace.Script",
        r#"
        local target = workspace:FindFirstChild("Target")
        local part = Instance.new("Part")
        print(pcall(function() target:SubstituteGeometry(part) end))
        print(pcall(function() target:SubstituteGeometry(nil) end))
        print(pcall(function() target:SubstituteGeometry() end))
        print((pcall(function() part:SubstituteGeometry(target) end)))
        print(target.MeshSize, target.TriangleCount)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        lines(&rt),
        [
            "true",
            "true",
            "false Argument 1 missing or nil",
            "false",
            "6, 2, 2 12",
        ]
    );
    let dom = &rt.world().dom;
    assert_eq!(
        dom.binary_property(target, "MeshData").as_deref(),
        Some(&b"target-mesh"[..])
    );
    assert_eq!(
        dom.binary_property(target, "PhysicalConfigData"),
        Some(solid())
    );
    assert_eq!(
        dom.vector3_property(target, "InitialSize"),
        Some(Vec3::new(6.0, 2.0, 2.0))
    );
}

#[test]
fn substituting_itself_or_repeating_is_stable() {
    let (rt, target, source) = pair();
    rt.run_source(
        "Workspace.Script",
        r#"
        local target = workspace:FindFirstChild("Target")
        local source = workspace:FindFirstChild("Source")
        print(pcall(function() target:SubstituteGeometry(target) end))
        print(pcall(function() target:SubstituteGeometry(source) end))
        print(pcall(function() target:SubstituteGeometry(source) end))
        print(target.MeshSize, target.TriangleCount)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(lines(&rt), ["true", "true", "true", "4, 2, 2 34"]);
    same_geometry(&rt.world().dom, target, source);
}

#[test]
fn hidden_geometry_stays_unreachable_from_scripts() {
    let (rt, _, _) = pair();
    rt.run_source(
        "Workspace.Script",
        r#"
        local target = workspace:FindFirstChild("Target")
        local function hidden()
            local function denied(read)
                return not pcall(function() return read() end)
            end
            return denied(function() return target.MeshData end)
                and denied(function() return target.InitialSize end)
                and denied(function() return target.PhysicsData end)
                and denied(function() return target.ChildData end)
        end
        local before = hidden()
        local writeMesh = pcall(function() target.MeshData = "x" end)
        local writeInitial = pcall(function() target.InitialSize = Vector3.new(1, 1, 1) end)
        target:SubstituteGeometry(workspace:FindFirstChild("Source"))
        print(before, hidden(), writeMesh, writeInitial,
            (pcall(function() target.PhysicsData = "y" end)))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(lines(&rt), ["true true false false false"]);
}

#[test]
fn substitutes_inside_a_world_model() {
    let mut dom = Dom::new();
    let workspace = dom.get_service("Workspace").unwrap();
    let model = dom.create_by_name("WorldModel").unwrap();
    dom.set_name(model, "Sandbox".to_owned()).unwrap();
    dom.set_parent(model, Some(workspace)).unwrap();
    let target = operation(&mut dom, model, "UnionOperation", "Target", Vec3::ZERO);
    let source = operation(
        &mut dom,
        model,
        "NegateOperation",
        "Source",
        Vec3::new(0.0, 100.0, 0.0),
    );
    geometry(
        &mut dom,
        target,
        b"a",
        b"a",
        b"a",
        b"a",
        "",
        solid(),
        Vec3::new(6.0, 2.0, 2.0),
        3,
    );
    geometry(
        &mut dom,
        source,
        b"b",
        b"b",
        b"b",
        b"b",
        "",
        gap(),
        Vec3::new(4.0, 2.0, 2.0),
        5,
    );
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local model = workspace:FindFirstChild("Sandbox")
        local target = model:FindFirstChild("Target")
        local down = Vector3.new(0, 0, -20)
        print(model:Raycast(Vector3.new(0, 0, 5), down) ~= nil,
            workspace:Raycast(Vector3.new(0, 0, 5), down) ~= nil)
        target:SubstituteGeometry(model:FindFirstChild("Source"))
        print(model:Raycast(Vector3.new(0, 0, 5), down), target.MeshSize)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(lines(&rt), ["true false", "nil 4, 2, 2"]);
}

#[test]
fn substitute_takes_the_unscaled_solid_and_reports_what_scripts_see() {
    let (rt, _, _) = pair();
    rt.run_source(
        "Workspace.Script",
        r#"
        local target = workspace:FindFirstChild("Target")
        local source = workspace:FindFirstChild("Source")
        source.Size *= 2
        local names = {}
        target.Changed:Connect(function(name)
            table.insert(names, name)
        end)
        target:SubstituteGeometry(source)
        target:SubstituteGeometry(Instance.new("Folder"))
        task.wait()
        table.sort(names)
        print(target.Size, source.Size)
        print(table.concat(names, ","))
        "#,
        None,
    )
    .unwrap();
    step(&rt);
    step(&rt);
    assert_eq!(
        lines(&rt),
        [
            "4, 2, 2 12, 4, 4",
            "AssemblyMass,Mass,MeshSize,Size,SmoothingAngle",
        ]
    );
}
