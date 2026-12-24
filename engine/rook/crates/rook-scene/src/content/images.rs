//! The images the scene loaded. Their pixels go to the renderer at the
//! next hand-over ([`LoadedImages::take_fresh`]), which drops them once they're
//! uploaded; the scene keeps only what it reads itself: an image's size
//! (GUI layout, the cursor), its average color and its light as a skybox face. A
//! place's images once stayed in memory as a second copy for good, which
//! was gigabytes in a place with thousands of textures.

use std::sync::Arc;

use rook_content::decode::image::{Encoding, Image};
use rook_render::ImageHash;
use rustc_hash::FxHashMap;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ImageInfo {
    pub width: u32,
    pub height: u32,
    /// The 1 × 1 level's color, 0 to 1.
    pub average: [f32; 3],
    /// What the image, as a skybox face, lights a surface facing the face,
    /// its right, left, top and bottom with: its texels squared, weighted
    /// by the cosine and the solid angle they cover, over pi.
    pub lobes: [[f32; 3]; 5],
}

impl ImageInfo {
    /// The size GUI measures the image in (whatever size its pixels came
    /// in) and its color.
    fn of(image: &Image) -> Self {
        let [r, g, b, _] = image.average();
        Self {
            width: image.gui_size.0,
            height: image.gui_size.1,
            lobes: lobes(image),
            average: [r, g, b].map(|c| f32::from(c) / 255.0),
        }
    }
}

const LOBE_SIDE: u32 = 32;

fn lobes(image: &Image) -> [[f32; 3]; 5] {
    let level = (0..image.mips.len()).find(|&l| (image.width >> l).max(1) <= LOBE_SIDE);
    let pixels = level
        .filter(|_| image.encoding == Encoding::Rgba8 && image.width == image.height)
        .map(|l| ((image.width >> l).max(1), &image.mips[l]));
    let average = image.average().map(|c| f32::from(c) / 255.0);
    let flat = [average[0], average[1], average[2]].map(|c| c * c);
    let (side, pixels) = match pixels {
        Some((side, pixels)) if side >= 8 => (side, Some(pixels)),
        _ => (LOBE_SIDE, None),
    };
    let area = (2.0 / side as f32).powi(2) / std::f32::consts::PI;
    let mut lobes = [[0.0; 3]; 5];
    for row in 0..side {
        for column in 0..side {
            let a = 2.0 * (column as f32 + 0.5) / side as f32 - 1.0;
            let b = 1.0 - 2.0 * (row as f32 + 0.5) / side as f32;
            let at = 4 * (row * side + column) as usize;
            let light = pixels.map_or(flat, |p| {
                [p[at], p[at + 1], p[at + 2]].map(|c| (f32::from(c) / 255.0).powi(2))
            });
            let weight = area / (1.0 + a * a + b * b).powi(2);
            for (lobe, towards) in lobes.iter_mut().zip([1.0, a, -a, b, -b]) {
                for (sum, c) in lobe.iter_mut().zip(light) {
                    *sum += c * weight * towards.max(0.0);
                }
            }
        }
    }
    lobes
}

#[derive(Debug, Default)]
pub(crate) struct LoadedImages {
    known: FxHashMap<ImageHash, ImageInfo>,
    /// Loaded since the last hand-over.
    fresh: Vec<(ImageHash, Arc<Image>)>,
    /// Larger versions of images the renderer already took, to replace
    /// them under the same hash.
    upgraded: Vec<(ImageHash, Arc<Image>)>,
}

impl LoadedImages {
    /// Keep `image`'s size and color, and its pixels for the renderer,
    /// unless an image of the same bytes came before.
    pub(crate) fn add(&mut self, hash: ImageHash, image: Arc<Image>) {
        if self.known.contains_key(&hash) {
            return;
        }
        self.known.insert(hash, ImageInfo::of(&image));
        self.fresh.push((hash, image));
    }

    /// A larger version of a loaded image (a texture streaming in): it
    /// takes the place of the one the renderer hasn't taken yet, or goes
    /// to the renderer to replace it. Its size for GUI and its color stay
    /// the image's.
    pub(crate) fn upgrade(&mut self, hash: ImageHash, image: Arc<Image>) {
        if let Some(slot) = self.fresh.iter_mut().find(|(h, _)| *h == hash) {
            slot.1 = image;
        } else if let Some(slot) = self.upgraded.iter_mut().find(|(h, _)| *h == hash) {
            slot.1 = image;
        } else {
            self.upgraded.push((hash, image));
        }
    }

