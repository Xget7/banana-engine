use rook_dom::InstanceId;
use rook_lua::{NetValue, RemoteKind, RemoteMessage};
use rook_lua_characters::{OwnState, PromptAction, PromptActionKind, ToolActivation};
use rook_physics::humanoid::State;
use rook_types::{CFrame, Ray, Vector3};

use super::*;
use crate::session::host::{ServerHost, ToClient, ToServer};

pub(super) const SERVER: &str = r#"
    local ReplicatedStorage = game:GetService("ReplicatedStorage")
    local function add(class, name, parent)
        local made = Instance.new(class)
        made.Name = name
        made.Parent = parent
        return made
    end
    local event = add("RemoteEvent", "Event", ReplicatedStorage)
    event.OnServerEvent:Connect(function(player, ...) print("event", player.Name, ...) end)
    local fast = add("UnreliableRemoteEvent", "Fast", ReplicatedStorage)
    fast.OnServerEvent:Connect(function(player, first) print("fast", first) end)
    local ask = add("RemoteFunction", "Ask", ReplicatedStorage)
    ask.OnServerInvoke = function(player, ...) return "answer", ... end
    add("RemoteEvent", "Unheard", ReplicatedStorage)
    add("RemoteFunction", "Unanswered", ReplicatedStorage)
    local secret = add("RemoteEvent", "Secret", game:GetService("ServerStorage"))
    secret.OnServerEvent:Connect(function() print("secret event") end)
    local asked = add("RemoteFunction", "SecretAsk", secret)
    asked.OnServerInvoke = function() print("secret ask") return "leaked" end
    local part = add("Part", "Part", workspace)
    part.Anchored = true
    add("ClickDetector", "Click", part).MouseClick:Connect(function() print("clicked") end)
    add("ProximityPrompt", "Prompt", part).Triggered:Connect(function() print("prompted") end)
    local hidden = add("Part", "Hidden", secret)
    add("ClickDetector", "Click", hidden).MouseClick:Connect(function() print("secret click") end)
    add("ProximityPrompt", "Prompt", hidden).Triggered:Connect(function() print("secret prompt") end)
    game:GetService("Players").PlayerAdded:Connect(function(player) print("added", player.Name) end)
    part.Changed:Connect(function(what) print("changed", what) end)
"#;

pub(super) fn host() -> ServerHost {
    host_with(SERVER, &Options::default())
}

pub(super) fn host_with(source: &str, options: &Options) -> ServerHost {
    let mut server = Server::new(options).unwrap();
    add_script(&server, "ServerScriptService", "Setup", source);
    server.start();
    let mut host = ServerHost::new(server);
    for (i, name) in ["A", "B"].iter().enumerate() {
        host.join(name, i as i64 + 1).unwrap();
        host.deliver(i, ToServer::Heard { time: 0.0 });
    }
    for _ in 0..3 {
        step(&mut host);
    }
    lines(host.server());
    host
}

pub(super) fn step(host: &mut ServerHost) -> Vec<(usize, ToClient)> {
    host.step();
    let out = host.outgoing();
    host.updates();
    out
}

pub(super) fn find(host: &ServerHost, service: &str, path: &str) -> InstanceId {
    let w = host.server().runtime().world();
    let mut at = w.dom.find_service(service).unwrap();
    for name in path.split('.') {
        at = w.dom.find_first_child(at, name, false).expect(name);
    }
    at
}

pub(super) fn fire(remote: InstanceId, args: Vec<NetValue>) -> ToServer {
    ToServer::Remote(RemoteMessage {
        remote: Some(remote),
        kind: RemoteKind::FireServer,
        args,
    })
}

fn invoke(remote: Option<InstanceId>, call: u64, args: Vec<NetValue>) -> ToServer {
    ToServer::Remote(RemoteMessage {
        remote,
        kind: RemoteKind::InvokeServer { call },
        args,
    })
}

fn ray() -> Ray {
    Ray::new(
        Vector3::new(0.0, 0.0, 0.0).into(),
        Vector3::new(0.0, 0.0, -1.0).into(),
    )
}

