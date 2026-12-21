use crate::runtime::scheduler::Clock;
use crate::tests::*;
use glam::Vec3;
use rook_content::decode::mesh::Mesh;
use rook_content::decode::mesh::union::physics;
use rook_dom::Dom;
use rook_types::{CFrame, Hull, SavedCollision, Value, Vector3};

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

        local before_bad = mp:GetClosestPointOnSurface(Vector3.new(99.5, 50, -20))
        local ok, err = pcall(function()
            mp:GetClosestPointOnSurface("not a vector")
        end)
        print("bad string", not ok, tostring(err))
        local table_ok, table_err = pcall(function()
            mp:GetClosestPointOnSurface({{}})
        end)
        print("bad table", not table_ok, tostring(table_err))
        print("valid after bad args", mp:GetClosestPointOnSurface(Vector3.new(99.5, 50, -20)) == before_bad)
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
            "bad string true Unable to cast string to Vector3",
            "bad table true Unable to cast Array to Vector3",
            "valid after bad args true",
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
        print("sub increment", p:Resize(Enum.NormalId.Top, 0.4), near(p.Size, Vector3.new(4, 2, 2)), near(p.Position, Vector3.new(100, 50, -20)))
        print("nonfinite", p:Resize(Enum.NormalId.Top, 0 / 0), p:Resize(Enum.NormalId.Top, math.huge), near(p.Size, Vector3.new(4, 2, 2)))

        local q = Instance.new("Part")
        q.Anchored = true
        q.Size = Vector3.new(4, 2, 2)
        q.CFrame = CFrame.new(20, 30, 40)
        q.Parent = workspace
        print("min clamp", q:Resize(Enum.NormalId.Top, -10), near(q.Size, Vector3.new(4, 0.001, 2)), near(q.Position, Vector3.new(20, 25, 40)))
        print("min again", q:Resize(Enum.NormalId.Top, -1), near(q.Size, Vector3.new(4, 0.001, 2)), near(q.Position, Vector3.new(20, 24.5, 40)))

        local m = Instance.new("Part")
        m.Anchored = true
        m.Size = Vector3.new(2047, 2, 2)
        m.CFrame = CFrame.new(0, 10, 0)
        m.Parent = workspace
        print("max clamp", m:Resize(Enum.NormalId.Right, 10), near(m.Size, Vector3.new(2048, 2, 2)), near(m.Position, Vector3.new(5, 10, 0)))
        print("max again", m:Resize(Enum.NormalId.Right, 1), near(m.Size, Vector3.new(2048, 2, 2)), near(m.Position, Vector3.new(5.5, 10, 0)))

        local t = Instance.new("TrussPart")
        t.Anchored = true
        t.Size = Vector3.new(2, 4, 2)
        t.CFrame = CFrame.new(10, 20, 30)
        t.Parent = workspace
        print("truss grow", t:Resize(Enum.NormalId.Top, 2), near(t.Size, Vector3.new(2, 6, 2)), near(t.Position, Vector3.new(10, 21, 30)))
        print("truss face", t:Resize(Enum.NormalId.Right, 2), near(t.Size, Vector3.new(2, 6, 2)), near(t.Position, Vector3.new(11, 21, 30)))
        print("truss increment", t:Resize(Enum.NormalId.Top, 1), near(t.Size, Vector3.new(2, 7, 2)), near(t.Position, Vector3.new(11, 21.5, 30)))
        t.Size = Vector3.new(2, 511, 2)
        t.CFrame = CFrame.new(10, 20, 30)
        print("truss max", t:Resize(Enum.NormalId.Top, 5), near(t.Size, Vector3.new(2, 512, 2)), near(t.Position, Vector3.new(10, 22.5, 30)))
        print("truss max again", t:Resize(Enum.NormalId.Top, 2), near(t.Size, Vector3.new(2, 512, 2)), near(t.Position, Vector3.new(10, 23.5, 30)))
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
            "min again true true true",
            "max clamp true true true",
            "max again true true true",
            "truss grow true true true",
            "truss face true true true",
            "truss increment true true true",
            "truss max true true true",
            "truss max again true true true",
        ],
    );
}

