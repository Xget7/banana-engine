use crate::tests::*;

fn dialog_session() -> (Session, usize, usize) {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    let workspace = service(&server, "Workspace");
    let npc = add_under(&server, workspace, "Part", "Npc", "");
    let dialog = add_under(&server, npc, "Dialog", "Greeter", "");
    add_under(&server, dialog, "DialogChoice", "Choice", "");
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
        "DialogProbe",
        r#"
        local players = game:GetService("Players")
        local uis = game:GetService("UserInputService")
        local gui = players.LocalPlayer:WaitForChild("PlayerGui")
        local hud = Instance.new("ScreenGui")
        hud.Name = "Hud"
        hud.Parent = gui
        local panel = Instance.new("Frame")
        panel.Name = "Panel"
        panel.Position = UDim2.fromScale(0.25, 0.25)
        panel.Size = UDim2.fromScale(0.5, 0.25)
        panel.Parent = hud
        local child = Instance.new("Frame")
        child.Name = "Child"
        child.Position = UDim2.new(0, 10, 0, 20)
        child.Size = UDim2.new(0, 20, 0, 10)
        child.Parent = panel
        local field = Instance.new("TextBox")
        field.Name = "Field"
        field.Size = UDim2.fromOffset(100, 30)
        field.Position = UDim2.fromOffset(0, 400)
        field.Parent = hud
        local dialog = workspace:WaitForChild("Npc"):WaitForChild("Greeter")
        local connected = dialog.DialogChoiceSelected:Connect(function() end) ~= nil
        local function v(p)
            return string.format("%g,%g", math.round(p.X * 100) / 100 + 0, math.round(p.Y * 100) / 100 + 0)
        end
        print("dialog", dialog.ClassName, #dialog:GetCurrentPlayers(), dialog.InUse, dialog.BehaviorType, dialog.InitialPrompt == "", dialog.Purpose, dialog.Tone, dialog.ConversationDistance)
        dialog.InitialPrompt = "Hello"
        dialog.ConversationDistance = 10
        dialog.Purpose = Enum.DialogPurpose.Quest
        dialog.Tone = Enum.DialogTone.Enemy
        dialog.GoodbyeChoiceActive = false
        dialog.TriggerDistance = 50
        dialog.TriggerOffset = Vector3.new(0, 2, 0)
        print("changed", dialog.InitialPrompt, dialog.ConversationDistance, dialog.Purpose, dialog.Tone, dialog.GoodbyeChoiceActive, dialog.TriggerDistance, dialog.TriggerOffset, #dialog:GetCurrentPlayers(), connected)
        task.wait(0.05)
        field:CaptureFocus()
        print("bounds", v(panel.AbsolutePosition), v(panel.AbsoluteSize), v(child.AbsolutePosition - panel.AbsolutePosition), v(child.AbsoluteSize), field:IsFocused(), uis:GetFocusedTextBox() == field)
        panel.Size = UDim2.fromScale(0.5, 0.5)
        task.wait()
        print("resized", v(panel.AbsolutePosition), v(panel.AbsoluteSize), v(child.AbsolutePosition - panel.AbsolutePosition), v(child.AbsoluteSize), field:IsFocused(), uis:GetFocusedTextBox() == field)
        panel.Visible = false
        task.wait()
        print("hidden", panel.Visible, child.Visible, v(panel.AbsoluteSize), field:IsFocused(), uis:GetFocusedTextBox() == field)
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

/// A Dialog under a part starts with no current players and its documented
/// defaults, keeps InUse false, updates its properties and choice event
/// registration, and leaves a client HUD's bounds, resized layout,
/// visibility and TextBox focus intact on two viewport sizes.
#[test]
fn dialog_state_and_hud_layout_match_on_two_viewports() {
    let (session, small, large) = dialog_session();
    let small_lines = lines(session.client(small).unwrap());
    let large_lines = lines(session.client(large).unwrap());
    assert_eq!(
        small_lines,
        [
            "dialog Dialog 0 false Enum.DialogBehaviorType.SinglePlayer true Enum.DialogPurpose.Help Enum.DialogTone.Neutral 25",
            "changed Hello 10 Enum.DialogPurpose.Quest Enum.DialogTone.Enemy false 50 0, 2, 0 0 true",
            "bounds 80,135.5 160,135.5 10,20 20,10 true true",
            "resized 80,135.5 160,271 10,20 20,10 true true",
            "hidden false true 160,271 true true",
        ]
    );
    assert_eq!(
        large_lines,
        [
            "dialog Dialog 0 false Enum.DialogBehaviorType.SinglePlayer true Enum.DialogPurpose.Help Enum.DialogTone.Neutral 25",
            "changed Hello 10 Enum.DialogPurpose.Quest Enum.DialogTone.Enemy false 50 0, 2, 0 0 true",
            "bounds 480,255.5 960,255.5 10,20 20,10 true true",
            "resized 480,255.5 960,511 10,20 20,10 true true",
            "hidden false true 960,511 true true",
        ]
    );
}

#[test]
fn roblox_dialog_server_script_runs_on_the_server_and_its_remote_reaches_a_client() {
    let code = mlua::chunk::Compiler::new()
        .compile(
            r#"
            local remote = Instance.new("RemoteEvent")
            remote.Name = "SetDialogInUse"
            remote.Parent = game:GetService("RobloxReplicatedStorage")
        "#,
        )
        .unwrap();
    let patch =
        crate::core_scripts::CorePatch::with_core_script("ServerCoreScripts/ServerDialog", code);
    let options = Options {
        core_scripts: Some(std::sync::Arc::new(patch)),
        ..Options::default()
    };
    let mut server = Server::new(&options).unwrap();
    server.start();
    let mut session = Session::new(server, Options::default());
    let early = session.join("Player", 1).unwrap();
    session.run_for(0.5);
    let late = session.join("Late", 2).unwrap();
    session.run_for(0.5);
    let scripts = |dm: &DataModel| {
        let dom = &dm.runtime().world().dom;
        dom.descendants(dom.root())
            .into_iter()
            .filter(|&id| dom.name(id) == "ServerCoreScripts/ServerDialog")
            .map(|id| {
                let parent = dom.parent(id).map(|p| dom.class_name(p).to_owned());
                (dom.class_name(id).to_owned(), parent)
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        scripts(session.server()),
        [("CoreScript".to_owned(), Some("CoreGui".to_owned()))]
    );
    for client in [early, late] {
        let client = session.client(client).unwrap();
        assert_eq!(scripts(client), []);
        let world = client.runtime().world();
        let storage = world.dom.find_service("RobloxReplicatedStorage").unwrap();
        assert!(
            world
                .dom
                .find_first_child(storage, "SetDialogInUse", false)
                .is_some()
        );
    }
}
