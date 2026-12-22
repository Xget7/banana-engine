use crate::tests::*;

#[test]
fn tweens() {
    expect(
        r#"
        local TweenService = game:GetService("TweenService")
        print(TweenService:GetValue(0.5, Enum.EasingStyle.Linear, Enum.EasingDirection.In))
        print(TweenService:GetValue(0.5, Enum.EasingStyle.Quad, Enum.EasingDirection.In))
        print(TweenService:GetValue(0.5, Enum.EasingStyle.Quad, Enum.EasingDirection.Out))
        local p = Instance.new("Part")
        p.Transparency = 0
        local tw = TweenService:Create(p, TweenInfo.new(1, Enum.EasingStyle.Linear), { Transparency = 1, Position = Vector3.new(10, 0, 0) })
        print(tw.ClassName, tw.Instance == p, tw.PlaybackState)
        tw.Completed:Connect(function(state) print("completed", state, p.Transparency, p.Position) end)
        tw:Play()
        print(tw.PlaybackState)
        task.wait(0.5)
        print("half", math.round(p.Transparency * 10) / 10)
        print(pcall(function() TweenService:Create(p, TweenInfo.new(), { Anchored = 5 }) end))
        task.wait(1)
        local f = Instance.new("Frame")
        f.Parent = workspace
        print(f:TweenPosition(UDim2.new(1, 0, 0, 0), "Out", "Quad", 0.2, false, function(status) print("gui", status, f.Position) end))
        print(f:TweenPosition(UDim2.new(0, 5, 0, 0)))
        "#,
        120,
        &[
            "0.5",
            "0.25",
            "0.75",
            "Tween true Enum.PlaybackState.Begin",
            "Enum.PlaybackState.Playing",
            "half 0.5",
            "false TweenService:Create property named 'Anchored' cannot be tweened due to type mismatch (property is a 'bool', but given type is 'double')",
            "completed Enum.PlaybackState.Completed 1 10, 0, 0",
            "true",
            "false",
            "gui Enum.TweenStatus.Completed {1, 0}, {0, 0}",
        ],
    );
}

#[test]
fn gui_tweens_require_game_ancestor() {
    expect(
        r#"
        local roots = {false, Instance.new("Folder"), workspace, game:GetService("ReplicatedStorage")}
        local calls = {"TweenPosition", "TweenSize", "TweenSizeAndPosition"}
        local goal = UDim2.fromOffset(52, 27)
        local held = {}
        for index, root in ipairs(roots) do
            for _, name in ipairs(calls) do
                local f = Instance.new("Frame")
                f.Parent = root or nil
                table.insert(held, f)
                local ok, result = pcall(function()
                    if name == "TweenSizeAndPosition" then return f:TweenSizeAndPosition(goal, goal) end
                    return f[name](f, goal)
                end)
                print("parent", index, name, ok, tostring(result))
            end
        end
        for _, f in ipairs(held) do f:Destroy() end
        roots[2]:Destroy()
        print("done")
        "#,
        2,
        &[
            "parent 1 TweenPosition false Can only tween objects in the workspace",
            "parent 1 TweenSize false Can only tween objects in the workspace",
            "parent 1 TweenSizeAndPosition false Can only tween objects in the workspace",
            "parent 2 TweenPosition false Can only tween objects in the workspace",
            "parent 2 TweenSize false Can only tween objects in the workspace",
            "parent 2 TweenSizeAndPosition false Can only tween objects in the workspace",
            "parent 3 TweenPosition true true",
            "parent 3 TweenSize true true",
            "parent 3 TweenSizeAndPosition true true",
            "parent 4 TweenPosition true true",
            "parent 4 TweenSize true true",
            "parent 4 TweenSizeAndPosition true true",
            "done",
        ],
    );
}

#[test]
fn tween_service_allows_detached_objects() {
    expect(
        r#"
        local ts = game:GetService("TweenService")
        local folder = Instance.new("Folder")
        local f = Instance.new("Frame")
        f.Parent = folder
        local p = Instance.new("Part")
        local a = ts:Create(f, TweenInfo.new(0.1, Enum.EasingStyle.Linear), { Position = UDim2.fromOffset(10, 20) })
        local b = ts:Create(p, TweenInfo.new(0.1, Enum.EasingStyle.Linear), { Transparency = 1 })
        a:Play()
        b:Play()
        task.wait(0.2)
        print("gui", a.PlaybackState, f.Position)
        print("part", b.PlaybackState, p.Transparency)
        p:Destroy()
        f:Destroy()
        folder:Destroy()
        "#,
        20,
        &[
            "gui Enum.PlaybackState.Completed {0, 10}, {0, 20}",
            "part Enum.PlaybackState.Completed 1",
        ],
    );
}

