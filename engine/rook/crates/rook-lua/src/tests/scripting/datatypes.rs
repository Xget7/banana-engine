use crate::tests::*;

/// Measured in Studio 0.747: datatype constructors read a number argument
/// that isn't a number, or a string that reads as one, as 0; methods
/// still error.
#[test]
fn constructors_read_non_numbers_as_zero() {
    expect(
        r#"
        print(Color3.new('New Yeller'), Color3.new('0.5', '0.25', ' 1 '))
        print(Color3.new('0x10', '1e-1', 'inf'), Color3.new(true, 1, 1), Color3.new(1, nil, 1))
        print(Color3.fromRGB('abc', 2, 3), Color3.fromHSV(nil, 1, 1))
        print(Vector3.new('abc', 2, 3), Vector3.new(Vector3.one, 2, 3), Vector2.new({}, 2))
        print(Vector3int16.new('a', 2, 3), Vector2int16.new('a', 2))
        print(UDim.new('abc', 2), UDim2.new('abc', 2, 3, 4))
        print(UDim2.fromScale('a', 2), UDim2.fromOffset('a', 2))
        print(CFrame.new('abc', 2, 3), CFrame.new(1, 2, 3, 'a', 0, 0, 1))
        print(pcall(CFrame.Angles, 'a', 0, 0))
        "#,
        0,
        &[
            "0, 0, 0 0.5, 0.25, 1",
            "16, 0.1, inf 0, 1, 1 1, 0, 1",
            "0, 0.00784314, 0.0117647 1, 0, 0",
            "0, 2, 3 0, 2, 3 0, 2",
            "0, 2, 3 0, 2",
            "0, 2 {0, 2}, {3, 4}",
            "{0, 0}, {2, 0} {0, 0}, {0, 2}",
            "0, 2, 3, 1, 0, 0, 0, 1, 0, 0, 0, 1 1, 2, 3, 1, 0, 0, 0, 1, 0, 0, 0, 1",
            "false Unable to cast string to float",
        ],
    );
}

#[test]
fn a_brick_color_made_from_a_color_or_a_wrong_argument() {
    expect(
        r#"
        local function near(r, g, b) return BrickColor.new(Color3.fromRGB(r, g, b)).Number end
        print(near(10, 200, 30), near(0, 0, 128), near(0, 0, 208), near(0, 80, 0))
        print(near(0, 112, 96), near(16, 64, 64), near(0, 64, 64), near(96, 128, 176))
        print(BrickColor.new(Color3.new(0 / 0, 0, 0)).Number, BrickColor.new("21").Number)
        print(BrickColor.new().Number, BrickColor.new(1, 0).Number, BrickColor.new("Bright red", 3).Number)
        local label = Instance.new("TextLabel")
        label.TextColor3 = Color3.fromRGB(10, 200, 30)
        print(label.TextColor.Number)
        for _, wrong in { {}, true, Vector3.zero, BrickColor.new(21) } do
            print(select(2, pcall(function() return BrickColor.new(wrong) end)))
        end
        "#,
        0,
        &[
            "313 303 1010 141",
            "1011 140 140 305",
            "194 21",
            "1003 1004 1020",
            "313",
            "Workspace.Script:11: invalid argument #1 to 'new' (Color3 expected, got table)",
            "Workspace.Script:11: invalid argument #1 to 'new' (Color3 expected, got boolean)",
            "Workspace.Script:11: invalid argument #1 to 'new' (Color3 expected, got Vector3)",
            "Workspace.Script:11: invalid argument #1 to 'new' (Color3 expected, got BrickColor)",
        ],
    );
}

#[test]
fn datatypes() {
    expect(
        r#"
        local v = Vector3.new(1, 2, 3)
        print(v + Vector3.new(1, 1, 1), v * 2, v.Magnitude > 3.7, math.round(v.Unit.Magnitude), typeof(v))
        print(v:Dot(Vector3.xAxis), v:Cross(Vector3.yAxis))
        local cf = CFrame.new(1, 2, 3) * CFrame.Angles(0, math.pi / 2, 0)
        print(cf.Position, (cf * Vector3.new(0, 0, -1)):FuzzyEq(Vector3.new(0, 2, 3), 1e-5))
        print(cf:Inverse() * cf == CFrame.new() or (cf:Inverse() * cf).Position.Magnitude < 1e-5)
        print(Color3.new(1, 0, 0), Color3.fromRGB(255, 128, 0).G)
        print(BrickColor.new("Bright red"), BrickColor.new("Bright red").Number)
        print(UDim2.new(0.5, 10, 1, -5), UDim2.fromScale(1, 1).X.Scale)
        print(Enum.Material.Plastic, Enum.Material.Plastic.Value, Enum.Material.Plastic == Enum.Material.Plastic)
        local p = Instance.new("Part")
        p.Material = "Neon"
        print(p.Material, p.Material == Enum.Material.Neon)
        p.Position = Vector3.new(5, 6, 7)
        print(p.CFrame.Position, p.Position)
        p.BrickColor = BrickColor.new("Really red")
        print(p.BrickColor, p.Color)
        "#,
        0,
        &[
            "2, 3, 4 2, 4, 6 true 1 Vector3",
            "1 -3, 0, 1",
            "1, 2, 3 true",
            "true",
            "1, 0, 0 0.501960813999176",
            "Bright red 21",
            "{0.5, 10}, {1, -5} 1",
            "Enum.Material.Plastic 256 true",
            "Enum.Material.Neon true",
            "5, 6, 7 5, 6, 7",
            "Really red 1, 0, 0",
        ],
    );
}

