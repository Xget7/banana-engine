use crate::GamepadKind;
use crate::tests::*;
use rook_types::GamepadKey;

/// Without a connected gamepad every Enable call leaves the cursor off, with
/// or without a GUI target (Studio Play, probe gamepad-play).
#[test]
fn gamepad_cursor_stays_off_without_a_gamepad() {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Cursor",
        r#"
        local gs = game:GetService("GamepadService")
        gs:EnableGamepadCursor()
        print("no target", gs.GamepadCursorEnabled)
        local button = Instance.new("TextButton")
        button.Parent = script.Parent
        gs:EnableGamepadCursor(button)
        print("target", gs.GamepadCursorEnabled)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Cursor", 1).unwrap();
    session.run_for(0.1);
    assert_eq!(
        lines(session.client(index).unwrap()),
        ["no target false", "target false"]
    );
}

/// With a gamepad connected, Enable/Disable toggle
/// GamepadCursorEnabled with Changed signals, Enable accepts any Instance but
/// leaves the cursor off for one that isn't a GuiObject under a GUI root,
/// and scripts cannot write the read-only property. A server has no gamepad,
/// so its cursor stays off.
#[test]
fn gamepad_service_cursor_switch_and_validation() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Cursor",
        r#"
        local gs = game:GetService("GamepadService")
        print("server", gs.GamepadCursorEnabled)
        gs:EnableGamepadCursor()
        print("server on", gs.GamepadCursorEnabled)
        gs:DisableGamepadCursor()
        print("server off", gs.GamepadCursorEnabled)
        "#,
    );
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Cursor",
        r#"
        local gs = game:GetService("GamepadService")
        print("default", gs.GamepadCursorEnabled)
        gs:GetPropertyChangedSignal("GamepadCursorEnabled"):Connect(function()
            print("changed", gs.GamepadCursorEnabled)
        end)
        gs:EnableGamepadCursor()
        print("enabled", gs.GamepadCursorEnabled)
        gs:EnableGamepadCursor()
        gs:DisableGamepadCursor()
        print("disabled", gs.GamepadCursorEnabled)
        gs:DisableGamepadCursor()
        local button = Instance.new("TextButton")
        button.Parent = script.Parent
        gs:EnableGamepadCursor(button)
        print("target", gs.GamepadCursorEnabled)
        local function check(label, f)
            local ok, err = pcall(f)
            print(label, ok, err)
        end
        check("bad-type", function() gs:EnableGamepadCursor("x") end)
        check("not-gui", function() gs:EnableGamepadCursor(workspace) end)
        print("after not-gui", gs.GamepadCursorEnabled)
        local loose = Instance.new("TextButton")
        check("unparented", function() gs:EnableGamepadCursor(loose) end)
        print("after unparented", gs.GamepadCursorEnabled)
        check("write-denied", function() gs.GamepadCursorEnabled = false end)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let present = [InputEvent::GamepadConnected {
        pad: 0,
        kind: GamepadKind::PlayStation5,
        supported: GamepadKey::ITEMS.iter().map(|&(_, k)| k).collect(),
    }];
    let index = session.join_with("Cursor", 1, &present).unwrap();
    session.run_for(0.1);
    assert_eq!(
        lines(session.server()),
        ["server false", "server on false", "server off false"]
    );
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            "default false",
            "changed true",
            "enabled true",
            "changed false",
            "disabled false",
            "changed true",
            "target true",
            "bad-type false Unable to cast value to Object",
            "changed false",
            "not-gui true nil",
            "after not-gui false",
            "unparented true nil",
            "after unparented false",
            "write-denied false The current thread cannot write 'GamepadCursorEnabled' (lacking capability RobloxScript)",
        ]
    );
}
