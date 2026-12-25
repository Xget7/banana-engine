// Fills the light voxels ahead of the camera (`lighting.wgsl` samples them),
// one layer per dispatch from the top, only the tiles of it marked
// (`lighting/local/tiles.rs`): each voxel sums what every light
// listed in its cube's bucket of the lights' spatial hash writes into it
// (less what parts block, for lights with `Shadows`), and takes the sky's
// diffuse light (in alpha) from the layer above; and, when the sun shadows
// through the voxels, how much of the sun reaches each one.

import package::voxels::lights::{Light, VOXEL, light_at_voxel};
import package::voxels::voxel_marks::{slot_of, byte_of, by_soil, SOIL_SKY, SOIL_SUN};

struct Params {
    // xyz: the center of voxel (0, 0, 0); w: studs per hash cube.
    origin: vec4<f32>,
    // x: the hash's buckets - 1; yzw: voxels along each axis.
    size: vec4<u32>,
    ring: vec4<u32>,
    // x: there are lights to fill; y: the sky's light to carry down; z:
    // `solid` holds the parts; w: the sun's light to take.
    flags: vec4<u32>,
    // xyz: towards the sun (unit).
    sun: vec4<f32>,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> lights: array<Light>;
// Each bucket's (first entry, count) into `entries`, light indices.
@group(0) @binding(2) var<storage, read> buckets: array<vec2<u32>>;
@group(0) @binding(3) var<storage, read> entries: array<u32>;
@group(0) @binding(4) var voxels: texture_storage_3d<rgba16float, write>;
// What one dispatch fills (`renderer/lighting/local.rs`, `LayerUniform`).
struct Layer {
    // x: the layer; y, z: the first tile along x and z the dispatch
    // covers.
    at: vec4<u32>,
    // A bit per tile of the layer, x + (tiles along x) z: whether to fill
    // it.
    tiles: array<vec4<u32>, 2>,
};

// Tiles' width along x and z, in voxels (`tiles.rs`, `TILE`).
const TILE: u32 = 16u;

@group(0) @binding(5) var<uniform> layer: Layer;
// One bit per voxel, at `slot`: a part blocks it.
@group(0) @binding(6) var<storage, read> solid: array<u32>;
@group(0) @binding(7) var<storage, read_write> carried: array<vec2<f32>>;
// How much of the sun reaches each voxel (red).
@group(0) @binding(8) var sun_voxels: texture_storage_3d<rgba8unorm, write>;
@group(0) @binding(9) var<storage, read> shades: array<u32>;
// A byte per voxel, four to a word at `slot`: how full of solid terrain it
// is (255 full; `lighting/local/terrain.rs`).
@group(0) @binding(10) var<storage, read> soils: array<u32>;

const OPEN: f32 = 2.0;
const WALL: u32 = 16u;
const FEWEST: f32 = 0.25 * 10.89;

// The bucket a point's cube hashes to (`renderer/lighting/local.rs`, `bucket`).
fn bucket(p: vec3<f32>) -> vec2<u32> {
    let c = vec3<i32>(floor(p / params.origin.w));
    let h = (u32(c.x) * 73856093u) ^ (u32(c.y) * 19349663u) ^ (u32(c.z) * 83492791u);
    return buckets[h & params.size.x];
}

// Where voxel `c` of the volume is kept: the world's voxel index modulo
// the volume's size.
fn kept(c: vec3<u32>) -> vec3<u32> {
    return (c + params.ring.xyz) % params.size.yzw;
}

fn slot(c: vec3<u32>) -> u32 {
    return slot_of(kept(c), params.size.yzw);
}

fn is_solid(x: u32, y: u32, z: u32) -> bool {
    let i = slot(vec3(x, y, z));
    return ((solid[i >> 5u] >> (i & 31u)) & 1u) != 0u;
}

fn past_parts(light: Light, start: vec3<f32>, end: vec3<f32>) -> f32 {
    let ray = (end - start) / VOXEL;
    let begin = (start - params.origin.xyz) / VOXEL + 0.5;
    let way = vec3<i32>(sign(ray));
    let each = 1.0 / max(abs(ray), vec3(1e-6));
    var cell = vec3<i32>(floor(begin));
    let last = vec3<i32>(floor(begin + ray));
    var next = select(1.0 - fract(begin), fract(begin), ray < vec3(0.0)) * each;
    let n = vec3<i32>(params.size.yzw);
    var left = 1.0;
    let crossed = abs(last - cell);
    for (var k = crossed.x + crossed.y + crossed.z; k > 1; k--) {
        var axis = 2;
        var at = next.z;
        if next.x <= next.y && next.x <= next.z {
            axis = 0;
            at = next.x;
        } else if next.y <= next.z {
            axis = 1;
            at = next.y;
        }
        cell[axis] += way[axis];
        next[axis] += each[axis];
        let p = mix(start, end, min(at + 1e-3, 1.0));
        if all(p >= light.part_min.xyz) && all(p <= light.part_max.xyz) {
            break;
        }
        if any(cell < vec3(0)) || any(cell >= n) {
            continue;
        }
        let i = slot(vec3<u32>(cell));
        let word = shades[i >> 1u] >> ((i & 1u) * 16u);
        let shift = select(select(10u, 0u, axis == 1), 5u, axis == 0);
        left *= 1.0 - f32((word >> shift) & 31u) / 31.0;
        if left <= 0.0 {
            break;
        }
    }
    return left;
}

// How much of `light` reaches the voxel centered at `v` past the parts
// (Approximation of Studio's voxel shadows, docs/behavior/lighting/local-lights.md):
// nine rays to the light, from `v` and from the voxels around `v` across
// the ray, weighted 1-2-1 each way; each voxel a ray enters stops the
// share of it that parts stop (`shades`), but not the light's own voxel or
// part. The voxels hold the square root of what gets through.
fn unblocked(light: Light, v: vec3<f32>) -> f32 {
    let to = light.position.xyz - v;
    let d = length(to);
    if d < VOXEL {
        return 1.0;
    }
    let dir = to / d;
    let up = select(vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0), abs(dir.y) > 0.9);
    let a = normalize(cross(dir, up)) * VOXEL;
    let b = cross(dir, a);
    var open = 0.0;
    for (var i = -1; i <= 1; i++) {
        for (var j = -1; j <= 1; j++) {
            let offset = a * f32(i) + b * f32(j);
            let start = v + offset;
            let end = light.position.xyz;
            open += past_parts(light, start, end) * select(2.0, 1.0, i != 0) * select(2.0, 1.0, j != 0);
        }
    }
    return sqrt(open / 16.0);
}

