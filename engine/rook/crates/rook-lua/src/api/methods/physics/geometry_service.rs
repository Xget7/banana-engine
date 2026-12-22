//! GeometryService's offline fragment-site generation and polygon boolean
//! slice (BE-187, BE-228).

mod csg;

use csg::Surface;
pub(super) use csg::{InputSolid, SolidPiece};

use glam::{DVec3, Vec3};
use mlua::{Lua, Value as LuaValue, Vector};
use rook_content::decode::mesh::Mesh;
use rook_dom::{Dom, EditableMesh, InstanceId, OPAQUE_CONTENT_PREFIX, OpaqueContent};
use rook_types::{CFrame, Content, PartShape, Value};

use super::RawMethod;
use crate::api::instance::push_instance;
use crate::api::methods::mutate;
use crate::runtime::ctx::args::{Args, borrow_clone, cast_error, cast_name, number_of};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::world::MessageType;
use crate::types::LCFrame;
use crate::types::enums::{LEnumItem, coerce};
use crate::types::random::LRandom;

const MAX_SITES: f64 = 1_000_000.0;
const INNER_JITTER: f64 = 0.5;
const OUTER_JITTER: f64 = 0.433_012_7;

#[derive(Debug, Clone, Copy, Default)]
struct Options {
    site_spacing: Option<f64>,
    origin: Option<DVec3>,
    radius: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Sites {
    localized: bool,
    outside: Vec<Vec3>,
    rest: Vec<Vec3>,
}

fn seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64)
}

fn warn(lua: &Lua, message: &str) {
    with_world(lua, |w| {
        w.push_log(MessageType::Warning, message.to_owned());
    });
}

fn number_field(t: &mlua::Table, key: &str) -> ApiResult<Option<f64>> {
    let value: LuaValue = t.raw_get(key)?;
    if value.is_nil() {
        return Ok(None);
    }
    number_of(&value)
        .map(Some)
        .ok_or_else(|| ScriptError(format!("Unable to cast {} to double", cast_name(&value))))
}

fn origin_field(t: &mlua::Table) -> ApiResult<Option<DVec3>> {
    let value: LuaValue = t.raw_get("Origin")?;
    match value {
        LuaValue::Nil => Ok(None),
        LuaValue::Vector(v) => Ok(Some(DVec3::new(
            f64::from(v.x()),
            f64::from(v.y()),
            f64::from(v.z()),
        ))),
        v => Err(ScriptError(format!(
            "Unable to cast {} to Vector3",
            cast_name(&v)
        ))),
    }
}

fn read_options(a: &Args) -> ApiResult<Options> {
    let LuaValue::Table(t) = a.get(1) else {
        if a.get(1).is_nil() {
            return Ok(Options::default());
        }
        return Err(a.wrong(1, "table"));
    };
    let options = Options {
        site_spacing: number_field(t, "SiteSpacing")?,
        origin: origin_field(t)?,
        radius: number_field(t, "Radius")?,
    };
    if let Some(spacing) = options.site_spacing
        && (!spacing.is_finite() || spacing <= 0.0)
    {
        return Err(ScriptError("SiteSpacing must be a positive number".into()));
    }
    if let Some(radius) = options.radius
        && (!radius.is_finite() || radius <= 0.0)
    {
        return Err(ScriptError("Radius must be a positive number".into()));
    }
    Ok(options)
}

fn generate(
    center: CFrame,
    size: Vec3,
    options: Options,
    rng: &mut LRandom,
) -> Result<Sites, ScriptError> {
    let localized = options.radius.is_some();
    let radius = options.radius.unwrap_or(0.0);
    let origin = options.origin.unwrap_or(DVec3::ZERO);
    let size = size.as_dvec3();
    let spacing = match options.site_spacing {
        Some(spacing) => spacing,
        None if localized => radius * 0.5,
        None => (size.x * size.y * size.z / 5.0).cbrt(),
    };
    if !spacing.is_finite() || spacing <= 0.0 {
        return Err(ScriptError(
            "the part's size gives no fragment site spacing".into(),
        ));
    }
    let dimensions = if localized {
        let side = (radius * 2.0 / spacing).ceil() + 3.0;
        DVec3::splat(side)
    } else {
        DVec3::new(
            (size.x / spacing).ceil(),
            (size.y / spacing).ceil(),
            (size.z / spacing).ceil(),
        )
    };
    if dimensions.min_element() < 0.0 || !dimensions.is_finite() {
        return Err(ScriptError("invalid fragment site grid".into()));
    }
    let total = dimensions.x * dimensions.y * dimensions.z;
    if total > MAX_SITES {
        return Err(ScriptError("too many fragment sites for one call".into()));
    }
    let local_center = if localized {
        center.point_to_object_space(rook_types::Vector3(origin.as_vec3()))
    } else {
        rook_types::Vector3::ZERO
    };
    let local_center = DVec3::new(
        f64::from(local_center.x()),
        f64::from(local_center.y()),
        f64::from(local_center.z()),
    );
    let total_grid = dimensions * spacing;
    let start = local_center - total_grid * 0.5 + DVec3::splat(spacing * 0.5);
    let inner_jitter = spacing * INNER_JITTER;
    let outer_jitter = (spacing * OUTER_JITTER).min(inner_jitter);
    let (nx, ny, nz) = (
        dimensions.x as u32,
        dimensions.y as u32,
        dimensions.z as u32,
    );
    let mut sites = Sites {
        localized,
        ..Sites::default()
    };
    for x in 0..nx {
        for y in 0..ny {
            for z in 0..nz {
                let shell = x == 0 || x == nx - 1 || y == 0 || y == ny - 1 || z == 0 || z == nz - 1;
                let amount = if shell && localized {
                    outer_jitter
                } else {
                    inner_jitter
                };
                let jitter = DVec3::new(
                    (rng.next_f64() - 0.5) * 2.0 * amount,
                    (rng.next_f64() - 0.5) * 2.0 * amount,
                    (rng.next_f64() - 0.5) * 2.0 * amount,
                );
                let local =
                    start + DVec3::new(f64::from(x), f64::from(y), f64::from(z)) * spacing + jitter;
                let world = center
                    .point_to_world_space(rook_types::Vector3(local.as_vec3()))
                    .0;
                if localized {
                    let distance = (world.as_dvec3() - origin).length();
                    if distance < radius {
                        sites.rest.push(world);
                    } else {
                        sites.outside.push(world);
                    }
                } else {
                    sites.rest.push(world);
                }
            }
        }
    }
    Ok(sites)
}

