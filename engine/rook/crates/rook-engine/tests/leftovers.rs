#![expect(
    clippy::disallowed_methods,
    reason = "counts this process's threads and open files"
)]

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rook_engine::session::Session;
use rook_engine::session::host::CloseReason;
use rook_engine::session::server_thread::ServerThread;
use rook_engine::{Options, Server};
use rook_types::Value;

const PLACE: &[u8] = br#"<roblox version="4"></roblox>"#;

const SERVER: &str = r#"
    local remotes = game:GetService("ReplicatedStorage")
    local function add(class, name)
        local made = Instance.new(class)
        made.Name = name
        made.Parent = remotes
        return made
    end
    local event, ask = add("RemoteEvent", "Event"), add("RemoteFunction", "Ask")
    add("RemoteEvent", "Unheard")
    add("RemoteFunction", "Never")
    game:GetService("Players").PlayerAdded:Connect(function(player)
        task.spawn(pcall, ask.InvokeClient, ask, player)
        event:FireClient(player, player)
    end)
"#;

const CLIENT: &str = r#"
    local remotes = game:GetService("ReplicatedStorage")
    remotes.Ask.OnClientInvoke = function() task.wait(1e6) end
    for i = 1, 20 do
        remotes.Unheard:FireServer(string.rep("a", 1000), remotes)
        task.spawn(pcall, remotes.Never.InvokeServer, remotes.Never, i)
    end
"#;

fn options() -> Options {
    let nothing = rook_content::Resolver::new(rook_content::Config::empty());
    Options {
        content: Some(Arc::new(nothing)),
        ..Options::default()
    }
}

fn session() -> Session {
    let options = options();
    let mut server = Server::new(&options).unwrap();
    {
        let mut w = server.runtime().world_mut();
        let starter = w.dom.get_service("StarterPlayer").unwrap();
        (w.dom)
            .set_property_by_name(starter, "GameSettingsAvatar", Value::Enum(0))
            .unwrap();
    }
    server.run_extra_script(SERVER).unwrap();
    server.start();
    Session::new(server, options)
}

fn visit(session: &mut Session, user: i64) {
    let index = session.join("Visitor", user).unwrap();
    session.run_for(0.1);
    let client = session.client(index).unwrap();
    client.run_extra_script(CLIENT).unwrap();
    session.run_for(0.1);
    let gone = if user % 2 == 0 {
        session.kick(index, Some("bye"))
    } else {
        session.leave(index)
    };
    assert!(gone);
    session.run_for(0.1);
}

#[derive(Debug, PartialEq, Eq)]
struct Kept {
    instances: BTreeMap<String, usize>,
    players: usize,
    replicators: usize,
    keys: usize,
    join_data: usize,
    avatars: usize,
    calls: usize,
}

fn kept(session: &mut Session) -> (Kept, usize) {
    for _ in 0..3 {
        session.run_for(0.1);
        session.server().runtime().lua().gc_collect().unwrap();
    }
    session.run_for(0.1);
    session.server().take_log();
    let runtime = session.server().runtime();
    let w = runtime.world();
    let mut instances = BTreeMap::new();
    for id in w.dom.ids() {
        *instances
            .entry(w.dom.class_name(id).to_owned())
            .or_default() += 1;
    }
    let kept = Kept {
        instances,
        players: w.client_players.len(),
        replicators: w.network_replicators.len(),
        keys: w.session_keys.len(),
        join_data: w.join_data.len(),
        avatars: w.avatars_pending.len(),
        calls: w.waiting_calls(),
    };
    drop(w);
    runtime.lua().gc_collect().unwrap();
    (kept, runtime.lua().used_memory())
}

fn open_files() -> usize {
    std::fs::read_dir("/dev/fd").map_or(0, Iterator::count)
}

fn threads() -> usize {
    if let Ok(tasks) = std::fs::read_dir("/proc/self/task") {
        return tasks.count();
    }
    let pid = std::process::id().to_string();
    let listed = std::process::Command::new("ps")
        .args(["-M", &pid])
        .output()
        .unwrap();
    String::from_utf8_lossy(&listed.stdout).lines().count() - 1
}

