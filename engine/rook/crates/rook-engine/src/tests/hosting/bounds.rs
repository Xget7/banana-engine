use rook_lua::{NetValue, RemoteKind, RemoteMessage};

use super::hostile::{find, fire, host, step};
use super::*;
use crate::session::host::{ServerHost, ToClient, ToServer};

fn nested(depth: usize) -> NetValue {
    (0..depth).fold(NetValue::Bool(true), |inside, _| {
        NetValue::Table(vec![(NetValue::Number(1.0), inside)])
    })
}

fn said_after(message: NetValue) -> usize {
    let mut host = host();
    let event = find(&host, "ReplicatedStorage", "Event");
    host.deliver(0, fire(event, vec![message]));
    assert!(host.is_connected(0));
    lines(host.server())
        .iter()
        .filter(|l| l.starts_with("event"))
        .count()
}

#[test]
fn a_message_nested_too_deep_is_refused() {
    assert_eq!(said_after(nested(60)), 1);
    assert_eq!(said_after(nested(65)), 0);
    assert_eq!(said_after(nested(2000)), 0);
}

#[test]
fn a_message_too_large_is_refused() {
    let text = |bytes: usize| NetValue::Buffer(vec![7; bytes]);
    assert_eq!(said_after(text(1 << 20)), 1);
    assert_eq!(said_after(text(5 << 20)), 0);
    let many = |entries: usize| {
        NetValue::Table(
            (1..=entries)
                .map(|i| (NetValue::Number(i as f64), NetValue::Bool(true)))
                .collect(),
        )
    };
    assert_eq!(said_after(many(10_000)), 1);
    assert_eq!(said_after(many(1_000_000)), 0);
}

fn numbers(lines: &[String], prefix: &str) -> Vec<usize> {
    (lines.iter())
        .filter_map(|l| l.strip_prefix(prefix)?.trim().parse().ok())
        .collect()
}

#[test]
fn events_over_the_rate_come_later_and_in_order() {
    let mut host = host();
    let event = find(&host, "ReplicatedStorage", "Event");
    for i in 0..1200 {
        host.deliver(0, fire(event, vec![NetValue::Number(f64::from(i))]));
    }
    host.deliver(1, fire(event, vec![NetValue::Number(1.0)]));
    let at_once = lines(host.server());
    assert_eq!(numbers(&at_once, "event A "), Vec::from_iter(0..500));
    assert_eq!(numbers(&at_once, "event B "), [1], "B pays for A");
    let mut later = Vec::new();
    for _ in 0..30 {
        step(&mut host);
        later.extend(numbers(&lines(host.server()), "event A "));
    }
    assert!((230..=270).contains(&later.len()), "{}", later.len());
    for _ in 0..90 {
        step(&mut host);
        later.extend(numbers(&lines(host.server()), "event A "));
    }
    assert_eq!(later, Vec::from_iter(500..1200));
}

#[test]
fn unreliable_events_over_the_rate_or_a_thousand_bytes_are_dropped() {
    let mut host = host();
    let fast = find(&host, "ReplicatedStorage", "Fast");
    let event = find(&host, "ReplicatedStorage", "Event");
    host.deliver(0, fire(fast, vec![NetValue::String(vec![b'a'; 900])]));
    host.deliver(0, fire(fast, vec![NetValue::String(vec![b'a'; 1100])]));
    assert_eq!(lines(host.server()).len(), 1);
    for i in 0..700 {
        host.deliver(0, fire(fast, vec![NetValue::Number(f64::from(i))]));
    }
    host.deliver(0, fire(event, vec![NetValue::Number(1.0)]));
    for _ in 0..90 {
        step(&mut host);
    }
    let said = lines(host.server());
    assert_eq!(numbers(&said, "fast "), Vec::from_iter(0..499));
    assert_eq!(numbers(&said, "event A "), [1], "the types share no limit");
}

const LATE: &str = "local n = 0
    game:GetService('ReplicatedStorage').Unheard.OnServerEvent:Connect(function(player, i)
        n += 1
        print('late', i)
    end)";

