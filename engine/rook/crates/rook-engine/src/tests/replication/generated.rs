use crate::session::Session;
use crate::{DataModel, Options};

const MAKE: &str = r#"
local function piece(name, size)
    local part = Instance.new("Part")
    part.Size = Vector3.one * size
    local sites = {Vector3.new(-1, 0, 0), Vector3.new(1, 0, 0)}
    local made = game:GetService("GeometryService"):FragmentAsync(part, sites)[1].Instance
    made.Name = name
    made.Anchored = true
    made.Parent = workspace
    return made
end
"#;

fn settle(session: &mut Session) {
    for _ in 0..4 {
        session.server().runtime().lua().gc_collect().unwrap();
        session
            .client(0)
            .unwrap()
            .runtime()
            .lua()
            .gc_collect()
            .unwrap();
        session.run_for(0.1);
    }
}

fn sweep(session: &mut Session) {
    settle(session);
    for dm in [session.server(), session.client(0).unwrap()] {
        dm.runtime().world_mut().dom.sweep_generated_meshes();
    }
}

fn run(dm: &DataModel, script: &str) {
    dm.run_extra_script(&format!("{MAKE}{script}")).unwrap();
}

fn mesh(dm: &DataModel, name: &str) -> u64 {
    let world = dm.runtime().world();
    let workspace = world.dom.find_service("Workspace").unwrap();
    let part = world.dom.find_first_child(workspace, name, false).unwrap();
    let uri = world.dom.content_property(part, "MeshContent").unwrap();
    rook_dom::generated_content_id(&uri).unwrap()
}

fn counts(session: &Session) -> [usize; 2] {
    let server = session
        .server()
        .runtime()
        .world()
        .dom
        .generated_mesh_count();
    let client = session
        .client(0)
        .unwrap()
        .runtime()
        .world()
        .dom
        .generated_mesh_count();
    [server, client]
}

fn held<const N: usize>(dm: &DataModel, meshes: [u64; N]) -> [bool; N] {
    let world = dm.runtime().world();
    meshes.map(|id| world.dom.generated_mesh(id).is_some())
}

#[test]
fn a_generated_mesh_lasts_as_long_as_an_instance_has_it() {
    let mut dm = DataModel::new(&Options::default()).unwrap();
    dm.start();
    let mut session = Session::new(dm, Options::default());
    session.join("First", 1).unwrap();

    for _ in 0..5 {
        run(session.server_mut(), "piece('Brief', 4)");
        run(session.client_mut(0).unwrap(), "piece('Own', 4)");
        settle(&mut session);
        let brief = mesh(session.server(), "Brief");
        let own = mesh(session.client(0).unwrap(), "Own");
        run(session.server_mut(), "workspace.Brief:Destroy()");
        run(session.client_mut(0).unwrap(), "workspace.Own:Destroy()");
        sweep(&mut session);
        assert_eq!(held(session.server(), [brief]), [false]);
        assert_eq!(held(session.client(0).unwrap(), [brief, own]), [false; 2]);
    }

    run(
        session.server_mut(),
        "piece('Loose', 5); piece('Source', 6); piece('Held', 7); piece('Taker', 3)",
    );
    settle(&mut session);
    let names = ["Loose", "Source", "Held", "Taker"];
    let [loose, source, dead, taker] = names.map(|name| mesh(session.server(), name));
    run(
        session.server_mut(),
        r#"
        _G.loose = workspace.Loose
        _G.loose.Parent = nil
        local copy = workspace.Source:Clone()
        copy.Name = "Copy"
        copy.Parent = workspace
        workspace.Source:Destroy()
        _G.held = workspace.Held
        _G.held:Destroy()
        "#,
    );
    sweep(&mut session);
    let all = [loose, source, dead, taker];
    assert_eq!(held(session.server(), all), [true; 4]);
    assert_eq!(held(session.client(0).unwrap(), [source]), [true]);

    run(
        session.server_mut(),
        "workspace.Taker:ApplyMesh(_G.held); _G.held = nil",
    );
    sweep(&mut session);
    assert_eq!(held(session.server(), all), [true, true, true, false]);
    assert_eq!(
        held(session.client(0).unwrap(), [dead, taker]),
        [true, false]
    );

    run(
        session.server_mut(),
        "_G.loose:Destroy(); _G.loose = nil; workspace.Copy:Destroy(); workspace.Taker:Destroy()",
    );
    sweep(&mut session);
    assert_eq!(held(session.server(), all), [false; 4]);
    assert_eq!(
        held(session.client(0).unwrap(), [source, dead, taker]),
        [false; 3]
    );
}

