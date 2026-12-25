use std::sync::Arc;

use rook_content::decode::audio::Audio;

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
fn scene_analysis_animation_memory_dedupes_clips_and_lists_owners() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Setup",
        r#"
        local animator = Instance.new("Animator")
        local humanoid = Instance.new("Humanoid")
        humanoid.Parent = workspace
        animator.Parent = humanoid
        local animation = Instance.new("Animation")
        animation.AnimationId = "rbxassetid://42"
        animator:LoadAnimation(animation)
        animator:LoadAnimation(animation)
        animation.AnimationId = game:GetService("KeyframeSequenceProvider")
            :RegisterKeyframeSequence(Instance.new("KeyframeSequence"))
        animator:LoadAnimation(animation)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(rt.take_animation_requests(), [42]);
    let clip = crate::read_animation(
        br#"<roblox version="4"><Item class="KeyframeSequence"><Properties/></Item></roblox>"#,
    );
    rt.deliver_animation(42, clip.as_deref());
    let source = format!(
        r#"
        local service = game:GetService("SceneAnalysisService")
        {FIND}
        local result = service:GetAnimationMemoryAsync()
        print(result.Name, result.Size > 0, #result.Children)
        local clip = find(result, "rbxassetid://42")
        print(clip.AssetId == clip.Name, clip.Size == result.Size, #clip.Owners)
        print(clip.Owners[1].ClassName, clip.Owners[1].Name)

        workspace.Humanoid.Parent = nil
        local after = service:GetAnimationMemoryAsync()
        print(after.Size == result.Size, #after.Children, find(after, "rbxassetid://42") == nil)
        local group = find(after, "Not In DataModel")
        print(group.Size == after.Size, group.Children[1].Owners[1].Name)
        "#
    );
    rt.run_source("Workspace.Script", &source, None).unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "AnimationMemory true 1",
            "true true 1",
            "Animator Workspace.Humanoid.Animator",
            "true 1 true",
            "true Animator",
        ]
    );
}

