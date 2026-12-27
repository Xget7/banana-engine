use crate::tests::*;

fn saved(dm: &DataModel) -> Vec<u8> {
    let world = dm.runtime().world();
    let weak = rook_formats::from_dom(&world.dom, world.dom.children(world.dom.root()));
    rook_formats::save(&weak, rook_formats::Format::Binary).unwrap()
}

fn open(place: &[u8]) -> Server {
    Server::load_place(place, &Options::default()).unwrap()
}

fn play(place: &[u8]) -> (Vec<String>, Vec<String>) {
    let mut server = open(place);
    server.start();
    let mut session = Session::new(server, Options::default());
    let client = session.join("A", 1).unwrap();
    session.run_for(0.5);
    (
        lines(session.server()),
        lines(session.client(client).unwrap()),
    )
}

#[test]
fn an_accepted_edit_reopens_and_a_round_leaves_nothing_behind() {
    let editor = Server::new(&Options::default()).unwrap();
    add_script(
        &editor,
        "ServerScriptService",
        "Round",
        r#"
        print(workspace.Accepted.Size, workspace:FindFirstChild("Transient"), workspace:GetAttribute("rounds"), _G.rounds)
        _G.rounds = 1
        workspace:SetAttribute("rounds", 1)
        workspace.Accepted.Size = Vector3.new(9, 9, 9)
        local made = Instance.new("Part")
        made.Name = "Transient"
        made.Anchored = true
        made.Parent = workspace
        "#,
    );
    add_local_script(
        &editor,
        "Watch",
        r#"
        workspace:WaitForChild("Transient")
        print(workspace.Accepted.Size, workspace:GetAttribute("rounds"))
        "#,
    );
    let editor = open(&saved(&editor));
    editor
        .run_extra_script(
            r#"
            local part = Instance.new("Part")
            part.Name = "Accepted"
            part.Anchored = true
            part.Size = Vector3.new(4, 1, 2)
            part.Parent = workspace
            "#,
        )
        .unwrap();
    let place = saved(&open(&saved(&editor)));

    for _ in 0..2 {
        let (server, client) = play(&place);
        assert_eq!(server, ["4, 1, 2 nil nil nil"]);
        assert_eq!(client, ["9, 9, 9 1"]);
    }
}

#[test]
fn an_opened_place_keeps_its_invalid_text_bytes() {
    let mut dom = rook_dom::Dom::new();
    let workspace = dom.get_service("Workspace").unwrap();
    let value = dom.create_by_name("StringValue").unwrap();
    dom.set_parent(value, Some(workspace)).unwrap();
    dom.set_property_by_name(value, "Value", rook_types::Value::String("q~z".into()))
        .unwrap();
    let weak = rook_formats::from_dom(&dom, &[workspace]);
    let mut place = rook_formats::save(&weak, rook_formats::Format::Binary).unwrap();
    let at = place.windows(3).position(|w| w == b"q~z").unwrap();
    place[at + 1] = 0xff;

    let server = open(&place);
    let world = server.runtime().world();
    let (weak, kept) =
        rook_formats::from_dom_keeping(&world.dom, world.dom.children(world.dom.root()));
    let saved = rook_formats::save_keeping(&weak, &kept, rook_formats::Format::Binary).unwrap();
    assert_eq!(saved.replaced, []);
    let again = rook_formats::load(&saved.bytes).unwrap();
    let stored: Vec<_> = again.skipped.iter().map(|skip| &*skip.stored).collect();
    assert_eq!(stored, [b"q\xffz"]);
}