fn vector(value: Vec3) -> LuaValue {
    LuaValue::Vector(Vector::new(value.x, value.y, value.z))
}

fn generate_fragment_sites(lua: &Lua, _: rook_dom::InstanceId, a: &Args) -> ApiResult<Outcome> {
    if a.get(0).is_nil() {
        return Err(a.missing(0));
    }
    let part = a.object_of(lua, 0, "BasePart")?.ok_or_else(|| {
        ScriptError("Parameter 1 must be BasePart in GenerateFragmentSites.".into())
    })?;
    let options = read_options(a)?;
    if options.origin.is_some() != options.radius.is_some() {
        warn(
            lua,
            "Either both origin and radius should be provided, or neither.",
        );
        return Outcome::ret(lua, lua.create_table()?);
    }
    let (center, size) = with_world(lua, |w| {
        (
            w.dom.cframe_property(part, "CFrame"),
            w.dom.vector3_property(part, "Size"),
        )
    });
    let (Some(center), Some(size)) = (center, size) else {
        return Err(ScriptError("the part has no CFrame or Size".into()));
    };
    let mut rng = LRandom::new(seed());
    let sites = generate(center, size, options, &mut rng)?;
    let out = lua.create_table()?;
    if sites.localized {
        let outside = lua.create_table()?;
        for (i, site) in sites.outside.iter().enumerate() {
            outside.raw_set(i + 1, vector(*site))?;
        }
        out.raw_set(1, outside)?;
        for (i, site) in sites.rest.iter().enumerate() {
            out.raw_set(i + 2, vector(*site))?;
        }
    } else {
        for (i, site) in sites.rest.iter().enumerate() {
            out.raw_set(i + 1, vector(*site))?;
        }
    }
    Outcome::ret(lua, out)
}

#[derive(Debug, Clone, Copy)]
struct UnionOptions {
    split_apart: bool,
    render: u32,
    fluid: u32,
}

fn raw_key(t: &mlua::Table, key: &str) -> ApiResult<LuaValue> {
    t.raw_get::<LuaValue>(key)
        .map_err(|e| ScriptError(e.to_string()))
}

fn bool_option(t: &mlua::Table, key: &str, default: bool) -> ApiResult<bool> {
    match raw_key(t, key)? {
        LuaValue::Nil => Ok(default),
        LuaValue::Boolean(b) => Ok(b),
        v => Err(cast_error(&v, "bool")),
    }
}

pub(super) fn default_enum(enum_name: &str, item: &str) -> ApiResult<u32> {
    rook_reflection::database()
        .enum_by_name(enum_name)
        .and_then(|e| e.item_value(item))
        .ok_or_else(|| ScriptError(format!("Unknown enum item {enum_name}.{item}")))
}

fn option_enum(
    lua: &Lua,
    opts: Option<&mlua::Table>,
    key: &str,
    enum_name: &str,
    default_item: &str,
) -> ApiResult<u32> {
    let Some(t) = opts else {
        return default_enum(enum_name, default_item);
    };
    let value = raw_key(t, key)?;
    if value.is_nil() {
        return default_enum(enum_name, default_item);
    }
    let e = rook_reflection::database()
        .enum_by_name(enum_name)
        .ok_or_else(|| ScriptError(format!("Unknown enum {enum_name}")))?;
    coerce(lua, &value, e.id).map_err(ScriptError)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BooleanKind {
    Union,
    Intersect,
    Subtract,
}

impl BooleanKind {
    pub(super) fn method(self) -> &'static str {
        match self {
            Self::Union => "UnionAsync",
            Self::Intersect => "IntersectAsync",
            Self::Subtract => "SubtractAsync",
        }
    }

    pub(super) fn verb(self) -> &'static str {
        match self {
            Self::Union => "union",
            Self::Intersect => "intersect",
            Self::Subtract => "subtract",
        }
    }

    pub(super) fn class(self) -> &'static str {
        match self {
            Self::Intersect => "IntersectOperation",
            Self::Union | Self::Subtract => "UnionOperation",
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Union | Self::Subtract => "Union",
            Self::Intersect => "Intersection",
        }
    }

    pub(super) fn run(
        self,
        solids: &[InputSolid],
        split_apart: bool,
    ) -> Result<Vec<SolidPiece>, String> {
        match self {
            Self::Union => csg::union(solids, split_apart),
            Self::Intersect => csg::intersect(solids, split_apart),
            Self::Subtract => csg::subtract(solids, split_apart),
        }
    }
}

fn read_boolean_options(
    lua: &Lua,
    a: &Args,
    index: usize,
    method: &str,
) -> ApiResult<UnionOptions> {
    let opts = match a.get(index) {
        LuaValue::Nil => None,
        LuaValue::Table(t) => Some(t.clone()),
        v => return Err(cast_error(v, "Dictionary")),
    };
    let split_apart = match &opts {
        Some(t) => bool_option(t, "SplitApart", true)?,
        None => true,
    };
    let collision = option_enum(
        lua,
        opts.as_ref(),
        "CollisionFidelity",
        "CollisionFidelity",
        "Default",
    )?;
    if collision != default_enum("CollisionFidelity", "Default")? {
        return Err(ScriptError(format!(
            "GeometryService:{method} supports only CollisionFidelity Default offline"
        )));
    }
    let render = option_enum(
        lua,
        opts.as_ref(),
        "RenderFidelity",
        "RenderFidelity",
        "Automatic",
    )?;
    let fluid = option_enum(
        lua,
        opts.as_ref(),
        "FluidFidelity",
        "FluidFidelity",
        "Automatic",
    )?;
    Ok(UnionOptions {
        split_apart,
        render,
        fluid,
    })
}

