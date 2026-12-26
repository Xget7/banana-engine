use glam::{Vec2, Vec3};
use rook_types::{CFrame, Color3};
use std::collections::BTreeMap;

use super::*;

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-5
}

fn mesh_with_triangle() -> (EditableMesh, i64, i64, i64, i64) {
    let mut mesh = EditableMesh::new(false);
    let v0 = mesh.add_vertex(Vec3::new(0.0, 0.0, 0.0)).unwrap();
    let v1 = mesh.add_vertex(Vec3::new(2.0, 0.0, 0.0)).unwrap();
    let v2 = mesh.add_vertex(Vec3::new(0.0, 2.0, 0.0)).unwrap();
    let face = mesh.add_triangle(v0, v1, v2).unwrap();
    (mesh, v0, v1, v2, face)
}

#[test]
fn default_mesh_is_empty_and_mutable() {
    let mesh = EditableMesh::new(false);
    assert!(!mesh.fixed_size());
    assert!(mesh.get_vertices().is_empty());
    assert_eq!(mesh.get_center(), Vec3::ZERO);
    assert_eq!(mesh.get_size(), Vec3::ZERO);
}

#[test]
fn ids_are_stable_unique_and_never_reused_by_removal() {
    let mut mesh = EditableMesh::new(false);
    let v1 = mesh.add_vertex(Vec3::ZERO).unwrap();
    let v2 = mesh.add_vertex(Vec3::X).unwrap();
    let v3 = mesh.add_vertex(Vec3::Y).unwrap();
    let face = mesh.add_triangle(v1, v2, v3).unwrap();
    assert_ne!(v1, v2);
    assert_ne!(face, v1);
    assert_eq!(mesh.id_debug_string(v1).unwrap(), "v1");
    assert_eq!(mesh.id_debug_string(face).unwrap(), "f1");
    assert!(mesh.id_debug_string(0).is_err());
    assert!(mesh.id_debug_string(-1).is_err());
    assert!(mesh.id_debug_string(9999).is_err());

    let v4 = mesh.add_vertex(Vec3::Z).unwrap();
    assert!(v4 > v3);
    mesh.remove_face(face).unwrap();
    assert_eq!(mesh.face_count(), 0);
    assert!(mesh.get_face_vertices(face).is_err());
    assert!(mesh.get_vertices().contains(&v4));
    let removed = mesh.remove_unused().unwrap();
    assert!(removed.contains(&v4));
    assert!(mesh.get_position(v4).is_err());
    let v5 = mesh.add_vertex(Vec3::ZERO).unwrap();
    assert!(v5 > v4, "a removed ID is never handed out again");
    // IDs of other types never alias.
    let n = mesh.add_normal(None).unwrap();
    let uv = mesh.add_uv(Vec2::ZERO).unwrap();
    let c = mesh.add_color(Color3::new(1.0, 1.0, 1.0), 1.0).unwrap();
    let bone = mesh
        .add_bone("B".into(), None, CFrame::IDENTITY, true)
        .unwrap();
    for id in [v1, v5, n, uv, c, bone] {
        assert_ne!(id, 0);
    }
    assert_eq!(mesh.get_vertices(), vec![v5]);
}

