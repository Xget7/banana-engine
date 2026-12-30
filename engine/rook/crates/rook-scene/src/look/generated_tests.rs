use std::sync::Arc;

use glam::Vec3;
use rook_content::Resolver;
use rook_engine::session::Session;
use rook_engine::{DataModel, Options};
use rook_render::DrawShape;

use crate::SceneCache;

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

const INSPECT: &str = r#"
local assets = game:GetService("AssetService")
for _, name in {"Early", "Late", "Mine"} do
    local part = workspace:FindFirstChild(name)
    if part then
        local ok = pcall(function() return assets:CreateEditableMeshAsync(part.MeshContent) end)
        print(name, part.MeshContent.SourceType.Name, part.MeshContent.Uri, ok)
    end
end
"#;

fn server(session: &mut Session, script: &str) {
    session
        .server_mut()
        .run_extra_script(&format!("{MAKE}{script}"))
        .unwrap();
    session.run_for(0.2);
}

fn client(session: &mut Session, index: usize) -> &mut DataModel {
    session.client_mut(index).unwrap()
}

fn collect(session: &mut Session) {
    client(session, 0).runtime().lua().gc_collect().unwrap();
    client(session, 0).runtime().lua().gc_collect().unwrap();
    session.run_for(0.2);
}

fn uri(dm: &DataModel, name: &str) -> String {
    let world = dm.runtime().world();
    let workspace = world.dom.find_service("Workspace").unwrap();
    let part = world.dom.find_first_child(workspace, name, false).unwrap();
    let content = world.dom.content_property(part, "MeshContent");
    content.unwrap()
}

fn held(dm: &DataModel, uri: &str) -> bool {
    let id = rook_dom::generated_content_id(uri).unwrap();
    dm.runtime().world().dom.generated_mesh(id).is_some()
}

fn drawn(dm: &mut DataModel, cache: &mut SceneCache, name: &str) -> Vec3 {
    let _ = cache.update(dm, Vec3::ZERO);
    let id = {
        let world = dm.runtime().world();
        let workspace = world.dom.find_service("Workspace").unwrap();
        world.dom.find_first_child(workspace, name, false).unwrap()
    };
    let part = cache.scene.parts[cache.index[&id]];
    let DrawShape::File(hash) = part.shape else {
        panic!("{name} should draw as a mesh, got {:?}", part.shape);
    };
    let points = cache.scene.meshes[&hash].positions.iter();
    let (lo, hi) = points.fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), &p| {
        (lo.min(p.into()), hi.max(p.into()))
    });
    hi - lo
}

fn cache(dm: &mut DataModel) -> SceneCache {
    let content = Arc::new(Resolver::new(rook_content::Config::empty()));
    SceneCache::for_data_model(dm, &content, Vec3::ZERO)
}

#[test]
fn a_client_draws_the_servers_generated_meshes_as_its_own_private_copies() {
    let mut dm = DataModel::new(&Options::default()).unwrap();
    dm.start();
    let mut session = Session::new(dm, Options::default());
    session.join("First", 1).unwrap();
    client(&mut session, 0)
        .run_extra_script(&format!("{MAKE}piece('Mine', 9)"))
        .unwrap();
    server(&mut session, "piece('Early', 4)");
    server(
        &mut session,
        "local late = piece('Late', 6); local copy = late:Clone(); \
         copy.Name = 'Copy'; copy.Parent = workspace",
    );
    session.join("Second", 2).unwrap();
    session.run_for(0.2);

    for index in [0, 1] {
        let dm = client(&mut session, index);
        let mut cache = cache(dm);
        for (name, size) in [
            ("Early", Vec3::new(2.0, 4.0, 4.0)),
            ("Late", Vec3::new(3.0, 6.0, 6.0)),
            ("Copy", Vec3::new(3.0, 6.0, 6.0)),
        ] {
            let got = drawn(dm, &mut cache, name);
            assert!((got - size).length() < 1e-3, "client {index} {name}: {got}");
        }
        assert_eq!(uri(dm, "Late"), uri(dm, "Copy"));
        dm.take_log();
        dm.run_extra_script("print(workspace.Late.MeshSize)")
            .unwrap();
        assert_eq!(dm.take_log()[0].message, "0.5, 1, 1");
        dm.run_extra_script(INSPECT).unwrap();
        let log: Vec<String> = dm.take_log().into_iter().map(|e| e.message).collect();
        let private = |name: &str| format!("{name} None nil false");
        assert_eq!(log[..2], [private("Early"), private("Late")]);
        assert_eq!(log.get(2), (index == 0).then(|| private("Mine")).as_ref());
    }
    let mine = client(&mut session, 0);
    let mut own = cache(mine);
    let got = drawn(mine, &mut own, "Mine");
    assert!((got - Vec3::new(4.5, 9.0, 9.0)).length() < 1e-3, "{got}");

    let early = uri(client(&mut session, 0), "Early");
    let late = uri(client(&mut session, 0), "Late");
    server(&mut session, "workspace.Late:Destroy()");
    assert!(
        held(client(&mut session, 0), &late),
        "the copy still uses it"
    );
    server(&mut session, "workspace.Copy:ApplyMesh(workspace.Early)");
    collect(&mut session);
    assert!(!held(client(&mut session, 0), &late), "replaced");
    assert!(held(client(&mut session, 0), &early));
    server(
        &mut session,
        "workspace.Copy:Destroy(); workspace.Early:Destroy()",
    );
    collect(&mut session);
    assert!(!held(client(&mut session, 0), &early), "destroyed");
}
