use crate::tests::*;

#[test]
fn wait_and_task_ordering() {
    expect(
        r#"
        print("start")
        task.defer(function() print("deferred") end)
        task.spawn(function() print("spawned") end)
        delay(0.1, function() print("delayed") end)
        local dt = wait(0.05)
        print("waited", dt >= 0.05)
        local t = task.wait()
        print("task.wait", t >= 0)
        "#,
        20,
        &[
            "start",
            "spawned",
            "deferred",
            "waited true",
            "task.wait true",
            "delayed",
        ],
    );
}

#[test]
fn signals_fire_immediately() {
    expect(
        r#"
        local f = Instance.new("Folder")
        f.ChildAdded:Connect(function(c) print("added", c.Name) end)
        local conn = f.Changed:Connect(function(prop) print("changed", prop) end)
        f:GetPropertyChangedSignal("Name"):Connect(function() print("name now", f.Name) end)
        f.Name = "Stuff"
        conn:Disconnect()
        print(conn.Connected)
        f.Name = "Other"
        local v = Instance.new("IntValue")
        v.Changed:Connect(function(new) print("value", new) end)
        v.Value = 5
        v.Name = "ignored"
        Instance.new("Part").Parent = f
        local once = 0
        f.ChildRemoved:Once(function() once += 1 end)
        f:ClearAllChildren()
        print("once", once)
        "#,
        0,
        &[
            "changed Name",
            "name now Stuff",
            "false",
            "name now Other",
            "value 5",
            "added Part",
            "once 1",
        ],
    );
}

/// In Deferred mode, disconnecting drops the connection's invocations
/// still waiting to run, and leaves the threads waiting on timers.
#[test]
fn deferred_disconnect_drops_pending_invocations() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().signal_behavior = SignalBehavior::Deferred;
    rt.run_source(
        "Workspace.Script",
        r#"
        local b = Instance.new("BindableEvent")
        local conn = b.Event:Connect(function(n) print("fired", n) end)
        b.Event:Connect(function(n) print("kept", n) end)
        task.delay(0, function() print("waited") end)
        b:Fire(1)
        conn:Disconnect()
        "#,
        None,
    )
    .unwrap();
    for _ in 0..2 {
        step(&rt);
    }
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, ["kept 1", "waited"]);
}

#[test]
fn a_chain_of_deferred_work_stops_after_80_links() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().signal_behavior = SignalBehavior::Deferred;
    rt.run_source(
        "Workspace.Script",
        r#"
        local calls, fires, waited = 0, 0, 0
        local function again()
            calls += 1
            if calls < 300 then task.spawn(task.defer, again) end
        end
        task.defer(again)
        task.wait(0.1)
        local event = Instance.new("BindableEvent")
        event.Event:Connect(function()
            fires += 1
            if fires < 300 then event:Fire() end
        end)
        event:Fire()
        task.wait(0.1)
        local function paused()
            waited += 1
            if waited < 100 then
                task.wait()
                task.defer(paused)
            end
        end
        task.defer(paused)
        task.wait(3)
        print(calls, fires, waited)
        "#,
        None,
    )
    .unwrap();
    for _ in 0..240 {
        step(&rt);
    }
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        [
            "Maximum re-entrancy depth (80) exceeded calling task.defer",
            "Maximum event re-entrancy depth exceeded for 80",
            "80 80 100",
        ]
    );
}

/// Measured: a wait too long for a 32-bit float (`math.huge`, past about
/// 3.4e38, NaN) lasts one step; 1e20 really waits.
#[test]
fn waits_too_long_for_a_float_last_one_step() {
    let mut out = run(
        r#"
        task.spawn(function() wait(math.huge) print("wait huge") end)
        task.spawn(function() wait(0/0) print("wait nan") end)
        task.spawn(function() task.wait(math.huge) print("task.wait huge") end)
        task.spawn(function() task.wait(1e20) print("task.wait 1e20") end)
        delay(math.huge, function() print("delay huge") end)
        task.delay(3.5e38, function() print("task.delay 3.5e38") end)
        task.delay(3.4e38, function() print("task.delay 3.4e38") end)
        "#,
        10,
    );
    out.sort();
    assert_eq!(
        out,
        [
            "delay huge",
            "task.delay 3.5e38",
            "task.wait huge",
            "wait huge",
            "wait nan",
        ]
    );
}

