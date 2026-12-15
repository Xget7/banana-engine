use super::*;
use flate2::{Compression, write::GzEncoder};
use sha2::{Digest, Sha256};
use std::io::Write;

type Mutation = fn(&mut Mesh);

fn grid() -> Mesh {
    let mut mesh = Mesh::default();
    for y in 0..=12 {
        for x in 0..=12 {
            mesh.positions.push([x as f32, y as f32, 0.]);
            mesh.uvs.push([x as f32 / 12., y as f32 / 12.]);
            mesh.normals.push([0., 0., 1.]);
            if x < 12 && y < 12 {
                let i = y * 13 + x;
                mesh.indices
                    .extend([i, i + 1, i + 13, i + 1, i + 14, i + 13]);
            }
        }
    }
    mesh
}

fn tape(path: &Path, mesh: &Mesh) -> Result<()> {
    let geometry = (
        &mesh.positions,
        &mesh.normals,
        &mesh.uvs,
        &mesh.indices,
        (Vec::<u32>::new(), 1u8),
        [(); 0],
        [(); 0],
        None::<()>,
        [(); 0],
    );
    let meshes = [([0u8; 32], &geometry), ([1u8; 32], &geometry)];
    let patch = (0, (), meshes, (), (), (), (), (), (), (), (), (), ());
    let packet = rmp_serde::to_vec(&((), (), (patch, ())))?;
    let mut gzip = GzEncoder::new(Vec::new(), Compression::fast());
    gzip.write_all(&packet)?;
    let compressed = gzip.finish()?;
    let hash = hex::encode(Sha256::digest(&packet));
    let manifest = serde_json::json!({
        "version":1, "frames":1, "entries":[[hash,packet.len(),compressed.len()]]
    });
    fs::write(path.join("manifest.json"), serde_json::to_vec(&manifest)?)?;
    fs::write(path.join("0"), compressed)?;
    Ok(())
}

#[test]
fn recorded_packet_to_renderer_preserves_source_and_reuses_geometry() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source = Arc::new(grid());
    tape(dir.path(), &source)?;
    let output = dir.path().join("levels");
    bake(dir.path(), &output)?;
    let bank: baked::Bank = rmp_serde::from_slice(&fs::read(&output)?)?;
    assert_eq!(bank.0.len(), 1);
    let mut mesh = source.clone();
    assert!(bank.apply(&mut mesh)?);
    assert!(!bank.apply(&mut mesh)?);
    assert!(source.levels.starts.is_empty());
    assert_eq!(mesh.levels.starts[0] as usize, source.indices.len());
    assert_eq!(&mesh.indices[..source.indices.len()], source.indices);
    assert_eq!(mesh.positions, source.positions);
    assert_eq!(mesh.normals, source.normals);
    assert_eq!(mesh.uvs, source.uvs);
    assert!(mesh.indices.len() > source.indices.len());
    assert!(
        mesh.indices
            .iter()
            .all(|&i| (i as usize) < source.positions.len())
    );
    Ok(())
}

#[test]
fn mismatched_packet_digest_cannot_create_output() -> Result<()> {
    let dir = tempfile::tempdir()?;
    tape(dir.path(), &grid())?;
    let manifest = dir.path().join("manifest.json");
    let mut data: serde_json::Value = serde_json::from_slice(&fs::read(&manifest)?)?;
    data["entries"][0][0] = "0".repeat(64).into();
    fs::write(manifest, serde_json::to_vec(&data)?)?;
    let output = dir.path().join("levels");
    assert!(
        bake(dir.path(), &output)
            .unwrap_err()
            .to_string()
            .contains("SHA-256")
    );
    assert!(!output.exists());
    Ok(())
}