fn collect_solids_for(
    lua: &Lua,
    main: InstanceId,
    others: &[InstanceId],
    method: &str,
    context: &str,
    base_part: bool,
) -> ApiResult<(CFrame, Vec<InputSolid>)> {
    let mut ids = Vec::with_capacity(others.len() + 1);
    ids.push(main);
    ids.extend_from_slice(others);
    with_world(lua, |w| {
        let dom = &w.dom;
        let main_cframe = dom
            .cframe_property(main, "CFrame")
            .unwrap_or(CFrame::IDENTITY);
        let inverse = main_cframe.inverse();
        let mut solids = Vec::with_capacity(ids.len());
        for (index, &id) in ids.iter().enumerate() {
            if dom.get(id).is_none() || dom.is_destroyed(id) {
                let message = if base_part {
                    if index == 0 {
                        format!("The calling part is not an available BasePart in {method}.")
                    } else {
                        format!("Parameter 1 is not an available BasePart in {method}.")
                    }
                } else {
                    format!(
                        "Parameter {} is not an available BasePart in {method}.",
                        index + 1
                    )
                };
                return Err(ScriptError(message));
            }
            let class = dom.class_name(id);
            let shape = if class == "Part" || class == "WedgePart" || class == "CornerWedgePart" {
                PartShape::of(class, dom.enum_property(id, "Shape"))
            } else if dom.is_a(id, "PartOperation") {
                return Err(ScriptError(format!(
                    "{context}:{method} does not support {class} geometry offline yet"
                )));
            } else if dom.is_a(id, "MeshPart") {
                return Err(ScriptError(format!(
                    "{context}:{method} does not support MeshPart geometry offline yet"
                )));
            } else {
                return Err(ScriptError(format!(
                    "{context}:{method} does not support {class} geometry offline yet"
                )));
            };
            if matches!(shape, PartShape::Cylinder | PartShape::Ball) {
                return Err(ScriptError(format!(
                    "{context}:{method} does not support curved {shape:?} geometry offline yet"
                )));
            }
            let size = dom.vector3_property(id, "Size").unwrap_or(Vec3::splat(1.0));
            if !size.is_finite() || size.min_element() <= 0.0 {
                return Err(ScriptError(format!(
                    "{context}:{method} requires finite positive part sizes"
                )));
            }
            let frame = dom
                .cframe_property(id, "CFrame")
                .unwrap_or(CFrame::IDENTITY);
            let color = dom
                .color3_property(id, "Color")
                .map(|c| {
                    let (r, g, b) = c.to_rgb();
                    [r, g, b, 255]
                })
                .unwrap_or([255, 255, 255, 255]);
            solids.push(InputSolid {
                shape,
                frame: inverse * frame,
                size,
                color,
            });
        }
        Ok((main_cframe, solids))
    })
}

fn collect_solids(
    lua: &Lua,
    main: InstanceId,
    others: &[InstanceId],
    method: &str,
) -> ApiResult<(CFrame, Vec<InputSolid>)> {
    collect_solids_for(lua, main, others, method, "GeometryService", false)
}

pub(super) fn collect_solids_for_parts(
    lua: &Lua,
    main: InstanceId,
    others: &[InstanceId],
    method: &str,
) -> ApiResult<(CFrame, Vec<InputSolid>)> {
    collect_solids_for(lua, main, others, method, "BasePart", true)
}

fn create_solid(
    dom: &mut Dom,
    (class, name): (&str, &str),
    frame: CFrame,
    piece: &SolidPiece,
    options: &UnionOptions,
) -> Result<InstanceId, rook_dom::DomError> {
    let id = dom.create_by_name(class)?;
    dom.set_name(id, name.to_owned())?;
    let size = Value::Vector3(rook_types::Vector3((piece.max - piece.min).as_vec3()));
    let triangles = i32::try_from(piece.triangles).unwrap_or(i32::MAX);
    for (property, value) in [
        ("CFrame", Value::CFrame(frame)),
        ("Size", size.clone()),
        ("InitialSize", size),
        ("MeshData", Value::BinaryString(piece.mesh.clone().into())),
        (
            "PhysicalConfigData",
            Value::BinaryString(piece.collision.clone().into()),
        ),
        ("TriangleCount", Value::Int32(triangles)),
        ("RenderFidelity", Value::Enum(options.render)),
        ("FluidFidelity", Value::Enum(options.fluid)),
    ] {
        dom.set_property_by_name(id, property, value)?;
    }
    Ok(id)
}

fn local_mesh_data(dom: &Dom, id: InstanceId) -> Option<Vec<u8>> {
    ["MeshData", "MeshData2"].iter().find_map(|name| {
        let bytes = dom.binary_property(id, name)?;
        (!bytes.is_empty()).then_some(bytes)
    })
}

fn split_apart_async(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let method = "SplitApartAsync";
    if a.get(0).is_nil() {
        return Err(a.missing(0));
    }
    let parts = a.instances(0)?;
    let options = read_boolean_options(lua, a, 1, method)?;
    let keep_frame = match a.get(1) {
        LuaValue::Table(t) => bool_option(t, "UseOffCenterCoordinates", true)?,
        _ => true,
    };
    let mut pieces = Vec::new();
    for (index, &id) in parts.iter().enumerate() {
        let (mesh, collision, scale, frame) = with_world(lua, |w| {
            let dom = &w.dom;
            let solid = available_base_part(dom, id)
                && (dom.is_a(id, "PartOperation") || dom.is_a(id, "MeshPart"))
                && !dom.is_a(id, "NegateOperation");
            if !solid {
                return Err(ScriptError(format!(
                    "GeometryService:{method} requires a PartOperation or MeshPart at index {}",
                    index + 1
                )));
            }
            let collision = dom.binary_property(id, "PhysicalConfigData");
            let (Some(mesh), Some(collision)) = (local_mesh_data(dom, id), collision) else {
                return Err(ScriptError(format!(
                    "GeometryService:{method} does not support {} geometry without local MeshData offline yet",
                    dom.class_name(id)
                )));
            };
            let size = dom.vector3_property(id, "Size").unwrap_or(Vec3::ONE);
            let initial = dom.vector3_property(id, "InitialSize").unwrap_or(size);
            let frame = dom
                .cframe_property(id, "CFrame")
                .unwrap_or(CFrame::IDENTITY);
            Ok((mesh, collision, size / initial, frame))
        })?;
        let split = csg::split_apart(&mesh, &collision, scale, keep_frame).map_err(ScriptError)?;
        pieces.extend(split.into_iter().map(|(center, piece)| {
            let offset = CFrame {
                position: center,
                ..CFrame::IDENTITY
            };
            (index + 1, frame * offset, piece)
        }));
    }
    let made = mutate(lua, |w| {
        (pieces.iter())
            .map(|(index, frame, piece)| {
                let made = ("UnionOperation", "Union");
                let id = create_solid(&mut w.dom, made, *frame, piece, &options)?;
                Ok((*index, id))
            })
            .collect::<Result<Vec<_>, _>>()
    })?;
    let out = lua.create_table()?;
    for (index, id) in made {
        let entry = lua.create_table()?;
        entry.raw_set("Instance", push_instance(lua, id)?)?;
        entry.raw_set("Index", index)?;
        out.raw_push(entry)?;
    }
    Outcome::ret(lua, out)
}