#[test]
fn creation_limits_apply_to_single_and_batch_adds() {
    let mut mesh = EditableMesh::new(false);
    let positions: Vec<Vec3> = (0..MAX_VERTICES)
        .map(|i| Vec3::new(i as f32, 0.0, 0.0))
        .collect();
    let ids = mesh.batch_add_vertices(&positions).unwrap();
    assert_eq!(ids.len(), MAX_VERTICES as usize);
    assert!(matches!(
        mesh.add_vertex(Vec3::ZERO),
        Err(MeshError::Limit {
            limit: MAX_VERTICES,
            ..
        })
    ));
    assert!(matches!(
        mesh.batch_add_vertices(&[Vec3::ZERO]),
        Err(MeshError::Limit {
            limit: MAX_VERTICES,
            ..
        })
    ));

    let mut quads = EditableMesh::new(false);
    let v: Vec<i64> = (0..4)
        .map(|i| quads.add_vertex(Vec3::new(i as f32, 0.0, 0.0)).unwrap())
        .collect();
    for _ in 0..(MAX_TRIANGLES / 2) {
        quads.add_face(&v).unwrap();
    }
    assert_eq!(quads.triangle_count(), MAX_TRIANGLES);
    assert!(matches!(
        quads.add_face(&v),
        Err(MeshError::Limit {
            limit: MAX_TRIANGLES,
            ..
        })
    ));
    assert!(matches!(
        quads.add_triangle(v[0], v[1], v[2]),
        Err(MeshError::Limit {
            limit: MAX_TRIANGLES,
            ..
        })
    ));
    assert!(matches!(
        quads.batch_add_faces(&[vec![v[0], v[1], v[2]]]),
        Err(MeshError::Limit {
            limit: MAX_TRIANGLES,
            ..
        })
    ));
    assert_eq!(quads.get_faces().len(), (MAX_TRIANGLES / 2) as usize);

    let mut small = EditableMesh::new(false);
    let a = small.add_vertex(Vec3::ZERO).unwrap();
    let b = small.add_vertex(Vec3::X).unwrap();
    let c = small.add_vertex(Vec3::Y).unwrap();
    assert!(
        small
            .batch_add_faces(&[vec![a, b, c], vec![a, b, 999_999]])
            .is_err()
    );
    assert!(
        small.get_faces().is_empty(),
        "a bad face rejects the whole batch"
    );
}

#[test]
fn fixed_size_refuses_topology_but_accepts_value_edits() {
    let mut mesh = EditableMesh::new(false);
    let v0 = mesh.add_vertex(Vec3::ZERO).unwrap();
    let v1 = mesh.add_vertex(Vec3::X).unwrap();
    let v2 = mesh.add_vertex(Vec3::Y).unwrap();
    let face = mesh.add_triangle(v0, v1, v2).unwrap();
    let v3 = mesh.add_vertex(Vec3::new(1.0, 1.0, 0.0)).unwrap();
    mesh.add_face(&[v0, v1, v2, v3]).unwrap();
    let n = mesh.add_normal(None).unwrap();
    let uv = mesh.add_uv(Vec2::ZERO).unwrap();
    let color = mesh.add_color(Color3::new(1.0, 1.0, 1.0), 1.0).unwrap();
    let bone = mesh
        .add_bone("B".into(), None, CFrame::IDENTITY, true)
        .unwrap();
    let mut fixed = mesh.into_fixed_size();
    assert!(fixed.fixed_size());
    fixed.set_position(v0, Vec3::new(1.0, 2.0, 3.0)).unwrap();
    fixed.set_normal(n, Vec3::Z).unwrap();
    fixed.set_uv(uv, Vec2::new(0.5, 0.5)).unwrap();
    fixed.set_color(color, Color3::new(0.0, 1.0, 0.0)).unwrap();
    fixed.set_color_alpha(color, 0.5).unwrap();
    fixed.set_face_normals(face, &[n, n, n]).unwrap();
    fixed.set_vertex_face_uv(v0, face, uv).unwrap();
    fixed
        .batch_set_positions(&[v0], &[Vec3::new(4.0, 5.0, 6.0)])
        .unwrap();
    assert_eq!(fixed.get_position(v0).unwrap(), Vec3::new(4.0, 5.0, 6.0));

    assert!(matches!(
        fixed.add_vertex(Vec3::ZERO),
        Err(MeshError::FixedSize)
    ));
    assert!(matches!(
        fixed.add_face(&[v0, v1, v2]),
        Err(MeshError::FixedSize)
    ));
    assert!(matches!(fixed.add_normal(None), Err(MeshError::FixedSize)));
    assert!(matches!(
        fixed.add_uv(Vec2::ZERO),
        Err(MeshError::FixedSize)
    ));
    assert!(matches!(
        fixed.add_color(Color3::new(0.0, 0.0, 0.0), 1.0),
        Err(MeshError::FixedSize)
    ));
    assert!(matches!(fixed.remove_face(face), Err(MeshError::FixedSize)));
    assert!(matches!(fixed.remove_unused(), Err(MeshError::FixedSize)));
    assert!(matches!(fixed.clear(), Err(MeshError::FixedSize)));
    assert!(matches!(fixed.triangulate(), Err(MeshError::FixedSize)));
    assert!(matches!(
        fixed.merge_vertices(0.0),
        Err(MeshError::FixedSize)
    ));
    assert!(matches!(
        fixed.add_bone("C".into(), None, CFrame::IDENTITY, true),
        Err(MeshError::FixedSize)
    ));
    assert!(matches!(fixed.remove_bone(bone), Err(MeshError::FixedSize)));
    fixed.set_face_vertices(face, &[v1, v2, v0]).unwrap();
    assert!(matches!(
        fixed.set_face_vertices(face, &[v0, v1, v2, v0]),
        Err(MeshError::FixedSize)
    ));
}

