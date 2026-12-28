//! AssetService's local, offline members: EditableMesh and EditableImage
//! creation, opaque DataModel content, MeshParts, Decals and
//! SurfaceAppearances, and clear errors for the web-backed calls.
//! See `docs/behavior/meshes/asset-service.md`.

use crate::api::methods::wrap_files::wait_for_uris;
use crate::api::methods::{dict_arg, live_instance, raw_key, tuple};
use mlua::{IntoLua, Lua, Table, Value as LuaValue};
use rbx_types::ContentType;
use rook_dom::{
    EditableImage, EditableMesh, InstanceId, MAX_IMAGE_DIMENSION, OPAQUE_CONTENT_PREFIX,
    OpaqueContent,
};
use rook_reflection::database;
use rook_types::{Content, Value};

use super::physics::mesh_part;
use super::{RawMethod, mutate, ret_instance};
use crate::runtime::ctx::args::{Args, borrow_clone, cast_error, number_of};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::world::MessageType;
use crate::types::content::object_id;
use crate::types::{LContent, LVector2};

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    if owner != "AssetService" {
        return None;
    }
    Some(match name {
        "ComposeDecalAsync" => compose_decal_async,
        "CreateAssetAsync" => offline_create_asset,
        "CreateAssetVersionAsync" => create_asset_version_async,
        "CreateDataModelContentAsync" => create_data_model_content_async,
        "CreateDecalAsync" => create_decal_async,
        "CreateEditableImage" => create_editable_image,
        "CreateEditableImageAsync" => create_editable_image_async,
        "CreateEditableMesh" => create_editable_mesh,
        "CreateEditableMeshAsync" => create_editable_mesh_async,
        "CreatePlatformContentAsync" => create_platform_content_async,
        "GetComposedDecalLayers" => get_composed_decal_layers,
        "CreateMeshPartAsync" => create_mesh_part_async,
        "CreatePlaceAsync" => create_place_async,
        "CreatePlaceInPlayerInventoryAsync" => create_place_in_inventory,
        "CreateSurfaceAppearanceAsync" => create_surface_appearance_async,
        "GetAssetIdsForPackage" | "GetAssetIdsForPackageAsync" => get_asset_ids_for_package,
        "GetAudioMetadataAsync" => get_audio_metadata_async,
        "GetBundleDetailsAsync" => get_bundle_details_async,
        "GetCreatorAssetID" => get_creator_asset_id,
        "GetGamePlacesAsync" => get_game_places_async,
        "LoadAssetAsync" => load_asset_async,
        "PromptCreatePlatformContentAsync" => prompt_create_platform_content_async,
        "PromptImportAnimationClipFromVideoAsync" => prompt_import_animation_clip_from_video_async,
        "SavePlaceAsync" => save_place_async,
        "SearchAudio" | "SearchAudioAsync" => search_audio,
        _ => return None,
    })
}

fn offline(name: &str) -> ScriptError {
    ScriptError(format!(
        "AssetService:{name} requires Roblox web services and is not available offline"
    ))
}

fn content_arg(a: &Args, i: usize) -> ApiResult<LContent> {
    a.userdata::<LContent>(i, "Content")
}

fn options_arg(a: &Args, i: usize) -> ApiResult<Option<Table>> {
    match a.get(i) {
        LuaValue::Nil => Ok(None),
        LuaValue::Table(t) => Ok(Some(t.clone())),
        _ => Err(a.cast_error(i, "Dictionary")),
    }
}

fn bool_option(t: &Table, key: &str, default: bool) -> ApiResult<bool> {
    match raw_key(t, key)? {
        LuaValue::Nil => Ok(default),
        LuaValue::Boolean(b) => Ok(b),
        v => Err(cast_error(&v, "bool")),
    }
}

fn vector2_value(v: &LuaValue) -> ApiResult<glam::Vec2> {
    match v {
        LuaValue::UserData(u) => borrow_clone::<LVector2>(u)
            .map(|v| v.0.0)
            .ok_or_else(|| cast_error(v, "Vector2")),
        LuaValue::Vector(vec) => Ok(glam::Vec2::new(vec.x(), vec.y())),
        _ => Err(cast_error(v, "Vector2")),
    }
}

