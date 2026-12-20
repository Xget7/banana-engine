use crate::tests::*;

#[test]
fn uidrag_detector_reference_getters_and_callback_registration() {
    expect(
        r#"
        local panel = Instance.new("Frame")
        panel.Position = UDim2.fromOffset(12, 34)
        panel.Rotation = 45
        local det = Instance.new("UIDragDetector")
        det.Parent = panel
        local function attempt(label, f)
            local ok, err = pcall(f)
            print(label, ok and "ok" or tostring(err))
        end
        local function pos(p) return string.format("%g,%g,%g,%g", p.X.Scale, p.X.Offset, p.Y.Scale, p.Y.Offset) end
        local p0 = det:GetReferencePosition()
        print("parent", p0 == panel.Position, pos(p0), det:GetReferenceRotation())
        local ref = Instance.new("Frame")
        ref.Position = UDim2.fromScale(0.25, 0.5)
        ref.Rotation = 90
        det.ReferenceUIInstance = ref
        local p1 = det:GetReferencePosition()
        print("ref", p1 == ref.Position, pos(p1), det:GetReferenceRotation())
        det.ReferenceUIInstance = nil
        local p2 = det:GetReferencePosition()
        print("back", p2 == panel.Position, det:GetReferenceRotation())
        local seen = {}
        local c1 = det:AddConstraintFunction(1, function(p, r)
            table.insert(seen, "high")
            return p, r
        end)
        local c2 = det:AddConstraintFunction(0, function(p, r)
            table.insert(seen, "low")
            return p, r
        end)
        print("connections", typeof(c1), c1.Connected, c2.Connected, c1 ~= c2)
        c1:Disconnect()
        print("disconnected", c1.Connected, c2.Connected)
        c1:Disconnect()
        print("repeat", c1.Connected, c2.Connected)
        attempt("style", function() det:SetDragStyleFunction(function(input) return UDim2.fromOffset(input.X, 0), 0 end) end)
        attempt("bad style nil", function() det:SetDragStyleFunction(nil) end)
        attempt("bad style type", function() det:SetDragStyleFunction(5) end)
        attempt("bad priority", function() det:AddConstraintFunction("x", function() end) end)
        attempt("missing priority", function() det:AddConstraintFunction() end)
        attempt("missing function", function() det:AddConstraintFunction(1) end)
        attempt("bad function", function() det:AddConstraintFunction(1, 5) end)
        attempt("wrong get", function() return panel:GetReferencePosition() end)
        attempt("wrong add", function() panel:AddConstraintFunction(1, function() end) end)
        attempt("wrong style", function() panel:SetDragStyleFunction(function() end) end)
        attempt("dot", function() return det.GetReferenceRotation() end)
        panel:Destroy()
        task.wait()
        print("destroyed", c2.Connected)
        "#,
        2,
        &[
            "parent true 0,12,0,34 45",
            "ref true 0.25,0,0.5,0 90",
            "back true 45",
            "connections RBXScriptConnection true true true",
            "disconnected false true",
            "repeat false true",
            "style ok",
            "bad style nil Argument 1 missing or nil",
            "bad style type invalid argument #1 to 'SetDragStyleFunction' (function expected, got number)",
            "bad priority invalid argument #1 to 'AddConstraintFunction' (number expected, got string)",
            "missing priority Argument 1 missing or nil",
            "missing function Argument 2 missing or nil",
            "bad function invalid argument #2 to 'AddConstraintFunction' (function expected, got number)",
            "wrong get GetReferencePosition is not a valid member of Frame \"Frame\"",
            "wrong add AddConstraintFunction is not a valid member of Frame \"Frame\"",
            "wrong style SetDragStyleFunction is not a valid member of Frame \"Frame\"",
            "dot Expected ':' not '.' calling member function GetReferenceRotation",
            "destroyed false",
        ],
    );
}
