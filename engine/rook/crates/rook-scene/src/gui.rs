//! The DataModel's GUI for the renderer: what its screens and world
//! canvases draw, and the images they ask for, loaded with the scene's
//! other files (docs/behavior/gui/images.md).

use rook_engine::{DataModel, RenderChanges};
use rook_gui::{Gui, GuiImage};
use rook_render::{GuiChanges, Renderer};
use rook_types::{WorldCanvases, WorldPlace};

use crate::content::images::ImageInfo;
use crate::*;

pub(crate) type TextKey = (String, u32, [u32; 3], u32);

impl SceneCache {
    /// Give the renderer the DataModel's GUI when it was laid out again
    /// since last time (laying it out first if it changed), and where its
    /// world GUI is now: all of it when which GUIs draw may have changed
    /// (or with no `changes` to go by), else the canvases drawn again and
    /// what moved with the parts and Attachments `changes` name. Returns
    /// whether it was laid out again.
    pub fn show_gui(
        &mut self,
        dm: &DataModel,
        renderer: &mut Renderer,
        changes: Option<&RenderChanges>,
    ) -> bool {
        let gui = self.update_gui(dm, changes);
        let laid_out = gui.laid_out();
        gui.apply(renderer);
        laid_out
    }

    /// The DataModel's GUI as it is now, laid out first if it changed
    /// (see [`SceneCache::show_gui`]).
    pub(crate) fn update_gui(
        &mut self,
        dm: &DataModel,
        changes: Option<&RenderChanges>,
    ) -> GuiChanges {
        {
            let mut world = dm.runtime().world_mut();
            let world = &mut *world;
            let (gui, dom) = (&mut world.gui, &world.dom);
            gui.note_changes(dom);
            if let Some(changes) = changes {
                gui.note_emitter_calls(emitter_calls(dom, &changes.effect_calls));
            }
            self.apply_gui_editable_images(gui, dom, changes);
        }
        dm.runtime().sync_gui();
        let mut world = dm.runtime().world_mut();
        let world = &mut *world;
        let generation = world.gui.generation();
        // A scene that has drawn none of it yet has no place for any.
        let first = self.gui_generation.is_none();
        let screen = (self.gui_generation != Some(generation)).then(|| {
            self.gui_generation = Some(generation);
            world.gui.draw(&world.dom)
        });
        let canvases = world.gui.update_world(&world.dom, first);
        {
            let (gui, dom) = (&mut world.gui, &world.dom);
            self.feed_gui(gui, dom);
        }
        let places = match changes {
            Some(changes) if canvases.is_none() && !changes.full => world
                .gui
                .world_places_moved(&world.dom, changes.maybe_moved()),
            Some(changes) => {
                let all = first || changes.full;
                (world.gui).world_places_drawn(&world.dom, changes.maybe_moved(), all)
            }
            None => world.gui.world_places_drawn(&world.dom, [], true),
        };
        let (world, places) = self.label_canvases(&mut world.gui, &world.dom, canvases, places);
        GuiChanges {
            screen,
            world,
            places,
        }
    }

    fn label_canvases(
        &mut self,
        gui: &mut Gui,
        dom: &Dom,
        canvases: Option<WorldCanvases>,
        places: Vec<(usize, Option<WorldPlace>)>,
    ) -> (Option<WorldCanvases>, Vec<(usize, Option<WorldPlace>)>) {
        let labels: Vec<_> = adornments::wireframe::placed_texts(dom, &self.wire_lines)
            .into_iter()
            .filter(|l| l.size > 0.0 && !l.text.is_empty())
            .collect();
        if labels.is_empty() {
            if self.wire_texts.is_empty() {
                return (canvases, places);
            }
            self.wire_texts.clear();
            let list = gui.world_canvases();
            let places = gui.world_places_drawn(dom, [], true);
            return (Some(WorldCanvases::List(list)), places);
        }
        let mut list = gui.world_canvases();
        let mut used = FxHashSet::default();
        let mut label_places = Vec::with_capacity(labels.len());
        for label in &labels {
            let key: TextKey = (
                label.text.clone(),
                label.size.to_bits(),
                label.color.map(f32::to_bits),
                label.transparency.to_bits(),
            );
            used.insert(key.clone());
            let canvas = match self.wire_texts.get(&key) {
                Some(canvas) => canvas.clone(),
                None => {
                    let canvas =
                        gui.label_canvas(&label.text, label.size, label.color, label.transparency);
                    self.wire_texts.insert(key, canvas.clone());
                    canvas
                }
            };
            label_places.push((
                list.len(),
                Some(WorldPlace::Billboard {
                    anchor: label.anchor,
                    studs: Vec3::ZERO,
                    size_studs: Vec2::ZERO,
                    size_pixels: canvas.size,
                    shift: Vec2::ZERO,
                }),
            ));
            list.push(canvas);
        }
        self.wire_texts.retain(|key, _| used.contains(key));
        let mut all = gui.world_places_drawn(dom, [], true);
        all.extend(label_places);
        (Some(WorldCanvases::List(list)), all)
    }

