use crate::tests::*;

#[test]
fn custom_sort_functions_apply_and_fall_back() {
    expect(
        r#"
        local root = Instance.new("Frame")
        root.Size = UDim2.fromOffset(200, 100)
        local list = Instance.new("UIListLayout")
        list.SortOrder = Enum.SortOrder.Custom
        list.Parent = root
        local function kid(name)
            local f = Instance.new("Frame")
            f.Name = name
            f.Size = UDim2.fromOffset(50, 20)
            f.Parent = root
            return f
        end
        local b = kid("B")
        local a = kid("A")
        local c = kid("C")
        local function v(p)
            return string.format("%g,%g", p.X + 0, p.Y + 0)
        end
        local function order()
            return v(a.AbsolutePosition) .. " " .. v(b.AbsolutePosition) .. " " .. v(c.AbsolutePosition)
        end
        print("child", order())
        local descending = true
        list:SetCustomSortFunction(function(x, y)
            assert(x:IsA("GuiObject") and y:IsA("GuiObject"))
            if descending then return x.Name > y.Name end
            return x.Name < y.Name
        end)
        print("desc", order())
        descending = false
        list:ApplyLayout()
        print("asc", order())
        list:SetCustomSortFunction(function() return true end)
        list:ApplyLayout()
        print("nondeterministic", order())
        print("raises", pcall(function() list:SetCustomSortFunction(function() error("boom", 0) end) end))
        print("errors", order())
        print("invalid", pcall(function() list:SetCustomSortFunction("nope") end))
        list:SetCustomSortFunction(function(x, y) return x.Name > y.Name end)
        list:ApplyLayout()
        print("desc again", order())
        print("clear", pcall(function() list:SetCustomSortFunction(nil) end))
        print("cleared nil", order())
        print("clear again", pcall(function() list:SetCustomSortFunction() end))
        print("apply none", pcall(function() list:ApplyLayout() end))
        list:SetCustomSortFunction(function(x, y) return x.Name > y.Name end)
        list:ApplyLayout()
        print("desc twice", order())
        list.SortOrder = Enum.SortOrder.Name
        print("clear by name", pcall(function() list:SetCustomSortFunction(nil) end))
        list:ApplyLayout()
        print("by name", order())
        list.SortOrder = Enum.SortOrder.Custom
        print("child again", order())
        local frame = Instance.new("Frame")
        print("wrong class", pcall(function() return frame:ApplyLayout() end))
        print("dot", pcall(function() return list.ApplyLayout() end))
        print("dot set", pcall(function() return list.SetCustomSortFunction() end))
        "#,
        0,
        &[
            "child 0,20 0,0 0,40",
            "desc 0,40 0,20 0,0",
            "asc 0,0 0,20 0,40",
            "nondeterministic 0,0 0,20 0,40",
            "raises false Custom sort callback generated an error: boom",
            "errors 0,0 0,20 0,40",
            "invalid false Unable to cast string to Function",
            "desc again 0,40 0,20 0,0",
            "clear false Empty sort function",
            "cleared nil 0,40 0,20 0,0",
            "clear again true",
            "apply none false Empty sort function",
            "desc twice 0,40 0,20 0,0",
            "clear by name true",
            "by name 0,0 0,20 0,40",
            "child again 0,40 0,20 0,0",
            "wrong class false ApplyLayout is not a valid member of Frame \"Frame\"",
            "dot false Expected ':' not '.' calling member function ApplyLayout",
            "dot set false Expected ':' not '.' calling member function SetCustomSortFunction",
        ],
    );
}

#[test]
fn every_grid_style_layout_inherits_both_methods() {
    expect(
        r#"
        for _, class in ipairs({ "UIListLayout", "UIGridLayout", "UITableLayout", "UIPageLayout" }) do
            local root = Instance.new("Frame")
            local layout = Instance.new(class)
            layout.Parent = root
            local ok = pcall(function()
                layout:SetCustomSortFunction(function(x, y) return x.Name < y.Name end)
                layout:ApplyLayout()
                layout:SetCustomSortFunction(nil)
                layout:ApplyLayout()
            end)
            local bad = pcall(function() layout:SetCustomSortFunction(5) end)
            print(class, ok, bad)
        end
        "#,
        0,
        &[
            "UIListLayout true false",
            "UIGridLayout true false",
            "UITableLayout true false",
            "UIPageLayout true false",
        ],
    );
}

#[test]
fn custom_sorting_clears_on_nil_and_keeps_the_last_order() {
    expect(
        r#"
        local root = Instance.new("Frame")
        root.Size = UDim2.fromOffset(200, 200)
        local layout = Instance.new("UIListLayout")
        layout.Parent = root
        for i, name in { "A", "B", "C" } do
            local child = Instance.new("Frame")
            child.Name = name
            child.LayoutOrder = i
            child.Size = UDim2.fromOffset(100, 20)
            child.Parent = root
        end
        local function order()
            local items = root:QueryDescendants("Frame")
            table.sort(items, function(a, b) return a.AbsolutePosition.Y < b.AbsolutePosition.Y end)
            local names = {}
            for i, item in items do
                names[i] = item.Name
            end
            return table.concat(names)
        end
        local calls = 0
        local function descending(a, b)
            calls += 1
            return a.LayoutOrder > b.LayoutOrder
        end
        local function step(label, fn)
            calls = 0
            local ok, err = pcall(fn)
            local called = calls > 0
            print(label, ok and "ok" or err, order(), called)
        end
        step("before custom", function() layout:SetCustomSortFunction(descending) end)
        layout.SortOrder = Enum.SortOrder.Custom
        step("apply", function() layout:ApplyLayout() end)
        step("no argument", function() layout:SetCustomSortFunction() end)
        step("apply without", function() layout:ApplyLayout() end)
        step("set again", function() layout:SetCustomSortFunction(descending) end)
        step("nil", function() layout:SetCustomSortFunction(nil) end)
        step("under name", function()
            layout.SortOrder = Enum.SortOrder.Name
            layout:SetCustomSortFunction(descending)
            layout:SetCustomSortFunction()
        end)
        step("apply name", function() layout:ApplyLayout() end)
        step("custom without", function() layout.SortOrder = Enum.SortOrder.Custom end)
        "#,
        0,
        &[
            "before custom ok ABC false",
            "apply ok CBA true",
            "no argument Empty sort function CBA false",
            "apply without Empty sort function CBA false",
            "set again ok CBA true",
            "nil Empty sort function CBA false",
            "under name ok ABC false",
            "apply name ok ABC false",
            "custom without ok CBA false",
        ],
    );
}
