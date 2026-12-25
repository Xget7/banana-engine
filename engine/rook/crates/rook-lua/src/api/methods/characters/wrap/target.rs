use glam::{Vec2, Vec3};
use mlua::{Lua, Table, Value as LuaValue};
use rook_dom::{EditableImage, EditableMesh, InstanceId};
use rook_types::CFrame;

use super::field::{
    UV_TOLERANCE, barycentric, closest_on_triangle, inside, interpolate, interpolate_uv, placed,
    uv_area,
};
use super::files::{file_mesh, wait_for_meshes};
use super::{
    cage_origin, has_no_mesh, image_arg, instance_arg, mesh_part_parent, optional_dict,
    optional_stored_mesh, stored_content, vector2_value,
};
use crate::api::methods::{RawMethod, mutate, ret_instance};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};

pub(super) fn native(name: &str) -> Option<RawMethod> {
    Some(match name {
        "CreateTextureInCageSpaceAsync" => create_texture_in_cage_space,
        "CreateTextureInTargetSpaceAsync" => create_texture_in_target_space,
        _ => return None,
    })
}

#[derive(Clone, Copy)]
struct Triangle {
    positions: [Vec3; 3],
    uvs: [Vec2; 3],
}

fn surface(mesh: &EditableMesh, origin: CFrame) -> Vec<Triangle> {
    mesh.triangles()
        .into_iter()
        .map(|t| Triangle {
            positions: t.positions.map(|p| placed(origin, p)),
            uvs: t.uvs,
        })
        .filter(|t| {
            t.positions.iter().all(|p| p.is_finite())
                && t.uvs.iter().all(|uv| uv.is_finite())
                && uv_area(t.uvs[0], t.uvs[1], t.uvs[2]) > f32::EPSILON
        })
        .collect()
}

fn uv_bounds(triangles: &[Triangle]) -> Option<(Vec2, Vec2)> {
    let mut min = Vec2::splat(f32::INFINITY);
    let mut max = Vec2::splat(f32::NEG_INFINITY);
    for triangle in triangles {
        for uv in triangle.uvs {
            min = min.min(uv);
            max = max.max(uv);
        }
    }
    (min.is_finite() && max.is_finite() && max.x > min.x && max.y > min.y).then_some((min, max))
}

fn closest_uv(triangles: &[Triangle], point: Vec3) -> Option<Vec2> {
    let mut best: Option<(f32, Vec2)> = None;
    for triangle in triangles {
        if let Some((hit, weights)) = closest_on_triangle(point, triangle.positions) {
            let distance = hit.distance_squared(point);
            if best.is_none_or(|(best_distance, _)| distance < best_distance) {
                best = Some((distance, interpolate_uv(triangle.uvs, weights.to_array())));
            }
        }
    }
    best.map(|(_, uv)| uv)
}

fn source_image(lua: &Lua, id: InstanceId) -> ApiResult<EditableImage> {
    with_world(lua, |w| w.dom.editable_image(id).cloned())
        .ok_or_else(|| ScriptError("EditableImage has been destroyed".into()))
}

fn sample(image: &EditableImage, uv: Vec2) -> [u8; 4] {
    if !uv.is_finite() {
        return [0; 4];
    }
    let width = image.width() as f32;
    let height = image.height() as f32;
    let x = (uv.x * width - 0.5).clamp(0.0, width - 1.0);
    let y = (uv.y * height - 0.5).clamp(0.0, height - 1.0);
    let x0 = x.floor() as i64;
    let y0 = y.floor() as i64;
    let x1 = (x0 + 1).min(width as i64 - 1);
    let y1 = (y0 + 1).min(height as i64 - 1);
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let mut out = [0.0f32; 4];
    for (px, py, weight) in [
        (x0, y0, (1.0 - fx) * (1.0 - fy)),
        (x1, y0, fx * (1.0 - fy)),
        (x0, y1, (1.0 - fx) * fy),
        (x1, y1, fx * fy),
    ] {
        let pixel = image.pixel(px, py);
        for channel in 0..4 {
            out[channel] += f32::from(pixel[channel]) * weight;
        }
    }
    out.map(|value| value.round().clamp(0.0, 255.0) as u8)
}