#[test]
fn a_destroyed_source_a_client_script_holds_keeps_its_mesh_until_the_last_reference_goes() {
    let mut dm = DataModel::new(&Options::default()).unwrap();
    dm.start();
    let mut session = Session::new(dm, Options::default());
    session.join("First", 1).unwrap();

    run(session.server_mut(), "piece('Source', 6)");
    settle(&mut session);
    let source = mesh(session.server(), "Source");
    run(
        session.client_mut(0).unwrap(),
        "_G.kept = workspace:WaitForChild('Source'); _G.taker = piece('Taker', 3)",
    );
    let own = mesh(session.client(0).unwrap(), "Taker");
    run(session.server_mut(), "workspace.Source:Destroy()");
    sweep(&mut session);
    assert_eq!(held(session.server(), [source]), [false]);
    assert_eq!(held(session.client(0).unwrap(), [source]), [true]);

    run(
        session.client_mut(0).unwrap(),
        "_G.taker:ApplyMesh(_G.kept)",
    );
    sweep(&mut session);
    assert_eq!(mesh(session.client(0).unwrap(), "Taker"), source);
    assert_eq!(
        held(session.client(0).unwrap(), [source, own]),
        [true, false]
    );

    run(session.client_mut(0).unwrap(), "_G.kept = nil");
    settle(&mut session);
    assert_eq!(held(session.client(0).unwrap(), [source]), [true]);
    let [server, client] = counts(&session);

    run(
        session.client_mut(0).unwrap(),
        "_G.taker:Destroy(); _G.taker = nil",
    );
    settle(&mut session);
    assert_eq!(held(session.client(0).unwrap(), [source]), [false]);
    assert_eq!(counts(&session), [server, client - 1]);
}

fn client_lua(session: &mut Session, script: &str) {
    session.client(0).unwrap().take_log();
    run(session.client_mut(0).unwrap(), script);
    let log = session.client(0).unwrap().take_log();
    let failed: Vec<_> = (log.iter())
        .filter(|e| e.kind == rook_lua::MessageType::Error)
        .map(|e| &e.message)
        .collect();
    assert!(failed.is_empty(), "{script}: {failed:?}");
}

fn sizes(session: &Session) -> [usize; 2] {
    let client = session.client(0).unwrap().runtime();
    [
        client.world().dom.len(),
        client.world().dom.generated_mesh_count(),
    ]
}

fn hidden_piece(session: &mut Session, take: &str) {
    run(
        session.server_mut(),
        "local model = Instance.new('Model'); model.Name = 'Model'
        piece('Piece', 4).Parent = model; model.Parent = workspace",
    );
    settle(session);
    client_lua(
        session,
        &format!("local model = workspace:WaitForChild('Model'); {take}"),
    );
    run(
        session.server_mut(),
        "_G.model = workspace.Model; _G.model.Parent = game:GetService('ServerStorage')",
    );
    settle(session);
}

fn destroy_hidden(session: &mut Session) {
    run(session.server_mut(), "_G.model:Destroy(); _G.model = nil");
    settle(session);
    settle(session);
}

