//! Input classes' methods.

mod haptic;

use crate::tests::*;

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
