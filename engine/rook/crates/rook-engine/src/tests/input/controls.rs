use crate::tests::*;

/// A place with a floor, a RemoteEvent the server answers, a HUD that shows
/// the answer and a button that fires the event, and a control script that
/// moves the character from the keyboard.
const SETUP: &str = r#"
    local floor = Instance.new("Part")
    floor.Name = "Floor"
    floor.Anchored = true
    floor.Size = Vector3.new(200, 1, 200)
    floor.Position = Vector3.new(0, -0.5, 0)
    floor.Parent = workspace
    local event = Instance.new("RemoteEvent")
    event.Name = "Bump"
    event.Parent = game:GetService("ReplicatedStorage")
    event.OnServerEvent:Connect(function(player)
        local score = (workspace:GetAttribute("Score") or 0) + 1
        workspace:SetAttribute("Score", score)
        print("server score", player.Name, score)
    end)
"#;

/// The HUD: a label showing the server's score and a button that fires the
/// event. The button is pressed by real mouse input in the test, never by
/// the test calling the event.
const HUD: &str = r#"
    local players = game:GetService("Players")
    local screen = Instance.new("ScreenGui")
    screen.Name = "Hud"
    screen.ResetOnSpawn = false
    screen.Parent = players.LocalPlayer:WaitForChild("PlayerGui")
    local label = Instance.new("TextLabel")
    label.Name = "ScoreLabel"
    label.Position = UDim2.fromOffset(20, 20)
    label.Size = UDim2.fromOffset(200, 30)
    label.Text = "Score 0"
    label.Parent = screen
    local button = Instance.new("TextButton")
    button.Name = "Bump"
    button.Position = UDim2.fromOffset(20, 60)
    button.Size = UDim2.fromOffset(120, 40)
    button.Text = "Bump"
    button.Parent = screen
    local field = Instance.new("TextBox")
    field.Name = "Field"
    field.Position = UDim2.fromOffset(20, 120)
    field.Size = UDim2.fromOffset(160, 30)
    field.Text = ""
    field.Parent = screen
    local event = game:GetService("ReplicatedStorage"):WaitForChild("Bump")
    button.Activated:Connect(function()
        print("activated")
        event:FireServer()
    end)
    workspace:GetAttributeChangedSignal("Score"):Connect(function()
        label.Text = "Score " .. tostring(workspace:GetAttribute("Score"))
        print("hud", label.Text)
    end)
    print("hud ready")
"#;

/// A stand-in for Roblox's PlayerModule controls: ContextActionService
/// bindings move the character, so a key GUI took (a focused TextBox) never
/// reaches them. UserInputService logs each key with its processed flag.
const CONTROLS: &str = r#"
    local player = game:GetService("Players").LocalPlayer
    local cas = game:GetService("ContextActionService")
    local uis = game:GetService("UserInputService")
    local run = game:GetService("RunService")
    local held = {}
    local keys = {
        [Enum.KeyCode.W] = Vector3.new(0, 0, -1),
        [Enum.KeyCode.S] = Vector3.new(0, 0, 1),
        [Enum.KeyCode.A] = Vector3.new(-1, 0, 0),
        [Enum.KeyCode.D] = Vector3.new(1, 0, 0),
    }
    local function control(_, state, input)
        if keys[input.KeyCode] then held[input.KeyCode] = state == Enum.UserInputState.Begin end
    end
    cas:BindAction("move", control, false,
        Enum.KeyCode.W, Enum.KeyCode.A, Enum.KeyCode.S, Enum.KeyCode.D)
    uis.InputBegan:Connect(function(input, processed)
        if input.UserInputType == Enum.UserInputType.Keyboard then
            print("began", input.KeyCode.Name, processed)
        end
    end)
    run.RenderStepped:Connect(function()
        local d = Vector3.zero
        for key, direction in keys do
            if held[key] then d += direction end
        end
        player:Move(d, false)
    end)
"#;

fn key(code: &str, down: bool) -> InputEvent {
    InputEvent::Key {
        code: code.into(),
        down,
    }
}

fn root_position(session: &Session, index: usize) -> glam::Vec3 {
    let dm = session.client(index).unwrap();
    let (_, root) = character(dm, "A");
    position(dm, root)
}

fn center(session: &Session, index: usize, name: &str) -> (f32, f32) {
    let dm = session.client(index).unwrap();
    let dom = &dm.runtime.world().dom;
    let id = dom
        .descendants(dom.root())
        .into_iter()
        .find(|&id| dom.name(id) == name)
        .unwrap_or_else(|| panic!("no client instance named {name}"));
    let at = dom.vector2_property(id, "AbsolutePosition").unwrap();
    let size = dom.vector2_property(id, "AbsoluteSize").unwrap();
    (
        at.x() + size.x() / 2.0,
        at.y() + size.y() / 2.0 + rook_gui::GUI_INSET,
    )
}