#[test]
fn a_hidden_copy_whose_original_is_destroyed_is_freed_once_nothing_holds_it() {
    let mut dm = DataModel::new(&Options::default()).unwrap();
    dm.start();
    dm.run_extra_script("game:GetService('Players').CharacterAutoLoads = false")
        .unwrap();
    let mut session = Session::new(dm, Options::default());
    session.join("First", 1).unwrap();
    hidden_piece(&mut session, "");
    destroy_hidden(&mut session);
    let empty = sizes(&session);

    for _ in 0..20 {
        hidden_piece(&mut session, "");
        destroy_hidden(&mut session);
    }
    assert_eq!(sizes(&session), empty, "unheld");

    let cases = [
        (
            "held",
            "_G.kept = model; model.Destroying:Connect(function() _G.told = true end)",
            "local m = _G.kept; assert(not _G.told and m.Parent == nil and m.Piece.Parent == m)
            m.Parent = workspace; m.Parent = nil",
        ),
        (
            "held descendant",
            "_G.kept = model.Piece",
            "assert(_G.kept.Parent.Name == 'Model')",
        ),
        (
            "clone",
            "_G.kept = model",
            "local copy = _G.kept:Clone(); _G.kept = nil; assert(copy.Piece); copy:Destroy()",
        ),
        (
            "local descendants",
            "_G.kept = model; Instance.new('Part').Parent = model.Piece",
            "assert(_G.kept.Piece.Part)
            local late = Instance.new('Part'); Instance.new('Part').Parent = late
            late.Parent = _G.kept.Piece; Instance.new('Part').Parent = late",
        ),
        (
            "destroyed by the client afterwards",
            "_G.kept = model",
            "_G.kept:Destroy()",
        ),
    ];
    for (case, take, use_it) in cases {
        hidden_piece(&mut session, take);
        destroy_hidden(&mut session);
        assert_ne!(sizes(&session), empty, "{case}");
        client_lua(&mut session, use_it);
        client_lua(&mut session, "_G.kept = nil");
        settle(&mut session);
        settle(&mut session);
        assert_eq!(sizes(&session), empty, "{case}");
    }

    hidden_piece(&mut session, "_G.kept = model");
    destroy_hidden(&mut session);
    client_lua(&mut session, "_G.kept.Parent = workspace; _G.kept = nil");
    settle(&mut session);
    client_lua(
        &mut session,
        "assert(workspace.Model.Piece); workspace.Model.Parent = nil",
    );
    settle(&mut session);
    settle(&mut session);
    assert_eq!(sizes(&session), empty, "reparented");

    hidden_piece(&mut session, "_G.kept = model");
    run(session.server_mut(), "_G.model.Parent = workspace");
    settle(&mut session);
    client_lua(
        &mut session,
        "assert(workspace.Model == _G.kept); _G.kept = nil",
    );
    run(
        session.server_mut(),
        "_G.model.Parent = game:GetService('ServerStorage')",
    );
    settle(&mut session);
    destroy_hidden(&mut session);
    assert_eq!(sizes(&session), empty, "returned");

    hidden_piece(&mut session, "");
    run(
        session.server_mut(),
        "_G.piece = _G.model.Piece; _G.piece.Parent = game:GetService('ServerStorage')",
    );
    destroy_hidden(&mut session);
    run(session.server_mut(), "_G.piece.Parent = workspace");
    settle(&mut session);
    client_lua(&mut session, "assert(workspace:FindFirstChild('Piece'))");
    run(session.server_mut(), "_G.piece:Destroy(); _G.piece = nil");
    settle(&mut session);
    settle(&mut session);
    assert_eq!(sizes(&session), empty, "a child moved out first");

    let counts = |session: &Session| {
        let world = session.client(0).unwrap().runtime().world();
        (world.dom.len(), world.dom.editable_image_bytes())
    };
    let image = |session: &Session| {
        let mut world = session.client(0).unwrap().runtime().world_mut();
        let database = world.dom.database();
        let class = database.class_by_name("EditableImage").unwrap().id;
        world.dom.create(class)
    };
    let (len, bytes) = counts(&session);
    let destroyed = image(&session);
    let client = session.client(0).unwrap().runtime();
    client.world_mut().dom.destroy(destroyed).unwrap();
    settle(&mut session);
    assert_eq!(
        counts(&session),
        (len, bytes + 4),
        "a destroyed EditableImage"
    );
    let orphan = image(&session);
    let client = session.client(0).unwrap().runtime();
    client.world_mut().dom.abandon(orphan);
    settle(&mut session);
    assert_eq!(
        counts(&session),
        (len, bytes + 4),
        "an abandoned EditableImage"
    );
}

#[test]
fn a_returning_reference_does_not_keep_a_copy_nothing_holds() {
    let mut dm = DataModel::new(&Options::default()).unwrap();
    dm.start();
    dm.run_extra_script("game:GetService('Players').CharacterAutoLoads = false")
        .unwrap();
    let mut session = Session::new(dm, Options::default());
    session.join("First", 1).unwrap();
    client_lua(&mut session, "");
    run(session.server_mut(), "piece('First', 2):Destroy()");
    settle(&mut session);
    let empty = sizes(&session);
    for (case, clear, freed) in [
        ("kept by the reference", "", 0),
        ("cleared by the client", "_G.model.Link.Value = nil", 1),
    ] {
        run(
            session.server_mut(),
            "local model = Instance.new('Model'); model.Name = 'Model'
            _G.piece = piece('Piece', 4)
            local link = Instance.new('ObjectValue'); link.Name = 'Link'
            link.Value = _G.piece; link.Parent = model; model.Parent = workspace
            _G.model = model",
        );
        settle(&mut session);
        client_lua(
            &mut session,
            "_G.model = workspace:WaitForChild('Model'); _G.model:WaitForChild('Link')",
        );
        run(
            session.server_mut(),
            "local storage = game:GetService('ServerStorage')
            _G.model.Parent = storage; _G.piece.Parent = storage",
        );
        settle(&mut session);
        client_lua(&mut session, clear);
        settle(&mut session);
        let [before, _] = sizes(&session);
        run(session.server_mut(), "_G.piece:Destroy(); _G.piece = nil");
        settle(&mut session);
        settle(&mut session);
        let [hidden, _] = sizes(&session);
        assert_eq!(before - hidden, freed, "{case}: while hidden");
        run(session.server_mut(), "_G.model.Parent = workspace");
        settle(&mut session);
        client_lua(
            &mut session,
            &format!("assert((_G.model.Link.Value ~= nil) == {})", freed == 0),
        );
        run(session.server_mut(), "_G.model:Destroy(); _G.model = nil");
        client_lua(&mut session, "_G.model = nil");
        settle(&mut session);
        settle(&mut session);
        assert_eq!(sizes(&session), empty, "{case}: afterwards");
    }
}

