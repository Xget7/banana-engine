//! PlayerViewService:GetDeviceCameraCFrame's local answer and argument
//! validation (creator-docs PlayerViewService).

use crate::tests::*;

#[test]
fn device_camera_cframe_is_identity_and_checks_its_optional_player() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let players = rt.world().dom.find_service("Players").unwrap();
    let player = rt.world_mut().dom.create_by_name("Player").unwrap();
    rt.world_mut().dom.set_name(player, "A".into()).unwrap();
    rt.world_mut()
        .dom
        .set_parent(player, Some(players))
        .unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local view = game:GetService("PlayerViewService")
        local a = game:GetService("Players"):FindFirstChild("A")
        local part = Instance.new("Part")
        print("service", view.ClassName)
        print("none", view:GetDeviceCameraCFrame() == CFrame.new())
        print("nil", view:GetDeviceCameraCFrame(nil) == CFrame.new())
        print("player", view:GetDeviceCameraCFrame(a) == CFrame.new())
        a:Destroy()
        print("destroyed", view:GetDeviceCameraCFrame(a) == CFrame.new())
        print("other", pcall(function() return view:GetDeviceCameraCFrame(part) end))
        print("number", pcall(function() return view:GetDeviceCameraCFrame(1) end))
        print("string", pcall(function() return view:GetDeviceCameraCFrame("A") end))
        print("dot", pcall(function() return view.GetDeviceCameraCFrame() end))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "service PlayerViewService",
            "none true",
            "nil true",
            "player true",
            "destroyed true",
            "other false invalid argument #1 to 'GetDeviceCameraCFrame' (Player expected, got Instance)",
            "number false Unable to cast value to Object",
            "string false Unable to cast value to Object",
            "dot false Expected ':' not '.' calling member function GetDeviceCameraCFrame",
        ]
    );
}

#[test]
fn device_camera_cframe_works_on_a_client_without_a_device_camera() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.LocalScript",
        r#"
        local view = game:GetService("PlayerViewService")
        print("client", view:GetDeviceCameraCFrame() == CFrame.new())
        print("bad", pcall(function() return view:GetDeviceCameraCFrame(Vector3.zero) end))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        ["client true", "bad false Unable to cast value to Object",]
    );
}