fn every_message_on(id: InstanceId) -> Vec<ToServer> {
    let mut all = vec![
        fire(id, vec![NetValue::Number(1.0)]),
        ToServer::MoveTool {
            tool: id,
            parent: id,
            grip: Some(id),
        },
        ToServer::ActivateTool(ToolActivation {
            tool: id,
            activated: true,
        }),
        ToServer::LeaveSeat { seat: id },
        ToServer::HumanoidState(OwnState {
            humanoid: id,
            state: State::Jumping,
            clear_jump: true,
        }),
        ToServer::Sit { seat: id },
        ToServer::Drive {
            seat: id,
            controls: [1.0, 1.0],
        },
        ToServer::Pose {
            part: id,
            cframe: CFrame::IDENTITY,
            linear: glam::Vec3::ONE,
            angular: glam::Vec3::ONE,
        },
        ToServer::DragStart {
            detector: id,
            clicked_part: id,
            ray: ray(),
            view_frame: CFrame::IDENTITY,
            hit_frame: CFrame::IDENTITY,
            mode_switch: false,
        },
        ToServer::DragContinue {
            detector: id,
            ray: ray(),
            view_frame: CFrame::IDENTITY,
            mode_switch: true,
        },
        ToServer::DragEnd { detector: id },
    ];
    for event in [
        "MouseClick",
        "RightMouseClick",
        "PlayerAdded",
        "Changed",
        "OnServerEvent",
    ] {
        all.push(ToServer::Click {
            detector: id,
            event,
        });
    }
    for kind in [PromptActionKind::Triggered, PromptActionKind::HoldBegan] {
        all.push(ToServer::Prompt(PromptAction { prompt: id, kind }));
    }
    all
}

fn changes(host: &mut ServerHost, message: ToServer) -> (u64, Vec<String>) {
    let end = |host: &ServerHost| host.server().runtime().world().dom.journal().end();
    let before = end(host);
    host.deliver(0, message);
    (end(host) - before, lines(host.server()))
}

#[test]
fn messages_naming_what_a_client_cant_use_change_nothing() {
    let mut host = host();
    let destroyed = find(&host, "ReplicatedStorage", "Unheard");
    host.server().runtime().destroy(destroyed);
    step(&mut host);
    step(&mut host);
    let made_up = |n: u64| InstanceId::from_ref(rook_types::InstanceRef(n));
    let players = service(host.server(), "Players");
    let other = host.player(1).unwrap();
    let mut wrong = vec![
        ("destroyed", destroyed),
        ("null", InstanceId::default()),
        ("made up", made_up(0x7fff_ffff)),
        ("made up version", made_up((9 << 32) | 1)),
        ("hidden event", find(&host, "ServerStorage", "Secret")),
        (
            "hidden function",
            find(&host, "ServerStorage", "Secret.SecretAsk"),
        ),
        (
            "hidden detector",
            find(&host, "ServerStorage", "Secret.Hidden.Click"),
        ),
        (
            "hidden prompt",
            find(&host, "ServerStorage", "Secret.Hidden.Prompt"),
        ),
        ("anchored part", find(&host, "Workspace", "Part")),
        ("a service", players),
        ("another player", other),
    ];
    wrong.push(("game", host.server().runtime().world().dom.root()));
    let mut effects = Vec::new();
    for (what, id) in wrong {
        for message in every_message_on(id) {
            let label = format!("{what}: {message:?}");
            let (changed, said) = changes(&mut host, message);
            if changed > 0 || !said.is_empty() {
                effects.push(format!("{label}: {changed} changes, {said:?}"));
            }
        }
    }
    assert!(effects.is_empty(), "{effects:#?}");
    assert!(host.is_connected(0) && host.is_connected(1));
}

#[test]
fn the_same_messages_on_what_a_client_may_use_do_have_effects() {
    let mut host = host();
    let event = find(&host, "ReplicatedStorage", "Event");
    let click = find(&host, "Workspace", "Part.Click");
    let prompt = find(&host, "Workspace", "Part.Prompt");
    let mut said = Vec::new();
    for id in [event, click, prompt] {
        for message in every_message_on(id) {
            said.extend(changes(&mut host, message).1);
        }
    }
    assert_eq!(said, ["event A 1", "clicked", "prompted"]);
}

fn replies(host: &mut ServerHost) -> Vec<(usize, u64, bool)> {
    (step(host).into_iter())
        .filter_map(|(to, message)| match message {
            ToClient::Remote(RemoteMessage {
                kind: RemoteKind::Reply { call, ok },
                ..
            }) => Some((to, call, ok)),
            _ => None,
        })
        .collect()
}

