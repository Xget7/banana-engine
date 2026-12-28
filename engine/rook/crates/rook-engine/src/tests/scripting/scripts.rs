//! Starting and stopping Scripts as they move and are enabled or disabled.

use crate::tests::*;

#[test]
fn scripts_moved_into_workspace_start() {
    let mut s = Server::new(&Options::default()).unwrap();
    add_script(&s, "ServerStorage", "Inner", "print('inner started')");
    add_script(
        &s,
        "ServerScriptService",
        "Outer",
        r#"
        local inner = game:GetService("ServerStorage").Inner
        task.wait(0.1)
        print("moving")
        inner.Parent = workspace
        "#,
    );
    s.start();
    s.run_for(0.5);
    assert_eq!(lines(&s), ["moving", "inner started"]);
    assert_eq!(s.started_scripts(), 2);
}

/// A script that disables itself runs on until it yields, then its threads
/// and connections stop; enabling it again runs it afresh (old places
/// re-enable a script to replay an animation). Matches a Studio recording
/// of the same scripts (2026-10-17).
#[test]
fn disabled_scripts_stop_and_rerun_when_enabled() {
    let mut s = Server::new(&Options::default()).unwrap();
    let event = add_under(&s, service(&s, "Workspace"), "BindableEvent", "Event", "");
    let target = add_under(
        &s,
        event,
        "Script",
        "Target",
        r#"
        print("run")
        script.Parent.Event:Connect(function() print("conn") end)
        task.delay(0.3, function() print("delayed") end)
        wait(0.1)
        print("before disable")
        script.Disabled = true
        print("after disable")
        "#,
    );
    s.runtime
        .world_mut()
        .dom
        .set_property_by_name(target, "Disabled", Value::Bool(true))
        .unwrap();
    add_script(
        &s,
        "ServerScriptService",
        "Driver",
        r#"
        local ev = workspace.Event
        local s = ev.Target
        task.wait(1)
        s.Disabled = false
        task.wait(0.6)
        ev:Fire()
        print("fired")
        s.Disabled = false
        task.wait(0.05)
        print("re-enabled")
        task.wait(0.6)
        ev:Fire()
        print("fired2")
        s.Disabled = false
        task.wait(0.05)
        s.Disabled = true
        task.wait(0.6)
        ev:Fire()
        print("end")
        "#,
    );
    s.start();
    s.run_for(4.0);
    assert_eq!(
        lines(&s),
        [
            "run",
            "before disable",
            "after disable",
            "fired",
            "run",
            "re-enabled",
            "before disable",
            "after disable",
            "fired2",
            "run",
            "end",
        ]
    );
}

/// A script destroyed, orphaned or moved where it doesn't run stops at
/// once: a handler queued for it just before never runs (a loading screen
/// destroying its spinner, whose RenderStepped handler would index a
/// missing parent). One moved between places it runs keeps running; one
/// that leaves and comes back in the same frame starts afresh. Matches
/// Studio probes of the same moves (2026-11-11), in a place with deferred
/// signals, so the handlers queue.
#[test]
fn scripts_stop_when_they_leave_where_they_run() {
    let mut s = Server::new(&Options::default()).unwrap();
    s.runtime.world_mut().signal_behavior = rook_lua::SignalBehavior::Deferred;
    let sss = service(&s, "ServerScriptService");
    let rs = service(&s, "ReplicatedStorage");
    let names = ["destroyed", "orphaned", "stored", "moved", "returned"];
    for name in names {
        add_under(&s, rs, "BindableEvent", name, "");
        let holder = add_under(&s, sss, "Folder", name, "");
        add_under(
            &s,
            holder,
            "Script",
            "S",
            &format!(
                r#"
                print("run {name}")
                game.ReplicatedStorage.{name}.Event:Connect(function() print("{name} heard") end)
                "#
            ),
        );
    }
    add_script(
        &s,
        "Workspace",
        "Driver",
        r#"
        local rs, sss = game.ReplicatedStorage, game.ServerScriptService
        local names = {"destroyed", "orphaned", "stored", "moved", "returned"}
        task.wait(0.1)
        for _, n in names do rs[n]:Fire() end
        sss.destroyed:Destroy()
        sss.orphaned.S.Parent = nil
        sss.stored.S.Parent = game.ServerStorage
        sss.moved.S.Parent = workspace
        local returned = sss.returned.S
        returned.Parent = nil
        returned.Parent = sss.returned
        task.wait(0.1)
        print("again")
        for _, n in names do rs[n]:Fire() end
        task.wait(0.1)
        print("end")
        "#,
    );
    s.start();
    s.run_for(0.5);
    let out = lines(&s);
    let (start, rest) = out.split_at(names.len());
    let mut start = start.to_vec();
    start.sort();
    assert_eq!(
        start,
        [
            "run destroyed",
            "run moved",
            "run orphaned",
            "run returned",
            "run stored"
        ]
    );
    assert_eq!(
        rest,
        [
            "moved heard",
            "run returned",
            "again",
            "moved heard",
            "returned heard",
            "end"
        ]
    );
}

