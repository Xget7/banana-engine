use crate::tests::*;

/// The implementation before this slice reported each listed member as
/// "not implemented in Rook yet", and the two Parallel methods were not
/// members at all in the 0.744 reflection snapshot.
#[test]
fn run_service_fixed_members_exist() {
    expect(
        r#"
        local rs = game:GetService("RunService")
        local c1 = rs:BindToAnimation(function() end)
        local c2 = rs:BindToSimulation(function() end)
        print(typeof(c1), typeof(c2), c1.Connected, c2.Connected)
        local p = Instance.new("Part")
        print(rs:GetPredictionStatus(workspace), typeof(rs:GetPredictionStatus(workspace)))
        print(rs:IsResimulating(), typeof(rs:IsResimulating()))
        print(rs:SetPredictionMode(p, Enum.PredictionMode.On))
        c1:Disconnect()
        c2:Disconnect()
        print(c1.Connected, c2.Connected)
        "#,
        0,
        &[
            "RBXScriptConnection RBXScriptConnection true true",
            "Enum.PredictionStatus.Authoritative EnumItem",
            "false boolean",
            "",
            "false false",
        ],
    );
}

/// Fixed frequencies divide the 60 Hz step: Hz60 every frame, Hz30 every
/// second frame, Hz15 every fourth, each receiving its interval's delta
/// time. Animation bindings run before simulation bindings, and lower
/// priorities first.
#[test]
fn fixed_bindings_step_by_frequency_priority_and_disconnect() {
    expect(
        r#"
        local rs = game:GetService("RunService")
        rs:BindToAnimation(function(dt)
            print("anim", string.format("%.4f", dt))
        end)
        rs:BindToSimulation(function(dt)
            print("sim-slow", string.format("%.4f", dt))
        end, Enum.StepFrequency.Hz30, 3000)
        rs:BindToSimulation(function(dt)
            print("sim-fast", string.format("%.4f", dt))
        end, Enum.StepFrequency.Hz60, 100)
        local count = 0
        local once
        once = rs:BindToSimulation(function(dt)
            count += 1
            print("once", count, string.format("%.4f", dt))
            if count == 1 then
                once:Disconnect()
            end
        end, nil, 3000)
        "#,
        4,
        &[
            "anim 0.0167",
            "sim-fast 0.0167",
            "once 1 0.0167",
            "anim 0.0167",
            "sim-fast 0.0167",
            "sim-slow 0.0333",
            "anim 0.0167",
            "sim-fast 0.0167",
            "anim 0.0167",
            "sim-fast 0.0167",
            "sim-slow 0.0333",
        ],
    );
}

/// A failing binding reports its error without stopping the others.
#[test]
fn a_failing_binding_does_not_stop_the_rest() {
    let out = run(
        r#"
        local rs = game:GetService("RunService")
        rs:BindToSimulation(function()
            error("boom")
        end)
        rs:BindToSimulation(function()
            print("still running")
        end)
        "#,
        1,
    );
    assert_eq!(out.len(), 2, "{out:?}");
    assert!(out[0].starts_with("ERR "), "{out:?}");
    assert!(out[0].contains("boom"), "{out:?}");
    assert_eq!(out[1], "still running");
}

/// Every argument failure is reported; Parallel bindings require the
/// calling script to be under an Actor, while serial ones do not.
#[test]
fn run_service_binding_argument_and_actor_errors() {
    expect(
        r#"
        local rs = game:GetService("RunService")
        local function try(label, f)
            local ok, err = pcall(f)
            print(label, ok, err)
        end
        try("missing fn", function() rs:BindToSimulation() end)
        try("bad fn", function() rs:BindToAnimation("x") end)
        try("bad frequency", function() rs:BindToSimulation(function() end, Enum.Material.Wood) end)
        try("bad priority", function() rs:BindToSimulation(function() end, nil, "high") end)
        try("parallel serial script", function() rs:BindToSimulationParallel(function() end) end)
        try("parallel missing fn", function() rs:BindToAnimationParallel() end)
        try("parallel animation", function() rs:BindToAnimationParallel(function() end) end)
        try("parallel simulation", function() rs:BindToSimulationParallel(function() end) end)
        "#,
        0,
        &[
            "missing fn false Argument 1 missing or nil",
            "bad fn false Unable to cast string to Function",
            "bad frequency false Unable to cast Material to StepFrequency",
            "bad priority false Unable to cast string to int",
            "parallel serial script false BindToSimulationParallel can only be called from a script that is a descendant of an Actor",
            "parallel missing fn false Argument 1 missing or nil",
            "parallel animation false BindToAnimationParallel can only be called from a script that is a descendant of an Actor",
            "parallel simulation false BindToSimulationParallel can only be called from a script that is a descendant of an Actor",
        ],
    );
}

