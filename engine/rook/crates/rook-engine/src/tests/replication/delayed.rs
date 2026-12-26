use std::collections::VecDeque;

use crate::session::host::{ClientHost, Joined, ServerHost, ToClient, ToServer};
use crate::tests::*;

const SLOTS: u64 = 3;
const MESSAGES: u64 = 0;
const UPDATES: u64 = 1;
const REPLIES: u64 = 2;

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Lag {
    down: u64,
    up: u64,
    spike: Option<(u64, u64)>,
    early: bool,
}

impl Lag {
    pub(super) fn frames(down: u64, up: u64) -> Self {
        Self {
            down,
            up,
            spike: None,
            early: false,
        }
    }

    pub(super) fn spikes(self, every: u64, extra: u64) -> Self {
        Self {
            spike: Some((every, extra)),
            ..self
        }
    }

    pub(super) fn replies_before_updates(self) -> Self {
        Self {
            early: true,
            ..self
        }
    }

    fn extra(&self, frame: u64) -> u64 {
        match self.spike {
            Some((every, extra)) if frame.is_multiple_of(every) => extra,
            _ => 0,
        }
    }
}

#[derive(Debug)]
struct Wire<T> {
    queue: VecDeque<(u64, T)>,
}

impl<T> Default for Wire<T> {
    fn default() -> Self {
        Self {
            queue: VecDeque::new(),
        }
    }
}

impl<T> Wire<T> {
    fn send(&mut self, now: u64, frames: u64, message: T) {
        let earliest = self.queue.back().map_or(0, |(due, _)| *due);
        self.queue
            .push_back((earliest.max(now + frames * SLOTS), message));
    }

    fn arrived(&mut self, now: u64) -> Option<T> {
        self.queue.pop_front_if(|(due, _)| *due <= now).map(|m| m.1)
    }
}

#[derive(Debug)]
enum Down {
    Joined(Box<Joined>),
    Message(ToClient),
}

#[derive(Debug, Default)]
struct Link {
    lag: Lag,
    client: Option<ClientHost>,
    down: Wire<Down>,
    up: Wire<ToServer>,
}

#[derive(Debug)]
pub(super) struct Delayed {
    server: ServerHost,
    links: Vec<Link>,
    lags: Vec<Lag>,
    frame: u64,
}

impl Delayed {
    pub(super) fn new(server: Server, lags: &[Lag]) -> Self {
        Self {
            server: ServerHost::new(server),
            links: Vec::new(),
            lags: lags.to_vec(),
            frame: 0,
        }
    }

    pub(super) fn free_running(server: Server, lags: &[Lag]) -> Self {
        let mut session = Self::new(server, lags);
        session.server.set_lockstep(false);
        session
    }

    pub(super) fn server(&self) -> &DataModel {
        self.server.server()
    }

    pub(super) fn client(&self, index: usize) -> Option<&DataModel> {
        self.links[index].client.as_ref().map(ClientHost::client)
    }

    pub(super) fn join(&mut self, name: &str, user_id: i64) -> usize {
        let (index, joined) = self.server.join(name, user_id).unwrap();
        let mut link = Link {
            lag: self.lags[index % self.lags.len()],
            ..Link::default()
        };
        link.down.send(
            self.slot(REPLIES),
            link.lag.down,
            Down::Joined(Box::new(joined)),
        );
        self.links.push(link);
        self.arrive(REPLIES);
        index
    }

    pub(super) fn leave(&mut self, index: usize) -> bool {
        self.server
            .player(index)
            .is_some_and(|player| self.server.leave(player))
    }

    pub(super) fn step(&mut self) {
        self.frame += 1;
        self.server.step();
        self.route(MESSAGES);
        let now = self.slot(UPDATES);
        let updates = self.server.updates();
        for (index, updates) in updates {
            let link = &mut self.links[index];
            let frames = link.lag.down + link.lag.extra(self.frame);
            link.down.send(now, frames, Down::Message(updates));
        }
        self.arrive(UPDATES);
        for client in self.links.iter_mut().filter_map(|l| l.client.as_mut()) {
            client.step();
        }
        self.route(REPLIES);
    }