#[test]
fn gui_tween_override_cancels_after_return_before_completed() {
    expect(
        r#"
        local gui = Instance.new("ScreenGui")
        gui.Parent = workspace
        local firstGoal = UDim2.fromOffset(30, 40)
        local secondGoal = UDim2.fromOffset(70, 80)
        local direction = Enum.EasingDirection.Out
        local style = Enum.EasingStyle.Linear
        for _, name in ipairs({"TweenPosition", "TweenSize", "TweenSizeAndPosition"}) do
            local f = Instance.new("Frame")
            f.Parent = gui
            local events = {}
            local function record(label)
                return function(state)
                    events[#events + 1] = label .. ":" .. state.Name
                end
            end
            local function start(goal, label)
                if name == "TweenPosition" then
                    return f:TweenPosition(goal, direction, style, 0.2, true, record(label))
                elseif name == "TweenSize" then
                    return f:TweenSize(goal, direction, style, 0.2, true, record(label))
                end
                return f:TweenSizeAndPosition(goal, goal, direction, style, 0.2, true, record(label))
            end
            local first = start(firstGoal, "old")
            task.wait()
            local second = start(secondGoal, "new")
            print(name, first, second, "immediate", #events .. ":" .. table.concat(events, ","))
            task.wait(0.4)
            print(name, "events", table.concat(events, ","))
        end
        gui:Destroy()
        "#,
        100,
        &[
            "TweenPosition true true immediate 0:",
            "TweenPosition events old:Canceled,new:Completed",
            "TweenSize true true immediate 0:",
            "TweenSize events old:Canceled,new:Completed",
            "TweenSizeAndPosition true true immediate 0:",
            "TweenSizeAndPosition events old:Canceled,new:Completed",
        ],
    );
}

#[test]
fn tweens_replay_after_finishing() {
    expect(
        r#"
        local TweenService = game:GetService("TweenService")
        local p = Instance.new("Part")
        p.Transparency = 0
        local tw = TweenService:Create(p, TweenInfo.new(0.2, Enum.EasingStyle.Linear), { Transparency = 1 })
        tw:Play()
        tw.Completed:Wait()
        p.Transparency = 0
        tw:Play()
        print(tw.PlaybackState)
        task.wait(0.1)
        print("replay", math.round(p.Transparency * 10) / 10)
        tw.Completed:Wait()
        print("done", p.Transparency)
        local n = 0
        tw.Completed:Connect(function()
            n += 1
            if n < 3 then p.Transparency = 0 tw:Play() end
        end)
        p.Transparency = 0
        tw:Play()
        task.wait(1)
        print("loops", n, tw.PlaybackState)
        local delayed = TweenService:Create(p, TweenInfo.new(0.1, Enum.EasingStyle.Linear, Enum.EasingDirection.In, 0, false, 0.1), { Transparency = 0 })
        delayed:Play()
        delayed:Pause()
        print(delayed.PlaybackState)
        delayed.Completed:Wait()
        print("delayed", p.Transparency)
        "#,
        180,
        &[
            "Enum.PlaybackState.Playing",
            "replay 0.4",
            "done 1",
            "loops 3 Enum.PlaybackState.Completed",
            "Enum.PlaybackState.Delayed",
            "delayed 0",
        ],
    );
}

#[test]
fn tweens_cancel_and_override() {
    expect(
        r#"
        local TweenService = game:GetService("TweenService")
        local p = Instance.new("Part")
        local a = TweenService:Create(p, TweenInfo.new(1), { Transparency = 1 })
        local b = TweenService:Create(p, TweenInfo.new(1), { Transparency = 0 })
        a.Completed:Connect(function(state) print("a", state) end)
        a:Play()
        b:Play()
        print(b.PlaybackState)
        b:Cancel()
        print(b.PlaybackState)
        "#,
        30,
        &[
            "Enum.PlaybackState.Playing",
            "Enum.PlaybackState.Cancelled",
            "a Enum.PlaybackState.Cancelled",
        ],
    );
}

#[test]
fn tween_cancel_states_match_studio() {
    expect(
        r##"
        local function log(...)
            local row = {}
            for i = 1, select("#", ...) do
                row[i] = tostring(select(i, ...))
            end
            print(table.concat(row, " "))
        end
        local rs = game:GetService("RunService")
        log("side", rs:IsServer(), rs:IsClient())
        local ts = game:GetService("TweenService")
        for _, mode in ipairs({
            "begin",
            "playing",
            "paused",
            "delayed",
            "override",
            "paused-override",
            "delayed-override",
            "completed",
        }) do
            local p = Instance.new("Part")
            local t = ts:Create(
                p,
                TweenInfo.new(
                    if mode == "completed" then 0.05 else 2,
                    Enum.EasingStyle.Linear,
                    Enum.EasingDirection.In,
                    0,
                    false,
                    if mode:find("delayed") then 2 else 0
                ),
                { Transparency = 1 }
            )
            local other = ts:Create(p, TweenInfo.new(1), { Transparency = 0.5 })
            local events = {}
            local c = t.Completed:Connect(function(state)
                table.insert(events, state.Name)
            end)
            if mode ~= "begin" then
                t:Play()
                task.wait(if mode == "completed" then 0.2 else 0.06)
            end
            if mode:find("paused") then
                t:Pause()
            end
            local before = t.PlaybackState.Name
            local value = p.Transparency
            if mode:find("override") then
                other:Play()
            else
                t:Cancel()
                t:Cancel()
            end
            local after = t.PlaybackState.Name
            local same = value == p.Transparency
            task.wait()
            task.wait()
            log(
                mode,
                before,
                after,
                t.PlaybackState.Name,
                same,
                value == p.Transparency,
                table.concat(events, ","),
                "end"
            )
            c:Disconnect()
            other:Cancel()
            t:Cancel()
            t:Destroy()
            other:Destroy()
            p:Destroy()
        end
        log("done")
        "##,
        80,
        &[
            "side true false",
            "begin Begin Begin Begin true true  end",
            "playing Playing Cancelled Cancelled true true Cancelled end",
            "paused Paused Cancelled Cancelled true true Cancelled end",
            "delayed Delayed Cancelled Cancelled true true Cancelled end",
            "override Playing Playing Cancelled true false Cancelled end",
            "paused-override Paused Paused Cancelled true false Cancelled end",
            "delayed-override Delayed Delayed Cancelled true false Cancelled end",
            "completed Completed Cancelled Cancelled true true Completed,Cancelled end",
            "done",
        ],
    );
}

/// Tweens playing together are stepped by one connection: each reaches its
/// goal, one that stops or starts while they're stepped leaves the others
/// alone, and one whose property refuses the value says so each step
/// without holding the rest up.
#[test]
fn tweens_play_together() {
    let out = run(
        r#"
        local TweenService = game:GetService("TweenService")
        local quick = TweenInfo.new(0.2, Enum.EasingStyle.Linear)
        local parts, tweens = {}, {}
        for i = 1, 5 do
            parts[i] = Instance.new("Part")
            parts[i].Transparency = 0
            -- The fourth takes twice as long, so it's half way when the others end.
            local info = if i == 4 then TweenInfo.new(0.4, Enum.EasingStyle.Linear) else quick
            tweens[i] = TweenService:Create(parts[i], info, { Transparency = 1 })
        end
        local late = Instance.new("Part")
        late.Reflectance = 0
        local last = TweenService:Create(late, quick, { Reflectance = 1 })
        -- The second, as it ends, stops the fourth and starts another.
        tweens[2].Completed:Connect(function()
            tweens[4]:Cancel()
            last:Play()
            print("started", last.PlaybackState, late.Reflectance)
        end)
        -- A property that can't be written: its tween fails every step.
        local stuck = TweenService:Create(Instance.new("WrapLayer"), TweenInfo.new(0.1), { ShrinkFactor = 5 })
        stuck:Play()
        for i = 1, 5 do tweens[i]:Play() end
        task.wait(0.3)
        for i = 1, 5 do
            print(i, tweens[i].PlaybackState, math.round(parts[i].Transparency * 10) / 10)
        end
        last.Completed:Wait()
        print("last", last.PlaybackState, late.Reflectance)
        "#,
        60,
    );
    let (failures, lines): (Vec<_>, Vec<_>) = out.iter().partition(|l| l.starts_with("ERR "));
    assert_eq!(
        lines.iter().map(|l| l.as_str()).collect::<Vec<_>>(),
        [
            "started Enum.PlaybackState.Playing 0",
            "1 Enum.PlaybackState.Completed 1",
            "2 Enum.PlaybackState.Completed 1",
            "3 Enum.PlaybackState.Completed 1",
            "4 Enum.PlaybackState.Cancelled 0.5",
            "5 Enum.PlaybackState.Completed 1",
            "last Enum.PlaybackState.Completed 1",
        ]
    );
    assert!(
        failures.len() > 1,
        "the stuck tween fails each step: {out:?}"
    );
}

/// However many tweens play, Heartbeat holds one connection for them all,
/// which stays once the last has stopped. A connection each ran a handler
/// thread a tween a step, which a place playing hundreds at once (a
/// texture scrolling on every water part) paid for on every step.
#[test]
fn playing_tweens_use_no_heartbeat_connection() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local TweenService = game:GetService("TweenService")
        for i = 1, 50 do
            TweenService:Create(Instance.new("Part"), TweenInfo.new(0.1), { Transparency = 1 }):Play()
        end
        "#,
        None,
    )
    .unwrap();
    let connections = || {
        let rs = rt.world().dom.find_service("RunService").unwrap();
        let heartbeat = crate::runtime::signal::SignalKey::event(rs, "Heartbeat");
        rt.world_mut().signals.take_handlers(&heartbeat).len()
    };
    assert_eq!(connections(), 0);
    assert!(!rt.world().scheduler.has_work());
    for _ in 0..12 {
        step(&rt);
    }
    assert_eq!(connections(), 0, "every tween finished");
}

