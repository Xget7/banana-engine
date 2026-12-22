use crate::tests::*;

#[test]
fn query_descendants_matches_filters_combinators_and_pseudos() {
    expect(
        r##"
        local root = Instance.new("Folder", workspace)
        root.Name = "QueryRoot"
        local model = Instance.new("Model", root)
        model.Name = "M"
        local a = Instance.new("Part", model)
        a.Name = "Dup"
        a.Anchored = true
        a.Position = Vector3.new(0, 0, 0)
        a:SetAttribute("FuelCapacity", 75)
        local b = Instance.new("Part", model)
        b.Name = "Dup"
        b.Anchored = true
        b.CanCollide = false
        b.Position = Vector3.new(5, 0, 0)
        b:SetAttribute("OnFire", true)
        local inner = Instance.new("Model", model)
        inner.Name = "Inner"
        local c = Instance.new("Part", inner)
        c.Name = "Deep"
        c.Anchored = true
        c.Material = Enum.Material.Glass
        c.Position = Vector3.new(50, 0, 0)
        local frame = Instance.new("Frame", root)
        frame.Name = "Hud"
        frame.Rotation = 30
        frame:AddTag("UI")
        local label = Instance.new("TextLabel", frame)
        label.Name = "Title"
        label.Text = "Hi"
        label:AddTag("UI")
        local function names(list)
            local out = {}
            for i, inst in ipairs(list) do
                out[i] = inst.Name
            end
            return table.concat(out, ",")
        end
        local function check(name, actual, expected)
            print(name, actual == expected, actual)
        end
        check("name", names(root:QueryDescendants("#Dup")), "Dup,Dup")
        check("self", names(root:QueryDescendants("Folder")), "")
        check("basepart", names(root:QueryDescendants("BasePart")), "Dup,Dup,Deep")
        check("gui", names(root:QueryDescendants("GuiObject")), "Hud,Title")
        check("tag", names(root:QueryDescendants(".UI")), "Hud,Title")
        check("compound", names(root:QueryDescendants("TextLabel.UI")), "Title")
        check("prop-false", names(root:QueryDescendants("[CanCollide = false]")), "Dup")
        check("prop-true", names(root:QueryDescendants("Part[Anchored = true]")), "Dup,Dup,Deep")
        check("prop-str", names(root:QueryDescendants("[Text = Hi]")), "Title")
        check("prop-quoted", names(root:QueryDescendants('[Text = "Hi"]')), "Title")
        check("prop-enum", names(root:QueryDescendants("[Material = Glass]")), "Deep")
        check("prop-class", names(root:QueryDescendants("[ClassName = Part]")), "Dup,Dup,Deep")
        check("attr-exists", names(root:QueryDescendants("[$FuelCapacity]")), "Dup")
        check("attr-value", names(root:QueryDescendants("[$FuelCapacity = 75]")), "Dup")
        check("attr-gt", names(root:QueryDescendants("[$FuelCapacity > 70]")), "Dup")
        check("attr-onfire", names(root:QueryDescendants("[$OnFire = true]")), "Dup")
        check("attr-absent", names(root:QueryDescendants("[$Missing]")), "")
        check("num-ge", names(root:QueryDescendants("Frame[Rotation >= 30]")), "Hud")
        check("num-gt", names(root:QueryDescendants("Frame[Rotation > 30]")), "")
        check("child", names(root:QueryDescendants("Model#M > Part")), "Dup,Dup")
        check("descendant", names(root:QueryDescendants("Model#M >> Part")), "Dup,Dup,Deep")
        check("leading-child", names(root:QueryDescendants("> Model")), "M")
        check("leading-desc", names(root:QueryDescendants(">> Frame")), "Hud")
        local overlap = root:QueryDescendants("Part#Dup, #Dup")
        assert(#overlap == 4 and overlap[1] == a and overlap[2] == b)
        assert(overlap[3] == a and overlap[4] == b)
        check("list-repeat", names(root:QueryDescendants("#Deep, #Deep")), "Deep,Deep")
        check("list-nested", names(root:QueryDescendants("Part:not(#Dup, #Dup)")), "Deep")
        check("list-order", names(root:QueryDescendants("TextLabel, Frame")), "Title,Hud")
        -- The first combinator is an implicit >> below the receiver.
        check("scope", names(root:QueryDescendants("Folder >> Model >> Part")), "")
        check("multi-desc", names(root:QueryDescendants("Model >> Model >> Part")), "Deep")
        check("nested", names(root:QueryDescendants("Model > Model > Part:not(Model#M > Part)")), "Deep")
        check("not-list", names(root:QueryDescendants("Part:not([$OnFire])")), "Dup,Deep")
        check("has-desc", names(root:QueryDescendants("Model:has(Part#Deep)")), "M,Inner")
        check("has-child", names(root:QueryDescendants("Model:has(> Part#Dup)")), "M")
        check("has-not", names(root:QueryDescendants("Frame:has(> :not(Texture))")), "Hud")

        local field = Instance.new("Folder", workspace)
        local p1 = Instance.new("Part", field)
        p1.Name = "P1"
        p1.Anchored = true
        p1.Position = Vector3.new(0, 0, 0)
        local p2 = Instance.new("Part", field)
        p2.Name = "P2"
        p2.Anchored = true
        p2.Position = Vector3.new(4, 0, 0)
        local p3 = Instance.new("Part", field)
        p3.Name = "P3"
        p3.Anchored = true
        p3.Position = Vector3.new(20, 0, 0)
        check("radius", names(field:QueryDescendants("Part:in-radius(5, #P1)")), "P1,P2")

        local function invalid(selector)
            local ok, err = pcall(function()
                return root:QueryDescendants(selector)
            end)
            return not ok and string.find(tostring(err), "Invalid selector", 1, true) ~= nil
        end
        print(
            "invalid",
            invalid(""),
            invalid("Part >"),
            invalid("Part:bogus"),
            invalid(":not("),
            invalid("Part[CanCollide]"),
            invalid(":in-radius(-1, Part)"),
            invalid("Part[CanCollide = ]")
        )

        for _, selector in { "Part[", "[", "Part[]", "Part[ = 1]", "Part[Name", "Part[Name =", "Part[$", "Part[$]" } do
            print("bracket", selector, pcall(root.QueryDescendants, root, selector))
        end

        local restricted = Instance.new("Folder", workspace)
        Instance.new("Part", restricted).Name = "Probe"
        print(
            "restricted",
            #restricted:QueryDescendants("[RobloxLocked = false]"),
            #restricted:QueryDescendants("Part[RobloxLocked = false]")
        )

        local first = root:QueryDescendants("Part")
        local second = root:QueryDescendants("Part")
        print("repeat", #first, #second, first ~= second, first[1] == a, first[2] == b)
        a.Name = "Changed"
        c:AddTag("X")
        check("changed", names(root:QueryDescendants("#Dup")), "Dup")
        check("retagged", names(root:QueryDescendants(".X")), "Deep")
        "##,
        0,
        &[
            "name true Dup,Dup",
            "self true ",
            "basepart true Dup,Dup,Deep",
            "gui true Hud,Title",
            "tag true Hud,Title",
            "compound true Title",
            "prop-false true Dup",
            "prop-true true Dup,Dup,Deep",
            "prop-str true Title",
            "prop-quoted true Title",
            "prop-enum true Deep",
            "prop-class true Dup,Dup,Deep",
            "attr-exists true Dup",
            "attr-value true Dup",
            "attr-gt true Dup",
            "attr-onfire true Dup",
            "attr-absent true ",
            "num-ge true Hud",
            "num-gt true ",
            "child true Dup,Dup",
            "descendant true Dup,Dup,Deep",
            "leading-child true M",
            "leading-desc true Hud",
            "list-repeat true Deep,Deep",
            "list-nested true Deep",
            "list-order true Title,Hud",
            "scope true ",
            "multi-desc true Deep",
            "nested true Deep",
            "not-list true Dup,Deep",
            "has-desc true M,Inner",
            "has-child true M",
            "has-not true Hud",
            "radius true P1,P2",
            "invalid true true true true true true true",
            "bracket Part[ false Expected identifier for a property name",
            "bracket [ false Expected identifier for a property name",
            "bracket Part[] false Expected identifier for a property name",
            "bracket Part[ = 1] false Expected identifier for a property name",
            "bracket Part[Name false comparison operator expected after property name",
            "bracket Part[Name = false Expected a property value",
            "bracket Part[$ false Expected identifier for an attribute name",
            "bracket Part[$] false Expected identifier for an attribute name",
            "restricted 0 0",
            "repeat 3 3 true true true",
            "changed true Dup",
            "retagged true Deep",
        ],
    );
}

#[test]
fn property_modification_tracks_writes_styles_and_resets() {
    expect(
        r##"
        local f = Instance.new("Frame")
        print("new", f:IsPropertyModified("Rotation"), f:IsPropertyModified("BackgroundColor3"))
        f.Rotation = 30
        print("set", f:IsPropertyModified("Rotation"), f:GetStyled("Rotation"))
        f.Rotation = 0
        print("default-explicit", f:IsPropertyModified("Rotation"), f.Rotation)
        f:ResetPropertyToDefault("Rotation")
        print("reset", f:IsPropertyModified("Rotation"), f.Rotation)

        local screen = Instance.new("ScreenGui", workspace)
        local sheet = Instance.new("StyleSheet", screen)
        local link = Instance.new("StyleLink", screen)
        link.StyleSheet = sheet
        local rule = Instance.new("StyleRule", sheet)
        rule.Selector = "Frame"
        rule:SetProperty("Rotation", 30)
        local styled = Instance.new("Frame", screen)
        task.wait()
        print("styled", styled:IsPropertyModified("Rotation"), styled:GetStyled("Rotation"))
        styled.Rotation = 45
        print("override", styled:IsPropertyModified("Rotation"), styled:GetStyled("Rotation"))
        rule:SetProperty("Rotation", 60)
        task.wait()
        print("kept", styled:GetStyled("Rotation"))
        styled:ResetPropertyToDefault("Rotation")
        print("reset-style-now", styled:IsPropertyModified("Rotation"), styled:GetStyled("Rotation"))
        task.wait()
        print("reset-style-later", styled:IsPropertyModified("Rotation"), styled:GetStyled("Rotation"))

        local label = Instance.new("TextLabel", screen)
        print("inherited", label:IsPropertyModified("Visible"), label.Visible)
        label.Visible = false
        print("inherited-set", label:IsPropertyModified("Visible"), label.Visible)
        local ok1, e1 = pcall(function()
            return label:IsPropertyModified("NotAProperty")
        end)
        local ok2, e2 = pcall(function()
            return label:IsPropertyModified("RobloxLocked")
        end)
        print("invalid", ok1, e1)
        print("denied", ok2, e2 == "The current thread cannot read 'RobloxLocked' (lacking capability Plugin)")
        local holder = Instance.new("Frame")
        local child = Instance.new("Folder", holder)
        child.Name = "IsPropertyModified"
        print("collision", type(holder.IsPropertyModified))
        "##,
        3,
        &[
            "new false false",
            "set true 30",
            "default-explicit true 0",
            "reset false 0",
            "styled false 30",
            "override true 45",
            "kept 45",
            "reset-style-now false 60",
            "reset-style-later false 60",
            "inherited false true",
            "inherited-set true false",
            "invalid false Invalid argument to IsPropertyModified(): Class TextLabel has no property named `NotAProperty`",
            "denied false true",
            "collision function",
        ],
    );
}

#[test]
fn get_styled_reads_defaults_overrides_pseudos_and_errors() {
    expect(
        r##"
        local f = Instance.new("Frame")
        print("default", f:GetStyled("Rotation"), f:GetStyled("BackgroundTransparency"), f:GetStyled("ClassName"))
        local screen = Instance.new("ScreenGui", workspace)
        local sheet = Instance.new("StyleSheet", screen)
        local link = Instance.new("StyleLink", screen)
        link.StyleSheet = sheet
        local rule = Instance.new("StyleRule", sheet)
        rule.Selector = "Frame"
        local styled = Instance.new("Frame", screen)
        rule:SetProperty("Rotation", 30)
        local function rotation(f) return f.Rotation end
        print("immediate", rotation(styled), styled:GetStyled("Rotation"), rotation(styled))
        print("query-raw", #screen:QueryDescendants("Frame[Rotation = 0]"))
        styled.Rotation = 45
        print("override", styled:GetStyled("Rotation"))
        rule:SetProperty("Rotation", 60)
        task.wait()
        print("kept", styled:GetStyled("Rotation"))
        styled:ResetPropertyToDefault("Rotation")
        print("restored", styled:GetStyled("Rotation"), rotation(styled))
        rule:SetProperty("Rotation", nil)
        print("removed-now", styled:GetStyled("Rotation"))
        task.wait()
        print("removed-wait", styled:GetStyled("Rotation"), styled.Rotation)

        local cornerRule = Instance.new("StyleRule", sheet)
        cornerRule.Selector = "Frame.hot::UICorner"
        cornerRule:SetProperty("CornerRadius", UDim.new(0, 20))
        local hot = Instance.new("Frame", screen)
        hot:AddTag("hot")
        print(
            "pseudo",
            hot:GetStyled("CornerRadius", "UICorner") == UDim.new(0, 20),
            hot:GetStyled("CornerRadius", "::UICorner") == UDim.new(0, 20)
        )
        hot:RemoveTag("hot")
        task.wait()
        print("pseudo-removed", hot:GetStyled("CornerRadius", "UICorner") == nil)

        local function errored(fn)
            return not pcall(fn)
        end
        print(
            "invalid",
            errored(function() return f:GetStyled("NotAProperty") end),
            errored(function() return f:GetStyled("RobloxLocked") end),
            errored(function() return f:GetStyled() end),
            errored(function() return f:GetStyled("Rotation", {}) end),
            errored(function() return f:GetStyled("Rotation", "") end)
        )
        local ok, e = pcall(function() return f:GetStyled("NotAProperty") end)
        print("message", ok, e)
        local ok2, e2 = pcall(function() return f:GetStyled("RobloxLocked") end)
        print("denied", ok2, e2 == "The current thread cannot read 'RobloxLocked' (lacking capability Plugin)")
        print("repeat", styled:GetStyled("BackgroundTransparency") == styled:GetStyled("BackgroundTransparency"))
        "##,
        3,
        &[
            "default 0 0 Frame",
            "immediate 0 30 0",
            "query-raw 1",
            "override 45",
            "kept 45",
            "restored 60 0",
            "removed-now 0",
            "removed-wait 0 0",
            "pseudo true true",
            "pseudo-removed true",
            "invalid true true true true true",
            "message false GetStyled(): No such property named `NotAProperty`",
            "denied false true",
            "repeat true",
        ],
    );
}

#[test]
fn styled_signals_fire_in_order_disconnect_and_clean_up() {
    expect(
        r##"
        local screen = Instance.new("ScreenGui", workspace)
        local sheet = Instance.new("StyleSheet", screen)
        local link = Instance.new("StyleLink", screen)
        link.StyleSheet = sheet
        local rule = Instance.new("StyleRule", sheet)
        rule.Selector = "TextLabel"
        local label = Instance.new("TextLabel", screen)
        local sig = label:GetStyledPropertyChangedSignal("Rotation")
        local events = {}
        local function log(name, count)
            table.insert(events, name .. ":" .. count)
        end
        local allConn = label.StyledPropertiesChanged:Connect(function(...)
            log("all", select("#", ...))
        end)
        local c1 = sig:Connect(function(...)
            log("rot1", select("#", ...))
        end)
        local c2 = sig:Connect(function(...)
            log("rot2", select("#", ...))
        end)
        local bg = label:GetStyledPropertyChangedSignal("BackgroundTransparency")
        local bgConn = bg:Connect(function(...)
            log("bg", select("#", ...))
        end)
        print("identity", sig == label:GetStyledPropertyChangedSignal("Rotation"), sig == bg)
        rule:SetProperty("Rotation", 30)
        task.wait()
        print("style", table.concat(events, ","))
        events = {}
        label.Rotation = 45
        label.Rotation = 45
        print("explicit", table.concat(events, ","))
        events = {}
        c1:Disconnect()
        print("disconnected", c1.Connected, c2.Connected)
        rule:SetProperty("Rotation", nil)
        task.wait()
        print("masked-removal", table.concat(events, ","), label:GetStyled("Rotation"))
        events = {}
        label:ResetPropertyToDefault("Rotation")
        print("reset", table.concat(events, ","), label:GetStyled("Rotation"))
        events = {}
        rule:SetProperty("Rotation", 75)
        task.wait()
        print("reapplied", table.concat(events, ","), label:GetStyled("Rotation"))
        events = {}
        rule:SetProperty("Rotation", nil)
        task.wait()
        print("unmasked-removal", table.concat(events, ","), label:GetStyled("Rotation"))
        events = {}
        task.wait()
        print("no-repeat", #events)
        local ok, e = pcall(function()
            return label:GetStyledPropertyChangedSignal("NotAProperty")
        end)
        print("invalid", ok, string.find(tostring(e), "not a valid property name", 1, true) ~= nil)
        events = {}
        label:Destroy()
        print("destroyed", c2.Connected, allConn.Connected, bgConn.Connected)
        rule:SetProperty("Rotation", 90)
        task.wait()
        print("after-destroy", table.concat(events, ","))
        "##,
        7,
        &[
            "identity true false",
            "style rot2:0,rot1:0,bg:0,all:0",
            "explicit ",
            "disconnected false true",
            "masked-removal rot2:0,all:0 45",
            "reset  0",
            "reapplied rot2:0,all:0 75",
            "unmasked-removal rot2:0,all:0 0",
            "no-repeat 0",
            "invalid false true",
            "destroyed false false false",
            "after-destroy ",
        ],
    );
}

#[test]
fn styled_callbacks_observe_the_final_value_and_modified_state() {
    expect(
        r#"
        local gui = Instance.new("ScreenGui", workspace)
        local sheet = Instance.new("StyleSheet", gui)
        local link = Instance.new("StyleLink", gui)
        link.StyleSheet = sheet
        local rule = Instance.new("StyleRule", sheet)
        rule.Selector = "Frame"
        local f = Instance.new("Frame", gui)
        f:GetStyledPropertyChangedSignal("Rotation"):Connect(function()
            print("changed", f.Rotation, f:GetStyled("Rotation"), f:IsPropertyModified("Rotation"))
        end)
        rule:SetProperty("Rotation", 30)
        task.wait()
        f.Rotation = 45
        f:ResetPropertyToDefault("Rotation")
        f:ResetPropertyToDefault("Rotation")
        task.wait()
        f.Rotation = 30
        print("equal", f.Rotation, f:IsPropertyModified("Rotation"))
        f:ResetPropertyToDefault("Rotation")
        link.StyleSheet = nil
        task.wait()
        print("unlinked", f:GetStyled("Rotation"))
        link.StyleSheet = sheet
        task.wait()
        f.Parent = nil
        task.wait()
        print("detached", f:GetStyled("Rotation"))
        "#,
        6,
        &[
            "changed 0 30 false",
            "equal 30 true",
            "changed 0 0 false",
            "unlinked 0",
            "changed 0 30 false",
            "changed 0 0 false",
            "detached 0",
        ],
    );
}

#[test]
fn instance_queries_validate_members_and_selectors() {
    expect(
        r##"
        local f = Instance.new("Frame")
        for _, method in {"GetStyled", "IsPropertyModified", "GetStyledPropertyChangedSignal", "QueryDescendants"} do
            Instance.new("Folder", f).Name = method
            assert(type(f[method]) == "function")
            assert(not pcall(f[method], f, {}))
            assert(not pcall(f[method], f))
            if method ~= "QueryDescendants" then
                assert(not pcall(f[method], f, "Destroy"))
                assert(not pcall(f[method], f, "RobloxLocked"))
            end
        end
        assert(not pcall(f.GetStyled, f, "Name", "::Folder"))
        local a = Instance.new("Folder", f)
        a.Name = 'Apple, "juice"]'
        a:SetAttribute("Active", false)
        assert(f:QueryDescendants('[Name = "Apple, \\"juice\\"]"][$Active]')[1] == a)
        assert(#f:QueryDescendants('[$Active = "false"]') == 0)
        assert(#f:QueryDescendants("[$Active = false]") == 1)
        for _, invalid in {"Folder,", "Folder]", "Folder:has(Part,)", "Folder#X#Y", "Folder > > Part"} do
            assert(not pcall(f.QueryDescendants, f, invalid), invalid)
        end
        assert(#f:QueryDescendants("Folder") == 5)
        print("ok")
        "##,
        0,
        &["ok"],
    );
}

#[test]
fn deferred_styled_properties_respect_permissions_and_disconnection() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().signal_behavior = SignalBehavior::Deferred;
    rt.run_source(
        "Workspace.Script",
        r##"
        local screen = Instance.new("ScreenGui", workspace)
        local panel = Instance.new("Frame", screen)
        local sheet = Instance.new("StyleSheet", screen)
        local link = Instance.new("StyleLink", screen)
        link.StyleSheet = sheet
        local rule = Instance.new("StyleRule", sheet)
        rule.Selector = "Frame"
        local signal = panel:GetStyledPropertyChangedSignal("Rotation")
        local listener = signal:Connect(function(...)
            print("event", select("#", ...), panel:GetStyled("Rotation"))
        end)
        rule:SetProperty("Rotation", 15)
        task.wait()
        print("styled", panel:GetStyled("Rotation"), panel.Rotation)
        panel.Rotation = 25
        rule:SetProperty("Rotation", 35)
        task.wait()
        panel:ResetPropertyToDefault("Rotation")
        task.wait()
        print("reset", panel:GetStyled("Rotation"), panel:IsPropertyModified("Rotation"))
        panel.Rotation = 40
        listener:Disconnect()
        rule:SetProperty("Rotation", nil)
        task.wait()
        assert(not pcall(function()
            panel:GetStyled("RobloxLocked")
        end))
        assert(not pcall(panel.IsPropertyModified, panel, "RobloxLocked"))
        assert(not pcall(panel.GetStyledPropertyChangedSignal, panel, "RobloxLocked"))
        assert(not pcall(panel.ResetPropertyToDefault, panel, "RobloxLocked"))
        assert(not pcall(panel.ResetPropertyToDefault, panel, "AbsoluteSize"))
        -- Deferred events already queued survive Destroy, while Disconnect
        -- above explicitly drops pending invocations (Creator Hub).
        local plain = panel:GetPropertyChangedSignal("Rotation")
        local final = plain:Connect(function() print("queued") end)
        panel.Rotation = 50
        screen:Destroy()
        assert(not final.Connected)
        panel.Rotation = 60
        task.wait()
        print("done")
        "##,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 7),
        [
            "event 0 15",
            "styled 15 0",
            "event 0 25",
            "reset 35 false",
            "queued",
            "done"
        ]
    );
}

#[test]
fn styled_properties_honor_core_identity() {
    let out = run_core(
        r#"
        local f = Instance.new("Frame")
        print(f:GetStyled("RobloxLocked") == f.RobloxLocked, f:IsPropertyModified("RobloxLocked"))
        print(typeof(f:GetStyledPropertyChangedSignal("RobloxLocked")))
        "#,
        0,
    );
    assert_eq!(out, ["true false", "RBXScriptSignal"]);
}

#[test]
fn linked_rule_writes_report_the_value_each_frame_ends_with() {
    expect(
        r#"
        local gui = Instance.new("ScreenGui", workspace)
        local sheet = Instance.new("StyleSheet", gui)
        local link = Instance.new("StyleLink", gui)
        link.StyleSheet = sheet
        local rule = Instance.new("StyleRule", sheet)
        rule.Selector = "Frame"
        local f = Instance.new("Frame", gui)
        f:GetStyledPropertyChangedSignal("Rotation"):Connect(function()
            print(f:GetStyled("Rotation"))
        end)
        rule:SetProperty("Rotation", 30)
        rule:SetProperties({Rotation = 45})
        rule:SetProperty("Rotation", 45)
        task.wait()
        rule:SetProperty("Rotation", 60)
        rule:SetProperty("Rotation", 45)
        task.wait()
        rule:SetProperty("Rotation", nil)
        task.wait()
        print("done")
        "#,
        4,
        &["45", "0", "done"],
    );
}

#[test]
fn modified_state_follows_stored_properties_and_tree_resets() {
    expect(
        r#"
        local gui = Instance.new("ScreenGui", workspace)
        local sheet = Instance.new("StyleSheet", gui)
        local link = Instance.new("StyleLink", gui)
        link.StyleSheet = sheet
        local rule = Instance.new("StyleRule", sheet)
        rule.Selector = "Frame"
        local f = Instance.new("Frame", gui)
        f.Name = "Panel"
        local signal = f:GetStyledPropertyChangedSignal("Transparency")
        assert(signal == f:GetStyledPropertyChangedSignal("BackgroundTransparency"))
        signal:Connect(function() print(f:GetStyled("Transparency")) end)
        rule:SetProperties({BackgroundTransparency = 0.25, Name = "Denied", Parent = workspace})
        task.wait()
        assert(f.Name == "Panel" and f.Parent == gui)
        assert(f:IsPropertyModified("Name") and f:IsPropertyModified("Parent"))
        assert(f.Transparency == 0 and not f:IsPropertyModified("Transparency"))
        f.Transparency = 0.5
        assert(f:IsPropertyModified("BackgroundTransparency"))
        f:ResetPropertyToDefault("BackgroundTransparency")
        assert(not f:IsPropertyModified("Transparency"))
        f:ResetPropertyToDefault("Name")
        f:ResetPropertyToDefault("Parent")
        print(f.Name, f.Parent, f:IsPropertyModified("Name"), f:IsPropertyModified("Parent"))
        task.wait()
        "#,
        3,
        &["0.25", "Frame nil false false", "0"],
    );
}