#[test]
fn code_that_stops_its_own_script_carries_on_and_only_what_was_pending_ends() {
    const BODY: &str = r#"
        local dir = script.Parent
        local name = script.Name
        local signal = dir.Signal
        dir:SetAttribute("runs", (dir:GetAttribute("runs") or 0) + 1)
        if dir:GetAttribute("runs") > 1 then
            task.wait(0.1)
            print(name, "second run")
            return
        end
        signal.Event:Connect(function() print(name, "old connection") end)
        task.spawn(function() task.wait(0.5) print(name, "old thread") end)
        task.delay(0.5, function() print(name, "old delay") end)
        local function leave()
            if name == "nil" or name == "handler" or name == "back" or name == "late" then
                script.Parent = nil
            elseif name == "destroyed" then
                script:Destroy()
            elseif name == "disabled" then
                script.Disabled = true
            elseif name == "indirect" then
                dir.Ask:Fire()
            elseif name == "module" then
                script.Parent = nil
                require(dir.Module)
            end
            task.spawn(function() task.wait(0.1) print(name, "early thread") end)
            signal.Event:Connect(function() task.wait() print(name, "early connection") end)
            delay(0.1, function() wait() print(name, "early legacy delay") end)
            task.wait(0.1)
            spawn(function() wait() print(name, "new legacy spawn") end)
            signal.Event:Connect(function() task.wait() print(name, "new connection") end)
            task.spawn(function() task.wait(0.1) print(name, "new thread") end)
            task.delay(0.1, function() task.wait() print(name, "new delay") end)
            coroutine.wrap(function() task.wait(0.1) task.wait() print(name, "new coroutine") end)()
            for _ = 1, 5 do task.wait(0.1) end
            print(name, "carried on")
        end
        if name == "handler" then
            dir.Ask.Event:Connect(leave)
            task.wait(0.5)
            print(name, "main thread")
        else
            task.wait(0.2)
            leave()
        end
    "#;
    const NEW: [&str; 9] = [
        "carried on",
        "early connection",
        "early legacy delay",
        "early thread",
        "new connection",
        "new coroutine",
        "new delay",
        "new legacy spawn",
        "new thread",
    ];
    let cases: [(&str, &[&str]); 9] = [
        ("nil", &NEW),
        ("destroyed", &NEW),
        ("disabled", &NEW),
        ("indirect", &NEW),
        ("module", &NEW),
        ("handler", &NEW),
        ("late", &NEW),
        ("back", &NEW),
        ("external", &[]),
    ];
    for (name, expected) in cases {
        let mut s = Server::new(&Options::default()).unwrap();
        let sss = service(&s, "ServerScriptService");
        let dir = add_under(&s, sss, "Folder", "Dir", "");
        add_under(&s, dir, "BindableEvent", "Signal", "");
        add_under(&s, dir, "BindableEvent", "Ask", "");
        add_under(&s, dir, "ModuleScript", "Module", "task.wait(0.1) return 1");
        add_under(&s, dir, "Script", name, BODY);
        add_script(
            &s,
            "Workspace",
            "Driver",
            &format!(
                r#"
                local dir = game.ServerScriptService.Dir
                local target = dir["{name}"]
                if target.Name == "indirect" then
                    dir.Ask.Event:Connect(function() target.Parent = nil end)
                end
                task.wait(0.2)
                if target.Name == "handler" then dir.Ask:Fire() end
                if target.Name == "external" then target.Parent = nil end
                task.wait(0.1)
                if target.Name == "late" then target:Destroy() end
                if target.Name == "back" then target.Parent = dir end
                task.wait(0.25)
                dir.Signal:Fire()
                "#
            ),
        );
        s.start();
        s.run_for(1.5);
        let mut out = lines(&s);
        out.sort();
        let mut expected: Vec<String> = expected.iter().map(|e| format!("{name} {e}")).collect();
        if name == "back" {
            expected.push("back second run".into());
        }
        assert_eq!(out, expected, "{name}");
    }
}

