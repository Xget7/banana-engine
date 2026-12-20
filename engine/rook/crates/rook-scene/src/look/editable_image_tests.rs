use std::sync::Arc;

use glam::{Vec2, Vec3};
use rook_content::Resolver;
use rook_dom::{Dom, EditableImage, InstanceId, object_ref};
use rook_engine::{DataModel, Options};
use rook_render::remote::{RemoteFrame, RemoteScene};
use rook_render::{Camera, Renderer, Scene, SceneChange};
use rook_types::{CFrame, Color3, Content, NormalId, UDim2, Value, Vector2, Vector3};

use crate::SceneCache;

const W: u32 = 64;
const H: u32 = 64;

const RED: [u8; 4] = [220, 20, 30, 255];
const GREEN: [u8; 4] = [30, 200, 40, 255];
const BLUE: [u8; 4] = [30, 50, 220, 255];

fn camera() -> Camera {
    Camera {
        fov_y: 20.0,
        ..Camera::look_at(Vec3::new(0.0, 0.0, 20.0), Vec3::ZERO)
    }
}

fn set_lighting(dom: &mut Dom) {
    let lighting = dom.find_service("Lighting").unwrap();
    dom.set_property_by_name(
        lighting,
        "Ambient",
        Value::Color3(Color3::new(1.0, 1.0, 1.0)),
    )
    .unwrap();
    dom.set_property_by_name(
        lighting,
        "OutdoorAmbient",
        Value::Color3(Color3::new(0.0, 0.0, 0.0)),
    )
    .unwrap();
    dom.set_property_by_name(lighting, "Brightness", Value::Float32(0.0))
        .unwrap();
}

fn black_part(dom: &mut Dom, x: f32, size: f32) -> InstanceId {
    let ws = dom.find_service("Workspace").unwrap();
    let part = dom.create_by_name("Part").unwrap();
    dom.set_property_by_name(part, "Size", Value::Vector3(Vector3::new(size, size, 1.0)))
        .unwrap();
    dom.set_property_by_name(
        part,
        "CFrame",
        Value::CFrame(CFrame::from_position(Vec3::new(x, 0.0, 0.0))),
    )
    .unwrap();
    dom.set_property_by_name(part, "Color", Value::Color3(Color3::new(0.0, 0.0, 0.0)))
        .unwrap();
    dom.set_property_by_name(part, "Anchored", Value::Bool(true))
        .unwrap();
    dom.set_parent(part, Some(ws)).unwrap();
    part
}

fn pixel_bytes(rgba: [u8; 4], size: u32) -> Vec<u8> {
    rgba.repeat((size * size) as usize)
}

fn solid_image(dom: &mut Dom, rgba: [u8; 4], size: u32) -> InstanceId {
    let id = dom.create_by_name("EditableImage").unwrap();
    let bytes = pixel_bytes(rgba, size);
    {
        let image = dom.editable_image_mut(id).unwrap();
        *image = EditableImage::blank(size, size).unwrap();
        image
            .write_pixels(Vec2::ZERO, Vec2::new(size as f32, size as f32), &bytes)
            .unwrap();
    }
    id
}

fn write_solid(dom: &mut Dom, image: InstanceId, rgba: [u8; 4], size: u32) {
    let bytes = pixel_bytes(rgba, size);
    dom.editable_image_mut(image)
        .unwrap()
        .write_pixels(Vec2::ZERO, Vec2::new(size as f32, size as f32), &bytes)
        .unwrap();
}

fn image_content(image: InstanceId) -> Value {
    Value::Content(Content::from_referent(object_ref(image)))
}

fn set_enum(dom: &mut Dom, id: InstanceId, property: &str, item: &str) {
    let class = dom.get(id).unwrap().class;
    let p = dom
        .database()
        .find_canonical_property(class, property)
        .unwrap();
    let rook_reflection::PropertyType::Enum(e) = p.ty else {
        panic!("{property} isn't an enum");
    };
    let value = rook_reflection::enum_item_value(e, item).unwrap();
    dom.set_property_by_name(id, property, Value::Enum(value))
        .unwrap();
}

