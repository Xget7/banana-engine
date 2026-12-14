//! A frame's changes for the renderer: what whoever keeps a [`Scene`] up
//! to date hands over, and the order the renderer takes it in. The
//! hand-over is pipelined rendering's extract, the one moment both the
//! main thread and the renderer hold the frame, so it only names what
//! changed (docs/design/architecture/threads-and-frames.md#frame-order).

use std::sync::Arc;

use rook_content::decode::image::Image;
use rook_types::{GuiQuad, WorldCanvases, WorldPlace};

use crate::{EffectSlots, ImageHash, MeshHash, Renderer, Scene, TerrainVoxels};

/// What a frame changed in a [`Scene`].
#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum SceneChange {
    None,
    /// These entries (indices into `scene.parts`, which may have grown),
    /// and maybe what the whole scene shares.
    Parts {
        changed: Vec<usize>,
        /// Entries that only moved: same look, new place.
        moved: Vec<usize>,
        /// The lighting or the terrain's look changed.
        lighting: bool,
        /// A Highlight's look changed ([`Scene::highlights`]).
        highlights: bool,
        /// The post effects changed ([`Scene::post`]).
        post: bool,
    },
    Full,
}

/// The GUI a frame hands the renderer (see [`ToRender`]).
#[derive(Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GuiChanges {
    /// The screen's pieces, when they were laid out or drawn again.
    pub screen: Option<Arc<[Arc<[GuiQuad]>]>>,
    /// The world canvases that changed, or all of them.
    pub world: Option<WorldCanvases>,
    /// Where world canvases are now, by index: all of them, or those
    /// that moved.
    pub places: Vec<(usize, Option<WorldPlace>)>,
}

impl GuiChanges {
    pub fn laid_out(&self) -> bool {
        self.screen.is_some() || self.world.is_some()
    }

    pub fn apply(self, renderer: &mut Renderer) {
        if self.laid_out() {
            renderer.set_gui(self.screen.as_ref(), self.world.as_ref());
        }
        renderer.place_world_gui(self.places);
    }
}

/// A frame's changes for the renderer, handed over by [`ToRender::apply`]
/// with the scene they were found in.
#[must_use = "the renderer draws the last frame's scene until it's applied"]
#[derive(Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ToRender {
    pub gui: GuiChanges,
    pub change: SceneChange,
    /// The local lights that changed (indices into `Scene::lights`).
    pub lights: Vec<usize>,
    /// The ViewportFrames whose looks changed (`Scene::viewports`' keys).
    pub viewports: Vec<u64>,
    /// What changed of the terrain's voxels, for the light voxels.
    pub terrain: Option<TerrainVoxels>,
    pub effects: EffectSlots,
    /// Meshes no entry draws any more, to free once the frame's entries
    /// are placed.
    pub dropped: Vec<MeshHash>,
    /// Images loaded since the last hand-over: the renderer takes their
    /// pixels, and the scene keeps none.
    pub images: Vec<(ImageHash, Arc<Image>)>,
    /// Larger versions of images the renderer has (textures streaming
    /// in), to replace them.
    pub upgraded: Vec<(ImageHash, Arc<Image>)>,
}

impl Default for SceneChange {
    fn default() -> Self {
        Self::None
    }
}

impl ToRender {
    pub fn changed(&self) -> bool {
        self.gui.laid_out()
            || !matches!(self.change, SceneChange::None)
            || !self.lights.is_empty()
            || !self.viewports.is_empty()
            || self.terrain.is_some()
            || !self.effects.is_empty()
            || !self.upgraded.is_empty()
    }

    /// Give `renderer` the changes, reading them from `scene`, which
    /// mustn't have changed since they were found.
    pub fn apply(self, scene: &Scene, renderer: &mut Renderer) {
        profiling::scope!("ToRender::apply");
        // First: what follows may draw them.
        renderer.take_images(self.images);
        renderer.replace_images(self.upgraded);
        self.gui.apply(renderer);
        match &self.change {
            SceneChange::None => {}
            SceneChange::Parts {
                changed,
                moved,
                lighting,
                highlights,
                post,
            } => {
                if *lighting {
                    renderer.update_lighting(scene);
                }
                if *highlights {
                    renderer.update_highlights(scene);
                }
                if *post {
                    renderer.update_post(scene);
                }
                if !changed.is_empty() {
                    renderer.update_parts(scene, changed);
                }
                renderer.move_parts(scene, moved);
            }
            SceneChange::Full => renderer.set_scene(scene),
        }
        // A new scene takes every light and effect anyway.
        if !matches!(self.change, SceneChange::Full) {
            if !self.lights.is_empty() {
                renderer.update_lights(scene, &self.lights);
            }
            if !self.effects.is_empty() {
                renderer.update_effects(scene, &self.effects);
            }
            // After the parts: a frame gone keeps its world while any
            // entry is drawn in it.
            if !self.viewports.is_empty() {
                renderer.update_viewports(scene, &self.viewports);
            }
        }
        // A new scene keeps the terrain's voxels the renderer has.
        if let Some(voxels) = self.terrain {
            renderer.update_terrain_voxels(voxels);
        }
        for mesh in self.dropped {
            renderer.drop_mesh(mesh);
        }
    }
}