#[test]
fn invalid_and_authored_geometry_never_enters_simplifier() {
    let cases: &[Mutation] = &[
        |m| m.indices[0] = u32::MAX,
        |m| m.indices.push(0),
        |m| m.positions[0][0] = f32::INFINITY,
        |m| m.uvs[0][1] = f32::NAN,
        |m| m.normals.clear(),
        |m| m.levels.starts.push(192),
        |m| m.terrain = Some(IgnoredAny),
        |m| m.terrain_corners.push(IgnoredAny),
        |m| m.faces.push(IgnoredAny),
        |m| m.colors.push(IgnoredAny),
    ];
    for mutate in cases {
        let mut mesh = grid();
        mutate(&mut mesh);
        assert!(baked::fingerprint(&mesh).is_none());
        assert!(!simplify::generate(&mut Arc::new(mesh)));
    }
}

#[test]
fn changed_attributes_and_order_invalidate_sidecar() {
    let source = grid();
    let key = baked::fingerprint(&source).unwrap();
    let cases: &[Mutation] = &[
        |m| m.positions[0][0] = 2.,
        |m| m.uvs[0][0] = 0.1,
        |m| m.normals[0][2] = -1.,
        |m| m.indices.swap(0, 1),
    ];
    for mutate in cases {
        let mut mesh = source.clone();
        mutate(&mut mesh);
        assert_ne!(baked::fingerprint(&mesh).unwrap(), key);
    }
}

#[test]
fn malformed_levels_are_rejected_before_mutation() {
    let source = Arc::new(grid());
    let count = source.indices.len() as u32;
    let key = baked::fingerprint(&source).unwrap();
    for (starts, indices, high_quality) in [
        (vec![0], vec![0, 1, 2], 2),
        (vec![count, count + 6], vec![0, 1, 2], 2),
        (vec![count], vec![0, 1, 2], 3),
        (vec![count], vec![0, 1, u32::MAX], 2),
        (vec![count], vec![0, 1], 2),
        (vec![count], source.indices.clone(), 2),
    ] {
        let mut mesh = source.clone();
        let mut bank = baked::Bank::default();
        bank.0.insert(
            key,
            baked::Tail {
                starts,
                indices,
                high_quality,
            },
        );
        assert!(bank.apply(&mut mesh).is_err());
        assert!(Arc::ptr_eq(&source, &mesh));
    }
}

#[test]
fn a_failed_first_threshold_cannot_promote_a_coarser_level() -> Result<()> {
    // This corrugated grid keeps 864 indices at 0.005 error but only 534
    // at 0.015. A retry would expose the 500-stud mesh at 250 studs.
    let mut source = grid();
    for [x, y, z] in &mut source.positions {
        let (x, y) = (*x as u32, *y as u32);
        *z = ((26 * x + y + 46 * x * y) % 53) as f32 / 50.;
    }
    assert!(baked::fingerprint(&source).is_some());
    let dir = tempfile::tempdir()?;
    tape(dir.path(), &source)?;
    let output = dir.path().join("levels");
    bake(dir.path(), &output)?;
    let bank: baked::Bank = rmp_serde::from_slice(&fs::read(output)?)?;
    assert!(bank.0.is_empty());
    Ok(())
}

#[test]
fn bake_keeps_open_edges_and_reserves_largest_error_for_performance() {
    let mut mesh = Arc::new(grid());
    assert!(simplify::generate(&mut mesh));
    assert_eq!(mesh.levels.starts.len(), 3);
    assert_eq!(mesh.levels.high_quality, 3);
    let mut bounds = mesh.levels.starts.clone();
    bounds.push(mesh.indices.len() as u32);
    for range in bounds.windows(2) {
        let level = &mesh.indices[range[0] as usize..range[1] as usize];
        for (i, &[x, y, _]) in mesh.positions.iter().enumerate() {
            if x == 0. || y == 0. || x == 12. || y == 12. {
                assert!(level.contains(&(i as u32)), "boundary vertex {i} removed");
            }
        }
    }
}

