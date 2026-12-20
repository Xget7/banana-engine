//! Local EditableImage content drawn through Decals and Textures: each
//! image has a stable hash, and its pixels are queued again only when its
//! content generation changes.

use super::*;
use rook_content::decode::image::{Encoding, Image, ImageFormat, mips};
use rook_dom::EditableImage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EditableImageState {
    pub hash: ImageHash,
    pub generation: u64,
    pub width: u32,
    pub height: u32,
}

fn editable_image_hash(id: InstanceId) -> ImageHash {
    ImageHash(rook_content::editable_image_hash(id.to_ref().0))
}

fn live_editable_image(dom: &Dom, id: InstanceId) -> Option<&EditableImage> {
    if dom.get(id).is_some() && !dom.is_destroyed(id) && dom.is_a(id, "EditableImage") {
        dom.editable_image(id)
    } else {
        None
    }
}

pub(crate) fn is_live_editable_image(dom: &Dom, id: InstanceId) -> bool {
    live_editable_image(dom, id).is_some()
}

fn editable_image_pixels(image: &EditableImage) -> Arc<Image> {
    let (width, height) = (image.width(), image.height());
    let pixels = image.pixels().to_vec();
    let translucent = pixels.as_chunks::<4>().0.iter().any(|pixel| pixel[3] < 255);
    let mips = mips(pixels, width, height);
    Arc::new(Image {
        width,
        height,
        format: ImageFormat::Png,
        encoding: Encoding::Rgba8,
        mips,
        translucent,
        gui_size: (width, height),
    })
}

impl SceneCache {
    pub(crate) fn ensure_editable_image(
        &mut self,
        dom: &Dom,
        image_id: InstanceId,
    ) -> Option<(ImageHash, bool)> {
        let image = live_editable_image(dom, image_id)?;
        let generation = image.generation();
        let (width, height) = (image.width(), image.height());
        let (state, resized) = match self.editable_images.get(&image_id).copied() {
            Some(mut state) if state.generation != generation => {
                let resized = (state.width, state.height) != (width, height);
                self.images.upsert(state.hash, editable_image_pixels(image));
                state.generation = generation;
                state.width = width;
                state.height = height;
                self.editable_images.insert(image_id, state);
                (state, resized)
            }
            Some(state) => (state, false),
            None => {
                let hash = editable_image_hash(image_id);
                self.images.upsert(hash, editable_image_pixels(image));
                let state = EditableImageState {
                    hash,
                    generation,
                    width,
                    height,
                };
                self.editable_images.insert(image_id, state);
                (state, false)
            }
        };
        Some((state.hash, resized))
    }

    pub(super) fn editable_image_layer(
        &mut self,
        dom: &Dom,
        part: InstanceId,
        image_id: InstanceId,
    ) -> Option<ImageHash> {
        let (hash, _) = self.ensure_editable_image(dom, image_id)?;
        self.note_editable_link(part, image_id);
        Some(hash)
    }

    fn note_editable_link(&mut self, part: InstanceId, image_id: InstanceId) {
        let links = self.part_editable_images.entry(part).or_default();
        if !links.contains(&image_id) {
            links.push(image_id);
            self.editable_users
                .entry(image_id)
                .or_default()
                .insert(part);
        }
    }

    pub(crate) fn clear_editable_links(&mut self, part: InstanceId) {
        if let Some(links) = self.part_editable_images.remove(&part) {
            for image_id in links {
                let empty = if let Some(users) = self.editable_users.get_mut(&image_id) {
                    users.remove(&part);
                    users.is_empty()
                } else {
                    false
                };
                if empty {
                    self.editable_users.remove(&image_id);
                }
            }
        }
    }

    /// Apply pixel edits and removals of EditableImages this frame.
    pub(crate) fn apply_editable_image_changes(
        &mut self,
        dom: &Dom,
        changed_images: &FxHashSet<InstanceId>,
        changed: &mut Vec<usize>,
    ) {
        for &id in changed_images {
            match live_editable_image(dom, id) {
                Some(image) => {
                    let Some(state) = self.editable_images.get(&id).copied() else {
                        continue;
                    };
                    let generation = image.generation();
                    if state.generation == generation {
                        continue;
                    }
                    if !self
                        .editable_users
                        .get(&id)
                        .is_some_and(|users| !users.is_empty())
                    {
                        continue;
                    }
                    self.images.upsert(state.hash, editable_image_pixels(image));
                    self.editable_images.insert(
                        id,
                        EditableImageState {
                            generation,
                            width: image.width(),
                            height: image.height(),
                            ..state
                        },
                    );
                }
                None => {
                    self.editable_images.remove(&id);
                    let users: Vec<InstanceId> = self
                        .editable_users
                        .remove(&id)
                        .map(|users| users.into_iter().collect())
                        .unwrap_or_default();
                    for part in users {
                        self.clear_editable_links(part);
                        if self.index.contains_key(&part) {
                            self.place(dom, part, true, changed);
                        }
                    }
                }
            }
        }
    }
}