/// Creator Hub: TweenService:GetValue and TweenInfo.new both raise an error
/// for EasingStyle.Bezier and EasingStyle.Spring.
#[test]
fn easing_rejects_bezier_and_spring() {
    expect(
        r#"
        local ts = game:GetService("TweenService")
        for _, style in { Enum.EasingStyle.Bezier, Enum.EasingStyle.Spring } do
            local ok = pcall(ts.GetValue, ts, 0.5, style, Enum.EasingDirection.In)
            print("GetValue", style.Name, ok)
            local made = pcall(TweenInfo.new, 1, style)
            print("TweenInfo.new", style.Name, made)
        end
        local linear = TweenInfo.new(1, Enum.EasingStyle.Linear)
        print("Linear", linear.EasingStyle, ts:GetValue(0.5, linear.EasingStyle, Enum.EasingDirection.In))
        "#,
        3,
        &[
            "GetValue Bezier false",
            "TweenInfo.new Bezier false",
            "GetValue Spring false",
            "TweenInfo.new Spring false",
            "Linear Enum.EasingStyle.Linear 0.5",
        ],
    );
}

#[test]
fn smooth_damp_types_timing_limits_and_errors() {
    expect(
        r#"
        local ts = game:GetService("TweenService")
        local function near(a,b) assert(math.abs(a-b)<1e-4, tostring(a).." vs "..tostring(b)) end
        local function step(x,y,v,dt)
            return ts:SmoothDamp(x,y,v,1,nil,dt)
        end
        local pos, vel = step(0, 10, 0, 0.5)
        near(pos,2.633517)
        near(vel,7.366483)
        local p2, v2 = step(pos, 10, vel, 0.5)
        near(p2,5.930120)
        near(v2,5.426506)
        local prior, priorVelocity = step(1,3,2,-0.1)
        assert(prior == 1 and priorVelocity == 2)
        local capped, rate = ts:SmoothDamp(0,20,0,0.25,3,0.1)
        near(capped,0.143945)
        near(rate,2.154863)
        local pose, angular = ts:SmoothDamp(CFrame.identity,
            CFrame.new(1,2,3)*CFrame.Angles(0,1,0),CFrame.identity,0.25,nil,0.1)
        near(pose.X,0.191926)
        near(pose.LookVector.X,-0.190932)
        near(pose.LookVector.Y,0.036141)
        local _, _, _, wx, wy, wz = angular:GetComponents()
        near(wx,0.089786)
        assert(string.format("%.6f",wy) == "2.873150")
        near(wz,0)
        local a,b = step(Vector2.zero,Vector2.new(10,-10),Vector2.zero,0.5)
        near(a.X,pos)
        near(a.Y,-pos)
        near(b.Y,-vel)
        local x,y = step(Vector3.zero,Vector3.new(10,0,-10),Vector3.zero,0.5)
        near(x.Z,-pos)
        near(y.X,vel)
        local target = CFrame.new(10,0,0)*CFrame.Angles(0,math.pi/2,0)
        local cf, cv = step(CFrame.identity,target,CFrame.identity,0.5)
        near(cf.X,pos)
        near(cv.X,vel)
        near(cf.LookVector.Magnitude,1)
        assert(cf.LookVector.X<0 and cf.LookVector.X > -1)
        local cf2 = step(cf,target,cv,0.5)
        assert(cf2.LookVector.X<cf.LookVector.X)
        local still, unchanged = step(10,15,2,0)
        near(still,10)
        near(unchanged,2)
        local zero, stopped = ts:SmoothDamp(0, 10, 0, 0, nil, 0.1)
        near(zero,10)
        near(stopped,0)
        local limited, speed = ts:SmoothDamp(Vector3.zero, Vector3.new(30,40,0), Vector3.zero, 1, 2, 0.1)
        assert(limited.Magnitude <= 0.2 and speed.Magnitude <= 2.0001)
        near(limited.X*4,limited.Y*3)
        assert(not pcall(step,Vector2.zero, Vector3.zero, Vector2.zero,1))
        assert(not pcall(step,"a", "b", "c",1))
        local dt = game:GetService("RunService").Heartbeat:Wait()
        local default, defaultV = step(0,10,0)
        local explicit, explicitV = step(0,10,0,dt)
        assert(default>0)
        near(default,explicit)
        near(defaultV,explicitV)
        print("damping verified")
        "#,
        3,
        &["damping verified"],
    );
}

