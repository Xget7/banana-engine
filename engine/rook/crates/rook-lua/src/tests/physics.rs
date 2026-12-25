use crate::tests::*;

mod animation_constraints;
mod attachments;
mod constraints;
mod geometry_service;
mod joints_service;
mod motor6d;
mod movers;
mod part_operation;
mod sensors;
mod transforms;

/// Writing a NaN or infinite number into a part's pose, size or velocity
/// (a 2017-era disaster script does) leaves the part where Studio 0.744
/// puts it, and nothing a script reads back is NaN.
#[test]
fn nan_writes_read_back_as_studio_has_them() {
    expect(
        r#"
        local nan, inf = 0/0, math.huge
        local function part()
            local p = Instance.new("Part")
            p.Anchored = true
            p.Size = Vector3.new(4, 1, 2)
            p.Position = Vector3.new(3, 20, 7)
            p.Parent = workspace
            return p
        end
        local a = part(); a.CFrame = CFrame.new(nan, 5, 0)
        local b = part(); b.CFrame = CFrame.new(1, 5, 2) * CFrame.Angles(nan, 0, 0)
        local c = part(); c.Position = Vector3.new(1, inf, 1)
        local d = part(); d.Orientation = Vector3.new(nan, 0, 0)
        local e = part(); e.CFrame = CFrame.new(1e30, 5, 0)
        print(Instance.new("Part").Orientation, Instance.new("Part").Rotation, CFrame.new(0, -1000000, 0) == d.CFrame)
        print(a.Position, b.Position, c.Position, d.Position, d.Orientation, e.Position.X > 1e29)
        local s = part(); s.Size = Vector3.new(nan, 1, 1); s.Size = Vector3.new(inf, 3, 3)
        local v = part(); v.Anchored = false
        v.AssemblyLinearVelocity = Vector3.new(nan, 5, 0)
        v.AssemblyAngularVelocity = Vector3.new(0, inf, 0)
        print(s.Size, v.AssemblyLinearVelocity, v.AssemblyAngularVelocity)
        "#,
        0,
        &[
            "0, 0, 0 0, 0, 0 true",
            "0, -1000000, 0 0, -1000000, 0 0, -1000000, 0 0, -1000000, 0 0, 0, 0 true",
            "4, 1, 2 0, 0, 0 0, 0, 0",
        ],
    );
}

/// A WorldModel's queries find its own parts and Workspace's don't
/// (docs/behavior/physics/queries.md#worldmodels).
#[test]
fn a_world_models_raycast_finds_its_own_parts() {
    expect(
        r#"
        local wm = Instance.new("WorldModel")
        wm.Parent = game:GetService("ReplicatedStorage")
        local p = Instance.new("Part")
        p.Anchored = true
        p.Size = Vector3.new(4, 4, 4)
        p.Position = Vector3.new(0, 500, 0)
        p.Parent = wm
        local down = Vector3.new(0, -20, 0)
        local hit = wm:Raycast(Vector3.new(0, 510, 0), down)
        print(hit and hit.Instance == p, hit and hit.Position)
        print(workspace:Raycast(Vector3.new(0, 510, 0), down))
        print(#wm:GetPartBoundsInBox(CFrame.new(0, 500, 0), Vector3.one * 10))
        print(p:IsGrounded())
        "#,
        0,
        &["true 0, 502, 0", "nil", "1", "true"],
    );
}

/// A WeldConstraint keeps where its parts were when a script welded them,
/// in its hidden CFrame0 (Part1's pose in Part0's frame), and again when
/// one of them is moved on its own by Position; moving one by CFrame
/// carries the other along and keeps it.
#[test]
fn weld_constraints_keep_their_offset() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"local base = Instance.new("Part")
        base.Name = "Base"
        base.Anchored = true
        base.Parent = workspace
        local arm = base:Clone()
        arm.Name = "Arm"
        arm.Anchored = false
        arm.Position = Vector3.new(6, 0, 0)
        arm.Parent = workspace
        local weld = Instance.new("WeldConstraint")
        weld.Part0, weld.Part1 = base, arm
        weld.Parent = base"#,
        None,
    )
    .unwrap();
    let offset = |rt: &Runtime| {
        let w = rt.world();
        let ws = w.dom.find_service("Workspace").unwrap();
        let base = w.dom.find_first_child(ws, "Base", false).unwrap();
        let weld = w
            .dom
            .find_first_child(base, "WeldConstraint", false)
            .unwrap();
        w.dom.cframe_property(weld, "CFrame0").unwrap().position
    };
    assert_eq!(offset(&rt), glam::Vec3::new(6.0, 0.0, 0.0));
    rt.run_source(
        "Workspace.Move",
        "workspace.Arm.Position = Vector3.new(0, 0, 3)",
        None,
    )
    .unwrap();
    assert_eq!(offset(&rt), glam::Vec3::new(0.0, 0.0, 3.0));
    rt.run_source(
        "Workspace.Carry",
        "workspace.Base.CFrame = CFrame.new(10, 0, 0) print(workspace.Arm.Position)",
        None,
    )
    .unwrap();
    assert_eq!(offset(&rt), glam::Vec3::new(0.0, 0.0, 3.0));
    let printed: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(printed, ["10, 0, 3"]);
}

