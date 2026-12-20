//! ReplicatedFirst: RemoveDefaultLoadingScreen state and access rules
//! (creator-docs ReplicatedFirst; checked offline 2026-12-19).

use rook_dom::Dom;

use crate::Runtime;
use crate::runtime::scheduler::Clock;
use crate::tests::*;

#[test]
fn remove_default_loading_screen_sets_local_state_and_is_idempotent() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    assert!(!rt.world().default_loading_screen_removed);
    rt.run_source(
        "Workspace.Script",
        r#"
        local rf = game:GetService("ReplicatedFirst")
        print("before", rf.ClassName, rf:IsA("Instance"), rf:IsA("ReplicatedFirst"))
        local a, b = rf:RemoveDefaultLoadingScreen()
        print("valid", a, b)
        local c, d = rf:RemoveDefaultLoadingScreen(1, "ignored")
        print("repeated", c, d)
        local fn = rf.RemoveDefaultLoadingScreen
        local ok, err = pcall(fn, Instance.new("Part"))
        print("wrong self", ok, err)
        "#,
        None,
    )
    .unwrap();
    assert!(rt.world().default_loading_screen_removed);
    assert_eq!(
        finish(&rt, 0),
        [
            "before ReplicatedFirst true true",
            "valid nil nil",
            "repeated nil nil",
            "wrong self false Expected ':' not '.' calling member function RemoveDefaultLoadingScreen",
        ]
    );
}

#[test]
fn restricted_replicated_first_members_are_denied_to_game_scripts() {
    let source = r#"
        local rf = game:GetService("ReplicatedFirst")
        for _, name in ipairs({
            "IsDefaultLoadingGuiRemoved",
            "IsFinishedReplicating",
            "SetDefaultLoadingGuiRemoved",
            "DefaultLoadingGuiRemoved",
            "FinishedReplicating",
            "RemoveDefaultLoadingGuiSignal",
        }) do
            local ok, err = pcall(function()
                if name == "IsDefaultLoadingGuiRemoved" or name == "IsFinishedReplicating" then
                    return rf[name]()
                elseif name == "SetDefaultLoadingGuiRemoved" then
                    return rf[name]()
                else
                    return rf[name]:Connect(function() end)
                end
            end)
            print(name, ok, string.find(tostring(err), "lacking capability RobloxScript", 1, true) ~= nil)
        end
        "#;
    assert_eq!(
        run(source, 0),
        [
            "IsDefaultLoadingGuiRemoved false true",
            "IsFinishedReplicating false true",
            "SetDefaultLoadingGuiRemoved false true",
            "DefaultLoadingGuiRemoved false true",
            "FinishedReplicating false true",
            "RemoveDefaultLoadingGuiSignal false true",
        ]
    );
}

#[test]
fn core_scripts_read_the_loading_gui_state_before_and_after_removal() {
    assert_eq!(
        run_core(
            r#"
            local rf = game:GetService("ReplicatedFirst")
            print("start", rf:IsDefaultLoadingGuiRemoved())
            rf:RemoveDefaultLoadingScreen()
            print("after", rf:IsDefaultLoadingGuiRemoved())
            print("again", rf:IsDefaultLoadingGuiRemoved())
            "#,
            0
        ),
        ["start false", "after true", "again true"]
    );
}