#[test]
fn event_wait_resumes_with_arguments() {
    expect(
        r#"
        local b = Instance.new("BindableEvent")
        task.delay(0.1, function() b:Fire("hello", 42) end)
        local a, n = b.Event:Wait()
        print(a, n)
        "#,
        10,
        &["hello 42"],
    );
}

#[test]
fn wait_for_child() {
    expect(
        r#"
        task.delay(0.2, function()
            local p = Instance.new("Part")
            p.Name = "Late"
            p.Parent = workspace
        end)
        local p = workspace:WaitForChild("Late")
        print("got", p.Name)
        print(workspace:WaitForChild("Never", 0.1))
        "#,
        30,
        &["got Late", "nil"],
    );
}

#[test]
fn wait_for_child_finite_timeouts_resume_with_child_or_nil() {
    expect(
        r#"
        task.spawn(function()
            local p = workspace:WaitForChild("FiniteLate", 0.3)
            print("finite", p and p.Name)
        end)
        task.delay(0.2, function()
            local p = Instance.new("Part")
            p.Name = "FiniteLate"
            p.Parent = workspace
        end)
        task.spawn(function()
            local p = workspace:WaitForChild("FiniteNever", 0.1)
            print("timeout", p)
        end)
        "#,
        25,
        &["timeout nil", "finite FiniteLate"],
    );
}

