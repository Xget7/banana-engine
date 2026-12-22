use crate::tests::*;

fn tree_session() -> (Session, usize, usize) {
    let mut server = Server::new(&Options::default()).unwrap();
    use_r6(&server);
    let starter = service(&server, "StarterPlayer");
    let scripts = add_under(
        &server,
        starter,
        "StarterPlayerScripts",
        "StarterPlayerScripts",
        "",
    );
    add_under(
        &server,
        scripts,
        "LocalScript",
        "TreeProbe",
        r#"
        local uis = game:GetService("UserInputService")
        local player = game:GetService("Players").LocalPlayer
        local gui = player:WaitForChild("PlayerGui")
        local screen = Instance.new("ScreenGui")
        screen.Name = "TreeHud"
        screen.Parent = gui
        local root = Instance.new("Frame")
        root.Name = "Root"
        root.Size = UDim2.fromScale(0.5, 0.5)
        root.Position = UDim2.fromScale(0.25, 0.25)
        root.Parent = screen
        local folder = Instance.new("Folder")
        folder.Parent = root
        local child = Instance.new("TextButton")
        child.Name = "Action"
        child.Size = UDim2.fromScale(0.5, 0.25)
        child.Position = UDim2.fromScale(0.5, 0.5)
        child.Parent = folder
        local hidden = Instance.new("Frame")
        hidden.Name = "Hidden"
        hidden.Visible = false
        hidden.Parent = root
        local box = Instance.new("TextBox")
        box.Name = "Field"
        box.Size = UDim2.fromOffset(100, 30)
        box.Position = UDim2.fromOffset(0, 400)
        box.Parent = screen
        task.wait(0.1)
        box:CaptureFocus()
        assert(box:IsFocused() and uis:GetFocusedTextBox() == box)
        print("denied", pcall(function() return screen:GetLayoutNodeTree() end))
        print("extra", pcall(function() return screen:GetLayoutNodeTree("extra") end))
        local frame = Instance.new("Frame")
        print("bad", pcall(function() return frame:GetLayoutNodeTree() end))
        print("dot", pcall(function() return screen.GetLayoutNodeTree() end))
        print("focus", box:IsFocused(), uis:GetFocusedTextBox() == box)
        "#,
    );
    server.start();
    let mut session = Session::new(server, Options::default());
    let small = session.join("Small", 1).unwrap();
    let large = session.join("Large", 2).unwrap();
    session.client_mut(small).unwrap().set_viewport(320, 600);
    session.client_mut(large).unwrap().set_viewport(1920, 1080);
    session.run_for(0.7);
    (session, small, large)
}

fn tree_of(session: &mut Session, index: usize) -> rook_gui::LayoutNode {
    let client = session.client_mut(index).unwrap();
    let gui = hud(client);
    let mut w = client.runtime.world_mut();
    let w = &mut *w;
    w.gui.sync_for(&mut w.dom, gui);
    w.gui.layout_node_tree(&w.dom, gui).unwrap()
}

fn hud(client: &DataModel) -> rook_dom::InstanceId {
    let w = client.runtime.world();
    let player = w.dom.local_player().unwrap();
    let gui = w.dom.find_first_child(player, "PlayerGui", false).unwrap();
    w.dom.find_first_child(gui, "TreeHud", false).unwrap()
}

fn set_root(session: &mut Session, index: usize, name: &str, value: rook_types::Value) {
    let client = session.client_mut(index).unwrap();
    let hud = hud(client);
    let root = client
        .runtime
        .world()
        .dom
        .find_first_child(hud, "Root", false)
        .unwrap();
    client.set_property(root, name, value);
}

fn bounds(node: &rook_gui::LayoutNode) -> [f32; 4] {
    [node.position.x, node.position.y, node.size.x, node.size.y]
}

#[test]
fn layout_node_tree_reports_bounds_visibility_and_updates_on_two_viewports() {
    let (mut session, small, large) = tree_session();
    for (index, width, height) in [(small, 320.0, 542.0), (large, 1920.0, 1022.0)] {
        assert_eq!(
            lines(session.client(index).unwrap()),
            [
                "denied false Internal Permission is required for this feature.",
                "extra false Internal Permission is required for this feature.",
                "bad false GetLayoutNodeTree is not a valid member of Frame \"Frame\"",
                "dot false Expected ':' not '.' calling member function GetLayoutNodeTree",
                "focus true true",
            ]
        );
        let tree = tree_of(&mut session, index);
        assert_eq!(
            (tree.class_name.as_str(), tree.name.as_str()),
            ("ScreenGui", "TreeHud")
        );
        assert_eq!(bounds(&tree), [0.0, 0.0, width, height]);
        let [root, field] = &tree.children[..] else {
            panic!("{tree:?}");
        };
        assert_eq!(
            (root.class_name.as_str(), root.name.as_str(), root.visible),
            ("Frame", "Root", true)
        );
        assert_eq!(
            bounds(root),
            [width / 4.0, height / 4.0, width / 2.0, height / 2.0]
        );
        let [action, hidden] = &root.children[..] else {
            panic!("{root:?}");
        };
        assert_eq!(
            (
                action.class_name.as_str(),
                action.name.as_str(),
                action.visible,
                action.children.len()
            ),
            ("TextButton", "Action", true, 0)
        );
        assert_eq!(
            bounds(action),
            [width / 2.0, height / 2.0, width / 4.0, height / 8.0]
        );
        assert_eq!((hidden.name.as_str(), hidden.visible), ("Hidden", false));
        assert_eq!((field.name.as_str(), field.visible), ("Field", true));
        assert_eq!(bounds(field), [0.0, 400.0, 100.0, 30.0]);

        set_root(
            &mut session,
            index,
            "Position",
            rook_types::Value::UDim2(rook_types::UDim2::new(0.0, 10, 0.0, 120)),
        );
        let moved = tree_of(&mut session, index);
        assert_eq!(bounds(&moved.children[0])[..2], [10.0, 120.0]);
        set_root(
            &mut session,
            index,
            "Visible",
            rook_types::Value::Bool(false),
        );
        let hidden = tree_of(&mut session, index);
        assert!(hidden.visible && !hidden.children[0].visible);
        assert!(hidden.children[0].children.iter().all(|c| !c.visible));
        assert_eq!(hidden.children[0].children.len(), 2);
    }
}

#[test]
fn layout_node_tree_is_denied_on_the_server() {
    let server = Server::new(&Options::default()).unwrap();
    server
        .run_extra_script(
            r#"
            local screen = Instance.new("ScreenGui")
            screen.Parent = game:GetService("StarterGui")
            print(pcall(function() return screen:GetLayoutNodeTree() end))
            "#,
        )
        .unwrap();
    assert_eq!(
        lines(&server),
        ["false Internal Permission is required for this feature."]
    );
}
