//! SceneAnalysisService: what this DataModel holds, counted from the DOM
//! and the runtime's own state (docs/behavior/scripting/scene-analysis.md).
//!
//! Every result is a real measurement of this process, never a
//! placeholder count. Memory is what Rook itself keeps for the data
//! (decoded audio, animation clip structures, script code), not Roblox's
//! VM or GPU totals, which an offline script runtime cannot read.

use std::collections::BTreeMap;

use mlua::{Lua, Table};
use rook_dom::{Dom, InstanceId, OPAQUE_CONTENT_PREFIX, OpaqueContent, generated_content_id};
use rook_types::{Material, MeshHost, MeshKind, MeshLook, MeshType, PartShape};

use crate::api::methods::RawMethod;
use crate::api::methods::instances::internal_services;
use crate::api::methods::web::http::resume_next;
use crate::api::scripts::memory_category;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, with_world};
use crate::runtime::world::World;

/// The services `GetInstanceCompositionAsync` scans, in documented order.
const SCANNED_SERVICES: &[&str] = &[
    "Workspace",
    "Players",
    "Lighting",
    "MaterialService",
    "ReplicatedFirst",
    "ReplicatedStorage",
    "ServerScriptService",
    "ServerStorage",
    "StarterGui",
    "StarterPack",
    "StarterPlayer",
    "Teams",
    "SoundService",
    "TextChatService",
];

/// The documented categories and the representative classes of each. The
/// first matching row wins, so the order is the documented one.
const CATEGORIES: &[(&str, &[&str])] = &[
    ("3D Objects", &["BasePart", "Model", "Camera"]),
    (
        "Physics",
        &[
            "Attachment",
            "Constraint",
            "JointInstance",
            "WeldConstraint",
            "ControllerManager",
            "SensorBase",
        ],
    ),
    (
        "UI",
        &[
            "GuiBase",
            "BasePlayerGui",
            "UIBase",
            "ProximityPrompt",
            "ClickDetector",
            "TextChannel",
        ],
    ),
    ("Lights", &["Light"]),
    (
        "PostProcessing",
        &["PostEffect", "Highlight", "Atmosphere", "Sky", "Clouds"],
    ),
    (
        "Scripts",
        &[
            "LuaSourceContainer",
            "BindableEvent",
            "RemoteEvent",
            "RemoteFunction",
        ],
    ),
    (
        "Audio",
        &[
            "Sound",
            "SoundEffect",
            "AudioPlayer",
            "Wire",
            "SoundGroup",
            "AudioEmitter",
        ],
    ),
    (
        "Animation",
        &[
            "Animator",
            "AnimationController",
            "Animation",
            "KeyframeSequence",
            "IKControl",
        ],
    ),
    ("Values", &["ValueBase"]),
    (
        "Character",
        &[
            "CharacterAppearance",
            "Humanoid",
            "HumanoidDescription",
            "BaseWrap",
            "FaceControls",
        ],
    ),
    (
        "Textures",
        &["FaceInstance", "SurfaceAppearance", "MaterialVariant"],
    ),
    ("Meshes", &["DataModelMesh"]),
    (
        "Particles",
        &["ParticleEmitter", "Fire", "Trail", "Beam", "Explosion"],
    ),
    ("Services & Storage", &["Player", "Folder", "Configuration"]),
    (
        "Misc",
        &[
            "Tool",
            "Backpack",
            "Team",
            "ForceField",
            "PathfindingModifier",
            "PackageLink",
            "HapticEffect",
        ],
    ),
];

fn entry(lua: &Lua, name: &str, size: u64) -> ApiResult<Table> {
    let table = lua.create_table()?;
    table.set("Name", name)?;
    table.set("Size", size)?;
    Ok(table)
}

fn branch(lua: &Lua, name: &str, size: u64, children: Vec<Table>) -> ApiResult<Table> {
    let table = entry(lua, name, size)?;
    table.set("Children", lua.create_sequence_from(children)?)?;
    Ok(table)
}

fn category(dom: &Dom, id: InstanceId) -> &'static str {
    CATEGORIES
        .iter()
        .find(|(_, classes)| classes.iter().any(|class| dom.is_a(id, class)))
        .map_or("Unclassified", |(name, _)| *name)
}

