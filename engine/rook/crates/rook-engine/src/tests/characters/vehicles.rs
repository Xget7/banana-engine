use crate::tests::*;

fn drive(steering: &str) -> Vec<String> {
    let server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    let setup = format!(
        r#"local slick = PhysicalProperties.new(0.7, 0, 0, 100, 1)
        local floor = Instance.new("Part")
        floor.Anchored = true
        floor.Size = Vector3.new(400, 2, 400)
        floor.Position = Vector3.new(0, -1, 0)
        floor.Parent = workspace
        local s = Instance.new("VehicleSeat")
        s.Name = "Kart"
        s.Size = Vector3.new(4, 1, 4)
        s.Position = Vector3.new(10, 0.5, 0)
        s.CustomPhysicalProperties = slick
        local middle = Instance.new("Attachment")
        middle.Parent = s
        local engine = Instance.new("LinearVelocity")
        local level = Instance.new("Attachment")
        level.CFrame = CFrame.Angles(-math.pi / 2, 0, 0)
        level.Parent = s
        engine.Attachment0 = level
        engine.RelativeTo = Enum.ActuatorRelativeTo.Attachment0
        engine.VelocityConstraintMode = Enum.VelocityConstraintMode.Plane
        engine.MaxForce = 1e6
        engine.Parent = s
        {steering}
        steer.Name = "Steer"
        steer.Attachment0 = middle
        steer.MaxTorque = 1e6
        steer.Parent = s
        s.Parent = workspace"#
    );
    add_script(&server, "ServerScriptService", "Setup", &setup);
    let local = r#"local RunService = game:GetService("RunService")
        local p = game.Players.LocalPlayer
        local c = p.Character or p.CharacterAdded:Wait()
        local h = c:WaitForChild("Humanoid")
        local function frames(n) for _ = 1, n do RunService.Heartbeat:Wait() end end
        task.wait(0.5)
        local s = workspace:WaitForChild("Kart")
        local engine = s:WaitForChild("LinearVelocity")
        local steer = s:WaitForChild("Steer")
        c:PivotTo(CFrame.new(10, 5, 0))
        frames(60)
        print("driver", h.SeatPart == s, h:GetState().Name)
        s.ThrottleFloat = 1
        s.SteerFloat = -1
        engine.PlaneVelocity = Vector2.new(0, 20 * s.ThrottleFloat)
        if steer:IsA("AlignOrientation") then
            steer.CFrame = CFrame.Angles(0, -s.SteerFloat, 0)
        else
            steer.AngularVelocity = Vector3.new(0, -s.SteerFloat, 0)
        end
        frames(60)
        local v = s.AssemblyLinearVelocity
        local turned = math.acos(math.clamp(s.CFrame.LookVector:Dot(-Vector3.zAxis), -1, 1))
        print(string.format("rode %.2f %.2f %.2f", v:Dot(s.CFrame.LookVector), turned, s.Position.Z))"#;
    add_local_script(&server, "Play", local);
    let mut server = server;
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(4.0);
    lines(session.client(0).unwrap())
}

fn assert_drove(client: &[String]) {
    assert!(
        client.iter().any(|l| l == "driver true Seated"),
        "{client:?}"
    );
    let rode = client
        .iter()
        .find_map(|l| l.strip_prefix("rode "))
        .unwrap_or_else(|| panic!("{client:?}"));
    let read: Vec<f32> = rode.split(' ').map(|w| w.parse().unwrap()).collect();
    assert!((read[0] - 20.0).abs() < 1.0, "speed: {rode}");
    assert!((read[1] - 1.0).abs() < 0.15, "turned: {rode}");
    assert!(read[2] < -8.0, "place: {rode}");
}

#[test]
fn a_kart_steered_by_align_orientation_drives_its_driver() {
    let steering = r#"local steer = Instance.new("AlignOrientation")
        steer.Mode = Enum.OrientationAlignmentMode.OneAttachment
        steer.Responsiveness = 20"#;
    assert_drove(&drive(steering));
}

#[test]
fn a_kart_steered_by_angular_velocity_drives_its_driver() {
    assert_drove(&drive(r#"local steer = Instance.new("AngularVelocity")"#));
}
