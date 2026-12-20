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
        local tree = screen:GetLayoutNodeTree()
        print("root", tree.Instance == screen, tree.ClassName, tree.Name,
            tree.AbsolutePosition, tree.AbsoluteSize, #tree.Children)
        local rootNode = tree.Children[1]
        print("bounds", rootNode.ClassName, rootNode.Name, rootNode.AbsolutePosition,
            rootNode.AbsoluteSize, rootNode.Visible, #rootNode.Children)
        local action = rootNode.Children[1]
        print("flattened", action.ClassName, action.Name, action.AbsolutePosition,
            action.AbsoluteSize, action.Visible, #action.Children)
        local hiddenNode = rootNode.Children[2]
        print("hidden", hiddenNode.Name, hiddenNode.Visible)
        local field = tree.Children[2]
        print("order", field.Name, field.ClassName, field.AbsolutePosition,
            field.AbsoluteSize, field.Visible)
        root.Position = UDim2.fromOffset(10, 120)
        task.wait(0.05)
        local moved = screen:GetLayoutNodeTree()
        local movedRoot = moved.Children[1]
        print("moved", movedRoot.AbsolutePosition, movedRoot ~= rootNode,
            moved.Children[1] ~= rootNode.Children[1])
        root.Visible = false
        task.wait(0.05)
        local hiddenTree = screen:GetLayoutNodeTree()
        print("parent hidden", hiddenTree.Visible, hiddenTree.Children[1].Visible,
            #hiddenTree.Children[1].Children)
        local frame = Instance.new("Frame")
        local ok1, err1 = pcall(function() return frame:GetLayoutNodeTree() end)
        local ok2, err2 = pcall(function() return screen.GetLayoutNodeTree() end)
        print("bad", ok1, err1)
        print("dot", ok2, err2)
        print("focus", box:IsFocused(), uis:GetFocusedTextBox() == box)
        box:ReleaseFocus()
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

/// GetLayoutNodeTree reports the laid-out tree with bounds and inherited
/// visibility through Folders, updates after a move, leaves TextBox focus
/// alone, and matches each client's viewport size.
#[test]
fn layout_node_tree_reports_bounds_visibility_and_updates_on_two_viewports() {
    let (session, small, large) = tree_session();
    let small_lines = lines(session.client(small).unwrap());
    let large_lines = lines(session.client(large).unwrap());
    assert_eq!(
        small_lines,
        [
            "root true ScreenGui TreeHud 0, 0 320, 542 2",
            "bounds Frame Root 80, 135.5 160, 271 true 2",
            "flattened TextButton Action 160, 271 80, 67.75 true 0",
            "hidden Hidden false",
            "order Field TextBox 0, 400 100, 30 true",
            "moved 10, 120 true true",
            "parent hidden true false 2",
            "bad false GetLayoutNodeTree is not a valid member of Frame \"Frame\"",
            "dot false Expected ':' not '.' calling member function GetLayoutNodeTree",
            "focus true true",
        ]
    );
    assert_eq!(
        large_lines,
        [
            "root true ScreenGui TreeHud 0, 0 1920, 1022 2",
            "bounds Frame Root 480, 255.5 960, 511 true 2",
            "flattened TextButton Action 960, 511 480, 127.75 true 0",
            "hidden Hidden false",
            "order Field TextBox 0, 400 100, 30 true",
            "moved 10, 120 true true",
            "parent hidden true false 2",
            "bad false GetLayoutNodeTree is not a valid member of Frame \"Frame\"",
            "dot false Expected ':' not '.' calling member function GetLayoutNodeTree",
            "focus true true",
        ]
    );
}

/// A server's own LayerCollector tree is laid out and returned too, with
/// its own instances.
#[test]
fn layout_node_tree_works_on_a_layer_collector_on_the_server() {
    let server = Server::new(&Options::default()).unwrap();
    server
        .run_extra_script(
            r#"
            local starter = game:GetService("StarterGui")
            local screen = Instance.new("ScreenGui")
            screen.Name = "ServerGui"
            screen.Parent = starter
            local frame = Instance.new("Frame")
            frame.Name = "Panel"
            frame.Size = UDim2.fromOffset(100, 50)
            frame.Parent = screen
            local tree = screen:GetLayoutNodeTree()
            local child = tree.Children[1]
            print("server", tree.Instance == screen, tree.ClassName, tree.Name,
                #tree.Children, child.Instance == frame, child.Name,
                child.AbsoluteSize, child.Visible)
            "#,
        )
        .unwrap();
    assert_eq!(
        lines(&server),
        ["server true ScreenGui ServerGui 1 true Panel 100, 50 true"]
    );
}