fn boolean_async(lua: &Lua, _: InstanceId, a: &Args, kind: BooleanKind) -> ApiResult<Outcome> {
    let method = kind.method();
    if a.get(0).is_nil() {
        return Err(a.missing(0));
    }
    let main = a
        .object_of(lua, 0, "BasePart")?
        .ok_or_else(|| ScriptError(format!("Parameter 1 must be BasePart in {method}.")))?;
    if a.get(1).is_nil() {
        return Err(a.missing(1));
    }
    let others = a.instances(1)?;
    for (index, &id) in others.iter().enumerate() {
        let ok = with_world(lua, |w| {
            w.dom.get(id).is_some() && !w.dom.is_destroyed(id) && w.dom.is_a(id, "BasePart")
        });
        if !ok {
            return Err(ScriptError(format!(
                "Parameter {} must be BasePart in {method}.",
                index + 2
            )));
        }
    }
    if others.is_empty() {
        return Err(ScriptError(format!(
            "GeometryService:{method} requires at least one part to {}",
            kind.verb()
        )));
    }
    let options = read_boolean_options(lua, a, 2, method)?;
    let (main_cframe, solids) = collect_solids(lua, main, &others, method)?;
    let pieces = kind
        .run(&solids, options.split_apart)
        .map_err(ScriptError)?;
    let ids = mutate(lua, |w| {
        let mut ids = Vec::with_capacity(pieces.len());
        for piece in &pieces {
            let (class, name) = (kind.class(), kind.name());
            ids.push(create_solid(
                &mut w.dom,
                (class, name),
                main_cframe,
                piece,
                &options,
            )?);
        }
        Ok(ids)
    })?;
    crate::api::methods::ret_instances(lua, &ids)
}

fn union_async(lua: &Lua, service: InstanceId, a: &Args) -> ApiResult<Outcome> {
    boolean_async(lua, service, a, BooleanKind::Union)
}

fn intersect_async(lua: &Lua, service: InstanceId, a: &Args) -> ApiResult<Outcome> {
    boolean_async(lua, service, a, BooleanKind::Intersect)
}

fn subtract_async(lua: &Lua, service: InstanceId, a: &Args) -> ApiResult<Outcome> {
    boolean_async(lua, service, a, BooleanKind::Subtract)
}

#[derive(Debug, Clone, Copy)]
struct SweepOptions {
    collision: u32,
    render: u32,
    fluid: u32,
}

fn read_sweep_options(lua: &Lua, a: &Args) -> ApiResult<SweepOptions> {
    let opts = match a.get(2) {
        LuaValue::Nil => None,
        LuaValue::Table(t) => Some(t.clone()),
        v => return Err(cast_error(v, "Dictionary")),
    };
    let collision = option_enum(
        lua,
        opts.as_ref(),
        "CollisionFidelity",
        "CollisionFidelity",
        "Default",
    )?;
    if collision != default_enum("CollisionFidelity", "Default")? {
        return Err(ScriptError(
            "GeometryService:SweepPartAsync supports only CollisionFidelity Default offline".into(),
        ));
    }
    let render = option_enum(
        lua,
        opts.as_ref(),
        "RenderFidelity",
        "RenderFidelity",
        "Automatic",
    )?;
    let fluid = option_enum(
        lua,
        opts.as_ref(),
        "FluidFidelity",
        "FluidFidelity",
        "Automatic",
    )?;
    Ok(SweepOptions {
        collision,
        render,
        fluid,
    })
}

fn cframe_argument(value: &LuaValue) -> ApiResult<CFrame> {
    let frame = match value {
        LuaValue::UserData(userdata) => borrow_clone::<LCFrame>(userdata).map(|frame| frame.0),
        _ => None,
    };
    let frame = frame.ok_or_else(|| cast_error(value, "CFrame"))?;
    if !frame.position.is_finite() || !frame.rotation.is_finite() {
        return Err(ScriptError(
            "GeometryService:SweepPartAsync requires finite CFrames".into(),
        ));
    }
    Ok(frame)
}

fn editable_mesh_from_piece(piece: &SolidPiece) -> ApiResult<EditableMesh> {
    let mesh = Mesh::decode(&piece.mesh).map_err(|error| {
        ScriptError(format!(
            "GeometryService:SweepPartAsync could not decode its offline mesh: {error}"
        ))
    })?;
    if mesh.positions.len() > rook_dom::MAX_VERTICES as usize
        || piece.triangles as usize > rook_dom::MAX_TRIANGLES as usize
    {
        return Err(ScriptError(
            "GeometryService:SweepPartAsync produced more geometry than offline MeshContent can hold"
                .into(),
        ));
    }
    let mut editable = EditableMesh::new(false);
    let mut ids = Vec::with_capacity(mesh.positions.len());
    for position in &mesh.positions {
        let id = editable
            .add_vertex(glam::Vec3::from_array(*position))
            .map_err(|error| {
                ScriptError(format!(
                    "GeometryService:SweepPartAsync could not store its offline mesh: {error}"
                ))
            })?;
        ids.push(id);
    }
    for triangle in mesh.indices.as_chunks::<3>().0 {
        let (Some(&a), Some(&b), Some(&c)) = (
            ids.get(triangle[0] as usize),
            ids.get(triangle[1] as usize),
            ids.get(triangle[2] as usize),
        ) else {
            return Err(ScriptError(
                "GeometryService:SweepPartAsync produced an invalid offline mesh".into(),
            ));
        };
        editable.add_triangle(a, b, c).map_err(|error| {
            ScriptError(format!(
                "GeometryService:SweepPartAsync could not store its offline mesh: {error}"
            ))
        })?;
    }
    Ok(editable)
}

