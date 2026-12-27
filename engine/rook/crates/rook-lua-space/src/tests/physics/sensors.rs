use crate::runtime::scheduler::Clock;
use crate::space_area::SPACE;
use crate::tests::*;
use rook_dom::Dom;
use rook_types::Value;

fn expect_with_fluid_forces(source: &str, lines: &[&str]) {
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    dom.set_property_by_name(ws, "FluidForces", Value::Enum(1))
        .unwrap();
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source("Workspace.Script", source, None).unwrap();
    let out = crate::tests::finish(&rt, 0);
    assert_eq!(out, lines, "\nsource:\n{source}");
}

/// SensorBase:Sense recomputes a FluidForceSensor's outputs immediately;
/// OnRead recomputes on output reads, Manual keeps the stored sample until
/// Sense, script writes are denied, and the output-changed event fires on
/// Rook's own changes.
#[test]
fn fluid_force_sensor_sense_and_update_types() {
    expect_with_fluid_forces(
        r#"
        local function r(v) local n = math.round(v * 1000) / 1000 if n == 0 then return 0 end return n end
        local p = Instance.new("Part")
        p.Anchored = true
        p.Size = Vector3.new(2, 2, 2)
        p.CFrame = CFrame.new(0, 0, 0)
        p.Parent = workspace
        local sensor = Instance.new("FluidForceSensor", p)
        sensor:Sense()
        print("defaults", sensor.UpdateType == Enum.SensorUpdateType.OnRead, sensor.Force, sensor.Torque, sensor.CenterOfPressure)
        p.AssemblyLinearVelocity = Vector3.new(10, 0, 0)
        local f = sensor.Force
        print("onread", f.X < 0, r(f.Y), r(f.Z), sensor.Torque.Magnitude < 1e-6)
        sensor.UpdateType = Enum.SensorUpdateType.Manual
        local reads = 0
        sensor.OnSensorOutputChanged:Connect(function() reads += 1 end)
        p.AssemblyLinearVelocity = Vector3.new(0, 10, 0)
        print("manual read", sensor.Force == f, reads)
        local function denied(name, value)
            local ok, err = pcall(function() sensor[name] = value end)
            return ok, string.find(err, "read only", 1, true) ~= nil
        end
        print("manual write", denied("Force", Vector3.new(4, 5, 6)), sensor.Force == f, reads)
        print("write torque", denied("Torque", Vector3.new(1, 1, 1)))
        print("write center", denied("CenterOfPressure", Vector3.new(2, 2, 2)))
        sensor:Sense()
        local f2 = sensor.Force
        print("sense", f2.X == 0, f2.Y < 0, r(f2.Z), reads)
        p.AssemblyLinearVelocity = Vector3.new(20, 0, 0)
        sensor:Sense()
        print("sense2", sensor.Force.X < 0, reads)
        local q = Instance.new("Part")
        local ok, err = pcall(function() return q:Sense() end)
        print("denied", ok, string.find(err, "not a valid member", 1, true) ~= nil)
        "#,
        &[
            "defaults true 0, 0, 0 0, 0, 0 0, 0, 0",
            "onread true 0 0 true",
            "manual read true 0",
            "manual write false true 0",
            "write torque false true",
            "write center false true",
            "sense true true 0 1",
            "sense2 true 2",
            "denied false true",
        ],
    );
}

