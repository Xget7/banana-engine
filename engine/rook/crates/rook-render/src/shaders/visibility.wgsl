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
}

@group(0) @binding(0) var<uniform> views: Views;
@group(0) @binding(1) var<storage, read> slots: array<Slot>;
@group(0) @binding(2) var<storage, read_write> draws: array<Draw>;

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
    return false;
}

@compute @workgroup_size(64)
fn trim(@builtin(global_invocation_id) id: vec3<u32>) {
    let draw = id.x;
    if draw >= views.end || draws[draw].indices < 3u * 256u {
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