    pub(super) fn run(&mut self, frames: u64) {
        for _ in 0..frames {
            self.step();
        }
    }

    fn slot(&self, slot: u64) -> u64 {
        self.frame * SLOTS + slot
    }

    fn route(&mut self, slot: u64) {
        let now = self.slot(slot);
        for (index, message) in self.server.outgoing() {
            let link = &mut self.links[index];
            let frames = link.lag.down + link.lag.extra(self.frame);
            link.down.send(now, frames, Down::Message(message));
        }
        self.arrive(slot);
        for (index, link) in self.links.iter_mut().enumerate() {
            let frames = link.lag.up + link.lag.extra(self.frame);
            let sent = now + u64::from(link.lag.early && slot == REPLIES);
            for message in link.client.iter_mut().flat_map(ClientHost::outgoing) {
                link.up.send(sent, frames, message);
            }
            while let Some(message) = link.up.arrived(now) {
                self.server.deliver(index, message);
            }
        }
    }

    fn arrive(&mut self, slot: u64) {
        let now = self.slot(slot);
        for link in &mut self.links {
            while let Some(message) = link.down.arrived(now) {
                match message {
                    Down::Joined(joined) => {
                        let client = ClientHost::new(&joined, &Options::default(), &[]).unwrap();
                        link.client = Some(client);
                    }
                    Down::Message(message) => link
                        .client
                        .as_mut()
                        .expect("the snapshot arrives first")
                        .deliver(&message),
                }
            }
        }
    }
}

const WORLD: &str = r#"
    local storage = game:GetService("ReplicatedStorage")
    for _, name in { "Down", "Up", "Take" } do
        local remote = Instance.new("RemoteEvent")
        remote.Name = name
        remote.Parent = storage
    end
    local ask = Instance.new("RemoteFunction")
    ask.Name = "Ask"
    ask.Parent = storage
    ask.OnServerInvoke = function() return true end
    local function part(name, position, anchored)
        local p = Instance.new("Part")
        p.Name = name
        p.Anchored = anchored
        p.Size = if name == "Floor" then Vector3.new(400, 1, 400) else Vector3.new(2, 2, 2)
        p.Position = position
        p.Parent = workspace
    end
    part("Floor", Vector3.new(0, -0.5, 0), true)
    part("Doomed", Vector3.new(0, 1, 30), true)
    part("Crate", Vector3.new(20, 1, 20), false)
    storage.Up.OnServerEvent:Connect(function(player, word, value)
        print("up", player.Name, word, value)
    end)
    storage.Take.OnServerEvent:Connect(function(player, value)
        print("take", player.Name, typeof(value), typeof(value) == "Instance" and value.Parent)
    end)
    game.Players.PlayerRemoving:Connect(function(p) print("removing", p.Name) end)
"#;

const CLIENT: &str = r#"
    local storage = game:GetService("ReplicatedStorage")
    print("started")
    storage:WaitForChild("Down").OnClientEvent:Connect(function(word) print("down", word) end)
    workspace.DescendantRemoving:Connect(function(d)
        if d.Name == "Doomed" then print("destroying") end
    end)
    workspace:GetAttributeChangedSignal("Mark"):Connect(function()
        print("mark", workspace:GetAttribute("Mark"))
    end)
    game.Players.PlayerRemoving:Connect(function(p) print("removing", p.Name) end)
"#;

fn world(players: &[&str], lags: &[Lag]) -> Delayed {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(&server, "ServerScriptService", "Setup", WORLD);
    add_local_script(&server, "Client", CLIENT);
    server.start();
    let mut session = Delayed::new(server, lags);
    for (i, name) in players.iter().enumerate() {
        session.join(name, i as i64 + 1);
    }
    session.run(90);
    session
}

fn run_on(dm: &DataModel, source: &str) {
    dm.run_extra_script(source).unwrap();
}

