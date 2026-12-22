//! EditableImage: offline RGBA pixel drawing and raw pixel buffers.
//! See `docs/behavior/meshes/editable-image.md`.

use mlua::{Lua, Table, Value as LuaValue};
use rook_dom::{
    DrawProjectionBrush, EditableImage, EditableMesh, ImageError, InstanceId, Projector,
    SampleProjectionBrush,
};
use rook_types::Color3;

use super::RawMethod;
use crate::api::instance::LuaInstance;
use crate::runtime::ctx::args::{Args, borrow_clone, cast_error, number_of};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::types::{LColor3, LVector2};

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    if owner == "WrapTextureTransfer" {
        return match name {
            "PrepareProjectionMeshDataAsync" => Some(prepare_projection_mesh_data),
            _ => None,
        };
    }
    if owner != "EditableImage" {
        return None;
    }
    Some(match name {
        "Destroy" => destroy,
        "DrawCircle" => draw_circle,
        "DrawImage" => draw_image,
        "DrawImageProjected" => draw_image_projected,
        "DrawImageTransformed" => draw_image_transformed,
        "DrawLine" => draw_line,
        "DrawRectangle" => draw_rectangle,
        "ReadPixelsBuffer" => read_pixels_buffer,
        "SampleImageProjected" => sample_image_projected,
        "WritePixelsBuffer" => write_pixels_buffer,
        _ => return None,
    })
}

fn with_image<T>(
    lua: &Lua,
    this: InstanceId,
    f: impl FnOnce(&EditableImage) -> Result<T, ImageError>,
) -> ApiResult<T> {
    with_world(lua, |w| {
        if w.dom.get(this).is_none() || w.dom.is_destroyed(this) {
            return Err(ScriptError("EditableImage has been destroyed".into()));
        }
        let image = w
            .dom
            .editable_image(this)
            .ok_or_else(|| ScriptError("EditableImage has been destroyed".into()))?;
        f(image).map_err(|e| ScriptError(e.to_string()))
    })
}

fn with_image_mut<T>(
    lua: &Lua,
    this: InstanceId,
    f: impl FnOnce(&mut EditableImage) -> Result<T, ImageError>,
) -> ApiResult<T> {
    with_world(lua, |w| {
        if w.dom.get(this).is_none() || w.dom.is_destroyed(this) {
            return Err(ScriptError("EditableImage has been destroyed".into()));
        }
        let image = w.dom.editable_image_mut(this)?;
        f(image).map_err(|e| ScriptError(e.to_string()))
    })
}

fn vec2_arg(a: &Args, i: usize) -> ApiResult<glam::Vec2> {
    Ok(a.userdata::<LVector2>(i, "Vector2")
        .map_err(|_| a.cast_error(i, "Vector2"))?
        .0
        .0)
}

fn color3_arg(a: &Args, i: usize) -> ApiResult<Color3> {
    Ok(a.userdata::<LColor3>(i, "Color3")
        .map_err(|_| a.cast_error(i, "Color3"))?
        .0)
}

fn dict_arg(a: &Args, i: usize) -> ApiResult<Table> {
    match a.get(i) {
        LuaValue::Nil => Err(a.missing(i)),
        LuaValue::Table(t) => Ok(t.clone()),
        _ => Err(a.cast_error(i, "Dictionary")),
    }
}

fn raw_key(t: &Table, key: &str) -> ApiResult<LuaValue> {
    t.raw_get::<LuaValue>(key)
        .map_err(|e| ScriptError(e.to_string()))
}

fn option_dict(a: &Args, i: usize) -> ApiResult<Option<Table>> {
    match a.get(i) {
        LuaValue::Nil => Ok(None),
        LuaValue::Table(t) => Ok(Some(t.clone())),
        _ => Err(a.cast_error(i, "Dictionary")),
    }
}

fn enum_item_or_default(
    lua: &Lua,
    a: &Args,
    i: usize,
    enum_name: &str,
    default_item: &str,
) -> ApiResult<u32> {
    if a.get(i).is_nil() {
        return default_enum(enum_name, default_item);
    }
    a.enum_value(lua, i, enum_name)
}

fn default_enum(enum_name: &str, item: &str) -> ApiResult<u32> {
    rook_reflection::database()
        .enum_by_name(enum_name)
        .and_then(|e| e.item_value(item))
        .ok_or_else(|| ScriptError(format!("Unknown enum item {enum_name}.{item}")))
}

fn option_enum(
    lua: &Lua,
    options: Option<&Table>,
    key: &str,
    enum_name: &str,
    default_item: &str,
) -> ApiResult<u32> {
    let Some(t) = options else {
        return default_enum(enum_name, default_item);
    };
    let value = raw_key(t, key)?;
    if value.is_nil() {
        return default_enum(enum_name, default_item);
    }
    let e = rook_reflection::database()
        .enum_by_name(enum_name)
        .ok_or_else(|| ScriptError(format!("Unknown enum {enum_name}")))?;
    crate::types::enums::coerce(lua, &value, e.id).map_err(ScriptError)
}

