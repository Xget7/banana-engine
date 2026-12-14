use super::{Mesh, Result, visit, welded, write_bank};
use std::{collections::HashMap, path::Path, sync::Arc};

fn mapping(mesh: &Mesh) -> (Vec<u16>, usize) {
    let mut first = HashMap::new();
    let mut next = 0;
    let map = mesh
        .normals
        .iter()
        .enumerate()
        .map(|(i, &normal)| {
            let id = if welded::needs_face_normal(normal) {
                next
            } else {
                *first.entry(welded::vertex(mesh, i)).or_insert(next)
            };
            if id == next {
                next += 1;
            }
            id
        })
        .collect();
    (map, usize::from(next))
}

pub fn run(tape: &Path, output: &Path) -> Result<()> {
    let mut bank = welded::Bank::default();
    let (mut before, mut after) = (0, 0);
    visit(tape, |mesh| {
        let Some(key) = welded::fingerprint(&mesh) else {
            return Ok(());
        };
        if bank.0.contains_key(&key) {
            return Ok(());
        }
        let (map, count) = mapping(&mesh);
        // Skip sidecar storage for negligible reductions.
        if count * 10 > map.len() * 9 {
            return Ok(());
        }
        before += map.len();
        after += count;
        bank.0.insert(key, map);
        let mut mesh = Arc::new(mesh);
        if !bank.apply(&mut mesh)? || mesh.positions.len() != count {
            return Err("vertex map did not match source".into());
        }
        Ok(())
    })?;
    let size = write_bank(output, &bank)?;
    println!(
        "{} unique meshes welded, {before} vertices reduced to {after}, {size} bytes",
        bank.0.len()
    );
    Ok(())
}
