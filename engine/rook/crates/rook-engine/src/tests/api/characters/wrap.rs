use crate::tests::api::*;
use glam::{Vec2, Vec3};
use rook_dom::{Dom, EditableMesh, InstanceId};
use rook_types::{Content, Value};

mod deformer;
mod target;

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
    let rt = new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source("Workspace.Script", source, None).unwrap();
    for (request, ..) in rt.take_content_requests() {
        rt.deliver_mesh(request, None);
    }
    finish(&rt, 0)
}
