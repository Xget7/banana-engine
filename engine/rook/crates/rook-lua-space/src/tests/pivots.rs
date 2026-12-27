use crate::tests::*;

/// Doors that swing by `SetPrimaryPartCFrame(GetPrimaryPartCFrame() * r)`
/// every frame (a 61k-part place's) used to balloon and vanish: rounding error in
/// the rotation tripled with each move until parts were orthonormalized.
#[test]
fn repeated_model_moves_keep_parts_rigid() {
    expect(
        r#"
        local m = Instance.new("Model")
        local door = Instance.new("Part")
        door.Anchored = true
        door.CFrame = CFrame.new(-837.6, 5766.9, 1323.1) * CFrame.Angles(0.3, 1.47, -0.2)
        door.Parent = m
        local hinge = door:Clone()
        hinge.CFrame = door.CFrame * CFrame.new(2, 0, 0)
        hinge.Parent = m
        m.PrimaryPart = door
        m.Parent = workspace
        for _ = 1, 600 do
            m:SetPrimaryPartCFrame(m:GetPrimaryPartCFrame() * CFrame.Angles(0, math.rad(-6), 0))
        end
        local function scale(p) return math.round(p.CFrame.RightVector.Magnitude * 1e4) / 1e4 end
        print(scale(door), scale(hinge), math.round((door.Position - hinge.Position).Magnitude * 10) / 10)
        "#,
        0,
        &["1 1 2"],
    );
}

#[test]
fn a_model_turned_in_place_a_thousand_times_stays_there() {
    expect(
        r#"
        local m = Instance.new("Model")
        for i = 1, 2 do
            local p = Instance.new("Part")
            p.Anchored = true
            p.CFrame = CFrame.new(3 * i, 500, i) * CFrame.Angles(0.3 * i, 0.7, 0.2)
            p.Parent = m
        end
        m.PrimaryPart = m:GetChildren()[1]
        m.Parent = workspace
        for _ = 1, 1000 do m:PivotTo(m:GetPivot() * CFrame.Angles(0, 0.1, 0)) end
        print((m:GetPivot().Position - Vector3.new(3, 500, 1)).Magnitude < 0.05)
        "#,
        0,
        &["true"],
    );
}

/// Doors that turn every part about `GetModelCFrame()` swing about the
/// bounding box center (turned to the primary part), not the primary part
/// itself: an invisible part beside the hinge pulls it there.
#[test]
fn model_cframe_is_the_bounding_box() {
    expect(
        r#"
        local m = Instance.new("Model")
        local door = Instance.new("Part")
        door.Size = Vector3.new(0.6, 7.7, 5)
        door.CFrame = CFrame.new(10, 5, 0) * CFrame.Angles(0, math.rad(30), 0)
        door.Parent = m
        local stabilizer = Instance.new("Part")
        stabilizer.Size = Vector3.new(0.6, 8, 5)
        stabilizer.CFrame = door.CFrame * CFrame.new(0, 0.15, 4)
        stabilizer.Parent = m
        m.PrimaryPart = door
        local box, size = m:GetBoundingBox()
        local p = door.CFrame:ToObjectSpace(m:GetModelCFrame())
        local function r(v) return math.round(v * 100) / 100 end
        print(m:GetModelCFrame() == box, r(p.X), r(p.Y), r(p.Z), r(size.X), r(size.Y), r(size.Z))
        "#,
        0,
        &["true 0 0.15 2 0.6 8 9"],
    );
}

/// Without a primary part the box turns with the saved pivot, so a light
/// spun about `GetModelCFrame()`'s X axis turns about the pivot's.
#[test]
fn model_cframe_turns_with_the_pivot() {
    expect(
        r#"
        local m = Instance.new("Model")
        local p = Instance.new("Part")
        p.Size = Vector3.new(1, 2, 3)
        p.Parent = m
        m.WorldPivot = CFrame.new(5, 0, 0) * CFrame.Angles(0, 0, math.rad(90))
        local c = m:GetModelCFrame()
        local function r(v) return math.round(v * 100) / 100 end
        print(r(c.XVector.Y), r(c.Position.X))
        "#,
        0,
        &["1 0"],
    );
}

