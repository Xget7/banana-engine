use crate::tests::*;

const RIG: &str = r##"
local V = Vector3.new
local slot = 0
local function make(class, parent, props)
    local made = Instance.new(class)
    for key, value in props or {} do
        made[key] = value
    end
    made.Parent = parent
    return made
end
local function near(x, step)
    local n = math.round(x / step) * step
    return n == 0 and 0 or n
end
local function near3(v, step)
    return `{near(v.X, step)} {near(v.Y, step)} {near(v.Z, step)}`
end
local function rig(class, options)
    options = options or {}
    slot += 1
    local at = V(slot * 100, 500, 0)
    local floor
    if options.floor ~= false then
        floor = make("Part", workspace, { Anchored = true, Size = V(80, 2, 80), Position = at - V(0, 5, 0) })
        for key, value in options.floor or {} do
            floor[key] = value
        end
    end
    local model = make("Model", workspace, { Name = "Rig" })
    local root = make("Part", nil, { Size = V(2, 2, 1), Name = "Root", CustomPhysicalProperties = PhysicalProperties.new(1, 0, 0) })
    root.CFrame = CFrame.new(at + V(0, options.above or 0, 0)) * CFrame.Angles(0, 0, math.rad(options.tilt or 0))
    if options.floats then
        make("VectorForce", root, {
            Attachment0 = make("Attachment", root),
            RelativeTo = Enum.ActuatorRelativeTo.World,
            ApplyAtCenterOfMass = true,
            Force = V(0, root:GetMass() * workspace.Gravity, 0),
        })
    end
    local manager = make("ControllerManager", nil, { RootPart = root, BaseMoveSpeed = 10, BaseTurnSpeed = 2, FacingDirection = V(0, 0, -1) })
    local controller = make(class, manager, class == "GroundController" and { GroundOffset = 3 } or nil)
    for key, value in options.controller or {} do
        controller[key] = value
    end
    local sensor = make("ControllerPartSensor", root, { SearchDistance = 8 })
    manager.GroundSensor = sensor
    for key, value in options.manager or {} do
        manager[key] = value
    end
    manager.ActiveController = controller
    root.Parent = model
    manager.Parent = model
    return { at = at, root = root, controller = controller, manager = manager, sensor = sensor, floor = floor, model = model }
end
local function height(r)
    return near(r.root.Position.Y - r.at.Y, 0.05)
end
local function speed(r)
    return near(r.root.AssemblyLinearVelocity.X, 0.5)
end
local function lean(r)
    return near(math.deg(math.acos(math.clamp(r.root.CFrame.UpVector.Y, -1, 1))), 5)
end
local function heading(r)
    local look = r.root.CFrame.LookVector
    return near(math.deg(math.atan2(-look.X, -look.Z)), 5)
end
local right = { MovingDirection = V(1, 0, 0) }
"##;

fn rigged(source: &str, seconds: f64) -> Vec<String> {
    let mut s = Server::new(&Options::default()).unwrap();
    add_script(
        &s,
        "ServerScriptService",
        "Script",
        &format!("{RIG}\n{source}"),
    );
    s.start();
    s.run_for(seconds);
    lines(&s)
}

#[test]
fn a_ground_controller_holds_its_root_over_the_floor() {
    let source = r##"
        local level = rig("GroundController")
        local low = rig("GroundController", { above = -1 })
        local heavy = rig("GroundController", { above = -1 })
        heavy.root.CustomPhysicalProperties = PhysicalProperties.new(20, 0, 0)
        local dropped = rig("GroundController", { above = 4 })
        local deep = rig("GroundController", { controller = { GroundOffset = 1 } })
        task.wait(1)
        print(height(level), height(low), height(heavy), height(dropped), height(deep))
        print(near(level.root.AssemblyLinearVelocity.Magnitude, 0.1), level.controller.Active)
    "##;
    assert_eq!(rigged(source, 1.5), ["0 -0.05 -0.05 -0.05 -2", "0 true"]);
}

#[test]
fn a_ground_controller_raises_its_root_without_throwing_it() {
    let source = r##"
        local low = rig("GroundController", { above = -2 })
        local thrown = rig("GroundController")
        thrown.root.AssemblyLinearVelocity = V(0, 50, 0)
        local highest, flown = -10, 0
        for _ = 1, 40 do
            task.wait()
            highest = math.max(highest, low.root.Position.Y - low.at.Y)
            flown = math.max(flown, thrown.root.Position.Y - thrown.at.Y)
        end
        print(near(highest, 0.1), near(flown, 0.5))
    "##;
    assert_eq!(rigged(source, 1.5), ["0 6.5"]);
}

