//! Probe-only stand-in: right sizes, zeroed pixels. Replace before drawing anything.

pub struct RgbaSurface<'a> {
    pub data: &'a [u8],
    pub width: u32,
    pub height: u32,
    pub stride: u32,
}

pub struct RgSurface<'a> {
    pub data: &'a [u8],
    pub width: u32,
    pub height: u32,
    pub stride: u32,
}

fn blocks(width: u32, height: u32, bytes_per_block: usize) -> Vec<u8> {
    vec![0; (width as usize).div_ceil(4) * (height as usize).div_ceil(4) * bytes_per_block]
}

pub mod bc1 {
    pub fn compress_blocks(s: &super::RgbaSurface) -> Vec<u8> {
        super::blocks(s.width, s.height, 8)
    }
}

pub mod bc3 {
    pub fn compress_blocks(s: &super::RgbaSurface) -> Vec<u8> {
        super::blocks(s.width, s.height, 16)
    }
}

pub mod bc5 {
    pub fn compress_blocks(s: &super::RgSurface) -> Vec<u8> {
        super::blocks(s.width, s.height, 16)
    }
}

pub mod bc7 {
    pub struct EncodeSettings;

    pub fn opaque_ultra_fast_settings() -> EncodeSettings {
        EncodeSettings
    }

    pub fn compress_blocks(_: &EncodeSettings, s: &super::RgbaSurface) -> Vec<u8> {
        super::blocks(s.width, s.height, 16)
    }
}
