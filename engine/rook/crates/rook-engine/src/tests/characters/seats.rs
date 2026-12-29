//! Seats against what Roblox's servers answered
//! (docs/behavior/characters/seats.md): the server seats a character that
//! touches a seat, and the client that simulates it gets it up.

use crate::tests::*;

const FLOOR: &str = r#"local b = Instance.new("Part")
    b.Anchored = true
    b.Size = Vector3.new(400, 2, 400)
    b.Position = Vector3.new(0, -1, 0)
    b.Parent = workspace
    "#;

/// What the server and the client printed while `local` (a LocalScript
/// body, run once the character `c`, its Humanoid `h` and root `r` are
/// there) ran for `seconds`, with `setup` a server Script's source.
fn play(setup: &str, local: &str, seconds: f64) -> (Vec<String>, Vec<String>) {
    let server = Server::new(&Options::default()).unwrap();
    add_script(
        &server,
        "ServerScriptService",
        "Setup",
        &format!("{FLOOR}\n{setup}"),
    );
    let source = format!(
        r#"local RunService = game:GetService("RunService")
        local p = game.Players.LocalPlayer
        local c = p.Character or p.CharacterAdded:Wait()
        local h = c:WaitForChild("Humanoid")
        local r = c:WaitForChild("HumanoidRootPart")
        task.wait(0.5)
        local function frames(n) for _ = 1, n do RunService.Heartbeat:Wait() end end
        {local}"#
    );
    add_local_script(&server, "Play", &source);
    let mut server = server;
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("A", 1).unwrap();
    session.run_for(seconds + 1.0);
    let client = lines(session.client(0).unwrap());
    (lines(session.server()), client)
}

#[test]
fn a_seat_takes_who_touches_it_and_a_jump_leaves_it() {
    let setup = r#"local s = Instance.new("Seat")
        s.Name = "Bench"
        s.Anchored = true
        s.Size = Vector3.new(2, 1, 2)
        s.Position = Vector3.new(10, 0.5, 0)
        s.Parent = workspace
        s:GetPropertyChangedSignal("Occupant"):Connect(function()
            local o, w = s.Occupant, s:FindFirstChild("SeatWeld")
            print("occupant", o and o.Parent.Name or "nil", o and o.SeatPart == s, w ~= nil)
            if w then print("weld", w.Part0 == s, w.Part1.Name, w.C0.Position, w.C1.Position) end
            if o then
                game:GetService("RunService").Heartbeat:Wait()
                print("server", o:GetState().Name)
            end
        end)"#;
    let local = r#"local s = workspace:WaitForChild("Bench")
        h.Seated:Connect(function(active, seat)
            print("seated", active, seat and seat.Name or "nil")
        end)
        c:PivotTo(CFrame.new(10, 5, 0))
        frames(60)
        print(string.format("sat %s %s %s %.2f", tostring(h.SeatPart == s),
            tostring(s.Occupant == h), h:GetState().Name, r.Position.Y - s.Position.Y))
        h.Jump = true
        frames(30)
        print(string.format("left %s %s %s %s", tostring(h.SeatPart), tostring(s.Occupant),
            tostring(s:FindFirstChild("SeatWeld")), tostring(h.Sit)))"#;
    let (server, client) = play(setup, local, 3.0);
    assert!(
        server.iter().any(|l| l == "occupant A true true"),
        "{server:?}"
    );
    assert!(
        (server.iter()).any(|l| l.starts_with("weld true HumanoidRootPart 0, 0.5, 0 0, -1.4863")),
        "{server:?}"
    );
    assert!(server.iter().any(|l| l == "server Seated"), "{server:?}");
    assert!(
        server.iter().any(|l| l == "occupant nil nil false"),
        "{server:?}"
    );
    assert!(
        client.iter().any(|l| l == "seated true Bench"),
        "{client:?}"
    );
    assert!(
        client.iter().any(|l| l == "sat true true Seated 1.99"),
        "{client:?}"
    );
    assert!(client.iter().any(|l| l == "seated false nil"), "{client:?}");
    assert!(
        client.iter().any(|l| l == "left nil nil nil false"),
        "{client:?}"
    );
}

