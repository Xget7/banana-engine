//! WrapLayer's unavailable debug properties and unlisted fitting-map
//! content properties in the 0.744 reflection database (creator-docs WrapLayer).

use crate::tests::*;

#[test]
fn wrap_layer_unavailable_and_unlisted_properties() {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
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
                .is_none()
        );
        assert!(
            w.dom
                .read_by_name(layer, "RotateUniformScaleContent", |_| Some(()))
                .is_none()
        );
        assert!(
            w.dom
                .read_by_name(layer, "UniformScaleContent", |_| Some(()))
                .is_none()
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
            "nonUniform false NonUniformScaleContent is not a valid member of WrapLayer \"Workspace.Mesh.Layer\"",
            "rotateUniform false RotateUniformScaleContent is not a valid member of WrapLayer \"Workspace.Mesh.Layer\"",
            "uniform false UniformScaleContent is not a valid member of WrapLayer \"Workspace.Mesh.Layer\"",
            "nonUniformWrite false NonUniformScaleContent is not a valid member of WrapLayer \"Workspace.Mesh.Layer\"",
            "kept 1 1 true",
        ]
    );
}
