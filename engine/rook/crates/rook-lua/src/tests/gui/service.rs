//! GuiService's native UI state and the events CoreScripts hear
//! (docs/behavior/gui/core-scripts.md#guiservice-state-notifications-and-selection-groups).

use crate::Runtime;
use crate::api::methods::gui::service::{InspectTarget, SelectionGroup};
use crate::runtime::scheduler::Clock;
use crate::tests::*;
use rook_dom::Dom;

fn client_runtime() -> Runtime {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.world_mut().fast_flags = std::sync::Arc::new(
        std::iter::once(("RookNotifications".to_string(), "true".to_string())).collect(),
    );
    rt
}

fn run_client(rt: &Runtime, source: &str) {
    rt.run_source("Workspace.Script", source, None).unwrap();
}

fn client_core(source: &str, frames: u32) -> Vec<String> {
    let rt = client_runtime();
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
fn inspect_and_selection_state_is_client_local_and_cleans_up() {
    let rt = client_runtime();
    run_client(
        &rt,
        r#"
        local gs = game:GetService("GuiService")
        local function make(class, name)
            local o = Instance.new(class)
            o.Name = name
            o.Parent = workspace
            return o
        end
        make("Frame", "Frame")
        make("TextButton", "A")
        make("TextButton", "B")
        make("HumanoidDescription", "Desc")
        gs:AddSelectionParent("menu", workspace.Frame)
        gs:AddSelectionTuple("row", workspace.A, workspace.B)
        gs:InspectPlayerFromUserId(772462)
    "#,
    );
    let (frame, a, b, desc) = {
        let w = rt.world();
        let ws = w.dom.find_service("Workspace").unwrap();
        let find = |n| w.dom.find_first_child(ws, n, false).unwrap();
        (find("Frame"), find("A"), find("B"), find("Desc"))
    };
    {
        let w = rt.world();
        assert!(matches!(
            &w.gui_service.inspect_menu,
            Some(InspectTarget::UserId(772462))
        ));
        assert_eq!(w.gui_service.selection_groups.len(), 2);
        match &w.gui_service.selection_groups["menu"] {
            SelectionGroup::Parent(id) => assert_eq!(*id, frame),
            other => panic!("expected parent group, got {other:?}"),
        }
        match &w.gui_service.selection_groups["row"] {
            SelectionGroup::Tuple(ids) => assert_eq!(ids, &vec![a, b]),
            other => panic!("expected tuple group, got {other:?}"),
        }
    }
    run_client(
        &rt,
        r#"
        local gs = game:GetService("GuiService")
        gs:AddSelectionParent("menu", workspace.B)
        gs:AddSelectionTuple("row", workspace.A)
        gs:InspectPlayerFromHumanoidDescription(workspace.Desc, "Player")
        gs:SetEmotesMenuOpen(true)
        gs:SetInspectMenuEnabled(false)
        gs:SetGameplayPausedNotificationEnabled(false)
    "#,
    );
    {
        let w = rt.world();
        assert!(w.gui_service.emotes_menu_open);
        assert!(!w.gui_service.inspect_menu_enabled);
        assert!(!w.gui_service.gameplay_paused_notification_enabled);
        assert!(matches!(
            &w.gui_service.inspect_menu,
            Some(InspectTarget::Description(id)) if *id == desc
        ));
        match &w.gui_service.selection_groups["menu"] {
            SelectionGroup::Parent(id) => assert_eq!(*id, b),
            other => panic!("expected replaced parent group, got {other:?}"),
        }
        match &w.gui_service.selection_groups["row"] {
            SelectionGroup::Tuple(ids) => assert_eq!(ids, &vec![a]),
            other => panic!("expected replaced tuple group, got {other:?}"),
        }
    }
    run_client(
        &rt,
        r#"
        local gs = game:GetService("GuiService")
        gs:CloseInspectMenu()
        gs:RemoveSelectionGroup("menu")
        gs:RemoveSelectionGroup("missing")
    "#,
    );
    {
        let w = rt.world();
        assert!(w.gui_service.inspect_menu.is_none());
        assert!(!w.gui_service.selection_groups.contains_key("menu"));
        assert!(w.gui_service.selection_groups.contains_key("row"));
    }
    // Destroying a parent or inspect target drops its state after the
    // instances are collected; a live unparented tuple member is kept.
    run_client(
        &rt,
        r#"
        local gs = game:GetService("GuiService")
        local frame = Instance.new("Frame")
        frame.Parent = workspace
        local desc = Instance.new("HumanoidDescription")
        desc.Parent = workspace
        gs:AddSelectionParent("temp", frame)
        gs:InspectPlayerFromHumanoidDescription(desc, "Gone")
        frame:Destroy()
        desc:Destroy()
        local loose = Instance.new("TextButton")
        gs:AddSelectionTuple("loose", loose)
    "#,
    );
    let loose = {
        let w = rt.world();
        match w.gui_service.selection_groups["loose"] {
            SelectionGroup::Tuple(ref ids) => ids[0],
            ref other => panic!("expected tuple group, got {other:?}"),
        }
    };
    for _ in 0..3 {
        rt.lua().gc_collect().unwrap();
        let end = rt.world().dom.journal().end();
        rt.trim_journal(end);
    }
    {
        let w = rt.world();
        assert!(!w.gui_service.selection_groups.contains_key("temp"));
        assert!(w.gui_service.inspect_menu.is_none());
        assert!(matches!(
            &w.gui_service.selection_groups["loose"],
            SelectionGroup::Tuple(ids) if ids == &vec![loose]
        ));
    }
    run_client(
        &rt,
        r#"game:GetService("GuiService"):RemoveSelectionGroup("loose")"#,
    );
    rt.lua().gc_collect().unwrap();
    let end = rt.world().dom.journal().end();
    rt.trim_journal(end);
    assert!(
        !rt.world()
            .gui_service
            .selection_groups
            .contains_key("loose")
    );
}

/// The notification's fields are copied into the client's state, not
/// read from the caller's table later, and its OnActivated callbacks are
/// kept for the notification UI.
#[test]
fn notification_info_is_copied_and_kept_until_dismissed() {
    let rt = client_runtime();
    run_client(
        &rt,
        r#"
        local gs = game:GetService("GuiService")
        local info = {
            Title = "Hello",
            Text = "Body",
            Icon = "rbxassetid://7",
            Buttons = {
                { Text = "OK", OnActivated = function() end },
                { Text = "Cancel" },
            },
            OnDisplay = function() end,
        }
        shared.id = gs:SendNotification(info)
        info.Title = "Changed"
        info.Buttons[1].Text = "Changed"
    "#,
    );
    {
        let w = rt.world();
        let state = &w.gui_service;
        assert_eq!(state.notifications.len(), 1);
        let n = &state.notifications[0];
        assert_eq!(n.id, "notification-1");
        assert_eq!(n.title, "Hello");
        assert_eq!(n.text, "Body");
        assert_eq!(n.icon, "rbxassetid://7");
        assert_eq!(n.buttons.len(), 2);
        assert_eq!(n.buttons[0].text, "OK");
        assert!(n.buttons[0].on_activated.is_some());
        assert_eq!(n.buttons[1].text, "Cancel");
        assert!(n.buttons[1].on_activated.is_none());
        assert!(n.on_display.is_some());
        assert!(n.on_dismiss.is_none());
    }
    run_client(
        &rt,
        r#"game:GetService("GuiService"):DismissNotification("notification-1")"#,
    );
    assert!(rt.world().gui_service.notifications.is_empty());
}

#[test]
fn notifications_are_not_yet_enabled_for_game_scripts() {
    let rt = client_runtime();
    rt.world_mut().fast_flags = Default::default();
    run_client(
        &rt,
        r#"
        local gs = game:GetService("GuiService")
        for _, call in {
            function() gs:SendNotification({ Title = 5 }) end,
            function() gs:DismissNotification(5) end,
            function() gs:SendNotification("abc") end,
            function() gs:DismissNotification() end,
        } do
            print(select(2, pcall(call)))
        end
        "#,
    );
    assert_eq!(
        finish(&rt, 0),
        [
            "GuiService:SendNotification is not yet enabled!",
            "GuiService:DismissNotification is not yet enabled!",
            "Unable to cast string to Dictionary",
            "Argument 1 missing or nil",
        ]
    );
}

#[test]
fn a_server_keeps_the_emotes_menu_and_pause_notice_it_was_given() {
    expect(
        r#"
        local gs = game:GetService("GuiService")
        gs:SetEmotesMenuOpen(true)
        gs:SetGameplayPausedNotificationEnabled(false)
        print(gs:GetEmotesMenuOpen(), gs:GetGameplayPausedNotificationEnabled())
        print(select(2, pcall(gs.InspectPlayerFromHumanoidDescription, gs, Instance.new("Folder"), "x")))
        "#,
        0,
        &[
            "true false",
            "GuiService:InspectPlayerFromHumanoidDescription - Expected a HumanoidDescription object.",
        ],
    );
}

/// A compiled (CoreScript) script can connect to the RobloxScript events
/// the setters and inspect calls fire; repeated equal values don't fire.
#[test]
fn core_scripts_hear_gui_service_changes() {
    let out = client_core(
        r#"
        local gs = game:GetService("GuiService")
        local desc = Instance.new("HumanoidDescription")
        desc.Name = "MyDesc"
        gs.EmotesMenuOpenChanged:Connect(function(open) print("emotes", open) end)
        gs.NetworkPausedEnabledChanged:Connect(function(on) print("paused", on) end)
        gs.InspectMenuEnabledChangedSignal:Connect(function(on) print("inspect-enabled", on) end)
        gs.CloseInspectMenuRequest:Connect(function() print("close-request") end)
        gs.InspectPlayerFromUserIdWithCtxRequest:Connect(function(id, ctx) print("user", id, #ctx) end)
        gs.InspectPlayerFromHumanoidDescriptionRequest:Connect(function(d, name)
            print("desc", d.Name, name)
        end)
        print("ready")
        gs:SetEmotesMenuOpen(true)
        gs:SetEmotesMenuOpen(true)
        gs:SetGameplayPausedNotificationEnabled(false)
        gs:SetGameplayPausedNotificationEnabled(false)
        gs:SetInspectMenuEnabled(false)
        gs:SetInspectMenuEnabled(false)
        gs:InspectPlayerFromUserId(772462)
        gs:InspectPlayerFromHumanoidDescription(desc, "Some One")
        gs:CloseInspectMenu()
        "#,
        1,
    );
    assert_eq!(
        out,
        [
            "ready",
            "emotes true",
            "paused false",
            "inspect-enabled false",
            "user 772462 0",
            "desc MyDesc Some One",
            "close-request",
        ]
    );
}