#[test]
fn events_wait_in_order_for_a_handler() {
    let mut host = host();
    let unheard = find(&host, "ReplicatedStorage", "Unheard");
    for i in 0..20 {
        host.deliver(0, fire(unheard, vec![NetValue::Number(f64::from(i))]));
    }
    step(&mut host);
    host.server().run_extra_script(LATE).unwrap();
    step(&mut host);
    assert_eq!(
        numbers(&lines(host.server()), "late "),
        Vec::from_iter(0..20)
    );
}

#[test]
fn events_nobody_hears_stop_piling_up() {
    let mut host = host();
    let unheard = find(&host, "ReplicatedStorage", "Unheard");
    let mut said = Vec::new();
    for i in 0..5000 {
        host.deliver(0, fire(unheard, vec![NetValue::Number(f64::from(i))]));
        if i % 100 == 0 {
            step(&mut host);
            said.extend(lines(host.server()));
        }
    }
    for _ in 0..600 {
        step(&mut host);
    }
    said.extend(lines(host.server()));
    assert!(
        (said.iter()).any(|l| l.contains("Remote event invocation discarded")),
        "{said:?}"
    );
    assert!(said.len() < 20, "{} lines", said.len());
    host.server().run_extra_script(LATE).unwrap();
    for _ in 0..600 {
        step(&mut host);
    }
    let kept = numbers(&lines(host.server()), "late ");
    assert!(!kept.is_empty() && kept.len() < 5000, "{}", kept.len());
    assert_eq!(kept, Vec::from_iter(0..kept.len()));
}

/// The processor time of this thread, which other work on the machine does not
/// add to. Without `/proc` it is the clock on the wall.
fn thread_time() -> Duration {
    static START: std::sync::LazyLock<std::time::Instant> =
        std::sync::LazyLock::new(std::time::Instant::now);
    std::fs::read_to_string("/proc/thread-self/schedstat")
        .ok()
        .and_then(|stat| stat.split(' ').next()?.parse().ok())
        .map_or_else(|| START.elapsed(), Duration::from_nanos)
}

fn stopped(source: &str, options: &Options) -> (Vec<String>, Duration) {
    let started = thread_time();
    let mut server = Server::new(options).unwrap();
    add_script(&server, "ServerScriptService", "Hostile", source);
    server.start();
    server.run_for(0.1);
    (lines(&server), thread_time() - started)
}

fn brief() -> Options {
    Options {
        script_timeout: Duration::from_millis(100),
        ..Options::default()
    }
}

#[test]
fn a_script_that_catches_its_timeout_is_stopped_all_the_same() {
    for source in [
        "pcall(function() while true do end end)",
        "xpcall(function() while true do end end, function() while true do end end)",
        "coroutine.resume(coroutine.create(function() while true do end end))",
        "for _ = 1, 1e9 do pcall(function() while true do end end) end",
        "task.spawn(function() while true do end end)",
        "error(setmetatable({}, { __tostring = function() while true do end end }))",
    ] {
        let (said, took) = stopped(
            &format!(
                "local ends = os.clock() + 3
                 local clock = os.clock
                 local function spin() while clock() < ends do end end
                 {}
                 spin()
                 print('went on')",
                source.replace("while true do end", "spin()")
            ),
            &brief(),
        );
        assert!(!said.iter().any(|l| l == "went on"), "{source}: {said:?}");
        assert!(took < Duration::from_millis(2500), "{source}: {took:?}");
    }
}

#[test]
fn a_stopped_script_leaves_the_others_running() {
    let (said, _) = stopped(
        r#"
        local event = Instance.new("BindableEvent")
        event.Event:Connect(function() while true do end end)
        event.Event:Connect(function() print("second handler") end)
        task.defer(function() while true do end end)
        task.defer(function() print("deferred") end)
        task.delay(0.05, function() print("later") end)
        event:Fire()
        "#,
        &brief(),
    );
    for wanted in ["second handler", "deferred", "later"] {
        assert!(said.iter().any(|l| l == wanted), "{wanted}: {said:#?}");
    }
    assert!(said.iter().any(|l| l.contains("Script timeout")));
}