#[test]
fn resize_rounds_fractional_deltas_away_from_zero() {
    let source = format!(
        r#"
        {near}
        local function fresh(kind, size)
            local p = Instance.new(kind)
            p.Anchored = true
            p.Size = size or Vector3.new(4, 2, 2)
            p.CFrame = CFrame.new(10, 20, 30)
            p.Parent = workspace
            return p
        end
        local function run(label, kind, side, d, size, pos, from)
            local p = fresh(kind, from)
            local ok = p:Resize(Enum.NormalId[side], d)
            print(label, ok, near(p.Size, size), near(p.Position, pos))
            p:Destroy()
        end
        run("part half", "Part", "Right", 0.5, Vector3.new(5, 2, 2), Vector3.new(10.5, 20, 30))
        run("part negative half", "Part", "Right", -0.5, Vector3.new(3, 2, 2), Vector3.new(9.5, 20, 30))
        run("part over half", "Part", "Right", 0.99, Vector3.new(5, 2, 2), Vector3.new(10.5, 20, 30))
        run("part negative over half", "Part", "Right", -0.99, Vector3.new(3, 2, 2), Vector3.new(9.5, 20, 30))
        run("part under half", "Part", "Right", 0.49, Vector3.new(4, 2, 2), Vector3.new(10, 20, 30))
        run("part negative under half", "Part", "Right", -0.49, Vector3.new(4, 2, 2), Vector3.new(10, 20, 30))
        run("part one and a half", "Part", "Right", 1.5, Vector3.new(6, 2, 2), Vector3.new(11, 20, 30))
        run("part negative one and a half", "Part", "Right", -1.5, Vector3.new(2, 2, 2), Vector3.new(9, 20, 30))
        run("part two and a half", "Part", "Right", 2.5, Vector3.new(7, 2, 2), Vector3.new(11.5, 20, 30))
        run("part negative two and a half", "Part", "Right", -2.5, Vector3.new(1, 2, 2), Vector3.new(8.5, 20, 30))
        run("part min half", "Part", "Right", -0.5, Vector3.new(0.001, 2, 2), Vector3.new(9.5, 20, 30), Vector3.new(0.5, 2, 2))
        run("wedge half", "WedgePart", "Right", 0.5, Vector3.new(5, 2, 2), Vector3.new(10.5, 20, 30))
        run("truss half", "TrussPart", "Right", 0.5, Vector3.new(5, 2, 2), Vector3.new(10.5, 20, 30))
        run("truss negative half", "TrussPart", "Right", -0.5, Vector3.new(3, 2, 2), Vector3.new(9.5, 20, 30))
        run("truss one and a half", "TrussPart", "Right", 1.5, Vector3.new(6, 2, 2), Vector3.new(11, 20, 30))
        run("truss under half", "TrussPart", "Right", 0.49, Vector3.new(4, 2, 2), Vector3.new(10, 20, 30))
        local lp = fresh("Part")
        print("legacy half", lp:resize(Enum.NormalId.Right, 0.5), near(lp.Size, Vector3.new(5, 2, 2)), near(lp.Position, Vector3.new(10.5, 20, 30)))
        lp:Destroy()
        local tp = fresh("TrussPart", Vector3.new(511.5, 2, 2))
        print("truss max half", tp:Resize(Enum.NormalId.Right, 0.5), near(tp.Size, Vector3.new(512, 2, 2)), near(tp.Position, Vector3.new(10.5, 20, 30)))
        tp:Destroy()
        "#,
        near = near_name()
    );
    expect(
        &source,
        0,
        &[
            "part half true true true",
            "part negative half true true true",
            "part over half true true true",
            "part negative over half true true true",
            "part under half false true true",
            "part negative under half false true true",
            "part one and a half true true true",
            "part negative one and a half true true true",
            "part two and a half true true true",
            "part negative two and a half true true true",
            "part min half true true true",
            "wedge half true true true",
            "truss half true true true",
            "truss negative half true true true",
            "truss one and a half true true true",
            "truss under half false true true",
            "legacy half true true true",
            "truss max half true true true",
        ],
    );
}

