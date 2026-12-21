use std::sync::Arc;

use glam::Vec3;
use rook_content::Resolver;
use rook_engine::{DataModel, RenderChanges};
use rook_render::{Renderer, ToRender};

use crate::{Floors, SceneCache, SceneChange};

impl SceneCache {
    /// The scene for a DataModel as it is now. Its pending render changes
    /// are already drawn, so they're dropped (otherwise the first frame
    /// would rebuild the whole scene again: a new DataModel's changes say
    /// "rebuild everything"), all but scripts' effect calls, which aren't
    /// in the tree. Files near `camera` load first.
    pub fn for_data_model(dm: &mut DataModel, content: &Arc<Resolver>, camera: Vec3) -> Self {
        let calls = dm.take_render_changes().effect_calls;
        let mut world = dm.runtime().world_mut();
        let world = &mut *world;
        world
            .gui
            .note_emitter_calls(crate::gui::emitter_calls(&world.dom, &calls));
        let mut floors = Floors::default();
        floors.build(&mut world.dom, &mut world.physics);
        let dom = &world.dom;
        let mut scene = Self::new(dom, floors, content.clone(), camera);
        scene.take_effect_calls(dom, &calls);
        scene
    }

    /// Wait for every mesh file and image the scene and its GUI ask for
    /// (images on a mesh are asked for once its file has loaded), and grow
    /// the grass around `camera`: what a screenshot shows.
    pub fn load_all(&mut self, dm: &DataModel, camera: Vec3) {
        loop {
            self.draw_gui_for_images(dm);
            let dom = &dm.runtime().world().dom;
            if self.poll_files(dom, true).is_empty() && self.gui_arrived.is_empty() {
                break;
            }
        }
        // Textures at the size they take on screen from where the shot is.
        let dom = &dm.runtime().world().dom;
        loop {
            self.stream_textures(true);
            if self.files.idle() {
                break;
            }
            self.poll_files(dom, true);
        }
        self.update_terrain(camera, true);
        self.update_grass(camera);
    }

    /// Apply a DataModel's changes since the last frame, the FloorWires'
    /// floors first: a wire whose floor changed draws again with the
    /// frame's other changes.
    pub(crate) fn apply_data_model(
        &mut self,
        dm: &DataModel,
        mut changes: RenderChanges,
    ) -> SceneChange {
        if changes.is_empty() {
            return SceneChange::None;
        }
        rook_types::count!(
            ViewPartsChanged,
            changes.placed.len() + changes.parts.len() + changes.collected.len()
        );
        rook_types::count!(ViewPartsMoved, changes.moved.len());
        let mut world = dm.runtime().world_mut();
        let world = &mut *world;
        if changes.full {
            self.floors.build(&mut world.dom, &mut world.physics);
        } else {
            let dom = &mut world.dom;
            for wire in self.floors.update(dom, &mut world.physics, &changes) {
                changes.effects.insert(wire);
                changes.parts.extend(dom.ref_property(wire, "From"));
            }
        }
        self.apply(&world.dom, &changes)
    }

    /// Give `renderer`, new or drawing something else, the whole scene
    /// and the images it hasn't had.
    pub fn show_all(&mut self, renderer: &mut Renderer) {
        self.whole().apply(&self.scene, renderer);
    }

    /// The whole scene as a frame's changes, with the images not handed
    /// over yet: what a renderer that has none of it takes first.
    pub fn whole(&mut self) -> ToRender {
        ToRender {
            change: SceneChange::Full,
            terrain: Some(self.light_voxels()),
            images: self.images.take_fresh(),
            upgraded: self.images.take_upgraded(),
            ..ToRender::default()
        }
    }

    /// How many distinct images have loaded.
    pub fn images_loaded(&self) -> usize {
        self.images.len()
    }

    /// Bring the scene up to date with a DataModel's changes and the mesh
    /// files and images that finished loading since the last frame, then
    /// the renderer with the scene and the GUI. Returns whether anything
    /// changed.
    pub fn refresh(&mut self, dm: &mut DataModel, renderer: &mut Renderer, camera: Vec3) -> bool {
        let update = self.update(dm, camera);
        let changed = update.changed();
        update.apply(&self.scene, renderer);
        changed
    }

