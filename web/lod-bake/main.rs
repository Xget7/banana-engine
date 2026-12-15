//! Bake missing render levels from a recorded tape without starting a browser.
use flate2::read::GzDecoder;
use serde::{Deserialize, de::IgnoredAny};
use sha2::{Digest, Sha256};
use std::{env, fs, io::Read, path::Path, sync::Arc};

#[path = "../mesh_lod/baked.rs"]
mod baked;
#[path = "../mesh_lod/eligible.rs"]
mod eligible;
#[path = "../mesh_lod/simplify.rs"]
mod simplify;
#[cfg(test)]
mod tests;
mod weld;
#[path = "../mesh_lod/welded.rs"]
mod welded;

#[derive(Deserialize)]
struct Manifest {
    version: u32,
    frames: usize,
    entries: Vec<(String, usize, usize)>,
}

// Project wire::Packet -> RemoteFrame -> ScenePatch. The native tool needs
// neither wgpu nor a simulation instance. Serde checks the tuple arities.
#[derive(Deserialize)]
struct Packet(IgnoredAny, IgnoredAny, (Patch, IgnoredAny));

#[derive(Deserialize)]
struct Patch(
    IgnoredAny,
    IgnoredAny,
    Vec<([u8; 32], Mesh)>,
    IgnoredAny,
    IgnoredAny,
    IgnoredAny,
    IgnoredAny,
    IgnoredAny,
    IgnoredAny,
    IgnoredAny,
    IgnoredAny,
    IgnoredAny,
    IgnoredAny,
);

#[derive(Debug, Default, Clone, Deserialize)]
struct Levels {
    starts: Vec<u32>,
    high_quality: u8,
}

#[derive(Debug, Default, Clone, Deserialize)]
struct Mesh {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
    levels: Levels,
    colors: Vec<IgnoredAny>,
    faces: Vec<IgnoredAny>,
    terrain: Option<IgnoredAny>,
    terrain_corners: Vec<IgnoredAny>,
}

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn read_packet(path: &Path, (hash, size, compressed): &(String, usize, usize)) -> Result<Packet> {
    let file = fs::File::open(path)?;
    if *size > 256 * 1024 * 1024 || file.metadata()?.len() != *compressed as u64 {
        return Err("invalid packet length".into());
    }
    let mut data = Vec::with_capacity(*size);
    GzDecoder::new(file)
        .take(*size as u64 + 1)
        .read_to_end(&mut data)?;
    if data.len() != *size || hex::encode(Sha256::digest(&data)) != *hash {
        return Err("packet size or SHA-256 mismatch".into());
    }
    Ok(rmp_serde::from_slice(&data)?)
}

fn visit(tape: &Path, mut consume: impl FnMut(Mesh) -> Result<()>) -> Result<usize> {
    let manifest: Manifest = serde_json::from_slice(&fs::read(tape.join("manifest.json"))?)?;
    if manifest.version != 1 || manifest.frames == 0 || manifest.frames != manifest.entries.len() {
        return Err("invalid tape manifest".into());
    }
    for (frame, entry) in manifest.entries.iter().enumerate() {
        let Packet(_, _, (patch, _)) = read_packet(&tape.join(frame.to_string()), entry)
            .map_err(|e| format!("frame {frame}: {e}"))?;
        for (_, mesh) in patch.2 {
            consume(mesh)?;
        }
    }
    Ok(manifest.frames)
}

fn write_bank(output: &Path, bank: &impl serde::Serialize) -> Result<usize> {
    let bytes = rmp_serde::to_vec(bank)?;
    let mut file = fs::File::create_new(output)?;
    std::io::Write::write_all(&mut file, &bytes)?;
    Ok(bytes.len())
}

fn bake(tape: &Path, output: &Path) -> Result<()> {
    bake_with(tape, output, simplify::generate)
}

fn bake_with(tape: &Path, output: &Path, generate: fn(&mut Arc<Mesh>) -> bool) -> Result<()> {
    let mut bank = baked::Bank::default();
    let (mut seen, mut existing, mut eligible, mut levels) = (0, 0, 0, 0);
    let (mut full, mut last) = (0, 0);
    let mut census = std::collections::BTreeMap::<_, (usize, usize)>::new();
    let mut record = |reason, triangles| {
        let bucket = census.entry(reason).or_default();
        bucket.0 += 1;
        bucket.1 += triangles;
    };
    let frames = visit(tape, |mesh| {
        seen += 1;
        existing += usize::from(!mesh.levels.starts.is_empty());
        let count = mesh.indices.len();
        let Some(key) = baked::fingerprint(&mesh) else {
            let reason = eligible::check(&mesh, false)
                .err()
                .unwrap_or("over index budget");
            let first = mesh
                .levels
                .starts
                .first()
                .map_or(count, |&i| (i as usize).min(count));
            record(reason, first / 3);
            return Ok(());
        };
        eligible += 1;
        if bank.0.contains_key(&key) {
            record("reused sidecar", count / 3);
            return Ok(());
        }
        let mut mesh = Arc::new(mesh);
        generate(&mut mesh);
        let Some(&start) = mesh.levels.starts.last() else {
            record("no valid reduction", count / 3);
            return Ok(());
        };
        record("baked", count / 3);
        full += count / 3;
        last += (mesh.indices.len() - start as usize) / 3;
        levels += mesh.levels.starts.len();
        let mut original = Arc::unwrap_or_clone(mesh);
        let tail = baked::Tail {
            starts: std::mem::take(&mut original.levels.starts),
            high_quality: original.levels.high_quality,
            indices: original.indices.split_off(count),
        };

        bank.0.insert(key, tail);
        if !bank.apply(&mut Arc::new(original))? {
            return Err("baked mesh did not match source".into());
        }
        Ok(())
    })?;
    let size = write_bank(output, &bank)?;
    for (reason, (uploads, triangles)) in census {
        println!("{reason}: {uploads} uploads, {triangles} full-detail triangles");
    }
    println!(
        "{} frames, {seen} mesh uploads, {existing} already multilevel, {eligible} eligible, {} unique meshes baked, {levels} extra levels, {full} full triangles, {last} coarsest triangles, {} bytes",
        frames,
        bank.0.len(),
        size
    );
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<_> = env::args_os().collect();
    match args.as_slice() {
        [_, tape, output] => bake(Path::new(tape), Path::new(output)),
        [_, flag, tape, output] if flag == "--two-levels" => {
            bake_with(Path::new(tape), Path::new(output), |mesh| {
                simplify::generate_levels(mesh, true)
            })
        }
        [_, flag, tape, output] if flag == "--weld" => {
            weld::run(Path::new(tape), Path::new(output))
        }
        _ => Err(
            "usage: lod-bake [--weld|--two-levels] <tape-directory> <new-sidecar.msgpack>".into(),
        ),
    }
}