fn enum_value_from(lua: &Lua, v: &LuaValue, enum_name: &str) -> ApiResult<u32> {
    let e = database()
        .enum_by_name(enum_name)
        .ok_or_else(|| ScriptError(format!("Unknown enum {enum_name}")))?;
    crate::types::enums::coerce(lua, v, e.id).map_err(ScriptError)
}

fn default_enum(enum_name: &str, item: &str) -> ApiResult<u32> {
    database()
        .enum_by_name(enum_name)
        .and_then(|e| e.item_value(item))
        .ok_or_else(|| ScriptError(format!("Unknown enum item {enum_name}.{item}")))
}

fn option_enum(
    lua: &Lua,
    opts: Option<&Table>,
    key: &str,
    enum_name: &str,
    default_item: &str,
) -> ApiResult<u32> {
    let Some(t) = opts else {
        return default_enum(enum_name, default_item);
    };
    let value = raw_key(t, key)?;
    if value.is_nil() {
        default_enum(enum_name, default_item)
    } else {
        enum_value_from(lua, &value, enum_name)
    }
}

fn opaque_id(uri: &str) -> Option<u64> {
    uri.strip_prefix(OPAQUE_CONTENT_PREFIX)?.parse().ok()
}

fn opaque_content(id: u64) -> LContent {
    LContent(Content::from_uri(format!("{OPAQUE_CONTENT_PREFIX}{id}")))
}

fn require_class(lua: &Lua, a: &Args, i: usize, class: &str) -> ApiResult<InstanceId> {
    let id = a
        .object(i)?
        .ok_or_else(|| ScriptError("Unable to cast value to Object".into()))?;
    if !live_instance(lua, id, class) {
        return Err(ScriptError(format!(
            "Parameter {} must be {}",
            i + 1,
            class
        )));
    }
    Ok(id)
}

fn mesh_from_content(lua: &Lua, content: &LContent) -> ApiResult<EditableMesh> {
    if let Some(uri) = content.0.as_uri() {
        if let Some(id) = opaque_id(uri) {
            return with_world(lua, |w| match w.dom.opaque_content(id) {
                Some(OpaqueContent::Mesh(mesh)) => Ok(mesh.as_ref().clone()),
                Some(OpaqueContent::Image(_)) => Err(ScriptError(
                    "Content holds an EditableImage, not an EditableMesh".into(),
                )),
                None => Err(ScriptError(
                    "Opaque content is not held by this DataModel".into(),
                )),
            });
        }
        return with_world(lua, |w| w.dom.asset_mesh(uri).cloned()).ok_or_else(|| {
            ScriptError(format!(
                "AssetService cannot load mesh content \"{uri}\" offline"
            ))
        });
    }
    if let Some(reference) = content.0.as_object() {
        return with_world(lua, |w| {
            let id = object_id(&reference).ok_or_else(|| {
                ScriptError("Content object does not name a live EditableMesh".into())
            })?;
            if w.dom.get(id).is_none() || w.dom.is_destroyed(id) || !w.dom.is_a(id, "EditableMesh")
            {
                return Err(ScriptError(
                    "Content object does not name a live EditableMesh".into(),
                ));
            }
            w.dom
                .editable_mesh(id)
                .cloned()
                .ok_or_else(|| ScriptError("EditableMesh has been destroyed".into()))
        });
    }
    Err(ScriptError("Content has no mesh to copy".into()))
}

