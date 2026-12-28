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

const FUTURE: &str = r#"<roblox version="4">
    <Item class="ReplicatedStorage" referent="RS"><Properties><string name="Name">ReplicatedStorage</string></Properties>
        <Item class="ObjectValue" referent="V1"><Properties>
            <string name="Name">ToGadget</string><Ref name="Value">G</Ref>
        </Properties></Item>
        <Item class="ObjectValue" referent="V2"><Properties>
            <string name="Name">ToInside</string><Ref name="Value">P</Ref>
        </Properties></Item>
        <Item class="ObjectValue" referent="V3"><Properties>
            <string name="Name">ToKnown</string><Ref name="Value">V1</Ref>
        </Properties></Item>
    </Item>
    <Item class="Workspace" referent="W"><Properties><string name="Name">Workspace</string></Properties>
        <Item class="FutureGadget" referent="G"><Properties>
            <string name="Name">Gadget</string><string name="FutureText">kept</string>
        </Properties>
            <Item class="Part" referent="P"><Properties>
                <string name="Name">Inside</string><bool name="Anchored">true</bool>
            </Properties>
                <Item class="Script" referent="S"><Properties>
                    <string name="Name">Hidden</string>
                    <ProtectedString name="Source">print("a hidden script ran")</ProtectedString>
                </Properties></Item>
            </Item>
        </Item>
    </Item>
    <Item class="ServerScriptService" referent="SSS"><Properties><string name="Name">ServerScriptService</string></Properties>
        <Item class="Script" referent="R"><Properties>
            <string name="Name">Report</string>
            <ProtectedString name="Source">
                workspace.ChildRemoved:Connect(function(child) print("removed", child) end)
                workspace.DescendantRemoving:Connect(function(child) print("removing", child) end)
                local values = game.ReplicatedStorage
                print(workspace:FindFirstChild("Gadget", true), workspace:FindFirstChild("Inside", true),
                    values.ToGadget.Value, values.ToInside.Value, values.ToKnown.Value)
            </ProtectedString>
        </Properties></Item>
    </Item>
    <Item class="StarterPlayer" referent="SP"><Properties><string name="Name">StarterPlayer</string></Properties>
        <Item class="StarterPlayerScripts" referent="SPS"><Properties><string name="Name">StarterPlayerScripts</string></Properties>
            <Item class="LocalScript" referent="L"><Properties>
                <string name="Name">Report</string>
                <ProtectedString name="Source">
                    local values = game.ReplicatedStorage
                    print(workspace:FindFirstChild("Gadget", true), workspace:FindFirstChild("Inside", true),
                        values:WaitForChild("ToGadget").Value, values:WaitForChild("ToInside").Value,
                        values:WaitForChild("ToKnown").Value)
                </ProtectedString>
            </Properties></Item>
        </Item>
    </Item>
</roblox>"#;

#[test]
fn a_played_place_leaves_out_unknown_classes_that_the_opened_one_keeps() {
    let (server, client) = play(FUTURE.as_bytes());
    assert_eq!(server, ["nil nil nil nil ToGadget"]);
    assert_eq!(client, ["nil nil nil nil ToGadget"]);

    let kept = open(&saved(&open(FUTURE.as_bytes())));
    kept.run_extra_script(
        r#"
        local values = game.ReplicatedStorage
        print(values.ToGadget.Value:GetFullName(), values.ToInside.Value:GetFullName(),
            workspace.Gadget.Inside.Hidden.ClassName)
        "#,
    )
    .unwrap();
    assert_eq!(
        lines(&kept),
        ["Workspace.Gadget Workspace.Gadget.Inside Script"]
    );
    let file = rook_formats::load(&saved(&kept)).unwrap().dom;
    let gadget = file.descendants().find(|i| i.class == "FutureGadget");
    assert!((gadget.unwrap().properties).contains_key(&"FutureText".into()));
    let hidden = file.descendants().find(|i| i.name == "Hidden").unwrap();
    assert_eq!(
        hidden.properties.get(&"Source".into()),
        Some(&rbx_types::Variant::String(
            r#"print("a hidden script ran")"#.into()
        ))
    );
}

