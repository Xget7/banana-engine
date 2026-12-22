//! Separate solid and liquid occupancy over the shared SmoothGrid.
//! The grid encodes pure water as a material, mixed water as a second byte.

use super::{edit, enum_id, read, voxels::voxel_array};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, args::Args, convert::vector3_to_lua};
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

fn region(a: &Args) -> ApiResult<(IVec3, IVec3)> {
    let r = a.userdata::<LRegion3>(0, "Region3")?.0;
    if a.number(1)? != 4.0 {
        return Err(ScriptError("Resolution has to be 4".into()));
    }
    let corner = |v: rbx_types::Vector3| {
        let p = glam::Vec3::new(v.x, v.y, v.z) / 4.0;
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
        return Err(a.wrong(2, "table"));
    };
    let mut result = Vec::new();
    for entry in t.clone().pairs::<Value, Value>() {
        let (Value::String(name), data) = entry? else {
            return Err(ScriptError("Expected a channel name".into()));
        };
        if name != "Size" {
            result.push((channel(&name, "voxel channel")?, data));
        }
    }
    if result.is_empty() {
        return Err(ScriptError("Expected one or more voxel channels".into()));
    }
    if result.iter().any(|(k, _)| k == MATERIAL) && result.iter().any(|(k, _)| k == INDEX) {
        return Err(ScriptError(
            "Cannot combine SolidMaterial and SolidMaterialIndex".into(),
        ));
    }
    Ok(result)
}

fn material(v: Voxel) -> Mat {
    if v.is_solid() { v.material } else { Mat::Air }
}

fn solid(v: Voxel) -> f32 {
    if v.is_solid() { v.fill() } else { 0.0 }
}

fn liquid(v: Voxel) -> f32 {
    if v.material == Mat::Water {
        v.fill()
    } else if v.occupancy == u8::MAX {
        0.0
    } else {
        v.water_fill()
    }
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
    let (min, size) = region(a)?;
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
                        SOLID => row.raw_set(z + 1, solid(v))?,
                        WATER => row.raw_set(z + 1, liquid(v))?,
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

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Integer(n) => Some(*n as f64),
        Value::Number(n) => Some(*n),
        _ => None,
    }
}

fn byte(fill: f32) -> Option<u8> {
    let units = (fill * 256.0).round();
    (units >= 1.0).then_some((units - 1.0) as u8)
}

fn compose(mat: Mat, solid: f32, water: f32) -> Voxel {
    let water = byte(water);
    if let Some(fill) = byte(solid).filter(|_| mat != Mat::Air) {
        let mut v = Voxel::new(mat, fill);
        if fill != u8::MAX {
            v.water = water.unwrap_or(0);
        }
        v
    } else {
        water.map_or(Voxel::AIR, |fill| Voxel::new(Mat::Water, fill))
    }
}

pub(super) fn write_channels(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (min, size) = region(a)?;
    let fields = written(a)?;
    let mut materials = None;
    let mut solids = None;
    let mut liquids = None;
    let material_enum = enum_id("Material");
    for (name, data) in fields {
        let method = "WriteVoxelChannels";
        if name == MATERIAL || name == INDEX {
            materials = Some(voxel_array(
                &data,
                method,
                &name,
                size,
                |v| {
                    let mat = if name == INDEX {
                        let n = number(v)?;
                        if !(0.0..=63.0).contains(&n) || n.fract() != 0.0 {
                            return None;
                        }
                        Mat::from_index(n as u8)?
                    } else {
                        let Value::UserData(u) = v else { return None };
                        let e = u.borrow::<enums::LEnumItem>().ok()?;
                        if e.enum_id != material_enum {
                            return None;
                        }
                        Mat::from_material(Material::of_part(Some(e.value)))?
                    };
                    (mat != Mat::Water).then_some(mat)
                },
                "solid terrain material or configured index",
            )?);
        } else {
            let values = voxel_array(
                &data,
                method,
                &name,
                size,
                |v| {
                    number(v)
                        .filter(|n| (0.0..=1.0).contains(n))
                        .map(|n| n as f32)
                },
                "occupancy in [0,1]",
            )?;
            if name == SOLID {
                solids = Some(values);
            } else {
                liquids = Some(values);
            }
        }
    }
    // Validate every array first. A later invalid layer cannot leave an earlier one applied.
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