#[test]
fn smooth_damp_zero_smoothing_snaps_at_zero_dt() {
    expect(
        r#"
        local ts = game:GetService("TweenService")
        local function near(a,b) assert(math.abs(a-b)<1e-4, tostring(a).." vs "..tostring(b)) end
        for _, speed in {0, 2, 1000} do
            local x, v = ts:SmoothDamp(0, 10, 0, 0, speed, 0)
            near(x, 10)
            near(v, 0)
        end
        local x, v = ts:SmoothDamp(0, 10, 3, 0, nil, 0)
        near(x, 10)
        near(v, 0)
        local p, pv = ts:SmoothDamp(Vector3.zero, Vector3.new(3, 4, 0), Vector3.one, 0, 2, 0)
        near(p.X, 3)
        near(p.Y, 4)
        near(pv.Magnitude, 0)
        local cf, cv = ts:SmoothDamp(CFrame.identity,
            CFrame.new(1, 2, 3) * CFrame.Angles(0, 1, 0), CFrame.identity, 0, nil, 0)
        near(cf.X, 1)
        near(cf.Y, 2)
        near(cf.Z, 3)
        near(cv.Position.Magnitude, 0)
        local held, heldV = ts:SmoothDamp(1, 3, 2, 0.5, nil, 0)
        near(held, 1)
        near(heldV, 2)
        print("snap verified")
        "#,
        0,
        &["snap verified"],
    );
}

#[test]
fn smooth_damp_instant_cframe_velocity_is_zero() {
    expect(
        r#"
        local ts = game:GetService("TweenService")
        local given = CFrame.Angles(0.5, 0, 0)
        for _, dt in {-0.1, 0, 0.1, 1} do
            for _, cap in {2, 1000} do
                local _, rate = ts:SmoothDamp(CFrame.identity,
                    CFrame.new(1, 2, 3) * CFrame.Angles(0, 1, 0), given, 0, cap, dt)
                for i, n in { rate:GetComponents() } do assert(n == 0, i .. "=" .. n) end
            end
        end
        print("instant velocity zero")
        "#,
        0,
        &["instant velocity zero"],
    );
}

#[test]
fn smooth_damp_cframe_velocity_updates_only_the_first_row() {
    expect(
        r#"
        local ts = game:GetService("TweenService")
        local function near(a, b, eps)
            eps = eps or 1e-4
            assert(math.abs(a-b) < eps, tostring(a) .. " vs " .. tostring(b))
        end
        local velocity = CFrame.Angles(0.5, 0, 0)
        local given = { velocity:GetComponents() }
        local _, rate = ts:SmoothDamp(CFrame.identity, CFrame.Angles(0, 1, 0), velocity, 0.5, 10, 0.1)
        local got = { rate:GetComponents() }
        near(got[4], 0.402, 2e-3)
        near(got[5], 1.073, 2e-3)
        near(got[6], 0)
        for i = 7, 12 do near(got[i], given[i]) end
        local _, moved = ts:SmoothDamp(CFrame.new(1, 2, 0), CFrame.new(4, 6, 0), velocity, 0.5, 10, 0.1)
        local _, linear = ts:SmoothDamp(Vector3.new(1, 2, 0), Vector3.new(4, 6, 0), Vector3.zero, 0.5, 10, 0.1)
        near(moved.X, linear.X)
        near(moved.Y, linear.Y)
        near(moved.Z, linear.Z)
        local held, kept = ts:SmoothDamp(CFrame.identity, CFrame.Angles(0, 1, 0), velocity, 0.5, 10, 0)
        assert(held == CFrame.identity)
        local keptComps = { kept:GetComponents() }
        for i = 1, 12 do near(keptComps[i], given[i]) end
        print("velocity row updated")
        "#,
        0,
        &["velocity row updated"],
    );
}

#[test]
fn smooth_damp_zero_max_speed_keeps_initial_velocity() {
    expect(
        r#"
        local ts = game:GetService("TweenService")
        local function near(a, b)
            assert(math.abs(a-b) < 1e-3, tostring(a) .. " vs " .. tostring(b))
        end
        local current = CFrame.new(1, 2, 3) * CFrame.Angles(0.3, 0, 0)
        local target = CFrame.new(-2, 6, 7) * CFrame.Angles(0, 1, 0)
        local velocity = CFrame.new(4, 0, -2) * CFrame.Angles(0, 0.4, 0)
        local pose, rate = ts:SmoothDamp(current, target, velocity, 0.4, 0, 0.05)
        near(pose.X, 1.156)
        near(pose.Y, 2)
        near(pose.Z, 2.922)
        near(rate.X, 2.337)
        near(rate.Y, 0)
        near(rate.Z, -1.169)
        local _, _, _, wx, wy, wz = rate:GetComponents()
        near(wx, 0.538)
        near(wy, 0)
        near(wz, 0.228)
        local slowPose, slowRate = ts:SmoothDamp(current, target, velocity, 0.4, 0, 0.5)
        near(slowPose.X, 1.197)
        near(slowPose.Z, 2.902)
        near(slowRate.X, -0.590)
        near(slowRate.Z, 0.295)
        local _, _, _, sx, sy, sz = slowRate:GetComponents()
        near(sx, -0.136)
        near(sy, 0)
        near(sz, -0.057)
        print("zero cap keeps velocity")
        "#,
        0,
        &["zero cap keeps velocity"],
    );
}

#[test]
fn elastic_matches_studio_samples() {
    expect(
        r#"
        local ts = game:GetService("TweenService")
        local dir = Enum.EasingDirection
        local function check(t, direction, expected)
            local actual = ts:GetValue(t, Enum.EasingStyle.Elastic, direction)
            assert(math.abs(actual - expected) < 0.00001)
        end
        check(0.25, dir.In, -0.005103762)
        check(0.5, dir.In, -0.022097087)
        check(0.75, dir.In, 0.067649513)
        check(0.25, dir.Out, 0.932351)
        check(0.75, dir.InOut, 1.011049)
        print("ok")
        "#,
        1,
        &["ok"],
    );
}