// How full of solid terrain voxel `c` is, 0 to 1.
fn soil_at(c: vec3<i32>) -> f32 {
    let i = slot(vec3<u32>(c));
    return byte_of(soils[i >> 2u], i);
}

const SUN_CURVE: f32 = 1.65;

fn faces(i: u32) -> vec3<f32> {
    let word = shades[i >> 1u] >> ((i & 1u) * 16u);
    let parts = vec3<f32>(vec3(word & 31u, (word >> 5u) & 31u, (word >> 10u) & 31u)) / 31.0;
    let soil = by_soil(SOIL_SUN, byte_of(soils[i >> 2u], i));
    return 1.0 - max(parts, vec3(soil));
}

fn carried_sun(c: vec3<i32>) -> f32 {
    let size = vec3<i32>(params.size.yzw);
    if any(c < vec3(0)) || any(c >= size) {
        return 1.0;
    }
    return carried[slot(vec3<u32>(c))].y;
}

const LANES: u32 = 64u;
const EACH: u32 = 4u;

var<workgroup> runs: array<vec2<f32>, LANES>;

@compute @workgroup_size(LANES, 1, 1)
fn sweep(
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(local_invocation_index) lane: u32,
) {
    let d = params.sun.xyz;
    var w = abs(d) * sqrt(abs(d));
    w /= max(w.x + w.y + w.z, 1e-6);
    let along_x = abs(d.x) >= abs(d.z);
    let first = layer.at.yz * TILE;
    let past = (vec2(layer.at.w & 255u, layer.at.w >> 8u) + 1u) * TILE;
    let row = select(first.x, first.y, along_x) + group.x;
    let low = select(first.y, first.x, along_x);
    let high = select(past.y, past.x, along_x);
    let toward = select(d.z, d.x, along_x) > 0.0;
    let across = vec3<i32>(sign(d));
    let major = select(vec3(0, 0, 1), vec3(1, 0, 0), along_x);
    let minor = vec3(1, 0, 1) - major;
    let weight = select(w.z, w.x, along_x);
    let side_weight = select(w.x, w.z, along_x);
    var steps: array<vec2<f32>, EACH>;
    var cells: array<vec3<u32>, EACH>;
    var marked = 0u;
    var run = vec2(0.0, 1.0);
    var before = 1.0;
    let base = lane * EACH;
    let count = min(high - low - min(base, high - low), EACH);
    for (var k = 0u; k < count; k++) {
        let a = select(low + base + k, high - 1u - base - k, toward);
        let cell = select(vec3(row, layer.at.x, a), vec3(a, layer.at.x, row), along_x);
        let c = vec3<i32>(cell);
        let tile = cell.x / TILE + params.size.y / TILE * (cell.z / TILE);
        var step = vec2(0.0);
        if ((layer.tiles[tile >> 7u][(tile >> 5u) & 3u] >> (tile & 31u)) & 1u) == 0u {
            step.x = carried[slot(cell)].y;
        } else {
            let open = faces(slot(cell));
            let above = carried_sun(c + vec3(0, 1, 0));
            let beside = carried_sun(c + vec3(0, 1, 0) + minor * across);
            step.x = w.y * above * open.x
                + side_weight * beside * select(open.y, open.z, along_x);
            step.y = weight * select(open.z, open.y, along_x);
            marked |= 1u << k;
        }
        steps[k] = step;
        cells[k] = cell;
        run = vec2(step.x + step.y * run.x, step.y * run.y);
    }
    runs[lane] = run;
    let sunward = select(low, high - 1u, toward);
    let start = select(vec3(row, layer.at.x, sunward), vec3(sunward, layer.at.x, row), along_x);
    before = carried_sun(vec3<i32>(start) + major * across);
    workgroupBarrier();
    for (var k = 0u; k < lane; k++) {
        before = runs[k].x + runs[k].y * before;
    }
    for (var k = 0u; k < count; k++) {
        before = steps[k].x + steps[k].y * before;
        if (marked & (1u << k)) != 0u {
            carried[slot(cells[k])].y = before;
            textureStore(sun_voxels, kept(cells[k]), vec4(pow(before, SUN_CURVE), 0.0, 0.0, 1.0));
        }
    }
}

