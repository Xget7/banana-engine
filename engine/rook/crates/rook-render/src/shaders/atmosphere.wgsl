import package::common::{g, sky_cast, sky_gradient};

fn hazed_air(d: vec3<f32>, sky: vec3<f32>) -> vec3<f32> {
    let extinction = g.sky_irradiance[0].w;
    if extinction <= 0.0 {
        return sky;
    }
    let seen = exp2(-extinction / (0.001 + pow(max(d.y, 0.00001), g.sky_irradiance[5].w)));
    let w = d * d;
    let x = g.sky_irradiance[select(1u, 0u, d.x >= 0.0)].rgb;
    let y = g.sky_irradiance[select(3u, 2u, d.y >= 0.0)].rgb;
    let z = g.sky_irradiance[select(5u, 4u, d.z >= 0.0)].rgb;
    let towards_sun = 0.5 + 0.5 * dot(d, g.sun_dir.xyz);
    let falloff = vec3(g.sky_irradiance[2].w, g.sky_irradiance[3].w, g.sky_irradiance[4].w);
    let glare = clamp(pow(vec3(towards_sun), falloff) * (1.0 - seen), vec3(0.0), vec3(1.0));
    let air = (x * w.x + y * w.y + z * w.z) * g.fog_color.rgb * sky_gradient(d.y) * sky_cast(d.y)
        + g.sun_color.rgb * glare * g.sky_irradiance[1].w;
    return mix(air, sky, seen);
}