    fn apply_gui_editable_images(
        &mut self,
        gui: &mut Gui,
        dom: &Dom,
        changes: Option<&RenderChanges>,
    ) {
        let Some(changes) = changes else {
            return;
        };
        for &id in &changes.editable_images {
            if is_live_editable_image(dom, id) {
                if gui.uses_editable_image(id)
                    && let Some((_, resized)) = self.ensure_editable_image(dom, id)
                    && resized
                {
                    gui.editable_image_changed(id);
                }
            } else {
                self.editable_images.remove(&id);
                gui.editable_image_removed(id);
            }
        }
    }

    /// Lay out and draw the GUI, so it asks for the images it shows, and
    /// hand it those that arrived (screenshots, before the first frame).
    pub(crate) fn draw_gui_for_images(&mut self, dm: &DataModel) {
        dm.runtime().sync_gui();
        let mut world = dm.runtime().world_mut();
        let world = &mut *world;
        world.gui.draw(&world.dom);
        world.gui.draw_world(&world.dom);
        {
            let (gui, dom) = (&mut world.gui, &world.dom);
            self.feed_gui(gui, dom);
        }
    }

    fn feed_gui(&mut self, gui: &mut Gui, dom: &Dom) {
        for (url, image) in self.gui_arrived.drain(..) {
            gui.image_arrived(&url, image);
        }
        for url in gui.take_image_requests() {
            let Some(r) = ContentRef::parse(&url) else {
                gui.image_arrived(&url, None);
                continue;
            };
            // GUI is drawn over everything, so it loads first.
            let state = self.files.state(&r, Want::Image, 0.0);
            match state {
                FileState::Loading => self
                    .gui_waiting
                    .entry((r, Want::Image))
                    .or_default()
                    .push(url),
                FileState::Loaded(hash) => {
                    let image = self.images.info(ImageHash(hash));
                    gui.image_arrived(&url, image.map(|i| gui_image(ImageHash(hash), i)));
                }
                FileState::Failed => gui.image_arrived(&url, None),
            }
        }
        for image in gui.take_editable_image_requests() {
            self.ensure_editable_image(dom, image);
        }
    }

    pub(crate) fn gui_file_done(&mut self, key: &FileRef, image: Option<GuiImage>) {
        for url in self.gui_waiting.remove(key).unwrap_or_default() {
            self.gui_arrived.push((url, image));
        }
    }
}

pub(crate) fn emitter_calls<'a>(
    dom: &'a Dom,
    calls: &'a [(InstanceId, rook_lua::EffectCall)],
) -> impl Iterator<Item = (InstanceId, rook_gui::EmitterCall)> + 'a {
    calls.iter().filter_map(move |(id, call)| {
        if dom.class_name(*id) != "ParticleEmitter2D" {
            return None;
        }
        match call {
            rook_lua::EffectCall::Emit(n) => Some((*id, rook_gui::EmitterCall::Emit(*n))),
            rook_lua::EffectCall::Clear => Some((*id, rook_gui::EmitterCall::Clear)),
            _ => None,
        }
    })
}

pub(crate) fn gui_image(hash: ImageHash, image: ImageInfo) -> GuiImage {
    GuiImage {
        hash: hash.0,
        width: image.width,
        height: image.height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emitter_calls_take_only_what_2d_emitters_do() {
        let mut dom = Dom::new();
        let frame = dom.create_by_name("Frame").unwrap();
        let emitter = dom.create_by_name("ParticleEmitter2D").unwrap();
        dom.set_parent(emitter, Some(frame)).unwrap();
        let calls = [
            (emitter, rook_lua::EffectCall::Emit(3)),
            (frame, rook_lua::EffectCall::Emit(1)),
            (emitter, rook_lua::EffectCall::Clear),
            (emitter, rook_lua::EffectCall::TextureOffset(0.5)),
        ];
        assert_eq!(
            emitter_calls(&dom, &calls).collect::<Vec<_>>(),
            [
                (emitter, rook_gui::EmitterCall::Emit(3)),
                (emitter, rook_gui::EmitterCall::Clear),
            ]
        );
    }
}