#[test]
fn an_invoke_whose_callback_never_ends_is_answered_with_the_error() {
    let options = brief();
    let mut host = super::hostile::host_with(
        "local ask = Instance.new('RemoteFunction', game:GetService('ReplicatedStorage'))
        ask.Name = 'Ask'
        ask.OnServerInvoke = function() while true do end end",
        &options,
    );
    let ask = find(&host, "ReplicatedStorage", "Ask");
    host.deliver(
        0,
        ToServer::Remote(RemoteMessage {
            remote: Some(ask),
            kind: RemoteKind::InvokeServer { call: 5 },
            args: Vec::new(),
        }),
    );
    let answer = format!("{:?}", step(&mut host));
    assert!(answer.contains("Reply { call: 5, ok: false }"), "{answer}");
}

#[test]
fn large_allocations_stop_at_the_memory_limit() {
    let options = Options {
        memory_limit: 64 << 20,
        ..Options::default()
    };
    for source in [
        "string.rep(string.char(64 + i), 2 ^ 25)",
        "table.create(2 ^ 21, 0)",
        "buffer.create(2 ^ 25)",
        "select(2, pcall(string.rep, string.char(64 + i), 2 ^ 25))",
    ] {
        let (said, _) = stopped(
            &format!(
                "kept = {{}}
                 for i = 1, 20 do
                     kept[i] = {source}
                     print('holds', i)
                 end"
            ),
            &options,
        );
        let held = said.iter().filter(|l| l.starts_with("holds")).count();
        assert!((1..=3).contains(&held), "{source}: {held} of 32 MB");
        assert!(said.iter().any(|l| l.contains("not enough memory")));
    }
}

#[test]
fn a_server_goes_on_after_a_script_ran_out_of_memory() {
    let options = Options {
        memory_limit: 64 << 20,
        ..Options::default()
    };
    let (said, _) = stopped(
        "task.spawn(function()
            local kept = {}
            while true do kept[#kept + 1] = string.rep('a', 2 ^ 22) .. #kept end
        end)
        task.delay(0.05, function()
            local total = 0
            for i = 1, 1e5 do total += #{ i } end
            print('later', total)
        end)",
        &options,
    );
    assert!(said.iter().any(|l| l.contains("not enough memory")));
    assert!(said.iter().any(|l| l == "later 100000"), "{said:?}");
}

const SHARED: &str = "local t = {}
    for i = 1, 60 do t = { t, t } end";

#[test]
fn a_table_that_holds_itself_many_times_over_is_not_unfolded_without_end() {
    for call in [
        "local e = Instance.new('RemoteEvent', workspace) e:FireAllClients(t)",
        "local d = game:GetService('DataStoreService'):GetDataStore('D') d:SetAsync('k', t)",
        "game:GetService('HttpService'):JSONEncode(t)",
        "local b = Instance.new('BindableEvent') b.Event:Connect(print) b:Fire(t)",
        "local m = game:GetService('MemoryStoreService'):GetSortedMap('M') m:SetAsync('k', t, 60)",
        "game:GetService('MessagingService'):PublishAsync('topic', t)",
    ] {
        let (said, took) = stopped(&format!("{SHARED}\n{call}\nprint('went on')"), &brief());
        assert!(took < Duration::from_secs(2), "{call}: {took:?}");
        assert!(!said.iter().any(|l| l == "went on"), "{call}: {said:?}");
    }
}

#[test]
fn a_pattern_that_backtracks_without_end_is_stopped() {
    let (said, took) = stopped(
        "string.find(string.rep('a', 200000), string.rep('a*', 30) .. 'b') print('went on')",
        &brief(),
    );
    assert!(
        said.iter().any(|l| l.contains("Script timeout")),
        "{said:?}"
    );
    assert!(took < Duration::from_secs(2), "{took:?}");
}