fn option_vec2(options: Option<&Table>, key: &str) -> ApiResult<Option<glam::Vec2>> {
    let Some(t) = options else {
        return Ok(None);
    };
    let value = raw_key(t, key)?;
    if value.is_nil() {
        return Ok(None);
    }
    match value {
        LuaValue::UserData(u) => borrow_clone::<LVector2>(&u)
            .map(|v| Some(v.0.0))
            .ok_or_else(|| cast_error(&LuaValue::UserData(u), "Vector2")),
        other => Err(cast_error(&other, "Vector2")),
    }
}

fn live_image(lua: &Lua, id: InstanceId) -> bool {
    with_world(lua, |w| {
        w.dom.get(id).is_some() && !w.dom.is_destroyed(id) && w.dom.is_a(id, "EditableImage")
    })
}

fn image_arg(lua: &Lua, a: &Args, i: usize) -> ApiResult<InstanceId> {
    let id = a
        .object(i)?
        .ok_or_else(|| ScriptError("Unable to cast value to Object".into()))?;
    if !live_image(lua, id) {
        return Err(ScriptError(format!(
            "Parameter {} must be EditableImage",
            i + 1
        )));
    }
    Ok(id)
}

fn source_image(lua: &Lua, id: InstanceId) -> ApiResult<EditableImage> {
    with_world(lua, |w| w.dom.editable_image(id).cloned())
        .ok_or_else(|| ScriptError("EditableImage has been destroyed".into()))
}

fn destroy(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    crate::runtime::removal::destroy(lua, this).map_err(ScriptError::from)?;
    with_world(lua, |w| w.dom.remove_editable_image(this));
    Outcome::ret(lua, ())
}

fn prepare_projection_mesh_data(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    with_world(lua, |w| w.dom.prepare_texture_transfer(this))
        .map_err(|e| ScriptError(e.to_string()))?;
    Outcome::ret(lua, ())
}

fn draw_rectangle(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let position = vec2_arg(a, 0)?;
    let size = vec2_arg(a, 1)?;
    let color = color3_arg(a, 2)?;
    let transparency = a.number_or(3, 0.0)? as f32;
    let combine = enum_item_or_default(lua, a, 4, "ImageCombineType", "Overwrite")?;
    let alpha_mode = enum_item_or_default(lua, a, 5, "ImageAlphaType", "Default")?;
    with_image_mut(lua, this, |image| {
        image.draw_rectangle(position, size, color, transparency, combine, alpha_mode)
    })?;
    Outcome::ret(lua, ())
}

fn draw_line(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let p1 = vec2_arg(a, 0)?;
    let p2 = vec2_arg(a, 1)?;
    let color = color3_arg(a, 2)?;
    let transparency = a.number_or(3, 0.0)? as f32;
    let combine = enum_item_or_default(lua, a, 4, "ImageCombineType", "Overwrite")?;
    let anti_alias = enum_item_or_default(lua, a, 5, "AntiAliasing", "Enabled")? == 1;
    let alpha_mode = enum_item_or_default(lua, a, 6, "ImageAlphaType", "Default")?;
    with_image_mut(lua, this, |image| {
        image.draw_line(p1, p2, color, transparency, combine, anti_alias, alpha_mode)
    })?;
    Outcome::ret(lua, ())
}

fn draw_circle(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let center = vec2_arg(a, 0)?;
    let radius = a.number(1)? as f32;
    let color = color3_arg(a, 2)?;
    let transparency = a.number_or(3, 0.0)? as f32;
    let combine = enum_item_or_default(lua, a, 4, "ImageCombineType", "Overwrite")?;
    let anti_alias = enum_item_or_default(lua, a, 5, "AntiAliasing", "Enabled")? == 1;
    let alpha_mode = enum_item_or_default(lua, a, 6, "ImageAlphaType", "Default")?;
    with_image_mut(lua, this, |image| {
        image.draw_circle(
            center,
            radius,
            color,
            transparency,
            combine,
            anti_alias,
            alpha_mode,
        )
    })?;
    Outcome::ret(lua, ())
}

fn draw_image(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let position = vec2_arg(a, 0)?;
    let source_id = image_arg(lua, a, 1)?;
    let combine = enum_item_or_default(lua, a, 2, "ImageCombineType", "AlphaBlend")?;
    let alpha_mode = enum_item_or_default(lua, a, 3, "ImageAlphaType", "Default")?;
    let source = source_image(lua, source_id)?;
    with_image_mut(lua, this, |image| {
        image.draw_image(position, &source, combine, alpha_mode);
        Ok(())
    })?;
    Outcome::ret(lua, ())
}

