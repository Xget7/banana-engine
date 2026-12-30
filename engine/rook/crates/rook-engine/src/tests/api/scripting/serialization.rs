use crate::tests::api::*;
use rook_dom::Dom;
use rook_lua::Runtime;
use rook_lua::runtime::scheduler::Clock;

fn command_bar() -> Runtime {
    new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap()
}

fn command_bar_script(rt: &Runtime, source: &str) -> Vec<String> {
    rt.run_source_in("CommandBar", "CommandBar", source)
        .unwrap();
    rt.take_log().into_iter().map(|e| e.message).collect()
}

type Shape = (String, Option<(u64, Vec<[[f32; 3]; 3]>)>);

fn generated_shapes(rt: &Runtime) -> Vec<Shape> {
    let world = rt.world_mut();
    let workspace = world.dom.find_service("Workspace").unwrap();
    let mut shapes: Vec<_> = (world.dom.children(workspace).iter())
        .filter(|&&id| world.dom.class_name(id) == "MeshPart")
        .map(|&id| {
            let shape = (world.dom.content_property(id, "MeshContent"))
                .and_then(|uri| rook_dom::generated_content_id(&uri))
                .and_then(|key| {
                    let triangles = world.dom.generated_mesh(key)?.triangles();
                    Some((
                        key,
                        (triangles.iter())
                            .map(|t| t.positions.map(|p| p.to_array()))
                            .collect(),
                    ))
                });
            (world.dom.name(id).to_owned(), shape)
        })
        .collect();
    shapes.sort_by(|a, b| a.0.cmp(&b.0));
    shapes
}

#[test]
fn a_buffer_carries_the_generated_meshes_its_parts_draw() {
    let writer = command_bar();
    command_bar_script(
        &writer,
        r#"
        local block = Instance.new("Part")
        block.Size = Vector3.new(8, 4, 4)
        block.CFrame = CFrame.new(0, 5, 0)
        local geometry = game:GetService("GeometryService")
        local pieces = geometry:FragmentAsync(block, { Vector3.new(-2.5, 6, 0.5), Vector3.new(1.5, 4, -0.5) })
        local parts = { pieces[1].Instance, pieces[2].Instance, pieces[1].Instance:Clone(), Instance.new("MeshPart") }
        for index, part in parts do
            part.Name = "Part" .. index
            part.Parent = workspace
        end
        "#,
    );
    const MESH_SIZES: &str = "for i = 1, 3 do print(workspace['Part' .. i].MeshSize) end";
    let sizes = command_bar_script(&writer, MESH_SIZES);
    let made = generated_shapes(&writer);
    let key = |shapes: &[Shape], at: usize| shapes[at].1.as_ref().map(|shape| shape.0);
    assert!(key(&made, 0).is_some() && key(&made, 0) == key(&made, 2) && key(&made, 3).is_none());
    command_bar_script(
        &writer,
        r#"
        local parts = {}
        for index = 1, 4 do
            parts[index] = workspace["Part" .. index]
        end
        local data = game:GetService("SerializationService"):SerializeInstancesAsync(parts)
        for _, part in parts do
            part:Destroy()
        end
        _G.data = buffer.tostring(data)
        "#,
    );
    let data: mlua::LuaString = writer.lua().load("return _G.data").eval().unwrap();
    let data = data.as_bytes().to_vec();
    let mut released = (0..4).filter_map(|at| key(&made, at)).collect();
    writer
        .world_mut()
        .dom
        .release_generated_meshes(&mut released);

    for reader in [writer, command_bar()] {
        let buffer = reader.lua().create_buffer(&data).unwrap();
        reader.lua().globals().set("DATA", buffer).unwrap();
        let hits = command_bar_script(
            &reader,
            r#"
            local parts = game:GetService("SerializationService"):DeserializeInstancesAsync(DATA)
            local params = RaycastParams.new()
            params.FilterType = Enum.RaycastFilterType.Include
            for _, part in parts do
                part.Anchored = true
                part.Parent = workspace
            end
            for _, part in parts do
                params.FilterDescendantsInstances = { part }
                local found = {}
                for x = -4, 4 do
                    local hit = workspace:Raycast(Vector3.new(x + 0.25, 30, 0.25), Vector3.new(0, -40, 0), params)
                    table.insert(found, if hit then string.format("%.2f", hit.Position.Y) else "-")
                end
                print(part.Name, table.concat(found, " "))
            end
            "#,
        );
        assert_eq!(command_bar_script(&reader, MESH_SIZES), sizes);
        let read = generated_shapes(&reader);
        for at in 0..4 {
            assert_eq!(
                read[at].1.as_ref().map(|shape| &shape.1),
                made[at].1.as_ref().map(|shape| &shape.1),
                "{}",
                read[at].0
            );
        }
        assert_eq!(key(&read, 0), key(&read, 2));
        assert_ne!(key(&read, 0), key(&read, 1));
        assert_ne!(key(&read, 0), key(&made, 0));
        assert_eq!(hits[0].strip_prefix("Part1"), hits[2].strip_prefix("Part3"));
        assert!(
            hits[0].contains("7.00") && hits[1].contains("4.3"),
            "{hits:?}"
        );
    }
}

#[test]
fn deserializing_warns_about_values_a_save_would_lose() {
    let reader = command_bar();
    let data: &[u8] =
        include_bytes!("../../../../../rook-formats/tests/fixtures/attribute_refs/inside.rbxmx");
    let buffer = reader.lua().create_buffer(data).unwrap();
    reader.lua().globals().set("DATA", buffer).unwrap();
    let lines = command_bar_script(
        &reader,
        r#"game:GetService("SerializationService"):DeserializeInstancesAsync(DATA)"#,
    );
    assert_eq!(
        lines,
        ["1 value couldn't be read and would be lost on save: Part.Attributes.MRef"]
    );
}