#[test]
fn auto_normals_follow_geometry_and_manual_values_override_them() {
    let (mut mesh, _v0, _v1, v2, face) = mesh_with_triangle();
    assert_eq!(
        mesh.get_normal(mesh.get_face_normals(face).unwrap()[0])
            .unwrap(),
        Vec3::Z
    );
    mesh.set_position(v2, Vec3::new(0.0, 0.0, 2.0)).unwrap();
    assert_eq!(
        mesh.get_normal(mesh.get_face_normals(face).unwrap()[0])
            .unwrap(),
        Vec3::NEG_Y
    );

    let n = mesh.add_normal(None).unwrap();
    mesh.set_face_normals(face, &[n, n, n]).unwrap();
    mesh.set_normal(n, Vec3::new(0.0, 0.0, 5.0)).unwrap();
    assert_eq!(mesh.get_normal(n).unwrap(), Vec3::new(0.0, 0.0, 5.0));
    mesh.set_normal(n, Vec3::new(1.0, 2.0, 3.0)).unwrap();
    assert_eq!(mesh.get_normal(n).unwrap(), Vec3::new(1.0, 2.0, 3.0));
    mesh.reset_normal(n).unwrap();
    let auto = mesh.get_normal(n).unwrap();
    assert!(near(auto.x, 0.0) && near(auto.y, -1.0) && near(auto.z, 0.0));

    // A shared normal ID averages the area-weighted normals of its faces.
    let mut m2 = EditableMesh::new(false);
    let a = m2.add_vertex(Vec3::ZERO).unwrap();
    let b = m2.add_vertex(Vec3::X).unwrap();
    let c = m2.add_vertex(Vec3::Y).unwrap();
    let d = m2.add_vertex(Vec3::Z).unwrap();
    let f1 = m2.add_triangle(a, b, c).unwrap(); // +Z
    let f2 = m2.add_triangle(a, b, d).unwrap(); // -Y
    let shared = m2.add_normal(None).unwrap();
    m2.set_face_normals(f1, &[shared; 3]).unwrap();
    m2.set_face_normals(f2, &[shared; 3]).unwrap();
    let avg = m2.get_normal(shared).unwrap();
    let expected = Vec3::new(0.0, -1.0, 1.0).normalize();
    assert!(avg.distance(expected) < 1e-5, "{avg:?}");
    assert!(near(avg.length(), 1.0));

    // Degenerate faces produce a finite zero normal, never NaN.
    let mut deg = EditableMesh::new(false);
    let p0 = deg.add_vertex(Vec3::ZERO).unwrap();
    let p1 = deg.add_vertex(Vec3::X).unwrap();
    let p2 = deg.add_vertex(Vec3::new(2.0, 0.0, 0.0)).unwrap();
    let df = deg.add_triangle(p0, p1, p2).unwrap();
    let dn = deg.get_face_normals(df).unwrap()[0];
    assert_eq!(deg.get_normal(dn).unwrap(), Vec3::ZERO);
    assert_eq!(deg.get_center(), Vec3::new(1.0, 0.0, 0.0));
}

