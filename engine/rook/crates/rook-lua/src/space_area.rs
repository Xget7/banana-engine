use std::any::Any;
use std::ops::Range;

use mlua::Lua;
use rook_dom::{Dom, DomError, InstanceId};
use rook_types::{Value, Vector3};
use rustc_hash::FxHashMap;

use crate::api::methods::physics::{geometry_offset, joints_service, sensors};
use crate::api::methods::procedural_models::{self, ProceduralModels};
use crate::api::methods::terrain::{MaterialSlots, region_voxels_of};
use crate::api::methods::world_drag::{self, WorldDrag};
use crate::api::methods::{
    RawMethod, asset_service, audio, editable_image, editable_mesh, effects, first, lighting,
    materials, navigation, physics, terrain,
};
use crate::api::properties::cframe;
use crate::api::properties::sound::set_sound;
use crate::audio_api;
use crate::runtime::area::{Area, AreaData, Key};
use crate::runtime::ctx::{ApiResult, with_world};
use crate::runtime::world::{Job, World};

pub const SPACE: Key<Space> = Key::new();

#[derive(Debug, Default)]
pub struct Space {
    pub audio: AudioState,
    pub(crate) sensor_samples: FxHashMap<InstanceId, SensorSample>,
    pub(crate) world_drags: WorldDrag,
    pub(crate) navigation: rook_navigation::Navigation,
    pub(crate) navigation_waiting: FxHashMap<rook_navigation::Ticket, Job>,
    pub(crate) joints_service: joints_service::State,
    pub(crate) procedural_models: ProceduralModels,
    pub(crate) material_slots: MaterialSlots,
}

#[derive(Debug)]
pub(crate) struct SensorSample {
    pub frame: u64,
    pub pose: Option<rook_types::CFrame>,
    pub(crate) search: [Option<rook_types::Value>; 2],
}

/// The audio API's script state (`api/methods/audio/audio_api.rs`).
#[derive(Debug, Default)]
pub struct AudioState {
    /// The graph's instances. Interior mutability, as `Dom`'s defaults
    /// cache: property reads, which borrow the world to read, bring it
    /// up to date.
    pub graph: std::cell::RefCell<crate::audio_api::GraphNodes>,
    /// AudioAnalyzers' last spectra, written by the engine on clients.
    pub spectra: FxHashMap<InstanceId, Vec<f32>>,
    /// AudioPlayers' loaded audio, written by the engine when a file loads
    /// or changes (`AudioPlayer:GetWaveformAsync`).
    pub waveforms: FxHashMap<InstanceId, std::sync::Arc<rook_content::decode::audio::Audio>>,
    pub files:
        FxHashMap<rook_content::ContentRef, std::sync::Arc<rook_content::decode::audio::Audio>>,
    pub shown: FxHashMap<InstanceId, rook_content::ContentRef>,
    pub built_in: Option<std::sync::Arc<rook_content::Resolver>>,
    pub streams: crate::audio_api::Streams,
    /// `AudioPlayer:Play(atTime)` and `Stop(atTime)` calls waiting for
    /// their time.
    pub scheduled: Vec<Scheduled>,
    /// The last id a scheduled call returned.
    pub next_action: i64,
    /// The connected Wires as of the last dispatched change, for
    /// `WiringChanged` (`audio_api::wiring`).
    pub wiring: std::cell::RefCell<Option<Vec<crate::audio_api::Wiring>>>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scheduled {
    pub id: i64,
    pub player: InstanceId,
    pub play: bool,
    /// On the DataModel's clock (`SoundService:GetMixerTime`).
    pub at: f64,
}

impl AreaData for Space {
    fn held(&self, _: &Dom) -> Vec<InstanceId> {
        self.audio.scheduled.iter().map(|s| s.player).collect()
    }