fn sweep_part_async(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if a.get(0).is_nil() {
        return Err(a.missing(0));
    }
    let part = a
        .object_of(lua, 0, "BasePart")?
        .ok_or_else(|| ScriptError("Parameter 1 must be BasePart in SweepPartAsync.".into()))?;
    if a.get(1).is_nil() {
        return Err(a.missing(1));
    }
    let LuaValue::Table(list) = a.get(1) else {
        return Err(a.wrong(1, "table"));
    };
    let mut cframes = Vec::new();
    for value in list.clone().sequence_values::<LuaValue>() {
        let value = value?;
        cframes.push(cframe_argument(&value)?);
    }
    if cframes.is_empty() {
        return Err(ScriptError(
            "GeometryService:SweepPartAsync requires at least one CFrame".into(),
        ));
    }
    let options = read_sweep_options(lua, a)?;
    let (part_cframe, solids) = collect_solids(lua, part, &[], "SweepPartAsync")?;
    let solid = solids
        .into_iter()
        .next()
        .ok_or_else(|| ScriptError("GeometryService:SweepPartAsync requires a BasePart".into()))?;
    let inverse = part_cframe.inverse();
    let relative: Vec<CFrame> = cframes.iter().map(|&frame| inverse * frame).collect();
    let piece = csg::sweep(&solid, &relative, "SweepPartAsync").map_err(ScriptError)?;
    let editable = editable_mesh_from_piece(&piece)?;
    let size = Vec3::new(
        (piece.max.x - piece.min.x) as f32,
        (piece.max.y - piece.min.y) as f32,
        (piece.max.z - piece.min.z) as f32,
    );
    let id = mutate(lua, |w| {
        let opaque = w
            .dom
            .store_opaque_content(OpaqueContent::Mesh(Box::new(editable)));
        let id = w.dom.create_by_name("MeshPart")?;
        w.dom
            .set_property_by_name(id, "CFrame", Value::CFrame(part_cframe))?;
        w.dom
            .set_property_by_name(id, "Size", Value::Vector3(rook_types::Vector3(size)))?;
        w.dom
            .set_property_by_name(id, "InitialSize", Value::Vector3(rook_types::Vector3(size)))?;
        w.dom.set_property_by_name(
            id,
            "MeshContent",
            Value::Content(Content::from_uri(format!(
                "{OPAQUE_CONTENT_PREFIX}{opaque}"
            ))),
        )?;
        w.dom.set_property_by_name(
            id,
            "PhysicalConfigData",
            Value::BinaryString(piece.collision.clone().into()),
        )?;
        w.dom
            .set_property_by_name(id, "CollisionFidelity", Value::Enum(options.collision))?;
        w.dom
            .set_property_by_name(id, "RenderFidelity", Value::Enum(options.render))?;
        w.dom
            .set_property_by_name(id, "FluidFidelity", Value::Enum(options.fluid))?;
        Ok(id)
    })?;
    Outcome::ret(lua, push_instance(lua, id)?)
}

#[derive(Debug, Clone, Copy)]
struct ConstraintOptions {
    tolerance: f64,
    weld_touching: bool,
    weld_none: bool,
    drop_attachments_without_constraints: bool,
}

enum Recommendation {
    General {
        attachment: InstanceId,
        constraint: Option<InstanceId>,
        attachment_parent: Option<InstanceId>,
        constraint_parent: Option<InstanceId>,
    },
    Weld {
        weld: InstanceId,
        parent: Option<InstanceId>,
        part0: InstanceId,
        part1: InstanceId,
    },
    NoCollision {
        constraint: InstanceId,
        parent: Option<InstanceId>,
        part0: InstanceId,
        part1: InstanceId,
    },
}

fn available_base_part(dom: &Dom, id: InstanceId) -> bool {
    dom.get(id).is_some() && !dom.is_destroyed(id) && dom.is_a(id, "BasePart")
}

fn part_surface(dom: &Dom, id: InstanceId, role: &str) -> Result<Surface, ScriptError> {
    if !available_base_part(dom, id) {
        return Err(ScriptError(format!("{role} is not an available BasePart")));
    }
    let class = dom.class_name(id);
    if class == "Part" || class == "WedgePart" || class == "CornerWedgePart" {
        let shape = PartShape::of(class, dom.enum_property(id, "Shape"));
        if matches!(shape, PartShape::Cylinder | PartShape::Ball) {
            return Err(ScriptError(format!(
                "GeometryService:CalculateConstraintsToPreserve does not support curved {shape:?} geometry on {role} offline yet"
            )));
        }
        let size = dom.vector3_property(id, "Size").unwrap_or(Vec3::splat(1.0));
        if !size.is_finite() || size.min_element() <= 0.0 {
            return Err(ScriptError(format!(
                "GeometryService:CalculateConstraintsToPreserve requires finite positive part sizes on {role}"
            )));
        }
        let frame = dom
            .cframe_property(id, "CFrame")
            .unwrap_or(CFrame::IDENTITY);
        return Surface::primitive(shape, frame, size, role).map_err(ScriptError);
    }
    if dom.is_a(id, "PartOperation") {
        let Some(bytes) = local_mesh_data(dom, id) else {
            return Err(ScriptError(format!(
                "GeometryService:CalculateConstraintsToPreserve does not support {class} geometry without local MeshData on {role} offline yet"
            )));
        };
        let frame = dom
            .cframe_property(id, "CFrame")
            .unwrap_or(CFrame::IDENTITY);
        return Surface::mesh(&bytes, frame, role).map_err(ScriptError);
    }
    Err(ScriptError(format!(
        "GeometryService:CalculateConstraintsToPreserve does not support {class} geometry on {role} offline yet"
    )))
}

