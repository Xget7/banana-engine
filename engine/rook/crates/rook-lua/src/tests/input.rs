//! Input classes' methods.

mod haptic;

use crate::tests::*;
use crate::{Clock, Runtime};
use rook_dom::Dom;
use rook_types::Value;

#[test]
fn a_server_cannot_hear_device_sensors() {
    expect(
        r#"
        local input = game:GetService("UserInputService")
        for _, name in { "DeviceAccelerationChanged", "DeviceGravityChanged", "DeviceRotationChanged" } do
            print(pcall(function() input[name]:Connect(print) end))
        end
        "#,
        0,
        &[
            "false DeviceAccelerationChanged event can only be used from local scripts",
            "false DeviceGravityChanged event can only be used from local scripts",
            "false DeviceRotationChanged event can only be used from local scripts",
        ],
    );
}

#[test]
fn the_last_input_before_any_input_is_the_mouse() {
    expect(
        r#"print(game:GetService("UserInputService"):GetLastInputType().Name)"#,
        0,
        &["MouseMovement"],
    );
}

#[test]
fn a_jump_request_is_the_local_humanoid_being_told_to_jump() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    {
        let mut w = rt.world_mut();
        w.is_client = true;
        let players = w.dom.find_service("Players").unwrap();
        let player = w.dom.create_by_name("Player").unwrap();
        w.dom.set_parent(player, Some(players)).unwrap();
        w.dom
            .set_property_by_name(players, "LocalPlayer", Value::Ref(Some(player.to_ref())))
            .unwrap();
    }
    rt.run_source(
        "Workspace.Script",
        r##"
        local function humanoid()
            local model = Instance.new("Model")
            local humanoid = Instance.new("Humanoid")
            humanoid.Parent = model
            model.Parent = workspace
            return model, humanoid
        end
        local mine, me = humanoid()
        local _, other = humanoid()
        game:GetService("Players").LocalPlayer.Character = mine
        local requests = 0
        game:GetService("UserInputService").JumpRequest:Connect(function(...)
            requests += 1
            print("request", requests, select("#", ...))
        end)
        other.Jump = true
        me.Jump = false
        me.Jump = true
        me.Jump = true
        me.Jump = false
        me.Jump = true
        "##,
        None,
    )
    .unwrap();
    assert_eq!(finish(&rt, 1), ["request 1 0", "request 2 0"]);
}