fn image_from_content(lua: &Lua, content: &LContent) -> ApiResult<EditableImage> {
    if let Some(uri) = content.0.as_uri() {
        if let Some(id) = opaque_id(uri) {
            return with_world(lua, |w| match w.dom.opaque_content(id) {
                Some(OpaqueContent::Image(image)) => Ok(image.clone()),
                Some(OpaqueContent::Mesh(_)) => Err(ScriptError(
                    "Content holds an EditableMesh, not an EditableImage".into(),
                )),
                None => Err(ScriptError(
                    "Opaque content is not held by this DataModel".into(),
                )),
            });
        }
        return Err(ScriptError(format!(
            "AssetService cannot load image content \"{uri}\" offline"
        )));
    }
    if let Some(reference) = content.0.as_object() {
        return with_world(lua, |w| {
            let id = object_id(&reference).ok_or_else(|| {
                ScriptError("Content object does not name a live EditableImage".into())
            })?;
            if w.dom.get(id).is_none() || w.dom.is_destroyed(id) || !w.dom.is_a(id, "EditableImage")
            {
                return Err(ScriptError(
                    "AssetService:CreateEditableImageAsync: Object is expected to be an EditableImage"
                        .into(),
                ));
            }
            w.dom
                .editable_image(id)
                .cloned()
                .ok_or_else(|| ScriptError("EditableImage has been destroyed".into()))
        });
    }
    Err(ScriptError("Failed to load texture".into()))
}

fn is_image_content(lua: &Lua, content: &LContent) -> bool {
    if let Some(uri) = content.0.as_uri() {
        return opaque_id(uri).is_some_and(|id| {
            with_world(lua, |w| {
                matches!(w.dom.opaque_content(id), Some(OpaqueContent::Image(_)))
            })
        });
    }
    if let Some(reference) = content.0.as_object()
        && let Some(id) = object_id(&reference)
    {
        return live_instance(lua, id, "EditableImage");
    }
    false
}

fn validate_content_value(v: &LuaValue) -> ApiResult<LContent> {
    match v {
        LuaValue::UserData(u) => {
            borrow_clone::<LContent>(u).ok_or_else(|| cast_error(v, "Content"))
        }
        _ => Err(cast_error(v, "Content")),
    }
}

fn non_empty_content(content: &LContent) -> bool {
    !matches!(content.0.value(), ContentType::None)
}

fn is_content_uri(content: &LContent) -> bool {
    matches!(content.0.value(), ContentType::Uri(_))
        && !content
            .0
            .as_uri()
            .is_some_and(|uri| uri.starts_with(OPAQUE_CONTENT_PREFIX))
}

const CLIENT_EDITABLE_BUDGET: u64 = 80 << 20;
const EDITABLE_MESH_BYTES: u64 = 10_480_000;

fn over_client_budget(lua: &Lua, added: u64) -> bool {
    with_world(lua, |w| {
        w.is_client
            && w.dom.editable_image_bytes()
                + w.dom.editable_mesh_count() as u64 * EDITABLE_MESH_BYTES
                + added
                > CLIENT_EDITABLE_BUDGET
    })
}

fn create_editable_mesh(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let _ = options_arg(a, 0)?;
    if over_client_budget(lua, EDITABLE_MESH_BYTES) {
        return ret_instance(lua, None);
    }
    let id = mutate(lua, |w| {
        let id = w.dom.create_by_name("EditableMesh")?;
        w.dom.editable_mesh_mut(id)?;
        Ok(id)
    })?;
    ret_instance(lua, Some(id))
}

fn wait_for_mesh_file(
    lua: &Lua,
    this: InstanceId,
    method: &str,
    args: &Args,
    content: &LContent,
) -> ApiResult<Option<Outcome>> {
    let uris: Vec<String> = content
        .0
        .as_uri()
        .filter(|uri| uri.starts_with("rbxasset://"))
        .map(str::to_owned)
        .into_iter()
        .collect();
    wait_for_uris(lua, this, method, args, &uris)
}

fn create_editable_mesh_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let content = content_arg(a, 0)?;
    let fixed = match options_arg(a, 1)? {
        Some(t) => bool_option(&t, "FixedSize", true)?,
        None => true,
    };
    if let Some(wait) = wait_for_mesh_file(lua, this, "CreateEditableMeshAsync", a, &content)? {
        return Ok(wait);
    }
    let source = mesh_from_content(lua, &content)?;
    let copy = source.copy_with_fixed_size(fixed);
    let id = mutate(lua, |w| {
        let id = w.dom.create_by_name("EditableMesh")?;
        *w.dom.editable_mesh_mut(id)? = copy;
        Ok(id)
    })?;
    ret_instance(lua, Some(id))
}