fn draw_image_transformed(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let position = vec2_arg(a, 0)?;
    let scale = vec2_arg(a, 1)?;
    let rotation = a.number(2)? as f32;
    let source_id = image_arg(lua, a, 3)?;
    let options = option_dict(a, 4)?;
    let combine = option_enum(
        lua,
        options.as_ref(),
        "CombineType",
        "ImageCombineType",
        "AlphaBlend",
    )?;
    let sampling = option_enum(
        lua,
        options.as_ref(),
        "SamplingMode",
        "ResamplerMode",
        "Default",
    )?;
    let alpha_mode = option_enum(
        lua,
        options.as_ref(),
        "AlphaBlendType",
        "ImageAlphaType",
        "Default",
    )?;
    let source = source_image(lua, source_id)?;
    let pivot = option_vec2(options.as_ref(), "PivotPoint")?.unwrap_or_else(|| {
        glam::Vec2::new(source.width() as f32 / 2.0, source.height() as f32 / 2.0)
    });
    with_image_mut(lua, this, |image| {
        image.draw_image_transformed(
            position,
            scale,
            rotation,
            &source,
            combine,
            sampling == 1,
            pivot,
            alpha_mode,
        )
    })?;
    Outcome::ret(lua, ())
}

fn read_pixels_buffer(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let position = vec2_arg(a, 0)?;
    let size = vec2_arg(a, 1)?;
    let bytes = with_image(lua, this, |image| image.read_pixels(position, size))?;
    Outcome::ret(lua, LuaValue::Buffer(lua.create_buffer(bytes)?))
}

fn write_pixels_buffer(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let position = vec2_arg(a, 0)?;
    let size = vec2_arg(a, 1)?;
    let bytes = match a.get(2) {
        LuaValue::Buffer(b) => b.to_vec(),
        LuaValue::Nil => return Err(ScriptError("Argument 3 missing or nil".into())),
        _ => {
            return Err(ScriptError(
                "invalid argument #3 to 'WritePixelsBuffer' (buffer expected)".into(),
            ));
        }
    };
    with_image_mut(lua, this, |image| {
        image.write_pixels(position, size, &bytes)
    })?;
    Outcome::ret(lua, ())
}

fn require_fields(t: &Table, dictionary: &str, fields: &[&str]) -> ApiResult<()> {
    for field in fields {
        if raw_key(t, field)?.is_nil() {
            return Err(ScriptError(format!(
                "EditableImage::DrawImageProjected Param {dictionary}, is missing {field}"
            )));
        }
    }
    Ok(())
}

fn dict_vec3(t: &Table, dictionary: &str, key: &str) -> ApiResult<glam::Vec3> {
    match raw_key(t, key)? {
        LuaValue::Vector(vec) => Ok(crate::runtime::ctx::convert::from_lua_vector(vec).0),
        _ => Err(ScriptError(format!("{dictionary}.{key} must be a Vector3"))),
    }
}

fn dict_number(t: &Table, dictionary: &str, key: &str) -> ApiResult<f32> {
    let value = raw_key(t, key)?;
    match number_of(&value) {
        Some(number) if number.is_finite() => Ok(number as f32),
        Some(_) => Err(ScriptError(format!("{dictionary}.{key} must be finite"))),
        None => Err(ScriptError(format!("{dictionary}.{key} must be a number"))),
    }
}

fn dict_enum(lua: &Lua, t: &Table, dictionary: &str, key: &str, enum_name: &str) -> ApiResult<u32> {
    let value = raw_key(t, key)?;
    let e = rook_reflection::database()
        .enum_by_name(enum_name)
        .ok_or_else(|| ScriptError(format!("Unknown enum {enum_name}")))?;
    crate::types::enums::coerce(lua, &value, e.id)
        .map_err(|message| ScriptError(format!("{dictionary}.{key}: {message}")))
}

fn dict_image(lua: &Lua, t: &Table, dictionary: &str, key: &str) -> ApiResult<InstanceId> {
    let id = match raw_key(t, key)? {
        LuaValue::UserData(ud) => borrow_clone::<LuaInstance>(&ud).map(|instance| instance.0),
        _ => None,
    }
    .ok_or_else(|| ScriptError(format!("{dictionary}.{key} must be an EditableImage")))?;
    if !live_image(lua, id) {
        return Err(ScriptError(format!(
            "{dictionary}.{key} must be an EditableImage"
        )));
    }
    Ok(id)
}

fn projection_arg(a: &Args, index: usize) -> ApiResult<Projector> {
    let table = dict_arg(a, index)?;
    let position = dict_vec3(&table, "Projection", "Position")?;
    let direction = dict_vec3(&table, "Projection", "Direction")?;
    let size = dict_vec3(&table, "Projection", "Size")?;
    let up = dict_vec3(&table, "Projection", "Up")?;
    Projector::new(position, direction, up, size).map_err(|e| ScriptError(e.to_string()))
}