#[test]
fn every_invoke_gets_one_answer_even_one_that_names_nothing() {
    let mut host = host();
    let ask = find(&host, "ReplicatedStorage", "Ask");
    let secret = find(&host, "ServerStorage", "Secret.SecretAsk");
    let event = find(&host, "ReplicatedStorage", "Event");
    let targets = [None, Some(InstanceId::default()), Some(secret), Some(event)];
    for (call, target) in targets.into_iter().enumerate() {
        host.deliver(0, invoke(target, call as u64, Vec::new()));
    }
    host.deliver(0, invoke(Some(ask), 9, Vec::new()));
    let mut got = replies(&mut host);
    got.sort_unstable();
    let refused = (0..4).map(|call| (0, call, false));
    let want: Vec<_> = refused.chain([(0, 9, true)]).collect();
    assert_eq!(got, want);
    assert!(replies(&mut host).is_empty());
    assert!(lines(host.server()).is_empty());
}

#[test]
fn instances_a_client_cant_see_arrive_as_nil() {
    let mut host = host();
    let event = find(&host, "ReplicatedStorage", "Event");
    let secret = find(&host, "ServerStorage", "Secret");
    let part = find(&host, "Workspace", "Part");
    let args = [secret, InstanceId::default(), part].map(NetValue::Instance);
    host.deliver(0, fire(event, args.to_vec()));
    let inside = NetValue::Table(vec![(NetValue::Number(1.0), NetValue::Instance(secret))]);
    host.deliver(0, fire(event, vec![inside]));
    let said = lines(host.server());
    assert_eq!(said.len(), 2, "{said:?}");
    assert_eq!(said[0], "event A nil nil Part");
    assert!(!said[1].contains("Secret"), "{said:?}");
}

#[test]
fn a_client_answers_only_what_it_was_asked() {
    let mut host = host_with(
        r#"
        local ask = Instance.new("RemoteFunction", game:GetService("ReplicatedStorage"))
        ask.Name = "Ask"
        task.delay(0, function()
            local players = game:GetService("Players")
            print("got", pcall(ask.InvokeClient, ask, players:WaitForChild("A")))
        end)
        "#,
        &Options::default(),
    );
    let mut host_calls = Vec::new();
    for _ in 0..2 {
        host_calls.extend(step(&mut host));
    }
    let reply = |call: u64, text: &str| {
        ToServer::Remote(RemoteMessage {
            remote: None,
            kind: RemoteKind::Reply { call, ok: true },
            args: vec![NetValue::String(text.into())],
        })
    };
    for call in 0..50 {
        host.deliver(1, reply(call, "forged"));
    }
    assert!(lines(host.server()).is_empty());
    for call in 0..50 {
        host.deliver(0, reply(call, "real"));
        host.deliver(0, reply(call, "twice"));
    }
    assert_eq!(lines(host.server()), ["got true real"]);
}

fn root_of(host: &ServerHost, name: &str) -> InstanceId {
    character(host.server(), name).1
}

fn pose(part: InstanceId, x: f32) -> ToServer {
    let mut cframe = CFrame::IDENTITY;
    cframe.position = glam::Vec3::new(x, 50.0, 0.0);
    ToServer::Pose {
        part,
        cframe,
        linear: glam::Vec3::ZERO,
        angular: glam::Vec3::ZERO,
    }
}

#[test]
fn numbers_that_are_no_place_never_reach_the_world() {
    let mut host = host();
    let root = root_of(&host, "A");
    let heard = host.server().now();
    host.deliver(0, ToServer::Heard { time: heard });
    host.deliver(0, pose(root, 7.0));
    assert_eq!(position(host.server(), root).x, 7.0);
    let mut effects = Vec::new();
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::MAX] {
        for spot in 0..4 {
            let mut message = pose(root, 9.0);
            if let ToServer::Pose {
                cframe,
                linear,
                angular,
                ..
            } = &mut message
            {
                match spot {
                    0 => cframe.position.x = bad,
                    1 => cframe.rotation.x_axis.x = bad,
                    2 => linear.y = bad,
                    _ => angular.z = bad,
                }
            }
            let label = format!("{message:?}");
            if changes(&mut host, message).0 > 0 {
                effects.push(label);
            }
        }
    }
    let mut flat = pose(root, 9.0);
    if let ToServer::Pose { cframe, .. } = &mut flat {
        cframe.rotation = glam::Mat3::ZERO;
    }
    if changes(&mut host, flat).0 > 0 {
        effects.push("a rotation of zeros".into());
    }
    assert!(effects.is_empty(), "{effects:#?}");
    assert_eq!(position(host.server(), root).x, 7.0);
    step(&mut host);
    assert!(position(host.server(), root).is_finite());
}

