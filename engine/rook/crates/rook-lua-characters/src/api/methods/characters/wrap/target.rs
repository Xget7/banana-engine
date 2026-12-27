use glam::{Vec2, Vec3};
use mlua::{Lua, Table, Value as LuaValue};
use rook_dom::{EditableImage, EditableMesh, InstanceId};
use rook_types::CFrame;

use super::field::{
    UV_TOLERANCE, barycentric, closest_on_triangle, inside, interpolate_uv, placed, uv_area,
};
use super::{
    cage_origin, has_no_mesh, image_arg, instance_arg, mesh_part_parent, optional_dict,
    optional_stored_mesh, vector2_value,
};
use crate::api::methods::wrap_files::{file_mesh, stored_content, wait_for_meshes};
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

const FADE_HALF_WIDTH: f32 = 0.05;

#[derive(Clone, Copy)]
struct Triangle {
    positions: [Vec3; 3],
    uvs: [Vec2; 3],
    rank: usize,
}

fn surface(mesh: &EditableMesh, origin: CFrame) -> Vec<Triangle> {
    mesh.triangles()
        .into_iter()
        .map(|t| Triangle {
            positions: t.positions.map(|p| placed(origin, p)),
            uvs: t.uvs,
            rank: 0,
        })
        .filter(|t| {
            t.positions.iter().all(|p| p.is_finite()) && t.uvs.iter().all(|uv| uv.is_finite())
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
    let mut nearest = f32::INFINITY;
    let mut tied: Vec<(Vec2, usize)> = Vec::new();
    let mut seam: Option<(usize, Vec2)> = None;
    for triangle in triangles {
        let Some((hit, weights)) = closest_on_triangle(point, triangle.positions) else {
            continue;
        };
        let distance = hit.distance_squared(point);
        if distance > nearest {
            continue;
        }
        if distance < nearest {
            nearest = distance;
            tied.clear();
            seam = None;
        }
        let uv = interpolate_uv(triangle.uvs, weights.to_array());
        match tied.iter_mut().find(|(other, _)| *other == uv) {
            Some((_, count)) => *count += 1,
            None => tied.push((uv, 1)),
        }
        if seam.is_none_or(|(rank, _)| triangle.rank < rank) {
            seam = Some((triangle.rank, uv));
        }
    }
    if nearest == 0.0 {
        return seam.map(|(_, uv)| uv);
    }
    tied.into_iter()
        .rev()
        .max_by_key(|&(_, count)| count)
        .map(|(uv, _)| uv)
}

fn seam_order(centres: &[Vec3], ids: &mut [usize], out: &mut Vec<usize>) {
    if ids.len() <= 2 {
        out.extend_from_slice(ids);
        return;
    }
    let (min, max) = ids.iter().fold(
        (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
        |(min, max), &id| (min.min(centres[id]), max.max(centres[id])),
    );
    let extent = max - min;
    let axis = if extent.z >= extent.x.max(extent.y) {
        2
    } else {
        usize::from(extent.y >= extent.x)
    };
    let middle = (min[axis] + max[axis]) * 0.5;
    let (mut low, mut high) = (0, ids.len());
    loop {
        while low < high && centres[ids[low]][axis] < middle {
            low += 1;
        }
        while low < high && centres[ids[high - 1]][axis] >= middle {
            high -= 1;
        }
        if low >= high {
            break;
        }
        ids.swap(low, high - 1);
        low += 1;
        high -= 1;
    }
    if low == 0 || low == ids.len() {
        low = ids.len() / 2;
    }
    let (first, second) = ids.split_at_mut(low);
    seam_order(centres, second, out);
    seam_order(centres, first, out);
}

fn ranked(mut triangles: Vec<Triangle>) -> Vec<Triangle> {
    let centres: Vec<Vec3> = triangles
        .iter()
        .map(|t| (t.positions[0] + t.positions[1] + t.positions[2]) / 3.0)
        .collect();
    let mut ids: Vec<usize> = (0..triangles.len()).collect();
    let mut order = Vec::with_capacity(triangles.len());
    seam_order(&centres, &mut ids, &mut order);
    for (rank, id) in order.into_iter().enumerate() {
        triangles[id].rank = rank;
    }
    triangles
}

fn cage_triangles(cage: &EditableMesh, origin: CFrame) -> Vec<Triangle> {
    let mut triangles = ranked(surface(cage, CFrame::IDENTITY));
    for triangle in &mut triangles {
        triangle.positions = triangle.positions.map(|p| placed(origin, p));
    }
    triangles.retain(|t| t.positions.iter().all(|p| p.is_finite()));
    triangles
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
    let x = (uv.x * width).clamp(0.0, width - 1.0);
    let y = (uv.y * height).clamp(0.0, height - 1.0);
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

struct Window {
    min: Vec2,
    size: Vec2,
}

impl Window {
    fn mirrored((min, max): (Vec2, Vec2)) -> Self {
        Self {
            min: Vec2::new(min.x, 1.0 - max.y),
            size: max - min,
        }
    }

    fn locate(&self, uv: Vec2) -> Vec2 {
        (uv - self.min) / self.size
    }
}

fn cage_uvs(cage: &[Triangle], triangle: &Triangle) -> Option<[Vec2; 3]> {
    let [a, b, c] = triangle.positions.map(|p| closest_uv(cage, p));
    Some([a?, b?, c?])
}

fn edge_alpha(input: Vec2) -> f32 {
    let depth = input.min(Vec2::ONE - input).min_element();
    let t = ((depth + FADE_HALF_WIDTH) / (2.0 * FADE_HALF_WIDTH)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

struct Canvas {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    taken: Vec<bool>,
}

impl Canvas {
    fn new(width: u32, height: u32) -> Self {
        let count = width as usize * height as usize;
        Self {
            width,
            height,
            pixels: vec![0; count * 4],
            taken: vec![false; count],
        }
    }

    fn draw(&mut self, uvs: [Vec2; 3], mut color: impl FnMut([f32; 3]) -> [u8; 4]) {
        if uv_area(uvs[0], uvs[1], uvs[2]) <= f32::EPSILON {
            return;
        }
        let size = Vec2::new(self.width as f32, self.height as f32);
        let low = uvs[0].min(uvs[1]).min(uvs[2]) * size - Vec2::ONE;
        let high = uvs[0].max(uvs[1]).max(uvs[2]) * size + Vec2::ONE;
        let low = low.max(Vec2::ZERO).min(size).as_uvec2();
        let high = high.max(Vec2::ZERO).min(size).as_uvec2();
        for y in low.y..high.y {
            for x in low.x..high.x {
                let i = y as usize * self.width as usize + x as usize;
                if self.taken[i] {
                    continue;
                }
                let at = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) / size;
                let Some(weights) = barycentric(at, uvs[0], uvs[1], uvs[2]) else {
                    return;
                };
                if inside(weights, 1e-5) {
                    self.taken[i] = true;
                    self.pixels[i * 4..i * 4 + 4].copy_from_slice(&color(weights));
                }
            }
        }
    }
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

fn new_image(lua: &Lua, canvas: &Canvas) -> ApiResult<Outcome> {
    let mut image = EditableImage::blank(canvas.width, canvas.height)
        .map_err(|e| ScriptError(e.to_string()))?;
    image.pixels_mut().copy_from_slice(&canvas.pixels);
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
    let cage_surface = cage_triangles(&cage, origin);
    if cage_surface.is_empty() {
        return Err(ScriptError("WrapTarget cage mesh has no faces".into()));
    }
    let window = Window::mirrored(options_bounds(options.as_ref(), &cage_surface)?);
    let texture = source_image(lua, texture_id)?;
    let mut canvas = Canvas::new(texture.width(), texture.height());
    let mut mapped = false;
    for triangle in &mesh_surface {
        let Some(uvs) = cage_uvs(&cage_surface, triangle) else {
            continue;
        };
        mapped |= uv_area(uvs[0], uvs[1], uvs[2]) > f32::EPSILON;
        canvas.draw(uvs.map(|uv| window.locate(uv)), |weights| {
            sample(&texture, interpolate_uv(triangle.uvs, weights))
        });
    }
    if !mapped {
        return Err(ScriptError(
            "WrapTarget cage mesh does not map to the parent mesh UVs".into(),
        ));
    }
    new_image(lua, &canvas)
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
    let mut cage_surface = cage_triangles(&cage, origin);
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
    let window = Window::mirrored(transfer_bounds(lua, transfer, &cage_surface));
    let texture = source_image(lua, texture_id)?;
    let mesh_surface = surface(&mesh, CFrame::IDENTITY);
    if mesh_surface.is_empty() {
        return Err(ScriptError("MeshPart has no mesh faces".into()));
    }
    let mut canvas = Canvas::new(texture.width(), texture.height());
    for triangle in &mesh_surface {
        let Some(uvs) = cage_uvs(&cage_surface, triangle) else {
            continue;
        };
        let inputs = uvs.map(|uv| window.locate(uv));
        let alphas = inputs.map(edge_alpha);
        canvas.draw(triangle.uvs, |weights| {
            let mut color = sample(&texture, interpolate_uv(inputs, weights));
            let alpha: f32 = alphas.iter().zip(weights).map(|(a, w)| a * w).sum();
            color[3] = (f32::from(color[3]) * alpha).round().clamp(0.0, 255.0) as u8;
            if color[3] == 0 { [0; 4] } else { color }
        });
    }
    new_image(lua, &canvas)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seam_takes_the_uv_studio_takes() {
        let ring = [
            (-1.0, -1.0),
            (0.0, -1.0),
            (1.0, -1.0),
            (1.0, 0.0),
            (1.0, 1.0),
            (0.0, 1.0),
            (-1.0, 1.0),
            (-1.0, 0.0),
        ];
        for (centre, faces, picks, studio) in [
            ((0.0, 0.0), [4, 6, 7, 3, 5, 0, 1, 2], b"btlrbltr", b'r'),
            ((0.4, 0.2), [6, 2, 1, 5, 7, 3, 4, 0], b"rrbtbltl", b'b'),
        ] {
            let corner = |(x, y): (f32, f32)| Vec3::new(x, y, 0.0);
            let cage: Vec<Triangle> = faces
                .into_iter()
                .map(|side: usize| Triangle {
                    positions: [
                        corner(centre),
                        corner(ring[side]),
                        corner(ring[(side + 1) % 8]),
                    ],
                    uvs: [Vec2::splat(f32::from(picks[side])); 3],
                    rank: 0,
                })
                .collect();
            let uv = closest_uv(&ranked(cage), corner(centre));
            assert_eq!(uv, Some(Vec2::splat(f32::from(studio))), "{centre:?}");
        }
    }
}
