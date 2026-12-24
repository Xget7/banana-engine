use crate::tests::*;

#[test]
fn localization_table_contents_replicate_but_service_tables_do_not() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    let replicated = service(&server, "ReplicatedStorage");
    let shared = add_under(&server, replicated, "LocalizationTable", "Shared", "");
    server
        .runtime
        .world_mut()
        .dom
        .set_property_by_name(
            shared,
            "Contents",
            Value::String(
                r#"[{"key":"shared","source":"Shared","context":"","values":{"en-us":"Shared!"}}]"#
                    .into(),
            ),
        )
        .unwrap();
    let localization = service(&server, "LocalizationService");
    let service_table = add_under(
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
            service_table,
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
        "Mutate",
        r#"
        local rs = game:GetService("ReplicatedStorage")
        local ls = game:GetService("LocalizationService")
        local players = game:GetService("Players")
        local shared = rs:WaitForChild("Shared")
        players.PlayerAdded:Connect(function()
            task.wait(0.3)
            shared:SetEntryValue("shared", "Shared", "", "de-de", "Geteilt")
            shared:SetEntryValue("late", "", "", "en-us", "Late")
            local keys = {}
            for _, entries in ipairs(ls:GetTableEntries()) do
                for _, e in ipairs(entries) do table.insert(keys, e.Key) end
            end
            table.sort(keys)
            print("server", table.concat(keys, ","))
        end)
        "#,
    );
    add_local_script(
        &server,
        "Probe",
        r#"
        local rs = game:GetService("ReplicatedStorage")
        local ls = game:GetService("LocalizationService")
        local players = game:GetService("Players")
        local shared = rs:WaitForChild("Shared")
        local screen = Instance.new("ScreenGui")
        screen.Name = "Probe"
        local element = Instance.new("TextLabel")
        element.Parent = screen
        screen.RootLocalizationTable = shared
        screen.Parent = players.LocalPlayer:WaitForChild("PlayerGui")
        local function order(result)
            local out = {}
            for _, entries in ipairs(result) do
                local keys = {}
                for _, e in ipairs(entries) do
                    local values = {}
                    for k, v in pairs(e.Values) do table.insert(values, k .. "=" .. v) end
                    table.sort(values)
                    table.insert(keys, e.Key .. ":" .. e.Source .. ":" .. table.concat(values, ","))
                end
                table.sort(keys)
                table.insert(out, table.concat(keys, "+"))
            end
            return #result, table.concat(out, "|")
        end
        task.wait(0.1)
        local n, before = order(ls:GetTableEntries(element))
        print("client before", n, before)
        task.wait(0.5)
        n, after = order(ls:GetTableEntries(element))
        print("client after", n, after)
        print("client service", #ls:GetTableEntries())
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let first = session.join("First", 1).unwrap();
    let second = session.join("Second", 2).unwrap();
    session.run_for(1.0);
    for id in [first, second] {
        assert_eq!(
            lines(session.client(id).unwrap()),
            [
                "client before 2 shared:Shared:en-us=Shared!|",
                "client after 2 late::en-us=Late+shared:Shared:de-de=Geteilt,en-us=Shared!|",
                "client service 1",
            ]
        );
    }
    let server_lines: Vec<String> = session
        .server_mut()
        .take_log()
        .into_iter()
        .map(|e| e.message)
        .collect();
    assert_eq!(server_lines, ["server svc", "server svc"]);
}
