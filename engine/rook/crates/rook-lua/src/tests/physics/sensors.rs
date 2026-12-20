use crate::tests::*;

/// SensorBase:Sense recomputes a FluidForceSensor's outputs immediately;
/// OnRead recomputes on output reads, Manual keeps the stored sample until
/// Sense, script writes are denied, and the output-changed event fires on
/// Rook's own changes.
#[test]
fn fluid_force_sensor_sense_and_update_types() {
    expect(
        r#"
        local function r(v) local n = math.round(v * 1000) / 1000 if n == 0 then return 0 end return n end
        local p = Instance.new("Part")
        p.Anchored = true
        p.Size = Vector3.new(2, 2, 2)
        p.CFrame = CFrame.new(0, 0, 0)
        p.Parent = workspace
        local sensor = Instance.new("FluidForceSensor", p)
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
        0,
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
            "bad1 false invalid argument #1 to 'EvaluateAsync' (Vector3 expected, got string)",
            "bad2 false invalid argument #2 to 'EvaluateAsync' (Vector3 expected, got number)",
            "bad3 false invalid argument #3 to 'EvaluateAsync' (CFrame expected, got Vector3)",
        ],
    );
}

#[test]
fn manual_read_does_not_disable_later_on_read() {
    expect(
        r#"
        local part = Instance.new("Part", workspace)
        part.Anchored = true
        part.Size = Vector3.new(2, 2, 2)
        local sensor = Instance.new("FluidForceSensor", part)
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
        0,
        &["true true", "true true"],
    );
}
