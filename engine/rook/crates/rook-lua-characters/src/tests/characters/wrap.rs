//! WrapLayer, WrapDeformer and WrapTarget behavior in the 0.744 reflection
//! database (creator-docs wrap classes).

use crate::tests::*;
use rook_dom::Dom;

#[test]
fn wrap_layer_hidden_and_scale_content_properties() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local mesh = Instance.new("MeshPart")
        mesh.Name = "Mesh"
        mesh.Parent = workspace
        local layer = Instance.new("WrapLayer")
        layer.Name = "Layer"
        layer.Parent = mesh
        print("class", layer.ClassName, layer:IsA("Instance"))
        print("colorRead", pcall(function() return layer.Color end))
        print("colorWrite", pcall(function() layer.Color = Color3.new(1, 0, 0) end))
        print("debugRead", pcall(function() return layer.DebugMode end))
        print("debugWrite", pcall(function() layer.DebugMode = 1 end))
        print("nonUniform", pcall(function() return layer.NonUniformScaleContent end))
        print("rotateUniform", pcall(function() return layer.RotateUniformScaleContent end))
        print("uniform", pcall(function() return layer.UniformScaleContent end))
        print("nonUniformWrite", pcall(function() layer.NonUniformScaleContent = Content.fromUri("rbxassetid://1") end))
        print("kept", layer.Order, layer.Puffiness, layer.Enabled)
        "#,
        None,
    )
    .unwrap();
    {
        let w = rt.world();
        let mesh = w
            .dom
            .find_first_child(w.dom.find_service("Workspace").unwrap(), "Mesh", false)
            .unwrap();
        let layer = w.dom.find_first_child(mesh, "Layer", false).unwrap();
        assert!(w.dom.read_by_name(layer, "Color", |_| Some(())).is_some());
        assert!(
            w.dom
                .read_by_name(layer, "DebugMode", |_| Some(()))
                .is_some()
        );
        assert!(
            w.dom
                .read_by_name(layer, "NonUniformScaleContent", |_| Some(()))
                .is_some()
        );
        assert!(
            w.dom
                .read_by_name(layer, "RotateUniformScaleContent", |_| Some(()))
                .is_some()
        );
        assert!(
            w.dom
                .read_by_name(layer, "UniformScaleContent", |_| Some(()))
                .is_some()
        );
    }
    assert_eq!(
        finish(&rt, 0),
        [
            "class WrapLayer true",
            "colorRead false Color is not a valid member of WrapLayer \"Workspace.Mesh.Layer\"",
            "colorWrite false Color is not a valid member of WrapLayer \"Workspace.Mesh.Layer\"",
            "debugRead false DebugMode is not a valid member of WrapLayer \"Workspace.Mesh.Layer\"",
            "debugWrite false DebugMode is not a valid member of WrapLayer \"Workspace.Mesh.Layer\"",
            "nonUniform true Content{SourceType=None}",
            "rotateUniform true Content{SourceType=None}",
            "uniform true Content{SourceType=None}",
            "nonUniformWrite true",
            "kept 1 1 true",
        ]
    );
}

#[test]
fn wrap_mesh_writes_take_a_capability_game_scripts_lack() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local layer, target = Instance.new("WrapLayer"), Instance.new("WrapTarget")
        local offset = CFrame.new(1, 2, 3)
        local function write(wrap, name, value)
            local ok, err = pcall(function() wrap[name] = value end)
            print(wrap.ClassName, name, ok, ok and wrap[name] == value or err)
        end
        for _, wrap in {layer, target} do
            write(wrap, "CageMeshId", "rbxassetid://1")
            print("content", wrap.CageMeshContent.Uri)
            write(wrap, "CageMeshContent", Content.fromUri("rbxassetid://2"))
            print("id", wrap.CageMeshId)
            write(wrap, "CageOrigin", offset)
            write(wrap, "ImportOrigin", offset)
        end
        write(layer, "ReferenceMeshId", "rbxassetid://3")
        write(layer, "ReferenceMeshContent", Content.fromUri("rbxassetid://4"))
        print("reference", layer.ReferenceMeshId)
        write(layer, "ReferenceOrigin", offset)
        write(layer, "BindOffset", offset)
        write(layer, "TargetShaping", 0.5)
        write(target, "Stiffness", 0.5)
        write(layer, "ShrinkFactor", 0.5)
        write(layer, "CageOriginWorld", offset)
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        finish(&rt, 0),
        [
            "WrapLayer CageMeshId false The current thread cannot write 'CageMeshId' (lacking capability PluginOrOpenCloud)",
            "content nil",
            "WrapLayer CageMeshContent false The current thread cannot write 'CageMeshContent' (lacking capability PluginOrOpenCloud)",
            "id ",
            "WrapLayer CageOrigin false The current thread cannot write 'CageOrigin' (lacking capability PluginOrOpenCloud)",
            "WrapLayer ImportOrigin false The current thread cannot write 'ImportOrigin' (lacking capability PluginOrOpenCloud)",
            "WrapTarget CageMeshId false The current thread cannot write 'CageMeshId' (lacking capability PluginOrOpenCloud)",
            "content nil",
            "WrapTarget CageMeshContent false The current thread cannot write 'CageMeshContent' (lacking capability PluginOrOpenCloud)",
            "id ",
            "WrapTarget CageOrigin false The current thread cannot write 'CageOrigin' (lacking capability PluginOrOpenCloud)",
            "WrapTarget ImportOrigin false The current thread cannot write 'ImportOrigin' (lacking capability PluginOrOpenCloud)",
            "WrapLayer ReferenceMeshId false The current thread cannot write 'ReferenceMeshId' (lacking capability PluginOrOpenCloud)",
            "WrapLayer ReferenceMeshContent false The current thread cannot write 'ReferenceMeshContent' (lacking capability PluginOrOpenCloud)",
            "reference ",
            "WrapLayer ReferenceOrigin false The current thread cannot write 'ReferenceOrigin' (lacking capability PluginOrOpenCloud)",
            "WrapLayer BindOffset false The current thread cannot write 'BindOffset' (lacking capability PluginOrOpenCloud)",
            "WrapLayer TargetShaping true true",
            "WrapTarget Stiffness false The current thread cannot write 'Stiffness' (lacking capability PluginOrOpenCloud)",
            "WrapLayer ShrinkFactor false The current thread cannot write 'ShrinkFactor' (lacking capability Plugin)",
            "WrapLayer CageOriginWorld false Unable to assign property CageOriginWorld. Property is read only",
        ]
    );
}