fn get_instance_composition(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let (total, counts) = with_world(lua, |w| {
        let mut total = 0u64;
        let mut counts: BTreeMap<&'static str, BTreeMap<String, u64>> = BTreeMap::new();
        for service in SCANNED_SERVICES {
            let Some(id) = w.dom.find_service(service) else {
                continue;
            };
            for descendant in w.dom.descendants(id) {
                total += 1;
                let category = category(&w.dom, descendant);
                *counts
                    .entry(category)
                    .or_default()
                    .entry(w.dom.class_name(descendant).to_owned())
                    .or_default() += 1;
            }
        }
        (total, counts)
    });

    let mut children = Vec::new();
    let ordered = CATEGORIES
        .iter()
        .map(|(name, _)| *name)
        .chain(std::iter::once("Unclassified"));
    for name in ordered {
        let Some(classes) = counts.get(name) else {
            continue;
        };
        let mut entries = Vec::new();
        for (class, count) in classes {
            entries.push(entry(lua, class, *count)?);
        }
        children.push(branch(lua, name, classes.values().sum(), entries)?);
    }
    Outcome::ret(lua, branch(lua, "InstanceComposition", total, children)?)
}

fn script_code_bytes(w: &World, id: InstanceId) -> u64 {
    if let Some(compiled) = w.bytecode.get(&id) {
        return compiled.code.len() as u64;
    }
    w.dom
        .string_property(id, "Source")
        .map_or(0, |source| source.len() as u64)
}

type ScriptPaths = Vec<(String, u64)>;

fn get_script_memory(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    lua.gc_collect()?;
    let dump = lua.heap_dump().ok();
    let heap = dump
        .as_ref()
        .map(|dump| dump.size_by_category())
        .unwrap_or_default();
    let services = with_world(lua, |w| {
        let mut services: BTreeMap<String, (ScriptPaths, ScriptPaths)> = BTreeMap::new();
        let root = w.dom.root();
        let shown = w
            .dom
            .children(root)
            .iter()
            .filter(|&&service| !internal_services::concealed(lua, w, service));
        for id in shown.flat_map(|&service| w.dom.descendants(service)) {
            if !w.ran.contains(&id) || !w.dom.is_a(id, "LuaSourceContainer") {
                continue;
            }
            let path = w.dom.full_name(id);
            let service = path.split('.').next().unwrap_or(&path).to_owned();
            let code = script_code_bytes(w, id);
            if code == 0 {
                continue;
            }
            let bytes = code + heap.get(memory_category(id).as_str()).copied().unwrap_or(0);
            let groups = services.entry(service).or_default();
            if w.dom.is_a(id, "ModuleScript") {
                groups.0.push((path, bytes));
            } else {
                groups.1.push((path, bytes));
            }
        }
        for groups in services.values_mut() {
            groups.0.sort();
            groups.1.sort();
        }
        services
    });

    let mut total = 0u64;
    let mut children = Vec::new();
    for (service, (modules, scripts)) in services {
        let mut groups = Vec::new();
        let mut service_size = 0u64;
        for (name, entries) in [("ModuleScripts", modules), ("Scripts", scripts)] {
            if entries.is_empty() {
                continue;
            }
            let mut leaves = Vec::new();
            let mut size = 0u64;
            for (path, bytes) in entries {
                size += bytes;
                leaves.push(entry(lua, &path, bytes)?);
            }
            service_size += size;
            groups.push(branch(lua, name, size, leaves)?);
        }
        total += service_size;
        children.push(branch(lua, &service, service_size, groups)?);
    }
    resume_next(lua, branch(lua, "ScriptMemory", total, children)?)
}

