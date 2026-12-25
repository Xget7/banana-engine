use crate::tests::*;

const SCENE: &str = r#"
local uis = game:GetService("UserInputService")
local vi = uis:CreateVirtualInput()
local playerGui = game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
local camera = workspace.CurrentCamera
camera.CameraType = Enum.CameraType.Scriptable
camera.CFrame = CFrame.new(0, 500, 20)
task.wait(0.1)
local center = camera.ViewportSize / 2
local away = Vector2.new(center.X, 40)
local function part(size, z)
    local p = Instance.new("Part")
    p.Anchored = true
    p.Size = size
    p.CFrame = CFrame.new(0, 500, z)
    p.Parent = workspace
    return p
end
local function move(to)
    vi:SendMousePosition(to)
    task.wait(0.1)
end
local function press(at, down)
    vi:SendMouseButton(at, Enum.UserInputType.MouseButton1, down)
    task.wait(0.1)
end
local function hear(label, instance, names)
    for _, name in names do
        instance[name]:Connect(function(...)
            local out = { label, name }
            for _, value in { ... } do
                table.insert(out, typeof(value) == "number"
                    and string.format("%.0f", value) or value.Name)
            end
            print(table.concat(out, " "))
        end)
    end
end
local events = { "MouseEnter", "MouseLeave", "MouseButton1Down", "MouseButton1Up" }
"#;

fn heard(script: &str) -> Vec<String> {
    let mut server = Server::new(&Options::default()).unwrap();
    let starter = service(&server, "StarterGui");
    let screen = add_under(&server, starter, "ScreenGui", "Hud", "");
    add_under(
        &server,
        screen,
        "LocalScript",
        "Probe",
        &format!("{SCENE}\n{script}"),
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Probe", 1).unwrap();
    session.client_mut(index).unwrap().set_viewport(800, 600);
    session.run_for(3.0);
    lines(session.client(index).unwrap())
}

#[test]
fn handle_adornments_hear_the_mouse_through_parts_newest_first() {
    let printed = heard(
        r#"
        local adornee = part(Vector3.new(1, 1, 1), -8)
        part(Vector3.new(6, 6, 1), 8)
        local function box(label, parent)
            local b = Instance.new("BoxHandleAdornment")
            b.Size = Vector3.new(6, 6, 6)
            b.CFrame = CFrame.new(0, 0, 8)
            b.Adornee = adornee
            b.Parent = parent
            hear(label, b, events)
            return b
        end
        box("first", playerGui)
        local second = box("second", playerGui)
        box("in-workspace", workspace)
        move(away)
        move(center)
        press(center, true)
        move(away)
        press(away, false)
        press(away, true)
        move(center)
        press(center, false)
        second.Visible = false
        move(center + Vector2.new(2, 2))
        local cover = Instance.new("TextButton")
        cover.Size = UDim2.fromScale(1, 1)
        cover.Parent = script.Parent
        task.wait(0.1)
        move(center + Vector2.new(250, 0))
        print("done")
        "#,
    );
    assert_eq!(
        printed,
        [
            "second MouseEnter",
            "first MouseEnter",
            "second MouseButton1Down",
            "first MouseButton1Down",
            "second MouseLeave",
            "first MouseLeave",
            "second MouseEnter",
            "first MouseEnter",
            "second MouseButton1Up",
            "first MouseButton1Up",
            "done",
        ]
    );
}

#[test]
fn handles_name_the_face_and_measure_a_drag_along_it() {
    let printed = heard(
        r#"
        local handles = Instance.new("Handles")
        handles.Faces = Faces.new(Enum.NormalId.Right)
        handles.Adornee = part(Vector3.new(4, 4, 4), 0)
        handles.Parent = playerGui
        hear("grip", handles, events)
        hear("grip", handles, { "MouseDrag" })
        uis.InputBegan:Connect(function(input, processed)
            if input.UserInputType == Enum.UserInputType.MouseButton1 then
                print("processed", processed)
            end
        end)
        local grip = camera:WorldToViewportPoint(Vector3.new(4, 500, 0))
        local at = Vector2.new(grip.X, grip.Y)
        local pixels = camera:WorldToViewportPoint(Vector3.new(6, 500, 0)).X - grip.X
        move(at)
        press(at, true)
        move(at + Vector2.new(pixels, 0))
        press(at + Vector2.new(pixels, 0), false)
        "#,
    );
    assert_eq!(
        printed,
        [
            "grip MouseEnter Right",
            "grip MouseButton1Down Right",
            "processed true",
            "grip MouseDrag Right 2",
            "grip MouseLeave Right",
            "grip MouseButton1Up Right",
        ]
    );
}

#[test]
fn a_part_the_cursor_is_leaving_is_not_hovered() {
    let printed = heard(
        r#"
        move(center)
        local arrived = part(Vector3.new(4, 4, 4), 0)
        local detector = Instance.new("ClickDetector")
        detector.MaxActivationDistance = 1000
        detector.Parent = arrived
        hear("part", detector, { "MouseHoverEnter", "MouseHoverLeave" })
        move(away)
        print("done")
        "#,
    );
    assert_eq!(printed, ["done"]);
}

#[test]
fn gui_with_the_mouse_leaves_the_detector_hover_as_it_was() {
    let printed = heard(
        r#"
        local target = part(Vector3.new(4, 4, 4), 0)
        local detector = Instance.new("ClickDetector")
        detector.MaxActivationDistance = 1000
        detector.Parent = target
        hear("part", detector, { "MouseHoverEnter", "MouseHoverLeave" })
        local cover = Instance.new("TextButton")
        cover.Size = UDim2.fromOffset(40, 40)
        cover.AnchorPoint = Vector2.new(0.5, 0.5)
        cover.Position = UDim2.fromOffset(center.X, center.Y - 58)
        cover.Parent = script.Parent
        task.wait(0.1)
        move(away)
        move(center)
        print("covered")
        cover.Visible = false
        move(center + Vector2.new(2, 2))
        cover.Visible = true
        task.wait(0.1)
        move(center)
        print("done")
        "#,
    );
    assert_eq!(printed, ["covered", "part MouseHoverEnter Probe", "done"]);
}
