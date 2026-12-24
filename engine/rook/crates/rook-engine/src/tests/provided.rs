use rook_dom::Dom;

use crate::session::Session;
use crate::{DataModel, Options};

fn saved(dom: &Dom) -> Vec<String> {
    let weak = rook_formats::from_dom(dom, dom.children(dom.root()));
    let root = weak.root_ref();
    let mut names: Vec<_> = weak
        .descendants()
        .filter(|i| i.referent() != root)
        .map(|i| format!("{} {}", i.class, i.name))
        .collect();
    names.sort();
    names
}

#[test]
fn what_studio_provides_is_there_at_start_and_never_saved() {
    let mut place = Dom::new();
    let gui = place.get_service("GuiService").unwrap();
    let own = place.create_by_name("ScreenshotHud").unwrap();
    place.set_name(own, "ScreenshotHud".into()).unwrap();
    place.set_parent(own, Some(gui)).unwrap();
    let weak = rook_formats::from_dom(&place, place.children(place.root()));
    let bytes = rook_formats::save(&weak, rook_formats::Format::Xml).unwrap();

    let loaded = DataModel::load_place(&bytes, &Options::default()).unwrap();
    let world = loaded.runtime().world();
    let dom = &world.dom;
    for service in ["Stats", "MemStorageService", "ConfigureServerService"] {
        let id = dom.find_service(service).unwrap();
        assert!(dom.only_provided(id), "{service}");
    }
    let names = saved(dom);
    assert!(names.contains(&"ScreenshotHud ScreenshotHud".to_owned()));
    let provided: Vec<_> = names
        .iter()
        .filter(|n| n.starts_with("Stats") || n.starts_with("MemStorage"))
        .collect();
    assert!(provided.is_empty(), "{provided:?}");
}

#[test]
fn each_side_of_a_session_provides_its_own() {
    let mut server = DataModel::new(&Options::default()).unwrap();
    server.start();
    let mut session = Session::new(server, Options::default());
    session.join("Player1", 1).unwrap();
    session.step();
    let world = session.client(0).unwrap().runtime().world();
    let dom = &world.dom;
    assert!(dom.find_service("ConfigureServerService").is_none());
    let stats = dom.find_service("Stats").unwrap();
    let performance = dom.children(stats).iter();
    let performance = performance.filter(|&&c| dom.name(c) == "PerformanceStats");
    assert_eq!(performance.count(), 1);
}
