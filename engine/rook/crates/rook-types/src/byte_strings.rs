//! Byte buffers as serde byte strings: pixels are most of what a frame
//! for a far renderer carries (`rook_render::remote`). serde's own
//! `Vec<u8>` is a sequence of numbers, which a format writes and reads
//! one at a time, and some write in two bytes each. Name a module here
//! in a field's `#[serde(with = "...")]`.

use std::fmt;

use serde::de::{SeqAccess, Visitor};
use serde::ser::SerializeSeq;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

struct Bytes<'a>(&'a [u8]);

impl Serialize for Bytes<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bytes(self.0)
    }
}

struct Buffer(Vec<u8>);

impl<'de> Deserialize<'de> for Buffer {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Read;

        impl<'de> Visitor<'de> for Read {
            type Value = Vec<u8>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a byte string")
            }

            fn visit_bytes<E>(self, bytes: &[u8]) -> Result<Vec<u8>, E> {
                Ok(bytes.to_vec())
            }

            fn visit_byte_buf<E>(self, bytes: Vec<u8>) -> Result<Vec<u8>, E> {
                Ok(bytes)
            }

            /// A format with no byte strings (JSON) gives the numbers.
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Vec<u8>, A::Error> {
                let mut bytes = Vec::new();
                while let Some(byte) = seq.next_element()? {
                    bytes.push(byte);
                }
                Ok(bytes)
            }
        }

        deserializer.deserialize_byte_buf(Read).map(Buffer)
    }
}

/// For a `Vec<u8>`.
pub mod buffer {
    use super::{Buffer, Bytes, Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
        Bytes(bytes).serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
        Buffer::deserialize(deserializer).map(|buffer| buffer.0)
    }
}

/// For a `Vec<Vec<u8>>`: a sequence of byte strings.
pub mod buffers {
    use super::{Buffer, Bytes, Deserialize, Deserializer, SerializeSeq, Serializer};

    pub fn serialize<S: Serializer>(
        buffers: &[Vec<u8>],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        let mut seq = serializer.serialize_seq(Some(buffers.len()))?;
        for bytes in buffers {
            seq.serialize_element(&Bytes(bytes))?;
        }
        seq.end()
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Vec<Vec<u8>>, D::Error> {
        let buffers = Vec::<Buffer>::deserialize(deserializer)?;
        Ok(buffers.into_iter().map(|buffer| buffer.0).collect())
    }
}

#[cfg(test)]
mod tests {
    use serde::{Deserialize, Serialize};

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Pixels {
        #[serde(with = "super::buffer")]
        one: Vec<u8>,
        #[serde(with = "super::buffers")]
        levels: Vec<Vec<u8>>,
    }

    fn pixels() -> Pixels {
        Pixels {
            one: (0..=255).collect(),
            levels: vec![vec![200; 64], vec![201; 16], Vec::new()],
        }
    }

    #[test]
    fn buffers_come_back_from_a_format_with_byte_strings() {
        let bytes = rmp_serde::to_vec(&pixels()).unwrap();
        assert_eq!(rmp_serde::from_slice::<Pixels>(&bytes).unwrap(), pixels());
    }

    /// As numbers, MessagePack writes each byte above 127 in two.
    #[test]
    fn a_byte_string_costs_its_length_and_a_header() {
        let bytes = rmp_serde::to_vec(&pixels()).unwrap();
        let payload = 256 + 64 + 16;
        assert!(
            bytes.len() < payload + 16,
            "{} bytes for {payload} of pixels",
            bytes.len()
        );
    }

    #[test]
    fn buffers_come_back_from_a_format_without_byte_strings() {
        let text = serde_json::to_string(&pixels()).unwrap();
        assert_eq!(serde_json::from_str::<Pixels>(&text).unwrap(), pixels());
    }
}