#[test]
fn truss_resize_moves_every_face_and_reorients_along_its_longest_axis() {
    let source = format!(
        r#"
        {near}
        local function fresh()
            local t = Instance.new("TrussPart")
            t.Anchored = true
            t.Size = Vector3.new(2, 4, 2)
            t.CFrame = CFrame.new(10, 20, 30)
            t.Parent = workspace
            return t
        end
        local t = fresh()
        print("short face", t:Resize(Enum.NormalId.Right, 2), near(t.Size, Vector3.new(4, 2, 2)), near(t.Position, Vector3.new(11, 20, 30)))
        t:Destroy()
        t = fresh()
        print("front keeps the long axis on a tie", t:Resize(Enum.NormalId.Front, 2), near(t.Size, Vector3.new(2, 4, 2)), near(t.Position, Vector3.new(10, 20, 29)))
        t:Destroy()
        t = fresh()
        print("short increment", t:Resize(Enum.NormalId.Right, 1), near(t.Size, Vector3.new(2, 4, 2)), near(t.Position, Vector3.new(10.5, 20, 30)))
        t:Destroy()
        t = fresh()
        print("span grow", t:Resize(Enum.NormalId.Top, 1), near(t.Size, Vector3.new(2, 5, 2)), near(t.Position, Vector3.new(10, 20.5, 30)))
        t:Destroy()
        t = fresh()
        print("span shrink", t:Resize(Enum.NormalId.Bottom, -5), near(t.Size, Vector3.new(2, 0.001, 2)), near(t.Position, Vector3.new(10, 22.5, 30)))
        t:Destroy()
        t = fresh()
        print("front reorients", t:Resize(Enum.NormalId.Front, 3), near(t.Size, Vector3.new(2, 2, 5)), near(t.Position, Vector3.new(10, 20, 28.5)))
        "#,
        near = near_name()
    );
    expect(
        &source,
        0,
        &[
            "short face true true true",
            "front keeps the long axis on a tie true true true",
            "short increment true true true",
            "span grow true true true",
            "span shrink true true true",
            "front reorients true true true",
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
        print("bad delta", failed(function() return v:Resize(Enum.NormalId.Right, "wide") end, "Unable to cast string to int"))
        print("legacy invalid", failed(function() return v:resize() end, "Argument 1 missing or nil"), failed(function() return v:resize(Enum.NormalId.Right, "wide") end, "Unable to cast string to int"))
        print("unchanged", near(v.Position, Vector3.new(10, 20, 30)), near(v.Size, Vector3.new(4, 2, 2)))
        local bad_ok, bad_err = pcall(function() return v:Resize(Enum.NormalId.Right, "wide") end)
        print("exact delta error", not bad_ok, tostring(bad_err))
        print("valid after bad delta", v:Resize(Enum.NormalId.Right, 1), near(v.Position, Vector3.new(10.5, 20, 30)), near(v.Size, Vector3.new(5, 2, 2)))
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
            "exact delta error true Unable to cast string to int",
            "valid after bad delta true true true",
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

        local function failed(f, message)
            local ok, e = pcall(f)
            return not ok and tostring(e) == message
        end
        print("errors", failed(function() return p:AngularAccelerationToTorque() end, "Argument 1 missing or nil"), failed(function() return p:AngularAccelerationToTorque("none") end, "Unable to cast string to Vector3"), failed(function() return p:AngularAccelerationToTorque(Vector3.zero, "fast") end, "Unable to cast string to Vector3"), failed(function() return p:AngularAccelerationToTorque(Vector3.zero, {{}}) end, "Unable to cast Array to Vector3"), failed(function() return p:TorqueToAngularAcceleration() end, "Argument 1 missing or nil"), failed(function() return p:TorqueToAngularAcceleration("none") end, "Unable to cast string to Vector3"), failed(function() return p:TorqueToAngularAcceleration(Vector3.zero, {{}}) end, "Unable to cast Array to Vector3"))
        print("valid after bad", near(p:TorqueToAngularAcceleration(Vector3.new(291.2, 0, 0)), Vector3.new(1, 0, 0), 1e-3))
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
            "errors true true true true true true true",
            "valid after bad true",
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

fn advance_collision_physics(rt: &Runtime, frames: u32) {
    for _ in 0..frames {
        {
            let mut w = rt.world_mut();
            let w = &mut *w;
            w.physics.sync(&mut w.dom);
            w.physics.step(1.0 / 60.0);
            w.physics.write_back(&mut w.dom);
        }
        step(rt);
    }
}

#[test]
fn collision_summaries_validate_arguments_and_follow_connection_lifecycle() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local function failed(f, expected)
            local ok, e = pcall(f)
            return not ok and tostring(e) == expected
        end
        local outside = Instance.new("Part")
        outside.Parent = game:GetService("ReplicatedStorage")
        print("outside", failed(function()
            return outside:BindToCollisionSummaries(function() end)
        end, "BasePart:BindToCollisionSummaries() - part must be in Workspace"))
        local loose = Instance.new("Part")
        print("loose", failed(function()
            return loose:BindToCollisionSummaries(function() end)
        end, "BasePart:BindToCollisionSummaries() - part must be in Workspace"))
        loose.Parent = workspace
        local looseConnection = loose:BindToCollisionSummaries(function() end)
        print("loose in workspace", typeof(looseConnection) == "RBXScriptConnection", looseConnection.Connected)
        looseConnection:Disconnect()
        local p = Instance.new("Part")
        p.Parent = workspace
        print("missing", failed(function()
            return p:BindToCollisionSummaries()
        end, "Argument 1 missing or nil"))
        print("nil", failed(function()
            return p:BindToCollisionSummaries(nil)
        end, "Argument 1 missing or nil"))
        print("string", failed(function()
            return p:BindToCollisionSummaries("x")
        end, "Unable to cast string to Function"))
        print("number", failed(function()
            return p:BindToCollisionSummaries(5)
        end, "Unable to cast double to Function"))
        print("table", failed(function()
            return p:BindToCollisionSummaries({})
        end, "Unable to cast Array to Function"))
        local a = p:BindToCollisionSummaries(function() end)
        local b = p:BindToCollisionSummaries(function() end)
        print("connections", typeof(a) == "RBXScriptConnection", typeof(b) == "RBXScriptConnection", a.Connected, b.Connected, a ~= b)
        a:Disconnect()
        print("disconnect one", a.Connected, b.Connected)
        a:Disconnect()
        print("disconnect twice", a.Connected, b.Connected)
        p:Destroy()
        print("destroy", a.Connected, b.Connected)
        "#,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        [
            "outside true",
            "loose true",
            "loose in workspace true true",
            "missing true",
            "nil true",
            "string true",
            "number true",
            "table true",
            "connections true true true true true",
            "disconnect one false true",
            "disconnect twice false true",
            "destroy false false",
        ]
    );
}