#[derive(Clone, Copy)]
enum ProjectionSource {
    EditableMesh(InstanceId),
    TextureTransfer(InstanceId),
}

fn projection_mesh_arg(lua: &Lua, a: &Args, index: usize) -> ApiResult<ProjectionSource> {
    let Some(id) = a.object(index)? else {
        return Err(ScriptError(
            "Projection source must be an EditableMesh or WrapTextureTransfer".into(),
        ));
    };
    let state = with_world(lua, |w| {
        if w.dom.is_a(id, "WrapTextureTransfer") {
            if w.dom.is_destroyed(id) { 4 } else { 3 }
        } else if !w.dom.is_a(id, "EditableMesh") {
            1
        } else if w.dom.is_destroyed(id) || w.dom.editable_mesh(id).is_none() {
            2
        } else {
            0
        }
    });
    match state {
        0 => Ok(ProjectionSource::EditableMesh(id)),
        2 => Err(ScriptError("EditableMesh has been destroyed".into())),
        3 => Ok(ProjectionSource::TextureTransfer(id)),
        4 => Err(ScriptError("WrapTextureTransfer has been destroyed".into())),
        _ => Err(ScriptError(
            "Projection source must be an EditableMesh or WrapTextureTransfer".into(),
        )),
    }
}

fn projection_mesh(lua: &Lua, source: ProjectionSource) -> ApiResult<EditableMesh> {
    match source {
        ProjectionSource::EditableMesh(id) => source_mesh(lua, id),
        ProjectionSource::TextureTransfer(id) => with_world(lua, |w| {
            w.dom
                .texture_transfer_mesh(id)
                .map_err(|e| ScriptError(e.to_string()))
        }),
    }
}

fn source_mesh(lua: &Lua, id: InstanceId) -> ApiResult<EditableMesh> {
    with_world(lua, |w| w.dom.editable_mesh(id).cloned())
        .ok_or_else(|| ScriptError("EditableMesh has been destroyed".into()))
}

fn draw_image_projected(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let mesh = projection_mesh(lua, projection_mesh_arg(lua, a, 0)?)?;
    let projector = projection_arg(a, 1)?;
    let brush = dict_arg(a, 2)?;
    require_fields(
        &brush,
        "BrushConfig",
        &[
            "Decal",
            "FadeAngle",
            "AlphaBlendType",
            "ColorBlendType",
            "BlendIntensity",
        ],
    )?;
    let decal_id = dict_image(lua, &brush, "BrushConfig", "Decal")?;
    let color_combine = dict_enum(
        lua,
        &brush,
        "BrushConfig",
        "ColorBlendType",
        "ImageCombineType",
    )?;
    let alpha_mode = dict_enum(
        lua,
        &brush,
        "BrushConfig",
        "AlphaBlendType",
        "ImageAlphaType",
    )?;
    let fade_angle_degrees = dict_number(&brush, "BrushConfig", "FadeAngle")?;
    let blend_intensity = dict_number(&brush, "BrushConfig", "BlendIntensity")?;
    let decal = source_image(lua, decal_id)?;
    let brush = DrawProjectionBrush {
        color_combine,
        alpha_mode,
        fade_angle_degrees,
        blend_intensity,
    };
    with_image_mut(lua, this, |image| {
        image.draw_image_projected(&mesh, projector, brush, &decal)
    })?;
    Outcome::ret(lua, ())
}

fn sample_image_projected(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let mesh = projection_mesh(lua, projection_mesh_arg(lua, a, 0)?)?;
    let source_id = image_arg(lua, a, 1)?;
    let projector = projection_arg(a, 2)?;
    let brush = dict_arg(a, 3)?;
    require_fields(
        &brush,
        "SampleImageProjectedBrushConfig",
        &["AlphaBlendType", "ColorBlendType", "FadeAngle"],
    )?;
    let color_combine = dict_enum(
        lua,
        &brush,
        "SampleImageProjectedBrushConfig",
        "ColorBlendType",
        "ImageCombineType",
    )?;
    let alpha_mode = dict_enum(
        lua,
        &brush,
        "SampleImageProjectedBrushConfig",
        "AlphaBlendType",
        "ImageAlphaType",
    )?;
    let fade_angle_degrees = dict_number(&brush, "SampleImageProjectedBrushConfig", "FadeAngle")?;
    let source = source_image(lua, source_id)?;
    let brush = SampleProjectionBrush {
        color_combine,
        alpha_mode,
        fade_angle_degrees,
    };
    with_image_mut(lua, this, |image| {
        image.sample_image_projected(&mesh, &source, projector, brush)
    })?;
    Outcome::ret(lua, ())
}
