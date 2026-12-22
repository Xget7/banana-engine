use rook_dom::Dom;

use crate::Runtime;
use crate::runtime::scheduler::Clock;
use crate::tests::*;

#[test]
fn shared_table_registry_creates_registers_replaces_and_unregisters() {
    expect(
        r##"
        local registry = game:GetService("SharedTableRegistry")
        print(registry.ClassName, registry:IsA("Instance"))
        local created = registry:GetSharedTable("main")
        print(typeof(created), SharedTable.size(created), SharedTable.isFrozen(created))
        created.kept = true
        local again = registry:GetSharedTable("main")
        print(created == again, rawequal(created, again), again.kept)
        local other = registry:GetSharedTable("other")
        print(created == other, SharedTable.size(other))
        local custom = SharedTable.new({ value = 7 })
        local setCount = select("#", registry:SetSharedTable("main", custom))
        print(setCount, registry:GetSharedTable("main") == custom, registry:GetSharedTable("main").value)
        registry:SetSharedTable("main", nil)
        print(select("#", registry:SetSharedTable("main", nil)))
        local fresh = registry:GetSharedTable("main")
        print(fresh ~= custom, SharedTable.size(fresh), custom.value, created.kept)
        registry:SetSharedTable("alias", custom)
        print(registry:GetSharedTable("alias") == custom, registry:GetSharedTable("main") ~= custom)
        registry:SetSharedTable("alias", nil)
        "##,
        0,
        &[
            "SharedTableRegistry true",
            "SharedTable 0 false",
            "true false true",
            "false 0",
            "0 true 7",
            "0",
            "true 0 7 true",
            "true true",
        ],
    );
}

#[test]
fn shared_table_registry_argument_errors() {
    expect(
        r#"
        local registry = game:GetService("SharedTableRegistry")
        local function report(label, fn)
            local ok, err = pcall(fn)
            print(label, ok, err)
        end
        report("get missing", function() registry:GetSharedTable() end)
        report("get nil", function() registry:GetSharedTable(nil) end)
        report("get table", function() registry:GetSharedTable({}) end)
        report("get boolean", function() registry:GetSharedTable(true) end)
        report("set missing name", function() registry:SetSharedTable(nil, nil) end)
        report("set no args", function() registry:SetSharedTable() end)
        report("set string", function() registry:SetSharedTable("x", "st") end)
        report("set function", function() registry:SetSharedTable("x", function() end) end)
        report("set instance", function() registry:SetSharedTable("x", Instance.new("Part")) end)
        "#,
        0,
        &[
            "get missing false Argument 1 missing or nil",
            "get nil false Argument 1 missing or nil",
            "get table true nil",
            "get boolean true nil",
            "set missing name false Argument 1 missing or nil",
            "set no args false Argument 1 missing or nil",
            "set string false Unable to cast string to SharedTable",
            "set function false Unable to cast Function to SharedTable",
            "set instance false Unable to cast Instance to SharedTable",
        ],
    );
}

#[test]
fn shared_table_registries_are_isolated_per_data_model() {
    let server = run(
        r#"
        local registry = game:GetService("SharedTableRegistry")
        local st = registry:GetSharedTable("shared")
        st.from = "server"
        print(st.from, SharedTable.size(st))
        "#,
        0,
    );
    assert_eq!(server, ["server 1"]);

    let fresh = run(
        r#"
        local registry = game:GetService("SharedTableRegistry")
        local st = registry:GetSharedTable("shared")
        print(st.from, SharedTable.size(st))
        "#,
        0,
    );
    assert_eq!(fresh, ["nil 0"]);

    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.Client",
        r#"
        local registry = game:GetService("SharedTableRegistry")
        local st = registry:GetSharedTable("shared")
        print(typeof(st), SharedTable.size(st), SharedTable.isFrozen(st))
        st.from = "client"
        print(registry:GetSharedTable("shared").from)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(finish(&rt, 0), ["SharedTable 0 false", "client"]);
}

