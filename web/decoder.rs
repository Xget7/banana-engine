//! The game retains original bytes until the worker replies. Only typed,
//! already decoded data crosses back. An absent or failed worker always
//! falls through to the original loader, including its detailed errors.
mod model;
use rook_content::decode::{audio::Audio, image::Image, mesh::Mesh};
use rook_content::{AsyncDecoder, Fetched, Want};
use std::{sync::Arc, task::Poll};

unsafe extern "C" {
    fn decoder_start(kind: u32, data: *const u8, len: usize) -> u32;
    fn decoder_take(id: u32, len: *mut usize) -> *mut u8;
    fn decoder_cancel(id: u32);
}

const MESH: u32 = 1;
const IMAGE: u32 = 2;
const TEXTURE: u32 = 3;
const AUDIO: u32 = 4;
const MODEL: u32 = 5;
const MATERIAL: u32 = 6;
const COLOR_MAP: u32 = 7;

pub(super) fn install() {
    rook_content::set_async_decoder(AsyncDecoder {
        start: |want, file| {
            let bytes = &file.bytes;
            let kind = match want {
                Want::Mesh => MESH,
                Want::Image if file.is_material_recipe() => MATERIAL,
                Want::Image => IMAGE,
                Want::Texture(_) => TEXTURE,
                Want::ColorMap => COLOR_MAP,
                Want::Audio => AUDIO,
                Want::Model => MODEL,
                _ => return Poll::Ready(None),
            };
            // SAFETY: the host copies input synchronously before returning.
            let id = unsafe { decoder_start(kind, bytes.as_ptr(), bytes.len()) };
            match id {
                0 => Poll::Ready(None),
                u32::MAX => Poll::Pending,
                _ => Poll::Ready(Some(id)),
            }
        },
        poll,
        // SAFETY: the host only forgets the opaque handle.
        cancel: |id| unsafe { decoder_cancel(id) },
    });
}

fn poll(id: u32, want: Want, file: &mut Fetched) -> Poll<bool> {
    let mut len = 0;
    // SAFETY: host.js returns a malloc allocation of exactly len bytes
    // or null for a pending job (len=0) or a failed job (len=1).
    unsafe {
        let ptr = decoder_take(id, &mut len);
        if ptr.is_null() {
            return if len == 0 {
                Poll::Pending
            } else {
                Poll::Ready(false)
            };
        }
        let bytes = std::slice::from_raw_parts(ptr, len);
        let ok = match want {
            Want::Mesh => {
                file.mesh = rmp_serde::from_slice(bytes).ok().map(Arc::new);
                file.mesh.is_some()
            }
            Want::Image | Want::Texture(_) | Want::ColorMap => {
                file.image = rmp_serde::from_slice(bytes).ok().map(Arc::new);
                file.image.is_some()
            }
            Want::Audio => {
                file.audio = Audio::from_prepared(&file.bytes, bytes).map(Arc::new);
                if file.audio.is_some() {
                    file.bytes = Arc::from([]);
                }
                file.audio.is_some()
            }
            Want::Model => {
                file.model = model::restore(&file.bytes, bytes).map(Arc::new);
                file.model.is_some()
            }
            _ => false,
        };
        super::free(ptr.cast());
        Poll::Ready(ok)
    }
}

pub(super) fn decode_asset(kind: u32) -> usize {
    super::with(|s| {
        let encoded = match kind {
            MESH => Mesh::decode(&s.input)
                .ok()
                .and_then(|v| rmp_serde::to_vec(&v).ok()),
            IMAGE => Image::decode_gui(&s.input)
                .ok()
                .and_then(|v| rmp_serde::to_vec(&v).ok()),
            TEXTURE => Image::decode_texture(&s.input)
                .ok()
                .and_then(|v| rmp_serde::to_vec(&v).ok()),
            COLOR_MAP => Image::decode_color_map(&s.input)
                .ok()
                .and_then(|v| rmp_serde::to_vec(&v).ok()),
            AUDIO => Audio::decode(&s.input)
                .ok()
                .and_then(|audio| audio.prepared()),
            MODEL => model::encode(&s.input),
            MATERIAL => rook_content::materials::build_recipe(&s.input)
                .ok()
                .and_then(|image| rmp_serde::to_vec(&image).ok()),
            _ => None,
        };
        s.packet = encoded.unwrap_or_default();
        s.packet.len()
    })
}
