// Private paired builds only. A versioned envelope cannot be mistaken
// for a legacy packet. Sequence numbers cover every delta, even empty ones.
use crate::wire::Packet;
use rook_render::{Scene, remote::Delta};

const VERSION: u8 = 1;

#[derive(Default)]
pub struct Sender {
    next: u32,
    previous: (usize, usize),
}

impl Sender {
    pub fn encode(&mut self, mut packet: Packet) -> Vec<u8> {
        let delta = packet.frame.thin(&mut self.previous);
        let bytes =
            rmp_serde::to_vec(&(VERSION, self.next, packet, delta)).expect("frame encoding");
        self.next = self.next.checked_add(1).expect("restart transport");
        bytes
    }
}

#[derive(Default)]
pub struct Receiver {
    next: u32,
    legacy: bool,
}

impl Receiver {
    pub fn decode(&mut self, bytes: &[u8], scene: &Scene) -> Result<Packet, String> {
        // The old Packet is a MessagePack fixarray of three fields.
        // Accept old workers, but never switch formats within a session.
        if bytes.first() == Some(&0x93) {
            if self.next != 0 {
                return Err("unexpected legacy frame".into());
            }
            let packet = rmp_serde::from_slice(bytes).map_err(|e| e.to_string())?;
            self.legacy = true;
            return Ok(packet);
        }
        if self.legacy {
            return Err("unexpected compact frame".into());
        }
        let (version, seq, mut packet, delta): (u8, u32, Packet, Delta) =
            rmp_serde::from_slice(bytes).map_err(|e| e.to_string())?;
        if version != VERSION || seq != self.next {
            return Err("wrong packet version or sequence".to_owned());
        }
        packet.frame.restore(delta, scene)?;
        self.next = self.next.checked_add(1).ok_or("restart transport")?;
        Ok(packet)
    }
}
