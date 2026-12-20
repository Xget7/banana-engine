use crate::tests::*;
use glam::Vec3;
use rook_content::decode::mesh::union::physics;
use rook_dom::Dom;
use rook_types::{CFrame, Hull, Value, Vector3};

fn near_name() -> &'static str {
    r#"
    local function near(a, b, eps)
        return (a - b).Magnitude <= (eps or 1e-4)
    end
    "#
}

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

fn gap_geometry() -> Vec<u8> {
    physics::encode(&[
        cuboid(Vec3::new(-3.0, -1.0, -1.0), Vec3::new(-1.0, 1.0, 1.0)),
        cuboid(Vec3::new(1.0, -1.0, -1.0), Vec3::new(3.0, 1.0, 1.0)),
    ])
}

#[test]
fn get_closest_point_uses_real_primitive_shapes_and_transforms() {
    let source = format!(
        r#"
        {near}
        local p = Instance.new("Part")
        p.Anchored = true
        p.Size = Vector3.new(4, 2, 2)
        p.CFrame = CFrame.new(100, 50, -20) * CFrame.Angles(0, math.pi / 2, 0)
        p.Parent = workspace
        print("box outside", near(p:GetClosestPointOnSurface(Vector3.new(105, 50, -20)), Vector3.new(101, 50, -20)))
        local inside = Vector3.new(100, 50.2, -20.5)
        print("box inside", near(p:GetClosestPointOnSurface(inside), inside))
        local boundary = p.CFrame:PointToWorldSpace(Vector3.new(2, 1, 0))
        print("box boundary", near(p:GetClosestPointOnSurface(boundary), boundary))
        local outside = p.CFrame:PointToWorldSpace(Vector3.new(3, 2, 0))
        local on_edge = p.CFrame:PointToWorldSpace(Vector3.new(2, 1, 0))
        print("box edge", near(p:GetClosestPointOnSurface(outside), on_edge))

        local b = Instance.new("Part")
        b.Anchored = true
        b.Shape = Enum.PartType.Ball
        b.Size = Vector3.new(4, 6, 2)
        b.CFrame = CFrame.new(-30, 10, 40)
        b.Parent = workspace
        print("ball", near(b:GetClosestPointOnSurface(Vector3.new(-25, 10, 40)), Vector3.new(-29, 10, 40)))
        local inside_ball = Vector3.new(-30, 10.5, 40)
        print("ball inside", near(b:GetClosestPointOnSurface(inside_ball), inside_ball))
        local on_ball = Vector3.new(-30, 11, 40)
        print("ball boundary", near(b:GetClosestPointOnSurface(on_ball), on_ball))

        local c = Instance.new("Part")
        c.Anchored = true
        c.Shape = Enum.PartType.Cylinder
        c.Size = Vector3.new(6, 4, 4)
        c.CFrame = CFrame.new(10, 20, 30)
        c.Parent = workspace
        print("cylinder side", near(c:GetClosestPointOnSurface(Vector3.new(10, 25, 30)), Vector3.new(10, 22, 30)))
        print("cylinder cap", near(c:GetClosestPointOnSurface(Vector3.new(15, 20, 30)), Vector3.new(13, 20, 30)))
        print("cylinder cap inside radius", near(c:GetClosestPointOnSurface(Vector3.new(15, 21, 30)), Vector3.new(13, 21, 30)))
        print("cylinder rim", near(c:GetClosestPointOnSurface(Vector3.new(15, 25, 30)), Vector3.new(13, 22, 30)))
        local inside_cyl = Vector3.new(10, 20, 30)
        print("cylinder inside", near(c:GetClosestPointOnSurface(inside_cyl), inside_cyl))
        c.CFrame = CFrame.new(100, 50, -20) * CFrame.Angles(0, 0, math.pi / 2)
        print("cylinder turned", near(c:GetClosestPointOnSurface(Vector3.new(100, 55, -20)), Vector3.new(100, 53, -20)))

        local w = Instance.new("WedgePart")
        w.Anchored = true
        w.Size = Vector3.new(4, 2, 2)
        w.CFrame = CFrame.new(50, 60, 70)
        w.Parent = workspace
        print("wedge slope", near(w:GetClosestPointOnSurface(Vector3.new(50, 62, 69.5)), Vector3.new(50, 60.75, 70.75), 5e-4))
        local inside_wedge = Vector3.new(50, 59.2, 70)
        print("wedge inside", near(w:GetClosestPointOnSurface(inside_wedge), inside_wedge))
        local wedge_surface = Vector3.new(50, 60.75, 70.75)
        print("wedge boundary", near(w:GetClosestPointOnSurface(wedge_surface), wedge_surface, 5e-4))

        local cw = Instance.new("CornerWedgePart")
        cw.Anchored = true
        cw.Size = Vector3.new(4, 2, 2)
        cw.CFrame = CFrame.new(-50, -60, 70)
        cw.Parent = workspace
        local inside_corner = cw.CFrame:PointToWorldSpace(Vector3.new(0.4, -0.6, -0.2))
        print("corner wedge inside", near(cw:GetClosestPointOnSurface(inside_corner), inside_corner))
        local apex = cw.CFrame:PointToWorldSpace(Vector3.new(2, 1, -1))
        print("corner wedge boundary", near(cw:GetClosestPointOnSurface(apex), apex))
        local below = cw.CFrame:PointToWorldSpace(Vector3.new(0, -3, 0))
        local bottom = cw.CFrame:PointToWorldSpace(Vector3.new(0, -1, 0))
        print("corner wedge bottom", near(cw:GetClosestPointOnSurface(below), bottom))
        "#,
        near = near_name()
    );
    expect(
        &source,
        0,
        &[
            "box outside true",
            "box inside true",
            "box boundary true",
            "box edge true",
            "ball true",
            "ball inside true",
            "ball boundary true",
            "cylinder side true",
            "cylinder cap true",
            "cylinder cap inside radius true",
            "cylinder rim true",
            "cylinder inside true",
            "cylinder turned true",
            "wedge slope true",
            "wedge inside true",
            "wedge boundary true",
            "corner wedge inside true",
            "corner wedge boundary true",
            "corner wedge bottom true",
        ],
    );
}