fn image_size(options: Option<&Table>) -> ApiResult<(u32, u32)> {
    let mut width = rook_dom::DEFAULT_IMAGE_DIMENSION;
    let mut height = rook_dom::DEFAULT_IMAGE_DIMENSION;
    if let Some(t) = options {
        let size = raw_key(t, "Size")?;
        if !size.is_nil() {
            let v = vector2_value(&size)?;
            let valid = |n: f32| {
                n.is_finite() && n.round() >= 1.0 && n.round() <= MAX_IMAGE_DIMENSION as f32
            };
            if !valid(v.x) || !valid(v.y) {
                return Err(ScriptError(format!(
                    "Invalid EditableImage Size: width and height must be between 1 and {MAX_IMAGE_DIMENSION} pixels"
                )));
            }
            width = v.x.round() as u32;
            height = v.y.round() as u32;
        }
    }
    Ok((width, height))
}

fn create_editable_image(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let options = options_arg(a, 0)?;
    let (width, height) = image_size(options.as_ref())?;
    if over_client_budget(lua, u64::from(width) * u64::from(height) * 4) {
        return ret_instance(lua, None);
    }
    let image = EditableImage::blank(width, height).map_err(|e| ScriptError(e.to_string()))?;
    let id = mutate(lua, |w| {
        let id = w.dom.create_by_name("EditableImage")?;
        *w.dom.editable_image_mut(id)? = image;
        Ok(id)
    })?;
    ret_instance(lua, Some(id))
}

fn create_editable_image_async(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let content = content_arg(a, 0)?;
    let _ = options_arg(a, 1)?;
    let image = image_from_content(lua, &content)?;
    let id = mutate(lua, |w| {
        let id = w.dom.create_by_name("EditableImage")?;
        *w.dom.editable_image_mut(id)? = image;
        Ok(id)
    })?;
    ret_instance(lua, Some(id))
}

fn valid_mesh_content(lua: &Lua, content: &LContent) -> ApiResult<()> {
    if let Some(uri) = content.0.as_uri() {
        if let Some(id) = opaque_id(uri) {
            return with_world(lua, |w| match w.dom.opaque_content(id) {
                Some(OpaqueContent::Mesh(_)) => Ok(()),
                Some(OpaqueContent::Image(_)) => Err(ScriptError(
                    "Mesh content must reference an EditableMesh".into(),
                )),
                None => Err(ScriptError(
                    "Opaque content is not held by this DataModel".into(),
                )),
            });
        }
        if uri.is_empty() {
            return Err(ScriptError("Mesh content must not be empty".into()));
        }
        return Ok(());
    }
    if let Some(reference) = content.0.as_object() {
        let id = object_id(&reference)
            .ok_or_else(|| ScriptError("Mesh content must reference an EditableMesh".into()))?;
        if with_world(lua, |w| {
            w.dom.get(id).is_some() && w.dom.is_destroyed(id) && w.dom.is_a(id, "EditableMesh")
        }) {
            return Err(faceless_mesh());
        }
        if !live_instance(lua, id, "EditableMesh") {
            return Err(ScriptError(
                "Mesh content must reference an EditableMesh".into(),
            ));
        }
        return Ok(());
    }
    Err(ScriptError("Mesh content must not be empty".into()))
}

fn faceless_mesh() -> ScriptError {
    ScriptError(
        "Invalid mesh. Cannot create a MeshPart from an empty mesh. Mesh has no faces.".into(),
    )
}

