use crate::tests::*;

fn layout_session() -> (Session, usize, usize) {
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
        "GridStyleLayoutProbe",
        r#"
        local players = game:GetService("Players")
        local uis = game:GetService("UserInputService")
        local screen = Instance.new("ScreenGui")
        screen.Name = "LayoutProbe"
        screen.Parent = players.LocalPlayer:WaitForChild("PlayerGui")
        local panel = Instance.new("Frame")
        panel.Name = "Panel"
        panel.Position = UDim2.fromScale(0.25, 0.25)
        panel.Size = UDim2.fromScale(0.5, 0.25)
        panel.Parent = screen
        local grid = Instance.new("UIGridLayout")
        grid.Name = "Grid"
        grid.SortOrder = Enum.SortOrder.Custom
        grid.CellSize = UDim2.new(0.25, 0, 0, 40)
        grid.CellPadding = UDim2.fromOffset(10, 5)
        grid.FillDirection = Enum.FillDirection.Horizontal
        grid.FillDirectionMaxCells = 2
        grid.Parent = panel
        local function kid(name, order)
            local f = Instance.new("Frame")
            f.Name = name
            f.Size = UDim2.fromOffset(10, 10)
            f.LayoutOrder = order
            f.Parent = panel
            return f
        end
        local a = kid("A", 1)
        local b = kid("B", 2)
        local c = kid("C", 3)
        local field = Instance.new("TextBox")
        field.Name = "Field"
        field.Size = UDim2.fromOffset(100, 30)
        field.Position = UDim2.fromOffset(0, 400)
        field.Parent = screen
        local function v(p)
            return string.format("%g,%g", math.round(p.X * 100) / 100 + 0, math.round(p.Y * 100) / 100 + 0)
        end
        local function rel(f)
            return v(f.AbsolutePosition - panel.AbsolutePosition)
        end
        local function desc(items)
            local out = {}
            for _, f in ipairs(items) do
                table.insert(out, f.Name .. "@" .. rel(f) .. "/" .. v(f.AbsoluteSize))
            end
            return table.concat(out, " ")
        end
        task.wait(0.05)
        field:CaptureFocus()
        assert(field:IsFocused())
        local calls, descending, saw_children = 0, true, true
        local function compare(x, y)
            calls += 1
            if not (x:IsA("GuiObject") and y:IsA("GuiObject")) then saw_children = false end
            if descending then return x.Name > y.Name end
            return x.Name < y.Name
        end
        grid:SetCustomSortFunction(compare)
        local changed = 0
        a:GetPropertyChangedSignal("AbsolutePosition"):Connect(function() changed += 1 end)
        print("panel", v(panel.AbsolutePosition), v(panel.AbsoluteSize))
        print("initial", desc({a, b, c}), v(grid.AbsoluteContentSize), saw_children, calls > 0)
        descending, calls, changed = false, 0, 0
        grid:ApplyLayout()
        print("apply", desc({a, b, c}), changed > 0, calls > 0, field:IsFocused(), uis:GetFocusedTextBox() == field)
        calls = 0
        task.wait(0.1)
        print("idle", calls == 0, desc({a, b, c}))
        b.Name = "D"
        task.wait(0.05)
        print("rename", desc({a, b, c}), calls > 0)
        local e = kid("0", 0)
        task.wait(0.05)
        print("added", desc({a, b, c, e}), e.LayoutOrder, calls > 0)
        local before_hidden = rel(b)
        b.Visible = false
        task.wait(0.05)
        print("hidden", desc({a, b, c, e}), rel(b) == before_hidden, before_hidden)
        b.Visible = true
        task.wait(0.05)
        print("shown", desc({a, b, c, e}))
        calls = 0
        print("clear", pcall(function() grid:SetCustomSortFunction(nil) end))
        task.wait(0.05)
        print("cleared", desc({a, b, c, e}), calls == 0)
        print("focus", field:IsFocused(), uis:GetFocusedTextBox() == field)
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

/// UIGridStyleLayout's custom sort and ApplyLayout across two viewports:
/// bounds follow cell scale and panel size, the callback receives child
/// instances, ApplyLayout re-sorts changed captured state synchronously and
/// fires Changed, an added child re-sorts and a Name change doesn't, hidden
/// children keep their place and TextBox focus stays put.
#[test]
fn custom_sort_apply_and_lifecycle_match_on_two_viewports() {
    let (session, small, large) = layout_session();
    let small_lines = lines(session.client(small).unwrap());
    let large_lines = lines(session.client(large).unwrap());
    assert_eq!(
        small_lines,
        [
            "panel 80,135.5 160,135.5",
            "initial A@0,45/40,40 B@50,0/40,40 C@0,0/40,40 90,85 true true",
            "apply A@0,0/40,40 B@50,0/40,40 C@0,45/40,40 true true true true",
            "idle true A@0,0/40,40 B@50,0/40,40 C@0,45/40,40",
            "rename A@0,0/40,40 D@50,0/40,40 C@0,45/40,40 false",
            "added A@50,0/40,40 D@50,45/40,40 C@0,45/40,40 0@0,0/40,40 0 true",
            "hidden A@50,0/40,40 D@50,45/40,40 C@0,45/40,40 0@0,0/40,40 true 50,45",
            "shown A@50,0/40,40 D@50,45/40,40 C@0,45/40,40 0@0,0/40,40",
            "clear false Empty sort function",
            "cleared A@50,0/40,40 D@50,45/40,40 C@0,45/40,40 0@0,0/40,40 true",
            "focus true true",
        ]
    );
    assert_eq!(
        large_lines,
        [
            "panel 480,255.5 960,255.5",
            "initial A@0,45/240,40 B@250,0/240,40 C@0,0/240,40 490,85 true true",
            "apply A@0,0/240,40 B@250,0/240,40 C@0,45/240,40 true true true true",
            "idle true A@0,0/240,40 B@250,0/240,40 C@0,45/240,40",
            "rename A@0,0/240,40 D@250,0/240,40 C@0,45/240,40 false",
            "added A@250,0/240,40 D@250,45/240,40 C@0,45/240,40 0@0,0/240,40 0 true",
            "hidden A@250,0/240,40 D@250,45/240,40 C@0,45/240,40 0@0,0/240,40 true 250,45",
            "shown A@250,0/240,40 D@250,45/240,40 C@0,45/240,40 0@0,0/240,40",
            "clear false Empty sort function",
            "cleared A@250,0/240,40 D@250,45/240,40 C@0,45/240,40 0@0,0/240,40 true",
            "focus true true",
        ]
    );
}
