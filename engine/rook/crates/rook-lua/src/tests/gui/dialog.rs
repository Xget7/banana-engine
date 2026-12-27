use crate::interface_area::INTERFACE;
use crate::tests::*;

fn client_core(source: &str, frames: u32) -> Vec<String> {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    let script = rt.world_mut().dom.create_by_name("Script").unwrap();
    let code = mlua::chunk::Compiler::new().compile(source).unwrap();
    let core = Compiled {
        code: code.into(),
        core: true,
    };
    rt.world_mut().bytecode.insert(script, core);
    assert!(rt.run_script(script));
    finish(&rt, frames)
}

#[test]
fn dialog_get_current_players_is_public_and_core_methods_are_denied() {
    expect(
        r#"
        local d = Instance.new("Dialog")
        local players = d:GetCurrentPlayers()
        print("empty", type(players), #players, d.InUse)
        print("toggle", pcall(function() d:SetPlayerIsUsing(nil, true) end))
        print("signal", pcall(function() d:SignalDialogChoiceSelected(nil, d) end))
        print("setgui", pcall(function() d:SetGuiObject(nil) end))
        print("dot", pcall(function() return d.GetCurrentPlayers() end))
        print("wrong", pcall(function() local f = Instance.new("Frame") return f:GetCurrentPlayers() end))
        print("parent", pcall(function() return Instance.new("Part").GetCurrentPlayers() end))
        "#,
        0,
        &[
            "empty table 0 false",
            "toggle false The current thread cannot call 'SetPlayerIsUsing' (lacking capability RobloxScript)",
            "signal false The current thread cannot call 'SignalDialogChoiceSelected' (lacking capability RobloxScript)",
            "setgui false The current thread cannot call 'SetGuiObject' (lacking capability RobloxScript)",
            "dot false Expected ':' not '.' calling member function GetCurrentPlayers",
            "wrong false GetCurrentPlayers is not a valid member of Frame \"Frame\"",
            "parent false GetCurrentPlayers is not a valid member of Part \"Part\"",
        ],
    );
}

#[test]
fn dialog_core_methods_track_players_and_choice_events_on_clients() {
    let lines = client_core(
        r#"
        local players = game:GetService("Players")
        local part = Instance.new("Part")
        part.Parent = workspace
        local dialog = Instance.new("Dialog")
        dialog.Parent = part
        local talker = Instance.new("Player")
        talker.Name = "Talker"
        talker.Parent = players
        local other = Instance.new("Player")
        other.Name = "Other"
        other.Parent = players
        local choice = Instance.new("DialogChoice")
        choice.Name = "Choice"
        choice.Parent = dialog
        local function names()
            local out = {}
            for _, p in ipairs(dialog:GetCurrentPlayers()) do table.insert(out, p.Name) end
            return table.concat(out, ",")
        end
        local selected = {}
        local inuse_hits = 0
        dialog.DialogChoiceSelected:Connect(function(p, c)
            table.insert(selected, p.Name .. ":" .. c.Name)
        end)
        dialog:GetPropertyChangedSignal("InUse"):Connect(function() inuse_hits += 1 end)
        print("empty", #dialog:GetCurrentPlayers(), dialog.InUse)
        dialog:SetPlayerIsUsing(talker, true)
        print("one", names(), dialog.InUse, inuse_hits)
        dialog:SetPlayerIsUsing(talker, true)
        print("again", names(), dialog.InUse, inuse_hits)
        dialog:SetPlayerIsUsing(other, true)
        print("single", names())
        dialog:SetPlayerIsUsing(talker, false)
        print("stopped", names(), dialog.InUse, inuse_hits)
        dialog.BehaviorType = Enum.DialogBehaviorType.MultiplePlayers
        dialog:SetPlayerIsUsing(talker, true)
        dialog:SetPlayerIsUsing(other, true)
        print("multiple", names())
        dialog:SignalDialogChoiceSelected(other, choice)
        task.wait()
        print("selected", table.concat(selected, " "), names())
        print("bad toggle", pcall(function() dialog:SetPlayerIsUsing(part, true) end))
        print("bad choice", pcall(function() dialog:SignalDialogChoiceSelected(talker, part) end))
        dialog:SetPlayerIsUsing(talker, false)
        dialog:SetPlayerIsUsing(other, false)
        print("clear", #dialog:GetCurrentPlayers(), dialog.InUse, inuse_hits)
        "#,
        2,
    );
    assert_eq!(
        lines,
        [
            "empty 0 false",
            "one Talker true 1",
            "again Talker true 1",
            "single Talker",
            "stopped  false 2",
            "multiple Talker,Other",
            "selected Other:Choice Talker,Other",
            "bad toggle false SetPlayerIsUsing expects a Player",
            "bad choice false SignalDialogChoiceSelected expects a Player and DialogChoice",
            "clear 0 false 4",
        ]
    );
}

#[test]
fn dialog_state_is_forgotten_with_players_and_dialogs() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let mut w = rt.world_mut();
    let dialog = w.dom.create_by_name("Dialog").unwrap();
    let player = w.dom.create_by_name("Player").unwrap();
    w.area[INTERFACE].dialogs.set(dialog, player, true, false);
    assert_eq!(w.area[INTERFACE].dialogs.get(dialog), &[player]);
    w.dom
        .set_property_by_name(dialog, "InUse", rook_types::Value::Bool(true))
        .unwrap();
    w.forget_keeping_scripts(player);
    assert!(w.area[INTERFACE].dialogs.get(dialog).is_empty());
    assert_eq!(w.dom.bool_property(dialog, "InUse"), Some(false));
    w.area[INTERFACE].dialogs.set(dialog, player, true, false);
    w.forget_keeping_scripts(dialog);
    assert!(w.area[INTERFACE].dialogs.get(dialog).is_empty());
}

#[test]
fn dialog_choice_selected_does_not_fire_on_servers() {
    let lines = run_core(
        r#"
        local players = game:GetService("Players")
        local dialog = Instance.new("Dialog")
        local choice = Instance.new("DialogChoice")
        choice.Parent = dialog
        local player = Instance.new("Player")
        player.Name = "Talker"
        player.Parent = players
        local fired = false
        dialog.DialogChoiceSelected:Connect(function() fired = true end)
        dialog:SignalDialogChoiceSelected(player, choice)
        task.wait()
        print("server", fired, #dialog:GetCurrentPlayers())
        "#,
        1,
    );
    assert_eq!(lines, ["server false 0"]);
}