fn gui_screen(dom: &mut Dom) -> InstanceId {
    let players = dom.find_service("Players").unwrap();
    let player = dom.create_by_name("Player").unwrap();
    dom.set_parent(player, Some(players)).unwrap();
    dom.set_property_by_name(players, "LocalPlayer", Value::Ref(Some(player.to_ref())))
        .unwrap();
    let player_gui = dom.create_by_name("PlayerGui").unwrap();
    dom.set_parent(player_gui, Some(player)).unwrap();
    let screen = dom.create_by_name("ScreenGui").unwrap();
    set_enum(dom, screen, "ScreenInsets", "DeviceSafeInsets");
    dom.set_parent(screen, Some(player_gui)).unwrap();
    let workspace = dom.find_service("Workspace").unwrap();
    let camera = dom.ref_property(workspace, "CurrentCamera").unwrap();
    dom.set_property_by_name(
        camera,
        "ViewportSize",
        Value::Vector2(Vector2(Vec2::new(W as f32, H as f32))),
    )
    .unwrap();
    screen
}

fn gui_image_label(
    dom: &mut Dom,
    class: &str,
    screen: InstanceId,
    image: InstanceId,
) -> InstanceId {
    let label = dom.create_by_name(class).unwrap();
    dom.set_property_by_name(label, "Size", Value::UDim2(UDim2::new(1.0, 0, 1.0, 0)))
        .unwrap();
    dom.set_property_by_name(label, "BackgroundTransparency", Value::Float32(1.0))
        .unwrap();
    dom.set_property_by_name(label, "BorderSizePixel", Value::Int32(0))
        .unwrap();
    set_enum(dom, label, "ResampleMode", "Pixelated");
    dom.set_property_by_name(label, "ImageContent", image_content(image))
        .unwrap();
    dom.set_parent(label, Some(screen)).unwrap();
    label
}

fn gui_single_dm(class: &str, rgba: [u8; 4], size: u32) -> (DataModel, InstanceId, InstanceId) {
    let dm = DataModel::new(&Options::default()).unwrap();
    let (image, label) = {
        let mut w = dm.runtime().world_mut();
        let dom = &mut w.dom;
        let screen = gui_screen(dom);
        let image = solid_image(dom, rgba, size);
        let label = gui_image_label(dom, class, screen, image);
        (image, label)
    };
    (dm, image, label)
}

fn attach_decal(dom: &mut Dom, part: InstanceId, image: InstanceId) -> InstanceId {
    let decal = dom.create_by_name("Decal").unwrap();
    dom.set_property_by_name(decal, "Face", Value::Enum(NormalId::Back as u32))
        .unwrap();
    dom.set_property_by_name(decal, "TextureContent", image_content(image))
        .unwrap();
    dom.set_parent(decal, Some(part)).unwrap();
    decal
}

struct Step {
    changed: bool,
    gui_changed: bool,
    none: bool,
    full: bool,
    changed_parts: Vec<usize>,
    images: usize,
    upgraded: usize,
}

struct Rig {
    dm: DataModel,
    cache: SceneCache,
    renderer: Renderer,
    camera: Camera,
}

impl Rig {
    fn new(mut dm: DataModel) -> Option<Self> {
        let camera = camera();
        let content = Arc::new(Resolver::new(rook_content::Config::empty()));
        let mut cache = SceneCache::for_data_model(&mut dm, &content, camera.position);
        let mut renderer = Renderer::headless().ok()?;
        cache.show_all(&mut renderer);
        renderer.finish_uploads();
        let mut rig = Self {
            dm,
            cache,
            renderer,
            camera,
        };
        rig.step();
        Some(rig)
    }

    fn step(&mut self) -> (Step, Vec<u8>) {
        let to_render = self.cache.update(&mut self.dm, self.camera.position);
        let changed = to_render.changed();
        let (none, full, changed_parts) = match &to_render.change {
            SceneChange::None => (true, false, Vec::new()),
            SceneChange::Full => (false, true, Vec::new()),
            SceneChange::Parts { changed, .. } => (false, false, changed.clone()),
        };
        let images = to_render.images.len();
        let upgraded = to_render.upgraded.len();
        let gui_changed = to_render.gui.laid_out();
        let step = Step {
            changed,
            gui_changed,
            none,
            full,
            changed_parts,
            images,
            upgraded,
        };
        to_render.apply(&self.cache.scene, &mut self.renderer);
        let pixels = self.renderer.render_to_image(W, H, &self.camera).unwrap();
        (step, pixels)
    }