/// A seat its sitter just left refuses it for 3 seconds (creator-docs
/// Seat), and an occupied one warns (measured).
#[test]
fn seats_refuse_as_roblox_does() {
    let setup = r#"local function seat(name, x)
            local s = Instance.new("Seat")
            s.Name = name
            s.Anchored = true
            s.Position = Vector3.new(x, 50, 0)
            s.Parent = workspace
            return s
        end
        local a, b = seat("A", 0), seat("B", 20)
        local p = game.Players.PlayerAdded:Wait()
        local c = p.Character or p.CharacterAdded:Wait()
        local h = c:WaitForChild("Humanoid")
        c.Archivable = true
        local other = c:Clone()
        other.Parent = workspace
        print("proxy", pcall(a.Sit, a, newproxy()))
        a:Sit(h)
        print("sat", a.Occupant == h, h.SeatPart == a, h.Sit)
        a:Sit(other.Humanoid)
        print("second", a.Occupant == h, other.Humanoid.SeatPart)
        b:Sit(h)
        print("moved", a.Occupant, b.Occupant, h.Sit)
        a:Sit(h)
        print("again", a.Occupant)
        a:Sit(other.Humanoid)
        print("other", a.Occupant == other.Humanoid)
        task.wait(3.2)
        b:Sit(h)
        print("later", b.Occupant == h)
        h.Sit = false
        local v = Instance.new("VehicleSeat")
        v.Anchored = true
        v.Position = Vector3.new(40, 50, 0)
        v.Parent = workspace
        v:Sit(h)
        print("standing", v.Occupant == h, b.Occupant, h.SeatPart == v)"#;
    let (server, _) = play(setup, "", 5.0);
    for line in [
        "proxy true",
        "sat true true true",
        "second true nil",
        "moved nil nil false",
        "again nil",
        "other true",
        "later true",
        "standing true nil true",
    ] {
        assert!(server.iter().any(|l| l == line), "{line}: {server:?}");
    }
    assert!(
        server.iter().any(|l| l == "Sit : This Seat is occupied"),
        "{server:?}"
    );
}

#[test]
fn a_disabled_seat_takes_only_who_is_told_to_sit() {
    for class in ["Seat", "VehicleSeat"] {
        for caller in ["server", "client"] {
            let setup = format!(
                r#"local s = Instance.new("{class}")
                s.Name = "Bench"
                s.Anchored = true
                s.Disabled = true
                s.Size = Vector3.new(4, 1, 4)
                s.Position = Vector3.new(10, 0.5, 0)
                s.Parent = workspace
                s.Touched:Connect(function(part)
                    if part.Parent:FindFirstChild("Humanoid") then s:SetAttribute("Touched", true) end
                end)
                task.wait(3)
                print("touched", s:GetAttribute("Touched"), s.Occupant)
                local h = game.Players:GetPlayers()[1].Character.Humanoid
                if "{caller}" == "server" then
                    s:Sit(h)
                else
                    s:SetAttribute("Ask", true)
                    task.wait(0.5)
                end
                print("told", s.Occupant == h, h.SeatPart == s, s.Disabled)"#
            );
            let local = r#"local s = workspace:WaitForChild("Bench")
                s:GetAttributeChangedSignal("Ask"):Connect(function() s:Sit(h) end)
                c:PivotTo(CFrame.new(10, 5, 0))"#;
            let (server, client) = play(&setup, local, 4.0);
            assert_eq!(
                server,
                ["touched true nil", "told true true true"],
                "{class} {caller}: {client:?}"
            );
        }
    }
}

