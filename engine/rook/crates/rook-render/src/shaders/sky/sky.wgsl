// The skybox: a full-screen triangle per image (the instance is the image),
// at the far plane.

import package::atmosphere::hazed_air;
import package::common::g;
import package::tone::{albedo_units, frame, light_units3, linear_to_srgb, srgb_to_linear};
import package::images::{sample_sky, sky_uv};

struct SkyOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
    @location(1) @interpolate(flat) face: u32,
};

@vertex
fn vs_sky(@builtin(vertex_index) i: u32, @builtin(instance_index) face: u32) -> SkyOut {
    let xy = vec2(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
    var out: SkyOut;
    out.clip = vec4(xy, 0.0, 1.0);
    out.ndc = xy;
    out.face = face;
    return out;
}

fn hazed(c: vec3<f32>, y: f32) -> vec3<f32> {
    var heights = array<f32, 9>(-0.6, -0.3, -0.1, 0.0, 0.1, 0.25, 0.45, 0.7, 1.0);
    var scale = array<vec3<f32>, 9>(
        vec3(1.334, 0.792, 0.407),
        vec3(1.080, 0.550, 0.280),
        vec3(0.924, 0.456, 0.404),
        vec3(0.978, 0.583, 0.474),
        vec3(1.113, 0.648, 0.476),
        vec3(1.115, 0.700, 0.437),
        vec3(1.252, 0.784, 0.508),
        vec3(1.223, 0.914, 0.609),
        vec3(1.364, 1.242, 0.765),
    );
    var add = array<vec3<f32>, 9>(
        vec3(-0.069, 0.108, 0.370),
        vec3(-0.016, 0.257, 0.482),
        vec3(0.050, 0.326, 0.370),
        vec3(0.032, 0.235, 0.311),
        vec3(-0.017, 0.193, 0.310),
        vec3(-0.029, 0.163, 0.342),
        vec3(-0.054, 0.116, 0.285),
        vec3(-0.048, 0.056, 0.222),
        vec3(-0.068, -0.052, 0.128),
    );
    var i = 0u;
    while i < 7u && y > heights[i + 1u] {
        i += 1u;
    }
    let f = saturate((y - heights[i]) / (heights[i + 1u] - heights[i]));
    let square = mix(scale[i], scale[i + 1u], f) * c * c + mix(add[i], add[i + 1u], f);
    return sqrt(saturate(square));
}

// One skybox image: the pixels whose direction is closest to its face's,
// mapped straight onto the cube face (unlit and unfogged), tinted for the
// time of day (`g.sky_tint`) and scaled by the exposure in light units, as
// Studio's shaders scale everything.
@fragment
fn fs_sky(in: SkyOut) -> @location(0) vec4<f32> {
    let p = g.sky_from_clip * vec4(in.ndc, 1.0, 1.0);
    let d = normalize(p.xyz / p.w);
    let along = dot(d, g.sky_faces[in.face * 3u].xyz);
    let texel = sample_sky(in.face, sky_uv(in.face, d));
    let a = abs(d);
    if along < max(a.x, max(a.y, a.z)) - 1e-6 {
        discard;
    }
    var units = albedo_units(texel.rgb);
    if g.sky_bottom.w == 0.0 {
        var light = texel.rgb;
        if g.sky_tint.w > 0.0 {
            let day = srgb_to_linear(hazed(linear_to_srgb(texel.rgb), d.y));
            light = mix(light, day, g.sky_tint.w);
        }
        units = light_units3(light);
    }
    return vec4(frame(hazed_air(d, units * g.sky_tint.rgb) * g.fog_range.z), 1.0);
}

// The plain sky, before the skybox's images are up (or without any): its
// color at the horizon over the whole screen.
@fragment
fn fs_plain_sky(in: SkyOut) -> @location(0) vec4<f32> {
    return vec4(frame(light_units3(srgb_to_linear(g.sky_horizon.rgb)) * g.fog_range.z * g.sky_tint.rgb), 1.0);
}

@fragment
fn fs_sun(in: SkyOut) -> @location(0) vec4<f32> {
    let p = g.sky_from_clip * vec4(in.ndc, 1.0, 1.0);
    let d = normalize(p.xyz / p.w);
    let sun = g.sun_dir.xyz;
    let aside = select(vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0), abs(sun.y) > 0.99);
    let right = normalize(cross(sun, aside));
    let up = cross(right, sun);
    let along = dot(d, sun);
    let at = vec2(dot(d, right), -dot(d, up)) / (max(along, 1e-4) * g.sun_dir.w * 2.0) + 0.5;
    let texel = sample_sky(6u, at);
    if along <= 0.0 || any(at < vec2(0.0)) || any(at > vec2(1.0)) {
        discard;
    }
    return vec4(linear_to_srgb(texel.rgb) * texel.a * g.sun_color.w * sqrt(g.fog_range.z), 0.0);
}
