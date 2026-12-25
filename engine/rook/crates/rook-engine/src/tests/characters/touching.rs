use crate::tests::*;

const SETUP: &str = r#"local floor = Instance.new("Part")
    floor.Name = "Floor"
    floor.Anchored = true
    floor.Size = Vector3.new(100, 2, 100)
    floor.Position = Vector3.new(0, -1, 0)
    floor.Parent = workspace
    "#;

const WATCH: &str = r#"local p = game.Players.LocalPlayer or game.Players.PlayerAdded:Wait()
    local c = p.Character or p.CharacterAdded:Wait()
    local h = c:WaitForChild("Humanoid")
    local r = c:WaitForChild("HumanoidRootPart")
    local arm = c:WaitForChild("Right Arm")
    local on = false
    local function log(...) if on then print(...) end end
    h.Touched:Connect(function(other, limb) log("H", other.Name, limb.Name) end)
    r.Touched:Connect(function(other) log("root", other.Name) end)
    r.TouchEnded:Connect(function(other) log("root end", other.Name) end)
    arm.Touched:Connect(function(other) log("arm", other.Name) end)
    "#;

fn watched(server_part: &str, local: &str) -> [Vec<String>; 2] {
    let server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        &format!("{SETUP}\n{WATCH}\n{server_part}\ntask.wait(1.5) on = true"),
    );
    add_local_script(
        &server,
        "Drive",
        &format!(
            r#"{WATCH}
            task.wait(0.2)
            c:PivotTo(CFrame.new(0, 6, 0))
            h.HipHeight = 2
            task.wait(1.3) on = true
            {local}"#
        ),
    );
    let mut server = server;
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(4.0);
    [lines(session.client(0).unwrap()), lines(session.server())]
}

#[test]
fn a_hovering_humanoid_touches_its_floor_until_it_jumps() {
    let [client, server] = watched("h.HipHeight = 2", "task.wait(0.3) h.Jump = true");
    let landed = ["root end Floor", "root Floor", "H Floor HumanoidRootPart"];
    assert_eq!(client, landed);
    assert_eq!(server, landed);
}

#[test]
fn a_limb_reports_right_after_its_own_touched() {
    let sensors = r#"
        task.delay(2.2, function()
            local function sensor(name, at, touchable)
                local s = Instance.new("Part")
                s.Name = name
                s.Anchored = true
                s.CanCollide = false
                s.CanTouch = touchable
                s.Size = Vector3.new(0.5, 0.5, 0.5)
                s.CFrame = at.CFrame
                s.Touched:Connect(function(other)
                    if other == arm then log(name, "by", other.Name) end
                end)
                s.Parent = workspace
            end
            sensor("Deaf", arm, false)
            sensor("Sensor", arm, true)
        end)"#;
    let [_, server] = watched(&format!("h.HipHeight = 2{sensors}"), "");
    assert_eq!(
        server,
        ["arm Sensor", "H Sensor Right Arm", "Sensor by Right Arm"]
    );
}