#[test]
fn collision_summaries_report_contacts_separation_and_fields() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local function near(a, b, eps)
            return (a - b).Magnitude <= (eps or 1e-3)
        end
        local floor = Instance.new("Part")
        floor.Name = "Floor"
        floor.Anchored = true
        floor.Size = Vector3.new(20, 2, 20)
        floor.CFrame = CFrame.new(100, 50, -20) * CFrame.Angles(0, 0.4, 0)
        floor.Parent = workspace
        local block = Instance.new("Part")
        block.Name = "Block"
        block.Anchored = false
        block.Size = Vector3.new(2, 2, 2)
        block.Position = Vector3.new(100, 54, -20)
        block.Parent = workspace
        local weldedBase = Instance.new("Part")
        weldedBase.Name = "WeldBase"
        weldedBase.Anchored = false
        weldedBase.Size = Vector3.new(2, 2, 2)
        weldedBase.Position = Vector3.new(104, 54, -20)
        weldedBase.Parent = workspace
        local weldedArm = Instance.new("Part")
        weldedArm.Name = "WeldArm"
        weldedArm.Anchored = false
        weldedArm.Size = Vector3.new(2, 2, 2)
        weldedArm.Position = Vector3.new(106, 54, -20)
        weldedArm.Parent = workspace
        local weld = Instance.new("WeldConstraint")
        weld.Part0 = weldedBase
        weld.Part1 = weldedArm
        weld.Parent = weldedBase
        for _, piece in ipairs({ floor, block, weldedBase, weldedArm }) do
            piece.CustomPhysicalProperties = PhysicalProperties.new(0.7, 0.3, 0, 1, 1)
        end
        local farFloor = Instance.new("Part")
        farFloor.Anchored = true
        farFloor.Size = Vector3.new(4, 1, 4)
        farFloor.Position = Vector3.new(-120, 20, 80)
        farFloor.Parent = workspace
        local farPart = Instance.new("Part")
        farPart.Anchored = true
        farPart.Size = Vector3.new(2, 2, 2)
        farPart.Position = Vector3.new(-100, 20, 80)
        farPart.Parent = workspace
        local ghostFloor = Instance.new("Part")
        ghostFloor.Anchored = true
        ghostFloor.Size = Vector3.new(6, 1, 6)
        ghostFloor.Position = Vector3.new(-100, 50, 80)
        ghostFloor.Parent = workspace
        local ghost = Instance.new("Part")
        ghost.Anchored = false
        ghost.Size = Vector3.new(2, 2, 2)
        ghost.Position = Vector3.new(-100, 54, 80)
        ghost.CanCollide = false
        ghost.Parent = workspace
        local seen = {}
        for _, label in ipairs({ "floor", "block", "welded", "farFloor", "farPart", "ghostFloor", "ghost" }) do
            seen[label] = { calls = 0, summaries = 0 }
        end
        local function collect(label)
            return function(summaries)
                local s = seen[label]
                s.calls += 1
                s.summaries += #summaries
                if s.first == nil and #summaries > 0 then
                    s.first = summaries[1]
                end
                if #summaries > 0 then
                    s.last = summaries[#summaries]
                end
            end
        end
        local connections = {}
        connections.floor = floor:BindToCollisionSummaries(collect("floor"))
        connections.block = block:BindToCollisionSummaries(collect("block"))
        connections.welded = weldedArm:BindToCollisionSummaries(collect("welded"))
        connections.farFloor = farFloor:BindToCollisionSummaries(collect("farFloor"))
        connections.farPart = farPart:BindToCollisionSummaries(collect("farPart"))
        connections.ghostFloor = ghostFloor:BindToCollisionSummaries(collect("ghostFloor"))
        connections.ghost = ghost:BindToCollisionSummaries(collect("ghost"))
        for _ = 1, 15 do
            task.wait()
        end
        local f = seen.floor.first
        local b = seen.block.first
        local w = seen.welded.first
        print("called", seen.floor.calls > 0, seen.floor.calls <= 15, seen.block.calls > 0, seen.welded.calls > 0)
        print("separated", seen.farFloor.calls == 0, seen.farPart.calls == 0)
        print("noncollide", seen.ghostFloor.calls == 0, seen.ghost.calls == 0)
        print("floor fields", f ~= nil and f.Part0 == floor and f.Part1 == block, near(f.Normal, Vector3.new(0, 1, 0)), math.abs(f.Normal.Magnitude - 1) < 1e-3, f.Area > 0.5, math.abs(f.Point.X - 100) <= 0.5, math.abs(f.Point.Y - 51) <= 0.5, math.abs(f.Point.Z + 20) <= 0.5)
        print("block fields", b ~= nil and b.Part0 == block and b.Part1 == floor, near(b.Normal, Vector3.new(0, -1, 0)), near(b.Point, f.Point, 0.05), math.abs(b.Area - f.Area) <= 0.05, near(b.RelativeVelocity + f.RelativeVelocity, Vector3.zero, 0.05))
        print("closing", f.RelativeVelocity:Dot(f.Normal) < -0.5, b.RelativeVelocity:Dot(b.Normal) < -0.5)
        print("time", f.Time > 0, seen.block.last.Time > f.Time)
        print("welded fields", w ~= nil and w.Part0 == weldedArm and w.Part1 == floor, near(w.Normal, Vector3.new(0, -1, 0)))
        local mutablePoint = pcall(function()
            f.Point = Vector3.zero
        end)
        local mutableArea = pcall(function()
            f.Area = 0
        end)
        print("mutable", mutablePoint, mutableArea, f.Point == Vector3.zero and f.Area == 0)
        local blockCalls = seen.block.calls
        local blockSummaries = seen.block.summaries
        block.CFrame = CFrame.new(-100, 80, 80)
        for _ = 1, 4 do
            task.wait()
        end
        print("separation", seen.block.calls == blockCalls, seen.block.summaries == blockSummaries)
        block.CFrame = CFrame.new(100, 54, -20)
        for _ = 1, 15 do
            task.wait()
        end
        print("returned", seen.block.calls > blockCalls)
        local beforeDisconnect = seen.block.summaries
        connections.block:Disconnect()
        for _ = 1, 2 do
            task.wait()
        end
        print("disconnected", connections.block.Connected == false, seen.block.summaries == beforeDisconnect)
        local rebound = block:BindToCollisionSummaries(collect("block"))
        local beforeDestroy = seen.block.calls
        for _ = 1, 2 do
            task.wait()
        end
        print("rebound", seen.block.calls > beforeDestroy)
        block:Destroy()
        print("destroyed", rebound.Connected == false)
        local afterDestroy = seen.block.calls
        for _ = 1, 3 do
            task.wait()
        end
        print("quiet after destroy", seen.block.calls == afterDestroy)
        "#,
        None,
    )
    .unwrap();
    advance_collision_physics(&rt, 45);
    let out: Vec<String> = rt
        .take_log()
        .into_iter()
        .map(|e| match e.kind {
            MessageType::Error => format!("ERR {}", e.message),
            MessageType::Warning => format!("WARN {}", e.message),
            _ => e.message,
        })
        .collect();
    assert_eq!(
        out,
        [
            "called true true true true",
            "separated true true",
            "noncollide true true",
            "floor fields true true true true true true true",
            "block fields true true true true true",
            "closing true true",
            "time true true",
            "welded fields true true",
            "mutable true true true",
            "separation true true",
            "returned true",
            "disconnected true true",
            "rebound true",
            "destroyed true",
            "quiet after destroy true",
        ],
        "\nout: {out:?}"
    );
}

