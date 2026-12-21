//! WrapLayer, WrapDeformer and WrapTarget behavior in the 0.744 reflection
//! database (creator-docs wrap classes).

use crate::tests::*;
use glam::{Vec2, Vec3};
use rook_dom::{Dom, EditableMesh, InstanceId};
use rook_types::{Content, Value};

mod deformer;
mod target;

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

fn set(dom: &mut Dom, id: InstanceId, name: &str, value: Value) {
    dom.set_property_by_name(id, name, value).unwrap();
}

fn quad_mesh(dom: &mut Dom, name: &str, positions: [Vec3; 4], uvs: [Vec2; 4]) -> InstanceId {
    let id = dom.create_by_name("EditableMesh").unwrap();
    dom.set_name(id, name.to_owned()).unwrap();
    let mesh: &mut EditableMesh = dom.editable_mesh_mut(id).unwrap();
    let mut vertices = [0; 4];
    let mut uv_ids = [0; 4];
    for i in 0..4 {
        vertices[i] = mesh.add_vertex(positions[i]).unwrap();
        uv_ids[i] = mesh.add_uv(uvs[i]).unwrap();
    }
    let first = mesh
        .add_face(&[vertices[0], vertices[1], vertices[2]])
        .unwrap();
    mesh.set_face_uvs(first, &[uv_ids[0], uv_ids[1], uv_ids[2]])
        .unwrap();
    let second = mesh
        .add_face(&[vertices[0], vertices[2], vertices[3]])
        .unwrap();
    mesh.set_face_uvs(second, &[uv_ids[0], uv_ids[2], uv_ids[3]])
        .unwrap();
    id
}

fn square_mesh(dom: &mut Dom, name: &str, uvs: [Vec2; 4]) -> InstanceId {
    quad_mesh(
        dom,
        name,
        [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(1.0, 1.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        ],
        uvs,
    )
}

fn mesh_part(dom: &mut Dom, name: &str, mesh: InstanceId) -> InstanceId {
    let workspace = dom.get_service("Workspace").unwrap();
    let part = dom.create_by_name("MeshPart").unwrap();
    dom.set_name(part, name.to_owned()).unwrap();
    set(
        dom,
        part,
        "MeshContent",
        Value::Content(Content::from_referent(rook_dom::object_ref(mesh))),
    );
    dom.set_parent(part, Some(workspace)).unwrap();
    part
}

fn wrap_child(dom: &mut Dom, parent: InstanceId, class: &str, name: &str) -> InstanceId {
    let id = dom.create_by_name(class).unwrap();
    dom.set_name(id, name.to_owned()).unwrap();
    dom.set_parent(id, Some(parent)).unwrap();
    id
}

fn set_cage(dom: &mut Dom, id: InstanceId, cage: Option<InstanceId>) {
    let value = match cage {
        Some(cage) => Value::Content(Content::from_referent(rook_dom::object_ref(cage))),
        None => Value::Content(Content::none()),
    };
    set(dom, id, "CageMeshContent", value);
}

fn run_in(dom: Dom, source: &str) -> Vec<String> {
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source("Workspace.Script", source, None).unwrap();
    finish(&rt, 0)
}