#[test]
fn get_closest_point_respects_saved_mesh_hulls_and_rejects_unsupported() {
    let mut dom = Dom::new();
    let workspace = dom.get_service("Workspace").unwrap();
    let terrain = dom.create_by_name("Terrain").unwrap();
    dom.set_name(terrain, "Terrain".to_string()).unwrap();
    dom.set_parent(terrain, Some(workspace)).unwrap();

    let mesh = dom.create_by_name("MeshPart").unwrap();
    dom.set_name(mesh, "GapMesh".to_string()).unwrap();
    dom.set_property_by_name(mesh, "Anchored", Value::Bool(true))
        .unwrap();
    dom.set_property_by_name(mesh, "Size", Value::Vector3(Vector3::new(6.0, 2.0, 2.0)))
        .unwrap();
    dom.set_property_by_name(
        mesh,
        "CFrame",
        Value::CFrame(CFrame::from_position(Vec3::new(100.0, 50.0, -20.0))),
    )
    .unwrap();
    dom.set_property_by_name(
        mesh,
        "InitialSize",
        Value::Vector3(Vector3::new(6.0, 2.0, 2.0)),
    )
    .unwrap();
    dom.set_property_by_name(
        mesh,
        "PhysicalConfigData",
        Value::BinaryString(gap_geometry().into()),
    )
    .unwrap();
    dom.set_parent(mesh, Some(workspace)).unwrap();

    let union = dom.create_by_name("UnionOperation").unwrap();
    dom.set_name(union, "GapUnion".to_string()).unwrap();
    dom.set_property_by_name(union, "Anchored", Value::Bool(true))
        .unwrap();
    dom.set_property_by_name(union, "Size", Value::Vector3(Vector3::new(6.0, 2.0, 2.0)))
        .unwrap();
    dom.set_property_by_name(
        union,
        "CFrame",
        Value::CFrame(CFrame::from_position(Vec3::new(200.0, 50.0, -20.0))),
    )
    .unwrap();
    dom.set_property_by_name(
        union,
        "InitialSize",
        Value::Vector3(Vector3::new(6.0, 2.0, 2.0)),
    )
    .unwrap();
    dom.set_property_by_name(
        union,
        "PhysicalConfigData",
        Value::BinaryString(gap_geometry().into()),
    )
    .unwrap();
    dom.set_parent(union, Some(workspace)).unwrap();

    let plain = dom.create_by_name("MeshPart").unwrap();
    dom.set_name(plain, "PlainMesh".to_string()).unwrap();
    dom.set_property_by_name(plain, "Anchored", Value::Bool(true))
        .unwrap();
    dom.set_property_by_name(plain, "Size", Value::Vector3(Vector3::new(4.0, 2.0, 2.0)))
        .unwrap();
    dom.set_property_by_name(
        plain,
        "CFrame",
        Value::CFrame(CFrame::from_position(Vec3::new(-100.0, 0.0, 0.0))),
    )
    .unwrap();
    dom.set_parent(plain, Some(workspace)).unwrap();

    let source = format!(
        r#"
        {near}
        local mp = workspace:FindFirstChild("GapMesh")
        print("gap", near(mp:GetClosestPointOnSurface(Vector3.new(99.5, 50, -20)), Vector3.new(99, 50, -20)))
        print("block surface", near(mp:GetClosestPointOnSurface(Vector3.new(98, 50, -15)), Vector3.new(98, 50, -19)))
        local inside = Vector3.new(102, 50, -20)
        print("mesh inside", near(mp:GetClosestPointOnSurface(inside), inside))
        local union = workspace:FindFirstChild("GapUnion")
        print("union gap", near(union:GetClosestPointOnSurface(Vector3.new(199.5, 50, -20)), Vector3.new(199, 50, -20)))
        print("mesh resize", mp:Resize(Enum.NormalId.Right, 6), near(mp.Size, Vector3.new(12, 2, 2)), near(mp.Position, Vector3.new(103, 50, -20)))
        print("mesh rescaled", near(mp:GetClosestPointOnSurface(Vector3.new(102, 50, -20)), Vector3.new(101, 50, -20)))

        local plain = workspace:FindFirstChild("PlainMesh")
        print("box fallback", near(plain:GetClosestPointOnSurface(Vector3.new(-105, 0, 0)), Vector3.new(-102, 0, 0)))
        local inside_plain = Vector3.new(-100, 0, 0)
        print("box fallback inside", near(plain:GetClosestPointOnSurface(inside_plain), inside_plain))

        local ok, err = pcall(function()
            mp:GetClosestPointOnSurface("not a vector")
        end)
        print("bad arg", not ok, not ok and string.find(tostring(err), "Vector3 expected", 1, true) ~= nil)
        local terrain = workspace:FindFirstChildOfClass("Terrain")
        local tok, terr = pcall(function()
            return terrain:GetClosestPointOnSurface(Vector3.zero)
        end)
        print("terrain", not tok, string.find(tostring(terr), "Terrain geometry", 1, true) ~= nil)
        print("terrain resize", terrain:Resize(Enum.NormalId.Top, 1))
        "#,
        near = near_name()
    );
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source("Workspace.Script", &source, None).unwrap();
    let out = crate::tests::finish(&rt, 0);
    assert_eq!(
        out,
        [
            "gap true",
            "block surface true",
            "mesh inside true",
            "union gap true",
            "mesh resize true true true",
            "mesh rescaled true",
            "box fallback true",
            "box fallback inside true",
            "bad arg true true",
            "terrain true true",
            "terrain resize false",
        ],
        "\nsource:\n{source}"
    );
}

