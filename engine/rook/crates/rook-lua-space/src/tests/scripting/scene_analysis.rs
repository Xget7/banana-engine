use crate::space_area::SPACE;
use crate::tests::*;
use rook_content::decode::audio::Audio;
use std::sync::Arc;

#[test]
fn scene_analysis_audio_memory_groups_loaded_assets() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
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
        rt.world_mut().area[SPACE]
            .audio
            .waveforms
            .insert(id, Arc::new(audio));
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

const FIND: &str = r#"
local function find(node, name)
    for _, child in node.Children or {} do
        if child.Name == name then return child end
    end
end
"#;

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
