use crate::tests::*;

#[test]
fn a_server_binds_no_actions_and_every_side_wants_a_name() {
    expect(
        r#"
        local service = game:GetService("ContextActionService")
        local function show(name, ...) print(select(2, pcall(service[name], service, ...))) end
        local function handler() end
        show("BindAction")
        show("BindAction", "a", handler, false, Enum.KeyCode.T)
        show("BindActionAtPriority", "a", handler, false, 2000, Enum.KeyCode.T)
        show("BindActionToInputTypes", "a", handler, false, Enum.KeyCode.T)
        show("BindActivate", Enum.UserInputType.Gamepad1, Enum.KeyCode.ButtonR2)
        show("UnbindActivate", Enum.UserInputType.Gamepad1)
        print(next(service:GetAllBoundActionInfo()))
        "#,
        0,
        &[
            "Argument 1 missing or nil",
            "ContextActionService:BindAction can only be called from a local script",
            "ContextActionService:BindAction can only be called from a local script",
            "ContextActionService:BindAction can only be called from a local script",
            "ContextActionService:BindActivate can only be called from a local script",
            "ContextActionService:UnbindActivate can only be called from a local script",
            "nil",
        ],
    );
}