#[test]
fn resize_and_legacy_resize_follow_face_limits_and_transforms() {
    let source = format!(
        r#"
        {near}
        local p = Instance.new("Part")
        p.Anchored = true
        p.Size = Vector3.new(4, 2, 2)
        p.CFrame = CFrame.new(100, 50, -20) * CFrame.Angles(0, math.pi / 2, 0)
        p.Parent = workspace
        local left_before = p.CFrame:PointToWorldSpace(Vector3.new(-2, 0, 0))
        print("grow", p:Resize(Enum.NormalId.Right, 2), near(p.Size, Vector3.new(6, 2, 2)), near(p.Position, Vector3.new(100, 50, -21)), near(p.CFrame:PointToWorldSpace(Vector3.new(-3, 0, 0)), left_before))
        local back_before = p.CFrame:PointToWorldSpace(Vector3.new(0, 0, 1))
        print("legacy", p:resize(Enum.NormalId.Front, -1), near(p.Size, Vector3.new(6, 2, 1)), near(p.Position, Vector3.new(100.5, 50, -21)), near(p.CFrame:PointToWorldSpace(Vector3.new(0, 0, 0.5)), back_before))
        print("round trip front", p:Resize(Enum.NormalId.Front, 1), near(p.Size, Vector3.new(6, 2, 2)), near(p.Position, Vector3.new(100, 50, -21)))
        print("round trip right", p:Resize(Enum.NormalId.Right, -2), near(p.Size, Vector3.new(4, 2, 2)), near(p.Position, Vector3.new(100, 50, -20)))
        print("sub increment", p:Resize(Enum.NormalId.Top, 0.5), near(p.Size, Vector3.new(4, 2, 2)), near(p.Position, Vector3.new(100, 50, -20)))
        print("nonfinite", p:Resize(Enum.NormalId.Top, 0 / 0), p:Resize(Enum.NormalId.Top, math.huge), near(p.Size, Vector3.new(4, 2, 2)))

        local q = Instance.new("Part")
        q.Anchored = true
        q.Size = Vector3.new(4, 2, 2)
        q.CFrame = CFrame.new(20, 30, 40)
        q.Parent = workspace
        print("min clamp", q:Resize(Enum.NormalId.Top, -10), near(q.Size, Vector3.new(4, 0.001, 2)), near(q.Position, Vector3.new(20, 29.0005, 40)))
        print("min again", q:Resize(Enum.NormalId.Top, -1), near(q.Size, Vector3.new(4, 0.001, 2)), near(q.Position, Vector3.new(20, 29.0005, 40)))

        local m = Instance.new("Part")
        m.Anchored = true
        m.Size = Vector3.new(2047, 2, 2)
        m.CFrame = CFrame.new(0, 10, 0)
        m.Parent = workspace
        print("max clamp", m:Resize(Enum.NormalId.Right, 10), near(m.Size, Vector3.new(2048, 2, 2)), near(m.Position, Vector3.new(0.5, 10, 0)))
        print("max again", m:Resize(Enum.NormalId.Right, 1), near(m.Size, Vector3.new(2048, 2, 2)), near(m.Position, Vector3.new(0.5, 10, 0)))

        local t = Instance.new("TrussPart")
        t.Anchored = true
        t.Size = Vector3.new(2, 4, 2)
        t.CFrame = CFrame.new(10, 20, 30)
        t.Parent = workspace
        print("truss grow", t:Resize(Enum.NormalId.Top, 2), near(t.Size, Vector3.new(2, 6, 2)), near(t.Position, Vector3.new(10, 21, 30)))
        print("truss face", t:Resize(Enum.NormalId.Right, 2), near(t.Size, Vector3.new(2, 6, 2)), near(t.Position, Vector3.new(10, 21, 30)))
        print("truss increment", t:Resize(Enum.NormalId.Top, 1), near(t.Size, Vector3.new(2, 6, 2)), near(t.Position, Vector3.new(10, 21, 30)))
        t.Size = Vector3.new(2, 511, 2)
        t.CFrame = CFrame.new(10, 20, 30)
        print("truss max", t:Resize(Enum.NormalId.Top, 5), near(t.Size, Vector3.new(2, 512, 2)), near(t.Position, Vector3.new(10, 20.5, 30)))
        print("truss max again", t:Resize(Enum.NormalId.Top, 2), near(t.Size, Vector3.new(2, 512, 2)), near(t.Position, Vector3.new(10, 20.5, 30)))
        "#,
        near = near_name()
    );
    expect(
        &source,
        0,
        &[
            "grow true true true true",
            "legacy true true true true",
            "round trip front true true true",
            "round trip right true true true",
            "sub increment false true true",
            "nonfinite false false true",
            "min clamp true true true",
            "min again false true true",
            "max clamp true true true",
            "max again false true true",
            "truss grow true true true",
            "truss face false true true",
            "truss increment false true true",
            "truss max true true true",
            "truss max again false true true",
        ],
    );
}

