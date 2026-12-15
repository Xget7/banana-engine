//! Keep the data needed for pass selection in batch-local slot order.
//! A relocation of the GPU instance range leaves these records intact.

use super::{Aabb, OpaqueView, Range, cull};
use crate::{Camera, Lighting, SHADOW_DISTANCE, ShadowView};
use glam::Vec3;

#[derive(Debug, PartialEq)]
pub(super) struct Slot {
    pub bounds: Aabb,
    pub casts: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Receivers {
    eye: Vec3,
    sun: Vec3,
    radius: f32,
}

impl Receivers {
    // A receiver lies within SHADOW_DISTANCE of the eye. Sweep this sphere
    // towards the sun. A caster outside the sweep cannot shade a receiver,
    // even if the caster lies inside the rectangular shadow map.
    fn reached_by(&self, bounds: Aabb, margin: f32) -> bool {
        let center = bounds.min * 0.5 + bounds.max * 0.5;
        let delta = center - self.eye;
        let offset = delta - self.sun * delta.dot(self.sun).max(0.);
        let half = (bounds.max - center).max(center - bounds.min) + margin;
        let limit = self.radius + half.length();
        let distance = offset.length_squared();
        !distance.is_finite() || !limit.is_finite() || distance <= limit * limit
    }
}

impl OpaqueView<'_> {
    pub(crate) fn for_shadow(mut self, camera: &Camera, light: &Lighting, map: ShadowView) -> Self {
        // Include the normal offset, diagonal PCF taps and bilinear footprint.
        let texel = map.texel_size();
        let padding = map.normal_offset
            + std::f32::consts::SQRT_2 * texel * (2. * light.shadow_softness.abs() + 1.);
        self.receivers = Some(Receivers {
            eye: camera.position,
            sun: light.sun_direction.normalize_or(Vec3::Y),
            radius: SHADOW_DISTANCE + padding,
        });
        self
    }

    pub(crate) fn prepare(&self, k: usize, run: Range<u32>) -> impl Iterator<Item = Range<u32>> {
        let batch = &self.batches.list[self.batches.order[k]];
        cull::visible_spans(run, move |at| {
            let slot = &batch.prepared[(at - batch.region.start) as usize];
            self.keeps(slot)
        })
    }

    fn keeps(&self, slot: &Slot) -> bool {
        self.view.sees(slot.bounds, self.margin)
            && self.receivers.as_ref().is_none_or(|r| {
                // A cached map may be reused with a different camera position.
                slot.casts
                    && (cfg!(feature = "shadow-cache-lab")
                        || r.reached_by(slot.bounds, self.margin))
            })
    }
}

#[cfg(feature = "distance-proxy-lab")]
mod selection;
#[cfg(feature = "distance-proxy-lab")]
pub(super) use selection::Selection;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_offscreen_casters_toward_the_sun_but_reject_lateral_and_downsun_boxes() {
        let receivers = Receivers {
            eye: Vec3::ZERO,
            sun: Vec3::Y,
            radius: 303.,
        };
        let point = |p| Aabb { min: p, max: p };
        assert!(receivers.reached_by(point(Vec3::Y * 700.), 0.));
        assert!(receivers.reached_by(point(Vec3::X * 303.), 0.));
        assert!(receivers.reached_by(point(Vec3::X * 306.), 4.));
        assert!(!receivers.reached_by(point(Vec3::X * 350.), 4.));
        assert!(!receivers.reached_by(point(Vec3::NEG_Y * 350.), 4.));
        assert!(receivers.reached_by(
            Aabb {
                min: Vec3::ZERO,
                max: Vec3::splat(f32::MAX)
            },
            0.
        ));
    }
}