/// `ExcludeInstances` and `IncludeInstances` with the legacy filter, as
/// measured in Studio 0.748: every list narrows the candidates (the
/// lists intersect, exclusion wins), descendants count, and an assigned
/// table is copied.
#[test]
fn raycast_include_and_exclude_lists() {
    expect(
        r#"
        local function wall(name, z, parent)
            local p = Instance.new("Part")
            p.Name = name
            p.Anchored = true
            p.Size = Vector3.new(10, 10, 1)
            p.CFrame = CFrame.new(0, 50, z)
            p.Parent = parent or workspace
            return p
        end
        local A = wall("A", -10)
        local B = wall("B", -20)
        local F = Instance.new("Folder")
        F.Parent = workspace
        local C = wall("C", -30, F)
        local function cast(p)
            local r = workspace:Raycast(Vector3.new(0, 50, 0), Vector3.new(0, 0, -100), p)
            return r and r.Instance.Name or "nil"
        end
        local p = RaycastParams.new()
        print(p.ExcludeInstances, p.IncludeInstances)
        p.FilterType = Enum.RaycastFilterType.Include
        p.FilterDescendantsInstances = { A, B, F }
        p.ExcludeInstances = { A }
        print(cast(p))
        local t = {}
        p.ExcludeInstances = t
        table.insert(t, A)
        print(cast(p), rawequal(p.ExcludeInstances, t))
        local q = RaycastParams.new()
        q.ExcludeInstances = { A, B, F }
        print(cast(q))
        q.ExcludeInstances = { A, B }
        print(cast(q))
        local r = RaycastParams.new()
        r.IncludeInstances = { B, F }
        print(cast(r))
        r.IncludeInstances = {}
        print(cast(r))
        r.IncludeInstances = { B, F }
        r.ExcludeInstances = { B }
        print(cast(r))
        local s = RaycastParams.new()
        s.FilterDescendantsInstances = { A }
        s.IncludeInstances = { A, B }
        print(cast(s))
        local v = RaycastParams.new()
        v.FilterType = Enum.RaycastFilterType.Include
        v.FilterDescendantsInstances = { F }
        v.IncludeInstances = { B }
        print(cast(v))
        r.ExcludeInstances = nil
        print(r.ExcludeInstances, cast(r))
        "#,
        1,
        &[
            "nil nil", "B", "A false", "nil", "C", "B", "nil", "C", "B", "nil", "nil B",
        ],
    );
}

/// `OverlapParams` take the same lists: an overlap finds only what they
/// leave in.
#[test]
fn overlap_include_and_exclude_lists() {
    expect(
        r#"
        local function block(name, x)
            local p = Instance.new("Part")
            p.Name = name
            p.Anchored = true
            p.CFrame = CFrame.new(x, 50, 0)
            p.Parent = workspace
            return p
        end
        local a, b = block("A", 0), block("B", 3)
        local function names(params)
            local found = workspace:GetPartBoundsInBox(CFrame.new(1.5, 50, 0), Vector3.new(10, 10, 10), params)
            local list = {}
            for _, p in found do table.insert(list, p.Name) end
            table.sort(list)
            return table.concat(list, ",")
        end
        local o = OverlapParams.new()
        print(o.ExcludeInstances, names(o))
        o.ExcludeInstances = { a }
        print(names(o))
        o.ExcludeInstances = nil
        o.IncludeInstances = { a }
        print(names(o))
        print(pcall(function() o.IncludeInstances = 5 end))
        "#,
        0,
        &[
            "nil A,B",
            "B",
            "A",
            "false Invalid value type; expected a table",
        ],
    );
}