/// An Attachment's Position, Orientation and World views read and set its
/// CFrame, under its part.
#[test]
fn attachment_views_of_cframe() {
    expect(
        "local p = Instance.new('Part') p.Position = Vector3.new(10, 0, 0) \
         local a = Instance.new('Attachment', p) a.Position = Vector3.new(0, 2, 0) \
         print(a.CFrame.Position, a.WorldPosition) \
         a.Orientation = Vector3.new(0, 90, 0) \
         print(math.round(a.Axis.Z), math.round(a.WorldAxis.Z)) \
         a.WorldPosition = Vector3.new(0, 0, 0) \
         print(a.Position)",
        0,
        &["0, 2, 0 10, 2, 0", "-1 -1", "-10, 0, 0"],
    );
}

#[test]
fn a_bone_reports_where_its_chain_puts_it() {
    expect(
        "local p = Instance.new('Part') p.Position = Vector3.new(10, 0, 0) \
         local a = Instance.new('Bone', p) a.Position = Vector3.new(0, 2, 0) \
         local b = Instance.new('Bone', a) b.Position = Vector3.new(0, 3, 0) \
         print(b.WorldPosition, b.TransformedWorldCFrame.Position) \
         a.Transform = CFrame.new(1, 0, 0) \
         print(b.WorldPosition, b.TransformedWorldCFrame.Position) \
         local s = game:GetService('AssetService') local e = s:CreateEditableMesh() \
         local v = {} for i, q in {Vector3.zero, Vector3.xAxis, Vector3.yAxis, Vector3.zAxis} do v[i] = e:AddVertex(q) end \
         e:AddTriangle(v[1], v[3], v[2]) e:AddTriangle(v[1], v[2], v[4]) e:AddTriangle(v[1], v[4], v[3]) e:AddTriangle(v[2], v[3], v[4]) \
         local m = s:CreateMeshPartAsync(Content.fromObject(e)) m.Size = m.MeshSize * 2 a.Parent = m \
         print(b.TransformedWorldCFrame.Position)",
        0,
        &["10, 5, 0 10, 5, 0", "10, 5, 0 11, 5, 0", "2, 10, 0"],
    );
}

#[test]
fn model_scale_to_scales_about_the_pivot() {
    expect(
        r#"
        local m = Instance.new("Model")
        local a = Instance.new("Part")
        a.Size = Vector3.new(2, 2, 2)
        a.CFrame = CFrame.new(0, 0, 0)
        a.Parent = m
        local b = Instance.new("Part")
        b.Size = Vector3.new(2, 4, 2)
        b.CFrame = CFrame.new(10, 0, 0)
        b.Parent = m
        local at = Instance.new("Attachment")
        at.Position = Vector3.new(0, 1, 0)
        at.Parent = b
        m.PrimaryPart = a
        m.Parent = workspace
        print(m:GetScale())
        m:ScaleTo(0.5)
        print(m:GetScale(), a.Size, b.Size, b.Position, at.Position)
        m:ScaleTo(1)
        print(m:GetScale(), b.Size, b.Position)
        print(pcall(m.ScaleTo, m, 0))
        m:ScaleTo(0 / 0)
        print(m:GetScale(), b.Size)
        "#,
        0,
        &[
            "1",
            "0.5 1, 1, 1 1, 2, 1 5, 0, 0 0, 0.5, 0",
            "1 2, 4, 2 10, 0, 0",
            "false Only positive non-zero scale values are allowed.",
            "1 2, 4, 2",
        ],
    );
}