fn options_bounds(options: Option<&Table>, cage: &[Triangle]) -> ApiResult<(Vec2, Vec2)> {
    let mut min = None;
    let mut max = None;
    if let Some(table) = options {
        for pair in table.clone().pairs::<LuaValue, LuaValue>() {
            let (key, value) = pair.map_err(|e| ScriptError(e.to_string()))?;
            let LuaValue::String(name) = &key else {
                return Err(ScriptError("Option keys must be strings".into()));
            };
            match name
                .to_str()
                .map_err(|e| ScriptError(e.to_string()))?
                .as_ref()
            {
                "MinUVBounds" => min = Some(vector2_value(&value)?),
                "MaxUVBounds" => max = Some(vector2_value(&value)?),
                other => {
                    return Err(ScriptError(format!("Unrecognized option '{other}'")));
                }
            }
        }
    }
    let (cage_min, cage_max) =
        uv_bounds(cage).ok_or_else(|| ScriptError("Cage mesh has no UV bounds".into()))?;
    let min = min.unwrap_or(cage_min);
    let max = max.unwrap_or(cage_max);
    if !min.is_finite() || !max.is_finite() {
        return Err(ScriptError(
            "UV bounds must be finite Vector2 values".into(),
        ));
    }
    if max.x <= min.x || max.y <= min.y {
        return Err(ScriptError(
            "CreateTextureInCageSpaceAsync: MaxUVBounds must be greater than MinUVBounds in both x and y."
                .into(),
        ));
    }
    Ok((min, max))
}

fn transfer_bounds(lua: &Lua, transfer: InstanceId, cage: &[Triangle]) -> (Vec2, Vec2) {
    let read = |name: &str| {
        with_world(lua, |w| {
            w.dom.read_by_name(transfer, name, |value| match value {
                rook_types::Value::Vector2(v) => Some(v.0),
                _ => None,
            })
        })
    };
    let (cage_min, cage_max) = uv_bounds(cage).unwrap_or((Vec2::ZERO, Vec2::ONE));
    let min = read("UVMinBound")
        .filter(|v| v.is_finite())
        .unwrap_or(cage_min);
    let max = read("UVMaxBound")
        .filter(|v| v.is_finite())
        .unwrap_or(cage_max);
    if max.x > min.x && max.y > min.y {
        (min, max)
    } else {
        (cage_min, cage_max)
    }
}

fn check_transfer_parent(lua: &Lua, transfer: InstanceId, mesh_part: InstanceId) -> ApiResult<()> {
    with_world(lua, |w| {
        let decal = w
            .dom
            .parent(transfer)
            .filter(|&p| w.dom.is_a(p, "Decal"))
            .ok_or_else(|| ScriptError("WrapTextureTransfer must be parented to a Decal".into()))?;
        if w.dom.parent(decal) != Some(mesh_part) {
            return Err(ScriptError(
                "WrapTextureTransfer's Decal must be parented to the same MeshPart as the WrapTarget"
                    .into(),
            ));
        }
        Ok(())
    })
}

fn new_image(lua: &Lua, width: u32, height: u32, pixels: &[u8]) -> ApiResult<Outcome> {
    let mut image = EditableImage::blank(width, height).map_err(|e| ScriptError(e.to_string()))?;
    image.pixels_mut().copy_from_slice(pixels);
    let id = mutate(lua, |w| {
        let id = w.dom.create_by_name("EditableImage")?;
        *w.dom.editable_image_mut(id)? = image;
        Ok(id)
    })?;
    ret_instance(lua, Some(id))
}

fn create_texture_in_cage_space(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let texture_id = image_arg(lua, a, 0)?;
    let options = optional_dict(a, 1)?;
    let parent = mesh_part_parent(lua, this, "WrapTarget")?;
    let holders = [(parent, "MeshContent"), (this, "CageMeshContent")];
    if let Some(wait) = wait_for_meshes(lua, this, "CreateTextureInCageSpaceAsync", a, &holders)? {
        return Ok(wait);
    }
    if has_no_mesh(lua, parent, "MeshContent") || has_no_mesh(lua, this, "CageMeshContent") {
        return Err(ScriptError(
            "CreateTextureInCageSpaceAsync: Failed to get mesh data for reference mesh part or cage."
                .into(),
        ));
    }
    let mesh = file_mesh(lua, parent, "MeshContent", "MeshPart")?;
    let cage = file_mesh(lua, this, "CageMeshContent", "WrapTarget")?;
    let origin = with_world(lua, |w| cage_origin(&w.dom, this));
    let mesh_surface = surface(&mesh, CFrame::IDENTITY);
    if mesh_surface.is_empty() {
        return Err(ScriptError("MeshPart has no mesh faces".into()));
    }
    let cage_surface = surface(&cage, origin);
    if cage_surface.is_empty() {
        return Err(ScriptError("WrapTarget cage mesh has no faces".into()));
    }
    let (min, max) = options_bounds(options.as_ref(), &cage_surface)?;
    let texture = source_image(lua, texture_id)?;
    let mut mapped = Vec::new();
    for triangle in &cage_surface {
        let mut target_uv = [Vec2::ZERO; 3];
        let mut matched = true;
        for i in 0..3 {
            match closest_uv(&mesh_surface, triangle.positions[i]) {
                Some(uv) => target_uv[i] = uv,
                None => {
                    matched = false;
                    break;
                }
            }
        }
        if matched && uv_area(target_uv[0], target_uv[1], target_uv[2]) > f32::EPSILON {
            mapped.push((triangle.uvs, target_uv));
        }
    }
    if mapped.is_empty() {
        return Err(ScriptError(
            "WrapTarget cage mesh does not map to the parent mesh UVs".into(),
        ));
    }
    let width = texture.width();
    let height = texture.height();
    let mut pixels = vec![0u8; width as usize * height as usize * 4];
    for y in 0..height {
        for x in 0..width {
            let uv = min
                + (max - min)
                    * Vec2::new(
                        (x as f32 + 0.5) / width as f32,
                        (y as f32 + 0.5) / height as f32,
                    );
            let mut color = [0; 4];
            for (cage_uvs, target_uvs) in &mapped {
                let Some(weights) = barycentric(uv, cage_uvs[0], cage_uvs[1], cage_uvs[2]) else {
                    continue;
                };
                if inside(weights, 1e-5) {
                    color = sample(&texture, interpolate_uv(*target_uvs, weights));
                    break;
                }
            }
            let i = (y as usize * width as usize + x as usize) * 4;
            pixels[i..i + 4].copy_from_slice(&color);
        }
    }
    new_image(lua, width, height, &pixels)
}

