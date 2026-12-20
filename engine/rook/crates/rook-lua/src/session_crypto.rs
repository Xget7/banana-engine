//! Per-session string encryption for NetworkServer's encrypted-assets
//! helper (creator-docs NetworkServer:EncryptStringForPlayerId).
//!
//! Offline approximation: the in-process session shares a 32-byte key
//! between the server and one client's DataModel context. Strings are
//! XORed with a BLAKE3 XOF keystream under a fresh 12-byte nonce and
//! authenticated with a keyed BLAKE3 tag; the payload is standard base64.
//! A real transport replaces this with the protocol's AEAD and handshake.

use base64::Engine;

/// A fresh per-connection key derived from a server session counter.
pub fn new_session_key(seed: u64) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new_derive_key("rook local session key v1");
    hasher.update(&seed.to_le_bytes());
    *hasher.finalize().as_bytes()
}

fn nonce_for(key: &[u8; 32], counter: u64) -> [u8; 12] {
    let mut hasher = blake3::Hasher::new_derive_key("rook local session nonce v1");
    hasher.update(key);
    hasher.update(&counter.to_le_bytes());
    let hash = hasher.finalize();
    let mut nonce = [0u8; 12];
    nonce.copy_from_slice(&hash.as_bytes()[..12]);
    nonce
}

fn keystream(key: &[u8; 32], nonce: &[u8; 12], len: usize) -> Vec<u8> {
    let mut hasher = blake3::Hasher::new_keyed(key);
    hasher.update(b"rook-session-stream-v1");
    hasher.update(nonce);
    let mut xof = hasher.finalize_xof();
    let mut out = vec![0u8; len];
    xof.fill(&mut out);
    out
}

fn tag(key: &[u8; 32], nonce: &[u8; 12], ciphertext: &[u8]) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new_keyed(key);
    hasher.update(b"rook-session-tag-v1");
    hasher.update(nonce);
    hasher.update(ciphertext);
    *hasher.finalize().as_bytes()
}

pub fn encrypt_session_string(key: &[u8; 32], counter: u64, plaintext: &str) -> String {
    let nonce = nonce_for(key, counter);
    let bytes = plaintext.as_bytes();
    let stream = keystream(key, &nonce, bytes.len());
    let cipher: Vec<u8> = bytes
        .iter()
        .zip(stream.iter())
        .map(|(plain, pad)| plain ^ pad)
        .collect();
    let tag = tag(key, &nonce, &cipher);
    let mut payload = Vec::with_capacity(12 + cipher.len() + 32);
    payload.extend_from_slice(&nonce);
    payload.extend_from_slice(&cipher);
    payload.extend_from_slice(&tag);
    base64::engine::general_purpose::STANDARD.encode(payload)
}

pub fn decrypt_session_string(key: &[u8; 32], ciphertext: &str) -> Option<String> {
    let payload = base64::engine::general_purpose::STANDARD
        .decode(ciphertext)
        .ok()?;
    if payload.len() < 12 + 32 {
        return None;
    }
    let (nonce_bytes, rest) = payload.split_at(12);
    let (cipher, received_tag) = rest.split_at(rest.len() - 32);
    let mut nonce = [0u8; 12];
    nonce.copy_from_slice(nonce_bytes);
    let expected = tag(key, &nonce, cipher);
    let mut diff = 0u8;
    for (a, b) in received_tag.iter().zip(expected.iter()) {
        diff |= a ^ b;
    }
    if diff != 0 {
        return None;
    }
    let stream = keystream(key, &nonce, cipher.len());
    let plain: Vec<u8> = cipher
        .iter()
        .zip(stream.iter())
        .map(|(byte, pad)| byte ^ pad)
        .collect();
    String::from_utf8(plain).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_key_or_tamper_failure() {
        let a = new_session_key(1);
        let b = new_session_key(2);
        assert_ne!(a, b);
        let one = encrypt_session_string(&a, 1, "asset-key");
        let two = encrypt_session_string(&a, 2, "asset-key");
        assert_ne!(one, two);
        assert_ne!(one, "asset-key");
        assert_eq!(
            decrypt_session_string(&a, &one).as_deref(),
            Some("asset-key")
        );
        assert_eq!(
            decrypt_session_string(&a, &two).as_deref(),
            Some("asset-key")
        );
        assert_eq!(decrypt_session_string(&b, &one), None);
        let empty = encrypt_session_string(&a, 3, "");
        assert_ne!(empty, "");
        assert_eq!(decrypt_session_string(&a, &empty).as_deref(), Some(""));
        let mut bad = one.into_bytes();
        let last = bad.len() - 2;
        bad[last] = if bad[last] == b'A' { b'B' } else { b'A' };
        let bad = String::from_utf8(bad).unwrap();
        assert_eq!(decrypt_session_string(&a, &bad), None);
        assert_eq!(decrypt_session_string(&a, "not base64!"), None);
    }
}