#[test]
fn a_ground_controller_walks_at_its_speed() {
    let source = r##"
        local plain = rig("GroundController", { manager = right })
        local half = rig("GroundController", { manager = { MovingDirection = V(0.5, 0, 0) } })
        local long = rig("GroundController", { manager = { MovingDirection = V(3, 0, 0) } })
        local fast = rig("GroundController", { manager = right, controller = { MoveSpeedFactor = 2 } })
        task.wait(1)
        print(speed(plain), speed(half), speed(long), speed(fast))
        plain.manager.MovingDirection = Vector3.zero
        task.wait(0.5)
        print(speed(plain), lean(plain), height(plain))
    "##;
    assert_eq!(rigged(source, 2.0), ["10 5 10 20", "0 0 0"]);
}

#[test]
fn a_ground_controller_speeds_up_and_slows_down_over_its_times() {
    let source = r##"
        local r = rig("GroundController", { manager = right, controller = { AccelerationTime = 1, DecelerationTime = 0.5 } })
        task.wait(0.5)
        local early = near(r.root.AssemblyLinearVelocity.X, 1)
        task.wait(1)
        local full = near(r.root.AssemblyLinearVelocity.X, 1)
        r.manager.MovingDirection = Vector3.zero
        task.wait(0.25)
        print(early, full, near(r.root.AssemblyLinearVelocity.X, 1))
        task.wait(0.5)
        print(near(r.root.AssemblyLinearVelocity.X, 1))
    "##;
    assert_eq!(rigged(source, 3.0), ["5 10 5", "0"]);
}

#[test]
fn friction_limits_what_a_ground_controller_can_do() {
    let source = r##"
        local slick = PhysicalProperties.new(1, 0, 0, 0, 0)
        local function on(friction, weight, tilt)
            local r = rig("GroundController", {
                manager = tilt and {} or { MovingDirection = V(1, 0, 0), BaseMoveSpeed = 100 },
                floor = { CustomPhysicalProperties = PhysicalProperties.new(1, 0.4, 0, 1, 1) },
                controller = { Friction = friction, FrictionWeight = weight },
            })
            if tilt then
                r.floor.CFrame *= CFrame.Angles(0, 0, math.rad(tilt))
            end
            return r
        end
        local none = on(0, 100)
        none.floor.CustomPhysicalProperties = slick
        local mixed = on(0.1, 1)
        local holds = on(1, 100, 20)
        local slides = on(0, 100, 20)
        slides.floor.CustomPhysicalProperties = slick
        task.wait(0.5)
        print(speed(none), near(mixed.root.AssemblyLinearVelocity.X, 5))
        print(near(holds.root.AssemblyLinearVelocity.Magnitude, 1), slides.root.AssemblyLinearVelocity.X < -10)
    "##;
    assert_eq!(rigged(source, 1.0), ["0 5", "0 true"]);
}

#[test]
fn a_controller_stands_its_root_up() {
    let source = r##"
        for _, class in { "GroundController", "AirController", "SwimController" } do
            local function leaning(controller)
                return rig(class, { tilt = 40, floats = class ~= "GroundController", floor = class == "GroundController" and {} or false, controller = controller })
            end
            local swims = class == "SwimController"
            local plain = leaning({})
            local slow = leaning(swims and { RollSpeedFactor = 0.25 } or { BalanceSpeed = 0.5 })
            local weak = leaning(swims and { RollMaxTorque = 0 } or { BalanceMaxTorque = 0 })
            local rigid = leaning(swims and { BalanceRigidityEnabled = true, RollMaxTorque = 0 } or { BalanceRigidityEnabled = true, BalanceMaxTorque = 0 })
            task.wait(0.5)
            print(class, lean(plain), lean(slow), lean(weak), lean(rigid))
        end
    "##;
    assert_eq!(
        rigged(source, 2.0),
        [
            "GroundController 0 25 40 0",
            "AirController 0 25 40 0",
            "SwimController 55 60 65 90",
        ]
    );
}

#[test]
fn a_controller_turns_to_the_facing_direction_at_its_turn_speed() {
    let source = r##"
        local left = { FacingDirection = V(-5, 0, 0) }
        local plain = rig("GroundController", { manager = left })
        local half = rig("GroundController", { manager = left, controller = { TurnSpeedFactor = 0.5 } })
        local air = rig("AirController", { manager = left, floats = true, floor = false, controller = { MaintainAngularMomentum = false } })
        local momentum = rig("AirController", { manager = left, floats = true, floor = false })
        local weak = rig("AirController", { manager = left, floats = true, floor = false, controller = { TurnMaxTorque = 0 } })
        local swim = rig("SwimController", { manager = left, floats = true, floor = false })
        task.wait(0.4)
        print(math.abs(heading(plain) - 45) <= 5, math.abs(heading(half) - 25) <= 5, math.abs(heading(air) - 45) <= 5, heading(weak), heading(swim))
        task.wait(1.5)
        print(heading(plain), heading(half), heading(air), heading(weak), heading(swim), heading(momentum))
    "##;
    assert_eq!(
        rigged(source, 2.5),
        ["true true true 0 0", "90 90 90 0 0 0"]
    );
}