#[test]
fn shared_tables_store_supported_values_and_nested_tables() {
    expect(
        r#"
        local st = SharedTable.new()
        print(typeof(st), SharedTable.size(st), SharedTable.isFrozen(st))
        st[1] = "a"
        st["x"] = true
        st.y = 5
        st[0] = "zero"
        st[4294967295] = "max"
        st["vector"] = Vector3.new(1, 2, 3)
        st["vector2"] = Vector2.new(4, 5)
        st["cframe"] = CFrame.new(1, 2, 3)
        st["color"] = Color3.fromRGB(10, 20, 30)
        st["enum"] = Enum.Material.Wood
        st["nested"] = SharedTable.new({ a = 1 })
        print(st[1], st.x, st["y"], st[0], st[4294967295])
        print(
            st.vector == Vector3.new(1, 2, 3),
            st.vector2 == Vector2.new(4, 5),
            st.cframe == CFrame.new(1, 2, 3),
            st.color == Color3.fromRGB(10, 20, 30)
        )
        print(typeof(st.enum), st.enum == Enum.Material.Wood, typeof(st.nested), st.nested.a, st.missing, SharedTable.size(st))
        st[1] = nil
        print(st[1], SharedTable.size(st))
        local t = { x = 1, y = 2, z = { "a", "b", "c" } }
        local built = SharedTable.new(t)
        print(built.x, built.y, built.z[1], built.z[2], built.z[3], typeof(built.z), SharedTable.size(built))
        local array = SharedTable.new({ 1, 2, 3 })
        print(array[3], SharedTable.size(array))
        "#,
        0,
        &[
            "SharedTable 0 false",
            "a true 5 zero max",
            "true true true true",
            "EnumItem true SharedTable 1 nil 11",
            "nil 10",
            "1 2 a b c SharedTable 3",
            "3 3",
        ],
    );
}

#[test]
fn shared_tables_reject_invalid_keys_and_values() {
    expect(
        r#"
        local st = SharedTable.new()
        local function report(label, fn)
            local ok, err = pcall(fn)
            print(label, ok, err)
        end
        report("bool key", function() st[true] = 1 end)
        report("neg key", function() st[-1] = 1 end)
        report("fraction key", function() st[1.5] = 1 end)
        report("overflow key", function() st[4294967296] = 1 end)
        report("nan key", function() st[0/0] = 1 end)
        report("inf key", function() st[math.huge] = 1 end)
        report("table key", function() st[{}] = 1 end)
        report("nil key write", function() st[nil] = 1 end)
        report("nil key read", function() return st[nil] end)
        report("read bool key", function() return st[true] end)
        report("function value", function() st["f"] = function() end end)
        report("table value", function() st["t"] = {} end)
        report("instance value", function() st["i"] = Instance.new("Part") end)
        report("thread value", function() st["th"] = coroutine.create(function() end) end)
        report("bad constructor", function() SharedTable.new(5) end)
        report("bad constructor key", function() SharedTable.new({ [true] = 1 }) end)
        report("bad constructor value", function() SharedTable.new({ [1] = function() end }) end)
        print(SharedTable.size(st))
        "#,
        0,
        &[
            "bool key false invalid SharedTable key of type boolean",
            "neg key false invalid SharedTable key of type number",
            "fraction key false invalid SharedTable key of type number",
            "overflow key false invalid SharedTable key of type number",
            "nan key false invalid SharedTable key of type number",
            "inf key false invalid SharedTable key of type number",
            "table key false invalid SharedTable key of type table",
            "nil key write false invalid SharedTable key of type nil",
            "nil key read false invalid SharedTable key of type nil",
            "read bool key false invalid SharedTable key of type boolean",
            "function value false invalid SharedTable value of type function",
            "table value false invalid SharedTable value of type table",
            "instance value false invalid SharedTable value of type Instance",
            "thread value false invalid SharedTable value of type thread",
            "bad constructor false invalid argument #1 to 'new' (table expected, got number)",
            "bad constructor key false invalid SharedTable key of type boolean",
            "bad constructor value false invalid SharedTable value of type function",
            "0",
        ],
    );
}

/// Iteration order is sorted for deterministic tests, not a Roblox
/// measurement; the Creator Hub only shows generic-for examples.
#[test]
fn shared_tables_iterate_entries() {
    expect(
        r#"
        local st = SharedTable.new({ ["b"] = 2, ["a"] = 1, [1] = "one", [0] = "zero" })
        local parts = {}
        for k, v in st do
            table.insert(parts, tostring(k) .. "=" .. tostring(v))
        end
        print(table.concat(parts, ","))
        local copy = SharedTable.clone(st, false)
        local count = 0
        for k, v in copy do
            count += 1
        end
        print(count, SharedTable.size(copy))
        "#,
        0,
        &["0=zero,1=one,a=1,b=2", "4 4"],
    );
}