#[test]
fn rejected_gui_tween_leaves_the_running_one() {
    expect(
        r#"
        local direction, linear = Enum.EasingDirection.Out, Enum.EasingStyle.Linear
        local goal, other = UDim2.fromOffset(30, 40), UDim2.fromOffset(70, 80)
        local function start(f, name, target, style, callback)
            if name == "TweenSizeAndPosition" then
                return f[name](f, target, target, direction, style, 0.2, true, callback)
            end
            return f[name](f, target, direction, style, 0.2, true, callback)
        end
        for _, name in ipairs({"TweenPosition", "TweenSize", "TweenSizeAndPosition"}) do
            local f = Instance.new("Frame")
            f.Parent = workspace
            local events = {}
            start(f, name, goal, linear, function(state) table.insert(events, state.Name) end)
            task.wait()
            local rejected = {}
            for _, style in ipairs({Enum.EasingStyle.Bezier, Enum.EasingStyle.Spring}) do
                table.insert(rejected, tostring(pcall(start, f, name, other, style)))
            end
            table.insert(rejected, tostring(pcall(start, f, name, 5, linear)))
            table.insert(rejected, tostring(pcall(start, f, name, nil, linear)))
            task.wait(0.4)
            local reached = if name == "TweenSize" then f.Size else f.Position
            print(name, table.concat(rejected, " "), table.concat(events, ","), reached == goal)
            f:Destroy()
        end
        "#,
        100,
        &[
            "TweenPosition false false false false Completed true",
            "TweenSize false false false false Completed true",
            "TweenSizeAndPosition false false false false Completed true",
        ],
    );
}

#[test]
fn measured_enum_goals_are_rejected() {
    expect(
        r#"
        local ts = game:GetService("TweenService")
        local p = Instance.new("Part")
        p.Material = Enum.Material.Plastic
        local info = TweenInfo.new(0.1)
        print((pcall(ts.Create, ts, p, info, { Material = Enum.Material.Wood })))
        print((pcall(ts.Create, ts, p, info, { Shape = Enum.PartType.Ball })))
        print((pcall(ts.Create, ts, Instance.new("Frame"), info, {SizeConstraint = Enum.SizeConstraint.RelativeXX})))
        print((pcall(ts.Create, ts, Instance.new("TextLabel"), info, {TextXAlignment = Enum.TextXAlignment.Left})))
        print(p.Material)
        print((pcall(ts.Create, ts, p, TweenInfo.new(0.1), { Material = Enum.PartType.Ball })))
        "#,
        30,
        &[
            "false",
            "false",
            "false",
            "false",
            "Enum.Material.Plastic",
            "false",
        ],
    );
}

#[test]
fn easing_arguments_cast_like_other_methods() {
    expect(
        r#"
        local ts = game:GetService("TweenService")
        local quad, out = Enum.EasingStyle.Quad, Enum.EasingDirection.Out
        print(ts:GetValue(0.5, "Quad", "Out"), ts:GetValue(0.5, 3, 1))
        print(pcall(ts.GetValue, ts, nil, quad, out))
        print(pcall(ts.GetValue, ts, {}, quad, out))
        print(pcall(ts.GetValue, ts, 0.5))
        print(pcall(ts.GetValue, ts, 0.5, quad))
        print(pcall(ts.GetValue, ts, 0.5, "Nope", out))
        print(pcall(ts.GetValue, ts, 0.5, 99, out))
        print(pcall(ts.GetValue, ts, 0.5, out, out))
        "#,
        0,
        &[
            "0.75 0.75",
            "false Argument 1 missing or nil",
            "false Unable to cast Array to float",
            "false Argument 2 missing or nil",
            "false Argument 3 missing or nil",
            "false Unable to cast string to EasingStyle",
            "false Unable to cast double to EasingStyle",
            "false Unable to cast EasingDirection to EasingStyle",
        ],
    );
}

fn assert_studio_trace(name: &str, probe: &str, trace: &str) {
    let out = run(
        &format!(
            r#"local function log(...)
                local row = table.pack(...)
                for i = 1, row.n do row[i] = tostring(row[i]) end
                print(table.concat(row, " "))
            end
            {probe}"#
        ),
        1,
    );
    let want: Vec<_> = trace.lines().skip(1).collect();
    assert_eq!(out.len(), want.len(), "{name}: {out:?}");
    for (got, want) in out.iter().zip(want) {
        let split =
            |row: &str| -> Vec<String> { row.split([' ', ',', '/']).map(str::to_owned).collect() };
        let (left, right) = (split(got), split(want));
        let same = left.len() == right.len()
            && left
                .iter()
                .zip(&right)
                .all(|(a, b)| match (a.parse::<f64>(), b.parse::<f64>()) {
                    (Ok(a), Ok(b)) => a == b,
                    _ => a == b,
                });
        assert!(same, "{name}: Studio {want}, Rook {got}");
    }
}

macro_rules! studio_trace {
    ($test:ident, $name:literal) => {
        #[test]
        fn $test() {
            assert_studio_trace(
                $name,
                include_str!(concat!("tweens/", $name, ".luau")),
                include_str!(concat!("tweens/", $name, ".txt")),
            );
        }
    };
}

studio_trace!(studio_easing, "easing");
studio_trace!(studio_elastic, "elastic");
studio_trace!(studio_damp_scalar, "damp_scalar");
studio_trace!(studio_damp_vector, "damp_vector");
studio_trace!(studio_damp_rotation, "damp_rotation");
studio_trace!(studio_damp_velocity, "damp_velocity");
studio_trace!(studio_damp_transform, "damp_transform");
studio_trace!(studio_damp_control, "damp_control");

#[test]
fn smooth_damp_numbers_are_single_precision() {
    expect(
        r#"
        local ts = game:GetService("TweenService")
        local value, velocity = ts:SmoothDamp(2, 8, 1, 1, 0, 0.5)
        print(value == 2.184162139892578, velocity)
        "#,
        0,
        &["true 0"],
    );
}

#[test]
fn tween_info_argument_types_and_easing_precision() {
    expect(
        r#"
        local s = game:GetService("TweenService")
        local dir = Enum.EasingDirection.In
        local style = Enum.EasingStyle
        local t = TweenInfo.new(1, 1, 0)
        print(t.EasingStyle.Name, t.EasingDirection.Name)
        print((pcall(TweenInfo.new, 1, "Sine", "In")))
        print((pcall(TweenInfo.new, 1, dir)))
        print((pcall(TweenInfo.new, 1, style.Quad, "Nope")))
        print((pcall(TweenInfo.new, 1, style.Quad, dir, 0, 1)))
        print(1 / s:GetValue(0, style.Back, dir) > 0)
        print(s:GetValue(0.3, style.Exponential, dir) == 1/128)
        "#,
        1,
        &[
            "Sine In", "false", "false", "false", "false", "true", "true",
        ],
    );
}

