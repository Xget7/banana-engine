//! Model members added for BE-112: persistent player lists and the two
//! deprecated no-op identity orientation methods.

use crate::runtime::scheduler::Clock;
use crate::tests::*;
use rook_dom::{Dom, InstanceId};
use rook_types::Value;

fn script_lines(rt: &Runtime) -> Vec<String> {
    rt.take_log().into_iter().map(|e| e.message).collect()
}

fn player(dom: &mut Dom, players: InstanceId, name: &str) -> InstanceId {
    let id = dom.create_by_name("Player").unwrap();
    dom.set_name(id, name.to_owned()).unwrap();
    dom.set_parent(id, Some(players)).unwrap();
    id
}

#[test]
fn model_identity_orientation_methods_are_accepted_noops() {
    expect(
        r##"
        local m = Instance.new("Model")
        local p = Instance.new("Part")
        p.Anchored = true
        p.Size = Vector3.new(2, 4, 6)
        p.CFrame = CFrame.new(1, 2, 3) * CFrame.Angles(0.1, 0.5, -0.2)
        p.Parent = m
        m.PrimaryPart = p
        local before, pivot = p.CFrame, m:GetPivot()
        print("before", #m:GetChildren(), p.Size)
        print("set", select("#", m:SetIdentityOrientation()), pcall(function()
            return m:SetIdentityOrientation()
        end))
        print("reset", select("#", m:ResetOrientationToIdentity()), pcall(function()
            return m:ResetOrientationToIdentity()
        end))
        print("after", p.CFrame == before, m:GetPivot() == pivot, p.Size, #m:GetChildren())
        print("args", pcall(function()
            m:SetIdentityOrientation(1, 2)
            m:ResetOrientationToIdentity("x")
        end))
        local ok, err = pcall(function()
            m:SetIdentityOrientation(workspace)
        end)
        print("extra self", ok, err)
        local ok2, err2 = pcall(function()
            Instance.new("Folder"):SetIdentityOrientation()
        end)
        print("wrong owner", ok2, err2)
        "##,
        0,
        &[
            "before 1 2, 4, 6",
            "set 0 true",
            "reset 0 true",
            "after true true 2, 4, 6 1",
            "args true",
            "extra self true nil",
            "wrong owner false SetIdentityOrientation is not a valid member of Folder \"Folder\"",
        ],
    );
}

#[test]
fn model_persistent_players_round_trip_and_client_visibility() {
    let mut dom = Dom::new();
    let players = dom.get_service("Players").unwrap();
    let alice = player(&mut dom, players, "Alice");
    let _bob = player(&mut dom, players, "Bob");
    dom.set_property_by_name(players, "LocalPlayer", Value::Ref(Some(alice.to_ref())))
        .unwrap();
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let local_script = rt.world_mut().dom.create_by_name("LocalScript").unwrap();
    rt.world_mut()
        .dom
        .set_name(local_script, "Client".into())
        .unwrap();
    let client_script = rt.world_mut().dom.create_by_name("Script").unwrap();
    rt.world_mut()
        .dom
        .set_name(client_script, "ClientScript".into())
        .unwrap();

    rt.run_source(
        "Workspace.Script",
        r#"
        local Players = game:GetService("Players")
        local Alice = Players:FindFirstChild("Alice")
        local Bob = Players:FindFirstChild("Bob")
        local m = Instance.new("Model")
        m.Name = "PersistModel"
        m.Parent = workspace
        local function names()
            local list = m:GetPersistentPlayers()
            local out = {}
            for _, p in ipairs(list) do
                out[#out + 1] = p.Name
            end
            return #out .. ":" .. table.concat(out, ",")
        end
        print("empty", names())
        m:AddPersistentPlayer(Bob)
        m:AddPersistentPlayer(Alice)
        m:AddPersistentPlayer(Alice)
        print("added", names())
        m:RemovePersistentPlayer(Bob)
        print("removed", names())
        m:RemovePersistentPlayer(Bob)
        print("removed again", names())
        print("add missing", pcall(function() m:AddPersistentPlayer() end))
        print("add workspace", pcall(function() m:AddPersistentPlayer(workspace) end))
        print("remove missing", pcall(function() m:RemovePersistentPlayer() end))
        print("remove workspace", pcall(function() m:RemovePersistentPlayer(workspace) end))
        print("unchanged", names())
        local ok, err = pcall(function()
            m:AddPersistentPlayer(5)
        end)
        print("bad add", ok, err)
        local ok2, err2 = pcall(function()
            m:RemovePersistentPlayer("Alice")
        end)
        print("bad remove", ok2, err2)
        m:AddPersistentPlayer(Bob)
        print("both", names())
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        script_lines(&rt),
        [
            "empty 0:",
            "added 2:Bob,Alice",
            "removed 1:Alice",
            "removed again 1:Alice",
            "add missing false PersistentPerPlayer player not specified.",
            "add workspace false PersistentPerPlayer player not specified.",
            "remove missing false PersistentPerPlayer player not specified.",
            "remove workspace false PersistentPerPlayer player not specified.",
            "unchanged 1:Alice",
            "bad add false Unable to cast value to Object",
            "bad remove false Unable to cast value to Object",
            "both 2:Alice,Bob",
        ]
    );

    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.Client",
        r#"
        local Players = game:GetService("Players")
        local m = workspace:FindFirstChild("PersistModel")
        local function names()
            local list = m:GetPersistentPlayers()
            local out = {}
            for _, p in ipairs(list) do
                out[#out + 1] = p.Name
            end
            return #out .. ":" .. table.concat(out, ",")
        end
        print("local", Players.LocalPlayer.Name, names())
        print("remove", pcall(function() m:RemovePersistentPlayer(Players.LocalPlayer) end))
        print("add", pcall(function() m:AddPersistentPlayer(Players.LocalPlayer) end))
        print("add missing", pcall(function() m:AddPersistentPlayer() end))
        print("add number", pcall(function() m:AddPersistentPlayer(5) end))
        print("remove workspace", pcall(function() m:RemovePersistentPlayer(workspace) end))
        print("unchanged", names())
        "#,
        Some(local_script),
    )
    .unwrap();
    assert_eq!(
        script_lines(&rt),
        [
            "local Alice 1:Alice",
            "remove false PersistentPerPlayer API can only be called from the Server.",
            "add false PersistentPerPlayer API can only be called from the Server.",
            "add missing false PersistentPerPlayer player not specified.",
            "add number false Unable to cast value to Object",
            "remove workspace false PersistentPerPlayer player not specified.",
            "unchanged 1:Alice",
        ]
    );

    rt.run_source(
        "Workspace.ClientScript",
        r#"
        local m = workspace:FindFirstChild("PersistModel")
        local list = m:GetPersistentPlayers()
        print("script on client", #list)
        "#,
        Some(client_script),
    )
    .unwrap();
    assert_eq!(script_lines(&rt), ["script on client 2"]);
}

#[test]
fn model_persistent_players_are_per_runtime_and_drop_with_player() {
    let mut dom = Dom::new();
    let players = dom.get_service("Players").unwrap();
    let alice = player(&mut dom, players, "Alice");
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let other = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local m = Instance.new("Model")
        m.Name = "M"
        m.Parent = workspace
        m:AddPersistentPlayer(game:GetService("Players"):FindFirstChild("Alice"))
        print("server", #m:GetPersistentPlayers())
        "#,
        None,
    )
    .unwrap();
    assert_eq!(script_lines(&rt), ["server 1"]);
    other
        .run_source(
            "Workspace.Script",
            r#"
            local m = Instance.new("Model")
            print("other", #m:GetPersistentPlayers())
            "#,
            None,
        )
        .unwrap();
    assert_eq!(script_lines(&other), ["other 0"]);
    rt.world_mut().dom.destroy(alice).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local m = workspace:FindFirstChild("M")
        print("after player gone", #m:GetPersistentPlayers())
        "#,
        None,
    )
    .unwrap();
    assert_eq!(script_lines(&rt), ["after player gone 0"]);
}

#[test]
fn model_outside_the_data_model_keeps_no_persistent_players() {
    let mut dom = Dom::new();
    let players = dom.get_service("Players").unwrap();
    player(&mut dom, players, "Alice");
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local alice = game:GetService("Players"):FindFirstChild("Alice")
        local m = Instance.new("Model")
        print("add", pcall(function() m:AddPersistentPlayer(alice) end))
        print(#m:GetPersistentPlayers())
        print("remove", pcall(function() m:RemovePersistentPlayer(alice) end))
        print("missing", pcall(function() m:AddPersistentPlayer() end))
        m.Parent = workspace
        print("parented", #m:GetPersistentPlayers())
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        script_lines(&rt),
        [
            "add true",
            "0",
            "remove true",
            "missing false PersistentPerPlayer player not specified.",
            "parented 0",
        ]
    );
}
