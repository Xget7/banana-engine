use crate::Runtime;
use crate::runtime::scheduler::Clock;
use crate::tests::*;
use rook_dom::Dom;
use rook_formats::Format;
use rook_types::Value;

fn enum_item(enum_name: &str, item: &str) -> Value {
    let value = rook_reflection::database()
        .enum_by_name(enum_name)
        .unwrap()
        .item_value(item)
        .unwrap();
    Value::Enum(value)
}

type LoadedChild<'a> = (&'a str, &'a str);
type LoadedCurve<'a> = (&'a str, &'a str, &'a [LoadedChild<'a>]);

fn loaded_runtime(curves: &[LoadedCurve<'_>]) -> Runtime {
    let mut source = Dom::new();
    let mut roots = Vec::new();
    for &(curve_name, kind, children) in curves {
        let curve = source.create_by_name("CompositeValueCurve").unwrap();
        source.set_name(curve, curve_name.to_owned()).unwrap();
        source
            .set_property_by_name(
                curve,
                "CurveType",
                enum_item("CompositeValueCurveType", kind),
            )
            .unwrap();
        for &(class, name) in children {
            let child = source.create_by_name(class).unwrap();
            source.set_name(child, name.to_owned()).unwrap();
            source.set_parent(child, Some(curve)).unwrap();
        }
        roots.push(curve);
    }
    let weak = rook_formats::from_dom(&source, &roots);
    let bytes = rook_formats::save(&weak, Format::Binary).unwrap();
    let loaded = rook_formats::load(&bytes).unwrap();
    let mut dom = Dom::new();
    let root = dom.root();
    rook_formats::into_dom(loaded.dom, &mut dom, root);
    Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap()
}

fn expect_loaded(curves: &[LoadedCurve<'_>], source: &str, lines: &[&str]) {
    let rt = loaded_runtime(curves);
    rt.run_source("Workspace.Script", source, None).unwrap();
    let out = crate::tests::finish(&rt, 0);
    assert_eq!(out, lines, "\nsource:\n{source}");
}

#[test]
fn composite_value_curve_defaults_without_creating_components() {
    expect(
        r#"
        local c = Instance.new("CompositeValueCurve")
        print("type", c.CurveType)
        print("default", #c:GetComponentCurves(), #c:GetChildren())
        print("default sample", c:GetValueAtTime(0))
        for _, item in Enum.CompositeValueCurveType:GetEnumItems() do
            c.CurveType = item
            print(item.Name, #c:GetComponentCurves(), #c:GetChildren())
        end
        c.CurveType = Enum.CompositeValueCurveType.Vector3
        local first = c:GetComponentCurves()
        local second = c:GetComponentCurves()
        print("repeat", #first, #second, first[1] == second[1])
        c.CurveType = Enum.CompositeValueCurveType.ColorRGB
        c:ResetPropertyToDefault("CurveType")
        print("reset", c.CurveType)
        "#,
        0,
        &[
            "type Enum.CompositeValueCurveType.NumberRange",
            "default 0 0",
            "default sample nil",
            "ColorRGB 0 0",
            "ColorHSV 0 0",
            "NumberRange 0 0",
            "Rect 0 0",
            "UDim 0 0",
            "UDim2 0 0",
            "Vector2 0 0",
            "Vector3 0 0",
            "repeat 0 0 true",
            "reset Enum.CompositeValueCurveType.NumberRange",
        ],
    );
}

#[test]
fn composite_value_curve_manual_children_and_clones_stay_unbound() {
    expect(
        r#"
        local function state(object, tag)
            print(tag, #object:GetChildren(), #object:GetComponentCurves(), object:GetValueAtTime(1))
        end

        local c = Instance.new("CompositeValueCurve")
        c.CurveType = Enum.CompositeValueCurveType.Vector3
        state(c, "empty")
        for i, name in { "X", "Y", "Z" } do
            local child = Instance.new("FloatCurve", c)
            child.Name = name
            child:InsertKey(FloatCurveKey.new(0, i))
            state(c, name)
        end
        c.CurveType = Enum.CompositeValueCurveType.Vector2
        state(c, "retype")
        c.CurveType = Enum.CompositeValueCurveType.Vector3
        state(c, "restore")
        local copy = c:Clone()
        state(copy, "parent-first clone")
        copy:Destroy()
        c:ClearAllChildren()
        state(c, "cleared")
        c:Destroy()

        for _, nameFirst in { true, false } do
            local curve = Instance.new("CompositeValueCurve")
            curve.CurveType = Enum.CompositeValueCurveType.Vector3
            for i, name in { "X", "Y", "Z" } do
                local child = Instance.new("FloatCurve")
                if not nameFirst then
                    child.Parent = curve
                end
                child.Name = name
                child:InsertKey(FloatCurveKey.new(0, i))
                child.Parent = curve
            end
            state(curve, "nameFirst" .. tostring(nameFirst))
            local clone = curve:Clone()
            state(clone, "clone" .. tostring(nameFirst))
            clone:Destroy()
            curve:Destroy()
        end
        "#,
        0,
        &[
            "empty 0 0 nil",
            "X 1 0 nil",
            "Y 2 0 nil",
            "Z 3 0 nil",
            "retype 3 0 nil",
            "restore 3 0 nil",
            "parent-first clone 3 0 nil",
            "cleared 0 0 nil",
            "nameFirsttrue 3 0 nil",
            "clonetrue 3 0 nil",
            "nameFirstfalse 3 0 nil",
            "clonefalse 3 0 nil",
        ],
    );
}

#[test]
fn composite_value_curve_manual_children_ignore_class_names_and_invalid_times() {
    expect(
        r#"
        local c = Instance.new("CompositeValueCurve")
        c.CurveType = Enum.CompositeValueCurveType.Vector3
        local folder = Instance.new("Folder")
        folder.Name = "X"
        folder.Parent = c
        local first = Instance.new("FloatCurve")
        first.Name = "X"
        first.Parent = c
        first:InsertKey(FloatCurveKey.new(0, 1))
        local second = Instance.new("FloatCurve")
        second.Name = "X"
        second.Parent = c
        second:InsertKey(FloatCurveKey.new(0, 9))
        print("manual", #c:GetChildren(), #c:GetComponentCurves(), c:GetValueAtTime(0))
        print("nil time", pcall(function() return c:GetValueAtTime() end))
        print("string time", pcall(function() return c:GetValueAtTime("invalid") end))
        print("nan time", c:GetValueAtTime(0 / 0))
        c.CurveType = 5
        print("bad type", c.CurveType, #c:GetComponentCurves(), c:GetValueAtTime(0))
        for _, item in Enum.CompositeValueCurveType:GetEnumItems() do
            c.CurveType = item
            print("manual type", item.Name, #c:GetComponentCurves(), c:GetValueAtTime(0))
        end
        "#,
        0,
        &[
            "manual 3 0 nil",
            "nil time false Argument 1 missing or nil",
            "string time false invalid argument #1 to 'GetValueAtTime' (number expected, got string)",
            "nan time nil",
            "bad type Enum.CompositeValueCurveType.UDim2 0 nil",
            "manual type ColorRGB 0 nil",
            "manual type ColorHSV 0 nil",
            "manual type NumberRange 0 nil",
            "manual type Rect 0 nil",
            "manual type UDim 0 nil",
            "manual type UDim2 0 nil",
            "manual type Vector2 0 nil",
            "manual type Vector3 0 nil",
        ],
    );
}

#[test]
fn composite_value_curve_loaded_components_sample_every_value_shape() {
    expect_loaded(
        &[
            (
                "RGB",
                "ColorRGB",
                &[
                    ("Folder", "R"),
                    ("FloatCurve", "B"),
                    ("FloatCurve", "R"),
                    ("FloatCurve", "G"),
                ],
            ),
            (
                "HSV",
                "ColorHSV",
                &[
                    ("FloatCurve", "H"),
                    ("FloatCurve", "S"),
                    ("FloatCurve", "V"),
                ],
            ),
            ("Range", "NumberRange", &[("FloatCurve", "Min")]),
            (
                "Rect",
                "Rect",
                &[
                    ("FloatCurve", "MinX"),
                    ("FloatCurve", "MaxX"),
                    ("FloatCurve", "MinY"),
                    ("FloatCurve", "MaxY"),
                ],
            ),
            (
                "UDim",
                "UDim",
                &[("FloatCurve", "Scale"), ("FloatCurve", "Offset")],
            ),
            (
                "UDim2",
                "UDim2",
                &[
                    ("FloatCurve", "ScaleX"),
                    ("FloatCurve", "OffsetX"),
                    ("FloatCurve", "ScaleY"),
                    ("FloatCurve", "OffsetY"),
                ],
            ),
            (
                "Vector2",
                "Vector2",
                &[("FloatCurve", "X"), ("FloatCurve", "Y")],
            ),
            (
                "Vector3",
                "Vector3",
                &[
                    ("FloatCurve", "X"),
                    ("FloatCurve", "Y"),
                    ("FloatCurve", "Z"),
                ],
            ),
        ],
        r#"
        local function key(curve, value)
            curve:InsertKey(FloatCurveKey.new(0, value))
        end
        local function find(name)
            return game:FindFirstChild(name)
        end

        local rgb = find("RGB")
        local rgbComponents = rgb:GetComponentCurves()
        print("rgb order", #rgbComponents, rgbComponents[1].Name, rgbComponents[2].Name, rgbComponents[3].Name, #rgb:GetChildren())
        key(rgbComponents[1], 1)
        key(rgbComponents[2], 0.5)
        key(rgbComponents[3], 0.25)
        local color = rgb:GetValueAtTime(1)
        print("rgb", color.R, color.G, color.B)
        print("rgb nan", rgb:GetValueAtTime(0 / 0))

        local hsv = find("HSV")
        local hsvComponents = hsv:GetComponentCurves()
        key(hsvComponents[1], 0)
        key(hsvComponents[2], 1)
        key(hsvComponents[3], 1)
        local converted = hsv:GetValueAtTime(0)
        print("hsv", converted.R, converted.G, converted.B)

        local range = find("Range")
        local rangeComponents = range:GetComponentCurves()
        key(rangeComponents[1], 5)
        local sampled = range:GetValueAtTime(0)
        print("range", #rangeComponents, rangeComponents[1].Name, sampled.Min, sampled.Max)

        local rect = find("Rect")
        local rectComponents = rect:GetComponentCurves()
        for i, child in rectComponents do
            key(child, ({ 1, 3, 2, 4 })[i])
        end
        local box = rect:GetValueAtTime(0)
        print("rect", #rectComponents, box.Min.X, box.Min.Y, box.Max.X, box.Max.Y)

        local udim = find("UDim")
        local udimComponents = udim:GetComponentCurves()
        key(udimComponents[1], 0.25)
        key(udimComponents[2], 7)
        local ud = udim:GetValueAtTime(0)
        print("udim", ud.Scale, ud.Offset)

        local udim2 = find("UDim2")
        local udim2Components = udim2:GetComponentCurves()
        for i, child in udim2Components do
            key(child, ({ 0.5, 5, 1.5, 15 })[i])
        end
        local u2 = udim2:GetValueAtTime(0)
        print("udim2", u2.X.Scale, u2.X.Offset, u2.Y.Scale, u2.Y.Offset)

        local vector2 = find("Vector2")
        local vector2Components = vector2:GetComponentCurves()
        key(vector2Components[1], 2)
        key(vector2Components[2], 3)
        local v2 = vector2:GetValueAtTime(0)
        print("vector2", #vector2Components, vector2Components[1].Name, vector2Components[2].Name, v2.X, v2.Y)

        local vector3 = find("Vector3")
        local vector3Components = vector3:GetComponentCurves()
        key(vector3Components[2], 8)
        local v3 = vector3:GetValueAtTime(0)
        print("vector3", #vector3Components, v3.X, v3.Y, v3.Z)
        "#,
        &[
            "rgb order 3 R G B 4",
            "rgb 1 0.5 0.25",
            "rgb nan nil",
            "hsv 1 0 0",
            "range 1 Min 5 0",
            "rect 4 1 2 3 4",
            "udim 0.25 7",
            "udim2 0.5 5 1.5 15",
            "vector2 2 X Y 2 3",
            "vector3 3 0 8 0",
        ],
    );
}

#[test]
fn composite_value_curve_loaded_components_keep_name_class_and_retype_rules() {
    expect_loaded(
        &[
            (
                "Ret",
                "Vector3",
                &[
                    ("FloatCurve", "X"),
                    ("FloatCurve", "Y"),
                    ("FloatCurve", "Z"),
                ],
            ),
            (
                "Filter",
                "Vector2",
                &[("Folder", "X"), ("FloatCurve", "X"), ("FloatCurve", "Y")],
            ),
            (
                "Dup",
                "Vector2",
                &[
                    ("FloatCurve", "X"),
                    ("FloatCurve", "X"),
                    ("FloatCurve", "Y"),
                ],
            ),
            ("Partial", "Vector3", &[("FloatCurve", "Y")]),
        ],
        r#"
        local function key(curve, value)
            curve:InsertKey(FloatCurveKey.new(0, value))
        end
        local function find(name)
            return game:FindFirstChild(name)
        end

        local ret = find("Ret")
        local first = ret:GetComponentCurves()
        print("loaded", #first, first[1].Name, first[2].Name, first[3].Name, #ret:GetChildren())
        for i, child in first do
            key(child, i)
        end
        local v = ret:GetValueAtTime(1)
        print("sample", v.X, v.Y, v.Z)

        ret.CurveType = Enum.CompositeValueCurveType.Vector2
        local second = ret:GetComponentCurves()
        local v2 = ret:GetValueAtTime(0)
        print("retype", #second, second[1] == first[1], second[2] == first[2], v2.X, v2.Y)
        ret.CurveType = Enum.CompositeValueCurveType.ColorRGB
        print("foreign", #ret:GetComponentCurves(), ret:GetValueAtTime(0))
        ret.CurveType = Enum.CompositeValueCurveType.Vector3
        local back = ret:GetComponentCurves()
        print("restore", #back, back[1] == first[1], back[3] == first[3], ret:GetValueAtTime(1).Z)

        first[1].Parent = nil
        local missing = ret:GetComponentCurves()
        local mv = ret:GetValueAtTime(1)
        print("detached", #missing, missing[1].Name, missing[2].Name, mv.X, mv.Y, mv.Z)

        local filter = find("Filter")
        local filtered = filter:GetComponentCurves()
        print("class", #filtered, filtered[1].Name, filtered[1].ClassName, filtered[2].Name, #filter:GetChildren())

        local dup = find("Dup")
        local dupChildren = dup:GetChildren()
        key(dupChildren[1], 1)
        key(dupChildren[2], 9)
        key(dupChildren[3], 2)
        local duplicated = dup:GetComponentCurves()
        local dv = dup:GetValueAtTime(0)
        print("dup", #duplicated, duplicated[1] == dupChildren[1], duplicated[2] == dupChildren[3], dv.X, dv.Y)

        local partial = find("Partial")
        local partialComponents = partial:GetComponentCurves()
        key(partialComponents[1], 8)
        local pv = partial:GetValueAtTime(0)
        print("partial", #partialComponents, partialComponents[1].Name, pv.X, pv.Y, pv.Z)
        "#,
        &[
            "loaded 3 X Y Z 3",
            "sample 1 2 3",
            "retype 2 true true 1 2",
            "foreign 0 nil",
            "restore 3 true true 3",
            "detached 2 Y Z 0 2 3",
            "class 2 X FloatCurve Y 3",
            "dup 2 true true 1 2",
            "partial 1 Y 0 8 0",
        ],
    );
}