#[test]
fn smooth_damp_casts_and_clamps_like_studio() {
    expect(
        r#"
        local ts = game:GetService("TweenService")
        local function refused(name, ...)
            local ok, problem = pcall(ts.SmoothDamp, ts, ...)
            print(name, ok, problem)
        end
        refused("current")
        refused("target", 0)
        refused("velocity", 0, 1)
        refused("smoothTime", 0, 1, 0)
        refused("mixed", 0, Vector3.one, 0, 1)
        refused("type", "0", "1", "0", 1)
        refused("maxSpeed", 0, 1, 0, 1, "x")
        refused("dt", 0, 1, 0, 1, 10, "x")
        local function near(a, b) return math.abs(a - b) < 0.00001 end
        local function row(name, value, rate, ...)
            local a, b = ts:SmoothDamp(...)
            print(name, near(a, value), near(b, rate))
        end
        row("negative time", 1, 0, 0, 1, 2, -0.5, 10, 0.1)
        row("negative speed", 0.18105, 1.63789, 0, 1, 2, 1, -1, 0.1)
        row("nan speed", 0.18105, 1.63789, 0, 1, 2, 1, 0 / 0, 0.1)
        row("endless time", 0.2, 2, 0, 1, 2, math.huge, 10, 0.1)
        row("minus infinite dt", 0, 2, 0, 1, 2, 1, 10, -math.huge)
        for _, timing in { { 0 / 0, 0.1 }, { 1, math.huge }, { 1, 0 / 0 } } do
            local a, b = ts:SmoothDamp(0, 1, 2, timing[1], 10, timing[2])
            print("nan", a ~= a, b ~= b)
        end
        local _, still = ts:SmoothDamp(Vector3.zero, Vector3.one, Vector3.zero, 1, 10, 0.1)
        local _, mixed = ts:SmoothDamp(Vector3.zero, Vector3.one, 5, 1, 10, 0.1)
        print("other velocity", still == mixed)
        local _, turn = ts:SmoothDamp(CFrame.identity, CFrame.new(1, 0, 0), Vector3.zero, 1, 10, 0.1)
        print("cframe", near(turn.X, 0.32758), select(4, turn:GetComponents()))
        "#,
        2,
        &[
            "current false Argument 1 missing or nil",
            "target false Argument 2 missing or nil",
            "velocity false Argument 3 missing or nil",
            "smoothTime false Argument 4 missing or nil",
            "mixed false Unable to cast Vector3 to float",
            "type false Unsupported type (string) for argument #1 in TweenService.SmoothDamp. SmoothDamp supports number, Vector2, Vector3, and CFrame.",
            "maxSpeed false Unable to cast string to float",
            "dt false Unable to cast string to float",
            "negative time true true",
            "negative speed true true",
            "nan speed true true",
            "endless time true true",
            "minus infinite dt true true",
            "nan true true",
            "nan true true",
            "nan true true",
            "other velocity true",
            "cframe true 0 0 0 0 0 0 0 0 0",
        ],
    );
}

#[test]
fn refused_goals_name_the_reason() {
    expect(
        r#"
        local ts = game:GetService("TweenService")
        local part, info = Instance.new("Part"), TweenInfo.new(1)
        local child = Instance.new("Folder")
        child.Name = "Child"
        child.Parent = part
        part:GetPropertyChangedSignal("Transparency"):Connect(function() print("written") end)
        local function refused(object, goals)
            print(select(2, pcall(ts.Create, ts, object, info, goals)))
        end
        refused(part, { Name = "other" })
        refused(part, { Parent = workspace })
        refused(part, { Transparency = Vector3.one })
        refused(Instance.new("NumberValue"), { Value = true })
        refused(Instance.new("IntValue"), { Value = true })
        refused(part, { Missing = 1 })
        refused(part, { Child = 1 })
        refused(part, { Touched = 1 })
        refused(part, { 1 })
        refused(part, { Mass = 3 })
        print(ts:Create(part, info, { Transparency = 1 }).ClassName, part.Transparency)
        "#,
        2,
        &[
            "TweenService:Create property named 'Name' on object 'Part' is not a data type that can be tweened",
            "TweenService:Create property named 'Parent' on object 'Part' is not a data type that can be tweened",
            "TweenService:Create property named 'Transparency' cannot be tweened due to type mismatch (property is a 'float', but given type is 'Vector3')",
            "TweenService:Create property named 'Value' cannot be tweened due to type mismatch (property is a 'double', but given type is 'bool')",
            "TweenService:Create property named 'Value' cannot be tweened due to type mismatch (property is a 'int64', but given type is 'bool')",
            "TweenService:Create no property named 'Missing' for object 'Part'",
            "TweenService:Create no property named 'Child' for object 'Part'",
            "TweenService:Create no property named 'Touched' for object 'Part'",
            "Unable to cast Array to Dictionary",
            "TweenService:Create property named 'Mass' on object 'Part' is read only",
            "Tween 0",
        ],
    );
}

#[test]
fn whole_and_boolean_goals_follow_studio() {
    expect(
        r#"
        local ts = game:GetService("TweenService")
        local linear = TweenInfo.new(0.5, Enum.EasingStyle.Linear)
        for _, goal in { 3, -3 } do
            local whole, real = Instance.new("IntValue"), Instance.new("NumberValue")
            local a, b = ts:Create(whole, linear, { Value = goal }), ts:Create(real, linear, { Value = goal })
            a:Play()
            b:Play()
            local nearest = true
            while b.PlaybackState ~= Enum.PlaybackState.Completed do
                task.wait()
                nearest = nearest and whole.Value == math.round(real.Value)
            end
            print("whole", goal, nearest, whole.Value)
        end
        local part = Instance.new("Part")
        part.CanCollide = true
        local tween = ts:Create(part, TweenInfo.new(0.5, Enum.EasingStyle.Back), { CanCollide = false })
        tween:Play()
        local early = false
        while tween.PlaybackState == Enum.PlaybackState.Playing do
            early = early or not part.CanCollide
            task.wait()
        end
        print("boolean", early, part.CanCollide)
        "#,
        120,
        &["whole 3 true 3", "whole -3 true -3", "boolean false false"],
    );
}