/// FluidForceSensor:EvaluateAsync returns Force, Torque and
/// CenterOfPressure for the parent part at the supplied motion and pose;
/// repeated calls agree, scaling follows speed squared and altitude density,
/// and wrong argument types fail.
#[test]
fn fluid_force_sensor_evaluate_async() {
    expect(
        r#"
        local function r(v) local n = math.round(v * 1000) / 1000 if n == 0 then return 0 end return n end
        local p = Instance.new("Part")
        p.Anchored = true
        p.Size = Vector3.new(2, 2, 2)
        p.CFrame = CFrame.new(0, 0, 0)
        p.Parent = workspace
        local sensor = Instance.new("FluidForceSensor", p)
        local f, t, c = sensor:EvaluateAsync(Vector3.new(10, 0, 0), Vector3.zero, CFrame.new(0, 0, 0))
        print("types", typeof(f), typeof(t), typeof(c))
        print("drag", f.X < 0, r(f.Y), r(f.Z), r(t.Magnitude), r(c.Magnitude))
        local f2 = sensor:EvaluateAsync(Vector3.new(5, 0, 0), Vector3.zero, CFrame.new(0, 0, 0))
        print("scale", math.abs(f.X / f2.X - 4) < 0.001)
        local f3, t3 = sensor:EvaluateAsync(Vector3.zero, Vector3.new(0, 5, 0), CFrame.new(0, 0, 0))
        print("spin", t3.Y < 0)
        local f4 = sensor:EvaluateAsync(Vector3.new(10, 0, 0), Vector3.zero, CFrame.new(0, 100000, 0))
        print("altitude", math.abs(f4.X / f.X - 0.05) < 0.001)
        local f5, t5, c5 = sensor:EvaluateAsync(Vector3.new(10, 0, 0), Vector3.zero, CFrame.new(0, 0, 0))
        print("repeat", f5 == f, t5 == t, c5 == c)
        local orphan = Instance.new("FluidForceSensor")
        local of, ot, oc = orphan:EvaluateAsync(Vector3.new(10, 0, 0), Vector3.zero, CFrame.new(0, 0, 0))
        print("orphan", of == Vector3.zero, ot == Vector3.zero, oc == Vector3.zero)
        print("bad1", pcall(function() sensor:EvaluateAsync("x", Vector3.zero, CFrame.new(0, 0, 0)) end))
        print("bad2", pcall(function() sensor:EvaluateAsync(Vector3.zero, 5, CFrame.new(0, 0, 0)) end))
        print("bad3", pcall(function() sensor:EvaluateAsync(Vector3.zero, Vector3.zero, Vector3.zero) end))
        "#,
        0,
        &[
            "types Vector3 Vector3 Vector3",
            "drag true 0 0 0 0",
            "scale true",
            "spin true",
            "altitude true",
            "repeat true true true",
            "orphan true true true",
            "bad1 false Unable to cast string to Vector3",
            "bad2 false Unable to cast double to Vector3",
            "bad3 false Unable to cast Vector3 to CoordinateFrame",
        ],
    );
}

#[test]
fn fluid_force_sensor_evaluate_async_argument_diagnostics() {
    expect(
        r#"
        local p = Instance.new("Part")
        p.Anchored = true
        p.Size = Vector3.new(2, 2, 2)
        p.Parent = workspace
        local sensor = Instance.new("FluidForceSensor", p)
        local c = CFrame.new(0, 0, 0)
        local function check(label, f)
            local ok, err = pcall(f)
            print(label, ok, err)
        end
        check("missing", function() sensor:EvaluateAsync() end)
        check("nil-linear", function() sensor:EvaluateAsync(nil, Vector3.zero, c) end)
        check("nil-angular", function() sensor:EvaluateAsync(Vector3.zero, nil, c) end)
        check("bad-linear", function() sensor:EvaluateAsync("x", Vector3.zero, c) end)
        check("bad-angular", function() sensor:EvaluateAsync(Vector3.zero, 5, c) end)
        check("bad-cframe", function() sensor:EvaluateAsync(Vector3.zero, Vector3.zero, Vector3.zero) end)
        check("nil-cframe", function() sensor:EvaluateAsync(Vector3.zero, Vector3.zero, nil) end)
        "#,
        0,
        &[
            "missing false Argument 1 missing or nil",
            "nil-linear false Argument 1 missing or nil",
            "nil-angular false Argument 2 missing or nil",
            "bad-linear false Unable to cast string to Vector3",
            "bad-angular false Unable to cast double to Vector3",
            "bad-cframe false Unable to cast Vector3 to CoordinateFrame",
            "nil-cframe false Argument 3 missing or nil",
        ],
    );
}