/// A script that poses a rig's joints and moves its root in one go (as a
/// viewmodel each frame) keeps the move when physics next syncs: the joints
/// are placed around the root's new CFrame, not the one physics held before.
#[test]
fn joint_change_and_move_in_one_batch_keep_the_move() {
    expect(
        r#"
        local m = Instance.new("Model")
        local root = Instance.new("Part")
        root.Anchored = true
        root.CFrame = CFrame.new(0, 10, 0)
        root.Parent = m
        local arm = Instance.new("Part")
        arm.Parent = m
        local motor = Instance.new("Motor6D")
        motor.Part0, motor.Part1 = root, arm
        motor.C0 = CFrame.new(1, 0, 0)
        motor.Parent = root
        m.Parent = workspace
        task.wait()
        for i = 1, 3 do
            motor.C0 = CFrame.new(1, i, 0)
            root.CFrame = CFrame.new(100 * i, 10, 0)
            workspace:Raycast(Vector3.new(0, 1000, 0), Vector3.new(0, -1, 0))
            print(root.Position.X, arm.Position.X, arm.Position.Y)
        end
        "#,
        3,
        &["100 101 11", "200 201 12", "300 301 13"],
    );
}

/// Regression for the cube and contact thresholds recorded in Studio 0.749
/// in docs/behavior/physics/queries.md. No Studio process runs here.
#[test]
fn shape_and_group_contact_queries() {
    expect(
        r#"
        local wall, probe = Instance.new("Part"), Instance.new("Part")
        wall.Anchored = true
        wall.Size, probe.Size = Vector3.new(1, 6, 6), Vector3.new(2, 2, 2)
        wall.CFrame, probe.CFrame = CFrame.new(20, 100, 0), CFrame.new(0, 100, 0)
        wall.Parent = workspace
        local direction = Vector3.new(40, 0, 0)
        local empty = Instance.new("MeshPart")
        empty.CFrame = probe.CFrame
        local meshHit = workspace:Shapecast(empty, direction)
        assert(meshHit.Instance == wall and math.abs(meshHit.Distance - (19.5 - empty.Size.X / 2)) < 0.001)
        assert(workspace:Shapecast(probe, Vector3.new(0/0, 0, 0)) == nil)
        local first = workspace:Shapecast(probe, direction)
        assert(first.Instance == wall and math.abs(first.Distance - 18.5) < 0.001)
        assert(math.abs(first.Position.X - 19.5) < 0.001)
        probe.CFrame *= CFrame.Angles(0, math.pi / 4, 0)
        assert(math.abs(workspace:Shapecast(probe, direction).Distance - 18.086) < 0.001)
        probe.CFrame = CFrame.new(18.6, 100, 0)
        probe.Anchored = true
        probe.Parent = workspace
        print(workspace:ArePartsTouchingOthers({probe}, 0.099),
              workspace:ArePartsTouchingOthers({probe}, 0.101),
              workspace:ArePartsTouchingOthers({probe, wall}))
        wall.CanCollide = false
        print(workspace:ArePartsTouchingOthers({probe}))
        "#,
        0,
        &["true false false", "false"],
    );
}