fn settles_at(most: usize, count: impl Fn() -> usize) -> usize {
    let started = Instant::now();
    while count() > most && started.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(20));
    }
    count()
}

fn clients_that_left_leave_nothing() {
    let mut session = session();
    for user in 1..=4 {
        visit(&mut session, user);
    }
    let (before, memory_before) = kept(&mut session);
    assert_eq!((before.players, before.calls), (0, 0));
    let staying = session.join("Staying", 99).unwrap();
    session.run_for(0.1);
    let (with_one, _) = kept(&mut session);
    assert_ne!(with_one.instances, before.instances);
    assert_eq!((with_one.players, with_one.keys), (1, 1));
    assert!(session.leave(staying));
    for user in 5..=44 {
        visit(&mut session, user);
    }
    let (after, memory_after) = kept(&mut session);
    assert_eq!(after, before);
    let grown = memory_after.saturating_sub(memory_before);
    assert!(grown < 200_000, "{grown} bytes over 41 visits");
}

fn closed_servers_leave_no_thread_or_file() {
    let folder = std::env::temp_dir().join(format!("rook-leftovers-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let serve = |i: usize| {
        let options = Options {
            data_stores: Some(folder.join(i.to_string())),
            ..options()
        };
        let script = "game:GetService('DataStoreService'):GetDataStore('S'):SetAsync('k', 1)";
        ServerThread::spawn(PLACE.to_vec(), options, Some(script.into()), Some(("A", 1)))
            .unwrap()
            .wait()
            .unwrap()
            .0
    };
    let first = serve(0);
    first.step();
    first.close(CloseReason::DeveloperShutdown);
    std::thread::sleep(Duration::from_millis(300));
    let base = (threads(), open_files());
    let open: Vec<_> = (1..=4).map(serve).collect();
    for server in &open {
        server.step();
    }
    assert!(threads() >= base.0 + 4, "the check sees no thread");
    assert!(open_files() >= base.1 + 4, "the check sees no file");
    for (i, server) in open.into_iter().enumerate() {
        if i % 2 == 0 {
            server.close(CloseReason::DeveloperShutdown);
        } else {
            drop(server);
        }
    }
    assert!(settles_at(base.0, threads) <= base.0);
    assert!(settles_at(base.1, open_files) <= base.1);
    std::fs::remove_dir_all(&folder).unwrap();
}

fn servers_on_their_own_threads_share_nothing() {
    let serve = |own: &str| {
        let script = format!(
            r#"
            local store = game:GetService("DataStoreService"):GetDataStore("S")
            _G.own = _G.own or "{own}"
            shared.own = shared.own or "{own}"
            store:UpdateAsync("k", function(old) return old or "{own}" end)
            workspace:SetAttribute("own", workspace:GetAttribute("own") or "{own}")
            task.wait(0.1)
            local value = Instance.new("StringValue")
            value.Name = table.concat(
                {{ "seen", _G.own, shared.own, (store:GetAsync("k")), workspace:GetAttribute("own") }}, " ")
            value.Parent = game:GetService("ReplicatedStorage")
            "#
        );
        ServerThread::spawn(PLACE.to_vec(), options(), Some(script), Some((own, 1))).unwrap()
    };
    let servers = ["one", "two", "three"].map(|own| (own, serve(own)));
    let servers = servers.map(|(own, starting)| (own, starting.wait().unwrap().0));
    let mut seen = [const { String::new() }; 3];
    for _ in 0..20 {
        for ((_, server), seen) in servers.iter().zip(&mut seen) {
            seen.push_str(&format!("{:?}", server.step().messages));
        }
    }
    for ((own, _), seen) in servers.iter().zip(&seen) {
        let want = format!("seen {own} {own} {own} {own}");
        assert!(seen.contains(&want), "{own}");
        assert_eq!(seen.matches("seen ").count(), seen.matches(&want).count());
    }
}

#[test]
fn nothing_is_left_behind() {
    clients_that_left_leave_nothing();
    servers_on_their_own_threads_share_nothing();
    closed_servers_leave_no_thread_or_file();
}
