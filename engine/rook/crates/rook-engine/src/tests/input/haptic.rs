use crate::tests::*;

/// HapticService reports no haptic support on Rook's desktop hosts but
/// validates every enum/number argument and remembers the motor intensity
/// SetMotor last stored, with the first tuple value used; server and client
/// scripts see the same stored value.
#[test]
fn haptic_service_motors_and_validation() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Haptic",
        r#"
        local h = game:GetService("HapticService")
        print("server", h:IsVibrationSupported(Enum.UserInputType.Gamepad1))
        print("server before", h:GetMotor(Enum.UserInputType.Gamepad1,
            Enum.VibrationMotor.Small))
        h:SetMotor(Enum.UserInputType.Gamepad1, Enum.VibrationMotor.Small, 0.5)
        print("server after", h:GetMotor(Enum.UserInputType.Gamepad1,
            Enum.VibrationMotor.Small))
        "#,
    );
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Haptic",
        r#"
        local h = game:GetService("HapticService")
        print("client", h:IsVibrationSupported(Enum.UserInputType.Gamepad1),
            h:IsMotorSupported(Enum.UserInputType.Gamepad1,
                Enum.VibrationMotor.Large))
        print("before", h:GetMotor(Enum.UserInputType.Gamepad1,
            Enum.VibrationMotor.Large))
        h:SetMotor(Enum.UserInputType.Gamepad1, Enum.VibrationMotor.Large, 0.25, 0.75)
        print("after", h:GetMotor(Enum.UserInputType.Gamepad1,
            Enum.VibrationMotor.Large))
        local function check(label, f)
            local ok, err = pcall(f)
            print(label, ok, err)
        end
        check("missing", function() h:SetMotor(Enum.UserInputType.Gamepad1,
            Enum.VibrationMotor.Large) end)
        check("bad-input", function() h:IsVibrationSupported(Enum.KeyCode.A) end)
        check("bad-motor", function() h:IsMotorSupported(Enum.UserInputType.Gamepad1,
            Enum.KeyCode.A) end)
        check("bad-value", function() h:SetMotor(Enum.UserInputType.Gamepad1,
            Enum.VibrationMotor.Large, "x") end)
        check("missing-motor", function() return h:GetMotor(
            Enum.UserInputType.Gamepad1) end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Haptic", 1).unwrap();
    session.run_for(0.1);
    assert_eq!(
        lines(session.server()),
        ["server false", "server before nil", "server after 0.5"]
    );
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "client false false",
            "before nil",
            "after 0.25",
            "missing false Argument 3 missing or nil",
            "bad-input false Unable to cast KeyCode to UserInputType",
            "bad-motor false Unable to cast KeyCode to VibrationMotor",
            "bad-value false invalid argument #3 to 'SetMotor' (number expected, got string)",
            "missing-motor false Argument 2 missing or nil",
        ]
    );
}
