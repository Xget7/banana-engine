//! A frame's changes as data, for a renderer that shares no memory with
//! whoever keeps the scene: in a browser tab one WebAssembly module runs
//! the place and another draws it. The keeper's side turns each frame's
//! [`ToRender`] into a [`RemoteFrame`] with the scene entries it names
//! ([`RemoteScene::frame`]); the renderer's side keeps a [`Scene`] of its
//! own that each frame brings up to date before the renderer takes it
//! ([`RemoteFrame::apply`]). The two scenes are equal after every frame,
//! so the renderer draws what it would have drawn beside the keeper.
//!
//! A frame carries only what the hand-over names: the entries that
//! changed or moved, a mesh the first time an entry draws it, and each
//! list or look the frame says changed, whole where the renderer reads it
//! whole. Which bytes carry it is the caller's choice (any serde format).

use std::sync::Arc;

use rustc_hash::{FxHashMap, FxHashSet};

use rook_content::decode::mesh::Mesh;

use crate::{
    Beam, EffectSlots, Emitter, FloorWire, Highlight, Lighting, LocalLight, MeshHash, PartInstance,
    PostEffects, Renderer, Scene, SceneChange, TerrainLook, ToRender, Trail, Viewport,
};

/// The keeper's side: what the far scene already has.
#[derive(Debug, Default)]
pub struct RemoteScene {
    /// The meshes sent and not gone since, so each crosses once.
    meshes: FxHashSet<MeshHash>,
}

/// One frame for a far renderer.
#[must_use = "the far renderer draws the last frame's scene until it's applied"]
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct RemoteFrame {
    scene: ScenePatch,
    changes: ToRender,
}

/// The parts of a [`Scene`] a frame's changes name.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
struct ScenePatch {
    /// How many entries `Scene::parts` has now.
    parts: usize,
    /// The entries that changed or moved, by index.
    entries: Vec<(usize, PartInstance)>,
    /// Meshes the far scene doesn't have yet.
    meshes: Vec<(MeshHash, Arc<Mesh>)>,
    /// Meshes the scene no longer holds.
    meshes_gone: Vec<MeshHash>,
    lighting: Option<(Lighting, TerrainLook)>,
    highlights: Option<FxHashMap<u64, Highlight>>,
    post: Option<PostEffects>,
    /// Whole when any light changed: the renderer reads the whole list.
    lights: Option<Vec<LocalLight>>,
    emitters: Slots<Emitter>,
    beams: Slots<Beam>,
    trails: Slots<Trail>,
    floor_wires: Slots<FloorWire>,
    viewports: Option<FxHashMap<u64, Viewport>>,
}

/// The slots of an effect list that changed, and the list's length now.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct Slots<T> {
    len: usize,
    set: Vec<(usize, Option<T>)>,
}

impl<T> Default for Slots<T> {
    fn default() -> Self {
        Self {
            len: 0,
            set: Vec::new(),
        }
    }
}

impl<T: Clone> Slots<T> {
    fn of(list: &[Option<T>], changed: &[usize]) -> Self {
        Self {
            len: list.len(),
            set: changed.iter().map(|&i| (i, list[i].clone())).collect(),
        }
    }

    fn patch(self, list: &mut Vec<Option<T>>) {
        list.resize(self.len, None);
        for (i, slot) in self.set {
            list[i] = slot;
        }
    }
}