fn child(dm: &DataModel, name: &str) -> Option<InstanceId> {
    let w = dm.runtime.world();
    let ws = w.dom.find_service("Workspace")?;
    w.dom.find_first_child(ws, name, false)
}

fn clear_logs(session: &Delayed) {
    session.server().take_log();
    for index in 0..session.links.len() {
        if let Some(client) = session.client(index) {
            client.take_log();
        }
    }
}

type Arrivals = std::collections::BTreeMap<String, u64>;

fn watch(session: &mut Delayed, frames: u64, seen: &mut Arrivals) {
    for frame in 1..=frames {
        session.step();
        let mut note = |side: &str, line: String| {
            let earlier = seen.insert(format!("{side} {line}"), frame);
            assert_eq!(earlier, None, "{side} {line} arrived twice");
        };
        for line in lines(session.server()) {
            note("server", line);
        }
        for (index, side) in ["A", "B", "C"].into_iter().enumerate() {
            let Some(link) = session.links.get(index) else {
                continue;
            };
            for line in link.client.iter().flat_map(|c| lines(c.client())) {
                note(side, line);
            }
        }
    }
}

fn arrivals(lags: &[Lag]) -> Arrivals {
    let mut seen = Arrivals::new();
    let mut session = world(&["A", "B"], lags);
    clear_logs(&session);
    run_on(
        session.server(),
        r#"
        game.ReplicatedStorage.Down:FireAllClients("ping")
        workspace:SetAttribute("Mark", "set")
        workspace.Doomed:Destroy()
        "#,
    );
    watch(&mut session, 60, &mut seen);
    for index in [0, 1] {
        run_on(
            session.client(index).unwrap(),
            r#"
            game.ReplicatedStorage.Up:FireServer("hello")
            task.spawn(function()
                print("answered", game.ReplicatedStorage.Ask:InvokeServer())
            end)
            "#,
        );
    }
    watch(&mut session, 60, &mut seen);
    session.join("C", 3);
    clear_logs(&session);
    watch(&mut session, 60, &mut seen);
    assert!(session.leave(1));
    watch(&mut session, 60, &mut seen);
    seen
}

const ROWS: [(&str, [u64; 4]); 15] = [
    ("A answered true", [1, 1, 0, 0]),
    ("A destroying", [1, 0, 0, 0]),
    ("A down ping", [1, 0, 0, 0]),
    ("A mark set", [1, 0, 0, 0]),
    ("A removing B", [1, 0, 0, 0]),
    ("B answered true", [0, 0, 1, 1]),
    ("B destroying", [0, 0, 1, 0]),
    ("B down ping", [0, 0, 1, 0]),
    ("B mark set", [0, 0, 1, 0]),
    ("B removing B", [0, 0, 1, 0]),
    ("C removing B", [1, 0, 0, 0]),
    ("C started", [1, 0, 0, 0]),
    ("server removing B", [0, 0, 0, 0]),
    ("server up A hello nil", [0, 1, 0, 0]),
    ("server up B hello nil", [0, 0, 0, 1]),
];

fn mistimed(seen: &Arrivals, [a, b]: [Lag; 2]) -> Vec<String> {
    let lag = [a.down, a.up, b.down, b.up];
    let mut wrong: Vec<String> = ROWS
        .iter()
        .filter_map(|(row, crossings)| {
            let crossed: u64 = crossings.iter().zip(lag).map(|(n, l)| n * l).sum();
            let due = crossed + u64::from(*row != "C started");
            let at = seen.get(*row).copied();
            (at != Some(due)).then(|| format!("{row}: due {due}, arrived {at:?}"))
        })
        .collect();
    wrong.extend(
        seen.keys()
            .filter(|row| !ROWS.iter().any(|(r, _)| r == row))
            .map(|row| format!("{row}: unexpected")),
    );
    wrong
}