#[test]
fn queries_return_closest_points_and_barycentric_hits() {
    let (mesh, v0, v1, v2, face) = mesh_with_triangle();
    assert_eq!(
        mesh.find_closest_vertex(Vec3::new(0.1, 0.1, 9.0)).unwrap(),
        v0
    );
    assert_eq!(
        mesh.find_vertices_within_sphere(Vec3::new(0.5, 0.0, 0.0), 1.1)
            .unwrap(),
        vec![v0]
    );
    assert!(mesh.find_vertices_within_sphere(Vec3::ZERO, -1.0).is_err());

    let (f, point, bary, vids) = mesh
        .find_closest_point_on_surface(Vec3::new(1.0, 1.0, 5.0))
        .unwrap();
    assert_eq!(f, face);
    assert!(vids.contains(&v0) || vids.contains(&v1) || vids.contains(&v2));
    assert!(near(point.x, 1.0) && near(point.y, 1.0) && near(point.z, 0.0));
    assert!(near(bary.x + bary.y + bary.z, 1.0));
    let pos = |id| mesh.get_position(id).unwrap();
    let reconstructed = pos(vids[0]) * bary.x + pos(vids[1]) * bary.y + pos(vids[2]) * bary.z;
    assert!(reconstructed.distance(point) < 1e-5);

    let (f, point, bary, vids) = mesh
        .raycast_local(Vec3::new(0.5, 0.5, 2.0), Vec3::new(0.0, 0.0, -4.0))
        .unwrap();
    assert_eq!(f, face);
    assert!(near(point.x, 0.5) && near(point.y, 0.5) && near(point.z, 0.0));
    assert!(near(bary.x + bary.y + bary.z, 1.0));
    let reconstructed = pos(vids[0]) * bary.x + pos(vids[1]) * bary.y + pos(vids[2]) * bary.z;
    assert!(reconstructed.distance(point) < 1e-5);
    // Two-sided: a ray from behind hits the same face at the same point.
    assert!(
        mesh.raycast_local(Vec3::new(0.5, 0.5, -2.0), Vec3::new(0.0, 0.0, 4.0))
            .is_some()
    );
    assert!(
        mesh.raycast_local(Vec3::new(3.0, 3.0, 1.0), Vec3::new(0.0, 0.0, -1.0))
            .is_none()
    );
    assert!(
        mesh.raycast_local(Vec3::new(0.5, 0.5, 1.0), Vec3::ZERO)
            .is_none()
    );
    assert!(mesh.raycast_local(Vec3::ZERO, Vec3::X).is_none());

    // Quad queries name three of the four corners, weights summing to 1.
    let mut quad = EditableMesh::new(false);
    let qa = quad.add_vertex(Vec3::ZERO).unwrap();
    let qb0 = quad.add_vertex(Vec3::new(2.0, 0.0, 0.0)).unwrap();
    let qc = quad.add_vertex(Vec3::new(2.0, 2.0, 0.0)).unwrap();
    let qd = quad.add_vertex(Vec3::new(0.0, 2.0, 0.0)).unwrap();
    let q = quad.add_face(&[qa, qb0, qc, qd]).unwrap();
    let (qf, _qp, qb, qv) = quad
        .raycast_local(Vec3::new(0.5, 0.25, 2.0), Vec3::new(0.0, 0.0, -4.0))
        .unwrap();
    assert_eq!(qf, q);
    assert!(near(qb.x + qb.y + qb.z, 1.0));
    assert_eq!(qv.len(), 3);
    assert!(qv[0] != qv[1] && qv[1] != qv[2] && qv[0] != qv[2]);
    let (cf, cp, cb, _) = quad
        .find_closest_point_on_surface(Vec3::new(0.5, 0.25, 1.0))
        .unwrap();
    assert_eq!(cf, q);
    assert!(cp.distance(Vec3::new(0.5, 0.25, 0.0)) < 1e-5);
    assert!(near(cb.x + cb.y + cb.z, 1.0));

    let mut empty = EditableMesh::new(false);
    let v = empty.add_vertex(Vec3::ZERO).unwrap();
    assert!(matches!(
        empty.find_closest_point_on_surface(Vec3::ONE),
        Err(MeshError::NoFaces)
    ));
    assert!(empty.raycast_local(Vec3::Z, Vec3::NEG_Z).is_none());
    assert_eq!(empty.find_closest_vertex(Vec3::Z).unwrap(), v);
}