#[test]
fn gui_position_and_size_tween_apart() {
    expect(
        r#"
        local f = Instance.new("Frame")
        f.Parent = workspace
        local goal, linear, out = UDim2.fromOffset(30, 40), Enum.EasingStyle.Linear, Enum.EasingDirection.Out
        local events = {}
        task.wait()
        local function track(name)
            return function(state) table.insert(events, name .. ":" .. state.Name) end
        end
        for _, override in { false, true } do
            f.Position, f.Size = UDim2.new(), UDim2.new()
            print(f:TweenPosition(goal, out, linear, 0.2, true, track("position")))
            task.wait()
            print(f:TweenSize(goal, out, linear, 0.2, override, track("size")))
            print(f:TweenPosition(UDim2.new(), out, linear, 0.2, false), f:TweenSizeAndPosition(goal, goal, out, linear, 0.2, false))
            task.wait(0.5)
            print(f.Position == goal, f.Size == goal, table.concat(events, ","))
            table.clear(events)
        end
        for _, name in { "TweenPosition", "TweenSize" } do
            print(select(2, pcall(f[name], f, goal, out, Enum.EasingStyle.Spring)))
        end
        print(select(2, pcall(f.TweenSizeAndPosition, f, goal, goal, out, Enum.EasingStyle.Bezier)))
        "#,
        90,
        &[
            "true",
            "true",
            "false false",
            "true true position:Completed,size:Completed",
            "true",
            "true",
            "false false",
            "true true position:Completed,size:Completed",
            "GuiObject:TweenPosition does not support Enum.EasingStyle.Spring or Enum.EasingStyle.Bezier",
            "GuiObject:TweenSize does not support Enum.EasingStyle.Spring or Enum.EasingStyle.Bezier",
            "GuiObject:TweenSizeAndPosition does not support Enum.EasingStyle.Spring or Enum.EasingStyle.Bezier",
        ],
    );
}

#[test]
fn tweens_step_after_heartbeat_and_resumed_threads() {
    expect(
        r#"
        local ts, rs = game:GetService("TweenService"), game:GetService("RunService")
        local part = Instance.new("Part")
        local linear = Enum.EasingStyle.Linear
        local function frames() return math.round(part.Transparency * 30) end
        rs.Heartbeat:Wait()
        local tween = ts:Create(part, TweenInfo.new(0.5, linear), { Transparency = 1 })
        tween:Play()
        for i = 1, 3 do
            rs.Heartbeat:Wait()
            local before = frames()
            task.wait()
            print("frame", i, before, frames())
        end
        tween:Cancel()
        part.Transparency = 0
        task.wait(0.1)
        ts:Create(part, TweenInfo.new(0.5, linear), { Transparency = 1 }):Play()
        task.wait(0.1)
        print("waited", frames())
        "#,
        40,
        &["frame 1 1 2", "frame 2 2 3", "frame 3 3 4", "waited 6"],
    );
}

#[test]
fn delay_drops_and_reversal_keeps_the_remainder() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 0.07 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local ts = game:GetService("TweenService")
        local linear, inward = Enum.EasingStyle.Linear, Enum.EasingDirection.In
        local function sample(name, info)
            local part = Instance.new("Part")
            local tween = ts:Create(part, info, { Transparency = 1 })
            tween:Play()
            local row = {}
            for i = 1, 6 do
                task.wait()
                row[i] = string.format("%.2f", part.Transparency)
            end
            print(name, table.concat(row, " "))
            tween:Cancel()
        end
        sample("delay", TweenInfo.new(0.7, linear, inward, 0, false, 0.1))
        sample("reverse", TweenInfo.new(0.2, linear, inward, 0, true))
        sample("repeat", TweenInfo.new(0.2, linear, inward, 1))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 24),
        [
            "delay 0.00 0.00 0.00 0.10 0.20 0.30",
            "reverse 0.35 0.70 0.95 0.60 0.25 0.00",
            "repeat 0.35 0.70 1.00 0.35 0.70 1.00",
        ]
    );
}

#[test]
fn a_repeats_delay_holds_the_end_value_through_the_frame_it_ends_on() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 0.07 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local ts = game:GetService("TweenService")
        local linear, inward = Enum.EasingStyle.Linear, Enum.EasingDirection.In
        local part = Instance.new("Part")
        local tween = ts:Create(part, TweenInfo.new(0.2, linear, inward, 1, false, 0.1), { Transparency = 1 })
        tween:Play()
        for i = 1, 11 do
            task.wait()
            print(tween.PlaybackState.Name, string.format("%.2f", part.Transparency))
        end
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 14),
        [
            "Delayed 0.00",
            "Delayed 0.00",
            "Playing 0.00",
            "Playing 0.35",
            "Playing 0.70",
            "Delayed 1.00",
            "Delayed 1.00",
            "Playing 1.00",
            "Playing 0.35",
            "Playing 0.70",
            "Completed 1.00",
        ]
    );
}

#[test]
fn a_tween_starts_from_the_value_its_first_delay_ends_with() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 0.125 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local ts = game:GetService("TweenService")
        local linear, inward = Enum.EasingStyle.Linear, Enum.EasingDirection.In
        local function record(name, info, writeAt)
            local part = Instance.new("Part")
            local tween = ts:Create(part, info, { Transparency = 1 })
            local values = {}
            tween:Play()
            for frame = 1, 9 do
                task.wait()
                table.insert(values, string.format("%.3f", part.Transparency))
                if frame == writeAt then part.Transparency = 0.5 end
            end
            print(name, tween.PlaybackState.Name, table.concat(values, " "))
        end
        task.wait()
        record("first-delay", TweenInfo.new(0.5, linear, inward, 0, false, 0.25), 1)
        record("playing", TweenInfo.new(0.5, linear, inward), 3)
        record("repeat-delay", TweenInfo.new(0.25, linear, inward, 1, false, 0.25), 5)
        record("reverse-delay", TweenInfo.new(0.25, linear, inward, 0, true, 0.25), 1)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 60),
        [
            "first-delay Completed 0.000 0.500 0.625 0.750 0.875 1.000 1.000 1.000 1.000",
            "playing Completed 0.250 0.500 0.750 1.000 1.000 1.000 1.000 1.000 1.000",
            "repeat-delay Completed 0.000 0.000 0.500 1.000 1.000 0.500 0.500 1.000 1.000",
            "reverse-delay Completed 0.000 0.500 0.750 1.000 0.750 0.500 0.500 0.500 0.500",
        ]
    );
}