    /// Bring the scene up to date with a DataModel's changes and the mesh
    /// files and images that finished loading since the last frame; what
    /// the renderer must take for it. Needs no renderer, so it runs while
    /// the render thread draws the frame before
    /// (docs/design/architecture/threads-and-frames.md#frame-order).
    pub fn update(&mut self, dm: &mut DataModel, camera: Vec3) -> ToRender {
        let changes = dm.take_render_changes();
        let gui = self.update_gui(dm, Some(&changes));
        let change = self.apply_data_model(dm, changes);
        let dom = &dm.runtime().world().dom;
        self.follow_camera(dom, camera);
        self.stream_textures(false);
        let mut loaded = self.poll_files(dom, false);
        loaded.extend(self.update_terrain(camera, false));
        loaded.extend(self.update_grass(camera));
        rook_types::count!(ViewPartsChanged, loaded.len());
        let change = with_arrivals(change, loaded, self.take_lighting_change());
        rook_types::gauge!(ViewEntries, self.scene.parts.len());
        match &change {
            SceneChange::Parts { changed, moved, .. } => {
                rook_types::count!(ViewEntriesRewritten, changed.len());
                rook_types::count!(ViewEntriesMoved, moved.len());
            }
            SceneChange::Full => rook_types::count!(ViewEntriesRewritten, self.scene.parts.len()),
            SceneChange::None => {}
        }
        let mut dropped = self.take_dropped_meshes();
        dropped.extend(self.take_dropped_local_meshes());
        ToRender {
            gui,
            change,
            lights: self.lights.take_changes(),
            viewports: self.take_viewport_changes(),
            terrain: self.take_light_voxels(),
            effects: self.effects.take_changes(),
            dropped,
            images: self.images.take_fresh(),
            upgraded: self.images.take_upgraded(),
        }
    }
}

