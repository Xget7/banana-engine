use super::*;

pub(super) const FULL_LIGHT: f32 = 0.5;
const FILL_LIGHT: f32 = 0.4;

const SHIFT_BASE: f32 = 0.2;
const SKY_LIGHT: f32 = 0.48;

pub(super) fn shift_tint(shift: [f32; 3]) -> [f32; 3] {
    let square = shift.map(|c| c * c);
    let luma = 0.299 * square[0] + 0.587 * square[1] + 0.114 * square[2];
    square.map(|c| (c + SHIFT_BASE) / (luma + SHIFT_BASE))
}

pub(super) fn fill_light(light: [f32; 3], bottom: [f32; 3]) -> [f32; 3] {
    let tint = shift_tint(bottom);
    std::array::from_fn(|i| FILL_LIGHT * light[i] * tint[i])
}

pub(super) fn light_at(hours: f32, sky_diffuse: f32) -> [f32; 3] {
    const TABLE: [(f32, [f32; 3]); 11] = [
        (0.0, [0.27; 3]),
        (3.0, [0.187; 3]),
        (5.0, [0.135; 3]),
        (6.0, [0.0; 3]),
        (6.125, [0.8, 0.8, 0.0]),
        (6.5, [1.0; 3]),
        (17.5, [1.0; 3]),
        (17.75, [0.133, 0.137, 0.1]),
        (18.0, [0.133, 0.068, 0.066]),
        (18.5, [0.134; 3]),
        (24.0, [0.27; 3]),
    ];
    at_hour(&TABLE, hours)
        .map(|c| c.max(SKY_LIGHT * sky_diffuse))
        .map(|c| FULL_LIGHT * c * c)
}

const MOON_TAKES_OVER: f32 = -0.3;

pub(super) fn light_direction(sun: Vec3) -> Vec3 {
    if sun.y < MOON_TAKES_OVER {
        rook_types::moon_direction(sun)
    } else {
        sun
    }
}
