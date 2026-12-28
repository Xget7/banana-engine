use glam::{Vec2, Vec3};
use rook_types::{Content, Value, Vector2, Vector3};

use super::*;
use crate::object_ref;

fn quad_mesh(dom: &mut Dom, uv_offset: Vec2, z: f32) -> InstanceId {
    let id = dom.create_by_name("EditableMesh").unwrap();
    let mesh = dom.editable_mesh_mut(id).unwrap();
    let vertices = [
        mesh.add_vertex(Vec3::new(-0.5, -0.5, z)).unwrap(),
        mesh.add_vertex(Vec3::new(0.5, -0.5, z)).unwrap(),
        mesh.add_vertex(Vec3::new(0.5, 0.5, z)).unwrap(),
        mesh.add_vertex(Vec3::new(-0.5, 0.5, z)).unwrap(),
    ];
    let face = mesh.add_face(&vertices).unwrap();
    let uvs = [
        mesh.add_uv(Vec2::new(0.0, 0.0) + uv_offset).unwrap(),
        mesh.add_uv(Vec2::new(1.0, 0.0) + uv_offset).unwrap(),
        mesh.add_uv(Vec2::new(1.0, 1.0) + uv_offset).unwrap(),
        mesh.add_uv(Vec2::new(0.0, 1.0) + uv_offset).unwrap(),
    ];
    mesh.set_face_uvs(face, &uvs).unwrap();
    id
}

fn content(id: InstanceId) -> Value {
    Value::Content(Content::from_referent(object_ref(id)))
}

struct Fixture {
    dom: Dom,
    part: InstanceId,
    target: InstanceId,
    wrap_target: InstanceId,
    cage: InstanceId,
    transfer: InstanceId,
}

fn fixture() -> Fixture {
    let mut dom = Dom::new();
    let part = dom.create_by_name("MeshPart").unwrap();
    let target = quad_mesh(&mut dom, Vec2::ZERO, 0.0);
    dom.set_property_by_name(part, "MeshContent", content(target))
        .unwrap();
    dom.set_property_by_name(part, "Size", Value::Vector3(Vector3::new(2.0, 2.0, 1.0)))
        .unwrap();
    let wrap_target = dom.create_by_name("WrapTarget").unwrap();
    dom.set_parent(wrap_target, Some(part)).unwrap();
    let cage = quad_mesh(&mut dom, Vec2::ZERO, 0.1);
    dom.set_property_by_name(wrap_target, "CageMeshContent", content(cage))
        .unwrap();
    let decal = dom.create_by_name("Decal").unwrap();
    dom.set_parent(decal, Some(part)).unwrap();
    let transfer = dom.create_by_name("WrapTextureTransfer").unwrap();
    dom.set_parent(transfer, Some(decal)).unwrap();
    Fixture {
        dom,
        part,
        target,
        wrap_target,
        cage,
        transfer,
    }
}