fn click(session: &mut Session, index: usize, at: (f32, f32)) {
    session.input(index, InputEvent::MouseMove { x: at.0, y: at.1 });
    for down in [true, false] {
        session.input(index, InputEvent::MouseButton { button: 1, down });
    }
}

fn text(session: &Session, index: usize, name: &str) -> String {
    let dm = session.client(index).unwrap();
    let dom = &dm.runtime.world().dom;
    let id = dom
        .descendants(dom.root())
        .into_iter()
        .find(|&id| dom.name(id) == name)
        .unwrap();
    dom.string_property(id, "Text").unwrap()
}

fn setup() -> (Session, usize) {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(&server, "ServerScriptService", "Setup", SETUP);
    let gui = service(&server, "StarterGui");
    let screen = add_under(&server, gui, "ScreenGui", "Hud", "");
    add_under(&server, screen, "LocalScript", "Hud", HUD);
    add_local_script(&server, "Controls", CONTROLS);
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("A", 1).unwrap();
    session.client_mut(index).unwrap().set_viewport(800, 600);
    session.run_for(0.5);
    (session, index)
}

/// Keyboard input moves the character through UserInputService and
/// Player:Move, and a focused TextBox takes the key instead: it is marked
/// processed, types into the box, and the character stands still.
#[test]
fn keyboard_movement_is_suppressed_by_text_box_focus() {
    let (mut session, index) = setup();
    let start = root_position(&session, index);
    session.input(index, key("W", true));
    session.run_for(0.5);
    let walked = root_position(&session, index);
    session.input(index, key("W", false));
    session.run_for(0.2);
    assert!(
        start.z - walked.z > 2.0,
        "W should walk forward: {start:?} -> {walked:?}"
    );

    let field = center(&session, index, "Field");
    click(&mut session, index, field);
    session.run_for(0.1);
    let focused = session.client(index).unwrap().focused_text_box();
    let client_lines = lines(session.client(index).unwrap());
    assert!(
        focused.is_some(),
        "clicking the TextBox at {field:?} focuses it; client said {client_lines:?}"
    );

    let before = root_position(&session, index);
    session.input(index, key("W", true));
    session.input(index, InputEvent::Text { text: "w".into() });
    session.run_for(0.4);
    session.input(index, key("W", false));
    session.run_for(0.1);
    let after = root_position(&session, index);
    assert!(
        (before - after).length() < 0.2,
        "a focused TextBox suppresses movement: {before:?} -> {after:?}"
    );
    assert_eq!(text(&session, index, "Field"), "w");

    let out = lines(session.client(index).unwrap());
    assert!(out.contains(&"began W true".to_owned()), "{out:?}");

    click(&mut session, index, (400.0, 500.0));
    session.run_for(0.1);
    assert_eq!(session.client(index).unwrap().focused_text_box(), None);
    let reset = root_position(&session, index);
    session.input(index, key("W", true));
    session.run_for(0.4);
    session.input(index, key("W", false));
    session.run_for(0.1);
    assert!(
        reset.z - root_position(&session, index).z > 1.0,
        "releasing focus lets W walk again"
    );
}

/// A click on a HUD button goes through GUI input to Activated, the client
/// script fires the RemoteEvent, the server answers, and the answer comes
/// back to the HUD label. The test only sends mouse and key events.
#[test]
fn a_hud_click_round_trips_through_the_server_remote() {
    let (mut session, index) = setup();
    let button = center(&session, index, "Bump");
    click(&mut session, index, button);
    session.run_for(0.3);

    {
        let dm = session.server();
        let w = dm.runtime().world();
        let ws = w.dom.find_service("Workspace").unwrap();
        assert_eq!(
            w.dom.attribute(ws, "Score"),
            Some(&Value::Float64(1.0)),
            "button at {button:?}, client said {:?}, server said {:?}",
            lines(session.client(index).unwrap()),
            lines(session.server())
        );
    }
    assert_eq!(text(&session, index, "ScoreLabel"), "Score 1");
    let client = lines(session.client(index).unwrap());
    assert!(client.contains(&"activated".to_owned()), "{client:?}");
    assert!(client.contains(&"hud Score 1".to_owned()), "{client:?}");
    let server = lines(session.server());
    assert!(
        server.contains(&"server score A 1".to_owned()),
        "{server:?}"
    );

    click(&mut session, index, button);
    session.run_for(0.3);
    assert_eq!(text(&session, index, "ScoreLabel"), "Score 2");
}
