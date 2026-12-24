//! Separate solid and liquid occupancy over the shared SmoothGrid.
//! The grid encodes pure water as a material, mixed water as a second byte.

use super::{edit, enum_id, read};
use crate::runtime::ctx::args::{Args, type_name};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, convert::vector3_to_lua};
use crate::types::{LRegion3, enums};
use glam::IVec3;
use mlua::{Lua, Table, Value};
use rook_dom::InstanceId;
use rook_terrain::{
    TerrainMaterial as Mat, Voxel,
    grid::edit::{Bounds, REGION_MAX_VOXELS},
};
use rook_types::{Material, Vector3};

const MATERIAL: &str = "SolidMaterial";
const INDEX: &str = "SolidMaterialIndex";
const SOLID: &str = "SolidOccupancy";
const WATER: &str = "LiquidOccupancy";

fn region(a: &Args, aligned: bool) -> ApiResult<(IVec3, IVec3)> {
    let r = a
        .userdata::<LRegion3>(0, "Region3")
        .map_err(|_| ScriptError("Argument 1 must be a Region3".into()))?
        .0;
    if a.number(1)? != 4.0 {
        return Err(ScriptError("Resolution has to be 4".into()));
    }
    let corner = |v: rbx_types::Vector3| {
        let p = glam::Vec3::new(v.x, v.y, v.z) / 4.0;
        let p = if aligned { p } else { p.floor() };
        if !p.is_finite() || p.trunc() != p || p.abs().max_element() >= i32::MAX as f32 {
            return Err(ScriptError(
                "Region must be aligned to the voxel grid".into(),
            ));
        }
        Ok(p.as_ivec3())
    };
    let lo = corner(r.min)?;
    let extent = corner(r.max)?.as_i64vec3() - lo.as_i64vec3();
    if extent.min_element() <= 0
        || extent
            .to_array()
            .into_iter()
            .try_fold(1_i64, i64::checked_mul)
            .is_none_or(|n| n > REGION_MAX_VOXELS)
    {
        return Err(ScriptError("Invalid or oversized voxel region".into()));
    }
    Ok((lo, extent.as_ivec3()))
}

fn read_names(a: &Args) -> ApiResult<Vec<String>> {
    let not_ids = || ScriptError("Argument 3 must be array of channel ids".into());
    let Value::Table(t) = a.get(2) else {
        return Err(not_ids());
    };
    let count = t.raw_len();
    if count == 0 || t.clone().pairs::<Value, Value>().count() != count {
        return Err(not_ids());
    }
    let mut names = Vec::with_capacity(count);
    for id in t.clone().sequence_values::<Value>() {
        let Value::String(name) = id? else {
            return Err(not_ids());
        };
        names.push(channel(&name, "channel id")?);
    }
    Ok(names)
}

fn channel(name: &mlua::LuaString, what: &str) -> ApiResult<String> {
    let name = name.to_str()?.to_owned();
    if !matches!(name.as_str(), MATERIAL | INDEX | SOLID | WATER) {
        return Err(ScriptError(format!("Unknown {what} '{name}'")));
    }
    Ok(name)
}

fn written(a: &Args) -> ApiResult<Vec<(String, Value)>> {
    let Value::Table(t) = a.get(2) else {
        return Err(ScriptError(
            "Argument 3 must be a dictionary in channel ids".into(),
        ));
    };
    let mut result = Vec::new();
    for entry in t.clone().pairs::<Value, Value>() {
        let (Value::String(name), data) = entry? else {
            return Err(ScriptError("Expected a channel name".into()));
        };
        result.push((channel(&name, "channel id")?, data));
    }
    if result.is_empty() {
        return Err(ScriptError("No valid channel data provided".into()));
    }
    if result.iter().any(|(k, _)| k == MATERIAL) && result.iter().any(|(k, _)| k == INDEX) {
        return Err(ScriptError(
            "Cannot specify both SolidMaterial and SolidMaterialIndex in the same write".into(),
        ));
    }
    Ok(result)
}

fn grid_of<T>(
    data: &Value,
    name: &str,
    size: IVec3,
    mut each: impl FnMut(&Value) -> ApiResult<T>,
) -> ApiResult<Vec<T>> {
    let Value::Table(outer) = data else {
        return Err(ScriptError(format!(
            "Value of channel '{name}' is not a table"
        )));
    };
    let sized = |value: Value, count: i32, axis: char| match value {
        Value::Table(t) if t.raw_len() == count as usize => Ok(t),
        _ => Err(ScriptError(format!(
            "Array of size {} expected for {axis} dimension",
            count + 1
        ))),
    };
    let outer = sized(Value::Table(outer.clone()), size.x, 'X')?;
    let mut rows = Vec::with_capacity((size.x * size.y) as usize);
    for x in 0..size.x {
        let plane = sized(outer.raw_get(x + 1)?, size.y, 'Y')?;
        for y in 0..size.y {
            rows.push(sized(plane.raw_get(y + 1)?, size.z, 'Z')?);
        }
    }
    let mut out = Vec::with_capacity((size.x * size.y * size.z) as usize);
    for z in 0..size.z {
        for y in 0..size.y {
            for x in 0..size.x {
                out.push(each(&rows[(x * size.y + y) as usize].raw_get(z + 1)?)?);
            }
        }
    }
    Ok(out)
}

fn material(v: Voxel) -> Mat {
    if v.is_solid() { v.material } else { Mat::Air }
}

fn units(byte: u8) -> u8 {
    byte.saturating_add(1)
}

fn byte(units: u8) -> u8 {
    if units == u8::MAX { units } else { units - 1 }
}