/// A script parented under an Actor can register Parallel bindings; they
/// run in the fixed phases after the serial bindings of the same phase.
#[test]
fn parallel_bindings_run_from_an_actor_script() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let ws = rt.world_mut().dom.get_service("Workspace").unwrap();
    let actor = rt.world_mut().dom.create_by_name("Actor").unwrap();
    rt.world_mut().dom.set_parent(actor, Some(ws)).unwrap();
    let script = rt.world_mut().dom.create_by_name("Script").unwrap();
    rt.world_mut().dom.set_parent(script, Some(actor)).unwrap();
    let source = r#"
local rs = game:GetService("RunService")
rs:BindToSimulation(function(dt) print("serial", string.format("%.4f", dt)) end)
rs:BindToSimulationParallel(function(dt) print("parallel", string.format("%.4f", dt)) end)
rs:BindToAnimationParallel(function(dt) print("anim-parallel", string.format("%.4f", dt)) end)
"#;
    rt.world_mut()
        .dom
        .set_property_by_name(script, "Source", rook_types::Value::String(source.into()))
        .unwrap();
    assert!(rt.run_script(script));
    for _ in 0..2 {
        step(&rt);
    }
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        [
            "anim-parallel 0.0167",
            "serial 0.0167",
            "parallel 0.0167",
            "anim-parallel 0.0167",
            "serial 0.0167",
            "parallel 0.0167",
        ]
    );
}

/// Server prediction queries report the server as authoritative and
/// SetPredictionMode is a no-op there; bad arguments still error and
/// IsResimulating is false without a client rollback pass.
#[test]
fn prediction_members_on_the_server() {
    expect(
        r#"
        local rs = game:GetService("RunService")
        local part = Instance.new("Part")
        part.Parent = workspace
        local function try(label, f)
            local ok, err = pcall(f)
            print(label, ok, err)
        end
        print("status", rs:GetPredictionStatus(part), rs:IsResimulating())
        print("set", rs:SetPredictionMode(part, Enum.PredictionMode.On))
        print("status after server set", rs:GetPredictionStatus(part))
        try("get missing", function() rs:GetPredictionStatus() end)
        try("get nil", function() rs:GetPredictionStatus(nil) end)
        try("get type", function() rs:GetPredictionStatus("Part") end)
        local destroyed = Instance.new("Part")
        destroyed:Destroy()
        print("destroyed", rs:GetPredictionStatus(destroyed))
        try("set missing context", function() rs:SetPredictionMode() end)
        try("set bad context", function() rs:SetPredictionMode(5, Enum.PredictionMode.On) end)
        try("set missing mode", function() rs:SetPredictionMode(part) end)
        try("set bad mode", function() rs:SetPredictionMode(part, "Nope") end)
        try("set wrong enum", function() rs:SetPredictionMode(part, Enum.Material.Wood) end)
        "#,
        0,
        &[
            "status Enum.PredictionStatus.Authoritative false",
            "set",
            "status after server set Enum.PredictionStatus.Authoritative",
            "get missing false Argument 1 missing or nil",
            "get nil false Argument 1 missing or nil",
            "get type false Unable to cast value to Object",
            "destroyed Enum.PredictionStatus.None",
            "set missing context false Argument 1 missing or nil",
            "set bad context false Unable to cast value to Object",
            "set missing mode false Argument 2 missing or nil",
            "set bad mode false Unable to cast string to PredictionMode",
            "set wrong enum false Unable to cast Material to PredictionMode",
        ],
    );
}

/// On a client, SetPredictionMode records On as Predicted and Off or
/// Automatic as None, and the read-only Instance.PredictionMode reflects
/// the stored value.
#[test]
fn prediction_members_on_a_client() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.Script",
        r#"
        local rs = game:GetService("RunService")
        local part = Instance.new("Part")
        part.Parent = workspace
        print("default", rs:GetPredictionStatus(part))
        rs:SetPredictionMode(part, Enum.PredictionMode.On)
        print("on", rs:GetPredictionStatus(part))
        rs:SetPredictionMode(part, Enum.PredictionMode.Off)
        print("off", rs:GetPredictionStatus(part))
        rs:SetPredictionMode(part, Enum.PredictionMode.Automatic)
        print("auto", rs:GetPredictionStatus(part))
        "#,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        [
            "default Enum.PredictionStatus.None",
            "on Enum.PredictionStatus.Predicted",
            "off Enum.PredictionStatus.None",
            "auto Enum.PredictionStatus.None",
        ]
    );
}

#[test]
fn render_stepped_refuses_a_server_connection() {
    let source = r#"
        local rs = game:GetService("RunService")
        print(pcall(function() return rs.RenderStepped:Connect(function() end) end))
        print(typeof(rs.RenderStepped))
    "#;
    let on = |is_client: bool| {
        let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        rt.world_mut().is_client = is_client;
        rt.run_source("Workspace.Script", source, None).unwrap();
        finish(&rt, 0)
    };
    assert_eq!(
        on(false),
        [
            "false RenderStepped event can only be used from local scripts",
            "RBXScriptSignal",
        ]
    );
    let client = on(true);
    assert!(client[0].starts_with("true "), "{client:?}");
}