/// WorldRoot collision groups belong to one world: Workspace and each
/// WorldModel keep their own groups, masks and limits, PhysicsService
/// forwards to Workspace, and invalid calls raise their documented errors.
#[test]
fn world_root_collision_groups_follow_each_world() {
    expect(
        r#"
        local wm1, wm2 = Instance.new("WorldModel"), Instance.new("WorldModel")
        wm1.Parent, wm2.Parent = workspace, workspace
        local function groups(w)
            local t = {}
            for _, g in ipairs(w:GetRegisteredCollisionGroups()) do
                t[#t + 1] = g.name .. "/" .. tostring(g.mask)
            end
            return table.concat(t, " ")
        end
        print("max", workspace:GetMaxCollisionGroups(), wm1:GetMaxCollisionGroups(), wm2:GetMaxCollisionGroups())
        print("initial", groups(workspace), "|", groups(wm1), "|", groups(wm2))
        workspace:RegisterCollisionGroup("A")
        wm1:RegisterCollisionGroup("A")
        wm1:RegisterCollisionGroup("B")
        wm2:RegisterCollisionGroup("B")
        print("registered", workspace:IsCollisionGroupRegistered("A"),
              wm1:IsCollisionGroupRegistered("B"), wm2:IsCollisionGroupRegistered("A"))
        print("tables", groups(workspace), "|", groups(wm1), "|", groups(wm2))
        workspace:CollisionGroupSetCollidable("A", "Default", false)
        wm1:CollisionGroupSetCollidable("A", "B", false)
        wm2:CollisionGroupSetCollidable("B", "B", false)
        print("masks", groups(workspace), "|", groups(wm1), "|", groups(wm2))
        print("collide", workspace:CollisionGroupsAreCollidable("A", "Default"),
              wm1:CollisionGroupsAreCollidable("A", "B"),
              wm1:CollisionGroupsAreCollidable("A", "Default"),
              wm2:CollisionGroupsAreCollidable("B", "B"),
              wm2:CollisionGroupsAreCollidable("A", "Default"))
        local PS = game:GetService("PhysicsService")
        print("service", PS:IsCollisionGroupRegistered("A"),
              PS:CollisionGroupsAreCollidable("A", "Default"),
              #PS:GetRegisteredCollisionGroups())
        PS:RenameCollisionGroup("A", "PSA")
        print("service rename", groups(workspace), "|", groups(wm1), PS:IsCollisionGroupRegistered("PSA"))
        PS:UnregisterCollisionGroup("PSA")
        print("service unregister", groups(workspace), "|", groups(wm1))
        PS:RegisterCollisionGroup("ServiceGroup")
        print("service group", groups(workspace), "|", groups(wm1), "|", groups(wm2))
        local part = Instance.new("Part")
        part.CollisionGroup = "A"
        part.Parent = wm1
        wm1:RenameCollisionGroup("A", "A2")
        print("rename", groups(wm1), part.CollisionGroup,
              wm1:IsCollisionGroupRegistered("A"), wm1:IsCollisionGroupRegistered("A2"))
        wm1:UnregisterCollisionGroup("A2")
        print("unregister", groups(wm1), part.CollisionGroup, wm1:IsCollisionGroupRegistered("A2"))
        local function try(name, f)
            local ok, err = pcall(f)
            print(name, ok, err)
        end
        try("empty", function() workspace:RegisterCollisionGroup("") end)
        try("long", function() workspace:RegisterCollisionGroup(string.rep("x", 101)) end)
        try("default register", function() workspace:RegisterCollisionGroup("Default") end)
        try("default unregister", function() workspace:UnregisterCollisionGroup("Default") end)
        try("default rename", function() workspace:RenameCollisionGroup("Default", "X") end)
        try("rename to default", function() workspace:RenameCollisionGroup("C", "Default") end)
        try("rename from empty", function() workspace:RenameCollisionGroup("", "X") end)
        try("rename to empty", function() workspace:RenameCollisionGroup("C", "") end)
        try("unknown set", function() workspace:CollisionGroupSetCollidable("C", "Missing", true) end)
        try("missing unregister", function() workspace:UnregisterCollisionGroup("Missing") end)
        try("missing rename", function() workspace:RenameCollisionGroup("Missing", "NewName") end)
        try("nil register", function() workspace:RegisterCollisionGroup(nil) end)
        workspace:RegisterCollisionGroup("C")
        print("after rename errors", groups(workspace))
        local full = Instance.new("WorldModel")
        full.Parent = workspace
        for i = 1, 31 do
            full:RegisterCollisionGroup("G" .. i)
        end
        local count = #full:GetRegisteredCollisionGroups()
        try("overflow", function() full:RegisterCollisionGroup("Overflow") end)
        print("full", count, full:IsCollisionGroupRegistered("G31"),
              workspace:IsCollisionGroupRegistered("G1"), wm2:IsCollisionGroupRegistered("G1"))
        full:UnregisterCollisionGroup("G5")
        full:RegisterCollisionGroup("Overflow")
        print("reuse", full:IsCollisionGroupRegistered("Overflow"), #full:GetRegisteredCollisionGroups())
        "#,
        0,
        &[
            "max 32 32 32",
            "initial Default/-1 | Default/-1 | Default/-1",
            "registered true true false",
            "tables Default/-1 A/-1 | Default/-1 A/-1 B/-1 | Default/-1 B/-1",
            "masks Default/-3 A/-2 | Default/-1 A/-5 B/-3 | Default/-1 B/-3",
            "collide false false true false true",
            "service true false 2",
            "service rename Default/-3 PSA/-2 | Default/-1 A/-5 B/-3 true",
            "service unregister Default/-1 | Default/-1 A/-5 B/-3",
            "service group Default/-1 ServiceGroup/-1 | Default/-1 A/-5 B/-3 | Default/-1 B/-3",
            "rename Default/-1 A2/-5 B/-3 A false true",
            "unregister Default/-1 B/-1 A false",
            "empty false Collision group requires a valid name.",
            "long false Collision group name length cannot exceed 100 chars",
            "default register false Can not use/change the Default collision group.",
            "default unregister false Can not use/change the Default collision group.",
            "default rename false Can not use/change the Default collision group.",
            "rename to default false Can not use/change the Default collision group.",
            "rename from empty false Collision group requires a valid name.",
            "rename to empty false Collision group requires a valid name.",
            "unknown set false Both collision groups must be registered.",
            "missing unregister true nil",
            "missing rename true nil",
            "nil register false Argument 1 missing or nil",
            "after rename errors Default/-1 ServiceGroup/-1 C/-1",
            "overflow false Cannot register more than 32 collision groups in this world.",
            "full 32 true false false",
            "reuse true 32",
        ],
    );
}

/// Each WorldModel's queries filter by its own groups, or by Workspace's
/// when UseWorkspaceCollisionGroups is on, while its group methods keep
/// reading and writing its own state. Workspace keeps its own query
/// filtering as its groups change.
#[test]
fn world_root_collision_groups_filter_queries_per_world() {
    expect(
        r#"
        local wm1, wm2 = Instance.new("WorldModel"), Instance.new("WorldModel")
        wm1.Parent, wm2.Parent = workspace, workspace
        local function box(name, x, parent)
            local p = Instance.new("Part")
            p.Name = name
            p.Anchored = true
            p.Size = Vector3.new(4, 4, 4)
            p.CFrame = CFrame.new(x, 100, 0)
            p.CollisionGroup = "Solid"
            p.Parent = parent
            return p
        end
        workspace:RegisterCollisionGroup("Solid")
        workspace:CollisionGroupSetCollidable("Solid", "Default", false)
        box("WsPart", 0, workspace)
        wm1:RegisterCollisionGroup("Solid")
        wm1:CollisionGroupSetCollidable("Solid", "Default", false)
        local wm1Part = box("Wm1Part", 20, wm1)
        wm2:RegisterCollisionGroup("Solid")
        box("Wm2Part", 40, wm2)
        local function hit(world, x, group)
            local p = RaycastParams.new()
            if group then p.CollisionGroup = group end
            local r = world:Raycast(Vector3.new(x, 110, 0), Vector3.new(0, -20, 0), p)
            return r and r.Instance.Name or "nil"
        end
        local function overlap(world, x, group)
            local p = OverlapParams.new()
            if group then p.CollisionGroup = group end
            return #world:GetPartBoundsInBox(CFrame.new(x, 100, 0), Vector3.new(10, 10, 10), p)
        end
        local function row(world, x)
            return hit(world, x) .. "/" .. overlap(world, x) .. " " .. hit(world, x, "Solid") .. "/" .. overlap(world, x, "Solid")
        end
        print("before", row(workspace, 0), "|", row(wm1, 20), "|", row(wm2, 40))
        workspace:CollisionGroupSetCollidable("Solid", "Default", true)
        print("workspace on", row(workspace, 0), "|", row(wm1, 20))
        wm1:CollisionGroupSetCollidable("Solid", "Default", true)
        print("wm1 default on", row(wm1, 20))
        wm1:CollisionGroupSetCollidable("Solid", "Solid", false)
        print("wm1 self off", row(wm1, 20))
        wm1:UnregisterCollisionGroup("Solid")
        print("wm1 removed", row(wm1, 20), wm1Part.CollisionGroup)
        workspace:RegisterCollisionGroup("WG")
        workspace:CollisionGroupSetCollidable("WG", "Default", false)
        wm2:RegisterCollisionGroup("WG")
        local shared = Instance.new("Part")
        shared.Name = "Shared"
        shared.Anchored = true
        shared.Size = Vector3.new(4, 4, 4)
        shared.CFrame = CFrame.new(60, 100, 0)
        shared.CollisionGroup = "WG"
        shared.Parent = wm2
        print("flag off", wm2.UseWorkspaceCollisionGroups, hit(wm2, 60), overlap(wm2, 60))
        wm2.UseWorkspaceCollisionGroups = true
        print("flag on", wm2.UseWorkspaceCollisionGroups, hit(wm2, 60), overlap(wm2, 60))
        wm2:CollisionGroupSetCollidable("WG", "Default", false)
        workspace:CollisionGroupSetCollidable("WG", "Default", true)
        print("own state", wm2:CollisionGroupsAreCollidable("WG", "Default"),
              workspace:CollisionGroupsAreCollidable("WG", "Default"),
              hit(wm2, 60), overlap(wm2, 60))
        wm2.UseWorkspaceCollisionGroups = false
        print("own state used", hit(wm2, 60), overlap(wm2, 60))
        wm2.UseWorkspaceCollisionGroups = true
        wm2:RegisterCollisionGroup("OwnOnly")
        workspace:RegisterCollisionGroup("WsOnly")
        print("own only", wm2:IsCollisionGroupRegistered("OwnOnly"),
              workspace:IsCollisionGroupRegistered("OwnOnly"),
              wm2:IsCollisionGroupRegistered("WsOnly"),
              workspace:IsCollisionGroupRegistered("WsOnly"))
        "#,
        0,
        &[
            "before nil/0 WsPart/1 | nil/0 Wm1Part/1 | Wm2Part/1 Wm2Part/1",
            "workspace on WsPart/1 WsPart/1 | nil/0 Wm1Part/1",
            "wm1 default on Wm1Part/1 Wm1Part/1",
            "wm1 self off Wm1Part/1 nil/0",
            "wm1 removed Wm1Part/1 Wm1Part/1 Solid",
            "flag off false Shared 1",
            "flag on true nil 0",
            "own state false true Shared 1",
            "own state used nil 0",
            "own only true false false true",
        ],
    );
}

/// Collision group changes are server-side only; reads still work on a
/// client, and a denied edit leaves the state unchanged.
#[test]
fn collision_group_edits_are_server_only() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Setup",
        r#"
        workspace:RegisterCollisionGroup("ServerOnly")
        local wm = Instance.new("WorldModel")
        wm.Name = "ClientWorld"
        wm.Parent = workspace
        wm:RegisterCollisionGroup("WmOnly")
        "#,
        None,
    )
    .unwrap();
    rt.take_log();
    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.Client",
        r#"
        local PS = game:GetService("PhysicsService")
        local wm = workspace.ClientWorld
        local function try(name, f)
            local ok, err = pcall(f)
            print(name, ok, err)
        end
        try("ws register", function() workspace:RegisterCollisionGroup("ClientOne") end)
        try("ws rename", function() workspace:RenameCollisionGroup("ServerOnly", "ClientTwo") end)
        try("ws set", function() workspace:CollisionGroupSetCollidable("ServerOnly", "Default", false) end)
        try("ws unregister", function() workspace:UnregisterCollisionGroup("ServerOnly") end)
        try("wm register", function() wm:RegisterCollisionGroup("ClientOne") end)
        try("wm rename", function() wm:RenameCollisionGroup("WmOnly", "ClientTwo") end)
        try("wm set", function() wm:CollisionGroupSetCollidable("WmOnly", "Default", false) end)
        try("wm unregister", function() wm:UnregisterCollisionGroup("WmOnly") end)
        try("ps register", function() PS:RegisterCollisionGroup("ClientOne") end)
        try("ps rename", function() PS:RenameCollisionGroup("ServerOnly", "ClientTwo") end)
        try("ps set", function() PS:CollisionGroupSetCollidable("ServerOnly", "Default", false) end)
        try("ps unregister", function() PS:UnregisterCollisionGroup("ServerOnly") end)
        try("ps create", function() PS:CreateCollisionGroup("ClientOne") end)
        print("reads", workspace:IsCollisionGroupRegistered("ServerOnly"),
              PS:IsCollisionGroupRegistered("ServerOnly"),
              wm:IsCollisionGroupRegistered("Default"),
              workspace:GetMaxCollisionGroups())
        print("state", #workspace:GetRegisteredCollisionGroups(),
              #PS:GetRegisteredCollisionGroups(), #wm:GetRegisteredCollisionGroups())
        "#,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        [
            "ws register false This API can only be used on the server!",
            "ws rename false This API can only be used on the server!",
            "ws set false This API can only be used on the server!",
            "ws unregister false This API can only be used on the server!",
            "wm register false This API can only be used on the server!",
            "wm rename false This API can only be used on the server!",
            "wm set false This API can only be used on the server!",
            "wm unregister false This API can only be used on the server!",
            "ps register false This API can only be used on the server!",
            "ps rename false This API can only be used on the server!",
            "ps set false This API can only be used on the server!",
            "ps unregister false This API can only be used on the server!",
            "ps create false This API can only be used on the server!",
            "reads true true true 32",
            "state 2 2 2",
        ]
    );
}

