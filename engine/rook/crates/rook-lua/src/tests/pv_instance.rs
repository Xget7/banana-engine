//! PVInstance (BE-225): editor-only properties stay denied; GetPivot and
//! PivotTo move Workspace and WorldModel models with queries and groups.

use crate::tests::*;

#[test]
fn pv_instance_denies_editor_only_properties() {
    expect(
        r#"
        local objects = {
            Instance.new("Part"),
            Instance.new("Model"),
            Instance.new("MeshPart"),
        }
        local denied = 0
        for _, obj in ipairs(objects) do
            for _, key in ipairs({ "Origin", "Pivot Offset" }) do
                local okRead = pcall(function() return obj[key] end)
                local okWrite = pcall(function() obj[key] = CFrame.new() end)
                if not okRead and not okWrite then
                    denied += 1
                end
            end
        end
        print("denied", denied)
        local p = Instance.new("Part")
        local m = Instance.new("Model")
        local mp = Instance.new("MeshPart")
        print("isa", p:IsA("PVInstance"), m:IsA("PVInstance"), mp:IsA("PVInstance"), workspace:IsA("PVInstance"))
        print("identity", p.GetPivot == m.GetPivot, m.GetPivot == mp.GetPivot,
            p.PivotTo == m.PivotTo, m.PivotTo == mp.PivotTo)
        local ok, err = pcall(function() return p.Origin end)
        print("read origin", ok, err)
        local ok2, err2 = pcall(function() p["Pivot Offset"] = CFrame.new(1, 2, 3) end)
        print("write offset", ok2, err2)
        local ok3, err3 = pcall(function() return m["Pivot Offset"] end)
        print("read model offset", ok3, err3)
        "#,
        0,
        &[
            "denied 6",
            "isa true true true true",
            "identity true true true true",
            "read origin false Origin is not a valid member of Part \"Part\"",
            "write offset false Pivot Offset is not a valid member of Part \"Part\"",
            "read model offset false Pivot Offset is not a valid member of Model \"Model\"",
        ],
    );
}

#[test]
fn pv_instance_pivots_move_workspace_and_world_models_with_groups() {
    expect(
        r#"
        local function part(name, parent, size, cf)
            local p = Instance.new("Part")
            p.Name = name
            p.Anchored = true
            p.Size = size
            p.CFrame = cf
            p.Parent = parent
            return p
        end
        local model = Instance.new("Model")
        model.Name = "Chest"
        local base = part("Base", model, Vector3.new(2, 2, 2),
            CFrame.new(0, 100, 0) * CFrame.Angles(0, math.rad(30), 0))
        local lid = part("Lid", model, Vector3.new(1, 1, 1),
            base.CFrame * CFrame.new(2, 1, 0))
        model.PrimaryPart = base
        model.Parent = workspace
        base.CollisionGroup = "ChestGroup"
        lid.CollisionGroup = "ChestGroup"
        workspace:RegisterCollisionGroup("ChestGroup")
        local relative = base.CFrame:ToObjectSpace(lid.CFrame)
        local function ray(world, pos, group)
            local params = RaycastParams.new()
            if group then
                params.CollisionGroup = group
            end
            local hit = world:Raycast(pos + Vector3.new(0, 10, 0), Vector3.new(0, -20, 0), params)
            return hit and hit.Instance.Name or "nil"
        end
        print("before", ray(workspace, Vector3.new(0, 100, 0)),
            ray(workspace, Vector3.new(10, 100, 0)))
        local target = CFrame.new(10, 100, 0) * CFrame.Angles(0, math.rad(90), 0)
        model:PivotTo(target)
        local pivot = model:GetPivot()
        print("moved", base.Position == target.Position,
            math.round(base.Orientation.Y), math.round(lid.Position.X), math.round(lid.Position.Z),
            base.CFrame:ToObjectSpace(lid.CFrame) == relative,
            (pivot.Position - target.Position).Magnitude < 1e-4,
            pivot.LookVector:Dot(target.LookVector) > 0.9999)
        print("rays", ray(workspace, Vector3.new(0, 100, 0)),
            ray(workspace, Vector3.new(10, 100, 0)))
        workspace:CollisionGroupSetCollidable("ChestGroup", "Default", false)
        print("filtered", ray(workspace, Vector3.new(10, 100, 0)),
            ray(workspace, Vector3.new(10, 100, 0), "ChestGroup"))

        local wm = Instance.new("WorldModel")
        wm.Name = "Isolated"
        wm.Parent = workspace
        local inner = Instance.new("Model")
        inner.Name = "Inner"
        local a = part("A", inner, Vector3.new(2, 2, 2), CFrame.new(0, 200, 0))
        local b = part("B", inner, Vector3.new(1, 1, 1), CFrame.new(2, 200, 0))
        inner.PrimaryPart = a
        inner.Parent = wm
        a.CollisionGroup = "InnerGroup"
        b.CollisionGroup = "InnerGroup"
        wm:RegisterCollisionGroup("InnerGroup")
        print("wm before", ray(wm, Vector3.new(0, 200, 0)) ~= "nil",
            ray(workspace, Vector3.new(0, 200, 0)))
        inner:PivotTo(CFrame.new(5, 200, 0))
        print("wm moved", a.Position.X, b.Position.X,
            ray(wm, Vector3.new(0, 200, 0)), ray(wm, Vector3.new(5, 200, 0)))
        print("workspace isolated", ray(workspace, Vector3.new(5, 200, 0)))
        wm:CollisionGroupSetCollidable("InnerGroup", "Default", false)
        print("wm filtered", ray(wm, Vector3.new(5, 200, 0)),
            ray(wm, Vector3.new(5, 200, 0), "InnerGroup"))
        print("invalid", pcall(function() model:PivotTo() end))
        print("invalid type", pcall(function() model:PivotTo(Vector3.new(0, 0, 0)) end))
        print("unchanged", base.Position.X, inner:GetPivot().Position.X)
        "#,
        0,
        &[
            "before Base nil",
            "moved true 90 10 -2 true true true",
            "rays nil Base",
            "filtered nil Base",
            "wm before true nil",
            "wm moved 5 7 nil A",
            "workspace isolated nil",
            "wm filtered nil A",
            "invalid false Argument 1 missing or nil",
            "invalid type false invalid argument #1 to 'PivotTo' (CFrame expected, got Vector3)",
            "unchanged 10 5",
        ],
    );
}