#[test]
fn an_air_controller_moves_with_limited_force() {
    let source = r##"
        local function air(controller, manager)
            return rig("AirController", { floats = true, floor = false, controller = controller, manager = manager })
        end
        local pushed = air({ MoveMaxForce = 40 }, right)
        local up = air({ MoveMaxForce = 40 }, { MovingDirection = V(0, 1, 0) })
        local falling = rig("AirController", { floor = false, manager = right })
        local keeps = air({ MoveMaxForce = 40 })
        local stops = air({ MoveMaxForce = 40, MaintainLinearMomentum = false })
        local spins = air({}, { FacingDirection = Vector3.zero })
        local settles = air({ MaintainAngularMomentum = false }, { FacingDirection = Vector3.zero })
        local aside = air({ TurnMaxTorque = 1e5 }, { FacingDirection = V(-1, 0, 0) })
        keeps.root.AssemblyLinearVelocity = V(10, 0, 0)
        stops.root.AssemblyLinearVelocity = V(10, 0, 0)
        spins.root.AssemblyAngularVelocity = V(0, 3, 0)
        settles.root.AssemblyAngularVelocity = V(0, 3, 0)
        task.wait(0.5)
        print(speed(pushed), near(up.root.AssemblyLinearVelocity.Y, 1), falling.root.AssemblyLinearVelocity.Y < -80)
        print(speed(keeps), speed(stops), near(spins.root.AssemblyAngularVelocity.Y, 0.5), near(settles.root.AssemblyAngularVelocity.Y, 0.5))
        task.wait(1)
        print(speed(pushed), speed(stops), pushed.controller.Active, heading(aside))
    "##;
    assert_eq!(rigged(source, 2.0), ["5 0 true", "10 5 3 0", "10 0 true 0"]);
}

#[test]
fn a_body_held_up_by_a_force_holds_the_velocity_asked() {
    let source = r##"
        local swimmer = rig("SwimController", { floats = true, floor = false, manager = right })
        local part = make("Part", workspace, { Size = V(2, 2, 2), Position = V(30, 120, 0) })
        local hook = make("Attachment", part)
        make("VectorForce", part, { Attachment0 = hook, RelativeTo = Enum.ActuatorRelativeTo.World, ApplyAtCenterOfMass = true, Force = V(0, part:GetMass() * workspace.Gravity, 0) })
        make("LinearVelocity", part, { Attachment0 = hook, MaxForce = 1e5, RelativeTo = Enum.ActuatorRelativeTo.World, VectorVelocity = V(6, 0, 2) })
        task.wait(0.1)
        print(speed(swimmer))
        task.wait(0.4)
        print(speed(swimmer), near(swimmer.root.AssemblyLinearVelocity.Y, 1), near(part.AssemblyLinearVelocity.Y, 0.5))
    "##;
    assert_eq!(rigged(source, 1.0), ["10", "10 0 0"]);
}

#[test]
fn a_swim_controller_moves_and_turns_in_every_direction() {
    let source = r##"
        local up = rig("SwimController", { floor = false, manager = { MovingDirection = V(0, 1, 0) } })
        local along = rig("SwimController", { floor = false, manager = right, controller = { MoveSpeedFactor = 0.5 } })
        local dives = rig("SwimController", { floor = false, manager = { FacingDirection = V(0, 3, -4) } })
        local level = rig("SwimController", { floor = false, manager = { FacingDirection = V(0, 3, -4) }, controller = { PitchSpeedFactor = 0 } })
        task.wait(1)
        print(near3(up.root.AssemblyLinearVelocity, 0.5), near3(along.root.AssemblyLinearVelocity, 0.5))
        print(near3(dives.root.CFrame.LookVector, 0.1), near3(level.root.CFrame.LookVector, 0.1))
    "##;
    assert_eq!(
        rigged(source, 1.5),
        ["0 10 0 5 0 0", "0 -0.8 -0.6000000000000001 0 0 -1"]
    );
}

#[test]
fn a_swim_controller_without_roll_torque_pitches_about_its_own_right() {
    let source = r##"
        local r = rig("SwimController", { tilt = 40, floats = true, floor = false, manager = { BaseTurnSpeed = 8 }, controller = { RollMaxTorque = 0 } })
        task.wait(0.2)
        local up = r.root.CFrame.UpVector
        print(near(up.X, 0.1), near(up.Y, 0.1))
        task.wait(0.8)
        print(near3(r.root.CFrame.UpVector, 0.1))
    "##;
    assert_eq!(rigged(source, 1.5), ["-0.30000000000000004 0.4", "0 0 -1"]);
}

