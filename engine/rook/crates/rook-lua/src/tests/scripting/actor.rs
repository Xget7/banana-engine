use crate::tests::*;

/// Build a runtime with a Script parented under an Actor in Workspace, as
/// `Actor` methods require the caller to be a descendant of the Actor.
fn actor_runtime(source: &str) -> Runtime {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let ws = rt.world_mut().dom.get_service("Workspace").unwrap();
    let actor = rt.world_mut().dom.create_by_name("Actor").unwrap();
    rt.world_mut().dom.set_parent(actor, Some(ws)).unwrap();
    let script = rt.world_mut().dom.create_by_name("Script").unwrap();
    rt.world_mut().dom.set_parent(script, Some(actor)).unwrap();
    rt.world_mut()
        .dom
        .set_property_by_name(script, "Source", rook_types::Value::String(source.into()))
        .unwrap();
    assert!(rt.run_script(script));
    rt
}

fn log_of(rt: &Runtime) -> Vec<String> {
    rt.take_log().into_iter().map(|e| e.message).collect()
}

/// Actor messaging before this slice reported all three members as not
/// implemented and Instance:GetActor always returned nil.
#[test]
fn actor_messages_deliver_serially_and_parallel_with_async_order() {
    let rt = actor_runtime(
        r##"
        local actor = script:GetActor()
        print("actor", actor == script.Parent, typeof(actor))
        local log = {}
        local c1 = actor:BindToMessage("Greeting", function(msg, n)
            log[#log + 1] = msg
            print("serial", msg, n)
        end)
        local c2 = actor:BindToMessageParallel("Greeting", function(msg)
            print("parallel", msg)
        end)
        local c3 = actor:BindToMessage("Other", function(...)
            print("other", select("#", ...))
        end)
        print("connected", c1.Connected, c2.Connected, c3.Connected, typeof(c1))
        actor:SendMessage("Greeting", "Hello", 7)
        actor:SendMessage("Other")
        actor:SendMessage("Silent", "ignored")
        print("after send", #log)
        task.wait()
        print("after wait", #log)
        c1:Disconnect()
        actor:SendMessage("Greeting", "Second")
        task.wait()
        print("after disconnect", #log, c1.Connected, c2.Connected)
        "##,
    );
    // The script ran to its first task.wait; draining the initial deferred
    // queue delivered the messages queued by the script.
    let first = log_of(&rt);
    assert_eq!(
        first,
        [
            "actor true Instance",
            "connected true true true RBXScriptConnection",
            "after send 0",
            "serial Hello 7",
            "parallel Hello",
            "other 0",
        ]
    );
    step(&rt);
    let second = log_of(&rt);
    assert_eq!(second, ["after wait 1", "parallel Second"]);
    step(&rt);
    let third = log_of(&rt);
    assert_eq!(third, ["after disconnect 1 false true"]);
}

/// Message arguments are copied at send time, separately for each binding,
/// and the sender resumes before deliveries may mutate its own tables.
#[test]
fn actor_message_arguments_are_copied_per_binding() {
    let rt = actor_runtime(
        r#"
        local actor = script:GetActor()
        local shared = {value = 1}
        actor:BindToMessage("Copy", function(t)
            print("one", t.value)
            t.value = 10
        end)
        actor:BindToMessageParallel("Copy", function(t)
            print("two", t.value)
        end)
        actor:SendMessage("Copy", shared)
        task.wait()
        print("sender", shared.value)
        "#,
    );
    assert_eq!(log_of(&rt), ["one 1", "two 1"]);
    step(&rt);
    assert_eq!(log_of(&rt), ["sender 1"]);
}

/// `Instance:GetActor` returns the Actor itself or its closest ancestor.
#[test]
fn get_actor_finds_actor_and_nearest_ancestor() {
    expect(
        r#"
        local part = Instance.new("Part")
        local folder = Instance.new("Folder")
        local actor = Instance.new("Actor")
        actor.Parent = workspace
        print(part:GetActor(), folder:GetActor(), actor:GetActor() == actor)
        part.Parent = folder
        print(part:GetActor())
        folder.Parent = actor
        print(folder:GetActor() == actor, part:GetActor() == actor)
        folder:Destroy()
        print(part:GetActor() == actor, actor:GetActor() == actor)
        "#,
        0,
        &["nil nil true", "nil", "true true", "false true"],
    );
}

/// Binding and sending validate arguments, reject scripts outside the
/// Actor's own subtree, and refuse functions or cyclic tables in messages.
#[test]
fn actor_argument_and_access_errors() {
    let rt = actor_runtime(
        r#"
        local actor = script:GetActor()
        local other = Instance.new("Actor")
        other.Parent = workspace
        local function try(label, f)
            local ok, err = pcall(f)
            print(label, ok, err)
        end
        try("missing topic", function() actor:BindToMessage() end)
        try("bad topic", function() actor:BindToMessage({}, function() end) end)
        try("missing fn", function() actor:BindToMessage("T") end)
        try("bad fn", function() actor:BindToMessage("T", 5) end)
        try("wrong actor", function() other:BindToMessage("T", function() end) end)
        try("parallel missing topic", function() actor:BindToMessageParallel() end)
        try("parallel bad fn", function() actor:BindToMessageParallel("T", "x") end)
        try("send missing topic", function() actor:SendMessage() end)
        try("send bad topic", function() actor:SendMessage({}) end)
        try("send function", function() actor:SendMessage("T", function() end) end)
        try("send nested function", function() actor:SendMessage("T", {f = function() end}) end)
        local cyclic = {}
        cyclic.self = cyclic
        try("send cyclic", function() actor:SendMessage("T", cyclic) end)
        "#,
    );
    let out = log_of(&rt);
    assert_eq!(
        out,
        [
            "missing topic false Argument 1 missing or nil",
            "bad topic false invalid argument #1 to 'BindToMessage' (string expected, got table)",
            "missing fn false Argument 2 missing or nil",
            "bad fn false invalid argument #2 to 'BindToMessage' (function expected, got number)",
            "wrong actor false Actor:BindToMessage can only be called by a script descended from that Actor",
            "parallel missing topic false Argument 1 missing or nil",
            "parallel bad fn false invalid argument #2 to 'BindToMessageParallel' (function expected, got string)",
            "send missing topic false Argument 1 missing or nil",
            "send bad topic false invalid argument #1 to 'SendMessage' (string expected, got table)",
            "send function false Functions cannot be sent in Actor messages",
            "send nested function false Functions cannot be sent in Actor messages",
            "send cyclic false tables cannot be cyclic",
        ]
    );
}

/// Scripts outside every Actor cannot bind messages.
#[test]
fn actor_binding_requires_an_actor_script() {
    expect(
        r#"
        local actor = Instance.new("Actor")
        actor.Parent = workspace
        local ok, err = pcall(function()
            actor:BindToMessage("T", function() end)
        end)
        print(ok, err)
        local ok2, err2 = pcall(function()
            actor:BindToMessageParallel("T", function() end)
        end)
        print(ok2, err2)
        "#,
        0,
        &[
            "false Actor:BindToMessage can only be called by a script descended from that Actor",
            "false Actor:BindToMessageParallel can only be called by a script descended from that Actor",
        ],
    );
}

/// Disconnecting one binding stops it alone; destroying the Actor stops
/// bindings and drops messages still queued for it.
#[test]
fn actor_cleanup_on_disconnect_and_destroy() {
    let rt = actor_runtime(
        r#"
        local actor = script:GetActor()
        actor:BindToMessage("Ping", function()
            print("delivered")
        end)
        "#,
    );
    // The script finished. Bindings stay alive; sending from another script
    // queues work drained after that script runs.
    rt.run_source(
        "Workspace.Sender",
        r#"
        local actor = workspace:FindFirstChildOfClass("Actor")
        actor:SendMessage("Ping")
        print("queued")
        "#,
        None,
    )
    .unwrap();
    assert_eq!(log_of(&rt), ["queued", "delivered"]);

    // Destroying the Actor stops its binding immediately and suppresses a
    // message sent just before the destruction is dispatched.
    rt.run_source(
        "Workspace.Sender",
        r#"
        local actor = workspace:FindFirstChildOfClass("Actor")
        actor:SendMessage("Ping")
        actor:Destroy()
        print("destroyed")
        "#,
        None,
    )
    .unwrap();
    assert_eq!(log_of(&rt), ["destroyed"]);
}