#[test]
fn a_ray_reaches_as_far_as_its_direction_is_long() {
    let (mesh, _, _, _, face) = mesh_with_triangle();
    let hit = |length: f32| {
        mesh.raycast_local(Vec3::new(0.5, 0.5, 1.0), Vec3::new(0.0, 0.0, -length))
            .map(|hit| hit.0)
    };
    assert_eq!(hit(0.5), None);
    assert_eq!(hit(1.0), None);
    assert_eq!(hit(2.0), Some(face));
}

#[test]
fn colors_quantize_to_bytes_on_every_write() {
    let mut mesh = EditableMesh::new(false);
    let byte = |b: u8| f32::from(b) / 255.0;
    let color = mesh.add_color(Color3::new(1.0, 0.5, 0.0), 0.75).unwrap();
    assert_eq!(
        mesh.get_color(color).unwrap(),
        Color3::new(1.0, byte(128), 0.0)
    );
    assert_eq!(mesh.get_color_alpha(color).unwrap(), byte(192));
    mesh.set_color(color, Color3::new(0.25, -1.0, 2.0)).unwrap();
    mesh.set_color_alpha(color, 0.25).unwrap();
    assert_eq!(
        mesh.get_color(color).unwrap(),
        Color3::new(byte(64), 0.0, 1.0)
    );
    assert_eq!(mesh.get_color_alpha(color).unwrap(), byte(64));
    mesh.batch_set_color_alphas(&[color], &[0.5]).unwrap();
    assert_eq!(mesh.get_color_alpha(color).unwrap(), byte(128));
}

#[test]
fn clear_starts_ids_over() {
    let (mut mesh, v0, _, _, face) = mesh_with_triangle();
    let later = mesh.add_vertex(Vec3::ONE).unwrap();
    mesh.clear().unwrap();
    assert_eq!(
        mesh.get_position(later).unwrap_err().to_string(),
        "Invalid id"
    );
    let fresh = mesh.add_vertex(Vec3::ZERO).unwrap();
    assert_eq!(fresh, v0);
    assert_ne!(fresh, later);
    assert!(mesh.get_face_vertices(face).is_err());
}

#[test]
fn triangulate_replaces_a_quad_with_two_new_faces() {
    let (mut mesh, v0, v1, v2, triangle) = mesh_with_triangle();
    let v3 = mesh.add_vertex(Vec3::new(2.0, 2.0, 0.0)).unwrap();
    let quad = mesh.add_face(&[v0, v1, v3, v2]).unwrap();
    mesh.triangulate().unwrap();
    let faces = mesh.get_faces();
    assert_eq!(faces.len(), 3);
    assert_eq!(mesh.face_count(), 3);
    assert!(faces.contains(&triangle));
    assert!(!faces.contains(&quad));
    assert_eq!(
        mesh.get_face_vertices(quad).unwrap_err().to_string(),
        "Invalid id"
    );
    assert!(
        faces
            .iter()
            .all(|&f| mesh.get_face_vertices(f).unwrap().len() == 3)
    );
}

#[test]
fn merge_vertices_welds_clusters_and_preserves_corner_attributes() {
    let mut mesh = EditableMesh::new(false);
    let a0 = mesh.add_vertex(Vec3::new(0.0, 0.0, 0.0)).unwrap();
    let a1 = mesh.add_vertex(Vec3::new(1.0, 0.0, 0.0)).unwrap();
    let a2 = mesh.add_vertex(Vec3::new(0.0, 1.0, 0.0)).unwrap();
    let b0 = mesh.add_vertex(Vec3::new(1.0, 0.001, 0.0)).unwrap();
    let b1 = mesh.add_vertex(Vec3::new(1.0, 1.0, 0.0)).unwrap();
    let b2 = mesh.add_vertex(Vec3::new(0.0, 1.0, 0.0)).unwrap();
    let fa = mesh.add_triangle(a0, a1, a2).unwrap();
    let fb = mesh.add_triangle(b0, b1, b2).unwrap();
    let attrs = mesh.get_face_uvs(fb).unwrap();
    let merged = mesh.merge_vertices(0.01).unwrap();
    assert!(merged.is_empty());
    assert_eq!(mesh.get_vertices().len(), 6);
    assert_eq!(mesh.get_face_vertices(fb).unwrap(), vec![a1, b1, a2]);
    assert_eq!(mesh.get_face_uvs(fb).unwrap(), attrs);
    assert_eq!(mesh.get_adjacent_faces(fa).unwrap(), vec![fb]);
    assert!(mesh.merge_vertices(-0.1).is_err());
    assert!(mesh.merge_vertices(f32::NAN).is_err());
}