/// A loader that enables its game's disabled scripts as the place starts
/// (setting `Disabled` to false before anything yields) starts each of
/// them once, whether it comes before or after the loader in the tree.
#[test]
fn scripts_enabled_while_the_place_starts_run_once() {
    let mut s = Server::new(&Options::default()).unwrap();
    let sss = service(&s, "ServerScriptService");
    let early = add_under(&s, sss, "Script", "Early", "print('early')");
    add_script(
        &s,
        "ServerScriptService",
        "Loader",
        r#"
        local sss = game:GetService("ServerScriptService")
        sss.Early.Disabled = false
        sss.Late.Disabled = false
        print("loaded")
        "#,
    );
    let late = add_under(&s, sss, "Script", "Late", "print('late')");
    for id in [early, late] {
        s.runtime
            .world_mut()
            .dom
            .set_property_by_name(id, "Disabled", Value::Bool(true))
            .unwrap();
    }
    s.start();
    s.run_for(0.2);
    let mut out = lines(&s);
    out.sort();
    assert_eq!(out, ["early", "late", "loaded"]);
    assert_eq!(s.started_scripts(), 3);
}

/// A running script stops once it, or an ancestor, leaves where scripts
/// run: destroyed, parented to nil or moved to ServerStorage. Put back, it
/// runs afresh. Matches Studio 0.747 (2026-11-11), where each such
/// script's Heartbeat connection and loop stopped at once.
#[test]
fn scripts_moved_out_of_where_they_run_stop() {
    let mut s = Server::new(&Options::default()).unwrap();
    let workspace = service(&s, "Workspace");
    add_under(&s, workspace, "BindableEvent", "Event", "");
    let listen = |name: &str| {
        format!(
            "print('{name} run') workspace.Event.Event:Connect(function() print('{name} heard') end)"
        )
    };
    for name in ["Destroyed", "Orphaned", "Stored", "Back"] {
        add_under(&s, workspace, "Script", name, &listen(name));
    }
    let folder = add_under(&s, workspace, "Folder", "Folder", "");
    add_under(&s, folder, "Script", "Inside", &listen("Inside"));
    add_script(
        &s,
        "ServerScriptService",
        "Driver",
        r#"
        task.wait(0.1)
        local back = workspace.Back
        workspace.Destroyed:Destroy()
        workspace.Orphaned.Parent = nil
        workspace.Stored.Parent = game:GetService("ServerStorage")
        back.Parent = nil
        workspace.Folder:Destroy()
        task.wait(0.1)
        workspace.Event:Fire()
        print("fired")
        back.Parent = workspace
        task.wait(0.1)
        workspace.Event:Fire()
        "#,
    );
    s.start();
    s.run_for(0.5);
    let out = lines(&s);
    let (start, rest) = out.split_at(5);
    let mut start = start.to_vec();
    start.sort();
    assert_eq!(
        start,
        [
            "Back run",
            "Destroyed run",
            "Inside run",
            "Orphaned run",
            "Stored run"
        ]
    );
    assert_eq!(rest, ["fired", "Back run", "Back heard"]);
}

/// A script destroyed during a frame misses that frame's later events,
/// as in Studio, where it stops as it's destroyed.
#[test]
fn a_destroyed_script_misses_the_rest_of_the_frame() {
    let mut s = Server::new(&Options::default()).unwrap();
    add_under(
        &s,
        service(&s, "Workspace"),
        "Script",
        "Target",
        "game:GetService('RunService').Heartbeat:Connect(function() print('beat') end)",
    );
    add_script(
        &s,
        "ServerScriptService",
        "Driver",
        r#"
        wait(0.1)
        workspace.Target:Destroy()
        print("destroyed")
        "#,
    );
    s.start();
    s.run_for(0.3);
    let out = lines(&s);
    let at = out.iter().position(|l| l == "destroyed").unwrap();
    assert!(at > 0 && out[..at].iter().all(|l| l == "beat"), "{out:?}");
    assert_eq!(at + 1, out.len(), "{out:?}");
}