fn health(dm: &DataModel, humanoid: InstanceId) -> f32 {
    let w = dm.runtime.world();
    w.dom.number_property(humanoid, "Health_XML").unwrap() as f32
}

#[test]
fn one_client_cant_move_kill_or_kick_another() {
    let mut host = host();
    let root = root_of(&host, "B");
    let before = position(host.server(), root);
    let heard = host.server().now();
    host.deliver(0, ToServer::Heard { time: heard });
    host.deliver(0, pose(root, 90.0));
    assert_eq!(position(host.server(), root), before);
    let humanoid = find(&host, "Workspace", "B.Humanoid");
    host.deliver(
        0,
        ToServer::HumanoidState(OwnState {
            humanoid,
            state: State::Dead,
            clear_jump: false,
        }),
    );
    step(&mut host);
    assert_eq!(health(host.server(), humanoid), 100.0);
    host.deliver(0, ToServer::Kick { message: None });
    step(&mut host);
    assert!(!host.is_connected(0) && host.is_connected(1));
}

#[test]
fn a_client_reports_only_its_own_humanoids_states_and_within_its_budget() {
    let mut options = Options::default();
    options.network.requests_per_second = 4;
    let mut host = host_with(
        r#"game:GetService("Players").PlayerAdded:Connect(function(p)
            p.CharacterAdded:Connect(function(c)
                c:WaitForChild("Humanoid").StateChanged:Connect(function(_, new)
                    print(p.Name, new.Name)
                end)
            end)
        end)"#,
        &options,
    );
    for _ in 0..60 {
        step(&mut host);
    }
    let own = find(&host, "Workspace", "A.Humanoid");
    let other = find(&host, "Workspace", "B.Humanoid");
    let report = |humanoid, state| {
        ToServer::HumanoidState(OwnState {
            humanoid,
            state,
            clear_jump: false,
        })
    };
    lines(host.server());
    host.deliver(0, report(other, State::Jumping));
    host.deliver(0, report(own, State::None));
    assert!(lines(host.server()).is_empty());
    for _ in 0..60 {
        step(&mut host);
    }
    for state in [State::Jumping, State::Freefall].repeat(5) {
        host.deliver(0, report(own, state));
    }
    step(&mut host);
    let at_once = lines(host.server());
    assert_eq!(at_once.len(), 4, "{at_once:?}");
    for _ in 0..180 {
        step(&mut host);
    }
    assert_eq!(lines(host.server()).len(), 6);
}

#[test]
fn messages_out_of_order_and_after_leaving_are_harmless() {
    let mut host = host();
    let event = find(&host, "ReplicatedStorage", "Event");
    for time in [f64::NAN, f64::INFINITY, -5.0, 1e300, f64::NEG_INFINITY] {
        host.deliver(0, ToServer::Heard { time });
    }
    let root = root_of(&host, "A");
    host.server()
        .run_extra_script("workspace.A.HumanoidRootPart.CFrame = CFrame.new(20, 60, 0)")
        .unwrap();
    host.outgoing();
    host.updates();
    host.deliver(0, pose(root, 1.0));
    assert_eq!(position(host.server(), root).x, 20.0, "a stale pose won");
    let detector = find(&host, "Workspace", "Part.Click");
    host.deliver(0, ToServer::DragEnd { detector });
    host.deliver(0, ToServer::Kick { message: None });
    host.deliver(0, ToServer::Kick { message: None });
    lines(host.server());
    step(&mut host);
    host.deliver(0, fire(event, vec![NetValue::Number(1.0)]));
    host.deliver(0, pose(root, 1.0));
    host.deliver(9, fire(event, vec![NetValue::Number(1.0)]));
    assert!(lines(host.server()).is_empty());
}