#[test]
fn merge_vertices_lists_only_groups_of_three_or_more() {
    let mut mesh = EditableMesh::new(false);
    let mut add = |x: f32| mesh.add_vertex(Vec3::new(x, 0.0, 0.0)).unwrap();
    let (a, b, c) = (add(0.0), add(0.0), add(0.0));
    let (d, e) = (add(5.0), add(5.0));
    let face = mesh.add_triangle(c, e, b).unwrap();
    let merged = mesh.merge_vertices(0.0).unwrap();
    assert_eq!(merged, BTreeMap::from([(b, a), (c, a)]));
    assert_eq!(mesh.get_face_vertices(face).unwrap(), vec![a, d, a]);
}

#[test]
fn batch_writes_apply_until_invalid_and_removals_are_atomic() {
    let mut mesh = EditableMesh::new(false);
    let v0 = mesh.add_vertex(Vec3::ZERO).unwrap();
    let v1 = mesh.add_vertex(Vec3::X).unwrap();
    let v2 = mesh.add_vertex(Vec3::Y).unwrap();
    let f = mesh.add_triangle(v0, v1, v2).unwrap();
    let f2 = mesh.add_triangle(v0, v1, v2).unwrap();
    let err = mesh
        .batch_set_positions(&[v0, 999_999], &[Vec3::new(5.0, 0.0, 0.0), Vec3::ZERO])
        .unwrap_err();
    assert!(matches!(err, MeshError::InvalidId { .. }));
    assert_eq!(mesh.get_position(v0).unwrap(), Vec3::new(5.0, 0.0, 0.0));
    assert_eq!(mesh.get_position(v1).unwrap(), Vec3::X);

    assert!(mesh.batch_remove_faces(&[f, 999_999]).is_err());
    assert_eq!(mesh.get_faces().len(), 2, "invalid batch removes nothing");
    mesh.batch_remove_faces(&[f, f]).unwrap();
    assert_eq!(mesh.get_faces(), vec![f2]);
    assert!(mesh.batch_remove_faces(&[f]).is_err());

    let normals = mesh.get_face_normals(f2).unwrap();
    mesh.batch_reset_normals(&[normals[0], 999_999])
        .unwrap_err();
    let n = normals[0];
    assert_eq!(mesh.get_normal(n).unwrap(), Vec3::NEG_Z);
}

