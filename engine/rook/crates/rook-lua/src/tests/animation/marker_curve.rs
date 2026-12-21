use crate::tests::*;

#[test]
fn marker_curve_empty_and_invalid_index() {
    expect(
        r#"
        local c = Instance.new("MarkerCurve")
        print("empty", c.Length, #c:GetMarkers())
        local function ok(call) return (pcall(call)) end
        print("get 1", ok(function() return c:GetMarkerAtIndex(1) end))
        print("get 0", ok(function() return c:GetMarkerAtIndex(0) end))
        print("get negative", ok(function() return c:GetMarkerAtIndex(-1) end))
        print("get string", ok(function() return c:GetMarkerAtIndex("x") end))
        c:InsertMarkerAtTime(1, "a")
        local m = c:GetMarkerAtIndex(1)
        print("after one", c.Length, m.Time, m.Value)
        print("get 2", ok(function() return c:GetMarkerAtIndex(2) end))
        "#,
        0,
        &[
            "empty 0 0",
            "get 1 false",
            "get 0 false",
            "get negative false",
            "get string false",
            "after one 1 1 a",
            "get 2 false",
        ],
    );
}

#[test]
fn marker_curve_insert_orders_and_replaces() {
    expect(
        r#"
        local c = Instance.new("MarkerCurve")
        local r1 = c:InsertMarkerAtTime(2, "two")
        print("first", r1[1], r1[2], c.Length)
        local r2 = c:InsertMarkerAtTime(0, "zero")
        print("before", r2[1], r2[2], c.Length)
        local r3 = c:InsertMarkerAtTime(1, "one")
        print("middle", r3[1], r3[2], c.Length)
        local r4 = c:InsertMarkerAtTime(1, "uno")
        print("replace", r4[1], r4[2], c.Length, c:GetMarkerAtIndex(2).Value)
        local out = {}
        for i, m in c:GetMarkers() do out[i] = m.Time .. ":" .. m.Value end
        print("order", table.concat(out, " "))
        "#,
        0,
        &[
            "first true 0 1",
            "before true 0 2",
            "middle true 1 3",
            "replace false 1 3 uno",
            "order 0:zero 1:uno 2:two",
        ],
    );
}

#[test]
fn marker_curve_duplicate_times_keep_one_marker() {
    expect(
        r#"
        local c = Instance.new("MarkerCurve")
        c:InsertMarkerAtTime(1, "a")
        c:InsertMarkerAtTime(1, "b")
        local r = c:InsertMarkerAtTime(1, "c")
        print("dupes", c.Length, r[1], r[2], c:GetMarkerAtIndex(1).Value)
        print("markers", #c:GetMarkers())
        "#,
        0,
        &["dupes 1 false 0 c", "markers 1"],
    );
}

#[test]
fn marker_curve_values_are_copies() {
    expect(
        r#"
        local c = Instance.new("MarkerCurve")
        c:InsertMarkerAtTime(1, "a")
        local m = c:GetMarkerAtIndex(1)
        m.Time = 99
        m.Value = "changed"
        print("after edit", c:GetMarkerAtIndex(1).Time, c:GetMarkerAtIndex(1).Value)
        local all = c:GetMarkers()
        all[1].Value = "changed"
        print("after list edit", c:GetMarkerAtIndex(1).Value)
        "#,
        0,
        &["after edit 1 a", "after list edit a"],
    );
}

#[test]
fn marker_curve_instances_are_independent() {
    expect(
        r#"
        local a = Instance.new("MarkerCurve")
        local b = Instance.new("MarkerCurve")
        a:InsertMarkerAtTime(1, "a")
        print("independent", a.Length, b.Length, #b:GetMarkers())
        b:InsertMarkerAtTime(2, "b")
        print("still", a.Length, b.Length, a:GetMarkerAtIndex(1).Value, b:GetMarkerAtIndex(1).Value)
        a:RemoveMarkerAtIndex(1)
        print("removed", a.Length, b.Length)
        "#,
        0,
        &["independent 1 0 0", "still 1 1 a b", "removed 0 1"],
    );
}

#[test]
fn marker_curve_remove_clamps_to_available() {
    expect(
        r#"
        local c = Instance.new("MarkerCurve")
        for i = 0, 4 do c:InsertMarkerAtTime(i, tostring(i)) end
        print("start", c.Length)
        print("remove two", c:RemoveMarkerAtIndex(2, 2), c.Length)
        print("remove default", c:RemoveMarkerAtIndex(1), c.Length)
        print("remove past end", c:RemoveMarkerAtIndex(9), c.Length)
        print("remove zero count", c:RemoveMarkerAtIndex(1, 0), c.Length)
        print("remove too many", c:RemoveMarkerAtIndex(2, 5), c.Length)
        "#,
        0,
        &[
            "start 5",
            "remove two 2 3",
            "remove default 1 2",
            "remove past end 0 2",
            "remove zero count 0 2",
            "remove too many 1 1",
        ],
    );
}

#[test]
fn marker_curve_rejects_invalid_markers() {
    expect(
        r#"
        local c = Instance.new("MarkerCurve")
        print("too long", pcall(function() return c:InsertMarkerAtTime(1, string.rep("x", 65)) end), c.Length)
        print("newline", pcall(function() return c:InsertMarkerAtTime(1, "a\nb") end), c.Length)
        print("nul", pcall(function() return c:InsertMarkerAtTime(1, "a\0b") end), c.Length)
        print("table", pcall(function() return c:InsertMarkerAtTime(1, {}) end), c.Length)
        print("time", pcall(function() return c:InsertMarkerAtTime("x", "a") end), c.Length)
        local ok = c:InsertMarkerAtTime(1, string.rep("y", 64))
        print("exactly 64", ok[1], ok[2], c.Length)
        "#,
        0,
        &[
            "too long false 0",
            "newline false 0",
            "nul false 0",
            "table false 0",
            "time false 0",
            "exactly 64 true 0 1",
        ],
    );
}

// Studio Edit 0.751.0.7511598: the returned index is 0-based even though
// GetMarkerAtIndex takes a 1-based index.
#[test]
fn marker_curve_insert_returns_zero_based_position() {
    expect(
        r#"
        local c = Instance.new("MarkerCurve")
        for _, t in { 1, 0.5, 1, -1, 0, 0.501 } do
            local r = c:InsertMarkerAtTime(t, "m" .. t)
            print(t, r[1], r[2], c.Length)
        end
        "#,
        0,
        &[
            "1 true 0 1",
            "0.5 true 0 2",
            "1 false 1 2",
            "-1 true 0 3",
            "0 true 1 4",
            "0.501 true 3 5",
        ],
    );
}

// Studio Edit 0.751.0.7511598: a fractional index rounds to the nearest
// integer, a tie away from zero, and an out-of-range index names the class.
#[test]
fn marker_curve_get_rounds_and_names_the_class() {
    expect(
        r#"
        local c = Instance.new("MarkerCurve")
        for i = 1, 5 do c:InsertMarkerAtTime(i * 100, "m" .. i) end
        for _, k in { 0.49, 0.5, 1.5, 2.5, 5.5, -0.5 } do
            local ok, m = pcall(function() return c:GetMarkerAtIndex(k) end)
            print(k, ok, ok and m.Time .. "/" .. m.Value or m)
        end
        "#,
        0,
        &[
            "0.49 false MarkerCurve index is out of range",
            "0.5 true 100/m1",
            "1.5 true 200/m2",
            "2.5 true 300/m3",
            "5.5 false MarkerCurve index is out of range",
            "-0.5 false MarkerCurve index is out of range",
        ],
    );
}

// Studio Edit 0.751.0.7511598 with count 2: the start rounds the same way,
// a start below 1 raises, a start past the end removes nothing, and an
// invalid call leaves the curve unchanged.
#[test]
fn marker_curve_remove_rounds_start_and_rejects_below_one() {
    expect(
        r#"
        local function left(c)
            local out = {}
            for _, m in c:GetMarkers() do table.insert(out, m.Value) end
            return "[" .. table.concat(out, ",") .. "]"
        end
        for _, k in { -1, 0, 0.49, 0.5, 1.5, 2, 3, 4 } do
            local c = Instance.new("MarkerCurve")
            for j = 1, 3 do c:InsertMarkerAtTime(j, "v" .. j) end
            local ok, removed = pcall(function() return c:RemoveMarkerAtIndex(k, 2) end)
            print(k, ok, removed, left(c))
            c:Destroy()
        end
        "#,
        0,
        &[
            "-1 false Invalid argument provided: startingIndex. [v1,v2,v3]",
            "0 false Invalid argument provided: startingIndex. [v1,v2,v3]",
            "0.49 false Invalid argument provided: startingIndex. [v1,v2,v3]",
            "0.5 true 2 [v3]",
            "1.5 true 2 [v1]",
            "2 true 2 [v1]",
            "3 true 1 [v1,v2]",
            "4 true 0 [v1,v2,v3]",
        ],
    );
}