fn create_mesh_part_async(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let content = content_arg(a, 0)?;
    let options = options_arg(a, 1)?;
    valid_mesh_content(lua, &content)?;
    if let Some(wait) = wait_for_mesh_file(lua, this, "CreateMeshPartAsync", a, &content)? {
        return Ok(wait);
    }
    let lost = content
        .0
        .as_uri()
        .is_some_and(|uri| with_world(lua, |w| w.content.lost_mesh(uri)));
    if lost {
        return Err(ScriptError("Failed to load mesh asset.".into()));
    }
    let collision = option_enum(
        lua,
        options.as_ref(),
        "CollisionFidelity",
        "CollisionFidelity",
        "Default",
    )?;
    let render = option_enum(
        lua,
        options.as_ref(),
        "RenderFidelity",
        "RenderFidelity",
        "Automatic",
    )?;
    let fluid = option_enum(
        lua,
        options.as_ref(),
        "FluidFidelity",
        "FluidFidelity",
        "Automatic",
    )?;
    let fidelities = mesh_part::Fidelities {
        collision,
        render,
        fluid: Some(fluid),
    };
    let faceless = with_world(lua, |w| {
        mesh_part::runtime_mesh(&w.dom, &content.0)
            .is_some_and(|mesh| mesh.face_ids().next().is_none())
    });
    if faceless {
        return Err(faceless_mesh());
    }
    let id = mutate(lua, |w| mesh_part::create(w, content.0, &fidelities))?;
    ret_instance(lua, Some(id))
}

fn create_data_model_content_async(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let content = content_arg(a, 0)?;
    let _ = options_arg(a, 1)?;
    let unsupported = || {
        ScriptError(
            "The input content type is not supported by AssetService::CreateDataModelContentAsync yet!"
                .into(),
        )
    };
    let snapshot = if let Some(reference) = content.0.as_object() {
        let id = object_id(&reference).ok_or_else(|| {
            ScriptError("Content must hold an EditableMesh or EditableImage".into())
        })?;
        with_world(lua, |w| {
            if w.dom.get(id).is_none() || w.dom.is_destroyed(id) {
                return Err(ScriptError("Content object no longer exists".into()));
            }
            if w.dom.is_a(id, "EditableMesh") {
                return w
                    .dom
                    .editable_mesh(id)
                    .cloned()
                    .map(|mesh| OpaqueContent::Mesh(Box::new(mesh)))
                    .ok_or_else(|| ScriptError("EditableMesh has been destroyed".into()));
            }
            if w.dom.is_a(id, "EditableImage") {
                return w
                    .dom
                    .editable_image(id)
                    .cloned()
                    .map(OpaqueContent::Image)
                    .ok_or_else(|| ScriptError("EditableImage has been destroyed".into()));
            }
            Err(ScriptError(
                "Content must hold an EditableMesh or EditableImage".into(),
            ))
        })?
    } else {
        return Err(unsupported());
    };
    let opaque = mutate(lua, |w| Ok(w.dom.store_opaque_content(snapshot)))?;
    let success = crate::types::enums::enum_item(lua, "CreateContentResult", 1)?;
    let result = opaque_content(opaque).into_lua(lua)?;
    tuple([success, result])
}