/// A loose VehicleSeat carries its driver: the driver's client simulates
/// the whole of it, the server hears how it's driven, and the controls
/// let go when the driver gets up.
#[test]
fn a_vehicle_seat_carries_its_driver() {
    let setup = r#"local s = Instance.new("VehicleSeat")
        s.Name = "Kart"
        s.Size = Vector3.new(4, 1, 4)
        s.Position = Vector3.new(10, 0.5, 0)
        s.Parent = workspace
        local push = Instance.new("BodyVelocity")
        push.MaxForce = Vector3.new(1e6, 0, 1e6)
        push.Velocity = Vector3.zero
        push.Parent = s
        s:GetPropertyChangedSignal("Throttle"):Connect(function()
            print("throttle", s.Throttle, s.ThrottleFloat)
            push.Velocity = Vector3.new(0, 0, -20 * s.Throttle)
        end)
        s:GetPropertyChangedSignal("Occupant"):Connect(function()
            if s.Occupant then return end
            print(string.format("drove %.0f", s.Position.Z))
        end)"#;
    let local = r#"local s = workspace:WaitForChild("Kart")
        c:PivotTo(CFrame.new(10, 5, 0))
        frames(60)
        print("driver", h.SeatPart == s, h:GetState().Name)
        s.ThrottleFloat = 1
        frames(60)
        print(string.format("rode %.0f %.2f", s.Position.Z, r.Position.Y - s.Position.Y))
        h.Jump = true
        frames(20)
        print("out", h.SeatPart, s.Throttle)"#;
    let (server, client) = play(setup, local, 4.0);
    assert!(
        client.iter().any(|l| l == "driver true Seated"),
        "{client:?}"
    );
    assert!(server.iter().any(|l| l == "throttle 1 1"), "{server:?}");
    let rode = client
        .iter()
        .find(|l| l.starts_with("rode "))
        .unwrap_or_else(|| panic!("{client:?}"));
    let mut words = rode.split(' ').skip(1);
    let z: f32 = words.next().unwrap().parse().unwrap();
    assert!(z < -10.0, "{rode}");
    assert_eq!(words.next(), Some("1.99"), "{rode}");
    assert!(server.iter().any(|l| l == "throttle 0 0"), "{server:?}");
    assert!(client.iter().any(|l| l == "out nil 0"), "{client:?}");
    let drove = server
        .iter()
        .find(|l| l.starts_with("drove "))
        .unwrap_or_else(|| panic!("{server:?}"));
    let at: f32 = drove[6..].parse().unwrap();
    assert!(at < -10.0, "{drove}");
}

/// A seated VehicleSeat's assembly stays awake for its driver (creator-docs
/// sleep system), through `Occupant` and `Seat:Sit` as scripts see it.
#[test]
fn a_seated_vehicle_seat_keeps_its_driver_awake() {
    let setup = r#"local s = Instance.new("VehicleSeat")
        s.Name = "Kart"
        s.Size = Vector3.new(4, 1, 4)
        s.Position = Vector3.new(10, 0.5, 0)
        s.Parent = workspace"#;
    let local = r#"local s = workspace:WaitForChild("Kart")
        c:PivotTo(CFrame.new(10, 5, 0))
        frames(60)
        task.wait(2.2)
        print("seated", h.SeatPart == s, h:GetState().Name, workspace:GetNumAwakeParts() > 0)
        h.Jump = true
        frames(30)
        print("out", s.Occupant, h.SeatPart)"#;
    let (server, client) = play(setup, local, 4.5);
    assert!(
        client.iter().any(|l| l == "seated true Seated true"),
        "{client:?}"
    );
    assert!(client.iter().any(|l| l == "out nil nil"), "{client:?}");
    assert!(server.is_empty(), "{server:?}");
}

