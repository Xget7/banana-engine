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

#[test]
fn a_vehicle_seat_drives_the_hinges_joined_to_it() {
    let source = r#"
        local function part(class, size, at, parent)
            local p = Instance.new(class)
            p.Size, p.CFrame, p.Parent = size, at, parent
            return p
        end
        local function weld(a, b)
            local w = Instance.new("WeldConstraint")
            w.Part0, w.Part1, w.Parent = a, b, a
        end
        local function car(n, surface, torque, speed)
            local base = CFrame.new(n * 60, 502.5, 0)
            local floor = part("Part", Vector3.new(50, 1, 400), CFrame.new(n * 60, 500, 0), workspace)
            floor.Anchored = true
            local body = part("Part", Vector3.new(4, 1, 10), base, workspace)
            local seat = part("VehicleSeat", Vector3.new(2, 1, 2), base * CFrame.new(0, 1, 0), workspace)
            weld(body, seat)
            seat.Torque, seat.MaxSpeed = torque, speed
            for _, z in { -4, 4 } do
                for _, x in { -1, 1 } do
                    local axle = part("Part", Vector3.new(1, 1, 1), base * CFrame.new(x * 2.5, 0, z), workspace)
                    weld(body, axle)
                    local w = part("Part", Vector3.new(1, 4, 4), base * CFrame.new(x * 3.5, 0, z), workspace)
                    w.Shape = Enum.PartType.Cylinder
                    axle[x == 1 and "RightSurface" or "LeftSurface"] = surface
                    axle:MakeJoints()
                end
            end
            return seat
        end
        local half = car(1, Enum.SurfaceType.Hinge, 0.5, 25)
        local full = car(2, Enum.SurfaceType.Hinge, 1, 25)
        local back = car(3, Enum.SurfaceType.Hinge, 1, 10)
        local motor = car(4, Enum.SurfaceType.Motor, 1, 25)
        local slight = car(5, Enum.SurfaceType.Hinge, 1, 25)
        local leaning = car(6, Enum.SurfaceType.Hinge, 1, 25)
        task.wait(0.7)
        slight.ThrottleFloat = 0.3
        leaning.SteerFloat, leaning.ThrottleFloat = 0.3, 1
        half.ThrottleFloat, full.ThrottleFloat, back.ThrottleFloat, motor.ThrottleFloat = 0.5, 1, -1, 1
        local function near(seat, want, within)
            local z = seat.AssemblyLinearVelocity.Z
            return math.abs(z - want) <= within and "ok" or string.format("%.2f", z)
        end
        task.wait(0.1)
        local early = half.AssemblyLinearVelocity.Z
        task.wait(1)
        local gained = half.AssemblyLinearVelocity.Z - early
        print(math.abs(gained - 10.81) < 2 and "ok" or gained, near(full, 24.46, 0.8), near(back, -9.44, 0.8), near(motor, 0, 0.1))
        print(half.AreHingesDetected, motor.AreHingesDetected)
        print(slight.Throttle, near(slight, 0, 2), leaning.Steer, near(leaning, 24.46, 0.8))
        task.wait(1.2)
        print(near(half, 24.43, 0.8))
        half.ThrottleFloat = 0
        task.wait(1)
        print(half.AssemblyLinearVelocity.Z < 19, half.AssemblyLinearVelocity.Z > 9)
    "#;
    let mut s = Server::new(&Options::default()).unwrap();
    add_script(&s, "ServerScriptService", "Script", source);
    s.start();
    s.run_for(4.5);
    assert_eq!(
        lines(&s),
        ["ok ok ok ok", "4 0", "0 ok 0 ok", "ok", "true true"]
    );
}
