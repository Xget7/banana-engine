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
        list:SetCustomSortFunction(function() error("boom") end)
        list:ApplyLayout()
        print("errors", order())
        print("invalid", pcall(function() list:SetCustomSortFunction("nope") end))
        list:SetCustomSortFunction(function(x, y) return x.Name > y.Name end)
        list:ApplyLayout()
        print("desc again", order())
        list:SetCustomSortFunction(nil)
        print("cleared nil", order())
        list:SetCustomSortFunction(function(x, y) return x.Name > y.Name end)
        list:ApplyLayout()
        print("desc twice", order())
        list:SetCustomSortFunction()
        print("cleared missing", order())
        list:ApplyLayout()
        print("applied child", order())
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
            "errors 0,0 0,20 0,40",
            "invalid false invalid argument #1 to 'SetCustomSortFunction' (function expected, got string)",
            "desc again 0,40 0,20 0,0",
            "cleared nil 0,20 0,0 0,40",
            "desc twice 0,40 0,20 0,0",
            "cleared missing 0,20 0,0 0,40",
            "applied child 0,20 0,0 0,40",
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
