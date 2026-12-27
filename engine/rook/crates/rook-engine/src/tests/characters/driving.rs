use crate::tests::*;
use glam::{Mat3, Quat, Vec3};
use rook_types::CFrame;

const CAR: &str = r#"local RunService = game:GetService("RunService")
    local function block(class, name, size, at, parent)
        local p = Instance.new(class)
        p.Name = name
        p.Size = size
        p.CFrame = at
        p.TopSurface = Enum.SurfaceType.Smooth
        p.BottomSurface = Enum.SurfaceType.Smooth
        p.Parent = parent
        return p
    end
    local floor = block("Part", "Floor", Vector3.new(800, 2, 800), CFrame.new(0, -1, 0), workspace)
    floor.Anchored = true
    local model = Instance.new("Model")
    model.Name = "Car"
    local seat = block("VehicleSeat", "Seat", Vector3.new(6, 1, 12), CFrame.new(0, 2.5, 0), model)
    local function attach(part, at)
        local a = Instance.new("Attachment")
        a.CFrame = at
        a.Parent = part
        return a
    end
    local function hinge(name, a, b, kind)
        local h = Instance.new("HingeConstraint")
        h.Name = name
        h.Attachment0, h.Attachment1 = a, b
        h.ActuatorType = kind
        h.Parent = model
        return h
    end
    local function apart(a, b)
        local n = Instance.new("NoCollisionConstraint")
        n.Part0, n.Part1 = a, b
        n.Parent = model
    end
    local grip = PhysicalProperties.new(1, 0.8, 0)
    local motors, servos = {}, {}
    for _, front in { true, false } do
        for _, side in { -1, 1 } do
            local name = (front and "Front" or "Rear") .. (side < 0 and "Left" or "Right")
            local at = CFrame.new(side * 4.5, 2, front and -4 or 4)
            local wheel = block("Part", name, Vector3.new(1, 4, 4), at, model)
            wheel.Shape = Enum.PartType.Cylinder
            wheel.CustomPhysicalProperties = grip
            apart(seat, wheel)
            local holder = seat
            if front then
                holder = block("Part", name .. "Knuckle", Vector3.new(1, 1, 1), at, model)
                holder.CanCollide = false
                local upright = CFrame.Angles(0, 0, math.pi / 2)
                local servo = hinge(name .. "Steer", attach(seat, seat.CFrame:Inverse() * at * upright),
                    attach(holder, upright), Enum.ActuatorType.Servo)
                servo.AngularSpeed = 4
                servo.ServoMaxTorque = 1e6
                table.insert(servos, servo)
            end
            local motor = hinge(name .. "Axle", attach(holder, holder.CFrame:Inverse() * at),
                attach(wheel, CFrame.identity), Enum.ActuatorType.Motor)
            motor.MotorMaxTorque = 40000
            table.insert(motors, motor)
        end
    end
    model.Parent = workspace
    RunService.Heartbeat:Connect(function()
        for _, m in motors do m.AngularVelocity = -12 * seat.ThrottleFloat end
        for _, s in servos do s.TargetAngle = -25 * seat.SteerFloat end
    end)
    "#;

const SERVED: &str = r#"seat:SetNetworkOwner(nil)
    seat:GetPropertyChangedSignal("Occupant"):Connect(function()
        if seat.Occupant then seat:SetNetworkOwner(nil) end
        print("owner", seat.Occupant and "taken" or "free", seat:GetNetworkOwner() and "client" or "server")
    end)
    "#;

const RIDE: &str = r#"local p = game.Players.LocalPlayer
    local c = p.Character or p.CharacterAdded:Wait()
    c:WaitForChild("Humanoid")
    c:WaitForChild("HumanoidRootPart")
    task.wait(0.5)
    c:PivotTo(p.Name == "A" and CFrame.new(0, 6.5, 0) or CFrame.new(0, 7.5, 4.5))
    "#;