/// LoadStringEnabled defaults off and turns loadstring on for server
/// scripts when the property is set (creator-docs ServerScriptService).
#[test]
fn load_string_enabled_controls_server_loadstring() {
    let mut on = Server::new(&Options::default()).unwrap();
    let sss = service(&on, "ServerScriptService");
    on.runtime
        .world_mut()
        .dom
        .set_property_by_name(sss, "LoadStringEnabled", Value::Bool(true))
        .unwrap();
    add_script(
        &on,
        "ServerScriptService",
        "Run",
        r#"
        local ok, err = pcall(function() return game:GetService("ServerScriptService").LoadStringEnabled end)
        print(ok, err)
        local compiled, compileErr = loadstring("return 40 + 2")
        print(type(loadstring), type(compiled), compileErr, compiled and compiled())
        local broken, syntaxErr = loadstring("return +")
        print(broken == nil, type(syntaxErr))
        "#,
    );
    on.start();
    on.run_for(0.1);
    assert_eq!(
        lines(&on),
        [
            "false LoadStringEnabled is not a valid member of ServerScriptService \"ServerScriptService\"",
            "function function nil 42",
            "true string",
        ]
    );

    let mut off = Server::new(&Options::default()).unwrap();
    add_script(
        &off,
        "ServerScriptService",
        "Run",
        "print(pcall(loadstring, 'return 1'))",
    );
    off.start();
    off.run_for(0.1);
    assert_eq!(lines(&off), ["false loadstring() is not available"]);
}

#[test]
fn host_set_property_load_string_enabled_toggles_server_loadstring() {
    let mut s = Server::new(&Options::default()).unwrap();
    let sss = service(&s, "ServerScriptService");
    s.start();
    s.run_extra_script("print(pcall(loadstring, 'return 1'))")
        .unwrap();
    s.set_property(sss, "LoadStringEnabled", Value::Bool(true));
    s.run_extra_script(
        r#"
        local compiled = loadstring("return 7")
        print(type(loadstring), type(compiled), compiled and compiled())
        local ok, err = pcall(function() return game:GetService("ServerScriptService").LoadStringEnabled end)
        print(ok, err)
        "#,
    )
    .unwrap();
    s.set_property(sss, "LoadStringEnabled", Value::Bool(false));
    s.run_extra_script("print(pcall(loadstring, 'return 1'))")
        .unwrap();
    assert_eq!(
        lines(&s),
        [
            "false loadstring() is not available",
            "function function 7",
            "false LoadStringEnabled is not a valid member of ServerScriptService \"ServerScriptService\"",
            "false loadstring() is not available",
        ]
    );
}

#[test]
fn client_host_load_string_enabled_never_enables_loadstring() {
    let client = DataModel::new_client(&Options::default()).unwrap();
    let sss = service(&client, "ServerScriptService");
    client.set_property(sss, "LoadStringEnabled", Value::Bool(true));
    client
        .run_extra_script("print(pcall(loadstring, 'return 1'))")
        .unwrap();
    assert_eq!(lines(&client), ["false loadstring() is not available"]);
}