#[test]
fn a_held_part_moved_out_of_a_hidden_model_keeps_it_as_parent_until_released() {
    let mut dm = DataModel::new(&Options::default()).unwrap();
    dm.start();
    let mut session = Session::new(dm, Options::default());
    session.join("First", 1).unwrap();

    run(session.server_mut(), "piece('Gone', 5); piece('Moved', 6)");
    settle(&mut session);
    let meshes = ["Gone", "Moved"].map(|name| mesh(session.server(), name));
    run(
        session.server_mut(),
        "local model = Instance.new('Model'); model.Name = 'Model'; model.Parent = workspace
        workspace.Gone.Parent = model; workspace.Moved.Parent = model",
    );
    settle(&mut session);
    client_lua(
        &mut session,
        "_G.kept = workspace:WaitForChild('Model'):WaitForChild('Moved')",
    );
    for step in [
        "_G.model = workspace.Model; _G.model.Parent = game:GetService('ServerStorage')",
        "_G.moved = _G.model.Moved; _G.moved.Parent = game:GetService('ServerStorage')",
        "_G.model:Destroy(); _G.model = nil",
        "_G.moved:Destroy(); _G.moved = nil",
    ] {
        run(session.server_mut(), step);
        sweep(&mut session);
        client_lua(&mut session, "assert(_G.kept.Parent.Name == 'Model')");
        assert_eq!(
            held(session.client(0).unwrap(), meshes),
            [true; 2],
            "{step}"
        );
    }

    client_lua(&mut session, "_G.kept = nil");
    sweep(&mut session);
    sweep(&mut session);
    assert_eq!(held(session.client(0).unwrap(), meshes), [false; 2]);
}

#[test]
fn a_rejoined_client_keeps_a_server_mesh_until_the_server_stops_drawing_it() {
    let mut dm = DataModel::new(&Options::default()).unwrap();
    dm.start();
    let mut session = Session::new(dm, Options::default());
    let first = session.join("First", 1).unwrap();
    run(session.server_mut(), "piece('Source', 6)");
    session.run_for(0.2);
    let source = mesh(session.server(), "Source");
    run(session.client_mut(first).unwrap(), "piece('Own', 4)");
    let own = mesh(session.client(first).unwrap(), "Own");
    assert_ne!(own, source);
    run(
        session.server_mut(),
        "_G.kept = workspace.Source:Clone(); _G.kept.Name = 'Kept'; workspace.Source:Destroy()",
    );
    assert!(session.leave(first));
    let rejoin = session.join("First", 1).unwrap();
    let settle_rejoined = |session: &mut Session| {
        for _ in 0..4 {
            session.server().runtime().lua().gc_collect().unwrap();
            let client = session.client(rejoin).unwrap();
            client.runtime().lua().gc_collect().unwrap();
            session.run_for(0.1);
        }
        for dm in [session.server(), session.client(rejoin).unwrap()] {
            dm.runtime().world_mut().dom.sweep_generated_meshes();
        }
    };
    settle_rejoined(&mut session);
    assert_eq!(held(session.server(), [source]), [true]);
    assert_eq!(
        held(session.client(rejoin).unwrap(), [source, own]),
        [false; 2]
    );

    run(
        session.server_mut(),
        "_G.kept.Parent = workspace; _G.kept = nil",
    );
    settle_rejoined(&mut session);
    let shared = |dm: &DataModel| dm.runtime().world().dom.shared_generated_mesh(source);
    let client = session.client(rejoin).unwrap();
    assert_eq!(mesh(client, "Kept"), source);
    assert_eq!(shared(client), shared(session.server()));

    run(
        session.client_mut(rejoin).unwrap(),
        "workspace.Kept:Destroy()",
    );
    settle_rejoined(&mut session);
    assert_eq!(held(session.client(rejoin).unwrap(), [source]), [true]);
    assert_eq!(held(session.server(), [source]), [true]);

    run(
        session.server_mut(),
        "local again = workspace.Kept:Clone(); again.Name = 'Again'; again.Parent = workspace",
    );
    settle_rejoined(&mut session);
    let client = session.client(rejoin).unwrap();
    assert_eq!(mesh(client, "Again"), source);
    assert_eq!(shared(client), shared(session.server()));

    run(
        session.server_mut(),
        "workspace.Kept:Destroy(); workspace.Again:Destroy()",
    );
    settle_rejoined(&mut session);
    assert_eq!(held(session.server(), [source]), [false]);
    assert_eq!(held(session.client(rejoin).unwrap(), [source]), [false]);
}
