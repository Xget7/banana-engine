use crate::tests::*;

const RESUME_PHASE: &str = include_str!("frame_order/resume_phase.luau");
const RESUME_ORDER: &str = include_str!("frame_order/resume_order.luau");
const MESSAGE_PHASE: &str = include_str!("frame_order/message_phase.luau");
const SCRIPT_START: &str = include_str!("frame_order/script_start.luau");
const SCRIPT_ORDER: &str = include_str!("frame_order/script_order.luau");
const SCRIPT_EVENTS: &str = include_str!("frame_order/script_events.luau");
const HISTORY_TIMING: &str = include_str!("frame_order/history_timing.luau");

fn collected(probe: &str) -> String {
    format!(
        r#"
        local rows = {{}}
        local function log(...)
            local parts = table.pack(...)
            for i = 1, parts.n do parts[i] = tostring(parts[i]) end
            table.insert(rows, table.concat(parts, " "))
        end
        {probe}
        for _, row in rows do print("row " .. row) end
        "#
    )
}

fn rows(log: &[String]) -> Vec<String> {
    log.iter()
        .filter_map(|line| line.strip_prefix("row "))
        .map(|row| row.trim_end().to_owned())
        .collect()
}

fn on_server(probe: &str) -> Vec<String> {
    let mut server = Server::new(&Options::default()).unwrap();
    add_script(&server, "ServerScriptService", "Script", &collected(probe));
    server.start();
    server.run_for(10.0);
    rows(&lines(&server))
}

fn on_client(probe: &str) -> Vec<String> {
    let server = Server::new(&Options::default()).unwrap();
    add_local_script(&server, "LocalScript", &collected(probe));
    let mut session = Session::new(server, Options::default());
    session.server_mut().start();
    let index = session.join("Player1", 1).unwrap();
    for _ in 0..600 {
        session.step();
    }
    rows(&lines(session.client(index).unwrap()))
}

fn studio(trace: &str) -> Vec<&str> {
    trace.lines().skip(1).collect()
}

#[test]
fn server_threads_resume_where_studio_resumes_them() {
    assert_eq!(
        on_server(RESUME_PHASE),
        studio(include_str!("frame_order/resume_phase_server.txt"))
    );
}

#[test]
fn client_threads_resume_where_studio_resumes_them() {
    assert_eq!(
        on_client(RESUME_PHASE),
        studio(include_str!("frame_order/resume_phase_client.txt"))
    );
}

#[test]
fn threads_due_together_all_resume_before_their_deferred_work() {
    assert_eq!(
        on_server(RESUME_ORDER),
        studio(include_str!("frame_order/resume_order_server.txt"))
    );
    assert_eq!(
        on_client(RESUME_ORDER),
        studio(include_str!("frame_order/resume_order_client.txt"))
    );
}

// Legacy threads are left out: Studio delivers their messages at once in some
// frames and after Heartbeat in others.
#[test]
fn messages_arrive_after_heartbeat_and_after_the_render_signals() {
    assert_eq!(
        on_server(MESSAGE_PHASE),
        studio(include_str!("frame_order/message_phase_server.txt"))
    );
    assert_eq!(
        on_client(MESSAGE_PHASE),
        studio(include_str!("frame_order/message_phase_client.txt"))
    );
}

#[test]
fn messages_reach_handlers_and_history_when_studio_delivers_them() {
    let expected = studio(include_str!("frame_order/history_timing.txt"));
    assert_eq!(on_server(HISTORY_TIMING), expected);
    assert_eq!(on_client(HISTORY_TIMING), expected);
}

// A script started from a legacy thread is left out: Studio varies there too.
#[test]
fn a_new_script_reads_its_first_message_when_studio_does() {
    assert_eq!(
        on_server(SCRIPT_START),
        studio(include_str!("frame_order/script_start_server.txt"))
    );
    assert_eq!(
        on_client(SCRIPT_START),
        studio(include_str!("frame_order/script_start_client.txt"))
    );
}

#[test]
fn scripts_start_inside_the_change_that_makes_them_runnable() {
    let expected = studio(include_str!("frame_order/script_order.txt"));
    assert_eq!(on_server(SCRIPT_ORDER), expected);
    assert_eq!(on_client(SCRIPT_ORDER), expected);
}

#[test]
fn scripts_start_among_the_signals() {
    let expected = studio(include_str!("frame_order/script_events.txt"));
    assert_eq!(on_server(SCRIPT_EVENTS), expected);
    assert_eq!(on_client(SCRIPT_EVENTS), expected);
}

#[test]
fn the_game_clock_signals_its_changes_on_the_server() {
    let rows = on_server(
        r#"local heard = {}
        workspace:GetPropertyChangedSignal("DistributedGameTime"):Connect(function() heard.property = true end)
        workspace.Changed:Connect(function(name) if name == "DistributedGameTime" then heard.changed = true end end)
        game.ItemChanged:Connect(function(item, name)
            if item == workspace and name == "DistributedGameTime" then heard.item = true end
        end)
        task.wait(1)
        log(heard.property, heard.changed, heard.item)"#,
    );
    assert_eq!(rows, ["true true true"]);
}