#[test]
fn tweens_step_after_resumed_threads_and_after_a_clients_prerender() {
    let source = r#"
        local rs, ts = game:GetService("RunService"), game:GetService("TweenService")
        local part = Instance.new("Part")
        rs.Heartbeat:Wait()
        local rows, live = {}, true
        local function mark(name)
            if live then
                table.insert(rows, name .. " " .. math.round(part.Transparency * 2))
            end
        end
        local tween = ts:Create(part, TweenInfo.new(2 / 60, Enum.EasingStyle.Linear), { Transparency = 1 })
        rs.Heartbeat:Connect(function() mark("heartbeat") end)
        task.spawn(function()
            while live do
                task.wait()
                mark("resumed")
            end
        end)
        if rs:IsClient() then
            rs.PreRender:Connect(function() mark("render") end)
        end
        part:GetPropertyChangedSignal("Transparency"):Connect(function() mark("step") end)
        tween.Completed:Connect(function() mark("completed") end)
        tween:Play()
        tween.Completed:Wait()
        rs.Heartbeat:Wait()
        live = false
        print(table.concat(rows, ", "))
    "#;
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(&server, "ServerScriptService", "Script", source);
    add_local_script(&server, "LocalScript", source);
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Player1", 1).unwrap();
    session.run_for(1.0);
    assert_eq!(
        lines(session.server()),
        ["step 1, resumed 1, heartbeat 1, step 2, completed 2, resumed 2"]
    );
    assert_eq!(
        lines(session.client(index).unwrap()),
        ["render 0, step 1, resumed 1, heartbeat 1, render 1, step 2, completed 2, resumed 2"]
    );
}

const TWEEN_CLOCK: &str = r#"
    local rs, ts = game:GetService("RunService"), game:GetService("TweenService")
    local linear, inward = Enum.EasingStyle.Linear, Enum.EasingDirection.In
    local part = Instance.new("Part")
    local tween, name
    local fields = {}
    local signals = { "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat" }
    local initials = { PreRender = "R", PreAnimation = "A", PreSimulation = "S", PostSimulation = "T", Heartbeat = "H" }
    if rs:IsClient() then table.insert(signals, 1, "PreRender") end
    for _, signal in signals do
        rs[signal]:Connect(function(dt)
            if not tween then return end
            table.insert(fields, string.format("%s %.7f %.5f", initials[signal], dt, part.Transparency))
            if signal == "Heartbeat" then
                print(name, 0, "on", tween.PlaybackState.Name, table.concat(fields, " | "))
                fields = {}
            end
        end)
    end
    for _, case in {
        { "plain", TweenInfo.new(0.5, linear, inward) },
        { "delay", TweenInfo.new(0.3, linear, inward, 0, false, 0.2) },
        { "repeat", TweenInfo.new(0.2, linear, inward, 3) },
        { "reverse", TweenInfo.new(0.2, linear, inward, 0, true) },
        { "repeat-reverse", TweenInfo.new(0.15, linear, inward, 1, true) },
        { "repeat-delay", TweenInfo.new(0.15, linear, inward, 2, false, 0.1) },
        { "repeat-reverse-delay", TweenInfo.new(0.15, linear, inward, 1, true, 0.1) },
    } do
        repeat until rs.Heartbeat:Wait() == 0.25
        tween = nil
        rs.Heartbeat:Wait()
        name = case[1]
        part.Transparency, fields = 0, {}
        tween = ts:Create(part, case[2], { Transparency = 1 })
        tween.Completed:Connect(function(state)
            table.insert(fields, "Completed " .. state.Name)
        end)
        tween:Play()
    end
"#;

const TWEEN_CASES: [&str; 7] = [
    "plain",
    "delay",
    "repeat",
    "reverse",
    "repeat-reverse",
    "repeat-delay",
    "repeat-reverse-delay",
];

struct TweenFrame {
    row: String,
    state: String,
    play: bool,
    order: String,
    dt: Vec<(char, f64)>,
    values: Vec<f64>,
}

fn tween_frames(rows: &[String], case: &str) -> Vec<TweenFrame> {
    let of_case = rows.iter().filter(|row| {
        let mut words = row.split(' ');
        words.next() == Some(case) && words.next() != Some("end")
    });
    let mut frames: Vec<TweenFrame> = of_case
        .map(|row| {
            let mut words = row.splitn(5, ' ').skip(3);
            let state = words.next().unwrap().to_owned();
            let (mut order, mut dt, mut values) = (String::new(), Vec::new(), Vec::new());
            let mut play = false;
            for field in words.next().unwrap().split(" | ") {
                let parts: Vec<&str> = field.split(' ').collect();
                let kind = parts[0].chars().next().unwrap();
                match parts[..] {
                    ["Play", _] => play = true,
                    ["Completed", _] => order.push('c'),
                    [_, step, value] => {
                        order.push(kind);
                        dt.push((kind, step.parse().unwrap()));
                        values.push(value.parse().unwrap());
                    }
                    _ => panic!("unexpected field {field:?}"),
                }
            }
            TweenFrame {
                row: row.clone(),
                state,
                play,
                order,
                dt,
                values,
            }
        })
        .collect();
    if let Some(start) = frames.iter().position(|frame| frame.play) {
        frames.drain(..start);
    }
    frames
}