fn create_decal_async(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let content = dict_arg(a, 0)?;
    let mut maps: Vec<(&'static str, LContent)> = Vec::new();
    let mut warnings = Vec::new();
    for pair in content.pairs::<LuaValue, LuaValue>() {
        let (key, value) = pair.map_err(|e| ScriptError(e.to_string()))?;
        let LuaValue::String(key) = &key else {
            return Err(cast_error(&key, "string"));
        };
        let name = key.to_string_lossy();
        let property = match name.as_str() {
            "TextureContent" => "TextureContent",
            "NormalMapContent" => "NormalMapContent",
            "MetalnessMapContent" => "MetalnessMapContent",
            "RoughnessMapContent" => "RoughnessMapContent",
            _ => {
                warnings.push(format!(
                    "AssetService:CreateDecalAsync ignored unsupported content key {name}"
                ));
                continue;
            }
        };
        let parsed = validate_content_value(&value)?;
        if !is_image_content(lua, &parsed) {
            return Err(ScriptError(format!(
                "Content for {property} must contain an EditableImage"
            )));
        }
        maps.push((property, parsed));
    }
    if maps.is_empty() {
        return Err(ScriptError(
            "CreateDecalAsync requires at least one supported map Content".into(),
        ));
    }
    let id = mutate(lua, |w| {
        let id = w.dom.create_by_name("Decal")?;
        for (property, map) in &maps {
            w.dom
                .set_property_by_name(id, property, Value::Content(map.0.clone()))?;
        }
        Ok(id)
    })?;
    if !warnings.is_empty() {
        with_world(lua, |w| {
            for warning in warnings {
                w.push_log(MessageType::Warning, warning);
            }
        });
    }
    ret_instance(lua, Some(id))
}

fn compose_decal_async(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let decal = require_class(lua, a, 0, "Decal")?;
    let layers = dict_arg(a, 1)?;
    let entries = {
        let len = layers.raw_len();
        let mut values = Vec::with_capacity(len);
        for i in 1..=len {
            values.push(
                layers
                    .raw_get::<LuaValue>(i)
                    .map_err(|e| ScriptError(e.to_string()))?,
            );
        }
        values
    };
    if entries.len() > 8 {
        return Err(ScriptError(
            "ComposeDecalAsync supports at most 8 layers".into(),
        ));
    }
    for entry in &entries {
        let LuaValue::Table(layer) = entry else {
            return Err(cast_error(entry, "Dictionary"));
        };
        let color = raw_key(layer, "ColorMap")?;
        if color.is_nil() {
            return Err(ScriptError("Each decal layer requires a ColorMap".into()));
        }
        let color = validate_content_value(&color)?;
        if !non_empty_content(&color) {
            return Err(ScriptError(
                "Layer ColorMap must not be empty Content".into(),
            ));
        }
        if !is_content_uri(&color) {
            return Err(ScriptError(
                "AssetService:ComposeDecalAsync Key 'ColorMap' should be a Content URI".into(),
            ));
        }
        for key in ["RoughnessMap", "MetalnessMap", "NormalMap", "EmissiveMap"] {
            let v = raw_key(layer, key)?;
            if !v.is_nil() {
                let content = validate_content_value(&v)?;
                if !non_empty_content(&content) {
                    return Err(ScriptError(format!(
                        "Layer {key} must not be empty Content"
                    )));
                }
                if !is_content_uri(&content) {
                    return Err(ScriptError(format!(
                        "AssetService:ComposeDecalAsync Key '{key}' should be a Content URI"
                    )));
                }
            }
        }
        for key in ["UVScale", "UVOffset"] {
            let v = raw_key(layer, key)?;
            if !v.is_nil() {
                let _ = vector2_value(&v)?;
            }
        }
    }
    mutate(lua, |w| {
        for property in [
            "TextureContent",
            "ColorMapContent",
            "NormalMapContent",
            "MetalnessMapContent",
            "RoughnessMapContent",
            "EmissiveMaskContent",
        ] {
            w.dom
                .set_property_by_name(decal, property, Value::Content(Content::none()))?;
        }
        Ok(())
    })?;
    Outcome::ret(lua, ())
}

fn create_surface_appearance_async(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let content = dict_arg(a, 0)?;
    let mut maps: Vec<(&'static str, Content)> = Vec::new();
    for (key, property) in [
        ("ColorMap", "ColorMapContent"),
        ("MetalnessMap", "MetalnessMapContent"),
        ("NormalMap", "NormalMapContent"),
        ("RoughnessMap", "RoughnessMapContent"),
        ("EmissiveMask", "EmissiveMaskContent"),
    ] {
        let v = raw_key(&content, key)?;
        if v.is_nil() {
            continue;
        }
        let parsed = validate_content_value(&v)?;
        maps.push((property, parsed.0));
    }
    let id = mutate(lua, |w| {
        let id = w.dom.create_by_name("SurfaceAppearance")?;
        for (property, map) in &maps {
            w.dom
                .set_property_by_name(id, property, Value::Content(map.clone()))?;
        }
        Ok(id)
    })?;
    ret_instance(lua, Some(id))
}

fn offline_create_asset(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let object = a
        .object(0)?
        .ok_or_else(|| ScriptError("Unable to cast value to Object".into()))?;
    if with_world(lua, |w| w.dom.get(object).is_none()) {
        return Err(ScriptError("Unable to cast value to Object".into()));
    }
    let _ = a.enum_value(lua, 1, "AssetType")?;
    let _ = options_arg(a, 2)?;
    Err(offline("CreateAssetAsync"))
}

fn create_asset_version_async(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let object = a
        .object(0)?
        .ok_or_else(|| ScriptError("Unable to cast value to Object".into()))?;
    if with_world(lua, |w| w.dom.get(object).is_none()) {
        return Err(ScriptError("Unable to cast value to Object".into()));
    }
    let _ = a.enum_value(lua, 1, "AssetType")?;
    let _ = id_number(a, 2)?;
    let _ = options_arg(a, 3)?;
    Err(offline("CreateAssetVersionAsync"))
}

fn id_number(a: &Args, i: usize) -> ApiResult<i64> {
    match a.get(i) {
        LuaValue::Nil => Err(a.missing(i)),
        v => number_of(v)
            .filter(|n| n.is_finite())
            .map(|n| n as i64)
            .ok_or_else(|| cast_error(v, "int64")),
    }
}

fn create_place_async(_lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let _ = a.string(0)?;
    let _ = id_number(a, 1)?;
    let _ = a.opt_string(2)?;
    Err(offline("CreatePlaceAsync"))
}

fn create_place_in_inventory(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let _ = require_class(lua, a, 0, "Player")?;
    let _ = a.string(1)?;
    let _ = id_number(a, 2)?;
    let _ = a.opt_string(3)?;
    Err(ScriptError(
        "AssetService:CreatePlaceInPlayerInventoryAsync was removed in release 471 and no longer functions"
            .into(),
    ))
}

fn prompt_create_platform_content_async(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let _ = require_class(lua, a, 0, "Player")?;
    let object = a
        .object(1)?
        .ok_or_else(|| ScriptError("Unable to cast value to Object".into()))?;
    if with_world(lua, |w| w.dom.get(object).is_none()) {
        return Err(ScriptError("Unable to cast value to Object".into()));
    }
    let asset_type = a.enum_value(lua, 2, "AssetType")?;
    let image = database()
        .enum_by_name("AssetType")
        .and_then(|e| e.item_value("Image"));
    if image != Some(asset_type) {
        return Err(ScriptError(
            "AssetService:PromptCreatePlatformContentAsync supports only AssetType.Image".into(),
        ));
    }
    Err(offline("PromptCreatePlatformContentAsync"))
}

fn prompt_import_animation_clip_from_video_async(
    lua: &Lua,
    _: InstanceId,
    a: &Args,
) -> ApiResult<Outcome> {
    let _ = require_class(lua, a, 0, "Player")?;
    let _ = a.function(1)?;
    Err(offline("PromptImportAnimationClipFromVideoAsync"))
}

fn save_place_async(_lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let _ = options_arg(a, 0)?;
    Err(offline("SavePlaceAsync"))
}

fn get_asset_ids_for_package(_lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let _ = id_number(a, 0)?;
    Err(offline("GetAssetIdsForPackageAsync"))
}

fn get_audio_metadata_async(_lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let LuaValue::Table(list) = a.get(0) else {
        return Err(a.cast_error(0, "Array"));
    };
    let len = list.raw_len();
    if len > 30 {
        return Err(ScriptError(
            "GetAudioMetadataAsync accepts at most 30 IDs".into(),
        ));
    }
    for i in 1..=len {
        let v = list
            .raw_get::<LuaValue>(i)
            .map_err(|e| ScriptError(e.to_string()))?;
        let _ = number_of(&v).ok_or_else(|| cast_error(&v, "int64"))?;
    }
    Err(offline("GetAudioMetadataAsync"))
}

fn create_platform_content_async(_lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Err(offline("CreatePlatformContentAsync"))
}

fn get_composed_decal_layers(_lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Err(offline("GetComposedDecalLayers"))
}

fn get_bundle_details_async(_lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let _ = id_number(a, 0)?;
    Err(offline("GetBundleDetailsAsync"))
}

fn get_game_places_async(_: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Err(offline("GetGamePlacesAsync"))
}

fn load_asset_async(_lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let _ = id_number(a, 0)?;
    Err(offline("LoadAssetAsync"))
}

fn get_creator_asset_id(_lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let _ = id_number(a, 0)?;
    Err(offline("GetCreatorAssetID"))
}

fn search_audio(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let _ = require_class(lua, a, 0, "AudioSearchParams")?;
    Err(offline("SearchAudioAsync"))
}