#[test]
fn scene_analysis_lists_a_registered_clip_only_while_a_track_of_it_runs() {
    let source = format!(
        r#"
        {FIND}
        local service = game:GetService("SceneAnalysisService")
        local model = Instance.new("Model")
        model.Name = "Animated"
        local humanoid = Instance.new("Humanoid")
        humanoid.Parent = model
        local animator = Instance.new("Animator")
        animator.Parent = humanoid
        model.Parent = workspace
        local sequence = Instance.new("KeyframeSequence")
        for _, time in {{ 0, 1 }} do
            local key = Instance.new("Keyframe")
            key.Time = time
            local pose = Instance.new("Pose")
            pose.Name = "UpperTorso"
            pose.Parent = key
            key.Parent = sequence
        end
        local id = game:GetService("KeyframeSequenceProvider"):RegisterKeyframeSequence(sequence)
        local function show(label)
            local entry = find(service:GetAnimationMemoryAsync(), id)
            print(label, entry and #entry.Owners, entry and entry.Owners[1].Name)
        end
        local function frames(count)
            for _ = 1, count do
                game:GetService("RunService").Heartbeat:Wait()
            end
        end
        show("registered")
        local animation = Instance.new("Animation")
        animation.AnimationId = id
        local track = animator:LoadAnimation(animation)
        show("loaded")
        frames(5)
        show("ready")
        track:Play()
        show("playing")
        frames(5)
        show("later")
        track:Stop(0)
        show("stopped")
        frames(5)
        show("rested")
        "#
    );
    expect(
        &source,
        30,
        &[
            "registered nil nil",
            "loaded nil nil",
            "ready nil nil",
            "playing 1 Workspace.Animated.Humanoid.Animator",
            "later 1 Workspace.Animated.Humanoid.Animator",
            "stopped 1 Workspace.Animated.Humanoid.Animator",
            "rested nil nil",
        ],
    );
}

#[test]
fn scene_analysis_audio_memory_groups_loaded_assets() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Setup",
        r#"
        local workspace = game:GetService("Workspace")
        local map = Instance.new("Folder")
        map.Name = "Map"
        map.Parent = workspace
        local music = Instance.new("AudioPlayer")
        music.Name = "BGMusic"
        music.Asset = "rbxassetid://111"
        music.Parent = map
        local sfx = Instance.new("Folder")
        sfx.Name = "SFX"
        sfx.Parent = map
        local explosion = Instance.new("AudioPlayer")
        explosion.Name = "Explosion"
        explosion.Asset = "rbxassetid://222"
        explosion.Parent = sfx
        local gunshot = Instance.new("AudioPlayer")
        gunshot.Name = "Gunshot"
        gunshot.Asset = "rbxassetid://333"
        gunshot.Parent = sfx
        local zone1 = Instance.new("Folder")
        zone1.Name = "Zone1"
        zone1.Parent = workspace
        local ambient1 = Instance.new("AudioPlayer")
        ambient1.Name = "Ambient"
        ambient1.Asset = "rbxassetid://444"
        ambient1.Parent = zone1
        local zone2 = Instance.new("Folder")
        zone2.Name = "Zone2"
        zone2.Parent = workspace
        local ambient2 = Instance.new("AudioPlayer")
        ambient2.Name = "Ambient"
        ambient2.Asset = "rbxassetid://444"
        ambient2.Parent = zone2
        "#,
        None,
    )
    .unwrap();

    let sizes = [
        ("Workspace.Map.BGMusic", 100),
        ("Workspace.Map.SFX.Explosion", 200),
        ("Workspace.Map.SFX.Gunshot", 300),
        ("Workspace.Zone1.Ambient", 400),
        ("Workspace.Zone2.Ambient", 400),
    ];
    let loaded: Vec<(rook_dom::InstanceId, usize)> = {
        let world = rt.world();
        let dom = &world.dom;
        let ids: Vec<_> = dom
            .descendants(dom.root())
            .into_iter()
            .filter(|&id| dom.class_name(id) == "AudioPlayer")
            .collect();
        assert_eq!(ids.len(), sizes.len());
        ids.into_iter()
            .map(|id| {
                let name = dom.full_name(id);
                let samples = sizes.iter().find(|(n, _)| *n == name).unwrap().1;
                (id, samples)
            })
            .collect()
    };
    for (id, samples) in loaded {
        let audio = Audio::from_pcm(44_100, 1, vec![0; samples]);
        rt.world_mut().audio.waveforms.insert(id, Arc::new(audio));
    }

    rt.run_source(
        "Workspace.Check",
        r#"
        local service = game:GetService("SceneAnalysisService")
        local result = service:GetAudioMemoryAsync()
        print(result.Name, result.Size)
        local byName = {}
        for _, child in result.Children do byName[child.Name] = child end
        print(byName["Workspace.Map.BGMusic"].Size, byName["Workspace.Map.BGMusic"].AssetId)
        local sfx = byName["Workspace.Map.SFX"]
        print(sfx.Size, #sfx.Children, sfx.Children[1].Name, sfx.Children[2].Name)
        local shared = byName["rbxassetid://444"]
        print(shared.AssetId, #shared.Owners, shared.Owners[1].ClassName, shared.Owners[1].Name)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        vec![
            "AudioMemory 2000",
            "200 rbxassetid://111",
            "1000 2 Workspace.Map.SFX.Explosion Workspace.Map.SFX.Gunshot",
            "rbxassetid://444 2 AudioPlayer Workspace.Zone1.Ambient",
        ]
    );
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
fn scene_analysis_triangle_composition_dedupes_shared_instance_topology_per_part() {
    let source = format!(
        r#"
        local service = game:GetService("SceneAnalysisService")
        local assets = game:GetService("AssetService")
        {FIND}
        local mesh = assets:CreateEditableMesh()
        local v1 = mesh:AddVertex(Vector3.new(0, 0, 0))
        local v2 = mesh:AddVertex(Vector3.new(2, 0, 0))
        local v3 = mesh:AddVertex(Vector3.new(0, 2, 0))
        local v4 = mesh:AddVertex(Vector3.new(2, 2, 0))
        mesh:AddTriangle(v1, v2, v3)
        local content = Content.fromObject(mesh)
        local a = assets:CreateMeshPartAsync(content)
        a.Name = "A"
        a.Parent = workspace
        local b = assets:CreateMeshPartAsync(content)
        b.Name = "B"
        b.Parent = workspace
        local function report(label)
            local result = service:GetTriangleCompositionAsync()
            local opaque = find(result, "Opaque")
            local transparent = find(result, "Transparent")
            print(label, result.Sizes.Triangles, result.Sizes.Drawcalls,
                opaque and opaque.Sizes.Triangles, opaque and opaque.Sizes.Drawcalls,
                transparent and transparent.Sizes.Triangles, transparent and transparent.Sizes.Drawcalls,
                #result.Children)
        end
        report("shared")
        mesh:AddFace(v1, v2, v4, v3)
        report("quad")
        b.Transparency = 0.5
        report("split")
        mesh:Triangulate()
        report("triangulated")
        mesh:Clear()
        report("cleared")
        "#
    );
    expect(
        &source,
        0,
        &[
            "shared 2 2 2 2 nil nil 1",
            "quad 6 2 6 2 nil nil 1",
            "split 6 2 3 1 3 1 2",
            "triangulated 6 2 3 1 3 1 2",
            "cleared 0 0 nil nil nil nil 0",
        ],
    );
}

#[test]
fn scene_analysis_triangle_composition_follows_hierarchy_moves_and_cleanup() {
    let source = format!(
        r#"
        local service = game:GetService("SceneAnalysisService")
        local assets = game:GetService("AssetService")
        local replicated = game:GetService("ReplicatedStorage")
        {FIND}
        local function total()
            local result = service:GetTriangleCompositionAsync()
            return result.Sizes.Triangles .. "/" .. result.Sizes.Drawcalls .. "/" .. #result.Children
        end
        local part = Instance.new("Part")
        part.Name = "Moved"
        part.Parent = workspace
        print("start", total())
        local folder = Instance.new("Folder")
        folder.Parent = workspace
        part.Parent = folder
        print("nested", total())
        part.Parent = replicated
        print("storage", total())
        local frame = Instance.new("ViewportFrame")
        frame.Parent = workspace
        part.Parent = frame
        print("viewport", total())
        part.Parent = workspace
        print("back", total())
        part:Destroy()
        print("destroyed", total())

        local mesh = assets:CreateEditableMesh()
        local v1 = mesh:AddVertex(Vector3.new(0, 0, 0))
        local v2 = mesh:AddVertex(Vector3.new(1, 0, 0))
        local v3 = mesh:AddVertex(Vector3.new(0, 1, 0))
        mesh:AddTriangle(v1, v2, v3)
        local mp = assets:CreateMeshPartAsync(Content.fromObject(mesh))
        mp.Name = "Local"
        mp.Parent = workspace
        print("mesh", total())
        mp:Destroy()
        print("removed part", total())

        local mesh2 = assets:CreateEditableMesh()
        local w1 = mesh2:AddVertex(Vector3.new(0, 0, 0))
        local w2 = mesh2:AddVertex(Vector3.new(1, 0, 0))
        local w3 = mesh2:AddVertex(Vector3.new(0, 1, 0))
        mesh2:AddTriangle(w1, w2, w3)
        local mp2 = assets:CreateMeshPartAsync(Content.fromObject(mesh2))
        mp2.Name = "Local2"
        mp2.Parent = workspace
        print("mesh2", total())
        mesh2:Destroy()
        print("destroyed source", total())

        local mesh3 = assets:CreateEditableMesh()
        local u1 = mesh3:AddVertex(Vector3.new(0, 0, 0))
        local u2 = mesh3:AddVertex(Vector3.new(1, 0, 0))
        local u3 = mesh3:AddVertex(Vector3.new(0, 1, 0))
        mesh3:AddTriangle(u1, u2, u3)
        local ok, opaque = assets:CreateDataModelContentAsync(Content.fromObject(mesh3))
        local mp3 = assets:CreateMeshPartAsync(opaque)
        mp3.Name = "Opaque"
        mp3.Parent = workspace
        print("opaque", ok == Enum.CreateContentResult.Success, total())
        mesh3:Clear()
        print("snapshot", total())
        mp3:Destroy()
        print("snapshot gone", total())
        "#
    );
    expect(
        &source,
        0,
        &[
            "start 12/1/1",
            "nested 12/1/1",
            "storage 0/0/0",
            "viewport 0/0/0",
            "back 12/1/1",
            "destroyed 0/0/0",
            "mesh 1/1/1",
            "removed part 0/0/0",
            "mesh2 1/1/1",
            "destroyed source 0/0/0",
            "opaque true 1/1/1",
            "snapshot 1/1/1",
            "snapshot gone 0/0/0",
        ],
    );
}

#[test]
fn scene_analysis_triangle_composition_omits_sources_without_local_topology() {
    let source = format!(
        r#"
        local service = game:GetService("SceneAnalysisService")
        local assets = game:GetService("AssetService")
        {FIND}
        local meshPart = assets:CreateMeshPartAsync(Content.fromUri("rbxassetid://123"))
        meshPart.Parent = workspace
        local special = Instance.new("Part")
        local fileMesh = Instance.new("SpecialMesh")
        fileMesh.MeshType = Enum.MeshType.FileMesh
        fileMesh.MeshId = "rbxassetid://456"
        fileMesh.Parent = special
        special.Parent = workspace
        local truss = Instance.new("TrussPart")
        truss.Parent = workspace
        local union = Instance.new("UnionOperation")
        union.Parent = workspace
        local result = service:GetTriangleCompositionAsync()
        print(result.Sizes.Triangles, result.Sizes.Drawcalls, #result.Children)
        "#
    );
    expect(&source, 0, &["0 0 0"]);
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
