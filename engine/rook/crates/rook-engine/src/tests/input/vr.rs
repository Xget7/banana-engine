use crate::tests::*;

/// VRService touchpad modes default to Touch, SetTouchpadMode stores them
/// and fires TouchpadModeChanged only on a real change, navigation requests
/// fire NavigationRequested with the CFrame and UserCFrame, recentering does
/// nothing, and invalid enum/CFrame arguments fail. Server and client
/// scripts see the same behavior for the non-wearable parts.
#[test]
fn vr_service_touchpads_navigation_and_recentering() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "VR",
        r#"
        local vr = game:GetService("VRService")
        print("server modes", vr:GetTouchpadMode(Enum.VRTouchpad.Left).Name,
            vr:GetTouchpadMode(Enum.VRTouchpad.Right).Name)
        vr:SetTouchpadMode(Enum.VRTouchpad.Right, Enum.VRTouchpadMode.ABXY)
        print("server set", vr:GetTouchpadMode(Enum.VRTouchpad.Right).Name)
        vr:RecenterUserHeadCFrame()
        print("server recentered")
        "#,
    );
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "VR",
        r#"
        local vr = game:GetService("VRService")
        print("modes", vr:GetTouchpadMode(Enum.VRTouchpad.Left).Name,
            vr:GetTouchpadMode(Enum.VRTouchpad.Right).Name)
        vr.TouchpadModeChanged:Connect(function(pad, mode)
            print("mode changed", pad.Name, mode.Name)
        end)
        vr:SetTouchpadMode(Enum.VRTouchpad.Left, Enum.VRTouchpadMode.VirtualThumbstick)
        vr:SetTouchpadMode(Enum.VRTouchpad.Left, Enum.VRTouchpadMode.VirtualThumbstick)
        print("left", vr:GetTouchpadMode(Enum.VRTouchpad.Left).Name,
            vr:GetTouchpadMode(Enum.VRTouchpad.Right).Name)
        local ok, err = pcall(function()
            vr:SetTouchpadMode(Enum.VRTouchpad.Left, Enum.KeyCode.A)
        end)
        print("bad mode", ok, err)
        local ok2, err2 = pcall(function()
            vr:GetTouchpadMode(Enum.KeyCode.A)
        end)
        print("bad pad", ok2, err2)
        local ok3, err3 = pcall(function()
            vr:SetTouchpadMode(Enum.VRTouchpad.Left)
        end)
        print("missing mode", ok3, err3)
        vr.NavigationRequested:Connect(function(cframe, input)
            print("nav", cframe.Position, input.Name)
        end)
        vr:RequestNavigation(CFrame.new(1, 2, 3), Enum.UserCFrame.RightHand)
        local ok4, err4 = pcall(function()
            vr:RequestNavigation("x", Enum.UserCFrame.Head)
        end)
        print("bad frame", ok4, err4)
        local ok5, err5 = pcall(function()
            vr:RequestNavigation(CFrame.new(), Enum.KeyCode.A)
        end)
        print("bad user", ok5, err5)
        local ok6, err6 = pcall(function()
            vr:RequestNavigation(CFrame.new())
        end)
        print("missing user", ok6, err6)
        vr:RecenterUserHeadCFrame()
        print("recentered", vr:GetUserCFrame(Enum.UserCFrame.Head) == CFrame.new(),
            vr:GetUserCFrameEnabled(Enum.UserCFrame.Head))
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("VR", 1).unwrap();
    session.run_for(0.1);
    assert_eq!(
        lines(session.server()),
        [
            "server modes Touch Touch",
            "server set ABXY",
            "server recentered",
        ]
    );
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "modes Touch Touch",
            "mode changed Left VirtualThumbstick",
            "left VirtualThumbstick Touch",
            "bad mode false Unable to cast KeyCode to VRTouchpadMode",
            "bad pad false Unable to cast KeyCode to VRTouchpad",
            "missing mode false Argument 2 missing or nil",
            "nav 1, 2, 3 RightHand",
            "bad frame false invalid argument #1 to 'RequestNavigation' (CFrame expected, got string)",
            "bad user false Unable to cast KeyCode to UserCFrame",
            "missing user false Argument 2 missing or nil",
            "recentered true false",
        ]
    );
}
