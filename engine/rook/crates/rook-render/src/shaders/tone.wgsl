// Studio's frame and tone curve (docs/behavior/lighting/tone-mapping.md). Studio
// draws light units (Ambient's color squared, a light's Brightness x Color
// squared) into a frame holding sqrt(light / 4), so 4 units is the
// brightest it keeps, and blends Decals, Transparency and particles in that
// encoding (Confirmed: the composition shaders in `shaders_glsl3.pack`
// decode the frame as 4 x value squared). One curve at the end turns light
// units into the screen's pixels.

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3(2.4)), c / 12.92, c <= vec3(0.04045));
}

fn linear_to_srgb(c: vec3<f32>) -> vec3<f32> {
    return select(1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3(0.0031308));
}

// A surface color as Studio's shaders take it: they square the sRGB
// color (texture times color), where Rook's colors and images arrive as
// linear light (`shaders_glsl3.pack`, 0.743; within a level of the product
// of the squares except near black).
fn albedo_units(linear: vec3<f32>) -> vec3<f32> {
    let c = linear_to_srgb(max(linear, vec3(0.0)));
    return c * c;
}

// The brightest light the frame keeps, in light units.
const FRAME_LIGHT: f32 = 4.0;

// The default tone curve (`ColorGradingEffect.TonemapperPreset` Default, and
// places without one), from light units to Studio's pixel:
// e (x^2 + B x) / (x^2 + C x + D), the form its composition shaders in
// `shaders_glsl3.pack` take, with the four numbers fitted to white
// SmoothPlastic in Studio. Returned as the linear light an sRGB target turns
// into that pixel.
const CURVE_E: f32 = 0.9923;
const CURVE_B: f32 = 1.4631;
const CURVE_C: f32 = 1.354;
const CURVE_D: f32 = 0.4263;
const CURVE_END: f32 = 8.0;

fn studio_light3(v: vec3<f32>) -> vec3<f32> {
    let x = clamp(v, vec3(0.0), vec3(CURVE_END));
    let pixel = CURVE_E * x * (x + CURVE_B) / (x * (x + CURVE_C) + CURVE_D);
    return srgb_to_linear(min(pixel, vec3(1.0)));
}

const TOE_END: f32 = 36.0 / 255.0;
const TOE_KNEE: f32 = 14.4 / 255.0;
const TOE_SLOPE: f32 = 1.25;

fn plain_pixel(units: vec3<f32>) -> vec3<f32> {
    let v = min(sqrt(units), vec3(1.0));
    let line = v + (TOE_SLOPE - 1.0) * (v - TOE_END);
    let bow = 0.5 * TOE_SLOPE / TOE_KNEE * v * v;
    return select(select(v, line, v < vec3(TOE_END)), bow, v < vec3(TOE_KNEE));
}

// The light units the default curve draws as linear light `v`, at most what
// the frame keeps: how Rook's looks fitted to Studio's pixels reach the frame.
fn light_units3(v: vec3<f32>) -> vec3<f32> {
    let top = studio_light3(vec3(FRAME_LIGHT));
    let y = linear_to_srgb(clamp(v, vec3(0.0), top));
    let a = CURVE_E - y;
    let b = CURVE_E * CURVE_B - y * CURVE_C;
    let c = y * CURVE_D;
    return 2.0 * c / (b + sqrt(max(b * b + 4.0 * a * c, vec3(0.0))));
}

// Light units as the frame holds them.
fn frame(units: vec3<f32>) -> vec3<f32> {
    return sqrt(clamp(units / FRAME_LIGHT, vec3(0.0), vec3(1.0)));
}

// A look fitted in linear light (what Studio's pixels are under the default
// curve) as the frame holds it.
fn frame_of(linear: vec3<f32>) -> vec3<f32> {
    return frame(light_units3(linear));
}