#[test]
fn prepares_projection_from_local_meshes() {
    let mut f = fixture();
    f.dom.prepare_texture_transfer(f.transfer).unwrap();
    let prepared = f.dom.texture_transfer_mesh(f.transfer).unwrap();
    let triangles = prepared.triangles();
    assert_eq!(triangles.len(), 2);
    let mut min = Vec2::splat(f32::INFINITY);
    let mut max = Vec2::splat(f32::NEG_INFINITY);
    for triangle in &triangles {
        for uv in triangle.uvs {
            min = min.min(uv);
            max = max.max(uv);
        }
    }
    assert!((min - Vec2::ZERO).length() < 1e-5, "{min:?}");
    assert!((max - Vec2::ONE).length() < 1e-5, "{max:?}");
    let positions = triangles
        .iter()
        .flat_map(|triangle| triangle.positions)
        .fold(
            (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
            |(lo, hi), p| (lo.min(p), hi.max(p)),
        );
    assert!((positions.0 - Vec3::new(-1.0, -1.0, 0.0)).length() < 1e-5);
    assert!((positions.1 - Vec3::new(1.0, 1.0, 0.0)).length() < 1e-5);
}

#[test]
fn projection_reads_the_bounds_with_v_mirrored() {
    let mut f = fixture();
    f.dom
        .set_property_by_name(
            f.transfer,
            "UVMaxBound",
            Value::Vector2(Vector2::new(1.0, 2.0)),
        )
        .unwrap();
    f.dom.prepare_texture_transfer(f.transfer).unwrap();
    let uvs: Vec<Vec2> = f
        .dom
        .texture_transfer_mesh(f.transfer)
        .unwrap()
        .triangles()
        .iter()
        .flat_map(|triangle| triangle.uvs)
        .collect();
    let low = uvs.iter().fold(Vec2::INFINITY, |a, b| a.min(*b));
    let high = uvs.iter().fold(Vec2::NEG_INFINITY, |a, b| a.max(*b));
    assert!((low - Vec2::new(0.0, 0.5)).length() < 1e-5, "{low:?}");
    assert!((high - Vec2::ONE).length() < 1e-5, "{high:?}");
}

#[test]
fn reference_cage_prunes_and_rejects_disjoint_uvs() {
    let mut f = fixture();
    let reference = quad_mesh(&mut f.dom, Vec2::ZERO, 0.2);
    f.dom
        .set_property_by_name(f.transfer, "ReferenceCageMeshContent", content(reference))
        .unwrap();
    f.dom.prepare_texture_transfer(f.transfer).unwrap();
    assert_eq!(
        f.dom
            .texture_transfer_mesh(f.transfer)
            .unwrap()
            .triangles()
            .len(),
        2
    );

    let disjoint = quad_mesh(&mut f.dom, Vec2::splat(10.0), 0.2);
    f.dom
        .set_property_by_name(f.transfer, "ReferenceCageMeshContent", content(disjoint))
        .unwrap();
    assert_eq!(
        f.dom.prepare_texture_transfer(f.transfer),
        Err(TextureTransferError::NoSharedUVs)
    );
}

#[test]
fn invalidates_when_inputs_change_and_repares() {
    let mut f = fixture();
    f.dom.prepare_texture_transfer(f.transfer).unwrap();
    f.dom
        .set_property_by_name(
            f.transfer,
            "UVMaxBound",
            Value::Vector2(Vector2::new(0.75, 0.75)),
        )
        .unwrap();
    assert_eq!(
        f.dom.texture_transfer_mesh(f.transfer).unwrap_err(),
        TextureTransferError::Invalidated
    );
    f.dom.prepare_texture_transfer(f.transfer).unwrap();
    assert!(f.dom.texture_transfer_mesh(f.transfer).is_ok());
}

#[test]
fn target_geometry_edits_invalidate_preparation() {
    let mut f = fixture();
    f.dom.prepare_texture_transfer(f.transfer).unwrap();
    {
        let mesh = f.dom.editable_mesh_mut(f.target).unwrap();
        let vertex = mesh.add_vertex(Vec3::new(0.0, 0.0, 0.2)).unwrap();
        let first = mesh.face_ids().next().unwrap();
        let mut ids = mesh.get_face_vertices(first).unwrap();
        ids[0] = vertex;
        mesh.set_face_vertices(first, &ids).unwrap();
    }
    assert_eq!(
        f.dom.texture_transfer_mesh(f.transfer).unwrap_err(),
        TextureTransferError::Invalidated
    );
}

#[test]
fn rejects_malformed_hierarchy_and_content() {
    let mut f = fixture();
    assert_eq!(
        f.dom.prepare_texture_transfer(f.wrap_target),
        Err(TextureTransferError::NotATextureTransfer)
    );

    let loose = f.dom.create_by_name("WrapTextureTransfer").unwrap();
    assert!(matches!(
        f.dom.prepare_texture_transfer(loose),
        Err(TextureTransferError::InvalidHierarchy(_))
    ));
    let part = f.dom.create_by_name("Part").unwrap();
    f.dom.set_parent(loose, Some(part)).unwrap();
    assert!(matches!(
        f.dom.prepare_texture_transfer(loose),
        Err(TextureTransferError::InvalidHierarchy(_))
    ));

    let decal = f.dom.create_by_name("Decal").unwrap();
    f.dom.set_parent(loose, Some(decal)).unwrap();
    assert!(matches!(
        f.dom.prepare_texture_transfer(loose),
        Err(TextureTransferError::InvalidHierarchy(_))
    ));
    let mesh_part = f.dom.create_by_name("MeshPart").unwrap();
    f.dom.set_parent(decal, Some(mesh_part)).unwrap();
    assert_eq!(
        f.dom.prepare_texture_transfer(loose),
        Err(TextureTransferError::MissingContent("MeshPart.MeshContent"))
    );

    let mesh = f.dom.create_by_name("EditableMesh").unwrap();
    f.dom
        .set_property_by_name(mesh_part, "MeshContent", content(mesh))
        .unwrap();
    assert!(matches!(
        f.dom.prepare_texture_transfer(loose),
        Err(TextureTransferError::InvalidHierarchy(_))
    ));
    let wrap_target = f.dom.create_by_name("WrapTarget").unwrap();
    f.dom.set_parent(wrap_target, Some(mesh_part)).unwrap();
    assert_eq!(
        f.dom.prepare_texture_transfer(loose),
        Err(TextureTransferError::MissingContent(
            "WrapTarget.CageMeshContent"
        ))
    );

    f.dom
        .set_property_by_name(wrap_target, "CageMeshContent", content(f.cage))
        .unwrap();
    f.dom
        .set_property_by_name(
            loose,
            "ReferenceCageMeshContent",
            Value::Content(Content::from_uri("rbxassetid://1")),
        )
        .unwrap();
    assert!(matches!(
        f.dom.prepare_texture_transfer(loose),
        Err(TextureTransferError::UnsupportedContent(_))
    ));
    f.dom
        .set_property_by_name(
            loose,
            "ReferenceCageMeshContent",
            Value::Content(Content::none()),
        )
        .unwrap();

    f.dom
        .set_property_by_name(loose, "UVMinBound", Value::Vector2(Vector2::new(1.0, 0.0)))
        .unwrap();
    f.dom
        .set_property_by_name(loose, "UVMaxBound", Value::Vector2(Vector2::new(0.0, 1.0)))
        .unwrap();
    assert_eq!(
        f.dom.prepare_texture_transfer(loose),
        Err(TextureTransferError::InvalidBounds)
    );
}

#[test]
fn unsupported_uri_mesh_content_stays_explicit() {
    let mut f = fixture();
    f.dom
        .set_property_by_name(
            f.part,
            "MeshContent",
            Value::Content(Content::from_uri("rbxassetid://1")),
        )
        .unwrap();
    assert!(matches!(
        f.dom.prepare_texture_transfer(f.transfer),
        Err(TextureTransferError::UnsupportedContent(
            "MeshPart.MeshContent"
        ))
    ));
}

#[test]
fn not_prepared_and_destroyed_lifecycle() {
    let mut f = fixture();
    assert_eq!(
        f.dom.texture_transfer_mesh(f.transfer).unwrap_err(),
        TextureTransferError::NotPrepared
    );
    f.dom.prepare_texture_transfer(f.transfer).unwrap();
    f.dom.destroy(f.transfer).unwrap();
    assert_eq!(
        f.dom.prepare_texture_transfer(f.transfer),
        Err(TextureTransferError::Destroyed)
    );
    assert_eq!(
        f.dom.texture_transfer_mesh(f.transfer).unwrap_err(),
        TextureTransferError::Invalidated
    );
}

#[test]
fn cage_without_uvs_is_rejected() {
    let mut f = fixture();
    let cage = f.dom.create_by_name("EditableMesh").unwrap();
    let mesh = f.dom.editable_mesh_mut(cage).unwrap();
    let a = mesh.add_vertex(Vec3::new(0.0, 0.0, 0.0)).unwrap();
    let b = mesh.add_vertex(Vec3::new(1.0, 0.0, 0.0)).unwrap();
    let c = mesh.add_vertex(Vec3::new(0.0, 1.0, 0.0)).unwrap();
    mesh.add_face(&[a, b, c]).unwrap();
    f.dom
        .set_property_by_name(f.wrap_target, "CageMeshContent", content(cage))
        .unwrap();
    assert_eq!(
        f.dom.prepare_texture_transfer(f.transfer),
        Err(TextureTransferError::NoUVs)
    );
}

fn ring_mesh(dom: &mut Dom, centre: (f32, f32), faces: [usize; 8], picks: &[u8; 8]) -> InstanceId {
    let ring = [
        (-1.0, -1.0),
        (0.0, -1.0),
        (1.0, -1.0),
        (1.0, 0.0),
        (1.0, 1.0),
        (0.0, 1.0),
        (-1.0, 1.0),
        (-1.0, 0.0),
    ];
    let id = dom.create_by_name("EditableMesh").unwrap();
    let mesh = dom.editable_mesh_mut(id).unwrap();
    let middle = mesh.add_vertex(Vec3::new(centre.0, centre.1, 0.0)).unwrap();
    let outer = ring.map(|(x, y)| mesh.add_vertex(Vec3::new(x, y, 0.0)).unwrap());
    let uvs = ring.map(|(x, y): (f32, f32)| {
        mesh.add_uv(Vec2::new(0.5 + 0.4 * x, 0.5 - 0.4 * y))
            .unwrap()
    });
    for side in faces {
        let next = (side + 1) % 8;
        let face = mesh.add_face(&[middle, outer[side], outer[next]]).unwrap();
        let seam = match picks[side] {
            b'b' => Vec2::new(0.5, 0.65),
            b'r' => Vec2::new(0.65, 0.5),
            b't' => Vec2::new(0.5, 0.35),
            _ => Vec2::new(0.35, 0.5),
        };
        let seam = mesh.add_uv(seam).unwrap();
        mesh.set_face_uvs(face, &[seam, uvs[side], uvs[next]])
            .unwrap();
    }
    id
}

#[test]
fn a_projected_seam_takes_the_uv_studio_takes() {
    for (centre, faces, picks, studio) in [
        (
            (0.0, 0.0),
            [4, 6, 7, 3, 5, 0, 1, 2],
            b"btlrbltr",
            Vec2::new(0.6875, 0.5),
        ),
        (
            (0.4, 0.2),
            [1, 7, 3, 2, 6, 4, 0, 5],
            b"tbltlrbr",
            Vec2::new(0.5, 0.3125),
        ),
    ] {
        let mut f = fixture();
        let mesh = ring_mesh(&mut f.dom, centre, faces, picks);
        f.dom
            .set_property_by_name(f.part, "MeshContent", content(mesh))
            .unwrap();
        f.dom
            .set_property_by_name(f.wrap_target, "CageMeshContent", content(mesh))
            .unwrap();
        f.dom.prepare_texture_transfer(f.transfer).unwrap();
        for triangle in f.dom.texture_transfer_mesh(f.transfer).unwrap().triangles() {
            assert!((triangle.uvs[0] - studio).length() < 1e-5, "{centre:?}");
        }
    }
}

#[test]
fn a_face_that_leaves_the_cage_bounds_is_not_projected() {
    let mut f = fixture();
    let mesh = quad_mesh(&mut f.dom, Vec2::ZERO, 0.0);
    let editable = f.dom.editable_mesh_mut(mesh).unwrap();
    let vertices = [2.0, 3.0, 4.0].map(|x| {
        editable
            .add_vertex(Vec3::new(x, (x - 2.0) * (4.0 - x), 0.0))
            .unwrap()
    });
    let face = editable.add_face(&vertices).unwrap();
    let uvs = [(0.0, 1.25), (1.0, 1.25), (0.5, 1.5)]
        .map(|(u, v)| editable.add_uv(Vec2::new(u, v)).unwrap());
    editable.set_face_uvs(face, &uvs).unwrap();
    f.dom
        .set_property_by_name(f.part, "MeshContent", content(mesh))
        .unwrap();
    f.dom
        .set_property_by_name(f.wrap_target, "CageMeshContent", content(mesh))
        .unwrap();
    f.dom.prepare_texture_transfer(f.transfer).unwrap();
    let prepared = f.dom.texture_transfer_mesh(f.transfer).unwrap();
    assert_eq!(prepared.triangles().len(), 2);
}
