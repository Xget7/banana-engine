// CPU-only codec benchmark. Decode the recording outside the measurements.
// Both arms begin with the same typed Packet, ready for serialization.
mod cases;
mod codec;
#[allow(dead_code)]
#[path = "../../wire.rs"]
mod wire;
use wasm_bindgen::prelude::*;
use wire::Packet;

#[wasm_bindgen]
#[derive(Default)]
pub struct Trial {
    receiver: codec::Receiver,
    sender: codec::Sender,
    scene: rook_render::Scene,
    source: Option<Packet>,
    encoded: Vec<u8>,
    output: Option<Packet>,
    expected: Vec<u8>,
}

#[wasm_bindgen]
impl Trial {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.source = Some(rmp_serde::from_slice(bytes).map_err(|e| e.to_string())?);
        Ok(())
    }

    pub fn encode(&mut self, sparse: bool) -> usize {
        let source = self.source.take().unwrap();
        self.encoded = if sparse {
            self.sender.encode(source)
        } else {
            rmp_serde::to_vec(&source).unwrap()
        };
        self.encoded.len()
    }

    pub fn decode(&mut self, sparse: bool) -> Result<(), String> {
        self.output = Some(if sparse {
            self.receiver.decode(&self.encoded, &self.scene)?
        } else {
            rmp_serde::from_slice(&self.encoded).map_err(|e| e.to_string())?
        });
        Ok(())
    }

    pub fn verify(&mut self, last: bool) -> Result<(), String> {
        let packet = self.output.take().unwrap();
        let bytes = rmp_serde::to_vec(&packet).unwrap();
        if !last {
            self.expected = bytes;
        } else {
            if bytes != self.expected {
                return Err(format!(
                    "different frame at byte {:?}, lengths {} and {}",
                    bytes.iter().zip(&self.expected).position(|(a, b)| a != b),
                    bytes.len(),
                    self.expected.len()
                ));
            }
            self.expected.clear();
            let _ = packet.frame.changes_in(&mut self.scene);
        }
        self.encoded.clear();
        Ok(())
    }

    pub fn reject_replay(&mut self) -> bool {
        self.receiver.decode(&self.encoded, &self.scene).is_err()
    }
}

#[wasm_bindgen]
impl Trial {
    // Test live Emscripten output with the same receiver used in the private draw.
    pub fn receive(&mut self, bytes: &[u8]) -> Result<Vec<u8>, String> {
        let packet = self.receiver.decode(bytes, &self.scene)?;
        let original = rmp_serde::to_vec(&packet).unwrap();
        let _ = packet.frame.changes_in(&mut self.scene);
        Ok(original)
    }

    pub fn lights(&self) -> usize {
        self.scene.lights.len()
    }
}
