use crate::tests::*;

const FIND: &str = r#"
local function find(node, name)
    for _, child in node.Children or {} do
        if child.Name == name then return child end
    end
end
"#;

#[test]
fn scene_analysis_instance_composition_counts_and_follows_the_tree() {
    let source = format!(
        r#"
        local service = game:GetService("SceneAnalysisService")
        local workspace = game:GetService("Workspace")
        {FIND}
        local folder = Instance.new("Folder")
        folder.Name = "Things"
        folder.Parent = workspace
        local part = Instance.new("Part")
        part.Name = "Brick"
        part.Parent = folder
        local model = Instance.new("Model")
        model.Parent = workspace
        local sound = Instance.new("Sound")
        sound.Parent = workspace
        local script_ = Instance.new("Script")
        script_.Parent = workspace

        local result = service:GetInstanceCompositionAsync()
        print(result.Name, result.Size)
        local objects = find(result, "3D Objects")
        print(objects.Size, find(objects, "Part").Size, find(objects, "Model").Size)
        local storage = find(result, "Services & Storage")
        print(storage.Size, find(storage, "Folder").Size)
        print(find(result, "Audio").Size, find(result, "Scripts").Size)
        print(find(result, "UI") == nil)

        part.Parent = nil
        local after = service:GetInstanceCompositionAsync()
        print(after.Size == result.Size - 1)
        print(find(after, "3D Objects").Size == objects.Size - 1)
        "#
    );
    expect(
        &source,
        0,
        &[
            "InstanceComposition 5",
            "2 1 1",
            "1 1",
            "1 1",
            "true",
            "true",
            "true",
        ],
    );
}

#[test]
fn scene_analysis_script_memory_groups_scripts_by_service_and_type() {
    let source = format!(
        r#"
        local service = game:GetService("SceneAnalysisService")
        {FIND}
        local module = Instance.new("ModuleScript")
        module.Name = "Util"
        module.Source = "return 1"
        module.Parent = game:GetService("ReplicatedStorage")
        require(module)

        local function read()
            local result = service:GetScriptMemoryAsync()
            local entry = find(result, "ReplicatedStorage")
            return result.Size, entry.Size, find(entry, "ModuleScripts").Children[1].Name
        end
        local total, under, name = read()
        print(name, total >= under, under > 0)
        "#
    );
    expect_core(&source, 2, &["ReplicatedStorage.Util true true"]);
}

#[test]
fn scene_analysis_script_memory_counts_what_a_script_holds() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let workspace = rt.world().dom.find_service("Workspace").unwrap();
    let script = rt.world_mut().dom.create_by_name("Script").unwrap();
    rt.world_mut()
        .dom
        .set_property_by_name(
            script,
            "Source",
            rook_types::Value::String(
                r#"
                local service = game:GetService("SceneAnalysisService")
                local function size()
                    return service:GetScriptMemoryAsync().Size
                end
                local held = {}
                local before = size()
                held.buffer = buffer.create(8000000)
                local grown = size()
                held.buffer = nil
                print(math.round((grown - before) / 1e6), math.round((size() - before) / 1e6))
                "#
                .into(),
            ),
        )
        .unwrap();
    rt.world_mut()
        .dom
        .set_parent(script, Some(workspace))
        .unwrap();
    rt.run_script(script);
    assert_eq!(finish(&rt, 4), ["8 0"]);
}

#[test]
fn scene_analysis_unparented_instances_follow_creation_and_destruction() {
    let source = format!(
        r#"
        local service = game:GetService("SceneAnalysisService")
        {FIND}
        local before = service:GetUnparentedInstancesAsync()
        local part = Instance.new("Part")
        local frame = Instance.new("Frame")
        local after = service:GetUnparentedInstancesAsync()
        print(after.Name, after.Size == before.Size + 2)
        local unknown = find(after, "(unknown)")
        print(find(unknown, "Part").Size, find(unknown, "Frame").Size)

        part.Parent = workspace
        local parented = service:GetUnparentedInstancesAsync()
        print(parented.Size == after.Size - 1)
        frame:Destroy()
        local destroyed = service:GetUnparentedInstancesAsync()
        print(destroyed.Size == parented.Size - 1)
        "#
    );
    expect(
        &source,
        0,
        &["UnparentedInstances true", "1 1", "true", "true"],
    );
}