#[test]
fn collision_group_calls_validate_names_and_required_boolean() {
    expect(
        r#"
        workspace:RegisterCollisionGroup("A")
        workspace:RegisterCollisionGroup("B")
        local function try(name, f)
            local ok, err = pcall(f)
            print(name, ok, err)
        end
        local function names()
            local t = {}
            for _, g in ipairs(workspace:GetRegisteredCollisionGroups()) do
                t[#t + 1] = g.name
            end
            return table.concat(t, " ")
        end
        try("set-missing", function() workspace:CollisionGroupSetCollidable("A", "B") end)
        try("set-nil", function() workspace:CollisionGroupSetCollidable("A", "B", nil) end)
        try("unregister-empty", function() workspace:UnregisterCollisionGroup("") end)
        print("state", workspace:CollisionGroupsAreCollidable("A", "B"), names())
        workspace:CollisionGroupSetCollidable("A", "B", false)
        print("valid", workspace:CollisionGroupsAreCollidable("A", "B"))
        "#,
        0,
        &[
            "set-missing false Argument 3 missing or nil",
            "set-nil false Argument 3 missing or nil",
            "unregister-empty false Collision group requires a valid name.",
            "state true Default A B",
            "valid false",
        ],
    );
}

#[test]
fn collision_group_argument_checks_run_before_client_denial() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Setup",
        r#"
        workspace:RegisterCollisionGroup("ServerOnly")
        local wm = Instance.new("WorldModel")
        wm.Name = "ClientWorld"
        wm.Parent = workspace
        wm:RegisterCollisionGroup("WmOnly")
        "#,
        None,
    )
    .unwrap();
    rt.take_log();
    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.Client",
        r#"
        local PS = game:GetService("PhysicsService")
        local wm = workspace.ClientWorld
        local function try(name, f)
            local ok, err = pcall(f)
            print(name, ok, err)
        end
        try("ws register nil", function() workspace:RegisterCollisionGroup(nil) end)
        try("wm rename nil", function() wm:RenameCollisionGroup("WmOnly", nil) end)
        try("ws set missing", function() workspace:CollisionGroupSetCollidable("ServerOnly", "Default") end)
        try("ws set nil", function() workspace:CollisionGroupSetCollidable("ServerOnly", "Default", nil) end)
        try("ws unregister empty", function() workspace:UnregisterCollisionGroup("") end)
        try("wm set missing", function() wm:CollisionGroupSetCollidable("WmOnly", "Default") end)
        try("wm unregister empty", function() wm:UnregisterCollisionGroup("") end)
        try("ps set missing", function() PS:CollisionGroupSetCollidable("ServerOnly", "Default") end)
        try("ps unregister empty", function() PS:UnregisterCollisionGroup("") end)
        print("state", workspace:CollisionGroupsAreCollidable("ServerOnly", "Default"),
              wm:CollisionGroupsAreCollidable("WmOnly", "Default"),
              #workspace:GetRegisteredCollisionGroups(), #wm:GetRegisteredCollisionGroups())
        "#,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        [
            "ws register nil false Argument 1 missing or nil",
            "wm rename nil false Argument 2 missing or nil",
            "ws set missing false Argument 3 missing or nil",
            "ws set nil false Argument 3 missing or nil",
            "ws unregister empty false This API can only be used on the server!",
            "wm set missing false Argument 3 missing or nil",
            "wm unregister empty false This API can only be used on the server!",
            "ps set missing false Argument 3 missing or nil",
            "ps unregister empty false This API can only be used on the server!",
            "state true true 2 2",
        ]
    );
}

