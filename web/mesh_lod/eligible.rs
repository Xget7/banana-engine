use super::Mesh;

/// Inputs shared by worker simplification, offline baking and exact remapping.
pub fn check(mesh: &Mesh, keep_levels: bool) -> Result<(), &'static str> {
    let n = mesh.positions.len();
    if !keep_levels && !mesh.levels.starts.is_empty() {
        return Err("already multilevel");
    }
    if mesh.terrain.is_some() || !mesh.terrain_corners.is_empty() {
        return Err("terrain");
    }
    if !mesh.faces.is_empty() || !mesh.colors.is_empty() {
        return Err("union faces or colors");
    }
    if !(1..=60_000).contains(&n) {
        return Err("vertex count outside budget");
    }
    if mesh.uvs.len() != n {
        return Err("incomplete UVs");
    }
    if mesh.normals.len() != n {
        return Err("incomplete normals");
    }
    if mesh.indices.len() < 3 * 64 {
        return Err("below 64 triangles");
    }
    if !mesh.indices.len().is_multiple_of(3) || mesh.indices.iter().any(|&i| i as usize >= n) {
        return Err("invalid triangle indices");
    }
    if !mesh
        .positions
        .iter()
        .flatten()
        .chain(mesh.normals.iter().flatten())
        .chain(mesh.uvs.iter().flatten())
        .all(|x| x.is_finite())
    {
        return Err("non-finite attributes");
    }
    Ok(())
}