#[test]
fn scene_analysis_triangle_composition_follows_local_shape_topology_and_schema() {
    let source = format!(
        r#"
        local service = game:GetService("SceneAnalysisService")
        {FIND}
        local part = Instance.new("Part")
        part.Name = "Geometry"
        part.Parent = workspace
        local function report(label)
            local result = service:GetTriangleCompositionAsync()
            local opaque = find(result, "Opaque")
            local transparent = find(result, "Transparent")
            print(label, result.Name, result.Sizes.Triangles, result.Sizes.Drawcalls,
                opaque and opaque.Sizes.Triangles, opaque and opaque.Sizes.Drawcalls,
                transparent and transparent.Sizes.Triangles, transparent and transparent.Sizes.Drawcalls,
                #result.Children)
            return result
        end
        report("block")
        part.Shape = Enum.PartType.Ball
        report("ball")
        part.Shape = Enum.PartType.Cylinder
        report("cylinder")
        part.Shape = Enum.PartType.Wedge
        report("wedge")
        part.Shape = Enum.PartType.CornerWedge
        report("corner")
        part.Shape = Enum.PartType.Block
        part.Transparency = 0.5
        report("transparent")
        part.Transparency = 1
        report("hidden")
        part.Transparency = 0
        local mesh = Instance.new("SpecialMesh")
        mesh.MeshType = Enum.MeshType.Sphere
        mesh.Parent = part
        report("spheremesh")
        mesh.MeshType = Enum.MeshType.Cylinder
        report("cylindermesh")
        mesh:Destroy()
        local blockMesh = Instance.new("BlockMesh")
        blockMesh.Parent = part
        local result = report("blockmesh")
        local leaf = find(result, "Opaque")
        print("schema", result.Size == nil, leaf.Name, leaf.Size == nil,
            leaf.Children == nil, leaf.Sizes.Triangles, leaf.Sizes.Drawcalls)
        result.Sizes.Triangles = 999
        print("fresh", service:GetTriangleCompositionAsync().Sizes.Triangles)
        "#
    );
    expect(
        &source,
        0,
        &[
            "block TriangleComposition 12 1 12 1 nil nil 1",
            "ball TriangleComposition 432 1 432 1 nil nil 1",
            "cylinder TriangleComposition 92 1 92 1 nil nil 1",
            "wedge TriangleComposition 8 1 8 1 nil nil 1",
            "corner TriangleComposition 6 1 6 1 nil nil 1",
            "transparent TriangleComposition 12 1 nil nil 12 1 1",
            "hidden TriangleComposition 0 0 nil nil nil nil 0",
            "spheremesh TriangleComposition 432 1 432 1 nil nil 1",
            "cylindermesh TriangleComposition 92 1 92 1 nil nil 1",
            "blockmesh TriangleComposition 12 1 12 1 nil nil 1",
            "schema true Opaque true true 12 1",
            "fresh 12",
        ],
    );
}

#[test]
fn scene_analysis_denies_creation_and_rejects_invalid_triangle_calls() {
    expect(
        r#"
        local service = game:GetService("SceneAnalysisService")
        print(service.ClassName, service.Name)
        local ok, err = pcall(function() return Instance.new("SceneAnalysisService") end)
        print(ok, string.find(err, "Unable to create an Instance of type", 1, true) ~= nil)
        for _, name in {"GetAnimationMemoryAsync", "GetAudioMemoryAsync", "GetInstanceCompositionAsync", "GetScriptMemoryAsync", "GetTriangleCompositionAsync", "GetUnparentedInstancesAsync"} do
            local okCall, callErr = pcall(function() return service[name](workspace) end)
            print(name, okCall, string.find(callErr, "Expected ':' not '.'", 1, true) ~= nil)
        end
        local valid = service:GetTriangleCompositionAsync()
        print("valid", valid.Name, valid.Sizes.Triangles, valid.Sizes.Drawcalls, #valid.Children)
        local workspaceOk, workspaceErr = pcall(function() return workspace:GetTriangleCompositionAsync() end)
        print("workspace", workspaceOk,
            string.find(workspaceErr, "GetTriangleCompositionAsync is not a valid member of", 1, true) ~= nil)
        local part = Instance.new("Part")
        local partOk, partErr = pcall(function() return part:GetTriangleCompositionAsync() end)
        print("part", partOk,
            string.find(partErr, "GetTriangleCompositionAsync is not a valid member of", 1, true) ~= nil)
        "#,
        0,
        &[
            "SceneAnalysisService SceneAnalysisService",
            "false true",
            "GetAnimationMemoryAsync false true",
            "GetAudioMemoryAsync false true",
            "GetInstanceCompositionAsync false true",
            "GetScriptMemoryAsync false true",
            "GetTriangleCompositionAsync false true",
            "GetUnparentedInstancesAsync false true",
            "valid TriangleComposition 0 0 0",
            "workspace false true",
            "part false true",
        ],
    );
}

#[test]
fn script_memory_lists_only_the_scripts_that_ran() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let mut scripts = Vec::new();
    for (class, name) in [
        ("ModuleScript", "Required"),
        ("ModuleScript", "Unrequired"),
        ("Script", "Finished"),
        ("Script", "NeverRun"),
    ] {
        let mut w = rt.world_mut();
        let parent = w.dom.get_service("ReplicatedStorage").unwrap();
        let script = w.dom.create_by_name(class).unwrap();
        w.dom.set_name(script, name.to_owned()).unwrap();
        let source = rook_types::Value::String("return 1".into());
        w.dom
            .set_property_by_name(script, "Source", source)
            .unwrap();
        w.dom.set_parent(script, Some(parent)).unwrap();
        scripts.push(script);
    }
    rt.run_script(scripts[2]);
    rt.run_source(
        "Workspace.Script",
        r#"
        require(game:GetService("ReplicatedStorage").Required)
        local listed = {}
        local function walk(node)
            if node.Children then
                for _, child in node.Children do walk(child) end
            else
                table.insert(listed, node.Name)
            end
        end
        walk(game:GetService("SceneAnalysisService"):GetScriptMemoryAsync())
        table.sort(listed)
        print(table.concat(listed, " "))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 2),
        ["ReplicatedStorage.Finished ReplicatedStorage.Required"]
    );
}

