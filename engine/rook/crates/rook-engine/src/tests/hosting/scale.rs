use std::time::{Duration, Instant};

use super::*;

const SIZES: [usize; 2] = [200, 2000];
const FRAMES: usize = 240;

struct Budget {
    load: Duration,
    join: Duration,
    p50: Duration,
    p95: Duration,
    replication: Duration,
    replication_frames: usize,
    heap_kb: f64,
}

const BUDGET: Budget = Budget {
    load: Duration::from_secs(5),
    join: Duration::from_secs(2),
    p50: Duration::from_millis(20),
    p95: Duration::from_millis(50),
    replication: Duration::from_millis(500),
    replication_frames: 2,
    heap_kb: 2048.0,
};

#[derive(Debug)]
struct Measured {
    load: Duration,
    join: Duration,
    p50: Duration,
    p95: Duration,
    replication: Duration,
    replication_frames: usize,
    heap_kb: f64,
}

fn world(parts: usize) -> String {
    format!(
        "local floor = Instance.new('Part')
        floor.Anchored = true
        floor.Size = Vector3.new(512, 1, 512)
        floor.Position = Vector3.new(0, -0.5, 0)
        floor.Parent = workspace
        local folder = Instance.new('Folder')
        folder.Name = 'Scale'
        for i = 1, {parts} do
            local part = Instance.new('Part')
            part.Name = 'P' .. i
            part.Size = Vector3.new(1, 1, 1)
            part.Anchored = i % 10 ~= 0
            part.Position = Vector3.new(i % 50 * 3 - 75, 3, i // 50 * 3 - 60)
            part.Parent = folder
        end
        folder.Parent = workspace"
    )
}

fn marked(dm: &DataModel) -> usize {
    let w = dm.runtime().world();
    let ws = w.dom.find_service("Workspace").unwrap();
    let Some(folder) = w.dom.find_first_child(ws, "Scale", false) else {
        return 0;
    };
    w.dom
        .children(folder)
        .iter()
        .filter(|&&part| w.dom.attribute(part, "Mark").is_some())
        .count()
}

fn measure(parts: usize, extra: &str) -> Measured {
    let started = Instant::now();
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    add_script(&server, "ServerScriptService", "World", &world(parts));
    if !extra.is_empty() {
        add_script(&server, "ServerScriptService", "Extra", extra);
    }
    server.start();
    let mut session = Session::new(server, Options::default());
    session.step();
    let load = started.elapsed();

    let started = Instant::now();
    session.join("A", 1).unwrap();
    session.step();
    let join = started.elapsed();
    session.run_for(1.0);

    let mut frames: Vec<Duration> = (0..FRAMES)
        .map(|_| {
            let started = Instant::now();
            session.step();
            started.elapsed()
        })
        .collect();
    frames.sort_unstable();

    let started = Instant::now();
    session
        .server()
        .run_extra_script(
            "for _, part in workspace.Scale:GetChildren() do part:SetAttribute('Mark', true) end",
        )
        .unwrap();
    let mut replication_frames = 0;
    while marked(session.client(0).unwrap()) < parts && replication_frames < 120 {
        session.step();
        replication_frames += 1;
    }
    let replication = started.elapsed();
    assert_eq!(marked(session.client(0).unwrap()), parts);

    lines(session.server());
    session
        .server()
        .run_extra_script("print(gcinfo())")
        .unwrap();
    let heap_kb = lines(session.server()).last().unwrap().parse().unwrap();

    Measured {
        load,
        join,
        p50: frames[FRAMES / 2],
        p95: frames[FRAMES * 95 / 100],
        replication,
        replication_frames,
        heap_kb,
    }
}

fn over(measured: &Measured, budget: &Budget) -> Vec<&'static str> {
    [
        ("load", measured.load > budget.load),
        ("join", measured.join > budget.join),
        ("p50", measured.p50 > budget.p50),
        ("p95", measured.p95 > budget.p95),
        ("replication", measured.replication > budget.replication),
        (
            "replication frames",
            measured.replication_frames > budget.replication_frames,
        ),
        ("heap", measured.heap_kb > budget.heap_kb),
    ]
    .into_iter()
    .filter_map(|(name, over)| over.then_some(name))
    .collect()
}

#[test]
fn fixed_scenes_load_step_and_replicate_within_their_budget() {
    for parts in SIZES {
        let measured = measure(parts, "");
        println!("{parts} parts: {measured:?}");
        assert_eq!(
            over(&measured, &BUDGET),
            Vec::<&str>::new(),
            "{parts} parts"
        );
    }
}

#[test]
fn the_frame_budget_fails_a_server_that_wastes_every_frame() {
    let slow = "game:GetService('RunService').Heartbeat:Connect(function()
        local stop = os.clock() + 0.06
        while os.clock() < stop do end
    end)";
    let failed = over(&measure(SIZES[0], slow), &BUDGET);
    assert!(failed.contains(&"p50"), "{failed:?}");
    assert!(failed.contains(&"p95"), "{failed:?}");
}