fn mesh_volume(mesh: &Mesh) -> f64 {
    let mut volume = 0.0_f64;
    for tri in mesh.indices.as_chunks::<3>().0 {
        let p = |i: u32| mesh.positions[i as usize].map(f64::from);
        let (a, b, c) = (p(tri[0]), p(tri[1]), p(tri[2]));
        volume += a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0]);
    }
    volume.abs() / 6.0
}

#[test]
fn base_part_boolean_async_copies_properties_and_respects_fidelity() {
    expect(
        r#"
        local a, b = Instance.new("Part"), Instance.new("Part")
        a.Anchored = true
        a.Size, b.Size = Vector3.new(4, 4, 4), Vector3.new(4, 4, 4)
        a.Position = Vector3.new(100, 50, -30)
        b.Position = Vector3.new(100, 50, -30)
        a.Color = Color3.new(0.25, 0.5, 0.75)
        a.Material = Enum.Material.SmoothPlastic
        a.MaterialVariant = "TestVariant"
        a.Reflectance = 0.2
        a.Transparency = 0.1
        a.CanCollide = false
        a.Anchored = true
        a.CustomPhysicalProperties = PhysicalProperties.new(0.7, 0.3, 0.2, 1.5, 2)
        a.Parent = workspace
        b.Parent = workspace
        local before = a.Size
        local u = a:UnionAsync({b})
        print("union", typeof(u), u.ClassName, u.Name, u:IsA("UnionOperation"), u.Parent == nil)
        print("copied", u.Color == a.Color, u.Material == a.Material, u.MaterialVariant == a.MaterialVariant,
            math.abs(u.Reflectance - 0.2) < 1e-4, math.abs(u.Transparency - 0.1) < 1e-4,
            u.CanCollide == false, u.Anchored == true,
            u.CustomPhysicalProperties ~= nil and math.abs(u.CustomPhysicalProperties.Density - 0.7) < 1e-4,
            math.abs(u.CustomPhysicalProperties.FrictionWeight - 1.5) < 1e-4)
        print("defaults", u.CollisionFidelity == Enum.CollisionFidelity.Default,
            u.RenderFidelity == Enum.RenderFidelity.Automatic,
            u.FluidFidelity == Enum.FluidFidelity.Automatic)
        print("source", a.Size == before, a.Parent == workspace, b.Parent == workspace, a.Color == u.Color)
        local r = a:UnionAsync({b}, nil, Enum.RenderFidelity.Precise)
        print("render", r.RenderFidelity == Enum.RenderFidelity.Precise,
            r.CollisionFidelity == Enum.CollisionFidelity.Default, r.Name, r ~= u)
        local i = a:IntersectAsync({b}, Enum.CollisionFidelity.Default, Enum.RenderFidelity.Performance)
        print("intersect", i.ClassName, i.Name, i.RenderFidelity == Enum.RenderFidelity.Performance,
            i.CollisionFidelity == Enum.CollisionFidelity.Default)
        "#,
        0,
        &[
            "union Instance UnionOperation Union true true",
            "copied true true true true true true true true true",
            "defaults true true true",
            "source true true true true",
            "render true true Union true",
            "intersect IntersectOperation Intersection true true",
        ],
    );
}