/// `change` with what arrived during the frame: the parts that files
/// reached, and whether a skybox image changed the lighting. Either comes
/// on top of whatever else changed, which in a busy place is every frame.
fn with_arrivals(change: SceneChange, loaded: Vec<usize>, lighting: bool) -> SceneChange {
    match change {
        SceneChange::None if loaded.is_empty() && !lighting => SceneChange::None,
        SceneChange::None => SceneChange::Parts {
            changed: loaded,
            moved: Vec::new(),
            lighting,
            highlights: false,
            post: false,
        },
        SceneChange::Parts {
            mut changed,
            moved,
            lighting: changed_lighting,
            highlights,
            post,
        } => {
            changed.extend(loaded);
            SceneChange::Parts {
                changed,
                moved,
                lighting: changed_lighting || lighting,
                highlights,
                post,
            }
        }
        SceneChange::Full => SceneChange::Full,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved() -> SceneChange {
        SceneChange::Parts {
            changed: Vec::new(),
            moved: vec![7],
            lighting: false,
            highlights: false,
            post: false,
        }
    }

    /// A skybox image reached the renderer only on a frame nothing else
    /// changed, so a place that moves something every frame kept its plain
    /// sky.
    #[test]
    fn an_arrived_skybox_comes_with_parts_that_moved() {
        assert_eq!(
            with_arrivals(moved(), vec![3], true),
            SceneChange::Parts {
                changed: vec![3],
                moved: vec![7],
                lighting: true,
                highlights: false,
                post: false,
            }
        );
    }

    #[test]
    fn a_quiet_frame_stays_quiet() {
        assert_eq!(
            with_arrivals(SceneChange::None, Vec::new(), false),
            SceneChange::None
        );
        assert_eq!(
            with_arrivals(SceneChange::None, Vec::new(), true),
            SceneChange::Parts {
                changed: Vec::new(),
                moved: Vec::new(),
                lighting: true,
                highlights: false,
                post: false,
            }
        );
    }

    const PLACE: &str = r#"<roblox version="4">
<Item class="Workspace" referent="W"><Properties><string name="Name">Workspace</string></Properties>
<Item class="Part" referent="P"><Properties><string name="Name">Holder</string><bool name="Anchored">true</bool></Properties>
<Item class="Fire" referent="F"><Properties><string name="Name">Fire</string></Properties></Item>
<Item class="Decal" referent="D"><Properties><string name="Name">Decal</string></Properties></Item>
</Item>
<Item class="Part" referent="Q"><Properties><string name="Name">Gone</string><bool name="Anchored">true</bool></Properties></Item>
</Item>
<Item class="ServerScriptService" referent="SS"><Properties><string name="Name">ServerScriptService</string></Properties>
<Item class="Script" referent="X"><Properties><string name="Name">Script</string><ProtectedString name="Source"><![CDATA[
local holder = workspace.Holder
task.wait(0.2)
holder.Position = Vector3.new(10, 0, 0)
task.wait(0.2)
local lamp = Instance.new("PointLight")
lamp.Parent = holder
local smoke = Instance.new("Smoke")
smoke.Parent = holder
task.wait(0.2)
game.Lighting.ClockTime = 6
game.Lighting.Ambient = Color3.new(1, 0, 0)
Instance.new("BloomEffect").Parent = game.Lighting
task.wait(0.2)
local added = Instance.new("Part")
added.Anchored = true
added.Shape = Enum.PartType.Ball
added.Parent = workspace
local glow = Instance.new("Highlight")
glow.Parent = added
task.wait(0.2)
workspace.Gone:Destroy()
holder.Fire:Destroy()
lamp.Brightness = 3
task.wait(0.2)
holder.Transparency = 0.5
added.Position = Vector3.new(0, 20, 0)
]]></ProtectedString></Properties></Item></Item>
</roblox>"#;

    /// A renderer that shares no memory with the scene draws from a scene
    /// of its own, brought up to date by each frame's changes as bytes. It
    /// must equal the kept scene after every frame, or the two renderers
    /// would draw different things: here through parts moving, coming and
    /// going, lights, effects, the lighting, post effects and highlights.
    #[test]
    fn a_far_scene_equals_the_kept_one_after_every_frame() {
        use rook_engine::Options;
        use rook_render::Scene;
        use rook_render::remote::{RemoteFrame, RemoteScene};

        fn cross(frame: &RemoteFrame, far: &mut Scene) -> ToRender {
            let bytes = rmp_serde::to_vec(frame).unwrap();
            let frame: RemoteFrame = rmp_serde::from_slice(&bytes).unwrap();
            frame.changes_in(far)
        }

        let mut dm = DataModel::load_place(PLACE.as_bytes(), &Options::default()).unwrap();
        dm.start();
        let content = Arc::new(Resolver::new(rook_engine::settings::content_config(false)));
        let mut kept = SceneCache::for_data_model(&mut dm, &content, Vec3::ZERO);
        let mut remote = RemoteScene::default();
        let mut far = Scene::default();

        let whole = kept.whole();
        let whole = cross(&remote.frame(&kept.scene, whole), &mut far);
        assert_eq!(whole.change, SceneChange::Full);
        assert_eq!(far, kept.scene);
        assert!(!far.parts.is_empty());

        let mut kinds = [false; 3];
        for _ in 0..16 {
            dm.run_for(0.1);
            let update = kept.update(&mut dm, Vec3::ZERO);
            let update = cross(&remote.frame(&kept.scene, update), &mut far);
            match update.change {
                SceneChange::None => kinds[0] = true,
                SceneChange::Parts { .. } => kinds[1] = true,
                SceneChange::Full => kinds[2] = true,
            }
            assert_eq!(far, kept.scene);
        }
        // The script made frames that change entries and frames that
        // don't; the lights, effects and looks it touched are in the far
        // scene.
        assert!(kinds[0] && kinds[1], "{kinds:?}");
        assert_eq!(far.lights.len(), 1);
        assert_eq!(far.lights[0].brightness, 3.0);
        assert_eq!(far.highlights.len(), 1);
        assert!(far.post.bloom.is_some());
    }
}
