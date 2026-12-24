//! Only the samples the loader would keep, plus their layout. The caller
//! already holds the compressed file, so long tracks need no return copy.
use super::*;

impl Audio {
    pub fn prepared(&self) -> Option<Vec<u8>> {
        let samples = match &self.data {
            Data::Pcm(all) => all.as_slice(),
            Data::Encoded(track) => &track.head,
        };
        let mut bytes = Vec::with_capacity(11 + samples.len() * 2);
        bytes.extend_from_slice(&self.sample_rate.to_le_bytes());
        bytes.extend_from_slice(&self.channels.to_le_bytes());
        bytes.extend_from_slice(&u32::try_from(self.frames).ok()?.to_le_bytes());
        bytes.push(u8::from(self.is_encoded()));
        for sample in samples {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        Some(bytes)
    }

    pub fn from_prepared(file: &Arc<[u8]>, packet: &[u8]) -> Option<Self> {
        let format = AudioFormat::sniff(file)?;
        let (info, pcm) = packet.split_at_checked(11)?;
        let sample_rate = u32::from_le_bytes(info[..4].try_into().ok()?);
        let channels = u16::from_le_bytes(info[4..6].try_into().ok()?);
        let frames = u32::from_le_bytes(info[6..10].try_into().ok()?) as usize;
        if sample_rate == 0 || !(1..=2).contains(&channels) || frames == 0 {
            return None;
        }
        let kept = match info[10] {
            0 => frames,
            1 => frames.min(CHUNK),
            _ => return None,
        };
        if kept.checked_mul(2 * usize::from(channels))? != pcm.len() {
            return None;
        }
        let samples: Vec<_> = pcm
            .as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(i16::from_le_bytes)
            .collect();
        let compressed = (format != AudioFormat::Wav && info[10] == 0).then(|| file.clone());
        let data = if info[10] == 0 {
            Data::Pcm(samples)
        } else {
            Data::Encoded(Encoded {
                file: file.clone(),
                head: samples.into(),
                decoded: Mutex::default(),
            })
        };
        Some(Self {
            format: Some(format),
            sample_rate,
            channels,
            frames,
            data,
            compressed,
        })
    }
}

#[test]
fn transfers_pcm_and_streaming_heads_without_redecoding() {
    let file: Arc<[u8]> = tests::wav(44100, 2, CHUNK as u32 + 25).into();
    for limit in [0, usize::MAX] {
        let original = Audio::decode_keeping(&file, limit).unwrap();
        let mut packet = original.prepared().unwrap();
        let restored = Audio::from_prepared(&file, &packet).unwrap();
        assert_eq!(original, restored);
        assert_eq!(original.prepared().unwrap(), restored.prepared().unwrap());
        packet.pop();
        assert!(Audio::from_prepared(&file, &packet).is_none());
    }
}