#[test]
fn base_part_boolean_async_builds_real_geometry_and_raycasts() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local main = Instance.new("Part")
        main.Anchored = true
        main.Size = Vector3.new(4, 4, 4)
        main.CFrame = CFrame.new(100, 50, -30) * CFrame.Angles(0, math.pi / 2, 0)
        main.Parent = workspace
        local other = Instance.new("Part")
        other.Anchored = true
        other.Size = Vector3.new(4, 4, 4)
        other.CFrame = main.CFrame * CFrame.new(2, 2, 2)
        other.Parent = workspace
        local function cast(part, y, z)
            local params = RaycastParams.new()
            params.FilterType = Enum.RaycastFilterType.Include
            params.FilterDescendantsInstances = {part}
            return workspace:Raycast(
                main.CFrame:PointToWorldSpace(Vector3.new(-10, y, z)),
                main.CFrame:VectorToWorldSpace(Vector3.new(20, 0, 0)),
                params)
        end
        local function hit_at(part, x, y, z)
            local hit = cast(part, y, z)
            return hit ~= nil and hit.Instance == part and
                (main.CFrame:PointToObjectSpace(hit.Position) - Vector3.new(x, y, z)).Magnitude < 0.01
        end
        local function hit_vertical(part, y, x, z)
            local params = RaycastParams.new()
            params.FilterType = Enum.RaycastFilterType.Include
            params.FilterDescendantsInstances = {part}
            local hit = workspace:Raycast(
                main.CFrame:PointToWorldSpace(Vector3.new(x, 10, z)),
                main.CFrame:VectorToWorldSpace(Vector3.new(0, -20, 0)),
                params)
            return hit ~= nil and hit.Instance == part and
                (main.CFrame:PointToObjectSpace(hit.Position) - Vector3.new(x, y, z)).Magnitude < 0.01
        end
        local union = main:UnionAsync({other})
        print("union meta", typeof(union), union.ClassName, union.Name,
            union.Parent == nil, union.CFrame == main.CFrame, union.Size, union.MeshSize)
        union.Name = "UnionResult"
        union.Parent = workspace
        print("union rays", hit_at(union, -2, 1, 1), hit_at(union, 0, 3, 3),
            cast(union, 3, -1) == nil, cast(union, -1, 3) == nil)

        local hit = main:IntersectAsync({other})
        print("intersect meta", hit.ClassName, hit.Name, hit.Parent == nil,
            hit.CFrame == main.CFrame, hit.Size, hit.MeshSize,
            hit.CollisionFidelity == Enum.CollisionFidelity.Default)
        hit.Name = "IntersectResult"
        hit.Parent = workspace
        print("intersect rays", hit_at(hit, 0, 1, 1), cast(hit, 1, -1) == nil,
            cast(hit, -1, 1) == nil)

        local slab = Instance.new("Part")
        slab.Anchored = true
        slab.Size = Vector3.new(1, 6, 6)
        slab.CFrame = main.CFrame
        slab.Parent = workspace
        local cut = main:SubtractAsync({slab})
        print("subtract meta", cut.ClassName, cut.Name, cut.Parent == nil,
            cut.CFrame == main.CFrame, cut.Size, cut.MeshSize,
            cut.CollisionFidelity == Enum.CollisionFidelity.Default)
        cut.Name = "SubtractResult"
        cut.Parent = workspace
        print("subtract rays", hit_at(cut, -2, 0, 0), hit_vertical(cut, 2, -1, 0),
            hit_vertical(cut, 2, 1, 0), hit_vertical(cut, 2, 0, 0) == false)
        "#,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        [
            "union meta Instance UnionOperation Union true true 6, 6, 6 6, 6, 6",
            "union rays true true true true",
            "intersect meta IntersectOperation Intersection true true 2, 2, 2 2, 2, 2 true",
            "intersect rays true true true",
            "subtract meta UnionOperation Union true true 4, 4, 4 4, 4, 4 true",
            "subtract rays true true true true",
        ],
        "\nout: {out:?}"
    );
    let dom = &rt.world().dom;
    let workspace = dom.find_service("Workspace").unwrap();
    let union = dom
        .find_first_child(workspace, "UnionResult", false)
        .unwrap();
    let intersect = dom
        .find_first_child(workspace, "IntersectResult", false)
        .unwrap();
    let subtract = dom
        .find_first_child(workspace, "SubtractResult", false)
        .unwrap();
    let union_cframe = dom.cframe_property(union, "CFrame").unwrap();
    assert_eq!(dom.cframe_property(intersect, "CFrame"), Some(union_cframe));
    assert_eq!(dom.cframe_property(subtract, "CFrame"), Some(union_cframe));
    assert_eq!(dom.vector3_property(union, "Size"), Some(Vec3::splat(6.0)));
    assert_eq!(
        dom.vector3_property(intersect, "Size"),
        Some(Vec3::splat(2.0))
    );
    assert_eq!(
        dom.vector3_property(subtract, "Size"),
        Some(Vec3::splat(4.0))
    );
    for (id, expected_volume, expected_hulls) in [
        (union, 120.0, 2usize),
        (intersect, 8.0, 1),
        (subtract, 48.0, 2),
    ] {
        let blob = dom.binary_property(id, "MeshData").unwrap();
        let mesh = Mesh::decode(&blob).unwrap();
        assert!(
            (mesh_volume(&mesh) - expected_volume).abs() < 1e-2,
            "{expected_volume}"
        );
        let collision = dom.binary_property(id, "PhysicalConfigData").unwrap();
        assert_eq!(physics::fidelity(&collision), Ok(0));
        let SavedCollision::Hulls { hulls, mass } = physics::decode(&collision).unwrap() else {
            panic!("expected hulls");
        };
        assert_eq!(hulls.len(), expected_hulls);
        assert!(
            (f64::from(mass.volume) - expected_volume).abs() < 1e-2,
            "{mass:?}"
        );
    }
    let union_mesh = Mesh::decode(&dom.binary_property(union, "MeshData").unwrap()).unwrap();
    let (lo, hi) = union_mesh.bounds();
    assert!(
        (lo[0] + 2.0).abs() < 1e-3 && (hi[0] - 4.0).abs() < 1e-3,
        "{lo:?} {hi:?}"
    );
    assert!((lo[1] + 2.0).abs() < 1e-3 && (hi[1] - 4.0).abs() < 1e-3);
    assert!((lo[2] + 2.0).abs() < 1e-3 && (hi[2] - 4.0).abs() < 1e-3);
    let intersect_mesh =
        Mesh::decode(&dom.binary_property(intersect, "MeshData").unwrap()).unwrap();
    let (lo, hi) = intersect_mesh.bounds();
    for axis in 0..3 {
        assert!(
            lo[axis].abs() < 1e-3 && (hi[axis] - 2.0).abs() < 1e-3,
            "{axis}"
        );
    }
}

