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