#[test]
fn the_limits_follow_the_options() {
    let mut options = Options::default();
    options.network.requests_per_second = 60;
    options.network.waiting_messages = 5;
    options.network.unreliable_bytes = 100;
    let mut host = super::hostile::host_with(super::hostile::SERVER, &options);
    let event = find(&host, "ReplicatedStorage", "Event");
    let fast = find(&host, "ReplicatedStorage", "Fast");
    for _ in 0..60 {
        step(&mut host);
    }
    for i in 0..100 {
        host.deliver(0, fire(event, vec![NetValue::Number(f64::from(i))]));
    }
    host.deliver(0, fire(fast, vec![NetValue::String(vec![b'a'; 200])]));
    let mut said = lines(host.server());
    for _ in 0..30 {
        step(&mut host);
        said.extend(lines(host.server()));
    }
    assert_eq!(numbers(&said, "event A "), Vec::from_iter(0..65));
    let told = |l: &&String| l.contains("Remote event invocation discarded");
    assert_eq!(said.iter().filter(told).count(), 1, "{said:?}");
    assert_eq!(said.len(), 66, "{said:?}");
}

#[test]
fn a_flood_of_messages_costs_a_bounded_time() {
    let mut host = super::hostile::host_with(
        "local event = Instance.new('RemoteEvent')
        event.Name = 'Event'
        event.Parent = game:GetService('ReplicatedStorage')
        event.OnServerEvent:Connect(function(_, n)
            for i = 1, 1000 do n += i end
        end)",
        &Options::default(),
    );
    let event = find(&host, "ReplicatedStorage", "Event");
    let mut worst = Duration::ZERO;
    for _ in 0..30 {
        let started = thread_time();
        for i in 0..5000 {
            host.deliver(0, fire(event, vec![NetValue::Number(f64::from(i))]));
        }
        step(&mut host);
        worst = worst.max(thread_time() - started);
        lines(host.server());
    }
    println!("the slowest frame took {worst:?}");
    assert!(worst < Duration::from_millis(500), "{worst:?}");
}

#[test]
fn a_script_cant_fill_the_frame_or_the_log_without_end() {
    let mut host = super::hostile::host_with(
        "local event = Instance.new('RemoteEvent', game:GetService('ReplicatedStorage'))
        task.delay(0.1, function()
            local big, sent = string.rep('a', 2 ^ 20), 0
            local ok, why
            repeat
                ok, why = pcall(event.FireAllClients, event, big)
                if ok then sent += 1 end
            until not ok or sent == 200
            print('sent', sent, why)
        end)
        task.delay(0.2, function()
            for i = 1, 200 do print(string.rep('b', 2 ^ 20)) end
        end)",
        &Options::default(),
    );
    let mut said = Vec::new();
    for _ in 0..30 {
        step(&mut host);
    }
    said.extend(lines(host.server()));
    let sent = said.iter().find(|l| l.starts_with("sent")).unwrap();
    assert!(sent.starts_with("sent 63 "), "{sent}");
    assert!(sent.contains("Too much remote data in one frame"), "{sent}");
    let printed: usize = said.iter().map(String::len).sum();
    assert!((60 << 20..=65 << 20).contains(&printed), "{printed} bytes");
    assert!(lines(host.server()).is_empty());
    host.server().run_extra_script("print('goes on')").unwrap();
    assert_eq!(lines(host.server()), ["goes on"]);
}