impl RemoteScene {
    /// `changes` (a frame's, found in `scene`) with what they name, for
    /// the far side.
    pub fn frame(&mut self, scene: &Scene, changes: ToRender) -> RemoteFrame {
        let every = |n: usize| (0..n).collect::<Vec<_>>();
        let entries = |indices: &[usize]| -> Vec<(usize, PartInstance)> {
            indices.iter().map(|&i| (i, scene.parts[i])).collect()
        };
        let mut patch = ScenePatch {
            parts: scene.parts.len(),
            ..ScenePatch::default()
        };
        // A new scene is every entry, list and look.
        let full = matches!(changes.change, SceneChange::Full);
        let (lighting, highlights, post) = match &changes.change {
            SceneChange::None => (false, false, false),
            SceneChange::Parts {
                changed,
                moved,
                lighting,
                highlights,
                post,
            } => {
                patch.entries = entries(changed);
                patch.entries.extend(entries(moved));
                (*lighting, *highlights, *post)
            }
            SceneChange::Full => {
                patch.entries = scene.parts.iter().copied().enumerate().collect();
                (true, true, true)
            }
        };
        patch.lighting = lighting.then_some((scene.lighting, scene.terrain));
        patch.highlights = highlights.then(|| scene.highlights.clone());
        patch.post = post.then_some(scene.post);
        patch.lights = (full || !changes.lights.is_empty()).then(|| scene.lights.clone());
        patch.viewports =
            (full || !changes.viewports.is_empty()).then(|| scene.viewports.clone());
        let all = EffectSlots {
            emitters: every(scene.emitters.len()),
            beams: every(scene.beams.len()),
            trails: every(scene.trails.len()),
            floor_wires: every(scene.floor_wires.len()),
        };
        let effects = if full { &all } else { &changes.effects };
        patch.emitters = Slots::of(&scene.emitters, &effects.emitters);
        patch.beams = Slots::of(&scene.beams, &effects.beams);
        patch.trails = Slots::of(&scene.trails, &effects.trails);
        patch.floor_wires = Slots::of(&scene.floor_wires, &effects.floor_wires);
        for (hash, mesh) in &scene.meshes {
            if self.meshes.insert(*hash) {
                patch.meshes.push((*hash, mesh.clone()));
            }
        }
        self.meshes.retain(|hash| {
            let held = scene.meshes.contains_key(hash);
            if !held {
                patch.meshes_gone.push(*hash);
            }
            held
        });
        RemoteFrame {
            scene: patch,
            changes,
        }
    }
}

impl RemoteFrame {
    /// Newly transmitted meshes only. A transport may append derived
    /// render levels via Arc::make_mut without changing the source scene.
    pub fn new_meshes_mut(&mut self) -> impl Iterator<Item = &mut Arc<Mesh>> {
        self.scene.meshes.iter_mut().map(|(_, mesh)| mesh)
    }

    /// Bring `scene`, the far side's own, up to the frame, and give
    /// `renderer` the frame's changes from it.
    pub fn apply(self, scene: &mut Scene, renderer: &mut Renderer) {
        self.changes_in(scene).apply(scene, renderer);
    }

    /// Bring `scene` up to the frame; the changes left for a renderer.
    pub fn changes_in(self, scene: &mut Scene) -> ToRender {
        self.scene.patch(scene);
        self.changes
    }
}

impl ScenePatch {
    fn patch(self, scene: &mut Scene) {
        // Entries only come and go by turning visible and hidden, so the
        // list grows and a filler is never drawn: each new index is among
        // the entries given.
        let filler = PartInstance::plain(
            crate::DrawShape::Part(rook_types::PartShape::Block),
            glam::Vec3::ZERO,
            glam::Mat3::IDENTITY,
            glam::Vec3::ZERO,
        );
        scene.parts.resize(self.parts, filler);
        for (i, entry) in self.entries {
            scene.parts[i] = entry;
        }
        scene.meshes.extend(self.meshes);
        for hash in self.meshes_gone {
            scene.meshes.remove(&hash);
        }
        if let Some((lighting, terrain)) = self.lighting {
            scene.lighting = lighting;
            scene.terrain = terrain;
        }
        if let Some(highlights) = self.highlights {
            scene.highlights = highlights;
        }
        if let Some(post) = self.post {
            scene.post = post;
        }
        if let Some(lights) = self.lights {
            scene.lights = lights;
        }
        self.emitters.patch(&mut scene.emitters);
        self.beams.patch(&mut scene.beams);
        self.trails.patch(&mut scene.trails);
        self.floor_wires.patch(&mut scene.floor_wires);
        if let Some(viewports) = self.viewports {
            scene.viewports = viewports;
        }
    }
}