#[test]
fn bones_and_facs_validate_relationships_and_clean_up() {
    let mut mesh = EditableMesh::new(false);
    let v = mesh.add_vertex(Vec3::ZERO).unwrap();
    let root = mesh
        .add_bone("Root".into(), None, CFrame::IDENTITY, false)
        .unwrap();
    let jaw = mesh
        .add_bone(
            "Jaw".into(),
            Some(root),
            CFrame::from_position(Vec3::Y),
            true,
        )
        .unwrap();
    let brow = mesh
        .add_bone("Brow".into(), None, CFrame::IDENTITY, true)
        .unwrap();
    assert!(
        mesh.add_bone("Jaw".into(), None, CFrame::IDENTITY, false)
            .is_err()
    );
    assert!(
        mesh.add_bone("x".repeat(MAX_BONE_NAME + 1), None, CFrame::IDENTITY, false)
            .is_err()
    );
    assert!(mesh.set_bone_parent(jaw, Some(jaw)).is_err());
    assert!(mesh.set_bone_parent(root, Some(jaw)).is_err());
    assert!(mesh.set_bone_parent(jaw, Some(brow)).is_ok());
    assert!(mesh.set_bone_parent(brow, Some(jaw)).is_err());
    mesh.set_bone_parent(brow, None).unwrap();
    assert_eq!(mesh.get_bone_parent(root).unwrap(), None);
    assert_eq!(mesh.get_bone_parent(jaw).unwrap(), Some(brow));
    assert_eq!(mesh.get_bone_by_name("Jaw").unwrap(), jaw);
    assert!(mesh.get_bone_by_name("Nope").is_err());

    mesh.set_vertex_bones(v, &[jaw, brow]).unwrap();
    mesh.set_vertex_bone_weights(v, &[0.75, 0.25]).unwrap();
    assert!(mesh.set_vertex_bones(v, &[jaw, jaw]).is_err());
    assert!(
        mesh.set_vertex_bones(v, &[jaw, brow, root, brow, jaw])
            .is_err()
    );
    assert!(mesh.set_vertex_bone_weights(v, &[1.0]).is_err());
    assert!(mesh.set_vertex_bone_weights(v, &[1.5, -0.5]).is_err());
    assert_eq!(
        mesh.set_facs_pose(0, &[(root, CFrame::IDENTITY)])
            .unwrap_err()
            .to_string(),
        "Only virtual bones can be used in Facs Poses, unable to use bone \"Root\", id 25769803777"
    );
    assert_ne!(mesh.get_bones()[0], root);
    mesh.set_facs_pose(0, &[(jaw, CFrame::from_position(Vec3::Z))])
        .unwrap();
    mesh.set_facs_bone_pose(0, brow, CFrame::from_position(Vec3::X))
        .unwrap();
    assert_eq!(mesh.get_facs_pose(0).len(), 2);
    let actions = [1, 0];
    mesh.set_facs_corrective_pose(
        &actions,
        &[(jaw, CFrame::IDENTITY), (brow, CFrame::IDENTITY)],
    )
    .unwrap();
    assert_eq!(mesh.get_facs_corrective_poses(), vec![vec![0, 1]]);
    assert_eq!(mesh.get_facs_corrective_pose(&[0, 1]).unwrap().len(), 2);
    assert!(mesh.get_facs_corrective_pose(&[0]).is_err());
    assert!(mesh.set_facs_corrective_pose(&[0, 0], &[]).is_err());
    assert!(
        mesh.set_facs_corrective_pose(&[0, 1], &[(root, CFrame::IDENTITY)])
            .is_err()
    );
    assert!(
        mesh.set_facs_pose(1, &[(jaw, CFrame::IDENTITY), (jaw, CFrame::IDENTITY)])
            .is_err()
    );

    mesh.remove_bone(jaw).unwrap();
    assert_eq!(mesh.get_vertex_bones(v).unwrap(), vec![brow]);
    assert_eq!(
        mesh.get_vertex_bone_weights(v).unwrap(),
        vec![64.0_f32 / 255.0]
    );
    assert_eq!(
        mesh.get_facs_pose(0),
        vec![(brow, CFrame::from_position(Vec3::X))]
    );
    assert_eq!(mesh.get_bone_parent(brow).unwrap(), None);
    assert!(mesh.set_vertex_bones(v, &[jaw]).is_err());
}

#[test]
fn bone_weights_quantize_on_set_and_survive_bone_removal() {
    let cases: &[(f64, u8, u8)] = &[
        (0.0, 255, 0),
        (0.001, 255, 0),
        (0.002, 255, 0),
        (0.0039, 255, 0),
        (0.00390625, 255, 1),
        (0.00391, 254, 1),
        (0.1, 230, 25),
        (0.2, 204, 51),
        (0.24999, 192, 63),
        (0.25, 192, 64),
        (0.25001, 191, 64),
        (0.333333, 170, 85),
        (0.49999, 128, 127),
        (0.5, 128, 128),
        (0.50001, 127, 128),
        (0.75, 64, 192),
        (0.9, 25, 230),
        (0.996, 1, 254),
        (0.9999, 0, 255),
        (1.0, 0, 255),
    ];
    for &(weight, first_units, second_units) in cases {
        let mut mesh = EditableMesh::new(false);
        let a = mesh
            .add_bone("A".into(), None, CFrame::IDENTITY, true)
            .unwrap();
        let b = mesh
            .add_bone("B".into(), None, CFrame::IDENTITY, true)
            .unwrap();
        let v = mesh.add_vertex(Vec3::ZERO).unwrap();
        mesh.set_vertex_bones(v, &[a, b]).unwrap();
        let first_input = (1.0 - weight) as f32;
        let second_input = weight as f32;
        mesh.set_vertex_bone_weights(v, &[first_input, second_input])
            .unwrap();
        let first = first_units as f32 / 255.0;
        let second = second_units as f32 / 255.0;
        assert_eq!(
            mesh.get_vertex_bone_weights(v).unwrap(),
            vec![first, second]
        );
        mesh.remove_bone(a).unwrap();
        assert_eq!(mesh.get_vertex_bones(v).unwrap(), vec![b]);
        assert_eq!(mesh.get_vertex_bone_weights(v).unwrap(), vec![second]);
    }
}