    /// Put a local image's first pixels or its changed pixels into the next
    /// hand-over.
    pub(crate) fn upsert(&mut self, hash: ImageHash, image: Arc<Image>) {
        if self.known.contains_key(&hash) {
            self.upgrade(hash, image);
        } else {
            self.add(hash, image);
        }
    }

    /// The larger versions since the last call, for the renderer.
    pub(crate) fn take_upgraded(&mut self) -> Vec<(ImageHash, Arc<Image>)> {
        std::mem::take(&mut self.upgraded)
    }

    pub(crate) fn info(&self, hash: ImageHash) -> Option<ImageInfo> {
        self.known.get(&hash).copied()
    }

    pub(crate) fn len(&self) -> usize {
        self.known.len()
    }

    /// The pixels loaded since the last call, for the renderer to take.
    pub(crate) fn take_fresh(&mut self) -> Vec<(ImageHash, Arc<Image>)> {
        std::mem::take(&mut self.fresh)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The scene hands an image's pixels on once and keeps none of them.
    #[test]
    fn pixels_are_handed_on_once_and_not_kept() {
        let mut images = LoadedImages::default();
        let image = Arc::new(Image {
            width: 2,
            height: 1,
            format: rook_content::decode::image::ImageFormat::Png,
            encoding: rook_content::decode::image::Encoding::Rgba8,
            mips: vec![vec![255, 0, 0, 255, 255, 0, 0, 255], vec![255, 0, 0, 255]],
            translucent: false,
            gui_size: (2, 1),
            stored_values: false,
        });
        let hash = ImageHash([1; 32]);
        images.add(hash, image.clone());
        images.add(hash, image.clone());
        assert_eq!(images.take_fresh().len(), 1);
        assert!(images.take_fresh().is_empty());
        assert_eq!(Arc::strong_count(&image), 1);
        let info = images.info(hash).expect("kept");
        assert_eq!(
            (info.width, info.height, info.average),
            (2, 1, [1.0, 0.0, 0.0])
        );
    }

    fn flat(side: u32) -> Arc<Image> {
        let pixels = vec![[0, 0, 255, 255]; (side * side) as usize].concat();
        Arc::new(Image {
            width: side,
            height: side,
            format: rook_content::decode::image::ImageFormat::Ktx2,
            encoding: rook_content::decode::image::Encoding::Rgba8,
            mips: rook_content::decode::image::mips(pixels, side, side),
            translucent: false,
            gui_size: (64, 64),
            stored_values: false,
        })
    }

    /// Local EditableImage pixels take the fresh slot before the first
    /// hand-over and coalesce repeated changes to one replacement after it.
    #[test]
    fn upserted_local_images_coalesce_versions() {
        let mut images = LoadedImages::default();
        let hash = ImageHash([3; 32]);
        images.upsert(hash, flat(2));
        images.upsert(hash, flat(4));
        let fresh = images.take_fresh();
        assert_eq!((fresh.len(), fresh[0].1.width), (1, 4));
        images.upsert(hash, flat(8));
        images.upsert(hash, flat(16));
        let upgraded = images.take_upgraded();
        assert_eq!((upgraded.len(), upgraded[0].1.width), (1, 16));
        assert!(images.take_fresh().is_empty());
    }

    /// A texture streaming in: a larger version takes the place of one the
    /// renderer hasn't taken, and goes to the renderer to replace one it
    /// has, its size for GUI unchanged.
    #[test]
    fn larger_versions_replace_an_image() {
        let mut images = LoadedImages::default();
        let hash = ImageHash([2; 32]);
        images.add(hash, flat(2));
        images.upgrade(hash, flat(4));
        let fresh = images.take_fresh();
        assert_eq!(fresh.len(), 1);
        assert_eq!(fresh[0].1.width, 4);
        assert!(images.take_upgraded().is_empty());
        images.upgrade(hash, flat(8));
        let upgraded = images.take_upgraded();
        assert_eq!((upgraded.len(), upgraded[0].1.width), (1, 8));
        assert!(images.take_fresh().is_empty());
        assert_eq!(images.info(hash).map(|i| i.width), Some(64));
    }
}
