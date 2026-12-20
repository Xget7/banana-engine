//! The images GUI draws (ImageLabels', ImageButtons' and scroll bars'),
//! by content URL. The drawing side loads them ([`Gui::take_image_requests`],
//! [`Gui::image_arrived`]); until one arrives, what shows it draws nothing.
//!
//! [`Gui::take_image_requests`]: crate::Gui::take_image_requests
//! [`Gui::image_arrived`]: crate::Gui::image_arrived

use rook_dom::{Dom, EditableImage, InstanceId};
use rook_types::Value;
use rustc_hash::{FxHashMap, FxHashSet};

/// A loaded image: its file, by the BLAKE3 hash of its bytes, and its size
/// in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuiImage {
    pub hash: [u8; 32],
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ImageSource {
    Url(String),
    Editable(InstanceId),
}

pub(crate) fn property_source(dom: &Dom, owner: InstanceId, name: &str) -> Option<ImageSource> {
    dom.read_by_name(owner, name, |value| match value {
        Value::Content(content) => {
            if let Some(reference) = content.as_object() {
                return rook_dom::content_object_id(&reference).map(ImageSource::Editable);
            }
            content
                .as_uri()
                .filter(|url| !url.is_empty())
                .map(|url| ImageSource::Url(url.to_owned()))
        }
        other => other
            .content_url()
            .filter(|url| !url.is_empty())
            .map(|url| ImageSource::Url(url.to_owned())),
    })
}

pub(crate) fn live_editable_image(dom: &Dom, id: InstanceId) -> Option<&EditableImage> {
    if dom.get(id).is_some() && !dom.is_destroyed(id) && dom.is_a(id, "EditableImage") {
        dom.editable_image(id)
    } else {
        None
    }
}

fn live_editable_source(dom: &Dom, owner: InstanceId, name: &str) -> Option<InstanceId> {
    match property_source(dom, owner, name)? {
        ImageSource::Editable(id) if live_editable_image(dom, id).is_some() => Some(id),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Loading,
    Loaded(GuiImage),
    Failed,
}

#[derive(Debug, Default)]
pub(crate) struct Images {
    states: FxHashMap<String, State>,
    /// Asked for and not yet taken by the loader.
    requests: Vec<String>,
    /// The objects that asked for each image still loading, whose trees
    /// draw again when it arrives.
    waiting: FxHashMap<String, FxHashSet<InstanceId>>,
    local_users: FxHashMap<InstanceId, FxHashSet<InstanceId>>,
    owner_local: FxHashMap<InstanceId, Vec<InstanceId>>,
    pending_local: FxHashSet<InstanceId>,
}

impl Images {
    /// The image at `url` if it has loaded, asking for it the first time
    /// on behalf of object `by`.
    pub(crate) fn get(&mut self, url: &str, by: Option<InstanceId>) -> Option<GuiImage> {
        if url.is_empty() {
            return None;
        }
        match self.states.get(url) {
            Some(State::Loaded(image)) => return Some(*image),
            Some(State::Failed) => return None,
            Some(State::Loading) => {}
            None => {
                self.states.insert(url.to_owned(), State::Loading);
                self.requests.push(url.to_owned());
            }
        }
        if let Some(by) = by {
            self.waiting.entry(url.to_owned()).or_default().insert(by);
        }
        None
    }

    pub(crate) fn get_source(
        &mut self,
        dom: &Dom,
        source: &ImageSource,
        by: Option<InstanceId>,
    ) -> Option<GuiImage> {
        match source {
            ImageSource::Url(url) => self.get(url, by),
            ImageSource::Editable(id) => {
                let image = live_editable_image(dom, *id)?;
                if by.is_some() {
                    self.pending_local.insert(*id);
                }
                Some(GuiImage {
                    hash: rook_content::editable_image_hash(id.to_ref().0),
                    width: image.width(),
                    height: image.height(),
                })
            }
        }
    }

    /// Whether `url` has loaded (`IsLoaded`), without asking for it.
    pub(crate) fn is_loaded(&self, url: &str) -> bool {
        matches!(self.states.get(url), Some(State::Loaded(_)))
    }

    pub(crate) fn take_requests(&mut self) -> Vec<String> {
        std::mem::take(&mut self.requests)
    }

    pub(crate) fn refresh_refs(&mut self, dom: &Dom, owner: InstanceId) {
        if dom.get(owner).is_none() || dom.is_destroyed(owner) {
            self.clear_owner_refs(owner);
            return;
        }
        let mut refs = Vec::new();
        for name in ["ImageContent", "HoverImageContent", "PressedImageContent"] {
            if let Some(id) = live_editable_source(dom, owner, name)
                && !refs.contains(&id)
            {
                refs.push(id);
            }
        }
        let same = match self.owner_local.get(&owner) {
            Some(old) => *old == refs,
            None => refs.is_empty(),
        };
        if same {
            return;
        }
        let old = self.owner_local.remove(&owner).unwrap_or_default();
        for id in old {
            if !refs.contains(&id) {
                let empty = if let Some(users) = self.local_users.get_mut(&id) {
                    users.remove(&owner);
                    users.is_empty()
                } else {
                    false
                };
                if empty {
                    self.local_users.remove(&id);
                }
            }
        }
        for &id in &refs {
            self.local_users.entry(id).or_default().insert(owner);
        }
        if !refs.is_empty() {
            self.owner_local.insert(owner, refs);
        }
    }

    fn clear_owner_refs(&mut self, owner: InstanceId) {
        if let Some(images) = self.owner_local.remove(&owner) {
            for image in images {
                let empty = if let Some(users) = self.local_users.get_mut(&image) {
                    users.remove(&owner);
                    users.is_empty()
                } else {
                    false
                };
                if empty {
                    self.local_users.remove(&image);
                }
            }
        }
    }

    pub(crate) fn uses_local(&self, id: InstanceId) -> bool {
        self.local_users
            .get(&id)
            .is_some_and(|users| !users.is_empty())
    }

    pub(crate) fn take_local_requests(&mut self) -> Vec<InstanceId> {
        self.pending_local.drain().collect()
    }

    pub(crate) fn local_users_of(&self, id: InstanceId) -> Vec<InstanceId> {
        self.local_users
            .get(&id)
            .map(|users| users.iter().copied().collect())
            .unwrap_or_default()
    }

    pub(crate) fn forget_image(&mut self, id: InstanceId) -> Vec<InstanceId> {
        let owners: Vec<InstanceId> = self
            .local_users
            .remove(&id)
            .map(|users| users.into_iter().collect())
            .unwrap_or_default();
        for &owner in &owners {
            let empty = if let Some(refs) = self.owner_local.get_mut(&owner) {
                refs.retain(|&image| image != id);
                refs.is_empty()
            } else {
                false
            };
            if empty {
                self.owner_local.remove(&owner);
            }
        }
        owners
    }

    /// `id` was collected: it waits for nothing.
    pub(crate) fn forget(&mut self, id: InstanceId) {
        for objects in self.waiting.values_mut() {
            objects.remove(&id);
        }
        self.clear_owner_refs(id);
    }

    /// A requested image arrived (`None`: it can't be had). The objects
    /// that were waiting for it.
    pub(crate) fn arrived(&mut self, url: &str, image: Option<GuiImage>) -> FxHashSet<InstanceId> {
        let state = image.map_or(State::Failed, State::Loaded);
        self.states.insert(url.to_owned(), state);
        self.waiting.remove(url).unwrap_or_default()
    }
}