fn constraint_float_option(t: &mlua::Table, key: &str) -> ApiResult<Option<f64>> {
    match raw_key(t, key)? {
        LuaValue::Nil => Ok(None),
        LuaValue::Integer(i) => Ok(Some(i as f64)),
        LuaValue::Number(n) => Ok(Some(n)),
        _ => Err(ScriptError(format!(
            "argument for Key '{key}' needs to be a float"
        ))),
    }
}

fn constraint_bool_option(t: &mlua::Table, key: &str, default: bool) -> ApiResult<bool> {
    match raw_key(t, key)? {
        LuaValue::Nil => Ok(default),
        LuaValue::Boolean(b) => Ok(b),
        _ => Err(ScriptError(format!(
            "argument for Key '{key}' needs to be a boolean"
        ))),
    }
}

fn constraint_weld_option(opts: Option<&mlua::Table>) -> ApiResult<(bool, bool)> {
    let none = default_enum("WeldConstraintPreserve", "None")?;
    let touching = default_enum("WeldConstraintPreserve", "Touching")?;
    let Some(t) = opts else {
        return Ok((true, false));
    };
    let value = raw_key(t, "weldConstraintPreserve")?;
    if value.is_nil() {
        return Ok((true, false));
    }
    let invalid = || {
        ScriptError(
            "argument for Key 'weldConstraintPreserve' needs to be a Enum.WeldConstraintPreserve"
                .into(),
        )
    };
    let LuaValue::UserData(u) = value else {
        return Err(invalid());
    };
    let item = u.borrow::<LEnumItem>().map_err(|_| invalid())?;
    let enum_id = rook_reflection::database()
        .enum_by_name("WeldConstraintPreserve")
        .map(|e| e.id)
        .ok_or_else(|| ScriptError("Unknown enum WeldConstraintPreserve".into()))?;
    if item.enum_id != enum_id {
        return Err(invalid());
    }
    Ok((item.value == touching, item.value == none))
}

fn read_constraint_options(_lua: &Lua, a: &Args) -> ApiResult<ConstraintOptions> {
    let opts = match a.get(2) {
        LuaValue::Nil => None,
        LuaValue::Table(t) => Some(t.clone()),
        v => return Err(cast_error(v, "Dictionary")),
    };
    let tolerance = match &opts {
        Some(t) => constraint_float_option(t, "tolerance")?,
        None => None,
    }
    .unwrap_or(0.0);
    let (weld_touching, weld_none) = constraint_weld_option(opts.as_ref())?;
    let drop_attachments_without_constraints = match &opts {
        Some(t) => constraint_bool_option(t, "dropAttachmentsWithoutConstraints", true)?,
        None => true,
    };
    Ok(ConstraintOptions {
        tolerance,
        weld_touching,
        weld_none,
        drop_attachments_without_constraints,
    })
}

fn attachment_world_position(dom: &Dom, attachment: InstanceId) -> DVec3 {
    let local = dom
        .cframe_property(attachment, "CFrame")
        .unwrap_or(CFrame::IDENTITY);
    let frame = dom
        .parent(attachment)
        .filter(|&parent| dom.is_a(parent, "BasePart"))
        .and_then(|parent| dom.cframe_property(parent, "CFrame"))
        .unwrap_or(CFrame::IDENTITY);
    let world = frame
        .point_to_world_space(rook_types::Vector3(local.position))
        .0;
    DVec3::new(f64::from(world.x), f64::from(world.y), f64::from(world.z))
}

fn live_workspace_constraint(dom: &Dom, id: InstanceId) -> bool {
    dom.find_service("Workspace")
        .is_some_and(|workspace| dom.is_ancestor_of(workspace, id))
}

