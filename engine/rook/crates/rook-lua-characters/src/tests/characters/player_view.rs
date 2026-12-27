//! PlayerViewService:GetDeviceCameraCFrame's answers on each side
//! (docs/behavior/characters/players.md).

use crate::tests::*;

#[test]
fn device_camera_cframe_is_refused_on_the_server() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let players = rt.world_mut().dom.get_service("Players").unwrap();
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
        print("none", pcall(function() return view:GetDeviceCameraCFrame() end))
        print("player", pcall(function() return view:GetDeviceCameraCFrame(a) end))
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
            "none false GetDeviceCameraCFrame must be called from the client",
            "player false GetDeviceCameraCFrame must be called from the client",
            "other false GetDeviceCameraCFrame must be called from the client",
            "number false Unable to cast value to Object",
            "string false Unable to cast value to Object",
            "dot false Expected ':' not '.' calling member function GetDeviceCameraCFrame",
        ]
    );
}

#[test]
fn device_camera_cframe_is_identity_for_a_player_on_a_client() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let players = rt.world_mut().dom.get_service("Players").unwrap();
    let player = rt.world_mut().dom.create_by_name("Player").unwrap();
    rt.world_mut().dom.set_name(player, "A".into()).unwrap();
    rt.world_mut()
        .dom
        .set_parent(player, Some(players))
        .unwrap();
    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.LocalScript",
        r#"
        local view = game:GetService("PlayerViewService")
        local a = game:GetService("Players"):FindFirstChild("A")
        print("player", view:GetDeviceCameraCFrame(a) == CFrame.new())
        print("none", pcall(function() return view:GetDeviceCameraCFrame() end))
        print("part", pcall(function() return view:GetDeviceCameraCFrame(Instance.new("Part")) end))
        print("bad", pcall(function() return view:GetDeviceCameraCFrame(Vector3.zero) end))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "player true",
            "none false No player specified",
            "part false No player specified",
            "bad false Unable to cast value to Object",
        ]
    );
}
