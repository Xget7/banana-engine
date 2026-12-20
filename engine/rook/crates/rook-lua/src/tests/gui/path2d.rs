use crate::tests::*;

#[test]
fn path2d_control_points_methods_and_failures() {
    expect(
        r#"
        local p = Instance.new("Path2D")
        print("defaults", p.ClassName, p:IsA("GuiBase"), p.Closed, p.Thickness, p.Visible, p.ZIndex, p.Color3)
        print("empty", p:GetMaxControlPoints(), #p:GetControlPoints(), p:GetLength() == 0)
        local r = p:GetBoundingRect()
        print("empty rect", r.Min.X, r.Min.Y, r.Max.X, r.Max.Y)
        print("empty pos", pcall(function() return p:GetPositionOnCurve(0.5) end))
        print("empty tangent", pcall(function() return p:GetTangentOnCurve(0.5) end))
        print("empty arc", pcall(function() return p:GetPositionOnCurveArcLength(0.5) end))
        print("empty arc tangent", pcall(function() return p:GetTangentOnCurveArcLength(0.5) end))
        print("missing point", pcall(function() return p:GetControlPoint(1) end))
        local hits = 0
        p.ControlPointChanged:Connect(function() hits += 1 end)
        local a = Path2DControlPoint.new(UDim2.fromOffset(0, 0))
        local b = Path2DControlPoint.new(UDim2.fromOffset(300, 0), UDim2.fromOffset(-100, 0), UDim2.fromOffset(0, 0))
        local c = Path2DControlPoint.new(UDim2.fromOffset(100, 50))
        print("set", pcall(function() p:SetControlPoints({ a, b }) end), #p:GetControlPoints(), hits)
        local first = p:GetControlPoint(1)
        local second = p:GetControlPoint(2)
        print("first", first.Position, first.LeftTangent, first.RightTangent, first == a)
        print("second", second.Position.X.Offset, second.Position.Y.Offset, second.LeftTangent.X.Offset, second.LeftTangent.Y.Offset)
        print("bad set arg", pcall(function() p:SetControlPoints("x") end))
        print("bad set entry", pcall(function() p:SetControlPoints({ 1 }) end))
        print("bad get", pcall(function() p:GetControlPoint(0) end))
        print("bad insert point", pcall(function() p:InsertControlPoint(1, 5) end))
        print("bad update point", pcall(function() p:UpdateControlPoint(1, "x") end))
        print("unchanged", #p:GetControlPoints(), hits)
        p:InsertControlPoint(2, c)
        print("insert", #p:GetControlPoints(), p:GetControlPoint(2).Position.X.Scale, p:GetControlPoint(2).Position.X.Offset, hits)
        p:UpdateControlPoint(3, Path2DControlPoint.new(UDim2.fromOffset(300, 80)))
        print("update", p:GetControlPoint(3).Position.X.Offset, p:GetControlPoint(3).Position.Y.Offset, hits)
        p:RemoveControlPoint(2)
        print("remove", #p:GetControlPoints(), p:GetControlPoint(2).Position.X.Scale, p:GetControlPoint(2).Position.Y.Offset, hits)
        p:InsertControlPoint(0, c)
        p:UpdateControlPoint(5, c)
        p:RemoveControlPoint(5)
        print("warned", #p:GetControlPoints(), hits)
        local many = {}
        for i = 1, 101 do many[i] = a end
        p:SetControlPoints(many)
        print("limit", #p:GetControlPoints(), hits)
        local q = Instance.new("Path2D")
        local max = {}
        for i = 1, p:GetMaxControlPoints() do max[i] = a end
        q:SetControlPoints(max)
        print("max", #q:GetControlPoints(), q:GetMaxControlPoints())
        q:InsertControlPoint(1, a)
        print("max insert", #q:GetControlPoints())
        q:SetControlPoints({})
        print("clear", #q:GetControlPoints())
        print("wrong class", pcall(function() return Instance.new("Frame"):GetControlPoints() end))
        print("dot", pcall(function() return p.GetControlPoints() end))
        print("selected", pcall(function() return p.SelectedControlPointData end))
        "#,
        0,
        &[
            "defaults Path2D true false 1 true 1 0, 0, 0",
            "empty 100 0 true",
            "empty rect 0 0 0 0",
            "empty pos false Path2D must have at least 2 control points",
            "empty tangent false Path2D must have at least 2 control points",
            "empty arc false Path2D must have at least 2 control points",
            "empty arc tangent false Path2D must have at least 2 control points",
            "missing point false Control point index out of range",
            "set true 2 1",
            "first {0, 0}, {0, 0} {0, 0}, {0, 0} {0, 0}, {0, 0} true",
            "second 300 0 -100 0",
            "bad set arg false invalid argument #1 to 'SetControlPoints' (table expected, got string)",
            "bad set entry false Unable to cast number to Path2DControlPoint",
            "bad get false Control point index out of range",
            "bad insert point false invalid argument #2 to 'InsertControlPoint' (Path2DControlPoint expected, got number)",
            "bad update point false invalid argument #2 to 'UpdateControlPoint' (Path2DControlPoint expected, got string)",
            "unchanged 2 1",
            "insert 3 0 100 2",
            "update 300 80 3",
            "remove 2 0 80 4",
            "WARN Path2D:InsertControlPoint index out of bounds",
            "WARN Path2D:UpdateControlPoint index out of range",
            "WARN Path2D:RemoveControlPoint index out of bounds",
            "warned 2 4",
            "WARN Path2D:SetControlPoints cannot have more than 100 control points",
            "limit 2 4",
            "max 100 100",
            "WARN Path2D:InsertControlPoint cannot have more than 100 control points",
            "max insert 100",
            "clear 0",
            "wrong class false GetControlPoints is not a valid member of Frame \"Frame\"",
            "dot false Expected ':' not '.' calling member function GetControlPoints",
            "selected false SelectedControlPointData is not a valid member of Path2D \"Path2D\"",
        ],
    );
}

#[test]
fn path2d_state_is_forgotten_with_instance() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local p = Instance.new("Path2D")
        p.Name = "Path"
        p.Parent = workspace
        p:SetControlPoints({
            Path2DControlPoint.new(UDim2.fromOffset(0, 0)),
            Path2DControlPoint.new(UDim2.fromOffset(10, 0)),
        })
        "#,
        None,
    )
    .unwrap();
    let id = {
        let w = rt.world();
        let ws = w.dom.find_service("Workspace").unwrap();
        w.dom.find_first_child(ws, "Path", false).unwrap()
    };
    assert_eq!(rt.world().paths.get(id).len(), 2);
    rt.world_mut().forget_keeping_scripts(id);
    assert!(rt.world().paths.get(id).is_empty());
}

#[test]
fn path2d_curve_queries_scale_with_parent_and_close() {
    expect(
        r#"
        local root = Instance.new("Frame")
        root.Size = UDim2.fromOffset(200, 100)
        local p = Instance.new("Path2D")
        p.Parent = root
        local function n(v)
            return string.format("%g", math.round(v * 100) / 100 + 0)
        end
        local function ud(u)
            return n(u.X.Scale) .. "," .. n(u.X.Offset) .. "," .. n(u.Y.Scale) .. "," .. n(u.Y.Offset)
        end
        local function vec(v)
            return n(v.X) .. "," .. n(v.Y)
        end
        local function rect(r)
            return n(r.Min.X) .. "," .. n(r.Min.Y) .. "," .. n(r.Max.X) .. "," .. n(r.Max.Y)
        end
        p:SetControlPoints({
            Path2DControlPoint.new(UDim2.fromScale(0, 0), UDim2.fromScale(0, 0), UDim2.fromScale(1 / 3, 0)),
            Path2DControlPoint.new(UDim2.fromScale(1, 0), UDim2.fromScale(-1 / 3, 0), UDim2.fromScale(0, 0)),
        })
        print("linear", ud(p:GetPositionOnCurve(0.25)), ud(p:GetPositionOnCurve(0.5)), ud(p:GetPositionOnCurve(1)))
        print("linear length", n(p:GetLength()), vec(p:GetTangentOnCurve(0.5)))
        print("linear arc", ud(p:GetPositionOnCurveArcLength(0.5)), vec(p:GetTangentOnCurveArcLength(0.5)))
        print("linear rect", rect(p:GetBoundingRect()))
        p.Thickness = 10
        print("thick rect", n(p:GetBoundingRect().Width), n(p:GetBoundingRect().Height))
        p.Thickness = 150
        print("clamped high", n(p.Thickness), n(p:GetBoundingRect().Width), n(p:GetBoundingRect().Height))
        p.Thickness = -20
        print("clamped low", n(p.Thickness), n(p:GetBoundingRect().Width), n(p:GetBoundingRect().Height))
        p.Closed = true
        print("closed two", n(p:GetLength()), #p:GetControlPoints())
        root.Size = UDim2.fromOffset(400, 100)
        print("resized", n(p:GetLength()), ud(p:GetPositionOnCurve(0.5)), rect(p:GetBoundingRect()))
        p.Visible = false
        print("hidden", p.Visible, n(p:GetLength()), ud(p:GetPositionOnCurve(0.5)))

        local q = Instance.new("Path2D")
        q:SetControlPoints({
            Path2DControlPoint.new(UDim2.fromOffset(0, 0), UDim2.fromOffset(0, 0), UDim2.fromOffset(100, 0)),
            Path2DControlPoint.new(UDim2.fromOffset(300, 0), UDim2.fromOffset(-100, 0), UDim2.fromOffset(0, 0)),
            Path2DControlPoint.new(UDim2.fromOffset(300, 100)),
        })
        print("open", n(q:GetLength()), ud(q:GetPositionOnCurve(0.5)), ud(q:GetPositionOnCurve(0.75)), vec(q:GetTangentOnCurve(0.75)))
        q.Closed = true
        print("closed", n(q:GetLength()), rect(q:GetBoundingRect()))
        q.Closed = false

        local r = Instance.new("Path2D")
        r.Thickness = 0
        r:SetControlPoints({
            Path2DControlPoint.new(UDim2.fromOffset(0, 0), UDim2.fromOffset(0, 0), UDim2.fromOffset(0, 100)),
            Path2DControlPoint.new(UDim2.fromOffset(100, 0), UDim2.fromOffset(0, 100), UDim2.fromOffset(0, 0)),
        })
        print("arch", vec(r:GetTangentOnCurve(0)), vec(r:GetTangentOnCurve(0.5)), vec(r:GetTangentOnCurve(1)))
        print("arch arc", ud(r:GetPositionOnCurve(0.5)), ud(r:GetPositionOnCurveArcLength(0.5)), vec(r:GetTangentOnCurveArcLength(0.5)))
        print("arch length", n(r:GetLength()), rect(r:GetBoundingRect()))
        print("bad t", pcall(function() return r:GetPositionOnCurve("x") end))
        "#,
        0,
        &[
            "linear 0.25,0,0,0 0.5,0,0,0 1,0,0,0",
            "linear length 200 200,0",
            "linear arc 0.5,0,0,0 200,0",
            "linear rect -0.5,-0.5,200.5,0.5",
            "thick rect 210 10",
            "clamped high 100 300 100",
            "clamped low 0 200 0",
            "closed two 200 2",
            "resized 400 0.5,0,0,0 0,0,400,0",
            "hidden false 400 0.5,0,0,0",
            "open 400 0,300,0,0 0,300,0,50 0,300",
            "closed 716.23 -0.5,-0.5,300.5,100.5",
            "arch 0,300 150,0 0,-300",
            "arch arc 0,50,0,75 0,50,0,75 150,0",
            "arch length 200 0,0,100,75",
            "bad t false invalid argument #1 to 'GetPositionOnCurve' (number expected, got string)",
        ],
    );
}

#[test]
fn arc_distance_inverts_nonuniform_speed() {
    expect(
        r#"
        local p = Instance.new("Path2D")
        p:SetControlPoints({
            Path2DControlPoint.new(UDim2.fromOffset(0, 0)),
            Path2DControlPoint.new(UDim2.fromOffset(128, 0), UDim2.fromOffset(-128, 0), UDim2.fromOffset(0, 0)),
        })
        -- x(t) = 128t^3. Distance fraction 1/8 corresponds to t = 1/2.
        print(p:GetPositionOnCurveArcLength(0.125).X.Offset, p:GetTangentOnCurveArcLength(0.125).X)
        local point, offset = Path2DControlPoint.new, UDim2.fromOffset
        p:SetControlPoints({
            point(offset(0, 0), offset(0, 0), offset(0, 120)),
            point(offset(120, 0), offset(0, 120), offset(0, 0)),
        })
        assert(p:GetPositionOnCurveArcLength(0.5) == offset(60, 90))
        "#,
        0,
        &["16 96"],
    );
}