fn attachment_constraints(dom: &Dom, attachment: InstanceId) -> Vec<InstanceId> {
    let db = dom.database();
    let mut found: Vec<InstanceId> = dom
        .referrers(attachment)
        .iter()
        .filter(|(holder, property)| {
            !dom.is_destroyed(*holder)
                && dom.is_a(*holder, "Constraint")
                && live_workspace_constraint(dom, *holder)
                && matches!(db.property(*property).name, "Attachment0" | "Attachment1")
        })
        .map(|(holder, _)| *holder)
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

fn referencing_parts(dom: &Dom, source: InstanceId, class: &str) -> Vec<InstanceId> {
    let db = dom.database();
    let mut found: Vec<InstanceId> = dom
        .referrers(source)
        .iter()
        .filter(|(holder, property)| {
            !dom.is_destroyed(*holder)
                && dom.class_name(*holder) == class
                && live_workspace_constraint(dom, *holder)
                && matches!(db.property(*property).name, "Part0" | "Part1")
        })
        .map(|(holder, _)| *holder)
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

fn nearest_destination(
    destinations: &[InstanceId],
    surfaces: &[Surface],
    point: DVec3,
) -> (f64, Option<InstanceId>) {
    let mut best = f64::INFINITY;
    let mut chosen = None;
    for (&id, surface) in destinations.iter().zip(surfaces) {
        let distance = surface.distance(point);
        if distance < best {
            best = distance;
            chosen = Some(id);
        }
    }
    (best, chosen)
}

fn push_weld_records(
    dom: &Dom,
    source: InstanceId,
    destinations: &[InstanceId],
    surfaces: &[Surface],
    weld: InstanceId,
    options: ConstraintOptions,
    records: &mut Vec<Recommendation>,
) -> Result<(), ScriptError> {
    let (Some(part0), Some(part1)) = (
        dom.ref_property(weld, "Part0"),
        dom.ref_property(weld, "Part1"),
    ) else {
        return Ok(());
    };
    if !available_base_part(dom, part0) || !available_base_part(dom, part1) {
        return Ok(());
    }
    if part0 != source && part1 != source {
        return Ok(());
    }
    if destinations.is_empty() {
        if !options.weld_touching {
            records.push(Recommendation::Weld {
                weld,
                parent: None,
                part0: if part0 == source { source } else { part0 },
                part1: if part1 == source { source } else { part1 },
            });
        }
        return Ok(());
    }
    if part0 == source && part1 == source {
        for &destination in destinations {
            records.push(Recommendation::Weld {
                weld,
                parent: Some(destination),
                part0: destination,
                part1: destination,
            });
        }
        return Ok(());
    }
    let source_is_part0 = part0 == source;
    let other = if source_is_part0 { part1 } else { part0 };
    if options.weld_touching {
        let other_surface = part_surface(dom, other, "weld part")?;
        for (&destination, surface) in destinations.iter().zip(surfaces) {
            if destination != other && !surface.touches(&other_surface) {
                continue;
            }
            let (resolved0, resolved1) = if source_is_part0 {
                (destination, other)
            } else {
                (other, destination)
            };
            records.push(Recommendation::Weld {
                weld,
                parent: Some(destination),
                part0: resolved0,
                part1: resolved1,
            });
        }
    } else {
        for &destination in destinations {
            let (resolved0, resolved1) = if source_is_part0 {
                (destination, other)
            } else {
                (other, destination)
            };
            records.push(Recommendation::Weld {
                weld,
                parent: Some(destination),
                part0: resolved0,
                part1: resolved1,
            });
        }
    }
    Ok(())
}

fn push_no_collision_records(
    dom: &Dom,
    source: InstanceId,
    destinations: &[InstanceId],
    constraint: InstanceId,
    records: &mut Vec<Recommendation>,
) {
    let (Some(part0), Some(part1)) = (
        dom.ref_property(constraint, "Part0"),
        dom.ref_property(constraint, "Part1"),
    ) else {
        return;
    };
    if !available_base_part(dom, part0) || !available_base_part(dom, part1) {
        return;
    }
    if part0 != source && part1 != source {
        return;
    }
    if destinations.is_empty() {
        records.push(Recommendation::NoCollision {
            constraint,
            parent: None,
            part0: if part0 == source { source } else { part0 },
            part1: if part1 == source { source } else { part1 },
        });
        return;
    }
    if part0 == source && part1 == source {
        for &destination in destinations {
            records.push(Recommendation::NoCollision {
                constraint,
                parent: Some(destination),
                part0: destination,
                part1: destination,
            });
        }
        return;
    }
    let source_is_part0 = part0 == source;
    let other = if source_is_part0 { part1 } else { part0 };
    for &destination in destinations {
        let (resolved0, resolved1) = if source_is_part0 {
            (destination, other)
        } else {
            (other, destination)
        };
        records.push(Recommendation::NoCollision {
            constraint,
            parent: Some(destination),
            part0: resolved0,
            part1: resolved1,
        });
    }
}

fn build_surfaces(
    dom: &Dom,
    source: InstanceId,
    destinations: &[InstanceId],
) -> Result<(Surface, Vec<Surface>), ScriptError> {
    let source_surface = part_surface(dom, source, "source")?;
    let mut destination_surfaces = Vec::with_capacity(destinations.len());
    for (index, &destination) in destinations.iter().enumerate() {
        destination_surfaces.push(part_surface(
            dom,
            destination,
            &format!("destination {}", index + 1),
        )?);
    }
    Ok((source_surface, destination_surfaces))
}

fn ensure_surfaces<'a>(
    dom: &Dom,
    source: InstanceId,
    destinations: &[InstanceId],
    cache: &'a mut Option<(Surface, Vec<Surface>)>,
) -> Result<&'a (Surface, Vec<Surface>), ScriptError> {
    if cache.is_none() {
        *cache = Some(build_surfaces(dom, source, destinations)?);
    }
    Ok(cache.as_ref().expect("surfaces built"))
}

fn analyze_constraints(
    dom: &Dom,
    source: InstanceId,
    destinations: &[InstanceId],
    options: ConstraintOptions,
) -> Result<Vec<Recommendation>, ScriptError> {
    let mut records = Vec::new();
    let mut surfaces: Option<(Surface, Vec<Surface>)> = None;
    let attachments: Vec<InstanceId> = dom
        .children(source)
        .iter()
        .copied()
        .filter(|&child| !dom.is_destroyed(child) && dom.is_a(child, "Attachment"))
        .collect();
    for attachment in attachments {
        let constraints = attachment_constraints(dom, attachment);
        if constraints.is_empty() && options.drop_attachments_without_constraints {
            continue;
        }
        let (source_surface, destination_surfaces) =
            ensure_surfaces(dom, source, destinations, &mut surfaces)?;
        let point = attachment_world_position(dom, attachment);
        let source_distance = source_surface.distance(point);
        let (result_distance, parent) =
            nearest_destination(destinations, destination_surfaces, point);
        let resulting_distance = if result_distance.is_finite() {
            (result_distance - source_distance).abs()
        } else {
            f64::INFINITY
        };
        let attachment_parent = if resulting_distance <= options.tolerance {
            parent
        } else {
            None
        };
        if constraints.is_empty() {
            records.push(Recommendation::General {
                attachment,
                constraint: None,
                attachment_parent,
                constraint_parent: None,
            });
        } else {
            for constraint in constraints {
                let constraint_parent = if dom.parent(constraint) == Some(source) {
                    attachment_parent
                } else {
                    None
                };
                records.push(Recommendation::General {
                    attachment,
                    constraint: Some(constraint),
                    attachment_parent,
                    constraint_parent,
                });
            }
        }
    }
    if !options.weld_none {
        let welds = referencing_parts(dom, source, "WeldConstraint");
        if options.weld_touching && !destinations.is_empty() && !welds.is_empty() {
            let _ = ensure_surfaces(dom, source, destinations, &mut surfaces)?;
        }
        let destination_surfaces = surfaces.as_ref().map_or(&[][..], |(_, parts)| &parts[..]);
        for weld in welds {
            push_weld_records(
                dom,
                source,
                destinations,
                destination_surfaces,
                weld,
                options,
                &mut records,
            )?;
        }
    }
    for constraint in referencing_parts(dom, source, "NoCollisionConstraint") {
        push_no_collision_records(dom, source, destinations, constraint, &mut records);
    }
    Ok(records)
}