#[test]
fn base_part_boolean_async_rejects_bad_input_without_scene_changes() {
    let mut dom = Dom::new();
    let workspace = dom.get_service("Workspace").unwrap();
    let terrain = dom.create_by_name("Terrain").unwrap();
    dom.set_name(terrain, "Terrain".to_string()).unwrap();
    dom.set_parent(terrain, Some(workspace)).unwrap();
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let before_ids = rt.world().dom.ids().count();
    rt.run_source(
        "Workspace.Script",
        r#"
        local function part(name, size, pos)
            local p = Instance.new("Part")
            p.Name = name
            p.Anchored = true
            p.Size = size
            p.Position = pos
            p.Color = Color3.new(0.4, 0.5, 0.6)
            p.Parent = workspace
            return p
        end
        part("Main", Vector3.new(4, 4, 4), Vector3.new(0, 60, 0))
        part("Other", Vector3.new(4, 4, 4), Vector3.new(2, 60, 0))
        part("Far", Vector3.new(2, 2, 2), Vector3.new(40, 60, 0))
        part("Huge", Vector3.new(20, 20, 20), Vector3.new(0, 60, 0))
        local ball = part("Ball", Vector3.new(4, 4, 4), Vector3.new(0, 70, 10))
        ball.Shape = Enum.PartType.Ball
        local cylinder = part("Cylinder", Vector3.new(4, 4, 4), Vector3.new(0, 70, -10))
        cylinder.Shape = Enum.PartType.Cylinder
        local folder = Instance.new("Folder")
        folder.Name = "Folder"
        folder.Parent = workspace
        local mesh = Instance.new("MeshPart")
        mesh.Name = "Mesh"
        mesh.Parent = workspace
        local union = Instance.new("UnionOperation")
        union.Name = "Union"
        union.Parent = workspace
        local dead = Instance.new("Part")
        dead.Name = "Dead"
        dead.Parent = workspace
        dead:Destroy()
        local a = workspace:FindFirstChild("Main")
        local other = workspace:FindFirstChild("Other")
        local far = workspace:FindFirstChild("Far")
        local huge = workspace:FindFirstChild("Huge")
        local terrain = workspace:FindFirstChildOfClass("Terrain")
        local function err(f)
            local ok, message = pcall(f)
            print(ok, message)
        end
        err(function() return a:UnionAsync() end)
        err(function() return a:UnionAsync("x") end)
        err(function() return a:UnionAsync({}) end)
        err(function() return a:UnionAsync({folder}) end)
        err(function() return a:UnionAsync({mesh}) end)
        err(function() return a:UnionAsync({ball}) end)
        err(function() return a:UnionAsync({cylinder}) end)
        err(function() return a:UnionAsync({union}) end)
        err(function() return a:UnionAsync({dead}) end)
        err(function() return mesh:UnionAsync({a}) end)
        err(function() return terrain:UnionAsync({a}) end)
        err(function() return a:UnionAsync({other}, "x") end)
        err(function() return a:UnionAsync({other}, Enum.Material.Wood) end)
        err(function() return a:UnionAsync({other}, {SplitApart = false}) end)
        err(function() return a:UnionAsync({other}, Enum.CollisionFidelity.Box) end)
        err(function() return a:UnionAsync({other}, Enum.CollisionFidelity.Default, "x") end)
        err(function() return a:UnionAsync({other}, nil, Enum.Material.Wood) end)
        err(function() return a:IntersectAsync() end)
        err(function() return a:IntersectAsync({folder}) end)
        err(function() return a:IntersectAsync({far}) end)
        err(function() return a:SubtractAsync() end)
        err(function() return a:SubtractAsync({mesh}) end)
        err(function() return a:SubtractAsync({huge}) end)
        err(function() return a:SubtractAsync({other}, Enum.CollisionFidelity.Hull) end)
        "#,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        [
            "false Argument 1 missing or nil",
            "false invalid argument #1 to 'UnionAsync' (table expected, got string)",
            "false BasePart:UnionAsync requires at least one part to union",
            "false Parameter 1 must be BasePart in UnionAsync.",
            "false BasePart:UnionAsync does not support MeshPart geometry offline yet",
            "false BasePart:UnionAsync does not support curved Ball geometry offline yet",
            "false BasePart:UnionAsync does not support curved Cylinder geometry offline yet",
            "false BasePart:UnionAsync does not support UnionOperation geometry offline yet",
            "false Parameter 1 is not an available BasePart in UnionAsync.",
            "false BasePart:UnionAsync does not support MeshPart geometry offline yet",
            "false BasePart:UnionAsync does not support Terrain geometry offline yet",
            "false Unable to cast string to CollisionFidelity",
            "false Unable to cast Material to CollisionFidelity",
            "false Unable to cast Dictionary to CollisionFidelity",
            "false BasePart:UnionAsync supports only CollisionFidelity Default offline",
            "false Unable to cast string to RenderFidelity",
            "false Unable to cast Material to RenderFidelity",
            "false Argument 1 missing or nil",
            "false Parameter 1 must be BasePart in IntersectAsync.",
            "true nil",
            "false Argument 1 missing or nil",
            "false BasePart:SubtractAsync does not support MeshPart geometry offline yet",
            "true nil",
            "false BasePart:SubtractAsync supports only CollisionFidelity Default offline",
        ],
        "\nout: {out:?}"
    );
    let dom = &rt.world().dom;
    assert_eq!(dom.ids().count(), before_ids + 10);
    let mut after_children: Vec<String> = dom
        .children(workspace)
        .iter()
        .map(|&id| format!("{}:{}", dom.class_name(id), dom.name(id)))
        .collect();
    after_children.sort();
    assert_eq!(
        after_children,
        [
            "Folder:Folder",
            "MeshPart:Mesh",
            "Part:Ball",
            "Part:Cylinder",
            "Part:Far",
            "Part:Huge",
            "Part:Main",
            "Part:Other",
            "Terrain:Terrain",
            "UnionOperation:Union",
        ]
    );
    let main = dom.find_first_child(workspace, "Main", false).unwrap();
    assert_eq!(dom.vector3_property(main, "Size"), Some(Vec3::splat(4.0)));
    assert_eq!(
        dom.cframe_property(main, "CFrame"),
        Some(CFrame::from_position(Vec3::new(0.0, 60.0, 0.0)))
    );
    assert_eq!(
        dom.color3_property(main, "Color"),
        Some(rook_types::Color3::new(0.4, 0.5, 0.6))
    );
    assert_eq!(dom.parent(main), Some(workspace));
}