#[test]
fn wait_for_child_warns() {
    let out = run(r#"workspace:WaitForChild("Missing")"#, 6 * 60);
    assert_eq!(
        out,
        ["WARN Infinite yield possible on 'Workspace:WaitForChild(\"Missing\")'"]
    );
}

#[test]
fn wait_for_child_infinite_timeout_waits_for_late_child() {
    expect(
        r#"
        task.spawn(function()
            print("waiting")
            local p = workspace:WaitForChild("LateInf", math.huge)
            print("resumed", p and p.Name)
        end)
        task.delay(0.2, function()
            print("adding")
            local part = Instance.new("Part")
            part.Name = "LateInf"
            part.Parent = workspace
        end)
        "#,
        20,
        &["waiting", "adding", "resumed LateInf"],
    );
}

#[test]
fn wait_for_child_infinite_timeout_does_not_resume_early_or_twice() {
    expect(
        r#"
        local resumes = 0
        task.spawn(function()
            local p = workspace:WaitForChild("Match", math.huge)
            resumes += 1
            print("resumed", resumes, p and p.Name)
        end)
        task.delay(0.1, function()
            local other = Instance.new("Part")
            other.Name = "Unrelated"
            other.Parent = workspace
            print("unrelated")
        end)
        task.delay(0.2, function()
            local a = Instance.new("Part")
            a.Name = "Match"
            a.Parent = workspace
            local b = Instance.new("Part")
            b.Name = "Match"
            b.Parent = workspace
            print("added")
        end)
        task.delay(0.3, function()
            local c = Instance.new("Part")
            c.Name = "Match"
            c.Parent = workspace
            print("count", resumes)
        end)
        "#,
        30,
        &["unrelated", "resumed 1 Match", "added", "count 1"],
    );
}

#[test]
fn task_argument_errors_read_as_in_studio() {
    expect(
        r#"
        local event = Instance.new("BindableEvent").Event
        for _, call in {
            function() task.spawn() end,
            function() task.spawn(1) end,
            function() task.defer(nil) end,
            function() task.delay(1) end,
            function() task.cancel() end,
            function() task.cancel(coroutine.running()) end,
            function() event.Connect(function() end) end,
        } do
            local _, message = pcall(call)
            print((string.gsub(message, "^[^%s]+:%d+: ", "")))
        end
        "#,
        1,
        &[
            "invalid argument #1 to 'spawn' (function or thread expected)",
            "invalid argument #1 to 'spawn' (function or thread expected)",
            "invalid argument #1 to 'defer' (function or thread expected)",
            "invalid argument #2 to 'delay' (function or thread expected)",
            "missing argument #1 to 'cancel' (thread expected)",
            "cannot cancel thread",
            "invalid argument #1 to 'Connect' (RBXScriptSignal expected, got function)",
        ],
    );
}

/// Confirmed (creator-docs task.cancel): cancelling a scheduled thread
/// closes it, so it never runs and reads dead.
#[test]
fn cancelling_scheduled_threads_closes_them() {
    expect(
        r#"
        local a = task.defer(function() print("deferred ran") end)
        local b = task.delay(0.1, function() print("delayed ran") end)
        task.cancel(a)
        task.cancel(b)
        print(coroutine.status(a), coroutine.status(b))
        task.wait(0.2)
        print("done")
        "#,
        20,
        &["dead dead", "done"],
    );
}

/// A coroutine that yields through task.wait is resumed by the scheduler
/// and finishes, like a script thread.
#[test]
fn nested_coroutine_yield_resumes() {
    expect(
        r#"
        local co = coroutine.create(function()
            print("co start")
            task.wait(0.1)
            print("co end")
        end)
        local ok = coroutine.resume(co)
        print("resumed", ok, coroutine.status(co))
        task.wait(0.2)
        print("later", coroutine.status(co))
        "#,
        30,
        &["co start", "resumed true suspended", "co end", "later dead"],
    );
}

/// The deferred queue is FIFO, including work deferred while draining.
#[test]
fn deferred_queue_is_fifo_across_nested_defers() {
    expect(
        r#"
        task.defer(function()
            print("d1")
            task.defer(function() print("d3") end)
            print("d2")
        end)
        task.defer(function() print("d4") end)
        print("main")
        task.wait(0)
        "#,
        2,
        &["main", "d1", "d2", "d4", "d3"],
    );
}

/// A deferred job that yields lets the rest of the queue run first.
#[test]
fn yielding_deferred_job_does_not_block_the_queue() {
    expect(
        r#"
        task.defer(function()
            task.wait(0.1)
            print("first after wait")
        end)
        task.defer(function() print("second") end)
        task.wait(0.2)
        print("main after wait")
        "#,
        20,
        &["second", "first after wait", "main after wait"],
    );
}

/// Resuming a waiting thread by `task.defer` ends its wait: the timer it
/// was waiting on must not resume it again and cut its following waits
/// short.
#[test]
fn resuming_a_waiting_thread_ends_its_wait() {
    expect(
        r#"
        local start = time()
        local thread = task.spawn(function()
            task.wait(0.05)
            print("A", time() - start < 0.02)
            task.wait(0.05)
            print("B", time() - start > 0.04)
            task.wait(0.05)
            print("C", time() - start > 0.09)
        end)
        task.defer(thread)
        task.wait(0.2)
        print("end", time() - start > 0.19)
        "#,
        30,
        &["A true", "B true", "C true", "end true"],
    );
}

#[test]
fn a_connection_cut_during_a_firing_does_not_run_in_it() {
    expect(
        r#"
        local function case(name, body)
            local event, out = Instance.new("BindableEvent"), { name }
            local function note(text)
                return function()
                    table.insert(out, text)
                end
            end
            body(event, note)
            event:Fire()
            event:Fire()
            print(table.concat(out, " "))
        end
        case("disconnected", function(event, note)
            local once = event.Event:Once(note("once"))
            local plain = event.Event:Connect(note("plain"))
            event.Event:Connect(function()
                note("cutter")()
                once:Disconnect()
                plain:Disconnect()
            end)
        end)
        case("destroyed", function(event, note)
            task.spawn(function()
                event.Event:Wait()
                note("waiter")()
            end)
            event.Event:Connect(note("older"))
            event.Event:Connect(function()
                note("destroyer")()
                event:Destroy()
            end)
        end)
        case("once", function(event, note)
            event.Event:Once(note("once"))
            event.Event:Connect(note("plain"))
        end)
        "#,
        1,
        &[
            "disconnected cutter cutter",
            "destroyed destroyer",
            "once plain once plain",
        ],
    );
}

#[test]
fn immediate_nesting_is_limited_per_connection() {
    let out = run(
        r#"
        local same = Instance.new("BindableEvent")
        local n = 0
        same.Event:Connect(function() n += 1 same:Fire() end)
        same:Fire()
        local first = n
        n = 0
        same:Fire()
        print("same", first, n)

        local chain = {}
        for i = 1, 128 do chain[i] = Instance.new("BindableEvent") end
        n = 0
        for i, event in chain do
            event.Event:Connect(function()
                n += 1
                if chain[i + 1] then chain[i + 1]:Fire() end
            end)
        end
        chain[1]:Fire()
        print("distinct", n)

        local once = Instance.new("BindableEvent")
        n = 0
        local function again()
            n += 1
            if n < 18 then once.Event:Once(again) once:Fire() end
        end
        once.Event:Once(again)
        once:Fire()
        print("reconnect", n)

        local two = Instance.new("BindableEvent")
        local a, b = 0, 0
        two.Event:Connect(function(i)
            if i % 2 == 0 and i < 18 then a += 1 two:Fire(i + 1) end
        end)
        two.Event:Connect(function(i)
            if i % 2 == 1 and i < 18 then b += 1 two:Fire(i + 1) end
        end)
        two:Fire(0)
        print("alternating", a, b)

        local swap = Instance.new("BindableEvent")
        local link
        n = 0
        local function turn()
            n += 1
            if n == 3 then
                link:Disconnect()
                link = swap.Event:Connect(turn)
            end
            swap:Fire()
        end
        link = swap.Event:Connect(turn)
        swap:Fire()
        print("replaced", n)

        local held = Instance.new("BindableEvent")
        n = 0
        held.Event:Connect(function() n += 1 task.wait() end)
        for _ = 1, 20 do held:Fire() end
        print("yielding", n)

        local hostile = Instance.new("BindableEvent")
        n = 0
        local function forever()
            n += 1
            hostile.Event:Once(forever)
            hostile:Fire()
        end
        hostile.Event:Once(forever)
        hostile:Fire()
        print("endless", n >= 128)
        "#,
        2,
    );
    let printed: Vec<&str> = (out.iter().map(String::as_str))
        .filter(|line| !line.starts_with("Maximum") && !line.starts_with("ERR "))
        .collect();
    assert_eq!(
        printed,
        [
            "same 6 6",
            "distinct 128",
            "reconnect 18",
            "alternating 6 6",
            "replaced 9",
            "yielding 20",
            "endless true",
        ]
    );
}

#[test]
fn immediate_fan_out_stops_at_the_script_timeout() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.set_script_timeout(std::time::Duration::from_millis(200));
    rt.run_source(
        "Workspace.Script",
        r#"
        local wide = Instance.new("BindableEvent")
        for _ = 1, 4 do
            wide.Event:Connect(function() wide:Fire() end)
        end
        local rest = Instance.new("BindableEvent")
        rest.Name = "Rest"
        rest.Parent = workspace
        local fanned = false
        rest.Event:Once(function() print("once") end)
        rest.Event:Connect(function() print("listener") end)
        rest.Event:Connect(function()
            if not fanned then fanned = true wide:Fire() end
        end)
        rest:Fire()
        "#,
        None,
    )
    .unwrap();
    let log = rt.take_log();
    assert!(
        log.iter()
            .any(|entry| entry.message.contains("Script timeout"))
    );
    assert!(!log.iter().any(|entry| entry.message == "once"));
    rt.run_source(
        "Workspace.Later",
        "workspace.Rest:Fire() workspace.Rest:Fire()",
        None,
    )
    .unwrap();
    let mut later: Vec<String> = (rt.take_log().into_iter())
        .map(|entry| entry.message)
        .collect();
    later.sort();
    assert_eq!(later, ["listener", "listener", "once"]);
}