#[test]
fn only_a_content_object_keeps_a_left_out_instance_readable() {
    let (unknown, inside, hidden) = ("FutureGadget", Some("Inside"), Some("Hidden"));
    for (class, script, held, expected) in [
        (unknown, "Script", inside, "Inside nil Inside nil Inside"),
        (unknown, "Script", hidden, "nil Hidden Hidden nil nil"),
        (unknown, "ModuleScript", hidden, "nil Hidden Hidden nil nil"),
        (unknown, "Script", None, "nil nil nil nil nil"),
        (
            "Model",
            "Script",
            inside,
            "Inside Hidden Inside Gadget Inside",
        ),
    ] {
        let place = FUTURE.replace("FutureGadget", class).replace(
            r#"class="Script" referent="S""#,
            &format!(r#"class="{script}" referent="S""#),
        );
        let mut file = rook_formats::load(place.as_bytes()).unwrap().dom;
        let named = |name: &str| {
            (file.descendants().find(|i| i.name == name))
                .unwrap()
                .referent()
        };
        let [workspace, inside, hidden] = ["Workspace", "Inside", "Hidden"].map(named);
        let target = held.map(named);
        let attributes = rbx_types::Attributes::new()
            .with("Inside", rbx_types::Variant::Ref(inside))
            .with("Hidden", rbx_types::Variant::Ref(hidden));
        let holder = rbx_dom_weak::InstanceBuilder::new("Folder")
            .with_name("Holder")
            .with_property("Attributes", attributes);
        file.insert(workspace, holder);
        let mut decal = rbx_dom_weak::InstanceBuilder::new("Decal");
        if let Some(target) = target {
            let object = rbx_types::Content::from_referent(target);
            decal = decal.with_property("TextureContent", object);
        }
        file.insert(workspace, decal);
        let mut server = open(&rook_formats::save(&file, rook_formats::Format::Binary).unwrap());
        server.start();
        let mut session = Session::new(server, Options::default());
        session.run_for(0.5);
        session
            .server()
            .run_extra_script(
                r#"
                local function name(attribute)
                    local handle = workspace.Holder:GetAttribute(attribute)
                    local target = handle and handle:Get()
                    return target and target.Name
                end
                local object = workspace.Decal.TextureContent.Object
                local value = game.ReplicatedStorage.ToInside.Value
                print(name("Inside"), name("Hidden"), object and object.Name, object and object.Parent,
                    value and value.Name)
                "#,
            )
            .unwrap();
        let lines = lines(session.server());
        assert_eq!(lines.last().unwrap(), expected, "{class} {script} {held:?}");
        let ran = |lines: &[String]| lines.iter().any(|line| line == "a hidden script ran");
        assert_eq!(ran(&lines), class == "Model", "{class} {held:?}");
        if target == Some(hidden) && script == "Script" {
            let returns = "workspace.Decal.TextureContent.Object.Parent = workspace";
            session.server().run_extra_script(returns).unwrap();
            session.run_for(0.5);
            assert!(ran(&self::lines(session.server())));
        }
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

#[test]
fn a_reference_attribute_to_a_left_out_instance_reads_nil_in_play() {
    let editor = open(FUTURE.as_bytes());
    editor
        .run_extra_script(
            r#"
            local holder = game.ReplicatedStorage.ToKnown
            holder:SetAttribute("Hidden", workspace.Gadget.Inside)
            holder:SetAttribute("Known", game.ReplicatedStorage.ToGadget)
            "#,
        )
        .unwrap();
    add_script(
        &editor,
        "ServerScriptService",
        "Attributes",
        r#"
        local holder = game.ReplicatedStorage.ToKnown
        print("attributes", holder:GetAttribute("Hidden"):Get(), holder:GetAttribute("Known"):Get())
        "#,
    );
    let place = saved(&editor);
    let (server, _) = play(&place);
    assert!(
        server.contains(&"attributes nil ToGadget".to_owned()),
        "{server:?}"
    );

    let kept = open(&saved(&open(&place)));
    kept.run_extra_script(
        r#"print(game.ReplicatedStorage.ToKnown:GetAttribute("Hidden"):Get():GetFullName())"#,
    )
    .unwrap();
    assert_eq!(lines(&kept), ["Workspace.Gadget.Inside"]);
}
