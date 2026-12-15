// One invocation owns one indexed indirect command. Trim only its ends:
// instance order, draw order and all the original bindings stay intact.
import package::common::{CAST, FACES_CAMERA, MAPS};

override CHUNK: u32;

struct Draw {
    indices: u32,
    instances: u32,
    first_index: u32,
    base_vertex: i32,
    first_instance: u32,
}

// gpu/instance.rs packs triples of scalars without vec3's alignment.
struct Slot {
    position: array<f32, 3>,
    right: array<f32, 3>,
    up: array<f32, 3>,
    back: array<f32, 3>,
    size: array<f32, 3>,
    color: array<f32, 4>,
    box_min: array<f32, 3>,
    box_max: array<f32, 3>,
    tile: array<f32, 4>,
    flags: u32,
    images: array<u32, 3>,
    material: array<f32, 4>,
}

struct Views {
    planes: array<vec4<f32>, 12>,
    camera_start: u32,
    end: u32,
    margin: f32,
    has_grid: u32,
    clip: mat4x4<f32>,
    mips: array<vec4<u32>, 9>,
}

@group(0) @binding(0) var<uniform> views: Views;
@group(0) @binding(1) var<storage, read> slots: array<Slot>;
@group(0) @binding(2) var<storage, read_write> draws: array<Draw>;

@group(0) @binding(3) var<storage, read> depths: array<f32>;

// Clip-space interval arithmetic encloses the entire box. Divide by both
// depth extremes because either can be the outer edge on either side of zero.
// An uncovered child is +infinity, so extra area in the four parents can
// only keep a draw. The camera and the tile builder share positive Y up.
fn hidden(centre: vec3<f32>, extent: vec3<f32>) -> bool {
    let m = views.clip;
    let c = m * vec4(centre, 1.0);
    let e = abs(m[0]) * extent.x + abs(m[1]) * extent.y + abs(m[2]) * extent.z;
    let near = c.w - e.w;
    if !(near > 1.0 && c.z + e.z < near) { return false; }
    let far = c.w + e.w;
    let lo = c.xy - e.xy;
    let hi = c.xy + e.xy;
    let half_grid = vec2<f32>(views.mips[0].xy) * 0.5;
    let lower = half_grid * (1.0 + min(lo / near, lo / far)) - 0.01;
    let upper = half_grid * (1.0 + max(hi / near, hi / far)) + 0.01;
    let edge = half_grid * 2.0 - 1.0;
    let a = vec2<u32>(clamp(lower, vec2(0.0), edge));
    let b = vec2<u32>(clamp(upper, vec2(0.0), edge));
    let span = max(b.x - a.x, b.y - a.y);
    // ceil(log2(span + 1)) with no floating-point rounding at powers of two.
    let level = 32u - countLeadingZeros(span);
    let mip = views.mips[level];
    let first = a >> vec2(level);
    let last = b >> vec2(level);
    let y0 = mip.z + first.y * mip.x;
    let y1 = mip.z + last.y * mip.x;
    let front = near - max(1.0, near * 1e-4);
    return depths[y0 + first.x] < front && depths[y0 + last.x] < front
        && depths[y1 + first.x] < front && depths[y1 + last.x] < front;
}

fn triple(a: array<f32, 3>) -> vec3<f32> {
    return vec3(a[0], a[1], a[2]);
}

// Follow Instance::world_box, conservatively retaining camera-facing or
// growing parts. An empty slot was zero-filled when its instance left.
fn outside(i: u32, shadow: bool) -> bool {
    let flags = slots[i].flags;
    if shadow && (flags & CAST) == 0u {
        return true;
    }
    let size = triple(slots[i].size);
    if all(size == vec3(0.0)) {
        return true;
    }
    if (flags & FACES_CAMERA) != 0u || ((flags & (MAPS | 12u)) == 0u && slots[i].tile[3] != 0.0) {
        return false;
    }
    let lo = triple(slots[i].box_min) * size;
    let hi = triple(slots[i].box_max) * size;
    let x = triple(slots[i].right);
    let y = triple(slots[i].up);
    let z = triple(slots[i].back);
    let centre = triple(slots[i].position) + mat3x3(x,y,z) * ((lo + hi) * 0.5);
    let extent = mat3x3(abs(x),abs(y),abs(z)) * (abs(hi - lo) * 0.5) + vec3(views.margin);
    let base = select(6u, 0u, shadow);
    for (var p = 0u; p < 6u; p++) {
        let plane = views.planes[base + p];
        let farthest = centre + select(-extent, extent, plane.xyz >= vec3(0.0));
        if dot(plane.xyz, farthest) + plane.w < 0.0 {
            return true;
        }
    }
    return !shadow && views.has_grid != 0u && hidden(centre, extent);
}

@compute @workgroup_size(64)
fn trim(@builtin(global_invocation_id) id: vec3<u32>) {
    let draw = id.x;
    if draw >= views.end || (draws[draw].indices < 3u * 256u
        && (views.has_grid == 0u || draw < views.camera_start)) {
        return;
    }
    let shadow = draw < views.camera_start;
    let first = draws[draw].first_instance;
    let count = draws[draw].instances;
    var start = first;
    var end = first + count;
    // At most one coarse culling chunk from either end of a long run.
    let budget = min(count, CHUNK);
    for (var k = 0u; k < budget; k++) {
        if !outside(start, shadow) { break; }
        start++;
    }
    for (var k = 0u; k < budget && start < end; k++) {
        if !outside(end - 1u, shadow) { break; }
        end--;
    }
    if end != start {
        draws[draw].first_instance = start;
    }
    draws[draw].instances = end - start;
}
