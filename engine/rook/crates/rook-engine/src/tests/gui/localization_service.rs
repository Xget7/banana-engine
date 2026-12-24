use crate::tests::*;

fn localization_session() -> (Session, usize, usize) {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    let localization = service(&server, "LocalizationService");
    let table = add_under(
        &server,
        localization,
        "LocalizationTable",
        "ServiceTable",
        "",
    );
    server
        .runtime
        .world_mut()
        .dom
        .set_property_by_name(
            table,
            "Contents",
            Value::String(
                r#"[{"key":"svc","source":"Service","context":"","values":{"en-us":"Service!"}}]"#
                    .into(),
            ),
        )
        .unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "CountryProbe",
        r#"
        local players = game:GetService("Players")
        local ls = game:GetService("LocalizationService")
        players.PlayerAdded:Connect(function(player)
            local keys = {}
            for _, entries in ipairs(ls:GetTableEntries()) do
                for _, e in ipairs(entries) do table.insert(keys, e.Key) end
            end
            table.sort(keys)
            print("server", table.concat(keys, ","), ls:GetCountryRegionForPlayerAsync(player))
        end)
        "#,
    );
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
        "LocalizationProbe",
        r#"
        local players = game:GetService("Players")
        local uis = game:GetService("UserInputService")
        local ls = game:GetService("LocalizationService")
        local gui = players.LocalPlayer:WaitForChild("PlayerGui")
        local screen = Instance.new("ScreenGui")
        screen.Name = "LocalizationProbe"
        screen.Parent = gui
        local panel = Instance.new("Frame")
        panel.Name = "Panel"
        panel.Position = UDim2.fromScale(0.25, 0.25)
        panel.Size = UDim2.fromScale(0.5, 0.25)
        panel.Parent = screen
        local field = Instance.new("TextBox")
        field.Name = "Field"
        field.Size = UDim2.fromOffset(100, 30)
        field.Position = UDim2.fromOffset(0, 400)
        field.Parent = screen
        local root = Instance.new("LocalizationTable")
        root.Name = "Root"
        root:SetEntries({
            { Key = "root", Source = "Root", Context = "", Values = { ["en-us"] = "Root!" } },
        })
        local root_parent = Instance.new("LocalizationTable")
        root_parent.Name = "RootParent"
        root_parent:SetEntries({
            { Key = "parent", Source = "Parent", Context = "", Values = { ["en-us"] = "Parent!" } },
        })
        root.Parent = root_parent
        panel.RootLocalizationTable = root
        local element = Instance.new("TextLabel")
        element.Parent = panel
        task.wait(0.05)
        field:CaptureFocus()
        local function v(p)
            return string.format("%g,%g", math.round(p.X * 100) / 100 + 0, math.round(p.Y * 100) / 100 + 0)
        end
        local function order(result)
            local out = {}
            for _, entries in ipairs(result) do
                local keys = {}
                for _, e in ipairs(entries) do table.insert(keys, e.Key) end
                table.sort(keys)
                table.insert(out, table.concat(keys, "+"))
            end
            return #result, table.concat(out, "|")
        end
        local count, before = order(ls:GetTableEntries(element))
        local country = ls:GetCountryRegionForPlayerAsync(players.LocalPlayer)
        print("entries", count, before, country, v(panel.AbsolutePosition), v(panel.AbsoluteSize), panel.Visible, field:IsFocused(), uis:GetFocusedTextBox() == field)
        local bad = pcall(function() ls:GetTableEntries(5) end)
        local badcountry = pcall(function() ls:GetCountryRegionForPlayerAsync(panel) end)
        local after_count, after = order(ls:GetTableEntries(element))
        print("invalid", bad, badcountry, after_count == count and after == before, v(panel.AbsolutePosition), field:IsFocused(), uis:GetFocusedTextBox() == field)
        panel.Visible = false
        task.wait(0.05)
        local hidden_count, hidden = order(ls:GetTableEntries(element))
        print("hidden", hidden_count == count and hidden == before, panel.Visible, v(panel.AbsolutePosition), v(panel.AbsoluteSize), field:IsFocused(), uis:GetFocusedTextBox() == field)
        field:ReleaseFocus()
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let small = session.join("Small", 1).unwrap();
    let large = session.join("Large", 2).unwrap();
    session.client_mut(small).unwrap().set_viewport(320, 600);
    session.client_mut(large).unwrap().set_viewport(1920, 1080);
    session.run_for(0.6);
    (session, small, large)
}

#[test]
fn localization_entries_and_country_keep_layout_and_focus_on_two_viewports() {
    let (mut session, small, large) = localization_session();
    let small_lines = lines(session.client(small).unwrap());
    let large_lines = lines(session.client(large).unwrap());
    assert_eq!(
        small_lines,
        [
            "entries 3 root|parent| XX 80,135.5 160,135.5 true true true",
            "invalid false false true 80,135.5 true true",
            "hidden true false 80,135.5 160,135.5 true true",
        ]
    );
    assert_eq!(
        large_lines,
        [
            "entries 3 root|parent| XX 480,255.5 960,255.5 true true true",
            "invalid false false true 480,255.5 true true",
            "hidden true false 480,255.5 960,255.5 true true",
        ]
    );
    let server_lines: Vec<String> = session
        .server_mut()
        .take_log()
        .into_iter()
        .map(|e| e.message)
        .collect();
    assert_eq!(server_lines, ["server svc XX", "server svc XX"]);
}