/// What `ScaleTo` scales, as measured in Studio 0.748 on the same model: a
/// primitive mesh keeps its `Scale` (its part's size scales it already) and
/// a file mesh's scales; every mesh's offset, the PrimaryPart's pivot
/// offset (so the pivot is at 1, 0, 0), a weld constraint's offset and a
/// nested model's pivot and `Scale` scale too.
#[test]
fn model_scale_to_scales_meshes_welds_and_inner_models() {
    expect(
        r#"
        local m = Instance.new("Model")
        local a = Instance.new("Part")
        a.Anchored = true
        a.Size = Vector3.new(2, 2, 2)
        a.PivotOffset = CFrame.new(1, 0, 0)
        a.Parent = m
        local b = Instance.new("Part")
        b.Size = Vector3.new(2, 2, 2)
        b.CFrame = CFrame.new(10, 0, 0)
        b.Parent = m
        local sphere = Instance.new("SpecialMesh")
        sphere.MeshType = Enum.MeshType.Sphere
        sphere.Offset = Vector3.new(0, 1, 0)
        sphere.Parent = a
        local block = Instance.new("BlockMesh")
        block.Parent = b
        local file = Instance.new("SpecialMesh")
        file.MeshType = Enum.MeshType.FileMesh
        file.Parent = b
        local weld = Instance.new("WeldConstraint")
        weld.Part0, weld.Part1 = a, b
        weld.Parent = a
        local inner = Instance.new("Model")
        inner.WorldPivot = CFrame.new(10, 4, 0)
        inner.Parent = m
        m.PrimaryPart = a
        m.Parent = workspace
        m:ScaleTo(2)
        print(b.Position, a.PivotOffset.Position)
        print(sphere.Scale, sphere.Offset, block.Scale, file.Scale)
        print(inner.WorldPivot.Position, inner:GetScale())
        task.wait()
        print(b.Position)
        "#,
        1,
        &[
            "19, 0, 0 2, 0, 0",
            "1, 1, 1 0, 2, 0 1, 1, 1 2, 2, 2",
            "19, 8, 0 2",
            "19, 0, 0",
        ],
    );
}

/// The lengths, distances and speeds `ScaleTo(2)` doubled in Studio 0.748,
/// a Humanoid's `JumpPower` (50 to 70.71), and what it left: a
/// BillboardGui's `Size` and a light's `Range`.
#[test]
fn model_scale_to_scales_lengths_inside() {
    expect(
        r#"
        local m = Instance.new("Model")
        local a = Instance.new("Part")
        a.Anchored = true
        a.Parent = m
        local function add(class, props)
            local i = Instance.new(class)
            for k, v in props do
                i[k] = v
            end
            i.Parent = a
            return i
        end
        local rope = add("RopeConstraint", { Length = 5, Thickness = 0.25 })
        local rod = add("RodConstraint", { Length = 4, Thickness = 0.5 })
        local spring = add("SpringConstraint", { FreeLength = 1, Radius = 0.5, MinLength = 1, MaxLength = 5 })
        local prism = add("PrismaticConstraint", { UpperLimit = 5, LowerLimit = -1 })
        local emitter = add("ParticleEmitter", {
            Size = NumberSequence.new(1, 3),
            Speed = NumberRange.new(5, 10),
            Acceleration = Vector3.new(0, -2, 0),
        })
        local fire = add("Fire", { Size = 5 })
        local beam = add("Beam", { Width0 = 1, Width1 = 2, CurveSize0 = 3 })
        local trail = add("Trail", { MaxLength = 4 })
        local texture = add("Texture", { StudsPerTileU = 2, StudsPerTileV = 3 })
        local sound = add("Sound", { RollOffMinDistance = 10, RollOffMaxDistance = 100 })
        local gui = add("BillboardGui", { StudsOffset = Vector3.new(0, 2, 0), MaxDistance = 50, Size = UDim2.fromOffset(100, 50) })
        local light = add("PointLight", { Range = 8 })
        local humanoid = Instance.new("Humanoid")
        humanoid.HipHeight, humanoid.WalkSpeed, humanoid.JumpHeight, humanoid.JumpPower = 2, 16, 7.2, 50
        humanoid.Parent = m
        m.PrimaryPart = a
        m.Parent = workspace
        m:ScaleTo(2)
        print(rope.Length, rope.Thickness, rod.Length, rod.Thickness)
        print(spring.FreeLength, spring.Radius, spring.MinLength, spring.MaxLength)
        print(prism.UpperLimit, prism.LowerLimit)
        local size = emitter.Size.Keypoints
        print(size[1].Value, size[2].Value, emitter.Speed.Min, emitter.Speed.Max, emitter.Acceleration)
        print(fire.Size, beam.Width0, beam.Width1, beam.CurveSize0, trail.MaxLength)
        print(texture.StudsPerTileU, texture.StudsPerTileV, sound.RollOffMinDistance, sound.RollOffMaxDistance)
        print(gui.StudsOffset, gui.MaxDistance, gui.Size, light.Range)
        print(humanoid.HipHeight, humanoid.WalkSpeed, string.format("%.1f %.2f", humanoid.JumpHeight, humanoid.JumpPower))
        "#,
        0,
        &[
            "10 0.5 8 1",
            "2 1 2 10",
            "10 -2",
            "2 6 10 20 0, -4, 0",
            "10 2 4 6 8",
            "4 6 20 200",
            "0, 4, 0 100 {0, 100}, {0, 50} 8",
            "4 32 14.4 70.71",
        ],
    );
}

