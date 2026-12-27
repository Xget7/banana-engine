use crate::interface_area::INTERFACE;
use crate::tests::*;

#[test]
fn path2d_control_points_methods_and_failures() {
    expect(
        r#"
        local p = Instance.new("Path2D")
        print("defaults", p.ClassName, p:IsA("GuiBase"), p.Closed, p.Thickness, p.Visible, p.ZIndex, p.Color3)
        print("empty", p:GetMaxControlPoints(), #p:GetControlPoints(), p:GetLength() == 0)
        local r = p:GetBoundingRect()
        print("empty rect", r.Min.X == -3.4028234663852886e38, r.Min.Y == r.Min.X, r.Max.X == 3.4028234663852886e38, r.Max.Y == r.Max.X)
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
        print("bad update", pcall(function() p:UpdateControlPoint(5, c) end))
        print("bad remove", pcall(function() p:RemoveControlPoint(5) end))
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
        print("select", pcall(function() p.SelectedControlPointData = a end))
        "#,
        0,
        &[
            "defaults Path2D true false 1 true 1 0, 0, 0",
            "empty 100 0 true",
            "empty rect true true true true",
            "empty pos false Path2D:GetPositionOnCurve() attempting to query with zero segments",
            "empty tangent false Path2D:GetTangentOnCurve() attempting to query with zero segments",
            "empty arc false Path2D:GetPositionOnCurveArcLength() attempting to query with zero segments",
            "empty arc tangent false Path2D:GetTangentOnCurveArcLength() attempting to query with zero segments",
            "missing point false Path2D:GetControlPoint() at index 1 access out of bounds",
            "set true 2 1",
            "first {0, 0}, {0, 0} {0, 0}, {0, 0} {0, 0}, {0, 0} true",
            "second 300 0 -100 0",
            "bad set arg false Unable to cast string to Array",
            "bad set entry false Variant cast failed",
            "bad get false Path2D:GetControlPoint() at index 0 access out of bounds",
            "bad insert point false Unable to cast double to Path2DControlPoint",
            "bad update point false Unable to cast string to Path2DControlPoint",
            "unchanged 2 1",
            "insert 3 0 100 2",
            "update 300 80 3",
            "remove 2 0 80 4",
            "WARN Path2D:InsertControlPoint index out of bounds",
            "bad update false Path2D:UpdateControlPoint() at index 5 access out of bounds",
            "bad remove false Path2D:RemoveControlPoint() at index 5 access out of bounds",
            "warned 2 4",
            "WARN Path2D:SetControlPoints cannot have more than 100 control points",
            "limit 2 4",
            "max 100 100",
            "WARN Path2D:InsertControlPoint cannot have more than 100 control points",
            "max insert 100",
            "clear 0",
            "wrong class false GetControlPoints is not a valid member of Frame \"Frame\"",
            "dot false Expected ':' not '.' calling member function GetControlPoints",
            "selected false The current thread cannot read 'SelectedControlPointData' (lacking capability RobloxScript)",
            "select false The current thread cannot write 'SelectedControlPointData' (lacking capability RobloxScript)",
        ],
    );
}

#[test]
fn path2d_position_converts_to_scale_in_sized_parent() {
    // Studio 0.751.0.7511598 returns GetPositionOnCurve as pure scale
    // UDim2s in a 400x200 Frame, even for offset control points
    // (harness out/relay-coverage/cycle14/validation/run1/studio/pure.txt
    // and cycle14/run1/studio/path.txt). A zero-size Frame keeps the UDim
    // components (cycle12/run1/studio/curve.txt).
    expect(
        r#"
        local f = Instance.new("Frame")
        f.Size = UDim2.fromOffset(400, 200)
        local p = Instance.new("Path2D")
        p.Parent = f
        local point, offset = Path2DControlPoint.new, UDim2.fromOffset
        local function n(v) return math.round(v * 1000) end
        local function pos(t)
            local u = p:GetPositionOnCurve(t)
            return n(u.X.Scale) .. "," .. u.X.Offset .. "," .. n(u.Y.Scale) .. "," .. u.Y.Offset
        end
        p:SetControlPoints({ point(offset(10, -10)), point(offset(60, 40)) })
        print("line", pos(0), pos(0.25), pos(0.5), pos(0.75), pos(1))
        p:SetControlPoints({
            point(offset(10, -10), UDim2.new(), UDim2.fromScale(0.25, 0.25)),
            point(offset(60, 40)),
        })
        print("quad", pos(0.25), pos(0.5), pos(0.75))
        f.Size = UDim2.fromOffset(0, 0)
        p:SetControlPoints({ point(offset(10, -10)), point(offset(60, 40)) })
        print("zero", pos(0), pos(0.5))
        "#,
        0,
        &[
            "line 25,0,-50,0 56,0,13,0 87,0,75,0 119,0,138,0 150,0,200,0",
            "quad 127,0,59,0 181,0,138,0 189,0,184,0",
            "zero 0,10,0,-10 0,35,0,15",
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
    assert_eq!(rt.world().area[INTERFACE].paths.get(id).len(), 2);
    rt.world_mut().forget_keeping_scripts(id);
    assert!(rt.world().area[INTERFACE].paths.get(id).is_empty());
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
        q.Parent = root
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
        r.Parent = root
        r.Thickness = 0
        r:SetControlPoints({
            Path2DControlPoint.new(UDim2.fromOffset(0, 0), UDim2.fromOffset(0, 0), UDim2.fromOffset(0, 100)),
            Path2DControlPoint.new(UDim2.fromOffset(100, 0), UDim2.fromOffset(0, 100), UDim2.fromOffset(0, 0)),
        })
        print("arch", vec(r:GetTangentOnCurve(0)), vec(r:GetTangentOnCurve(0.5)), vec(r:GetTangentOnCurve(1)))
        print("arch arc", ud(r:GetPositionOnCurve(0.5)), ud(r:GetPositionOnCurveArcLength(0.5)), vec(r:GetTangentOnCurveArcLength(0.5)))
        print("arch length", n(r:GetLength()), rect(r:GetBoundingRect()))
        print("rounded", q:GetControlPoint(0.5).Position.X.Offset, q:GetControlPoint(1.6).Position.X.Offset)
        local u = Instance.new("Path2D")
        u:SetControlPoints({
            Path2DControlPoint.new(UDim2.fromOffset(0, 0)),
            Path2DControlPoint.new(UDim2.fromOffset(100, 0)),
        })
        print("detached", pcall(function() return u:GetPositionOnCurve(0.25) end))
        print("detached length", pcall(function() return u:GetLength() end))
        print("bad t", pcall(function() return r:GetPositionOnCurve("x") end))
        "#,
        0,
        &[
            "linear 0.25,0,0,0 0.5,0,0,0 1,0,0,0",
            "linear length 200 200,0",
            "linear arc 0.5,0,0,0 200,0",
            "linear rect -1,-1,201,1",
            "thick rect 211 11",
            "clamped high 100 301 101",
            "clamped low 0 200 0",
            "closed two 200 2",
            "resized 400 0.5,0,0,0 0,0,400,0",
            "hidden false 400 0.5,0,0,0",
            "open 400 0.75,0,0,0 0.75,0,0.5,0 0,100",
            "closed 716.23 -1,-1,301,101",
            "arch 0,300 150,0 0,-300",
            "arch arc 0.13,0,0.75,0 0.13,0,0.75,0 150,0",
            "arch length 200 0,0,100,75",
            "rounded 0 300",
            "detached false Attempting to use Path2D with invalid parent",
            "detached length false Attempting to use Path2D with invalid parent",
            "bad t false Unable to cast string to float",
        ],
    );
}

#[test]
fn arc_distance_inverts_nonuniform_speed() {
    expect(
        r#"
        local p = Instance.new("Path2D")
        p.Parent = Instance.new("Frame")
        p:SetControlPoints({
            Path2DControlPoint.new(UDim2.fromOffset(0, 0)),
            Path2DControlPoint.new(UDim2.fromOffset(128, 0), UDim2.fromOffset(-128, 0), UDim2.fromOffset(0, 0)),
        })
        -- One incoming handle makes the section quadratic: x(t) = 128t^2.
        -- Distance fraction 1/8 is x = 16, so t = sqrt(1/8) and the
        -- tangent is 256t = 90.51.
        local pos = p:GetPositionOnCurveArcLength(0.125)
        local tan = p:GetTangentOnCurveArcLength(0.125)
        print(math.abs(pos.X.Offset - 16) <= 1, math.abs(tan.X - 90.51) < 0.01)
        local point, offset = Path2DControlPoint.new, UDim2.fromOffset
        p:SetControlPoints({
            point(offset(0, 0), offset(0, 0), offset(0, 120)),
            point(offset(120, 0), offset(0, 120), offset(0, 0)),
        })
        assert(p:GetPositionOnCurveArcLength(0.5) == offset(60, 90))
        "#,
        0,
        &["true true"],
    );
}

#[test]
fn arc_distance_on_a_straight_path_is_exact() {
    expect(
        r#"
        local p = Instance.new("Path2D")
        p.Parent = Instance.new("Frame")
        p:SetControlPoints({
            Path2DControlPoint.new(UDim2.fromOffset(0, 0)),
            Path2DControlPoint.new(UDim2.fromOffset(100, 0)),
        })
        for _, t in { -1, 0, 0.25, 0.5, 1, 2 } do
            print(t, p:GetPositionOnCurveArcLength(t).X.Offset)
        end
        "#,
        0,
        &["-1 0", "0 0", "0.25 25", "0.5 50", "1 100", "2 100"],
    );
}

#[test]
fn path2d_length_matches_dense_polyline() {
    expect(
        r#"
        local f = Instance.new("Frame")
        f.Size = UDim2.fromOffset(400, 200)
        local p = Instance.new("Path2D")
        p.Parent = f
        local point, offset = Path2DControlPoint.new, UDim2.fromOffset
        local samples = 2400
        local function polyline()
            local length = 0
            local px, py
            for i = 0, samples do
                local u = p:GetPositionOnCurve(i / samples)
                local x, y = u.X.Scale * 400, u.Y.Scale * 200
                if px then length += math.sqrt((x - px) ^ 2 + (y - py) ^ 2) end
                px, py = x, y
            end
            return length
        end
        local function check(label)
            local measured = p:GetLength()
            local reference = polyline()
            print(label, math.abs(measured - reference) / reference < 1e-4, measured >= reference - 0.01)
        end
        p:SetControlPoints({ point(offset(10, -10)), point(offset(60, 40)) })
        print("line exact", math.abs(p:GetLength() - math.sqrt(50 ^ 2 + 50 ^ 2)) < 1e-3)
        check("line")
        p:SetControlPoints({
            point(offset(10, -10), UDim2.new(), UDim2.new(0.25, 0, 0.25, 0)),
            point(offset(60, 40)),
        })
        check("quadratic")
        p:SetControlPoints({
            point(offset(50, 30), UDim2.new(), UDim2.new(-0.2, 0, -0.2, 0)),
            point(offset(380, 220)),
        })
        check("near cusp")
        p:SetControlPoints({
            point(offset(0, 0), offset(0, 0), offset(100, 100)),
            point(offset(200, 0), offset(-100, 100), offset(0, 0)),
        })
        check("cubic")
        p.Closed = true
        p:SetControlPoints({
            point(offset(0, 0)),
            point(offset(200, 0)),
            point(offset(100, 150)),
        })
        check("closed")
        p.Closed = false
        p:SetControlPoints({
            point(offset(0, 0), offset(0, 0), offset(100, 100)),
            point(offset(200, 0), offset(-100, 100), offset(0, 0)),
        })
        local pts, cum, total = {}, {}, 0
        for i = 0, samples do
            local u = p:GetPositionOnCurve(i / samples)
            pts[i + 1] = { u.X.Scale * 400, u.Y.Scale * 200 }
            if i > 0 then
                local a, b = pts[i], pts[i + 1]
                total += math.sqrt((b[1] - a[1]) ^ 2 + (b[2] - a[2]) ^ 2)
            end
            cum[i + 1] = total
        end
        for _, target in { 0.25, 0.5, 0.75 } do
            local u = p:GetPositionOnCurveArcLength(target)
            local x, y = u.X.Scale * 400, u.Y.Scale * 200
            local best, bestd = 0, math.huge
            for i = 1, #pts do
                local d = math.sqrt((pts[i][1] - x) ^ 2 + (pts[i][2] - y) ^ 2)
                if d < bestd then bestd, best = d, i end
            end
            print("arc", target, math.abs(cum[best] - target * p:GetLength()) < 1, bestd < 1)
        end
        "#,
        0,
        &[
            "line exact true",
            "line true true",
            "quadratic true true",
            "near cusp true true",
            "cubic true true",
            "closed true true",
            "arc 0.25 true true",
            "arc 0.5 true true",
            "arc 0.75 true true",
        ],
    );
}

#[test]
fn one_handle_sections_use_quadratic_curves() {
    expect(
        r#"
        local root = Instance.new("Frame")
        root.Size = UDim2.fromOffset(200, 100)
        local p = Instance.new("Path2D")
        p.Parent = root
        p.Thickness = 0
        local function n(v) return string.format("%g", math.round(v * 100) / 100 + 0) end
        local function ud(u) return n(u.X.Scale * 200 + u.X.Offset) .. "," .. n(u.Y.Scale * 100 + u.Y.Offset) end
        local function vec(v) return n(v.X) .. "," .. n(v.Y) end
        local point, offset = Path2DControlPoint.new, UDim2.fromOffset
        p:SetControlPoints({
            point(offset(0, 0), offset(0, 0), offset(50, 50)),
            point(offset(100, 0)),
        })
        print("out pos", ud(p:GetPositionOnCurve(0.25)), ud(p:GetPositionOnCurve(0.5)), ud(p:GetPositionOnCurve(0.75)))
        local mid = p:GetPositionOnCurve(0.5)
        print("out normalized", mid.X.Offset, mid.Y.Offset)
        print("out tan", vec(p:GetTangentOnCurve(0)), vec(p:GetTangentOnCurve(0.5)), vec(p:GetTangentOnCurve(1)))
        print("out arc", ud(p:GetPositionOnCurveArcLength(0.5)), vec(p:GetTangentOnCurveArcLength(0.5)))
        print("out length", n(p:GetLength()))
        local r = p:GetBoundingRect()
        print("out rect", n(r.Min.X), n(r.Min.Y), n(r.Max.X), n(r.Max.Y))
        p:SetControlPoints({
            point(offset(0, 0)),
            point(offset(100, 0), offset(-50, -50), offset(0, 0)),
        })
        print("in pos", ud(p:GetPositionOnCurve(0.5)), vec(p:GetTangentOnCurve(0)), vec(p:GetTangentOnCurve(1)))
        p:SetControlPoints({
            point(offset(0, 0), offset(0, 0), offset(30, 60)),
            point(offset(100, 0), offset(-30, 60), offset(0, 0)),
        })
        print("cubic pos", ud(p:GetPositionOnCurve(0.5)), vec(p:GetTangentOnCurve(0)), vec(p:GetTangentOnCurve(1)))
        p:SetControlPoints({
            point(offset(0, 0)),
            point(offset(100, 0)),
        })
        print("line pos", ud(p:GetPositionOnCurve(0.5)), vec(p:GetTangentOnCurve(0.5)))
        "#,
        0,
        &[
            "out pos 25,18.75 50,25 75,18.75",
            "out normalized 0 0",
            "out tan 100,100 100,0 100,-100",
            "out arc 50,25 100,0",
            "out length 114.78",
            "out rect 0 0 100 25",
            "in pos 50,-25 100,-100 100,100",
            "cubic pos 50,45 90,180 90,-180",
            "line pos 50,0 100,0",
        ],
    );
}

#[test]
fn arc_length_steps_run_through_folds_and_cusps_like_studio() {
    expect(
        r#"
        local frame = Instance.new("Frame")
        frame.Size = UDim2.fromOffset(400, 200)
        local path = Instance.new("Path2D")
        path.Parent = frame
        local Point, at = Path2DControlPoint.new, UDim2.fromOffset
        local function xy(value, x, y)
            return string.format("%.1f,%.1f", value.X.Scale * x, value.Y.Scale * y)
        end
        local function samples(label, points)
            path:SetControlPoints(points)
            print(label, string.format("%.2f", path:GetLength()))
            for _, t in { 0.1, 0.25, 0.5, 0.75, 0.9, 1 } do
                local tangent = path:GetTangentOnCurveArcLength(t)
                print(t, xy(path:GetPositionOnCurveArcLength(t), 400, 200),
                    string.format("%.0f,%.0f", tangent.X, tangent.Y))
            end
        end
        samples("near-cusp", { Point(at(50, 100), at(0, 0), at(300, 1)), Point(at(150, 100)) })
        samples("cusp", {
            Point(at(50, 100), at(0, 0), at(200, 100)),
            Point(at(250, 100), at(-200, 100), at(0, 0)),
        })
        samples("fold", { Point(at(50, 100), at(0, 0), at(300, 0)), Point(at(150, 100)) })
        "#,
        0,
        &[
            "near-cusp 260.00",
            "0.1 76.0,100.1 555,2",
            "0.25 115.0,100.2 480,2",
            "0.5 180.0,100.4 316,1",
            "0.75 203.0,100.3 -233,-1",
            "0.9 177.2,100.1 -325,-2",
            "1 149.5,100.0 -401,-2",
            "cusp 254.51",
            "0.1 72.6,111.8 506,275",
            "0.25 105.4,131.2 350,229",
            "0.5 150.0,175.0 0,8",
            "0.75 200.5,127.5 380,-239",
            "0.9 228.1,111.4 509,-276",
            "1 599.8,-29.4 1635,-495",
            "fold 250.00",
            "0.1 75.0,100.0 557,0",
            "0.25 112.5,100.0 485,0",
            "0.5 175.0,100.0 332,0",
            "0.75 219.9,100.0 -142,0",
            "0.9 185.8,100.0 -297,0",
            "1 29.9,100.0 -633,0",
        ],
    );
}

#[test]
fn tangents_belong_to_their_own_section() {
    expect(
        r#"
        local frame = Instance.new("Frame")
        frame.Size = UDim2.fromOffset(400, 200)
        local path = Instance.new("Path2D")
        path.Parent = frame
        local Point, at = Path2DControlPoint.new, UDim2.fromOffset
        local function samples(label, points)
            path:SetControlPoints(points)
            for _, t in { 0.1, 0.25, 0.5, 0.75, 0.9, 1 } do
                local u, v = path:GetTangentOnCurve(t), path:GetTangentOnCurveArcLength(t)
                print(label, t, string.format("%.0f,%.0f %.0f,%.0f", u.X, u.Y, v.X, v.Y))
            end
        end
        samples("three", {
            Point(at(20, 20), at(0, 0), at(60, 120)),
            Point(at(200, 60), at(-80, -40), at(80, 40)),
            Point(at(380, 180), at(-20, -140), at(0, 0)),
        })
        samples("corner", { Point(at(20, 20)), Point(at(120, 20)), Point(at(120, 170)) })
        samples("repeated", { Point(at(20, 20)), Point(at(20, 20)), Point(at(120, 20)) })
        "#,
        0,
        &[
            "three 0.1 163,120 167,179",
            "three 0.25 165,-60 167,-65",
            "three 0.5 240,120 239,87",
            "three 0.75 195,45 181,71",
            "three 0.9 125,216 103,283",
            "three 1 60,420 60,420",
            "corner 0.1 100,0 100,0",
            "corner 0.25 100,0 100,0",
            "corner 0.5 0,150 0,150",
            "corner 0.75 0,150 0,150",
            "corner 0.9 0,150 0,150",
            "corner 1 0,150 0,150",
            "repeated 0.1 0,0 100,0",
            "repeated 0.25 0,0 100,0",
            "repeated 0.5 100,0 100,0",
            "repeated 0.75 100,0 100,0",
            "repeated 0.9 100,0 100,0",
            "repeated 1 100,0 100,0",
        ],
    );
}

#[test]
fn lengths_halve_sections_until_two_chords_add_nothing() {
    expect(
        r#"
        local frame = Instance.new("Frame")
        frame.Size = UDim2.fromOffset(400, 200)
        local path = Instance.new("Path2D")
        path.Parent = frame
        local function point(x, y, left, right)
            return Path2DControlPoint.new(
                UDim2.fromOffset(x, y),
                left and UDim2.fromOffset(left[1], left[2]) or UDim2.new(),
                right and UDim2.fromOffset(right[1], right[2]) or UDim2.new()
            )
        end
        local function length(label, a, b)
            path:SetControlPoints({ a, b })
            print(label, math.round(path:GetLength() * 1000) / 1000)
        end
        length("cubic-fold", point(50, 100, nil, { 300, 0 }), point(150, 100, { -200, 0 }))
        length("cubic-line", point(50, 100, nil, { 50, 0 }), point(350, 100, { -50, 0 }))
        length("slanted", point(50, 50, nil, { 200, 100 }), point(150, 100))
        length("zero-speed-start", point(50, 100, nil, { 0.0001, 0 }), point(350, 100, { -100, 80 }))
        length("near-cusp", point(50, 100, nil, { 310, 4 }), point(150, 110))
        length("smooth", point(50, 100, nil, { 60, 80 }), point(350, 100, { -60, -80 }))
        length("end-reversed", point(50, 30, nil, { 20, 0 }), point(380, 220, { 20, 0 }))
        length("end-reversed-far", point(50, 30, nil, { 20, 0 }), point(380, 220, { 60, 0 }))
        path:SetControlPoints({ point(50, 100, nil, { 300, 0 }), point(150, 100, { -200, 0 }) })
        for _, t in { 0.25, 0.5, 1 } do
            local position = path:GetPositionOnCurveArcLength(t)
            local tangent = path:GetTangentOnCurveArcLength(t)
            print(t, math.round(position.X.Scale * 1000) / 1000, math.round(tangent.X))
        end
        "#,
        0,
        &[
            "cubic-fold 100",
            "cubic-line 300",
            "slanted 186.339",
            "zero-speed-start 314.429",
            "near-cusp 270.137",
            "smooth 300",
            "end-reversed 383.3",
            "end-reversed-far 395.233",
            "0.25 0.188 778",
            "0.5 0.25 643",
            "1 0.375 286",
        ],
    );
}

#[test]
fn bounds_use_the_last_layout_once_there_is_one() {
    expect(
        r#"
        local screen = Instance.new("ScreenGui")
        screen.Parent = game:GetService("StarterGui")
        local frame = Instance.new("Frame")
        frame.Position = UDim2.fromOffset(40, 30)
        frame.Size = UDim2.fromOffset(400, 200)
        frame.Parent = screen
        local path = Instance.new("Path2D")
        path.Parent = frame
        path:SetControlPoints({
            Path2DControlPoint.new(UDim2.fromOffset(50, 100)),
            Path2DControlPoint.new(UDim2.fromOffset(350, 100)),
        })
        local function bounds(label)
            local rect = path:GetBoundingRect()
            print(label, rect.Min.X, rect.Min.Y, rect.Max.X, rect.Max.Y)
        end
        bounds("first")
        screen.IgnoreGuiInset = true
        task.wait(0.1)
        local _ = frame.AbsolutePosition
        bounds("ignored")
        frame.Position = UDim2.fromOffset(0, 0)
        bounds("moved-at-once")
        task.wait(0.1)
        local _ = frame.AbsolutePosition
        bounds("moved-later")
        "#,
        30,
        &[
            "first 89 129 391 131",
            "ignored 89 129 391 131",
            "moved-at-once 89 129 391 131",
            "moved-later 49 99 351 101",
        ],
    );
}
