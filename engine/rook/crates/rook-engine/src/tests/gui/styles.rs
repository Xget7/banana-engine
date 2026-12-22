use crate::tests::*;

fn styles_session() -> (Session, usize, usize) {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    let starter = service(&server, "StarterPlayer");
    let scripts = add_under(
        &server,
        starter,
        "StarterPlayerScripts",
        "StarterPlayerScripts",
        "",
    );
    add_under(
        &server,
        scripts,
        "LocalScript",
        "StyleSheetProbe",
        r#"
        local players = game:GetService("Players")
        local uis = game:GetService("UserInputService")
        local gui = players.LocalPlayer:WaitForChild("PlayerGui")
        local screen = Instance.new("ScreenGui")
        screen.Name = "StyleProbe"
        screen.Parent = gui
        local panel = Instance.new("Frame")
        panel.Name = "Panel"
        panel.Position = UDim2.fromScale(0.25, 0.25)
        panel.Parent = screen
        local field = Instance.new("TextBox")
        field.Name = "Field"
        field.Size = UDim2.fromOffset(100, 30)
        field.Position = UDim2.fromOffset(0, 400)
        field.Parent = screen
        task.wait(0.05)
        field:CaptureFocus()
        local base = Instance.new("StyleSheet")
        base:SetAttribute("PanelSize", UDim2.fromScale(0.5, 0.25))
        local rule = Instance.new("StyleRule")
        rule.Selector = ".panel"
        rule:SetProperties({ Size = "$PanelSize", BackgroundTransparency = 0.25 })
        rule.Parent = base
        local theme = Instance.new("StyleSheet")
        local link = Instance.new("StyleLink")
        link.Parent = screen
        link.StyleSheet = theme
        panel:AddTag("panel")
        local function v(p)
            return string.format("%g,%g", math.round(p.X * 100) / 100 + 0, math.round(p.Y * 100) / 100 + 0)
        end
        local hits = 0
        panel:GetPropertyChangedSignal("AbsoluteSize"):Connect(function() hits += 1 end)
        theme:SetDerives({ base })
        local derives = theme:GetDerives()
        print("derived", #derives, derives[1] == base, panel:GetStyled("Size") == UDim2.fromScale(0.5, 0.25), panel:GetStyled("BackgroundTransparency"), field:IsFocused(), uis:GetFocusedTextBox() == field)
        print("bounds", v(panel.AbsolutePosition), v(panel.AbsoluteSize), hits > 0)
        base:SetAttribute("PanelSize", UDim2.fromScale(0.25, 0.25))
        task.wait()
        print("resized", v(panel.AbsolutePosition), v(panel.AbsoluteSize), panel:GetStyled("Size") == UDim2.fromScale(0.25, 0.25), field:IsFocused(), uis:GetFocusedTextBox() == field)
        panel.Visible = false
        task.wait()
        print("hidden", panel.Visible, v(panel.AbsoluteSize), field:IsFocused(), uis:GetFocusedTextBox() == field)
        theme:SetDerives({})
        task.wait()
        print("cleared", #theme:GetDerives(), v(panel.AbsoluteSize), field:IsFocused(), uis:GetFocusedTextBox() == field)
        field:ReleaseFocus()
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let small = session.join("Small", 1).unwrap();
    let large = session.join("Large", 2).unwrap();
    session.client_mut(small).unwrap().set_viewport(320, 600);
    session.client_mut(large).unwrap().set_viewport(1920, 1080);
    session.run_for(0.7);
    (session, small, large)
}

/// StyleSheet:SetDerives spawns deriving StyleDerives, applies the derived
/// sheet's tokenized rule to a tagged panel, fires layout invalidation,
/// updates bounds when the token changes, keeps visibility/focus and
/// clears back to default on two viewport sizes.
#[test]
fn style_sheet_derives_reflow_and_keep_focus_on_two_viewports() {
    let (session, small, large) = styles_session();
    let small_lines = lines(session.client(small).unwrap());
    let large_lines = lines(session.client(large).unwrap());
    assert_eq!(
        small_lines,
        [
            "derived 1 true true 0.25 true true",
            "bounds 80,135.5 160,135.5 true",
            "resized 80,135.5 80,135.5 true true true",
            "hidden false 80,135.5 true true",
            "cleared 0 0,0 true true",
        ]
    );
    assert_eq!(
        large_lines,
        [
            "derived 1 true true 0.25 true true",
            "bounds 480,255.5 960,255.5 true",
            "resized 480,255.5 480,255.5 true true true",
            "hidden false 480,255.5 true true",
            "cleared 0 0,0 true true",
        ]
    );
}

fn style_base_session() -> (Session, usize, usize) {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    let starter = service(&server, "StarterPlayer");
    let scripts = add_under(
        &server,
        starter,
        "StarterPlayerScripts",
        "StarterPlayerScripts",
        "",
    );
    add_under(
        &server,
        scripts,
        "LocalScript",
        "StyleBaseProbe",
        r#"
        local players = game:GetService("Players")
        local uis = game:GetService("UserInputService")
        local gui = players.LocalPlayer:WaitForChild("PlayerGui")
        local screen = Instance.new("ScreenGui")
        screen.Name = "StyleBaseProbe"
        screen.Parent = gui
        local panel = Instance.new("Frame")
        panel.Name = "Panel"
        panel.Position = UDim2.fromScale(0.25, 0.25)
        panel.Parent = screen
        local field = Instance.new("TextBox")
        field.Name = "Field"
        field.Size = UDim2.fromOffset(100, 30)
        field.Position = UDim2.fromOffset(0, 400)
        field.Parent = screen
        task.wait(0.05)
        field:CaptureFocus()
        local sheet = Instance.new("StyleSheet")
        sheet:SetAttribute("PanelSize", UDim2.fromScale(0.5, 0.25))
        local link = Instance.new("StyleLink")
        link.Parent = screen
        link.StyleSheet = sheet
        local base = Instance.new("StyleRule")
        base.Name = "Base"
        base.Selector = ".panel"
        base:SetProperties({ Size = "$PanelSize", BackgroundTransparency = 0.25 })
        local override = Instance.new("StyleRule")
        override.Name = "Override"
        override.Selector = ".panel"
        override:SetProperties({ Size = UDim2.fromScale(0.25, 0.25) })
        local function v(p)
            return string.format("%g,%g", math.round(p.X * 100) / 100 + 0, math.round(p.Y * 100) / 100 + 0)
        end
        local hits, changes = 0, 0
        panel:GetPropertyChangedSignal("AbsoluteSize"):Connect(function() hits += 1 end)
        sheet.StyleRulesChanged:Connect(function() changes += 1 end)
        panel:AddTag("panel")
        sheet:SetStyleRules({ base })
        task.wait(0.05)
        local rules = sheet:GetStyleRules()
        print("set", #rules, rules[1] == base, base.Priority, changes, panel:GetStyled("BackgroundTransparency"), v(panel.AbsolutePosition), v(panel.AbsoluteSize), hits > 0, field:IsFocused(), uis:GetFocusedTextBox() == field)
        sheet:InsertStyleRule(override)
        task.wait(0.05)
        rules = sheet:GetStyleRules()
        print("insert", #rules, rules[2] == override, override.Priority, changes, v(panel.AbsolutePosition), v(panel.AbsoluteSize), field:IsFocused(), uis:GetFocusedTextBox() == field)
        print("bad", pcall(function() sheet:SetStyleRules({ base, Instance.new("Frame") }) end), #sheet:GetStyleRules(), changes, base.Parent == sheet)
        sheet:SetAttribute("PanelSize", UDim2.fromScale(0.25, 0.25))
        override.Parent = nil
        task.wait(0.05)
        print("reflow", v(panel.AbsolutePosition), v(panel.AbsoluteSize), hits > 0, field:IsFocused(), uis:GetFocusedTextBox() == field)
        panel.Visible = false
        task.wait(0.05)
        print("hidden", panel.Visible, v(panel.AbsoluteSize), field:IsFocused(), uis:GetFocusedTextBox() == field)
        sheet:SetStyleRules({})
        task.wait(0.05)
        print("cleared", #sheet:GetStyleRules(), v(panel.AbsoluteSize), field:IsFocused(), uis:GetFocusedTextBox() == field)
        field:ReleaseFocus()
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let small = session.join("Small", 1).unwrap();
    let large = session.join("Large", 2).unwrap();
    session.client_mut(small).unwrap().set_viewport(320, 600);
    session.client_mut(large).unwrap().set_viewport(1920, 1080);
    session.run_for(0.8);
    (session, small, large)
}

#[test]
fn style_base_rules_reflow_and_keep_focus_on_two_viewports() {
    let (session, small, large) = style_base_session();
    let small_lines = lines(session.client(small).unwrap());
    let large_lines = lines(session.client(large).unwrap());
    assert_eq!(
        small_lines,
        [
            "set 1 true 0 1 0.25 80,135.5 160,135.5 true true true",
            "insert 2 true 0 2 80,135.5 80,135.5 true true",
            "bad false 2 2 true",
            "reflow 80,135.5 80,135.5 true true true",
            "hidden false 80,135.5 true true",
            "cleared 0 0,0 true true",
        ]
    );
    assert_eq!(
        large_lines,
        [
            "set 1 true 0 1 0.25 480,255.5 960,255.5 true true true",
            "insert 2 true 0 2 480,255.5 480,255.5 true true",
            "bad false 2 2 true",
            "reflow 480,255.5 480,255.5 true true true",
            "hidden false 480,255.5 true true",
            "cleared 0 0,0 true true",
        ]
    );
}

fn style_query_session() -> (Session, usize, usize) {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    let starter = service(&server, "StarterPlayer");
    let scripts = add_under(
        &server,
        starter,
        "StarterPlayerScripts",
        "StarterPlayerScripts",
        "",
    );
    add_under(
        &server,
        scripts,
        "LocalScript",
        "StyleQueryProbe",
        r#"
        local players = game:GetService("Players")
        local uis = game:GetService("UserInputService")
        local gui = players.LocalPlayer:WaitForChild("PlayerGui")
        local screen = Instance.new("ScreenGui")
        screen.Name = "StyleQueryProbe"
        screen.Parent = gui
        local panel = Instance.new("Frame")
        panel.Name = "Panel"
        panel.Position = UDim2.fromScale(0.25, 0.25)
        panel.Parent = screen
        local label = Instance.new("Frame")
        label.Name = "Label"
        label.Parent = panel
        panel:AddTag("panel")
        label:AddTag("label")
        local field = Instance.new("TextBox")
        field.Name = "Field"
        field.Size = UDim2.fromOffset(100, 30)
        field.Position = UDim2.fromOffset(0, 400)
        field.Parent = screen
        task.wait(0.05)
        field:CaptureFocus()
        local sheet = Instance.new("StyleSheet")
        local link = Instance.new("StyleLink")
        link.Parent = screen
        link.StyleSheet = sheet
        local function rule(selector, props, priority)
            local r = Instance.new("StyleRule")
            r.Selector = selector
            r:SetProperties(props)
            r.Priority = priority or 0
            r.Parent = sheet
            return r
        end
        rule(".panel", { Size = UDim2.fromScale(0.5, 0.25) })
        rule(".label", { Size = UDim2.fromScale(0.5, 0.25) })
        rule("@Small .label", { Size = UDim2.fromScale(1, 1), BackgroundTransparency = 0.25 }, 1)
        rule("@Large .label", { Size = UDim2.fromScale(0.25, 1), BackgroundTransparency = 0.75 }, 1)
        rule("@ViewportDisplaySizeSmall .label", { BorderSizePixel = 3 }, 2)
        rule("@ViewportDisplaySizeLarge .label", { BorderSizePixel = 5 }, 2)
        local small = Instance.new("StyleQuery")
        small.Name = "Small"
        small.Parent = panel
        small:SetConditions({
            AspectRatioRange = NumberRange.new(0.5, 2.5),
            MaxSize = Vector2.new(400, math.huge),
            MinSize = Vector2.new(0, 0),
        })
        local large = Instance.new("StyleQuery")
        large.Name = "Large"
        large.Parent = panel
        large:SetCondition("MinSize", Vector2.new(400, 0))
        local function v(p)
            return string.format("%g,%g", math.round(p.X * 100) / 100 + 0, math.round(p.Y * 100) / 100 + 0)
        end
        local gs = game:GetService("GuiService")
        local hits = 0
        label:GetPropertyChangedSignal("AbsoluteSize"):Connect(function() hits += 1 end)
        task.wait(0.05)
        local function show(tag)
            print(tag, tostring(small.IsActive), tostring(large.IsActive), gs.ViewportDisplaySize.Name,
                v(panel.AbsolutePosition), v(panel.AbsoluteSize),
                v(label.AbsolutePosition), v(label.AbsoluteSize),
                tostring(label:GetStyled("BackgroundTransparency")), label:GetStyled("BorderSizePixel"),
                hits > 0, field:IsFocused(), uis:GetFocusedTextBox() == field)
        end
        show("initial")
        local invalid = pcall(function() small:SetCondition("Size", Vector2.new(1, 1)) end)
        local invalid2 = pcall(function() small:SetCondition("MaxSize", UDim2.new(1, 0, 1, 0)) end)
        print("invalid", invalid, invalid2, small:GetCondition("MaxSize") == Vector2.new(400, math.huge))
        small:SetCondition("MaxSize", Vector2.new(100, math.huge))
        task.wait(0.05)
        show("narrow")
        small:SetCondition("MaxSize", Vector2.new(400, math.huge))
        task.wait(0.05)
        show("restored")
        panel.Visible = false
        task.wait(0.05)
        print("hidden", panel.Visible, v(label.AbsoluteSize), field:IsFocused(), uis:GetFocusedTextBox() == field)
        large:SetConditions({ MinSize = Vector2.new(100000, 0) })
        task.wait(0.05)
        show("largeoff")
        field:ReleaseFocus()
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let small = session.join("Small", 1).unwrap();
    let large = session.join("Large", 2).unwrap();
    session.client_mut(small).unwrap().set_viewport(320, 600);
    session.client_mut(large).unwrap().set_viewport(1920, 1080);
    session.run_for(0.9);
    (session, small, large)
}

#[test]
fn style_query_conditions_reflow_and_keep_focus_on_two_viewports() {
    let (session, small, large) = style_query_session();
    let small_lines = lines(session.client(small).unwrap());
    let large_lines = lines(session.client(large).unwrap());
    assert_eq!(
        small_lines,
        [
            "initial true false Small 80,135.5 160,135.5 80,135.5 160,135.5 0.25 3 true true true",
            "invalid true true false",
            "narrow false false Small 80,135.5 160,135.5 80,135.5 80,33.88 0 3 true true true",
            "restored true false Small 80,135.5 160,135.5 80,135.5 160,135.5 0.25 3 true true true",
            "hidden false 160,135.5 true true",
            "largeoff true false Small 80,135.5 160,135.5 80,135.5 160,135.5 0.25 3 true true true",
        ]
    );
    assert_eq!(
        large_lines,
        [
            "initial false true Large 480,255.5 960,255.5 480,255.5 240,255.5 0.75 5 true true true",
            "invalid true true false",
            "narrow false true Large 480,255.5 960,255.5 480,255.5 240,255.5 0.75 5 true true true",
            "restored false true Large 480,255.5 960,255.5 480,255.5 240,255.5 0.75 5 true true true",
            "hidden false 240,255.5 true true",
            "largeoff false false Large 480,255.5 960,255.5 480,255.5 480,63.88 0 5 true true true",
        ]
    );
}

fn style_transition_session() -> (Session, usize, usize) {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    let starter = service(&server, "StarterPlayer");
    let scripts = add_under(
        &server,
        starter,
        "StarterPlayerScripts",
        "StarterPlayerScripts",
        "",
    );
    add_under(
        &server,
        scripts,
        "LocalScript",
        "StyleTransitionProbe",
        r#"
        local players = game:GetService("Players")
        local uis = game:GetService("UserInputService")
        local gui = players.LocalPlayer:WaitForChild("PlayerGui")
        local screen = Instance.new("ScreenGui")
        screen.Name = "StyleTransitionProbe"
        screen.Parent = gui
        local panel = Instance.new("Frame")
        panel.Name = "Panel"
        panel.Position = UDim2.fromScale(0.25, 0.25)
        panel.Parent = screen
        local field = Instance.new("TextBox")
        field.Name = "Field"
        field.Size = UDim2.fromOffset(100, 30)
        field.Position = UDim2.fromOffset(0, 400)
        field.Parent = screen
        task.wait(0.05)
        field:CaptureFocus()
        local sheet = Instance.new("StyleSheet")
        local link = Instance.new("StyleLink")
        link.Parent = screen
        link.StyleSheet = sheet
        local rule = Instance.new("StyleRule")
        rule.Selector = "Frame"
        rule:SetProperty("Size", UDim2.fromScale(0.5, 0.25))
        rule.Parent = sheet
        local function v(p)
            return string.format("%g,%g", math.round(p.X * 100) / 100 + 0, math.round(p.Y * 100) / 100 + 0)
        end
        local hits = 0
        panel:GetPropertyChangedSignal("AbsoluteSize"):Connect(function() hits += 1 end)
        task.wait(0.05)
        rule:SetPropertyTransition("Size", TweenInfo.new(0.4, Enum.EasingStyle.Linear))
        rule:SetProperty("Size", UDim2.fromScale(0.25, 0.25))
        local start = panel.AbsoluteSize
        task.wait(0.2)
        local mid = panel.AbsoluteSize
        print("mid", mid.X > start.X * 0.5 and mid.X < start.X, panel:GetStyled("Size") ~= UDim2.fromScale(0.5, 0.25), field:IsFocused(), uis:GetFocusedTextBox() == field)
        task.wait(0.3)
        print("size", v(panel.AbsolutePosition), v(panel.AbsoluteSize), hits > 0, field:IsFocused(), uis:GetFocusedTextBox() == field)
        rule:SetDefaultPropertyTransition(TweenInfo.new(0.2, Enum.EasingStyle.Linear))
        rule:SetProperty("BackgroundTransparency", 0.5)
        local bt0 = panel:GetStyled("BackgroundTransparency")
        task.wait(0.1)
        local bt1 = panel:GetStyled("BackgroundTransparency")
        task.wait(0.2)
        local bt2 = panel:GetStyled("BackgroundTransparency")
        print("default", bt0 == 0, bt1 > 0 and bt1 < 0.5, bt2 == 0.5)
        local before = rule:GetPropertyTransitions()
        local ok = pcall(function() rule:SetPropertyTransition("Size", 5) end)
        local unchanged = rule:GetPropertyTransitions().Size == before.Size and rule:GetPropertyTransitions()["*"] == before["*"]
        print("bad", ok, unchanged)
        local hidden_bounds = v(panel.AbsoluteSize)
        panel.Visible = false
        task.wait(0.05)
        print("hidden", panel.Visible, v(panel.AbsoluteSize) == hidden_bounds, field:IsFocused(), uis:GetFocusedTextBox() == field)
        field:ReleaseFocus()
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let small = session.join("Small", 1).unwrap();
    let large = session.join("Large", 2).unwrap();
    session.client_mut(small).unwrap().set_viewport(320, 600);
    session.client_mut(large).unwrap().set_viewport(1920, 1080);
    session.run_for(1.4);
    (session, small, large)
}

#[test]
fn style_rule_transitions_reflow_and_keep_focus_on_two_viewports() {
    let (session, small, large) = style_transition_session();
    let small_lines = lines(session.client(small).unwrap());
    let large_lines = lines(session.client(large).unwrap());
    assert_eq!(
        small_lines,
        [
            "mid true true true true",
            "size 80,135.5 80,135.5 true true true",
            "default true true true",
            "bad false true",
            "hidden false true true true",
        ]
    );
    assert_eq!(
        large_lines,
        [
            "mid true true true true",
            "size 480,255.5 480,255.5 true true true",
            "default true true true",
            "bad false true",
            "hidden false true true true",
        ]
    );
}

#[test]
fn styling_a_property_changes_only_what_layout_reads_from_it() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    let starter = service(&server, "StarterPlayer");
    let scripts = add_under(
        &server,
        starter,
        "StarterPlayerScripts",
        "StarterPlayerScripts",
        "",
    );
    add_under(
        &server,
        scripts,
        "LocalScript",
        "StyleChanged",
        r#"
        local screen = Instance.new("ScreenGui")
        screen.Parent = game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
        local panel = Instance.new("Frame")
        panel.Size = UDim2.fromOffset(100, 50)
        panel.Parent = screen
        local sheet = Instance.new("StyleSheet")
        sheet.Parent = screen
        local link = Instance.new("StyleLink")
        link.StyleSheet = sheet
        link.Parent = screen
        local rule = Instance.new("StyleRule")
        rule.Selector = "Frame"
        rule.Parent = sheet
        task.wait(0.1)
        local names = {}
        panel.Changed:Connect(function(name) table.insert(names, name) end)
        panel:GetStyledPropertyChangedSignal("Rotation"):Connect(function() table.insert(names, "styled") end)
        local function step(label, fn)
            table.clear(names)
            fn()
            local now = table.concat(names, " ")
            table.clear(names)
            task.wait(0.1)
            print(label, now, "|", table.concat(names, " "))
        end
        step("rule", function() rule:SetProperty("Rotation", 15) end)
        step("other", function() rule:SetProperty("BackgroundTransparency", 0.5) end)
        step("write", function() panel.Rotation = 25 end)
        step("under", function() rule:SetProperty("Rotation", 35) end)
        step("reset", function() panel:ResetPropertyToDefault("Rotation") end)
        step("detach", function() panel.Parent = nil end)
        step("attach", function() panel.Parent = screen end)
        step("removed", function() rule:SetProperty("Rotation", nil) end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let client = session.join("Solo", 1).unwrap();
    session.run_for(1.5);
    assert_eq!(
        lines(session.client(client).unwrap()),
        [
            "rule  | styled AbsoluteRotation",
            "other  | ",
            "write Rotation | AbsoluteRotation",
            "under  | styled",
            "reset Rotation | AbsoluteRotation",
            "detach Parent | styled",
            "attach Parent | styled",
            "removed  | styled AbsoluteRotation",
        ]
    );
}