fn studio_steps(frames: &[TweenFrame], clock: char) -> Vec<f64> {
    let step = |frame: &TweenFrame| frame.dt.iter().find(|(kind, _)| *kind == clock).unwrap().1;
    frames.iter().map(step).collect()
}

fn assert_tween_clock(studio: &[String], rook: &[String]) {
    let mut wrong = Vec::new();
    for case in TWEEN_CASES {
        let expected = tween_frames(studio, case);
        let actual = tween_frames(rook, case);
        assert!(actual.len() >= expected.len() - 1, "{case} rows missing");
        for (expected, actual) in expected[1..].iter().zip(&actual) {
            let agrees = expected.state == actual.state
                && expected.order == actual.order
                && (expected.values.iter().zip(&actual.values)).all(|(a, b)| (a - b).abs() < 3e-5);
            if !agrees {
                wrong.push(format!("studio {}\nrook   {}", expected.row, actual.row));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} rows differ\n{}",
        wrong.len(),
        wrong[..wrong.len().min(6)].join("\n")
    );
}

fn studio_tween_clock(trace: &str) -> Vec<String> {
    trace.lines().skip(2).map(str::to_owned).collect()
}

fn whole_frames(rows: Vec<String>) -> Vec<String> {
    rows.into_iter().filter(|row| row.contains("A ")).collect()
}

#[test]
fn server_tweens_follow_studios_heartbeat_steps() {
    let studio = studio_tween_clock(include_str!("scripts/tween_clock_server.txt"));
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(&server, "ServerScriptService", "Script", TWEEN_CLOCK);
    server.start();
    for case in TWEEN_CASES {
        server.step();
        server.step_by(0.25);
        for dt in studio_steps(&tween_frames(&studio, case), 'H') {
            server.step_by(dt);
        }
    }
    assert_tween_clock(&studio, &whole_frames(lines(&server)));
}

#[test]
fn client_tweens_follow_studios_render_steps() {
    let studio = studio_tween_clock(include_str!("scripts/tween_clock_client.txt"));
    let server = Server::new(&Options::default()).unwrap();
    add_local_script(&server, "LocalScript", TWEEN_CLOCK);
    let mut session = Session::new(server, Options::default());
    session.server_mut().start();
    let index = session.join("Player1", 1).unwrap();
    for _ in 0..5 {
        session.step();
    }
    for case in TWEEN_CASES {
        session.step_clients_by(0.25);
        for dt in studio_steps(&tween_frames(&studio, case)[1..], 'R') {
            session.step_clients_by(dt);
        }
        session.step_clients_by(1.0 / 60.0);
    }
    let rook = lines(session.client(index).unwrap());
    assert_tween_clock(&studio, &whole_frames(rook));
}

#[test]
fn simulation_signals_give_a_single_precision_step() {
    let source = r#"
        local RunService = game:GetService("RunService")
        for _, name in { "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat" } do
            RunService[name]:Once(function(dt)
                print(name, dt)
            end)
        end
    "#;
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(&server, "ServerScriptService", "Steps", source);
    server.start();
    server.run_for(0.1);
    assert_eq!(
        lines(&server),
        [
            "PreAnimation 0.01666666753590107",
            "PreSimulation 0.01666666753590107",
            "PostSimulation 0.01666666753590107",
            "Heartbeat 0.016666666666666666",
        ]
    );
}

#[test]
fn a_client_runs_replicated_first_before_its_player_scripts() {
    let mut server = Server::new(&Options::default()).unwrap();
    add_local_script(&server, "Later", "print('player scripts')");
    let first = service(&server, "ReplicatedFirst");
    add_under(
        &server,
        first,
        "LocalScript",
        "First",
        "print('replicated first')",
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Starter", 1).unwrap();
    session.run_for(0.1);
    assert_eq!(
        lines(session.client(index).unwrap()),
        ["replicated first", "player scripts"]
    );
}

#[test]
fn callbacks_and_render_steps_end_with_their_script_unless_a_surviving_thread_set_them() {
    const BODY: &str = r#"
        local rs = game:GetService("ReplicatedStorage")
        local kind, case = script.Name:match("(%a+)_(%a+)")
        local target = rs:FindFirstChild(script.Name)
        local function set(result)
            local function answer()
                if case == "during" then task.wait(0.6) end
                if case == "yields" then task.wait(0.1) end
                return result
            end
            if kind == "Bindable" then
                target.OnInvoke = answer
            elseif kind == "Server" then
                target.OnServerInvoke = answer
            elseif kind == "Client" then
                target.OnClientInvoke = answer
            else
                game:GetService("RunService"):BindToRenderStep(script.Name, 200, function()
                    if rs:GetAttribute(script.Name) then
                        rs:SetAttribute(script.Name, nil)
                        print(script.Name, answer())
                    end
                end)
            end
        end
        if case == "old" or case == "during" then set("old") end
        task.wait(0.5)
        script.Parent = nil
        if case == "new" then set("new") end
        task.wait(0.1)
        if case == "yields" then set("new") end
    "#;
    const ASK: &str = r#"
        local rs = game:GetService("ReplicatedStorage")
        local function ask(name, method, ...)
            print(name, pcall(rs[name][method], rs[name], ...))
        end
    "#;
    let mut server = Server::new(&Options::default()).unwrap();
    let rs = service(&server, "ReplicatedStorage");
    let player = service(&server, "StarterPlayer");
    let locals = add_under(
        &server,
        player,
        "StarterPlayerScripts",
        "StarterPlayerScripts",
        "",
    );
    for case in ["old", "new", "yields", "during"] {
        add_under(
            &server,
            rs,
            "BindableFunction",
            &format!("Bindable_{case}"),
            "",
        );
        add_script(
            &server,
            "ServerScriptService",
            &format!("Bindable_{case}"),
            BODY,
        );
        if case != "during" {
            add_under(
                &server,
                locals,
                "LocalScript",
                &format!("Render_{case}"),
                BODY,
            );
        }
        add_under(&server, rs, "RemoteFunction", &format!("Server_{case}"), "");
        add_script(
            &server,
            "ServerScriptService",
            &format!("Server_{case}"),
            BODY,
        );
        add_under(&server, rs, "RemoteFunction", &format!("Client_{case}"), "");
        add_under(
            &server,
            locals,
            "LocalScript",
            &format!("Client_{case}"),
            BODY,
        );
    }
    add_script(
        &server,
        "ServerScriptService",
        "Asks",
        &format!(
            r#"{ASK}
            local player = game.Players.PlayerAdded:Wait()
            task.wait(0.4)
            task.spawn(ask, "Bindable_during", "Invoke")
            task.spawn(ask, "Client_during", "InvokeClient", player)
            task.wait(0.6)
            for _, case in {{ "old", "new", "yields" }} do
                ask("Bindable_" .. case, "Invoke")
                ask("Client_" .. case, "InvokeClient", player)
            end
            "#
        ),
    );
    add_under(
        &server,
        locals,
        "LocalScript",
        "Asks",
        &format!(
            r#"{ASK}
            task.spawn(ask, "Server_during", "InvokeServer")
            task.wait(1)
            for _, case in {{ "old", "new", "yields" }} do
                ask("Server_" .. case, "InvokeServer")
            end
            for _, case in {{ "old", "new", "yields" }} do
                rs:SetAttribute("Render_" .. case, true)
            end
            "#
        ),
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let index = session.join("Player1", 1).unwrap();
    session.run_for(2.5);
    const GONE: &str = "false Script that implemented this callback has been destroyed while calling async callback";
    assert_eq!(
        lines(session.server()),
        [
            format!("Bindable_old {GONE}"),
            format!("Client_old {GONE}"),
            "Bindable_new true new".into(),
            "Client_new true new".into(),
            "Bindable_yields true new".into(),
            "Client_yields true new".into(),
        ]
    );
    assert_eq!(
        lines(session.client(index).unwrap()),
        [
            format!("Server_old {GONE}"),
            "Server_new true new".into(),
            "Server_yields true new".into(),
            "Render_new new".into(),
            "Render_yields new".into(),
        ]
    );
}