fn solid(v: Voxel) -> u8 {
    if v.is_solid() { units(v.occupancy) } else { 0 }
}

fn liquid(v: Voxel) -> u8 {
    if v.material == Mat::Water {
        units(v.occupancy)
    } else if v.occupancy == u8::MAX {
        0
    } else {
        v.water
    }
}

fn fraction(byte: u8) -> f64 {
    f64::from(byte) / 255.0
}

fn snapshot(lua: &Lua, this: InstanceId, min: IVec3, size: IVec3) -> Vec<Voxel> {
    let mut cells = Vec::new();
    read(lua, this, |g| g.read_block(min, size, &mut cells));
    cells
}

pub(super) fn read_channels(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if a.get(0).is_nil() {
        return Err(ScriptError("Argument 1 must be a Region3".into()));
    }
    let (min, size) = region(a, true)?;
    let names = read_names(a)?;
    let cells = snapshot(lua, this, min, size);
    let out = lua.create_table()?;
    out.raw_set(
        "Size",
        vector3_to_lua(Vector3::new(size.x as f32, size.y as f32, size.z as f32)),
    )?;
    let materials = enum_id("Material");
    for name in names {
        if out.raw_get::<Option<Table>>(name.as_str())?.is_some() {
            continue;
        }
        let array = lua.create_table_with_capacity(size.x as usize, 0)?;
        for x in 0..size.x {
            let plane = lua.create_table_with_capacity(size.y as usize, 0)?;
            for y in 0..size.y {
                let row = lua.create_table_with_capacity(size.z as usize, 0)?;
                for z in 0..size.z {
                    let v = cells[((z * size.y + y) * size.x + x) as usize];
                    match name.as_str() {
                        MATERIAL => row.raw_set(
                            z + 1,
                            enums::push_item(lua, materials, material(v).material().value())?,
                        )?,
                        INDEX => row.raw_set(z + 1, material(v) as u8)?,
                        SOLID => row.raw_set(z + 1, fraction(solid(v)))?,
                        WATER => row.raw_set(z + 1, fraction(liquid(v)))?,
                        _ => unreachable!(),
                    }
                }
                plane.raw_set(y + 1, row)?;
            }
            array.raw_set(x + 1, plane)?;
        }
        out.raw_set(name, array)?;
    }
    Outcome::ret(lua, out)
}

fn number(value: &Value) -> ApiResult<f64> {
    match value {
        Value::Integer(n) => Ok(*n as f64),
        Value::Number(n) => Ok(*n),
        other => Err(ScriptError(format!(
            "invalid argument #-1 (number expected, got {})",
            type_name(other)
        ))),
    }
}

fn quantized(value: &Value) -> ApiResult<u8> {
    let units = number(value)? * 255.0;
    let near = units.round();
    let units = if (units - near).abs() < 1e-4 {
        near
    } else {
        units.trunc()
    };
    Ok((units as i64).rem_euclid(256) as u8)
}

fn material_of(value: &Value, material_enum: rook_reflection::EnumId) -> ApiResult<Mat> {
    if let Value::UserData(u) = value
        && let Ok(item) = u.borrow::<enums::LEnumItem>()
        && item.enum_id == material_enum
    {
        return Ok(Mat::from_material(Material::of_part(Some(item.value))).unwrap_or(Mat::Grass));
    }
    Err(ScriptError(format!(
        "Enum.Material expected, got {}",
        type_name(value)
    )))
}

fn indexed(value: &Value) -> ApiResult<Mat> {
    let n = number(value)?;
    (n.fract() == 0.0 && (0.0..=63.0).contains(&n))
        .then(|| Mat::from_index(n as u8))
        .flatten()
        .ok_or_else(|| ScriptError(format!("Unknown SolidMaterialIndex {n}")))
}

fn compose(mat: Mat, solid: u8, water: u8) -> Voxel {
    let (solid, water) = match mat {
        Mat::Water => (0, water.max(solid)),
        Mat::Air => (0, water),
        _ => (solid, water),
    };
    if solid > 0 {
        let mut v = Voxel::new(mat, byte(solid));
        if solid != u8::MAX {
            v.water = water;
        }
        v
    } else if water > 0 {
        Voxel::new(Mat::Water, byte(water))
    } else {
        Voxel::AIR
    }
}

pub(super) fn write_channels(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (min, size) = region(a, false)?;
    let fields = written(a)?;
    let mut materials = None;
    let mut solids = None;
    let mut liquids = None;
    let material_enum = enum_id("Material");
    for (name, data) in fields {
        match name.as_str() {
            MATERIAL => {
                materials = Some(grid_of(&data, &name, size, |v| {
                    material_of(v, material_enum)
                })?);
            }
            INDEX => materials = Some(grid_of(&data, &name, size, indexed)?),
            SOLID => solids = Some(grid_of(&data, &name, size, quantized)?),
            _ => liquids = Some(grid_of(&data, &name, size, quantized)?),
        }
    }
    let mut cells = snapshot(lua, this, min, size);
    for (i, v) in cells.iter_mut().enumerate() {
        *v = compose(
            materials.as_ref().map_or_else(|| material(*v), |m| m[i]),
            solids.as_ref().map_or_else(|| solid(*v), |s| s[i]),
            liquids.as_ref().map_or_else(|| liquid(*v), |w| w[i]),
        );
    }
    let bounds = Bounds::of_block(min, size).expect("positive voxel region");
    edit(lua, this, |g| (g.write_block(bounds, &cells), Some(bounds)));
    Outcome::ret(lua, ())
}