#[test]
fn waiting_bytes_hold_messages_back_apart_from_their_number() {
    for (rate, bytes, kept) in [
        (500, 16 << 20, 30..=30),
        (500, 8000, 6..=8),
        (5, 8000, 11..=13),
    ] {
        let mut options = Options::default();
        options.network.requests_per_second = rate;
        options.network.waiting_bytes = bytes;
        let mut host = super::hostile::host_with(super::hostile::SERVER, &options);
        let remote = if rate == 5 { "Event" } else { "Unheard" };
        let remote = find(&host, "ReplicatedStorage", remote);
        for _ in 0..60 {
            step(&mut host);
        }
        let send = |host: &mut ServerHost| {
            for i in 0..30 {
                let filler = NetValue::Buffer(vec![0; 1000]);
                host.deliver(
                    0,
                    fire(remote, vec![NetValue::Number(f64::from(i)), filler]),
                );
            }
        };
        let heard = |host: &mut ServerHost| {
            if rate != 5 {
                host.server().run_extra_script(LATE).unwrap();
            }
            let mut said = lines(host.server());
            for _ in 0..360 {
                step(host);
                said.extend(lines(host.server()));
            }
            (said.iter())
                .filter(|l| l.starts_with("late") || l.starts_with("event A"))
                .count()
        };
        send(&mut host);
        let first = heard(&mut host);
        assert!(kept.contains(&first), "{rate} {bytes}: {first}");
        if rate == 5 {
            send(&mut host);
            assert_eq!(heard(&mut host), first, "room is freed");
        }
    }
}

#[test]
fn invokes_over_the_rate_are_answered_later_and_in_order() {
    let mut options = Options::default();
    options.network.requests_per_second = 5;
    let mut host = super::hostile::host_with(
        "local ask = Instance.new('RemoteFunction', game:GetService('ReplicatedStorage'))
        ask.Name = 'Ask'
        ask.OnServerInvoke = function(player, i) print('asked', i) return i end",
        &options,
    );
    let ask = find(&host, "ReplicatedStorage", "Ask");
    for _ in 0..60 {
        step(&mut host);
    }
    for i in 0..20 {
        host.deliver(
            0,
            ToServer::Remote(RemoteMessage {
                remote: Some(ask),
                kind: RemoteKind::InvokeServer { call: i },
                args: vec![NetValue::Number(i as f64)],
            }),
        );
    }
    let mut asked = numbers(&lines(host.server()), "asked ");
    assert_eq!(asked, Vec::from_iter(0..5));
    let mut answers = Vec::new();
    for _ in 0..240 {
        for (_, message) in step(&mut host) {
            if let ToClient::Remote(RemoteMessage {
                kind: RemoteKind::Reply { call, ok },
                ..
            }) = message
            {
                answers.push((call, ok));
            }
        }
        asked.extend(numbers(&lines(host.server()), "asked "));
    }
    assert_eq!(asked, Vec::from_iter(0..20));
    assert_eq!(answers, Vec::from_iter((0..20).map(|call| (call, true))));
}

fn on_a_client(options: &Options, source: &str) -> Vec<String> {
    let mut server = Server::new(options).unwrap();
    use_r6(&server);
    let source = format!("task.delay(0.05, print, 'still runs')\n{source}");
    add_local_script(&server, "Hostile", &source);
    server.start();
    let mut session = Session::new(server, options.clone());
    session.join("A", 1).unwrap();
    session.run_for(0.3);
    assert_eq!(lines(session.server()), Vec::<String>::new());
    let log = session.client(0).unwrap().take_log();
    log.into_iter().map(|e| e.message).collect()
}

#[test]
fn a_clients_scripts_stop_at_the_time_and_memory_the_options_allow() {
    let short = Options {
        script_timeout: Duration::from_millis(100),
        ..Options::default()
    };
    let small = Options {
        memory_limit: 64 << 20,
        ..Options::default()
    };
    let spins = "local ends = os.clock() + 1
        while os.clock() < ends do end
        print('went on')";
    let holds = "local kept = {}
        for i = 1, 16 do
            kept[i] = string.rep(string.char(64 + i), 2 ^ 23)
            print('holds', i)
        end
        print('went on')";
    for (capped, source, error) in [
        (short, spins, "Script timeout"),
        (small, holds, "not enough memory"),
    ] {
        let said = on_a_client(&Options::default(), source);
        assert!(said.iter().any(|l| l == "went on"), "{said:?}");
        let said = on_a_client(&capped, source);
        assert!(!said.iter().any(|l| l == "went on"), "{said:?}");
        assert!(said.iter().any(|l| l.contains(error)), "{said:?}");
        assert!(said.iter().any(|l| l == "still runs"), "{said:?}");
    }
}