const POSED: &str = r#"for _, c in model:GetChildren() do
        if not c:IsA("BasePart") or c.Name:find("Knuckle") then c:Destroy() end
    end
    local wheels, spin, steer = {}, 0, 0
    for _, wheel in model:GetChildren() do
        if wheel ~= seat then
            wheel.CanCollide = false
            wheel.Massless = true
            local m = Instance.new("Motor6D")
            m.Part0, m.Part1 = seat, wheel
            local at = seat.CFrame:ToObjectSpace(wheel.CFrame)
            m.C0 = at
            m.Parent = seat
            wheels[m] = at
        end
    end
    local push = Instance.new("BodyVelocity")
    push.MaxForce = Vector3.one * 1e7
    push.Velocity = Vector3.zero
    push.Parent = seat
    local swing = Instance.new("BodyAngularVelocity")
    swing.MaxTorque = Vector3.one * 1e8
    swing.AngularVelocity = Vector3.zero
    swing.Parent = seat
    RunService.Heartbeat:Connect(function(dt)
        local throttle = seat.ThrottleFloat
        steer += (seat.SteerFloat - steer) * 0.2
        spin -= 12 * throttle * dt
        push.Velocity = seat.CFrame.LookVector * 24 * throttle
        swing.AngularVelocity = Vector3.new(0, -steer * throttle, 0)
        for m, at in wheels do
            local angle = m.Part1.Name:find("Front") and -math.rad(25) * steer or 0
            m.C0 = at * CFrame.Angles(0, angle, 0) * CFrame.Angles(spin, 0, 0)
        end
    end)
    "#;

struct Ride {
    session: Session,
    seat: InstanceId,
    wheels: [InstanceId; 2],
    root: InstanceId,
}

#[derive(Clone, Copy)]
struct Shown {
    seat: CFrame,
    front: CFrame,
    rear: CFrame,
    root: CFrame,
}

fn ride(setup: &str) -> Ride {
    let server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        &format!("{CAR}\n{setup}"),
    );
    add_local_script(&server, "Ride", RIDE);
    let mut server = server;
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(4.0);
    let client = session.client(0).unwrap();
    let (_, root) = character(client, "A");
    let named = |name: &str| {
        let w = client.runtime.world();
        let workspace = w.dom.find_service("Workspace").unwrap();
        let car = w.dom.find_first_child(workspace, "Car", false).unwrap();
        w.dom.find_first_child(car, name, false).unwrap()
    };
    let (seat, wheels) = (named("Seat"), [named("FrontLeft"), named("RearLeft")]);
    let ride = Ride {
        session,
        seat,
        wheels,
        root,
    };
    assert!(ride.seated(), "{:?}", ride.logs());
    ride
}

impl Ride {
    fn logs(&self) -> [Vec<String>; 2] {
        [
            lines(self.session.server()),
            lines(self.session.client(0).unwrap()),
        ]
    }

    fn seated(&self) -> bool {
        self.sits(0, "A")
    }

    fn sits(&self, client: usize, name: &str) -> bool {
        let sits = |dm: &DataModel| {
            let (model, _) = character(dm, name);
            let w = dm.runtime.world();
            let humanoid = w.dom.find_first_child_of_class(model, "Humanoid").unwrap();
            w.dom.ref_property(humanoid, "SeatPart").is_some()
        };
        let here = sits(self.session.client(client).unwrap());
        assert_eq!(here, sits(self.session.server()));
        here
    }

    fn on_client(&self, source: &str) {
        let source = format!(
            "local seat = workspace.Car.Seat
            local h = game.Players.LocalPlayer.Character.Humanoid
            {source}"
        );
        (self.session.client(0).unwrap())
            .run_extra_script(&source)
            .unwrap();
    }

    fn controls(&self, throttle: f32, steer: f32) {
        self.on_client(&format!(
            "seat.ThrottleFloat = {throttle} seat.SteerFloat = {steer}"
        ));
    }

    fn shown(&self) -> Shown {
        let w = self.session.client(0).unwrap().runtime.world();
        let at = |part| {
            (w.dom.drawn_cframe(part))
                .or_else(|| w.dom.cframe_property(part, "CFrame"))
                .unwrap()
        };
        Shown {
            seat: at(self.seat),
            front: at(self.wheels[0]),
            rear: at(self.wheels[1]),
            root: at(self.root),
        }
    }

    fn frames(&mut self, n: usize) -> Vec<Shown> {
        let mut shown = vec![self.shown()];
        for _ in 0..n {
            self.session.step();
            shown.push(self.shown());
        }
        shown
    }
}

type Part = fn(&Shown) -> CFrame;

fn turned(a: Mat3, b: Mat3) -> Vec3 {
    let turn = Quat::from_mat3(&b) * Quat::from_mat3(&a).inverse();
    let turn = if turn.w < 0.0 { -turn } else { turn };
    turn.to_scaled_axis()
}

fn steps(frames: &[Shown], of: Part) -> Vec<Vec3> {
    (frames.windows(2))
        .map(|w| of(&w[1]).position - of(&w[0]).position)
        .collect()
}