fn set_instance_field(lua: &Lua, row: &mlua::Table, key: &str, id: InstanceId) -> mlua::Result<()> {
    row.raw_set(key, LuaValue::UserData(push_instance(lua, id)?))
}

fn set_optional_instance_field(
    lua: &Lua,
    row: &mlua::Table,
    key: &str,
    id: Option<InstanceId>,
) -> mlua::Result<()> {
    match id {
        Some(id) => set_instance_field(lua, row, key, id),
        None => row.raw_set(key, LuaValue::Nil),
    }
}

fn calculate_constraints_to_preserve(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if a.len() == 0 {
        return Err(a.missing(0));
    }
    if a.get(0).is_nil() {
        return Err(ScriptError(
            "CalculateConstraintsToPreserve: source cannot be nil".into(),
        ));
    }
    let source = a.opt_instance(0)?.ok_or_else(|| {
        ScriptError("CalculateConstraintsToPreserve Error: source input must be a BasePart".into())
    })?;
    if !with_world(lua, |w| available_base_part(&w.dom, source)) {
        return Err(ScriptError(
            "CalculateConstraintsToPreserve Error: source input must be a BasePart".into(),
        ));
    }
    if a.len() < 2 || a.get(1).is_nil() {
        return Err(a.missing(1));
    }
    let LuaValue::Table(_) = a.get(1) else {
        return Err(cast_error(a.get(1), "Array"));
    };
    let destinations = a.instances(1)?;
    for &destination in &destinations {
        if !with_world(lua, |w| available_base_part(&w.dom, destination)) {
            return Err(ScriptError(
                "CalculateConstraintsToPreserve Error: parts in destination input must be a BasePart"
                    .into(),
            ));
        }
    }
    let options = read_constraint_options(lua, a)?;
    let records = with_world(lua, |w| {
        analyze_constraints(&w.dom, source, &destinations, options)
    })?;
    let out = lua.create_table()?;
    for (index, record) in records.iter().enumerate() {
        let row = lua.create_table()?;
        match record {
            Recommendation::General {
                attachment,
                constraint,
                attachment_parent,
                constraint_parent,
            } => {
                set_instance_field(lua, &row, "Attachment", *attachment)?;
                set_optional_instance_field(lua, &row, "Constraint", *constraint)?;
                set_optional_instance_field(lua, &row, "AttachmentParent", *attachment_parent)?;
                set_optional_instance_field(lua, &row, "ConstraintParent", *constraint_parent)?;
            }
            Recommendation::Weld {
                weld,
                parent,
                part0,
                part1,
            } => {
                set_instance_field(lua, &row, "WeldConstraint", *weld)?;
                set_optional_instance_field(lua, &row, "WeldConstraintParent", *parent)?;
                set_instance_field(lua, &row, "WeldConstraintPart0", *part0)?;
                set_instance_field(lua, &row, "WeldConstraintPart1", *part1)?;
            }
            Recommendation::NoCollision {
                constraint,
                parent,
                part0,
                part1,
            } => {
                set_instance_field(lua, &row, "NoCollisionConstraint", *constraint)?;
                set_optional_instance_field(lua, &row, "NoCollisionConstraintParent", *parent)?;
                set_instance_field(lua, &row, "NoCollisionConstraintPart0", *part0)?;
                set_instance_field(lua, &row, "NoCollisionConstraintPart1", *part1)?;
            }
        }
        out.raw_set(index + 1, row)?;
    }
    Outcome::ret(lua, out)
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("GeometryService", "GenerateFragmentSites") => generate_fragment_sites,
        ("GeometryService", "UnionAsync") => union_async,
        ("GeometryService", "IntersectAsync") => intersect_async,
        ("GeometryService", "SubtractAsync") => subtract_async,
        ("GeometryService", "SplitApartAsync") => split_apart_async,
        ("GeometryService", "SweepPartAsync") => sweep_part_async,
        ("GeometryService", "CalculateConstraintsToPreserve") => calculate_constraints_to_preserve,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube() -> (CFrame, Vec3) {
        (CFrame::IDENTITY, Vec3::new(10.0, 10.0, 10.0))
    }

    #[test]
    fn default_spacing_makes_a_centered_grid() {
        let (center, size) = cube();
        let sites = generate(center, size, Options::default(), &mut LRandom::new(1)).unwrap();
        assert!(!sites.localized);
        assert_eq!(sites.rest.len(), 8);
        assert!(sites.outside.is_empty());
        for site in &sites.rest {
            assert!(site.abs().max_element() <= 6.0);
        }
    }

    #[test]
    fn spacing_sets_the_grid_counts() {
        let (center, size) = cube();
        let options = Options {
            site_spacing: Some(2.0),
            ..Options::default()
        };
        let sites = generate(center, size, options, &mut LRandom::new(2)).unwrap();
        assert_eq!(sites.rest.len(), 125);
    }

    #[test]
    fn localized_sites_split_around_the_radius() {
        let (center, size) = cube();
        let options = Options {
            site_spacing: Some(1.0),
            origin: Some(DVec3::ZERO),
            radius: Some(3.0),
        };
        let sites = generate(center, size, options, &mut LRandom::new(3)).unwrap();
        assert!(sites.localized);
        assert_eq!(sites.outside.len() + sites.rest.len(), 729);
        assert!(!sites.rest.is_empty());
        for site in &sites.rest {
            assert!(site.as_dvec3().length() < 3.0);
        }
        for site in &sites.outside {
            assert!(site.as_dvec3().length() >= 3.0);
        }
    }

    #[test]
    fn a_seed_repeats_and_another_differs() {
        let (center, size) = cube();
        let a = generate(center, size, Options::default(), &mut LRandom::new(4)).unwrap();
        let b = generate(center, size, Options::default(), &mut LRandom::new(4)).unwrap();
        let c = generate(center, size, Options::default(), &mut LRandom::new(5)).unwrap();
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn a_tiny_spacing_is_refused() {
        let (center, size) = cube();
        let options = Options {
            site_spacing: Some(1e-6),
            ..Options::default()
        };
        assert!(generate(center, size, options, &mut LRandom::new(6)).is_err());
    }
}