#[test]
fn every_message_arrives_exactly_as_late_as_its_link() {
    let lags = [Lag::frames(3, 4), Lag::frames(9, 6)];
    let seen = arrivals(&lags);
    println!("{seen:#?}");
    assert_eq!(mistimed(&seen, lags), [""; 0]);
}

#[test]
fn the_timing_check_fails_a_link_with_another_delay() {
    let lags = [Lag::frames(3, 4), Lag::frames(9, 6)];
    let direct = mistimed(&arrivals(&[Lag::default()]), lags);
    println!("{direct:#?}");
    assert_eq!(direct.len(), ROWS.len() - 1, "{direct:?}");
    let early = mistimed(&arrivals(&[Lag::frames(3, 4), Lag::frames(8, 6)]), lags);
    println!("{early:#?}");
    assert_eq!(early.len(), 5, "{early:?}");
}

#[test]
fn a_spike_holds_messages_back_without_reordering_them() {
    let mut s = world(&["A"], &[Lag::frames(2, 1).spikes(5, 9)]);
    clear_logs(&s);
    let mut seen = Vec::new();
    for frame in 0..60 {
        if frame < 20 {
            run_on(
                s.server(),
                &format!("game.ReplicatedStorage.Down:FireAllClients({frame})"),
            );
        }
        s.step();
        let arrived = lines(s.client(0).unwrap());
        seen.extend(arrived.into_iter().map(|line| (frame, line)));
    }
    let expected: Vec<String> = (0..20).map(|n| format!("down {n}")).collect();
    let order: Vec<&str> = seen.iter().map(|(_, line)| line.as_str()).collect();
    assert_eq!(order, expected);
    let longest = seen
        .iter()
        .zip(0..)
        .map(|((frame, _), sent)| frame - sent)
        .max();
    assert_eq!(longest, Some(11));
}

fn walk(session: &Delayed, index: usize) {
    run_on(
        session.client(index).unwrap(),
        r#"
        local humanoid = game.Players.LocalPlayer.Character.Humanoid
        task.spawn(function()
            while true do
                humanoid:Move(Vector3.new(1, 0, 0))
                task.wait()
            end
        end)
        "#,
    );
}

fn body(dm: &DataModel, name: &str) -> glam::Vec3 {
    position(dm, character(dm, name).1)
}

#[test]
fn a_server_move_is_not_undone_by_poses_sent_before_it_was_heard() {
    let mut s = world(&["A", "B"], &[Lag::frames(3, 4), Lag::frames(9, 6)]);
    walk(&s, 0);
    s.run(30);
    let before = body(s.server(), "A");
    assert!(before.x > 5.0, "A walks over a delayed link: {before}");
    run_on(
        s.server(),
        "game.Players.A.Character:PivotTo(CFrame.new(0, 3, 100))",
    );
    let mut undone = Vec::new();
    let mut crossed = false;
    for frame in 1..=60 {
        s.step();
        let server = body(s.server(), "A");
        if server.z < 99.0 {
            undone.push(format!("server {frame} {server}"));
        }
        let seen = body(s.client(1).unwrap(), "A");
        if crossed && seen.z < 99.0 {
            undone.push(format!("B {frame} {seen}"));
        }
        crossed |= seen.z > 99.0;
    }
    assert_eq!(undone, [""; 0]);
    assert!(crossed, "B sees the move");
    let (server, client) = (body(s.server(), "A"), body(s.client(0).unwrap(), "A"));
    assert!(server.x > 5.0, "A walks on from there: {server}");
    let ahead = client.x - server.x;
    assert!((1.0..1.2).contains(&ahead), "4 frames behind A: {ahead}");
}

