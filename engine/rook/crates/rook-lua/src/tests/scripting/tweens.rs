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
            "false TweenService:Create property named 'Anchored' cannot be tweened due to type mismatch (property is a 'boolean', but given type is 'number')",
            "completed Enum.PlaybackState.Completed 1 10, 0, 0",
            "true",
            "false",
            "gui Enum.TweenStatus.Completed {1, 0}, {0, 0}",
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
            "replay 0.5",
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
            "a Enum.PlaybackState.Cancelled",
            "Enum.PlaybackState.Playing",
            "Enum.PlaybackState.Cancelled",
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
        local stuck = TweenService:Create(Instance.new("Part"), TweenInfo.new(0.1), { Mass = 5 })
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
/// and none once the last has stopped. A connection each ran a handler
/// thread a tween a step, which a place playing hundreds at once (a
/// texture scrolling on every water part) paid for on every step.
#[test]
fn playing_tweens_share_one_connection() {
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
    assert_eq!(connections(), 1);
    for _ in 0..12 {
        step(&rt);
    }
    assert_eq!(connections(), 0, "every tween finished");
}

/// Creator Hub: TweenService:GetValue and TweenInfo.new both raise an error
/// for EasingStyle.Bezier and EasingStyle.Spring. The wording is Rook's own
/// until a Studio capture pins it, so only success or failure is checked.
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
