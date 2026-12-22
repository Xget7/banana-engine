import package::common::g;
import package::tone::{frame_of, srgb_to_linear};

struct Look {
    lines: f32,
    faces: f32,
    opacity: f32,
    unused: f32,
};

@group(1) @binding(0) var nearest: texture_depth_2d;
@group(2) @binding(0) var<uniform> look: Look;

const HALF_LINE: f32 = 0.44;
const HIDDEN_FACE: f32 = 0.12;
const HIDDEN_LINE: f32 = 0.05;
const DEEP = vec3(0.059, 0.388, 0.62);
const BRIGHT = vec3(0.235, 0.735, 0.945);
const SOFT = vec3(0.34, 0.68, 0.9);
const LINE = vec3(0.39, 0.88, 1.0);

fn toward_camera(at: vec3<f32>, pixels: f32) -> vec3<f32> {
    let to = g.camera_pos.xyz - at;
    let away = length(to);
    let lift = 0.02 + away * (0.0003 + pixels * g.fog_range.w);
    return at + to / max(away, 1e-4) * min(lift, away * 0.5);
}

fn is_nearest(at: vec4<f32>) -> bool {
    let depth = textureLoad(nearest, vec2<i32>(at.xy), 0);
    return at.z >= depth * 0.9996;
}

struct FaceOut {
    @builtin(position) @invariant clip: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tone: f32,
};

@vertex
fn vs_face(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tone: f32,
) -> FaceOut {
    var out: FaceOut;
    out.clip = g.view_proj * vec4(toward_camera(position, 0.0), 1.0);
    out.at = position;
    out.normal = normal;
    out.tone = tone;
    return out;
}

@fragment
fn fs_face(in: FaceOut) -> @location(0) vec4<f32> {
    let facing = 1.0 - abs(dot(normalize(in.normal), normalize(g.camera_pos.xyz - in.at)));
    let glow = clamp(pow(facing, 1.6) * mix(0.6, 1.6, in.tone), 0.0, 1.0);
    let seen = select(HIDDEN_FACE, 1.0, is_nearest(in.clip));
    let alpha = (0.2 + 0.48 * glow) * seen * look.faces * look.opacity;
    return vec4(frame_of(srgb_to_linear(mix(DEEP, BRIGHT, glow))) * alpha, alpha);
}

struct LineIn {
    @builtin(vertex_index) corner: u32,
    @location(0) start: vec4<f32>,
    @location(1) end: vec4<f32>,
    @location(2) left: vec4<f32>,
    @location(3) right: vec3<f32>,
};

struct LineOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) across: f32,
    @location(1) @interpolate(flat) strength: f32,
};

@vertex
fn vs_line(in: LineIn) -> LineOut {
    var out: LineOut;
    out.clip = vec4(0.0, 0.0, -1.0, 1.0);
    let to_camera = g.camera_pos.xyz - in.start.xyz;
    let left = dot(in.left.xyz, to_camera) > 0.0;
    let right = dot(in.right, to_camera) > 0.0;
    let drawn = clamp(look.lines * 1.6 - in.left.w * 0.6, 0.0, 1.0);
    let outlined = select(left != right, left || right, in.start.w > 0.5);
    if !outlined || drawn <= 0.0 {
        return out;
    }
    let along = normalize(in.end.xyz - in.start.xyz);
    let side = cross(along, to_camera);
    let far = array<f32, 6>(0.0, 1.0, 1.0, 0.0, 1.0, 0.0)[in.corner];
    let up = array<f32, 6>(-1.0, -1.0, 1.0, -1.0, 1.0, 1.0)[in.corner];
    let on = mix(in.start.xyz, in.end.xyz, far * drawn);
    let studs = (g.view_proj * vec4(on, 1.0)).w * g.fog_range.w;
    let reach = HALF_LINE + 1.0;
    let wide = side / max(length(side), 1e-6) * up * reach;
    let cap = along * (far * 2.0 - 1.0) * HALF_LINE * 0.5;
    out.clip = g.view_proj * vec4(toward_camera(on + (wide + cap) * studs, 3.0), 1.0);
    out.across = up * reach;
    out.strength = in.end.w;
    return out;
}

@fragment
fn fs_line(in: LineOut) -> @location(0) vec4<f32> {
    let pixel = max(fwidth(in.across), 1e-4);
    let cover = clamp((HALF_LINE - abs(in.across)) / pixel + 0.5, 0.0, 1.0);
    let seen = select(HIDDEN_LINE, 1.0, is_nearest(in.clip));
    let alpha = cover * seen * in.strength * look.opacity;
    return vec4(frame_of(srgb_to_linear(mix(SOFT, LINE, in.strength))) * alpha, alpha * 0.8);
}