#[test]
fn a_move_asked_for_by_a_remote_survives_the_poses_sent_with_it() {
    let mut s = world(&["A", "B"], &[Lag::frames(3, 4).spikes(10, 8)]);
    run_on(
        s.server(),
        r#"
        game.ReplicatedStorage.Up.OnServerEvent:Connect(function(player, word)
            if word == "home" then
                player.Character:PivotTo(CFrame.new(0, 3, 100))
            end
        end)
        "#,
    );
    walk(&s, 0);
    while !(s.frame + 1).is_multiple_of(10) {
        s.step();
    }
    run_on(
        s.client(0).unwrap(),
        "task.spawn(function() task.wait() game.ReplicatedStorage.Up:FireServer('home') end)",
    );
    s.run(90);
    for (side, dm) in [
        ("server", s.server()),
        ("A", s.client(0).unwrap()),
        ("B", s.client(1).unwrap()),
    ] {
        let at = body(dm, "A");
        assert!(at.z > 99.0, "{side} has A at {at}");
    }
}

fn collect(session: &mut Delayed) {
    for _ in 0..3 {
        session.server().runtime().lua().gc_collect().unwrap();
        for index in 0..session.links.len() {
            if let Some(client) = session.client(index) {
                client.runtime().lua().gc_collect().unwrap();
            }
        }
        session.step();
    }
}

#[test]
fn an_event_naming_an_instance_collected_on_the_way_arrives_without_it() {
    let mut s = world(&["A", "B"], &[Lag::frames(3, 12), Lag::frames(9, 15)]);
    clear_logs(&s);
    for index in [0, 1] {
        run_on(
            s.client(index).unwrap(),
            r#"
            local take = game.ReplicatedStorage.Take
            take:FireServer(workspace.Doomed)
            take:FireServer({ workspace.Doomed })
            take:FireServer(workspace.Crate)
            "#,
        );
    }
    run_on(s.server(), "workspace.Doomed:Destroy()");
    collect(&mut s);
    s.run(30);
    assert_eq!(
        lines(s.server()),
        [
            "take A nil false",
            "take A table false",
            "take A Instance Workspace",
            "take B nil false",
            "take B table false",
            "take B Instance Workspace",
        ]
    );
    for index in [0, 1] {
        assert_eq!(child(s.client(index).unwrap(), "Doomed"), None);
    }
}

#[test]
fn calls_on_a_remote_collected_on_the_way_end() {
    let mut s = world(&["A"], &[Lag::frames(3, 12)]);
    clear_logs(&s);
    run_on(
        s.client(0).unwrap(),
        r#"
        local storage = game.ReplicatedStorage
        storage.Up:FireServer("late")
        task.spawn(function()
            print("invoke", (pcall(function() return storage.Ask:InvokeServer() end)))
        end)
        "#,
    );
    run_on(
        s.server(),
        "game.ReplicatedStorage.Up:Destroy() game.ReplicatedStorage.Ask:Destroy()",
    );
    collect(&mut s);
    s.run(40);
    assert_eq!(lines(s.server()), [""; 0]);
    assert_eq!(lines(s.client(0).unwrap()), ["invoke false"]);
}

fn destroy_under_its_owner(destroy: &str) {
    let mut s = world(&["A", "B"], &[Lag::frames(3, 12), Lag::frames(9, 6)]);
    run_on(
        s.server(),
        "workspace.Crate:SetNetworkOwner(game.Players.A)",
    );
    s.run(20);
    run_on(
        s.client(0).unwrap(),
        r#"
        local push = Instance.new("BodyVelocity")
        push.MaxForce = Vector3.new(1e6, 1e6, 1e6)
        push.Velocity = Vector3.new(0, 5, 0)
        push.Parent = workspace.Crate
        "#,
    );
    s.run(40);
    let held = position(s.server(), child(s.server(), "Crate").unwrap());
    assert!(held.y > 2.0, "A moves its crate: {held}");
    run_on(s.server(), destroy);
    collect(&mut s);
    s.run(40);
    for dm in [s.server(), s.client(0).unwrap(), s.client(1).unwrap()] {
        assert_eq!(child(dm, "Crate"), None);
    }
}

#[test]
fn poses_of_a_part_collected_on_the_way_move_nothing() {
    destroy_under_its_owner("workspace.Crate:SetNetworkOwnershipAuto() workspace.Crate:Destroy()");
}