pub(crate) struct AnimationClipReport {
    pub(crate) name: String,
    pub(crate) size: u64,
    pub(crate) owners: Vec<(String, &'static str)>,
    pub(crate) in_model: bool,
}

fn owner_entry(lua: &Lua, name: &str, class: &str) -> ApiResult<Table> {
    let table = lua.create_table()?;
    table.set("Name", name)?;
    table.set("ClassName", class)?;
    Ok(table)
}

fn clip_entry(lua: &Lua, report: &AnimationClipReport) -> ApiResult<Table> {
    let table = entry(lua, &report.name, report.size)?;
    table.set("AssetId", report.name.as_str())?;
    let mut owners = Vec::new();
    for (name, class) in &report.owners {
        owners.push(owner_entry(lua, name, class)?);
    }
    table.set("Owners", lua.create_sequence_from(owners)?)?;
    Ok(table)
}

fn get_animation_memory(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let reports = with_world(lua, |w| {
        (crate::runtime::area::current().animation_memory)(w)
    });

    let mut total = 0u64;
    let mut loose_size = 0u64;
    let mut children = Vec::new();
    let mut loose = Vec::new();
    for report in reports {
        total += report.size;
        if report.in_model {
            children.push(clip_entry(lua, &report)?);
        } else {
            loose_size += report.size;
            loose.push(clip_entry(lua, &report)?);
        }
    }
    if !loose.is_empty() {
        children.push(branch(lua, "Not In DataModel", loose_size, loose)?);
    }
    Outcome::ret(lua, branch(lua, "AnimationMemory", total, children)?)
}

fn audio_asset(w: &World, id: InstanceId) -> Option<String> {
    w.dom
        .content_property(id, "AudioContent")
        .or_else(|| w.dom.content_property(id, "SoundId"))
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

struct AudioOwner {
    path: String,
    class: String,
    parent: String,
}

fn get_audio_memory(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let assets = with_world(lua, |w| {
        let mut assets: BTreeMap<String, (u64, Vec<AudioOwner>)> = BTreeMap::new();
        for (&id, audio) in &w.audio.waveforms {
            let Some(asset) = audio_asset(w, id) else {
                continue;
            };
            let owner = AudioOwner {
                path: w.dom.full_name(id),
                class: w.dom.class_name(id).to_owned(),
                parent: w
                    .dom
                    .parent(id)
                    .map(|parent| w.dom.full_name(parent))
                    .unwrap_or_default(),
            };
            assets
                .entry(asset)
                .or_insert_with(|| (audio.byte_len() as u64, Vec::new()))
                .1
                .push(owner);
        }
        assets
    });

    let mut total = 0u64;
    let mut flat: BTreeMap<String, Vec<(String, u64, String)>> = BTreeMap::new();
    let mut shared = Vec::new();
    for (asset, (size, owners)) in assets {
        total += size;
        if owners.len() == 1 {
            let owner = &owners[0];
            flat.entry(owner.parent.clone())
                .or_default()
                .push((owner.path.clone(), size, asset));
        } else {
            shared.push((asset, size, owners));
        }
    }

    let mut children = Vec::new();
    for (parent, entries) in flat {
        if entries.len() == 1 {
            let (path, size, asset) = &entries[0];
            let table = entry(lua, path, *size)?;
            table.set("AssetId", asset.as_str())?;
            children.push(table);
        } else {
            let mut leaves = Vec::new();
            let mut size = 0u64;
            for (path, bytes, asset) in entries {
                size += bytes;
                let table = entry(lua, &path, bytes)?;
                table.set("AssetId", asset)?;
                leaves.push(table);
            }
            children.push(branch(lua, &parent, size, leaves)?);
        }
    }
    for (asset, size, owners) in shared {
        let table = entry(lua, &asset, size)?;
        table.set("AssetId", asset.as_str())?;
        let mut entries = Vec::new();
        for owner in owners {
            entries.push(owner_entry(lua, &owner.path, &owner.class)?);
        }
        table.set("Owners", lua.create_sequence_from(entries)?)?;
        children.push(table);
    }
    Outcome::ret(lua, branch(lua, "AudioMemory", total, children)?)
}

fn get_unparented_instances(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let counts = with_world(lua, |w| {
        let root = w.dom.root();
        let mut counts: BTreeMap<String, u64> = BTreeMap::new();
        for id in w.dom.ids() {
            if id == root || w.dom.parent(id).is_some() || w.dom.is_destroyed(id) {
                continue;
            }
            *counts.entry(w.dom.class_name(id).to_owned()).or_default() += 1;
        }
        counts
    });
    let total: u64 = counts.values().sum();
    let mut children = Vec::new();
    if total > 0 {
        let mut classes = Vec::new();
        for (class, count) in counts {
            classes.push(entry(lua, &class, count)?);
        }
        children.push(branch(lua, "(unknown)", total, classes)?);
    }
    Outcome::ret(lua, branch(lua, "UnparentedInstances", total, children)?)
}

const TRIANGLE_PASSES: [&str; 14] = [
    "Opaque",
    "Transparent",
    "Terrain",
    "Grass",
    "UI",
    "Decal",
    "Cloud",
    "GenericPostProcess",
    "SSAO",
    "DOF",
    "Particles",
    "Sky",
    "Shadows",
    "Undefined",
];

const MESH_GRID: u64 = 6;
const HEAD_SEGMENTS: u64 = 36;
const HEAD_EDGE_STEPS: u64 = 4;
const HEAD_TRIANGLES: u64 = HEAD_SEGMENTS * ((2 * (1 + HEAD_EDGE_STEPS) - 1) * 2 + 2);

fn sizes_table(lua: &Lua, triangles: u64, drawcalls: u64) -> ApiResult<Table> {
    let sizes = lua.create_table()?;
    sizes.set("Triangles", triangles)?;
    sizes.set("Drawcalls", drawcalls)?;
    Ok(sizes)
}

fn shape_triangles(shape: PartShape) -> u64 {
    match shape {
        PartShape::Block | PartShape::Wedge | PartShape::CornerWedge => {
            shape.faces().map_or(0, |faces| {
                faces
                    .iter()
                    .map(|face| face.len().saturating_sub(2) as u64)
                    .sum()
            })
        }
        PartShape::Ball => 6 * MESH_GRID * MESH_GRID * 2,
        PartShape::Cylinder => 4 * MESH_GRID * 2 + 2 * (4 * MESH_GRID - 2),
    }
}

fn content_uri(dom: &Dom, id: InstanceId, names: &[&str]) -> Option<String> {
    names
        .iter()
        .find_map(|name| dom.content_property(id, name).filter(|uri| !uri.is_empty()))
}

fn part_mesh(dom: &Dom, id: InstanceId) -> Option<(MeshKind, InstanceId)> {
    dom.children(id).iter().rev().find_map(|&child| {
        let mesh_type = dom
            .enum_property(child, "MeshType")
            .and_then(MeshType::from_u32);
        let mesh_id = content_uri(dom, child, &["MeshContent", "MeshID"]).unwrap_or_default();
        MeshKind::of(dom.class_name(child), mesh_type, &mesh_id).map(|kind| (kind, child))
    })
}

fn editable_mesh_triangles(
    dom: &Dom,
    mesh_id: InstanceId,
    cache: &mut BTreeMap<InstanceId, u64>,
) -> Option<u64> {
    if let Some(&triangles) = cache.get(&mesh_id) {
        return Some(triangles);
    }
    if !dom.ids().any(|live| live == mesh_id) {
        return None;
    }
    if dom.is_destroyed(mesh_id) || !dom.is_a(mesh_id, "EditableMesh") {
        return None;
    }
    let triangles = dom.editable_mesh(mesh_id)?.triangles().len() as u64;
    cache.insert(mesh_id, triangles);
    Some(triangles)
}

fn opaque_mesh_triangles(dom: &Dom, uri: &str) -> Option<u64> {
    let id = uri
        .strip_prefix(OPAQUE_CONTENT_PREFIX)?
        .parse::<u64>()
        .ok()?;
    match dom.opaque_content(id)? {
        OpaqueContent::Mesh(mesh) => Some(mesh.triangles().len() as u64),
        OpaqueContent::Image(_) => None,
    }
}

fn look_triangles(look: MeshLook) -> Option<u64> {
    match look {
        MeshLook::Shape { shape, .. } => Some(shape_triangles(shape)),
        MeshLook::Head { .. } => Some(HEAD_TRIANGLES),
        MeshLook::File { .. } | MeshLook::Nothing | MeshLook::PartShape => None,
    }
}

fn part_local_triangles(
    dom: &Dom,
    id: InstanceId,
    cache: &mut BTreeMap<InstanceId, u64>,
) -> Option<u64> {
    let class = dom.class_name(id);
    if class == "MeshPart" {
        if let Some(mesh_id) = dom.content_object_property_any(id, &["MeshContent", "MeshID"]) {
            return editable_mesh_triangles(dom, mesh_id, cache);
        }
        return match content_uri(dom, id, &["MeshContent", "MeshID"]) {
            None => Some(shape_triangles(PartShape::Block)),
            Some(uri) if uri.starts_with(OPAQUE_CONTENT_PREFIX) => opaque_mesh_triangles(dom, &uri),
            Some(uri) if generated_content_id(&uri).is_some() => {
                let mesh = dom.generated_mesh(generated_content_id(&uri)?)?;
                Some(mesh.triangles().len() as u64)
            }
            Some(_) => None,
        };
    }
    if let Some((kind, mesh_id)) = part_mesh(dom, id) {
        let look = if dom.is_a(id, "PartOperation") {
            kind.look_on(MeshHost::Union, glam::Vec3::ONE, glam::Vec3::ONE)
        } else {
            let scale = dom
                .vector3_property(mesh_id, "Scale")
                .unwrap_or(glam::Vec3::ONE);
            Some(kind.look(glam::Vec3::ONE, scale))
        };
        return look.and_then(look_triangles);
    }
    if dom.is_a(id, "PartOperation") || class == "TrussPart" {
        return None;
    }
    Some(shape_triangles(rook_physics::part_shape(dom, id)))
}

fn part_pass(w: &World, id: InstanceId) -> Option<&'static str> {
    let transparency = w.dom.float_property(id, "Transparency").unwrap_or(0.0);
    if transparency >= 1.0 {
        return None;
    }
    let material = Material::of_part(w.dom.enum_property(id, "Material"));
    if transparency > 0.0 || matches!(material, Material::ForceField | Material::Water) {
        Some("Transparent")
    } else {
        Some("Opaque")
    }
}

fn main_viewport_parts(dom: &Dom) -> Vec<InstanceId> {
    let Some(workspace) = dom.find_service("Workspace") else {
        return Vec::new();
    };
    let mut parts = Vec::new();
    let mut stack: Vec<InstanceId> = dom.children(workspace).iter().rev().copied().collect();
    while let Some(id) = stack.pop() {
        let class = dom.class_name(id);
        if class == "WorldModel" || class == "ViewportFrame" {
            continue;
        }
        if class != "Terrain" && dom.is_a(id, "BasePart") {
            parts.push(id);
        }
        stack.extend(dom.children(id).iter().rev());
    }
    parts
}

fn get_triangle_composition(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let measured = with_world(lua, |w| {
        let mut cache = BTreeMap::new();
        let mut measured = Vec::new();
        for id in main_viewport_parts(&w.dom) {
            let Some(pass) = part_pass(w, id) else {
                continue;
            };
            let Some(triangles) = part_local_triangles(&w.dom, id, &mut cache) else {
                continue;
            };
            if triangles == 0 {
                continue;
            }
            measured.push((pass, triangles));
        }
        measured
    });

    let mut pass_counts: BTreeMap<&'static str, (u64, u64)> = BTreeMap::new();
    let mut total_triangles = 0u64;
    let mut total_drawcalls = 0u64;
    for (pass, triangles) in measured {
        let counts = pass_counts.entry(pass).or_default();
        counts.0 += triangles;
        counts.1 += 1;
        total_triangles += triangles;
        total_drawcalls += 1;
    }

    let mut children = Vec::new();
    for pass in TRIANGLE_PASSES {
        let Some(&(triangles, drawcalls)) = pass_counts.get(pass) else {
            continue;
        };
        let table = lua.create_table()?;
        table.set("Name", pass)?;
        table.set("Sizes", sizes_table(lua, triangles, drawcalls)?)?;
        children.push(table);
    }
    let root = lua.create_table()?;
    root.set("Name", "TriangleComposition")?;
    root.set("Sizes", sizes_table(lua, total_triangles, total_drawcalls)?)?;
    root.set("Children", lua.create_sequence_from(children)?)?;
    Outcome::ret(lua, root)
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("SceneAnalysisService", "GetAnimationMemoryAsync") => get_animation_memory,
        ("SceneAnalysisService", "GetAudioMemoryAsync") => get_audio_memory,
        ("SceneAnalysisService", "GetInstanceCompositionAsync") => get_instance_composition,
        ("SceneAnalysisService", "GetScriptMemoryAsync") => get_script_memory,
        ("SceneAnalysisService", "GetTriangleCompositionAsync") => get_triangle_composition,
        ("SceneAnalysisService", "GetUnparentedInstancesAsync") => get_unparented_instances,
        _ => return None,
    })
}
