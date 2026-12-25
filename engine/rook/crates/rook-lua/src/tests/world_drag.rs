use crate::tests::*;

#[test]
fn drag_detector_methods_reference_frame_and_axis_views() {
    expect(
        r#"
        local function near(a, b)
            return (a - b).Magnitude <= 1e-4
        end
        local part = Instance.new("Part")
        part.CFrame = CFrame.new(10, 20, 30)
        part.PivotOffset = CFrame.new(1, 2, 3)
        part.Parent = workspace
        local det = Instance.new("DragDetector")
        det.Parent = part
        local p = part:GetPivot()
        local f = det:GetReferenceFrame()
        print("parent", near(f.Position, p.Position), near(det.Axis, Vector3.new(0, 1, 0)),
            near(det.Orientation, Vector3.new(0, 180, 90)), near(det.SecondaryAxis, Vector3.new(1, 0, 0)),
            near(det.WorldAxis, Vector3.new(0, 1, 0)), near(det.WorldSecondaryAxis, Vector3.new(1, 0, 0)))
        det.Axis = Vector3.new(1, 0, 0)
        print("turned", near(det.SecondaryAxis, Vector3.new(0, -1, 0)))
        det.SecondaryAxis = Vector3.new(1, 2, 3)
        print("second", near(det.SecondaryAxis, Vector3.new(0, 2, 3).Unit))
        det.Orientation = Vector3.new(0, 90, 0)
        print("sync", near(det.Axis, Vector3.new(0, 0, -1)),
            near(det.SecondaryAxis, Vector3.new(0, 1, 0)),
            near(det.WorldSecondaryAxis, det.SecondaryAxis))
        det.Axis = Vector3.new(1, 0, 0)
        print("axis", near(det.Axis, Vector3.new(1, 0, 0)), near(det.WorldAxis, Vector3.new(1, 0, 0)),
            math.abs(det.SecondaryAxis:Dot(det.Axis)) < 1e-4)
        det.Orientation = Vector3.new(0, 0, 0)
        print("reset", near(det.Axis, Vector3.new(1, 0, 0)), near(det.SecondaryAxis, Vector3.new(0, 1, 0)))
        local ref = Instance.new("Part")
        ref.CFrame = CFrame.new(1, 2, 3) * CFrame.Angles(0, math.pi / 2, 0)
        ref.Parent = workspace
        det.ReferenceInstance = ref
        f = det:GetReferenceFrame()
        print("part ref", near(f.Position, Vector3.new(1, 2, 3)))
        det.Axis = Vector3.new(0, 0, 1)
        print("world ref", near(det.WorldAxis, ref.CFrame:VectorToWorldSpace(det.Axis)),
            near(det.WorldSecondaryAxis, ref.CFrame:VectorToWorldSpace(det.SecondaryAxis)))
        local holder = Instance.new("Part")
        holder.CFrame = CFrame.new(100, 0, 0)
        holder.Parent = workspace
        local att = Instance.new("Attachment")
        att.CFrame = CFrame.new(0, 5, 0)
        att.Parent = holder
        det.ReferenceInstance = att
        f = det:GetReferenceFrame()
        print("attachment ref", near(f.Position, Vector3.new(100, 5, 0)))
        det.ReferenceInstance = Instance.new("Folder")
        f = det:GetReferenceFrame()
        print("bad ref falls back", near(f.Position, p.Position))
        det.ReferenceInstance = nil
        local model = Instance.new("Model")
        local mpart = Instance.new("Part")
        mpart.CFrame = CFrame.new(-4, 5, 6)
        mpart.Parent = model
        model.PrimaryPart = mpart
        model.Parent = workspace
        local mdet = Instance.new("DragDetector")
        mdet.Parent = model
        f = mdet:GetReferenceFrame()
        print("model ref", near(f.Position, Vector3.new(-4, 5, 6)))
        local function attempt(label, fn)
            local ok, err = pcall(fn)
            print(label, ok and "ok" or tostring(err))
        end
        local seen = {}
        local c1 = det:AddConstraintFunction(1, function(p) return p end)
        local c2 = det:AddConstraintFunction(0, function(p) return p end)
        print("connections", typeof(c1), c1.Connected, c2.Connected, c1 ~= c2)
        c1:Disconnect()
        print("disconnected", c1.Connected, c2.Connected)
        c1:Disconnect()
        print("repeat", c1.Connected, c2.Connected)
        attempt("style", function() det:SetDragStyleFunction(function(ray) return CFrame.new() end) end)
        attempt("bad style nil", function() det:SetDragStyleFunction(nil) end)
        attempt("bad style type", function() det:SetDragStyleFunction(5) end)
        attempt("perm", function() det:SetPermissionPolicyFunction(function(player, part) return true end) end)
        attempt("bad perm nil", function() det:SetPermissionPolicyFunction(nil) end)
        attempt("bad perm type", function() det:SetPermissionPolicyFunction("x") end)
        attempt("bad priority", function() det:AddConstraintFunction("x", function() end) end)
        attempt("missing priority", function() det:AddConstraintFunction() end)
        attempt("missing function", function() det:AddConstraintFunction(1) end)
        attempt("bad function", function() det:AddConstraintFunction(1, 5) end)
        attempt("restart idle", function() det:RestartDrag() end)
        attempt("wrong frame", function() return part:GetReferenceFrame() end)
        attempt("wrong add", function() part:AddConstraintFunction(1, function() end) end)
        attempt("wrong style", function() part:SetDragStyleFunction(function() end) end)
        attempt("wrong perm", function() part:SetPermissionPolicyFunction(function() end) end)
        attempt("wrong restart", function() part:RestartDrag() end)
        attempt("dot", function() return det.GetReferenceFrame() end)
        det:Destroy()
        task.wait()
        print("destroyed", c2.Connected)
        "#,
        2,
        &[
            "parent true true true true true true",
            "turned true",
            "second true",
            "sync true true true",
            "axis true true true",
            "reset true true",
            "part ref true",
            "world ref true true",
            "attachment ref true",
            "bad ref falls back true",
            "model ref true",
            "connections RBXScriptConnection true true true",
            "disconnected false true",
            "repeat false true",
            "style ok",
            "bad style nil Argument 1 missing or nil",
            "bad style type Unable to cast double to Function",
            "perm ok",
            "bad perm nil Argument 1 missing or nil",
            "bad perm type Unable to cast string to Function",
            "bad priority Unable to cast string to int",
            "missing priority Argument 1 missing or nil",
            "missing function Argument 2 missing or nil",
            "bad function Unable to cast double to Function",
            "restart idle ok",
            "wrong frame GetReferenceFrame is not a valid member of Part \"Workspace.Part\"",
            "wrong add AddConstraintFunction is not a valid member of Part \"Workspace.Part\"",
            "wrong style SetDragStyleFunction is not a valid member of Part \"Workspace.Part\"",
            "wrong perm SetPermissionPolicyFunction is not a valid member of Part \"Workspace.Part\"",
            "wrong restart RestartDrag is not a valid member of Part \"Workspace.Part\"",
            "dot Expected ':' not '.' calling member function GetReferenceFrame",
            "destroyed false",
        ],
    );
}