const SEATS: &str = r#"
    local function seat(name, x)
        local s = Instance.new("Seat")
        s.Name, s.Anchored, s.Position = name, true, Vector3.new(x, 50, 60)
        s.Parent = workspace
        return s
    end
    local plain = Instance.new("Part")
    plain.Name, plain.Anchored, plain.Position = "Plain", true, Vector3.new(0, 50, 60)
    plain.Parent = workspace
    seat("Free", 20)
    seat("Other", 40)
    seat("Off", 60).Disabled = true
    local taken = seat("Taken", 80)
    local players = game:GetService("Players")
    task.spawn(function()
        local b = players:WaitForChild("B")
        local c = b.Character or b.CharacterAdded:Wait()
        taken:Sit(c:WaitForChild("Humanoid"))
    end)
"#;

fn welds(host: &ServerHost) -> Vec<String> {
    host.server()
        .run_extra_script(
            r#"local out = {}
            for _, seat in workspace:GetChildren() do
                local weld = seat:FindFirstChild("SeatWeld")
                if weld then table.insert(out, seat.Name .. " " .. weld.Part1.Parent.Name) end
            end
            table.sort(out)
            print(table.concat(out, ", "))"#,
        )
        .unwrap();
    lines(host.server())
}

fn sit(seat: InstanceId) -> ToServer {
    ToServer::Sit { seat }
}

#[test]
fn a_client_cant_sit_on_what_is_no_free_seat() {
    let mut host = host_with(SEATS, &Options::default());
    assert_eq!(welds(&host), ["Taken B"]);
    for name in ["Plain", "Taken"] {
        let seat = find(&host, "Workspace", name);
        let (changed, said) = changes(&mut host, sit(seat));
        assert!(
            changed == 0 && said.is_empty(),
            "{name}: {changed} {said:?}"
        );
    }
    assert_eq!(welds(&host), ["Taken B"]);
    let free = find(&host, "Workspace", "Free");
    host.deliver(0, sit(free));
    assert_eq!(welds(&host), ["Free A, Taken B"]);
}

#[test]
fn a_client_can_ask_for_a_disabled_seat() {
    let mut host = host_with(SEATS, &Options::default());
    let off = find(&host, "Workspace", "Off");
    host.deliver(0, sit(off));
    assert_eq!(welds(&host), ["Off A, Taken B"]);
}

#[test]
fn a_player_without_a_character_sits_nowhere() {
    let mut host = host_with(SEATS, &Options::default());
    host.server()
        .run_extra_script("game:GetService('Players').A.Character = nil")
        .unwrap();
    step(&mut host);
    lines(host.server());
    let free = find(&host, "Workspace", "Free");
    let (changed, said) = changes(&mut host, sit(free));
    assert!(changed == 0 && said.is_empty(), "{changed} {said:?}");
    assert_eq!(welds(&host), ["Taken B"]);
}

#[test]
fn a_flood_of_sits_seats_one_character_once() {
    let mut host = host_with(SEATS, &Options::default());
    let [free, other] = ["Free", "Other"].map(|name| find(&host, "Workspace", name));
    for _ in 0..2000 {
        host.deliver(0, sit(free));
        host.deliver(0, sit(other));
    }
    assert!(lines(host.server()).is_empty());
    for _ in 0..120 {
        step(&mut host);
    }
    assert_eq!(welds(&host), ["Free A, Taken B"]);
    assert!(host.is_connected(0) && host.is_connected(1));
}

#[test]
fn a_script_named_with_a_nul_keeps_the_name_before_it_and_runs() {
    let mut server = Server::new(&Options::default()).unwrap();
    let services = "ServerScriptService";
    add_script(&server, services, "Work", "print('ran', #script.Name)");
    add_script(
        &server,
        services,
        "Setup",
        r#"
        for _, name in { "\0", "A\0B" } do
            local copy = script.Parent.Work:Clone()
            copy.Name = name
            copy.Parent = script.Parent
        end
        "#,
    );
    server.start();
    let mut host = ServerHost::new(server);
    for _ in 0..3 {
        step(&mut host);
    }
    let mut ran = lines(host.server());
    ran.sort();
    assert_eq!(ran, ["ran 0", "ran 1", "ran 4"]);
}
