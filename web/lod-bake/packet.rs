//! Verify each recording packet before decoding the simulation's MessagePack.
use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};
use std::{fs, io::Read, path::Path};

pub fn read(
    path: &Path,
    (hash, size, compressed): &(String, usize, usize),
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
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
    Ok(data)
}