#[test]
fn a_climb_controller_moves_along_what_its_sensor_finds() {
    let source = r##"
        local function climber(options)
            options.floor = false
            local r = rig("ClimbController", options)
            if options.wall ~= false then
                r.wall = make(options.wall or "TrussPart", workspace, { Anchored = true, Size = V(2, 64, 2), Position = r.at - V(0, 0, 2.5) })
            end
            if not options.blind then
                r.manager.ClimbSensor = make("ControllerPartSensor", r.root, { SensorMode = Enum.SensorMode.Ladder, SearchDistance = 2 })
            end
            return r
        end
        local rows = {
            { "toward", climber({ manager = { MovingDirection = V(0, 0, -1) } }) },
            { "still", climber({}) },
            { "aslant", climber({ manager = { MovingDirection = V(0, 1, -1) } }) },
            { "half", climber({ manager = { MovingDirection = V(0, 0, -1) }, controller = { MoveSpeedFactor = 0.5 } }) },
            { "weak", climber({ controller = { MoveMaxForce = 0 } }) },
            { "blind", climber({ blind = true }) },
            { "nothing", climber({ wall = false }) },
            { "plain", climber({ wall = "Part" }) },
            { "up", climber({ manager = { MovingDirection = V(0, 1, 0) } }) },
            { "down", climber({ manager = { MovingDirection = V(0, -1, 0) } }) },
            { "along", climber({ manager = { MovingDirection = V(1, 0, 0) } }) },
        }
        rows[2][2].root.CFrame *= CFrame.Angles(0, math.rad(30), 0)
        task.wait(0.5)
        for _, row in rows do
            local r = row[2]
            local rise = r.root.AssemblyLinearVelocity.Y
            print(row[1], rise < -50 and "falls" or near(rise, 0.5), r.controller.Active, heading(r))
        end
        local sensor = rows[2][2].manager.ClimbSensor
        print(sensor.SensedPart == rows[2][2].wall, near3(sensor.HitNormal, 0.1), sensor.SensedMaterial.Name)
        local left = rows[#rows][2].manager.ClimbSensor
        print(left.SensedPart, near3(left.HitNormal, 0.1))
    "##;
    assert_eq!(
        rigged(source, 1.0),
        [
            "toward 10 true 0",
            "still 0 true 30",
            "aslant 10 true 0",
            "half 5 true 0",
            "weak falls true 0",
            "blind falls false 0",
            "nothing falls false 0",
            "plain falls false 0",
            "up 0 true 0",
            "down 0 true 0",
            "along falls false 0",
            "true 0.5 0 0.9 Plastic",
            "nil 0 0 1",
        ]
    );
}

#[test]
fn a_part_sensor_reads_what_is_under_or_ahead_of_its_part() {
    let source = r##"
        local floor = make("Part", workspace, { Anchored = true, Size = V(20, 2, 20), Position = V(0, 95, 0), Material = Enum.Material.Wood })
        local root = make("Part", workspace, { Anchored = true, Size = V(2, 2, 1), Position = V(0, 100, 0) })
        local sensor = make("ControllerPartSensor", root, { SearchDistance = 8 })
        local fired = 0
        sensor.OnSensorOutputChanged:Connect(function()
            fired += 1
        end)
        local function show(label)
            print(label, sensor.SensedPart, sensor.SensedMaterial.Name, near3(sensor.HitNormal, 0.1), near3(sensor.HitFrame.Position, 0.5))
        end
        show("floor")
        task.wait()
        floor.Position -= V(0, 2, 0)
        show("moved")
        task.wait()
        print("fired", fired)
        sensor.SearchDistance = 2
        show("short")
        sensor.SearchDistance = 8
        floor.CanCollide = false
        show("ghost")
        floor.CanCollide = true
        sensor:Sense()
        show("back")
        sensor.UpdateType = Enum.SensorUpdateType.Manual
        floor.Position += V(0, 2, 0)
        show("manual")
        task.wait()
        fired = 0
        sensor.HitNormal = V(1, 0, 0)
        sensor.SensedPart = nil
        sensor.SensedPart = nil
        show("written")
        task.wait()
        print("fired", fired)
        sensor.Parent = workspace
        sensor.UpdateType = Enum.SensorUpdateType.OnRead
        show("no part")
    "##;
    assert_eq!(
        rigged(source, 1.0),
        [
            "floor Part Wood 0 1 0 0 96 0",
            "moved Part Wood 0 1 0 0 96 0",
            "fired 1",
            "short nil Air 0 1 0 0 0 0",
            "ghost nil Air 0 1 0 0 0 0",
            "back Part Wood 0 1 0 0 94 0",
            "manual Part Wood 0 1 0 0 94 0",
            "written nil Wood 1 0 0 0 94 0",
            "fired 2",
            "no part nil Air 0 1 0 0 0 0",
        ]
    );
}

#[test]
fn a_manager_keeps_the_sensor_it_uses_up_to_date() {
    let source = r##"
        local r = rig("GroundController")
        local fired = 0
        r.sensor.OnSensorOutputChanged:Connect(function()
            fired += 1
        end)
        task.wait(0.2)
        print(fired > 0)
    "##;
    assert_eq!(rigged(source, 0.5), ["true"]);
}

#[test]
fn a_floor_sensor_senses_through_a_no_collision_constraint() {
    let source = r##"
        local floor = make("Part", workspace, { Anchored = true, Size = V(20, 2, 20), Position = V(0, 95, 0) })
        local root = make("Part", workspace, { Anchored = true, Size = V(2, 2, 1), Position = V(0, 100, 0) })
        make("NoCollisionConstraint", root, { Part0 = root, Part1 = floor })
        task.wait()
        local sensor = make("ControllerPartSensor", root, { SearchDistance = 8 })
        print(sensor.SensedPart, near3(sensor.HitNormal, 0.1))
    "##;
    assert_eq!(rigged(source, 0.5), ["Part 0 1 0"]);
}

#[test]
fn a_swim_controller_turns_its_up_vector_to_the_facing_direction() {
    let source = r##"
        local function swim(options)
            options.floats, options.floor = true, false
            return rig("SwimController", options)
        end
        local ahead = swim({ manager = { FacingDirection = V(0, 0, 1) } })
        local back = swim({ manager = { FacingDirection = V(-1, 0, 0) } })
        local rolled = swim({ tilt = 40 })
        local fast = swim({ manager = right })
        task.wait(0.05)
        print(speed(fast))
        task.wait(0.05)
        print(lean(rolled))
        task.wait(2)
        print(near3(ahead.root.CFrame.LookVector, 0.1), near3(back.root.CFrame.LookVector, 0.1), near3(back.root.CFrame.UpVector, 0.1))
    "##;
    assert_eq!(rigged(source, 2.5), ["10", "30", "0 1 0 0 0 -1 -1 0 0"]);
}

#[test]
fn a_controller_follows_a_manual_sensor() {
    let source = r##"
        local r = rig("GroundController", { floor = false })
        local far = make("Part", workspace, { Anchored = true, Position = r.at + V(0, 0, 40) })
        r.sensor.UpdateType = Enum.SensorUpdateType.Manual
        r.sensor.SensedPart = far
        r.sensor.HitFrame = CFrame.new(r.at - V(0, 4, 0))
        r.sensor.HitNormal = V(0, 1, 0)
        task.wait(0.5)
        print(height(r), r.controller.Active)
        r.sensor.SensedPart = nil
        task.wait(0.5)
        print(r.root.AssemblyLinearVelocity.Y < -50, r.controller.Active)
    "##;
    assert_eq!(rigged(source, 1.5), ["0 true", "true false"]);
}

#[test]
fn a_ground_controller_with_no_sensor_feels_the_floor_itself() {
    let source = r##"
        local r = rig("GroundController")
        r.manager.GroundSensor = nil
        local start = r.root.Position.Y
        task.wait(1)
        print(r.controller.Active, near(r.root.Position.Y - start, 0.1))
        r.floor.Position -= V(0, 200, 0)
        task.wait(0.5)
        print(r.controller.Active, r.root.AssemblyLinearVelocity.Y < -10)
    "##;
    assert_eq!(rigged(source, 2.5), ["true 0", "false true"]);
}

#[test]
fn a_manager_runs_one_controller_at_a_time() {
    let source = r##"
        local r = rig("GroundController")
        local air = make("AirController", r.manager)
        local changes = {}
        r.controller:GetPropertyChangedSignal("Active"):Connect(function()
            table.insert(changes, tostring(r.controller.Active))
        end)
        task.wait(0.2)
        print(r.controller.Active, air.Active)
        r.manager.ActiveController = air
        task.wait(0.1)
        print(r.controller.Active, air.Active, r.root.AssemblyLinearVelocity.Y < -10)
        r.manager.ActiveController = r.controller
        r.floor.Position -= V(0, 200, 0)
        task.wait(0.1)
        print(r.controller.Active, r.manager.ActiveController == r.controller)
        r.manager.ActiveController = nil
        task.wait(0.1)
        print(r.controller.Active, air.Active)
        print(table.concat(changes, " "))
        for _, change in {
            function(o) o.root.Anchored = true end,
            function(o) o.controller.Parent = o.model end,
            function(o) o.manager.RootPart = nil end,
            function(o) o.manager.Parent = game:GetService("ReplicatedStorage") end,
        } do
            local other = rig("GroundController")
            task.wait(0.1)
            local before = other.controller.Active
            change(other)
            task.wait(0.1)
            print(before, other.controller.Active)
        end
    "##;
    assert_eq!(
        rigged(source, 3.0),
        [
            "true false",
            "true true true",
            "false true",
            "false true",
            "true false",
            "true false",
            "true true",
            "true false",
            "true false",
        ]
    );
}

#[test]
fn a_manager_keeps_unit_directions() {
    let source = r##"
        local m = Instance.new("ControllerManager")
        m.FacingDirection = V(3, 0, 4)
        m.UpDirection = V(0, 0, 5)
        print(near3(m.FacingDirection, 0.1), near3(m.UpDirection, 0.1))
        for _, bad in { Vector3.zero, V(0 / 0, 0, 0), V(math.huge, 0, 0) } do
            m.UpDirection = bad
        end
        print(near3(m.UpDirection, 0.1))
        m.MovingDirection = V(3, 0, 0)
        print(m.MovingDirection)
        local s = Instance.new("ControllerPartSensor")
        print(s.LadderSearchHeight, s.LadderSearchOffset)
        s.LadderSearchHeight, s.LadderSearchOffset = -1, -2
        print(s.LadderSearchHeight, s.LadderSearchOffset)
    "##;
    assert_eq!(
        rigged(source, 0.1),
        [
            "0.6000000000000001 0 0.8 0 0 1",
            "0 0 1",
            "1, 0, 0",
            "6 5",
            "0 0"
        ]
    );
}

#[test]
fn a_controller_follows_its_up_direction() {
    let source = r##"
        local r = rig("AirController", { floats = true, floor = false, manager = { UpDirection = V(1, 0, 0), MovingDirection = V(1, 1, 0) } })
        task.wait(1)
        print(near3(r.root.CFrame.UpVector, 0.1), near3(r.root.AssemblyLinearVelocity, 1))
    "##;
    assert_eq!(rigged(source, 1.5), ["1 0 0 0 7 0"]);
}

#[test]
fn a_ground_controller_rides_a_moving_floor_and_presses_on_a_loose_one() {
    let source = r##"
        local belt = rig("GroundController", { floor = { AssemblyLinearVelocity = V(5, 0, 0) } })
        local loose = rig("GroundController", { floor = { Anchored = false, Size = V(20, 2, 20) } })
        make("VectorForce", loose.floor, {
            Attachment0 = make("Attachment", loose.floor),
            RelativeTo = Enum.ActuatorRelativeTo.World,
            ApplyAtCenterOfMass = true,
            Force = V(0, loose.floor:GetMass() * workspace.Gravity, 0),
        })
        task.wait(0.5)
        print(speed(belt), belt.controller.Active, loose.floor.AssemblyLinearVelocity.Y < -0.5)
    "##;
    assert_eq!(rigged(source, 1.0), ["5 true true"]);
}

#[test]
fn a_humanoid_and_a_manager_never_both_drive_a_root() {
    let source = r##"
        local function both(evaluates, active)
            local r = rig("GroundController", { manager = right })
            r.root.Name = "HumanoidRootPart"
            local humanoid = make("Humanoid", nil, { RigType = Enum.HumanoidRigType.R15, HipHeight = 1 })
            humanoid.EvaluateStateMachine = evaluates
            if not active then
                r.manager.ActiveController = nil
            end
            humanoid.Parent = r.model
            r.humanoid = humanoid
            r.states = {}
            humanoid.StateChanged:Connect(function(_, new)
                table.insert(r.states, new.Name)
            end)
            return r
        end
        local rows = { both(true, true), both(false, true), both(true, false), both(false, false) }
        task.wait(0.6)
        rows[4].humanoid:ChangeState(Enum.HumanoidStateType.Climbing)
        rows[4].humanoid.Jump = true
        task.wait(0.1)
        for _, r in rows do
            local y = r.root.Position.Y - r.at.Y
            print(speed(r), y < -2.5 and "down" or near(y, 0.5), r.humanoid.FloorMaterial.Name, r.controller.Active)
        end
        print(table.concat(rows[4].states, " "), rows[4].humanoid:GetState().Name)
    "##;
    assert_eq!(
        rigged(source, 1.0),
        [
            "10 0 Air true",
            "10 0 Air true",
            "0 -2 Plastic false",
            "0 down Air false",
            "Climbing Climbing",
        ]
    );
}

#[test]
fn a_scene_with_a_controller_runs_the_same_every_time() {
    let source = r##"
        local r = rig("GroundController", { above = 2, tilt = 30, manager = { MovingDirection = V(0.6, 0, 0.8), FacingDirection = V(1, 0, 1) }, controller = { AccelerationTime = 0.3 } })
        for _ = 1, 40 do
            task.wait()
        end
        print(r.root.CFrame, r.root.AssemblyLinearVelocity, r.root.AssemblyAngularVelocity)
    "##;
    let first = rigged(source, 1.0);
    assert_eq!(first.len(), 1);
    assert_eq!(first, rigged(source, 1.0));
}

const SHARED_RIG: &str = r#"
    local floor = Instance.new("Part")
    floor.Anchored = true
    floor.Size = Vector3.new(400, 1, 400)
    floor.Position = Vector3.new(0, -0.5, 0)
    floor.Parent = workspace
    local rig = Instance.new("Model")
    rig.Name = "Rig"
    local root = Instance.new("Part")
    root.Name = "Root"
    root.Size = Vector3.new(2, 2, 1)
    root.Position = Vector3.new(20, 4, 20)
    root.Parent = rig
    local sensor = Instance.new("ControllerPartSensor")
    sensor.SearchDistance = 6
    sensor.Parent = root
    local manager = Instance.new("ControllerManager")
    manager.RootPart = root
    manager.BaseMoveSpeed = 10
    manager.MovingDirection = Vector3.new(1, 0, 0)
    manager.FacingDirection = Vector3.new(1, 0, 0)
    manager.GroundSensor = sensor
    local ground = Instance.new("GroundController")
    ground.GroundOffset = 3
    ground.Parent = manager
    manager.ActiveController = ground
    manager.Parent = rig
    rig.Parent = workspace
"#;

fn shared_root(dm: &DataModel) -> glam::Vec3 {
    let id = {
        let w = dm.runtime.world();
        let ws = w.dom.find_service("Workspace").unwrap();
        let rig = w.dom.find_first_child(ws, "Rig", false).unwrap();
        w.dom.find_first_child(rig, "Root", false).unwrap()
    };
    position(dm, id)
}

fn walk_shared(s: &mut Session, seconds: f64) -> (glam::Vec3, f32) {
    let start = shared_root(s.server());
    let (mut last, mut biggest) = (start, 0.0f32);
    for _ in 0..(seconds * 60.0) as usize {
        s.run_for(1.0 / 60.0);
        let now = shared_root(s.server());
        assert!((now.y - 4.0).abs() < 0.3, "it leaves its height: {now}");
        biggest = biggest.max(now.distance(last));
        last = now;
    }
    ((last - start) / seconds as f32, biggest)
}

#[test]
fn whoever_owns_a_rig_runs_its_controller() {
    const ACTIVE: &str = "print(workspace.Rig.ControllerManager.GroundController.Active)";
    let mut s = session_with(SHARED_RIG, &["A"], 1.0, &Options::default());
    let (pace, _) = walk_shared(&mut s, 1.0);
    assert!(pace.distance(glam::Vec3::X * 10.0) < 0.5, "server: {pace}");

    s.server()
        .run_extra_script("workspace.Rig.Root:SetNetworkOwner(game.Players.A)")
        .unwrap();
    let (_, biggest) = walk_shared(&mut s, 0.5);
    assert!(biggest < 1.5, "it jumps {biggest} when it is taken");
    let (pace, _) = walk_shared(&mut s, 1.0);
    assert!(pace.distance(glam::Vec3::X * 10.0) < 0.5, "taken: {pace}");

    s.client(0)
        .unwrap()
        .run_extra_script("workspace.Rig.ControllerManager.MovingDirection = Vector3.new(0, 0, 1)")
        .unwrap();
    s.run_for(0.3);
    let (pace, _) = walk_shared(&mut s, 1.0);
    assert!(pace.distance(glam::Vec3::Z * 10.0) < 1.0, "client: {pace}");
    s.server().run_extra_script(ACTIVE).unwrap();
    s.client(0).unwrap().run_extra_script(ACTIVE).unwrap();
    assert_eq!(lines(s.server()), ["true"]);
    assert_eq!(lines(s.client(0).unwrap()), ["true"]);

    s.server()
        .run_extra_script("workspace.Rig.Root:SetNetworkOwner(nil)")
        .unwrap();
    let (_, biggest) = walk_shared(&mut s, 0.5);
    assert!(biggest < 1.0, "it jumps {biggest} when it is given back");
    let (pace, _) = walk_shared(&mut s, 1.0);
    assert!(pace.distance(glam::Vec3::X * 10.0) < 1.0, "back: {pace}");
    let seen = shared_root(s.client(0).unwrap());
    let real = shared_root(s.server());
    assert!(
        seen.distance(real) < 3.0,
        "the client sees {seen}, not {real}"
    );
}

#[test]
fn a_swim_controller_levels_its_roll_while_it_pitches() {
    let source = r##"
        local both = rig("SwimController", { floats = true, floor = false, tilt = 40 })
        local pitching = rig("SwimController", { floats = true, floor = false, tilt = 40, manager = { BaseTurnSpeed = 8 }, controller = { RollMaxTorque = 0 } })
        local last = 0
        for _, at in { 0.1, 0.25, 0.5, 1 } do
            task.wait(at - last)
            last = at
            print(lean(both), at >= 0.5 and lean(pitching) or "-")
        end
    "##;
    assert_eq!(rigged(source, 1.5), ["30 -", "30 -", "55 90", "90 90"]);
}

#[test]
fn a_floor_sensor_casts_a_shallow_pyramid_under_its_root() {
    let source = r##"
        local function show(size, floor)
            slot += 1
            local at = V(slot * 100, 500, 0)
            local made = floor(at)
            local root = make("Part", workspace, { Anchored = true, CanCollide = false, Size = size, Position = at })
            local sensor = make("ControllerPartSensor", root, { SearchDistance = 8 })
            local hit = sensor.SensedPart == made and sensor.HitFrame.Position - at
            local normal = sensor.HitNormal
            print(hit and string.format("%.2f %.2f", hit.X, hit.Y) or "none",
                hit and string.format("%.2f", normal.X) or "")
        end
        local function pin(x, z)
            return function(at)
                return make("Part", workspace, { Anchored = true, Size = V(0.05, 2, 0.05), Position = at + V(x, -5, z) })
            end
        end
        local function slope(angle)
            return function(at)
                return make("Part", workspace, {
                    Anchored = true,
                    Size = V(40, 2, 40),
                    CFrame = CFrame.new(at - V(0, 5, 0)) * CFrame.Angles(0, 0, math.rad(angle)),
                })
            end
        end
        show(V(2, 2, 1), pin(0.425, 0))
        show(V(2, 2, 1), pin(0, 0.75))
        show(V(6, 2, 2), pin(2, 0))
        show(V(2, 2, 1), slope(10))
        show(V(2, 2, 1), slope(14))
    "##;
    assert_eq!(
        rigged(source, 0.5),
        [
            "0.40 -4.00 -0.21",
            "none ",
            "1.98 -4.00 -0.07",
            "0.00 -3.98 -0.17",
            "0.95 -3.73 -0.24",
        ]
    );
}

#[test]
fn a_floor_sensors_sole_is_rounded() {
    let source = r##"
        local function show(size, floor)
            slot += 1
            local at = V(slot * 100, 500, 0)
            local made = floor(at)
            local root = make("Part", workspace, { Anchored = true, CanCollide = false, Size = size, Position = at })
            local sensor = make("ControllerPartSensor", root, { SearchDistance = 8 })
            local hit = sensor.SensedPart == made and sensor.HitFrame.Position - at
            print(hit and string.format("%.3f %.3f", hit.X, hit.Y) or "none")
        end
        local function slope(angle)
            return function(at)
                return make("Part", workspace, {
                    Anchored = true,
                    Size = V(20, 2, 20),
                    CFrame = CFrame.new(at - V(0, 5, 0)) * CFrame.Angles(0, 0, math.rad(angle)),
                })
            end
        end
        show(V(2, 2, 1), slope(10))
        show(V(2, 2, 1), slope(20))
        show(V(2, 2, 1), slope(30))
    "##;
    assert_eq!(
        rigged(source, 0.5),
        ["0.002 -3.984", "0.953 -3.589", "0.955 -3.294"]
    );
}

#[test]
fn a_ground_controller_lifts_its_root_at_ten_studs_a_second_to_the_offset() {
    let source = r##"
        local rows = {}
        for _, above in { -2, -0.02, -0.05 } do
            table.insert(rows, rig("GroundController", { above = above, manager = { BaseMoveSpeed = 40 } }))
        end
        task.wait(0.1)
        local first = rows[1].root
        print(near(first.Position.Y - rows[1].at.Y, 0.1), near(first.AssemblyLinearVelocity.Y, 0.1))
        task.wait(1)
        for _, r in rows do
            print(near(r.root.Position.Y - r.at.Y, 0.01))
        end
    "##;
    assert_eq!(rigged(source, 1.5), ["-1 0", "-0.03", "-0.02", "-0.03"]);
}

#[test]
fn a_ground_controllers_grip_is_the_mixed_friction_squared() {
    let source = r##"
        local rows = {}
        for _, mix in { 0.3, 0.5 } do
            table.insert(rows, rig("GroundController", {
                manager = { MovingDirection = V(1, 0, 0), BaseMoveSpeed = 100 },
                floor = { CustomPhysicalProperties = PhysicalProperties.new(1, mix, 0, 1, 0) },
                controller = { AccelerationTime = 0, Friction = mix, FrictionWeight = 1 },
            }))
        end
        task.wait(0.5)
        for _, r in rows do
            print(near(r.root.AssemblyLinearVelocity.X, 1))
        end
    "##;
    assert_eq!(rigged(source, 1.0), ["9", "25"]);
}

#[test]
fn a_ground_controller_stands_up_as_a_spring_its_torque_cannot_always_stop() {
    let source = r##"
        local free = rig("GroundController", { tilt = 40 })
        local weak = rig("GroundController", { tilt = 40, controller = { BalanceMaxTorque = 100 } })
        local function angle(r)
            return math.deg(math.acos(math.clamp(r.root.CFrame.UpVector.Y, -1, 1)))
        end
        task.wait(0.05)
        print(math.abs(angle(free) - 12) < 3)
        local passed, back = false, 0
        for _ = 1, 40 do
            task.wait()
            passed = passed or angle(weak) < 3
            back = passed and math.max(back, angle(weak)) or back
        end
        print(passed, back > 5)
    "##;
    assert_eq!(rigged(source, 1.5), ["true", "true true"]);
}

#[test]
fn a_standing_root_leaves_a_floor_it_barely_accelerates_asleep() {
    let source = r##"
        local function floating(size)
            local r = rig("GroundController", { floor = { Anchored = false, Size = size } })
            make("VectorForce", r.floor, {
                Attachment0 = make("Attachment", r.floor),
                RelativeTo = Enum.ActuatorRelativeTo.World,
                ApplyAtCenterOfMass = true,
                Force = V(0, r.floor:GetMass() * workspace.Gravity, 0),
            })
            return r
        end
        local heavy = floating(V(50, 2, 50))
        local light = floating(V(10, 2, 10))
        task.wait(1.5)
        print(heavy.floor.AssemblyLinearVelocity.Y == 0, light.floor.AssemblyLinearVelocity.Y < -1)
    "##;
    assert_eq!(rigged(source, 2.0), ["true true"]);
}