#[test]
fn part_pairs_resolve_the_nearest_world_root_before_group_filtering() {
    expect(
        r#"
        local model = Instance.new("WorldModel", workspace)
        local inner = Instance.new("WorldModel", model)
        local folder = Instance.new("Folder", inner)
        local a = Instance.new("Part", folder)
        local b = Instance.new("Part", inner)
        inner:RegisterCollisionGroup("Players")
        inner:CollisionGroupSetCollidable("Players", "Default", false)
        workspace:RegisterCollisionGroup("Players")
        a.CollisionGroup = "Players"
        print(a:CanCollideWith(b), b:CanCollideWith(a))
        inner.UseWorkspaceCollisionGroups = true
        print(a:CanCollideWith(b))
        workspace:CollisionGroupSetCollidable("Players", "Default", false)
        print(a:CanCollideWith(b))
        inner:CollisionGroupSetCollidable("Players", "Default", true)
        inner.UseWorkspaceCollisionGroups = false
        print(a:CanCollideWith(b))
        a.CanCollide = false
        print(b:CanCollideWith(a))
        a.CanCollide = true
        local function check()
            local ok = pcall(function() return a:CanCollideWith(b) end)
            print(ok)
        end
        b.Parent = model
        check()
        b.Parent = workspace
        check()
        b.Parent = nil
        check()
        b.Parent = folder
        inner.Parent = game:GetService("ReplicatedStorage")
        print(a:CanCollideWith(b))
        "#,
        0,
        &[
            "false false",
            "true",
            "false",
            "true",
            "false",
            "false",
            "false",
            "false",
            "true",
        ],
    );
}