#[test]
fn manual_read_does_not_disable_later_on_read() {
    expect_with_fluid_forces(
        r#"
        local part = Instance.new("Part", workspace)
        part.Anchored = true
        part.Size = Vector3.new(2, 2, 2)
        local sensor = Instance.new("FluidForceSensor", part)
        sensor:Sense()
        sensor.UpdateType = Enum.SensorUpdateType.Manual
        part.AssemblyLinearVelocity = Vector3.new(10, 0, 0)
        sensor:Sense()
        local function force() return sensor.Force end
        local original = force()
        part.AssemblyLinearVelocity = Vector3.new(0, 10, 0)
        print(original.X < 0, force() == original)
        sensor.UpdateType = Enum.SensorUpdateType.OnRead
        local updated = force()
        print(updated.X == 0, updated.Y < 0)
        "#,
        &["true true", "true true"],
    );
}

#[test]
fn fluid_force_sensor_outputs_stay_zero_while_fluid_forces_are_disabled() {
    expect(
        r#"
        local p = Instance.new("Part")
        p.Anchored = true
        p.Size = Vector3.new(2, 2, 2)
        p.CFrame = CFrame.new(0, 2400, 0)
        p.Parent = workspace
        local sensor = Instance.new("FluidForceSensor", p)
        p.AssemblyLinearVelocity = Vector3.new(10, 10, 0)
        local f = sensor.Force
        print("onread", f == Vector3.zero, sensor.Torque == Vector3.zero, sensor.CenterOfPressure == Vector3.zero)
        sensor:Sense()
        print("sense", sensor.Force == Vector3.zero)
        local ef, et, ec = sensor:EvaluateAsync(Vector3.new(10, 0, 0), Vector3.zero, CFrame.new(0, 0, 0))
        print("evaluate", ef.X < 0, et.Magnitude < 1e-6, ec.Magnitude < 1e-6)
        "#,
        0,
        &[
            "onread true true true",
            "sense true",
            "evaluate true true true",
        ],
    );
}

#[test]
fn fluid_force_sensor_outputs_follow_part_enable_flag_when_workspace_enabled() {
    expect_with_fluid_forces(
        r#"
        local p = Instance.new("Part", workspace)
        p.Anchored = true
        p.Size = Vector3.new(2, 2, 2)
        local sensor = Instance.new("FluidForceSensor", p)
        sensor:Sense()
        p.AssemblyLinearVelocity = Vector3.new(10, 0, 0)
        print("enabled", sensor.Force.X < 0)
        p.EnableFluidForces = false
        p.AssemblyLinearVelocity = Vector3.new(0, 10, 0)
        sensor:Sense()
        print("disabled", sensor.Force == Vector3.zero)
        "#,
        &["enabled true", "disabled true"],
    );
}

#[test]
fn fluid_force_sensor_evaluate_async_scales_with_workspace_air_density() {
    expect(
        r#"
        local p = Instance.new("Part", workspace)
        p.Anchored = true
        p.Size = Vector3.new(2, 2, 2)
        local sensor = Instance.new("FluidForceSensor", p)
        local low = CFrame.new(0, 0, 0)
        local f = sensor:EvaluateAsync(Vector3.new(10, 0, 0), Vector3.zero, low)
        local base = workspace.AirDensity
        workspace.AirDensity = base * 2
        local doubled = sensor:EvaluateAsync(Vector3.new(10, 0, 0), Vector3.zero, low)
        workspace.AirDensity = 0
        local zero = sensor:EvaluateAsync(Vector3.new(10, 0, 0), Vector3.zero, low)
        print("density", base > 0 and f.X < 0 and math.abs(doubled.X / f.X - 2) < 0.001, zero == Vector3.zero)
        "#,
        0,
        &["density true true"],
    );
}

#[test]
fn a_fluid_sensor_moved_off_its_part_keeps_its_outputs() {
    expect_with_fluid_forces(
        r#"
        local p = Instance.new("Part")
        p.Anchored = true
        p.Parent = workspace
        local sensor = Instance.new("FluidForceSensor", p)
        sensor:Sense()
        p.AssemblyLinearVelocity = Vector3.new(10, 0, 0)
        local force = sensor.Force
        sensor.Parent = workspace
        print(force.X < 0, sensor.Force == force)
        sensor:Sense()
        print(sensor.Force == force)
        "#,
        &["true true", "true"],
    );
}