#[test]
fn resize_blocks_on_overlap_and_handles_welds_and_validation() {
    let source = format!(
        r#"
        {near}
        local target = Instance.new("Part")
        target.Anchored = true
        target.Size = Vector3.new(4, 2, 2)
        target.CFrame = CFrame.new(100, 50, 0)
        target.Parent = workspace
        local blocker = Instance.new("Part")
        blocker.Anchored = true
        blocker.Size = Vector3.new(2, 2, 2)
        blocker.CFrame = CFrame.new(103, 50, 0)
        blocker.Parent = workspace
        print("blocked", target:Resize(Enum.NormalId.Right, 2), near(target.Size, Vector3.new(4, 2, 2)), near(target.Position, Vector3.new(100, 50, 0)))
        print("free side", target:Resize(Enum.NormalId.Left, 1), near(target.Size, Vector3.new(5, 2, 2)), near(target.Position, Vector3.new(99.5, 50, 0)))
        target.CanCollide = false
        print("noncollide self", target:Resize(Enum.NormalId.Right, 2), near(target.Size, Vector3.new(7, 2, 2)), near(target.Position, Vector3.new(100.5, 50, 0)))

        local soft = Instance.new("Part")
        soft.Anchored = true
        soft.Size = Vector3.new(4, 2, 2)
        soft.CFrame = CFrame.new(200, 50, 0)
        soft.Parent = workspace
        local soft_blocker = Instance.new("Part")
        soft_blocker.Anchored = true
        soft_blocker.Size = Vector3.new(2, 2, 2)
        soft_blocker.CFrame = CFrame.new(203, 50, 0)
        soft_blocker.CanCollide = false
        soft_blocker.Parent = workspace
        print("soft blocker", soft:Resize(Enum.NormalId.Right, 2), near(soft.Size, Vector3.new(6, 2, 2)))

        local ghost = Instance.new("Part")
        ghost.Anchored = true
        ghost.Size = Vector3.new(4, 2, 2)
        ghost.CFrame = CFrame.new(300, 50, 0)
        ghost.Parent = workspace
        local ghost_blocker = Instance.new("Part")
        ghost_blocker.Anchored = true
        ghost_blocker.Size = Vector3.new(2, 2, 2)
        ghost_blocker.CFrame = CFrame.new(303, 50, 0)
        ghost_blocker.Parent = workspace
        print("before destroy", ghost:Resize(Enum.NormalId.Right, 2), near(ghost.Size, Vector3.new(4, 2, 2)))
        ghost_blocker:Destroy()
        print("after destroy", ghost:Resize(Enum.NormalId.Right, 2), near(ghost.Size, Vector3.new(6, 2, 2)))

        local base = Instance.new("Part")
        base.Anchored = true
        base.Size = Vector3.new(4, 2, 2)
        base.CFrame = CFrame.new(400, 20, -10)
        base.Parent = workspace
        local beam = Instance.new("Part")
        beam.Anchored = false
        beam.Size = Vector3.new(2, 2, 2)
        beam.CFrame = CFrame.new(400, 22, -10)
        beam.Parent = workspace
        local weld = Instance.new("WeldConstraint")
        weld.Part0 = base
        weld.Part1 = beam
        weld.Parent = base
        print("welded", beam:Resize(Enum.NormalId.Top, 2), near(beam.Size, Vector3.new(2, 4, 2)), near(beam.Position, Vector3.new(400, 23, -10)), near(base.Position, Vector3.new(400, 20, -10)))
        task.wait()
        print("weld holds", near(beam.Size, Vector3.new(2, 4, 2)), near(beam.Position, Vector3.new(400, 23, -10)), near(base.Position, Vector3.new(400, 20, -10)))

        local v = Instance.new("Part")
        v.Anchored = true
        v.Size = Vector3.new(4, 2, 2)
        v.CFrame = CFrame.new(10, 20, 30)
        v.Parent = workspace
        local function failed(f, piece)
            local ok, e = pcall(f)
            return not ok and string.find(tostring(e), piece, 1, true) ~= nil
        end
        print("missing args", failed(function() return v:Resize() end, "Argument 1 missing or nil"), failed(function() return v:Resize(Enum.NormalId.Right) end, "Argument 2 missing or nil"))
        print("bad enum", failed(function() return v:Resize(Enum.Material.Plastic, 1) end, "Unable to cast Material to NormalId"))
        print("bad delta", failed(function() return v:Resize(Enum.NormalId.Right, "wide") end, "number expected"))
        print("legacy invalid", failed(function() return v:resize() end, "Argument 1 missing or nil"), failed(function() return v:resize(Enum.NormalId.Right, "wide") end, "number expected"))
        print("unchanged", near(v.Position, Vector3.new(10, 20, 30)), near(v.Size, Vector3.new(4, 2, 2)))
        "#,
        near = near_name()
    );
    expect(
        &source,
        2,
        &[
            "blocked false true true",
            "free side true true true",
            "noncollide self true true true",
            "soft blocker true true",
            "before destroy false true",
            "after destroy true true",
            "welded true true true true",
            "weld holds true true true",
            "missing args true true",
            "bad enum true",
            "bad delta true",
            "legacy invalid true true",
            "unchanged true true",
        ],
    );
}