    fn forget(&mut self, id: InstanceId) {
        self.sensor_samples.remove(&id);
        self.audio.spectra.remove(&id);
        self.audio.waveforms.remove(&id);
        self.audio.streams.forget(id);
        self.navigation.forget(id);
        self.joints_service.forget(id);
        self.procedural_models.forget(id);
        self.material_slots.forget(id);
    }
}

pub(crate) static AREA: Area = Area {
    state,
    member,
    property_get,
    property_set,
    audio_memory,
    read: sensors::on_read,
    before_write,
    written,
    write_heard,
    parent_written: audio::sound::show_built_in,
    disconnected: |w, connection| w.area[SPACE].world_drags.forget_connection(connection),
    destroyed: |w, id| _ = w.area[SPACE].sensor_samples.remove(&id),
    before_script: audio_api::reset_wiring,
    before_tasks: navigation::step,
    before_simulation: procedural_models::step,
    note_change,
    passed_unheard,
    heard,
    unused: |w| w.area[SPACE].navigation.ids().into_iter().collect(),
    before_trim,
    forgotten,
    ..Area::NONE
};

fn state(dom: &mut Dom) -> Option<Box<dyn AreaData>> {
    dom.track_class(audio_api::wire_class());
    let procedural_models = procedural_models::tracked(dom);
    let wiring = audio_api::wiring_now(dom);
    Some(Box::new(Space {
        audio: AudioState {
            wiring: std::cell::RefCell::new(Some(wiring)),
            ..AudioState::default()
        },
        procedural_models,
        ..Space::default()
    }))
}

fn member(owner: &str, name: &str) -> Option<RawMethod> {
    first(
        &[
            asset_service::native,
            physics::native,
            audio::native,
            effects::native,
            editable_image::native,
            editable_mesh::native,
            materials::native,
            navigation::native,
            lighting::native,
            terrain::native,
            procedural_models::native,
            world_drag::native,
        ],
        owner,
        name,
    )
}

fn property_get(w: &World, id: InstanceId, name: &str) -> Option<Value> {
    let dom = &w.dom;
    if name == "FixedSize" && dom.is_a(id, "EditableMesh") {
        return Some(Value::Bool(
            dom.editable_mesh(id)
                .is_some_and(rook_dom::EditableMesh::fixed_size),
        ));
    }
    if name == "Size"
        && dom.is_a(id, "EditableImage")
        && let Some(image) = dom.editable_image(id)
    {
        return Some(Value::Vector2(rook_types::Vector2::new(
            image.width() as f32,
            image.height() as f32,
        )));
    }
    match name {
        "WorldAxis" | "WorldSecondaryAxis" => world_drag::derived_property(w, id, name),
        "ExtentsCFrame" if dom.is_a(id, "BasePart") => {
            let mut frame = cframe(w, id);
            if let Some(offset) = geometry_offset(dom, id) {
                frame.position = frame.point_to_world_space(Vector3(offset)).0;
            }
            Some(Value::CFrame(frame))
        }
        // Observed: a copy's size, and smooth whatever was copied.
        "SizeInCells" if dom.is_a(id, "TerrainRegion") => {
            let (_, size) = region_voxels_of(dom, id);
            Some(Value::Vector3(rook_types::Vector3::new(
                size.x.max(1) as f32,
                size.y.max(1) as f32,
                size.z.max(1) as f32,
            )))
        }
        "IsSmooth" if dom.is_a(id, "TerrainRegion") => Some(Value::Bool(true)),
        // Observed: IsPlaying reads Playing, IsPaused the opposite.
        "IsPlaying" | "IsPaused" if dom.is_a(id, "Sound") => {
            let playing = dom.bool_property(id, "Playing") == Some(true);
            Some(Value::Bool(playing == (name == "IsPlaying")))
        }
        // Observed: whether the wire carries sound now (crate::audio_api).
        "Connected" if dom.is_a(id, "Wire") => {
            let all = audio_api::all_wires(w);
            let connected = audio_api::connections(dom, &all);
            Some(Value::Bool(connected.iter().any(|c| c.wire == id)))
        }
        _ => None,
    }
}

fn property_set(
    w: &mut World,
    id: InstanceId,
    name: &str,
    value: &Value,
) -> Option<Option<Result<(), DomError>>> {
    if name == "EmptyCutoff" && w.dom.is_a(id, "PathfindingService") {
        return Some(Some(Ok(())));
    }
    if w.dom.is_a(id, "Sound") {
        return Some(set_sound(w, id, name, value));
    }
    world_drag::handle_property_set(w, id, name, value)
        .or_else(|| audio_api::clamp(w, id, name, value))
        .map(Some)
}

fn audio_memory(w: &World) -> Vec<(InstanceId, u64)> {
    (w.area[SPACE].audio.waveforms.iter())
        .map(|(&id, audio)| (id, audio.byte_len() as u64))
        .collect()
}

#[derive(Default)]
struct Before {
    sound: Option<Option<String>>,
    loaded: Option<String>,
    sensor: Option<Value>,
}

fn before_write(lua: &Lua, id: InstanceId, name: &str) -> Option<Box<dyn Any>> {
    let sound = matches!(name, "SoundId" | "AudioContent" | "Asset" | "AssetId")
        .then(|| with_world(lua, |w| w.dom.content_property(id, "AudioContent")));
    let sensor = sensors::before_write(lua, id, name);
    (sound.is_some() || sensor.is_some()).then(|| {
        Box::new(Before {
            sound,
            sensor,
            loaded: None,
        }) as Box<dyn Any>
    })
}

fn written(w: &mut World, id: InstanceId, before: &mut dyn Any) -> Result<(), DomError> {
    if let Some(before) = before.downcast_mut::<Before>()
        && let Some(url) = &before.sound
    {
        before.loaded = audio::sound::show_file(w, id, url.as_deref())?;
    }
    Ok(())
}

fn write_heard(
    lua: &Lua,
    id: InstanceId,
    name: &str,
    before: &dyn Any,
    script: bool,
) -> ApiResult<()> {
    let Some(before) = before.downcast_ref::<Before>() else {
        return Ok(());
    };
    if let Some(url) = &before.loaded {
        audio::sound::fire_loaded(lua, id, url)?;
    }
    if script && let Some(value) = &before.sensor {
        sensors::on_write(lua, id, name, value);
    }
    Ok(())
}

fn note_change(w: &mut World, at: u64) {
    if let Some(change) = w.dom.journal().get(at) {
        w.area[SPACE].procedural_models.note_change(&w.dom, change);
    }
}

fn touches_wiring(w: &World, mut entries: impl Iterator<Item = u64>) -> bool {
    entries.any(|at| {
        (w.dom.journal().get(at)).is_some_and(|change| audio_api::touches_wiring(&w.dom, change))
    })
}

fn passed_unheard(w: &mut World, entries: Range<u64>) {
    if touches_wiring(w, entries) {
        audio_api::reset_wiring(w);
    }
}

fn heard(lua: &Lua, entries: &[Range<u64>]) {
    let changes = with_world(lua, |w| {
        touches_wiring(w, entries.iter().cloned().flatten())
            .then(|| audio_api::take_wiring_changes(w))
    });
    if let Some(changes) = changes {
        audio::audio_api::fire_wiring_changed(lua, changes);
    }
}

fn before_trim(w: &mut World) {
    let space = &mut w.area[SPACE];
    space.navigation.note_changes(&w.dom);
    space.audio.graph.get_mut().note_changes(&w.dom);
}

fn forgotten(w: &mut World, id: InstanceId) {
    let forgotten = w.area[SPACE].world_drags.forget(id);
    for part in forgotten.anchored {
        if w.dom.get(part).is_some() && !w.dom.is_destroyed(part) {
            let _ = w
                .dom
                .set_property_by_name(part, "Anchored", rook_types::Value::Bool(false));
        }
    }
    for part in forgotten.reseat {
        if w.dom.get(part).is_some() && !w.dom.is_destroyed(part) {
            let _ = rook_physics::joints::reseat(&mut w.dom, part);
        }
    }
    for joint in forgotten.joints {
        if w.dom.get(joint).is_some() && !w.dom.is_destroyed(joint) {
            let _ = w
                .dom
                .set_property_by_name(joint, "Enabled", rook_types::Value::Bool(true));
        }
    }
}

pub trait SpaceWorld {
    fn note_audio_graph(&mut self);
}

impl SpaceWorld for World {
    fn note_audio_graph(&mut self) {
        (self.area[SPACE].audio.graph.get_mut()).note_changes(&self.dom);
    }
}