#[test]
fn parts_of_one_assembly_and_universal_joints_cannot_collide() {
    expect(
        r#"
        local function pair(class)
            local a = Instance.new("Part")
            local b = Instance.new("Part")
            a.Parent, b.Parent = workspace, workspace
            local joint = Instance.new(class)
            if joint:IsA("Constraint") then
                local a0, a1 = Instance.new("Attachment", a), Instance.new("Attachment", b)
                joint.Attachment0, joint.Attachment1 = a0, a1
            else
                joint.Part0, joint.Part1 = a, b
            end
            joint.Parent = a
            print(class, a:CanCollideWith(b), b:CanCollideWith(a))
        end
        for _, class in {"WeldConstraint", "RigidConstraint", "UniversalConstraint", "RodConstraint"} do
            pair(class)
        end
        "#,
        1,
        &[
            "WeldConstraint false false",
            "RigidConstraint false false",
            "UniversalConstraint false false",
            "RodConstraint true true",
        ],
    );
}

#[test]
fn a_joint_frame_with_an_infinite_position_is_stored_as_identity() {
    expect(
        r#"
        for _, class in {"Weld", "Motor6D"} do
            local joint = Instance.new(class)
            joint.C0 = CFrame.new(0, math.huge, 0)
            joint.C1 = CFrame.new(math.huge, 0, 0)
            print(joint.C0.Position, joint.C1.Position)
        end
        "#,
        1,
        &["0, 0, 0 0, 0, 0", "0, 0, 0 0, 0, 0"],
    );
}

#[test]
fn a_spherecast_refuses_a_negative_radius() {
    expect(
        r#"
        local ok, why = pcall(workspace.Spherecast, workspace, Vector3.zero, -1, -Vector3.yAxis)
        print(why)
        "#,
        0,
        &["Invalid Radius. Must be greater than or equal to 0, got -1.000000."],
    );
}

#[test]
fn a_box_of_negative_size_finds_no_part() {
    expect(
        r#"
        local p = Instance.new("Part")
        p.Anchored = true
        p.Parent = workspace
        print(#workspace:GetPartBoundsInBox(p.CFrame, Vector3.one * 2))
        print(#workspace:GetPartBoundsInBox(p.CFrame, Vector3.one * -2))
        "#,
        0,
        &["1", "0"],
    );
}
