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