#[test]
fn shared_table_clone_shallow_deep_and_frozen() {
    expect(
        r#"
        local original = SharedTable.new()
        original.a = "original a"
        original.b = "original b"
        original.c = SharedTable.new()
        original.c.d = "original d"
        local shallow = SharedTable.clone(original, false)
        shallow.a = "new a"
        shallow.c.d = "new d"
        print(original.a, shallow.a, original.c == shallow.c, original.c.d)
        print(SharedTable.isFrozen(shallow), shallow == original)
        local deep = SharedTable.clone(original, true)
        deep.a = "deep a"
        deep.c.d = "deep d"
        print(original.a, deep.a, original.c ~= deep.c, original.c.d, deep.c.d)
        print(SharedTable.isFrozen(deep))
        local frozen = SharedTable.cloneAndFreeze(original, false)
        print(SharedTable.isFrozen(frozen), frozen.c == original.c, frozen.a, frozen.c.d)
        print(SharedTable.isFrozen(original))
        local deepFrozen = SharedTable.cloneAndFreeze(original, true)
        print(
            SharedTable.isFrozen(deepFrozen),
            SharedTable.isFrozen(deepFrozen.c),
            frozen.c == deepFrozen.c,
            deepFrozen.c.d
        )
        local function report(label, fn)
            local ok, err = pcall(fn)
            print(label, ok, err)
        end
        report("frozen set", function() frozen.a = "x" end)
        report("frozen remove", function() frozen.b = nil end)
        report("frozen clear", function() SharedTable.clear(frozen) end)
        report("frozen increment", function() SharedTable.increment(frozen, "a", 1) end)
        report("frozen update", function() SharedTable.update(frozen, "a", function() return 1 end) end)
        print(frozen.a, SharedTable.size(frozen))
        local thawed = SharedTable.clone(frozen, false)
        thawed.a = "thawed"
        print(SharedTable.isFrozen(thawed), thawed.a, frozen.a)
        "#,
        0,
        &[
            "original a new a true new d",
            "false false",
            "original a deep a true new d deep d",
            "false",
            "true true original a new d",
            "false",
            "true true false new d",
            "frozen set false Attempt to modify a frozen SharedTable",
            "frozen remove false Attempt to modify a frozen SharedTable",
            "frozen clear false Attempt to modify a frozen SharedTable",
            "frozen increment false Attempt to modify a frozen SharedTable",
            "frozen update false Attempt to modify a frozen SharedTable",
            "original a 3",
            "false thawed original a",
        ],
    );
}

#[test]
fn shared_table_increment_returns_previous_value_and_checks_types() {
    expect(
        r#"
        local st = SharedTable.new()
        st.x = 1
        local old = SharedTable.increment(st, "x", 2.5)
        print(old, st.x)
        local before = SharedTable.size(st)
        st[3] = 4
        print(SharedTable.increment(st, 3, -4), st[3], SharedTable.size(st) == before + 1)
        local function report(label, fn)
            local ok, err = pcall(fn)
            print(label, ok, err)
        end
        report("increment missing", function() return SharedTable.increment(st, "missing", 1) end)
        st.text = "test"
        report("increment text", function() return SharedTable.increment(st, "text", 1) end)
        report("increment bad key", function() return SharedTable.increment(st, true, 1) end)
        report("increment missing delta", function() return SharedTable.increment(st, "x") end)
        report("increment missing table", function() return SharedTable.increment(nil, "x", 1) end)
        report("increment wrong table", function() return SharedTable.increment(1, "x", 1) end)
        "#,
        0,
        &[
            "1 3.5",
            "4 0 true",
            "increment missing false SharedTable key not found",
            "increment text false SharedTable value is not a number",
            "increment bad key false invalid SharedTable key of type boolean",
            "increment missing delta false Argument 3 missing or nil",
            "increment missing table false Argument 1 missing or nil",
            "increment wrong table false invalid argument #1 to 'increment' (SharedTable expected, got number)",
        ],
    );
}