#[test]
fn who_sits_in_a_vehicle_simulates_all_of_it() {
    let setup = r#"local cart = Instance.new("Seat")
        cart.Name = "Cart"
        cart.Size = Vector3.new(4, 1, 4)
        cart.Position = Vector3.new(10, 0.5, 0)
        cart.Parent = workspace
        local trailer = Instance.new("Part")
        trailer.Name = "Trailer"
        trailer.Size = Vector3.new(2, 1, 2)
        trailer.Position = Vector3.new(10, 0.5, 6)
        trailer.Parent = workspace
        local rope = Instance.new("RopeConstraint")
        local x, y = Instance.new("Attachment"), Instance.new("Attachment")
        x.Parent, y.Parent = cart, trailer
        rope.Attachment0, rope.Attachment1 = x, y
        rope.Length = 12
        rope.Parent = cart
        local function owner()
            local who = trailer:GetNetworkOwner()
            return who and who.Name or "nil", trailer:GetNetworkOwnershipAuto()
        end
        print("empty", owner())
        cart:GetPropertyChangedSignal("Occupant"):Connect(function()
            print(cart.Occupant and "taken" or "free", owner())
            if not cart.Occupant then
                task.wait(1)
                print("trailer", trailer.Position.Y < 1)
            end
        end)"#;
    let local = r#"local trailer = workspace:WaitForChild("Trailer")
        c:PivotTo(CFrame.new(10, 5, 0))
        frames(60)
        local mover = Instance.new("BodyPosition")
        mover.P = 25000
        mover.D = 1500
        mover.MaxForce = Vector3.new(math.huge, math.huge, math.huge)
        mover.Position = Vector3.new(10, 6, 6)
        mover.Parent = trailer
        frames(90)
        print("lifted", h.SeatPart ~= nil, math.round(trailer.Position.Y))
        h.Jump = true"#;
    let (server, client) = play(setup, local, 5.0);
    assert_eq!(client, ["lifted true 6"], "{server:?}");
    assert_eq!(
        server,
        [
            "empty nil true",
            "taken A true",
            "free nil true",
            "trailer false"
        ],
        "{client:?}"
    );
}

#[test]
fn a_loose_seat_keeps_its_place_and_motion_when_sat_in() {
    let setup = r#"local RunService = game:GetService("RunService")
        local function frames(n) for _ = 1, n do RunService.Heartbeat:Wait() end end
        local function rig(at)
            local model = Instance.new("Model")
            local root = Instance.new("Part")
            root.Name = "HumanoidRootPart"
            root.Size = Vector3.new(2, 2, 1)
            root.Position = at
            root.Parent = model
            local h = Instance.new("Humanoid")
            h.RequiresNeck = false
            h.Parent = model
            model.PrimaryPart = root
            model.Parent = workspace
            root:SetNetworkOwner(nil)
            return h, root
        end
        local function seat(at)
            local s = Instance.new("Seat")
            s.Size = Vector3.new(4, 1, 4)
            s.Position = at
            s.Parent = workspace
            s:SetNetworkOwner(nil)
            return s
        end
        local s = seat(Vector3.new(100, 0.5, 0))
        local h, root = rig(Vector3.new(90, 3, 0))
        frames(30)
        s.AssemblyLinearVelocity = Vector3.new(0, 0, -20)
        root.AssemblyLinearVelocity = Vector3.new(0, 0, 20)
        s:Sit(h)
        print(string.format("sat %.0f %.0f %.0f %.0f %.0f", s.Position.X, root.Position.X,
            math.abs(s.AssemblyLinearVelocity.X), s.AssemblyLinearVelocity.Z, root.AssemblyLinearVelocity.Z))
        local t = seat(Vector3.new(200, 100, 0))
        local i, other = rig(Vector3.new(190, 100, 0))
        t.AssemblyAngularVelocity = Vector3.new(0, 2, 0)
        t:Sit(i)
        print(string.format("turning %.0f %.0f %.1f %.1f", t.Position.X, other.Position.X,
            t.AssemblyAngularVelocity.Y, other.AssemblyAngularVelocity.Y))
        local u = seat(Vector3.new(300, 0.5, 0))
        u.Anchored = true
        local j, falling = rig(Vector3.new(290, 3, 0))
        frames(30)
        u.Anchored = false
        u.CFrame = CFrame.new(falling.Position - Vector3.new(0, 1.2, 0))
        u.AssemblyLinearVelocity = Vector3.zero
        local x = u.Position.X
        frames(10)
        local above = u.CFrame:PointToObjectSpace(falling.Position)
        print(string.format("touched %s %s %.1f", tostring(u.Occupant == j),
            tostring(math.abs(u.Position.X - x) < 0.5), math.abs(above.X) + math.abs(above.Z)))"#;
    let (server, _) = play(setup, "", 5.0);
    for line in [
        "sat 100 100 0 -20 -20",
        "turning 200 200 2.0 2.0",
        "touched true true 0.0",
    ] {
        assert!(server.iter().any(|l| l == line), "{line}: {server:?}");
    }
}