#[test]
fn bulk_move_to_moves_each_part() {
    expect(
        r#"
        local a, b = Instance.new("Part"), Instance.new("Part")
        a.Anchored, b.Anchored = true, true
        a.Parent, b.Parent = workspace, workspace
        workspace:BulkMoveTo({ a, b }, { CFrame.new(1, 2, 3), CFrame.new(4, 5, 6) }, Enum.BulkMoveMode.FireCFrameChanged)
        print(a.Position, b.Position)
        print(pcall(workspace.BulkMoveTo, workspace, { a, b }, { CFrame.new() }))
        print(pcall(workspace.BulkMoveTo, workspace, { Instance.new("Folder") }, { Vector3.zero }))
        print(pcall(workspace.BulkMoveTo, workspace, { a }, { Vector3.zero }))
        print(pcall(workspace.BulkMoveTo, workspace, { 1, 2 }, { CFrame.new() }))
        print(pcall(workspace.BulkMoveTo, workspace, { a }, { CFrame.new() }, "bad"))
        "#,
        0,
        &[
            "1, 2, 3 4, 5, 6",
            "false Length of part list (2) and length of CFrame list (1) do not match.",
            "false Can only call BulkMoveTo on BaseParts, partList[1] is a Folder.",
            "false CFrame list must only contain CFrames, cframeList[1] is a Vector3.",
            "false Unable to cast value to Object",
            "false Unable to cast string to BulkMoveMode",
        ],
    );
}

/// A part and a bone's Transform keep a rotation whose axes are unit and
/// square to within 1e-5, a joint to within about 5e-7, and clean any other;
/// an attachment always rebuilds its back axis; pivots keep what they're
/// given (Observed: Studio 0.751).
#[test]
fn rotations_are_cleaned_as_studio_stores_them() {
    expect(
        r#"
        local function rows(c)
            local parts = {}
            for i, x in { c:GetComponents() } do parts[i] = string.format("%.9g", x) end
            return table.concat(parts, ",", 4)
        end
        local function long(e) return CFrame.new(0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1 + e) end
        local part = Instance.new("Part")
        part.Anchored = true
        part.Parent = workspace
        local weld, bone = Instance.new("Weld"), Instance.new("Bone")
        local function kept(object, name, e)
            object[name] = long(e)
            return rows(object[name]) == rows(long(e))
        end
        print(kept(part, "CFrame", 4.8e-6), kept(part, "CFrame", 5.2e-6))
        print(kept(bone, "Transform", 4.6e-6), kept(bone, "Transform", 5.6e-6))
        print(kept(weld, "C0", 2e-7), kept(weld, "C0", 3e-7), kept(weld, "C1", 3e-7))
        print(kept(bone, "CFrame", 2e-7), kept(part, "PivotOffset", 1e-3))
        part.PivotOffset = CFrame.identity
        local turn = CFrame.Angles(0.4, 0.3, 0.2)
        part.CFrame = turn
        print(rows(part.CFrame) == rows(turn))
        part:PivotTo(turn)
        print(rows(part.CFrame) == rows(turn))
        print(rows(turn:Orthonormalize()))
        bone.CFrame = turn
        print(rows(bone.CFrame))
        part.CFrame = CFrame.new(0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, -1.001)
        print(rows(part.CFrame))
        part.CFrame = CFrame.new(1, 2, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0)
        print(rows(part.CFrame), part.Position)
        print(rows(CFrame.Angles(0, 0.7854, 0)))
        "#,
        0,
        &[
            "true false",
            "true false",
            "true false false",
            "false true",
            "true",
            "true",
            "0.936293423,-0.18979606,0.295520186,0.295773596,0.879838109,-0.372025579,-0.189400941,0.435732186,0.879923165",
            "0.936293423,-0.18979606,0.295520246,0.295773596,0.879838109,-0.372025609,-0.189400941,0.435732186,0.879923284",
            "1,0,0,0,1,0,0,0,-1",
            "1,0,0,0,1,0,0,0,1 1, 2, 3",
            "0.707105517,-0,0.70710808,0,1,-0,-0.70710808,0,0.707105517",
        ],
    );
}