#[test]
fn shared_table_update_applies_callback_results_and_retries_races() {
    expect(
        r#"
        local st = SharedTable.new()
        st.x = "abcd"
        local result = SharedTable.update(st, "x", function(v)
            print("seen", v)
            return v .. "e"
        end)
        print(result, st.x)
        SharedTable.update(st, "missing", function(v)
            print("missing seen", v)
            return 5
        end)
        print(st.missing, SharedTable.size(st))
        SharedTable.update(st, "x", function(v)
            return nil
        end)
        print(st.x, SharedTable.size(st))
        local calls = 0
        st.count = 1
        SharedTable.update(st, "count", function(v)
            calls += 1
            if calls == 1 then
                st.count = 10
            end
            return v + 1
        end)
        print("retry", calls, st.count)
        local ok, err = pcall(function()
            SharedTable.update(st, "count", function()
                error("boom")
            end)
        end)
        print("callback error", ok, err, st.count)
        local function report(label, fn)
            local ok, err = pcall(fn)
            print(label, ok, err)
        end
        report("update invalid result", function()
            SharedTable.update(st, "count", function() return function() end end)
        end)
        report("update missing function", function() SharedTable.update(st, "count") end)
        report("update bad function", function() SharedTable.update(st, "count", "x") end)
        report("update bad key", function() SharedTable.update(st, true, function() end) end)
        report("update missing table", function() SharedTable.update(nil, "count", function() end) end)
        print(st.count)
        "#,
        0,
        &[
            "seen abcd",
            "nil abcde",
            "missing seen nil",
            "5 2",
            "nil 1",
            "retry 2 11",
            "callback error false Workspace.Script:30: boom 11",
            "update invalid result false invalid SharedTable value of type function",
            "update missing function false Argument 3 missing or nil",
            "update bad function false invalid argument #3 to 'update' (function expected, got string)",
            "update bad key false invalid SharedTable key of type boolean",
            "update missing table false Argument 1 missing or nil",
            "11",
        ],
    );
}

#[test]
fn shared_table_generic_member_argument_errors() {
    expect(
        r#"
        local function report(label, fn)
            local ok, err = pcall(fn)
            print(label, ok, err)
        end
        report("clone missing", function() SharedTable.clone() end)
        report("clone non table", function() SharedTable.clone({}) end)
        report("clone bad deep", function() SharedTable.clone(SharedTable.new(), "yes") end)
        report("cloneAndFreeze missing", function() SharedTable.cloneAndFreeze() end)
        report("clear missing", function() SharedTable.clear() end)
        report("size missing", function() SharedTable.size() end)
        report("isFrozen non table", function() SharedTable.isFrozen(1) end)
        "#,
        0,
        &[
            "clone missing false Argument 1 missing or nil",
            "clone non table false invalid argument #1 to 'clone' (SharedTable expected, got table)",
            "clone bad deep false Unable to cast string to bool",
            "cloneAndFreeze missing false Argument 1 missing or nil",
            "clear missing false Argument 1 missing or nil",
            "size missing false Argument 1 missing or nil",
            "isFrozen non table false invalid argument #1 to 'isFrozen' (SharedTable expected, got number)",
        ],
    );
}

#[test]
fn shared_tables_can_form_recursive_graphs_and_clone_them() {
    expect(
        r#"
        local t = {}
        t.self = t
        local st = SharedTable.new(t)
        print(st.self == st)
        st.other = st
        print(st.other == st, SharedTable.size(st))
        local deep = SharedTable.clone(st, true)
        print(deep ~= st, deep.self == deep, deep.other == deep, SharedTable.size(deep))
        local frozen = SharedTable.cloneAndFreeze(st, true)
        print(
            SharedTable.isFrozen(frozen),
            SharedTable.isFrozen(frozen.self),
            frozen.self == frozen,
            frozen.self == frozen.other
        )
        "#,
        0,
        &["true", "true 2", "true true true 2", "true true true true"],
    );
}

#[test]
fn a_shared_table_prints_its_name_and_sixteen_hex_digits() {
    expect(
        r#"
        local registry = game:GetService("SharedTableRegistry")
        local st = registry:GetSharedTable("printed")
        local text = tostring(st)
        print(#text, text:match("^SharedTable: 0x[0-9a-f]+$") == text)
        print(text == tostring(st), text == tostring(registry:GetSharedTable("printed")))
        st.value = 1
        print(text == tostring(st))
        local outer = SharedTable.new({ inner = st })
        print(outer.inner == st, rawequal(outer.inner, st), tostring(outer.inner) == tostring(outer.inner))
        print(text == tostring(outer.inner), text == tostring(outer), text == tostring(SharedTable.clone(st)))
        "#,
        0,
        &[
            "31 true",
            "true false",
            "true",
            "true false false",
            "false false false",
        ],
    );
}