fn create_texture_in_target_space(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let texture_id = image_arg(lua, a, 0)?;
    if a.get(1).is_nil() {
        return Err(ScriptError("Argument 2 missing or nil".into()));
    }
    let transfer = instance_arg(lua, a, 1, "WrapTextureTransfer")?;
    let parent = mesh_part_parent(lua, this, "WrapTarget")?;
    check_transfer_parent(lua, transfer, parent)?;
    let holders = [
        (parent, "MeshContent"),
        (this, "CageMeshContent"),
        (transfer, "ReferenceCageMeshContent"),
    ];
    if let Some(wait) = wait_for_meshes(lua, this, "CreateTextureInTargetSpaceAsync", a, &holders)?
    {
        return Ok(wait);
    }
    let mesh = file_mesh(lua, parent, "MeshContent", "MeshPart")?;
    let cage = file_mesh(lua, this, "CageMeshContent", "WrapTarget")?;
    let origin = with_world(lua, |w| cage_origin(&w.dom, this));
    let mut cage_surface = surface(&cage, origin);
    let reference = match stored_content(lua, transfer, "ReferenceCageMeshContent").and_then(|c| {
        c.as_uri()
            .and_then(|uri| with_world(lua, |w| w.dom.asset_mesh(uri).cloned()))
    }) {
        Some(mesh) => Some(mesh),
        None => optional_stored_mesh(lua, transfer, "ReferenceCageMeshContent")?,
    };
    if let Some(reference) = reference {
        let reference = surface(&reference, CFrame::IDENTITY);
        let uvs: Vec<Vec2> = reference.iter().flat_map(|t| t.uvs).collect();
        cage_surface.retain(|t| {
            t.uvs.iter().all(|uv| {
                uvs.iter()
                    .any(|r| r.distance_squared(*uv) <= UV_TOLERANCE * UV_TOLERANCE)
            })
        });
        if cage_surface.is_empty() {
            return Err(ScriptError(
                "WrapTarget cage mesh shares no UVs with the reference cage".into(),
            ));
        }
    }
    if cage_surface.is_empty() {
        return Err(ScriptError("WrapTarget cage mesh has no faces".into()));
    }
    let (min, max) = transfer_bounds(lua, transfer, &cage_surface);
    let texture = source_image(lua, texture_id)?;
    let mesh_surface = surface(&mesh, CFrame::IDENTITY);
    if mesh_surface.is_empty() {
        return Err(ScriptError("MeshPart has no mesh faces".into()));
    }
    let width = texture.width();
    let height = texture.height();
    let mut pixels = vec![0u8; width as usize * height as usize * 4];
    for y in 0..height {
        for x in 0..width {
            let uv = Vec2::new(
                (x as f32 + 0.5) / width as f32,
                (y as f32 + 0.5) / height as f32,
            );
            let mut color = [0; 4];
            for triangle in &mesh_surface {
                let Some(weights) =
                    barycentric(uv, triangle.uvs[0], triangle.uvs[1], triangle.uvs[2])
                else {
                    continue;
                };
                if !inside(weights, 1e-5) {
                    continue;
                }
                let position = interpolate(triangle.positions, weights);
                if let Some(cage_uv) = closest_uv(&cage_surface, position) {
                    let input = (cage_uv - min) / (max - min);
                    if (0.0..=1.0).contains(&input.x) && (0.0..=1.0).contains(&input.y) {
                        color = sample(&texture, input);
                    }
                }
                break;
            }
            let i = (y as usize * width as usize + x as usize) * 4;
            pixels[i..i + 4].copy_from_slice(&color);
        }
    }
    new_image(lua, width, height, &pixels)
}