#[test]
fn torque_conversions_match_inertia_and_inverse() {
    let source = format!(
        r#"
        {near}
        local anchored = Instance.new("Part")
        anchored.Anchored = true
        anchored.Size = Vector3.new(2, 4, 6)
        anchored.Parent = workspace
        local impossible = anchored:AngularAccelerationToTorque(Vector3.new(0, 1, 0))
        print("anchored", impossible.X == math.huge and impossible.Y == math.huge and impossible.Z == math.huge, near(anchored:TorqueToAngularAcceleration(Vector3.new(0, 1, 0)), Vector3.zero))

        local loose = Instance.new("Part")
        loose.Anchored = true
        loose.Size = Vector3.new(2, 4, 6)
        local outside = loose:AngularAccelerationToTorque(Vector3.new(1, 0, 0))
        print("outside", outside.X == math.huge and outside.Y == math.huge and outside.Z == math.huge, near(loose:TorqueToAngularAcceleration(Vector3.new(1, 0, 0)), Vector3.zero))

        local p = Instance.new("Part")
        p.Anchored = false
        p.Size = Vector3.new(2, 4, 6)
        p.CFrame = CFrame.new(100, 50, -20)
        p.Material = Enum.Material.Plastic
        p.Parent = workspace
        local torque = p:AngularAccelerationToTorque(Vector3.new(1, 2, 3))
        print("inertia", near(torque, Vector3.new(145.6, 224, 168), 1e-2))
        print("nil velocity", near(p:AngularAccelerationToTorque(Vector3.new(1, 2, 3), nil), torque))
        p.Size = Vector3.new(4, 4, 6)
        print("resized inertia", near(p:AngularAccelerationToTorque(Vector3.new(1, 0, 0)), Vector3.new(291.2, 0, 0), 1e-2))

        local r = Instance.new("Part")
        r.Anchored = false
        r.Size = Vector3.new(2, 4, 6)
        r.CFrame = CFrame.new(-40, 25, 80) * CFrame.Angles(0.3, 1.1, -0.7)
        r.Parent = workspace
        local alpha = Vector3.new(0.7, -1.2, 0.4)
        local omega = Vector3.new(0.5, 0.25, -0.15)
        local turned = r:AngularAccelerationToTorque(alpha, omega)
        print("gyro round trip", near(r:TorqueToAngularAcceleration(turned, omega), alpha, 2e-3), not near(turned, r:AngularAccelerationToTorque(alpha), 1e-3))
        local applied = r:TorqueToAngularAcceleration(Vector3.new(10, -5, 3), omega)
        print("torque round trip", near(r:AngularAccelerationToTorque(applied, omega), Vector3.new(10, -5, 3), 2e-3))

        local w0 = Instance.new("Part")
        w0.Anchored = false
        w0.Size = Vector3.new(4, 1, 1)
        w0.CFrame = CFrame.new(10, 20, 30)
        w0.Parent = workspace
        local w1 = Instance.new("Part")
        w1.Anchored = false
        w1.Size = Vector3.new(1, 4, 2)
        w1.Material = Enum.Material.Wood
        w1.CFrame = CFrame.new(12, 21, 30) * CFrame.Angles(0, 0, 0.4)
        w1.Parent = workspace
        local weld = Instance.new("WeldConstraint")
        weld.Part0 = w0
        weld.Part1 = w1
        weld.Parent = w0
        local welded = w0:AngularAccelerationToTorque(alpha, omega)
        print("welded", near(welded, w1:AngularAccelerationToTorque(alpha, omega), 1e-2), near(w0:TorqueToAngularAcceleration(welded, omega), alpha, 2e-3))

        local function failed(f, piece)
            local ok, e = pcall(f)
            return not ok and string.find(tostring(e), piece, 1, true) ~= nil
        end
        print("errors", failed(function() return p:AngularAccelerationToTorque() end, "Argument 1 missing or nil"), failed(function() return p:AngularAccelerationToTorque(Vector3.zero, "fast") end, "Vector3 expected"), failed(function() return p:TorqueToAngularAcceleration() end, "Argument 1 missing or nil"), failed(function() return p:TorqueToAngularAcceleration("none") end, "Vector3 expected"))
        "#,
        near = near_name()
    );
    expect(
        &source,
        0,
        &[
            "anchored true true",
            "outside true true",
            "inertia true",
            "nil velocity true",
            "resized inertia true",
            "gyro round trip true true",
            "torque round trip true",
            "welded true true",
            "errors true true true true",
        ],
    );
}