#[test]
fn joints_and_bones_store_nan_for_a_rotation_that_cannot_be_cleaned() {
    expect(
        r#"
        local function rows(c)
            local parts = {}
            for i, x in { c:GetComponents() } do parts[i] = if x ~= x then "nan" else string.format("%.9g", x) end
            return table.concat(parts, ",", 4)
        end
        local flat = CFrame.new(0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 1)
        local zero = CFrame.new(1, 2, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0)
        for _, at in { { "Weld", "C0" }, { "Weld", "C1" }, { "Motor6D", "C0" }, { "Bone", "Transform" } } do
            local object = Instance.new(at[1])
            object[at[2]] = flat
            print(rows(object[at[2]]))
            object[at[2]] = zero
            print(rows(object[at[2]]), object[at[2]].Position)
        end
        "#,
        0,
        &[
            "1,nan,nan,0,nan,nan,0,nan,nan",
            "nan,nan,nan,nan,nan,nan,nan,nan,nan 1, 2, 3",
        ]
        .repeat(4),
    );
}

#[test]
fn a_motor_transform_reads_back_through_a_quaternion() {
    expect(
        r#"
        local motor = Instance.new("Motor6D")
        local function stored(...)
            motor.Transform = CFrame.new(1, 2, 3, ...)
            local parts = {}
            for i, x in { motor.Transform:GetComponents() } do parts[i] = string.format("%.9g", x) end
            print(table.concat(parts, ","))
        end
        stored(1, 0, 0, 0, 1, 0, 0, 0, 1 + 5.6e-6)
        stored(1, 2e-7, 0, 0, 1, 0, 0, 0, 1)
        stored(1, 1.1e-5, 0, 0, 1, 0, 0, 0, 1)
        stored(1, 1, 0, 0, 0, 0, 0, 0, 1)
        stored(0, 0, 0, 0, 0, 0, 0, 0, 0)
        "#,
        0,
        &[
            "1,2,3,1,0,0,0,1,0,0,0,1",
            "1,2,3,1,1.00000001e-07,0,-1.00000001e-07,1,-0,-0,0,1",
            "1,2,3,1,5.50000004e-06,0,-5.50000004e-06,1,-0,-0,0,1",
            "1,2,3,0.800000012,0.600000024,0,-0.600000024,0.800000012,-0,-0,0,1",
            "1,2,3,-1,0,0,0,-1,0,0,0,1",
        ],
    );
}

#[test]
fn a_joint_with_a_nan_rotation_leaves_its_part_nowhere() {
    expect(
        r#"
        local a, b = Instance.new("Part"), Instance.new("Part")
        a.Anchored = true
        a.CFrame, b.CFrame = CFrame.new(0, 10, 0), CFrame.new(0, 14, 0)
        a.Parent, b.Parent = workspace, workspace
        for _, class in { "Weld", "Motor6D" } do
            local joint = Instance.new(class)
            joint.Part0, joint.Part1 = a, b
            joint.C0 = CFrame.new(0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)
            joint.Parent = a
            a.CFrame += Vector3.new(1, 0, 0)
            task.wait()
            print(b.CFrame)
            joint:Destroy()
        end
        "#,
        4,
        &[
            "NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN",
            "NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN, NAN",
        ],
    );
}

