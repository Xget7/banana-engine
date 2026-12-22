use std::net::TcpListener;
use std::path::Path;

use rook_platform::endpoints::Endpoints;

use crate::tests::replication::delayed::{Delayed, Lag};
use crate::tests::*;

const SERVER: &str = include_str!("coop_world/server.luau");
const CLIENT: &str = include_str!("coop_world/client.luau");

trait Play {
    fn server(&self) -> &DataModel;
    fn join(&mut self, name: &str, user_id: i64) -> usize;
    fn leave(&mut self, index: usize) -> bool;
    fn step(&mut self);
}

impl Play for Session {
    fn server(&self) -> &DataModel {
        self.server()
    }

    fn join(&mut self, name: &str, user_id: i64) -> usize {
        self.join(name, user_id).unwrap()
    }

    fn leave(&mut self, index: usize) -> bool {
        self.leave(index)
    }

    fn step(&mut self) {
        self.step();
    }
}

impl Play for Delayed {
    fn server(&self) -> &DataModel {
        self.server()
    }

    fn join(&mut self, name: &str, user_id: i64) -> usize {
        self.join(name, user_id)
    }

    fn leave(&mut self, index: usize) -> bool {
        self.leave(index)
    }

    fn step(&mut self) {
        self.step();
    }
}

fn storage_text(server: &DataModel, name: &str) -> Option<String> {
    let w = server.runtime().world();
    let storage = w.dom.find_service("ServerStorage")?;
    match w.dom.attribute(storage, name)? {
        Value::String(text) => Some(text.clone()),
        _ => None,
    }
}

fn play<P: Play>(mut server: Server, connect: impl FnOnce(Server) -> P) -> (P, Vec<String>) {
    use_r6(&server);
    {
        let storage = service(&server, "ServerStorage");
        let mut w = server.runtime().world_mut();
        w.dom
            .set_attribute(storage, "Autoplay", Some(Value::Bool(true)))
            .unwrap();
    }
    server.start();
    let mut session = connect(server);
    let mut joined = vec![session.join("Player1", 1)];
    let mut done: Option<String> = None;
    for _ in 0..60 * 240 {
        session.step();
        if let Some(trace) = storage_text(session.server(), "Trace") {
            return (session, trace.lines().map(str::to_owned).collect());
        }
        let request = storage_text(session.server(), "HostRequest");
        if request == done {
            continue;
        }
        match request.as_deref() {
            Some("join") => {
                let id = joined.len() as i64 + 1;
                joined.push(session.join(&format!("Player{id}"), id));
            }
            Some("leave B") => assert!(session.leave(joined[1])),
            _ => {}
        }
        done = request;
    }
    panic!("the world never finished: {:?}", lines(session.server()));
}

fn built() -> Server {
    built_with(&Options::default())
}

fn built_with(options: &Options) -> Server {
    let server = Server::new(options).unwrap();
    add_script(&server, "ServerScriptService", "Coop", SERVER);
    add_local_script(&server, "CoopClient", CLIENT);
    server
}

fn direct(server: Server) -> Session {
    Session::new(server, Options::default())
}

fn assert_finished(trace: &[String]) {
    let expected: Vec<&str> = include_str!("coop_world/expected.txt").lines().collect();
    assert_eq!(trace, expected, "{}", trace.join("\n"));
}

#[test]
fn two_players_finish_the_coop_world() {
    assert_finished(&play(built(), direct).1);
}

#[test]
fn two_players_finish_the_coop_world_over_links_without_delay() {
    assert_finished(&play(built(), |server| Delayed::new(server, &[Lag::default()])).1);
}

#[test]
fn two_players_finish_the_coop_world_over_delayed_links() {
    let lags = [Lag::frames(3, 4), Lag::frames(9, 6).spikes(40, 12)];
    assert_finished(&play(built(), |server| Delayed::new(server, &lags)).1);
}

#[test]
fn clients_that_answer_before_their_avatar_arrives_have_no_character_yet() {
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", silent.local_addr().unwrap());
    let options = Options {
        endpoints: Some(Arc::new(Endpoints::new(
            Some("off"),
            [("avatar", base.as_str())],
        ))),
        wait_for_sounds: false,
        ..Options::default()
    };
    let expected: Vec<String> = include_str!("coop_world/expected.txt")
        .lines()
        .map(|row| match row.strip_suffix(" characters 2") {
            Some(joining) => format!("{joining} characters 1"),
            None => row.to_owned(),
        })
        .collect();
    let delayed = [Lag::frames(3, 4), Lag::frames(9, 6).spikes(40, 12)];
    for lags in [&[Lag::default()][..], &delayed] {
        let (_, trace) = play(built_with(&options), |server| {
            Delayed::free_running(server, lags)
        });
        assert_eq!(trace, expected, "{lags:?}");
    }
    drop(silent);
}

#[test]
#[ignore = "plays the place in ROOK_COOP_PLACE and writes its trace to ROOK_COOP_TRACE"]
fn coop_place_writes_its_trace() {
    let files = &rook_platform::get().files;
    let place = std::env::var("ROOK_COOP_PLACE").unwrap();
    let out = std::env::var("ROOK_COOP_TRACE").unwrap();
    let place = files.read(Path::new(&place)).unwrap();
    let (session, trace) = play(
        Server::load_place(&place, &Options::default()).unwrap(),
        direct,
    );
    for (side, dm) in std::iter::once(("server", session.server()))
        .chain(session.clients().map(|c| ("client", c)))
    {
        for entry in dm.take_log() {
            if entry.kind != rook_lua::MessageType::Output {
                println!("{side} {:?} {}", entry.kind, entry.message);
            }
        }
    }
    files
        .write(
            Path::new(&out),
            format!("{}\n", trace.join("\n")).as_bytes(),
        )
        .unwrap();
}