const SENSOR_REFRESH: &str = r#"
        local floor = Instance.new("Part", workspace)
        floor.Anchored = true
        floor.Size = Vector3.new(20, 2, 20)
        floor.CFrame = CFrame.new(0, -5, 0)
        local function scene()
            local root = Instance.new("Part", workspace)
            root.Anchored = true
            root.Size = Vector3.new(2, 2, 1)
            root.CFrame = CFrame.new(0, 0, 0)
            root.CanCollide = false
            local sensor = Instance.new("ControllerPartSensor")
            sensor.SensorMode = Enum.SensorMode.Floor
            sensor.SearchDistance = 8
            sensor.Parent = root
            return root, sensor
        end
        local _, unwatched = scene()
        local moved, watched = scene()
        watched.OnSensorOutputChanged:Connect(function() end)
        local function hits()
            return math.round(unwatched.HitFrame.Y), math.round(watched.HitFrame.Y)
        end
        print(hits())
        floor.CFrame = CFrame.new(0, -7, 0)
        print(hits())
        task.wait()
        print(hits())
        moved.CFrame += Vector3.new(0, 0.5, 0)
        task.wait()
        print(hits())
        "#;

#[test]
fn controller_sensor_reads_refresh_as_in_studio() {
    for (client, expected) in [
        (false, ["-4 -4", "-4 -4", "-6 -4", "-6 -6"]),
        (true, ["-4 -4", "-4 -4", "-6 -6", "-6 -6"]),
    ] {
        let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        rt.world_mut().is_client = client;
        rt.run_source("Workspace.Script", SENSOR_REFRESH, None)
            .unwrap();
        assert_eq!(crate::tests::finish(&rt, 3), expected, "client {client}");
    }
}

#[test]
fn a_written_sensor_output_reads_back_until_the_next_frame() {
    for client in [false, true] {
        let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        rt.world_mut().is_client = client;
        rt.run_source(
            "Workspace.Script",
            r#"
            local floor = Instance.new("Part", workspace)
            floor.Anchored = true
            floor.Size = Vector3.new(20, 2, 20)
            floor.CFrame = CFrame.new(0, -5, 0)
            local root = Instance.new("Part", workspace)
            root.Anchored = true
            root.CanCollide = false
            local sensor = Instance.new("ControllerPartSensor", root)
            sensor.SensorMode = Enum.SensorMode.Floor
            sensor.SearchDistance = 8
            local found = sensor.SensedPart
            task.wait()
            sensor.SensedPart = nil
            local written = sensor.SensedPart
            task.wait()
            print(found == floor, written, sensor.SensedPart == floor)
            "#,
            None,
        )
        .unwrap();
        assert_eq!(
            crate::tests::finish(&rt, 3),
            ["true nil true"],
            "client {client}"
        );
    }
}

#[test]
fn a_fluid_sensor_reads_zero_until_its_first_physics_step() {
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    dom.set_property_by_name(ws, "FluidForces", Value::Enum(1))
        .unwrap();
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local part = Instance.new("Part", workspace)
        part.Size = Vector3.new(2, 2, 2)
        local sensor = Instance.new("FluidForceSensor", part)
        part.AssemblyLinearVelocity = Vector3.new(10, 0, 0)
        print(sensor.Force.X)
        task.wait()
        print(sensor.Force.X < 0)
        "#,
        None,
    )
    .unwrap();
    let sensors = {
        let mut w = rt.world_mut();
        let w = &mut *w;
        w.physics.sync(&mut w.dom);
        w.physics.ready_managers(&mut w.dom).first
    };
    for sensor in sensors {
        rt.sense_first(sensor);
    }
    assert_eq!(crate::tests::finish(&rt, 1), ["0", "true"]);
}

#[test]
fn a_destroyed_sensor_leaves_no_sample() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local p = Instance.new("Part")
        p.Parent = workspace
        for _, destroyed in { "sensor", "part" } do
            local sensor = Instance.new("FluidForceSensor", p)
            sensor:Sense()
            if destroyed == "part" then p:Destroy() else sensor:Destroy() end
            local _ = sensor.Force
            sensor:Sense()
        end
        "#,
        None,
    )
    .unwrap();
    assert_eq!(crate::tests::finish(&rt, 0), Vec::<String>::new());
    assert!(rt.world_mut().area[SPACE].sensor_samples.is_empty());
}