#[test]
fn replaying_a_delayed_tween_reads_its_start_again() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 0.125 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local part = Instance.new("Part")
        local info = TweenInfo.new(0.25, Enum.EasingStyle.Linear, Enum.EasingDirection.In, 0, false, 0.125)
        local tween = game:GetService("TweenService"):Create(part, info, { Transparency = 1 })
        task.wait()
        for _, start in { 0, 0.5 } do
            part.Transparency = 0
            tween:Play()
            part.Transparency = start
            tween:Pause()
            tween:Play()
            local values = {}
            for _ = 1, 4 do
                task.wait()
                table.insert(values, string.format("%.3f", part.Transparency))
            end
            print(tween.PlaybackState.Name, table.concat(values, " "))
        end
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 14),
        [
            "Completed 0.000 0.500 1.000 1.000",
            "Completed 0.500 0.750 1.000 1.000",
        ]
    );
}

fn run_over_uneven_frames(case: &str) -> Vec<String> {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let wait = "while os.clock() < busy do end";
    assert!(case.contains(wait));
    rt.run_source(
        "Workspace.Script",
        &format!(
            "local function log(...) print(...) end\n{}",
            case.replace(wait, "")
        ),
        None,
    )
    .unwrap();
    let rs = rt.world().dom.find_service("RunService").unwrap();
    for frame in 1..=500 {
        let dt = 1.0 / 60.0 + f64::from(frame * 7 % 5) * 0.004;
        rt.world_mut().scheduler.begin_frame_by(dt);
        for event in ["PreAnimation", "PreSimulation", "PostSimulation"] {
            rt.fire_event(rs, event, dt);
            rt.drain_deferred();
        }
        rt.step_heartbeat(dt);
        rt.step_tweens();
    }
    finish(&rt, 0)
}

#[test]
fn uneven_frames_fit_the_models_studio_fits() {
    let rook = run_over_uneven_frames(include_str!(
        "../../../../../conformance/cases/tween/clock.luau"
    ));
    let compared = |rows: Vec<String>| -> Vec<String> {
        rows.into_iter()
            .filter(|row| !row.starts_with("repeat reverse delay"))
            .collect()
    };
    let studio = include_str!("tweens/clock.txt").lines().skip(1);
    assert_eq!(
        compared(rook),
        compared(studio.map(str::to_owned).collect())
    );
}

#[test]
fn smooth_damp_defaults_to_the_frames_simulation_step() {
    let rook = run_over_uneven_frames(include_str!(
        "../../../../../conformance/cases/tween/smooth_damp_default_dt.luau"
    ));
    assert_eq!(
        rook,
        [
            "PreSimulation moves true fits latest PreAnimation",
            "PostSimulation moves true fits latest PreAnimation, latest PreSimulation",
            "Heartbeat moves true fits latest PostSimulation, latest PreAnimation, latest PreSimulation",
        ]
    );
}

#[test]
fn smooth_damp_uses_the_current_frames_simulation_step_inside_a_handler() {
    let rook = run_over_uneven_frames(include_str!("tweens/damp_in_signal.luau"));
    assert_eq!(
        rook,
        [
            "PreAnimation moves true fits none",
            "PreSimulation moves true fits latest PreAnimation",
            "PostSimulation moves true fits latest PreAnimation, latest PreSimulation",
            "Heartbeat moves true fits latest PostSimulation, latest PreAnimation, latest PreSimulation",
        ]
    );
}

#[test]
fn creating_a_tween_makes_no_other_instance() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        _G.part = Instance.new("Part")
        _G.whole = Instance.new("IntValue")
        _G.service = game:GetService("TweenService")
        "#,
        None,
    )
    .unwrap();
    let before = rt.world().dom.len();
    rt.run_source(
        "Workspace.Script",
        r#"
        local info = TweenInfo.new(1)
        _G.a = _G.service:Create(_G.part, info, { Transparency = 1 })
        _G.b = _G.service:Create(_G.whole, info, { Value = 3 })
        print(pcall(_G.service.Create, _G.service, _G.whole, info, { Value = true }))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(rt.world().dom.len(), before + 2);
}

#[test]
fn names_scripts_cannot_write_are_not_goals() {
    expect(
        r#"
        local ts = game:GetService("TweenService")
        local part = Instance.new("Part")
        local child = Instance.new("Folder")
        child.Name = "Origin"
        child.Parent = part
        print(part.Origin == child, part.transparency)
        for _, goals in { { Origin = 1 }, { transparency = 1 } } do
            print(select(2, pcall(ts.Create, ts, part, TweenInfo.new(1), goals)))
        end
        "#,
        1,
        &[
            "true 0",
            "TweenService:Create no property named 'Origin' for object 'Part'",
            "TweenService:Create no property named 'transparency' for object 'Part'",
        ],
    );
}

#[test]
fn property_descriptors_agree_with_writes_and_change_nothing() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let std: mlua::Table = rt.lua.named_registry_value("rook.std").unwrap();
    let describe: mlua::Function = std.get("describe_property").unwrap();
    let write = rt
        .lua
        .load("local i, k = ... return select(2, pcall(function() i[k] = print end))")
        .into_function()
        .unwrap();
    let db = rook_reflection::database();
    let (mut described, mut read_only) = (0, 0);
    for class in db.classes().iter().filter(|c| !c.flags.not_creatable) {
        let Ok(id) = rt.world_mut().dom.create_by_name(class.name) else {
            continue;
        };
        let instance = rt.push_instance(id).unwrap();
        for &pid in &class.all_properties {
            let name = db.property(pid).name;
            let before = (rt.world().dom.len(), rt.world().dom.journal().end());
            let (kind, fixed): (Option<String>, Option<bool>) =
                describe.call((&instance, name)).unwrap();
            assert_eq!(
                before,
                (rt.world().dom.len(), rt.world().dom.journal().end()),
                "{}.{name}",
                class.name
            );
            let refusal: Option<String> = write.call((&instance, name)).unwrap();
            let refusal = refusal.unwrap_or_default();
            assert_eq!(
                kind.is_none(),
                refusal.contains("is not a valid member of"),
                "{}.{name}: {refusal}",
                class.name
            );
            if !refusal.contains("lacking capability") {
                let read_only = refusal.contains("Property is read only");
                let agrees = match fixed {
                    Some(true) => read_only || refusal.contains(" expected, got "),
                    _ => !read_only,
                };
                assert!(agrees, "{}.{name}: {refusal}", class.name);
            }
            described += usize::from(kind.is_some());
            read_only += usize::from(fixed == Some(true));
        }
    }
    assert!(
        described > 1000 && read_only > 50,
        "{described} {read_only}"
    );
}