#[test]
fn a_part_collected_while_a_client_is_set_as_its_owner_stays_gone() {
    destroy_under_its_owner("workspace.Crate:Destroy()");
}

#[test]
fn a_grip_let_go_before_the_server_answers_leaves_one_tool() {
    grip_let_go(&[Lag::default()]);
    grip_let_go(&[Lag::frames(6, 6), Lag::frames(9, 6)]);
}

fn grip_let_go(lags: &[Lag]) {
    let mut s = world(&["A", "B"], lags);
    run_on(
        s.server(),
        r#"
        local tool = Instance.new("Tool")
        tool.Name = "Wand"
        local handle = Instance.new("Part")
        handle.Name = "Handle"
        handle.Parent = tool
        tool.Parent = game.Players.A.Backpack
        "#,
    );
    s.run(20);
    run_on(
        s.client(0).unwrap(),
        r#"
        local me = game.Players.LocalPlayer
        me.Character.Humanoid:EquipTool(me.Backpack.Wand)
        "#,
    );
    s.step();
    run_on(
        s.client(0).unwrap(),
        "game.Players.LocalPlayer.Character.Humanoid:UnequipTools()",
    );
    collect(&mut s);
    s.run(60);
    let count = r#"
        local n, grips = 0, 0
        for _, d in game:GetDescendants() do
            if d.Name == "Wand" then n += 1 end
            if d.Name == "RightGrip" then grips += 1 end
        end
        print("wands", n, "grips", grips)
    "#;
    clear_logs(&s);
    for (dm, wands) in [
        (s.server(), 1),
        (s.client(0).unwrap(), 1),
        (s.client(1).unwrap(), 1),
    ] {
        run_on(dm, count);
        assert_eq!(lines(dm), [format!("wands {wands} grips 0")]);
    }
}

#[test]
fn messages_from_a_client_that_left_go_nowhere() {
    let mut s = world(&["A", "B"], &[Lag::frames(3, 4), Lag::frames(9, 12)]);
    clear_logs(&s);
    let frames_connected = |s: &mut Delayed| {
        (1..=30)
            .take_while(|_| {
                s.step();
                s.links[1].client.as_ref().unwrap().is_connected()
            })
            .count()
    };
    run_on(
        s.client(1).unwrap(),
        "game.ReplicatedStorage.Up:FireServer('last words')",
    );
    s.step();
    assert!(s.leave(1));
    assert_eq!(frames_connected(&mut s), 9);
    s.run(30);
    assert_eq!(lines(s.server()), ["removing B"]);
    assert_eq!(s.server.player(1), None);
    let seen = lines(s.client(0).unwrap());
    assert_eq!(seen, ["removing B"]);
    assert_eq!(child(s.client(0).unwrap(), "B"), None);
}

#[test]
fn a_late_join_over_a_slow_link_catches_up_with_what_it_missed() {
    let slow = Lag::frames(30, 6);
    let mut s = world(&["A", "B"], &[Lag::frames(3, 4), Lag::frames(9, 6), slow]);
    let c = s.join("C", 3);
    run_on(
        s.server(),
        r#"
        workspace:SetAttribute("Mark", "missed")
        workspace.Doomed:Destroy()
        local part = Instance.new("Part")
        part.Name = "Fresh"
        part.Anchored = true
        part.Parent = workspace
        game.ReplicatedStorage.Down:FireAllClients("missed")
        "#,
    );
    s.run(29);
    assert!(s.client(c).is_none(), "the snapshot is still on its way");
    s.run(31);
    let client = s.client(c).unwrap();
    let mut log = lines(client);
    log.sort();
    assert_eq!(log, ["destroying", "down missed", "mark missed", "started"]);
    assert_eq!(child(client, "Doomed"), None);
    assert!(child(client, "Fresh").is_some());
    s.run(120);
    let (own, seen) = (body(s.client(c).unwrap(), "C"), body(s.server(), "C"));
    assert!(own.distance(seen) < 0.1, "{own} vs {seen}");
}