#[test]
fn census_distinguishes_authored_faces_uv_and_small_geometry() {
    let cases: &[(&str, Mutation)] = &[
        ("already multilevel", |m| m.levels.starts.push(192)),
        ("union faces or colors", |m| m.faces.push(IgnoredAny)),
        ("union faces or colors", |m| m.colors.push(IgnoredAny)),
        ("incomplete UVs", |m| m.uvs.clear()),
        ("below 64 triangles", |m| m.indices.truncate(189)),
    ];
    for (reason, mutate) in cases {
        let mut mesh = grid();
        mutate(&mut mesh);
        assert_eq!(eligible::check(&mesh, false), Err(*reason));
    }
}

fn expanded_grid() -> Mesh {
    let base = grid();
    let mut expanded = Mesh::default();
    for &index in &base.indices {
        let i = index as usize;
        expanded.indices.push(expanded.positions.len() as u32);
        expanded.positions.push(base.positions[i]);
        expanded.normals.push(base.normals[i]);
        expanded.uvs.push(base.uvs[i]);
    }
    expanded
}

#[test]
fn exact_weld_preserves_triangle_corner_bits_before_and_after_bake() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source = expanded_grid();
    tape(dir.path(), &source)?;
    let output = dir.path().join("weld");
    weld::run(dir.path(), &output)?;
    let bank: welded::Bank = rmp_serde::from_slice(&fs::read(output)?)?;
    let mut mesh = Arc::new(source);
    for add_level in [false, true] {
        if add_level {
            let m = Arc::make_mut(&mut mesh);
            m.levels.starts.push(m.indices.len() as u32);
            m.levels.high_quality = 2;
            m.indices.extend_from_within(..96);
        }
        let mut compact = mesh.clone();
        assert!(bank.apply(&mut compact)?);
        assert_eq!(compact.positions.len(), grid().positions.len());
        assert_eq!(compact.indices.len(), mesh.indices.len());
        assert_eq!(compact.levels.starts, mesh.levels.starts);
        assert_eq!(compact.levels.high_quality, mesh.levels.high_quality);
        for (&i, &j) in mesh.indices.iter().zip(&compact.indices) {
            assert_eq!(
                welded::vertex(&mesh, i as usize),
                welded::vertex(&compact, j as usize)
            );
        }
    }
    Ok(())
}

#[test]
fn unsafe_weld_rejected_before_mutation() {
    let cases: &[Mutation] = &[
        |m| m.normals.fill([0.; 3]),
        |m| m.uvs[0][0] = -0.,
        |m| m.positions[0][0] = -0.,
        |m| m.normals[0][2] *= -1.,
    ];
    for mutate in cases {
        let mut m = grid();
        m.positions[1] = m.positions[0];
        m.normals[1] = m.normals[0];
        m.uvs[1] = m.uvs[0];
        mutate(&mut m);
        let map: Vec<u16> = (0..m.positions.len() as u16)
            .map(|i| i.saturating_sub(1))
            .collect();
        let mut bank = welded::Bank::default();
        bank.0.insert(welded::fingerprint(&m).unwrap(), map);
        let source = Arc::new(m);
        let mut mesh = source.clone();
        assert!(bank.apply(&mut mesh).is_err());
        assert!(Arc::ptr_eq(&mesh, &source));
    }
}

#[test]
fn two_level_profile_keeps_the_source_and_targets_half_and_one_fifth() {
    let original = grid();
    let count = original.indices.len();
    let mut mesh = Arc::new(original.clone());
    assert!(simplify::generate_levels(&mut mesh, true));
    assert_eq!(&mesh.indices[..count], &original.indices);
    assert_eq!(mesh.levels.starts.len(), 2);
    let second = mesh.levels.starts[1] as usize;
    assert!((second - count).abs_diff(count / 2) <= 6);
    assert!((mesh.indices.len() - second).abs_diff(count / 5) <= 6);
    assert_eq!(mesh.levels.high_quality, 3);
}