fn turns(frames: &[Shown], of: Part) -> Vec<Vec3> {
    (frames.windows(2))
        .map(|w| turned(of(&w[0]).rotation, of(&w[1]).rotation))
        .collect()
}

fn jolt(moves: &[Vec3]) -> f32 {
    (moves.windows(2))
        .map(|w| (w[1] - w[0]).length())
        .fold(0.0, f32::max)
}

fn assert_flows(name: &str, frames: &[Shown]) {
    let parts: [(&str, Part); 4] = [
        ("seat", |s| s.seat),
        ("front", |s| s.front),
        ("rear", |s| s.rear),
        ("rider", |s| s.root),
    ];
    for (part, of) in parts {
        let (steps, turns) = (steps(frames, of), turns(frames, of));
        assert!(steps.iter().all(|s| s.is_finite()), "{name} {part}");
        assert!(
            jolt(&steps) < 0.08,
            "{name} {part} {} {steps:?}",
            jolt(&steps)
        );
        assert!(
            jolt(&turns) < 0.08,
            "{name} {part} {} {turns:?}",
            jolt(&turns)
        );
    }
}

fn assert_cruises(name: &str, frames: &[Shown]) {
    assert_flows(name, frames);
    for step in steps(frames, |s| s.seat) {
        assert!((0.36..0.44).contains(&step.length()), "{name} {step}");
    }
    for of in [|s: &Shown| s.front, |s: &Shown| s.rear] {
        for spin in turns(frames, of) {
            assert!((0.17..0.23).contains(&spin.length()), "{name} {spin}");
        }
    }
}

fn steering(shown: &Shown) -> f32 {
    let axle = shown.seat.rotation.inverse() * shown.front.rotation.x_axis;
    (-axle.z).atan2(axle.x).to_degrees()
}

const OWNERS: [(&str, &str); 2] = [("client", ""), ("server", SERVED)];

#[test]
fn a_car_drives_and_steers_smoothly_whoever_simulates_it() {
    for (name, setup) in OWNERS {
        let mut ride = ride(setup);
        ride.controls(1.0, 0.0);
        let launch = steps(&ride.frames(60), |s| s.seat);
        assert!(jolt(&launch) < 0.08, "{name} {} {launch:?}", jolt(&launch));
        assert_cruises(name, &ride.frames(60));
        for (steer, way) in [(1.0, -1.0), (-1.0, 1.0)] {
            ride.controls(1.0, steer);
            assert_flows(name, &ride.frames(40));
            let frames = ride.frames(60);
            assert_cruises(name, &frames);
            for shown in &frames {
                let angle = steering(shown) * way;
                assert!((20.0..30.0).contains(&angle), "{name} {steer} {angle}");
            }
            for turn in turns(&frames, |s| s.seat) {
                assert!(turn.y * way > 0.005, "{name} {steer} {turn}");
            }
        }
        assert!(ride.seated(), "{name}");
    }
}

#[test]
fn a_car_stops_at_a_wall_and_backs_away() {
    const WALL: &str = r#"local wall = block("Part", "Wall", Vector3.new(60, 20, 4), CFrame.new(0, 10, -40), workspace)
    wall.Anchored = true
    "#;
    for (name, setup) in OWNERS {
        let mut ride = ride(&format!("{WALL}{setup}"));
        ride.controls(1.0, 0.0);
        let frames = ride.frames(240);
        for shown in &frames {
            assert!(shown.seat.position.is_finite(), "{name}");
            assert!(
                shown.front.position.z > -36.5,
                "{name} {}",
                shown.front.position
            );
            assert!(
                (shown.seat.position.y - 2.5).abs() < 3.0,
                "{name} {}",
                shown.seat.position
            );
        }
        let step = (steps(&frames, |s| s.seat).iter())
            .map(|s| s.length())
            .fold(0.0, f32::max);
        assert!(step < 0.6, "{name} {step}");
        let stopped = frames[frames.len() - 1].seat.position;
        assert!(stopped.z < -25.0, "{name} {stopped}");
        ride.controls(-1.0, 0.0);
        let back = ride.frames(120);
        let away = back[back.len() - 1].seat.position;
        assert!(away.z > stopped.z + 20.0, "{name} {stopped} {away}");
    }
}