    fn render(&mut self) -> Vec<u8> {
        self.renderer.render_to_image(W, H, &self.camera).unwrap()
    }
}

fn pixel(pixels: &[u8], x: u32, y: u32) -> [u8; 3] {
    let i = ((y * W + x) * 4) as usize;
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

fn center(pixels: &[u8]) -> [u8; 3] {
    pixel(pixels, W / 2, H / 2)
}

fn dominant(color: [u8; 3], channel: usize) -> bool {
    let other = [0, 1, 2]
        .into_iter()
        .filter(|&i| i != channel)
        .map(|i| color[i])
        .max()
        .unwrap_or(0);
    color[channel] > 100 && color[channel] > other.saturating_add(40)
}

fn single_dm(rgba: [u8; 4], size: u32) -> (DataModel, InstanceId, InstanceId) {
    let dm = DataModel::new(&Options::default()).unwrap();
    let (image, decal) = {
        let mut w = dm.runtime().world_mut();
        let dom = &mut w.dom;
        set_lighting(dom);
        let part = black_part(dom, 0.0, 4.0);
        let image = solid_image(dom, rgba, size);
        let decal = attach_decal(dom, part, image);
        (image, decal)
    };
    (dm, image, decal)
}

#[test]
fn editable_image_pixel_edits_emit_render_changes() {
    let mut dm = DataModel::new(&Options::default()).unwrap();
    let image = {
        let mut w = dm.runtime().world_mut();
        let id = w.dom.create_by_name("EditableImage").unwrap();
        *w.dom.editable_image_mut(id).unwrap() = EditableImage::blank(4, 4).unwrap();
        id
    };
    dm.take_render_changes();
    dm.runtime()
        .world_mut()
        .dom
        .editable_image_mut(image)
        .unwrap()
        .draw_rectangle(
            Vec2::ZERO,
            Vec2::new(4.0, 4.0),
            Color3::new(1.0, 0.0, 0.0),
            0.0,
            2,
            1,
        )
        .unwrap();
    let changes = dm.take_render_changes();
    assert!(!changes.full);
    assert!(
        changes.editable_images.contains(&image),
        "pixel edit must name its EditableImage"
    );
    assert!(changes.parts.is_empty());
}

#[test]
fn known_rgba_edits_draw_and_invalidate_the_texture() {
    let (dm, image, decal) = single_dm(RED, 4);
    let Some(mut rig) = Rig::new(dm) else {
        return;
    };
    let (_, initial) = rig.step();
    assert!(
        dominant(center(&initial), 0),
        "initial red decal: {:?}",
        center(&initial)
    );
    assert_eq!(
        rig.cache
            .editable_users
            .get(&image)
            .map(rustc_hash::FxHashSet::len),
        Some(1)
    );
    assert!(rig.cache.editable_users[&image].contains(&{
        let w = rig.dm.runtime().world();
        w.dom.parent(decal).unwrap()
    }));

    write_solid(
        &mut rig.dm.runtime().world_mut().dom,
        image,
        [40, 200, 90, 255],
        4,
    );
    {
        let w = rig.dm.runtime().world();
        assert_eq!(
            w.dom.editable_image(image).unwrap().pixel(0, 0),
            [40, 200, 90, 255]
        );
    }
    let (step, pixels) = rig.step();
    assert!(step.changed);
    assert!(step.none, "pixels changed without changing places");
    assert!(step.changed_parts.is_empty());
    assert_eq!((step.images, step.upgraded), (0, 1));
    assert!(!rig.renderer.is_uploading());
    assert!(
        dominant(center(&pixels), 1),
        "edited green decal: {:?}",
        center(&pixels)
    );

    write_solid(&mut rig.dm.runtime().world_mut().dom, image, BLUE, 4);
    let (step, pixels) = rig.step();
    assert_eq!((step.images, step.upgraded), (0, 1));
    assert!(
        dominant(center(&pixels), 2),
        "edited blue decal: {:?}",
        center(&pixels)
    );

    let unchanged = rig.render();
    let empty = rig.dm.take_render_changes();
    assert!(
        empty.is_empty(),
        "no-op frame kept render changes: {empty:?}"
    );
    let (step, quiet) = rig.step();
    assert!(!step.changed);
    assert!(step.none && !step.full && step.changed_parts.is_empty());
    assert_eq!((step.images, step.upgraded), (0, 0));
    assert_eq!(quiet, unchanged, "no-op frame changed pixels");
}

#[test]
fn rebinding_a_decal_switches_its_editable_image() {
    let dm = DataModel::new(&Options::default()).unwrap();
    let (first, second, part, decal) = {
        let mut w = dm.runtime().world_mut();
        let dom = &mut w.dom;
        set_lighting(dom);
        let part = black_part(dom, 0.0, 4.0);
        let first = solid_image(dom, RED, 4);
        let second = solid_image(dom, GREEN, 4);
        let decal = attach_decal(dom, part, first);
        (first, second, part, decal)
    };
    let Some(mut rig) = Rig::new(dm) else {
        return;
    };
    let (_, initial) = rig.step();
    assert!(dominant(center(&initial), 0), "{:?}", center(&initial));

    {
        let mut w = rig.dm.runtime().world_mut();
        let dom = &mut w.dom;
        dom.set_property_by_name(decal, "TextureContent", image_content(second))
            .unwrap();
    }
    let (step, pixels) = rig.step();
    assert!(step.changed && !step.full);
    assert!(step.changed_parts.contains(&rig.cache.index[&part]));
    assert!(
        dominant(center(&pixels), 1),
        "rebound green decal: {:?}",
        center(&pixels)
    );
    assert!(rig.cache.editable_users[&second].contains(&part));
    assert!(
        !rig.cache
            .editable_users
            .get(&first)
            .is_some_and(|u| u.contains(&part))
    );
    let _ = first;
}

#[test]
fn two_editable_images_draw_and_edit_independently() {
    let dm = DataModel::new(&Options::default()).unwrap();
    let (first, second) = {
        let mut w = dm.runtime().world_mut();
        let dom = &mut w.dom;
        set_lighting(dom);
        let left = black_part(dom, -2.0, 2.0);
        let right = black_part(dom, 2.0, 2.0);
        let first = solid_image(dom, RED, 4);
        let second = solid_image(dom, GREEN, 4);
        attach_decal(dom, left, first);
        attach_decal(dom, right, second);
        (first, second)
    };
    let Some(mut rig) = Rig::new(dm) else {
        return;
    };
    let (_, initial) = rig.step();
    assert!(
        dominant(pixel(&initial, 13, 32), 0),
        "{:?}",
        pixel(&initial, 13, 32)
    );
    assert!(
        dominant(pixel(&initial, 50, 32), 1),
        "{:?}",
        pixel(&initial, 50, 32)
    );

    write_solid(&mut rig.dm.runtime().world_mut().dom, first, BLUE, 4);
    let (step, pixels) = rig.step();
    assert_eq!((step.images, step.upgraded), (0, 1));
    assert!(
        dominant(pixel(&pixels, 13, 32), 2),
        "{:?}",
        pixel(&pixels, 13, 32)
    );
    assert!(
        dominant(pixel(&pixels, 50, 32), 1),
        "{:?}",
        pixel(&pixels, 50, 32)
    );
    {
        let w = rig.dm.runtime().world();
        assert_eq!(w.dom.editable_image(second).unwrap().pixel(0, 0), GREEN);
    }
}

#[test]
fn two_decals_sharing_one_image_update_together() {
    let dm = DataModel::new(&Options::default()).unwrap();
    let (image, left, right) = {
        let mut w = dm.runtime().world_mut();
        let dom = &mut w.dom;
        set_lighting(dom);
        let left = black_part(dom, -2.0, 2.0);
        let right = black_part(dom, 2.0, 2.0);
        let image = solid_image(dom, RED, 4);
        attach_decal(dom, left, image);
        attach_decal(dom, right, image);
        (image, left, right)
    };
    let Some(mut rig) = Rig::new(dm) else {
        return;
    };
    let (_, initial) = rig.step();
    assert!(
        dominant(pixel(&initial, 13, 32), 0),
        "{:?}",
        pixel(&initial, 13, 32)
    );
    assert!(
        dominant(pixel(&initial, 50, 32), 0),
        "{:?}",
        pixel(&initial, 50, 32)
    );
    assert_eq!(rig.cache.editable_users[&image].len(), 2);

    write_solid(&mut rig.dm.runtime().world_mut().dom, image, BLUE, 4);
    let (step, pixels) = rig.step();
    assert_eq!((step.images, step.upgraded), (0, 1));
    assert!(
        dominant(pixel(&pixels, 13, 32), 2),
        "{:?}",
        pixel(&pixels, 13, 32)
    );
    assert!(
        dominant(pixel(&pixels, 50, 32), 2),
        "{:?}",
        pixel(&pixels, 50, 32)
    );
    let _ = (left, right);
}

#[test]
fn destroying_an_image_cleans_up_scene_and_decals() {
    let (dm, image, _decal) = single_dm(RED, 4);
    let Some(mut rig) = Rig::new(dm) else {
        return;
    };
    let (_, initial) = rig.step();
    assert!(dominant(center(&initial), 0));

    {
        let mut w = rig.dm.runtime().world_mut();
        let dom = &mut w.dom;
        dom.remove_editable_image(image);
        dom.destroy(image).unwrap();
    }
    let (step, removed) = rig.step();
    assert!(step.changed);
    assert!(!rig.cache.editable_images.contains_key(&image));
    assert!(!rig.cache.editable_users.contains_key(&image));
    assert!(
        !rig.cache
            .part_editable_images
            .values()
            .any(|links| links.contains(&image))
    );
    assert!(
        !dominant(center(&removed), 0),
        "destroyed decal still red: {:?}",
        center(&removed)
    );
    assert!(rig.dm.take_render_changes().is_empty());
    let (step, quiet) = rig.step();
    assert!(!step.changed && step.none && step.upgraded == 0);
    assert_eq!(quiet, removed);
}

#[test]
fn unreferenced_image_edits_wait_for_a_new_binding() {
    let (dm, image, decal) = single_dm(RED, 4);
    let Some(mut rig) = Rig::new(dm) else {
        return;
    };
    let (_, initial) = rig.step();
    assert!(dominant(center(&initial), 0));

    {
        let mut w = rig.dm.runtime().world_mut();
        w.dom.destroy(decal).unwrap();
    }
    let (_, base) = rig.step();
    assert!(
        !dominant(center(&base), 0),
        "destroyed decal still red: {:?}",
        center(&base)
    );
    assert!(
        rig.cache.part_editable_images.is_empty(),
        "destroyed decal kept image links"
    );

    write_solid(&mut rig.dm.runtime().world_mut().dom, image, GREEN, 4);
    let (step, quiet) = rig.step();
    assert!(step.none && step.changed_parts.is_empty());
    assert_eq!((step.images, step.upgraded), (0, 0));
    assert!(!step.changed, "unreferenced image queued an upload");
    assert_eq!(quiet, base);

    let part = {
        let mut w = rig.dm.runtime().world_mut();
        let dom = &mut w.dom;
        let part = black_part(dom, 0.0, 4.0);
        attach_decal(dom, part, image);
        part
    };
    let (step, reborn) = rig.step();
    assert!(step.changed_parts.contains(&rig.cache.index[&part]));
    assert_eq!((step.images, step.upgraded), (0, 1));
    assert!(
        dominant(center(&reborn), 1),
        "re-bound image showed stale pixels: {:?}",
        center(&reborn)
    );
}

#[test]
fn repeated_edits_in_one_frame_queue_one_replacement() {
    let (dm, image, _) = single_dm(RED, 4);
    let Some(mut rig) = Rig::new(dm) else {
        return;
    };
    let (_, initial) = rig.step();
    assert!(dominant(center(&initial), 0));

    {
        let mut w = rig.dm.runtime().world_mut();
        let dom = &mut w.dom;
        write_solid(dom, image, GREEN, 4);
        write_solid(dom, image, BLUE, 4);
        write_solid(dom, image, [40, 200, 90, 255], 4);
    }
    let (step, pixels) = rig.step();
    assert_eq!((step.images, step.upgraded), (0, 1));
    assert!(dominant(center(&pixels), 1), "{:?}", center(&pixels));

    // Same bytes again is not a change, so no upload and no render change.
    write_solid(
        &mut rig.dm.runtime().world_mut().dom,
        image,
        [40, 200, 90, 255],
        4,
    );
    assert!(rig.dm.take_render_changes().is_empty());
    let (step, same) = rig.step();
    assert_eq!((step.images, step.upgraded), (0, 0));
    assert!(step.none);
    assert_eq!(same, pixels);
}

#[test]
fn remote_frames_carry_editable_image_replacement_pixels() {
    let (mut dm, image, _decal) = single_dm(RED, 4);
    let camera = camera();
    let content = Arc::new(Resolver::new(rook_content::Config::empty()));
    let mut cache = SceneCache::for_data_model(&mut dm, &content, camera.position);
    let mut far_scene = Scene::default();
    let mut remote = RemoteScene::default();
    let Some(mut far_renderer) = Renderer::headless().ok() else {
        return;
    };

    let whole = cache.whole();
    let frame = remote.frame(&cache.scene, whole);
    let bytes = rmp_serde::to_vec(&frame).unwrap();
    let frame: RemoteFrame = rmp_serde::from_slice(&bytes).unwrap();
    frame.apply(&mut far_scene, &mut far_renderer);
    far_renderer.finish_uploads();
    let initial = far_renderer.render_to_image(W, H, &camera).unwrap();
    assert!(dominant(center(&initial), 0), "{:?}", center(&initial));
    let settle = cache.update(&mut dm, camera.position);
    assert!(settle.images.is_empty() && settle.upgraded.is_empty());

    write_solid(&mut dm.runtime().world_mut().dom, image, GREEN, 4);
    let to_render = cache.update(&mut dm, camera.position);
    assert!(to_render.changed());
    assert!(
        matches!(to_render.change, SceneChange::None),
        "change after pixel edit: {:?}",
        to_render.change
    );
    assert_eq!((to_render.images.len(), to_render.upgraded.len()), (0, 1));
    let frame = remote.frame(&cache.scene, to_render);
    let bytes = rmp_serde::to_vec(&frame).unwrap();
    let frame: RemoteFrame = rmp_serde::from_slice(&bytes).unwrap();
    frame.apply(&mut far_scene, &mut far_renderer);
    let updated = far_renderer.render_to_image(W, H, &camera).unwrap();
    assert!(!far_renderer.is_uploading());
    assert!(
        dominant(center(&updated), 1),
        "far renderer kept old pixels: {:?}",
        center(&updated)
    );
}

#[test]
fn editable_image_labels_draw_known_pixels_and_update_in_place() {
    let (dm, image, label) = gui_single_dm("ImageLabel", RED, 4);
    let Some(mut rig) = Rig::new(dm) else {
        return;
    };
    let (_, initial) = rig.step();
    assert!(dominant(center(&initial), 0), "{:?}", center(&initial));
    {
        let w = rig.dm.runtime().world();
        assert_eq!(w.dom.bool_property(label, "IsLoaded"), Some(true));
        assert!(w.gui.uses_editable_image(image));
        assert!(!rig.cache.editable_users.contains_key(&image));
    }

    write_solid(
        &mut rig.dm.runtime().world_mut().dom,
        image,
        [40, 200, 90, 255],
        4,
    );
    let (step, pixels) = rig.step();
    assert!(step.changed);
    assert!(!step.gui_changed, "same-size pixels redrew GUI quads");
    assert!(step.none, "GUI pixels changed without changing places");
    assert!(step.changed_parts.is_empty());
    assert_eq!((step.images, step.upgraded), (0, 1));
    assert!(dominant(center(&pixels), 1), "{:?}", center(&pixels));

    write_solid(&mut rig.dm.runtime().world_mut().dom, image, BLUE, 4);
    let (step, pixels) = rig.step();
    assert!(!step.gui_changed);
    assert_eq!((step.images, step.upgraded), (0, 1));
    assert!(dominant(center(&pixels), 2), "{:?}", center(&pixels));

    let unchanged = rig.render();
    let empty = rig.dm.take_render_changes();
    assert!(empty.is_empty(), "no-op frame kept changes: {empty:?}");
    let (step, quiet) = rig.step();
    assert!(!step.changed);
    assert!(!step.gui_changed);
    assert!(step.none && !step.full && step.changed_parts.is_empty());
    assert_eq!((step.images, step.upgraded), (0, 0));
    assert_eq!(quiet, unchanged, "no-op frame changed pixels");
}

#[test]
fn editable_image_labels_repaint_when_image_size_changes() {
    let (dm, image, _label) = gui_single_dm("ImageLabel", RED, 4);
    let Some(mut rig) = Rig::new(dm) else {
        return;
    };
    let (_, initial) = rig.step();
    assert!(dominant(center(&initial), 0));

    {
        let mut w = rig.dm.runtime().world_mut();
        let dom = &mut w.dom;
        write_solid(dom, image, GREEN, 4);
    }
    let (step, same_size) = rig.step();
    assert!(!step.gui_changed, "same-size edit redrew GUI quads");
    assert!(dominant(center(&same_size), 1));

    {
        let mut w = rig.dm.runtime().world_mut();
        let dom = &mut w.dom;
        let bytes = pixel_bytes(BLUE, 8);
        let image_ref = dom.editable_image_mut(image).unwrap();
        *image_ref = EditableImage::blank(8, 8).unwrap();
        image_ref
            .write_pixels(Vec2::ZERO, Vec2::new(8.0, 8.0), &bytes)
            .unwrap();
    }
    let (step, resized) = rig.step();
    assert!(step.changed && step.gui_changed);
    assert_eq!((step.images, step.upgraded), (0, 1));
    assert!(dominant(center(&resized), 2), "{:?}", center(&resized));

    let (step, quiet) = rig.step();
    assert!(!step.changed && !step.gui_changed);
    assert_eq!((step.images, step.upgraded), (0, 0));
    assert_eq!(quiet, resized);
}

#[test]
fn editable_image_labels_replace_unbind_and_clean_up() {
    let dm = DataModel::new(&Options::default()).unwrap();
    let (first, second, label) = {
        let mut w = dm.runtime().world_mut();
        let dom = &mut w.dom;
        let screen = gui_screen(dom);
        let first = solid_image(dom, RED, 4);
        let second = solid_image(dom, GREEN, 4);
        let label = gui_image_label(dom, "ImageLabel", screen, first);
        (first, second, label)
    };
    let Some(mut rig) = Rig::new(dm) else {
        return;
    };
    let (_, initial) = rig.step();
    assert!(dominant(center(&initial), 0));

    {
        let mut w = rig.dm.runtime().world_mut();
        w.dom
            .set_property_by_name(label, "ImageContent", image_content(second))
            .unwrap();
    }
    let (step, green) = rig.step();
    assert!(step.changed);
    assert!(dominant(center(&green), 1), "{:?}", center(&green));
    {
        let w = rig.dm.runtime().world();
        assert!(!w.gui.uses_editable_image(first));
        assert!(w.gui.uses_editable_image(second));
    }

    write_solid(&mut rig.dm.runtime().world_mut().dom, first, BLUE, 4);
    let (step, quiet) = rig.step();
    assert!(!step.changed, "unbound image still queued a replacement");
    assert_eq!((step.images, step.upgraded), (0, 0));
    assert_eq!(quiet, green);

    {
        let mut w = rig.dm.runtime().world_mut();
        w.dom
            .set_property_by_name(label, "ImageContent", Value::Content(Content::none()))
            .unwrap();
    }
    let (step, blank) = rig.step();
    assert!(step.changed);
    assert!(!dominant(center(&blank), 1), "{:?}", center(&blank));
    assert!(!rig.dm.runtime().world().gui.uses_editable_image(second));

    write_solid(&mut rig.dm.runtime().world_mut().dom, second, BLUE, 4);
    let (step, quiet) = rig.step();
    assert!(!step.changed, "unbound image still queued a replacement");
    assert_eq!((step.images, step.upgraded), (0, 0));
    assert_eq!(quiet, blank);

    {
        let mut w = rig.dm.runtime().world_mut();
        w.dom
            .set_property_by_name(label, "ImageContent", image_content(second))
            .unwrap();
    }
    let (step, blue) = rig.step();
    assert!(step.changed);
    assert_eq!((step.images, step.upgraded), (0, 1));
    assert!(dominant(center(&blue), 2), "{:?}", center(&blue));

    {
        let mut w = rig.dm.runtime().world_mut();
        let dom = &mut w.dom;
        dom.remove_editable_image(second);
        dom.destroy(second).unwrap();
    }
    let (step, removed) = rig.step();
    assert!(step.changed);
    assert!(!dominant(center(&removed), 2), "{:?}", center(&removed));
    {
        let w = rig.dm.runtime().world();
        assert!(!rig.cache.editable_images.contains_key(&second));
        assert!(!w.gui.uses_editable_image(second));
        assert_eq!(w.dom.bool_property(label, "IsLoaded"), Some(false));
    }
    let (step, quiet) = rig.step();
    assert!(!step.changed);
    assert_eq!((step.images, step.upgraded), (0, 0));
    assert_eq!(quiet, removed);

    let third = {
        let mut w = rig.dm.runtime().world_mut();
        let dom = &mut w.dom;
        let third = solid_image(dom, GREEN, 4);
        dom.set_property_by_name(label, "ImageContent", image_content(third))
            .unwrap();
        third
    };
    let (_, green) = rig.step();
    assert!(dominant(center(&green), 1));
    {
        let mut w = rig.dm.runtime().world_mut();
        w.dom.destroy(label).unwrap();
    }
    let (step, gone) = rig.step();
    assert!(step.changed);
    assert!(!rig.dm.runtime().world().gui.uses_editable_image(third));
    write_solid(&mut rig.dm.runtime().world_mut().dom, third, BLUE, 4);
    let (step, quiet) = rig.step();
    assert!(!step.changed);
    assert_eq!((step.images, step.upgraded), (0, 0));
    assert_eq!(quiet, gone);
}

#[test]
fn editable_image_imagebutton_hover_and_press_images_draw() {
    let dm = DataModel::new(&Options::default()).unwrap();
    let (image, button) = {
        let mut w = dm.runtime().world_mut();
        let dom = &mut w.dom;
        let screen = gui_screen(dom);
        let image = solid_image(dom, RED, 4);
        let hover = solid_image(dom, GREEN, 4);
        let pressed = solid_image(dom, BLUE, 4);
        let button = gui_image_label(dom, "ImageButton", screen, image);
        dom.set_property_by_name(button, "HoverImageContent", image_content(hover))
            .unwrap();
        dom.set_property_by_name(button, "PressedImageContent", image_content(pressed))
            .unwrap();
        (image, button)
    };
    let Some(mut rig) = Rig::new(dm) else {
        return;
    };
    let (_, idle) = rig.step();
    assert!(dominant(center(&idle), 0));

    set_enum(
        &mut rig.dm.runtime().world_mut().dom,
        button,
        "GuiState",
        "Hover",
    );
    let (step, hovered) = rig.step();
    assert!(step.changed);
    assert!(dominant(center(&hovered), 1), "{:?}", center(&hovered));

    set_enum(
        &mut rig.dm.runtime().world_mut().dom,
        button,
        "GuiState",
        "Press",
    );
    let (step, pressed) = rig.step();
    assert!(step.changed);
    assert!(dominant(center(&pressed), 2), "{:?}", center(&pressed));

    set_enum(
        &mut rig.dm.runtime().world_mut().dom,
        button,
        "GuiState",
        "Idle",
    );
    let (step, back) = rig.step();
    assert!(step.changed);
    assert!(dominant(center(&back), 0), "{:?}", center(&back));

    write_solid(&mut rig.dm.runtime().world_mut().dom, image, GREEN, 4);
    let (step, edited) = rig.step();
    assert_eq!((step.images, step.upgraded), (0, 1));
    assert!(dominant(center(&edited), 1), "{:?}", center(&edited));
}