fn walls_off(at: vec3<i32>, shift: u32) -> bool {
    if !is_solid(u32(at.x), u32(at.y), u32(at.z)) {
        return false;
    }
    let i = slot(vec3<u32>(at));
    let word = shades[i >> 1u] >> ((i & 1u) * 16u);
    return ((word >> shift) & 31u) >= WALL;
}

fn walks(start: vec3<i32>, by: vec2<i32>, x_first: bool) -> bool {
    var at = start;
    var left = by;
    while any(left != vec2(0)) {
        var shift = 10u;
        if left.x != 0 && (x_first || left.y == 0) {
            shift = 5u;
            at.x += sign(left.x);
            left.x -= sign(left.x);
        } else {
            at.z += sign(left.y);
            left.y -= sign(left.y);
        }
        if walls_off(at, shift) {
            return false;
        }
    }
    return true;
}

fn reaches(start: vec3<i32>, by: vec2<i32>) -> bool {
    return walks(start, by, true) || walks(start, by, false);
}

fn covered(i: u32) -> f32 {
    let word = shades[i >> 1u] >> ((i & 1u) * 16u);
    return f32(min(word & 31u, min((word >> 5u) & 31u, (word >> 10u) & 31u))) / 31.0;
}

fn sky_at(x: u32, y: u32, z: u32) -> f32 {
    let nx = params.size.y;
    let nz = params.size.w;
    let at = slot(vec3(x, y, z));
    let top = y + 1u == params.size.z;
    let here = is_solid(x, y, z);
    let through = by_soil(SOIL_SKY, soil_at(vec3<i32>(vec3(x, y, z))));
    let open = top || carried[slot(vec3(x, y + 1u, z))].x == OPEN;
    if !here && open && through == 1.0 {
        carried[at].x = OPEN;
        return 1.0;
    }
    var sky = 0.0;
    if open {
        sky = through;
    } else {
        var sum = 0.0;
        var weight = 0.0;
        for (var dz = -2; dz <= 2; dz++) {
            for (var dx = -2; dx <= 2; dx++) {
                let w = select(1.0, 0.15, abs(dx) == 2) * select(1.0, 0.15, abs(dz) == 2);
                let px = i32(x) + dx;
                let pz = i32(z) + dz;
                if px < 0 || pz < 0 || px >= i32(nx) || pz >= i32(nz) {
                    sum += w;
                    weight += w;
                } else if !is_solid(u32(px), y + 1u, u32(pz))
                    && reaches(vec3<i32>(vec3(x, y, z)), vec2(dx, dz)) {
                    sum += w * min(carried[slot(vec3(u32(px), y + 1u, u32(pz)))].x, 1.0);
                    weight += w;
                }
            }
        }
        if weight > 0.0 {
            sky = through * sum / max(weight, FEWEST);
        }
    }
    carried[at].x = sky;
    if !here {
        return sky;
    }
    if (top || !is_solid(x, y + 1u, z)) && (y == 0u || is_solid(x, y - 1u, z)) {
        return select(min(carried[slot(vec3(x, y + 1u, z))].x, 1.0), 1.0, top);
    }
    return sky * (1.0 - covered(at));
}