#[test]
fn base_part_boolean_async_supports_wedge_and_corner_shapes() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local block = Instance.new("Part")
        block.Anchored = true
        block.Size = Vector3.new(2, 2, 2)
        block.CFrame = CFrame.new(-110, 20, 45)
        block.Parent = workspace
        local wedge = Instance.new("WedgePart")
        wedge.Anchored = true
        wedge.Size = Vector3.new(2, 2, 2)
        wedge.CFrame = block.CFrame
        wedge.Parent = workspace
        local corner = Instance.new("CornerWedgePart")
        corner.Anchored = true
        corner.Size = Vector3.new(2, 2, 2)
        corner.CFrame = block.CFrame
        corner.Parent = workspace
        local shaped = Instance.new("Part")
        shaped.Anchored = true
        shaped.Size = Vector3.new(2, 2, 2)
        shaped.Shape = Enum.PartType.Wedge
        shaped.CFrame = block.CFrame
        shaped.Parent = workspace
        local wi = wedge:IntersectAsync({block})
        print("wedge", wi.ClassName, wi.Name, wi.Size)
        wi.Name = "WedgeHit"
        wi.Parent = workspace
        local ws = block:SubtractAsync({wedge}, Enum.CollisionFidelity.Default, Enum.RenderFidelity.Precise)
        print("subtract", ws.ClassName, ws.Name, ws.RenderFidelity == Enum.RenderFidelity.Precise)
        ws.Name = "BlockCut"
        ws.Parent = workspace
        local ci = corner:IntersectAsync({block})
        print("corner", ci.ClassName, ci.Name, ci.Size)
        ci.Name = "CornerHit"
        ci.Parent = workspace
        local si = shaped:IntersectAsync({block}, nil, Enum.RenderFidelity.Performance)
        print("shaped", si.ClassName, si.Name, si.RenderFidelity == Enum.RenderFidelity.Performance)
        si.Name = "ShapedHit"
        si.Parent = workspace
        "#,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        [
            "wedge IntersectOperation Intersection 2, 2, 2",
            "subtract UnionOperation Union true",
            "corner IntersectOperation Intersection 2, 2, 2",
            "shaped IntersectOperation Intersection true",
        ],
        "\nout: {out:?}"
    );
    let dom = &rt.world().dom;
    let workspace = dom.find_service("Workspace").unwrap();
    for (name, expected) in [
        ("WedgeHit", 4.0),
        ("BlockCut", 4.0),
        ("CornerHit", 8.0 / 3.0),
        ("ShapedHit", 4.0),
    ] {
        let id = dom.find_first_child(workspace, name, false).unwrap();
        let mesh = Mesh::decode(&dom.binary_property(id, "MeshData").unwrap()).unwrap();
        assert!(
            (mesh_volume(&mesh) - expected).abs() < 1e-2,
            "{name} {}",
            mesh_volume(&mesh)
        );
        let collision = dom.binary_property(id, "PhysicalConfigData").unwrap();
        assert_eq!(physics::fidelity(&collision), Ok(0));
        let SavedCollision::Hulls { mass, .. } = physics::decode(&collision).unwrap() else {
            panic!("expected hulls");
        };
        assert!(
            (f64::from(mass.volume) - expected).abs() < 1e-2,
            "{name} {mass:?}"
        );
    }
}

#[test]
fn base_part_boolean_async_requires_datamodel_link_and_nils_empty_results() {
    let mut dom = Dom::new();
    dom.get_service("ReplicatedStorage").unwrap();
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let before_ids = rt.world().dom.ids().count();
    rt.run_source(
        "Workspace.Script",
        r#"
        local function pair()
            local x, y = Instance.new("Part"), Instance.new("Part")
            x.Size, y.Size = Vector3.new(4, 4, 4), Vector3.new(4, 4, 4)
            x.Anchored, y.Anchored = true, true
            y.Position = Vector3.new(2, 0, 0)
            return x, y
        end
        local function call(label, x, m, y)
            local ok, result = pcall(function() return x[m](x, {y}) end)
            if not ok then
                print(label, m, "error", result)
                return
            end
            if result == nil then
                print(label, m, "nil")
                return
            end
            print(label, m, result.ClassName, result.Name, result.Parent == nil)
            result:Destroy()
        end
        local a, b = pair()
        for _, m in {"UnionAsync", "IntersectAsync", "SubtractAsync"} do
            call("detached", a, m, b)
        end
        print("detached inputs", a.Parent == nil, b.Parent == nil)
        local c, d = pair()
        c.Parent = workspace
        call("workspace main", c, "UnionAsync", d)
        call("workspace other", d, "IntersectAsync", c)
        local e, f = pair()
        f.Parent = game:GetService("ReplicatedStorage")
        call("replicated main", e, "UnionAsync", f)
        call("replicated other", f, "IntersectAsync", e)
        local g, h = pair()
        g.Parent = workspace
        h.Position = Vector3.new(8, 0, 0)
        call("empty intersect", g, "IntersectAsync", h)
        h.Position = Vector3.new(0, 0, 0)
        h.Size = Vector3.new(6, 6, 6)
        call("empty subtract", g, "SubtractAsync", h)
        "#,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        [
            "detached UnionAsync error CSG API requires at least one object to be linked to a DataModel",
            "detached IntersectAsync error CSG API requires at least one object to be linked to a DataModel",
            "detached SubtractAsync error CSG API requires at least one object to be linked to a DataModel",
            "detached inputs true true",
            "workspace main UnionAsync UnionOperation Union true",
            "workspace other IntersectAsync IntersectOperation Intersection true",
            "replicated main UnionAsync UnionOperation Union true",
            "replicated other IntersectAsync IntersectOperation Intersection true",
            "empty intersect IntersectAsync nil",
            "empty subtract SubtractAsync nil",
        ],
        "\nout: {out:?}"
    );
    assert_eq!(rt.world().dom.ids().count(), before_ids + 12);
}