/// Measured: offsets are cut toward zero, and NaN, infinities and
/// anything past an `i32` read -2147483648 whichever side they're on.
#[test]
fn udim_offsets() {
    expect(
        r#"
        local t = {}
        for _, v in {3.7, -3.7, 2147483647.9, 2147483648, -2147483649, 1e20, -math.huge, 0/0} do
            table.insert(t, UDim.new(0, v).Offset)
        end
        print(table.concat(t, " "), UDim2.new(0, 0, 0, 0/0).Y.Offset, UDim2.fromOffset(0/0, 0).X.Offset)
        "#,
        0,
        &[
            "3 -3 2147483647 -2147483648 -2147483648 -2147483648 -2147483648 -2147483648 -2147483648 -2147483648",
        ],
    );
}

/// Luau's own library lacks these; Roblox adds them (creator-docs utf8).
#[test]
fn utf8_normalizes() {
    assert_eq!(
        run(
            r#"
            print(#utf8.nfcnormalize("e\u{301}"), #utf8.nfdnormalize("\u{e9}"))
            print(utf8.nfcnormalize("e\u{301}") == "\u{e9}")
            "#,
            1
        ),
        ["2 3", "true"]
    );
}

/// Reading a member a datatype doesn't have raises Studio's error, worded
/// its way for the type; real members still read (Studio 0.747,
/// 2026-11-11, every datatype scripts can make).
#[test]
fn datatypes_refuse_members_they_dont_have() {
    expect(
        r#"
        local cf = CFrame.new(1, 2, 3)
        print(cf.X, cf.p.Y, cf.Position.Z, typeof(cf.Inverse))
        print(select(2, pcall(function() return cf.ClassName end)))
        print(select(2, pcall(function() return cf[1] end)))
        print(select(2, pcall(function() return Color3.new().ClassName end)))
        print(select(2, pcall(function() return UDim.new().ClassName end)))
        print(select(2, pcall(function() return UDim.new()[1] end)))
        print(select(2, pcall(function() return Enum.Material.Plastic.ClassName end)))
        print(select(2, pcall(function() return Enum.Material.ClassName end)))
        print(select(2, pcall(function() return Faces.new().ClassName end)))
        print(UDim.new(0.5).Scale, Enum.Material.Plastic.Name)
        "#,
        0,
        &[
            "1 2 3 function",
            "ClassName is not a valid member of CFrame",
            "invalid argument #2 (string expected, got number)",
            "ClassName is not a valid member of Color3",
            "'ClassName' is not a valid member of UDim",
            "'1' is not a valid member of UDim",
            "ClassName is not a valid member of \"Enum.Material.Plastic\"",
            "ClassName is not a valid member of \"Enum.Material\"",
            "'ClassName' is not a valid member of Faces",
            "0.5 Plastic",
        ],
    );
}

/// Faces, Axes and PhysicalProperties name themselves to `typeof`, print
/// their members in Studio's order and compare as in Studio 0.747
/// (2026-11-11), and a part's physical properties read back as the same
/// kind.
#[test]
fn faces_axes_and_physical_properties_are_their_own_types() {
    expect(
        r#"
        local part = Instance.new("Part")
        part.CustomPhysicalProperties = PhysicalProperties.new(1, 0.5, 0.25)
        for _, v in {Faces.new(Enum.NormalId.Top), Axes.new(Enum.Axis.X), part.CustomPhysicalProperties} do
            print(typeof(v), tostring(v))
        end
        print(Faces.new(Enum.NormalId.Top) == Faces.new(Enum.NormalId.Top))
        print(tostring(Faces.new(Enum.NormalId.Front, Enum.NormalId.Right, Enum.NormalId.Top)))
        print(tostring(Axes.new(Enum.Axis.Z, Enum.NormalId.Left)), "[" .. tostring(Faces.new()) .. "]")
        "#,
        0,
        &[
            "Faces Top",
            "Axes X",
            "PhysicalProperties 1, 0.5, 0.25, 1, 1, 1",
            "true",
            "Right, Top, Front",
            "X, Z []",
        ],
    );
}

/// Unset custom physical properties read nil, and setting nil unsets them
/// (measured in Studio 0.748).
#[test]
fn custom_physical_properties_unset_is_nil() {
    expect(
        r#"
        local p = Instance.new("Part")
        print(p.CustomPhysicalProperties)
        p.CustomPhysicalProperties = PhysicalProperties.new(1, 0.3, 0.5)
        print(p.CustomPhysicalProperties.Density)
        p.CustomPhysicalProperties = nil
        print(p.CustomPhysicalProperties)
        local q = Instance.new("Part")
        q.CustomPhysicalProperties = p.CustomPhysicalProperties
        print(q.CustomPhysicalProperties)
        "#,
        0,
        &["nil", "1", "nil", "nil"],
    );
}

#[test]
fn orthonormalize_names_itself_when_it_has_no_cframe() {
    expect(
        r#"
        local method = CFrame.new().Orthonormalize
        for _, self in { 5, Vector3.zero } do
            print(select(2, pcall(method, self)))
        end
        "#,
        0,
        &[
            "invalid argument #1 to 'Orthonormalize' (CFrame expected, got number)",
            "invalid argument #1 to 'Orthonormalize' (CFrame expected, got Vector3)",
        ],
    );
}

#[test]
fn axes_and_faces_read_their_members_as_booleans() {
    expect(
        r#"
        local function row(v, ...) local out = {} for _, name in { ... } do out[#out + 1] = tostring(v[name]) end return table.concat(out, " ") end
        local function axes(...) return row(Axes.new(...), "X", "Y", "Z", "Top", "Bottom", "Left", "Right", "Back", "Front") end
        local function faces(...) return row(Faces.new(...), "Top", "Bottom", "Left", "Right", "Back", "Front") end
        print(axes(Enum.NormalId.Bottom))
        print(axes(Enum.Axis.X, Enum.NormalId.Front))
        print(axes("X", "Top"))
        print(faces(Enum.NormalId.Top, Enum.NormalId.Front))
        print(faces("Top"))
        print(pcall(Faces.new, Enum.Axis.X))
        print(select(2, pcall(function() Axes.new().X = true end)))
        "#,
        0,
        &[
            "false true false true true false false false false",
            "true false true false false true true true true",
            "false false false false false false false false false",
            "true false false false false true",
            "false false false false false false",
            "false Faces.new expects Enum.NormalId inputs",
            "X member of Axes is read-only and cannot be assigned to",
        ],
    );
}

#[test]
fn datatypes_answer_to_their_short_member_names() {
    expect(
        r##"
        local cf = CFrame.fromOrientation(0.3, -1.1, 2.2) + Vector3.new(4, 5, 6)
        print(cf.x, cf.y, cf.z, select("#", cf:toOrientation()), cf:toOrientation() == cf:ToOrientation())
        local two, three = Vector2int16.new(3, -4), Vector3int16.new(3, -4, 5)
        print(two.x, two.y, three.x, three.y, three.z)
        local brick = BrickColor.new("Bright blue")
        print(brick.name, brick.number)
        local ray = Ray.new(Vector3.new(1, 2, 3), Vector3.new(0, 3, 4)).unit
        print(ray.Origin, string.format("%.3f %.3f", ray.Direction.Y, ray.Direction.Z))
        "##,
        0,
        &[
            "4 5 6 3 true",
            "3 -4 3 -4 5",
            "Bright blue 23",
            "1, 2, 3 0.600 0.800",
        ],
    );
}

#[test]
fn brick_colors_come_from_the_palette_and_the_capitalized_names() {
    expect(
        r#"
        for _, index in { 0, 70, 127, 1.5, "3", true, 0 / 0 } do
            print(BrickColor.palette(index).Number)
        end
        for _, index in { -1, -0.5, 127.5, "a" } do
            print(select(2, pcall(BrickColor.palette, index)))
        end
        print(select(2, pcall(BrickColor.palette)))
        print(BrickColor.New("Bright red"), BrickColor.New(21), BrickColor.New == BrickColor.new)
        print(typeof(BrickColor.Random()), BrickColor.Random == BrickColor.random)
        print(select(2, pcall(function() return BrickColor.New({}) end)))
        "#,
        0,
        &[
            "141",
            "333",
            "1003",
            "107",
            "26",
            "301",
            "141",
            "palette index out of bounds (-1)",
            "palette index out of bounds (-1)",
            "palette index out of bounds (128)",
            "Unable to cast string to int",
            "Argument 1 missing or nil",
            "Bright red Bright red false",
            "BrickColor false",
            "Workspace.Script:11: invalid argument #1 to 'New' (Color3 expected, got table)",
        ],
    );
}

#[test]
fn cframes_decompose_in_every_order_and_measure_and_build_turns() {
    expect(
        r#"
        local function r(...) local out = {} for _, n in { ... } do out[#out + 1] = string.format("%.5f", n + 0) end return table.concat(out, " ") end
        local cf = CFrame.fromOrientation(0.3, -1.1, 2.2)
        print(r(cf:ToEulerAngles()))
        for _, name in { "XZY", "YZX", "YXZ", "ZXY", "ZYX" } do
            print(r(cf:toEulerAngles(Enum.RotationOrder[name])))
        end
        for _, wrong in { "XYZ", 1, Enum.Axis.X } do
            print(select(2, pcall(cf.ToEulerAngles, cf, wrong)))
        end
        print(select(2, pcall(cf.ToEulerAngles, cf, nil)))
        print(r(CFrame.new():AngleBetween(CFrame.Angles(0, 0.5, 0))), cf:AngleBetween(cf + Vector3.xAxis))
        print(r(CFrame.new():AngleBetween(CFrame.Angles(0, 4, 0))), CFrame.new():AngleBetween(CFrame.new(0, 0, 0, 2, 0, 0, 0, 2, 0, 0, 0, 2)))
        print(select(2, pcall(cf.AngleBetween, cf)))
        print(select(2, pcall(function() return cf:AngleBetween(Vector3.zero) end)))
        local function turn(a, b) return r(select(4, CFrame.fromRotationBetweenVectors(a, b):GetComponents())) end
        print(turn(Vector3.xAxis, Vector3.yAxis))
        print(turn(Vector3.new(1, 2, 3), Vector3.new(1, 2, 3)))
        print(turn(Vector3.new(2, 3, 1), -Vector3.new(2, 3, 1)))
        print(turn(Vector3.new(3, 2, 1), -Vector3.new(3, 2, 1)))
        print(turn(Vector3.xAxis, Vector3.new(-1, 0.004, 0)))
        local broken = CFrame.fromRotationBetweenVectors(Vector3.zero, Vector3.yAxis).RightVector.X
        print(broken ~= broken)
        print(select(2, pcall(function() return CFrame.fromRotationBetweenVectors(Vector3.xAxis) end)))
        "#,
        0,
        &[
            "0.59852 -1.01865 2.72605",
            "-2.18372 -2.08404 0.21335",
            "2.65765 2.42725 0.88259",
            "0.30000 -1.10000 2.20000",
            "-0.92634 0.76511 2.78141",
            "-1.07407 0.42915 2.12672",
            "Invalid value for enum 'RotationOrder'",
            "Invalid value for enum 'RotationOrder'",
            "Invalid type 'Axis' for enum 'RotationOrder'",
            "Invalid value for enum 'RotationOrder'",
            "0.50000 0",
            "2.28319 0",
            "Invalid number of arguments. CFrame:AngleBetween expected 2, got 1.",
            "Workspace.Script:15: invalid argument #2 (CFrame expected, got Vector3)",
            "0.00000 -1.00000 0.00000 1.00000 0.00000 0.00000 0.00000 0.00000 1.00000",
            "1.00000 0.00000 0.00000 0.00000 1.00000 0.00000 0.00000 0.00000 1.00000",
            "-1.00000 0.00000 0.00000 0.00000 -0.80000 -0.60000 0.00000 -0.60000 0.80000",
            "-0.80000 0.00000 -0.60000 0.00000 -1.00000 0.00000 -0.60000 0.00000 0.80000",
            "-1.00000 0.00000 0.00000 0.00000 -1.00000 0.00000 0.00000 0.00000 1.00000",
            "true",
            "Workspace.Script:24: missing argument #2 to 'fromRotationBetweenVectors' (Vector3 expected)",
        ],
    );
}

#[test]
fn colors_report_luminance_and_contrast() {
    expect(
        r#"
        local function l(r, g, b) return string.format("%.9g", Color3.new(r, g, b):GetLuminance()) end
        print(l(1, 0, 0), l(0, 1, 0), l(0, 0, 1), l(0.5, 0.5, 0.5))
        print(l(0.04, 0.04, 0.04), l(0.041, 0.041, 0.041), l(2, -1, 0.5), l(0 / 0, 0.5, 0.5))
        local grey, black, white = Color3.new(0.5, 0.5, 0.5), Color3.new(), Color3.new(1, 1, 1)
        print(string.format("%.9g %.9g", white:GetContrastRatio(black), black:GetContrastRatio(white)))
        print(string.format("%.9g", grey:GetContrastRatio(white)))
        print(grey:GetContrastingColor(), black:GetContrastingColor(), Color3.new(0.46, 0.46, 0.46):GetContrastingColor())
        print(grey:GetContrastingColor(grey), grey:GetContrastingColor(Color3.new(2, 2, 2), white))
        print(select(2, pcall(function() return grey:GetContrastRatio() end)))
        print(select(2, pcall(function() return grey:GetContrastingColor(white, 3) end)))
        "#,
        0,
        &[
            "0.212599993 0.715200007 0.0722000003 0.214041144",
            "0.00309597515 0.00317427865 0.228053764 0.168535993",
            "20.9999981 20.9999981",
            "3.97665262",
            "0, 0, 0 1, 1, 1 1, 1, 1",
            "0.5, 0.5, 0.5 2, 2, 2",
            "Workspace.Script:10: missing argument #2 (Color3 expected)",
            "Workspace.Script:11: invalid argument #3 (Color3 expected, got number)",
        ],
    );
}

#[test]
fn vectors_take_the_extremes_and_name_their_directions() {
    expect(
        r#"
        local v, V = Vector3.new, Vector2.new
        print(Vector3.max(v(1, -2, 3), v(-1, 2, 0), v(0, 0, 9)), Vector3.min(v(1, -2, 3), v(-1, 2, 0), v(0, 0, 9)))
        print(Vector2.max(V(1, -2), V(-1, 2)), Vector2.min(V(1, -2), V(-1, 2)), Vector2.max(V(1, 2)))
        local nans = Vector3.max(v(0 / 0, 1, 0 / 0), v(1, 0 / 0, 2))
        print(nans.X, nans.Y ~= nans.Y, nans.Z)
        for _, call in {
            function() return Vector3.max() end,
            function() return Vector3.min(v(), 4) end,
            function() return Vector3.max(v(), nil) end,
            function() return Vector2.min(V(), v()) end,
        } do
            print(select(2, pcall(call)))
        end
        print(Vector3.fromNormalId(Enum.NormalId.Left), Vector3.fromNormalId("Top"), Vector3.fromAxis(Enum.Axis.Z), Vector3.fromAxis(1))
        for _, wrong in { "X", Enum.Material.Wood, {} } do
            print(select(2, pcall(Vector3.fromNormalId, wrong)))
        end
        print(select(2, pcall(Vector3.fromAxis)))
        "#,
        0,
        &[
            "1, 2, 9 -1, -2, 0",
            "1, 2 -1, -2 1, 2",
            "1 true 2",
            "Workspace.Script:8: missing argument #1 to 'max' (Vector3 expected)",
            "Workspace.Script:9: invalid argument #2 to 'min' (Vector3 expected, got number)",
            "Workspace.Script:10: invalid argument #2 to 'max' (Vector3 expected, got nil)",
            "Workspace.Script:11: invalid argument #2 to 'min' (Vector2 expected, got Vector3)",
            "-1, 0, 0 0, 1, 0 0, 0, 1 0, 1, 0",
            "Unable to cast string to NormalId",
            "Unable to cast Material to NormalId",
            "Unable to cast Array to NormalId",
            "Argument 1 missing or nil",
        ],
    );
}

#[test]
fn a_catalog_search_keeps_a_whole_creator_id() {
    expect(
        r#"
        local params = CatalogSearchParams.new()
        print(params.CreatorId)
        for _, value in { 5, -3, 2.7, "7", 0 / 0 } do
            params.CreatorId = value
            print(params.CreatorId)
        end
        print(params == CatalogSearchParams.new())
        params.CreatorId = 4
        print(params == CatalogSearchParams.new())
        print(select(2, pcall(function() params.CreatorId = true end)))
        "#,
        0,
        &[
            "0",
            "5",
            "-3",
            "2",
            "7",
            "0",
            "true",
            "false",
            "Workspace.Script:11: invalid argument #3 (number expected, got boolean)",
        ],
    );
}

#[test]
fn buffers_read_and_write_float_vectors() {
    expect(
        r#"
        for _, width in { 2, 3 } do
            local read, write = buffer["readvectorf32x" .. width], buffer["writevectorf32x" .. width]
            local b = buffer.create(width * 4 + 1)
            write(b, 1, vector.create(1.5, -2, 3))
            print(read(b, 1), buffer.readf32(b, 5), read(b, 1.9))
            print(select(2, pcall(function() return read(b, 2) end)))
            print(select(2, pcall(function() return write(b, -1, vector.zero) end)))
            print(select(2, pcall(function() return write(b, 0, 5) end)))
            print(select(2, pcall(function() return read("abc", 0) end)))
            local short = buffer.create(width * 4)
            pcall(write, short, 4, vector.one)
            print(buffer.readu32(short, 4))
        end
        "#,
        0,
        &[
            "1.5, -2, 0 -2 1.5, -2, 0",
            "Workspace.Script:7: buffer access out of bounds",
            "Workspace.Script:8: buffer access out of bounds",
            "Workspace.Script:9: invalid argument #3 to 'writevectorf32x2' (vector expected, got number)",
            "Workspace.Script:10: invalid argument #1 to 'readvectorf32x2' (buffer expected, got string)",
            "0",
            "1.5, -2, 3 -2 1.5, -2, 3",
            "Workspace.Script:7: buffer access out of bounds",
            "Workspace.Script:8: buffer access out of bounds",
            "Workspace.Script:9: invalid argument #3 to 'writevectorf32x3' (vector expected, got number)",
            "Workspace.Script:10: invalid argument #1 to 'readvectorf32x3' (buffer expected, got string)",
            "0",
        ],
    );
}

#[test]
fn text_splits_into_grapheme_clusters() {
    expect(
        r#"
        local function split(...) local out = {} for a, b in utf8.graphemes(...) do out[#out + 1] = a .. "-" .. b end return "[" .. table.concat(out, " ") .. "]" end
        print(split("a\r\nb"), split("\u{1F468}\u{200D}\u{1F469}x"), split("\u{1F1E6}\u{1F1F7}\u{1F1FA}"), split("\u{915}\u{94D}\u{937}"))
        local s = "ae\u{301}b\u{301}c"
        for _, i in { 0, 3, 5, -2, -8, -9, 9 } do io = nil print(split(s, i)) end
        for _, j in { 0, 2, -1, -8, -9, 9 } do print(split(s, 1, j)) end
        print(split(s, 1.5, 2.5), split(12), split(""))
        print(split("\237\160\128"), split("\195A"), split("\226\130A"), split("\192\128"), split("\128\204\129"))
        print(select(2, pcall(function() return utf8.graphemes() end)))
        "#,
        0,
        &[
            "[1-1 2-3 4-4] [1-11 12-12] [1-8 9-12] [1-9]",
            "[1-1 2-4 5-7 8-8]",
            "[2-4 5-7 8-8]",
            "[5-7 8-8]",
            "[5-7 8-8]",
            "[1-1 2-4 5-7 8-8]",
            "[]",
            "[]",
            "[1-1]",
            "[1-1 2-4]",
            "[1-1 2-4 5-7 8-8]",
            "[1-1]",
            "[]",
            "[1-1 2-4 5-7 8-8]",
            "[1-1 2-4] [1-1 2-2] []",
            "[1-2 3-3] [1-2] [1-3] [1-1 2-2] [1-3]",
            "Workspace.Script:9: missing argument #1 to 'graphemes' (string expected)",
        ],
    );
}

#[test]
fn a_thread_names_its_memory_category() {
    expect(
        r#"
        print(debug.getmemorycategory())
        print(debug.setmemorycategory("Paths"), debug.getmemorycategory())
        coroutine.wrap(function() print(debug.getmemorycategory()) debug.setmemorycategory("Inner") end)()
        task.spawn(function() print(debug.getmemorycategory()) end)
        print(debug.getmemorycategory())
        debug.resetmemorycategory()
        print(debug.getmemorycategory())
        print(select(2, pcall(debug.dumpcodesize)))
        "#,
        0,
        &[
            "Script",
            "Script Paths",
            "Paths",
            "Paths",
            "Paths",
            "Script",
            "dumpcodesize can only be called from CommandBar",
        ],
    );
}

#[test]
fn finalizers_run_when_a_coroutine_ends_by_any_route() {
    expect(
        r##"
        local seen = {}
        local function note(tag) return function(...) local out = { tag } for i = 1, select("#", ...) do out[#out + 1] = tostring((select(i, ...))) end seen[#seen + 1] = table.concat(out, ",") end end
        local function report(...) print(table.concat(seen, ";"), ...) table.clear(seen) end
        local co = coroutine.create(function(a) return a, nil, 3 end)
        report(coroutine.finally(co, note("a")), coroutine.finally(co, note("b")))
        report(coroutine.resume(co, 1))
        co = coroutine.create(function() error("boom", 0) end)
        coroutine.finally(co, note("a"))
        report(coroutine.resume(co))
        co = coroutine.create(function() coroutine.yield() end)
        coroutine.finally(co, note("a"))
        coroutine.resume(co)
        report(coroutine.close(co))
        report(coroutine.close(co))
        co = coroutine.create(function() end)
        coroutine.finally(co, note("a"))
        coroutine.finally(co, function() error("cb", 0) end)
        report(coroutine.resume(co))
        co = task.spawn(function() task.wait(10) end)
        coroutine.finally(co, note("a"))
        task.cancel(co)
        report()
        co = task.defer(function(a) return a end, 4)
        coroutine.finally(co, note("a"))
        task.spawn(function() coroutine.finally(coroutine.running(), note("b")) task.wait() end)
        task.wait(0.1)
        report()
        co = coroutine.create(function() end)
        coroutine.finally(co, 1)
        report(coroutine.resume(co))
        report(pcall(coroutine.finally, co, print))
        for _, call in {
            function() coroutine.finally() end,
            function() coroutine.finally(co) end,
            function() coroutine.finally(1, print) end,
        } do
            print(select(2, pcall(call)))
        end
        "##,
        30,
        &[
            " nil",
            "b,finished,1,nil,3;a,finished,1,nil,3 true 1 nil 3",
            "a,error,boom false boom",
            "a,cancelled true",
            " true",
            " false cb",
            "a,cancelled",
            "a,finished,4;b,finished",
            " false attempt to call a number value",
            " false cannot register a finalizer on dead coroutine",
            "Workspace.Script:34: missing argument #1 to 'finally' (thread expected)",
            "Workspace.Script:35: missing argument #2",
            "Workspace.Script:36: invalid argument #1 to 'finally' (thread expected, got number)",
        ],
    );
}

#[test]
fn a_wrapped_coroutine_refuses_its_finalizers_when_it_ends() {
    expect(
        r##"
        local function noted() coroutine.finally(coroutine.running(), function() print("ran") end) end
        print(pcall(coroutine.wrap(function() noted() return 1 end)))
        local step = coroutine.wrap(function(a) noted() local b = coroutine.yield(a, nil) return b end)
        print(step("first", 2))
        print(pcall(step))
        print(pcall(coroutine.wrap(function() noted() error("own", 0) end)))
        step = coroutine.wrap(function(...) return select("#", ...), ... end)
        print(step(nil, nil))
        print(pcall(step))
        print(pcall(function() coroutine.wrap(function() error({}) end)() end) == false)
        print(pcall(function() coroutine.wrap(function() error("deep", 0) end)() end))
        print(pcall(coroutine.wrap, 1))
        "##,
        0,
        &[
            "false cannot run finalizers from a wrapped coroutine",
            "first nil",
            "false cannot run finalizers from a wrapped coroutine",
            "false cannot run finalizers from a wrapped coroutine",
            "2 nil nil",
            "false cannot resume dead coroutine",
            "true",
            "false Workspace.Script:12: deep",
            "false invalid argument #1 to 'wrap' (function expected, got number)",
        ],
    );
}

#[test]
fn a_dock_widget_description_holds_its_values_and_hides_them() {
    expect(
        r#"
        local new, left = DockWidgetPluginGuiInfo.new, Enum.InitialDockState.Left
        print(new())
        print(new(left, true, false, -1.5, 2.7, 0 / 0, 2 ^ 40))
        print(typeof(new()), new() == new(), new() == new(left))
        print(select(2, pcall(function() return new().MinWidth end)))
        print(select(2, pcall(function() new().MinWidth = 1 end)))
        for _, args in { { "Left" }, { left, 1 }, { left, true, 1 }, { left, true, true, "a" }, { left, true, true, 1, 1, 1, "a" } } do
            print(select(2, pcall(new, table.unpack(args))))
        end
        print(select(2, pcall(new, nil)))
        print(new(1))
        "#,
        0,
        &[
            "InitialDockState:Right InitialEnabled:0 InitialEnabledShouldOverrideRestore:0 FloatingXSize:0 FloatingYSize:0 MinWidth:0 MinHeight:0",
            "InitialDockState:Left InitialEnabled:1 InitialEnabledShouldOverrideRestore:0 FloatingXSize:-1 FloatingYSize:2 MinWidth:0 MinHeight:2147483647",
            "DockWidgetPluginGuiInfo true false",
            "'MinWidth' is not a valid member of DockWidgetPluginGuiInfo",
            "MinWidth is not a valid member of DockWidgetPluginGuiInfo",
            "DockWidgetPluginGuiInfo.new first argument expects InitialDockState input",
            "DockWidgetPluginGuiInfo.new second arg should be a boolean for InitialEnabled.",
            "DockWidgetPluginGuiInfo.new third arg should be a boolean for InitialEnabledShouldOverrideRestore.",
            "DockWidgetPluginGuiInfo.new fourth argument expects an int for FloatingXSize.",
            "DockWidgetPluginGuiInfo.new seventh argument expects an int for MinHeight.",
            "DockWidgetPluginGuiInfo.new first argument expects InitialDockState input",
            "InitialDockState:Bottom InitialEnabled:0 InitialEnabledShouldOverrideRestore:0 FloatingXSize:0 FloatingYSize:0 MinWidth:0 MinHeight:0",
        ],
    );
}

#[test]
fn an_instance_handle_points_at_its_instance_or_at_nothing() {
    expect(
        r#"
        local part = Instance.new("Part")
        part.Name = "Target"
        local handle, empty = InstanceHandle.new(part), InstanceHandle.new()
        print(typeof(handle), handle, empty, handle:Get() == part, empty:Get())
        print(handle:Wait() == part, handle:Wait(1) == part, empty:Wait(0.1), empty:Wait())
        print(handle == InstanceHandle.new(part), empty == InstanceHandle.new(nil), handle == empty)
        part.Name = "Renamed"
        print(handle)
        for _, call in {
            function() return InstanceHandle.new(5) end,
            function() return handle:Wait(0) end,
            function() return empty:Wait(-1) end,
            function() return handle.Name end,
        } do
            print(select(2, pcall(call)))
        end
        "#,
        30,
        &[
            "InstanceHandle Target nil true nil",
            "true true nil nil",
            "true true false",
            "Renamed",
            "InstanceHandle.new expects an Instance argument",
            "illegal argument #2 (timeOut must be greater than 0)",
            "illegal argument #2 (timeOut must be greater than 0)",
            "Name is not a valid member of InstanceHandle",
        ],
    );
}

#[test]
fn an_instance_handle_keeps_its_destroyed_target_through_a_collection() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
            local part = Instance.new("Part")
            part.Name = "Kept"
            shared.handle = InstanceHandle.new(part)
            part:Destroy()
        "#,
        None,
    )
    .unwrap();
    for _ in 0..3 {
        rt.lua().gc_collect().unwrap();
        let end = rt.world().dom.journal().end();
        rt.trim_journal(end);
    }
    rt.run_source("Workspace.Script", "print(shared.handle:Get().Name)", None)
        .unwrap();
    let out: Vec<_> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, ["Kept"]);
}

#[test]
fn the_old_globals_answer_as_they_do_to_a_game_script() {
    expect(
        r#"
        print(stats() == game:GetService("Stats"), typeof(stats()))
        print(pcall(PluginManager))
        print(pcall(DebuggerManager))
        "#,
        0,
        &[
            "true Instance",
            "false The current thread cannot call 'PluginManager' (lacking capability Plugin)",
            "false The current thread cannot call 'DebuggerManager' (lacking capability Plugin)",
        ],
    );
}

const ROWS: &str = r#"
    local function n(v) if v ~= v then return "nan" end return string.format("%.9g", v) end
    local function t(...)
        local o = {}
        for _, v in {...} do
            if typeof(v) == "CFrame" then
                for _, c in {select(4, v:GetComponents())} do table.insert(o, n(c)) end
            elseif typeof(v) == "Vector3" then
                table.insert(o, n(v.X) .. " " .. n(v.Y) .. " " .. n(v.Z))
            else
                table.insert(o, n(v))
            end
        end
        return table.concat(o, " ")
    end
    local x, y, z = 2.0816909563381936, 1.6542322638250955, 2.5059844737019343
    local u = Vector3.new(-4.37124348, -3.77405834, 4.1789403)
    local v = Vector3.new(-1.55293918, -4.05553102, -4.40727711)
    local turn = CFrame.fromOrientation(x, y, z)
"#;

fn rows(script: &str, expected: &[&str]) {
    expect(&format!("{ROWS}{script}"), 0, expected);
}

#[test]
fn cframes_made_from_angles_round_as_studio_does() {
    rows(
        r#"
        print(t(CFrame.Angles(x, y, z)))
        print(t(CFrame.fromOrientation(x, y, z)))
        print(t(CFrame.fromEulerAngles(x, y, z, Enum.RotationOrder.XZY)))
        print(t(CFrame.fromEulerAngles(x, y, z, Enum.RotationOrder.YZX)))
        print(t(CFrame.fromEulerAngles(x, y, z, Enum.RotationOrder.ZXY)))
        print(t(CFrame.fromEulerAngles(x, y, z, Enum.RotationOrder.ZYX)))
        "#,
        &[
            "0.0670639277 0.0494757071 0.996521235 -0.989791393 -0.122588873 0.0726973638 0.125759155 -0.991223454 0.0407493412",
            "0.583122492 -0.650037527 -0.487256914 -0.290278137 0.393469691 -0.87230736 0.758753419 0.650102079 0.0407493412",
            "0.0670639277 -0.593666971 -0.801911414 0.893464386 0.393469691 -0.216570944 0.44409889 -0.70195514 0.556807876",
            "0.0670639277 0.84508127 -0.530414939 0.593666971 0.393469691 0.70195514 0.801911414 -0.361965686 -0.475309223",
            "-0.448994637 0.290278137 -0.845069408 -0.748988926 0.393469691 0.53310138 0.487256914 0.87230736 0.0407493412",
            "0.0670639277 -0.40923512 0.909960985 -0.0494757071 0.909528255 0.412686825 -0.996521235 -0.0726973638 0.0407493412",
        ],
    );
}

#[test]
fn angles_read_back_from_a_cframe_round_as_studio_does_and_lock_near_the_poles() {
    rows(
        r#"
        print(t(turn:ToEulerAnglesXYZ()))
        print(t(turn:ToEulerAngles(Enum.RotationOrder.XZY)))
        print(t(CFrame.Angles(0.3, math.pi / 2, 0.4):ToEulerAnglesXYZ()))
        print(t(CFrame.Angles(0.3, math.pi / 2 - 0.0008, 0.4):ToEulerAnglesXYZ()))
        print(t(CFrame.Angles(0.3, math.pi / 2 - 0.001, 0.4):ToEulerAnglesXYZ()))
        print(t(CFrame.fromOrientation(math.pi / 2, 0.3, 0.4):ToOrientation()))
        local s = 1 - 7 * 2 ^ -24
        local c = math.sqrt(1 - s * s)
        print(t(CFrame.new(0, 0, 0, c, 0, s, 0.6 * s, 0.8, -0.6 * c, -0.8 * s, 0.6, 0.8 * c):ToEulerAnglesXYZ()))
        "#,
        &[
            "1.5241158 -0.508945763 0.839608073",
            "1.02653062 -0.696074247 0.707633793",
            "0.700000048 1.57079637 0",
            "0.699999928 1.57079637 0",
            "0.299999982 1.56981981 0.400000006",
            "1.57079637 -0.0999999791 0",
            "0.643500865 1.57079637 0",
        ],
    );
}

#[test]
fn the_axis_and_angle_of_a_cframe_come_from_its_matrix() {
    rows(
        r#"
        print(t(turn:ToAxisAngle()))
        print(t(CFrame.Angles(math.pi, 0, 0):ToAxisAngle()))
        print(t(CFrame.identity:ToAxisAngle()))
        "#,
        &[
            "0.761233389 -0.623028636 0.179886475 1.56212544",
            "1 -0 0 3.14159274",
            "1 0 0 0",
        ],
    );
}

#[test]
fn unit_vectors_round_as_studio_does() {
    rows(
        r#"
        print(t(u.Unit))
        print(t(v.Unit))
        print(t(Vector3.new(1e-20, 0, 0).Unit))
        "#,
        &[
            "-0.613210797 -0.529435873 0.586233914",
            "-0.250986993 -0.655457437 -0.712306857",
            "inf nan nan",
        ],
    );
}

#[test]
fn look_along_uses_the_direction_as_given() {
    rows(
        r#"
        print(t(CFrame.lookAlong(u, v)))
        print(t(CFrame.lookAlong(Vector3.new(1, 2, 3), Vector3.new(0, 1, 1e-7))))
        "#,
        &[
            "0.943162918 -0.21782878 0.250986993 0 0.755232155 0.655457437 -0.332330942 -0.618203163 0.712306857",
            "0 1 -0 1.00000001e-07 -0 -1 -1 0 -1.00000001e-07",
        ],
    );
}

#[test]
fn a_quaternion_given_to_cframe_new_is_made_unit_as_studio_does() {
    rows(
        r#"
        print(t(CFrame.new(u.X, u.Y, u.Z, x, y, z, v.X)))
        print(t(CFrame.new(0, 0, 0, 1e-20, 0, 0, 0)))
        "#,
        &[
            "-0.144109607 0.930779636 0.335978597 -0.0568525791 -0.346749425 0.936233163 0.987927198 0.115818977 0.102887154",
            "nan nan nan nan nan nan nan nan nan",
        ],
    );
}

#[test]
fn cframe_lerp_moves_from_the_start_towards_the_goal() {
    rows(
        r#"
        local goal = CFrame.fromOrientation(y, z, x) + v
        print(t((turn + u):Lerp(goal, 0.3).Position))
        print(t(CFrame.new(1, 2, 3):Lerp(CFrame.new(4, 5, 7), math.huge).Position))
        "#,
        &["-3.52575207 -3.85850024 1.60307479", "inf inf inf"],
    );
}

#[test]
fn the_angle_between_vectors_is_taken_from_the_vectors_as_given() {
    rows(
        r#"
        print(t(u:Angle(v)))
        print(t(Vector3.zAxis:Angle(Vector3.zero)))
        print(t(Vector3.zero:Angle(Vector3.xAxis, Vector3.yAxis)))
        "#,
        &["1.48734736", "0", "0"],
    );
}

#[test]
fn a_part_reads_its_orientation_and_rotation_to_three_decimals() {
    rows(
        r#"
        local part = Instance.new("Part")
        part.Parent = workspace
        part.Orientation = Vector3.new(119.272102, 94.7805252, 143.582336)
        print(t(part.Orientation))
        part.CFrame = turn
        print(t(part.Orientation, part.Rotation))
        part.Orientation = Vector3.new(0, -180, 0)
        print(t(part.Orientation))
        part.Orientation = Vector3.new(0, -179.999, 0)
        print(t(part.Orientation))
        part.Rotation = Vector3.new(370, -190, 720.12345)
        print(t(part.Rotation))
        part.Orientation = Vector3.new(10.0005, 20.0015, 30.0025)
        print(t(part.Orientation, part.Rotation))
        part.CFrame = CFrame.fromOrientation(0.1234567, 0.7654321, -0.3333333)
        local before = part.CFrame
        part.Orientation = part.Orientation
        print(part.CFrame == before)
        local attachment = Instance.new("Attachment", part)
        attachment.Orientation = Vector3.new(0.123456, 0, 0)
        print(math.abs(attachment.Orientation.X - 0.123456) < 1e-5)
        "#,
        &[
            "60.7280006 -85.2190018 -36.4179993",
            "60.7280006 -85.2190018 -36.4179993 87.3249969 -29.1599998 48.105999",
            "0 180 0",
            "0 -179.998993 0",
            "-170 10 -179.876007",
            "10.0010004 20.0009995 30.0030003 10.6280003 19.6849995 26.3859997",
            "false",
            "true",
        ],
    );
}

#[test]
fn string_format_writes_a_nan_without_a_sign() {
    expect(
        r#"
        local zero = 0
        print(string.format("%g %.2f %s", zero / zero, -(zero / zero), "x"), ("%g"):format(zero / zero))
        print(pcall(string.format, "%d"))
        print(select(2, pcall(function() return string.format("%d", "a") end)))
        "#,
        0,
        &[
            "nan nan x nan",
            "false missing argument #2",
            "Workspace.Script:5: invalid argument #2 to 'format' (number expected, got string)",
        ],
    );
}

#[test]
fn a_font_takes_new_members_and_an_instance_keeps_its_copy() {
    expect(
        r#"
        local function weigh(weight, bold)
            local font = Font.fromName("Arimo", weight)
            font.Bold = bold
            return font.Weight.Name
        end
        print(weigh(Enum.FontWeight.Light, true), weigh(Enum.FontWeight.Heavy, true))
        print(weigh(Enum.FontWeight.Light, false), weigh(Enum.FontWeight.SemiBold, false))
        local font = Font.fromEnum(Enum.Font.TitilliumWeb)
        font.Weight = Enum.FontWeight.Bold
        font.Style = Enum.FontStyle.Italic
        font.Family = "Roboto"
        print(font, font.Bold)
        for _, change in {
            { "Weight", 700 }, { "Weight", Enum.FontStyle.Italic }, { "Style", "Italic" },
            { "Bold", 1 }, { "Family" }, { "Size", 1 },
        } do
            print(select(2, pcall(function() font[change[1]] = change[2] end)))
        end
        local label = Instance.new("TextLabel")
        label.FontFace = font
        font.Weight = Enum.FontWeight.Thin
        label.FontFace.Weight = Enum.FontWeight.Thin
        print(label.FontFace.Weight)
        "#,
        0,
        &[
            "Bold Heavy",
            "Light Regular",
            "Font { Family = Roboto, Weight = Bold, Style = Italic } true",
            "Invalid value for enum 'FontWeight'",
            "Invalid type 'FontStyle' for enum 'FontWeight'",
            "Invalid value for enum 'FontStyle'",
            "Workspace.Script:18: invalid argument #3 (boolean expected, got number)",
            "Workspace.Script:18: invalid argument #3 (string expected, got nil)",
            "Size is not a valid member of Font",
            "Enum.FontWeight.Bold",
        ],
    );
}