#[test]
fn an_r15_weld_reaches_down_by_the_rigs_hip_attachments_and_thigh() {
    let setup = r#"local function part(model, name, size)
            local p = Instance.new("Part")
            p.Name, p.Size, p.Position, p.Parent = name, size, Vector3.new(90, 3, 0), model
            return p
        end
        local function attach(on, name, y)
            local a = Instance.new("Attachment")
            a.Name, a.Position, a.Parent = name, Vector3.new(0, y, 0), on
        end
        local function sat(label, rig)
            local model = Instance.new("Model")
            local root = part(model, "HumanoidRootPart", Vector3.new(2, rig.tall or 2, 1))
            if rig.root then attach(root, "RootRigAttachment", rig.root) end
            local welded = {}
            if rig.torso then
                local lower = part(model, "LowerTorso", Vector3.new(2, 0.4, 1))
                if rig.torso ~= true then attach(lower, "RootRigAttachment", rig.torso) end
                if rig.hip then attach(lower, "LeftHipRigAttachment", rig.hip) end
                table.insert(welded, lower)
            end
            if rig.thigh then
                table.insert(welded, part(model, "LeftUpperLeg", Vector3.new(1, 1.2, rig.thigh)))
            end
            for _, other in welded do
                local weld = Instance.new("WeldConstraint")
                weld.Part0, weld.Part1, weld.Parent = root, other, root
            end
            local h = Instance.new("Humanoid")
            h.RigType = Enum.HumanoidRigType.R15
            h.RequiresNeck = false
            h.Parent = model
            model.PrimaryPart = root
            model.Parent = workspace
            local s = Instance.new("Seat")
            s.Anchored, s.Size, s.Position = true, Vector3.new(4, 1, 4), Vector3.new(100, 50, 0)
            s.Parent = workspace
            s:Sit(h)
            print(string.format("%s %.4f %.4f", label, s.SeatWeld.C1.Position.Y,
                root.Position.Y - s.Position.Y))
            model:Destroy()
            s:Destroy()
        end
        sat("bare", {})
        sat("welded torso", { torso = true })
        sat("root attachment", { torso = true, root = -1 })
        sat("no torso", { root = -1 })
        sat("both", { torso = 0.2, root = -1, tall = 4 })
        sat("leg", { torso = 0.2, root = -1, hip = -0.2, thigh = 1 })
        sat("thick leg", { torso = 0.2, root = -1, hip = -0.2, thigh = 2 })
        sat("no thigh", { torso = -0.2002, root = -1, hip = -0.2002 })
        sat("real", { torso = -0.2002, root = -1, hip = -0.2002, thigh = 0.9727 })"#;
    let (server, _) = play(setup, "", 1.0);
    for line in [
        "bare 0.0000 0.5000",
        "welded torso 0.0000 0.5000",
        "root attachment -1.0000 1.5000",
        "no torso -1.0000 1.5000",
        "both -1.2000 1.7000",
        "leg -1.9000 2.4000",
        "thick leg -2.4000 2.9000",
        "no thigh -1.0000 1.5000",
        "real -1.4864 1.9864",
    ] {
        assert!(server.iter().any(|l| l == line), "{line}: {server:?}");
    }
}