#[test]
fn to_axis_angle_turns_the_short_way() {
    let out = crate::tests::run(
        r#"
        local axis, angle = CFrame.Angles(math.rad(215), 0, 0):ToAxisAngle()
        print(string.format("%.2f %.2f", axis.X, math.deg(angle)))
        "#,
        1,
    );
    assert_eq!(out, ["-1.00 145.00"]);
}

#[test]
fn world_pivot_reads_the_box_pivot_while_none_is_stored() {
    expect(
        r#"
        local m = Instance.new("Model")
        local p = Instance.new("Part")
        p.Position = Vector3.new(10, 5, 0)
        p.Parent = m
        print(m.WorldPivot.Position, m.WorldPivot == m:GetPivot())
        "#,
        0,
        &["10, 5, 0 true"],
    );
}

#[test]
fn pivot_to_stores_the_target_of_a_model_without_a_primary_part() {
    expect(
        r#"
        local m = Instance.new("Model")
        local p = Instance.new("Part")
        p.Anchored = true
        p.Parent = m
        m.Parent = workspace
        local target = CFrame.new(1, 20, 3) * CFrame.Angles(0, 1, 0)
        m:PivotTo(target)
        print(m:GetPivot() == target, m.WorldPivot == target)
        p.Position += Vector3.new(0, 10, 0)
        local q = p:Clone()
        q.Position = Vector3.new(50, 0, 0)
        q.Parent = m
        print(m:GetPivot() == target)
        "#,
        0,
        &["true true", "true"],
    );
}

#[test]
fn translate_by_leaves_a_stored_pivot_and_move_to_measures_from_it() {
    expect(
        r#"
        local m = Instance.new("Model")
        local p = Instance.new("Part")
        p.Anchored = true
        p.Position = Vector3.new(0, 100, 0)
        p.Parent = m
        m.Parent = workspace
        m.WorldPivot = CFrame.new(0, 90, 0)
        m:TranslateBy(Vector3.new(0, 5, 0))
        print(p.Position, m.WorldPivot.Position)
        m:MoveTo(Vector3.new(30, 200, 0))
        print(p.Position, m.WorldPivot.Position)
        local fresh = Instance.new("Model")
        local q = p:Clone()
        q.Position = Vector3.new(0, 100, 0)
        q.Parent = fresh
        fresh.Parent = workspace
        fresh:MoveTo(Vector3.new(30, 200, 0))
        print(q.Position, fresh.WorldPivot.Position)
        fresh:MoveTo(Vector3.new(40, 200, 0))
        print(q.Position, fresh.WorldPivot.Position)
        "#,
        0,
        &[
            "0, 105, 0 0, 90, 0",
            "30, 215, 0 30, 200, 0",
            "30, 200, 0 60, 300, 0",
            "10, 100, 0 40, 200, 0",
        ],
    );
}

#[test]
fn an_empty_model_has_its_box_at_its_pivot() {
    expect(
        r#"
        local m = Instance.new("Model")
        m:PivotTo(CFrame.new(1, 2, 3))
        local box, size = m:GetBoundingBox()
        print(box.Position, size)
        "#,
        0,
        &["1, 2, 3 0, 0, 0"],
    );
}

#[test]
fn a_model_without_a_stored_pivot_keeps_the_turn_of_its_widest_part_until_it_gains_or_loses_a_descendant()
 {
    expect(
        r#"
        local function part(m, size, yaw)
            local p = Instance.new("Part")
            p.Anchored = true
            p.Size = size
            p.CFrame = CFrame.Angles(0, math.rad(yaw), 0)
            p.Parent = m
            return p
        end
        local function turn(m) return math.round(math.deg(select(2, m:GetPivot():ToOrientation()))) end
        local m = Instance.new("Model")
        local tall = part(m, Vector3.new(2, 10, 2), 30)
        part(m, Vector3.new(6, 1, 6), 10)
        print(turn(m))
        tall.Size = Vector3.new(20, 1, 20)
        print(turn(m))
        Instance.new("Folder").Parent = m
        print(turn(m))
        local tied = Instance.new("Model")
        part(tied, Vector3.new(4, 4, 4), 20)
        part(tied, Vector3.new(4, 4, 4), 70)
        print(turn(tied))
        "#,
        0,
        &["10", "10", "30", "20"],
    );
}