#[test]
fn destroyed_base_part_leaves_world_clean() {
    let source = format!(
        r#"
        {near}
        local p = Instance.new("Part")
        p.Anchored = false
        p.Size = Vector3.new(3, 3, 3)
        p.CFrame = CFrame.new(70, 80, 90)
        p.Parent = workspace
        local surface = p:GetClosestPointOnSurface(Vector3.new(75, 80, 90))
        print("surface", near(surface, Vector3.new(71.5, 80, 90)))
        p:Destroy()
        print("raycast", workspace:Raycast(Vector3.new(70, 80, 90), Vector3.new(0, 1, 0)))
        local impossible = p:AngularAccelerationToTorque(Vector3.new(1, 0, 0))
        print("torque", impossible.X == math.huge and impossible.Y == math.huge and impossible.Z == math.huge, near(p:TorqueToAngularAcceleration(Vector3.new(1, 0, 0)), Vector3.zero))
        local ok, e = pcall(function()
            return p:GetClosestPointOnSurface()
        end)
        print("missing", not ok, string.find(tostring(e), "Argument 1 missing or nil", 1, true) ~= nil)
        "#,
        near = near_name()
    );
    expect(
        &source,
        0,
        &[
            "surface true",
            "raycast nil",
            "torque true true",
            "missing true true",
        ],
    );
}