#[test]
fn a_client_cannot_sit_on_a_seat_it_made() {
    let setup = r#"local s = Instance.new("Seat")
        s.Name = "Served"
        s.Anchored = true
        s.Position = Vector3.new(60, 50, 60)
        s.Parent = workspace"#;
    let local = r#"local served = workspace:WaitForChild("Served")
        local function made(parent, anchored)
            local s = Instance.new("Seat")
            s.Anchored = anchored
            s.Position = r.Position + Vector3.new(10, 0, 0)
            s.Parent = parent
            frames(10)
            s:Sit(h)
            frames(10)
            print("made", s.Occupant, h.SeatPart, s:FindFirstChild("SeatWeld"), h.Sit)
            s:Destroy()
        end
        made(workspace, true)
        made(workspace, false)
        made(c, false)
        served:Sit(h)
        print("at once", h.Sit, served.Occupant, served:FindFirstChild("SeatWeld"))
        frames(10)
        print("served", served.Occupant == h, h.SeatPart == served)"#;
    let (_, client) = play(setup, local, 4.0);
    let made = client
        .iter()
        .filter(|l| *l == "made nil nil nil false")
        .count();
    assert_eq!(made, 3, "{client:?}");
    for line in ["at once false nil nil", "served true true"] {
        assert!(client.iter().any(|l| l == line), "{line}: {client:?}");
    }
}

#[test]
fn a_character_sat_on_the_floor_stays_level_and_stands_up_again_as_the_server_reads_its_floor() {
    let setup = r#"b.Material = Enum.Material.Grass
        local p = game.Players:GetPlayers()[1] or game.Players.PlayerAdded:Wait()
        local h = (p.Character or p.CharacterAdded:Wait()):WaitForChild("Humanoid")
        h:GetPropertyChangedSignal("FloorMaterial"):Connect(function()
            print(h.FloorMaterial.Name, h.RootPart.Position.Y > 20)
        end)"#;
    let local = r#"
        local function say(name)
            print(name, h:GetState().Name, r.CFrame.UpVector.Y > 0.95, math.round(r.Position.Y * 2) / 2)
        end
        c:PivotTo(CFrame.new(0, 3, 0))
        task.wait(0.5)
        say("standing")
        h.Sit = true
        task.wait(1)
        say("sat")
        h.Sit = false
        task.wait(1)
        say("stood")
        c:PivotTo(r.CFrame + Vector3.new(0, 60, 0))"#;
    let (server, client) = play(setup, local, 4.5);
    assert_eq!(server, ["Grass false", "Air true", "Grass false"]);
    assert_eq!(
        client,
        [
            "standing Running true 3",
            "sat Seated true 1",
            "stood Running true 3",
        ]
    );
}

#[test]
fn a_seat_takes_a_players_npc_only_on_its_first_touch() {
    let setup = r#"local Players = game:GetService("Players")
        local player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
        local character = player.Character or player.CharacterAdded:Wait()
        local at = character:WaitForChild("HumanoidRootPart").Position
        task.wait(0.5)
        local rigs = {}
        for i, held in { true, false } do
            local place = Vector3.new(at.X + i * 14 - 21, 0.5, at.Z + 12)
            local seat = Instance.new("Seat")
            seat.Anchored = true
            seat.Position = place
            seat.Parent = workspace
            local rig = Players:CreateHumanoidModelFromDescription(
                Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
            rig:PivotTo(CFrame.new(place + Vector3.new(0, 3, 0)))
            rig.Parent = workspace
            rigs[i] = { rig = rig, held = held }
        end
        local function seated(when)
            print(when, rigs[1].rig.Humanoid.Sit, rigs[2].rig.Humanoid.Sit)
        end
        task.wait(1.5)
        for _, r in rigs do
            if r.held then task.delay(0.1, function() r.rig.HumanoidRootPart:SetNetworkOwner(nil) end) end
            r.rig.Humanoid.Jump = true
        end
        task.wait(1.9)
        seated("up")
        print(rigs[1].rig.HumanoidRootPart:GetNetworkOwner(), rigs[2].rig.HumanoidRootPart:GetNetworkOwner())
        for _, r in rigs do r.rig.Humanoid.PlatformStand = true end
        task.wait(1.6)
        for _, r in rigs do r.rig.Humanoid.PlatformStand = false end
        task.wait(1.6)
        seated("again")"#;
    let (server, _) = play(setup, "", 8.0);
    assert_eq!(server, ["up false false", "nil A", "again true false"]);
}
