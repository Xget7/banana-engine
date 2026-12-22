use crate::tests::*;

#[test]
fn style_sheet_derives_methods() {
    expect(
        r#"
        local sheet = Instance.new("StyleSheet")
        local a = Instance.new("StyleSheet")
        a.Name = "A"
        local b = Instance.new("StyleSheet")
        b.Name = "B"
        local empty = sheet:GetDerives()
        print("empty", type(empty), #empty)
        print("set", pcall(function() return sheet:SetDerives({ a, b }) end))
        local d = sheet:GetDerives()
        print("derives", #d, d[1] == a, d[2] == b)
        local children = sheet:GetChildren()
        print("children", #children, children[1].ClassName, children[1].StyleSheet == a, children[1].Priority, children[2].StyleSheet == b, children[2].Priority)
        local frame = Instance.new("Frame")
        print("bad arg", pcall(function() sheet:SetDerives("x") end))
        print("bad item", pcall(function() sheet:SetDerives({ frame }) end))
        print("self", pcall(function() sheet:SetDerives({ sheet }) end))
        print("still", #sheet:GetDerives(), sheet:GetDerives()[1] == a)
        print("replace", pcall(function() sheet:SetDerives({ b }) end), #sheet:GetDerives(), sheet:GetDerives()[1] == b)
        print("clear", pcall(function() sheet:SetDerives({}) end), #sheet:GetDerives(), #sheet:GetChildren())
        print("wrong", pcall(function() return frame:GetDerives() end))
        print("dot", pcall(function() return sheet.GetDerives() end))
        "#,
        0,
        &[
            "empty table 0",
            "set true",
            "derives 2 true true",
            "children 2 StyleDerive true 1 true 0",
            "bad arg false Expected table argument, got string",
            "bad item false Expected StyleSheet at index 0, got Frame",
            "self false A StyleSheet cannot derive from itself",
            "still 2 true",
            "replace true 1 true",
            "clear true 0 0",
            "wrong false GetDerives is not a valid member of Frame \"Frame\"",
            "dot false Expected ':' not '.' calling member function GetDerives",
        ],
    );
}

#[test]
fn style_sheet_derives_apply_rules_by_priority_and_tokens() {
    expect(
        r#"
        local gui = Instance.new("ScreenGui")
        local target = Instance.new("Frame")
        target.Parent = gui
        local link = Instance.new("StyleLink")
        link.Parent = gui
        local theme = Instance.new("StyleSheet")
        local high = Instance.new("StyleSheet")
        local low = Instance.new("StyleSheet")
        local function rule(sheet, properties)
            local r = Instance.new("StyleRule")
            r.Selector = "Frame"
            r:SetProperties(properties)
            r.Parent = sheet
            return r
        end
        rule(theme, { BackgroundColor3 = "$Tint" })
        rule(high, { BackgroundTransparency = 0.25 })
        rule(low, { BackgroundTransparency = 0.75 })
        high:SetAttribute("Tint", Color3.new(1, 0, 0))
        low:SetAttribute("Tint", Color3.new(0, 0, 1))
        link.StyleSheet = theme
        local default_transparency = target.BackgroundTransparency
        local default_color = target.BackgroundColor3
        print("initial", target:GetStyled("BackgroundTransparency") == default_transparency, target:GetStyled("BackgroundColor3") == default_color)
        theme:SetDerives({ high, low })
        local d = theme:GetDerives()
        print("high first", #d, d[1] == high, d[2] == low, target:GetStyled("BackgroundTransparency"), target:GetStyled("BackgroundColor3") == Color3.new(1, 0, 0))
        theme:SetDerives({ low, high })
        local e = theme:GetDerives()
        print("low first", e[1] == low, e[2] == high, target:GetStyled("BackgroundTransparency"), target:GetStyled("BackgroundColor3") == Color3.new(0, 0, 1))
        theme:SetDerives({})
        print("cleared", #theme:GetDerives(), target:GetStyled("BackgroundTransparency") == default_transparency, target:GetStyled("BackgroundColor3") == default_color)
        "#,
        1,
        &[
            "initial true true",
            "high first 2 true true 0.25 true",
            "low first true true 0.75 true",
            "cleared 0 true true",
        ],
    );
}

#[test]
fn style_base_rule_methods_validate_and_fire_changes() {
    expect(
        r#"
        local sheet = Instance.new("StyleSheet")
        local a = Instance.new("StyleRule")
        local b = Instance.new("StyleRule")
        local c = Instance.new("StyleRule")
        local d = Instance.new("StyleRule")
        a.Name, b.Name, c.Name, d.Name = "A", "B", "C", "D"
        local changes = 0
        sheet.StyleRulesChanged:Connect(function() changes += 1 end)
        local function rule_list()
            local rules = sheet:GetStyleRules()
            local out = {}
            for _, r in ipairs(rules) do
                table.insert(out, r.Name .. ":" .. tostring(r.Priority) .. ":" .. (r.Parent == sheet and "child" or "other"))
            end
            return #rules .. " " .. table.concat(out, ",")
        end
        local function attempt(label, f)
            local ok, err = pcall(f)
            print(label, ok and "ok" or tostring(err))
        end
        attempt("empty", function() local r = sheet:GetStyleRules() assert(type(r) == "table" and #r == 0) end)
        attempt("insert a", function() sheet:InsertStyleRule(a) end)
        print("a", rule_list(), changes, a.Parent == sheet, a.Priority)
        attempt("insert b", function() sheet:InsertStyleRule(b, 5) end)
        print("b", rule_list(), changes, b.Priority)
        attempt("insert c", function() sheet:InsertStyleRule(c) end)
        print("c", rule_list(), changes, c.Priority)
        attempt("insert d", function() sheet:InsertStyleRule(d, -2) end)
        print("d", rule_list(), changes, d.Priority)
        attempt("insert auto", function() sheet:InsertStyleRule(d) end)
        print("auto", rule_list(), changes, d.Priority)
        attempt("bad missing", function() sheet:InsertStyleRule() end)
        attempt("bad nil", function() sheet:InsertStyleRule(nil) end)
        attempt("bad str", function() sheet:InsertStyleRule("x") end)
        attempt("bad class", function() sheet:InsertStyleRule(Instance.new("Frame")) end)
        attempt("bad sheet", function() sheet:InsertStyleRule(sheet) end)
        attempt("bad priority", function() sheet:InsertStyleRule(a, "x") end)
        print("still", rule_list(), changes)
        local parentRule = Instance.new("StyleRule")
        parentRule.Name = "Parent"
        local nested = Instance.new("StyleRule")
        nested.Name = "Nested"
        local nestedChanges = 0
        parentRule.StyleRulesChanged:Connect(function() nestedChanges += 1 end)
        attempt("nested insert", function() parentRule:InsertStyleRule(nested) end)
        print("nested", #parentRule:GetStyleRules(), parentRule:GetStyleRules()[1] == nested, nested.Parent == parentRule, nested.Priority, nestedChanges)
        attempt("cycle self", function() parentRule:InsertStyleRule(parentRule) end)
        local outer = Instance.new("StyleRule")
        outer.Name = "Outer"
        parentRule:SetStyleRules({ nested })
        outer:SetStyleRules({ parentRule })
        print("nested changes", nestedChanges)
        attempt("cycle move", function() parentRule:InsertStyleRule(outer) end)
        print("nested after", nestedChanges)
        attempt("wrong class", function() return Instance.new("Frame"):GetStyleRules() end)
        attempt("wrong insert", function() Instance.new("Frame"):InsertStyleRule(a) end)
        attempt("wrong set", function() Instance.new("Frame"):SetStyleRules({}) end)
        attempt("dot", function() return sheet.GetStyleRules() end)
        sheet:SetStyleRules({ d, a })
        print("set known", rule_list(), changes, a.Parent, d.Parent)
        local e = Instance.new("StyleRule")
        local f = Instance.new("StyleRule")
        e.Name, f.Name = "E", "F"
        attempt("set", function() sheet:SetStyleRules({ e, f }) end)
        print("set state", rule_list(), changes, a.Parent, b.Parent, c.Parent, d.Parent)
        attempt("set replace", function() sheet:SetStyleRules({ d }) end)
        print("replace", rule_list(), changes, e.Parent, f.Parent)
        attempt("set clear", function() sheet:SetStyleRules({}) end)
        print("clear", rule_list(), changes)
        attempt("set bad type", function() sheet:SetStyleRules("x") end)
        attempt("set bad item", function() sheet:SetStyleRules({ d, Instance.new("Frame") }) end)
        print("after bad item", rule_list(), changes)
        attempt("set self", function() parentRule:SetStyleRules({ parentRule }) end)
        attempt("set dup", function() sheet:SetStyleRules({ d, d }) end)
        print("after dup", rule_list(), changes, nestedChanges)
        sheet:SetStyleRules({ e, f })
        print("after set", rule_list(), changes)
        "#,
        0,
        &[
            "empty ok",
            "insert a ok",
            "a 1 A:0:child 1 true 0",
            "insert b ok",
            "b 2 A:0:child,B:5:child 2 5",
            "insert c ok",
            "c 3 A:0:child,B:5:child,C:0:child 3 0",
            "insert d ok",
            "d 4 A:0:child,B:5:child,C:0:child,D:-2:child 4 -2",
            "insert auto ok",
            "auto 4 A:0:child,B:5:child,C:0:child,D:0:child 5 0",
            "bad missing Argument 1 missing or nil",
            "bad nil Argument 1 missing or nil",
            "bad str Unable to cast value to Object",
            "bad class InsertStyleRule(): Expected StyleRule, got nil",
            "bad sheet InsertStyleRule(): Expected StyleRule, got nil",
            "bad priority Unable to cast string to int",
            "still 4 A:0:child,B:5:child,C:0:child,D:0:child 5",
            "nested insert ok",
            "nested 1 true true 0 1",
            "cycle self A StyleRule cannot contain itself",
            "nested changes 2",
            "cycle move A StyleRule cannot be moved into its descendant",
            "nested after 2",
            "wrong class GetStyleRules is not a valid member of Frame \"Frame\"",
            "wrong insert InsertStyleRule is not a valid member of Frame \"Frame\"",
            "wrong set SetStyleRules is not a valid member of Frame \"Frame\"",
            "dot Expected ':' not '.' calling member function GetStyleRules",
            "set known 0  6 nil nil",
            "set ok",
            "set state 2 E:0:child,F:1:child 7 nil nil nil nil",
            "set replace ok",
            "replace 1 D:0:child 8 nil nil",
            "set clear ok",
            "clear 0  9",
            "set bad type Expected table argument, got string",
            "set bad item Expected StyleRule at index 1, got Frame",
            "after bad item 0  9",
            "set self A StyleRule cannot contain itself",
            "set dup SetStyleRules expects an array of unique StyleRule instances",
            "after dup 0  9 2",
            "after set 2 E:0:child,F:1:child 10",
        ],
    );
}

#[test]
fn style_base_insert_and_set_apply_prioritized_rules_immediately() {
    expect(
        r#"
        local gui = Instance.new("ScreenGui")
        local target = Instance.new("Frame")
        target.Parent = gui
        local link = Instance.new("StyleLink")
        link.Parent = gui
        local sheet = Instance.new("StyleSheet")
        link.StyleSheet = sheet
        local low = Instance.new("StyleRule")
        low.Selector = "Frame"
        low:SetProperties({ BackgroundTransparency = 0.25 })
        local high = Instance.new("StyleRule")
        high.Selector = "Frame"
        high:SetProperties({ BackgroundTransparency = 0.75 })
        sheet:SetStyleRules({ low })
        local default_transparency = Instance.new("Frame").BackgroundTransparency
        print("set one", target:GetStyled("BackgroundTransparency"), low.Priority, #sheet:GetStyleRules())
        sheet:InsertStyleRule(high)
        print("insert high", high.Priority, target:GetStyled("BackgroundTransparency"))
        sheet:SetStyleRules({})
        sheet:SetStyleRules({ high, low })
        print("set order", high.Priority, low.Priority, target:GetStyled("BackgroundTransparency"))
        sheet:SetStyleRules({})
        print("clear", #sheet:GetStyleRules(), target:GetStyled("BackgroundTransparency") == default_transparency)
        "#,
        1,
        &[
            "set one 0.25 0 1",
            "insert high 0 0.75",
            "set order 0 1 0.25",
            "clear 0 true",
        ],
    );
}

#[test]
fn style_query_conditions_get_set_and_validate() {
    expect(
        r#"
        local q = Instance.new("StyleQuery")
        local function attempt(label, f)
            local ok, err = pcall(f)
            print(label, ok and "ok" or tostring(err))
        end
        local function v2(v) return v and string.format("%g,%g", v.X, v.Y) or "nil" end
        local function nr(v) return v and string.format("%g..%g", v.Min, v.Max) or "nil" end
        local function en(v) return v and v.Name or "nil" end
        attempt("empty", function()
            local c = q:GetConditions()
            assert(type(c) == "table" and next(c) == nil)
        end)
        attempt("unset", function()
            assert(q:GetCondition("MaxSize") == nil)
            assert(q:GetCondition("NoSuchCondition") == nil)
        end)
        attempt("set max", function() q:SetCondition("MaxSize", Vector2.new(200, math.huge)) end)
        local function count(t) local n = 0 for _ in pairs(t) do n += 1 end return n end
        print("max", v2(q:GetCondition("MaxSize")), count(q:GetConditions()))
        attempt("bad name", function() q:SetCondition("Size", Vector2.new(1, 1)) end)
        attempt("bad type", function() q:SetCondition("MaxSize", UDim2.new(1, 0, 1, 0)) end)
        attempt("bad enum", function() q:SetCondition("PreferredInput", Enum.DisplaySize.Small) end)
        attempt("enum", function() q:SetCondition("PreferredInput", Enum.PreferredInput.Gamepad) end)
        attempt("bool", function() q:SetCondition("ReducedMotionEnabled", true) end)
        attempt("bad bool", function() q:SetCondition("ReducedMotionEnabled", "yes") end)
        print("one", v2(q:GetCondition("MaxSize")), en(q:GetCondition("PreferredInput")), tostring(q:GetCondition("ReducedMotionEnabled")))
        attempt("multi", function()
            q:SetConditions({
                AspectRatioRange = NumberRange.new(0.5, 2.5),
                MinSize = Vector2.new(10, 20),
                PreferredTextSize = Enum.PreferredTextSize.Large,
                ViewportDisplaySize = Enum.DisplaySize.Medium,
            })
        end)
        local all = q:GetConditions()
        local keys = {}
        for k in pairs(all) do table.insert(keys, k) end
        table.sort(keys)
        print("all", table.concat(keys, ","), nr(all.AspectRatioRange), v2(all.MinSize), en(all.PreferredInput), tostring(all.ReducedMotionEnabled), en(all.PreferredTextSize), en(all.ViewportDisplaySize))
        attempt("bad dict", function() q:SetConditions("x") end)
        attempt("mixed", function()
            q:SetConditions({
                Size = Vector2.new(1, 1),
                MaxSize = Vector2.new(50, 60),
                PreferredInput = "Gamepad",
                [2] = Vector2.new(3, 4),
            })
        end)
        print("mixed", v2(q:GetCondition("MaxSize")), q:GetCondition("PreferredInput"), v2(q:GetCondition("Size")))
        all.MaxSize = Vector2.new(1, 1)
        all.Added = true
        print("copy", v2(q:GetCondition("MaxSize")), q:GetCondition("Added") == nil)
        q:SetConditions({ MaxSize = "bad", Bogus = true })
        print("invalid", q:GetCondition("MaxSize"), q:GetCondition("Bogus"), count(q:GetConditions()))
        q:SetConditions({})
        print("cleared", q:GetCondition("MaxSize"), q:GetCondition("Bogus"), count(q:GetConditions()))
        local fresh = Instance.new("StyleQuery")
        print("fresh", tostring(fresh.IsActive))
        attempt("readonly", function() fresh.IsActive = false end)
        local uis = game:GetService("UserInputService")
        local active = Instance.new("StyleQuery")
        active.Name = "Active"
        active:SetCondition("PreferredInput", uis.PreferredInput)
        active:SetCondition("ReducedMotionEnabled", false)
        local inactive = Instance.new("StyleQuery")
        inactive.Name = "Inactive"
        inactive:SetCondition("ReducedMotionEnabled", true)
        print("active", tostring(active.IsActive), tostring(inactive.IsActive))
        attempt("wrong", function() return Instance.new("Frame"):GetConditions() end)
        attempt("wrong set", function() Instance.new("Frame"):SetCondition("MaxSize", Vector2.new()) end)
        attempt("dot", function() return q.GetConditions() end)
        "#,
        0,
        &[
            "empty ok",
            "unset ok",
            "set max ok",
            "max 200,inf 1",
            "bad name ok",
            "bad type ok",
            "bad enum ok",
            "enum ok",
            "bool ok",
            "bad bool ok",
            "one 200,inf Gamepad true",
            "multi ok",
            "all AspectRatioRange,MinSize,PreferredTextSize,ViewportDisplaySize 0.5..2.5 10,20 nil nil Large Medium",
            "bad dict Unable to cast string to Dictionary",
            "mixed ok",
            "mixed 50,60 Gamepad 1,1",
            "copy 50,60 true",
            "invalid bad true 2",
            "cleared nil nil 0",
            "fresh true",
            "readonly Unable to assign property IsActive. Property is read only",
            "active true false",
            "wrong GetConditions is not a valid member of Frame \"Frame\"",
            "wrong set SetCondition is not a valid member of Frame \"Frame\"",
            "dot Expected ':' not '.' calling member function GetConditions",
        ],
    );
}

#[test]
fn style_query_selectors_apply_and_toggle_immediately() {
    expect(
        r#"
        local gui = Instance.new("ScreenGui")
        local target = Instance.new("Frame")
        target.Parent = gui
        local link = Instance.new("StyleLink")
        link.Parent = gui
        local sheet = Instance.new("StyleSheet")
        link.StyleSheet = sheet
        local query = Instance.new("StyleQuery")
        query.Name = "Theme"
        query.Parent = target
        local rule = Instance.new("StyleRule")
        rule.Selector = "@Theme"
        rule:SetProperty("BackgroundTransparency", 0.5)
        rule.Parent = sheet
        query:SetCondition("ReducedMotionEnabled", true)
        local default = Instance.new("Frame").BackgroundTransparency
        print("off", query.IsActive, target:GetStyled("BackgroundTransparency") == default)
        query:SetCondition("ReducedMotionEnabled", false)
        print("on", query.IsActive, target:GetStyled("BackgroundTransparency"))
        query:SetConditions({ ReducedMotionEnabled = true, PreferredTextSize = Enum.PreferredTextSize.Large })
        print("multi", query.IsActive, target:GetStyled("BackgroundTransparency") == default)
        query:SetCondition("PreferredTextSize", Enum.PreferredTextSize.Medium)
        print("still", query.IsActive, target:GetStyled("BackgroundTransparency") == default)
        query:SetCondition("ReducedMotionEnabled", false)
        print("back", query.IsActive, target:GetStyled("BackgroundTransparency"))
        query:Destroy()
        print("destroyed", target:GetStyled("BackgroundTransparency") == default)
        "#,
        1,
        &[
            "off false true",
            "on true 0.5",
            "multi false true",
            "still false true",
            "back true 0.5",
            "destroyed true",
        ],
    );
}

#[test]
fn style_rule_transitions_get_set_and_validate() {
    expect(
        r#"
        local rule = Instance.new("StyleRule")
        local function attempt(label, f)
            local ok, err = pcall(f)
            print(label, ok and "ok" or tostring(err))
        end
        local linear = TweenInfo.new(0.5, Enum.EasingStyle.Linear)
        local quad = TweenInfo.new(1, Enum.EasingStyle.Quad, Enum.EasingDirection.Out, 0, true, 0.2)
        attempt("empty", function()
            assert(rule:GetDefaultPropertyTransition() == nil)
            local t = rule:GetPropertyTransitions()
            assert(type(t) == "table" and next(t) == nil)
        end)
        attempt("set one", function() rule:SetPropertyTransition("BackgroundColor3", linear) end)
        print("one", rule:GetPropertyTransitions().BackgroundColor3 == linear, rule:GetDefaultPropertyTransition() == nil)
        attempt("set token", function() rule:SetPropertyTransition("BackgroundTransparency", "$DefaultTransition") end)
        print("token", rule:GetPropertyTransitions().BackgroundTransparency)
        attempt("default", function() rule:SetDefaultPropertyTransition(quad) end)
        local all = rule:GetPropertyTransitions()
        print("default", all["*"] == quad, rule:GetDefaultPropertyTransition() == quad, all.BackgroundColor3 == linear)
        attempt("remove prop", function() rule:SetPropertyTransition("BackgroundColor3", nil) end)
        local t = rule:GetPropertyTransitions()
        print("removed", t.BackgroundColor3 == nil, t.BackgroundTransparency == "$DefaultTransition", t["*"] == quad)
        attempt("replace", function()
            rule:SetPropertyTransitions({
                Size = linear,
                Rotation = quad,
                BackgroundTransparency = nil,
            })
        end)
        t = rule:GetPropertyTransitions()
        print("replace", t.Size == linear, t.Rotation == quad, t.BackgroundTransparency == nil, t["*"] == nil, rule:GetDefaultPropertyTransition() == nil)
        t.Size = quad
        t.Extra = true
        print("copy", rule:GetPropertyTransitions().Size == linear, rule:GetPropertyTransitions().Extra == nil)
        attempt("bad prop nil", function() rule:SetPropertyTransition(nil, linear) end)
        attempt("empty prop", function() rule:SetPropertyTransition("", linear) end)
        attempt("bad param num", function() rule:SetPropertyTransition("Size", 5) end)
        attempt("bad token", function() rule:SetPropertyTransition("Size", "Linear") end)
        attempt("bad default", function() rule:SetDefaultPropertyTransition(5) end)
        attempt("bad dict", function() rule:SetPropertyTransitions("x") end)
        attempt("bad entry", function() rule:SetPropertyTransitions({ Size = 5 }) end)
        print("atomic", rule:GetPropertyTransitions().Size == linear, rule:GetPropertyTransitions().Rotation == quad)
        attempt("bad key", function() rule:SetPropertyTransitions({ [1] = linear }) end)
        attempt("clear", function() rule:SetPropertyTransitions({}) end)
        print("clear", next(rule:GetPropertyTransitions()) == nil, rule:GetDefaultPropertyTransition() == nil)
        attempt("dotted", function() rule.GetPropertyTransitions() end)
        "#,
        0,
        &[
            "empty ok",
            "set one ok",
            "one true true",
            "set token ok",
            "token $DefaultTransition",
            "default ok",
            "default true true true",
            "remove prop ok",
            "removed true true true",
            "replace ok",
            "replace true true true true true",
            "copy true true",
            "bad prop nil Argument 1 missing or nil",
            "empty prop Property name cannot be empty",
            "bad param num SetPropertyTransition expects a TweenInfo, $token string, or nil",
            "bad token Transition token must start with $",
            "bad default ok",
            "bad dict Unable to cast string to Dictionary",
            "bad entry SetPropertyTransitions expects a TweenInfo, $token string, or nil",
            "atomic true true",
            "bad key Unable to cast Array to Dictionary",
            "clear ok",
            "clear true true",
            "dotted Expected ':' not '.' calling member function GetPropertyTransitions",
        ],
    );
}

#[test]
fn style_rule_transitions_animate_property_changes() {
    expect(
        r#"
        local gui = Instance.new("ScreenGui")
        local target = Instance.new("Frame")
        target.Parent = gui
        local link = Instance.new("StyleLink")
        link.Parent = gui
        local sheet = Instance.new("StyleSheet")
        link.StyleSheet = sheet
        local rule = Instance.new("StyleRule")
        rule.Selector = "Frame"
        rule:SetProperty("BackgroundTransparency", 0.25)
        rule:SetProperty("Rotation", 0)
        rule:SetProperty("Size", UDim2.fromScale(0.5, 0.5))
        rule.Parent = sheet
        task.wait(0.05)
        print("base", target:GetStyled("BackgroundTransparency"), target:GetStyled("Rotation"), target:GetStyled("Size") == UDim2.fromScale(0.5, 0.5))
        rule:SetPropertyTransition("BackgroundTransparency", TweenInfo.new(0.4, Enum.EasingStyle.Linear))
        rule:SetPropertyTransition("Rotation", TweenInfo.new(0.4, Enum.EasingStyle.Linear, Enum.EasingDirection.In, 5, true, 0.1))
        rule:SetProperty("BackgroundTransparency", 0.75)
        rule:SetProperty("Rotation", 100)
        print("start", target:GetStyled("BackgroundTransparency"), target:GetStyled("Rotation"))
        task.wait(0.1)
        local bt1, rot1 = target:GetStyled("BackgroundTransparency"), target:GetStyled("Rotation")
        print("delay", bt1 > 0.25 and bt1 < 0.75, rot1 < 40, rot1)
        task.wait(0.15)
        local bt2, rot2 = target:GetStyled("BackgroundTransparency"), target:GetStyled("Rotation")
        print("mid", bt2 > 0.4 and bt2 < 0.7, rot2 > 20 and rot2 < 70)
        task.wait(0.3)
        print("done", target:GetStyled("BackgroundTransparency"), target:GetStyled("Rotation"))
        rule:SetDefaultPropertyTransition(TweenInfo.new(0.2, Enum.EasingStyle.Linear))
        rule:SetPropertyTransition("Rotation", nil)
        rule:SetProperty("Rotation", 0)
        local r0 = target:GetStyled("Rotation")
        task.wait(0.1)
        local r1 = target:GetStyled("Rotation")
        task.wait(0.2)
        local r2 = target:GetStyled("Rotation")
        print("default", r0 == 100, r1 > 0 and r1 < 100, r2 == 0)
        rule:SetPropertyTransitions({ Size = TweenInfo.new(0.4, Enum.EasingStyle.Linear) })
        rule:SetProperty("Size", UDim2.fromScale(0.25, 0.25))
        local s0 = target:GetStyled("Size")
        task.wait(0.1)
        local s1 = target:GetStyled("Size")
        rule:SetPropertyTransitions({})
        rule:SetProperty("Size", UDim2.fromScale(1, 1))
        local s2 = target:GetStyled("Size")
        print("size", s0 == UDim2.fromScale(0.5, 0.5), s1.X.Scale > 0.25 and s1.X.Scale < 0.5, s2 == UDim2.fromScale(1, 1))
        "#,
        80,
        &[
            "base 0.25 0 true",
            "start 0.25 0",
            "delay true true 0",
            "mid true true",
            "done 0.75 100",
            "default true true true",
            "size true true true",
        ],
    );
}
