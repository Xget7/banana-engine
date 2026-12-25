//! HumanoidDescription accessories over a server with two clients: the
//! description instance replicates, a client's own `SetAccessories` stays
//! local and never reaches the server or the other client, and removal
//! reaches both clients. The reflection database marks the rigid accessory
//! properties and AccessoryBlob NotReplicated, so server-side accessory
//! edits are server-only (docs/behavior/characters/looks.md#descriptions).

use crate::tests::*;

const COUNT: &str = r#"
local function count(d)
    local out = {}
    for _, a in d:GetAccessories(true) do
        table.insert(out, string.format("%s:%d:%s:%d", a.AccessoryType.Name, a.AssetId, a.IsLayered and "L" or "R", a.Order or 0))
    end
    return #out .. ":" .. table.concat(out, ",")
end
"#;

#[test]
fn accessories_stay_on_their_side_and_client_edits_do_not_reach_server() {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        &format!(
            "{COUNT}{}",
            r#"
            local desc = Instance.new("HumanoidDescription")
            desc.Name = "Shared"
            desc.Parent = workspace
            desc:SetAccessories({
                {AssetId = 10, AccessoryType = Enum.AccessoryType.Hat},
                {AssetId = 20, AccessoryType = Enum.AccessoryType.Jacket, Order = 1},
            }, true)
            print("server set", count(desc))
            task.wait(0.5)
            desc:SetAccessories({
                {AssetId = 30, AccessoryType = Enum.AccessoryType.Hair},
                {AssetId = 40, AccessoryType = Enum.AccessoryType.Pants, Order = 2},
            }, true)
            print("server update", count(desc))
            task.wait(0.5)
            print("server final", count(desc), desc.HatAccessory == "", desc.HairAccessory)
            task.wait(0.2)
            desc:Destroy()
            "#
        ),
    );
    add_local_script(
        &server,
        "Inspect",
        &format!(
            "{COUNT}{}",
            r#"
            local desc = workspace:WaitForChild("Shared")
            print("client first", count(desc))
            task.wait(0.7)
            print("client second", count(desc))
            local ok = pcall(function()
                desc:SetAccessories({{AssetId = 99, AccessoryType = Enum.AccessoryType.Waist}}, true)
            end)
            print("client local", ok, count(desc))
            task.wait(0.4)
            print("client stayed local", count(desc))
            task.wait(0.3)
            print("client gone", workspace:FindFirstChild("Shared") == nil)
            "#
        ),
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.join("B", 2).unwrap();
    session.run_for(1.6);

    assert_eq!(
        lines(session.server()),
        [
            "server set 2:Hat:10:R:0,Jacket:20:L:1",
            "server update 2:Hair:30:R:0,Pants:40:L:2",
            "server final 2:Hair:30:R:0,Pants:40:L:2 true 30",
        ]
    );
    for i in 0..2 {
        assert_eq!(
            lines(session.client(i).unwrap()),
            [
                "client first 0:",
                "client second 0:",
                "client local true 1:Waist:99:R:0",
                "client stayed local 1:Waist:99:R:0",
                "client gone true",
            ],
            "client {i}"
        );
    }
}

#[test]
fn an_r15_body_holds_its_scales_as_number_values() {
    let (options, dir) = super::players::r15_options("body-scale-values");
    let mut server = Server::new(&options).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Scales",
        r#"
        local Players = game:GetService("Players")
        local function show(label, model)
            local out = {}
            for _, name in { "Head", "BodyDepth", "BodyWidth", "BodyHeight", "BodyProportion", "BodyType" } do
                local value = model.Humanoid:FindFirstChild(name == "Head" and "HeadScale" or name .. "Scale")
                table.insert(out, value and string.format("%.2f", value.Value) or "nil")
            end
            print(label, table.concat(out, " "))
        end
        local p = Players.PlayerAdded:Wait()
        show("spawned", p.Character or p.CharacterAdded:Wait())
        local tall = Instance.new("HumanoidDescription")
        tall.HeadScale, tall.HeightScale = 0.95, 1.05
        local model = Players:CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
        model.Parent = workspace
        show("created", model)
        model.Humanoid:ApplyDescription(tall)
        show("applied", model)
        show("r6", Players:CreateHumanoidModelFromDescription(tall, Enum.HumanoidRigType.R6))
        "#,
    );
    server.start();
    let mut session = Session::new(server, options);
    session.join("Ada", 1).unwrap();
    session.run_for(1.0);
    assert_eq!(
        lines(session.server()),
        [
            "spawned 1.00 1.00 1.00 1.00 1.00 0.30",
            "created 1.00 1.00 1.00 1.00 1.00 0.30",
            "applied 0.95 1.00 1.00 1.05 1.00 0.30",
            "r6 nil nil nil nil nil nil",
        ]
    );
    let _ = std::fs::remove_dir_all(dir);
}