@compute @workgroup_size(8, 8, 1)
fn fill(@builtin(global_invocation_id) id: vec3<u32>) {
    let x = layer.at.y * TILE + id.x;
    let z = layer.at.z * TILE + id.y;
    if x >= params.size.y || z >= params.size.w {
        return;
    }
    let tile = x / TILE + params.size.y / TILE * (z / TILE);
    if ((layer.tiles[tile >> 7u][(tile >> 5u) & 3u] >> (tile & 31u)) & 1u) == 0u {
        return;
    }
    let cell = vec3(x, layer.at.x, z);
    let v = params.origin.xyz + vec3<f32>(cell) * VOXEL;
    var sum = vec3(0.0);
    if params.flags.x != 0u {
        let range = bucket(v);
        for (var i = 0u; i < range.y; i++) {
            let light = lights[entries[range.x + i]];
            var voxels = 1.0;
            if params.ring.w != 0u {
                voxels = select(0.0, 1.0 - light.part_min.w, light.kind.z > 0.5);
            }
            if voxels <= 0.0 {
                continue;
            }
            var lit = light_at_voxel(light, v) * voxels;
            if light.kind.z > 0.5 && params.flags.z != 0u && any(lit > vec3(0.0)) {
                lit *= unblocked(light, v);
            }
            sum += lit;
        }
    }
    var sky = 1.0;
    if params.flags.y != 0u {
        sky = sky_at(cell.x, cell.y, cell.z);
    }
    textureStore(voxels, kept(cell), vec4(sum, sky));
}