#[test]
fn a_jump_leaves_a_moving_car_whoever_simulates_it() {
    for (name, setup) in OWNERS {
        let mut ride = ride(setup);
        ride.controls(1.0, 0.0);
        ride.frames(90);
        ride.on_client("h.Jump = true");
        let frames = ride.frames(60);
        assert!(!ride.seated(), "{name} {:?}", ride.logs());
        let steps = steps(&frames, |s| s.seat);
        assert!(jolt(&steps) < 0.2, "{name} {} {steps:?}", jolt(&steps));
        assert!(steps.iter().all(|s| s.z < 0.02), "{name} {steps:?}");
    }
}

#[test]
fn a_car_a_script_keeps_rejoining_plays_on() {
    const REJOIN: &str = r#"local spare = block("Part", "Spare", Vector3.new(1, 1, 1), CFrame.new(0, 3.5, 5), model)
    spare.Massless = true
    spare.CanCollide = false
    local weld
    RunService.Heartbeat:Connect(function()
        if weld then weld:Destroy() end
        weld = Instance.new("WeldConstraint")
        spare.CFrame = seat.CFrame * CFrame.new(0, 1, 5)
        weld.Part0, weld.Part1 = seat, spare
        weld.Parent = model
        seat:SetNetworkOwner(nil)
    end)
    "#;
    let mut ride = ride(&format!("{SERVED}{REJOIN}"));
    ride.controls(1.0, 0.0);
    ride.frames(90);
    let steps = steps(&ride.frames(300), |s| s.seat);
    assert!(jolt(&steps) < 0.1, "{} {steps:?}", jolt(&steps));
    assert!(steps.iter().all(|s| s.z < -0.25), "{steps:?}");
}

#[test]
fn a_car_with_motor6d_wheels_turns_them_smoothly_whoever_simulates_it() {
    for (name, setup) in OWNERS {
        let mut ride = ride(&format!("{POSED}{setup}"));
        ride.controls(1.0, 0.0);
        ride.frames(90);
        assert_cruises(name, &ride.frames(60));
        ride.controls(1.0, 1.0);
        ride.frames(60);
        let frames = ride.frames(60);
        assert_cruises(name, &frames);
        for shown in &frames {
            let angle = steering(shown);
            assert!((-26.0..-24.0).contains(&angle), "{name} {angle}");
        }
        ride.on_client("h.Jump = true");
        ride.frames(20);
        assert!(!ride.seated(), "{name}");
    }
}

#[test]
fn the_space_key_leaves_any_seat_whoever_simulates_it() {
    const PLAIN: &str = r#"local plain = block("Seat", "Seat", seat.Size, seat.CFrame, nil)
    seat:Destroy()
    for _, c in model:GetChildren() do
        if c:IsA("BasePart") then c.CanCollide = true else c:Destroy() end
    end
    seat = plain
    seat.Parent = model
    "#;
    const CONTROLS: &str = r#"local held = false
    local UIS = game:GetService("UserInputService")
    UIS.InputBegan:Connect(function(i) if i.KeyCode == Enum.KeyCode.Space then held = true end end)
    UIS.InputEnded:Connect(function(i) if i.KeyCode == Enum.KeyCode.Space then held = false end end)
    game:GetService("RunService").RenderStepped:Connect(function() h.Jump = held end)
    "#;
    for kind in ["", PLAIN] {
        for (name, setup) in OWNERS {
            let mut ride = ride(&format!("{kind}{setup}"));
            ride.on_client(CONTROLS);
            for down in [true, false] {
                let code = "Space".to_owned();
                ride.session.input(0, crate::InputEvent::Key { code, down });
                ride.frames(4);
            }
            ride.frames(20);
            assert!(!ride.seated(), "{name} {:?}", ride.logs());
        }
    }
}

#[test]
fn a_passenger_jumps_out_of_another_players_car() {
    const SECOND: &str = r#"local second = block("Seat", "Second", Vector3.new(4, 1, 2), CFrame.new(0, 3.5, 4.5), model)
    local weld = Instance.new("WeldConstraint")
    weld.Part0, weld.Part1 = seat, second
    weld.Parent = model
    "#;
    let mut ride = ride(SECOND);
    ride.session.join("B", 2).unwrap();
    ride.session.run_for(4.0);
    assert!(ride.sits(1, "B"), "{:?}", ride.logs());
    ride.controls(1.0, 0.0);
    ride.frames(60);
    (ride.session.client(1).unwrap())
        .run_extra_script("game.Players.LocalPlayer.Character.Humanoid.Jump = true")
        .unwrap();
    ride.frames(20);
    assert!(!ride.sits(1, "B"));
    assert!(ride.seated());
}