#[test]
fn script_memory_lists_no_core_script_to_a_game_script() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    {
        let mut w = rt.world_mut();
        for service in ["CoreGui", "CorePackages", "ReplicatedStorage"] {
            let parent = w.dom.get_service(service).unwrap();
            let module = w.dom.create_by_name("ModuleScript").unwrap();
            let source = rook_types::Value::String("return 1".into());
            w.dom
                .set_property_by_name(module, "Source", source)
                .unwrap();
            w.dom.set_parent(module, Some(parent)).unwrap();
        }
    }
    rt.run_source(
        "Workspace.Script",
        r#"
        require(game:GetService("ReplicatedStorage"):FindFirstChildOfClass("ModuleScript"))
        local listed = {}
        for _, child in game:GetService("SceneAnalysisService"):GetScriptMemoryAsync().Children do
            table.insert(listed, child.Name)
        end
        print(table.concat(listed, " "))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(finish(&rt, 2), ["ReplicatedStorage"]);
}

#[test]
fn game_scripts_cannot_write_a_scripts_source() {
    const REFUSED: &str =
        "false The current thread cannot write 'Source' (lacking capability PluginOrOpenCloud)";
    expect(
        r#"
        for _, class in { "Script", "ModuleScript", "LocalScript" } do
            local object = Instance.new(class)
            print(pcall(function() object.Source = "return 1" end))
        end
        local receiver = Instance.new("CustomEventReceiver")
        print(pcall(function() receiver.Source = Instance.new("CustomEvent") end))
        "#,
        0,
        &[REFUSED, REFUSED, REFUSED, "true"],
    );
}

#[test]
fn reading_script_memory_yields() {
    expect(
        r#"
        local resumed = false
        task.defer(function() resumed = true end)
        game:GetService("SceneAnalysisService"):GetScriptMemoryAsync()
        print(resumed)
        "#,
        1,
        &["true"],
    );
}