#[test]
fn dom_owns_editable_geometry_and_drops_it_with_the_instance() {
    let mut dom = Dom::new();
    let id = dom.create_by_name("EditableMesh").unwrap();
    assert_eq!(dom.class_name(id), "EditableMesh");
    assert!(dom.editable_mesh(id).is_some());
    dom.editable_mesh_mut(id)
        .unwrap()
        .add_vertex(Vec3::ZERO)
        .unwrap();
    let copy = dom.clone_instance(id).unwrap();
    let copy_v = dom.editable_mesh(copy).unwrap().get_vertices()[0];
    let original_v = dom.editable_mesh(id).unwrap().get_vertices()[0];
    dom.editable_mesh_mut(copy)
        .unwrap()
        .set_position(copy_v, Vec3::ONE)
        .unwrap();
    assert_eq!(
        dom.editable_mesh(id)
            .unwrap()
            .get_position(original_v)
            .unwrap(),
        Vec3::ZERO
    );
    assert_eq!(
        dom.editable_mesh(copy)
            .unwrap()
            .get_position(copy_v)
            .unwrap(),
        Vec3::ONE
    );

    dom.destroy(id).unwrap();
    assert_eq!(collect(&mut dom), vec![id]);
    assert!(!dom.editable_meshes.contains_key(&id));
    assert!(dom.editable_meshes.contains_key(&copy));
    dom.remove_editable_mesh(copy);
    assert!(!dom.editable_meshes.contains_key(&copy));
}

fn collect(dom: &mut Dom) -> Vec<InstanceId> {
    dom.announce_collectable(|_| false);
    dom.free_collected(|_| false)
}

#[test]
fn a_mesh_built_at_once_is_the_one_built_face_by_face() {
    let positions = [Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::ONE, Vec3::X, Vec3::Z];
    let triangles = [[0, 1, 2], [2, 1, 3], [4, 3, 2]];
    let mut single = EditableMesh::new(false);
    let ids = positions.map(|position| single.add_vertex(position).unwrap());
    for [a, b, c] in triangles {
        single.add_triangle(ids[a], ids[b], ids[c]).unwrap();
    }
    let mut bulk = EditableMesh::from_triangles(&positions, &triangles).unwrap();
    assert_eq!(format!("{bulk:?}"), format!("{single:?}"));
    for mesh in [&mut single, &mut bulk] {
        mesh.remove_face(mesh.get_faces()[0]).unwrap();
        let added = mesh.add_vertex(Vec3::NEG_ONE).unwrap();
        mesh.add_triangle(added, ids[1], ids[2]).unwrap();
    }
    assert_eq!(format!("{bulk:?}"), format!("{single:?}"));

    let most = vec![[0, 1, 2]; MAX_TRIANGLES as usize];
    assert!(EditableMesh::from_triangles(&positions, &most).is_ok());
    let refused: [(&[Vec3], Vec<[usize; 3]>); 4] = [
        (&positions, vec![[0, 1, 2]; MAX_TRIANGLES as usize + 1]),
        (&[Vec3::ZERO; MAX_VERTICES as usize + 1], Vec::new()),
        (&positions, vec![[0, 1, 6]]),
        (&positions, vec![[0, 1, 1]]),
    ];
    for (positions, triangles) in refused {
        assert!(EditableMesh::from_triangles(positions, &triangles).is_err());
    }
}
